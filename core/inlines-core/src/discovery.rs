// SPDX-License-Identifier: GPL-3.0-or-later
//! Private LAN discovery.
//!
//! Classic LAN discovery broadcasts a stable device identifier, which lets
//! anyone on a café or hotel network track a device. In Lines announces
//! only short tags that only already-paired devices can recognise:
//!
//! ```text
//! tag = HMAC-SHA-256(discovery_key, "inlines-disc-v1\0" ‖ epoch ‖ sender_id)[..8]
//! ```
//!
//! `discovery_key` is shared by exactly two paired devices (derived from the
//! invitation secret), and `epoch` changes every five minutes, so tags are
//! unlinkable for outsiders. A tag is only a hint: the connection that
//! follows is fully authenticated.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::crypto::{hkdf32, hmac_sha256, DeviceId};
use crate::error::Result;

const MAGIC: &[u8; 4] = b"INLD";
const VERSION: u8 = 1;
pub const MAX_TAGS: usize = 32;
pub const EPOCH_SECS: u64 = 300;

pub fn current_epoch() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() / EPOCH_SECS).unwrap_or(0)
}

/// Derive the per-pair discovery key from the invitation secret.
pub fn discovery_key(pairing_secret: &[u8; 32]) -> Result<[u8; 32]> {
    Ok(*hkdf32(pairing_secret, b"inlines", b"inlines-discovery-v1")?)
}

pub fn tag(key: &[u8; 32], epoch: u64, sender: &DeviceId) -> [u8; 8] {
    let mac = hmac_sha256(key, &[b"inlines-disc-v1\0", &epoch.to_be_bytes(), &sender.0]);
    let mut t = [0u8; 8];
    t.copy_from_slice(mac.get(..8).unwrap_or(&[0u8; 8]));
    t
}

pub fn build_packet(me: &DeviceId, port: u16, keys: &[[u8; 32]], epoch: u64) -> Vec<u8> {
    let n = keys.len().min(MAX_TAGS);
    let mut p = Vec::with_capacity(8 + n * 8);
    p.extend_from_slice(MAGIC);
    p.push(VERSION);
    p.extend_from_slice(&port.to_be_bytes());
    p.push(n as u8);
    for k in keys.iter().take(n) {
        p.extend_from_slice(&tag(k, epoch, me));
    }
    p
}

/// Parse a packet. Returns the announced port and tags.
pub fn parse_packet(p: &[u8]) -> Option<(u16, Vec<[u8; 8]>)> {
    if p.len() < 8 || p.get(..4)? != MAGIC || *p.get(4)? != VERSION {
        return None;
    }
    let port = u16::from_be_bytes([*p.get(5)?, *p.get(6)?]);
    let n = *p.get(7)? as usize;
    if n > MAX_TAGS || p.len() != 8 + n * 8 || port == 0 {
        return None;
    }
    let tags = p.get(8..)?.chunks_exact(8).filter_map(|c| <[u8; 8]>::try_from(c).ok()).collect();
    Some((port, tags))
}

/// Which of `peers` (device, discovery key) sent one of `tags`?
pub fn match_tags(tags: &[[u8; 8]], peers: &[(DeviceId, [u8; 32])], epoch: u64) -> Vec<DeviceId> {
    let mut out = Vec::new();
    for (id, key) in peers {
        let hit = [epoch.saturating_sub(1), epoch, epoch + 1].iter().any(|e| {
            let t = tag(key, *e, id);
            tags.iter().any(|x| crate::crypto::ct_eq(x, &t))
        });
        if hit {
            out.push(*id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn announce_and_match() {
        let a = DeviceId([1; 32]);
        let b = DeviceId([2; 32]);
        let k_ab = discovery_key(&[5; 32]).unwrap();
        let k_ac = discovery_key(&[6; 32]).unwrap();
        let e = 1000;
        let pkt = build_packet(&a, 22100, &[k_ab, k_ac], e);
        let (port, tags) = parse_packet(&pkt).unwrap();
        assert_eq!(port, 22100);
        // B knows A under k_ab.
        assert_eq!(match_tags(&tags, &[(a, k_ab)], e), vec![a]);
        assert_eq!(match_tags(&tags, &[(a, k_ab)], e + 1), vec![a], "clock skew tolerated");
        assert!(match_tags(&tags, &[(a, k_ab)], e + 5).is_empty(), "tags rotate");
        // A does not mistake its own packet for B's.
        assert!(match_tags(&tags, &[(b, k_ab)], e).is_empty());
        // An outsider with another key learns nothing.
        assert!(match_tags(&tags, &[(a, [0; 32])], e).is_empty());
    }

    #[test]
    fn rejects_malformed() {
        assert!(parse_packet(b"").is_none());
        assert!(parse_packet(b"INLD\x01\x00\x00\x00").is_none());
        let mut p = build_packet(&DeviceId([1; 32]), 1, &[[0; 32]], 1);
        p.push(0);
        assert!(parse_packet(&p).is_none());
    }
}
