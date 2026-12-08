//! Pairing invitations.
//!
//! An invitation is a URI, normally shown as a QR code:
//!
//! ```text
//! inlines://pair?v=1&id=<device id>&s=<secret>&n=<name>&a=<host:port>&a=...
//! ```
//!
//! * `id` lets the joining device verify it reached the right device: the
//!   inviter must prove that identity with its hybrid signature, so a man in
//!   the middle cannot impersonate it.
//! * `s` is a one-time 256-bit secret, valid for 15 minutes, with which the
//!   joiner proves it scanned this invitation. It also seeds the key used to
//!   recognise each other's LAN announcements.

use crate::crypto::DeviceId;
use crate::error::{Error, Result};

const SCHEME: &str = "inlines://pair?";
const MAX_ADDRS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invite {
    pub device_id: DeviceId,
    pub secret: [u8; 32],
    pub name: String,
    pub addresses: Vec<String>,
}

fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b':' | b'[' | b']') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn pct_decode(s: &str) -> Result<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes.get(i) {
            Some(b'%') => {
                let hex = s.get(i + 1..i + 3).ok_or_else(|| Error::Invalid("bad escape".into()))?;
                let v = u8::from_str_radix(hex, 16).map_err(|_| Error::Invalid("bad escape".into()))?;
                out.push(v);
                i += 3;
            }
            Some(b'+') => {
                out.push(b' ');
                i += 1;
            }
            Some(&b) => {
                out.push(b);
                i += 1;
            }
            None => break,
        }
    }
    String::from_utf8(out).map_err(|_| Error::Invalid("invitation is not UTF-8".into()))
}

/// Check that an address looks like `host:port` and is not absurd.
pub fn validate_address(a: &str) -> Result<()> {
    if a.is_empty() || a.len() > 255 || a.chars().any(|c| c.is_control() || c == ' ' || c == '/') {
        return Err(Error::Invalid("bad address".into()));
    }
    let (host, port) = a.rsplit_once(':').ok_or_else(|| Error::Invalid("address needs a port".into()))?;
    if host.is_empty() {
        return Err(Error::Invalid("address needs a host".into()));
    }
    let port: u16 = port.parse().map_err(|_| Error::Invalid("bad port".into()))?;
    if port == 0 {
        return Err(Error::Invalid("bad port".into()));
    }
    Ok(())
}

impl Invite {
    pub fn to_uri(&self) -> String {
        let mut s = format!(
            "{SCHEME}v=1&id={}&s={}&n={}",
            data_encoding::BASE32_NOPAD.encode(&self.device_id.0),
            data_encoding::BASE32_NOPAD.encode(&self.secret),
            pct_encode(&self.name),
        );
        for a in self.addresses.iter().take(MAX_ADDRS) {
            s.push_str("&a=");
            s.push_str(&pct_encode(a));
        }
        s
    }

    pub fn parse(uri: &str) -> Result<Self> {
        let uri = uri.trim();
        if uri.len() > 4096 {
            return Err(Error::Invalid("invitation too long".into()));
        }
        let q = uri
            .strip_prefix(SCHEME)
            .ok_or_else(|| Error::Invalid("not an In Lines invitation".into()))?;
        let (mut v, mut id, mut secret, mut name, mut addrs) = (None, None, None, None, Vec::new());
        for pair in q.split('&') {
            let (k, val) = pair.split_once('=').unwrap_or((pair, ""));
            let val = pct_decode(val)?;
            match k {
                "v" => v = Some(val),
                "id" => id = Some(DeviceId::parse(&val)?),
                "s" => {
                    let b = data_encoding::BASE32_NOPAD
                        .decode(val.to_ascii_uppercase().as_bytes())
                        .map_err(|_| Error::Invalid("bad secret".into()))?;
                    secret = Some(
                        <[u8; 32]>::try_from(b).map_err(|_| Error::Invalid("bad secret".into()))?,
                    );
                }
                "n" => name = Some(crate::protocol::sanitize_label(&val)),
                "a" if addrs.len() < MAX_ADDRS && validate_address(&val).is_ok() => addrs.push(val),
                _ => {}
            }
        }
        if v.as_deref() != Some("1") {
            return Err(Error::Invalid("unsupported invitation version".into()));
        }
        Ok(Invite {
            device_id: id.ok_or_else(|| Error::Invalid("missing device id".into()))?,
            secret: secret.ok_or_else(|| Error::Invalid("missing secret".into()))?,
            name: name.unwrap_or_else(|| "Unnamed".into()),
            addresses: addrs,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn roundtrip() {
        let i = Invite {
            device_id: DeviceId([7; 32]),
            secret: [9; 32],
            name: "Mac de João & Co".into(),
            addresses: vec!["192.168.1.20:22100".into(), "[fe80::1]:22100".into()],
        };
        let uri = i.to_uri();
        assert_eq!(Invite::parse(&uri).unwrap(), i);
    }

    #[test]
    fn rejects_bad() {
        assert!(Invite::parse("https://example.com").is_err());
        assert!(Invite::parse("inlines://pair?v=2&id=AA&s=AA").is_err());
        assert!(Invite::parse("inlines://pair?v=1&s=AAAA").is_err());
        assert!(validate_address("host").is_err());
        assert!(validate_address("host:0").is_err());
        assert!(validate_address("a b:1").is_err());
        assert!(validate_address("nas.local:22100").is_ok());
    }
}
