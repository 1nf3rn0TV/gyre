use super::*;
use std::sync::mpsc::{channel, Receiver};

struct One {
    d: Devices,
    news: Receiver<String>,
    home: PathBuf,
}
/// A device in a folder of its own. `GYRE_FAR=1` goes over the internet as well.
fn one(name: &str) -> One {
    let home = std::env::temp_dir().join(format!("gyre-dev-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let (s, news) = channel();
    let d = Devices::open(&home, name, set(&home), move |n| {
        let _ = s.send(match n { News::Changed => return, News::Comes(p) => format!("comes {:?}", p.is()), News::Over(p) => format!("over {:?} {}", p.is(), p.why()), News::Linked(c) => format!("linked {}", c.name), News::Out => "out".into(), News::Asks => "asks".into(), News::Joins(c) => format!("joins {}", c.name), News::Refused => "refused".into(), News::SignedOut => "signed out".into() });
    }).unwrap();
    One { d, news, home }
}
fn set(home: &Path) -> Set {
    Set { reach: if std::env::var_os("GYRE_FAR").is_some() { Reach::Everywhere } else { Reach::Near }, relay: String::new(), folder: home.join("in"), ask_mine: false, ask_friends: true }
}
fn link(a: &One, b: &One, mine: bool) {
    let i = a.d.invite(mine).unwrap();
    let t = Instant::now();
    let f = loop {
        // the code has to go round first
        match b.d.find(&i.code) { Ok(f) => break f, Err(e) if t.elapsed().as_secs() > 60 => panic!("{e:#}"), _ => {} }
    };
    assert_eq!((f.card.name.clone(), f.mine), (a.d.me().name, mine));
    let name = b.d.me().name;
    std::thread::scope(|s| {
        s.spawn(|| { until("asked", || i.asks().is_some_and(|c| c.name == name)); i.answer(true); });
        b.d.yes(f).unwrap();
    });
    until("linked", || i.said().is_some_and(|s| s.is_ok()));
    println!("{} and {} linked in {:.1?}", a.d.me().name, b.d.me().name, t.elapsed());
}
fn until(what: &str, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed().as_secs() < 90, "{what} took too long");
        std::thread::sleep(Duration::from_millis(15));
    }
}
fn names(o: &One) -> Vec<String> { o.d.list().into_iter().map(|d| d.name).collect() }
fn id(o: &One) -> String { o.d.me().id }

#[test]
fn near_and_off_keep_a_signed_in_device_off_the_mail_server() {
    let a = one("NoServer");
    let d = &a.d;
    let (sent, requests) = channel();
    let web: Web = Arc::new(move |url, _, _| {
        sent.send(url.to_string()).unwrap();
        Ok((200, r#"{"ticket":"ok"}"#.into()))
    });
    d.inner.circle.lock().mail = Some(circle::Mail { address: "a@example.org".into(), waits: false, on: vec![] });
    for reach in [Reach::Near, Reach::Off] {
        // Simulate opening a saved account without starting real network endpoints.
        d.inner.set.lock().reach = reach;
        d.server("https://example.org", web.clone());
        d.refresh();
        assert!(d.inner.ask("me", serde_json::json!({})).is_err());
        assert!(d.mail("a@example.org", "en").is_err());
        assert!(d.sign_out().is_err());
        assert!(d.account().is_some());
        assert!(requests.try_recv().is_err());
    }
    d.inner.set.lock().reach = Reach::Everywhere;
    assert_eq!(d.mail("a@example.org", "en").unwrap(), "ok");
    assert_eq!(requests.try_recv().unwrap(), "https://example.org/v1/code");
    clean([a]);
}

#[test]
fn turning_devices_off_retires_the_displayed_code() {
    let a = one("RetireCode");
    a.d.inner.set.lock().reach = Reach::Near;
    let code = a.d.invite(true).unwrap();
    a.d.set(Set { reach: Reach::Off, ..set(&a.home) });
    assert!(a.d.inviting().is_none() && code.stop.is_cancelled());
    assert!(code.said().is_some_and(|r| r.is_err()));
    assert!(a.d.invite(true).is_err());
    clean([a]);
}

#[test]
fn files_go_from_one_to_the_other() {
    let (a, b) = (one("Desk"), one("Laptop"));
    link(&a, &b, true);
    assert_eq!((names(&a), names(&b)), (vec!["Laptop".to_string()], vec!["Desk".to_string()]));
    // a folder with many small ones, an empty one and one of 300 MB
    let src = a.home.join("Trip");
    std::fs::create_dir_all(src.join("small/none")).unwrap();
    for i in 0..400 { std::fs::write(src.join(format!("small/{i}.txt")), vec![i as u8; i * 7]).unwrap(); }
    let big: Vec<u8> = (0..300_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    std::fs::write(src.join("big.bin"), &big).unwrap();
    let t = Instant::now();
    let p = a.d.send(&id(&b), vec![src.clone()], None).unwrap();
    // A busy runner may need longer than 12 seconds to copy 300 MB. Time a stall,
    // not the total throughput. The shared wait still caps the transfer at 90 seconds.
    let mut last = (p.at(), Instant::now());
    until("sending", || {
        if p.is().over() { return true; }
        let progress = p.at();
        if progress > last.0 { last = (progress, Instant::now()); }
        if last.1.elapsed() > Duration::from_secs(12) {
            let q = b.d.parcels().pop();
            panic!("stalled: {:?} {:?} {:?}, there {:?}", p.is(), p.why(), progress, q.map(|q| (q.is(), q.why(), q.at())));
        }
        false
    });
    assert_eq!((p.is(), p.why()), (Is::Done, String::new()));
    println!("{} files, {} MB in {:.2?}, {:.0} MB/s, {:?}", p.count(), p.total() / 1_000_000, t.elapsed(), p.total() as f64 / 1e6 / t.elapsed().as_secs_f64(), a.d.list()[0].way);
    let got = b.home.join("in/Trip");
    assert!(std::fs::read(got.join("big.bin")).unwrap() == big && got.join("small/none").is_dir());
    for i in 0..400 { assert_eq!(std::fs::read(got.join(format!("small/{i}.txt"))).unwrap(), vec![i as u8; i * 7]); }
    assert_eq!(std::fs::read_dir(b.home.join("in")).unwrap().count(), 1, "nothing half done is left");
    assert_eq!(b.d.parcels()[0].files(), [got]);
    // words, the other way
    let p = b.d.send_text(&id(&a), "https://example.org and é").unwrap();
    until("words", || p.is().over() && !a.d.parcels().iter().filter(|p| !p.out).collect::<Vec<_>>().is_empty());
    assert_eq!(a.d.parcels().iter().find(|p| !p.out).unwrap().text, "https://example.org and é");
    assert!(a.news.try_iter().any(|n| n == "linked Laptop"));
    // a new name goes round
    b.d.call("Sofa", "tablet");
    until("a name", || names(&a) == ["Sofa"]);
    clean([a, b]);
}

/// Gyre is closed, or the PC goes off, in the middle of large pieces: what is on the disk counts all the same.
#[test]
fn a_sudden_end_loses_almost_nothing() {
    let (a, b) = (one("Start"), one("End"));
    link(&a, &b, true);
    let f = a.home.join("film.bin");
    std::fs::write(&f, vec![7u8; 400_000_000]).unwrap();
    let p = a.d.send(&id(&b), vec![f], None).unwrap();
    let have = |d: &Devices| d.parcels()[0].have.load(std::sync::atomic::Ordering::Relaxed);
    until("a beginning", || !b.d.parcels().is_empty() && have(&b.d) > 40_000_000);
    let had = have(&b.d);
    let home = b.home.clone();
    drop(b.d);
    a.d.pause(&p);
    std::thread::sleep(Duration::from_millis(400));
    let d = Devices::open(&home, "x", set(&home), |_| {}).unwrap();
    let kept = have(&d);
    println!("{} of {} MB are still there", kept / 1_000_000, had / 1_000_000);
    assert!(kept > had / 3, "{kept} of {had}");
    drop(d);
    let _ = std::fs::remove_dir_all(&home);
    clean([a]);
}

#[test]
fn it_goes_on_where_it_stopped() {
    let (a, b) = (one("Left"), one("Right"));
    link(&a, &b, true);
    let f = a.home.join("film.bin");
    let big: Vec<u8> = (0..700_000_000u32).map(|i| (i.wrapping_mul(2_246_822_519) >> 23) as u8).collect();
    std::fs::write(&f, &big).unwrap();
    let p = a.d.send(&id(&b), vec![f.clone()], None).unwrap();
    until("a beginning", || p.at() > 0.15);
    a.d.pause(&p);
    assert_eq!(p.is(), Is::Paused);
    until("the other side notices", || b.d.parcels()[0].is() == Is::Waits);
    let half = b.d.parcels()[0].have.load(std::sync::atomic::Ordering::Relaxed);
    assert!(half > 0 && half < big.len() as u64, "{half} of {}, here {:?}", big.len(), p.at());
    // the receiver restarts in the meantime
    let home = b.home.clone();
    drop(b.d);
    a.d.again(&p);
    std::thread::sleep(Duration::from_millis(400));
    let d = Devices::open(&home, "x", set(&home), |_| {}).unwrap();
    assert_eq!((d.me().name.as_str(), d.parcels()[0].is()), ("Right", Is::Waits));
    let had = d.parcels()[0].have.load(std::sync::atomic::Ordering::Relaxed);
    assert!(had > 0, "what arrived is still there");
    until("the rest", || p.is().over());
    assert_eq!((p.is(), p.why()), (Is::Done, String::new()));
    assert!(std::fs::read(home.join("in/film.bin")).unwrap() == big);
    println!("went on after {} of {} MB, {} had come", had / 1_000_000, big.len() / 1_000_000, half / 1_000_000);
    drop(d);
    let _ = std::fs::remove_dir_all(&home);
    clean([a]);
}

#[test]
fn friends_are_asked_and_strangers_are_not_heard() {
    let (a, b, c) = (one("Me"), one("Friend"), one("Other"));
    link(&a, &b, false);
    link(&a, &c, true);
    // a friend does not learn what else is mine
    let f = b.home.join("a.txt");
    std::fs::write(&f, "hello").unwrap();
    let p = b.d.send(&id(&a), vec![f.clone()], None).unwrap();
    until("the question", || a.d.parcels().first().is_some_and(|p| p.is() == Is::Asks));
    assert_eq!(names(&b), ["Me"]);
    a.d.answer(&a.d.parcels()[0], false);
    until("the no", || p.is().over());
    assert_eq!(p.is(), Is::Refused);
    let p = b.d.send(&id(&a), vec![f.clone()], None).unwrap();
    until("the question", || a.d.parcels().get(1).is_some_and(|p| p.is() == Is::Asks));
    a.d.answer(&a.d.parcels()[1], true);
    until("the yes", || p.is().over());
    assert_eq!((p.is(), std::fs::read_to_string(a.home.join("in/a.txt")).unwrap()), (Is::Done, "hello".to_string()));
    // the sender changes its mind
    let p = b.d.send(&id(&a), vec![f], None).unwrap();
    until("the question", || a.d.parcels().get(2).is_some_and(|p| p.is() == Is::Asks));
    b.d.stop(&p);
    until("called off", || a.d.parcels()[2].is() == Is::Stopped);
    // one that was taken out is not heard any more, on none of its connections
    let (ia, ib) = (id(&a), id(&b));
    a.d.inner.rt.block_on(async { let (_, k) = a.d.inner.circle.lock().knows(&ib).unwrap(); assert!(!k); let c = a.d.inner.dial(&ib, &b.d.me()).await.unwrap(); a.d.inner.keep_line(&ib, &c, true); });
    b.d.inner.rt.block_on(async { let c = b.d.inner.dial(&ia, &a.d.me()).await.unwrap(); b.d.inner.keep_line(&ia, &c, true); });
    a.d.drop_device(&id(&b));
    std::thread::sleep(Duration::from_millis(2500));
    let p = b.d.send_text(&id(&a), "still there?").unwrap();
    let t = Instant::now();
    until("the end", || { assert!(t.elapsed().as_secs() < 25, "{:?} {:?} {:?}", p.is(), p.why(), b.d.list()); p.is().over() });
    assert_eq!(p.is(), Is::Failed);
    assert!(p.why().contains("does not know this device"), "{}", p.why());
    // the one that shows the code can say no as well, and then nothing is linked
    let i = b.d.invite(true).unwrap();
    let f = loop { if let Ok(f) = c.d.find(&i.code) { break f; } };
    let said = std::thread::scope(|s| {
        s.spawn(|| { until("asked", || i.asks().is_some()); i.answer(false); });
        c.d.yes(f).unwrap_err().to_string()
    });
    assert!(said.contains("said no"), "{said}");
    assert!(!c.d.list().iter().any(|d| d.id == b.d.me().id) && !b.d.list().iter().any(|d| d.id == c.d.me().id));
    b.d.uninvite();
    // a wrong code finds nobody
    let e = b.d.find("0000-0000-0000").err().unwrap().to_string();
    assert!(e.starts_with("No device shows this code"), "{e}");
    a.d.drop_device(&id(&c));
    until("out", || c.d.alone());
    assert!(c.news.try_iter().any(|n| n == "out"));
    // one that was away hears of it when it calls
    link(&a, &c, true);
    let (home, list) = (c.home.clone(), names(&c));
    drop(c.d);
    a.d.drop_device(&a.d.list()[0].id);
    let d = Devices::open(&home, "x", set(&home), |_| {}).unwrap();
    assert_eq!((list, d.alone()), (vec!["Me".to_string()], false));
    until("hearing it later", || { d.look(); d.alone() });
    drop(d);
    let _ = std::fs::remove_dir_all(&home);
    clean([a, b]);
}

fn clean<const N: usize>(all: [One; N]) {
    for o in all {
        let h = o.home.clone();
        drop(o.d);
        let _ = std::fs::remove_dir_all(h);
    }
}

/// Bytes from memory to memory, to see what the way itself can do. `GYRE_LANES=4 cargo test -p gyre-devices speed -- --ignored --nocapture`
#[test]
#[ignore]
fn speed() {
    let n = |k: &str, d: usize| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (lanes, lines) = (n("GYRE_LANES", 1), n("GYRE_LINES", 1));
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let s = Set { reach: Reach::Near, ..Default::default() };
        let (a, b) = (endpoint(SecretKey::generate(), &[POST], &s).await.unwrap(), endpoint(SecretKey::generate(), &[POST], &s).await.unwrap());
        let (to, b2) = (b.id(), b.clone());
        tokio::spawn(async move {
            while let Some(i) = b2.accept().await {
                tokio::spawn(async move {
                    let c = i.accept().unwrap().await.unwrap();
                    while let Ok(mut r) = c.accept_uni().await {
                        tokio::spawn(async move { let mut b = vec![0u8; 1 << 20]; while let Ok(Some(_)) = r.read(&mut b).await {} });
                    }
                });
            }
        });
        let mut all = vec![];
        for _ in 0..lines { all.push(a.connect(to, POST).await.unwrap()); }
        tokio::time::sleep(Duration::from_millis(500)).await;
        let block = bytes::Bytes::from(vec![7u8; 1 << 20]);
        let t = Instant::now();
        let mut set = tokio::task::JoinSet::new();
        for c in &all {
            for _ in 0..lanes {
                let (c, block) = (c.clone(), block.clone());
                set.spawn(async move { let mut s = c.open_uni().await.unwrap(); for _ in 0..(1500 / lanes / lines) { s.write_chunk(block.clone()).await.unwrap(); } s.finish().unwrap(); s.stopped().await.unwrap(); });
            }
        }
        while set.join_next().await.is_some() {}
        let st = all[0].stats();
        println!("{lines} lines, {lanes} lanes: {:.0} MB/s", 1500.0 / t.elapsed().as_secs_f64() * 1.048);
        println!("{:?}", all[0].paths().iter().map(|p| (p.remote_addr().clone(), p.is_selected(), p.stats())).collect::<Vec<_>>());
        println!("{:?} {:?}", st.udp_tx, st.udp_rx);
    });
}

/// One file of `GYRE_MB` megabytes. With `GYRE_FAR=1` the devices may find each other over the internet,
/// with `GYRE_RELAY=1` as well they have nothing but the relay.
#[test]
#[ignore]
fn one_big_file() {
    let mb: usize = std::env::var("GYRE_MB").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
    let (a, b) = (one("Big1"), one("Big2"));
    link(&a, &b, true);
    let f = a.home.join("big.bin");
    let mut x = 1u64;
    let block: Vec<u8> = (0..1 << 20).map(|_| { x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1); (x >> 33) as u8 }).collect();
    let mut w = std::fs::File::create(&f).unwrap();
    for _ in 0..mb { std::io::Write::write_all(&mut w, &block).unwrap(); }
    drop(w);
    let t = Instant::now();
    let p = a.d.send(&id(&b), vec![f], None).unwrap();
    until("the file", || { if t.elapsed().as_millis() % 1000 < 16 { println!("  {:.0}% at {:.1} MB/s {:?} {}", p.at() * 100.0, p.speed() / 1e6, p.is(), p.why()); } else { p.speed(); } p.is().over() });
    println!("{:?}", a.d.inner.open_line(&id(&b)).map(|c| { let s = c.stats(); (s.lost_packets, s.udp_tx.datagrams, s.udp_tx.bytes, c.paths().iter().map(|p| (p.rtt(), p.stats().cwnd)).collect::<Vec<_>>()) }));
    println!("{mb} MB in {:.2?}: {:.1} MB/s, {:?}, {:?}", t.elapsed(), mb as f64 * 1.048576 / t.elapsed().as_secs_f64(), p.is(), a.d.list()[0].way);
    assert_eq!(b.home.join("in/big.bin").metadata().unwrap().len(), (mb << 20) as u64);
    clean([a, b]);
}

/// `GYRE_HOME=folder cargo test -p gyre-devices sample -- --ignored`: a few made up devices, to take pictures of the page.
#[test]
#[ignore = "writes into a folder for pictures"]
fn sample() {
    use crate::circle::{Card, Circle};
    let home = PathBuf::from(std::env::var("GYRE_HOME").expect("GYRE_HOME"));
    for f in ["devices.json", "parcels.json"] { let _ = std::fs::remove_file(home.join(f)); }
    let mut c = Circle::open(&home.join("devices.json"), "Desk", "pc").unwrap();
    let card = |name: &str, kind: &str| Card::new(&SecretKey::generate(), name, kind, 1_800_000_000);
    let (laptop, tv, studio, mila) = (card("Travel laptop", "laptop"), card("Living room", "server"), card("Studio PC", "pc"), card("Mila", "laptop"));
    for d in [&laptop, &tv, &studio] { c.take(d); }
    c.friends.push(mila.clone());
    // GYRE_SAMPLE is "in", "waits" or nothing
    let mail = |waits: bool, on: Vec<Card>| Some(crate::circle::Mail { address: "yume@example.org".into(), waits, on });
    match std::env::var("GYRE_SAMPLE").as_deref() { Ok("in") => c.mail = mail(false, vec![]), Ok("waits") => (c.mail, c.mine) = (mail(true, vec![studio.clone(), laptop.clone()]), vec![]), Ok("new") => (c.mine, c.friends) = (vec![], vec![]), _ => {} }
    c.save().unwrap();
    let small = std::env::var("GYRE_SMALL").ok().and_then(|p| std::fs::read(p).ok()).map(|b| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b)).unwrap_or_default();
    let here = home.join("notes");
    let row = |n: u32, d: &Card, out: bool, is: &str, list: serde_json::Value, text: &str, small: &str| serde_json::json!({"id": format!("{n:032x}"), "peer": d.id, "name": d.name, "out": out, "mine": d.name != "Mila", "from": [], "to": home, "text": text, "small": small, "born": 1_800_000_000 + n, "list": list, "is": is, "why": "", "files": if is == "Done" && text.is_empty() { vec![here.clone()] } else { vec![] }});
    let it = |p: &str, s: u64| serde_json::json!({"path": p, "size": s});
    let rows = vec![
        row(1, &laptop, true, "Done", serde_json::json!([it("Holiday/IMG_2041.jpg", 4_200_000), it("Holiday/IMG_2042.jpg", 5_100_000), it("Holiday/IMG_2043.jpg", 3_900_000)]), "", &small),
        row(2, &studio, false, "Done", serde_json::json!([]), "https://github.com/1nf3rn0TV/gyre", ""),
        row(3, &tv, true, "Refused", serde_json::json!([it("Notes.pdf", 820_000)]), "", ""),
        row(4, &mila, false, "Asks", serde_json::json!([it("Wedding film.mov", 18_400_000_000), it("Guests.xlsx", 48_000)]), "", &small),
        row(5, &studio, true, "Paused", serde_json::json!([it("Raw footage.mov", 74_800_000_000)]), "", ""),
        row(6, &tv, true, "Waits", serde_json::json!([it("Series", 0), it("Series/01.mkv", 2_400_000_000), it("Series/02.mkv", 2_300_000_000)]), "", &small),
    ];
    std::fs::write(home.join("parcels.json"), serde_json::to_vec_pretty(&rows).unwrap()).unwrap();
}
