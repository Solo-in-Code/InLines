# How InLines addresses the Sushitrain audit findings

The Sushitrain security audit (static review of revision `d5eab5425969`,
7 December 2026) found one high, two medium and eleven low-severity issues in
the Sushitrain/Synctrain Syncthing client. InLines is a new design, not a
fork. Each finding below maps to the control that removes the problem or its
whole class, with the code that implements it.

| ID | Sushitrain finding | InLines control | Where |
|---|---|---|---|
| **F1** (High) | Zip Slip: archive entry names joined to a path without validation, writing outside the download folder | **No archives, no sub-directories.** A vault is a flat folder of `.kdbx` files. Every name from the network or disk passes a strict validator (no separators, no `..`, no leading dot, NFC only, no control/bidi/zero-width characters, no Windows device names, `.kdbx` only) **and** the joined path is re-checked to be a direct child of the vault. The validator runs when a message is decoded, before any logic sees the name. | `core/inlines-core/src/names.rs`, `protocol.rs::validate_message` |
| **F2** (Medium) | Data fetched on demand is not checked against its hash; short responses crash the app | **There is no unverified path.** Every transfer is hashed while it arrives and checked against the SHA-256 in the index. Offsets, chunk sizes and the total size are bounded. The file is then re-read and checked again (size, SHA-256, KDBX structure) before an atomic rename. A short or oversized response is an error value, never a crash. | `node.rs::fetch`, `vault.rs::commit_incoming`, `kdbx.rs` |
| **F3** (Medium) | Support bundle includes all settings with weak masking (passwords, bookmarks, cookies) | **No support bundle, no secrets in settings.** Configuration and indexes are encrypted at rest (AES-256-GCM-SIV) with a key held in the OS secure store. Logs never contain secrets or file contents. | `store.rs`, `secrets.rs`, `config.rs` |
| L1 | Local web servers listen on all interfaces; signed links never expire | **No local HTTP servers at all.** The only listener is the peer port, which is TLS 1.3 + mutual hybrid authentication. A stranger connecting gets nothing, not even the device's identity. | `node.rs::handle_incoming` |
| L2 | Synchronized web pages run JavaScript; downloads saved without confirmation | **No web views.** Only `.kdbx` files are synchronized; HTML is never rendered. | — |
| L3 | Folder-server cookie readable by the page and written to the log | No cookies, no web content. | — |
| L4 | TLS config lists RSA-only suites with an ECDSA certificate | TLS 1.3 only, with an explicit, consistent suite list (AES-256-GCM, ChaCha20-Poly1305), Ed25519 certificates and **X25519MLKEM768 as the only key exchange**. Tested: a classical-only client is refused, and the negotiated group is ML-KEM hybrid. | `tls.rs`, `tests/e2e.rs::classical_only_tls_client_is_refused` |
| L5 | Passwords and bookmarks stored in plain user defaults | Identity seed and storage key are kept only in Keychain / Android Keystore / Secret Service / DPAPI. Security-scoped bookmarks are stored in the Keychain. | `apple/Sources/KeychainStore.swift`, `android/.../KeystoreSecretStore.kt`, `linux/.../secrets.rs`, `windows/.../DpapiSecretStore.cs` |
| L6 | Automation actions change or delete data without confirmation | No automation surface. Removing a device or a vault requires confirmation in the UI, and removing a vault never deletes files. | platform UIs |
| L7 | Photo purge deletes originals without checking another copy exists | Nothing is ever destroyed. Replaced and deleted databases are moved into a version store; conflicts produce a second file. Users can restore any kept version. | `vault.rs::save_version`, `restore_version` |
| L8 | Error handling terminates the app | The core forbids `unsafe`, denies `unwrap`/`expect`/`panic` through Clippy in non-test code, and returns every failure as a value. Parsers are fuzzed against mutation and truncation in the tests. | `Cargo.toml [lints]`, `kdbx.rs::fuzz_like_never_panics` |
| L9 | Config and identity loaded from the app's Documents folder | State lives only in the app's private data directory (on iOS, in the App Group container shared only with InLines' own Files extension, beside the vault folders, never inside one). A vault cannot overlap it (checked when the vault is added), and nothing in a vault is ever read as configuration. | `node.rs::check_vault_path` |
| L10 | Build pipeline: broad permissions, unpinned tools, no security policy | CI has read-only permissions, actions pinned by commit SHA, a pinned Rust toolchain, `Cargo.lock` committed, and a `SECURITY.md`. | `.github/workflows/ci.yml`, `rust-toolchain.toml`, `SECURITY.md` |
| L11 | Ignore-pattern escaping ignores line breaks | No ignore patterns. Names with any control character are rejected outright. | `names.rs` |

## Beyond the audit

| Topic | Sushitrain | InLines |
|---|---|---|
| Quantum resistance | Classical TLS (Syncthing) | ML-KEM-768 hybrid key exchange only; Ed25519 + ML-DSA-65 identity |
| Scope | General-purpose folder sync, web pages, archives, photos | Only KeePass databases: a much smaller attack surface |
| Integrity of what is synchronized | Any bytes | Must parse as KDBX 3.1/4.x; KDBX 4 header hash and block stream checked, so truncation and splicing are detected |
| Conflicting edits | Syncthing conflict copies | Deterministic conflict copies: both devices reach the same result, and both edits are kept |
| Discovery privacy | Stable device ID broadcast | Rotating 5-minute HMAC tags only paired devices can recognise; Bonjour names are random |
| Dependency | Large embedded Go program | One Rust crate with a small dependency set; crypto from AWS-LC |
| Maintainers | One person | Open project with a security policy and CI from day one |
