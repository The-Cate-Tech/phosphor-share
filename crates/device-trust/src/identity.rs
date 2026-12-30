// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! This device's own key and certificate. Made here, kept here, never sent (the key).

use crate::{private_dir, write_private, Fp};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::path::Path;

pub struct Identity {
    pub cert: CertificateDer<'static>,
    key: Vec<u8>,
    pub fp: Fp,
}

impl Identity {
    /// The name in the certificate is the app's, never the computer's.
    pub fn new(app: &str) -> Result<Identity, String> {
        let k = rcgen::KeyPair::generate().map_err(|e| e.to_string())?;
        let mut p = rcgen::CertificateParams::default();
        p.distinguished_name = rcgen::DistinguishedName::new();
        p.distinguished_name.push(rcgen::DnType::CommonName, app);
        let c = p.self_signed(&k).map_err(|e| e.to_string())?;
        Ok(Identity::from(c.der().to_vec(), k.serialize_der()))
    }

    fn from(cert: Vec<u8>, key: Vec<u8>) -> Identity {
        Identity { fp: Fp::of(&cert), cert: CertificateDer::from(cert), key }
    }

    pub fn key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone()))
    }

    pub fn load_or_new(dir: &Path, app: &str) -> Result<Identity, String> {
        let (c, k) = (dir.join("certificate.der"), dir.join("key.der"));
        match (std::fs::read(&c), std::fs::read(&k)) {
            (Ok(c), Ok(k)) => {
                let i = Identity::from(c, k);
                // Damaged files must not quietly turn this PC into a new device.
                crate::tls::server(&i)
                    .map_err(|_| format!("This PC's key in {} is damaged. Delete that folder to start over as a new device", dir.display()))?;
                Ok(i)
            }
            (Err(a), Err(b)) if [&a, &b].iter().all(|e| e.kind() == std::io::ErrorKind::NotFound) => {
                let i = Identity::new(app)?;
                private_dir(dir)
                    .and_then(|_| write_private(&k, &i.key))
                    .and_then(|_| write_private(&c, &i.cert))
                    .map_err(|e| format!("This PC's key can't be saved: {e}"))?;
                Ok(i)
            }
            (Err(e), _) | (_, Err(e)) => Err(format!("This PC's key in {} can't be read: {e}", dir.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_the_same_device() {
        let d = crate::temp("id");
        let a = Identity::load_or_new(&d.join("i"), "Test").unwrap();
        assert_eq!(a.fp, Identity::load_or_new(&d.join("i"), "Test").unwrap().fp);
        assert_ne!(a.fp, Identity::new("Test").unwrap().fp);
        std::fs::write(d.join("i/key.der"), b"junk").unwrap();
        assert!(Identity::load_or_new(&d.join("i"), "Test").is_err());
        std::fs::remove_file(d.join("i/key.der")).unwrap();
        assert!(Identity::load_or_new(&d.join("i"), "Test").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
