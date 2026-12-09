// SPDX-License-Identifier: GPL-3.0-or-later
//! Vault folders that InLines keeps for you in `~/InLines Vaults`, one folder per vault, like the
//! "InLines vaults" folder on Android. (You can still choose any other folder.)
//!
//! Each folder made here holds a hidden `.inlines-vault` file with the vault's ID (never
//! synchronized: only .kdbx files are). When a vault that was stopped is shared with this
//! computer again, its old folder is used again instead of a new "Name 2" copy.

use std::path::{Path, PathBuf};

use inlines_core::{VaultId, VaultInfo};

const MARKER: &str = ".inlines-vault";

/// `~/InLines Vaults`.
pub fn root() -> PathBuf {
    gtk::glib::home_dir().join("InLines Vaults")
}

/// `~/InLines Vaults/Name` for messages.
pub fn display(p: &Path) -> String {
    let home = gtk::glib::home_dir();
    match p.strip_prefix(&home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// A folder directly inside the root (not the root itself).
fn inside_root(p: &Path) -> bool {
    canonical(p).parent() == Some(canonical(&root()).as_path())
}

fn marker_of(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(MARKER)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Remember which vault a folder in `~/InLines Vaults` belongs to.
pub fn mark(dir: &Path, id: &VaultId) {
    let id = id.to_display();
    if inside_root(dir) && marker_of(dir).as_deref() != Some(id.as_str()) {
        let _ = std::fs::write(dir.join(MARKER), id);
    }
}

/// Folders made before markers existed get one.
pub fn mark_existing(vaults: &[VaultInfo]) {
    for v in vaults {
        mark(&v.path, &v.id);
    }
}

fn used(vaults: &[VaultInfo]) -> Vec<PathBuf> {
    vaults.iter().map(|v| canonical(&v.path)).collect()
}

fn is_free_and_empty(dir: &Path, used: &[PathBuf]) -> bool {
    !dir.exists()
        || (!used.contains(&canonical(dir))
            && marker_of(dir).is_none()
            && std::fs::read_dir(dir).map(|mut d| d.next().is_none()).unwrap_or(false))
}

/// "Name", or "Name 2", "Name 3"… if that is taken. Not created yet.
fn new_folder(label: &str, used: &[PathBuf]) -> PathBuf {
    let safe = inlines_core::protocol::safe_folder_name(label);
    let mut f = root().join(&safe);
    let mut i = 2;
    while !is_free_and_empty(&f, used) {
        f = root().join(format!("{safe} {i}"));
        i += 1;
    }
    f
}

/// The folder for a new vault. Not created yet.
pub fn for_new_vault(label: &str, vaults: &[VaultInfo]) -> PathBuf {
    new_folder(label, &used(vaults))
}

/// The folder for a vault shared by another device. Not created yet.
pub fn for_shared(label: &str, id: &VaultId, vaults: &[VaultInfo]) -> PathBuf {
    if let Some(v) = vaults.iter().find(|v| v.id == *id) {
        return v.path.clone(); // already synchronized here
    }
    let used = used(vaults);
    let free: Vec<PathBuf> = std::fs::read_dir(root())
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_dir() && !used.contains(&canonical(p)))
                .collect()
        })
        .unwrap_or_default();
    // 1. The folder this vault used before it was stopped on this computer.
    let wanted = id.to_display();
    if let Some(p) = free.iter().find(|p| marker_of(p).as_deref() == Some(wanted.as_str())) {
        return p.clone();
    }
    // 2. A folder with the same name, from before markers existed. Files that differ from the
    //    other device's are kept as conflict copies, so nothing can be lost.
    let safe = inlines_core::protocol::safe_folder_name(label);
    if let Some(p) =
        free.iter().find(|p| p.file_name().is_some_and(|n| n == safe.as_str()) && marker_of(p).is_none())
    {
        return p.clone();
    }
    new_folder(label, &used)
}
