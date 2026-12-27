//! Turns the models Gyre has already fetched for the usual engine (ncnn) into the format CUDA takes (ONNX), so
//! nobody has to download them twice. Only the layers these models use are known here.

use anyhow::{bail, Context, Result};
use half::f16;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

// ---------- the few parts of protobuf that are needed ----------

#[derive(Default)]
struct Buf(Vec<u8>);

impl Buf {
    fn var(&mut self, mut v: u64) {
        while v >= 128 {
            self.0.push(v as u8 | 128);
            v >>= 7;
        }
        self.0.push(v as u8);
    }
    fn int(&mut self, field: u32, v: i64) -> &mut Self {
        self.var((field << 3) as u64);
        self.var(v as u64);
        self
    }
    fn float(&mut self, field: u32, v: f32) -> &mut Self {
        self.var((field << 3 | 5) as u64);
        self.0.extend(v.to_le_bytes());
        self
    }
    fn bytes(&mut self, field: u32, b: &[u8]) -> &mut Self {
        self.var((field << 3 | 2) as u64);
        self.var(b.len() as u64);
        self.0.extend(b);
        self
    }
    fn text(&mut self, field: u32, t: &str) -> &mut Self {
        self.bytes(field, t.as_bytes())
    }
}

const FLOAT: i64 = 1;
const UINT8: i64 = 2;
const INT64: i64 = 7;
const FLOAT16: i64 = 10;

enum Attr<'a> {
    I(i64),
    F(f32),
    S(&'a str),
    Is(&'a [i64]),
}

struct Graph {
    nodes: Buf,
    count: usize,
    /// Numbers are kept in half the size, which NVIDIA cards work through about twice as fast.
    half: bool,
}

impl Graph {
    fn node(&mut self, op: &str, takes: &[&str], gives: &str, attrs: &[(&str, Attr)]) {
        let mut n = Buf::default();
        takes.iter().for_each(|t| { n.text(1, t); });
        n.text(2, gives).text(3, &format!("{op}_{}", self.count)).text(4, op);
        for (name, a) in attrs {
            let mut b = Buf::default();
            b.text(1, name);
            match a {
                Attr::I(v) => b.int(3, *v).int(20, 2),
                Attr::F(v) => b.float(2, *v).int(20, 1),
                Attr::S(v) => b.text(4, v).int(20, 3),
                Attr::Is(v) => { v.iter().for_each(|v| { b.int(8, *v); }); b.int(20, 7) }
            };
            n.bytes(5, &b.0);
        }
        self.nodes.bytes(1, &n.0);
        self.count += 1;
    }
    fn tensor(&mut self, name: &str, dims: &[i64], kind: i64, raw: &[u8]) {
        let mut t = Buf::default();
        dims.iter().for_each(|d| { t.int(1, *d); });
        t.int(2, kind).text(8, name).bytes(9, raw);
        self.nodes.bytes(5, &t.0);
    }
    fn whole(&mut self, name: &str, v: &[i64]) {
        self.tensor(name, &[v.len() as i64], INT64, &v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
    }
    /// Numbers in full size, whatever the rest uses.
    fn full(&mut self, name: &str, dims: &[i64], v: &[f32]) {
        self.tensor(name, dims, FLOAT, &v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
    }
    fn numbers(&mut self, name: &str, dims: &[i64], v: &[f32]) {
        if self.half {
            self.tensor(name, dims, FLOAT16, &v.iter().flat_map(|v| f16::from_f32(*v).to_le_bytes()).collect::<Vec<_>>());
        } else {
            self.full(name, dims, v);
        }
    }
    /// An input or output: pictures of any size, a byte per colour.
    fn port(&mut self, field: u32, name: &str, kind: i64, dims: &[&str]) {
        let mut shape = Buf::default();
        for d in dims {
            let mut b = Buf::default();
            match d.parse() { Ok(n) => b.int(1, n), Err(_) => b.text(2, d) };
            shape.bytes(1, &b.0);
        }
        let mut t = Buf::default();
        t.int(1, kind).bytes(2, &shape.0);
        let mut k = Buf::default();
        k.bytes(1, &t.0);
        let mut v = Buf::default();
        v.text(1, name).bytes(2, &k.0);
        self.nodes.bytes(field, &v.0);
    }
}

// ---------- ncnn ----------

struct Layer {
    kind: String,
    takes: Vec<String>,
    gives: Vec<String>,
    nums: BTreeMap<i32, f64>,
    lists: BTreeMap<i32, Vec<f64>>,
}

impl Layer {
    fn n(&self, k: i32, or: f64) -> f64 {
        self.nums.get(&k).copied().unwrap_or(or)
    }
    fn i(&self, k: i32, or: i64) -> i64 {
        self.n(k, or as f64) as i64
    }
    fn list(&self, k: i32) -> Vec<f64> {
        self.lists.get(&k).cloned().unwrap_or_default()
    }
}

fn layers(text: &str) -> Result<Vec<Layer>> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("7767517") {
        bail!("This is not a model Gyre knows");
    }
    lines.skip(1).filter(|l| !l.trim().is_empty()).map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        let count = |i: usize| w.get(i).and_then(|v| v.parse::<usize>().ok()).context("This model is damaged");
        let (a, b) = (count(2)?, count(3)?);
        let name = |r: std::ops::Range<usize>| -> Result<Vec<String>> { Ok(w.get(r).context("This model is damaged")?.iter().map(|s| s.to_string()).collect()) };
        let mut out = Layer { kind: w[0].into(), takes: name(4..4 + a)?, gives: name(4 + a..4 + a + b)?, nums: BTreeMap::new(), lists: BTreeMap::new() };
        for p in &w[4 + a + b..] {
            let Some((k, v)) = p.split_once('=') else { continue };
            let k: i32 = k.parse()?;
            if k <= -23300 {
                out.lists.insert(-23300 - k, v.split(',').skip(1).filter_map(|v| v.parse().ok()).collect());
            } else {
                out.nums.insert(k, v.parse()?);
            }
        }
        Ok(out)
    }).collect()
}

struct Weights<'a>(&'a [u8]);

impl Weights<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8]> {
        if self.0.len() < n {
            bail!("The numbers of this model are cut off");
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn plain(&mut self, n: usize) -> Result<Vec<f32>> {
        Ok(self.take(n * 4)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
    }
    /// These say themselves in which form they come.
    fn marked(&mut self, n: usize) -> Result<Vec<f32>> {
        match self.take(4)? {
            [0x47, 0x6b, 0x30, 0x01] => Ok(self.take((n * 2).next_multiple_of(4))?[..n * 2].chunks_exact(2).map(|b| f16::from_le_bytes([b[0], b[1]]).to_f32()).collect()),
            [0, 0, 0, 0] => self.plain(n),
            _ => bail!("The numbers of this model are in a form Gyre does not know"),
        }
    }
}

/// What a model takes and gives, next to its bytes.
pub struct Net {
    pub bytes: Vec<u8>,
    /// The nets that enlarge need far more memory when they are deep.
    pub deep: bool,
}

/// Read an ncnn model. Its pictures go in and come out as bytes, line by line. Models that bend pictures need to
/// know the size, `at`, up front.
pub fn convert(param: &Path, half: bool, at: Option<(usize, usize)>) -> Result<Net> {
    let list = layers(&std::fs::read_to_string(param)?)?;
    let bin = std::fs::read(param.with_extension("bin"))?;
    let mut w = Weights(&bin);
    let mut g = Graph { nodes: Buf::default(), count: 0, half };
    let small = if half { FLOAT16 } else { FLOAT };
    // the many copies ncnn makes are one and the same here
    let mut same: HashMap<String, String> = HashMap::new();
    let used: std::collections::HashSet<&String> = list.iter().flat_map(|l| &l.takes).collect();
    let out = list.iter().flat_map(|l| &l.gives).find(|b| !used.contains(b)).context("This model gives nothing")?.clone();
    let bends = list.iter().any(|l| l.kind == "rife.Warp");
    if bends {
        let (wide, high) = at.context("no size")?;
        let mut grid = Vec::with_capacity(wide * high * 2);
        for y in 0..high {
            for x in 0..wide {
                grid.extend([x as f32 / (wide - 1) as f32 * 2.0 - 1.0, y as f32 / (high - 1) as f32 * 2.0 - 1.0]);
            }
        }
        g.full("grid", &[1, high as i64, wide as i64, 2], &grid);
        g.full("per", &[1, 1, 1, 2], &[2.0 / (wide - 1) as f32, 2.0 / (high - 1) as f32]);
    }
    g.numbers("k255", &[], &[1.0 / 255.0]);
    let mut pictures = 0;
    for (n, l) in list.iter().enumerate() {
        let t: Vec<String> = l.takes.iter().map(|t| same.get(t).unwrap_or(t).clone()).collect();
        let o = l.gives.first().context("This model is damaged")?.as_str();
        let id = |s: &str| format!("{s}@{n}");
        // what is done to the result at once
        let after = |g: &mut Graph, from: &str| -> Result<()> {
            match l.i(9, 0) {
                1 => g.node("Relu", &[from], o, &[]),
                2 => g.node("LeakyRelu", &[from], o, &[("alpha", Attr::F(l.list(10).first().copied().unwrap_or(0.0) as f32))]),
                4 => g.node("Sigmoid", &[from], o, &[]),
                k => bail!("This model uses something Gyre does not know (activation {k})"),
            }
            Ok(())
        };
        let made = if l.i(9, 0) == 0 { o.to_string() } else { id("made") };
        match l.kind.as_str() {
            "Input" if bends && pictures == 2 => {
                // how far between the two pictures, spread over a whole layer
                g.port(11, o, FLOAT, &["1", "1", "1", "1"]);
                let first = same.get("picture0").cloned().context("This model is damaged")?;
                g.whole("s0", &[0]);
                g.whole("s1", &[1]);
                g.numbers("zero", &[], &[0.0]);
                g.node("Slice", &[&first, "s0", "s1", "s1"], "one", &[]);
                g.node("Mul", &["one", "zero"], "none", &[]);
                g.node("Cast", &[o], "when", &[("to", Attr::I(small))]);
                g.node("Add", &["none", "when"], "spread", &[]);
                same.insert(o.into(), "spread".into());
            }
            "Input" => {
                g.port(11, o, UINT8, &["1", "h", "w", "3"]);
                g.node("Cast", &[o], &id("cast"), &[("to", Attr::I(small))]);
                g.node("Mul", &[&id("cast"), "k255"], &id("unit"), &[]);
                g.node("Transpose", &[&id("unit")], &id("in"), &[("perm", Attr::Is(&[0, 3, 1, 2]))]);
                same.insert(o.into(), id("in"));
                same.insert(format!("picture{pictures}"), id("in"));
                pictures += 1;
            }
            "Split" => for b in &l.gives { same.insert(b.clone(), t[0].clone()); },
            "Convolution" | "Deconvolution" | "ConvolutionDepthWise" => {
                let (many, kw, size, bias, groups) = (l.i(0, 0), l.i(1, 1), l.i(6, 0), l.i(5, 0) != 0, if l.kind == "ConvolutionDepthWise" { l.i(7, 1) } else { 1 });
                let kh = l.i(11, kw);
                let (dw, sw, pl) = (l.i(2, 1), l.i(3, 1), l.i(4, 0));
                let (dh, sh, pt) = (l.i(12, dw), l.i(13, sw), l.i(14, pl));
                let (pr, pb) = (l.i(15, pl), l.i(16, pt));
                if many <= 0 || kw * kh * many <= 0 || size % (kw * kh * many) != 0 || pl < 0 {
                    bail!("This model uses something Gyre does not know");
                }
                let from = size / (kw * kh * many);
                let mut v = w.marked(size as usize)?;
                let dims = if l.kind == "Deconvolution" {
                    // kept by what comes out; ONNX wants it by what goes in
                    let (a, b, k) = (many as usize, from as usize, (kw * kh) as usize);
                    let mut turned = vec![0f32; v.len()];
                    for i in 0..a { for j in 0..b { turned[(j * a + i) * k..][..k].copy_from_slice(&v[(i * b + j) * k..][..k]); } }
                    v = turned;
                    [from, many, kh, kw]
                } else {
                    [many, from, kh, kw]
                };
                g.numbers(&id("w"), &dims, &v);
                let mut takes = vec![t[0].clone(), id("w")];
                if bias {
                    let v = w.plain(many as usize)?;
                    g.numbers(&id("b"), &[many], &v);
                    takes.push(id("b"));
                }
                let takes: Vec<&str> = takes.iter().map(String::as_str).collect();
                g.node(if l.kind == "Deconvolution" { "ConvTranspose" } else { "Conv" }, &takes, &made, &[("kernel_shape", Attr::Is(&[kh, kw])), ("strides", Attr::Is(&[sh, sw])), ("dilations", Attr::Is(&[dh, dw])), ("pads", Attr::Is(&[pt, pl, pb, pr])), ("group", Attr::I(groups))]);
                if made != o {
                    after(&mut g, &made)?;
                }
            }
            "ReLU" if l.n(0, 0.0) == 0.0 => g.node("Relu", &[&t[0]], o, &[]),
            "ReLU" => g.node("LeakyRelu", &[&t[0]], o, &[("alpha", Attr::F(l.n(0, 0.0) as f32))]),
            "PReLU" => {
                let n = l.i(0, 1);
                let v = w.plain(n as usize)?;
                g.numbers(&id("slope"), &[n, 1, 1], &v);
                g.node("PRelu", &[&t[0], &id("slope")], o, &[]);
            }
            "Sigmoid" => g.node("Sigmoid", &[&t[0]], o, &[]),
            "Concat" => g.node("Concat", &t.iter().map(String::as_str).collect::<Vec<_>>(), o, &[("axis", Attr::I(l.i(0, 0) + 1))]),
            "PixelShuffle" => g.node("DepthToSpace", &[&t[0]], o, &[("blocksize", Attr::I(l.i(0, 1))), ("mode", Attr::S(if l.i(1, 0) == 0 { "CRD" } else { "DCR" }))]),
            "Crop" => {
                let whole = |k: i32, add: i64| -> Vec<i64> { l.list(k).iter().map(|v| if *v as i64 == -233 { i64::MAX } else { *v as i64 + add }).collect() };
                let axes = if l.list(11).is_empty() { (0..l.list(9).len() as i64).map(|a| a + 1).collect() } else { whole(11, 1) };
                if l.list(9).is_empty() || t.len() > 1 {
                    bail!("This model uses something Gyre does not know (crop)");
                }
                g.whole(&id("from"), &whole(9, 0));
                g.whole(&id("to"), &whole(10, 0));
                g.whole(&id("axes"), &axes);
                g.node("Slice", &[&t[0], &id("from"), &id("to"), &id("axes")], o, &[]);
            }
            "Interp" => {
                let (kh, kw) = (l.n(1, 1.0) as f32, l.n(2, 1.0) as f32);
                if l.i(3, 0) != 0 || l.i(4, 0) != 0 || l.i(6, 0) != 0 {
                    bail!("This model uses something Gyre does not know (size)");
                }
                g.full(&id("scales"), &[4], &[1.0, 1.0, kh, kw]);
                let how: &[(&str, Attr)] = match l.i(0, 0) {
                    1 => &[("mode", Attr::S("nearest")), ("coordinate_transformation_mode", Attr::S("asymmetric")), ("nearest_mode", Attr::S("floor"))],
                    2 => &[("mode", Attr::S("linear")), ("coordinate_transformation_mode", Attr::S("half_pixel"))],
                    3 => &[("mode", Attr::S("cubic")), ("coordinate_transformation_mode", Attr::S("half_pixel")), ("cubic_coeff_a", Attr::F(-0.75))],
                    k => bail!("This model uses something Gyre does not know (size {k})"),
                };
                g.node("Resize", &[&t[0], "", &id("scales")], o, how);
            }
            "Eltwise" if l.i(0, 0) == 1 => {
                let by = l.list(1);
                let mut sum: Option<String> = None;
                for (k, name) in t.iter().enumerate() {
                    let v = by.get(k).copied().unwrap_or(1.0);
                    let part = if v == 1.0 { name.clone() } else {
                        g.numbers(&id(&format!("by{k}_")), &[], &[v as f32]);
                        g.node("Mul", &[name, &id(&format!("by{k}_"))], &id(&format!("part{k}_")), &[]);
                        id(&format!("part{k}_"))
                    };
                    sum = Some(match sum {
                        None => part,
                        Some(s) => {
                            let to = if k + 1 == t.len() { o.to_string() } else { id(&format!("sum{k}_")) };
                            g.node("Add", &[&s, &part], &to, &[]);
                            to
                        }
                    });
                }
            }
            "BinaryOp" => {
                let other = if l.i(1, 0) != 0 {
                    g.numbers(&id("with"), &[], &[l.n(2, 0.0) as f32]);
                    id("with")
                } else {
                    t.get(1).context("This model is damaged")?.clone()
                };
                let (op, turned) = match l.i(0, 0) {
                    0 => ("Add", false),
                    1 => ("Sub", false),
                    2 => ("Mul", false),
                    3 => ("Div", false),
                    4 => ("Max", false),
                    5 => ("Min", false),
                    7 => ("Sub", true),
                    8 => ("Div", true),
                    k => bail!("This model uses something Gyre does not know (sum {k})"),
                };
                let (a, b) = if turned { (&other, &t[0]) } else { (&t[0], &other) };
                g.node(op, &[a, b], o, &[]);
            }
            "rife.Warp" => {
                // the flow says how far each point has moved, in points; this wants places from -1 to 1
                let (pic, flow) = (&t[0], &t[1]);
                let mut f = flow.clone();
                let mut p = pic.clone();
                if half {
                    g.node("Cast", &[flow], &id("ff"), &[("to", Attr::I(FLOAT))]);
                    g.node("Cast", &[pic], &id("pf"), &[("to", Attr::I(FLOAT))]);
                    (f, p) = (id("ff"), id("pf"));
                }
                g.node("Transpose", &[&f], &id("ft"), &[("perm", Attr::Is(&[0, 2, 3, 1]))]);
                g.node("Mul", &[&id("ft"), "per"], &id("fm"), &[]);
                g.node("Add", &[&id("fm"), "grid"], &id("fg"), &[]);
                let to = if half { id("bent") } else { o.to_string() };
                g.node("GridSample", &[&p, &id("fg")], &to, &[("mode", Attr::S("bilinear")), ("padding_mode", Attr::S("border")), ("align_corners", Attr::I(1))]);
                if half {
                    g.node("Cast", &[&to], o, &[("to", Attr::I(FLOAT16))]);
                }
            }
            k => bail!("This model uses something Gyre does not know ({k})"),
        }
    }
    if !w.0.is_empty() {
        bail!("The numbers of this model do not fit its plan");
    }
    let out = same.get(&out).cloned().unwrap_or(out);
    g.numbers("top", &[], &[255.0]);
    g.numbers("low", &[], &[0.0]);
    g.numbers("near", &[], &[0.5]);
    g.node("Mul", &[&out, "top"], "last1", &[]);
    g.node("Clip", &["last1", "low", "top"], "last2", &[]);
    g.node("Add", &["last2", "near"], "last3", &[]);
    g.node("Clip", &["last3", "low", "top"], "last4", &[]);
    g.node("Transpose", &["last4"], "last5", &[("perm", Attr::Is(&[0, 2, 3, 1]))]);
    g.node("Cast", &["last5"], "picture", &[("to", Attr::I(UINT8))]);
    g.port(12, "picture", UINT8, &["1", "high", "wide", "3"]);
    g.nodes.text(2, "gyre");
    let mut m = Buf::default();
    let mut set = Buf::default();
    set.text(1, "").int(2, 17);
    m.int(1, 8).text(2, "gyre").bytes(8, &set.0).bytes(7, &g.nodes.0);
    Ok(Net { bytes: m.0, deep: list.len() > 200 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_model_is_read() {
        let d = std::env::temp_dir().join(format!("gyre-onnx-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("m.param");
        std::fs::write(&p, "7767517\n4 5\nInput in 0 1 data\nSplit s 1 2 data a b\nConvolution c 1 1 a c 0=3 1=1 5=1 6=9 9=2 -23310=1,2.0e-01\nBinaryOp add 2 1 c b out 0=0\n").unwrap();
        let mut b = vec![0u8; 4];
        (0..12).for_each(|i| b.extend((i as f32).to_le_bytes()));
        std::fs::write(d.join("m.bin"), &b).unwrap();
        let n = convert(&p, false, None).unwrap();
        assert!(n.bytes.windows(9).any(|w| w == b"LeakyRelu") && !n.deep);
        // a number too many means the plan was read wrongly
        b.extend([0; 4]);
        std::fs::write(d.join("m.bin"), &b).unwrap();
        assert!(convert(&p, true, None).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
