// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The receiving side. One sender at a time. Nothing is written before a yes, or before a
//! device you trust has proved with its key that it's the one.

use crate::engine::{Ask, Event, Inner, Known, State, Transfer, What};
use crate::names;
use crate::net::{json, read_note, say, Answer};
use crate::proto::{FileInfo, Prepare, Prepared};
use crate::text::{device_name, size, tame_lines};
use device_trust::{private_dir, random, Fp};
use http_body_util::BodyExt;
use hyper::body::Incoming;
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::{oneshot, watch};
use tokio::time::timeout;

const MOST_FILES: usize = 5000;
const LONGEST_MESSAGE: usize = 64 << 10;
/// Never fill the drive to the last byte.
const KEEP_FREE: u64 = 1 << 30;
const PATIENCE: Duration = Duration::from_secs(120);

pub enum Slot {
    Free,
    Asking { ip: IpAddr, who: Option<Fp>, ask: u64 },
    Busy(Box<Session>),
}

pub struct Session {
    id: String,
    ip: IpAddr,
    who: Option<Fp>,
    root: PathBuf,
    files: BTreeMap<String, Want>,
    /// "Holiday" as sent, and the new folder it became.
    folders: HashMap<String, PathBuf>,
    t: Transfer,
    stop: watch::Receiver<bool>,
    active: usize,
    last: Instant,
    told: Instant,
}

struct Want {
    token: String,
    info: FileInfo,
    part: PathBuf,
    state: WantState,
}
#[derive(PartialEq, Clone, Copy)]
enum WantState {
    Waiting,
    Coming,
    Here,
    Failed,
}

impl Slot {
    /// Leave no half files behind.
    pub fn clean_up(&mut self) {
        if let Slot::Busy(s) = self {
            for w in s.files.values().filter(|w| w.state != WantState::Here) {
                let _ = std::fs::remove_file(&w.part);
            }
        }
        *self = Slot::Free;
    }
}

fn code() -> String {
    random::<16>().iter().map(|b| format!("{b:02x}")).collect()
}

/// Whatever ends the question (an answer, the sender giving up, time), the slot is freed.
struct Question {
    me: Arc<Inner>,
    ask: u64,
    keep: bool,
}
impl Drop for Question {
    fn drop(&mut self) {
        if self.me.asks.lock().unwrap().remove(&self.ask).is_some() {
            self.me.tell(Event::Gone(self.ask));
        }
        if !self.keep {
            let mut s = self.me.slot.lock().unwrap();
            if matches!(&*s, Slot::Asking { ask, .. } if *ask == self.ask) {
                *s = Slot::Free;
            }
        }
    }
}

fn tired_of(me: &Inner, ip: IpAddr) -> bool {
    let mut r = me.refused.lock().unwrap();
    r.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(600));
    r.get(&ip).is_some_and(|(n, _)| *n >= 3)
}
fn note_refusal(me: &Inner, ip: IpAddr) {
    let mut r = me.refused.lock().unwrap();
    let e = r.entry(ip).or_insert((0, Instant::now()));
    *e = (e.0 + 1, Instant::now());
}

pub async fn prepare(me: Arc<Inner>, ip: IpAddr, who: Option<Fp>, body: Incoming) -> Answer {
    let Some(p) = read_note(body).await.and_then(|b| serde_json::from_slice::<Prepare>(&b).ok()) else { return say(400, "Invalid body") };
    if p.files.is_empty() || p.files.len() > MOST_FILES {
        return say(400, "No files, or too many at once");
    }
    let Some(bytes) = p.files.values().try_fold(0u64, |a, f| a.checked_add(f.size)) else { return say(400, "Invalid sizes") };

    // Who is it? Only the key counts. A name, or a key that's only claimed, proves nothing.
    let (friend, pretends) = {
        let b = me.book.lock().unwrap();
        let friend = who.and_then(|f| b.get(&f).cloned());
        let says = device_name(&p.info.alias).to_lowercase();
        let claims = Fp::parse(&p.info.fingerprint).is_some_and(|f| b.get(&f).is_some());
        let pretends = friend.is_none() && (claims || b.friends.iter().any(|f| f.name.to_lowercase() == says));
        (friend, pretends)
    };
    if friend.is_none() && tired_of(&me, ip) {
        return say(429, "Too many requests");
    }
    let name = friend.as_ref().map_or_else(|| device_name(&p.info.alias), |f| f.name.clone());

    // A single text file that comes with its text is a message.
    let message = match p.files.values().next() {
        Some(FileInfo { preview: Some(t), file_type, .. }) if p.files.len() == 1 && file_type.starts_with("text/") && t.len() <= LONGEST_MESSAGE => {
            Some(tame_lines(t))
        }
        _ => None,
    };
    let folder = me.folder.read().unwrap().clone();
    if message.is_none() {
        let room = private_dir(&folder).map_err(|e| e.to_string()).and_then(|_| names::free_space(&folder).ok_or("its size is unknown".into()));
        let trouble = match room {
            Err(e) => Some(format!("{name} wanted to send something, but {} can't be used: {e}", folder.display())),
            Ok(r) if bytes.saturating_add(KEEP_FREE) > r => Some(format!("{name} wanted to send {}, but only {} are free.", size(bytes), size(r))),
            _ => None,
        };
        if let Some(t) = trouble {
            if friend.is_none() {
                note_refusal(&me, ip);
            }
            me.tell(Event::Trouble(t));
            return say(500, "Not enough room");
        }
    }

    let shown: Vec<(String, u64)> =
        if message.is_some() { vec![] } else { p.files.values().map(|f| (names::parts(&f.file_name).join("/"), f.size)).collect() };
    let ask = me.id();
    {
        let mut s = me.slot.lock().unwrap();
        if !matches!(*s, Slot::Free) {
            return say(409, "Blocked by another session");
        }
        *s = Slot::Asking { ip, who, ask };
    }
    let mut q = Question { me: me.clone(), ask, keep: false };

    if !friend.as_ref().is_some_and(|f| f.without_asking) {
        let (tx, rx) = oneshot::channel();
        me.asks.lock().unwrap().insert(ask, tx);
        let known = match (&friend, pretends) {
            (Some(_), _) => Known::Trusted,
            (_, true) => Known::Pretender,
            _ => Known::Stranger,
        };
        me.tell(Event::Ask(Ask { id: ask, name: name.clone(), known, from: ip, files: shown.clone(), bytes, message: message.is_some() }));
        match timeout(PATIENCE, rx).await {
            Ok(Ok(true)) => {}
            // The sender took it back.
            Ok(Err(_)) => return say(403, "Rejected"),
            // A no, or no answer in time.
            _ => {
                if friend.is_none() {
                    note_refusal(&me, ip);
                }
                return say(403, "Rejected");
            }
        }
    }
    let what = What { names: shown.iter().take(5).map(|f| f.0.clone()).collect(), count: p.files.len(), bytes, message: message.is_some() };
    let mut t = Transfer { id: ask, sent: false, device: name.clone(), what, done: 0, state: State::Running, place: None, ai: false };
    if let Some(text) = message {
        t.state = State::Done;
        me.over(&t);
        me.tell(Event::Message { from: name, trusted: friend.is_some(), text });
        return say(204, "");
    }

    let sid = code();
    let short = &sid[..12];
    let files: BTreeMap<String, Want> = p
        .files
        .into_iter()
        .enumerate()
        .map(|(n, (id, info))| (id, Want { token: code(), info, part: folder.join(format!(".share-{short}-{n}.part")), state: WantState::Waiting }))
        .collect();
    let reply = Prepared { session_id: sid.clone(), files: files.iter().map(|(k, w)| (k.clone(), w.token.clone())).collect() };
    let (tx, stop) = watch::channel(false);
    me.stops.lock().unwrap().insert(ask, tx);
    *me.slot.lock().unwrap() = Slot::Busy(Box::new(Session {
        id: sid,
        ip,
        who,
        root: folder,
        files,
        folders: HashMap::new(),
        t: t.clone(),
        stop,
        active: 0,
        last: Instant::now(),
        told: Instant::now(),
    }));
    q.keep = true;
    me.tell(Event::Transfer(t));
    json(200, serde_json::to_string(&reply).unwrap_or_default())
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}

/// Do something with the session, if it's still that one.
fn with<T>(me: &Inner, id: &str, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
    match &mut *me.slot.lock().unwrap() {
        Slot::Busy(s) if s.id == id => Some(f(s)),
        _ => None,
    }
}

pub async fn upload(me: Arc<Inner>, ip: IpAddr, who: Option<Fp>, q: &BTreeMap<String, String>, mut body: Incoming) -> Answer {
    let (Some(sid), Some(fid), Some(token)) = (q.get("sessionId"), q.get("fileId"), q.get("token")) else { return say(400, "Missing parameters") };
    let begun = with(&me, sid, |s| {
        // The same address and the same key as the device that was agreed to.
        if s.ip != ip || s.who != who {
            return None;
        }
        let w = s.files.get_mut(fid).filter(|w| same(&w.token, token) && matches!(w.state, WantState::Waiting | WantState::Failed))?;
        w.state = WantState::Coming;
        s.active += 1;
        s.last = Instant::now();
        Some((w.part.clone(), w.info.clone(), s.stop.clone()))
    });
    let Some(Some((part, info, mut stop))) = begun else { return say(403, "Invalid token or IP address") };
    // If the connection breaks, this function just stops being run. This still runs.
    let mut coming = Coming { me: me.clone(), sid: sid.clone(), fid: fid.clone(), got: 0, end: Err("The connection broke".into()) };

    let work = async {
        let _ = std::fs::remove_file(&part);
        let f = tokio::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part).await.map_err(|e| (500, e.to_string()))?;
        let mut f = tokio::io::BufWriter::with_capacity(1 << 20, f);
        let mut sum = info.sha256.as_deref().and_then(Fp::parse).map(|want| (want, ring::digest::Context::new(&ring::digest::SHA256)));
        let mut n = 0u64;
        while let Some(b) = timeout(Duration::from_secs(60), body.frame()).await.map_err(|_| (500, "The other device went quiet".to_string()))? {
            let Ok(b) = b.map_err(|_| (500, "The connection broke".to_string()))?.into_data() else { continue };
            n += b.len() as u64;
            if n > info.size {
                return Err((400, "It sent more than it said it would".into()));
            }
            if let Some((_, c)) = &mut sum {
                c.update(&b);
            }
            f.write_all(&b).await.map_err(|e| (500, format!("It can't be saved: {e}")))?;
            coming.got += b.len() as u64;
            coming.tell(b.len() as u64);
        }
        if n != info.size {
            return Err((400, "It arrived incomplete".into()));
        }
        f.flush().await.map_err(|e| (500, format!("It can't be saved: {e}")))?;
        f.get_ref().sync_data().await.map_err(|e| (500, format!("It can't be saved: {e}")))?;
        if sum.is_some_and(|(want, c)| c.finish().as_ref() != want.0) {
            return Err((422, "It arrived damaged".into()));
        }
        Ok(())
    };
    let r = tokio::select! {
        r = work => r,
        _ = stop.wait_for(|s| *s) => Err((403, "Stopped here".into())),
    };
    match r {
        Ok(()) => {
            coming.end = Ok(());
            drop(coming);
            say(200, "")
        }
        Err((c, w)) => {
            coming.end = Err(w.clone());
            drop(coming);
            say(c, &w)
        }
    }
}

struct Coming {
    me: Arc<Inner>,
    sid: String,
    fid: String,
    got: u64,
    end: Result<(), String>,
}
impl Coming {
    fn tell(&self, more: u64) {
        let t = with(&self.me, &self.sid, |s| {
            s.t.done += more;
            s.last = Instant::now();
            (s.told.elapsed() > Duration::from_millis(100)).then(|| {
                s.told = Instant::now();
                s.t.clone()
            })
        });
        if let Some(Some(t)) = t {
            self.me.tell(Event::Transfer(t));
        }
    }
}
impl Drop for Coming {
    fn drop(&mut self) {
        let mut trouble = None;
        let over = with(&self.me, &self.sid, |s| {
            s.active -= 1;
            s.last = Instant::now();
            if self.end.is_ok() {
                if let Err(e) = settle(s, &self.fid) {
                    self.end = Err(format!("It can't be saved: {e}"));
                }
            }
            if let Err(w) = &self.end {
                s.t.done = s.t.done.saturating_sub(self.got);
                if let Some(f) = s.files.get_mut(&self.fid) {
                    f.state = WantState::Failed;
                    let _ = std::fs::remove_file(&f.part);
                }
                trouble = Some(w.clone());
            }
            *s.stop.borrow() || s.files.values().all(|w| matches!(w.state, WantState::Here | WantState::Failed))
        });
        if over == Some(true) {
            finish(&self.me, &self.sid, trouble);
        }
    }
}

/// A finished file gets its real name.
fn settle(s: &mut Session, fid: &str) -> std::io::Result<()> {
    let Some(w) = s.files.get_mut(fid) else { return Ok(()) };
    let mut p = names::parts(&w.info.file_name);
    let name = p.pop().unwrap_or("file".into());
    let mut dir = s.root.clone();
    if !p.is_empty() {
        let top = p.remove(0);
        dir = match s.folders.get(&top) {
            Some(d) => d.clone(),
            None => {
                let d = names::new_folder(&s.root, &top)?;
                s.folders.insert(top, d.clone());
                d
            }
        };
        if s.t.place.is_none() {
            s.t.place = Some(dir.clone());
        }
        dir.extend(p);
        private_dir(&dir)?;
    }
    let at = names::place(&w.part, &dir, &name)?;
    w.state = WantState::Here;
    if s.t.place.is_none() {
        s.t.place = Some(at);
    }
    Ok(())
}

fn finish(me: &Inner, sid: &str, why: Option<String>) {
    let mut slot = me.slot.lock().unwrap();
    let mut t = match &*slot {
        Slot::Busy(s) if s.id == sid => {
            let mut t = s.t.clone();
            let missing = s.files.values().filter(|w| w.state != WantState::Here).count();
            t.state = if missing == 0 {
                State::Done
            } else if *s.stop.borrow() {
                State::Failed("You stopped it.".into())
            } else if s.files.len() == 1 {
                State::Failed(format!("{}.", why.unwrap_or("It didn't arrive".into())))
            } else {
                State::Failed(format!("{missing} of {} files didn't arrive. {}.", s.files.len(), why.unwrap_or("The other device stopped".into())))
            };
            t
        }
        _ => return,
    };
    slot.clean_up();
    drop(slot);
    if t.state == State::Done {
        t.done = t.what.bytes;
    }
    me.over(&t);
}

pub fn cancelled(me: Arc<Inner>, ip: IpAddr, who: Option<Fp>, q: &BTreeMap<String, String>) -> Answer {
    enum Do {
        Nothing,
        Withdraw(u64),
        End(String),
    }
    let what = match &*me.slot.lock().unwrap() {
        // Before a yes the sender has no session number yet.
        Slot::Asking { ip: i, who: w, ask } if *i == ip && *w == who => Do::Withdraw(*ask),
        Slot::Busy(s) if s.ip == ip && s.who == who && q.get("sessionId").is_none_or(|x| *x == s.id) => Do::End(s.id.clone()),
        _ => Do::Nothing,
    };
    match what {
        Do::Nothing => return say(403, "No permission"),
        Do::Withdraw(a) => {
            if me.asks.lock().unwrap().remove(&a).is_some() {
                me.tell(Event::Gone(a));
            }
        }
        Do::End(s) => finish(&me, &s, Some("The other device stopped".into())),
    }
    say(200, "")
}

/// Ends sessions the sender walked away from, and those stopped here.
pub async fn watch_over(me: Arc<Inner>) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let dead = match &*me.slot.lock().unwrap() {
            Slot::Busy(s) if s.active == 0 && (*s.stop.borrow() || s.last.elapsed() > Duration::from_secs(45)) => Some(s.id.clone()),
            _ => None,
        };
        if let Some(s) = dead {
            finish(&me, &s, None);
        }
    }
}
