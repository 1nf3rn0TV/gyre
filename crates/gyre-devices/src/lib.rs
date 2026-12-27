//! Sends files straight from one device to another.
//!
//! Two devices are linked once, with a code or because both signed in with the same mail, and find each other
//! from then on in the same network or over the internet. Everything is encrypted from one end to the other. When no
//! direct way can be found, a relay passes the encrypted packets on, and cannot read them.

pub mod circle;
pub mod code;
pub mod mail;
mod post;
mod vault;
mod wire;

pub use circle::Card;
pub use mail::{number, Account, Web};
pub use post::{free, Is, Parcel};
pub use wire::safe as harmless;

use anyhow::{anyhow, bail, Context, Result};
use circle::{tidy, Circle};
use iroh::endpoint::{presets, Connection, QuicTransportConfig, RecvStream, SendStream, VarInt};
use iroh::{Endpoint, EndpointId, RelayMode, RelayUrl, SecretKey};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use wire::{hear, say, Link, Msg};

const POST: &[u8] = b"gyre/1";
/// More lines for one parcel, which carry files and nothing else.
const MORE: &[u8] = b"gyre-more/1";
const LINK: &[u8] = b"gyre-link/1";
/// How long a code works.
pub const LASTS: Duration = Duration::from_secs(600);
/// Said when a device calls that is not linked.
const STRANGER: u32 = 2;

/// Where devices are looked for.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Reach {
    #[default]
    Everywhere,
    /// Only in the same network. Nothing goes to any server.
    Near,
    Off,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Set {
    pub reach: Reach,
    /// A relay of one's own.
    pub relay: String,
    /// Where things go that come in.
    pub folder: PathBuf,
    /// Ask before something from my own devices comes in.
    pub ask_mine: bool,
    pub ask_friends: bool,
}

pub enum News {
    Changed,
    /// Something wants in. Its state is `Asks` when it needs an answer.
    Comes(Arc<Parcel>),
    Over(Arc<Parcel>),
    Linked(Card),
    /// Somebody typed the code this device shows. A person here has to say yes.
    Asks,
    /// This one signed in with the same mail and waits for a yes.
    Joins(Card),
    /// The others said no to this device.
    Refused,
    SignedOut,
    /// Another device took this one out.
    Out,
}

/// The way to a device.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Unknown,
    Looking,
    Away,
    /// Without anybody in between, with the time there and back in milliseconds.
    Direct(u32),
    Relay(u32),
}

#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub mine: bool,
    pub way: Way,
}

/// The other device does not know this one any more.
#[derive(Debug)]
pub(crate) struct Unknown(String);
impl std::fmt::Display for Unknown {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{} does not know this device any more. Link them again", self.0) }
}
impl std::error::Error for Unknown {}

struct Line {
    c: Connection,
    used: Instant,
    /// This device called.
    called: bool,
}

pub struct Invite {
    pub code: String,
    pub mine: bool,
    pub born: Instant,
    stop: CancellationToken,
    said: Mutex<Option<Result<Card, String>>>,
    asks: Mutex<Option<Card>>,
    word: Mutex<Option<bool>>,
    nod: Notify,
}
impl Invite {
    /// Whether it is for a device of the same person.
    pub fn mine(&self) -> bool { self.mine }
    /// None while it waits, then who came or what went wrong.
    pub fn said(&self) -> Option<Result<Card, String>> { self.said.lock().clone() }
    /// Who typed the code, until a person here answered.
    pub fn asks(&self) -> Option<Card> { self.asks.lock().clone() }
    pub fn answer(&self, yes: bool) {
        *self.word.lock() = Some(yes);
        *self.asks.lock() = None;
        self.nod.notify_one();
    }
    pub fn left(&self) -> Duration { LASTS.saturating_sub(self.born.elapsed()) }
}

/// Another device that was found with its code. Nothing is linked until `yes`.
pub struct Found {
    pub card: Card,
    pub mine: bool,
    c: Connection,
    s: SendStream,
    r: RecvStream,
}

pub(crate) struct Inner {
    pub home: PathBuf,
    pub rt: Handle,
    pub circle: Mutex<Circle>,
    pub set: Mutex<Set>,
    pub ear: Box<dyn Fn(News) + Send + Sync>,
    pub parcels: Mutex<Vec<Arc<Parcel>>>,
    pub writes: Mutex<()>,
    /// Something came online: whoever waits tries again.
    pub wake: Notify,
    end: tokio::sync::Mutex<Option<Endpoint>>,
    /// Every connection. Two devices that call each other at the same time have two.
    lines: Mutex<Vec<(String, Line)>>,
    looks: Mutex<HashMap<String, (bool, Instant)>>,
    invite: Mutex<Option<Arc<Invite>>>,
    web: Mutex<Option<(String, Web)>>,
    /// How far the clock of the server is ahead, in milliseconds.
    clock: std::sync::atomic::AtomicI64,
    asked: Mutex<Option<Instant>>,
    joins: Mutex<Vec<Card>>,
    joining: std::sync::atomic::AtomicBool,
}

pub struct Devices {
    inner: Arc<Inner>,
    rt: Option<tokio::runtime::Runtime>,
}

async fn endpoint(key: SecretKey, alpns: &[&[u8]], set: &Set) -> Result<Endpoint> {
    if set.reach == Reach::Off { bail!("Devices are turned off in the settings"); }
    #[cfg(test)]
    let win = std::env::var("GYRE_WIN").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(48 << 10) << 10;
    #[cfg(not(test))]
    let win = 48 << 20;
    let t = QuicTransportConfig::builder()
        .max_concurrent_uni_streams(VarInt::from_u32(32))
        .stream_receive_window(VarInt::from_u32(16 << 20))
        .receive_window(VarInt::from_u32(48 << 20))
        .send_window(win)
        .build();
    let near = set.reach == Reach::Near;
    let mut b = if near { Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled) } else { Endpoint::builder(presets::N0) };
    if !near && !set.relay.trim().is_empty() {
        b = b.relay_mode(RelayMode::custom([RelayUrl::from_str(set.relay.trim()).context("The address of your relay is not one")?]));
    }
    #[cfg(test)]
    if std::env::var_os("GYRE_RELAY").is_some() {
        // nothing but the relay, as behind a strict firewall
        return Ok(b.clear_ip_transports().secret_key(key).alpns(alpns.iter().map(|a| a.to_vec()).collect()).transport_config(t).bind().await?);
    }
    b = b.address_lookup(iroh_mdns_address_lookup::MdnsAddressLookup::builder().discovery_cadence(Duration::from_millis(1500)));
    Ok(b.secret_key(key).alpns(alpns.iter().map(|a| a.to_vec()).collect()).transport_config(t).bind().await?)
}

/// Bytes that only the two ends of this connection know.
fn between(c: &Connection) -> Result<[u8; 32]> {
    let mut b = [0u8; 32];
    c.export_keying_material(&mut b, b"gyre link", b"").map_err(|_| anyhow!("no secret"))?;
    Ok(b)
}
fn proof(secret: &[u8; 32], between: &[u8; 32]) -> String {
    blake3::keyed_hash(secret, between).to_hex().to_string()
}
fn signed(between: &[u8; 32]) -> Vec<u8> {
    [b"gyre me ".as_slice(), between].concat()
}

/// Who is linked with the device that lives in this folder, and which of them are mine. Reads the file and nothing else.
pub fn linked(home: &Path) -> Vec<(Card, bool)> {
    let f = home.join("devices.json");
    if !f.exists() { return vec![]; }
    let Ok(c) = Circle::open(&f, "", "") else { return vec![] };
    let mine: Vec<(Card, bool)> = c.others().into_iter().map(|c| (c.clone(), true)).collect();
    mine.into_iter().chain(c.friends.iter().map(|c| (c.clone(), false))).collect()
}

/// `laptop` when it has a battery.
pub fn kind() -> &'static str {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.BatteryFlag != 128 && s.BatteryFlag != 255 { return "laptop"; }
    }
    "pc"
}

impl Devices {
    /// `name` counts only the first time.
    pub fn open(home: &Path, name: &str, set: Set, ear: impl Fn(News) + Send + Sync + 'static) -> Result<Devices> {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).max_blocking_threads(24).thread_name("devices").enable_all().build()?;
        let inner = Arc::new(Inner {
            home: home.into(), rt: rt.handle().clone(), circle: Mutex::new(Circle::open(&home.join("devices.json"), name, kind())?), set: Mutex::new(set), ear: Box::new(ear),
            parcels: Default::default(), writes: Default::default(), wake: Notify::new(), end: Default::default(), lines: Default::default(), looks: Default::default(), invite: Default::default(),
            web: Default::default(), clock: Default::default(), asked: Default::default(), joins: Default::default(), joining: Default::default(),
        });
        inner.read_back();
        let d = Devices { inner, rt: Some(rt) };
        d.start();
        Ok(d)
    }
    /// Listen for the others, when there are any, and go on with what was under way.
    fn start(&self) {
        let me = self.inner.clone();
        if me.quiet() || me.set.lock().reach == Reach::Off { return; }
        for p in me.parcels.lock().iter().filter(|p| p.out && p.is() == Is::Waits) { me.go(p); }
        let i = me.clone();
        me.rt.spawn(async move {
            // without a network at the start, somebody has to try again
            for wait in [2u64, 5, 15, 30, 60].into_iter().chain(std::iter::repeat(120)) {
                if i.up().await.is_ok() || i.set.lock().reach == Reach::Off { break; }
                tokio::time::sleep(Duration::from_secs(wait)).await;
            }
        });
        let i = me.clone();
        me.rt.spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                i.tidy();
            }
        });
    }
    /// New settings. The connections begin anew when the way changed.
    pub fn set(&self, new: Set) {
        let old = std::mem::replace(&mut *self.inner.set.lock(), new.clone());
        if (old.reach, &old.relay) == (new.reach, &new.relay) { return; }
        // A displayed code has a second endpoint, separate from the one below.
        if let Some(i) = self.inner.invite.lock().take() {
            i.stop.cancel();
            *i.asks.lock() = None;
            i.said.lock().get_or_insert_with(|| Err("The connection ended".into()));
        }
        if old.reach != Reach::Everywhere && new.reach == Reach::Everywhere && self.account().is_some() {
            *self.inner.asked.lock() = None;
            self.refresh();
            self.inner.join();
        }
        let me = self.inner.clone();
        self.inner.rt.spawn(async move {
            me.lines.lock().clear();
            me.looks.lock().clear();
            if let Some(e) = me.end.lock().await.take() { e.close().await; }
            if !me.quiet() { let _ = me.up().await; }
            me.wake.notify_waiters();
            (me.ear)(News::Changed);
        });
    }

    pub fn me(&self) -> Card { self.inner.circle.lock().me.clone() }
    pub fn alone(&self) -> bool { self.inner.circle.lock().alone() }
    pub fn call(&self, name: &str, kind: &str) {
        let n = tidy(name);
        {
            let mut c = self.inner.circle.lock();
            if n.is_empty() || (c.me.name == n && c.me.kind == kind) { return; }
            c.call(&n, kind);
            if !c.alone() || c.me.at > 0 { let _ = c.save(); }
        }
        self.inner.spread();
        self.inner.bring("me", serde_json::json!({"card": self.me()}));
    }
    pub fn list(&self) -> Vec<Device> {
        let c = self.inner.circle.lock();
        let mut v: Vec<(Card, bool)> = c.others().into_iter().map(|c| (c.clone(), true)).chain(c.friends.iter().map(|c| (c.clone(), false))).collect();
        drop(c);
        v.sort_by_key(|(c, m)| (!m, c.name.to_lowercase()));
        v.into_iter().map(|(c, mine)| Device { way: self.inner.way(&c.id), id: c.id, name: c.name, kind: c.kind, mine }).collect()
    }
    /// Look whether the others are there. Call it again and again while somebody watches.
    pub fn look(&self) {
        let ids: Vec<String> = self.list().into_iter().map(|d| d.id).collect();
        for id in ids {
            if self.inner.open_line(&id).is_some() { continue; }
            {
                let mut l = self.inner.looks.lock();
                if l.get(&id).is_some_and(|l| l.0 || l.1.elapsed() < Duration::from_secs(8)) { continue; }
                l.insert(id.clone(), (true, Instant::now()));
            }
            let me = self.inner.clone();
            self.inner.rt.spawn(async move {
                let _ = me.line(&id).await;
                me.looks.lock().insert(id, (false, Instant::now()));
                (me.ear)(News::Changed);
            });
        }
    }

    // ---------- linking ----------
    /// Show a code that another device can type.
    pub fn invite(&self, mine: bool) -> Result<Arc<Invite>> {
        if self.inner.set.lock().reach == Reach::Off { bail!("Devices are turned off in the settings"); }
        self.uninvite();
        let i = Arc::new(Invite { code: code::new(), mine, born: Instant::now(), stop: CancellationToken::new(), said: Mutex::new(None), asks: Mutex::new(None), word: Mutex::new(None), nod: Notify::new() });
        *self.inner.invite.lock() = Some(i.clone());
        let (me, v) = (self.inner.clone(), i.clone());
        self.inner.rt.spawn(async move {
            let r = tokio::select! {
                _ = v.stop.cancelled() => return,
                _ = tokio::time::sleep(LASTS) => Err(anyhow!("The code is too old")),
                r = me.wait_for(&v) => r,
            };
            if let Ok(c) = &r { (me.ear)(News::Linked(c.clone())); }
            *v.asks.lock() = None;
            *v.said.lock() = Some(r.map_err(|e| format!("{e:#}")));
            (me.ear)(News::Changed);
        });
        Ok(i)
    }
    /// The code that is shown now, if there is one.
    pub fn inviting(&self) -> Option<Arc<Invite>> { self.inner.invite.lock().clone().filter(|i| i.said().is_none()) }
    pub fn uninvite(&self) {
        if let Some(i) = self.inner.invite.lock().take() { i.stop.cancel(); }
    }
    /// Find the device that shows this code. Blocks for some seconds.
    pub fn find(&self, code: &str) -> Result<Found> {
        let code = code::read(code).context("A code has twelve letters and numbers, such as K7QF-3MXD-R8TN")?;
        if self.inner.invite.lock().as_ref().is_some_and(|i| i.code == code) { bail!("This is the code of this device. Type it on the other one"); }
        if self.inner.set.lock().reach == Reach::Off { bail!("Devices are turned off in the settings"); }
        let me = self.inner.clone();
        self.inner.rt.block_on(async move {
            let (key, secret) = code::keys(&code);
            let e = me.up().await?;
            let none = || anyhow!("No device shows this code now. A code works for ten minutes");
            let c = tokio::time::timeout(Duration::from_secs(30), e.connect(key.public(), LINK)).await.map_err(|_| none())?.map_err(|_| none())?;
            let b = between(&c)?;
            let (mut s, mut r) = c.open_bi().await?;
            let mine = me.circle.lock().me.clone();
            say(&mut s, &Link::Knock { proof: proof(&secret, &b), card: mine }).await?;
            match tokio::time::timeout(Duration::from_secs(20), hear::<Link>(&mut r)).await?? {
                Link::Me { card, sig, mine } => {
                    if !card.holds() || !circle::right(&card.id, &signed(&b), &sig) { bail!("The other device could not say who it is"); }
                    Ok(Found { card, mine, c, s, r })
                }
                _ => bail!("The other device said no"),
            }
        })
    }
    /// Link with the device that was found.
    pub fn yes(&self, mut f: Found) -> Result<Card> {
        let me = self.inner.clone();
        self.inner.rt.block_on(async move {
            let tell = {
                // it belongs to the others only once a person over there said yes as well
                if f.mine { me.circle.lock().tell_with(&f.card) } else { vec![] }
            };
            say(&mut f.s, &Link::Yes { mine: tell }).await?;
            let Link::Yes { mine } = tokio::time::timeout(Duration::from_secs(200), hear::<Link>(&mut f.r)).await.map_err(|_| anyhow!("Nobody said yes on the other device"))?? else { bail!("The other device said no") };
            me.linked(&f.card, f.mine, &mine)?;
            f.c.close(VarInt::from_u32(0), b"");
            (me.ear)(News::Changed);
            me.spread();
            Ok(f.card)
        })
    }
    /// Take a device out. The others hear of it.
    pub fn drop_device(&self, id: &str) {
        let old = {
            let mut c = self.inner.circle.lock();
            let old = c.knows(id);
            c.put_out(id);
            let _ = c.save();
            old
        };
        for p in self.parcels().iter().filter(|p| p.peer == id && !p.is().over()) { self.inner.cancel(p); }
        self.inner.spread();
        if old.as_ref().is_some_and(|o| o.1) { self.inner.bring("out", serde_json::json!({"id": id})); }
        let lines: Vec<Connection> = self.inner.lines.lock().extract_if(.., |l| l.0 == id).map(|l| l.1.c).collect();
        if let Some((card, _)) = old {
            // it hears of it first
            let (me, id) = (self.inner.clone(), id.to_string());
            self.inner.rt.spawn(async move {
                match lines.last() {
                    Some(c) => { let _ = tokio::time::timeout(Duration::from_secs(10), me.greet(c)).await; }
                    None => if let Ok(c) = me.dial(&id, &card).await { c.close(VarInt::from_u32(STRANGER), b"not linked"); }
                }
                for c in lines { c.close(VarInt::from_u32(STRANGER), b"not linked"); }
            });
        }
        (self.inner.ear)(News::Changed);
    }

    // ---------- sending ----------
    pub fn send(&self, id: &str, files: Vec<PathBuf>, small: Option<Vec<u8>>) -> Result<Arc<Parcel>> { self.inner.post(id, files, String::new(), small) }
    pub fn send_text(&self, id: &str, text: &str) -> Result<Arc<Parcel>> { self.inner.post(id, vec![], text.into(), None) }
    /// The oldest first.
    pub fn parcels(&self) -> Vec<Arc<Parcel>> { self.inner.parcels.lock().clone() }
    pub fn answer(&self, p: &Arc<Parcel>, yes: bool) { self.inner.answer(p, yes) }
    pub fn pause(&self, p: &Arc<Parcel>) { self.inner.pause(p) }
    pub fn again(&self, p: &Arc<Parcel>) { if p.out { self.inner.go(p) } }
    /// Stop it, and take it from the list.
    pub fn remove(&self, p: &Arc<Parcel>) {
        self.inner.cancel(p);
        self.inner.parcels.lock().retain(|o| !Arc::ptr_eq(o, p));
        self.inner.keep();
    }
    pub fn stop(&self, p: &Arc<Parcel>) { self.inner.cancel(p) }
    pub fn clear(&self) {
        self.inner.parcels.lock().retain(|p| !p.is().over());
        self.inner.keep();
    }
    /// Whether something moves, or waits for an answer.
    pub fn busy(&self) -> bool { self.inner.parcels.lock().iter().any(|p| matches!(p.is(), Is::Runs | Is::Asks)) }
}

impl Drop for Devices {
    fn drop(&mut self) {
        self.uninvite();
        let me = self.inner.clone();
        if let Some(rt) = self.rt.take() {
            rt.block_on(async move { if let Some(e) = me.end.lock().await.take() { let _ = tokio::time::timeout(Duration::from_millis(700), e.close()).await; } });
            rt.shutdown_background();
        }
    }
}

impl Inner {
    /// Tell the server, when this device is signed in. Nobody waits for it.
    fn bring(self: &Arc<Self>, what: &'static str, body: serde_json::Value) {
        if self.web.lock().is_none() || self.account().is_none_or(|a| a.waits) { return; }
        let me = self.clone();
        self.rt.spawn_blocking(move || { let _ = me.ask(what, body); });
    }
    /// The endpoint of this device. It begins to listen with the first call.
    async fn up(self: &Arc<Self>) -> Result<Endpoint> {
        let mut e = self.end.lock().await;
        if let Some(e) = e.as_ref().filter(|e| !e.is_closed()) { return Ok(e.clone()); }
        let set = self.set.lock().clone();
        if set.reach == Reach::Off { bail!("Devices are turned off in the settings"); }
        let key = self.circle.lock().key.clone();
        let new = endpoint(key, &[POST, MORE, mail::JOIN], &set).await?;
        *e = Some(new.clone());
        let (me, n) = (self.clone(), new.clone());
        self.rt.spawn(async move {
            while let Some(i) = n.accept().await {
                let me = me.clone();
                me.rt.clone().spawn(async move {
                    if let Ok(Ok(c)) = tokio::time::timeout(Duration::from_secs(20), async { i.accept()?.await.map_err(anyhow::Error::from) }).await { match c.alpn() { MORE => me.carry(c).await, mail::JOIN => { let _ = me.knocked(c).await; } _ => me.serve(c, false).await } }
                });
            }
        });
        Ok(new)
    }

    fn open_line(&self, id: &str) -> Option<Connection> {
        self.lines.lock().iter_mut().rev().find(|l| l.0 == id && l.1.c.close_reason().is_none()).map(|l| { l.1.used = Instant::now(); l.1.c.clone() })
    }

    /// A connection to this device, the one that is open or a new one.
    pub async fn line(self: &Arc<Self>, id: &str) -> Result<Connection> {
        if let Some(c) = self.open_line(id) { return Ok(c); }
        let (card, _) = self.circle.lock().knows(id).context("This device is not linked any more")?;
        let c = self.dial(id, &card).await?;
        self.keep_line(id, &c, true);
        let (me, k) = (self.clone(), c.clone());
        self.rt.spawn(async move { me.serve(k, true).await });
        Ok(c)
    }
    async fn dial(self: &Arc<Self>, id: &str, card: &Card) -> Result<Connection> {
        let e = self.up().await?;
        let c = tokio::time::timeout(Duration::from_secs(20), e.connect(EndpointId::from_str(id)?, POST)).await.map_err(|_| anyhow!("{} is not there", card.name))?.map_err(|_| anyhow!("{} is not there", card.name))?;
        match tokio::time::timeout(Duration::from_secs(15), self.greet(&c)).await {
            Ok(Ok(())) => {}
            _ if c.close_reason().is_some_and(|r| matches!(r, iroh::endpoint::ConnectionError::ApplicationClosed(a) if a.error_code == VarInt::from_u32(STRANGER))) => return Err(Unknown(card.name.clone()).into()),
            _ => bail!("{} does not answer", card.name),
        }
        Ok(c)
    }
    fn keep_line(&self, id: &str, c: &Connection, called: bool) {
        self.lines.lock().push((id.into(), Line { c: c.clone(), used: Instant::now(), called }));
        self.wake.notify_waiters();
        (self.ear)(News::Changed);
    }

    /// Another line to a device that is there.
    pub async fn more(self: &Arc<Self>, id: &str) -> Result<Connection> {
        let e = self.up().await?;
        Ok(tokio::time::timeout(Duration::from_secs(10), e.connect(EndpointId::from_str(id)?, MORE)).await??)
    }
    /// The other end of such a line.
    async fn carry(self: Arc<Self>, c: Connection) {
        let id = c.remote_id().to_string();
        if self.circle.lock().knows(&id).is_none() { return c.close(VarInt::from_u32(STRANGER), b"not linked"); }
        while let Ok(r) = c.accept_uni().await {
            let (me, id) = (self.clone(), id.clone());
            self.rt.spawn(async move { let _ = me.comes(&id, r).await; });
        }
    }

    /// Say who I am and who else belongs to me, and hear the same.
    async fn greet(self: &Arc<Self>, c: &Connection) -> Result<()> {
        let id = c.remote_id().to_string();
        let (mut s, mut r) = c.open_bi().await?;
        say(&mut s, &self.hello(&id)).await?;
        s.finish()?;
        if let Msg::Hello { card, mine, mail } = hear::<Msg>(&mut r).await? { self.heard(&id, &card, &mine, &mail); }
        Ok(())
    }
    fn hello(&self, id: &str) -> Msg {
        let c = self.circle.lock();
        // the list is for my own devices only
        let own = c.mine.iter().any(|m| m.vouch.id == id) && !c.friends.iter().any(|f| f.id == id);
        let mail = c.mail.as_ref().filter(|m| own && !m.waits).map(|m| m.address.clone()).unwrap_or_default();
        Msg::Hello { card: c.me.clone(), mine: if own { c.tell() } else { vec![] }, mail }
    }
    fn heard(&self, id: &str, card: &Card, mine: &[circle::Member], mail: &str) {
        let (any, out, new) = {
            let mut c = self.circle.lock();
            let new = c.welcome(id, card, mine);
            // a friend cannot change who belongs to me
            let own = c.knows(id).is_none_or(|k| k.1);
            let mut any = new | (own && c.hear(id, mine)) | (card.id == id && c.renamed(card));
            // one of my devices signed in, so this one is in as well
            if !mail.is_empty() && c.mail.is_none() && c.off != mail && c.knows(id).is_some_and(|k| k.1) {
                c.mail = Some(circle::Mail { address: mail.into(), waits: false, on: vec![] });
                any = true;
            }
            let out = c.out();
            if out { c.leave(); }
            if any || out { let _ = c.save(); }
            (any, out, new)
        };
        if new { (self.ear)(News::Linked(card.clone())); }
        if out { (self.ear)(News::Out); }
        if any { (self.ear)(News::Changed); }
    }
    /// Tell the others what changed. Who is away hears of it at the next meeting.
    fn spread(self: &Arc<Self>) {
        let all: Vec<String> = { let c = self.circle.lock(); c.others().into_iter().chain(&c.friends).map(|c| c.id.clone()).collect() };
        for id in all {
            let me = self.clone();
            self.rt.spawn(async move {
                match me.open_line(&id) {
                    Some(c) => { let _ = tokio::time::timeout(Duration::from_secs(10), me.greet(&c)).await; }
                    // calling says it as well
                    None => { let _ = me.line(&id).await; }
                }
            });
        }
    }

    /// Hear what the other side of this connection wants, until it ends.
    async fn serve(self: Arc<Self>, c: Connection, mut known: bool) {
        let id = c.remote_id().to_string();
        let me = self.clone();
        loop {
            tokio::select! {
                b = c.accept_bi() => {
                    let Ok((mut s, mut r)) = b else { break };
                    // one that was taken out in the meantime begins again as a stranger
                    if !known || me.circle.lock().knows(&id).is_none() {
                        // a device that joined elsewhere brings the word of one that is in
                        let first = tokio::time::timeout(Duration::from_secs(10), hear::<Msg>(&mut r)).await;
                        if let Ok(Ok(Msg::Hello { card, mine, mail })) = first { me.heard(&id, &card, &mine, &mail); }
                        let hello = me.hello(&id);
                        if me.circle.lock().knows(&id).is_none() {
                            // one that was taken out hears who did it, anybody else hears nothing
                            if me.circle.lock().mine.iter().any(|m| m.vouch.id == id) && say(&mut s, &hello).await.is_ok() {
                                let _ = s.finish();
                                let _ = tokio::time::timeout(Duration::from_secs(5), s.stopped()).await;
                            }
                            c.close(VarInt::from_u32(STRANGER), b"not linked");
                            break;
                        }
                        if say(&mut s, &hello).await.is_err() { break; }
                        let _ = s.finish();
                        if !known { known = true; me.keep_line(&id, &c, false); }
                        continue;
                    }
                    let (me, id) = (me.clone(), id.clone());
                    self.rt.spawn(async move {
                        match hear::<Msg>(&mut r).await {
                            Ok(Msg::Hello { card, mine, mail }) => { me.heard(&id, &card, &mine, &mail); let h = me.hello(&id); let _ = say(&mut s, &h).await; }
                            Ok(Msg::Offer { id: p, items, text, small }) => { let _ = me.offered(&id, &mut s, &mut r, (p, items, text, small)).await; }
                            Ok(Msg::No { why }) => me.called_off(&id, &why),
                            _ => {}
                        }
                        let _ = s.finish();
                        let _ = tokio::time::timeout(Duration::from_secs(20), s.stopped()).await;
                    });
                }
                u = c.accept_uni(), if known => {
                    let Ok(r) = u else { break };
                    let (me, id) = (me.clone(), id.clone());
                    self.rt.spawn(async move { let _ = me.comes(&id, r).await; });
                }
                _ = c.closed() => break,
            }
        }
        self.lines.lock().retain(|l| l.1.c.stable_id() != c.stable_id());
        (self.ear)(News::Changed);
    }
    /// Close what nobody used for a while.
    fn tidy(&self) {
        let busy: Vec<String> = self.parcels.lock().iter().filter(|p| matches!(p.is(), Is::Runs | Is::Asks)).map(|p| p.peer.clone()).collect();
        self.lines.lock().retain(|(id, l)| {
            let keep = !l.called || busy.contains(id) || l.used.elapsed() < Duration::from_secs(180);
            if !keep { l.c.close(VarInt::from_u32(0), b"idle"); }
            keep
        });
    }

    fn way(&self, id: &str) -> Way {
        let mut best = None;
        for (_, l) in self.lines.lock().iter().filter(|l| l.0 == id && l.1.c.close_reason().is_none()) {
            let paths = l.c.paths();
            let one = paths.iter().find(|p| p.is_selected()).or(paths.iter().next());
            let way = one.map_or(Way::Looking, |p| if p.is_relay() { Way::Relay(p.rtt().as_millis() as u32) } else { Way::Direct(p.rtt().as_millis() as u32) });
            if !matches!(best, Some(Way::Direct(_))) { best = Some(way); }
        }
        if let Some(w) = best { return w; }
        match self.looks.lock().get(id) { None => Way::Unknown, Some((true, _)) => Way::Looking, Some(_) => Way::Away }
    }

    // ---------- linking ----------
    async fn wait_for(self: &Arc<Self>, i: &Invite) -> Result<Card> {
        let code = i.code.clone();
        let (key, secret) = tokio::task::spawn_blocking(move || code::keys(&code)).await?;
        let set = self.set.lock().clone();
        let e = endpoint(key, &[LINK], &set).await?;
        let mut wrong = 0;
        let r = loop {
            let Some(c) = e.accept().await else { break Err(anyhow!("The connection ended")) };
            let one = async {
                let c = c.accept()?.await?;
                let b = between(&c)?;
                let (mut s, mut r) = c.accept_bi().await?;
                let Link::Knock { proof: p, card } = hear::<Link>(&mut r).await? else { bail!("strange") };
                if p != proof(&secret, &b) || !card.holds() || card.id != c.remote_id().to_string() { bail!("wrong"); }
                let (me, sig) = { let k = self.circle.lock(); (k.me.clone(), circle::sign(&k.key, &signed(&b))) };
                say(&mut s, &Link::Me { card: me, sig, mine: i.mine }).await?;
                // the person over there decides
                let Link::Yes { mine } = hear::<Link>(&mut r).await? else { bail!("no") };
                // and the one over here as well
                (*i.word.lock(), *i.asks.lock()) = (None, Some(card.clone()));
                (self.ear)(News::Asks);
                let word = loop {
                    if let Some(w) = *i.word.lock() { break w; }
                    tokio::select! { _ = i.nod.notified() => {} _ = c.closed() => break false }
                };
                *i.asks.lock() = None;
                if !word { let _ = say(&mut s, &Link::No).await; let _ = s.finish(); let _ = tokio::time::timeout(Duration::from_secs(5), c.closed()).await; bail!("not this one") }
                self.linked(&card, i.mine, &mine)?;
                let tell = if i.mine { self.circle.lock().tell() } else { vec![] };
                say(&mut s, &Link::Yes { mine: tell }).await?;
                let _ = tokio::time::timeout(Duration::from_secs(10), c.closed()).await;
                Ok::<Card, anyhow::Error>(card)
            };
            let one = tokio::time::timeout(Duration::from_secs(240), one).await;
            *i.asks.lock() = None;
            match one {
                Ok(Ok(card)) => break Ok(card),
                _ => wrong += 1,
            }
            if wrong >= 5 { break Err(anyhow!("Too many tries. Make a new code")); }
        };
        let e2 = e.clone();
        self.rt.spawn(async move { e2.close().await });
        if r.is_ok() { let _ = self.up().await; self.spread(); }
        r
    }
    fn linked(self: &Arc<Self>, card: &Card, mine: bool, theirs: &[circle::Member]) -> Result<()> {
        if mine { self.bring("let", serde_json::json!({"card": card})); }
        let mut c = self.circle.lock();
        if mine {
            c.take(card);
            c.hear(&card.id, theirs);
        } else {
            // whoever is mine stays mine
            if c.knows(&card.id).is_none_or(|k| !k.1) { c.friends.retain(|f| f.id != card.id); c.friends.push(card.clone()); }
        }
        c.save()
    }
}

#[cfg(test)]
mod tests;
