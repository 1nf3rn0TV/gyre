//! What a screen reader is told about Gyre's windows.
//!
//! Gyre draws everything itself, so Windows sees one empty picture. While a program such as Narrator or NVDA listens,
//! every frame also says which controls and words it has, and AccessKit passes that on. Most controls get their name from
//! the words that are drawn on them, or else from the words beside or above them. Those that only show a sign are told
//! theirs with `Ui::called`. When nobody listens none of this runs.

use crate::ui::{area, Area, Ui};
use accesskit::{Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Live, Node, NodeId, Rect, Role, TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What a control is.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Press,
    /// One of several, and whether it is the one.
    Pick(bool),
    Switch(bool),
    /// Something unfolds, and whether it is open.
    Fold(bool),
    Slide { now: f32, min: f32, max: f32, step: f32 },
    /// A field, with the caret and the other end of what is marked, counted in letters.
    Type { text: String, at: usize, mark: usize, hide: bool, lines: bool, hint: String },
}

#[derive(Clone, Debug)]
pub struct Told {
    pub id: u32,
    pub kind: Kind,
    pub area: Area,
    pub clip: Option<Area>,
    /// Those that belong together have the same number. 0 is by itself.
    pub group: u32,
    /// The page moves between them itself.
    pub own: bool,
    pub place: usize,
}
impl Told {
    pub fn new(id: u32, kind: Kind, area: Area, clip: Option<Area>) -> Told {
        Told { id, kind, area, clip, group: 0, own: false, place: place() }
    }
}

struct Word {
    text: String,
    area: Area,
    clip: Option<Area>,
    place: usize,
    live: bool,
}

/// What a screen reader asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Click,
    Focus,
    Number(f32),
    Text(String),
    More,
    Less,
}

static LISTENS: AtomicBool = AtomicBool::new(false);
static ASKS: Mutex<Vec<(isize, u32, Ask)>> = Mutex::new(Vec::new());

#[derive(Default)]
struct Frame {
    count: usize,
    words: Vec<Word>,
    live: bool,
    /// This frame is told. They all look alike while something glides, so not every one is.
    takes: bool,
    /// How many pixels one unit of the window has.
    scale: f32,
    /// What the pen stays inside of, and how strong it writes there.
    layers: Vec<(Option<Area>, f32)>,
}
struct Voice {
    adapter: accesskit_windows::Adapter,
    /// What was passed on last, to send only what is new.
    last: HashMap<NodeId, Node>,
    at: NodeId,
    told: Option<Instant>,
}
thread_local! {
    static FRAME: RefCell<Frame> = RefCell::default();
    static VOICES: RefCell<HashMap<isize, Voice>> = RefCell::default();
}

/// Someone listens, so the frames have to say what they show.
pub fn on() -> bool {
    LISTENS.load(Relaxed)
}

/// A screen reader is running, not just any program that looks at windows.
pub fn reader() -> bool {
    let mut yes = windows::core::BOOL(0);
    let _ = unsafe { SystemParametersInfoW(SPI_GETSCREENREADER, 0, Some(&mut yes as *mut _ as _), Default::default()) };
    yes.as_bool() || {
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
        let (mut on, mut n) = (0u32, 4u32);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Narrator\\NoRoam"), w!("RunningState"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as _), Some(&mut n)) };
        r.is_ok() && on == 1
    }
}

fn place() -> usize {
    FRAME.with_borrow_mut(|f| {
        f.count += 1;
        f.count
    })
}
/// What is drawn from here on is read in this place, for windows that are not drawn in the order one reads them.
pub fn part(n: usize) {
    FRAME.with_borrow_mut(|f| f.count = n << 20 | f.count & 0xfffff);
}
/// A new frame. `moved` when the keyboard went to another control, which is told at once.
pub fn start(h: HWND, scale: f32, moved: bool) {
    let takes = on() && (moved || VOICES.with_borrow(|v| v.get(&(h.0 as isize)).is_some_and(|v| v.told.is_none_or(|t| t.elapsed().as_millis() > 110))));
    FRAME.with_borrow_mut(|f| {
        f.words.clear();
        f.layers.clear();
        (f.count, f.scale, f.takes) = (0, scale, takes);
    });
}
/// The pen stays inside this area until `lift`, or writes only this strong.
pub fn layer(a: Option<Area>, o: f32) {
    FRAME.with_borrow_mut(|f| {
        let (clip, had) = f.layers.last().copied().unwrap_or((None, 1.0));
        f.layers.push((a.or(clip), had * o));
    });
}
pub fn lift() {
    FRAME.with_borrow_mut(|f| f.layers.pop());
}
/// The words of this frame are collected.
pub fn takes() -> bool {
    FRAME.with_borrow(|f| f.takes)
}
/// These words are on the window, in pixels. Every line of text says so when it is drawn.
pub fn word(text: &str, (x, y, w, h): (f32, f32, f32, f32), o: f32) {
    if !takes() || text.trim().is_empty() { return; }
    let place = place();
    FRAME.with_borrow_mut(|f| {
        let live = f.live;
        let s = f.scale.max(0.1);
        let area = area(x / s, y / s, w / s, h / s);
        let (clip, k) = f.layers.last().copied().unwrap_or((None, 1.0));
        if o * k < 0.12 { return; }
        // a shadow or a second colour is the same word again
        if !f.words.iter().any(|w| w.text == text && (w.area.x - area.x).abs() + (w.area.y - area.y).abs() < 4.0) {
            f.words.push(Word { text: text.trim().into(), area, clip, place, live });
        }
    });
}
/// What is written in here is read out as soon as it shows.
pub fn aloud<T>(write: impl FnOnce() -> T) -> T {
    let old = FRAME.with_borrow_mut(|f| std::mem::replace(&mut f.live, true));
    let r = write();
    FRAME.with_borrow_mut(|f| f.live = old);
    r
}

// ---------- the windows ----------

struct Hands(isize);
impl ActionHandler for Hands {
    fn do_action(&mut self, r: ActionRequest) {
        let ask = match (r.action, r.data) {
            (Action::Click | Action::Expand | Action::Collapse, _) => Ask::Click,
            (Action::Focus, _) => Ask::Focus,
            (Action::SetValue, Some(ActionData::NumericValue(n))) => Ask::Number(n as f32),
            (Action::SetValue | Action::ReplaceSelectedText, Some(ActionData::Value(t))) => Ask::Text(t.into()),
            (Action::Increment, _) => Ask::More,
            (Action::Decrement, _) => Ask::Less,
            _ => return,
        };
        if r.target_node.0 >> 40 != 1 { return; }
        ASKS.lock().unwrap_or_else(|e| e.into_inner()).push((self.0, r.target_node.0 as u32, ask));
        crate::app::hand(crate::app::Event::Heard(self.0, crate::ui::Heard::Stir));
    }
}
/// The next frame tells everything, so there is nothing to hand out at once.
struct Later;
impl ActivationHandler for Later {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        None
    }
}

/// This window can be read from now on.
pub fn join(h: HWND) {
    let adapter = accesskit_windows::Adapter::new(accesskit_windows::HWND(h.0), false, Hands(h.0 as isize));
    VOICES.with_borrow_mut(|v| v.insert(h.0 as isize, Voice { adapter, last: HashMap::new(), at: ROOT, told: None }));
}

/// Every window of Gyre passes its messages by here first.
pub fn hear(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let key = h.0 as isize;
    match m {
        WM_GETOBJECT => {
            let answer = VOICES.with_borrow_mut(|v| v.get_mut(&key)?.adapter.handle_wm_getobject(wp, lp, &mut Later))?;
            if !LISTENS.swap(true, Relaxed) || VOICES.with_borrow(|v| v.get(&key).is_some_and(|v| v.told.is_none())) {
                crate::app::hand(crate::app::Event::Heard(key, crate::ui::Heard::Stir));
            }
            Some(answer.into())
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            let news = VOICES.with_borrow_mut(|v| v.get_mut(&key)?.adapter.update_window_focus_state(m == WM_SETFOCUS));
            // the window may be asked again while this runs, so nothing is held here
            if let Some(n) = news { n.raise(); }
            None
        }
        WM_NCDESTROY => {
            let gone = VOICES.with_borrow_mut(|v| v.remove(&key));
            drop(gone);
            ASKS.lock().unwrap_or_else(|e| e.into_inner()).retain(|a| a.0 != key);
            None
        }
        _ => None,
    }
}

/// What was asked of this window since the last frame.
pub fn asked(h: HWND) -> Vec<(u32, Ask)> {
    if !on() { return vec![]; }
    let mut all = ASKS.lock().unwrap_or_else(|e| e.into_inner());
    let (mine, rest) = std::mem::take(&mut *all).into_iter().partition(|a| a.0 == h.0 as isize);
    *all = rest;
    mine.into_iter().map(|a: (isize, u32, Ask)| (a.1, a.2)).collect()
}

// ---------- names ----------

const ROOT: NodeId = NodeId(1);
fn key(id: u32) -> NodeId {
    NodeId(1 << 40 | id as u64)
}

/// A control with its name, or words by themselves.
#[derive(Debug)]
pub struct Said {
    pub id: Option<u32>,
    pub kind: Option<Kind>,
    pub name: String,
    pub live: bool,
    pub area: Area,
    pub place: usize,
    /// How the name was found: given, on it, beside it, or not at all.
    pub how: &'static str,
}

fn name_all(told: &[Told], names: &[(u32, String)], words: Vec<Word>) -> Vec<Said> {
    let mut on: Vec<Vec<usize>> = vec![vec![]; told.len()];
    let mut used = vec![false; words.len()];
    // words belong to the smallest control they are on, in the same list or where both can be seen
    for (i, w) in words.iter().enumerate() {
        let mid = w.area.mid();
        let seen = |c: Option<Area>| c.is_none_or(|c| c.has(mid));
        let best = told.iter().enumerate().filter(|(_, t)| t.area.has(mid) && (t.clip.is_some() && t.clip == w.clip || seen(t.clip) && seen(w.clip))).min_by(|a, b| (a.1.area.w * a.1.area.h).total_cmp(&(b.1.area.w * b.1.area.h)));
        if let Some((t, _)) = best { on[t].push(i); used[i] = true; }
    }
    let mut all = vec![];
    for (t, mine) in told.iter().zip(&on) {
        let own = mine.iter().map(|i| words[*i].text.as_str()).collect::<Vec<_>>().join(", ");
        let near = |used: &[bool]| {
            let (a, mut best) = (t.area, None::<(f32, usize)>);
            // a big heading is the name of the page and not of what stands under it
            for (i, w) in words.iter().enumerate().filter(|(i, w)| !used[*i] && !w.live && w.area.h < 26.0) {
                let (_, y) = w.area.mid();
                let left = y > a.y && y < a.y + a.h && w.area.x + w.area.w <= a.x + 6.0;
                let gap = a.y - (w.area.y + w.area.h);
                let above = (-8.0..34.0).contains(&gap) && w.area.x < a.x + a.w && w.area.x + w.area.w > a.x - 10.0;
                let far = if left { a.x - w.area.x - w.area.w } else if above { 40.0 + gap.max(0.0) * 4.0 + (w.area.x - a.x).max(0.0) * 0.2 } else { continue };
                if best.is_none_or(|b| far < b.0) { best = Some((far, i)); }
            }
            best.map(|b| b.1)
        };
        let given = names.iter().rev().find(|n| n.0 == t.id).map(|n| n.1.clone());
        let value = matches!(t.kind, Kind::Fold(_) | Kind::Slide { .. } | Kind::Type { .. });
        let (mut name, how) = match given {
            Some(n) => (n, "given"),
            None if !own.is_empty() && !value => (own.clone(), "on it"),
            None => match (near(&used), &t.kind) {
                (Some(i), _) => { used[i] = true; (words[i].text.clone(), "beside") }
                (_, Kind::Type { hint, .. }) if !hint.is_empty() => (hint.clone(), "hint"),
                _ if !own.is_empty() => (own.clone(), "on it"),
                _ => (String::new(), "nothing"),
            },
        };
        if matches!(t.kind, Kind::Fold(_)) && !own.is_empty() && own != name { name = format!("{name}, {own}"); }
        all.push(Said { id: Some(t.id), kind: Some(t.kind.clone()), name, live: false, area: t.area, place: t.place, how });
    }
    for (w, used) in words.into_iter().zip(used) {
        if !used { all.push(Said { id: None, kind: None, name: w.text, live: w.live, area: w.area, place: w.place, how: "" }); }
    }
    all.sort_by_key(|s| s.place);
    all
}

fn node(s: &Said, scale: f32) -> Node {
    let mut n = Node::new(match &s.kind {
        None => Role::Label,
        Some(Kind::Press | Kind::Fold(_)) => Role::Button,
        Some(Kind::Pick(_)) => Role::RadioButton,
        Some(Kind::Switch(_)) => Role::Switch,
        Some(Kind::Slide { .. }) => Role::Slider,
        Some(Kind::Type { hide: true, .. }) => Role::PasswordInput,
        Some(Kind::Type { lines: true, .. }) => Role::MultilineTextInput,
        Some(Kind::Type { .. }) => Role::TextInput,
    });
    n.set_bounds(bounds(s.area, scale));
    let Some(kind) = &s.kind else {
        n.set_value(s.name.clone());
        if s.live { n.set_live(Live::Polite); }
        return n;
    };
    n.set_label(s.name.clone());
    n.add_action(Action::Focus);
    let yes = |on: bool| if on { Toggled::True } else { Toggled::False };
    match kind {
        Kind::Press => n.add_action(Action::Click),
        Kind::Pick(on) | Kind::Switch(on) => { n.set_toggled(yes(*on)); n.add_action(Action::Click); }
        Kind::Fold(open) => { n.set_expanded(*open); n.add_action(if *open { Action::Collapse } else { Action::Expand }); n.add_action(Action::Click); }
        Kind::Slide { now, min, max, step } => {
            n.set_numeric_value(round(*now));
            n.set_min_numeric_value(round(*min));
            n.set_max_numeric_value(round(*max));
            n.set_numeric_value_step(round(stride(*min, *max, *step)));
            for a in [Action::SetValue, Action::Increment, Action::Decrement] { n.add_action(a); }
        }
        Kind::Type { text, .. } => {
            n.set_value(text.clone());
            n.add_action(Action::SetValue);
        }
    }
    n
}
/// The rows of a field, so a screen reader can follow the caret letter by letter.
fn rows(id: u32, text: &str, at: usize, mark: usize, field: &mut Node) -> Vec<(NodeId, Node)> {
    let row_id = |r: usize| NodeId(3 << 60 | (id as u64) << 20 | r as u64);
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    let all: Vec<_> = lines.iter().enumerate().map(|(r, l)| {
        let mut n = Node::new(Role::TextRun);
        let l = if r < last { format!("{l}\n") } else { l.to_string() };
        let c: Vec<char> = l.chars().collect();
        n.set_character_lengths(c.iter().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
        n.set_word_starts((0..c.len()).filter(|i| *i < 256 && !c[*i].is_whitespace() && (*i == 0 || c[*i - 1].is_whitespace())).map(|i| i as u8).collect::<Vec<_>>());
        n.set_value(l);
        (row_id(r), n)
    }).collect();
    let place = |mut n: usize| {
        for (r, l) in lines.iter().enumerate() {
            let have = l.chars().count();
            if n <= have { return TextPosition { node: row_id(r), character_index: n }; }
            n -= have + 1;
        }
        TextPosition { node: row_id(last), character_index: lines[last].chars().count() }
    };
    field.set_children(all.iter().map(|n| n.0).collect::<Vec<_>>());
    field.set_text_selection(TextSelection { anchor: place(mark), focus: place(at) });
    all
}
fn round(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 1000.0
}
/// How far one press of an arrow key moves a slider.
pub fn stride(min: f32, max: f32, step: f32) -> f32 {
    if step > 0.0 { step.max((max - min) / 100.0 - step * 0.5).max(step) } else { (max - min) / 50.0 }
}

// ---------- passing it on ----------

/// The frame is done: pass on what it has.
pub fn tell(h: HWND, ui: &Ui) {
    if !FRAME.with_borrow_mut(|f| std::mem::take(&mut f.takes)) { return; }
    let words = FRAME.with_borrow_mut(|f| std::mem::take(&mut f.words));
    let said = name_all(&ui.told, &ui.names, words);
    #[cfg(debug_assertions)]
    note(h, &said);
    let at = ui.focus.or(ui.ring).filter(|id| ui.told.iter().any(|t| t.id == *id)).map_or(ROOT, key);
    let mut seen: HashMap<u64, u64> = HashMap::new();
    let mut had = HashSet::new();
    let (mut top, mut more) = (vec![], vec![]);
    for s in &said {
        let id = s.id.map(key).unwrap_or_else(|| {
            let mut x = std::hash::DefaultHasher::new();
            s.name.hash(&mut x);
            let hash = x.finish() >> 24;
            let n = seen.entry(hash).or_default();
            *n += 1;
            NodeId(2 << 60 | hash << 16 | *n)
        });
        if !had.insert(id) { continue; }
        let mut n = node(s, ui.scale);
        if let (Some(id), Some(Kind::Type { text, at, mark, .. })) = (s.id, &s.kind) { more.extend(rows(id, text, *at, *mark, &mut n)); }
        top.push((id, n));
    }
    pass(h, top, more, at);
}

/// Hand a window's nodes to AccessKit, only those that are new or changed.
fn pass(h: HWND, nodes: Vec<(NodeId, Node)>, more: Vec<(NodeId, Node)>, at: NodeId) {
    let mut title = [0u16; 200];
    let n = unsafe { GetWindowTextW(h, &mut title) } as usize;
    let mut root = Node::new(Role::Window);
    root.set_label(if n > 0 { String::from_utf16_lossy(&title[..n]) } else { "Gyre".into() });
    root.set_children(nodes.iter().map(|n| n.0).collect::<Vec<_>>());
    let all: Vec<(NodeId, Node)> = std::iter::once((ROOT, root)).chain(nodes).chain(more).collect();
    let news = VOICES.with_borrow_mut(|v| {
        let v = v.get_mut(&(h.0 as isize))?;
        let first = v.told.is_none();
        let new: Vec<_> = all.iter().filter(|(id, n)| first || v.last.get(id) != Some(n)).cloned().collect();
        if new.is_empty() && v.at == at { return None; }
        let out = v.adapter.update_if_active(|| TreeUpdate { nodes: new, tree: first.then(|| TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus: at });
        // before the first question there is no tree, and then all of it has to come again
        if out.is_some() {
            (v.last, v.at, v.told) = (all.into_iter().collect(), at, Some(Instant::now()));
        }
        out
    });
    if let Some(n) = news { n.raise(); }
}

/// The wheel: its slices, and what the middle says. It is never in front, so nothing on it has the keyboard, and the
/// middle is read out by itself whenever it changes.
pub fn wheel(h: HWND, slices: &[(String, String)], middle: &str, side: f32) {
    if !on() { return; }
    let n = slices.len().max(1) as f32;
    let mut nodes: Vec<(NodeId, Node)> = slices.iter().enumerate().map(|(i, (label, says))| {
        let (sin, cos) = (i as f32 / n * std::f32::consts::TAU).sin_cos();
        let r = side * 0.2;
        let mut x = Node::new(Role::MenuItem);
        x.set_label(if says.is_empty() || says == label { label.clone() } else { format!("{label}, {says}") });
        x.set_bounds(bounds(area(side / 2.0 + sin * r - 30.0, side / 2.0 - cos * r - 15.0, 60.0, 30.0), 1.0));
        (key(i as u32), x)
    }).collect();
    nodes.push((NodeId(3), read(middle, area(side * 0.4, side * 0.45, side * 0.2, side * 0.1), 1.0, Live::Assertive)));
    pass(h, nodes, vec![], ROOT);
}

/// A card in the corner: its words, read out when it comes and when the work is done, and its button.
pub fn card(h: HWND, words: &str, ended: bool, button: &str, at: Area, scale: f32) {
    if !on() { return; }
    let first = !VOICES.with_borrow(|v| v.get(&(h.0 as isize)).is_some_and(|v| v.told.is_some()));
    let text = read(words, area(0.0, 0.0, at.x, at.y + at.h), scale, if first || ended { Live::Polite } else { Live::Off });
    let key_ = node(&Said { id: Some(1), kind: Some(Kind::Press), name: button.into(), live: false, area: at, place: 0, how: "" }, scale);
    pass(h, vec![(NodeId(3 + ended as u64), text), (key(1), key_)], vec![], ROOT);
}
fn read(words: &str, a: Area, scale: f32, live: Live) -> Node {
    let mut n = Node::new(Role::Label);
    n.set_value(words);
    n.set_bounds(bounds(a, scale));
    n.set_live(live);
    n
}
fn bounds(a: Area, scale: f32) -> Rect {
    let k = scale as f64;
    Rect { x0: a.x as f64 * k, y0: a.y as f64 * k, x1: (a.x + a.w) as f64 * k, y1: (a.y + a.h) as f64 * k }
}

/// For looking over all names at once: `GYRE_TOLD` is a folder that gets a list of every control in a picture.
#[cfg(debug_assertions)]
fn note(h: HWND, said: &[Said]) {
    let Some(f) = std::env::var_os("GYRE_TOLD") else { return };
    let mut title = [0u16; 200];
    let n = unsafe { GetWindowTextW(h, &mut title) } as usize;
    let title = String::from_utf16_lossy(&title[..n]);
    let all: String = said.iter().map(|s| format!("{title}\t{}\t{}\t{}\t{:?}\n", s.id.map_or("-".into(), |i| i.to_string()), s.how, s.name.replace('\n', " "), s.kind)).collect();
    let _ = std::fs::write(std::path::Path::new(&f).join(format!("{}.txt", std::process::id())), all);
}
/// Pictures say everything when they are told to write it down.
#[cfg(debug_assertions)]
pub fn listen_for_notes() {
    if std::env::var_os("GYRE_TOLD").is_some() { LISTENS.store(true, Relaxed); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_get_their_names_from_what_is_drawn() {
        let word = |t: &str, x, y, w, place| Word { text: t.into(), area: area(x, y, w, 18.0), clip: None, place, live: false };
        let told = |id, kind, a, place| Told { id, kind, area: a, clip: None, group: 0, own: false, place };
        let list = [
            told(1, Kind::Press, area(10.0, 10.0, 100.0, 40.0), 1),
            told(2, Kind::Slide { now: 1.0, min: 0.0, max: 2.0, step: 0.0 }, area(10.0, 100.0, 300.0, 24.0), 4),
            told(3, Kind::Fold(false), area(200.0, 150.0, 100.0, 36.0), 6),
            told(4, Kind::Press, area(400.0, 10.0, 200.0, 200.0), 8),
            told(5, Kind::Press, area(570.0, 20.0, 20.0, 20.0), 9),
        ];
        let words = vec![word("Save", 40.0, 20.0, 40.0, 2), word("Glow", 10.0, 78.0, 40.0, 3), word("1.00", 270.0, 78.0, 40.0, 3), word("Folder", 10.0, 160.0, 50.0, 5), word("Downloads", 210.0, 160.0, 70.0, 7), word("Cat.jpg", 420.0, 180.0, 60.0, 10), word("Hello", 10.0, 300.0, 60.0, 11)];
        let all = name_all(&list, &[(5, "Remove".into())], words);
        let name = |id| all.iter().find(|s| s.id == Some(id)).unwrap().name.as_str();
        assert_eq!([name(1), name(2), name(3), name(4), name(5)], ["Save", "Glow", "Folder, Downloads", "Cat.jpg", "Remove"]);
        let free: Vec<&str> = all.iter().filter(|s| s.id.is_none()).map(|s| s.name.as_str()).collect();
        assert_eq!(free, ["1.00", "Hello"], "a word that became a name is not read twice");
    }

    #[test]
    fn a_list_does_not_name_what_it_scrolls_under() {
        let view = Some(area(0.0, 100.0, 300.0, 200.0));
        let told = [Told { id: 1, kind: Kind::Press, area: area(0.0, 40.0, 300.0, 40.0), clip: None, group: 0, own: false, place: 1 }, Told { id: 2, kind: Kind::Press, area: area(0.0, 45.0, 300.0, 40.0), clip: view, group: 0, own: false, place: 3 }];
        let word = |t: &str, clip, place| Word { text: t.into(), area: area(20.0, 52.0, 60.0, 18.0), clip, place, live: false };
        let all = name_all(&told, &[], vec![word("Back", None, 2), word("First row", view, 4)]);
        assert_eq!([all[0].name.as_str(), all[1].name.as_str()], ["Back", "First row"]);
    }

    #[test]
    fn the_caret_of_a_field_has_a_place() {
        let mut n = Node::new(Role::MultilineTextInput);
        let all = rows(7, "h\u{e9} you\nthere", 8, 0, &mut n);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].1.value(), Some("h\u{e9} you\n"));
        assert_eq!(all[0].1.character_lengths(), [1, 2, 1, 1, 1, 1, 1]);
        assert_eq!(all[0].1.word_starts(), [0, 3]);
        let s = n.text_selection().unwrap();
        assert_eq!((s.anchor.node, s.anchor.character_index, s.focus.node, s.focus.character_index), (all[0].0, 0, all[1].0, 1));
    }

    #[test]
    fn arrow_keys_take_sensible_steps() {
        assert_eq!(stride(0.0, 10.0, 1.0), 1.0);
        assert!((stride(0.0, 2.0, 0.0) - 0.04).abs() < 1e-6);
        assert!(stride(0.0, 5000.0, 1.0) >= 45.0);
    }
}
