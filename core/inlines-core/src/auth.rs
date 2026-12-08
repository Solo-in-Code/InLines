// SPDX-License-Identifier: GPL-3.0-or-later
//! Channel-bound, post-quantum device authentication.
//!
//! After the TLS handshake (PQ-hybrid key exchange), each side sends a
//! [`Hello`] that carries its two public keys and a hybrid signature
//! (Ed25519 + ML-DSA-65) over:
//!
//! ```text
//! "inlines-hello-v1\0" ‖ role ‖ TLS-exporter(64 bytes) ‖ SHA-256(body)
//! ```
//!
//! The exporter value is unique to this TLS session and known only to its
//! two endpoints, so a signature cannot be replayed on another connection
//! or relayed by a man in the middle. The role byte prevents reflection.
//! The body includes the sender's TLS certificate hash, which is compared
//! with the certificate actually presented.
//!
//! The responder only sends its own `Hello` once the initiator is known to
//! be trusted (or holds a valid invitation), so a scanner on the network
//! learns nothing about the device.

use crate::crypto::{self, ct_eq, hmac_sha256, verify_hybrid, DeviceId, Identity};
use crate::error::{Error, Result};
use crate::protocol::{sanitize_label, Hello, HelloBody, PROTOCOL_VERSION};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Initiator = 0,
    Responder = 1,
}

impl Role {
    pub fn other(self) -> Role {
        match self {
            Role::Initiator => Role::Responder,
            Role::Responder => Role::Initiator,
        }
    }
}

/// A peer whose identity has been proven on this connection.
#[derive(Debug, Clone)]
pub struct PeerIdentity {
    pub device_id: DeviceId,
    pub name: String,
    pub pairing_proof: Option<[u8; 32]>,
}

fn transcript(role: Role, exporter: &[u8; 64], body: &HelloBody) -> Result<Vec<u8>> {
    let encoded = postcard::to_stdvec(body)?;
    let mut t = Vec::with_capacity(17 + 1 + 64 + 32);
    t.extend_from_slice(b"inlines-hello-v1\0");
    t.push(role as u8);
    t.extend_from_slice(exporter);
    t.extend_from_slice(&crypto::sha256(&encoded));
    Ok(t)
}

pub fn build_hello(
    identity: &Identity,
    device_name: &str,
    own_cert_sha256: [u8; 32],
    exporter: &[u8; 64],
    role: Role,
    pairing_proof: Option<[u8; 32]>,
) -> Result<Hello> {
    let body = HelloBody {
        protocol: PROTOCOL_VERSION,
        ed25519_pk: identity.ed25519_public(),
        mldsa65_pk: identity.mldsa_public(),
        device_name: sanitize_label(device_name),
        cert_sha256: own_cert_sha256,
        pairing_proof,
    };
    let signature = identity.sign_hybrid(&transcript(role, exporter, &body)?)?;
    Ok(Hello { body, signature })
}

/// Verify a peer's `Hello`.
///
/// * `sender_role`: the role of the peer on this connection;
/// * `peer_cert_sha256`: hash of the certificate the peer presented in TLS.
pub fn verify_hello(
    hello: &Hello,
    exporter: &[u8; 64],
    sender_role: Role,
    peer_cert_sha256: &[u8; 32],
) -> Result<PeerIdentity> {
    let b = &hello.body;
    if b.protocol != PROTOCOL_VERSION {
        return Err(Error::Auth("unsupported protocol version"));
    }
    if !ct_eq(&b.cert_sha256, peer_cert_sha256) {
        return Err(Error::Auth("certificate binding mismatch"));
    }
    verify_hybrid(&b.ed25519_pk, &b.mldsa65_pk, &transcript(sender_role, exporter, b)?, &hello.signature)?;
    Ok(PeerIdentity {
        device_id: DeviceId::from_public_keys(&b.ed25519_pk, &b.mldsa65_pk),
        name: sanitize_label(&b.device_name),
        pairing_proof: b.pairing_proof,
    })
}

/// Proof that the joining device holds the invitation secret, bound to this
/// TLS session and to the joiner's identity.
pub fn pairing_proof(secret: &[u8; 32], exporter: &[u8; 64], joiner: &DeviceId) -> [u8; 32] {
    hmac_sha256(secret, &[b"inlines-pair-v1\0", exporter, &joiner.0])
}

pub fn check_pairing_proof(
    secret: &[u8; 32],
    exporter: &[u8; 64],
    joiner: &DeviceId,
    proof: &[u8; 32],
) -> bool {
    ct_eq(&pairing_proof(secret, exporter, joiner), proof)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    fn ident() -> Identity {
        Identity::from_seed(&Identity::generate_seed().unwrap()).unwrap()
    }

    #[test]
    fn hello_roundtrip() {
        let a = ident();
        let exp = [5u8; 64];
        let cert = [9u8; 32];
        let h = build_hello(&a, "Laptop", cert, &exp, Role::Initiator, None).unwrap();
        let p = verify_hello(&h, &exp, Role::Initiator, &cert).unwrap();
        assert_eq!(p.device_id, a.device_id());
        assert_eq!(p.name, "Laptop");
    }

    #[test]
    fn hello_rejects_replay_reflection_and_rebinding() {
        let a = ident();
        let exp = [5u8; 64];
        let cert = [9u8; 32];
        let h = build_hello(&a, "Laptop", cert, &exp, Role::Initiator, None).unwrap();
        // Another TLS session (different exporter).
        assert!(verify_hello(&h, &[6u8; 64], Role::Initiator, &cert).is_err());
        // Reflected back with the other role.
        assert!(verify_hello(&h, &exp, Role::Responder, &cert).is_err());
        // Presented with a different certificate.
        assert!(verify_hello(&h, &exp, Role::Initiator, &[1u8; 32]).is_err());
        // Body modified (e.g. keys swapped for an attacker's).
        let mut m = h.clone();
        m.body.ed25519_pk = ident().ed25519_public();
        assert!(verify_hello(&m, &exp, Role::Initiator, &cert).is_err());
        let mut m = h;
        m.body.device_name = "Evil".into();
        assert!(verify_hello(&m, &exp, Role::Initiator, &cert).is_err());
    }

    #[test]
    fn pairing() {
        let s = [3u8; 32];
        let id = ident().device_id();
        let p = pairing_proof(&s, &[1u8; 64], &id);
        assert!(check_pairing_proof(&s, &[1u8; 64], &id, &p));
        assert!(!check_pairing_proof(&s, &[2u8; 64], &id, &p));
        assert!(!check_pairing_proof(&[4u8; 32], &[1u8; 64], &id, &p));
    }
}
