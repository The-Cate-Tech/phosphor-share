// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The sending side. The line is only opened to the exact device that was chosen: if
//! another one answers at its address, nothing is sent, not even the file names.

use crate::engine::{Device, Event, Inner, State, Transfer, What};
use crate::net::{self, connect, post, Line, Out};
use crate::proto::{encode, kind, FileInfo, Prepare, Prepared};
use hyper::body::Bytes;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;

#[derive(Clone, Debug)]
pub enum Item {
    Files(Vec<PathBuf>),
    Text(String),
}

#[derive(Debug, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    /// As the other device will see it: `Holiday/day 1/a.jpg`
    pub name: String,
    pub size: u64,
}

const MOST_FILES: usize = 5000;

/// What's behind the chosen files and folders. Links inside folders aren't followed, so a
/// folder never brings along something from elsewhere.
pub fn collect(chosen: &[PathBuf]) -> Result<Vec<Found>, String> {
    fn go(p: &Path, name: String, first: bool, v: &mut Vec<Found>) -> Result<(), String> {
        let bad = |e: std::io::Error| format!("{} can't be read: {e}", p.display());
        let m = if first { std::fs::metadata(p) } else { std::fs::symlink_metadata(p) }.map_err(bad)?;
        if m.is_dir() {
            let mut l = std::fs::read_dir(p).map_err(bad)?.collect::<Result<Vec<_>, _>>().map_err(bad)?;
            l.sort_by_key(|e| e.file_name());
            for e in l {
                go(&e.path(), format!("{name}/{}", e.file_name().to_string_lossy()), false, v)?;
            }
        } else if m.is_file() {
            if v.len() >= MOST_FILES {
                return Err(format!("That's more than {MOST_FILES} files. Pack them into one file first, or send them in parts."));
            }
            v.push(Found { path: p.into(), name, size: m.len() });
        } else if first {
            return Err(format!("{} is not a file or a folder.", p.display()));
        }
        Ok(())
    }
    let mut v = Vec::new();
    for p in chosen {
        let p = std::path::absolute(p).map_err(|e| e.to_string())?;
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("Choose a file or a folder inside it, not the whole drive.")?;
        go(&p, name, true, &mut v)?;
    }
    if v.is_empty() {
        return Err("There are no files in it.".into());
    }
    Ok(v)
}

type Stop = watch::Receiver<bool>;
const STOPPED: &str = "You stopped it.";

pub async fn send(me: Arc<Inner>, id: u64, to: Device, item: Item, pin: Option<String>, ai: bool, mut stop: Stop) {
    let device = me.name_of(&to.key, &to.name);
    let mut t = Transfer { id, sent: true, device, what: What::default(), done: 0, state: State::Waiting, place: None, ai };
    let mut session = None;
    let r = tokio::select! {
        r = go(&me, &mut t, &to, item, pin, &mut session) => r,
        _ = stop.wait_for(|s| *s) => Err(STOPPED.to_string()),
    };
    if r.is_err() {
        // Tell the other side, in case it's still waiting for the rest or for an answer.
        let path = session.map_or("cancel".into(), |s: String| format!("cancel?sessionId={}", encode(&s)));
        let _ = timeout(Duration::from_secs(4), async {
            if let Ok(mut l) = connect(&me, to.addr, Some(to.key)).await {
                let _ = l.http.send_request(post(&path, true, Out::of(vec![]))).await;
            }
        })
        .await;
    }
    t.state = r.map_or_else(State::Failed, |_| State::Done);
    if t.state == State::Done {
        t.done = t.what.bytes;
    }
    me.over(&t);
}

async fn go(me: &Arc<Inner>, t: &mut Transfer, to: &Device, item: Item, pin: Option<String>, session: &mut Option<String>) -> Result<(), String> {
    let info = |id: String, name: &str, size, file_type: &str, preview| FileInfo {
        id,
        file_name: name.into(),
        size,
        file_type: file_type.into(),
        sha256: None,
        preview,
    };
    let (files, notes) = match item {
        Item::Text(text) => {
            t.what = What { names: vec![], count: 1, bytes: text.len() as u64, message: true };
            (vec![], vec![info("0".into(), "message.txt", text.len() as u64, "text/plain", Some(text))])
        }
        Item::Files(p) => {
            let f = tokio::task::spawn_blocking(move || collect(&p)).await.map_err(|e| e.to_string())??;
            t.what = What {
                names: f.iter().take(5).map(|f| f.name.clone()).collect(),
                count: f.len(),
                bytes: f.iter().map(|f| f.size).sum(),
                message: false,
            };
            let n = f.iter().enumerate().map(|(i, f)| info(i.to_string(), &f.name, f.size, kind(&f.name), None)).collect();
            (f, n)
        }
    };
    me.tell(Event::Transfer(t.clone()));

    let mut line = connect(me, to.addr, Some(to.key)).await?;
    let text = notes.first().and_then(|n| n.preview.clone());
    let p = Prepare { info: me.info(None), files: notes.into_iter().map(|n| (n.id.clone(), n)).collect::<BTreeMap<_, _>>() };
    let path = pin.map_or("prepare-upload".into(), |p| format!("prepare-upload?pin={}", encode(&p)));
    let r = line.http.send_request(post(&path, true, Out::of(serde_json::to_vec(&p).map_err(|e| e.to_string())?)));
    let r = timeout(Duration::from_secs(300), r)
        .await
        .map_err(|_| "Nobody answered on the other device.")?
        .map_err(|_| "The other device ended the connection.")?;
    match r.status().as_u16() {
        200 => {}
        204 => return Ok(()),
        401 => return Err("PIN".into()),
        403 => return Err("The other device said no.".into()),
        409 => return Err("The other device is busy with another transfer. Try again in a moment.".into()),
        429 => return Err("The other device refuses because it was asked too often. Try again later.".into()),
        c => return Err(format!("The other device couldn't take it (error {c}). It may be out of space.")),
    }
    let a: Prepared = net::read_note(r.into_body())
        .await
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or("The other device gave an answer that can't be read.")?;
    *session = Some(a.session_id.clone());
    t.state = State::Running;
    me.tell(Event::Transfer(t.clone()));

    if let Some(text) = text {
        if let Some(token) = a.files.get("0") {
            return put(me, &mut line, to, &a.session_id, "0", token, Out::of(text.into_bytes())).await;
        }
        return Ok(());
    }
    let mut told = Instant::now();
    for (i, f) in files.iter().enumerate() {
        let id = i.to_string();
        // The other device may take some files and leave others.
        let Some(token) = a.files.get(&id) else { continue };
        let changed = || format!("{} changed while it was being sent. Try again.", f.name);
        let mut file = tokio::fs::File::open(&f.path).await.map_err(|e| format!("{} can't be read: {e}", f.name))?;
        if file.metadata().await.map_err(|e| e.to_string())?.len() != f.size {
            return Err(changed());
        }
        let (tx, rx) = mpsc::channel::<std::io::Result<Bytes>>(8);
        let out = Out { rx: Some(rx), one: None, left: f.size };
        let (count_tx, mut count) = mpsc::unbounded_channel::<u64>();
        let size = f.size;
        let read = tokio::spawn(async move {
            let mut left = size;
            while left > 0 {
                let mut b = vec![0u8; (256 << 10).min(left as usize)];
                match file.read(&mut b).await {
                    Ok(n) if n > 0 => {
                        b.truncate(n);
                        left -= n as u64;
                        if tx.send(Ok(b.into())).await.is_err() {
                            return true;
                        }
                        let _ = count_tx.send(n as u64);
                    }
                    _ => {
                        let _ = tx.send(Err(std::io::ErrorKind::UnexpectedEof.into())).await;
                        return false;
                    }
                }
            }
            true
        });
        let before = t.done;
        let sending = put(me, &mut line, to, &a.session_id, &id, token, out);
        tokio::pin!(sending);
        let r = loop {
            tokio::select! {
                r = &mut sending => break r,
                Some(n) = count.recv() => {
                    t.done += n;
                    if told.elapsed() > Duration::from_millis(100) {
                        told = Instant::now();
                        me.tell(Event::Transfer(t.clone()));
                    }
                }
            }
        };
        if r.is_err() && !read.await.unwrap_or(false) {
            return Err(changed());
        }
        r?;
        t.done = before + f.size;
    }
    Ok(())
}

async fn put(me: &Inner, line: &mut Line, to: &Device, sid: &str, fid: &str, token: &str, out: Out) -> Result<(), String> {
    if line.http.is_closed() || line.http.ready().await.is_err() {
        *line = connect(me, to.addr, Some(to.key)).await?;
    }
    let path = format!("upload?sessionId={}&fileId={}&token={}", encode(sid), encode(fid), encode(token));
    let r = line.http.send_request(post(&path, false, out)).await.map_err(|_| "The connection broke, or the other device stopped it.")?;
    let c = r.status().as_u16();
    // Read the rest, or the line can't be used for the next file.
    let _ = net::read_note(r.into_body()).await;
    match c {
        200..=299 => Ok(()),
        403 | 409 => Err("The other device stopped it.".into()),
        422 => Err("It arrived damaged. Try again.".into()),
        c => Err(format!("The other device couldn't save it (error {c}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_stay_inside_themselves() {
        let d = std::env::temp_dir().join(format!("share-collect-{}", std::process::id()));
        std::fs::create_dir_all(d.join("trip/day 1")).unwrap();
        std::fs::write(d.join("trip/day 1/a.jpg"), "abc").unwrap();
        std::fs::write(d.join("trip/b.txt"), "").unwrap();
        std::os::unix::fs::symlink("/etc", d.join("trip/link")).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", d.join("trip/passwords")).unwrap();
        let v = collect(&[d.join("trip")]).unwrap();
        assert_eq!(v.iter().map(|f| (f.name.as_str(), f.size)).collect::<Vec<_>>(), [("trip/b.txt", 0), ("trip/day 1/a.jpg", 3)]);
        assert!(collect(&[d.join("nothing")]).is_err());
        assert!(collect(&["/dev/null".into()]).is_err());
        assert!(collect(&["/".into()]).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
