// SPDX-License-Identifier: GPL-3.0-or-later
//! TLS 1.3 configuration with a post-quantum hybrid key exchange.
//!
//! * Key exchange: **X25519MLKEM768 only** (ML-KEM-768, FIPS 203, combined
//!   with X25519). There is deliberately no classical-only fallback: a peer
//!   that cannot do the hybrid exchange cannot connect. This protects
//!   recorded traffic against "harvest now, decrypt later".
//! * Cipher suites: AES-256-GCM and ChaCha20-Poly1305 (256-bit keys).
//! * TLS 1.3 only; no session resumption, no 0-RTT.
//! * Certificates are ephemeral, self-signed Ed25519 certificates created
//!   at start-up. Peer identity is **not** taken from the certificate but
//!   proven inside the tunnel by a hybrid Ed25519 + ML-DSA-65 signature
//!   bound to this TLS session (see `auth.rs`), so the long-term identity
//!   is quantum-resistant too.

use std::sync::Arc;

use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{aws_lc_rs, CryptoProvider, WebPkiSupportedAlgorithms},
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime},
    server::{
        danger::{ClientCertVerified, ClientCertVerifier},
        NoServerSessionStorage,
    },
    version::TLS13,
    ClientConfig, DigitallySignedStruct, DistinguishedName, ServerConfig, SignatureScheme,
};

use crate::crypto::sha256;
use crate::error::{Error, Result};

pub const ALPN: &[u8] = b"inlines/1";
/// Label for the RFC 8446 / RFC 5705 exporter used for channel binding.
pub const EXPORTER_LABEL: &[u8] = b"EXPORTER-inlines-auth-v1";

/// The crypto provider: AWS-LC, restricted to PQ-hybrid key exchange and
/// 256-bit AEADs.
pub fn provider() -> CryptoProvider {
    let base = aws_lc_rs::default_provider();
    CryptoProvider {
        cipher_suites: vec![
            aws_lc_rs::cipher_suite::TLS13_AES_256_GCM_SHA384,
            aws_lc_rs::cipher_suite::TLS13_CHACHA20_POLY1305_SHA256,
        ],
        kx_groups: vec![aws_lc_rs::kx_group::X25519MLKEM768],
        ..base
    }
}

/// An ephemeral TLS certificate for this run of the node.
pub struct TlsCert {
    pub cert: CertificateDer<'static>,
    key_der: Vec<u8>,
}

impl TlsCert {
    pub fn generate() -> Result<Self> {
        let kp = rcgen::KeyPair::generate_for(&rcgen::PKCS_ED25519).map_err(|e| Error::Tls(e.to_string()))?;
        let params = rcgen::CertificateParams::new(vec!["inlines.invalid".to_string()])
            .map_err(|e| Error::Tls(e.to_string()))?;
        let cert = params.self_signed(&kp).map_err(|e| Error::Tls(e.to_string()))?;
        Ok(Self { cert: cert.der().clone(), key_der: kp.serialize_der() })
    }

    pub fn fingerprint(&self) -> [u8; 32] {
        sha256(self.cert.as_ref())
    }

    fn key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_der.clone()))
    }
}

impl Drop for TlsCert {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.key_der);
    }
}

/// Accepts any certificate during the handshake but still verifies the
/// handshake signature. Identity is established afterwards in `auth.rs`.
#[derive(Debug)]
struct DeferredIdentityVerifier {
    algs: WebPkiSupportedAlgorithms,
}

impl DeferredIdentityVerifier {
    fn new() -> Self {
        Self { algs: provider().signature_verification_algorithms }
    }
}

impl ServerCertVerifier for DeferredIdentityVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        if !intermediates.is_empty() {
            return Err(rustls::Error::General("unexpected certificate chain".into()));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _m: &[u8],
        _c: &CertificateDer<'_>,
        _d: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 is not supported".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }
}

impl ClientCertVerifier for DeferredIdentityVerifier {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> std::result::Result<ClientCertVerified, rustls::Error> {
        if !intermediates.is_empty() {
            return Err(rustls::Error::General("unexpected certificate chain".into()));
        }
        Ok(ClientCertVerified::assertion())
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn verify_tls12_signature(
        &self,
        _m: &[u8],
        _c: &CertificateDer<'_>,
        _d: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 is not supported".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }
}

pub fn server_config(cert: &TlsCert) -> Result<Arc<ServerConfig>> {
    let mut cfg = ServerConfig::builder_with_provider(Arc::new(provider()))
        .with_protocol_versions(&[&TLS13])?
        .with_client_cert_verifier(Arc::new(DeferredIdentityVerifier::new()))
        .with_single_cert(vec![cert.cert.clone()], cert.key())?;
    cfg.alpn_protocols = vec![ALPN.to_vec()];
    cfg.session_storage = Arc::new(NoServerSessionStorage {});
    cfg.send_tls13_tickets = 0;
    cfg.max_early_data_size = 0;
    Ok(Arc::new(cfg))
}

pub fn client_config(cert: &TlsCert) -> Result<Arc<ClientConfig>> {
    client_config_with(cert, provider())
}

/// Client configuration with an explicit provider (used by tests to prove
/// that a classical-only client is refused).
#[doc(hidden)]
pub fn client_config_with(cert: &TlsCert, provider: CryptoProvider) -> Result<Arc<ClientConfig>> {
    let mut cfg = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(DeferredIdentityVerifier::new()))
        .with_client_auth_cert(vec![cert.cert.clone()], cert.key())?;
    cfg.alpn_protocols = vec![ALPN.to_vec()];
    cfg.resumption = rustls::client::Resumption::disabled();
    cfg.enable_early_data = false;
    // No SNI: the name carries no meaning and would only fingerprint the app.
    cfg.enable_sni = false;
    Ok(Arc::new(cfg))
}

/// Server name used in the ClientHello. It carries no meaning: identity is
/// verified in-tunnel.
pub fn server_name() -> ServerName<'static> {
    ServerName::try_from("inlines.invalid")
        .unwrap_or(ServerName::IpAddress(std::net::IpAddr::from([127, 0, 0, 1]).into()))
}
