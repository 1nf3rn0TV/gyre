//! Free programs and models Gyre can fetch when a tool needs one. Each file is checked against a fingerprint
//! written here, so what runs is what was looked at.

use crate::{net, Cx};
use anyhow::{anyhow, bail, Context, Result};
use gyre_engines::tools::{self, Tool};
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Helper {
    Ffmpeg,
    Rife,
    Upscale,
    Cutout,
    Whisper,
    Pandoc,
}

/// Something is missing that Gyre can fetch. The app turns this into a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missing(pub Helper);
impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let i = self.0.info();
        write!(f, "This needs {}, a free {} MB download", i.name, i.mb)
    }
}
impl std::error::Error for Missing {}

pub struct Info {
    pub name: &'static str,
    pub does: &'static str,
    /// What is fetched, in megabytes.
    pub mb: u32,
    pub home: &'static str,
    pub licence: &'static str,
    folder: &'static str,
    /// The file that shows it is there.
    main: &'static str,
    parts: &'static [Part],
}

enum Part {
    /// url, fingerprint, name
    File(&'static str, &'static str, &'static str),
    /// An archive that is checked whole. What ends in the first name goes to the second.
    Whole(&'static str, &'static str, &'static [(&'static str, &'static str)]),
    /// A zip of which only a few files are fetched: name inside, name here, fingerprint.
    Some(&'static str, &'static [(&'static str, &'static str, &'static str)]),
}

const X64: bool = cfg!(target_arch = "x86_64");

static FFMPEG: Info = Info {
    name: "FFmpeg",
    does: "Video, sound and moving pictures",
    mb: 32,
    home: "https://ffmpeg.org",
    licence: "GPL-3.0",
    folder: "ffmpeg",
    main: "ffmpeg.exe",
    parts: &[Part::Whole(
        "https://github.com/GyanD/codexffmpeg/releases/download/8.1.1/ffmpeg-8.1.1-essentials_build.7z",
        "23ad8969fbe701d44e6e7e2b97c5fae4a71224fc33a2560a9034e5110d029d15",
        &[("bin/ffmpeg.exe", "ffmpeg.exe"), ("bin/ffprobe.exe", "ffprobe.exe"), ("LICENSE", "LICENSE.txt")],
    )],
};
static RIFE: Info = Info {
    name: "RIFE",
    does: "Draws new frames in between, for smooth and slow motion",
    mb: 12,
    home: "https://github.com/nihui/rife-ncnn-vulkan",
    licence: "MIT",
    folder: "rife",
    main: "rife-ncnn-vulkan.exe",
    parts: &[Part::Some(
        "https://github.com/nihui/rife-ncnn-vulkan/releases/download/20221029/rife-ncnn-vulkan-20221029-windows.zip",
        &[
            ("rife-ncnn-vulkan-20221029-windows/LICENSE", "LICENSE.txt", "de18cbedb0c3b0d1eeb9ccac3988cdf69c21fa89039cd97dd8846cb68f661f81"),
            ("rife-ncnn-vulkan-20221029-windows/rife-v4.6/flownet.bin", "rife-v4.6/flownet.bin", "f334ed2260149ce0188a6dcf049844e8b0cdd912e01cbcfb63553157d2508958"),
            ("rife-ncnn-vulkan-20221029-windows/rife-v4.6/flownet.param", "rife-v4.6/flownet.param", "28df14d57a225725ee5386f52eba422488450d37c9f40800ed4f62e8ba846692"),
            ("rife-ncnn-vulkan-20221029-windows/vcomp140.dll", "vcomp140.dll", "54fe6b087528b33c2969143d811eb62f1bd49071d37de9db0745fc079764d698"),
            ("rife-ncnn-vulkan-20221029-windows/rife-ncnn-vulkan.exe", "rife-ncnn-vulkan.exe", "4b970319db2814c82b15fceed8193151560a676a9eb63f20d4877be77b98f44f"),
        ],
    )],
};
static UPSCALE: Info = Info {
    name: "Real-ESRGAN",
    does: "Makes small pictures large and sharp",
    mb: 36,
    home: "https://github.com/xinntao/Real-ESRGAN",
    licence: "BSD-3-Clause",
    folder: "upscale",
    main: "realesrgan-ncnn-vulkan.exe",
    parts: &[Part::Some(
        "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesrgan-ncnn-vulkan-20220424-windows.zip",
        &[
            ("models/realesr-animevideov3-x2.bin", "models/realesr-animevideov3-x2.bin", "548a36f9c3f4ab8da56cd3b13badf23968bee207b396dad14d04b830e5f2ab2d"),
            ("models/realesr-animevideov3-x2.param", "models/realesr-animevideov3-x2.param", "b88ff4f00ebf019a7fdac17fdd45a7fd3665d37509efc5baf2e4da2e24420a04"),
            ("models/realesrgan-x4plus.param", "models/realesrgan-x4plus.param", "35330ececcea33b6c397a72548e788d5d53becee4734c50b7fada36e89f10a86"),
            ("models/realesrgan-x4plus.bin", "models/realesrgan-x4plus.bin", "713ee713b0353afaa27976f0563a64a5043bd70b9bd8936c2e26e25ebcdbcddf"),
            ("vcomp140.dll", "vcomp140.dll", "8f72ef2e483465444b2059fc6744d6cb22cd8d8a27f6fa56befd2a42dcd0f78b"),
            ("realesrgan-ncnn-vulkan.exe", "realesrgan-ncnn-vulkan.exe", "07e49f7cbb4ede01ae4dd4c399d3a7e5846e3d2085c3128eff881e55cb7b1a0c"),
        ],
    )],
};
static CUTOUT: Info = Info {
    name: "IS-Net",
    does: "Finds what is in front of a background",
    mb: 171,
    home: "https://github.com/xuebinqin/DIS",
    licence: "Apache-2.0",
    folder: "cutout",
    main: "isnet-general-use.onnx",
    parts: &[Part::File("https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx", "60920e99c45464f2ba57bee2ad08c919a52bbf852739e96947fbb4358c0d964a", "isnet-general-use.onnx")],
};
static WHISPER: Info = Info {
    name: "Whisper",
    does: "Writes down what is said, in almost any language",
    mb: 190,
    home: "https://github.com/ggml-org/whisper.cpp",
    licence: "MIT",
    folder: "whisper",
    main: "whisper-cli.exe",
    parts: &[
        Part::File("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin", "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb", "ggml-small-q5_1.bin"),
        if X64 {
            Part::Whole("https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip", "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b", WHISPER_FILES)
        } else {
            Part::Whole("https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-arm64.zip", "4e522946827dcbc517d3cd7ee8d6cfe760e8143076924ac8513622694aa3ccfd", WHISPER_FILES)
        },
    ],
};
/// `*` takes every file of that kind.
const WHISPER_FILES: &[(&str, &str)] = &[("*.dll", ""), ("whisper-cli.exe", "whisper-cli.exe")];
static PANDOC: Info = Info {
    name: "Pandoc",
    does: "Rare kinds of documents",
    mb: 44,
    home: "https://pandoc.org",
    licence: "GPL-2.0",
    folder: "pandoc",
    main: "pandoc.exe",
    parts: &[Part::Whole(
        "https://github.com/jgm/pandoc/releases/download/3.15/pandoc-3.15-windows-x86_64.zip",
        "e2a4ef90759932b574f4e4afcf624b7f8b9b14cbba8744e86266a9096d351247",
        &[("COPYRIGHT.txt", "COPYRIGHT.txt"), ("pandoc.exe", "pandoc.exe")],
    )],
};

impl Helper {
    pub const ALL: [Helper; 6] = [Helper::Ffmpeg, Helper::Rife, Helper::Upscale, Helper::Cutout, Helper::Whisper, Helper::Pandoc];

    pub fn info(self) -> &'static Info {
        match self {
            Helper::Ffmpeg => &FFMPEG,
            Helper::Rife => &RIFE,
            Helper::Upscale => &UPSCALE,
            Helper::Cutout => &CUTOUT,
            Helper::Whisper => &WHISPER,
            Helper::Pandoc => &PANDOC,
        }
    }
}

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Say where fetched programs live. Call this before anything else.
pub fn set_dir(d: PathBuf) {
    tools::also_look_in(d.join(FFMPEG.folder));
    let _ = DIR.set(d);
}

pub fn dir() -> PathBuf {
    DIR.get_or_init(|| {
        let d = std::env::var_os("GYRE_HELPERS").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("Gyre").join("helpers"));
        tools::also_look_in(d.join(FFMPEG.folder));
        d
    })
    .clone()
}

/// The folder of a helper, whether it is there or not.
pub fn folder(h: Helper) -> PathBuf {
    dir().join(h.info().folder)
}

/// The main file of a helper, when it is there.
pub fn path(h: Helper) -> Option<PathBuf> {
    let own = folder(h).join(h.info().main);
    match h {
        Helper::Ffmpeg => tools::find(Tool::Ffmpeg).filter(|_| tools::find(Tool::Ffprobe).is_some()),
        Helper::Pandoc if !own.is_file() => std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("pandoc.exe")).find(|p| p.is_file()),
        _ => own.is_file().then_some(own),
    }
}

pub fn need(h: Helper) -> Result<PathBuf> {
    path(h).ok_or_else(|| anyhow!(Missing(h)))
}

/// Whether Gyre fetched it, and so may take it away again.
pub fn fetched(h: Helper) -> bool {
    folder(h).join(h.info().main).is_file()
}

pub fn remove(h: Helper) -> Result<()> {
    let f = folder(h);
    if f.exists() {
        std::fs::remove_dir_all(f)?;
    }
    tools::look_again();
    Ok(())
}

/// Fetch a helper. It is only there once every file is right.
pub fn fetch(h: Helper, cx: Cx) -> Result<()> {
    let i = h.info();
    let dst = folder(h);
    let work = dir().join(format!("{}.new", i.folder));
    std::fs::create_dir_all(&work)?;
    let n = i.parts.len() as f32;
    for (k, p) in i.parts.iter().enumerate() {
        let say = |f: f32| (cx.say)((k as f32 + f) / n);
        let cx = Cx { say: &say, cancel: cx.cancel };
        match p {
            Part::File(url, sha, name) => {
                let to = work.join(name);
                if !to.is_file() {
                    net::download(url, &to, sha, cx)?;
                }
            }
            Part::Whole(url, sha, pick) => {
                let pack = work.join(if url.ends_with(".7z") { "pack.7z" } else { "pack.zip" });
                net::download(url, &pack, sha, cx)?;
                unpack(&pack, &work, pick)?;
                std::fs::remove_file(&pack)?;
            }
            Part::Some(url, list) => some(url, list, &work, cx)?,
        }
    }
    if dst.exists() {
        std::fs::remove_dir_all(&dst)?;
    }
    std::fs::rename(&work, &dst)?;
    tools::look_again();
    path(h).map(|_| ()).ok_or_else(|| anyhow!("{} did not arrive whole", i.name))
}

/// Where an entry of an archive goes, if it is wanted.
fn wanted(name: &str, pick: &[(&str, &str)]) -> Option<String> {
    let name = name.replace('\\', "/");
    pick.iter().find_map(|(from, to)| match from.strip_prefix('*') {
        Some(end) => name.ends_with(end).then(|| name.rsplit('/').next().unwrap_or(&name).to_string()),
        None => (name == *from || name.ends_with(&format!("/{from}"))).then(|| to.to_string()),
    })
}

fn unpack(pack: &std::path::Path, dst: &std::path::Path, pick: &[(&str, &str)]) -> Result<()> {
    let put = |name: String, r: &mut dyn Read| -> Result<()> {
        let to = dst.join(name);
        std::fs::create_dir_all(to.parent().context("no folder")?)?;
        std::io::copy(r, &mut std::fs::File::create(to)?)?;
        Ok(())
    };
    if pack.extension().is_some_and(|e| e == "7z") {
        let mut r = sevenz_rust2::ArchiveReader::open(pack, sevenz_rust2::Password::empty())?;
        r.for_each_entries(|e, r| {
            match wanted(e.name(), pick).filter(|_| !e.is_directory()) {
                Some(n) => put(n, r).map_err(|e| std::io::Error::other(e.to_string()))?,
                None => { std::io::copy(r, &mut std::io::sink())?; }
            }
            Ok(true)
        })?;
        return Ok(());
    }
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack)?)?;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let name = f.name()?.to_string();
        if let Some(n) = wanted(&name, pick) {
            put(n, &mut f)?;
        }
    }
    Ok(())
}

/// Fetch a few files out of a large zip without fetching the rest.
fn some(url: &str, list: &[(&str, &str, &str)], dst: &std::path::Path, cx: Cx) -> Result<()> {
    let u16 = |b: &[u8], i: usize| b.get(i..i + 2).map_or(0, |v| u16::from_le_bytes([v[0], v[1]]) as u64);
    let u32 = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0, |v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as u64);
    let (_, size) = net::part(url, 0, 0)?;
    let (tail, _) = net::part(url, size.saturating_sub(65_557), size - 1)?;
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06").context("This is not a zip file")?;
    let (n, at) = (u32(&tail, end + 12), u32(&tail, end + 16));
    if n == 0 || n > 8 << 20 {
        bail!("This zip file is not as expected");
    }
    let (index, _) = net::part(url, at, at + n - 1)?;
    let mut found = Vec::new();
    let mut i = 0;
    while index.get(i..i + 4) == Some(b"PK\x01\x02") {
        let (nl, xl, cl) = (u16(&index, i + 28) as usize, u16(&index, i + 30) as usize, u16(&index, i + 32) as usize);
        let name = String::from_utf8_lossy(index.get(i + 46..i + 46 + nl).unwrap_or_default()).into_owned();
        if let Some(l) = list.iter().find(|l| l.0 == name) {
            found.push((l, u16(&index, i + 10), u32(&index, i + 20), u32(&index, i + 24), u32(&index, i + 42)));
        }
        i += 46 + nl + xl + cl;
    }
    if found.len() != list.len() {
        bail!("This zip file is not as expected");
    }
    let all: u64 = found.iter().map(|f| f.2).sum();
    let mut done = 0u64;
    for ((_, to, sha), how, packed, plain, at) in found {
        let to = dst.join(to);
        if to.is_file() && net::hash_file(&to)? == *sha {
            done += packed;
            continue;
        }
        let (head, _) = net::part(url, at, at + 29)?;
        let start = at + 30 + u16(&head, 26) + u16(&head, 28);
        let mut data = Vec::with_capacity(packed as usize);
        while (data.len() as u64) < packed {
            cx.go_on()?;
            let from = start + data.len() as u64;
            let upto = (from + (4 << 20)).min(start + packed) - 1;
            data.extend(net::part(url, from, upto)?.0);
            (cx.say)((done + data.len() as u64) as f32 / all as f32);
        }
        done += packed;
        let mut out = Vec::with_capacity(plain as usize);
        match how {
            0 => out = data,
            8 => { flate2::read::DeflateDecoder::new(&data[..]).take(plain + 1).read_to_end(&mut out)?; }
            _ => bail!("This zip file is not as expected"),
        }
        if net::hash(&out) != *sha {
            bail!("The download did not arrive as it should. Nothing was kept.");
        }
        std::fs::create_dir_all(to.parent().context("no folder")?)?;
        std::fs::write(to, out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_files_are_picked() {
        let p = &[("*.dll", ""), ("bin/ffmpeg.exe", "ffmpeg.exe")];
        assert_eq!(wanted("Release/ggml.dll", p).as_deref(), Some("ggml.dll"));
        assert_eq!(wanted("ffmpeg-8/bin/ffmpeg.exe", p).as_deref(), Some("ffmpeg.exe"));
        assert_eq!(wanted("ffmpeg-8/doc/ffmpeg.exe.html", p), None);
    }

    #[test]
    fn what_is_missing_can_be_told_apart() {
        let e = anyhow!(Missing(Helper::Rife)).context("smooth");
        assert_eq!(e.downcast_ref::<Missing>(), Some(&Missing(Helper::Rife)));
        for h in Helper::ALL {
            assert!(h.info().parts.iter().all(|p| match p { Part::File(_, s, _) | Part::Whole(_, s, _) => s.len() == 64, Part::Some(_, l) => l.iter().all(|f| f.2.len() == 64) }));
        }
    }

    /// `GYRE_HELPERS=somewhere cargo test -p gyre-tools fetch_all -- --ignored` fetches every helper for real.
    #[test]
    #[ignore]
    fn fetch_all() {
        let only = std::env::var("ONLY").unwrap_or_default();
        for h in Helper::ALL {
            if only.is_empty() || only == h.info().name {
                fetch(h, crate::tests::cx()).unwrap_or_else(|e| panic!("{}: {e:#}", h.info().name));
            }
        }
    }
}
