//! Turning a skin into code for the graphics card.
//!
//! The work is done by a second Gyre process. A shader written to hang or crash a compiler takes that process
//! down, never the app. Results are kept on disk, so each skin is compiled once.

use crate::{gpu, store};
use gyre_skin::{Skin, SkinError};
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(15);
const NO_WINDOW: u32 = 0x0800_0000;

fn trouble(message: impl Into<String>) -> SkinError {
    SkinError::Format(message.into())
}

fn key(skin: &Skin) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (env!("CARGO_PKG_VERSION"), env!("GYRE_SHADER_STAMP"), &skin.glsl).hash(&mut h);
    for v in &skin.vars {
        (&v.name, std::mem::discriminant(&v.kind)).hash(&mut h);
    }
    h.finish()
}

/// Release builds carry the compiled shaders of the built-in skins, so the first start is quick.
/// The list is made by `gyre --bake` and is empty in a normal build.
/// Each entry is a key (8 bytes), a length (4 bytes) and the code, packed.
const BAKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/baked.bin"));

fn baked(mut list: &[u8], key: u64) -> Option<Vec<u8>> {
    while list.len() >= 12 {
        let (head, rest) = list.split_at(12);
        let k = u64::from_le_bytes(head[..8].try_into().ok()?);
        let n = u32::from_le_bytes(head[8..].try_into().ok()?) as usize;
        if n > rest.len() {
            return None;
        }
        let (code, more) = rest.split_at(n);
        if k == key {
            let mut out = Vec::with_capacity(n * 3);
            flate2::read::DeflateDecoder::new(code).read_to_end(&mut out).ok()?;
            return Some(out);
        }
        list = more;
    }
    None
}

fn pack(code: &[u8]) -> Vec<u8> {
    let mut w = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    let _ = w.write_all(code);
    w.finish().unwrap_or_default()
}

/// Writes the list for the next build.
pub fn bake(to: &std::path::Path) -> anyhow::Result<()> {
    let skins = gyre_skin::built_in();
    // each is compiled by a process of its own, so as many at once as this PC can
    let many = std::thread::available_parallelism().map_or(2, |n| n.get()).min(skins.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: Vec<_> = std::thread::scope(|s| {
        let work = || std::iter::from_fn(|| {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            skins.get(i).map(|k| (i, within(k, LIMIT * 20).map(|c| pack(&c)).map_err(|e| anyhow::anyhow!("{}: {e}", k.name))))
        }).collect::<Vec<_>>();
        let hands: Vec<_> = (0..many).map(|_| s.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut done = done;
    done.sort_by_key(|d| d.0);
    anyhow::ensure!(done.len() == skins.len(), "a compiler stopped");
    let mut out = vec![];
    for (i, code) in done {
        let code = code?;
        out.extend(key(&skins[i]).to_le_bytes());
        out.extend((code.len() as u32).to_le_bytes());
        out.extend(&code);
    }
    std::fs::write(to, out)?;
    Ok(())
}

/// Compiled code for a skin, from disk if it was made before.
pub fn code(skin: &Skin) -> Result<Vec<u8>, SkinError> {
    within(skin, LIMIT)
}

fn within(skin: &Skin, limit: Duration) -> Result<Vec<u8>, SkinError> {
    let key = key(skin);
    if let Some(b) = baked(BAKED, key) {
        return Ok(b);
    }
    let file = store::cache_dir().join(format!("{key:016x}.shader"));
    if let Ok(b) = std::fs::read(&file) {
        if b.starts_with(b"DXBC") {
            return Ok(b);
        }
    }
    let exe = std::env::current_exe().map_err(|e| trouble(e.to_string()))?;
    let mut child = Command::new(exe)
        .arg("--compile-skin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|e| trouble(format!("Could not start the skin compiler: {e}")))?;
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(skin.to_text().as_bytes());
    }
    let mut pipe = child.stdout.take().ok_or_else(|| trouble("no output"))?;
    let reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = pipe.read_to_end(&mut b);
        b
    });
    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if t0.elapsed() < limit => std::thread::sleep(Duration::from_millis(4)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(trouble("The shader is too complicated: compiling it took more than 15 seconds."));
            }
        }
    }
    let out = reader.join().unwrap_or_default();
    if out.starts_with(b"DXBC") {
        let _ = std::fs::create_dir_all(store::cache_dir());
        let _ = std::fs::write(&file, &out);
        return Ok(out);
    }
    let text = String::from_utf8_lossy(&out);
    let mut parts = text.splitn(3, '\u{1}');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("shader"), Some(l), Some(m)) => Err(SkinError::Shader { line: l.parse().unwrap_or(1), message: m.into() }),
        (Some("other"), Some(m), _) => Err(trouble(m)),
        _ => Err(trouble("The shader made the compiler stop. Make it simpler and try again.")),
    }
}

/// The second process: a skin comes in as text, code or a reason goes out.
pub fn serve() {
    let mut text = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut text);
    let made = Skin::from_text(&text).and_then(|s| gyre_skin::to_hlsl(&s)).and_then(|h| {
        gpu::compile(&h.source, &h.entry, "ps_5_0").map_err(|e| trouble(format!("The graphics compiler refused the shader: {e}")))
    });
    let out = match made {
        Ok(code) => code,
        Err(SkinError::Shader { line, message }) => format!("shader\u{1}{line}\u{1}{message}").into_bytes(),
        Err(e) => format!("other\u{1}{e}").into_bytes(),
    };
    let _ = std::io::stdout().write_all(&out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baked_shaders_are_found_by_key() {
        let mut list = vec![];
        for (k, code) in [(7u64, &b"DXBCone"[..]), (9, b"DXBCtwo!")] {
            let code = pack(code);
            list.extend(k.to_le_bytes());
            list.extend((code.len() as u32).to_le_bytes());
            list.extend(code);
        }
        assert_eq!(baked(&list, 9), Some(b"DXBCtwo!".to_vec()));
        assert_eq!(baked(&list, 7), Some(b"DXBCone".to_vec()));
        assert_eq!(baked(&list, 8), None);
        assert_eq!(baked(&list[..list.len() - 1], 9), None, "a cut file is not used");
        assert_eq!(baked(&[], 7), None);
    }

    #[test]
    fn every_built_in_skin_has_its_own_key() {
        let mut keys: Vec<u64> = gyre_skin::built_in().iter().map(key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), gyre_skin::built_in().len());
    }
}
