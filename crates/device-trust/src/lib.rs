// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Who a device is, and which ones you trust. A device *is* its key: the SHA-256 of its
//! certificate. Names can be claimed by anyone, so nothing here decides by name.
//!
//! Its own crate because Phosphor Help pairs people the same way (D22).

pub mod book;
pub mod identity;
pub mod tls;
pub mod words;

pub use book::{Book, Friend};
pub use identity::Identity;
pub use words::words;

use std::fmt;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

/// SHA-256 of a device's certificate.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fp(pub [u8; 32]);

impl Fp {
    pub fn of(cert: &[u8]) -> Fp {
        let d = ring::digest::digest(&ring::digest::SHA256, cert);
        Fp(d.as_ref().try_into().expect("SHA-256 is 32 bytes"))
    }
    pub fn parse(t: &str) -> Option<Fp> {
        let b = t.as_bytes();
        if b.len() != 64 || !b.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let mut o = [0u8; 32];
        for (i, x) in o.iter_mut().enumerate() {
            *x = u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(Fp(o))
    }
}
impl fmt::Display for Fp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02X}"))
    }
}
impl fmt::Debug for Fp {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Fp({self})")
    }
}
impl serde::Serialize for Fp {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> serde::Deserialize<'de> for Fp {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Fp, D::Error> {
        let t = String::deserialize(d)?;
        Fp::parse(&t).ok_or_else(|| serde::de::Error::custom("not a SHA-256"))
    }
}

pub fn random<const N: usize>() -> [u8; N] {
    use ring::rand::SecureRandom;
    let mut b = [0u8; N];
    ring::rand::SystemRandom::new().fill(&mut b).expect("the system has no random numbers");
    b
}

/// A folder only you can open.
pub fn private_dir(p: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(p)
}

/// Whole or not at all, and only for you.
pub fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(p) = path.parent() {
        private_dir(p)?;
    }
    let mut t = path.as_os_str().to_owned();
    t.push(format!(".{}.new", u64::from_ne_bytes(random())));
    let mut f = std::fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&t)?;
    f.write_all(data)?;
    f.sync_all()?;
    std::fs::rename(&t, path)
}

#[cfg(test)]
pub(crate) fn temp(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("device-trust-{name}-{}", u64::from_ne_bytes(random())));
    private_dir(&p).unwrap();
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints_read_back_in_either_case() {
        let f = Fp::of(b"abc");
        assert_eq!(f.to_string(), "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD");
        assert_eq!(Fp::parse(&f.to_string()), Some(f));
        assert_eq!(Fp::parse(&f.to_string().to_lowercase()), Some(f));
        for bad in ["", "zz", &"é".repeat(32), &"+".repeat(64)] {
            assert_eq!(Fp::parse(bad), None);
        }
    }

    #[test]
    fn private_files_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = temp("write");
        write_private(&d.join("a/b"), b"x").unwrap();
        assert_eq!(std::fs::metadata(d.join("a/b")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(d.join("a")).unwrap().permissions().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(d).unwrap();
    }
}
