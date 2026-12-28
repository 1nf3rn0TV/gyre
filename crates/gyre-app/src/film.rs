//! Previews for the README and the website. A script on standard input says what happens, one step a line, and
//! every `frame` line writes one finished picture (RGBA) to standard output, 1/60 s after the one before.
//! The wheel and the studio are drawn by the same code as in the app. See `tools/previews.py`.

use crate::gpu::{Behind, Canvas, Gpu};
use crate::look::{draw, Dressed, Look};
use crate::studio::Studio;
use crate::ui::Heard;
use crate::text::Text;
use crate::{shot, store};
use anyhow::{Context, Result};
use gyre_wheel::{Phase, Wheel};
use std::collections::HashMap;
use std::io::{BufRead, Write};

const STEP: f32 = 1.0 / 60.0;

fn size(args: &[String]) -> Result<(u32, u32)> {
    let (w, h) = args.first().and_then(|a| a.split_once('x')).context("write the size as 1280x720")?;
    Ok((w.parse()?, h.parse()?))
}

fn pair(s: &str) -> Result<(f32, f32)> {
    let (a, b) = s.split_once(' ').context("two numbers are needed")?;
    Ok((a.trim().parse()?, b.trim().parse()?))
}

fn lines() -> impl Iterator<Item = String> {
    std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty())
}

/// `gyre --film 1280x720 < script`
pub fn wheel(args: &[String]) -> Result<()> {
    let (w, h) = size(args)?;
    let (gpu, text) = (Gpu::new()?, Text::new()?);
    let tex = gpu.texture(w, h)?;
    let c = Canvas::on(&gpu, &tex)?;
    let mut dressed: HashMap<String, Dressed> = HashMap::new();
    let (mut skin, mut picture) = (String::new(), None);
    let mut more: HashMap<usize, Vec<String>> = HashMap::new();
    let (mut wheel, mut labels, mut centre) = (Wheel::new(8, 0.0), vec![], (String::new(), String::new()));
    let (mut at, mut radius, mut point, mut time) = ((0.0, 0.0), 210.0, (0.0, 0.0), 6.0);
    wheel.begin(Phase::Closing); // nothing is open yet
    let mut out = std::io::stdout().lock();
    for l in lines() {
        let (what, rest) = l.split_once(' ').unwrap_or((&l, ""));
        match what {
            "skin" => {
                if !dressed.contains_key(rest) {
                    dressed.insert(rest.into(), shot::dress(&gpu, shot::find(rest)?)?);
                }
                skin = rest.into();
            }
            "set" => shot::set(&mut dressed.get_mut(&skin).context("name a skin first")?.skin, rest)?,
            "desktop" => {
                let i = image::open(rest)?.resize_to_fill(w, h, image::imageops::FilterType::Lanczos3).to_rgba8();
                let bgra: Vec<u8> = i.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                picture = Some(gpu.picture(&bgra, w, h)?);
            }
            "page" => picture = None,
            "open" => {
                labels = rest.split(',').map(String::from).collect();
                wheel = Wheel::new(labels.len(), dressed.get(&skin).context("name a skin first")?.skin.shape.twist);
                more.clear();
            }
            "turn" => {
                labels = rest.split(',').map(String::from).collect();
                wheel.switch(labels.len());
                more.clear();
            }
            // `more 2 Right/Left` gives slice 2 an outer ring
            "more" => {
                let (i, l) = rest.split_once(' ').context("which slice, and what is on its ring?")?;
                let (i, l): (usize, Vec<String>) = (i.parse()?, l.split('/').map(String::from).collect());
                wheel.subs[i.min(11)] = l.len();
                more.insert(i, l);
            }
            "centre" => centre = rest.split_once('|').map(|(a, b)| (a.into(), b.into())).unwrap_or((rest.into(), String::new())),
            "at" => at = pair(rest)?,
            "radius" => radius = rest.parse()?,
            "point" => point = pair(rest)?,
            "goal" => wheel.goal = rest.parse()?,
            "work" => wheel.begin(Phase::Working),
            "done" => wheel.begin(Phase::Done),
            "close" => wheel.begin(Phase::Closing),
            "frame" => {
                let d = dressed.get(&skin).context("name a skin first")?;
                time += STEP * d.skin.number("speed");
                wheel.step(STEP, (point.0 - at.0) / radius, (at.1 - point.1) / radius);
                // the app hides its window while the wheel is closed; here it goes far outside the picture
                let shown = !wheel.gone();
                let (at, far) = if shown { (at, (w + h) as f32 / radius) } else { ((-1e5, -1e5), 1e6) };
                draw(&gpu, &text, &c, &Look {
                    dress: d,
                    wheel: &wheel,
                    labels: if shown { &labels } else { &[] },
                    opens: (&[], &[]),
                    ring: wheel.fan.of.and_then(|i| more.get(&i)).map_or(&[], |l| l),
                    page: None,
                    centre: (&centre.0, &centre.1),
                    at,
                    radius,
                    time,
                    behind: if picture.is_some() { Behind::Picture { reveal: far } } else { Behind::Ground { reveal: far } },
                    picture: picture.as_ref(),
                    only: None,
                })?;
                out.write_all(&gpu.read(&tex)?.0)?;
            }
            _ => anyhow::bail!("unknown step: {l}"),
        }
    }
    Ok(())
}

/// `gyre --film-studio 1240x800 < script`
pub fn studio(args: &[String]) -> Result<()> {
    let (w, h) = size(args)?;
    let (gpu, text) = (Gpu::new()?, Text::new()?);
    let mut settings = store::Settings::load();
    let mut worn = crate::app::wear(&gpu, &mut settings)?;
    let mut s = Studio::new(&gpu, &text, &settings, &worn, false, Some((w as f32, h as f32)))?;
    s.wait(&gpu, &settings);
    let (real_w, real_h) = s.surface.size;
    let k = s.ui.scale;
    eprintln!("size {real_w}x{real_h}");
    let mut out = std::io::stdout().lock();
    for l in lines() {
        let (what, rest) = l.split_once(' ').unwrap_or((&l, ""));
        match what {
            "move" => {
                let p = pair(rest)?;
                s.ui.hear(Heard::Move((p.0 * k) as i32, (p.1 * k) as i32));
            }
            "down" => s.ui.hear(Heard::Down),
            "up" => s.ui.hear(Heard::Up),
            "turn" => s.ui.hear(Heard::Turn(rest.parse()?)),
            "frame" => out.write_all(&s.film(&gpu, &text, &mut settings, &mut worn, STEP)?)?,
            _ => anyhow::bail!("unknown step: {l}"),
        }
    }
    Ok(())
}
