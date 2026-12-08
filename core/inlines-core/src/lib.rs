// SPDX-License-Identifier: GPL-3.0-or-later
//! # In Lines core
//!
//! Peer-to-peer synchronization of KeePass (KDBX) databases between your
//! own devices, with post-quantum protection:
//!
//! * transport: TLS 1.3 restricted to the X25519MLKEM768 hybrid key
//!   exchange (ML-KEM-768, FIPS 203) and 256-bit AEADs;
//! * identity: hybrid Ed25519 + ML-DSA-65 (FIPS 204) signatures, bound to
//!   each TLS session;
//! * integrity: every received file is verified against its SHA-256 and its
//!   KDBX structure before it can replace anything;
//! * storage: atomic writes, version history, deterministic conflict copies,
//!   encrypted local state, secrets only in the platform's secure storage.
//!
//! See `docs/ARCHITECTURE.md` and `docs/THREAT_MODEL.md` in the repository.

pub mod auth;
pub mod config;
pub mod crypto;
pub mod discovery;
pub mod error;
pub mod invite;
pub mod kdbx;
pub mod names;
pub mod node;
pub mod protocol;
pub mod secrets;
pub mod store;
pub mod tls;
pub mod vault;
pub mod version;

pub use crypto::DeviceId;
pub use error::{Error, Result};
pub use node::{DeviceInfo, Event, EventSink, FileInfo, Node, NodeOptions, OfferInfo, Settings, VaultInfo};
pub use protocol::VaultId;
pub use secrets::{FileSecretStore, MemorySecretStore, SecretStore};
pub use vault::VersionInfo;

/// Version of the core library.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
