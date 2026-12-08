// SPDX-License-Identifier: GPL-3.0-or-later
//! Structural validation of KeePass (KDBX 3.1 / 4.x) files.
//!
//! In Lines never needs, sees or stores a database password. It does,
//! however, refuse to accept anything that is not a well-formed KDBX file:
//!
//! * the signatures and major version must be those of KDBX 3 or 4;
//! * the outer header must parse completely, with the mandatory fields;
//! * KDBX 4: the SHA-256 of the header (stored in clear right after it)
//!   must match, and the HMAC block stream must be complete and end exactly
//!   at the end of the file. A truncated or spliced database is rejected.
//! * KDBX 3: the encrypted payload length must fit the block cipher.
//!
//! This stops a device from replacing a database with arbitrary data, and
//! stops a half-written file from ever overwriting a good one.

use crate::crypto::sha256;
use crate::error::{Error, Result};

const SIG1: u32 = 0x9AA2_D903;
const SIG2_KDBX: u32 = 0xB54B_FB67;
const MAX_HEADER: usize = 1 << 20;

const CIPHER_AES256: [u8; 16] =
    [0x31, 0xC1, 0xF2, 0xE6, 0xBF, 0x71, 0x43, 0x50, 0xBE, 0x58, 0x05, 0x21, 0x6A, 0xFC, 0x5A, 0xFF];
const CIPHER_TWOFISH: [u8; 16] =
    [0xAD, 0x68, 0xF2, 0x9F, 0x57, 0x6F, 0x4B, 0xB9, 0xA3, 0x6A, 0xD4, 0x7A, 0xF9, 0x65, 0x34, 0x6C];
const CIPHER_CHACHA20: [u8; 16] =
    [0xD6, 0x03, 0x8A, 0x2B, 0x8B, 0x6F, 0x4C, 0xB5, 0xA5, 0x24, 0x33, 0x9A, 0x31, 0xDB, 0xB5, 0x9A];

/// Minimal facts about a validated database (no secrets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdbxInfo {
    pub major: u16,
    pub minor: u16,
    pub cipher: Cipher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cipher {
    Aes256,
    Twofish,
    ChaCha20,
}

struct Reader<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(Error::NotKdbx("overflow"))?;
        let s = self.d.get(self.pos..end).ok_or(Error::NotKdbx("truncated"))?;
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(*self.take(1)?.first().ok_or(Error::NotKdbx("truncated"))?)
    }
    fn u16(&mut self) -> Result<u16> {
        let b: [u8; 2] = self.take(2)?.try_into().map_err(|_| Error::NotKdbx("truncated"))?;
        Ok(u16::from_le_bytes(b))
    }
    fn u32(&mut self) -> Result<u32> {
        let b: [u8; 4] = self.take(4)?.try_into().map_err(|_| Error::NotKdbx("truncated"))?;
        Ok(u32::from_le_bytes(b))
    }
}

/// Quick check on the first bytes only (used before downloading).
pub fn looks_like_kdbx(prefix: &[u8]) -> bool {
    let mut r = Reader { d: prefix, pos: 0 };
    matches!((r.u32(), r.u32()), (Ok(SIG1), Ok(SIG2_KDBX)))
}

/// Full structural validation of a complete file.
pub fn validate(data: &[u8]) -> Result<KdbxInfo> {
    let mut r = Reader { d: data, pos: 0 };
    if r.u32()? != SIG1 {
        return Err(Error::NotKdbx("bad signature"));
    }
    if r.u32()? != SIG2_KDBX {
        return Err(Error::NotKdbx("bad signature (KeePass 1.x .kdb is not supported)"));
    }
    let minor = r.u16()?;
    let major = r.u16()?;
    if major != 3 && major != 4 {
        return Err(Error::NotKdbx("unsupported KDBX major version"));
    }

    let mut cipher = None;
    let mut seen = [false; 16];
    loop {
        if r.pos > MAX_HEADER {
            return Err(Error::NotKdbx("header too large"));
        }
        let id = r.u8()?;
        let len = if major == 4 { r.u32()? as usize } else { r.u16()? as usize };
        let value = r.take(len)?;
        if let Some(s) = seen.get_mut(id as usize) {
            *s = true;
        }
        match id {
            0 => break,
            2 => {
                let v: [u8; 16] = value.try_into().map_err(|_| Error::NotKdbx("bad cipher id length"))?;
                cipher = Some(match v {
                    CIPHER_AES256 => Cipher::Aes256,
                    CIPHER_TWOFISH => Cipher::Twofish,
                    CIPHER_CHACHA20 => Cipher::ChaCha20,
                    _ => return Err(Error::NotKdbx("unknown cipher")),
                });
            }
            4 if value.len() != 32 => return Err(Error::NotKdbx("bad master seed length")),
            _ => {}
        }
    }
    let header_end = r.pos;
    let cipher = cipher.ok_or(Error::NotKdbx("missing cipher id"))?;
    let required: &[usize] = if major == 4 {
        &[2, 3, 4, 7, 11] // cipher, compression, master seed, IV, KDF parameters
    } else {
        &[2, 3, 4, 5, 6, 7, 8, 9, 10]
    };
    if required.iter().any(|&i| !seen.get(i).copied().unwrap_or(false)) {
        return Err(Error::NotKdbx("missing mandatory header field"));
    }

    if major == 4 {
        let header = data.get(..header_end).ok_or(Error::NotKdbx("truncated"))?;
        let stored_hash = r.take(32)?;
        if sha256(header) != stored_hash {
            return Err(Error::NotKdbx("header hash mismatch (corrupted header)"));
        }
        let _header_hmac = r.take(32)?; // needs the key; checked by the KeePass app
                                        // HMAC block stream: [32-byte HMAC][u32 length][data] ... ends with length 0.
        let mut blocks = 0u32;
        loop {
            let _hmac = r.take(32)?;
            let len = r.u32()? as usize;
            if len == 0 {
                break;
            }
            r.take(len)?;
            blocks += 1;
        }
        if blocks == 0 {
            return Err(Error::NotKdbx("empty payload"));
        }
        if r.pos != data.len() {
            return Err(Error::NotKdbx("trailing data after final block"));
        }
    } else {
        let payload = data.len() - header_end;
        if payload == 0 {
            return Err(Error::NotKdbx("empty payload"));
        }
        if matches!(cipher, Cipher::Aes256 | Cipher::Twofish) && payload % 16 != 0 {
            return Err(Error::NotKdbx("payload length does not fit the block cipher"));
        }
    }
    Ok(KdbxInfo { major, minor, cipher })
}

/// Build a structurally valid (but meaningless) KDBX 4 file for tests and
/// for the CLI's `selftest`. It cannot be opened by KeePass: the HMACs are
/// random. Never used on real data.
pub fn synthetic_kdbx4(payload: &[u8]) -> Vec<u8> {
    fn field(out: &mut Vec<u8>, id: u8, v: &[u8]) {
        out.push(id);
        out.extend_from_slice(&(v.len() as u32).to_le_bytes());
        out.extend_from_slice(v);
    }
    let mut h = Vec::new();
    h.extend_from_slice(&SIG1.to_le_bytes());
    h.extend_from_slice(&SIG2_KDBX.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&4u16.to_le_bytes());
    field(&mut h, 2, &CIPHER_CHACHA20);
    field(&mut h, 3, &1u32.to_le_bytes());
    field(&mut h, 4, &[7u8; 32]);
    field(&mut h, 7, &[9u8; 12]);
    field(&mut h, 11, &[0u8; 8]);
    field(&mut h, 0, b"\r\n\r\n");
    let hash = sha256(&h);
    let mut out = h;
    out.extend_from_slice(&hash);
    out.extend_from_slice(&[0u8; 32]);
    for chunk in payload.chunks(1 << 16) {
        out.extend_from_slice(&[0u8; 32]);
        out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    if payload.is_empty() {
        out.extend_from_slice(&[0u8; 32]);
        out.extend_from_slice(&1u32.to_le_bytes());
        out.push(0);
    }
    out.extend_from_slice(&[0u8; 32]);
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn synthetic_is_valid() {
        let f = synthetic_kdbx4(b"some encrypted payload");
        assert!(looks_like_kdbx(&f));
        let info = validate(&f).unwrap();
        assert_eq!(info.major, 4);
        assert_eq!(info.cipher, Cipher::ChaCha20);
    }

    #[test]
    fn rejects_truncation_and_tampering() {
        let f = synthetic_kdbx4(&[42u8; 200_000]);
        for cut in [1, 10, 37, 1000, f.len() / 2] {
            assert!(validate(&f[..f.len() - cut]).is_err(), "truncated by {cut}");
        }
        let mut extra = f.clone();
        extra.push(0);
        assert!(validate(&extra).is_err(), "trailing data");
        let mut t = f.clone();
        t[20] ^= 0xFF; // inside the header -> header hash mismatch
        assert!(validate(&t).is_err());
    }

    #[test]
    fn rejects_non_kdbx() {
        assert!(validate(b"").is_err());
        assert!(validate(b"<?xml version=\"1.0\"?><config/>").is_err());
        assert!(validate(&[0u8; 4096]).is_err());
        // KeePass 1 signature
        let mut kdb = Vec::new();
        kdb.extend_from_slice(&SIG1.to_le_bytes());
        kdb.extend_from_slice(&0xB54B_FB65u32.to_le_bytes());
        kdb.extend_from_slice(&[0u8; 200]);
        assert!(validate(&kdb).is_err());
    }

    #[test]
    fn fuzz_like_never_panics() {
        let f = synthetic_kdbx4(b"payload");
        let mut x: u64 = 0x1234_5678;
        for _ in 0..5000 {
            let mut g = f.clone();
            for _ in 0..4 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let i = (x as usize) % g.len();
                g[i] = (x >> 32) as u8;
            }
            let _ = validate(&g);
            let cut = (x as usize) % g.len();
            let _ = validate(&g[..cut]);
        }
    }
}
