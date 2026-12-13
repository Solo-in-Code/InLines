# Architecture

```
┌────────────┐ ┌────────────┐ ┌────────────┐ ┌────────────┐
│ iOS/macOS  │ │  Android   │ │   Linux    │ │  Windows   │
│  SwiftUI   │ │  Compose   │ │ GTK4/Adw   │ │  WinUI 3   │
│ Keychain   │ │ Keystore   │ │ libsecret  │ │   DPAPI    │
└─────┬──────┘ └─────┬──────┘ └─────┬──────┘ └─────┬──────┘
      │ UniFFI       │ UniFFI/JNA   │ direct       │ UniFFI (C#)
      └──────────────┴──────┬───────┴──────────────┘
                   ┌────────┴─────────┐
                   │   inlines-core   │  Rust, #![forbid(unsafe_code)]
                   │  (AWS-LC crypto) │
                   └──────────────────┘
```

Every platform has a native interface and native secure storage. All of the
security-relevant logic lives once, in Rust, and is tested once.

## Crates

| Crate | Purpose |
|---|---|
| `core/inlines-core` | Engine: crypto, protocol, sync, storage |
| `core/inlines-ffi` | UniFFI wrapper (Swift, Kotlin, C#) |
| `core/inlines-cli` | Headless daemon for servers/NAS, and a test harness |
| `linux/inlines-gtk` | Linux desktop app |

## Core modules

| Module | Responsibility |
|---|---|
| `crypto` | Hybrid identity (Ed25519 + ML-DSA-65), device IDs, SHA-256, HMAC, HKDF, AES-256-GCM-SIV for local state |
| `tls` | rustls configuration: TLS 1.3, X25519MLKEM768 only, 256-bit AEADs, no resumption/0-RTT |
| `auth` | Channel-bound hybrid authentication and pairing proofs |
| `protocol` | Framed postcard messages with strict bounds |
| `names` | File-name validation (anti-traversal) |
| `kdbx` | Structural KDBX 3.1/4.x validation without any key |
| `version` | Version vectors and file records |
| `vault` | Scanning, verified atomic commits, version store, conflict decisions |
| `discovery` | Private LAN announcements |
| `invite` | One-time pairing invitations |
| `node` | Listener, connector, sessions, transfers, sync loop, public API |
| `secrets`, `store`, `config` | Platform secret interface, encrypted state files, configuration |

## Data model

* **Device**: identified by `SHA-256("inlines-device-id-v1" ‖ Ed25519 pk ‖ ML-DSA-65 pk)`,
  shown as 52 base32 characters.
* **Vault**: a flat folder of `.kdbx` files with a random 128-bit ID, shared
  with a chosen set of devices. A vault is only synchronized between two
  devices when **both** have it shared with each other.
* **File record**: name, size, SHA-256, modification time, last modifier,
  version vector, deleted flag.

## Synchronization

1. **Scan.** Each vault folder is scanned every 10 s (and on demand). A file
   counts as changed when size or mtime differ and its hash changed. A file
   that is not a valid KDBX (for example while a KeePass app is still writing
   it) or that changed less than 2 s ago is left for the next scan, so a
   half-written database is never shared.
2. **Exchange indexes.** Peers send full indexes when a vault becomes mutual,
   then incremental updates.
3. **Decide.** For each remote record, `vault::decide` compares version
   vectors:
   * remote newer → download it (or apply the deletion);
   * local newer or equal → nothing;
   * concurrent → **deterministic conflict resolution**: both devices rank
     the two versions the same way (live beats deleted, then mtime, then
     device, then hash). The winner keeps the name; the loser's content is
     saved as `Name (conflict <device> <hash>).kdbx` on both devices. The
     version vectors are merged, so the conflict settles in one round and
     nothing is lost. The user merges the two databases in their KeePass
     app (KeePassXC, KeePassDX, Strongbox and others have *Merge database*).
4. **Transfer and commit.** Data is hashed while it arrives, written to a
   temporary file in the vault folder, verified again (size, SHA-256, KDBX
   structure), the current local file is checked to be exactly what the
   decision was based on, the old version is copied to the version store, and
   the new file is moved into place with an atomic rename.

## Platform integration

| | Vault location | KeePass apps open the file through | Background |
|---|---|---|---|
| iOS | The "InLines" location in the Files app (a File Provider extension), or any picked folder | Files app, in place | Every save in the InLines location (extension); `BGAppRefreshTask`; full sync when open |
| macOS | Any picked folder (sandbox bookmark) | The file itself | Menu-bar app, always on |
| Android | App-private folders | InLines' Documents provider (system picker) | Foreground service with a notification (always on, starts at boot); or WorkManager every 15 min |
| Linux | `~/InLines Vaults/<vault>`, or any folder | The file itself | Keeps running after the window closes; starts at login |
| Windows | `%USERPROFILE%\InLines Vaults\<vault>`, or any folder | The file itself | Notification-area icon after the window closes; starts at sign-in |
