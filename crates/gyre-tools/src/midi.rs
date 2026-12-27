//! Notes to sound: a small synthesizer, so a MIDI file can be heard anywhere.

use crate::Cx;
use anyhow::{anyhow, bail, Result};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

const RATE: f32 = 44_100.0;

struct Note { at: f64, len: f64, key: u8, loud: f32, sound: u8, drum: bool, side: f32 }

/// A WAV file of the music.
pub fn play(file: &[u8], cx: Cx) -> Result<Vec<u8>> {
    let m = Smf::parse(file).map_err(|_| anyhow!("This MIDI file is damaged"))?;
    let mut all: Vec<(u64, TrackEventKind)> = m.tracks.iter().flat_map(|t| { let mut at = 0u64; t.iter().map(move |e| { at += e.delta.as_int() as u64; (at, e.kind) }) }).collect();
    all.sort_by_key(|e| e.0);
    let (ticks, fixed) = match m.header.timing { Timing::Metrical(t) => (t.as_int().max(1) as f64, false), Timing::Timecode(f, s) => (f.as_f32() as f64 * s as f64, true) };
    let mut beat = if fixed { 1.0 } else { 0.5 };
    let (mut now, mut last) = (0.0f64, 0u64);
    let mut on: Vec<(u8, u8, f64, f32)> = Vec::new();
    let (mut sound, mut volume, mut side, mut held) = ([0u8; 16], [1.0f32; 16], [0.5f32; 16], [false; 16]);
    let mut late: Vec<(u8, u8, f64, f32)> = Vec::new();
    let mut notes: Vec<Note> = Vec::new();
    let mut end = |n: (u8, u8, f64, f32), now: f64, sound: &[u8; 16], side: &[f32; 16]| notes.push(Note { at: n.2, len: (now - n.2).max(0.03), key: n.1, loud: n.3, sound: sound[n.0 as usize], drum: n.0 == 9, side: side[n.0 as usize] });
    for (t, e) in all {
        now += (t - last) as f64 / ticks * beat;
        last = t;
        match e {
            TrackEventKind::Meta(MetaMessage::Tempo(t)) if !fixed => beat = t.as_int() as f64 / 1e6,
            TrackEventKind::Midi { channel, message } => {
                let c = channel.as_int();
                let i = c as usize;
                match message {
                    MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => on.push((c, key.as_int(), now, (vel.as_int() as f32 / 127.0).powf(1.4) * volume[i])),
                    MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => if let Some(p) = on.iter().position(|n| n.0 == c && n.1 == key.as_int()) {
                        let n = on.remove(p);
                        if held[i] { late.push(n) } else { end(n, now, &sound, &side) }
                    },
                    MidiMessage::ProgramChange { program } => sound[i] = program.as_int(),
                    MidiMessage::Controller { controller, value } => match controller.as_int() {
                        7 | 11 => volume[i] = value.as_int() as f32 / 110.0,
                        10 => side[i] = value.as_int() as f32 / 127.0,
                        64 => { held[i] = value.as_int() > 63; if !held[i] { let (go, stay): (Vec<_>, Vec<_>) = late.drain(..).partition(|n| n.0 == c); late = stay; go.into_iter().for_each(|n| end(n, now, &sound, &side)); } }
                        _ => {}
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }
    on.into_iter().chain(late).for_each(|n| end(n, now, &sound, &side));
    if notes.is_empty() { bail!("There are no notes in this file"); }
    let len = notes.iter().map(|n| n.at + n.len).fold(0.0, f64::max) + 1.6;
    if len > 3600.0 * 3.0 { bail!("This music is too long"); }
    let mut mix = vec![[0f32; 2]; (len * RATE as f64) as usize];
    let total = notes.len();
    for (k, n) in notes.iter().enumerate() {
        if k % 64 == 0 { cx.go_on()?; (cx.say)(k as f32 / total as f32); }
        voice(n, &mut mix);
    }
    let top = mix.iter().flatten().fold(0.01f32, |m, v| m.max(v.abs()));
    let k = 0.94 / top;
    let data = mix.len() * 4;
    let mut o = Vec::with_capacity(44 + data);
    o.extend(b"RIFF");
    o.extend((36 + data as u32).to_le_bytes());
    o.extend(b"WAVEfmt ");
    for v in [16u32, 0x0002_0001, RATE as u32, RATE as u32 * 4, 0x0010_0004] { o.extend(v.to_le_bytes()); }
    o.extend(b"data");
    o.extend((data as u32).to_le_bytes());
    mix.iter().flatten().for_each(|v| o.extend(((v * k * 32767.0) as i16).to_le_bytes()));
    Ok(o)
}

/// How a family of instruments sounds: its overtones, how fast it comes, how fast it fades, and whether it stays.
fn shape(sound: u8) -> (&'static [f32], f32, f32, f32) {
    match sound / 8 {
        0 => (&[1.0, 0.55, 0.3, 0.2, 0.1, 0.06, 0.03], 0.003, 1.3, 0.0),
        1 => (&[1.0, 0.1, 0.02, 0.35, 0.02, 0.0, 0.0, 0.12], 0.002, 0.9, 0.0),
        2 => (&[1.0, 0.8, 0.5, 0.6, 0.1, 0.3, 0.05, 0.25], 0.02, 9.0, 0.9),
        3 => (&[1.0, 0.7, 0.55, 0.35, 0.22, 0.14, 0.08], 0.003, 0.8, 0.05),
        4 => (&[1.0, 0.6, 0.25, 0.12, 0.05], 0.005, 1.1, 0.25),
        5 | 6 => (&[1.0, 0.5, 0.4, 0.3, 0.22, 0.16, 0.12, 0.08], 0.09, 9.0, 0.85),
        7 => (&[1.0, 0.85, 0.7, 0.55, 0.38, 0.25, 0.16, 0.1], 0.035, 9.0, 0.8),
        8 => (&[1.0, 0.1, 0.6, 0.08, 0.35, 0.05, 0.2], 0.03, 9.0, 0.8),
        9 => (&[1.0, 0.22, 0.08, 0.03], 0.05, 9.0, 0.9),
        10 => (&[1.0, 0.5, 0.33, 0.25, 0.2, 0.16, 0.14, 0.12, 0.1], 0.008, 6.0, 0.7),
        _ => (&[1.0, 0.45, 0.25, 0.15, 0.08], 0.06, 5.0, 0.6),
    }
}

fn voice(n: &Note, mix: &mut [[f32; 2]]) {
    let from = (n.at * RATE as f64) as usize;
    let (l, r) = ((1.0 - n.side).sqrt() * n.loud * 0.2, n.side.sqrt() * n.loud * 0.2);
    if n.drum {
        // a falling tone and noise, more of one or the other
        let (f, fall, noise, len) = match n.key { 35 | 36 => (120.0, 30.0, 0.05, 0.28), 38 | 40 | 37 => (190.0, 18.0, 0.8, 0.2), 39 => (0.0, 1.0, 1.0, 0.14), 42 | 44 => (0.0, 1.0, 0.6, 0.05), 46 => (0.0, 1.0, 0.6, 0.35), 49 | 51 | 52 | 55 | 57 | 59 => (0.0, 1.0, 0.55, 1.1), 41 | 43 | 45 | 47 | 48 | 50 => (60.0 + (n.key as f32 - 40.0) * 14.0, 6.0, 0.1, 0.35), _ => (500.0, 12.0, 0.35, 0.09) };
        let (mut p, mut s, mut old) = (0.0f32, 0x2545_f491u32 ^ (n.key as u32) << 9 ^ from as u32, 0.0f32);
        for (i, m) in mix.iter_mut().skip(from).take((len * 4.0 * RATE) as usize).enumerate() {
            let t = i as f32 / RATE;
            s ^= s << 13; s ^= s >> 17; s ^= s << 5;
            let w = s as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let bright = w - old;
            old = w;
            p += f * (1.0 + 2.0 * (-t * fall).exp()) / RATE;
            let v = ((p * std::f32::consts::TAU).sin() * if f > 0.0 { 1.6 } else { 0.0 } + if f > 0.0 { w } else { bright } * noise) * (-t / len * 4.0).exp();
            m[0] += v * l * 1.5;
            m[1] += v * r * 1.5;
        }
        return;
    }
    let (over, rise, fall, stay) = shape(n.sound);
    let f = 440.0 * 2f32.powf((n.key as f32 - 69.0) / 12.0);
    // low strings ring longer
    let fall = fall * (2f32.powf((60.0 - n.key as f32) / 24.0)).clamp(0.3, 2.5);
    let release = if stay > 0.0 { 0.12 } else { 0.22 };
    let count = ((n.len as f32 + release * 5.0) * RATE) as usize;
    // each overtone is a turning pointer, which costs far less than a sine
    let mut p: Vec<(f32, f32, f32, f32, f32)> = over.iter().enumerate().filter(|(i, a)| **a > 0.0 && f * (*i as f32 + 1.0) < RATE * 0.45).map(|(i, a)| { let w = f * (i as f32 + 1.0) / RATE * std::f32::consts::TAU; (1.0, 0.0, w.cos(), w.sin(), *a) }).collect();
    for (i, m) in mix.iter_mut().skip(from).take(count).enumerate() {
        let t = i as f32 / RATE;
        let mut env = (t / rise).min(1.0) * (stay + (1.0 - stay) * (-t / fall).exp());
        if t > n.len as f32 { env *= (-(t - n.len as f32) / release).exp(); }
        let mut v = 0.0;
        for q in &mut p { v += q.1 * q.4; let (a, b) = (q.0 * q.2 - q.1 * q.3, q.0 * q.3 + q.1 * q.2); q.0 = a; q.1 = b; }
        m[0] += v * env * l;
        m[1] += v * env * r;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tune_can_be_heard() {
        // C, E, G and a drum
        let mut t = vec![0u8, 0xc0, 0, 0, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0, 0x90, 64, 100, 0x60, 0x80, 64, 0, 0, 0x99, 36, 110, 0x60, 0x89, 36, 0, 0, 0xff, 0x2f, 0];
        let mut f = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
        f.extend((t.len() as u32).to_be_bytes());
        f.append(&mut t);
        let w = play(&f, crate::tests::cx()).unwrap();
        assert!(w.starts_with(b"RIFF") && w.len() > 44 + 44100 * 4);
        assert!(w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap() > 30_000);
        assert!(play(b"no", crate::tests::cx()).is_err());
    }
}
