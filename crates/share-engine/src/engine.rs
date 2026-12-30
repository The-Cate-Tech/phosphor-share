// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Everything together. While an `Engine` exists, this PC can be seen and reached; drop it
//! and both end.

use crate::journal::{self, Entry};
use crate::net;
use crate::proto::{Info, MODEL, VERSION};
use crate::receive::Slot;
use crate::send::{self, Item};
use crate::text::{device_name, now};
use device_trust::{tls, Book, Fp, Friend, Identity};
use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio::sync::{oneshot, watch};

#[derive(Clone, Debug)]
pub struct Config {
    /// What other devices see.
    pub alias: String,
    /// "desktop" or "headless"
    pub kind: &'static str,
    /// Where received files go.
    pub folder: PathBuf,
    /// This PC's key, the trusted devices and the history.
    pub data: PathBuf,
    pub port: u16,
    /// Another free port will do if that one is taken. Fine for sending.
    pub any_port: bool,
    /// Announce this PC and look for others. Off in tests.
    pub announce: bool,
    pub only_this_pc: bool,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub key: Fp,
    /// What it calls itself now.
    pub name: String,
    pub is_share: bool,
    pub kind: String,
    pub addr: SocketAddr,
    pub seen: Instant,
}

/// How sure Share is about who's asking.
#[derive(Clone, Debug, PartialEq)]
pub enum Known {
    /// Proved with its key that it's a device you trust.
    Trusted,
    Stranger,
    /// Uses the name of a device you trust, but isn't it, or can't prove it.
    Pretender,
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub id: u64,
    pub name: String,
    pub known: Known,
    pub from: IpAddr,
    /// Names as they'd be saved, and sizes. Empty for a message.
    pub files: Vec<(String, u64)>,
    pub bytes: u64,
    pub message: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Waiting for a yes on the other device (or, receiving, here).
    Waiting,
    Running,
    Done,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Transfer {
    pub id: u64,
    pub sent: bool,
    pub device: String,
    pub what: What,
    pub done: u64,
    pub state: State,
    pub place: Option<PathBuf>,
    pub ai: bool,
}

#[derive(Clone, Debug, Default)]
pub struct What {
    pub names: Vec<String>,
    pub count: usize,
    pub bytes: u64,
    pub message: bool,
}

impl What {
    pub fn title(&self) -> String {
        match (self.message, self.count, self.names.first()) {
            (true, ..) => "A message".into(),
            (_, 1, Some(n)) => n.clone(),
            (_, n, Some(f)) => format!("{f} and {} more", n - 1),
            _ => crate::text::files(self.count),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    /// The list of devices changed.
    Devices,
    /// Someone wants to send something. Answer with `Engine::answer`.
    Ask(Ask),
    /// That question no longer needs an answer.
    Gone(u64),
    Transfer(Transfer),
    Message {
        from: String,
        trusted: bool,
        text: String,
    },
    Trouble(String),
}

pub type Hear = Arc<dyn Fn(Event) + Send + Sync>;

pub struct Inner {
    pub me: Identity,
    alias: RwLock<String>,
    kind: &'static str,
    pub folder: RwLock<PathBuf>,
    history: PathBuf,
    port: u16,
    hear: Hear,
    pub book: Mutex<Book>,
    pub devices: Mutex<BTreeMap<Fp, Device>>,
    pub asks: Mutex<HashMap<u64, oneshot::Sender<bool>>>,
    /// Transfers that can still be stopped.
    pub stops: Mutex<HashMap<u64, watch::Sender<bool>>>,
    pub slot: Mutex<Slot>,
    /// Addresses you said no to: how often, and when last.
    pub refused: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    pub udp: Option<Arc<UdpSocket>>,
    next: AtomicU64,
}

impl Inner {
    pub fn tell(&self, e: Event) {
        (self.hear)(e)
    }
    pub fn id(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }
    pub fn info(&self, announce: Option<bool>) -> Info {
        Info {
            alias: self.alias.read().unwrap().clone(),
            version: VERSION.into(),
            device_model: Some(MODEL.into()),
            device_type: Some(self.kind.into()),
            fingerprint: self.me.fp.to_string(),
            port: self.port,
            protocol: "https".into(),
            download: false,
            announce,
        }
    }
    /// The transfer is over: tell, and write it down.
    pub fn over(&self, t: &Transfer) {
        self.stops.lock().unwrap().remove(&t.id);
        journal::add(
            &self.history,
            &Entry {
                time: now(),
                sent: t.sent,
                device: t.device.clone(),
                names: t.what.names.iter().take(5).cloned().collect(),
                count: t.what.count,
                bytes: t.what.bytes,
                trouble: if let State::Failed(w) = &t.state { w.clone() } else { String::new() },
                place: t.place.clone(),
                ai: t.ai,
            },
        );
        self.tell(Event::Transfer(t.clone()));
    }
    /// The name to show: for a trusted device the one you know it by.
    pub fn name_of(&self, fp: &Fp, says: &str) -> String {
        self.book.lock().unwrap().get(fp).map_or_else(|| device_name(says), |f| f.name.clone())
    }
}

/// `Engine::reach` for another thread, which may outlive the engine.
pub struct Reacher {
    inner: Arc<Inner>,
    rt: tokio::runtime::Handle,
}
impl Reacher {
    pub fn reach(&self, address: &str) -> Result<Device, String> {
        let a = address.trim();
        let to = a
            .parse::<SocketAddr>()
            .ok()
            .or_else(|| a.parse::<IpAddr>().ok().map(|i| SocketAddr::new(i, crate::PORT)))
            .ok_or("That's not an address. It looks like 192.168.1.20")?;
        let (tx, rx) = std::sync::mpsc::channel();
        let i = self.inner.clone();
        // Not block_on: if Share is switched off meanwhile, this ends instead of hanging.
        self.rt.spawn(async move { drop(tx.send(net::greet(&i, to, None).await)) });
        rx.recv().unwrap_or(Err("Share was switched off.".into()))
    }
}

pub struct Engine {
    inner: Arc<Inner>,
    rt: Option<tokio::runtime::Runtime>,
}

impl Engine {
    pub fn start(c: Config, hear: Hear) -> Result<Engine, String> {
        let me = Identity::load_or_new(&c.data.join("identity"), "Phosphor Share")?;
        let book = Book::open(&c.data.join("trusted.json"))?;
        let tls = tls::server(&me)?;
        let rt =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("share").enable_all().build().map_err(|e| e.to_string())?;
        let ip = if c.only_this_pc { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let (listener, udp) = rt.block_on(async {
            let mut l = tokio::net::TcpListener::bind((ip, c.port)).await;
            if c.any_port && l.is_err() {
                l = tokio::net::TcpListener::bind((ip, 0)).await;
            }
            let l = l.map_err(|e| match e.kind() {
                std::io::ErrorKind::AddrInUse => {
                    "Another program already uses this PC's sharing port. That's usually LocalSend, or Share in another account. Close it there, then try again.".to_string()
                }
                _ => format!("This PC can't be made reachable: {e}"),
            })?;
            let u = if c.announce { Some(Arc::new(net::multicast_socket().map_err(|e| format!("This PC can't look for other devices: {e}"))?)) } else { None };
            Ok::<_, String>((l, u))
        })?;
        let inner = Arc::new(Inner {
            me,
            alias: RwLock::new(device_name(&c.alias)),
            kind: c.kind,
            folder: RwLock::new(c.folder),
            history: c.data.join("history.jsonl"),
            port: listener.local_addr().map_err(|e| e.to_string())?.port(),
            hear,
            book: Mutex::new(book),
            devices: Mutex::default(),
            asks: Mutex::default(),
            stops: Mutex::default(),
            slot: Mutex::new(Slot::Free),
            refused: Mutex::default(),
            udp: udp.clone(),
            next: AtomicU64::new(1),
        });
        rt.spawn(net::serve(inner.clone(), listener, tls));
        rt.spawn(crate::receive::watch_over(inner.clone()));
        if let Some(u) = udp {
            rt.spawn(net::listen_for_others(inner.clone(), u));
            let i = inner.clone();
            rt.spawn(async move {
                for wait in [0u64, 400, 1600] {
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    net::announce(&i, true).await;
                }
                loop {
                    tokio::time::sleep(Duration::from_secs(45)).await;
                    net::announce(&i, true).await;
                    let n = i.devices.lock().unwrap().len();
                    i.devices.lock().unwrap().retain(|_, d| d.seen.elapsed() < Duration::from_secs(150));
                    if i.devices.lock().unwrap().len() != n {
                        i.tell(Event::Devices);
                    }
                }
            });
        }
        Ok(Engine { inner, rt: Some(rt) })
    }

    fn rt(&self) -> &tokio::runtime::Runtime {
        self.rt.as_ref().expect("only gone while being dropped")
    }

    pub fn key(&self) -> Fp {
        self.inner.me.fp
    }
    pub fn port(&self) -> u16 {
        self.inner.port
    }
    pub fn alias(&self) -> String {
        self.inner.alias.read().unwrap().clone()
    }

    pub fn rename(&self, alias: &str) {
        *self.inner.alias.write().unwrap() = device_name(alias);
        self.look();
    }

    pub fn set_folder(&self, p: PathBuf) {
        *self.inner.folder.write().unwrap() = p;
    }

    /// Announce again, so that everyone answers.
    pub fn look(&self) {
        let i = self.inner.clone();
        self.rt().spawn(async move { net::announce(&i, true).await });
    }

    pub fn devices(&self) -> Vec<Device> {
        self.inner.devices.lock().unwrap().values().cloned().collect()
    }

    /// Ask one address who's there. Takes up to 16 seconds, so not from a window's thread.
    pub fn reach(&self, address: &str) -> Result<Device, String> {
        self.reacher().reach(address)
    }
    pub fn reacher(&self) -> Reacher {
        Reacher { inner: self.inner.clone(), rt: self.rt().handle().clone() }
    }

    /// Returns at once; the rest is told through events.
    pub fn send(&self, to: &Device, what: Item, pin: Option<String>, ai: bool) -> u64 {
        let id = self.inner.id();
        let (tx, rx) = watch::channel(false);
        self.inner.stops.lock().unwrap().insert(id, tx);
        self.rt().spawn(send::send(self.inner.clone(), id, to.clone(), what, pin, ai, rx));
        id
    }

    pub fn stop(&self, transfer: u64) {
        if let Some(s) = self.inner.stops.lock().unwrap().get(&transfer) {
            let _ = s.send(true);
        }
    }

    pub fn answer(&self, ask: u64, yes: bool) {
        if let Some(a) = self.inner.asks.lock().unwrap().remove(&ask) {
            let _ = a.send(yes);
        }
    }

    pub fn trusted(&self) -> Vec<Friend> {
        self.inner.book.lock().unwrap().friends.clone()
    }
    pub fn trust(&self, f: Friend) -> Result<(), String> {
        self.inner.book.lock().unwrap().put(f)
    }
    pub fn forget(&self, key: &Fp) -> Result<(), String> {
        self.inner.book.lock().unwrap().remove(key)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Waits for nobody: open connections end here.
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
        self.inner.slot.lock().unwrap().clean_up();
    }
}
