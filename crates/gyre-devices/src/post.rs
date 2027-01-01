//! What is sent and what comes in.

use crate::circle::now;
use crate::wire::{hear, long, parts, safe, say, Head, Item, Msg, PART};
use crate::{Inner, News};
use anyhow::{anyhow, bail, Context, Result};
use bytes::Bytes;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, Notify};
use tokio_util::sync::CancellationToken;

/// As much is read and written at a time.
const PIECE: usize = 1 << 20;
/// So many parts travel side by side on one line.
const LANES: usize = 3;
/// One line keeps one core busy at about 130 MB a second. More lines make more of a fast network.
const LINES: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Is {
    /// The other device is not there. It goes on by itself.
    Waits,
    /// Somebody has to say yes.
    Asks,
    Runs,
    Paused,
    Done,
    Refused,
    Failed,
    Stopped,
}
impl Is {
    pub fn over(self) -> bool {
        matches!(self, Is::Done | Is::Refused | Is::Failed | Is::Stopped)
    }
}

/// Something of this device, not of the way: trying again does not help.
#[derive(Debug)]
struct Here(String);
impl std::fmt::Display for Here {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for Here {}
fn here(t: impl Into<String>) -> anyhow::Error { anyhow::Error::new(Here(t.into())) }

pub struct Parcel {
    pub id: String,
    /// The other device.
    pub peer: String,
    pub name: String,
    pub out: bool,
    /// Whether the other device belongs to the same person.
    pub mine: bool,
    /// What was picked, when this device sends.
    pub from: Vec<PathBuf>,
    /// Where it goes, when this device receives.
    pub to: PathBuf,
    /// Words in place of files.
    pub text: String,
    /// A small picture of the first file, as JPEG in Base64.
    pub small: String,
    pub born: u64,
    list: OnceLock<Vec<Item>>,
    pub have: AtomicU64,
    state: Mutex<State>,
    stop: Mutex<CancellationToken>,
    /// Yes or no to something that wants in.
    word: Mutex<Option<bool>>,
    nod: Notify,
    /// Parts that are still missing.
    left: AtomicUsize,
    /// What arrived, by file and part: the bytes, and whether the part is whole. `left` changes only under this lock.
    got: Mutex<HashMap<(u32, u32), (u32, bool)>>,
    pace: Mutex<(Option<Instant>, u64, f64)>,
}

struct State {
    is: Is,
    why: String,
    /// What arrived. Empty for what was sent.
    files: Vec<PathBuf>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    id: String,
    peer: String,
    name: String,
    out: bool,
    mine: bool,
    from: Vec<PathBuf>,
    to: PathBuf,
    text: String,
    small: String,
    born: u64,
    list: Vec<Item>,
    is: Is,
    why: String,
    files: Vec<PathBuf>,
}

impl Parcel {
    #[allow(clippy::too_many_arguments)]
    fn new(id: String, peer: &str, name: &str, out: bool, mine: bool, from: Vec<PathBuf>, to: PathBuf, text: String, small: String) -> Parcel {
        Parcel {
            id, peer: peer.into(), name: name.into(), out, mine, from, to, text, small, born: now(), list: OnceLock::new(), have: AtomicU64::new(0),
            state: Mutex::new(State { is: Is::Waits, why: String::new(), files: vec![] }), stop: Mutex::new(CancellationToken::new()), word: Mutex::new(None), nod: Notify::new(),
            left: AtomicUsize::new(0), got: Default::default(), pace: Mutex::new((None, 0, 0.0)),
        }
    }
    pub fn is(&self) -> Is { self.state.lock().is }
    /// For pictures: look like this.
    #[doc(hidden)]
    pub fn pose(&self, is: Is) { self.set(is, ""); }
    /// A person here has to say yes or no first.
    pub fn wants(&self) -> bool { !self.out && self.is() == Is::Asks && self.word.lock().is_none() }
    pub fn why(&self) -> String { self.state.lock().why.clone() }
    pub fn files(&self) -> Vec<PathBuf> { self.state.lock().files.clone() }
    pub fn items(&self) -> &[Item] { self.list.get().map_or(&[], |l| l) }
    pub fn total(&self) -> u64 { self.items().iter().map(|i| i.size).sum() }
    /// How many files, without the folders around them.
    pub fn count(&self) -> usize { self.items().iter().filter(|i| !i.folder).count() }
    /// The names at the top, as the person sees them.
    pub fn tops(&self) -> Vec<String> {
        if self.items().is_empty() { return self.from.iter().map(|p| leaf(p)).collect(); }
        let mut v: Vec<String> = vec![];
        for i in self.items() {
            let t = i.path.split('/').next().unwrap_or_default();
            if v.last().is_none_or(|l| l != t) { v.push(t.into()); }
        }
        v.dedup();
        v
    }
    /// The way as a share of one.
    pub fn at(&self) -> f32 {
        let t = self.total();
        if self.is() == Is::Done { 1.0 } else if t == 0 { 0.0 } else { (self.have.load(Relaxed) as f64 / t as f64).min(1.0) as f32 }
    }
    /// Bytes in a second, calmed.
    pub fn speed(&self) -> f64 {
        if self.is() != Is::Runs { *self.pace.lock() = (None, 0, 0.0); return 0.0; }
        let (mut p, have) = (self.pace.lock(), self.have.load(Relaxed));
        match p.0 {
            None => *p = (Some(Instant::now()), have, 0.0),
            Some(t) if t.elapsed() > Duration::from_millis(250) => {
                let v = have.saturating_sub(p.1) as f64 / t.elapsed().as_secs_f64();
                *p = (Some(Instant::now()), have, if p.2 == 0.0 { v } else { p.2 * 0.75 + v * 0.25 });
            }
            _ => {}
        }
        p.2
    }
    fn set(&self, is: Is, why: &str) {
        let mut s = self.state.lock();
        (s.is, s.why) = (is, why.into());
    }
    /// Only while nobody ended it.
    fn step(&self, is: Is, why: &str) {
        let mut s = self.state.lock();
        if !s.is.over() && s.is != Is::Paused { (s.is, s.why) = (is, why.into()); }
    }
    fn work(&self) -> PathBuf { self.to.join(format!(".gyre-{}", self.id)) }

    fn keep(&self) -> Kept {
        let s = self.state.lock();
        Kept { id: self.id.clone(), peer: self.peer.clone(), name: self.name.clone(), out: self.out, mine: self.mine, from: self.from.clone(), to: self.to.clone(), text: self.text.clone(), small: self.small.clone(), born: self.born, list: self.items().to_vec(), is: s.is, why: s.why.clone(), files: s.files.clone() }
    }
    fn back(k: Kept) -> Parcel {
        let mut p = Parcel::new(k.id, &k.peer, &k.name, k.out, k.mine, k.from, k.to, k.text, k.small);
        p.born = k.born;
        // what came in was allowed before
        if !k.out && !matches!(k.is, Is::Asks) { *p.word.lock() = Some(true); }
        *p.state.lock() = State { is: if matches!(k.is, Is::Runs | Is::Asks) { Is::Waits } else { k.is }, why: k.why, files: k.files };
        if !k.list.is_empty() { let _ = p.list.set(k.list); }
        if !p.out && !p.is().over() { p.remember(); }
        p
    }
    /// Read from the folder of parts what arrived before.
    fn remember(&self) {
        let w = self.work();
        let mut lock = self.got.lock();
        let mut got = HashMap::new();
        for (i, it) in self.items().iter().enumerate().filter(|i| !i.1.folder) {
            if parts(it.size) == 1 {
                let n = w.join(i.to_string()).metadata().map_or(0, |m| m.len());
                if n > 0 && n <= it.size { got.insert((i as u32, 0), (n as u32, n == it.size)); }
            } else if let Ok(b) = std::fs::read(w.join(format!("{i}.map"))) {
                for c in b.chunks_exact(8) {
                    let (k, n) = (u32::from_le_bytes([c[0], c[1], c[2], c[3]]), u32::from_le_bytes([c[4], c[5], c[6], c[7]]));
                    if k < parts(it.size) && n > 0 && n <= long(it.size, k) { got.insert((i as u32, k), (n, n == long(it.size, k))); }
                }
            }
        }
        self.have.store(got.values().map(|n| n.0 as u64).sum(), Relaxed);
        self.left.store(self.items().iter().filter(|i| !i.folder).map(|i| parts(i.size) as usize).sum::<usize>() - got.values().filter(|n| n.1).count(), Relaxed);
        *lock = got;
    }
    /// A part begins to come in. False when it is there already.
    fn begin(&self, item: u32, part: u32, from: u32) -> bool {
        let mut got = self.got.lock();
        let old = got.get(&(item, part)).copied().unwrap_or((0, false));
        if old.1 { return false; }
        // one that comes again is not counted twice
        if old.0 > from { self.have.fetch_sub((old.0 - from) as u64, Relaxed); }
        got.insert((item, part), (from, false));
        true
    }
    /// So much of a part is on the disk while the rest still comes in. Many parts are open at a time, and without this
    /// all of them would begin again after a sudden end.
    fn far(&self, item: u32, part: u32, n: u32) {
        let size = self.items()[item as usize].size;
        let mut got = self.got.lock();
        if n >= long(size, part) || got.get(&(item, part)).is_some_and(|o| o.1 || o.0 >= n) { return; }
        let prior = got.insert((item, part), (n, false)).map_or(0, |v| v.0);
        self.jot(item, part, n);
        // Queued network buffers are not resumable. Count only the written prefix.
        self.have.fetch_add((n - prior) as u64, Relaxed);
    }
    /// One line in the list of what arrived. A small file needs none, its length says it.
    fn jot(&self, item: u32, part: u32, n: u32) {
        if parts(self.items()[item as usize].size) < 2 || n == 0 { return; }
        let mut b = part.to_le_bytes().to_vec();
        b.extend(n.to_le_bytes());
        let f = std::fs::OpenOptions::new().create(true).append(true).open(self.work().join(format!("{item}.map")));
        let _ = f.and_then(|mut f| f.write_all(&b));
    }
    /// Note how far this part is. True when it was the last one.
    fn note(&self, item: u32, part: u32, n: u32) -> bool {
        let size = self.items()[item as usize].size;
        let whole = n == long(size, part);
        let mut got = self.got.lock();
        let (prior, done) = got.get(&(item, part)).copied().unwrap_or_default();
        if done || n < prior { return false; }
        got.insert((item, part), (n, whole));
        self.jot(item, part, n);
        self.have.fetch_add((n - prior) as u64, Relaxed);
        whole && self.left.fetch_sub(1, Relaxed) == 1
    }
}

fn leaf(p: &Path) -> String {
    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().trim_end_matches(['\\', ':']).to_string()
}
fn changed(m: &std::fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

/// Everything in these files and folders, with the places to read it from.
fn pack(from: &[PathBuf], stop: &CancellationToken) -> Result<(Vec<Item>, Vec<PathBuf>)> {
    let (mut items, mut places, mut tops) = (vec![], vec![], std::collections::HashSet::new());
    for f in from {
        // two files with the same name from different folders
        let (name, mut top, mut n) = (leaf(f), leaf(f), 2);
        while !tops.insert(top.to_lowercase()) {
            top = match name.rsplit_once('.').filter(|p| !p.0.is_empty() && f.is_file()) { Some((a, b)) => format!("{a} ({n}).{b}"), None => format!("{name} ({n})") };
            n += 1;
        }
        let mut open = vec![(f.clone(), top)];
        while let Some((p, path)) = open.pop() {
            if stop.is_cancelled() { bail!("stopped"); }
            let m = p.metadata().map_err(|_| here(format!("{} is not there any more", leaf(&p))))?;
            if m.is_dir() {
                // a link to another folder could lead in a circle
                if p != *f && p.symlink_metadata().is_ok_and(|m| m.is_symlink()) { continue; }
                items.push(Item { path: path.clone(), size: 0, at: 0, folder: true });
                places.push(p.clone());
                let mut inside: Vec<PathBuf> = std::fs::read_dir(&p).map_err(|_| here(format!("{} cannot be opened", leaf(&p))))?.flatten().map(|e| e.path()).collect();
                inside.sort();
                for i in inside.into_iter().rev() { let l = leaf(&i); open.push((i, format!("{path}/{l}"))); }
            } else {
                items.push(Item { path, size: m.len(), at: changed(&m), folder: false });
                places.push(p);
            }
        }
    }
    if items.is_empty() { return Err(here("There is nothing to send")); }
    Ok((items, places))
}

/// Room left on the drive of this folder.
#[cfg(windows)]
fn room(dir: &Path) -> u64 {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};
    let mut n = 0u64;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut n), None, None) }.map_or(u64::MAX, |_| n)
}
#[cfg(not(windows))]
fn room(_: &Path) -> u64 { u64::MAX }

#[cfg(windows)]
fn hide(p: &Path) {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN}};
    unsafe { let _ = SetFileAttributesW(&HSTRING::from(p.as_os_str()), FILE_ATTRIBUTE_HIDDEN); }
}
#[cfg(not(windows))]
fn hide(_: &Path) {}

/// A name in this folder that is not taken.
pub fn free(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() { return p; }
    let (a, b) = match name.rsplit_once('.').filter(|p| !p.0.is_empty()) { Some((a, b)) => (a, format!(".{b}")), None => (name, String::new()) };
    (2..).map(|n| dir.join(format!("{a} ({n}){b}"))).find(|p| !p.exists()).expect("numbers do not end")
}

impl Inner {
    fn file(&self) -> PathBuf { self.home.join("parcels.json") }

    /// Remember what is under way, so it goes on after a restart.
    pub(crate) fn keep(&self) {
        let mut v = self.parcels.lock().clone();
        // of what is over, the last ones are enough
        let mut over = 0;
        v.reverse();
        v.retain(|p| !p.is().over() || { over += 1; over <= 40 });
        v.reverse();
        let k: Vec<Kept> = v.iter().map(|p| p.keep()).collect();
        let _g = self.writes.lock();
        if k.is_empty() { let _ = std::fs::remove_file(self.file()); return; }
        let new = self.file().with_extension("new");
        if serde_json::to_vec(&k).is_ok_and(|b| std::fs::write(&new, b).is_ok()) { let _ = std::fs::rename(new, self.file()); }
    }
    pub(crate) fn read_back(&self) {
        let Some(k) = std::fs::read(self.file()).ok().and_then(|b| serde_json::from_slice::<Vec<Kept>>(&b).ok()) else { return };
        *self.parcels.lock() = k.into_iter().map(|k| Arc::new(Parcel::back(k))).collect();
    }

    fn change(&self, p: &Arc<Parcel>, is: Is, why: &str) {
        p.set(is, why);
        self.keep();
        (self.ear)(if is.over() { News::Over(p.clone()) } else { News::Changed });
    }

    pub(crate) fn post(self: &Arc<Self>, peer: &str, from: Vec<PathBuf>, text: String, small: Option<Vec<u8>>) -> Result<Arc<Parcel>> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let (card, mine) = self.circle.lock().knows(peer).context("This device is not linked any more")?;
        let id = blake3::hash(&iroh::SecretKey::generate().to_bytes()).to_hex()[..20].to_string();
        let p = Arc::new(Parcel::new(id, peer, &card.name, true, mine, from, PathBuf::new(), text, small.filter(|s| s.len() < 60_000).map(|s| STANDARD.encode(s)).unwrap_or_default()));
        self.parcels.lock().push(p.clone());
        self.keep();
        self.go(&p);
        Ok(p)
    }

    /// Send it, or go on sending.
    pub(crate) fn go(self: &Arc<Self>, p: &Arc<Parcel>) {
        let stop = CancellationToken::new();
        *p.stop.lock() = stop.clone();
        p.set(Is::Waits, "");
        let (me, p) = (self.clone(), p.clone());
        self.rt.spawn(async move {
            let mut wait = 1.0f32;
            loop {
                let r = tokio::select! { _ = stop.cancelled() => return, r = me.send(&p, &stop) => r };
                match r {
                    Ok(None) => return me.change(&p, Is::Done, ""),
                    Ok(Some(why)) => return me.change(&p, Is::Refused, &why),
                    Err(e) if e.is::<Here>() || e.is::<crate::Unknown>() => return me.change(&p, Is::Failed, &e.to_string()),
                    Err(e) => {
                        if p.is() == Is::Runs { wait = 1.0; }
                        p.step(Is::Waits, &format!("{e:#}"));
                        (me.ear)(News::Changed);
                    }
                }
                tokio::select! { _ = stop.cancelled() => return, _ = me.wake.notified() => {}, _ = tokio::time::sleep(Duration::from_secs_f32(wait)) => {} }
                wait = (wait * 1.6).min(15.0);
            }
        });
    }

    /// None when everything arrived, or why the other side does not want it.
    async fn send(self: &Arc<Self>, p: &Arc<Parcel>, stop: &CancellationToken) -> Result<Option<String>> {
        let places = if p.text.is_empty() {
            let (from, stop) = (p.from.clone(), stop.clone());
            let (items, places) = tokio::task::spawn_blocking(move || pack(&from, &stop)).await??;
            if let Err(_new) = p.list.set(items.clone()) {
                // the other side has half of something else
                if p.items() != items { return Err(here("The files changed in the meantime")); }
            }
            places
        } else { vec![] };
        let c = self.line(&p.peer).await?;
        let (mut s, mut r) = c.open_bi().await?;
        p.step(Is::Asks, "");
        (self.ear)(News::Changed);
        say(&mut s, &Msg::Offer { id: p.id.clone(), items: p.items().to_vec(), text: p.text.clone(), small: p.small.clone() }).await?;
        let have = match hear::<Msg>(&mut r).await? {
            Msg::Yes { have } => have,
            Msg::No { why } => return Ok(Some(why)),
            Msg::Done => return Ok(None),
            _ => bail!("strange answer"),
        };
        let have: HashMap<(u32, u32), u32> = have.into_iter().map(|(i, k, n)| ((i, k), n)).collect();
        p.have.store(have.values().map(|n| *n as u64).sum(), Relaxed);
        p.step(Is::Runs, "");
        (self.ear)(News::Changed);
        let mut open = VecDeque::new();
        for (i, it) in p.items().iter().enumerate().filter(|i| !i.1.folder) {
            for k in 0..parts(it.size) {
                let n = have.get(&(i as u32, k)).copied().unwrap_or(0);
                if n < long(it.size, k) || it.size == 0 { open.push_back((i as u32, k, n)); }
            }
        }
        let much = p.total().saturating_sub(p.have.load(Relaxed)) > 8 * PART;
        let load = Arc::new(Load { p: p.clone(), places, open: Mutex::new(open), away: AtomicUsize::new(0), lines: Default::default() });
        // these end with the set, however this function ends
        let mut lanes = tokio::task::JoinSet::new();
        for _ in 0..LANES { lanes.spawn(load.clone().lane(c.clone())); }
        // more lines only where nobody else has to carry them
        if much && matches!(self.way(&p.peer), crate::Way::Direct(_)) {
            for _ in 1..LINES {
                let (me, load) = (self.clone(), load.clone());
                lanes.spawn(async move {
                    let Ok(c) = me.more(&load.p.peer).await else { return Ok(()) };
                    load.lines.lock().push(c.clone());
                    let mut lanes = tokio::task::JoinSet::new();
                    for _ in 0..LANES { lanes.spawn(load.clone().lane(c.clone())); }
                    // the first line does what these cannot
                    while let Some(l) = lanes.join_next().await { if let Ok(Err(e)) = l { if e.is::<Here>() { return Err(e); } } }
                    Ok(())
                });
            }
        }
        let said = loop {
            // begun once for every message, because half a message cannot be begun again
            let mut one = Box::pin(hear::<Msg>(&mut r));
            let m = loop {
                tokio::select! {
                    m = &mut one => break m?,
                    Some(l) = lanes.join_next() => l??,
                }
            };
            // what lies in the buffers of this device is not there yet, so the other side counts
            match m { Msg::Far { have } => p.have.store(have, Relaxed), m => break m }
        };
        match said {
            Msg::Done => Ok(None),
            Msg::No { why } => Ok(Some(why)),
            _ => bail!("strange answer"),
        }
    }

    /// Something wants in.
    pub(crate) async fn offered(self: &Arc<Self>, peer: &str, s: &mut SendStream, r: &mut RecvStream, (id, items, text, small): (String, Vec<Item>, String, String)) -> Result<()> {
        let (card, mine) = self.circle.lock().knows(peer).context("unknown")?;
        let sound = id.len() == 20 && id.bytes().all(|b| b.is_ascii_hexdigit());
        if !sound || items.len() > 500_000 || items.iter().any(|i| safe(&i.path).is_none()) || items.iter().try_fold(0u64, |a, i| a.checked_add(i.size)).is_none() {
            return say(s, &Msg::No { why: "These names cannot be written here".into() }).await;
        }
        let old = self.parcels.lock().iter().find(|p| !p.out && p.peer == peer && p.id == id).cloned();
        let fresh = old.is_none();
        let p = match old {
            Some(p) if p.items() != items => return say(s, &Msg::No { why: "The files changed in the meantime".into() }).await,
            Some(p) => p,
            None => {
                let to = self.set.lock().folder.clone();
                let p = Parcel::new(id, peer, &card.name, false, mine, vec![], to, text.chars().take(1_000_000).collect(), if small.len() < 90_000 { small } else { String::new() });
                let _ = p.list.set(items);
                let p = Arc::new(p);
                self.parcels.lock().push(p.clone());
                p
            }
        };
        match p.is() {
            Is::Done => return say(s, &Msg::Done).await,
            Is::Refused | Is::Stopped => return say(s, &Msg::No { why: String::new() }).await,
            _ => {}
        }
        if !p.text.is_empty() {
            say(s, &Msg::Done).await?;
            self.change(&p, Is::Done, "");
            return Ok(());
        }
        let ask = if mine { self.set.lock().ask_mine } else { self.set.lock().ask_friends };
        if !ask && p.word.lock().is_none() { *p.word.lock() = Some(true); }
        // a new token, in case the last way broke
        let stop = CancellationToken::new();
        std::mem::replace(&mut *p.stop.lock(), stop.clone()).cancel();
        if fresh || p.word.lock().is_none() {
            p.set(Is::Asks, "");
            self.keep();
            if fresh { (self.ear)(News::Comes(p.clone())); }
        }
        while p.word.lock().is_none() {
            tokio::select! {
                _ = p.nod.notified() => {}
                _ = stop.cancelled() => return Ok(()),
                // the other side gave up waiting, or went away
                _ = gone(r) => { p.step(Is::Waits, ""); (self.ear)(News::Changed); return Ok(()); }
            }
        }
        if *p.word.lock() == Some(false) {
            say(s, &Msg::No { why: String::new() }).await?;
            return Ok(());
        }
        let q = p.clone();
        match tokio::task::spawn_blocking(move || ready(&q)).await? {
            Ok(()) => {}
            Err(e) => {
                let why = format!("{e:#}");
                say(s, &Msg::No { why: why.clone() }).await?;
                self.change(&p, Is::Failed, &why);
                return Ok(());
            }
        };
        let have: Vec<(u32, u32, u32)> = p.got.lock().iter().map(|(k, n)| (k.0, k.1, n.0)).collect();
        p.set(Is::Runs, "");
        (self.ear)(News::Changed);
        say(s, &Msg::Yes { have }).await?;
        let mut tell = tokio::time::interval(Duration::from_millis(150));
        let mut told = 0;
        while p.left.load(Relaxed) > 0 {
            tokio::select! {
                _ = p.nod.notified() => {}
                _ = tell.tick() => {
                    let have = p.have.load(Relaxed);
                    if have != told { told = have; if say(s, &Msg::Far { have }).await.is_err() { p.step(Is::Waits, ""); (self.ear)(News::Changed); return Ok(()); } }
                }
                _ = stop.cancelled() => { if p.is() == Is::Stopped { let _ = say(s, &Msg::No { why: String::new() }).await; } return Ok(()); }
                _ = gone(r) => { p.step(Is::Waits, ""); (self.ear)(News::Changed); return Ok(()); }
            }
            if p.is() == Is::Failed { return say(s, &Msg::No { why: p.why() }).await; }
        }
        let q = p.clone();
        match tokio::task::spawn_blocking(move || place(&q)).await? {
            Ok(f) => {
                p.state.lock().files = f;
                self.change(&p, Is::Done, "");
                say(s, &Msg::Done).await
            }
            Err(e) => {
                let why = format!("{e:#}");
                self.change(&p, Is::Failed, &why);
                say(s, &Msg::No { why }).await
            }
        }
    }

    /// One file comes in.
    pub(crate) async fn comes(self: &Arc<Self>, peer: &str, mut r: RecvStream) -> Result<()> {
        let h: Head = hear(&mut r).await?;
        let p = self.parcels.lock().iter().find(|p| !p.out && p.peer == peer && p.id == h.id).cloned().context("nobody asked for this")?;
        let it = p.items().get(h.item as usize).filter(|i| !i.folder && h.part < parts(i.size)).context("no such file")?.clone();
        let whole = long(it.size, h.part);
        if p.is() != Is::Runs || h.from > whole { bail!("not now"); }
        if !p.begin(h.item, h.part, h.from) {
            // the word that it arrived was lost on the way
            let _ = r.read_to_end(PART as usize).await;
            return Ok(());
        }
        let stop = p.stop.lock().clone();
        let (send, mut take) = mpsc::channel::<Vec<u8>>(2);
        let path = p.work().join(h.item.to_string());
        let start = h.part as u64 * PART + h.from as u64;
        let (q, item, part, mut there) = (p.clone(), h.item, h.part, h.from);
        let write = tokio::task::spawn_blocking(move || -> Result<()> {
            let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(&path)?;
            f.seek(SeekFrom::Start(start))?;
            while let Some(b) = take.blocking_recv() {
                f.write_all(&b)?;
                there += b.len() as u32;
                q.far(item, part, there);
            }
            Ok(())
        });
        let mut got = h.from;
        let r = tokio::select! {
            _ = stop.cancelled() => Ok(()),
            r = async {
                loop {
                    // one byte more than there should be is noticed
                    let mut b = vec![0u8; PIECE.min((whole - got).max(1) as usize)];
                    let (mut n, mut end) = (0, false);
                    while n < b.len() {
                        match r.read(&mut b[n..]).await { Ok(Some(k)) => n += k, Ok(None) => { end = true; break; } Err(_) => { end = true; break; } }
                    }
                    b.truncate(n);
                    if got as usize + n > whole as usize { bail!("more than was said"); }
                    if n > 0 && send.send(b).await.is_err() { break; }
                    got += n as u32;
                    if end { break; }
                }
                Ok(())
            } => r,
        };
        drop(send);
        if let Err(e) = write.await? {
            p.set(Is::Failed, &if room(&p.to) < PIECE as u64 { "The drive is full".to_string() } else { format!("It could not be written: {e}") });
            p.nod.notify_one();
            self.keep();
            return Ok(());
        }
        r?;
        if p.note(h.item, h.part, got) { p.nod.notify_one(); }
        Ok(())
    }

    // ---------- what a person can do ----------
    pub(crate) fn answer(self: &Arc<Self>, p: &Arc<Parcel>, yes: bool) {
        *p.word.lock() = Some(yes);
        p.nod.notify_one();
        if !yes { self.change(p, Is::Refused, ""); }
    }
    pub(crate) fn pause(self: &Arc<Self>, p: &Arc<Parcel>) {
        if !p.out || p.is().over() { return; }
        p.stop.lock().cancel();
        self.change(p, Is::Paused, "");
    }
    pub(crate) fn cancel(self: &Arc<Self>, p: &Arc<Parcel>) {
        if !p.is().over() { self.change(p, Is::Stopped, ""); }
        p.stop.lock().cancel();
        if !p.out && !p.id.is_empty() {
            let w = p.work();
            // the writers let go first
            self.rt.spawn(async move {
                for _ in 0..20 {
                    if !w.exists() || std::fs::remove_dir_all(&w).is_ok() { break; }
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
            });
        } else if p.out && p.is() == Is::Stopped {
            // tell the other side, which would wait otherwise
            let (me, p) = (self.clone(), p.clone());
            self.rt.spawn(async move { if let Some(c) = me.open_line(&p.peer) { let _ = me.stopped(&c, &p.id).await; } });
        }
    }
    async fn stopped(&self, c: &Connection, id: &str) -> Result<()> {
        let (mut s, _r) = c.open_bi().await?;
        say(&mut s, &Msg::No { why: id.into() }).await?;
        s.finish()?;
        let _ = tokio::time::timeout(Duration::from_secs(5), s.stopped()).await;
        Ok(())
    }
    /// The other side does not send this any more.
    pub(crate) fn called_off(self: &Arc<Self>, peer: &str, id: &str) {
        let p = self.parcels.lock().iter().find(|p| !p.out && p.peer == peer && p.id == id && !p.is().over()).cloned();
        if let Some(p) = p { self.cancel(&p); }
    }
}

/// Waits until the other side closes this stream.
async fn gone(r: &mut RecvStream) {
    let mut b = [0u8; 1];
    let _ = r.read(&mut b).await;
}

/// What several lines carry together.
struct Load {
    p: Arc<Parcel>,
    places: Vec<PathBuf>,
    /// File, part, and how much of it is there.
    open: Mutex<VecDeque<(u32, u32, u32)>>,
    /// Parts that are on their way. One that breaks off comes back into the queue.
    away: AtomicUsize,
    /// These stay open until everything is confirmed.
    lines: Mutex<Vec<Connection>>,
}
/// A part, and whether it arrived.
type Told = ((u32, u32, u32), bool);

impl Load {
    async fn lane(self: Arc<Self>, c: Connection) -> Result<()> {
        // parts that are sent but not confirmed yet
        let mut said = tokio::task::JoinSet::new();
        let r = self.clone().run(&c, &mut said).await;
        while let Some(x) = said.join_next().await { self.told(x); }
        r
    }
    async fn run(self: Arc<Self>, c: &Connection, said: &mut tokio::task::JoinSet<Told>) -> Result<()> {
        loop {
            while let Some(x) = said.try_join_next() { self.told(x); }
            // small files need no waiting for each other, but there is an end to it
            if said.len() >= 128 { if let Some(x) = said.join_next().await { self.told(x); } }
            if let Some(e) = c.close_reason() { return Err(e.into()); }
            let next = { let mut o = self.open.lock(); let n = o.pop_front(); if n.is_some() { self.away.fetch_add(1, Relaxed); } n };
            let Some(u) = next else {
                if self.away.load(Relaxed) == 0 { return Ok(()); }
                tokio::select! { Some(x) = said.join_next() => self.told(x), _ = tokio::time::sleep(Duration::from_millis(30)) => {} }
                continue;
            };
            match self.one(c, u).await {
                Ok(s) => { said.spawn(async move { (u, matches!(s.stopped().await, Ok(None))) }); }
                Err(e) => { self.back(u); return Err(e); }
            }
        }
    }
    fn told(&self, x: Result<Told, tokio::task::JoinError>) {
        match x {
            Ok((_, true)) => { self.away.fetch_sub(1, Relaxed); }
            Ok((u, false)) => self.back(u),
            Err(_) => {}
        }
    }
    fn back(&self, u: (u32, u32, u32)) {
        self.open.lock().push_front(u);
        self.away.fetch_sub(1, Relaxed);
    }
    /// Send one part, or the rest of it.
    async fn one(&self, c: &Connection, (item, part, from): (u32, u32, u32)) -> Result<SendStream> {
        let (size, at) = (self.p.items()[item as usize].size, self.places[item as usize].clone());
        let mut s = c.open_uni().await?;
        say(&mut s, &Head { id: self.p.id.clone(), item, part, from }).await?;
        let (send, mut take) = mpsc::channel::<Result<Bytes>>(3);
        tokio::task::spawn_blocking(move || {
            let r = (|| -> Result<()> {
                let gone = |_| here(format!("{} cannot be read", leaf(&at)));
                let mut f = std::fs::File::open(&at).map_err(gone)?;
                f.seek(SeekFrom::Start(part as u64 * PART + from as u64)).map_err(gone)?;
                let mut left = (long(size, part) - from) as usize;
                while left > 0 {
                    let mut b = vec![0u8; PIECE.min(left)];
                    f.read_exact(&mut b).map_err(|_| here(format!("{} changed while it was sent", leaf(&at))))?;
                    left -= b.len();
                    // nobody listens any more
                    if send.blocking_send(Ok(b.into())).is_err() { return Ok(()); }
                }
                Ok(())
            })();
            if let Err(e) = r { let _ = send.blocking_send(Err(e)); }
        });
        while let Some(b) = take.recv().await { s.write_chunk(b?).await?; }
        s.finish()?;
        Ok(s)
    }
}

/// Make the folder where the parts wait, and say how much is there.
fn ready(p: &Parcel) -> Result<()> {
    std::fs::create_dir_all(&p.to).with_context(|| format!("There is no folder {}", p.to.display()))?;
    p.remember();
    let need = p.total().saturating_sub(p.have.load(Relaxed));
    if room(&p.to) < need.saturating_add(50 << 20) { bail!("The drive has too little room"); }
    let w = p.work();
    std::fs::create_dir_all(&w)?;
    hide(&w);
    Ok(())
}

/// Everything is there: give it its names. Nothing that is there already is replaced.
fn place(p: &Parcel) -> Result<Vec<PathBuf>> {
    let (w, mut tops) = (p.work(), Vec::<(String, PathBuf)>::new());
    for (i, it) in p.items().iter().enumerate() {
        let rel = safe(&it.path).ok_or_else(|| anyhow!("a name that cannot be written"))?;
        let mut parts = rel.components();
        let top = parts.next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        let base = match tops.iter().find(|t| t.0 == top) {
            Some(t) => t.1.clone(),
            None => { let f = free(&p.to, &top); tops.push((top, f.clone())); f }
        };
        let rest = parts.as_path();
        let dst = if rest.as_os_str().is_empty() { base } else { base.join(rest) };
        if it.folder { std::fs::create_dir_all(&dst)?; continue; }
        if let Some(d) = dst.parent() { std::fs::create_dir_all(d)?; }
        let part = w.join(i.to_string());
        if part.metadata().map_or(true, |m| m.len() != it.size) { bail!("{} did not arrive whole", it.path); }
        std::fs::rename(&part, &dst).with_context(|| format!("{} could not be written", it.path))?;
        if it.at > 0 { if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&dst) { let _ = f.set_modified(std::time::UNIX_EPOCH + Duration::from_millis(it.at)); } }
        // Windows asks before it starts a program that came from somebody else
        #[cfg(windows)]
        if !p.mine { let mut z = dst.into_os_string(); z.push(":Zone.Identifier"); let _ = std::fs::write(z, "[ZoneTransfer]\r\nZoneId=3\r\n"); }
    }
    let _ = std::fs::remove_dir_all(&w);
    Ok(tops.into_iter().map(|t| t.1).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_packed_and_placed() {
        let d = std::env::temp_dir().join(format!("gyre-post-{}", std::process::id()));
        for (p, t) in [("a/x.txt", "one"), ("b/x.txt", "three"), ("Trip/Day 1/p.jpg", "pic"), ("Trip/empty/.keep", "")] {
            std::fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
            std::fs::write(d.join(p), t).unwrap();
        }
        let (items, places) = pack(&[d.join("a/x.txt"), d.join("b/x.txt"), d.join("Trip")], &CancellationToken::new()).unwrap();
        assert_eq!(items.iter().map(|i| (i.path.as_str(), i.size, i.folder)).collect::<Vec<_>>(), [("x.txt", 3, false), ("x (2).txt", 5, false), ("Trip", 0, true), ("Trip/Day 1", 0, true), ("Trip/Day 1/p.jpg", 3, false), ("Trip/empty", 0, true), ("Trip/empty/.keep", 0, false)]);
        let to = d.join("in");
        std::fs::create_dir_all(to.join("Trip")).unwrap();
        let p = Parcel::new("0123456789abcdef0123".into(), "x", "X", false, false, vec![], to.clone(), String::new(), String::new());
        p.list.set(items).unwrap();
        assert_eq!(p.tops(), ["x.txt", "x (2).txt", "Trip"]);
        ready(&p).unwrap();
        assert_eq!(p.have.load(Relaxed), 0);
        assert!(p.begin(0,0,0));
        p.far(0,0,2);
        p.far(0,0,2);
        assert_eq!(p.have.load(Relaxed),2);
        assert!(p.begin(0,0,1));
        assert_eq!(p.have.load(Relaxed),1);
        p.note(0,0,3);
        p.note(0,0,3);
        assert_eq!(p.have.load(Relaxed),3);
        for (i, f) in places.iter().enumerate().filter(|f| f.1.is_file()) { std::fs::copy(f, p.work().join(i.to_string())).unwrap(); }
        let f = place(&p).unwrap();
        assert_eq!(f, [to.join("x.txt"), to.join("x (2).txt"), to.join("Trip (2)")]);
        assert_eq!(std::fs::read_to_string(to.join("Trip (2)/Day 1/p.jpg")).unwrap(), "pic");
        #[cfg(windows)]
        assert!(std::fs::read_to_string(format!("{}:Zone.Identifier", to.join("x.txt").display())).unwrap().contains("ZoneId=3"));
        assert!(!p.work().exists() && std::fs::read_dir(to.join("Trip")).unwrap().next().is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
