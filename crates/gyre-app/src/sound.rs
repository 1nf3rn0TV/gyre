//! Small sounds, made from sine waves when they are first played.

use std::f32::consts::TAU;
use std::sync::Mutex;
use gyre_tools::prefs;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_NOSTOP};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Tick,
    Open,
    Done,
}

/// What a sound is made of.
struct Voice {
    /// Tones over the note: how many times as high, and how strong.
    over: &'static [(f32, f32)],
    /// How far the note climbs while it sounds.
    climb: f32,
    /// How fast it fades compared to the soft ones, and how high it is.
    fade: f32,
    high: f32,
}

const VOICES: [(&str, Voice); 5] = [
    ("soft", Voice { over: &[(1.0, 1.0), (2.0, 0.25)], climb: 0.0, fade: 1.0, high: 1.0 }),
    ("wood", Voice { over: &[(1.0, 1.0), (2.76, 0.55), (5.4, 0.22)], climb: 0.0, fade: 2.6, high: 0.62 }),
    ("glass", Voice { over: &[(1.0, 0.8), (2.32, 0.5), (4.25, 0.28), (6.63, 0.12)], climb: 0.0, fade: 0.8, high: 1.7 }),
    ("bubble", Voice { over: &[(1.0, 1.1)], climb: 9.0, fade: 1.3, high: 0.6 }),
    ("click", Voice { over: &[(1.0, 1.0), (3.1, 0.8), (7.3, 0.6)], climb: 0.0, fade: 9.0, high: 1.4 }),
];

fn wave(v: &Voice, notes: &[(f32, f32, f32)], long: f32, loud: f32) -> Vec<u8> {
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
        let s: f32 = notes.iter().filter(|k| t >= k.0).map(|(at, hz, fade)| {
            let t = t - at;
            let turns = TAU * hz * v.high * t * (1.0 + v.climb * t * 0.5);
            (1.0 - (-t * 900.0).exp()) * (-t * fade * v.fade).exp() * v.over.iter().map(|(k, a)| a * (turns * k).sin()).sum::<f32>()
        }).sum();
        // no click where the sound ends
        let end = ((n - i) as f32 / 220.0).min(1.0);
        b.extend((((s * loud * end).clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
    }
    b
}

fn sounds(style: &str, loud: f32) -> [Vec<u8>; 3] {
    let v = &VOICES.iter().find(|v| v.0 == style).unwrap_or(&VOICES[0]).1;
    // 60 % is how loud they always were
    let l = (loud / 60.0).powf(1.2);
    [wave(v, &[(0.0, 1250.0, 190.0)], 0.05, 0.10 * l), wave(v, &[(0.0, 520.0, 34.0), (0.03, 780.0, 30.0)], 0.22, 0.10 * l), wave(v, &[(0.0, 660.0, 16.0), (0.085, 990.0, 11.0)], 0.5, 0.14 * l)]
}

pub fn play(t: Tone) {
    if !prefs::on("app.sounds") {
        return;
    }
    // Windows reads them while they sound, so they are never freed. People change this a few times at most
    static NOW: Mutex<Option<(String, &'static [Vec<u8>; 3])>> = Mutex::new(None);
    let (style, loud) = (prefs::get("app.sound"), prefs::num("app.loud") as f32);
    let name = format!("{style} {loud}");
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if now.as_ref().is_none_or(|n| n.0 != name) { *now = Some((name, Box::leak(Box::new(sounds(&style, loud))))); }
    let Some((_, all)) = *now else { return };
    let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT | if t == Tone::Tick { SND_NOSTOP } else { Default::default() };
    // SAFETY: the sounds live until Gyre closes
    let _ = unsafe { PlaySoundW(PCWSTR(all[t as usize].as_ptr() as _), None, flags) };
}

/// Let the person hear what they chose.
pub fn sample() {
    std::thread::spawn(|| for t in [Tone::Tick, Tone::Open, Tone::Done] {
        play(t);
        std::thread::sleep(std::time::Duration::from_millis(260));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_heard_and_none_is_cut_off() {
        for (name, _) in &VOICES {
            for loud in [10.0, 60.0, 100.0] {
                for (i, b) in sounds(name, loud).iter().enumerate() {
                    let v: Vec<i32> = b[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as i32).collect();
                    let top = v.iter().map(|v| v.abs()).max().unwrap();
                    assert!(top > 90 && top < 31_000, "{name} {loud} {i}: {top}");
                    assert!(v[v.len() - 1].abs() < 40, "{name} {i} ends with a click");
                }
            }
        }
    }
}
