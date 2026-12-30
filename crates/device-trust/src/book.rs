// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The devices you trust. The name is the one it had when you trusted it, so a device
//! can't rename itself into another one.

use crate::{write_private, Fp};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Friend {
    pub key: Fp,
    pub name: String,
    pub since: u64,
    /// Files from it arrive without asking.
    #[serde(default)]
    pub without_asking: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    path: PathBuf,
    pub friends: Vec<Friend>,
}

impl Book {
    /// A list that can't be read is an error, never an empty list that then gets saved.
    pub fn open(path: &Path) -> Result<Book, String> {
        let friends = match std::fs::read(path) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("The list of trusted devices ({}) is damaged: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("The list of trusted devices can't be read: {e}")),
        };
        Ok(Book { path: path.into(), friends })
    }
    pub fn get(&self, key: &Fp) -> Option<&Friend> {
        self.friends.iter().find(|f| f.key == *key)
    }
    pub fn put(&mut self, f: Friend) -> Result<(), String> {
        let mut l = self.friends.clone();
        l.retain(|x| x.key != f.key);
        l.push(f);
        l.sort_by_key(|f| f.name.to_lowercase());
        self.save(l)
    }
    pub fn remove(&mut self, key: &Fp) -> Result<(), String> {
        let mut l = self.friends.clone();
        l.retain(|x| x.key != *key);
        self.save(l)
    }
    fn save(&mut self, l: Vec<Friend>) -> Result<(), String> {
        let t = serde_json::to_vec_pretty(&l).map_err(|e| e.to_string())?;
        write_private(&self.path, &t).map_err(|e| format!("The list of trusted devices can't be saved: {e}"))?;
        self.friends = l;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_forgets() {
        let d = crate::temp("book");
        let p = d.join("trusted.json");
        let mut b = Book::open(&p).unwrap();
        let f = Friend { key: Fp::of(b"a"), name: "Fold".into(), since: 1, without_asking: true };
        b.put(f.clone()).unwrap();
        b.put(Friend { without_asking: false, ..f.clone() }).unwrap();
        let mut b = Book::open(&p).unwrap();
        assert_eq!(b.friends.len(), 1);
        assert!(!b.get(&f.key).unwrap().without_asking);
        b.remove(&f.key).unwrap();
        assert!(Book::open(&p).unwrap().friends.is_empty());
        std::fs::write(&p, "{").unwrap();
        assert!(Book::open(&p).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
