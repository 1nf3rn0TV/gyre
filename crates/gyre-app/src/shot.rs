//! Commands for people who make skins, and for testing: draw a wheel to a picture, or check a skin.

use crate::gpu::{Behind, Canvas, Gpu};
use crate::look::{draw, Dressed, Look};
use crate::text::Text;
use crate::{compile, store};
use anyhow::{anyhow, Context, Result};
use gyre_skin::{Kind, Skin, Value};
use gyre_wheel::{Phase, Wheel};

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// A skin by id, or by the folder it is in.
pub fn find(name: &str) -> Result<Skin> {
    if let Some(e) = store::all_skins().into_iter().find(|e| e.skin.id == name) {
        return Ok(e.skin);
    }
    store::read_skin(std::path::Path::new(name)).with_context(|| format!("no skin called {name}"))
}

pub fn set(skin: &mut Skin, pair: &str) -> Result<()> {
    let (name, v) = pair.split_once('=').context("write --var name=value")?;
    let kind = skin.var(name).with_context(|| format!("no setting called {name}"))?.kind.clone();
    let value = match kind {
        Kind::Color => gyre_skin::parse_hex(v).map(Value::Color),
        Kind::Number { .. } => v.parse().ok().map(Value::Number),
        Kind::Toggle => v.parse().ok().map(Value::Toggle),
        Kind::Choice(l) => l.iter().position(|o| o == v).map(Value::Choice),
        Kind::Font => Some(Value::Font(v.into())),
    };
    skin.set(name, value.with_context(|| format!("{v} does not fit {name}"))?);
    Ok(())
}

pub fn dress(gpu: &Gpu, skin: Skin) -> Result<Dressed> {
    let ps = gpu.program(&compile::code(&skin)?)?;
    Ok(Dressed { skin, ps })
}

/// A test runner can't serve --compile-skin. Compile just this trusted, built-in
/// skin here so the UI tests also work on machines with an empty shader cache.
#[cfg(test)]
pub fn test_dress(gpu: &Gpu) -> Result<Dressed> {
    let skin = gyre_skin::built_in().remove(0);
    let h = gyre_skin::to_hlsl(&skin)?;
    let ps = gpu.program(&crate::gpu::compile(&h.source, &h.entry, "ps_5_0")?)?;
    Ok(Dressed { skin, ps })
}

/// `gyre --shot out.png --skin id --wheel "JPG,PNG" --pointer 0.4,0.6 --open 1 --time 20 --side 760 --desktop picture.png`
pub fn shot(args: &[String]) -> Result<()> {
    let out = args.first().context("where should the picture go?")?;
    let gpu = Gpu::new()?;
    let text = Text::new()?;
    let mut skin = find(arg(args, "--skin").unwrap_or("spiral-glass"))?;
    for (i, a) in args.iter().enumerate() {
        if a == "--var" {
            set(&mut skin, args.get(i + 1).context("--var needs a value")?)?;
        }
    }
    let labels: Vec<String> = arg(args, "--wheel").unwrap_or("JPG,PNG,WebP,AVIF,PDF,GIF,ICO,TIFF").split(',').map(String::from).collect();
    let num = |n: &str, d: f32| arg(args, n).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (px, py) = arg(args, "--pointer").and_then(|p| p.split_once(',')).map_or((0.55, 0.5), |(x, y)| (x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
    let side = num("--side", 760.0) as u32;
    let mut w = Wheel::new(labels.len(), skin.shape.twist);
    w.still = true;
    // --more 2:Left/Right/Half gives slice 2 an outer ring
    let more: Option<(usize, Vec<String>)> = arg(args, "--more").and_then(|m| m.split_once(':')).and_then(|(i, l)| Some((i.parse().ok()?, l.split('/').map(String::from).collect())));
    if let Some((i, l)) = &more {
        w.subs[(*i).min(11)] = l.len();
        let a = *i as f32 / labels.len() as f32 * std::f32::consts::TAU;
        w.step(0.01, a.sin() * 0.7, a.cos() * 0.7);
    }
    w.step(0.01, px, py);
    if let Some(p) = arg(args, "--progress").and_then(|p| p.parse().ok()) {
        w.goal = p;
        w.begin(Phase::Working);
        w.step(0.01, px, py);
    }
    w.open.x = num("--open", 1.0);
    if args.iter().any(|a| a == "--lit") {
        w.heat.iter_mut().for_each(|h| h.x = 1.0);
    }
    let page = args.iter().any(|a| a == "--page");
    let picture = match arg(args, "--desktop") {
        Some(p) => {
            let i = image::open(p)?.resize_to_fill(side, side, image::imageops::FilterType::Triangle).to_rgba8();
            let bgra: Vec<u8> = i.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            Some((gpu.picture(&bgra, side, side)?, bgra))
        }
        None => None,
    };
    let dressed = dress(&gpu, skin)?;
    let tex = gpu.texture(side, side)?;
    let c = Canvas::on(&gpu, &tex)?;
    gpu.clear(&c, [0.0; 4]);
    let centre = arg(args, "--centre").unwrap_or("IMG_2041,to WebP");
    let windows: Vec<bool> = arg(args, "--window").map_or_else(Vec::new, |v| (0..12).map(|i| v.split(',').any(|n| n.parse() == Ok(i))).collect());
    let far = side as f32;
    draw(&gpu, &text, &c, &Look {
        dress: &dressed,
        wheel: &w,
        labels: &labels,
        ring: more.as_ref().map_or(&[], |m| &m.1),
        opens: if more.is_some() { (&[], &windows) } else { (&windows, &[]) },
        page: Some((0, 3)),
        centre: centre.split_once(',').unwrap_or((centre, "")),
        at: (side as f32 / 2.0, side as f32 / 2.0),
        radius: num("--radius", side as f32 / 2.0 / 1.55),
        time: num("--time", 20.0),
        behind: if page { Behind::Ground { reveal: far } } else { Behind::Desktop },
        picture: picture.as_ref().map(|p| &p.0),
        only: None,
    })?;
    // --names "Convert,Tools,Actions:1" draws the row under the wheel
    if let Some((l, on)) = arg(args, "--names").and_then(|n| n.split_once(':')) {
        let names: Vec<String> = l.split(',').map(String::from).collect();
        unsafe {
            gpu.d2d.SetTarget(&c.bitmap);
            gpu.d2d.BeginDraw();
            let p = crate::ui::pen(&gpu, &text, 1.0);
            let mut ui = crate::ui::Ui::new(1.0);
            ui.tone = crate::ui::Tone::of(&dressed.skin);
            crate::look::names(&p, &mut ui, &dressed.skin.page, &names, on.parse().unwrap_or(0), (far / 2.0, far / 2.0 + num("--radius", far / 2.0 / 1.55) * 1.8), 1.0);
            gpu.d2d.EndDraw(None, None)?;
            gpu.d2d.SetTarget(None);
        }
    }
    let (mut px, w, h) = gpu.read(&tex)?;
    match &picture {
        // put the wheel over the desktop the way Windows does it
        Some((_, under)) => px.chunks_exact_mut(4).zip(under.chunks_exact(4)).for_each(|(p, u)| {
            let a = p[3] as u32;
            for i in 0..3 {
                p[i] = (p[i] as u32 + u[2 - i] as u32 * (255 - a) / 255).min(255) as u8;
            }
            p[3] = 255;
        }),
        // picture files want colour that was not multiplied by alpha
        None => px.chunks_exact_mut(4).for_each(|p| {
            let a = p[3].max(1) as u32;
            for i in 0..3 {
                p[i] = (p[i] as u32 * 255 / a).min(255) as u8;
            }
        }),
    }
    image::save_buffer(out, &px, w, h, image::ColorType::Rgba8)?;
    Ok(())
}

/// How a skin looks on its own page, with the pointer on one slice.
pub fn portrait(gpu: &Gpu, skin: Skin, (w, h): (u32, u32)) -> Result<image::RgbImage> {
    let text = Text::new()?;
    let labels: Vec<String> = "JPG,PNG,WebP,AVIF,PDF,GIF,ICO,TIFF".split(',').map(String::from).collect();
    let mut wheel = Wheel::new(labels.len(), skin.shape.twist);
    wheel.still = true;
    // every size of wheel fits the picture, with what some skins have around it
    let radius = h as f32 / 2.0 / 1.42 * (skin.number("size") / 212.0).clamp(0.8, 1.12);
    wheel.step(0.01, 0.55, 0.45);
    wheel.open.x = 1.0;
    let dressed = dress(gpu, skin)?;
    let tex = gpu.texture(w, h)?;
    let c = Canvas::on(gpu, &tex)?;
    gpu.clear(&c, [0.0, 0.0, 0.0, 1.0]);
    draw(gpu, &text, &c, &Look {
        dress: &dressed, wheel: &wheel, labels: &labels, ring: &[], opens: (&[], &[]), page: None, centre: ("IMG_2041", "to PNG"),
        at: (w as f32 / 2.0, h as f32 / 2.0), radius, time: 23.0, behind: Behind::Ground { reveal: (w + h) as f32 }, picture: None, only: None,
    })?;
    let (px, w, h) = gpu.read(&tex)?;
    image::RgbImage::from_raw(w, h, px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect()).context("no picture")
}

/// `gyre --pack skin.txt workshop`: a skin somebody sent becomes a folder for the workshop, with a picture. Says what
/// is wrong when it cannot be published. A folder in place of the text renews its picture.
pub fn pack(args: &[String]) -> Result<()> {
    let from = std::path::Path::new(args.first().context("which skin?")?);
    let to = std::path::Path::new(args.get(1).context("into which folder?")?);
    let skin = if from.is_dir() { store::read_skin(from)? } else { Skin::from_text(&std::fs::read_to_string(from)?)? };
    for (what, t, most) in [("author", &skin.author, 40), ("about", &skin.about, 160), ("license", &skin.license, 60), ("name", &skin.name, 32)] {
        if t.trim().is_empty() { anyhow::bail!("Write a line for {what} in the [skin] part"); }
        if t.chars().count() > most { anyhow::bail!("{what} is longer than {most} letters"); }
    }
    if skin.to_text().len() > 64 << 10 { anyhow::bail!("The skin is larger than 64 KB"); }
    if gyre_skin::built_in().iter().any(|b| b.id == skin.id) { anyhow::bail!("{} is the name of a skin that comes with Gyre", skin.name); }
    let gpu = Gpu::new()?;
    let picture = portrait(&gpu, skin.clone(), (1920, 1200))?;
    // drawn twice as large, so edges are clean
    let small = image::imageops::resize(&picture, 960, 600, image::imageops::FilterType::Lanczos3);
    let dir = to.join(&skin.id);
    store::write(&dir.join("skin.toml"), &format!("{}\n", skin.settings.trim_end()))?;
    store::write(&dir.join("wheel.glsl"), &format!("{}\n", skin.glsl.trim()))?;
    let mut out = std::fs::File::create(dir.join("preview.jpg"))?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 86).encode_image(&small)?;
    println!("{}", serde_json::json!({"id": skin.id, "name": skin.name, "author": skin.author, "about": skin.about, "license": skin.license}));
    Ok(())
}

/// `gyre --portraits folder`: a picture of every skin that comes with Gyre, for the website.
pub fn portraits(args: &[String]) -> Result<()> {
    let to = std::path::Path::new(args.first().context("into which folder?")?);
    std::fs::create_dir_all(to)?;
    let gpu = Gpu::new()?;
    for skin in gyre_skin::built_in() {
        let file = to.join(format!("{}.png", skin.id));
        portrait(&gpu, skin, (1440, 900))?.save(file)?;
    }
    Ok(())
}

/// `gyre --check folder`: does this skin work, and how fast is it?
pub fn check(args: &[String]) -> Result<()> {
    let gpu = Gpu::new()?;
    let names: Vec<String> = if args.is_empty() { store::all_skins().into_iter().map(|e| e.skin.id).collect() } else { args.to_vec() };
    let mut bad = 0;
    for n in names {
        match find(&n).and_then(|s| dress(&gpu, s)).and_then(|d| Ok((gpu.cost(&d.skin, &d.ps)?, d))) {
            Ok((ms, d)) => println!("{}: works, {ms:.2} ms for a million pixels", d.skin.name),
            Err(e) => {
                bad += 1;
                println!("{n}: {e:#}");
            }
        }
    }
    if bad > 0 { Err(anyhow!("{bad} did not work")) } else { Ok(()) }
}

/// `gyre --shot-studio out.png --skin id --settings --desktop-on --open accent --note text --size 1240x800`
pub fn studio(args: &[String]) -> Result<()> {
    use crate::studio::{Pose, Studio};
    let out = args.first().context("where should the picture go?")?;
    let gpu = Gpu::new()?;
    let text = Text::new()?;
    crate::devices::STILL.store(std::env::var_os("GYRE_LIVE").is_none(), std::sync::atomic::Ordering::Relaxed);
    let mut settings = store::Settings::load();
    let mut worn = crate::app::wear(&gpu, &mut settings)?;
    let pair = |s: &str, by: char| s.split_once(by).and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)));
    let has = |n: &str| args.iter().any(|a| a == n);
    if let Some(l) = arg(args, "--language") {
        crate::words::choose(l);
    }
    let size = arg(args, "--size").and_then(|s| pair(s, 'x')).unwrap_or((1240.0, 800.0));
    let mut s = Studio::new(&gpu, &text, &settings, &worn, false, Some(size))?;
    let px = s.pose(&gpu, &text, &mut settings, &mut worn, &Pose {
        skin: arg(args, "--skin").unwrap_or("spiral-glass").into(),
        tab: if has("--settings") { crate::studio::TABS.len() - 1 } else { arg(args, "--tab").and_then(|t| crate::studio::TABS.iter().position(|n| n.eq_ignore_ascii_case(t))).unwrap_or(0) },
        kind: arg(args, "--kind").and_then(|v| v.parse().ok()).unwrap_or(0),
        welcome: arg(args, "--welcome").and_then(|v| v.parse().ok()),
        tour: has("--tour"),
        group: arg(args, "--group").map(String::from),
        hands: arg(args, "--do").map(|d| hands(d, 1.0)).transpose()?.unwrap_or_default(),
        desktop: has("--desktop-on"),
        open: arg(args, "--open").map(String::from),
        note: arg(args, "--note").map(String::from),
        fix: has("--fix"),
        pointer: arg(args, "--pointer").and_then(|p| pair(p, ',')).unwrap_or((-1.0, -1.0)),
        scroll: arg(args, "--scroll").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        moving: has("--moving"),
        press: false,
        frames: arg(args, "--frames").and_then(|v| v.parse().ok()).unwrap_or(3),
        count: has("--time"),
    })?;
    let (w, h) = s.surface.size;
    image::save_buffer(out, &px, w, h, image::ColorType::Rgba8)?;
    Ok(())
}

/// `click 100,200; drag 1,2 3,4; type hello; key 13; turn -3`: what the hand does, and at which frame. Each takes twelve.
fn hands(d: &str, k: f32) -> Result<Vec<(usize, crate::ui::Heard)>> {
    use crate::ui::Heard;
    let pair = |s: &str| s.split_once(',').and_then(|(a, b)| Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?)));
    let go = |p: (f32, f32)| Heard::Move((p.0 * k) as i32, (p.1 * k) as i32);
    let (mut out, mut late) = (vec![], 0);
    for (n, step) in d.split(';').map(str::trim).enumerate().filter(|s| !s.1.is_empty()) {
        let (what, with) = step.split_once(' ').unwrap_or((step, ""));
        let t = n * 12 + late;
        match what {
            "click" => {
                if let Some(p) = pair(with) { out.push((t, go(p))); }
                out.extend([(t, Heard::Down), (t + 3, Heard::Up)]);
            }
            "move" => out.extend(pair(with).map(|p| (t, go(p)))),
            "drag" => {
                let (a, b) = with.split_once(' ').unwrap_or((with, with));
                let (a, b) = pair(a).zip(pair(b)).context("drag a,b c,d")?;
                for n in 0..=9 {
                    let f = (n as f32 / 8.0).min(1.0);
                    out.push((t + n, go((a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f))));
                    if n == 0 { out.push((t, Heard::Down)) } else if n == 9 { out.push((t + n, Heard::Up)) }
                }
            }
            "type" => out.extend(with.chars().map(|c| (t, Heard::Char(c)))),
            "key" => out.push((t, Heard::Key(with.parse()?))),
            // so many frames later
            "wait" => late += with.parse::<usize>()?,
            "turn" => out.push((t, Heard::Turn(with.parse()?))),
            w => anyhow::bail!("the hand does not know how to {w}"),
        }
    }
    Ok(out)
}

/// `gyre --shot-panel out.png facts a.jpg b.mp4 --point 0.5,0.3 --frames 40`: a picture of one of the windows, without showing it.
pub fn panel(args: &[String]) -> Result<()> {
    use crate::ui::{Heard, Panel};
    let (out, name) = (args.first().context("where should the picture go?")?, args.get(1).context("which window?")?);
    let files: Vec<std::path::PathBuf> = args[2..].iter().take_while(|a| !a.starts_with("--")).map(|a| std::path::absolute(a).unwrap_or_else(|_| a.into())).collect();
    crate::devices::STILL.store(std::env::var_os("GYRE_LIVE").is_none(), std::sync::atomic::Ordering::Relaxed);
    let _com = crate::shell::Com::new();
    let (gpu, text) = (Gpu::new()?, Text::new()?);
    let mut settings = store::Settings::load();
    if let Some(s) = arg(args, "--skin") {
        settings.skin = s.into();
    }
    if let Some(l) = arg(args, "--language") {
        crate::words::choose(l);
    }
    let dress = crate::app::wear(&gpu, &mut settings)?;
    let recipe = arg(args, "--recipe").unwrap_or("stamp text \"?text:Words across every page\"");
    let slice = gyre_tools::menu::Slice { label: arg(args, "--label").unwrap_or("Stamp").into(), recipe: recipe.into(), ..Default::default() };
    let mut p: Box<dyn Panel> = match name.as_str() {
        "ask" => Box::new(crate::ask::Ask::new(&gpu, gyre_tools::recipe::Recipe::parse(recipe)?, &slice, files)?),
        "rename" => Box::new(crate::rename::Rename::new(&gpu, files)?),
        "info" => Box::new(crate::tagger::Tagger::new(&gpu, files, &slice, Default::default())?),
        "facts" => Box::new(crate::facts::Facts::new(&gpu, files)?),
        "collage" => Box::new(crate::collage::Collage::new(&gpu, files, &slice, Default::default())?),
        "order" => Box::new(crate::order::Order::new(&gpu, files, &slice, Default::default())?),
        "pages" => Box::new(crate::pages::Pages::new(&gpu, files, &slice, Default::default())?),
        "timeline" => Box::new(crate::timeline::Timeline::new(&gpu, files, arg(args, "--tool").unwrap_or("trim"), &slice, Default::default())?),
        "edit" => Box::new(crate::editor::Editor::new(&gpu, files, arg(args, "--tool").unwrap_or("crop"), &slice, Default::default())?),
        "note" => Box::new(crate::sticky::Sticky::new(&gpu, files.into_iter().next())?),
        "codes" => Box::new(crate::codes::Codes::new(&gpu, args[2..].iter().take_while(|a| !a.starts_with("--")).map(|a| a.replace("|", "\n")).collect())?),
        "float" => Box::new(crate::float::Float::new(&gpu, crate::float::Source::of(files.into_iter().next().context("which file?")?), None)?),
        "floatmenu" => Box::new(crate::float::Menu::sample(&gpu)?),
        "formats" => Box::new(crate::formats::Formats::new(&gpu, files)?),
        "phone" => Box::new(crate::phone::Phone::new(&gpu, files)?),
        "shelf" => { let mut s = crate::shelf::Shelf::new(&gpu, false)?; s.add(files); Box::new(s) }
        // `gyre --shot-panel out.png news note.md`
        "news" => {
            use crate::notes::Note;
            let read = |v: &str, d: &str| -> Result<Note> { Ok(Note::read(v, true, d, &std::fs::read_to_string(files.first().context("which note?")?)?)) };
            let old = |v: &str, d: &str| Note { id: v.into(), title: format!("Gyre {v}"), text: String::new(), picture: String::new(), button: None, ..read(v, d).unwrap_or_default() };
            Box::new(crate::news::News::new(&gpu, crate::news::Of::These(vec![read("0.2.0", "27 December 2026")?], vec![old("0.1.0", "26 December 2026")]), false)?)
        }
        "give" => Box::new(crate::give::Give::new(&gpu, crate::give::What::Files(files), None)?),
        // the words of a file
        "words" => Box::new(crate::give::Give::new(&gpu, crate::give::What::Words(std::fs::read_to_string(&files[0])?), arg(args, "--to").map(|n| ("1".into(), n.to_string())))?),
        "take" => {
            let p = crate::devices::engine()?.parcels().into_iter().find(|p| p.wants()).context("nobody wants to send anything")?;
            Box::new(crate::give::Take::new(&gpu, p)?)
        }
        "letin" => {
            let c = crate::devices::joins(&*crate::devices::engine()?).into_iter().next().context("nobody waits. GYRE_JOINS=1 makes somebody up")?;
            Box::new(crate::give::LetIn::new(&gpu, c)?)
        }
        "leave" => Box::new(crate::leave::Leave::sample(&gpu, arg(args, "--page").unwrap_or(""))?),
        "setup" => Box::new(crate::installer::Installer::sample(&gpu, arg(args, "--page").unwrap_or("start"))?),
        n => anyhow::bail!("there is no window called {n}"),
    };
    let pair = |s: &str| s.split_once(',').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)));
    if let Some((w, h)) = arg(args, "--inside").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse::<i32>().ok()?, h.parse::<i32>().ok()?))) {
        unsafe { windows::Win32::UI::WindowsAndMessaging::SetWindowPos(p.win().hwnd, None, 0, 0, w + 16, h + 39, windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE)? };
    }
    let least = arg(args, "--frames").and_then(|v| v.parse().ok()).unwrap_or(40);
    let start = std::time::Instant::now();
    // let it read its files first
    while start.elapsed().as_secs() < 12 {
        p.frame(&gpu, &text, &dress)?;
        if !p.win().lively { break; }
        std::thread::sleep(std::time::Duration::from_millis(9));
    }
    let mut took: Vec<f32> = vec![];
    for i in 0.. {
        let k = p.win().ui.scale;
        let steps = arg(args, "--do").map_or(0, |d| d.split(';').count() * 12);
        if let Some((x, y)) = arg(args, "--point").and_then(pair).filter(|_| i >= steps) {
            p.win().hear(Heard::Move((x * k) as i32, (y * k) as i32));
        }
        if let Some(d) = arg(args, "--do") {
            for h in hands(d, k)?.into_iter().filter(|h| h.0 == i) {
                p.win().hear(h.1);
            }
        }
        let t = std::time::Instant::now();
        p.frame(&gpu, &text, &dress)?;
        // `--time` says how long the pictures took
        if i > steps + 8 && arg(args, "--time").is_some() { took.push(t.elapsed().as_secs_f32() * 1000.0); }
        if (i > least + steps && !p.win().lively) || i > least + steps + 200 || start.elapsed().as_secs() > 25 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(9));
    }
    took.sort_by(f32::total_cmp);
    if !took.is_empty() { println!("{name}: {} pictures, {:.2} ms in the middle, {:.2} ms for the slowest of twenty", took.len(), took[took.len() / 2], took[took.len() * 19 / 20]); }
    let tex = p.win().surface.texture()?;
    let (mut px, w, h) = gpu.read(&tex)?;
    // see-through windows over a plain gray
    px.chunks_exact_mut(4).for_each(|p| { let a = p[3] as u32; (0..3).for_each(|i| p[i] = (p[i] as u32 + 120 * (255 - a) / 255).min(255) as u8); p[3] = 255; });
    image::save_buffer(out, &px, w, h, image::ColorType::Rgba8)?;
    Ok(())
}
