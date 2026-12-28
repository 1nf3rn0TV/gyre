//! The key under Save that copies the result, so it can be pasted without a file being saved somewhere.

use crate::app;
use crate::icons::Icons;
use crate::jobs::{self, Job};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::words::tr;
use gyre_tools::menu::{self, Slice};
use gyre_tools::recipe::{Recipe, Step};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Default)]
pub struct CopyKey {
    job: Option<Arc<Job>>,
    icons: Icons,
    /// How long ago it was done.
    since: f32,
    done: bool,
}

impl CopyKey {
    /// It works, or says that it is done.
    pub fn lively(&self) -> bool {
        self.job.is_some()
    }

    /// A key that is too narrow for a word shows the icon alone.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, p: &Pen, ui: &mut Ui, id: u32, a: Area, ready: bool, ink: Rgb, paper: Rgb) -> bool {
        let state = self.job.as_ref().map(|j| j.look(|s| s.end.as_ref().map(Result::is_ok)));
        match state {
            Some(Some(true)) => { self.done = true; self.since += ui.dt; }
            Some(Some(false)) => self.job = None,
            _ => (self.done, self.since) = (false, 0.0),
        }
        if self.since > 1.7 { (self.job, self.done, self.since) = (None, false, 0.0); }
        let busy = matches!(state, Some(None));
        let (b, c, click) = ui.plate(p, id, a, 0.0, ink, paper);
        ui.called("Copy");
        let far = 9_000_000 + id * 4;
        let lit = ui.flow(far, if ready { 1.0 } else { 0.45 }, 260.0, 30.0).clamp(0.0, 1.0);
        let done = ui.flow(far + 1, self.done as i32 as f32, 420.0, 34.0).clamp(0.0, 1.0);
        let word = tr(if self.done { "Copied" } else if busy { "Copying" } else { "Copy" });
        let side = 18.0;
        let room = b.w - side - 8.0 - 20.0;
        let wide = p.wide(&word, 14.0, 620.0);
        let shown = room > 30.0;
        let long = side + if shown { 8.0 + wide.min(room) } else { 0.0 };
        let x = b.x + (b.w - ui.flow(far + 2, long, 420.0, 38.0)) / 2.0;
        let i = area(x, b.y + (b.h - side) / 2.0, side, side);
        self.icons.draw(p, "copy", i, c, lit * (1.0 - done));
        self.icons.draw(p, "check", i, c, lit * done);
        if shown { p.name(&word, FALLBACK, 14.0, 620.0, x + side + 8.0, b.y + b.h / 2.0 - 9.5, room + 2.0, false, c, lit); }
        click && ready && !busy
    }

    /// `r` is what this window does, `rest` what was to come after it.
    pub fn start(&mut self, mut r: Recipe, rest: &Recipe, slice: &Slice, says: &str, files: Vec<PathBuf>) {
        r.0.extend(rest.0.iter().take_while(|s| !menu::is_app(&s.verb)).cloned());
        for s in &r.0 {
            if let Err(e) = gyre_tools::policy::allow(&s.verb) { return app::send(app::Event::Tell("Not done".into(), jobs::plain(&e))); }
        }
        if !r.asks().is_empty() {
            // a question comes first, in a window of its own
            r.0.push(Step { verb: "copy".into(), args: vec![] });
            return app::send(app::Event::Do(Slice { recipe: r.to_string(), ..slice.clone() }, files));
        }
        let job = jobs::start_clip(r, says, files);
        app::send(app::Event::Watch(job.clone()));
        (self.job, self.done, self.since) = (Some(job), false, 0.0);
    }
}
