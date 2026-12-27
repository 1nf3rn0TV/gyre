//! The window for a phone: a code to point the camera at. In the same Wi-Fi the phone gets everything straight from
//! this PC and can send things back. From anywhere else there is a way through Cloudflare, a file host, or a cloud.

use crate::clouds::{self, Cloud};
use crate::door::Door;
use crate::gpu::Gpu;
use crate::look::Dressed;
use crate::pictures::Pictures;
use crate::text::{Text, FALLBACK};
use crate::ui::*;
use crate::words::tr;
use crate::{app, devices, jobs, shell};
use anyhow::{Context, Result};
use gyre_tools::helper::{is_ready, Helper};
use gyre_tools::lend::{self, Tunnel};
use gyre_tools::recipe::Recipe;
use gyre_tools::{prefs, run, CancelToken, Cx, Temp};
use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WAYS: [(&str, &str); 4] = [("Same Wi-Fi", "wifi"), ("Anywhere", "pc"), ("File host", "host"), ("My cloud", "cloud")];
const DAYS: [(&str, u32); 4] = [("1 day", 1), ("7 days", 7), ("30 days", 30), ("Until I remove it", 0)];

/// Something that is made on another thread.
struct Going<T> {
    end: Receiver<Result<T>>,
    at: Arc<AtomicU32>,
    stop: CancelToken,
}
impl<T: Send + 'static> Going<T> {
    fn start(f: impl FnOnce(Cx) -> Result<T> + Send + 'static) -> Going<T> {
        let (s, end) = channel();
        let (at, stop) = (Arc::new(AtomicU32::new(0)), CancelToken::new());
        let (a, c) = (at.clone(), stop.clone());
        std::thread::spawn(move || {
            let say = |v: f32| { a.store((v * 1000.0) as u32, Relaxed); app::wake(); };
            let _ = s.send(f(Cx { say: &say, cancel: &c }));
            app::wake();
        });
        Going { end, at, stop }
    }
    fn far(&self) -> f32 {
        self.at.load(Relaxed) as f32 / 1000.0
    }
}
impl<T> Drop for Going<T> {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

enum Is<T> {
    Not,
    Going(Going<T>),
    There(T),
    Bad(String),
}
impl<T> Is<T> {
    fn look(&mut self) {
        let Is::Going(g) = self else { return };
        match g.end.try_recv() {
            Ok(Ok(v)) => *self = Is::There(v),
            Ok(Err(e)) => *self = Is::Bad(jobs::plain(&e)),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => *self = Is::Bad("It did not work".into()),
            _ => {}
        }
    }
}

/// A link to a copy: the address, who keeps it, and until when.
type Copy = (String, String, u64);

pub struct Phone {
    win: Win,
    door: Arc<Door>,
    port: u16,
    files: Vec<PathBuf>,
    title: String,
    way: usize,
    nets: Vec<(String, String)>,
    net: usize,
    tunnel: Is<Tunnel>,
    getting: Option<Arc<jobs::Job>>,
    host: Is<Copy>,
    cloud: Is<(PathBuf, bool)>,
    /// What the cloud copied.
    share: Option<String>,
    before: Option<String>,
    looked: Instant,
    help: bool,
    blue: bool,
    pictures: Pictures,
    copied: f32,
}

/// The addresses of this PC in the networks it is in, the one that leads to the internet first. Nothing is sent to find out.
fn addresses() -> Vec<(String, String)> {
    let first = UdpSocket::bind("0.0.0.0:0").and_then(|s| { s.connect("192.0.2.1:9")?; s.local_addr() }).ok().map(|a| a.ip().to_string());
    let mut v: Vec<(String, String)> = vec![];
    unsafe {
        let mut n = 32_768u32;
        for _ in 0..3 {
            let mut b = vec![0u64; n as usize / 8 + 1];
            let p = b.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
            let r = GetAdaptersAddresses(AF_INET.0 as u32, GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, None, Some(p), &mut n);
            if r == 111 { continue; }
            if r != 0 { break; }
            let mut a = p;
            while let Some(i) = a.as_ref() {
                // cables and Wi-Fi that are up; what programs make up themselves is of no use to a phone
                let real = matches!(i.IfType, 6 | 71) && i.OperStatus.0 == 1;
                let name = i.FriendlyName.to_string().unwrap_or_default();
                let made_up = ["vEthernet", "VirtualBox", "VMware", "WSL", "Docker", "Hyper-V"].iter().any(|w| name.contains(w) || i.Description.to_string().unwrap_or_default().contains(w));
                let mut u = i.FirstUnicastAddress;
                while let Some(x) = u.as_ref() {
                    if let Some(s) = (x.Address.lpSockaddr as *const SOCKADDR_IN).as_ref() {
                        let ip = Ipv4Addr::from(u32::from_be(s.sin_addr.S_un.S_addr));
                        if real && !made_up && !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() { v.push((name.clone(), ip.to_string())); }
                    }
                    u = x.Next;
                }
                a = i.Next;
            }
            break;
        }
    }
    // somebody who is connected some other way still gets a link
    if v.is_empty() { v.extend(first.clone().filter(|f| !f.starts_with("127.") && f != "0.0.0.0").map(|f| ("This PC".into(), f))); }
    v.sort_by_key(|x| Some(&x.1) != first.as_ref());
    v
}

/// Whether this PC has Bluetooth that is switched on.
fn bluetooth() -> bool {
    use windows::Win32::Devices::Bluetooth::*;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    unsafe {
        let mut h = HANDLE::default();
        let p = BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 };
        let Ok(f) = BluetoothFindFirstRadio(&p, &mut h) else { return false };
        let _ = (BluetoothFindRadioClose(f), CloseHandle(h));
        true
    }
}

/// A file host or a cloud takes one file, so several of them travel as a zip.
fn one(files: &[PathBuf], tmp: &Temp, cx: Cx) -> Result<PathBuf> {
    match files {
        [f] if f.is_file() => Ok(f.clone()),
        _ => run::run(files, &Recipe::parse("zip")?, &tmp.0, "", Cx { say: &|_| {}, cancel: cx.cancel })?.files.into_iter().next().context("There is nothing to send"),
    }
}

fn long(minutes: u32) -> String {
    match minutes { m if m < 60 => format!("{m} minutes"), 60 => "1 hour".into(), m if m < 1440 => format!("{} hours", m / 60), 1440 => "1 day".into(), m => format!("{} days", m / 1440) }
}
fn left(until: u64) -> String {
    let s = until.saturating_sub(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    match s { s if s >= 172_800 => format!("{} days", s / 86_400), s if s >= 7200 => format!("{} hours", s / 3600), s => format!("{} minutes", (s / 60).max(1)) }
}

impl Phone {
    pub fn new(gpu: &Gpu, files: Vec<PathBuf>) -> Result<Phone> {
        // tests and pictures of the window must not make Windows ask about the network
        let still = std::env::var_os("GYRE_HOME").is_some();
        let l = TcpListener::bind(if still { "127.0.0.1:0" } else { "0.0.0.0:0" }).context("The network did not let Gyre in")?;
        let port = l.local_addr()?.port();
        let door = Door::open(l, files.clone(), devices::folder())?;
        let title = if files.is_empty() { "Send photos, films and words both ways".into() } else { jobs::title(&files) };
        let win = Win::new(gpu, "Phone", (456.0, 640.0), (0.0, 0.0), None, WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, WS_EX_TOPMOST)?;
        let way = WAYS.iter().position(|w| w.1 == prefs::get("lend.way")).unwrap_or(0);
        let nets = if still { vec![("Wi-Fi".into(), "192.168.1.20".into())] } else { addresses() };
        if clouds::all().is_empty() { clouds::look(); }
        // for another place somebody has to press once more, a link into the internet never opens by itself
        Ok(Phone {
            win, door, port, title, way: if files.is_empty() { 0 } else { way }, files, nets, net: 0, tunnel: Is::Not, getting: None, host: Is::Not, cloud: Is::Not, share: None, before: None,
            looked: Instant::now(), help: false, blue: !still && bluetooth(), pictures: Pictures::default(), copied: 9.0,
        })
    }

    fn ways(&self) -> usize {
        if self.files.is_empty() { 2 } else { 4 }
    }

    fn open_tunnel(&mut self) {
        let port = self.port;
        self.door.far.store(true, Relaxed);
        self.door.takes_far.store(self.files.is_empty(), Relaxed);
        let secret = self.door.secret.clone();
        self.tunnel = Is::Going(Going::start(move |cx| {
            let t = Tunnel::open(port, cx)?;
            // the new name takes a moment to get around
            let start = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(1200));
                cx.go_on()?;
                if gyre_tools::net::get(&format!("{}/{secret}/list", t.url), "", 1 << 20).is_ok() { return Ok(t); }
                anyhow::ensure!(start.elapsed() < Duration::from_secs(45), "The link opened, but nothing comes through. Try again in a minute");
            }
        }));
    }

    fn upload(&mut self) {
        let (files, wish, minutes) = (self.files.clone(), prefs::get("lend.host"), prefs::num("lend.keep") as u32);
        self.host = Is::Going(Going::start(move |cx| {
            let tmp = Temp::new()?;
            let f = one(&files, &tmp, cx)?;
            let (url, host, keeps) = lend::upload(&f, &wish, minutes, cx)?;
            let until = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() + keeps as u64 * 60;
            clouds::remember(serde_json::json!({"key": clouds::key(&files), "url": url, "host": host, "until": until}));
            Ok((url, host.into(), until))
        }));
    }

    fn to_cloud(&mut self, c: &'static Cloud) {
        let (files, days) = (self.files.clone(), prefs::num("lend.days") as u32);
        (self.share, self.before) = (None, clouds::copied());
        self.cloud = Is::Going(Going::start(move |cx| {
            let tmp = Temp::new()?;
            let f = one(&files, &tmp, cx)?;
            clouds::lend(c, &f, days * 1440, &|| !cx.cancel.is_cancelled())
        }));
    }

    /// The code, or what stands in its place while there is none.
    fn code(&mut self, gpu: &Gpu, p: &Pen, a: Area, link: Option<&str>, wait: &str, far: Option<f32>, ink: Rgb) {
        let o = self.win.ui.flow(60, link.is_some() as i32 as f32, 160.0, 25.0).clamp(0.0, 1.0);
        p.rim(a, 22.0, 1.0, ink, 0.20, 0.07);
        p.fill(a, 22.0, ink, 0.05);
        p.fill(a, 22.0, [1.0; 3], o);
        if let Some(l) = link {
            let t = l.to_string();
            if let Some((b, _)) = self.pictures.get(gpu, l, move || Some(gyre_tools::svg::draw(&run::qr(&t).ok()?, 1024, 1024).ok()?)) { p.image(&b, a, 22.0, o); }
            return;
        }
        let m = a.mid();
        p.mid(wait, 15.0, 600.0, m.0, m.1 - 14.0, ink, 0.95);
        let (bw, x) = (150.0, m.0 - 75.0);
        p.fill(area(x, m.1 + 12.0, bw, 4.0), 2.0, ink, 0.18);
        match far {
            Some(f) => { let f = self.win.ui.flow(62, f, 120.0, 22.0).clamp(0.0, 1.0); self.win.ui.filled(p, area(x, m.1 + 12.0, bw * f, 4.0)); }
            // a light that glides from side to side
            None => { let t = 0.5 - 0.5 * (self.win.time * 2.1).cos(); self.win.ui.filled(p, area(x + t * (bw - 44.0), m.1 + 12.0, 44.0, 4.0)); }
        }
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.door.close();
    }
}

impl Panel for Phone {
    fn win(&mut self) -> &mut Win {
        &mut self.win
    }
    /// Files that are dropped here go to the phone as well.
    fn files(&mut self, files: Vec<PathBuf>) {
        self.files.extend(files.iter().filter(|f| !self.files.contains(f)).cloned().collect::<Vec<_>>());
        self.title = jobs::title(&self.files);
        self.door.add(files);
        (self.host, self.cloud, self.share) = (Is::Not, Is::Not, None);
        self.win.stir();
    }

    fn frame(&mut self, gpu: &Gpu, text: &Text, dress: &Dressed) -> Result<()> {
        self.tunnel.look();
        self.host.look();
        self.cloud.look();
        if self.looked.elapsed() > Duration::from_millis(500) {
            self.looked = Instant::now();
            if let Is::There(t) = &mut self.tunnel { if !t.alive() { self.tunnel = Is::Bad("The link closed".into()); } }
            // the cloud copies its link, and here it turns into a code
            if self.way == 3 && self.share.is_none() && matches!(self.cloud, Is::Going(_) | Is::There(_)) {
                self.share = clouds::copied().filter(|c| self.before.as_ref() != Some(c));
            }
        }
        let page = &dress.skin.page;
        let (ink, paper) = colours(page);
        let (p, w, _) = self.win.begin(gpu, text, dress)?;
        macro_rules! ui { () => { self.win.ui } }
        let esc = ui!().key(VK_ESCAPE);
        let x = 30.0;
        let iw = w - x * 2.0;
        let mut y = 20.0;
        y += p.say("Phone", &page.font, 26.0, 600.0, x, y, iw, false, ink, 1.0).1 + 1.0;
        y += p.name(&self.title, FALLBACK, 13.5, 400.0, x, y, iw, false, ink, 0.88).1 + 14.0;
        let ways: Vec<&str> = WAYS[..self.ways()].iter().map(|w| w.0).collect();
        let (h, i) = ui!().choice(&p, 700, (x, y, iw), &ways, self.way, ink, paper);
        if let Some(i) = i {
            self.way = i;
            self.copied = 9.0;
            prefs::set("lend.way", WAYS[i].1);
        }
        y += h + 16.0;
        let side = iw - 56.0;
        let a = area(x + 28.0, y, side, side);
        let mut link: Option<String> = None;
        let mut says: Vec<(String, f32)> = vec![];
        let n = (self.door.fetched.load(Relaxed), self.door.came.load(Relaxed));
        let moved = match n { (0, 0) => String::new(), (a, 0) => format!("{a} sent"), (0, b) => format!("{b} came in"), (a, b) => format!("{a} sent, {b} came in") };
        match self.way {
            0 => {
                match self.nets.get(self.net) {
                    Some(n) => link = Some(format!("http://{}:{}/{}", n.1, self.port, self.door.secret)),
                    None => says.push(("This PC is in no network. Anywhere works without one in common, once you are online.".into(), 0.95)),
                }
                if link.is_some() {
                    self.code(gpu, &p, a, link.as_deref(), "", None, ink);
                    y += side + 16.0;
                    says.push((if !moved.is_empty() { moved } else if self.door.ready() { "Point the camera of your phone at the code".into() } else { "Getting the files ready".into() }, 1.0));
                    says.push(("Phone and PC must be in the same Wi-Fi. The link works until you close this window.".into(), 0.88));
                }
            }
            1 => {
                let ready = is_ready(Helper::Tunnel);
                if let Some(j) = &self.getting { if j.look(|s| s.end.is_some()) { self.getting = None; if ready { self.open_tunnel(); } } }
                let going = self.getting.is_some() || matches!(self.tunnel, Is::Going(_));
                if let Is::There(t) = &self.tunnel { link = Some(format!("{}/{}", t.url, self.door.secret)); }
                if link.is_some() || going {
                    let (wait, far) = match &self.getting { Some(j) => (format!("Getting {}", Helper::Tunnel.info().name), Some(j.look(|s| s.fraction))), None => ("Opening the link".into(), None) };
                    self.code(gpu, &p, a, link.as_deref(), &wait, far, ink);
                    y += side + 16.0;
                }
                if link.is_some() {
                    says.push((if moved.is_empty() { "Point the camera at the code, on any network".into() } else { moved }, 1.0));
                    says.push(("Everything stays on this PC and goes to whoever has the link, through Cloudflare. It ends when you close this window.".into(), 0.88));
                } else if !going {
                    if let Is::Bad(e) = &self.tunnel { says.push((e.clone(), 1.0)); }
                    says.push(("A link that opens on any network, also far away. Nothing is uploaded: the files stay on this PC, and Cloudflare leads the way to them. It ends when you close this window.".into(), 0.92));
                    if !ready { says.push((format!("This needs {}, free, {} MB.", Helper::Tunnel.info().name, Helper::Tunnel.left()), 0.92)); }
                }
            }
            2 => {
                let key = clouds::key(&self.files);
                if matches!(self.host, Is::Not) { if let Some(k) = clouds::known(&key) { self.host = Is::There(k); } }
                match &self.host {
                    Is::There((u, h, until)) => {
                        link = Some(u.clone());
                        let t = format!("{h} deletes it in {}", left(*until));
                        self.code(gpu, &p, a, link.as_deref(), "", None, ink);
                        y += side + 16.0;
                        says.push((t, 1.0));
                        says.push(("Anybody with the link can open it until then, also when this PC is off.".into(), 0.88));
                    }
                    Is::Going(g) => {
                        let f = g.far();
                        self.code(gpu, &p, a, None, if f > 0.0 { "Uploading" } else { "Getting it ready" }, (f > 0.0).then_some(f), ink);
                        y += side + 16.0;
                    }
                    _ => {
                        if let Is::Bad(e) = &self.host { says.push((e.clone(), 1.0)); }
                        says.push(("Puts a copy on a free site that deletes it later. Whoever runs the site can open it, and so can anybody with the link, so keep private things out of it.".into(), 0.92));
                    }
                }
            }
            _ => {
                if let Some(s) = &self.share { link = Some(s.clone()); }
                match &self.cloud {
                    _ if link.is_some() => {
                        self.code(gpu, &p, a, link.as_deref(), "", None, ink);
                        y += side + 16.0;
                        says.push(("The link of your cloud. It works when this PC is off, as long as the copy is there.".into(), 0.95));
                    }
                    Is::Going(_) => {
                        self.code(gpu, &p, a, None, "Waiting for your cloud", None, ink);
                        y += side + 16.0;
                    }
                    Is::There((f, asked)) => {
                        let (f, asked) = (f.clone(), *asked);
                        self.code(gpu, &p, a, None, "Waiting for the link", None, ink);
                        y += side + 16.0;
                        says.push((if asked { "Copy the link in the window of your cloud. The code comes by itself.".into() } else { "Right click the copy, choose Share or Copy link of your cloud, and copy the link. The code comes by itself.".into() }, 0.95));
                        if !asked && ui!().button(&p, 730, area(x, y + 60.0, iw, 40.0), "Show the copy", 0.0, ink, paper) { shell::reveal(&f); }
                    }
                    is => {
                        if let Is::Bad(e) = is { says.push((e.clone(), 1.0)); }
                        says.push((if clouds::all().is_empty() { "No cloud folder is on this PC. Install OneDrive, Google Drive, Dropbox, iCloud, Box, Nextcloud, Proton Drive, MEGA or pCloud, and it appears here.".into() } else { "Puts a copy in your own cloud, and your cloud makes the link. It works when this PC is off.".into() }, 0.92));
                    }
                }
            }
        }
        for (i, (t, o)) in says.iter().enumerate() {
            let first = i == 0 && *o > 0.99;
            y += p.say(t, FALLBACK, if first { 15.0 } else { 13.5 }, if first { 600.0 } else { 400.0 }, x, y, iw, true, ink, *o).1 + 6.0;
        }
        y += 8.0;

        // what can be chosen, and what can be pressed
        let key = |ui: &mut Ui, id: u32, y: &mut f32, name: &str, solid: f32| { let c = ui.button(&p, id, area(x, *y, iw, 42.0), name, solid, ink, paper); *y += 50.0; c };
        match self.way {
            0 if self.nets.len() > 1 => {
                let names: Vec<String> = self.nets.iter().map(|n| format!("{}, {}", n.0, n.1)).collect();
                let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
                y += p.say("Network", FALLBACK, 13.5, 600.0, x, y, iw, false, ink, 0.92).1 + 6.0;
                let (h, i) = ui!().choice(&p, 720, (x, y, iw), &names, self.net, ink, paper);
                if let Some(i) = i { self.net = i; }
                y += h + 12.0;
            }
            1 if link.is_some() && !self.files.is_empty() => {
                p.say("It may send files here too", FALLBACK, 14.0, 600.0, x, y + 8.0, iw - 60.0, false, ink, 0.92);
                let on = self.door.takes_far.load(Relaxed);
                if ui!().switch(&p, 722, area(x, y, iw, 36.0), on, ink, paper) { self.door.takes_far.store(!on, Relaxed); }
                y += 48.0;
            }
            1 if link.is_none() && self.getting.is_none() && !matches!(self.tunnel, Is::Going(_)) => {
                if is_ready(Helper::Tunnel) {
                    if key(&mut self.win.ui, 724, &mut y, "Open a link", 1.0) { self.open_tunnel(); }
                } else if key(&mut self.win.ui, 726, &mut y, "Get it and open a link", 1.0) { self.getting = Some(jobs::fetch(Helper::Tunnel, None)); }
            }
            2 if matches!(self.host, Is::Not | Is::Bad(_)) => {
                let at = lend::HOSTS.iter().position(|h| h.id == prefs::get("lend.host")).map_or(0, |i| i + 1);
                let mut names = vec!["Automatic"];
                names.extend(lend::HOSTS.iter().map(|h| h.name));
                let (h, i) = ui!().choice(&p, 740, (x, y, iw), &names, at, ink, paper);
                if let Some(i) = i { prefs::set("lend.host", if i == 0 { "auto" } else { lend::HOSTS[i - 1].id }); }
                y += h + 10.0;
                let keeps = if at == 0 { lend::HOSTS[0].keeps } else { lend::HOSTS[at - 1].keeps };
                let names: Vec<String> = keeps.iter().map(|k| long(*k)).collect();
                let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
                let now = keeps.iter().position(|k| *k >= prefs::num("lend.keep") as u32).unwrap_or(keeps.len() - 1);
                let (h, i) = ui!().choice(&p, 760, (x, y, iw), &names, now, ink, paper);
                if let Some(i) = i { prefs::set("lend.keep", &keeps[i].to_string()); }
                y += h + 12.0;
                if at == 4 { y += p.say("The site around the file shows advertising with false download buttons. The code leads to the file itself.", FALLBACK, 13.5, 400.0, x, y, iw, true, ink, 0.92).1 + 10.0; }
                let no = match &self.files[..] { [f] if f.is_file() => if at == 0 { lend::HOSTS[..3].iter().map(|h| h.no(f)).collect::<Option<Vec<_>>>().map(|v| v[0].clone()) } else { lend::HOSTS[at - 1].no(f) }, _ => None };
                if let Some(t) = no {
                    y += p.say(&format!("{}. Anywhere takes every file.", tr(&t)), FALLBACK, 13.5, 600.0, x, y, iw, true, ink, 0.95).1 + 10.0;
                } else if key(&mut self.win.ui, 780, &mut y, "Upload", 1.0) { self.upload(); }
            }
            3 if link.is_none() && matches!(self.cloud, Is::Not | Is::Bad(_)) && !clouds::all().is_empty() => {
                let all = clouds::all();
                let at = all.iter().position(|c| c.id == prefs::get("lend.cloud")).unwrap_or(0);
                let names: Vec<&str> = all.iter().map(|c| c.name.as_str()).collect();
                if all.len() > 1 {
                    let (h, i) = ui!().choice(&p, 742, (x, y, iw), &names, at, ink, paper);
                    if let Some(i) = i { prefs::set("lend.cloud", &all[i].id); }
                    y += h + 10.0;
                }
                y += p.say("Remove the copy after", FALLBACK, 13.5, 600.0, x, y, iw, false, ink, 0.92).1 + 6.0;
                let now = DAYS.iter().position(|d| d.1 == prefs::num("lend.days") as u32).unwrap_or(1);
                let (h, i) = ui!().choice(&p, 762, (x, y, iw), &DAYS.map(|d| d.0), now, ink, paper);
                if let Some(i) = i { prefs::set("lend.days", &DAYS[i].1.to_string()); }
                y += h + 14.0;
                if key(&mut self.win.ui, 782, &mut y, &format!("Make a link with {}", names[at]), 1.0) { self.to_cloud(&all[at]); }
            }
            3 if matches!(self.cloud, Is::There((_, false))) && link.is_none() => y += 50.0,
            _ => {}
        }
        self.copied += ui!().dt;
        if let Some(l) = &link {
            let word = if self.copied < 1.6 { "Copied" } else { "Copy the link" };
            let two = self.way == 0 && self.blue && !self.files.is_empty() || self.way == 2 || self.way == 3;
            let bw = if two { (iw - 10.0) / 2.0 } else { iw };
            if ui!().button(&p, 1, area(x, y, bw, 42.0), word, 0.0, ink, paper) { shell::copy_text(l)?; self.copied = 0.0; }
            if two && ui!().button(&p, 3, area(x + bw + 10.0, y, bw, 42.0), if self.way == 0 { "Bluetooth" } else { "New link" }, 0.0, ink, paper) {
                match self.way { 0 => blue(&self.files), 2 => { clouds::forget(&clouds::key(&self.files)); self.host = Is::Not; } _ => (self.cloud, self.share) = (Is::Not, None) }
            }
            y += 50.0;
        }
        if self.way == 0 {
            if ui!().button(&p, 5, area(x, y, iw, 38.0), if self.help { "Close the help" } else { "The page does not open" }, 0.0, ink, paper) { self.help = !self.help; }
            y += 50.0;
            if self.help {
                for t in ["Windows asks once if Gyre may use the network. If the answer was no, change it here.", "The phone has to be in the same Wi-Fi, not on mobile data and not in a guest network.", "Turn a VPN off for a moment, on the phone and on this PC.", "Some routers keep phones and PCs apart. Then take Anywhere, it does not mind."] {
                    p.dot(x + 4.0, y + 9.0, 2.2, ink, 0.9);
                    y += p.say(t, FALLBACK, 13.5, 400.0, x + 16.0, y, iw - 16.0, true, ink, 0.92).1 + 7.0;
                }
                y += 6.0;
                if ui!().button(&p, 7, area(x, y, iw, 38.0), "Open the firewall list of Windows", 0.0, ink, paper) { firewall(); }
                y += 50.0;
            }
        }
        y += 12.0;
        self.win.end(gpu)?;
        self.win.fit(w, y);
        let going = self.getting.is_some() || matches!(self.tunnel, Is::Going(_)) || matches!(self.host, Is::Going(_)) || self.way == 3 && self.share.is_none() && matches!(self.cloud, Is::Going(_) | Is::There(_));
        self.win.lively = self.pictures.busy() || self.copied < 1.8 || going;
        if esc {
            app::send(app::Event::Closed(self.win.hwnd.0 as isize));
        }
        Ok(())
    }
}

/// The sender that Windows has for Bluetooth.
fn blue(files: &[PathBuf]) {
    let exe = Path::new(&std::env::var_os("SystemRoot").unwrap_or_default()).join("System32").join("fsquirt.exe");
    if let Err(e) = std::process::Command::new(exe).args(files.iter().filter(|f| f.is_file())).spawn() { app::log(&format!("Bluetooth: {e}")); }
}
/// The list of programs that may use the network. Only the person can change it.
fn firewall() {
    let exe = Path::new(&std::env::var_os("SystemRoot").unwrap_or_default()).join("System32").join("control.exe");
    let _ = std::process::Command::new(exe).args(["/name", "Microsoft.WindowsFirewall", "/page", "pageConfigureApps"]).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_said_short() {
        assert_eq!([5, 60, 720, 1440, 4320].map(long), ["5 minutes", "1 hour", "12 hours", "1 day", "3 days"]);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert_eq!([now + 100, now + 7300, now + 200_000].map(left), ["1 minutes", "2 hours", "2 days"]);
    }

    #[test]
    fn this_pc_knows_its_addresses() {
        for (n, a) in addresses() { assert!(!n.is_empty() && a.parse::<Ipv4Addr>().is_ok_and(|a| !a.is_loopback()), "{n} {a}"); }
    }
}
