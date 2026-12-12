// SPDX-License-Identifier: GPL-3.0-or-later
//! UniFFI bindings for the InLines core.
//!
//! Generated bindings:
//! * Swift (iOS, macOS)  — `apple/Shared/Generated/`
//! * Kotlin (Android)    — `android/app/src/main/java/app/inlines/core/`
//! * C# (Windows)        — generated with `uniffi-bindgen-cs`
//!
//! All methods are synchronous and may block briefly (they wait for the
//! node's internal locks); call them from a background thread/queue.

use std::path::PathBuf;
use std::sync::Arc;

use inlines_core::node::{Event, EventSink, NodeOptions, Settings};
use inlines_core::{DeviceId, Node, SecretStore, VaultId};

uniffi::setup_scaffolding!();

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum InLinesError {
    #[error("{reason}")]
    Failed { reason: String },
    #[error("{reason}")]
    InvalidInput { reason: String },
    #[error("{reason}")]
    NotFound { reason: String },
    #[error("{reason}")]
    Security { reason: String },
}

impl From<inlines_core::Error> for InLinesError {
    fn from(e: inlines_core::Error) -> Self {
        use inlines_core::Error as E;
        let reason = e.to_string();
        match e {
            E::Invalid(_) | E::InvalidName(_) => InLinesError::InvalidInput { reason },
            E::NotFound(_) => InLinesError::NotFound { reason },
            E::Auth(_) | E::Integrity(_) | E::NotKdbx(_) | E::Crypto => InLinesError::Security { reason },
            _ => InLinesError::Failed { reason },
        }
    }
}

type R<T> = Result<T, InLinesError>;

fn device(s: &str) -> R<DeviceId> {
    Ok(DeviceId::parse(s)?)
}
fn vault(s: &str) -> R<VaultId> {
    Ok(VaultId::parse(s)?)
}

// ---------------------------------------------------------------------------
// Callbacks implemented by each platform
// ---------------------------------------------------------------------------

/// Secure storage provided by the platform (Keychain, Android Keystore,
/// libsecret, Windows Credential Manager/DPAPI).
#[uniffi::export(callback_interface)]
pub trait PlatformSecretStore: Send + Sync {
    fn get(&self, key: String) -> Option<Vec<u8>>;
    fn set(&self, key: String, value: Vec<u8>) -> bool;
    fn delete(&self, key: String) -> bool;
}

#[uniffi::export(callback_interface)]
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: NodeEvent);
}

struct SecretAdapter(Box<dyn PlatformSecretStore>);

impl SecretStore for SecretAdapter {
    fn get(&self, key: &str) -> inlines_core::Result<Option<Vec<u8>>> {
        Ok(self.0.get(key.to_string()))
    }
    fn set(&self, key: &str, value: &[u8]) -> inlines_core::Result<()> {
        if self.0.set(key.to_string(), value.to_vec()) {
            Ok(())
        } else {
            Err(inlines_core::Error::SecretStore(format!("could not store {key}")))
        }
    }
    fn delete(&self, key: &str) -> inlines_core::Result<()> {
        if self.0.delete(key.to_string()) {
            Ok(())
        } else {
            Err(inlines_core::Error::SecretStore(format!("could not delete {key}")))
        }
    }
}

struct EventAdapter(Box<dyn EventListener>);

impl EventSink for EventAdapter {
    fn on_event(&self, e: Event) {
        let ev = match e {
            Event::StateChanged => NodeEvent::StateChanged,
            Event::DeviceConnected { device, name } => {
                NodeEvent::DeviceConnected { device_id: device.to_display(), name }
            }
            Event::DeviceDisconnected { device } => {
                NodeEvent::DeviceDisconnected { device_id: device.to_display() }
            }
            Event::DevicePaired { device, name } => {
                NodeEvent::DevicePaired { device_id: device.to_display(), name }
            }
            Event::VaultOffered { device, vault, label } => NodeEvent::VaultOffered {
                device_id: device.to_display(),
                vault_id: vault.to_display(),
                label,
            },
            Event::FileUpdated { vault, name } => {
                NodeEvent::FileUpdated { vault_id: vault.to_display(), name }
            }
            Event::FileDeleted { vault, name } => {
                NodeEvent::FileDeleted { vault_id: vault.to_display(), name }
            }
            Event::ConflictCreated { vault, name, conflict_name } => {
                NodeEvent::ConflictCreated { vault_id: vault.to_display(), name, conflict_name }
            }
            Event::Error { context, message } => NodeEvent::Error { context, message },
        };
        self.0.on_event(ev);
    }
}

// ---------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, uniffi::Enum)]
pub enum NodeEvent {
    StateChanged,
    DeviceConnected { device_id: String, name: String },
    DeviceDisconnected { device_id: String },
    DevicePaired { device_id: String, name: String },
    VaultOffered { device_id: String, vault_id: String, label: String },
    FileUpdated { vault_id: String, name: String },
    FileDeleted { vault_id: String, name: String },
    ConflictCreated { vault_id: String, name: String, conflict_name: String },
    Error { context: String, message: String },
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Device {
    pub id: String,
    pub short_id: String,
    pub name: String,
    pub connected: bool,
    pub paused: bool,
    pub addresses: Vec<String>,
    pub current_address: Option<String>,
    /// Why the last connection attempts failed (None while connected).
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Vault {
    pub id: String,
    pub label: String,
    pub path: String,
    pub device_ids: Vec<String>,
    pub paused: bool,
    pub file_count: u32,
    pub last_error: Option<String>,
    pub last_sync_ms: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct VaultFile {
    pub name: String,
    pub size: u64,
    pub sha256_prefix: String,
    pub modified_ms: i64,
    pub modified_here: bool,
    pub deleted: bool,
    pub peers_in_sync: u32,
    pub peers_connected: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FileVersion {
    pub file: String,
    pub name: String,
    pub saved_ms: i64,
    pub sha256_prefix: String,
    pub size: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct VaultOffer {
    pub device_id: String,
    pub device_name: String,
    pub vault_id: String,
    pub label: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct InvitePreview {
    pub device_id: String,
    pub short_id: String,
    pub name: String,
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NodeSettings {
    pub listen: bool,
    pub listen_port: u16,
    pub discovery: bool,
    pub versions_to_keep: u32,
    pub propagate_deletes: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SecurityInfo {
    pub key_exchange: String,
    pub signatures: String,
    pub ciphers: String,
    pub at_rest: String,
    pub core_version: String,
}

// ---------------------------------------------------------------------------
// Free functions
// ---------------------------------------------------------------------------

#[uniffi::export]
pub fn core_version() -> String {
    inlines_core::VERSION.to_string()
}

/// Parse an invitation without acting on it, to show the user who they are
/// about to pair with.
#[uniffi::export]
pub fn preview_invite(uri: String) -> R<InvitePreview> {
    let i = inlines_core::invite::Invite::parse(&uri)?;
    Ok(InvitePreview {
        device_id: i.device_id.to_display(),
        short_id: i.device_id.short_display(),
        name: i.name,
        addresses: i.addresses,
    })
}

/// A safe folder name for a vault label (labels may come from other devices).
#[uniffi::export]
pub fn safe_folder_name(label: String) -> String {
    inlines_core::protocol::safe_folder_name(&label)
}

#[uniffi::export]
pub fn security_info() -> SecurityInfo {
    SecurityInfo {
        key_exchange: inlines_core::protection::KEY_EXCHANGE.into(),
        signatures: inlines_core::protection::SIGNATURES.into(),
        ciphers: inlines_core::protection::CIPHERS.into(),
        at_rest: inlines_core::protection::AT_REST.into(),
        core_version: inlines_core::VERSION.into(),
    }
}

// ---------------------------------------------------------------------------
// Node object
// ---------------------------------------------------------------------------

#[derive(uniffi::Object)]
pub struct InLinesNode {
    rt: tokio::runtime::Runtime,
    node: Node,
}

#[uniffi::export]
impl InLinesNode {
    /// Open the node. `data_dir` must be the app's private storage.
    #[uniffi::constructor]
    pub fn new(
        data_dir: String,
        device_name: String,
        secrets: Box<dyn PlatformSecretStore>,
        listener: Box<dyn EventListener>,
    ) -> R<Arc<Self>> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("inlines")
            .enable_all()
            .build()
            .map_err(|e| InLinesError::Failed { reason: e.to_string() })?;
        let node = Node::open(
            PathBuf::from(data_dir),
            Arc::new(SecretAdapter(secrets)),
            Arc::new(EventAdapter(listener)),
            &device_name,
            NodeOptions::default(),
        )?;
        Ok(Arc::new(Self { rt, node }))
    }

    pub fn start(&self) -> R<Option<u16>> {
        Ok(self.rt.block_on(self.node.start())?)
    }

    pub fn stop(&self) {
        self.rt.block_on(self.node.stop());
    }

    pub fn is_running(&self) -> bool {
        self.rt.block_on(self.node.is_running())
    }

    pub fn listening_port(&self) -> Option<u16> {
        self.rt.block_on(self.node.listening_port())
    }

    pub fn device_id(&self) -> String {
        self.node.device_id().to_display()
    }

    pub fn short_device_id(&self) -> String {
        self.node.device_id().short_display()
    }

    pub fn device_name(&self) -> String {
        self.rt.block_on(self.node.device_name())
    }

    pub fn set_device_name(&self, name: String) -> R<()> {
        Ok(self.rt.block_on(self.node.set_device_name(&name))?)
    }

    pub fn settings(&self) -> NodeSettings {
        let s = self.rt.block_on(self.node.settings());
        NodeSettings {
            listen: s.listen,
            listen_port: s.listen_port,
            discovery: s.discovery,
            versions_to_keep: s.versions_to_keep,
            propagate_deletes: s.propagate_deletes,
        }
    }

    pub fn set_settings(&self, s: NodeSettings) -> R<()> {
        Ok(self.rt.block_on(self.node.set_settings(Settings {
            listen: s.listen,
            listen_port: s.listen_port,
            discovery: s.discovery,
            versions_to_keep: s.versions_to_keep,
            propagate_deletes: s.propagate_deletes,
        }))?)
    }

    pub fn create_invite(&self, extra_addresses: Vec<String>) -> R<String> {
        Ok(self.rt.block_on(self.node.create_invite(extra_addresses))?)
    }

    pub fn accept_invite(&self, uri: String) -> R<String> {
        Ok(self.rt.block_on(self.node.accept_invite(&uri))?.to_display())
    }

    pub fn devices(&self) -> Vec<Device> {
        self.rt
            .block_on(self.node.devices())
            .into_iter()
            .map(|d| Device {
                id: d.id.to_display(),
                short_id: d.id.short_display(),
                name: d.name,
                connected: d.connected,
                paused: d.paused,
                addresses: d.addresses,
                current_address: d.current_address,
                last_error: d.last_error,
            })
            .collect()
    }

    pub fn remove_device(&self, device_id: String) -> R<()> {
        let d = device(&device_id)?;
        Ok(self.rt.block_on(self.node.remove_device(&d))?)
    }

    pub fn set_device_paused(&self, device_id: String, paused: bool) -> R<()> {
        let d = device(&device_id)?;
        Ok(self.rt.block_on(self.node.set_device_paused(&d, paused))?)
    }

    pub fn set_device_addresses(&self, device_id: String, addresses: Vec<String>) -> R<()> {
        let d = device(&device_id)?;
        Ok(self.rt.block_on(self.node.set_device_addresses(&d, addresses))?)
    }

    /// Addresses ("ip:port") at which other devices can reach this one.
    pub fn local_addresses(&self) -> Vec<String> {
        self.rt.block_on(self.node.local_addresses())
    }

    pub fn hint_address(&self, address: String) -> R<()> {
        Ok(self.rt.block_on(self.node.hint_address(&address))?)
    }

    pub fn add_vault(&self, label: String, path: String) -> R<String> {
        Ok(self.rt.block_on(self.node.add_vault(&label, &PathBuf::from(path)))?.to_display())
    }

    /// Point a vault at another folder after its files were moved there.
    pub fn relocate_vault(&self, vault_id: String, path: String) -> R<()> {
        let v = vault(&vault_id)?;
        Ok(self.rt.block_on(self.node.relocate_vault(&v, &PathBuf::from(path)))?)
    }

    pub fn remove_vault(&self, vault_id: String) -> R<()> {
        let v = vault(&vault_id)?;
        Ok(self.rt.block_on(self.node.remove_vault(&v))?)
    }

    pub fn set_vault_paused(&self, vault_id: String, paused: bool) -> R<()> {
        let v = vault(&vault_id)?;
        Ok(self.rt.block_on(self.node.set_vault_paused(&v, paused))?)
    }

    pub fn share_vault(&self, vault_id: String, device_id: String) -> R<()> {
        let (v, d) = (vault(&vault_id)?, device(&device_id)?);
        Ok(self.rt.block_on(self.node.share_vault(&v, &d))?)
    }

    pub fn unshare_vault(&self, vault_id: String, device_id: String) -> R<()> {
        let (v, d) = (vault(&vault_id)?, device(&device_id)?);
        Ok(self.rt.block_on(self.node.unshare_vault(&v, &d))?)
    }

    pub fn pending_offers(&self) -> Vec<VaultOffer> {
        self.rt
            .block_on(self.node.pending_offers())
            .into_iter()
            .map(|o| VaultOffer {
                device_id: o.device.to_display(),
                device_name: o.device_name,
                vault_id: o.vault.to_display(),
                label: o.label,
            })
            .collect()
    }

    pub fn accept_offer(&self, device_id: String, vault_id: String, path: String) -> R<()> {
        let (d, v) = (device(&device_id)?, vault(&vault_id)?);
        Ok(self.rt.block_on(self.node.accept_offer(&d, &v, &PathBuf::from(path)))?)
    }

    pub fn dismiss_offer(&self, device_id: String, vault_id: String) -> R<()> {
        let (d, v) = (device(&device_id)?, vault(&vault_id)?);
        self.rt.block_on(self.node.dismiss_offer(&d, &v));
        Ok(())
    }

    pub fn vaults(&self) -> Vec<Vault> {
        self.rt
            .block_on(self.node.vaults())
            .into_iter()
            .map(|v| Vault {
                id: v.id.to_display(),
                label: v.label,
                path: v.path.to_string_lossy().into_owned(),
                device_ids: v.devices.iter().map(|d| d.to_display()).collect(),
                paused: v.paused,
                file_count: v.file_count,
                last_error: v.last_error,
                last_sync_ms: v.last_sync_ms,
            })
            .collect()
    }

    pub fn files(&self, vault_id: String) -> R<Vec<VaultFile>> {
        let v = vault(&vault_id)?;
        Ok(self
            .rt
            .block_on(self.node.files(&v))?
            .into_iter()
            .map(|f| VaultFile {
                name: f.name,
                size: f.size,
                sha256_prefix: f.sha256_prefix,
                modified_ms: f.modified_ms,
                modified_here: f.modified_here,
                deleted: f.deleted,
                peers_in_sync: f.peers_in_sync,
                peers_connected: f.peers_connected,
            })
            .collect())
    }

    pub fn versions(&self, vault_id: String, name: String) -> R<Vec<FileVersion>> {
        let v = vault(&vault_id)?;
        Ok(self
            .rt
            .block_on(self.node.versions(&v, &name))?
            .into_iter()
            .map(|x| FileVersion {
                file: x.file,
                name: x.name,
                saved_ms: x.saved_ms,
                sha256_prefix: x.sha256_prefix,
                size: x.size,
            })
            .collect())
    }

    pub fn restore_version(&self, vault_id: String, version_file: String) -> R<()> {
        let v = vault(&vault_id)?;
        Ok(self.rt.block_on(self.node.restore_version(&v, &version_file))?)
    }

    pub fn rescan(&self) {
        self.node.rescan();
    }

    /// One full synchronization pass (for mobile background tasks).
    pub fn sync_now(&self) {
        self.rt.block_on(self.node.sync_now());
    }
}
