//! Small sounds, made from sine waves when they are first played.

use std::f32::consts::TAU;
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_NOSTOP};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Tick,
    Open,
    Done,
}

fn wave(notes: &[(f32, f32, f32)], long: f32, loud: f32) -> Vec<u8> {
    const RATE: u32 = 44_100;
    let n = (long * RATE as f32) as usize;
    let mut b = Vec::with_capacity(44 + n * 2);
    let put = |b: &mut Vec<u8>, v: u32| b.extend(v.to_le_bytes());
    b.extend(b"RIFF");
    put(&mut b, 36 + n as u32 * 2);
    b.extend(b"WAVEfmt ");
    put(&mut b, 16);
    put(&mut b, 0x0001_0001);
    put(&mut b, RATE);
    put(&mut b, RATE * 2);
    put(&mut b, 0x0010_0002);
    b.extend(b"data");
    put(&mut b, n as u32 * 2);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        // each note: when it starts, how high, how fast it fades
        let v: f32 = notes.iter().filter(|k| t >= k.0).map(|(at, hz, fade)| {
            let t = t - at;
            (1.0 - (-t * 900.0).exp()) * (-t * fade).exp() * ((TAU * hz * t).sin() + 0.25 * (TAU * hz * 2.0 * t).sin())
        }).sum();
        b.extend((((v * loud).clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
    }
    b
}

pub fn play(t: Tone) {
    if !gyre_tools::prefs::on("app.sounds") {
        return;
    }
    static ALL: OnceLock<[Vec<u8>; 3]> = OnceLock::new();
    let all = ALL.get_or_init(|| [wave(&[(0.0, 1250.0, 190.0)], 0.04, 0.10), wave(&[(0.0, 520.0, 34.0), (0.03, 780.0, 30.0)], 0.22, 0.10), wave(&[(0.0, 660.0, 16.0), (0.085, 990.0, 11.0)], 0.5, 0.14)]);
    let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT | if t == Tone::Tick { SND_NOSTOP } else { Default::default() };
    // SAFETY: the sounds live until Gyre closes
    let _ = unsafe { PlaySoundW(PCWSTR(all[t as usize].as_ptr() as _), None, flags) };
}
