// SPDX-License-Identifier: GPL-3.0-or-later
//! File-name validation.
//!
//! Sushitrain finding F1 ("Zip Slip") came from joining untrusted names to a
//! destination path without checking them. In Lines removes the whole class:
//!
//! * a vault is a **flat** directory: names never contain a separator, so
//!   there are no sub-directories and no `..` segments to resolve;
//! * every name that arrives from the network, or is found on disk, passes
//!   [`validate`] before it is used, and [`join`] re-checks the joined path;
//! * only names ending in `.kdbx` are ever synchronized.

use std::path::{Component, Path, PathBuf};

use unicode_normalization::UnicodeNormalization;

use crate::error::{Error, Result};

/// Maximum length of a file name in bytes (UTF-8).
pub const MAX_NAME_BYTES: usize = 200;

const WINDOWS_RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com0", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt0", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9", "com¹", "com²",
    "com³", "lpt¹", "lpt²", "lpt³",
];

fn is_forbidden_char(c: char) -> bool {
    matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        || c.is_control()
        // Bidirectional overrides and isolates: used to disguise extensions.
        || ('\u{202A}'..='\u{202E}').contains(&c)
        || ('\u{2066}'..='\u{2069}').contains(&c)
        // Zero-width and invisible formatting characters.
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{FEFF}' | '\u{00AD}' | '\u{061C}')
}

/// Validate a vault file name. Returns the name unchanged when it is valid.
pub fn validate(name: &str) -> Result<&str> {
    if name.is_empty() {
        return Err(Error::InvalidName("empty"));
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(Error::InvalidName("too long"));
    }
    if name.nfc().ne(name.chars()) {
        return Err(Error::InvalidName("not in Unicode NFC form"));
    }
    if name.chars().any(is_forbidden_char) {
        return Err(Error::InvalidName("contains a forbidden character"));
    }
    if name.starts_with('.') {
        return Err(Error::InvalidName("starts with a dot"));
    }
    if name.starts_with(' ') || name.ends_with(' ') || name.ends_with('.') {
        return Err(Error::InvalidName("leading/trailing space or trailing dot"));
    }
    let lower = name.to_lowercase();
    if !lower.ends_with(".kdbx") || lower.len() <= ".kdbx".len() {
        return Err(Error::InvalidName("only .kdbx files are synchronized"));
    }
    let stem = lower.split('.').next().unwrap_or_default().trim_end();
    if WINDOWS_RESERVED.contains(&stem) {
        return Err(Error::InvalidName("reserved device name on Windows"));
    }
    // Belt and braces: the platform path parser must see exactly one
    // normal component.
    let mut comps = Path::new(name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => {}
        _ => return Err(Error::InvalidName("not a single path component")),
    }
    Ok(name)
}

/// Key used to detect names that collide on case-insensitive file systems
/// (macOS, Windows, Android shared storage).
pub fn collision_key(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// Join a validated name to a vault directory and verify the result is a
/// direct child of that directory.
pub fn join(dir: &Path, name: &str) -> Result<PathBuf> {
    validate(name)?;
    let p = dir.join(name);
    if p.parent() != Some(dir) || p.file_name().and_then(|f| f.to_str()) != Some(name) {
        return Err(Error::InvalidName("joined path escapes the vault directory"));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn accepts_normal_names() {
        for n in [
            "Passwords.kdbx",
            "family vault (2026).KDBX",
            "Contraseñas.kdbx",
            "Senhas de trabalho.kdbx",
            "パスワード.kdbx",
            "a.b.c.kdbx",
        ] {
            validate(n).unwrap();
        }
    }

    #[test]
    fn rejects_traversal_and_tricks() {
        for n in [
            "",
            "../evil.kdbx",
            "..",
            "a/../../b.kdbx",
            "/etc/passwd.kdbx",
            "sub/dir.kdbx",
            "C:\\x.kdbx",
            "..\\x.kdbx",
            ".hidden.kdbx",
            "config.xml",
            "key.pem",
            ".kdbx",
            "x.kdbx ",
            " x.kdbx",
            "x.kdbx.",
            "nul.kdbx",
            "COM1.kdbx",
            "lpt9 .kdbx",
            "evil\u{202E}xbdk.exe",
            "line\nbreak.kdbx",
            "tab\t.kdbx",
            "nul\0.kdbx",
            "zero\u{200B}width.kdbx",
            "what?.kdbx",
            "a|b.kdbx",
        ] {
            assert!(validate(n).is_err(), "should reject {n:?}");
        }
        let long = format!("{}.kdbx", "a".repeat(300));
        assert!(validate(&long).is_err());
    }

    #[test]
    fn rejects_non_nfc() {
        // "é" as e + combining acute accent.
        assert!(validate("Caf\u{0065}\u{0301}.kdbx").is_err());
        assert!(validate("Caf\u{00E9}.kdbx").is_ok());
    }

    #[test]
    fn join_stays_inside() {
        let d = Path::new("/vault");
        assert_eq!(join(d, "a.kdbx").unwrap(), PathBuf::from("/vault/a.kdbx"));
        assert!(join(d, "../a.kdbx").is_err());
    }

    #[test]
    fn collisions() {
        assert_eq!(collision_key("Pass.KDBX"), collision_key("pass.kdbx"));
    }
}
