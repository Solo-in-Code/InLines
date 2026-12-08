// SPDX-License-Identifier: GPL-3.0-or-later
//! Node configuration. Stored encrypted with the storage key in the app's
//! private data directory, never in a synchronized folder (observation L9).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::crypto::DeviceId;
use crate::protocol::VaultId;

pub const DEFAULT_PORT: u16 = 22100;
pub const DEFAULT_DISCOVERY_PORT: u16 = 22101;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeConfig {
    pub device_name: String,
    /// TCP port to listen on. 0 picks a random port.
    pub listen_port: u16,
    /// Whether to accept incoming connections (mobile platforms may only
    /// connect outwards).
    pub listen: bool,
    pub discovery: bool,
    pub discovery_port: u16,
    pub devices: Vec<DeviceConfig>,
    pub vaults: Vec<VaultConfig>,
    /// Number of previous versions kept per file.
    pub versions_to_keep: u32,
    pub max_file_size: u64,
    /// When a file is deleted on one device, move it to the version store
    /// on the others. When false, deletions are not propagated.
    pub propagate_deletes: bool,
}

impl Default for NodeConfig {
    fn default() -> Self {
        Self {
            device_name: "In Lines device".into(),
            listen_port: DEFAULT_PORT,
            listen: true,
            discovery: true,
            discovery_port: DEFAULT_DISCOVERY_PORT,
            devices: Vec::new(),
            vaults: Vec::new(),
            versions_to_keep: 10,
            max_file_size: 128 << 20,
            propagate_deletes: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceConfig {
    pub id: DeviceId,
    pub name: String,
    /// Known addresses ("host:port").
    pub addresses: Vec<String>,
    /// Key used to recognise this device's LAN announcements.
    pub discovery_key: Option<[u8; 32]>,
    pub paused: bool,
    pub added_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultConfig {
    pub id: VaultId,
    pub label: String,
    pub path: PathBuf,
    /// Devices this vault is shared with.
    pub devices: Vec<DeviceId>,
    pub paused: bool,
}

impl NodeConfig {
    pub fn device(&self, id: &DeviceId) -> Option<&DeviceConfig> {
        self.devices.iter().find(|d| d.id == *id)
    }
    pub fn device_mut(&mut self, id: &DeviceId) -> Option<&mut DeviceConfig> {
        self.devices.iter_mut().find(|d| d.id == *id)
    }
    pub fn vault(&self, id: &VaultId) -> Option<&VaultConfig> {
        self.vaults.iter().find(|v| v.id == *id)
    }
    pub fn vault_mut(&mut self, id: &VaultId) -> Option<&mut VaultConfig> {
        self.vaults.iter_mut().find(|v| v.id == *id)
    }
    /// Vaults shared with `device`.
    pub fn vaults_for(&self, device: &DeviceId) -> Vec<&VaultConfig> {
        self.vaults.iter().filter(|v| v.devices.contains(device)).collect()
    }
}
