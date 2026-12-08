// SPDX-License-Identifier: GPL-3.0-or-later
//! Local vault storage: scanning, verified commits, version history and
//! conflict copies. All functions here are synchronous and are run on a
//! blocking thread by the engine.
//!
//! Invariants enforced here:
//! * a file is only ever written through [`VaultFs::commit_incoming`],
//!   which verifies size, SHA-256 and KDBX structure **before** the file
//!   becomes visible, then moves it into place atomically;
//! * a local file is never replaced or deleted unless its current content
//!   is exactly the content the decision was based on (no lost edits);
//! * every replaced or deleted version is kept in the version store;
//! * symbolic links and anything that is not a regular `.kdbx` file with a
//!   valid name are ignored.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::crypto::{sha256, Sha256};
use crate::error::{Error, Result};
use crate::kdbx;
use crate::names;
use crate::store;
use crate::version::{FileRecord, VersionVector};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskStamp {
    pub size: u64,
    pub mtime_s: i64,
    pub mtime_ns: u32,
}

impl DiskStamp {
    fn of(meta: &fs::Metadata) -> Self {
        let (s, ns) = match meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()) {
            Some(d) => (d.as_secs() as i64, d.subsec_nanos()),
            None => (0, 0),
        };
        Self { size: meta.len(), mtime_s: s, mtime_ns: ns }
    }
    fn mtime_ms(&self) -> i64 {
        self.mtime_s.saturating_mul(1000) + i64::from(self.mtime_ns / 1_000_000)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalEntry {
    pub rec: FileRecord,
    pub disk: Option<DiskStamp>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalIndex {
    pub records: BTreeMap<String, LocalEntry>,
}

impl LocalIndex {
    pub fn get(&self, name: &str) -> Option<&FileRecord> {
        self.records.get(name).map(|e| &e.rec)
    }
    pub fn all(&self) -> Vec<FileRecord> {
        self.records.values().map(|e| e.rec.clone()).collect()
    }
    /// Replace the record without touching the disk stamp.
    pub fn set_record(&mut self, rec: FileRecord) {
        match self.records.get_mut(&rec.name) {
            Some(e) => e.rec = rec,
            None => {
                self.records.insert(rec.name.clone(), LocalEntry { rec, disk: None });
            }
        }
    }
}

/// What the local file is expected to be before it is replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    Absent,
    Content([u8; 32]),
}

#[derive(Debug, Default)]
pub struct ScanResult {
    pub changed: Vec<FileRecord>,
    pub dirty: bool,
}

#[derive(Debug, Clone)]
pub struct VersionInfo {
    pub file: String,
    pub name: String,
    pub saved_ms: i64,
    pub sha256_prefix: String,
    pub size: u64,
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub struct VaultFs {
    pub dir: PathBuf,
    pub versions_dir: PathBuf,
    pub max_file_size: u64,
    pub keep_versions: u32,
    /// Files modified more recently than this are left for the next scan,
    /// so a database that is still being written is never shared.
    pub settle_ms: i64,
}

impl VaultFs {
    fn read_limited(&self, path: &Path) -> Result<Vec<u8>> {
        let meta = fs::symlink_metadata(path)?;
        if !meta.file_type().is_file() {
            return Err(Error::Invalid("not a regular file".into()));
        }
        if meta.len() > self.max_file_size {
            return Err(Error::Limit("file larger than the configured maximum"));
        }
        let mut f = fs::File::open(path)?;
        let mut buf = Vec::with_capacity(meta.len() as usize);
        f.by_ref().take(self.max_file_size + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > self.max_file_size {
            return Err(Error::Limit("file larger than the configured maximum"));
        }
        Ok(buf)
    }

    fn hash_file(&self, path: &Path) -> Result<[u8; 32]> {
        let mut f = fs::File::open(path)?;
        let mut h = Sha256::default();
        let mut buf = vec![0u8; 1 << 16];
        let mut total = 0u64;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > self.max_file_size {
                return Err(Error::Limit("file larger than the configured maximum"));
            }
            h.update(buf.get(..n).unwrap_or_default());
        }
        Ok(h.finish())
    }

    /// Check the vault directory exists and is a real directory.
    pub fn check_dir(&self) -> Result<()> {
        let m = fs::symlink_metadata(&self.dir)
            .map_err(|_| Error::NotFound(format!("vault folder {}", self.dir.display())))?;
        if !m.is_dir() {
            return Err(Error::Invalid("vault path is not a directory".into()));
        }
        Ok(())
    }

    /// Compare the directory with the index and record local changes.
    pub fn scan(&self, index: &mut LocalIndex, me: u64) -> Result<ScanResult> {
        self.check_dir()?;
        let now = now_ms();
        let mut res = ScanResult::default();
        let mut seen: HashSet<String> = HashSet::new();
        let mut keys: HashSet<String> = HashSet::new();

        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else { continue };
            if names::validate(&name).is_err() {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
            if !meta.file_type().is_file() {
                continue; // symlinks, directories, devices are ignored
            }
            if !keys.insert(names::collision_key(&name)) {
                tracing::warn!("ignoring {name}: differs from another file only by case");
                continue;
            }
            seen.insert(name.clone());
            if meta.len() > self.max_file_size {
                continue;
            }
            let stamp = DiskStamp::of(&meta);
            let existing = index.records.get(&name);
            if let Some(e) = existing {
                if !e.rec.deleted && e.disk == Some(stamp) {
                    continue;
                }
            }
            if now - stamp.mtime_ms() < self.settle_ms {
                continue;
            }
            let path = names::join(&self.dir, &name)?;
            let Ok(data) = self.read_limited(&path) else { continue };
            let sha = sha256(&data);
            if let Some(e) = index.records.get_mut(&name) {
                if !e.rec.deleted && e.rec.sha256 == sha {
                    e.disk = Some(stamp);
                    res.dirty = true;
                    continue;
                }
            }
            if kdbx::validate(&data).is_err() {
                // Not a database, or one that is still being written.
                continue;
            }
            let mut version = index.get(&name).map(|r| r.version.clone()).unwrap_or_default();
            version.bump(me);
            let rec = FileRecord {
                name: name.clone(),
                size: data.len() as u64,
                sha256: sha,
                modified_ms: stamp.mtime_ms(),
                modified_by: me,
                version,
                deleted: false,
            };
            index.records.insert(name, LocalEntry { rec: rec.clone(), disk: Some(stamp) });
            res.changed.push(rec);
            res.dirty = true;
        }

        for e in index.records.values_mut() {
            if !e.rec.deleted && !seen.contains(&e.rec.name) {
                e.rec.deleted = true;
                e.rec.version.bump(me);
                e.rec.modified_by = me;
                e.rec.modified_ms = now;
                e.disk = None;
                res.changed.push(e.rec.clone());
                res.dirty = true;
            }
        }
        Ok(res)
    }

    /// Read a file for sending to a peer, checking it still has the
    /// requested content.
    pub fn read_verified(&self, name: &str, sha: &[u8; 32]) -> Result<Vec<u8>> {
        let path = names::join(&self.dir, name)?;
        let data = self.read_limited(&path)?;
        if sha256(&data) != *sha {
            return Err(Error::Integrity("file changed"));
        }
        Ok(data)
    }

    /// A temporary file inside the vault directory (same file system, so
    /// the final rename is atomic).
    pub fn new_temp(&self) -> Result<(PathBuf, fs::File)> {
        let p = store::temp_path(&self.dir)?;
        let f = store::create_private(&p)?;
        Ok((p, f))
    }

    fn check_expect(&self, path: &Path, expect: Expect) -> Result<Option<[u8; 32]>> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => match expect {
                Expect::Absent => Ok(None),
                Expect::Content(_) => Err(Error::Integrity("local file disappeared")),
            },
            Err(e) => Err(e.into()),
            Ok(m) if !m.file_type().is_file() => Err(Error::Integrity("target is not a regular file")),
            Ok(_) => {
                let cur = self.hash_file(path)?;
                match expect {
                    Expect::Content(s) if s == cur => Ok(Some(cur)),
                    _ => Err(Error::Integrity("local file changed; will re-evaluate")),
                }
            }
        }
    }

    /// Verify a received temp file and move it into place as `rec.name`.
    pub fn commit_incoming(
        &self,
        index: &mut LocalIndex,
        tmp: &Path,
        rec: FileRecord,
        expect: Expect,
    ) -> Result<()> {
        let res = (|| -> Result<()> {
            let data = self.read_limited(tmp)?;
            if data.len() as u64 != rec.size {
                return Err(Error::Integrity("size mismatch"));
            }
            if sha256(&data) != rec.sha256 {
                return Err(Error::Integrity("SHA-256 mismatch"));
            }
            kdbx::validate(&data)?;
            let target = names::join(&self.dir, &rec.name)?;
            if let Some(cur) = self.check_expect(&target, expect)? {
                self.save_version(&target, &rec.name, &cur)?;
            }
            fs::rename(tmp, &target)?;
            store::sync_dir(&self.dir);
            let stamp = DiskStamp::of(&fs::symlink_metadata(&target)?);
            index.records.insert(rec.name.clone(), LocalEntry { rec, disk: Some(stamp) });
            Ok(())
        })();
        if res.is_err() {
            let _ = fs::remove_file(tmp);
        }
        res
    }

    /// Delete a local file (moving it to the version store) because a peer
    /// deleted it.
    pub fn delete_local(
        &self,
        index: &mut LocalIndex,
        tombstone: FileRecord,
        expect_sha: [u8; 32],
    ) -> Result<()> {
        let path = names::join(&self.dir, &tombstone.name)?;
        if self.check_expect(&path, Expect::Content(expect_sha))?.is_some() {
            self.save_version(&path, &tombstone.name, &expect_sha)?;
            fs::remove_file(&path)?;
            store::sync_dir(&self.dir);
        }
        index.records.insert(tombstone.name.clone(), LocalEntry { rec: tombstone, disk: None });
        Ok(())
    }

    /// Copy a local file to a new name (used for conflict copies).
    pub fn copy_local(
        &self,
        index: &mut LocalIndex,
        src: &str,
        src_sha: [u8; 32],
        dst: &str,
        me: u64,
    ) -> Result<FileRecord> {
        let data = self.read_verified(src, &src_sha)?;
        let dst_path = names::join(&self.dir, dst)?;
        if fs::symlink_metadata(&dst_path).is_ok() {
            if self.hash_file(&dst_path)? == src_sha {
                if let Some(r) = index.get(dst) {
                    return Ok(r.clone());
                }
            } else {
                return Err(Error::Integrity("conflict copy name already in use"));
            }
        }
        let (tmp, mut f) = self.new_temp()?;
        let res = (|| -> Result<()> {
            std::io::Write::write_all(&mut f, &data)?;
            f.sync_all()?;
            fs::rename(&tmp, &dst_path)?;
            store::sync_dir(&self.dir);
            Ok(())
        })();
        if let Err(e) = res {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        let mut version = index.get(dst).map(|r| r.version.clone()).unwrap_or_default();
        version.bump(me);
        let stamp = DiskStamp::of(&fs::symlink_metadata(&dst_path)?);
        let rec = FileRecord {
            name: dst.to_string(),
            size: data.len() as u64,
            sha256: src_sha,
            modified_ms: now_ms(),
            modified_by: me,
            version,
            deleted: false,
        };
        index.records.insert(dst.to_string(), LocalEntry { rec: rec.clone(), disk: Some(stamp) });
        Ok(rec)
    }

    // -- version store ------------------------------------------------------

    fn save_version(&self, path: &Path, name: &str, sha: &[u8; 32]) -> Result<()> {
        fs::create_dir_all(&self.versions_dir)?;
        let file = format!(
            "{name}~{}~{}",
            now_ms(),
            data_encoding::HEXLOWER.encode(sha.get(..4).unwrap_or_default())
        );
        let dst = self.versions_dir.join(&file);
        let data = self.read_limited(path)?;
        store::atomic_write(&dst, &data, true)?;
        self.prune_versions(name)?;
        Ok(())
    }

    fn prune_versions(&self, name: &str) -> Result<()> {
        let mut v = self.list_versions(name)?;
        v.sort_by_key(|x| std::cmp::Reverse(x.saved_ms));
        for old in v.into_iter().skip(self.keep_versions as usize) {
            let _ = fs::remove_file(self.versions_dir.join(&old.file));
        }
        Ok(())
    }

    pub fn list_versions(&self, name: &str) -> Result<Vec<VersionInfo>> {
        let mut out = Vec::new();
        let rd = match fs::read_dir(&self.versions_dir) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(e.into()),
        };
        for e in rd {
            let e = e?;
            let Ok(file) = e.file_name().into_string() else { continue };
            let mut parts = file.rsplitn(3, '~');
            let (Some(sha), Some(ms), Some(n)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            if n != name {
                continue;
            }
            let Ok(saved_ms) = ms.parse::<i64>() else { continue };
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(VersionInfo {
                file: file.clone(),
                name: n.to_string(),
                saved_ms,
                sha256_prefix: sha.to_string(),
                size,
            });
        }
        out.sort_by_key(|x| std::cmp::Reverse(x.saved_ms));
        Ok(out)
    }

    /// Put an old version back in place. The change is then picked up by
    /// the next scan as a normal local edit and synchronized.
    pub fn restore_version(&self, version_file: &str) -> Result<String> {
        if version_file.contains(['/', '\\']) || version_file.starts_with('.') {
            return Err(Error::InvalidName("bad version file name"));
        }
        let mut parts = version_file.rsplitn(3, '~');
        let name = match (parts.next(), parts.next(), parts.next()) {
            (Some(_), Some(_), Some(n)) => n.to_string(),
            _ => return Err(Error::InvalidName("bad version file name")),
        };
        let src = self.versions_dir.join(version_file);
        let data = self.read_limited(&src)?;
        kdbx::validate(&data)?;
        let target = names::join(&self.dir, &name)?;
        if fs::symlink_metadata(&target).is_ok() {
            let cur = self.hash_file(&target)?;
            self.save_version(&target, &name, &cur)?;
        }
        store::atomic_write(&target, &data, false)?;
        Ok(name)
    }
}

/// Deterministic conflict-copy name, identical on every device.
pub fn conflict_name(name: &str, loser: u64, sha: &[u8; 32]) -> Result<String> {
    let lower = name.to_lowercase();
    let stem_len = if lower.ends_with(".kdbx") { name.len() - 5 } else { name.len() };
    let stem = name.get(..stem_len).unwrap_or(name);
    let suffix = format!(
        " (conflict {:08x} {})",
        (loser >> 32) as u32,
        data_encoding::HEXLOWER.encode(sha.get(..4).unwrap_or_default())
    );
    let budget = names::MAX_NAME_BYTES - suffix.len() - 5;
    let mut s = String::new();
    for c in stem.chars() {
        if s.len() + c.len_utf8() > budget {
            break;
        }
        s.push(c);
    }
    let s = s.trim_end_matches([' ', '.']).to_string();
    let out = format!("{s}{suffix}.kdbx");
    names::validate(&out)?;
    Ok(out)
}

/// The decision taken for one remote record.
#[derive(Debug, Clone)]
pub enum Action {
    Nothing,
    /// Update the local index only (tombstones, merged version vectors).
    Adopt(FileRecord),
    /// Download `remote`'s content and store it under `store.name`.
    Fetch {
        store: FileRecord,
        expect: Expect,
    },
    /// Delete the local file because the peer deleted it.
    Delete {
        tombstone: FileRecord,
        expect_sha: [u8; 32],
    },
    /// Conflict, remote keeps the name: copy local content to a conflict
    /// name, then fetch remote content into the original name.
    LocalLoses {
        conflict: String,
        local_sha: [u8; 32],
        store: FileRecord,
    },
    /// Conflict, local keeps the name: fetch remote content into a conflict
    /// name and merge the version vectors of the original.
    RemoteLoses {
        conflict: FileRecord,
        keep: FileRecord,
    },
}

/// Decide what to do with one record from a peer. Pure function.
pub fn decide(local: Option<&FileRecord>, remote: &FileRecord, propagate_deletes: bool) -> Result<Action> {
    use crate::version::Relation::*;
    let Some(l) = local else {
        return Ok(if remote.deleted {
            Action::Adopt(remote.clone())
        } else {
            Action::Fetch { store: remote.clone(), expect: Expect::Absent }
        });
    };
    Ok(match remote.version.compare(&l.version) {
        Equal | Less => Action::Nothing,
        Greater => {
            if remote.deleted {
                if l.deleted {
                    Action::Adopt(remote.clone())
                } else if propagate_deletes {
                    Action::Delete { tombstone: remote.clone(), expect_sha: l.sha256 }
                } else {
                    Action::Nothing
                }
            } else if !l.deleted && l.sha256 == remote.sha256 {
                Action::Adopt(remote.clone())
            } else {
                let expect = if l.deleted { Expect::Absent } else { Expect::Content(l.sha256) };
                Action::Fetch { store: remote.clone(), expect }
            }
        }
        Concurrent => {
            let merged: VersionVector = l.version.merge(&remote.version);
            let winner_is_remote = remote.conflict_rank() > l.conflict_rank();
            let mut keep = if winner_is_remote { remote.clone() } else { l.clone() };
            keep.version = merged;
            match (l.deleted, remote.deleted) {
                (true, true) => Action::Adopt(keep),
                (false, false) if l.sha256 == remote.sha256 => Action::Adopt(keep),
                (true, false) => Action::Fetch { store: keep, expect: Expect::Absent },
                (false, true) => Action::Adopt(keep),
                (false, false) => {
                    if winner_is_remote {
                        Action::LocalLoses {
                            conflict: conflict_name(&l.name, l.modified_by, &l.sha256)?,
                            local_sha: l.sha256,
                            store: keep,
                        }
                    } else {
                        let conflict = FileRecord {
                            name: conflict_name(&remote.name, remote.modified_by, &remote.sha256)?,
                            version: VersionVector::default(),
                            ..remote.clone()
                        };
                        Action::RemoteLoses { conflict, keep }
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    fn fs_for(dir: &Path, versions: &Path) -> VaultFs {
        VaultFs {
            dir: dir.to_path_buf(),
            versions_dir: versions.to_path_buf(),
            max_file_size: 1 << 20,
            keep_versions: 3,
            settle_ms: 0,
        }
    }

    #[test]
    fn scan_detects_add_change_delete_and_ignores_junk() {
        let d = tempfile::tempdir().unwrap();
        let v = tempfile::tempdir().unwrap();
        let vf = fs_for(d.path(), v.path());
        let mut idx = LocalIndex::default();

        fs::write(d.path().join("a.kdbx"), kdbx::synthetic_kdbx4(b"one")).unwrap();
        fs::write(d.path().join("notes.txt"), b"x").unwrap();
        fs::write(d.path().join("garbage.kdbx"), b"not a database").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", d.path().join("link.kdbx")).unwrap();

        let r = vf.scan(&mut idx, 1).unwrap();
        assert_eq!(r.changed.len(), 1);
        assert_eq!(r.changed[0].name, "a.kdbx");
        assert_eq!(idx.records.len(), 1);

        assert!(vf.scan(&mut idx, 1).unwrap().changed.is_empty(), "stable");

        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(d.path().join("a.kdbx"), kdbx::synthetic_kdbx4(b"two")).unwrap();
        let r = vf.scan(&mut idx, 1).unwrap();
        assert_eq!(r.changed.len(), 1);
        assert_eq!(r.changed[0].version.0[&1], 2);

        fs::remove_file(d.path().join("a.kdbx")).unwrap();
        let r = vf.scan(&mut idx, 1).unwrap();
        assert!(r.changed[0].deleted);
    }

    #[test]
    fn commit_verifies_everything() {
        let d = tempfile::tempdir().unwrap();
        let v = tempfile::tempdir().unwrap();
        let vf = fs_for(d.path(), v.path());
        let mut idx = LocalIndex::default();
        let good = kdbx::synthetic_kdbx4(b"payload");
        let rec = FileRecord {
            name: "x.kdbx".into(),
            size: good.len() as u64,
            sha256: sha256(&good),
            modified_ms: 0,
            modified_by: 2,
            version: VersionVector::default(),
            deleted: false,
        };

        // Wrong content: rejected, temp removed, nothing written.
        let (tmp, _) = vf.new_temp().unwrap();
        fs::write(&tmp, kdbx::synthetic_kdbx4(b"other")).unwrap();
        assert!(vf.commit_incoming(&mut idx, &tmp, rec.clone(), Expect::Absent).is_err());
        assert!(!tmp.exists());
        assert!(!d.path().join("x.kdbx").exists());

        // Correct content.
        let (tmp, _) = vf.new_temp().unwrap();
        fs::write(&tmp, &good).unwrap();
        vf.commit_incoming(&mut idx, &tmp, rec.clone(), Expect::Absent).unwrap();
        assert_eq!(fs::read(d.path().join("x.kdbx")).unwrap(), good);

        // Expectation mismatch: local file is not what we decided on.
        let (tmp, _) = vf.new_temp().unwrap();
        fs::write(&tmp, &good).unwrap();
        assert!(vf.commit_incoming(&mut idx, &tmp, rec.clone(), Expect::Content([0; 32])).is_err());

        // Valid replace keeps the old version.
        let newer = kdbx::synthetic_kdbx4(b"newer");
        let rec2 = FileRecord { size: newer.len() as u64, sha256: sha256(&newer), ..rec.clone() };
        let (tmp, _) = vf.new_temp().unwrap();
        fs::write(&tmp, &newer).unwrap();
        vf.commit_incoming(&mut idx, &tmp, rec2, Expect::Content(rec.sha256)).unwrap();
        let versions = vf.list_versions("x.kdbx").unwrap();
        assert_eq!(versions.len(), 1);
        let restored = vf.restore_version(&versions[0].file).unwrap();
        assert_eq!(restored, "x.kdbx");
        assert_eq!(fs::read(d.path().join("x.kdbx")).unwrap(), good);
    }

    #[test]
    fn conflict_names_are_valid_and_deterministic() {
        let sha = [0xAB; 32];
        let a = conflict_name("Passwords.kdbx", 0x1122_3344_5566_7788, &sha).unwrap();
        assert_eq!(a, "Passwords (conflict 11223344 abababab).kdbx");
        let long = format!("{}.kdbx", "é".repeat(95));
        let c = conflict_name(&long, 1, &sha).unwrap();
        assert!(c.len() <= names::MAX_NAME_BYTES);
    }

    fn rec(name: &str, sha: u8, vv: &[(u64, u64)], by: u64, ms: i64, deleted: bool) -> FileRecord {
        FileRecord {
            name: name.into(),
            size: 10,
            sha256: [sha; 32],
            modified_ms: ms,
            modified_by: by,
            version: VersionVector(vv.iter().copied().collect()),
            deleted,
        }
    }

    #[test]
    fn decide_matrix() {
        let l = rec("a.kdbx", 1, &[(1, 1)], 1, 10, false);
        // newer remote
        let r = rec("a.kdbx", 2, &[(1, 1), (2, 1)], 2, 20, false);
        assert!(matches!(
            decide(Some(&l), &r, true).unwrap(),
            Action::Fetch { expect: Expect::Content(_), .. }
        ));
        // older remote
        assert!(matches!(decide(Some(&r), &l, true).unwrap(), Action::Nothing));
        // remote deletion
        let del = rec("a.kdbx", 1, &[(1, 1), (2, 1)], 2, 20, true);
        assert!(matches!(decide(Some(&l), &del, true).unwrap(), Action::Delete { .. }));
        assert!(matches!(decide(Some(&l), &del, false).unwrap(), Action::Nothing));
        // conflict: both sides reach the same outcome
        let la = rec("a.kdbx", 3, &[(1, 2)], 1, 30, false);
        let rb = rec("a.kdbx", 4, &[(1, 1), (2, 1)], 2, 40, false);
        let on_a = decide(Some(&la), &rb, true).unwrap();
        let on_b = decide(Some(&rb), &la, true).unwrap();
        match (on_a, on_b) {
            (
                Action::LocalLoses { conflict: c1, store: s1, .. },
                Action::RemoteLoses { conflict: c2, keep: k2 },
            ) => {
                assert_eq!(c1, c2.name, "same conflict file name on both devices");
                assert_eq!(s1.sha256, k2.sha256, "same winner content");
                assert_eq!(s1.version, k2.version, "same merged version");
            }
            other => panic!("unexpected {other:?}"),
        }
        // conflict: edit beats delete
        let ld = rec("a.kdbx", 3, &[(1, 2)], 1, 99, true);
        assert!(matches!(
            decide(Some(&ld), &rb, true).unwrap(),
            Action::Fetch { expect: Expect::Absent, .. }
        ));
        assert!(matches!(decide(Some(&rb), &ld, true).unwrap(), Action::Adopt(_)));
    }
}
