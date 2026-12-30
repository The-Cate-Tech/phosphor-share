// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Phosphor Link: JSON lines over `$XDG_RUNTIME_DIR/phosphor-share.sock`, mode 0600, only
//! while it's switched on. This is the window's end; `phosphor-share call` is the other.
//! The same as in Phosphor Doctor, so that every Phosphor app speaks alike.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

pub struct Request {
    pub tool: String,
    pub args: Value,
    pub reply: mpsc::Sender<Value>,
}

const MAX_LINE: u64 = 1 << 20;
const MAX_CLIENTS: usize = 8;

pub fn path() -> Option<PathBuf> {
    // Never in /tmp, where another account could get there first.
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("phosphor-share.sock"))
}

pub struct Bus {
    stop: Arc<AtomicBool>,
    path: PathBuf,
}

impl Bus {
    pub fn start(hand: impl Fn(Request) + Send + Sync + 'static) -> Result<Bus, String> {
        let path = path().ok_or("Phosphor Link needs a normal desktop session")?;
        if path.exists() {
            if UnixStream::connect(&path).is_ok() {
                return Err("Another Phosphor Share already has it open".into());
            }
            let _ = std::fs::remove_file(&path);
        }
        // The folder is already yours alone (0700).
        let l = UnixListener::bind(&path).map_err(|e| e.to_string())?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let (s, hand, n) = (stop.clone(), Arc::new(hand), Arc::new(AtomicUsize::new(0)));
        std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                match l.accept() {
                    Ok((c, _)) if n.load(Ordering::Relaxed) < MAX_CLIENTS => {
                        let (hand, n) = (hand.clone(), n.clone());
                        n.fetch_add(1, Ordering::Relaxed);
                        std::thread::spawn(move || {
                            let _ = c.set_nonblocking(false);
                            let _ = c.set_write_timeout(Some(Duration::from_secs(2)));
                            serve(c, &*hand);
                            n.fetch_sub(1, Ordering::Relaxed);
                        });
                    }
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(120)),
                }
            }
        });
        Ok(Bus { stop, path })
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_file(&self.path);
    }
}

fn serve(s: UnixStream, hand: &dyn Fn(Request)) {
    let Ok(mut out) = s.try_clone() else { return };
    let mut r = BufReader::new(s);
    loop {
        let mut line = String::new();
        match r.by_ref().take(MAX_LINE).read_line(&mut line) {
            Ok(n) if n > 0 && (n as u64) < MAX_LINE => {}
            _ => return,
        }
        if line.trim().is_empty() {
            continue;
        }
        let a = match serde_json::from_str::<Value>(&line) {
            Err(e) => err(format!("bad JSON: {e}")),
            Ok(v) => {
                let (tx, rx) = mpsc::channel();
                hand(Request { tool: v["tool"].as_str().unwrap_or("").into(), args: v["args"].clone(), reply: tx });
                let mut a = rx.recv().unwrap_or_else(|_| err("Share was closed, or switched off"));
                a["id"] = v["id"].clone();
                a
            }
        };
        if out.write_all(format!("{a}\n").as_bytes()).is_err() {
            return;
        }
    }
}

pub fn ok(v: Value) -> Value {
    json!({ "ok": true, "result": v })
}
pub fn err(e: impl Into<String>) -> Value {
    json!({ "ok": false, "error": e.into() })
}

/// Ask the open window. `None`: no window is listening.
pub fn ask(tool: &str, args: &Value, wait: Duration) -> Option<Value> {
    let mut s = UnixStream::connect(path()?).ok()?;
    let _ = s.set_read_timeout(Some(wait));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    s.write_all(format!("{}\n", json!({ "tool": tool, "args": args })).as_bytes()).ok()?;
    let mut line = String::new();
    Some(match BufReader::new(s).read_line(&mut line) {
        Ok(n) if n > 0 => serde_json::from_str(&line).unwrap_or_else(|_| err("Share gave an answer that can't be read")),
        Ok(_) => err("Share was closed before it answered"),
        Err(_) => err("No answer yet. The question may still be on the user's screen; don't ask again"),
    })
}
