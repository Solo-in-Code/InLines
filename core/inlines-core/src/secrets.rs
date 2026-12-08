// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform secret storage.
//!
//! The core holds exactly two long-term secrets, and it never writes either
//! of them to a plain file (Sushitrain observation L5):
//!
//! * `identity`: the 64-byte seed of the device's Ed25519 + ML-DSA-65 keys;
//! * `storage-key`: a 256-bit key that encrypts the node's configuration
//!   and indexes on disk.
//!
//! Each platform provides a [`SecretStore`] backed by its secure storage:
//! Keychain (Apple), Android Keystore, Secret Service / libsecret (Linux),
//! DPAPI / Credential Manager (Windows).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::error::{Error, Result};

pub const KEY_IDENTITY: &str = "identity";
pub const KEY_STORAGE: &str = "storage-key";

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;
    fn set(&self, key: &str, value: &[u8]) -> Result<()>;
    fn delete(&self, key: &str) -> Result<()>;
}

/// In-memory store for tests.
#[derive(Default)]
pub struct MemorySecretStore(Mutex<HashMap<String, Vec<u8>>>);

impl SecretStore for MemorySecretStore {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let m = self.0.lock().map_err(|_| Error::SecretStore("poisoned".into()))?;
        Ok(m.get(key).cloned())
    }
    fn set(&self, key: &str, value: &[u8]) -> Result<()> {
        let mut m = self.0.lock().map_err(|_| Error::SecretStore("poisoned".into()))?;
        m.insert(key.to_string(), value.to_vec());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<()> {
        let mut m = self.0.lock().map_err(|_| Error::SecretStore("poisoned".into()))?;
        m.remove(key);
        Ok(())
    }
}

/// File-based store for headless servers (the CLI). Files are created with
/// mode 0600 inside a 0700 directory. Desktop and mobile apps must use the
/// operating system's secure storage instead.
pub struct FileSecretStore {
    dir: PathBuf,
}

impl FileSecretStore {
    pub fn new(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(Self { dir })
    }

    fn path(&self, key: &str) -> Result<PathBuf> {
        if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(Error::SecretStore("invalid key name".into()));
        }
        Ok(self.dir.join(format!("{key}.secret")))
    }
}

impl SecretStore for FileSecretStore {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.path(key)?) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn set(&self, key: &str, value: &[u8]) -> Result<()> {
        let path = self.path(key)?;
        crate::store::atomic_write(&path, value, true)
    }

    fn delete(&self, key: &str) -> Result<()> {
        match std::fs::remove_file(self.path(key)?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
