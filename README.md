# In Lines

**Post-quantum, peer-to-peer synchronization for KeePass databases.**

In Lines keeps your `.kdbx` files identical on your phone, tablet, laptop and
desktop, directly between your own devices, without any cloud service or
account. It never sees your master password: it moves your already-encrypted
databases, and makes sure that nothing but a complete, verified KeePass file
can ever replace one.

Free and open source under the [Mozilla Public License 2.0](LICENSE).

> Logo: the current icon is a placeholder. Put the final logo at
> `assets/logo/logo.png` (1024×1024) or `logo.svg` and run
> `scripts/make-icons.sh` to regenerate every platform's icons.

## Platforms

| Platform | Technology | Folder | Status |
|---|---|---|---|
| iPhone, iPad, Mac | SwiftUI, one multiplatform target | [`apple/`](apple/README.md) | `free.xcodeproj` (direct install) and `InLines.xcodeproj` (App Store) |
| Android | Kotlin, Jetpack Compose | [`android/`](android/README.md) | |
| Linux | GTK 4 + libadwaita (Rust) | [`linux/`](linux/README.md) | Flatpak manifest included |
| Windows | WinUI 3, .NET 8 | [`windows/`](windows/README.md) | MSIX or unpackaged |
| Servers / NAS | CLI daemon (Rust) | `core/inlines-cli` | |

All of them share one Rust core ([`core/`](core/)) that contains every
security-relevant decision.

## Security at a glance

| | |
|---|---|
| Key exchange | TLS 1.3, **X25519MLKEM768 only** (ML-KEM-768, FIPS 203). No classical fallback. |
| Device identity | **Ed25519 + ML-DSA-65** (FIPS 204), both verified, bound to each TLS session |
| Pairing | One-time QR invitation (15 min), pins the other device's ID |
| Integrity | SHA-256 checked while receiving and again before commit; KDBX structure validated (KDBX 4 header hash and block stream); atomic replace |
| No data loss | Version history for every replaced or deleted database; deterministic conflict copies |
| Local secrets | Keychain, Android Keystore, Secret Service or DPAPI; state encrypted with AES-256-GCM-SIV |
| Privacy | No servers, no telemetry, no trackable LAN broadcasts (rotating HMAC tags) |
| Crypto library | AWS-LC (via `aws-lc-rs` and `rustls`); no home-made primitives |
| Code | Rust core with `unsafe` forbidden and panics denied by lint |

In Lines was designed in response to the weaknesses found in the Sushitrain
(Synctrain) audit. See [docs/SUSHITRAIN_AUDIT_RESPONSE.md](docs/SUSHITRAIN_AUDIT_RESPONSE.md)
for a finding-by-finding mapping, and [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md).

## How it works

1. **Pair** two devices: one shows a QR code, the other scans it.
2. **Share a vault**: a folder with your `.kdbx` files. The other device
   accepts and picks where to keep it.
3. **Use your KeePass app as usual** (KeePassXC, KeePassDX, Keepass2Android,
   KeePassium, Strongbox…). Saved changes are synchronized to your other
   devices within seconds while they can reach each other.
4. **If two devices edit the same database at the same time**, both versions
   are kept; merge them with your KeePass app's *Merge database* command.

Devices must reach each other directly: same network, a VPN (WireGuard,
Tailscale) or a forwarded port. Always-on sync is easiest with one machine
running the desktop app or the CLI.

## Building

```sh
cargo test --workspace            # core: unit + end-to-end tests
cargo run -p inlines-gtk          # Linux app (needs GTK 4.14+, libadwaita 1.5+)
cargo run -p inlines-cli -- run   # headless node
```

Platform apps: see [apple/](apple/README.md), [android/](android/README.md),
[windows/](windows/README.md).

## Repository layout

```
core/inlines-core   sync engine (Rust)
core/inlines-ffi    UniFFI bindings for Swift, Kotlin, C#
core/inlines-cli    headless daemon
apple/              iOS + macOS app, free.xcodeproj, InLines.xcodeproj
android/            Android app
linux/              GTK app, desktop entry, Flatpak manifest
windows/            WinUI 3 app
docs/               architecture, protocol, threat model, audit response
assets/logo/        project logo (placeholder until the final logo arrives)
```

## Contributing

Issues and pull requests are welcome. Please read [SECURITY.md](SECURITY.md)
before reporting anything security-related.
