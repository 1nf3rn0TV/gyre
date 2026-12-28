//! The AI apps on this PC that may use Gyre, and what they did.

use super::Sheet;
use crate::agents::{self, Note, Roots, State};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use crate::{options, shell};
use gyre_tools::policy;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

type Look = (Vec<(usize, State)>, Vec<Note>);

#[derive(Default)]
pub struct Agents {
    /// Which apps are here, and whether they know Gyre.
    known: Vec<(usize, State)>,
    did: Vec<Note>,
    looked: Option<Instant>,
    look: Option<Receiver<Look>>,
    /// An app learns or forgets, which can take a few seconds.
    work: Option<(Vec<usize>, Receiver<Vec<(usize, Result<(), String>)>>)>,
    said: Vec<(usize, String)>,
    copied: Option<(u32, Instant)>,
}

fn ago(when: u64) -> String {
    let s = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()).saturating_sub(when);
    match s { 0..=59 => "just now".into(), 60..=3599 => format!("{} min ago", s / 60), 3600..=86_399 => format!("{} h ago", s / 3600), 86_400..=172_799 => "yesterday".into(), _ => format!("{} days ago", s / 86_400) }
}

impl Agents {
    fn read(&mut self) {
        if let Some(Ok(l)) = self.look.as_ref().map(|r| r.try_recv()) {
            (self.known, self.did) = l;
            self.look = None;
            self.looked = Some(Instant::now());
        }
        if let Some(Ok(done)) = self.work.as_ref().map(|w| w.1.try_recv()) {
            for (i, r) in done {
                self.said.retain(|s| s.0 != i);
                self.said.push((i, match r { Ok(()) => agents::APPS[i].then.to_string(), Err(e) => e }));
            }
            self.work = None;
            self.looked = None;
        }
        // these files are read off to the side, so the page never waits for them
        if self.look.is_none() && self.work.is_none() && self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let (r, exe) = (Roots::real(), agents::exe());
                let v = agents::APPS.iter().enumerate().map(|(i, a)| (i, a.state(&r, &exe))).filter(|a| a.1 != State::Away).collect();
                let _ = tx.send((v, agents::notes(8)));
            });
            self.look = Some(rx);
        }
    }

    fn go(&mut self, which: Vec<usize>, add: bool) {
        let (tx, rx) = channel();
        let todo = which.clone();
        std::thread::spawn(move || {
            let (r, exe) = (Roots::real(), agents::exe());
            let _ = tx.send(todo.into_iter().map(|i| (i, if add { agents::APPS[i].add(&r, &exe) } else { agents::APPS[i].remove(&r) }.map_err(|e| format!("{e:#}")))).collect());
        });
        self.said.retain(|s| !which.contains(&s.0));
        self.work = Some((which, rx));
    }

    pub fn paint(&mut self, s: &mut Sheet, id: u32, (x, y, w): (f32, f32, f32)) -> f32 {
        let mut y = y;
        if policy::off("agents") { return y + s.body(policy::WORDS, x, y, w) + 16.0; }
        self.read();
        y += s.body("Claude, Codex, Cursor and others can work on your files with everything Gyre can do. What they read goes to the AI you use, like anything else you give it.", x, y, w) + 20.0;

        y += s.title("On this PC", x, y, w, 21.0) + 12.0;
        let busy = self.work.as_ref().map(|w| w.0.clone()).unwrap_or_default();
        if self.known.is_empty() && self.looked.is_some() {
            y += s.body("Gyre found none of the AI apps that it knows. You can still add it to any other by hand.", x, y, w) + 16.0;
        }
        let without: Vec<usize> = self.known.iter().filter(|k| matches!(k.1, State::Without | State::Other(_))).map(|k| k.0).collect();
        for (i, is) in self.known.clone() {
            let (app, here) = (&agents::APPS[i], matches!(is, State::Here));
            let a = area(x - 14.0, y, w + 28.0, 60.0);
            let over = a.has(s.ui.input.at) && s.ui.clip.is_none_or(|c| c.has(s.ui.input.at));
            let n = id + 20 + i as u32 * 8;
            let g = s.ui.flow(n + 3, over as i32 as f32, 260.0, 30.0).clamp(0.0, 1.0);
            s.p.fill(a, 14.0, s.ink, 0.07 * g);
            let works = busy.contains(&i);
            let word = if works { "One moment" } else if here { "Remove" } else { "Add" };
            // as wide as the longest word, so nothing moves when it changes
            let bw = ["Remove", "Add", "One moment"].iter().map(|t| s.wide(t)).fold(0.0, f32::max);
            let on = s.ui.flow(n + 4, (!here && without.len() == 1) as i32 as f32, 240.0, 30.0).clamp(0.0, 1.0);
            let hit = s.button(n, area(x + w - bw, y + 10.0, bw, 40.0), word, on);
            s.ui.about(word, app.name);
            if hit && self.work.is_none() { self.go(vec![i], !here); }
            let tw = w - bw - 24.0;
            s.p.name(app.name, FALLBACK, 15.5, 600.0, x, y + 10.0, tw, false, s.ink, 1.0);
            let said = self.said.iter().find(|s| s.0 == i).map(|s| s.1.clone());
            let line = match (&is, said) {
                (_, Some(t)) => t,
                (State::Here, None) => "Knows Gyre".into(),
                (State::Other(_), None) => "Knows a Gyre in another folder".into(),
                (State::Broken(_), None) => "Its settings cannot be read, so Gyre leaves them alone".into(),
                _ => "Does not know Gyre yet".into(),
            };
            s.p.say(&line, FALLBACK, 13.5, 400.0, x, y + 32.0, tw, false, s.ink, 0.88);
            y += 62.0;
        }
        // the key for all of them folds away once there is nothing left to add
        let k = s.ui.flow(id + 5, (without.len() > 1) as i32 as f32, 220.0, 30.0).clamp(0.0, 1.0);
        if k > 0.01 {
            s.p.veil(area(x - 14.0, y, w + 28.0, 58.0 * k), 0.0, 0.0);
            let bw = s.wide("Add to all");
            if s.button(id, area(x, y + 8.0, bw, 42.0), "Add to all", 1.0) && self.work.is_none() && !without.is_empty() { self.go(without, true); }
            s.p.lift();
            y += 58.0 * k;
        }
        y += 18.0;

        y += s.title("Any other AI", x, y, w, 21.0) + 6.0;
        y += s.body("Paste the prompt into the AI, and it sets Gyre up by itself. By hand, the JSON goes into its MCP settings.", x, y, w) + 14.0;
        let mut bx = x;
        for (i, name) in ["Copy the prompt", "Copy the command", "Copy the JSON", "How it works"].into_iter().enumerate() {
            let n = id + 100 + i as u32 * 5;
            let bw = s.wide(name);
            if bx > x && bx + bw > x + w { bx = x; y += 50.0; }
            let done = self.copied.is_some_and(|c| c.0 == n && c.1.elapsed() < Duration::from_millis(1600));
            let hit = s.button(n, area(bx, y, bw, 42.0), if done { "Copied" } else { name }, (i == 0) as i32 as f32);
            if hit {
                let t = match i { 0 => agents::prompt(), 1 => agents::command(), 2 => agents::by_hand(), _ => { shell::open("https://gyre.rip/docs/agents/"); String::new() } };
                if !t.is_empty() && shell::copy_text(&t).is_ok() { self.copied = Some((n, Instant::now())); }
            }
            bx += bw + 8.0;
        }
        y += 68.0;

        y += s.title("What they may do", x, y, w, 21.0) + 14.0;
        y = s.opts(id + 200, (x, y, w), options::AGENTS) + 4.0;

        y += s.title("What they did", x, y, w, 21.0) + 6.0;
        if self.did.is_empty() {
            y += s.body("Nothing yet. This list stays on this PC.", x, y, w) + 16.0;
        } else {
            y += s.body("The last ones, newest first. This list stays on this PC.", x, y, w) + 12.0;
            for d in &self.did {
                let t = ago(d.when);
                let tw = s.p.wide(&t, 13.0, 400.0) + 4.0;
                s.p.say(&t, FALLBACK, 13.0, 400.0, x + w - tw, y + 3.0, tw + 2.0, false, s.ink, 0.84);
                // steps are the same in every language
                let what = agents::plain(&d.what).map_or(d.what.clone(), |t| tr(t).to_string());
                s.p.name(&if d.on.is_empty() { what } else { format!("{}   {what}", d.on) }, FALLBACK, 14.5, 500.0, x, y, w - tw - 20.0, false, s.ink, 0.98);
                let who = if d.who.is_empty() { tr("An AI app") } else { agents::called(&d.who).into() };
                s.p.name(&if d.ok { who.to_string() } else { format!("{who}, {}", tr("did not work")) }, FALLBACK, 13.0, 400.0, x, y + 20.0, w - tw - 20.0, false, s.ink, 0.84);
                y += 46.0;
            }
            y += 6.0;
            let bw = s.wide("Forget the list");
            if s.button(id + 10, area(x, y, bw, 42.0), "Forget the list", 0.0) { agents::forget_notes(); self.did.clear(); self.looked = None; }
            y += 58.0;
        }
        y
    }
}
