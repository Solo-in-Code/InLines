// SPDX-License-Identifier: GPL-3.0-or-later
//! Version vectors and file records.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Maximum number of devices tracked in one version vector.
pub const MAX_VECTOR_ENTRIES: usize = 64;

/// How two versions relate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Equal,
    /// The left side is newer and includes the right side.
    Greater,
    /// The right side is newer and includes the left side.
    Less,
    /// Both were changed independently: a conflict.
    Concurrent,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionVector(pub BTreeMap<u64, u64>);

impl VersionVector {
    pub fn bump(&mut self, device: u64) {
        let c = self.0.entry(device).or_insert(0);
        *c = c.saturating_add(1);
    }

    pub fn merge(&self, other: &Self) -> Self {
        let mut out = self.0.clone();
        for (k, v) in &other.0 {
            let e = out.entry(*k).or_insert(0);
            *e = (*e).max(*v);
        }
        VersionVector(out)
    }

    pub fn compare(&self, other: &Self) -> Relation {
        let mut greater = false;
        let mut less = false;
        let keys = self.0.keys().chain(other.0.keys());
        for k in keys {
            let a = self.0.get(k).copied().unwrap_or(0);
            let b = other.0.get(k).copied().unwrap_or(0);
            match a.cmp(&b) {
                Ordering::Greater => greater = true,
                Ordering::Less => less = true,
                Ordering::Equal => {}
            }
        }
        match (greater, less) {
            (false, false) => Relation::Equal,
            (true, false) => Relation::Greater,
            (false, true) => Relation::Less,
            (true, true) => Relation::Concurrent,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.0.len() <= MAX_VECTOR_ENTRIES
    }
}

/// One file in a vault, as known to the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    pub name: String,
    pub size: u64,
    pub sha256: [u8; 32],
    /// Modification time in milliseconds since the Unix epoch. Used only to
    /// pick a deterministic winner in a conflict and for display.
    pub modified_ms: i64,
    /// Short ID of the device that made this version.
    pub modified_by: u64,
    pub version: VersionVector,
    pub deleted: bool,
}

impl FileRecord {
    /// Deterministic ordering used to pick which side of a conflict keeps
    /// the original name. Both devices compute the same answer.
    pub fn conflict_rank(&self) -> (bool, i64, u64, [u8; 32]) {
        // A live file always beats a deletion.
        (!self.deleted, self.modified_ms, self.modified_by, self.sha256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare() {
        let mut a = VersionVector::default();
        let mut b = VersionVector::default();
        assert_eq!(a.compare(&b), Relation::Equal);
        a.bump(1);
        assert_eq!(a.compare(&b), Relation::Greater);
        assert_eq!(b.compare(&a), Relation::Less);
        b.bump(2);
        assert_eq!(a.compare(&b), Relation::Concurrent);
        let m = a.merge(&b);
        assert_eq!(m.compare(&a), Relation::Greater);
        assert_eq!(m.compare(&b), Relation::Greater);
    }
}
