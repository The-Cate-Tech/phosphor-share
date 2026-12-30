// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Whole devices talking to each other over this PC's own loopback, and one that lies.

use device_trust::{tls, Friend, Identity};
use share_engine::{Ask, Config, Device, Engine, Event, Item, Known, State, Transfer};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Pc {
    e: Engine,
    rx: Receiver<Event>,
    dir: PathBuf,
}
impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn pc(name: &str) -> Pc {
    let dir = std::env::temp_dir().join(format!("share-test-{name}-{:x}", u64::from_ne_bytes(device_trust::random())));
    let (tx, rx) = channel();
    let tx = std::sync::Mutex::new(tx);
    let c = Config {
        alias: name.into(),
        kind: "desktop",
        folder: dir.join("in"),
        data: dir.join("data"),
        port: 0,
        any_port: false,
        announce: false,
        only_this_pc: true,
    };
    let e = Engine::start(c, Arc::new(move |x| drop(tx.lock().unwrap().send(x)))).unwrap();
    Pc { e, rx, dir }
}

impl Pc {
    fn find(&self, o: &Pc) -> Device {
        self.e.reach(&format!("127.0.0.1:{}", o.e.port())).unwrap()
    }
    fn wait<T>(&self, f: impl Fn(Event) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let e = self.rx.recv_timeout(end.saturating_duration_since(Instant::now())).expect("nothing happened in time");
            if let Some(t) = f(e) {
                return t;
            }
        }
    }
    fn asked(&self) -> Ask {
        self.wait(|e| if let Event::Ask(a) = e { Some(a) } else { None })
    }
    fn ended(&self) -> Transfer {
        self.wait(|e| match e {
            Event::Transfer(t) if matches!(t.state, State::Done | State::Failed(_)) => Some(t),
            _ => None,
        })
    }
    fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let p = self.dir.join("out").join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, data).unwrap();
        p
    }
    fn trust(&self, o: &Pc, name: &str) {
        self.e.trust(Friend { key: o.e.key(), name: name.into(), since: 0, without_asking: true }).unwrap();
    }
}
fn all(d: &Path) -> Vec<String> {
    fn go(d: &Path, base: &Path, v: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                go(&e.path(), base, v)
            } else {
                v.push(e.path().strip_prefix(base).unwrap().display().to_string())
            }
        }
    }
    let mut v = vec![];
    go(d, d, &mut v);
    v.sort();
    v
}

#[test]
fn a_stranger_needs_a_yes_and_nothing_is_overwritten() {
    let (a, b) = (pc("Quiet Lantern"), pc("Blue Kettle"));
    let big: Vec<u8> = (0..5_000_000u32).map(|i| (i * 7) as u8).collect();
    let (f, _, _) = (a.file("big.bin", &big), a.file("trip/day 1/a.jpg", b"one"), a.file("trip/empty", b""));
    let to = a.find(&b);
    assert_eq!((to.name.as_str(), to.is_share, to.key), ("Blue Kettle", true, b.e.key()));

    for round in 1..=2 {
        a.e.send(&to, Item::Files(vec![f.clone(), a.dir.join("out/trip")]), None, false);
        let q = b.asked();
        assert_eq!((q.name.as_str(), q.known, q.files.len()), ("Quiet Lantern", Known::Stranger, 3));
        assert_eq!(all(&b.dir.join("in")).len(), (round - 1) * 3, "nothing is written before a yes");
        b.e.answer(q.id, true);
        let t = b.ended();
        assert_eq!((t.state, t.done), (State::Done, 5_000_003));
        assert_eq!(a.ended().state, State::Done);
    }
    assert_eq!(all(&b.dir.join("in")), ["big (2).bin", "big.bin", "trip (2)/day 1/a.jpg", "trip (2)/empty", "trip/day 1/a.jpg", "trip/empty"]);
    assert!(std::fs::read(b.dir.join("in/big (2).bin")).unwrap() == big);
    let h = share_engine::journal::read(&b.dir.join("data/history.jsonl"));
    assert_eq!((h.len(), h[0].count, h[0].sent), (2, 3, false));
}

#[test]
fn no_means_no_and_three_times_is_enough() {
    let (a, b) = (pc("A"), pc("B"));
    let (f, to) = (a.file("x", b"x"), a.find(&b));
    for _ in 0..3 {
        a.e.send(&to, Item::Files(vec![f.clone()]), None, false);
        b.e.answer(b.asked().id, false);
        assert_eq!(a.ended().state, State::Failed("The other device said no.".into()));
    }
    a.e.send(&to, Item::Files(vec![f]), None, false);
    assert!(matches!(a.ended().state, State::Failed(w) if w.contains("too often")));
    assert!(all(&b.dir.join("in")).is_empty());
}

#[test]
fn a_trusted_device_needs_no_yes_and_its_name_is_protected() {
    let (a, b, x) = (pc("Fold"), pc("B"), pc("fold"));
    b.trust(&a, "Fold");
    let f = a.file("x.txt", b"hello");
    a.e.send(&a.find(&b), Item::Files(vec![f]), None, false);
    assert_eq!(b.ended().state, State::Done);
    // The same name with another key: asked, and warned about.
    x.e.send(&x.find(&b), Item::Text("give me your password".into()), None, false);
    let q = b.asked();
    assert_eq!((q.known, q.message), (Known::Pretender, true));
    b.e.answer(q.id, false);
}

#[test]
fn messages() {
    let (a, b) = (pc("A"), pc("B"));
    a.e.send(&a.find(&b), Item::Text("one\ntwo \u{202e}x".into()), None, false);
    b.e.answer(b.asked().id, true);
    let (from, text) = b.wait(|e| if let Event::Message { from, text, .. } = e { Some((from, text)) } else { None });
    assert_eq!((from.as_str(), text.as_str()), ("A", "one\ntwo \u{fffd}x"));
    assert_eq!(a.ended().state, State::Done);
    let h = std::fs::read_to_string(b.dir.join("data/history.jsonl")).unwrap();
    assert!(!h.contains("one") && !b.dir.join("in/message.txt").exists(), "a message isn't kept");
}

#[test]
fn another_device_at_the_same_address_gets_nothing() {
    let (a, b, x) = (pc("A"), pc("B"), pc("B"));
    let mut to = a.find(&b);
    to.addr = a.find(&x).addr;
    a.e.send(&to, Item::Files(vec![a.file("secret", b"s")]), None, false);
    assert!(matches!(a.ended().state, State::Failed(w) if w.contains("Another device answered")));
    assert!(!x.rx.try_iter().any(|e| matches!(e, Event::Ask(_))));
}

#[test]
fn stopping_on_either_side_leaves_no_half_files() {
    for sender in [true, false] {
        let (a, b) = (pc("A"), pc("B"));
        // A file that never ends to read quickly: sparse and large.
        let p = a.file("huge", b"");
        std::fs::File::options().write(true).open(&p).unwrap().set_len(30_000_000_000).unwrap();
        let room = share_engine::names::free_space(&b.dir).unwrap();
        if room < 32_000_000_000 {
            eprintln!("skipped: not enough free space for this test");
            return;
        }
        let id = a.e.send(&a.find(&b), Item::Files(vec![p]), None, false);
        let q = b.asked();
        b.e.answer(q.id, true);
        b.wait(|e| if let Event::Transfer(t) = e { (t.done > 0).then_some(()) } else { None });
        if sender {
            a.e.stop(id)
        } else {
            b.e.stop(q.id)
        }
        assert!(matches!(a.ended().state, State::Failed(_)));
        assert!(matches!(b.ended().state, State::Failed(_)));
        assert!(all(&b.dir.join("in")).is_empty());
        // And the next one works.
        a.e.send(&a.find(&b), Item::Files(vec![a.file("ok", b"ok")]), None, false);
        b.e.answer(b.asked().id, true);
        assert_eq!(b.ended().state, State::Done);
    }
}

#[test]
fn taking_it_back_before_the_answer() {
    let (a, b) = (pc("A"), pc("B"));
    let id = a.e.send(&a.find(&b), Item::Files(vec![a.file("x", b"x")]), None, false);
    let q = b.asked();
    a.e.stop(id);
    let gone = b.wait(|e| if let Event::Gone(i) = e { Some(i) } else { None });
    assert_eq!(gone, q.id);
}

#[test]
fn one_at_a_time() {
    let (a, b, c) = (pc("A"), pc("B"), pc("C"));
    a.e.send(&a.find(&b), Item::Files(vec![a.file("x", b"x")]), None, false);
    let q = b.asked();
    c.e.send(&c.find(&b), Item::Files(vec![c.file("x", b"x")]), None, false);
    assert!(matches!(c.ended().state, State::Failed(w) if w.contains("busy")));
    b.e.answer(q.id, true);
    assert_eq!(b.ended().state, State::Done);
}

// ---------------------------------------------------------------- the one that lies

/// Sends anything at all. With `me`, shows that certificate; without, none.
fn raw(port: u16, me: Option<&Identity>, path: &str, claim: usize, body: &[u8]) -> (u16, String) {
    let none = Identity::new("x").unwrap();
    let mut c = tls::client(me.unwrap_or(&none), None).unwrap();
    if me.is_none() {
        #[derive(Debug)]
        struct Nothing;
        impl rustls::client::ResolvesClientCert for Nothing {
            fn resolve(&self, _: &[&[u8]], _: &[rustls::SignatureScheme]) -> Option<Arc<rustls::sign::CertifiedKey>> {
                None
            }
            fn has_certs(&self) -> bool {
                false
            }
        }
        c.client_auth_cert_resolver = Arc::new(Nothing);
    }
    let mut t = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    t.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut c = rustls::ClientConnection::new(Arc::new(c), "x".try_into().unwrap()).unwrap();
    let mut s = rustls::Stream::new(&mut c, &mut t);
    let _ = write!(s, "POST {path} HTTP/1.1\r\nhost: x\r\nconnection: close\r\ncontent-length: {claim}\r\n\r\n");
    let _ = s.write_all(body);
    let _ = s.flush();
    if claim > body.len() {
        // Hang up in the middle, once it's being read. (Before that, the session just waits
        // for the sender to come back, and ends after 45 seconds.)
        std::thread::sleep(Duration::from_millis(400));
        return (0, String::new());
    }
    let mut o = Vec::new();
    let _ = s.read_to_end(&mut o);
    let o = String::from_utf8_lossy(&o).into_owned();
    (o.get(9..12).and_then(|c| c.parse().ok()).unwrap_or(0), o.split_once("\r\n\r\n").map(|x| x.1.into()).unwrap_or_default())
}
const API: &str = "/api/localsend/v2/";
fn note(alias: &str, fp: &str, files: serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(
        &serde_json::json!({ "info": { "alias": alias, "version": "2.1", "fingerprint": fp, "port": 1, "protocol": "https" }, "files": files }),
    )
    .unwrap()
}
fn offer(b: &Pc, me: Option<&Identity>, alias: &str, fp: &str, name: &str, size: u64, answer: bool) -> (Ask, u16, serde_json::Value) {
    let n = note(alias, fp, serde_json::json!({ "f": { "id": "f", "fileName": name, "size": size, "fileType": "x" } }));
    let port = b.e.port();
    std::thread::scope(|s| {
        let h = s.spawn(|| raw(port, me, &format!("{API}prepare-upload"), n.len(), &n));
        let q = b.asked();
        b.e.answer(q.id, answer);
        let (c, t) = h.join().unwrap();
        (q, c, serde_json::from_str(&t).unwrap_or_default())
    })
}
fn path(v: &serde_json::Value) -> String {
    format!("{API}upload?sessionId={}&fileId=f&token={}", v["sessionId"].as_str().unwrap(), v["files"]["f"].as_str().unwrap())
}

#[test]
fn a_stolen_name_or_fingerprint_is_not_trusted() {
    let (a, b) = (pc("Fold"), pc("B"));
    b.trust(&a, "Fold");
    let x = Identity::new("x").unwrap();
    // Claims the trusted key's fingerprint, which everyone on the network can hear.
    for me in [None, Some(&x)] {
        let (q, code, _) = offer(&b, me, "Phone", &a.e.key().to_string(), "x", 1, false);
        assert_eq!((q.known, code), (Known::Pretender, 403));
    }
}

#[test]
fn names_that_try_to_get_out() {
    let b = pc("B");
    let x = Identity::new("x").unwrap();
    let (q, code, v) = offer(&b, Some(&x), "X", "", "../../../.bashrc", 2, true);
    assert_eq!((q.files[0].0.as_str(), code), ("_/_/_/.bashrc", 200));
    assert_eq!(raw(b.e.port(), Some(&x), &path(&v), 2, b"hi").0, 200);
    assert_eq!(b.ended().state, State::Done);
    assert_eq!(all(&b.dir.join("in")), ["_/_/_/.bashrc"]);
}

#[test]
fn only_what_was_agreed_to_from_who_was_agreed_to() {
    let b = pc("B");
    let (x, y) = (Identity::new("x").unwrap(), Identity::new("y").unwrap());
    let (_, _, v) = offer(&b, Some(&x), "X", "", "a", 2, true);
    let p = path(&v);
    let port = b.e.port();
    assert_eq!(raw(port, Some(&y), &p, 2, b"hi").0, 403, "another device with the right token");
    assert_eq!(raw(port, None, &p, 2, b"hi").0, 403, "nobody with the right token");
    assert_eq!(raw(port, Some(&x), &p[..p.len() - 1], 2, b"hi").0, 403, "a wrong token");
    assert_eq!(raw(port, Some(&x), &format!("{API}upload"), 2, b"hi").0, 400);
    assert_eq!(raw(port, Some(&y), &format!("{API}cancel"), 0, b"").0, 403, "someone else can't stop it");
    assert_eq!(raw(port, Some(&x), &p, 5000, &[0; 5000]).0, 400, "more than it said");
    assert!(matches!(b.ended().state, State::Failed(_)));
    assert!(all(&b.dir.join("in")).is_empty());
    assert_eq!(raw(port, Some(&x), &p, 2, b"hi").0, 403, "after it's over");
}

#[test]
fn hanging_up_in_the_middle() {
    let b = pc("B");
    let x = Identity::new("x").unwrap();
    let (_, _, v) = offer(&b, Some(&x), "X", "", "a", 100, true);
    raw(b.e.port(), Some(&x), &path(&v), 100, b"half");
    assert!(matches!(b.ended().state, State::Failed(_)));
    assert!(all(&b.dir.join("in")).is_empty());
}

#[test]
fn damaged_on_the_way() {
    let b = pc("B");
    let x = Identity::new("x").unwrap();
    let n = note("X", "", serde_json::json!({ "f": { "id": "f", "fileName": "a", "size": 2, "fileType": "", "sha256": "00".repeat(32) } }));
    let port = b.e.port();
    let v: serde_json::Value = std::thread::scope(|s| {
        let h = s.spawn(|| raw(port, Some(&x), &format!("{API}prepare-upload"), n.len(), &n));
        b.e.answer(b.asked().id, true);
        serde_json::from_str(&h.join().unwrap().1).unwrap()
    });
    assert_eq!(raw(b.e.port(), Some(&x), &path(&v), 2, b"hi").0, 422);
    assert!(all(&b.dir.join("in")).is_empty());
}

#[test]
fn nonsense_is_refused_and_a_full_drive_isnt_filled() {
    let b = pc("B");
    let port = b.e.port();
    assert_eq!(raw(port, None, &format!("{API}prepare-upload"), 3, b"{\"x").0, 400);
    assert_eq!(raw(port, None, "/etc/passwd", 0, b"").0, 404);
    let e = note("X", "", serde_json::json!({}));
    assert_eq!(raw(port, None, &format!("{API}prepare-upload"), e.len(), &e).0, 400);
    let big = note("X", "", serde_json::json!({ "f": { "id": "f", "fileName": "a", "size": u64::MAX - 1, "fileType": "" } }));
    assert_eq!(raw(port, None, &format!("{API}prepare-upload"), big.len(), &big).0, 500);
    let two = note(
        "X",
        "",
        serde_json::json!({ "f": { "id": "f", "fileName": "a", "size": u64::MAX, "fileType": "" }, "g": { "id": "g", "fileName": "a", "size": 9, "fileType": "" } }),
    );
    assert_eq!(raw(port, None, &format!("{API}prepare-upload"), two.len(), &two).0, 400);
    assert!(b.rx.try_iter().all(|e| matches!(e, Event::Trouble(_))));
}
