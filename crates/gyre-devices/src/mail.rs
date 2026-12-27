//! Signing in with a mail address. The server is a place where devices of one person hear of each other, and nothing more:
//! a new device only gets in when one that is in already says yes, and that yes goes from device to device.

use crate::circle::{self, Card, Circle, Member};
use crate::wire::{hear, say, Join, Joined};
use crate::*;
use serde_json::{json, Value};
use std::sync::atomic::Ordering::Relaxed;

pub(crate) const JOIN: &[u8] = b"gyre-join/1";

/// Posts a text to an address and gives back the status and the answer. The app brings it, so its proxy and certificates count.
pub type Web = Arc<dyn Fn(&str, &[(&str, String)], &str) -> Result<(u32, String)> + Send + Sync>;

/// What a person sees of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub address: String,
    /// Not in yet: one of `on` has to say yes.
    pub waits: bool,
    pub on: Vec<Card>,
}

/// Six digits both devices show, so a person sees that it is about the same one.
pub fn number(id: &str) -> String {
    let h = blake3::hash(format!("gyre number\n{id}").as_bytes());
    let n = u64::from_le_bytes(h.as_bytes()[..8].try_into().expect("8")) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

#[derive(Debug)]
struct SignedOut;
impl std::fmt::Display for SignedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("This device is not signed in any more") }
}
impl std::error::Error for SignedOut {}

fn millis() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Devices {
    /// Where the server is, and how to reach it. Without this nobody can sign in, and everything else works.
    pub fn server(&self, base: &str, web: Web) {
        *self.inner.web.lock() = Some((base.trim_end_matches('/').into(), web));
        let me = self.inner.clone();
        if me.set.lock().reach != Reach::Everywhere || me.account().is_none() { return; }
        self.refresh();
        me.join();
    }
    pub fn account(&self) -> Option<Account> { self.inner.account() }

    /// Ask for a mail with a code. Gives the ticket that belongs to it. Blocks.
    pub fn mail(&self, address: &str, lang: &str) -> Result<String> {
        let v = self.inner.ask("code", json!({"mail": address.trim(), "lang": lang}))?;
        Ok(v["ticket"].as_str().context("The server gave a strange answer")?.into())
    }
    /// The code from the mail. Blocks.
    pub fn sign_in(&self, address: &str, ticket: &str, code: &str) -> Result<Account> {
        let me = &self.inner;
        let card = me.circle.lock().me.clone();
        let v = me.ask("enter", json!({"ticket": ticket, "code": code, "card": card}))?;
        let on = inside(&v, &card.id);
        let bring: Vec<Card> = {
            let mut c = me.circle.lock();
            let known = on.iter().any(|o| c.knows(&o.id).is_some_and(|k| k.1));
            let waits = !on.is_empty() && !known;
            c.off.clear();
            c.mail = Some(circle::Mail { address: address.trim().to_lowercase(), waits, on: if waits { on.clone() } else { vec![] } });
            c.save()?;
            if waits { vec![] } else { c.others().into_iter().filter(|o| !on.iter().any(|i| i.id == o.id)).cloned().collect() }
        };
        // whoever is linked with this one already is in as well
        for b in bring { let _ = me.ask("let", json!({"card": b})); }
        self.start();
        me.join();
        (me.ear)(News::Changed);
        me.account().context("This device is not signed in any more")
    }
    /// Devices that signed in with the same mail and wait for a yes here.
    pub fn joins(&self) -> Vec<Card> { self.inner.joins.lock().clone() }
    pub fn let_in(&self, id: &str, yes: bool) {
        let me = self.inner.clone();
        let Some(card) = ({ let mut j = me.joins.lock(); j.iter().position(|c| c.id == id).map(|i| j.remove(i)) }) else { return };
        if yes {
            {
                let mut c = me.circle.lock();
                c.take(&card);
                let _ = c.save();
            }
            me.spread();
        }
        let id = id.to_string();
        self.inner.rt.spawn_blocking(move || {
            let _ = me.ask(if yes { "let" } else { "out" }, json!({"id": id}));
            (me.ear)(News::Changed);
        });
    }
    /// The devices that could say yes are gone: begin anew with this one. Blocks.
    pub fn start_over(&self) -> Result<()> {
        self.inner.ask("over", json!({}))?;
        {
            let mut c = self.inner.circle.lock();
            if let Some(m) = &mut c.mail { (m.waits, m.on) = (false, vec![]); }
            c.save()?;
        }
        self.start();
        (self.inner.ear)(News::Changed);
        Ok(())
    }
    /// This device leaves: the account, and the others of the same person. Blocks.
    pub fn sign_out(&self) -> Result<()> {
        let me = self.inner.clone();
        match me.ask("out", json!({})) { Err(e) if !e.is::<SignedOut>() => return Err(e), _ => {} }
        let others: Vec<String> = {
            let mut c = me.circle.lock();
            let id = c.me.id.clone();
            let v = c.others().into_iter().map(|c| c.id.clone()).collect();
            if !c.others().is_empty() { c.put_out(&id); }
            v
        };
        // they hear of it while this one still knows them
        me.rt.block_on(async {
            let all = others.iter().map(|id| { let (me, id) = (me.clone(), id.clone()); me.rt.clone().spawn(async move { if let Ok(c) = me.line(&id).await { let _ = me.greet(&c).await; } }) });
            let _ = tokio::time::timeout(Duration::from_secs(6), async { for t in all.collect::<Vec<_>>() { let _ = t.await; } }).await;
        });
        {
            let mut c = me.circle.lock();
            c.mine.clear();
            c.mail = None;
            c.save()?;
        }
        me.lines.lock().retain(|l| { let mine = others.contains(&l.0); if mine { l.1.c.close(VarInt::from_u32(STRANGER), b"signed out"); } !mine });
        me.joins.lock().clear();
        (me.ear)(News::Changed);
        Ok(())
    }
    /// Everything the server knows goes. The devices stay linked with each other. Blocks.
    pub fn end_account(&self) -> Result<()> {
        self.inner.ask("end", json!({}))?;
        self.inner.gone();
        Ok(())
    }
    /// Ask the server whether somebody waits. Returns at once.
    pub fn refresh(&self) {
        let me = self.inner.clone();
        if me.set.lock().reach != Reach::Everywhere || me.account().is_none() { return; }
        self.inner.rt.spawn_blocking(move || me.look_in(Duration::from_secs(20)));
    }
}

/// The devices in an answer that are in, without this one. Cards that are not signed by their device do not count.
fn cards(v: &Value, state: &str, me: &str) -> Vec<Card> {
    let all = v["devices"].as_array().cloned().unwrap_or_default();
    all.into_iter().filter(|d| d["state"] == state).filter_map(|d| serde_json::from_value::<Card>(d).ok()).filter(|c| c.id != me && c.holds()).collect()
}
fn inside(v: &Value, me: &str) -> Vec<Card> { cards(v, "in", me) }

impl Inner {
    pub(crate) fn account(&self) -> Option<Account> {
        self.circle.lock().mail.as_ref().map(|m| Account { address: m.address.clone(), waits: m.waits, on: m.on.clone() })
    }
    /// Nobody to listen for.
    pub(crate) fn quiet(&self) -> bool {
        let c = self.circle.lock();
        c.alone() && c.mail.is_none()
    }

    pub(crate) fn ask(&self, what: &str, body: Value) -> Result<Value> {
        let (base, web) = self.web.lock().clone().context("Signing in is not possible here")?;
        let text = body.to_string();
        let (key, id) = { let c = self.circle.lock(); (c.key.clone(), c.me.id.clone()) };
        for _ in 0..2 {
            // This also covers a saved account, a changed device name and a retry after the clock was off.
            if self.set.lock().reach != Reach::Everywhere { bail!("Signing in needs the internet. Set Find my devices to Everywhere first"); }
            let at = millis() + self.clock.load(Relaxed);
            let sig = circle::sign(&key, format!("gyre ask\n{what}\n{at}\n{text}").as_bytes());
            let (status, b) = web(&format!("{base}/v1/{what}"), &[("gyre-id", id.clone()), ("gyre-at", at.to_string()), ("gyre-sig", sig)], &text).map_err(|_| anyhow!("The sign-in server does not answer. A code works without it"))?;
            let v: Value = serde_json::from_str(&b).map_err(|_| anyhow!("Signing in does not work at the moment"))?;
            if status == 200 { return Ok(v); }
            match v["why"].as_str().unwrap_or_default() {
                // the clock of this PC is wrong, so go by the one of the server
                "clock" => self.clock.store(v["now"].as_i64().unwrap_or_default() - millis(), Relaxed),
                "signed out" => return Err(SignedOut.into()),
                "wrong code" => match v["left"].as_i64() { Some(1) => bail!("This is not the code. One try left"), Some(n) if n > 1 => bail!("This is not the code. {n} tries left"), _ => bail!("This is not the code. Ask for a new one") },
                "old code" => bail!("This code does not work any more. Ask for a new one"),
                "bad mail" => bail!("This is not a mail address"),
                "too many" => bail!("A mail went out a moment ago. Wait a little before you ask again"),
                "too many devices" => bail!("This account has too many devices. Take one out first"),
                "mail failed" => bail!("The mail could not be sent. Try again later"),
                _ => bail!("Signing in does not work at the moment"),
            }
        }
        bail!("The clock of this PC is wrong")
    }

    /// Hear from the server who waits, but not more often than this.
    fn look_in(self: &Arc<Self>, every: Duration) {
        if self.set.lock().reach != Reach::Everywhere { return; }
        {
            let mut l = self.asked.lock();
            if l.is_some_and(|t| t.elapsed() < every) { return; }
            *l = Some(Instant::now());
        }
        let card = self.circle.lock().me.clone();
        match self.ask("me", json!({"card": card})) {
            Ok(v) => self.told(&v),
            Err(e) if e.is::<SignedOut>() => self.gone(),
            Err(_) => {}
        }
    }
    fn told(self: &Arc<Self>, v: &Value) {
        let (on, wait, linked) = {
            let mut c = self.circle.lock();
            let id = c.me.id.clone();
            let on = inside(v, &id);
            if let Some(m) = c.mail.as_mut().filter(|m| m.waits) {
                if m.on != on { m.on = on.clone(); let _ = c.save(); }
            }
            let waiting = c.mail.as_ref().is_none_or(|m| m.waits);
            let all = if waiting { vec![] } else { cards(v, "waits", &id) };
            let (linked, wait): (Vec<Card>, Vec<Card>) = all.into_iter().partition(|w| c.knows(&w.id).is_some_and(|k| k.1));
            (on, wait, linked)
        };
        let _ = on;
        // the yes was given, only the server did not hear it
        for l in linked { let _ = self.ask("let", json!({"id": l.id})); }
        let new: Vec<Card> = {
            let mut j = self.joins.lock();
            let new = wait.iter().filter(|w| !j.iter().any(|o| o.id == w.id)).cloned().collect();
            *j = wait;
            new
        };
        for n in new { (self.ear)(News::Joins(n)); }
        (self.ear)(News::Changed);
    }
    /// The server does not know this device any more.
    fn gone(&self) {
        let was = {
            let mut c = self.circle.lock();
            let was = c.mail.take();
            if let Some(m) = &was { c.off = m.address.clone(); let _ = c.save(); }
            was
        };
        self.joins.lock().clear();
        if let Some(m) = was { (self.ear)(if m.waits { News::Refused } else { News::SignedOut }); }
        (self.ear)(News::Changed);
    }

    /// While this device waits: knock at those that can say yes, until one did.
    pub(crate) fn join(self: &Arc<Self>) {
        if self.joining.swap(true, Relaxed) { return; }
        let me = self.clone();
        self.rt.spawn(async move {
            let mut n = 0u32;
            loop {
                if me.set.lock().reach != Reach::Everywhere { break; }
                let Some(a) = me.account().filter(|a| a.waits) else { break };
                for o in a.on {
                    let me = me.clone();
                    me.rt.clone().spawn(async move { let _ = tokio::time::timeout(Duration::from_secs(25), me.knock(&o)).await; });
                }
                tokio::time::sleep(Duration::from_secs(if n < 20 { 6 } else { 30 })).await;
                n += 1;
                if n % 3 == 0 { let i = me.clone(); let _ = tokio::task::spawn_blocking(move || i.look_in(Duration::from_secs(10))).await; }
            }
            me.joining.store(false, Relaxed);
        });
    }
    async fn knock(self: &Arc<Self>, o: &Card) -> Result<()> {
        let e = self.up().await?;
        let c = e.connect(EndpointId::from_str(&o.id)?, JOIN).await?;
        let (mut s, mut r) = c.open_bi().await?;
        let card = self.circle.lock().me.clone();
        say(&mut s, &Join { card }).await?;
        s.finish()?;
        let _ = hear::<Joined>(&mut r).await?;
        c.close(VarInt::from_u32(0), b"");
        Ok(())
    }
    /// Somebody knocks. Whether it is one that signed in with this mail, the server says.
    pub(crate) fn knocked(self: Arc<Self>, c: Connection) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send>> {
        Box::pin(self.knocks(c))
    }
    async fn knocks(self: Arc<Self>, c: Connection) -> Result<()> {
        let (mut s, mut r) = tokio::time::timeout(Duration::from_secs(10), c.accept_bi()).await??;
        let Join { card } = tokio::time::timeout(Duration::from_secs(10), hear::<Join>(&mut r)).await??;
        let id = c.remote_id().to_string();
        let known = self.circle.lock().knows(&id).is_some_and(|k| k.1);
        let it = if card.id != id || !card.holds() || self.account().is_none_or(|a| a.waits) {
            Joined::No
        } else if known {
            Joined::In
        } else {
            let (me, i) = (self.clone(), id.clone());
            if !self.joins.lock().iter().any(|j| j.id == i) { tokio::task::spawn_blocking(move || me.look_in(Duration::from_secs(4))).await?; }
            if self.joins.lock().iter().any(|j| j.id == id) { Joined::Waits } else { Joined::No }
        };
        let call = matches!(it, Joined::In);
        say(&mut s, &it).await?;
        s.finish()?;
        let _ = tokio::time::timeout(Duration::from_secs(5), c.closed()).await;
        // it has the yes already and did not hear it
        if call { let l = self.line(&id).await?; self.greet(&l).await?; }
        Ok(())
    }
}

impl Circle {
    /// This device waits, and one of those that could say yes did.
    pub(crate) fn welcome(&mut self, id: &str, card: &Card, mine: &[Member]) -> bool {
        let me = self.me.id.clone();
        let Some(m) = self.mail.as_mut().filter(|m| m.waits && m.on.iter().any(|o| o.id == id)) else { return false };
        if card.id != id || !card.holds() || !mine.iter().any(|v| v.vouch.id == me && !v.vouch.gone && v.vouch.holds()) { return false; }
        (m.waits, m.on) = (false, vec![]);
        self.take(card);
        true
    }
}
