// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! TLS where each side shows its own certificate and proves it holds the key. There is no
//! authority: the fingerprint is the identity. The handshake's signature is always checked,
//! so copying someone's certificate isn't enough to pass for them.

use crate::{Fp, Identity};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{CertificateError, ClientConfig, CommonState, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, SignatureScheme};
use std::sync::Arc;

#[derive(Debug)]
struct ByKey {
    expected: Option<Fp>,
    provider: Arc<CryptoProvider>,
}

impl ByKey {
    fn check(&self, cert: &CertificateDer) -> Result<(), Error> {
        match self.expected {
            Some(f) if f != Fp::of(cert) => Err(Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)),
            _ => Ok(()),
        }
    }
    fn v12(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn v13(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
}

impl ServerCertVerifier for ByKey {
    fn verify_server_cert(
        &self,
        c: &CertificateDer,
        _: &[CertificateDer],
        _: &ServerName,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        self.check(c).map(|_| ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.v12(m, c, d)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.v13(m, c, d)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

impl ClientCertVerifier for ByKey {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    /// Older LocalSend versions have no certificate to show. They're let in and marked as
    /// unproven, and what they send always needs a yes.
    fn client_auth_mandatory(&self) -> bool {
        false
    }
    fn verify_client_cert(&self, _: &CertificateDer, _: &[CertificateDer], _: UnixTime) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.v12(m, c, d)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.v13(m, c, d)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

fn by_key(expected: Option<Fp>) -> Arc<ByKey> {
    // rustls marks ring as deprecated because it has no post-quantum key exchange. LocalSend
    // uses ring too, so there'd be nobody to agree on one with. See D21.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    Arc::new(ByKey { expected, provider: Arc::new(provider) })
}

pub fn server(me: &Identity) -> Result<ServerConfig, String> {
    let v = by_key(None);
    let mut c = ServerConfig::builder_with_provider(v.provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_client_cert_verifier(v)
        .with_single_cert(vec![me.cert.clone()], me.key())
        .map_err(|e| e.to_string())?;
    c.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(c)
}

/// With `expected`, any other device is refused during the handshake, before a byte is sent.
pub fn client(me: &Identity, expected: Option<Fp>) -> Result<ClientConfig, String> {
    let v = by_key(expected);
    let mut c = ClientConfig::builder_with_provider(v.provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(v)
        .with_client_auth_cert(vec![me.cert.clone()], me.key())
        .map_err(|e| e.to_string())?;
    c.alpn_protocols = vec![b"http/1.1".to_vec()];
    // Every connection proves itself again.
    c.resumption = rustls::client::Resumption::disabled();
    Ok(c)
}

/// Who the other side proved to be.
pub fn peer(c: &CommonState) -> Option<Fp> {
    c.peer_certificates().and_then(|c| c.first()).map(|c| Fp::of(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::{ClientConnection, ServerConnection};

    fn shake(c: ClientConfig, s: ServerConfig) -> Result<(ClientConnection, ServerConnection), Error> {
        let mut c = ClientConnection::new(Arc::new(c), "device".try_into().unwrap())?;
        let mut s = ServerConnection::new(Arc::new(s))?;
        for _ in 0..6 {
            let mut b = Vec::new();
            while c.wants_write() {
                c.write_tls(&mut b).unwrap();
            }
            let mut r = &b[..];
            while !r.is_empty() {
                s.read_tls(&mut r).unwrap();
                s.process_new_packets()?;
            }
            let mut b = Vec::new();
            while s.wants_write() {
                s.write_tls(&mut b).unwrap();
            }
            let mut r = &b[..];
            while !r.is_empty() {
                c.read_tls(&mut r).unwrap();
                c.process_new_packets()?;
            }
        }
        Ok((c, s))
    }

    #[test]
    fn both_sides_learn_who_the_other_is() {
        let (a, b) = (Identity::new("A").unwrap(), Identity::new("B").unwrap());
        let (c, s) = shake(client(&a, Some(b.fp)).unwrap(), server(&b).unwrap()).unwrap();
        assert_eq!((peer(&c), peer(&s)), (Some(b.fp), Some(a.fp)));
    }

    #[test]
    fn another_device_is_refused() {
        let (a, b, x) = (Identity::new("A").unwrap(), Identity::new("B").unwrap(), Identity::new("B").unwrap());
        assert!(shake(client(&a, Some(b.fp)).unwrap(), server(&x).unwrap()).is_err());
    }

    #[test]
    fn a_copied_certificate_is_not_enough() {
        // x shows a's certificate, which anyone can record, but signs with its own key.
        let (a, b, x) = (Identity::new("A").unwrap(), Identity::new("B").unwrap(), Identity::new("X").unwrap());
        let key = rustls::crypto::ring::sign::any_supported_type(&x.key()).unwrap();
        #[derive(Debug)]
        struct Liar(Arc<rustls::sign::CertifiedKey>);
        impl rustls::client::ResolvesClientCert for Liar {
            fn resolve(&self, _: &[&[u8]], _: &[SignatureScheme]) -> Option<Arc<rustls::sign::CertifiedKey>> {
                Some(self.0.clone())
            }
            fn has_certs(&self) -> bool {
                true
            }
        }
        let mut c = client(&x, Some(b.fp)).unwrap();
        c.client_auth_cert_resolver = Arc::new(Liar(Arc::new(rustls::sign::CertifiedKey::new(vec![a.cert.clone()], key))));
        assert!(shake(c, server(&b).unwrap()).is_err());
    }
}
