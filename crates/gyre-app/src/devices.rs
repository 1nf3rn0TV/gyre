//! The other devices: when the engine runs, what it says, and the cards about it.

use crate::jobs::{self, Finished, Job};
use crate::text::FALLBACK;
use crate::ui::*;
use crate::{app, desk, shell, store};
use anyhow::{bail, Result};
pub use gyre_devices::{free, harmless, Device, Devices, Is, Parcel, Reach, Way};
use gyre_devices::{News, Set};
use gyre_tools::menu::Slice;
use gyre_tools::prefs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

static ENGINE: Mutex<Option<Arc<Devices>>> = Mutex::new(None);
/// For test pictures: nothing goes out, and the others look as if they were there.
pub static STILL: AtomicBool = AtomicBool::new(false);
/// Parcels with a card in the corner.
static CARDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Where people sign in. The code of it is in the folder `server`.
const SERVER: &str = "https://id.gyre.rip";

fn sign_in_at(d: &Devices) {
    let own = std::env::var("GYRE_ID").ok().filter(|_| cfg!(debug_assertions));
    d.server(own.as_deref().unwrap_or(SERVER), Arc::new(gyre_tools::net::post));
}

/// What a computer can be, with its name on the page.
pub const KINDS: [(&str, &str); 4] = [("pc", "PC"), ("laptop", "Laptop"), ("tablet", "Tablet"), ("server", "Server")];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where things go that come in.
pub fn folder() -> PathBuf {
    let own = prefs::get("dev.folder");
    Some(PathBuf::from(own.trim())).filter(|d| d.is_absolute()).or_else(|| desk::known("downloads")).unwrap_or_else(std::env::temp_dir)
}

/// What was copied waits here until it is sent. Old things go when Gyre starts.
pub fn outbox() -> Result<PathBuf> {
    let d = store::home().join("sent");
    std::fs::create_dir_all(&d)?;
    Ok(d)
}
fn tidy(e: &Devices) {
    let still: Vec<PathBuf> = e.parcels().iter().filter(|p| p.out && !p.is().over()).flat_map(|p| p.files()).collect();
    for f in std::fs::read_dir(store::home().join("sent")).into_iter().flatten().flatten() {
        let old = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > Duration::from_secs(7 * 86_400)));
        if old && !still.contains(&f.path()) { let _ = std::fs::remove_file(f.path()); }
    }
}

fn set() -> Set {
    let reach = match prefs::get("dev.reach").as_str() { "near" => Reach::Near, "off" => Reach::Off, _ => Reach::Everywhere };
    Set { reach: if STILL.load(Relaxed) { Reach::Off } else { reach }, relay: prefs::get("dev.relay").trim().into(), folder: folder(), ask_mine: prefs::on("dev.ask"), ask_friends: true }
}

/// The engine. It opens with the first call, and goes online only once a device is linked.
pub fn engine() -> Result<Arc<Devices>> {
    let mut e = lock(&ENGINE);
    if let Some(e) = e.as_ref() { return Ok(e.clone()); }
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "My PC".into());
    let new = Arc::new(Devices::open(&store::home(), &name, set(), |n| match n {
        News::Changed => { app::wake(); crate::explorer::follow_devices(); }
        News::Comes(p) => app::hand(app::Event::Parcel(p, false)),
        News::Over(p) => app::hand(app::Event::Parcel(p, true)),
        News::Linked(c) => app::hand(app::Event::Tell("Linked".into(), format!("with {}", c.name))),
        News::Asks => app::hand(app::Event::Go("devices".into())),
        News::Joins(c) => app::hand(app::Event::Joins(c)),
        News::Refused => app::hand(app::Event::Tell("Not let in".into(), "Another device said no to this one".into())),
        News::SignedOut => app::hand(app::Event::Tell("Signed out".into(), "This PC is not in your account any more".into())),
        News::Out => app::hand(app::Event::Tell("Not linked any more".into(), "Another device took this one out".into())),
    })?);
    if !STILL.load(Relaxed) { sign_in_at(&new); tidy(&new); }
    // a parcel that waited for an answer looks like it again in a picture
    if STILL.load(Relaxed) { new.parcels().iter().filter(|p| !p.out && p.is() == Is::Waits).for_each(|p| p.pose(Is::Asks)); }
    *e = Some(new.clone());
    Ok(new)
}

/// Devices that signed in with the same mail and wait for a yes.
pub fn joins(e: &Devices) -> Vec<gyre_devices::Card> {
    let mut v = e.joins();
    // for pictures
    if cfg!(debug_assertions) && std::env::var_os("GYRE_JOINS").is_some() && STILL.load(Relaxed) { v.push(gyre_devices::Card { id: "7".repeat(64), name: "New laptop".into(), kind: "laptop".into(), at: 0, sig: String::new() }); }
    v
}

/// At the start of Gyre: be there for the others.
pub fn go_on() {
    if !store::home().join("devices.json").exists() { return; }
    if let Err(e) = engine() { app::log(&format!("Devices: {e:#}")); }
}
/// Settings were changed.
pub fn follow() {
    if let Some(e) = lock(&ENGINE).as_ref() { e.set(set()); }
}
/// The others hear that this one goes.
pub fn close() {
    drop(lock(&ENGINE).take());
}
pub fn busy() -> bool {
    lock(&ENGINE).as_ref().is_some_and(|e| e.busy())
}

/// Everybody who is linked. Asks again and again whether they are there while somebody looks.
pub fn all(e: &Devices) -> Vec<Device> {
    let mut v = e.list();
    if STILL.load(Relaxed) {
        for (d, w) in v.iter_mut().zip([Way::Direct(2), Way::Away, Way::Relay(48)]) { d.way = w; }
    } else {
        e.look();
    }
    v
}
/// The devices as slices for the ring. Nothing is read when no device was ever linked.
pub fn ring() -> Vec<Slice> {
    let all = gyre_devices::linked(&store::home());
    if all.is_empty() { return vec![]; }
    let mut v: Vec<Slice> = all.iter().take(11).map(|(c, _)| Slice { label: c.name.clone(), says: format!("{} {}", crate::words::sense("to", "device"), c.name), recipe: format!("send {}", c.id), subs: vec![] }).collect();
    v.push(Slice { label: "All".into(), says: "pick a device".into(), recipe: "send".into(), subs: vec![] });
    v
}
/// The number of a device that somebody named.
pub fn find(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() { return None; }
    let all = gyre_devices::linked(&store::home());
    all.iter().find(|c| c.0.id == name).or_else(|| all.iter().find(|c| c.0.name.to_lowercase() == name.to_lowercase())).map(|c| c.0.id.clone())
}
/// The PC does not fall asleep while something is on its way.
pub fn stay_awake() {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_SYSTEM_REQUIRED};
    unsafe { SetThreadExecutionState(ES_SYSTEM_REQUIRED) };
}

/// One word or two about whether it is there.
pub fn way(w: Way) -> &'static str {
    match w {
        Way::Direct(_) => "Here",
        Way::Relay(_) => "Here, but only through a slow relay",
        Way::Looking => "Looking for it",
        Way::Away | Way::Unknown => "Away. What you send waits for it",
    }
}

// ---------- words about a parcel ----------

pub fn title(p: &Parcel) -> String {
    if !p.text.is_empty() {
        let t: String = p.text.split_whitespace().collect::<Vec<_>>().join(" ");
        return if t.chars().count() > 90 { t.chars().take(88).chain("...".chars()).collect() } else { t };
    }
    let t = p.tops();
    match &t[..] { [one] => one.clone(), [a, b] => format!("{a} and {b}"), [a, ..] => format!("{a} and {} more", t.len() - 1), [] => "Files".into() }
}

fn time(s: f64) -> String {
    let s = s.round() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// How it goes, and how fast.
pub fn says(p: &Parcel) -> (String, String) {
    let (n, all) = (&p.name, gyre_tools::size(p.total()));
    let much = if p.count() > 1 { format!("{} files, {all}", p.count()) } else { all.clone() };
    let way = if p.out { crate::words::sense("To", "device") } else { crate::words::sense("From", "device") };
    let why = |t: String| if p.why().is_empty() { t } else { p.why() };
    let words = match p.is() {
        Is::Waits if p.out => format!("Waits until {n} is there"),
        Is::Waits => format!("{n} went away. It goes on when it is back"),
        Is::Asks if p.out => format!("Asks {n}"),
        Is::Asks if !p.wants() => format!("From {n}, {much}"),
        Is::Asks => format!("{n} wants to send you {much}"),
        Is::Runs => {
            let have = p.have.load(Relaxed);
            let v = p.speed();
            let side = if v > 1000.0 { format!("{}/s, {} left", gyre_tools::size(v as u64), time(p.total().saturating_sub(have) as f64 / v)) } else { String::new() };
            return (format!("{way} {n}, {:.0}% of {all}", (p.at() * 100.0).floor()), side);
        }
        Is::Paused => format!("To {n}, paused at {:.0}%", (p.at() * 100.0).floor()),
        Is::Done if !p.text.is_empty() => format!("{way} {n}"),
        Is::Done => format!("{way} {n}, {much}"),
        Is::Refused => why(if p.out { format!("{n} did not take it") } else { "You did not take it".into() }),
        Is::Stopped => if p.out { "You stopped it".into() } else { "Stopped".into() },
        Is::Failed => why("It did not work".into()),
    };
    (words, String::new())
}

/// A card in the corner that follows it.
pub fn card(p: Arc<Parcel>) -> Arc<Job> {
    lock(&CARDED).push(p.id.clone());
    jobs::quick(&title(&p), "", vec![], move |j| {
        let end = |r: Result<Finished>| { lock(&CARDED).retain(|c| *c != p.id); r };
        let mut waits: Option<Instant> = None;
        loop {
            let (a, b) = says(&p);
            j.tell(&title(&p), &if b.is_empty() { a } else { format!("{a}, {}", b.split(',').next().unwrap_or_default()) });
            j.at(p.at());
            if j.cancel.is_cancelled() {
                if let Ok(e) = engine() { e.stop(&p); }
                return end(Err(anyhow::anyhow!("Cancelled")));
            }
            match p.is() {
                Is::Done => return end(Ok(finished(&p))),
                Is::Refused | Is::Failed => { let t = says(&p).0; return end((|| bail!("{t}"))()); }
                Is::Stopped => { j.cancel.cancel(); return end(Err(anyhow::anyhow!("Cancelled"))); }
                Is::Paused => return end(Ok(Finished { title: "Paused".into(), note: "it is on the page Devices".into(), files: vec![] })),
                // nobody wants to look at a card for hours
                Is::Waits if waits.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(7) => return end(Ok(Finished { title: format!("{} is away", p.name), note: "it goes as soon as it is back".into(), files: vec![] })),
                Is::Waits => {}
                _ => { waits = None; stay_awake(); }
            }
            std::thread::sleep(Duration::from_millis(60));
        }
    })
}

fn finished(p: &Parcel) -> Finished {
    Finished { title: if p.out { "Sent".into() } else { "Received".into() }, note: format!("{} {}", if p.out { crate::words::sense("to", "device") } else { crate::words::sense("from", "device") }, p.name), files: p.files() }
}

/// Something came or ended. What a person has to know ends up in a card.
pub fn news(p: Arc<Parcel>, over: bool, watched: bool) -> Option<app::Event> {
    if lock(&CARDED).contains(&p.id) { return None; }
    if !over { return Some(app::Event::Watch(card(p))); }
    if p.is() != Is::Done || p.out && watched { return None; }
    if p.text.is_empty() { return Some(app::Event::Watch(jobs::quick(&title(&p), "", vec![], move |_| Ok(finished(&p))))); }
    if p.out { return Some(app::Event::Tell("Sent".into(), format!("{} {}", crate::words::sense("to", "device"), p.name))); }
    // words from my own devices are ready to paste, those of others wait on the page
    if p.mine && shell::copy_text(&p.text).is_ok() { return Some(app::Event::Tell("Ready to paste".into(), format!("from {}", p.name))); }
    Some(app::Event::Tell(title(&p), format!("from {}", p.name)))
}

// ---------- a drawing for every kind ----------

/// In a square of this size around the middle.
pub fn icon(p: &Pen, kind: &str, (x, y): (f32, f32), size: f32, c: Rgb, o: f32) {
    let k = size / 24.0;
    let w = 1.6 * k;
    let ring = |l: f32, t: f32, r: f32, b: f32, round: f32| p.ring(area(x + l * k, y + t * k, (r - l) * k, (b - t) * k), round * k, w, c, o);
    let line = |a: (f32, f32), b: (f32, f32)| p.line((x + a.0 * k, y + a.1 * k), (x + b.0 * k, y + b.1 * k), w, c, o);
    match kind {
        "laptop" => { ring(-7.5, -7.0, 7.5, 4.0, 1.8); line((-10.0, 7.5), (10.0, 7.5)); }
        "tablet" => { ring(-6.5, -9.0, 6.5, 9.0, 2.4); line((-1.2, 5.8), (1.2, 5.8)); }
        "phone" => { ring(-5.0, -9.5, 5.0, 9.5, 2.4); line((-1.0, 6.4), (1.0, 6.4)); }
        "server" => {
            ring(-8.5, -8.0, 8.5, -0.8, 2.2);
            ring(-8.5, 0.8, 8.5, 8.0, 2.2);
            for t in [-4.4, 4.4] { p.dot(x - 5.0 * k, y + t * k, 1.1 * k, c, o); line((0.5, t), (5.0, t)); }
        }
        _ => { ring(-9.0, -8.5, 9.0, 4.5, 1.8); line((0.0, 4.5), (0.0, 8.5)); line((-4.0, 8.5), (4.0, 8.5)); }
    }
}

/// The drawing on a soft plate, with a dot when the device is there.
pub fn face(s: &Pen, d: (&str, Way), a: Area, ink: Rgb, paper: Rgb, there: f32) {
    s.fill(a, a.h * 0.28, ink, 0.09);
    let (x, y) = a.mid();
    icon(s, d.0, (x, y), a.h * 0.52, ink, 0.62 + 0.38 * there);
    if there > 0.01 {
        let slow = matches!(d.1, Way::Relay(_));
        let (dx, dy) = (a.x + a.w - 5.0, a.y + a.h - 5.0);
        s.dot(dx, dy, 7.5 * there, paper, 1.0);
        s.dot(dx, dy, 5.0 * there, if slow { [0.93, 0.68, 0.20] } else { [0.25, 0.78, 0.42] }, 1.0);
    }
}
pub fn here(w: Way) -> bool {
    matches!(w, Way::Direct(_) | Way::Relay(_))
}

/// A small line in the middle, for windows with nothing in them.
pub fn hint(p: &Pen, t: &str, x: f32, y: f32, w: f32, ink: Rgb) -> f32 {
    p.say(t, FALLBACK, 14.0, 400.0, x, y, w, true, ink, 0.86).1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p gyre-app two_devices -- --ignored --nocapture`
    #[test]
    #[ignore = "opens the network"]
    fn two_devices_and_their_cards() {
        let home = std::env::temp_dir().join(format!("gyre-mates-{}", std::process::id()));
        std::env::set_var("GYRE_HOME", &home);
        prefs::set("dev.reach", "near");
        prefs::set("dev.folder", &home.join("in").display().to_string());
        let heard = Arc::new(Mutex::new(vec![]));
        let (h, there) = (heard.clone(), home.join("there"));
        let other = Devices::open(&there, "Other", Set { reach: Reach::Near, relay: String::new(), folder: there.join("in"), ask_mine: false, ask_friends: true }, move |n| if let News::Over(p) = n { lock(&h).push(p); }).unwrap();
        let until = |what: &str, f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < 40, "{what}"); std::thread::sleep(Duration::from_millis(20)); } };
        let me = engine().unwrap();
        assert!(ring().is_empty() && find("Other").is_none());
        let i = other.invite(true).unwrap();
        let t = Instant::now();
        let f = loop { match me.find(&i.code) { Ok(f) => break f, Err(e) => assert!(t.elapsed().as_secs() < 40, "{e:#}") } };
        std::thread::scope(|s| { s.spawn(|| { until("nobody was asked", &|| i.asks().is_some()); i.answer(true); }); me.yes(f).unwrap(); });
        until("nobody in the ring", &|| ring().iter().map(|s| s.label.as_str()).eq(["Other", "All"]));
        let id = find("other").unwrap();
        assert_eq!(ring()[0].recipe, format!("send {id}"));

        // out of the wheel, with a card that ends with the file
        let file = home.join("A film.mp4");
        std::fs::write(&file, vec![7u8; 9_000_000]).unwrap();
        crate::give::go(&id, crate::give::What::Files(vec![file.clone()]), true);
        until("nothing was sent", &|| lock(&heard).len() == 1);
        assert_eq!(std::fs::read(there.join("in/A film.mp4")).unwrap().len(), 9_000_000);
        let p = me.parcels().pop().unwrap();
        until("the end was not heard", &|| p.is() == Is::Done);
        assert_eq!((title(&p), says(&p).0), ("A film.mp4".into(), "To Other, 9 MB".into()));
        assert!(news(p.clone(), true, true).is_none(), "the page shows it already");
        let j = card(p);
        until("the card did not end", &|| j.look(|s| s.end.is_some()));
        assert_eq!(j.look(|s| s.end.clone().unwrap().unwrap()), Finished { title: "Sent".into(), note: "to Other".into(), files: vec![] });

        // and back
        other.send(&other.list()[0].id, vec![file], None).unwrap();
        until("nothing came", &|| me.parcels().iter().any(|p| !p.out && p.is() == Is::Done));
        let p = me.parcels().into_iter().find(|p| !p.out).unwrap();
        assert_eq!((says(&p).0, p.files()), ("From Other, 9 MB".into(), vec![home.join("in").join("A film.mp4")]));
        crate::give::go(&id, crate::give::What::Words("https://a.org".into()), false);
        until("no words", &|| lock(&heard).iter().any(|p| p.text == "https://a.org"));
        println!("all in {:.1?}", t.elapsed());
        drop(me);
        close();
        drop(other);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Starts nothing itself: `npm run dev` in `server` with its output in a file, then
    /// `GYRE_ID=http://127.0.0.1:8787 GYRE_MAILS=that/file cargo test -p gyre-app signing_in -- --ignored --nocapture`
    #[test]
    #[ignore = "needs the server"]
    fn signing_in_with_a_mail() {
        let base = std::env::temp_dir().join(format!("gyre-mail-{}", std::process::id()));
        let log = std::env::var("GYRE_MAILS").expect("GYRE_MAILS");
        let address = |n: &str| format!("{n}{}@example.org", std::process::id());
        let open = |name: &str| {
            let (h, heard) = (base.join(name), Arc::new(Mutex::new(vec![])));
            let l = heard.clone();
            let d = Devices::open(&h, name, Set { reach: Reach::Everywhere, relay: String::new(), folder: h.join("in"), ask_mine: false, ask_friends: true }, move |n| {
                lock(&l).push(match n { News::Joins(c) => format!("joins {}", c.name), News::Linked(c) => format!("linked {}", c.name), News::Refused => "refused".into(), News::SignedOut => "signed out".into(), News::Out => "out".into(), _ => return });
            }).unwrap();
            sign_in_at(&d);
            (d, heard)
        };
        let until = |what: &str, f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < 60, "{what}"); std::thread::sleep(Duration::from_millis(30)); } };
        let enter = |d: &Devices, mail: &str| {
            let ticket = d.mail(mail, "en").unwrap();
            let said = || std::fs::read_to_string(&log).unwrap().lines().rev().find_map(|l| l.split_once(&format!("mail to {}: ", mail.to_lowercase())).map(|l| l.1[..6].to_string()));
            until("no mail", &|| said().is_some());
            let code = said().unwrap();
            let wrong = d.sign_in(mail, &ticket, "12").unwrap_err().to_string();
            assert_eq!(wrong, "This is not the code. 4 tries left");
            d.sign_in(mail, &ticket, &code).unwrap()
        };
        let (desk, laptop, thief) = (open("Desk"), open("Laptop"), open("Thief"));
        assert_eq!(desk.0.mail("nobody", "en").unwrap_err().to_string(), "This is not a mail address");
        let t = Instant::now();
        let a = enter(&desk.0, &address("Yume"));
        assert_eq!((a.address.clone(), a.waits, desk.0.alone()), (address("yume"), false, true));
        // the server lets one mail go out in forty seconds, and the test does not wait for it
        std::thread::sleep(Duration::from_secs(41));
        let a = enter(&laptop.0, &address("yume"));
        assert_eq!((a.waits, a.on.iter().map(|c| c.name.as_str()).collect::<Vec<_>>()), (true, vec!["Desk"]));
        assert!(laptop.0.list().is_empty() && desk.0.list().is_empty(), "nobody is in without a yes");
        let t1 = Instant::now();
        until("Desk was not asked", &|| desk.0.joins().iter().any(|c| c.name == "Laptop"));
        println!("Desk was asked after {:.1?}", t1.elapsed());
        let id = desk.0.joins()[0].id.clone();
        assert_eq!(gyre_devices::number(&id), gyre_devices::number(&laptop.0.me().id));
        let t1 = Instant::now();
        desk.0.let_in(&id, true);
        until("Laptop is not in", &|| laptop.0.account().is_some_and(|a| !a.waits) && laptop.0.list().iter().any(|d| d.name == "Desk" && d.mine));
        println!("Laptop was in after {:.1?}", t1.elapsed());
        assert!(lock(&laptop.1).iter().any(|n| n == "linked Desk"));
        // somebody who can read the mail is still not in
        std::thread::sleep(Duration::from_secs(41));
        assert!(enter(&thief.0, &address("yume")).waits);
        until("nobody was asked", &|| !desk.0.joins().is_empty() || !laptop.0.joins().is_empty());
        let who = if desk.0.joins().is_empty() { &laptop.0 } else { &desk.0 };
        who.let_in(&thief.0.me().id, false);
        until("the no was not heard", &|| lock(&thief.1).iter().any(|n| n == "refused"));
        assert!(thief.0.list().is_empty() && thief.0.account().is_none() && desk.0.list().len() == 1);
        // away from here
        laptop.0.sign_out().unwrap();
        until("Desk still knows Laptop", &|| desk.0.list().is_empty());
        assert!(laptop.0.account().is_none() && laptop.0.list().is_empty() && desk.0.account().is_some());
        desk.0.end_account().unwrap();
        assert!(desk.0.account().is_none());
        println!("all in {:.1?}", t.elapsed());
        drop((desk, laptop, thief));
        let _ = std::fs::remove_dir_all(&base);
    }
}
