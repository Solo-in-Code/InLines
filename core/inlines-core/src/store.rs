// SPDX-License-Identifier: GPL-3.0-or-later
//! Durable file helpers: atomic writes and encrypted state files.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{de::DeserializeOwned, Serialize};

use crate::crypto::{random_bytes, StorageKey};
use crate::error::{Error, Result};

/// Open a new file that must not exist yet, readable only by the owner.
pub fn create_private(path: &Path) -> Result<File> {
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    Ok(o.open(path)?)
}

/// A unique temporary file name in `dir`. The name starts with a dot and
/// does not end in `.kdbx`, so it is never picked up by a scan.
pub fn temp_path(dir: &Path) -> Result<PathBuf> {
    let r: [u8; 12] = random_bytes()?;
    Ok(dir.join(format!(".inlines-{}.tmp", data_encoding::HEXLOWER.encode(&r))))
}

/// Flush directory metadata so a rename survives a power loss.
pub fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Write `data` to `path` atomically: temp file, fsync, rename, fsync dir.
pub fn atomic_write(path: &Path, data: &[u8], private: bool) -> Result<()> {
    let dir = path.parent().ok_or_else(|| Error::Invalid("path has no parent".into()))?;
    fs::create_dir_all(dir)?;
    let tmp = temp_path(dir)?;
    let res = (|| -> Result<()> {
        let mut f = if private { create_private(&tmp)? } else { File::create(&tmp)? };
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        sync_dir(dir);
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Serialize, encrypt and atomically write a state file.
pub fn write_sealed<T: Serialize>(key: &StorageKey, context: &str, path: &Path, v: &T) -> Result<()> {
    let plain = zeroize::Zeroizing::new(serde_json::to_vec(v)?);
    let sealed = key.seal(context, &plain)?;
    atomic_write(path, &sealed, true)
}

/// Read and decrypt a state file. `Ok(None)` when it does not exist.
pub fn read_sealed<T: DeserializeOwned>(key: &StorageKey, context: &str, path: &Path) -> Result<Option<T>> {
    let sealed = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let plain = key.open(context, &sealed)?;
    Ok(Some(serde_json::from_slice(&plain)?))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn sealed_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let k = StorageKey::from_raw(&StorageKey::generate_raw().unwrap()).unwrap();
        let p = d.path().join("state.bin");
        write_sealed(&k, "ctx", &p, &vec![1u32, 2, 3]).unwrap();
        let v: Vec<u32> = read_sealed(&k, "ctx", &p).unwrap().unwrap();
        assert_eq!(v, vec![1, 2, 3]);
        assert!(read_sealed::<Vec<u32>>(&k, "other", &p).is_err());
        let raw = fs::read(&p).unwrap();
        assert!(!raw.windows(3).any(|w| w == b"[1,"), "state is encrypted on disk");
    }
}
