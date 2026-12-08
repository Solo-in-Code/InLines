// SPDX-License-Identifier: GPL-3.0-or-later
//! Wire protocol: messages exchanged inside the authenticated TLS tunnel.
//!
//! Framing is a 4-byte big-endian length followed by a postcard-encoded
//! [`Message`]. Every frame is bounded and every field is validated before
//! it is used.

use std::fmt;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::crypto::HybridSignature;
use crate::error::{Error, Result};
use crate::version::FileRecord;

pub const PROTOCOL_VERSION: u16 = 1;
/// Largest frame accepted (index messages are split to stay below it).
pub const MAX_FRAME: usize = 4 << 20;
/// Size of a data chunk in a file transfer.
pub const CHUNK_SIZE: usize = 512 << 10;
/// Largest number of records in one index message.
pub const MAX_RECORDS_PER_MESSAGE: usize = 1000;
/// Largest number of files in one vault.
pub const MAX_FILES_PER_VAULT: usize = 10_000;
/// Largest number of vaults announced by one device.
pub const MAX_VAULTS: usize = 256;
/// Longest device or vault label.
pub const MAX_LABEL: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct VaultId(pub [u8; 16]);

impl VaultId {
    pub fn random() -> Result<Self> {
        Ok(VaultId(crate::crypto::random_bytes()?))
    }
    pub fn to_display(&self) -> String {
        data_encoding::BASE32_NOPAD.encode(&self.0)
    }
    pub fn parse(s: &str) -> Result<Self> {
        let b = data_encoding::BASE32_NOPAD
            .decode(s.trim().to_ascii_uppercase().as_bytes())
            .map_err(|_| Error::Invalid("vault id is not valid base32".into()))?;
        Ok(VaultId(b.try_into().map_err(|_| Error::Invalid("vault id has the wrong length".into()))?))
    }
}

impl fmt::Display for VaultId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_display())
    }
}
impl fmt::Debug for VaultId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VaultId({})", self.to_display())
    }
}

/// Authentication message, signed with both identity keys and bound to the
/// TLS session (see `auth.rs`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    pub body: HelloBody,
    pub signature: HybridSignature,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloBody {
    pub protocol: u16,
    pub ed25519_pk: Vec<u8>,
    pub mldsa65_pk: Vec<u8>,
    pub device_name: String,
    /// SHA-256 of the sender's own TLS certificate.
    pub cert_sha256: [u8; 32],
    /// Present only when the sender joins using an invitation.
    pub pairing_proof: Option<[u8; 32]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultAnnounce {
    pub id: VaultId,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferError {
    NotFound,
    Changed,
    TooLarge,
    Denied,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Message {
    Hello(Box<Hello>),
    /// The vaults the sender shares with the receiver.
    Vaults(Vec<VaultAnnounce>),
    /// Index records. `full` marks the first message of a complete index.
    Index {
        vault: VaultId,
        full: bool,
        records: Vec<FileRecord>,
    },
    Request {
        id: u32,
        vault: VaultId,
        name: String,
        sha256: [u8; 32],
    },
    ResponseStart {
        id: u32,
        size: u64,
    },
    ResponseError {
        id: u32,
        error: TransferError,
    },
    Chunk {
        id: u32,
        offset: u64,
        data: Vec<u8>,
    },
    Ping,
    Pong,
    Close {
        reason: String,
    },
}

pub async fn write_message<W: AsyncWrite + Unpin>(w: &mut W, msg: &Message) -> Result<()> {
    let bytes = postcard::to_stdvec(msg)?;
    if bytes.len() > MAX_FRAME {
        return Err(Error::Limit("outgoing frame too large"));
    }
    let len = u32::try_from(bytes.len()).map_err(|_| Error::Limit("frame"))?;
    w.write_all(&len.to_be_bytes()).await?;
    w.write_all(&bytes).await?;
    w.flush().await?;
    Ok(())
}

pub async fn read_message<R: AsyncRead + Unpin>(r: &mut R) -> Result<Message> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    if len == 0 || len > MAX_FRAME {
        return Err(Error::Protocol("frame length out of bounds"));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).await?;
    let msg: Message = postcard::from_bytes(&buf)?;
    validate_message(&msg)?;
    Ok(msg)
}

/// Structural limits that apply regardless of state.
fn validate_message(m: &Message) -> Result<()> {
    match m {
        Message::Hello(h) => {
            if h.body.device_name.chars().count() > MAX_LABEL {
                return Err(Error::Protocol("device name too long"));
            }
        }
        Message::Vaults(v) => {
            if v.len() > MAX_VAULTS || v.iter().any(|a| a.label.chars().count() > MAX_LABEL) {
                return Err(Error::Protocol("vault list out of bounds"));
            }
        }
        Message::Index { records, .. } => {
            if records.len() > MAX_RECORDS_PER_MESSAGE {
                return Err(Error::Protocol("too many records"));
            }
            for r in records {
                crate::names::validate(&r.name)?;
                if !r.version.is_valid() {
                    return Err(Error::Protocol("version vector too large"));
                }
            }
        }
        Message::Request { name, .. } => {
            crate::names::validate(name)?;
        }
        Message::Chunk { data, .. } if data.len() > CHUNK_SIZE => {
            return Err(Error::Protocol("chunk too large"));
        }
        Message::Close { reason } if reason.len() > 256 => {
            return Err(Error::Protocol("close reason too long"));
        }
        _ => {}
    }
    Ok(())
}

/// Remove control and bidi characters, replace path separators and clamp a
/// human-readable label. Labels come from other devices: they are display
/// text only and never contain a path separator.
pub fn sanitize_label(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_control() && !('\u{202A}'..='\u{202E}').contains(c))
        .filter(|c| !('\u{2066}'..='\u{2069}').contains(c))
        .map(|c| if matches!(c, '/' | '\\') { '-' } else { c })
        .take(MAX_LABEL)
        .collect();
    let t = cleaned.trim();
    if t.is_empty() {
        "Unnamed".to_string()
    } else {
        t.to_string()
    }
}

/// A safe single folder name derived from a label (for apps that create a
/// folder per vault). Never contains separators, never starts with a dot,
/// never a Windows device name, never empty.
pub fn safe_folder_name(label: &str) -> String {
    let mapped: String = label
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')') { c } else { '_' })
        .take(MAX_LABEL)
        .collect();
    let t = mapped.trim_matches(|c: char| c == ' ' || c == '_' || c == '.').to_string();
    let lower = t.to_lowercase();
    let reserved = ["con", "prn", "aux", "nul"].contains(&lower.as_str())
        || ((lower.starts_with("com") || lower.starts_with("lpt"))
            && lower.len() == 4
            && lower.chars().last().is_some_and(|c| c.is_ascii_digit()));
    if t.is_empty() || reserved {
        "Vault".to_string()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    #[tokio::test]
    async fn frame_roundtrip_and_limits() {
        let (mut a, mut b) = tokio::io::duplex(1 << 20);
        write_message(&mut a, &Message::Ping).await.unwrap();
        assert!(matches!(read_message(&mut b).await.unwrap(), Message::Ping));

        // Oversized length prefix is rejected without allocating.
        a.write_all(&u32::MAX.to_be_bytes()).await.unwrap();
        assert!(read_message(&mut b).await.is_err());
    }

    #[tokio::test]
    async fn rejects_traversal_in_request() {
        let (mut a, mut b) = tokio::io::duplex(1 << 16);
        let m = Message::Request {
            id: 1,
            vault: VaultId([0; 16]),
            name: "../../Documents/config.xml".into(),
            sha256: [0; 32],
        };
        // Bypass write-side checks: encode manually.
        let bytes = postcard::to_stdvec(&m).unwrap();
        a.write_all(&(bytes.len() as u32).to_be_bytes()).await.unwrap();
        a.write_all(&bytes).await.unwrap();
        assert!(read_message(&mut b).await.is_err());
    }

    #[test]
    fn folder_names_are_safe() {
        for (input, out) in [
            ("Family", "Family"),
            ("..", "Vault"),
            (".", "Vault"),
            ("../../Library", "Library"),
            ("a/b\\c", "a_b_c"),
            ("  .hidden", "hidden"),
            ("CON", "Vault"),
            ("com1", "Vault"),
            ("Contraseñas 2026", "Contraseñas 2026"),
            ("", "Vault"),
        ] {
            assert_eq!(safe_folder_name(input), out, "{input:?}");
        }
        assert!(!sanitize_label("../../etc").contains('/'));
    }

    #[test]
    fn labels() {
        assert_eq!(sanitize_label("  Phone\u{202E}\n "), "Phone");
        assert_eq!(sanitize_label(""), "Unnamed");
        assert_eq!(sanitize_label(&"x".repeat(500)).len(), MAX_LABEL);
    }
}
