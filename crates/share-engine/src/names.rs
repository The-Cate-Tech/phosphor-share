// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! File names from other devices, made harmless, and a place for the file that never
//! writes over anything.

use crate::text::sly;
use std::fs::{DirBuilder, OpenOptions};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const LONGEST: usize = 200;
const DEEPEST: usize = 32;

/// The folders and the file name in what a device called a file. Never empty, never a way
/// out of the folder it goes into.
pub fn parts(name: &str) -> Vec<String> {
    let mut v: Vec<String> = name.split(['/', '\\']).map(clean).filter(|p| !p.is_empty()).collect();
    if v.len() > DEEPEST {
        v = v.split_off(v.len() - DEEPEST);
    }
    if v.is_empty() {
        v.push("file".into());
    }
    v
}

fn clean(p: &str) -> String {
    let t: String = p.chars().map(|c| if sly(c) { '_' } else { c }).collect();
    let t = t.trim();
    match t {
        "." | "" => String::new(),
        ".." => "_".into(),
        _ => shorten(t, LONGEST),
    }
}

/// Keeps the ending, because that's how people and programs know what a file is.
fn shorten(t: &str, max: usize) -> String {
    if t.len() <= max {
        return t.into();
    }
    let end = t.rfind('.').filter(|i| *i > 0 && t.len() - i <= 16).map_or("", |i| &t[i..]);
    let mut n = max - end.len();
    while !t.is_char_boundary(n) {
        n -= 1;
    }
    format!("{}{end}", &t[..n])
}

/// `photo.jpg`, `photo (2).jpg`, `photo (3).jpg` ...
fn numbered(name: &str, n: usize) -> String {
    if n == 1 {
        return name.into();
    }
    match name.rfind('.').filter(|i| *i > 0) {
        Some(i) => format!("{} ({n}){}", &name[..i], &name[i..]),
        None => format!("{name} ({n})"),
    }
}

fn first_free<T>(dir: &Path, name: &str, make: impl Fn(&Path) -> std::io::Result<T>) -> std::io::Result<PathBuf> {
    for n in 1..10_000 {
        let p = dir.join(numbered(name, n));
        match make(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// A new folder of its own, so nothing in it can be a trap that was there before.
pub fn new_folder(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    first_free(dir, name, |p| DirBuilder::new().mode(0o700).create(p))
}

/// Moves a finished file to its name. The name is reserved first, so nothing gets replaced
/// even if two files arrive together. Not executable, and readable only by you.
pub fn place(from: &Path, dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let to = first_free(dir, name, |p| OpenOptions::new().write(true).create_new(true).mode(0o600).open(p))?;
    std::fs::rename(from, &to).inspect_err(|_| {
        let _ = std::fs::remove_file(&to);
    })?;
    Ok(to)
}

/// Room left for you in a folder.
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    unsafe {
        let mut s = std::mem::zeroed::<libc::statvfs>();
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_way_out() {
        for (bad, good) in [
            ("../../.bashrc", "_/_/.bashrc"),
            ("/etc/passwd", "etc/passwd"),
            ("..\\..\\x.txt", "_/_/x.txt"),
            ("a/./b//c", "a/b/c"),
            ("", "file"),
            ("..", "_"),
            ("a\0b\n", "a_b_"),
            ("invoice\u{202e}fdp.exe", "invoice_fdp.exe"),
            (" .. ", "_"),
        ] {
            assert_eq!(parts(bad).join("/"), good, "{bad:?}");
        }
        assert_eq!(parts(&"d/".repeat(500)).len(), DEEPEST);
    }

    #[test]
    fn long_names_keep_their_ending() {
        let n = &parts(&format!("{}.jpeg", "é".repeat(300)))[0];
        assert!(n.len() <= LONGEST && n.ends_with("é.jpeg"));
        assert!(parts(&"x".repeat(5000))[0].len() == LONGEST);
    }

    #[test]
    fn nothing_is_replaced() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("share-names-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "mine").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", d.join("a (2).txt")).unwrap();
        std::fs::write(d.join(".part"), "new").unwrap();
        let p = place(&d.join(".part"), &d, "a.txt").unwrap();
        assert_eq!(p, d.join("a (3).txt"));
        assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "mine");
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o111, 0);
        assert_eq!(new_folder(&d, "a.txt").unwrap(), d.join("a (4).txt"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
