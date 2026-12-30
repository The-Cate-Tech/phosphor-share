// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What was sent and received. File names, never what's in them, and never a message's text.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const KEEP: usize = 500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub time: u64,
    /// True: this PC sent it.
    pub sent: bool,
    pub device: String,
    /// The first few names; `count` says how many there were.
    pub names: Vec<String>,
    pub count: usize,
    pub bytes: u64,
    /// Empty when it worked.
    #[serde(default)]
    pub trouble: String,
    /// Where it was put, for what was received.
    #[serde(default)]
    pub place: Option<PathBuf>,
    /// A local AI model asked for it (and a person agreed).
    #[serde(default)]
    pub ai: bool,
}

pub fn read(path: &Path) -> Vec<Entry> {
    let t = std::fs::read_to_string(path).unwrap_or_default();
    let mut v: Vec<Entry> = t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    v.reverse();
    v
}

pub fn add(path: &Path, e: &Entry) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let old = read(path);
    let line = serde_json::to_string(e).unwrap_or_default();
    if old.len() >= KEEP + 100 {
        let mut t: Vec<String> = old[..KEEP].iter().rev().filter_map(|e| serde_json::to_string(e).ok()).collect();
        t.push(line + "\n");
        let _ = device_trust::write_private(path, t.join("\n").as_bytes());
        return;
    }
    let _ = path.parent().map(device_trust::private_dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(path) {
        let _ = f.write_all((line + "\n").as_bytes());
    }
}

pub fn clear(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("The history can't be deleted: {e}")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_and_not_forever() {
        let d = std::env::temp_dir().join(format!("share-journal-{}", std::process::id()));
        let p = d.join("j");
        for i in 0..(KEEP + 150) {
            add(
                &p,
                &Entry {
                    time: i as u64,
                    sent: true,
                    device: "x".into(),
                    names: vec![],
                    count: 1,
                    bytes: 1,
                    trouble: String::new(),
                    place: None,
                    ai: false,
                },
            );
        }
        let v = read(&p);
        assert_eq!(v[0].time, (KEEP + 149) as u64);
        assert!(v.len() < KEEP + 100 && v.windows(2).all(|w| w[0].time == w[1].time + 1));
        clear(&p).unwrap();
        clear(&p).unwrap();
        assert!(read(&p).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }
}
