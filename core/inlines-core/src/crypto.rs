//! Cryptographic primitives.
//!
//! All primitives come from AWS-LC (through `aws-lc-rs`), a single,
//! formally-verified-in-parts, FIPS-validated library. Nothing here is
//! home-grown cryptography: this module only composes standard algorithms.
//!
//! * Identity: hybrid signatures, Ed25519 **and** ML-DSA-65 (FIPS 204).
//!   A forged identity requires breaking both.
//! * Hashing: SHA-256 (content addressing, device IDs), SHA-384 where a
//!   larger security margin is useful.
//! * MAC / KDF: HMAC-SHA-256, HKDF-SHA-256.
//! * Data at rest: AES-256-GCM-SIV (nonce-misuse resistant), 256-bit keys
//!   so that Grover's algorithm still leaves a 128-bit security margin.

use std::fmt;

use aws_lc_rs::{
    aead::{self, Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM_SIV, NONCE_LEN},
    constant_time, digest, hkdf, hmac, rand as lc_rand,
    signature::{
        self, Ed25519KeyPair, KeyPair, PqdsaKeyPair, UnparsedPublicKey, ML_DSA_65,
        ML_DSA_65_SIGNING,
    },
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// Length of an Ed25519 public key.
pub const ED25519_PK_LEN: usize = 32;
/// Length of an ML-DSA-65 public key (FIPS 204).
pub const MLDSA65_PK_LEN: usize = 1952;
/// Length of an ML-DSA-65 signature (FIPS 204).
pub const MLDSA65_SIG_LEN: usize = 3309;
/// Length of an Ed25519 signature.
pub const ED25519_SIG_LEN: usize = 64;
/// Length of the identity seed stored in the platform secret store.
pub const IDENTITY_SEED_LEN: usize = 64;

/// Fill a buffer with cryptographically secure random bytes.
pub fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0u8; N];
    lc_rand::fill(&mut out)?;
    Ok(out)
}

/// SHA-256 of `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let d = digest::digest(&digest::SHA256, data);
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_ref());
    out
}

/// Incremental SHA-256 hasher.
pub struct Sha256(digest::Context);

impl Default for Sha256 {
    fn default() -> Self {
        Self(digest::Context::new(&digest::SHA256))
    }
}

impl Sha256 {
    pub fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
    pub fn finish(self) -> [u8; 32] {
        let d = self.0.finish();
        let mut out = [0u8; 32];
        out.copy_from_slice(d.as_ref());
        out
    }
}

/// HMAC-SHA-256.
pub fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    let mut ctx = hmac::Context::with_key(&key);
    for p in parts {
        ctx.update(p);
    }
    let tag = ctx.sign();
    let mut out = [0u8; 32];
    out.copy_from_slice(tag.as_ref());
    out
}

/// Constant-time equality.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    constant_time::verify_slices_are_equal(a, b).is_ok()
}

/// HKDF-SHA-256 producing 32 bytes.
pub fn hkdf32(ikm: &[u8], salt: &[u8], info: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    struct Len32;
    impl hkdf::KeyType for Len32 {
        fn len(&self) -> usize {
            32
        }
    }
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(ikm);
    let info = [info];
    let okm = prk.expand(&info, Len32)?;
    let mut out = Zeroizing::new([0u8; 32]);
    okm.fill(out.as_mut())?;
    Ok(out)
}

// ---------------------------------------------------------------------------
// Device identity
// ---------------------------------------------------------------------------

/// A device identifier: SHA-256 over both public keys, domain separated.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DeviceId(pub [u8; 32]);

const B32: data_encoding::Encoding = data_encoding::BASE32_NOPAD;

impl DeviceId {
    pub fn from_public_keys(ed25519_pk: &[u8], mldsa_pk: &[u8]) -> Self {
        let mut h = Sha256::default();
        h.update(b"inlines-device-id-v1\0");
        h.update(&(ed25519_pk.len() as u32).to_be_bytes());
        h.update(ed25519_pk);
        h.update(&(mldsa_pk.len() as u32).to_be_bytes());
        h.update(mldsa_pk);
        DeviceId(h.finish())
    }

    /// Short numeric ID used as the key in version vectors.
    pub fn short(&self) -> u64 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&self.0[..8]);
        u64::from_be_bytes(b)
    }

    /// Human form: 52 base32 characters in groups of four.
    pub fn to_display(&self) -> String {
        let s = B32.encode(&self.0);
        let mut out = String::with_capacity(s.len() + s.len() / 4);
        for (i, c) in s.chars().enumerate() {
            if i > 0 && i % 4 == 0 {
                out.push('-');
            }
            out.push(c);
        }
        out
    }

    /// The first three groups, shown to people for a quick visual check.
    pub fn short_display(&self) -> String {
        self.to_display().chars().take(14).collect()
    }

    pub fn parse(s: &str) -> Result<Self> {
        let cleaned: String = s
            .chars()
            .filter(|c| !matches!(c, '-' | ' '))
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let bytes = B32
            .decode(cleaned.as_bytes())
            .map_err(|_| Error::Invalid("device id is not valid base32".into()))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| Error::Invalid("device id has the wrong length".into()))?;
        Ok(DeviceId(arr))
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_display())
    }
}

impl fmt::Debug for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceId({})", self.short_display())
    }
}

/// The local device's long-term hybrid signing identity.
pub struct Identity {
    ed: Ed25519KeyPair,
    pq: PqdsaKeyPair,
    id: DeviceId,
}

impl Identity {
    /// Create a new random identity seed (64 bytes: Ed25519 seed ‖ ML-DSA seed).
    pub fn generate_seed() -> Result<Zeroizing<Vec<u8>>> {
        let s: [u8; IDENTITY_SEED_LEN] = random_bytes()?;
        let v = Zeroizing::new(s.to_vec());
        let mut s = s;
        zeroize::Zeroize::zeroize(&mut s);
        Ok(v)
    }

    pub fn from_seed(seed: &[u8]) -> Result<Self> {
        if seed.len() != IDENTITY_SEED_LEN {
            return Err(Error::Invalid("identity seed has the wrong length".into()));
        }
        let (ed_seed, pq_seed) = seed.split_at(32);
        let ed = Ed25519KeyPair::from_seed_unchecked(ed_seed)?;
        let pq = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, pq_seed)?;
        let id = DeviceId::from_public_keys(ed.public_key().as_ref(), pq.public_key().as_ref());
        Ok(Self { ed, pq, id })
    }

    pub fn device_id(&self) -> DeviceId {
        self.id
    }

    pub fn ed25519_public(&self) -> Vec<u8> {
        self.ed.public_key().as_ref().to_vec()
    }

    pub fn mldsa_public(&self) -> Vec<u8> {
        self.pq.public_key().as_ref().to_vec()
    }

    /// Sign `msg` with both algorithms.
    pub fn sign_hybrid(&self, msg: &[u8]) -> Result<HybridSignature> {
        let ed = self.ed.sign(msg).as_ref().to_vec();
        let mut pq = vec![0u8; MLDSA65_SIG_LEN];
        let n = self.pq.sign(msg, &mut pq)?;
        pq.truncate(n);
        Ok(HybridSignature { ed25519: ed, mldsa65: pq })
    }
}

/// A pair of signatures over the same message.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HybridSignature {
    pub ed25519: Vec<u8>,
    pub mldsa65: Vec<u8>,
}

/// Verify a hybrid signature. Both halves must verify.
pub fn verify_hybrid(
    ed25519_pk: &[u8],
    mldsa_pk: &[u8],
    msg: &[u8],
    sig: &HybridSignature,
) -> Result<()> {
    if ed25519_pk.len() != ED25519_PK_LEN
        || mldsa_pk.len() != MLDSA65_PK_LEN
        || sig.ed25519.len() != ED25519_SIG_LEN
        || sig.mldsa65.len() != MLDSA65_SIG_LEN
    {
        return Err(Error::Auth("malformed key or signature"));
    }
    UnparsedPublicKey::new(&signature::ED25519, ed25519_pk)
        .verify(msg, &sig.ed25519)
        .map_err(|_| Error::Auth("Ed25519 signature invalid"))?;
    UnparsedPublicKey::new(&ML_DSA_65, mldsa_pk)
        .verify(msg, &sig.mldsa65)
        .map_err(|_| Error::Auth("ML-DSA-65 signature invalid"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Encryption at rest
// ---------------------------------------------------------------------------

const SEAL_MAGIC: &[u8; 4] = b"ILE1";

/// A 256-bit key used to encrypt the node's own state files.
pub struct StorageKey(LessSafeKey);

impl StorageKey {
    pub fn generate_raw() -> Result<Zeroizing<Vec<u8>>> {
        let k: [u8; 32] = random_bytes()?;
        Ok(Zeroizing::new(k.to_vec()))
    }

    pub fn from_raw(raw: &[u8]) -> Result<Self> {
        if raw.len() != 32 {
            return Err(Error::Invalid("storage key has the wrong length".into()));
        }
        Ok(Self(LessSafeKey::new(UnboundKey::new(&AES_256_GCM_SIV, raw)?)))
    }

    /// Encrypt `plain`, binding it to `context` (e.g. which file it is).
    pub fn seal(&self, context: &str, plain: &[u8]) -> Result<Vec<u8>> {
        let nonce_bytes: [u8; NONCE_LEN] = random_bytes()?;
        let mut buf = plain.to_vec();
        self.0.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(context.as_bytes()),
            &mut buf,
        )?;
        let mut out = Vec::with_capacity(4 + NONCE_LEN + buf.len());
        out.extend_from_slice(SEAL_MAGIC);
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&buf);
        Ok(out)
    }

    pub fn open(&self, context: &str, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        if sealed.len() < 4 + NONCE_LEN + aead::MAX_TAG_LEN || sealed.get(..4) != Some(SEAL_MAGIC) {
            return Err(Error::Integrity("sealed file is malformed"));
        }
        let rest = sealed.get(4..).ok_or(Error::Integrity("sealed file is malformed"))?;
        let (nonce, ct) = rest.split_at(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce)?;
        let mut buf = Zeroizing::new(ct.to_vec());
        let plain = self
            .0
            .open_in_place(nonce, Aad::from(context.as_bytes()), buf.as_mut())
            .map_err(|_| Error::Integrity("sealed file failed authentication"))?;
        Ok(Zeroizing::new(plain.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn identity_roundtrip_and_hybrid_signatures() {
        let seed = Identity::generate_seed().unwrap();
        let a = Identity::from_seed(&seed).unwrap();
        let b = Identity::from_seed(&seed).unwrap();
        assert_eq!(a.device_id(), b.device_id(), "identity is deterministic from seed");
        assert_eq!(a.mldsa_public().len(), MLDSA65_PK_LEN);

        let sig = a.sign_hybrid(b"hello").unwrap();
        assert_eq!(sig.mldsa65.len(), MLDSA65_SIG_LEN);
        verify_hybrid(&a.ed25519_public(), &a.mldsa_public(), b"hello", &sig).unwrap();
        assert!(verify_hybrid(&a.ed25519_public(), &a.mldsa_public(), b"hellO", &sig).is_err());

        // Each half is checked independently.
        let mut bad = sig.clone();
        bad.mldsa65[10] ^= 1;
        assert!(verify_hybrid(&a.ed25519_public(), &a.mldsa_public(), b"hello", &bad).is_err());
        let mut bad = sig;
        bad.ed25519[10] ^= 1;
        assert!(verify_hybrid(&a.ed25519_public(), &a.mldsa_public(), b"hello", &bad).is_err());
    }

    #[test]
    fn device_id_display_parse() {
        let seed = Identity::generate_seed().unwrap();
        let id = Identity::from_seed(&seed).unwrap().device_id();
        let s = id.to_display();
        assert_eq!(DeviceId::parse(&s).unwrap(), id);
        assert_eq!(DeviceId::parse(&s.to_lowercase().replace('-', " ")).unwrap(), id);
        assert!(DeviceId::parse("AAAA").is_err());
    }

    #[test]
    fn seal_open() {
        let raw = StorageKey::generate_raw().unwrap();
        let k = StorageKey::from_raw(&raw).unwrap();
        let sealed = k.seal("config", b"secret").unwrap();
        assert_eq!(&*k.open("config", &sealed).unwrap(), b"secret");
        assert!(k.open("index", &sealed).is_err(), "context is bound");
        let mut t = sealed.clone();
        let last = t.len() - 1;
        t[last] ^= 1;
        assert!(k.open("config", &t).is_err());
    }
}
