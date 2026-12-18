<p align="center"><img src="Branding/inlines-banner.svg" alt="InLines" width="480"></p>

# InLines

**Post-quantum, peer-to-peer synchronization for KeePass databases.**

InLines keeps your `.kdbx` files identical on your phone, tablet, laptop and
desktop, directly between your own devices, without any cloud service or
account. It never sees your master password: it moves your already-encrypted
databases, and makes sure that nothing but a complete, verified KeePass file
can ever replace one.

Free and open source under the [GNU General Public License v3.0 or later](LICENSE), with an
[additional permission](APP_STORE_EXCEPTION.md) for app stores; only the InLines logo is excluded
(see [License](#license)). No accounts, no servers, no tracking, no ads.

The logo is not under the GPL: see [Branding/README.md](Branding/README.md).

## Platforms

| Platform | Technology | Folder | Status |
|---|---|---|---|
| iPhone, iPad, Mac | SwiftUI, one multiplatform target | [`apple/`](apple/README.md) | `free.xcodeproj` (direct install) and `InLines.xcodeproj` (App Store) |
| Android | Kotlin, Jetpack Compose | [`android/`](android/README.md) | |
| Linux (Arch, Debian, Ubuntu, Fedora, openSUSE…) | GTK 4 + libadwaita (Rust) | [`linux/`](linux/README.md) | Universal package and Flatpak, built on GitHub |
| Windows 10 and 11 (x64, ARM64) | WinUI 3, .NET 10 | [`windows/`](windows/README.md) | Microsoft Store (signed by Microsoft), or a zip to unpack and run, built on GitHub (see below) |
| Servers / NAS | CLI daemon (Rust), static Linux binary | `core/inlines-cli` | In the Linux package |

**Windows:** the zip from GitHub is not signed with a code-signing
certificate. Windows blocks it while **Smart App Control** is on (*Windows
Security › App & browser control › Smart App Control*), with no way to open it
anyway: turn Smart App Control off to run it, or get InLines from the
**Microsoft Store**, where Microsoft signs it. Without Smart App Control,
SmartScreen may ask the first time (*More info › Run anyway*).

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

## How it works

1. **Pair** two devices: one shows a QR code, the other scans it.
2. **Share a vault**: a folder with your `.kdbx` files. The other device
   accepts and picks where to keep it.
3. **Use your KeePass app as usual.** On phones, use the free and open-source
   KeePass apps from [Solo-in-Code](https://github.com/Solo-in-Code):
   - **[SaveKey for iPhone](https://github.com/Solo-in-Code/SaveKey-for-Iphone)**:
     choose *Open from a synced folder* and pick the vault's folder in the
     **InLines** location (*Files › Browse › InLines*).
   - **[SaveKey for Android](https://github.com/Solo-in-Code/SaveKey-for-android)**:
     open the database from **InLines vaults** in the file picker.

   Or any other KeePass app, (KeePassXC, KeePassDX, Keepass2Android,
   KeePassium, Strongbox…). Saved changes are synchronized to your other
   devices within seconds while they can reach each other.
4. **If two devices edit the same database at the same time**, both versions
   are kept: the other one as `Name (conflict <device> <hash>).kdbx` next to
   it. In SaveKey (opened with *Open from a synced folder*), choose **Merge**
   on the *Conflict copy found* notice: SaveKey merges the entries, saves, and
   deletes the copy, and InLines carries that to your other devices. Other
   KeePass apps have a *Merge database* command. Merge on one device only:
   merging the same copy on two devices at the same moment leaves one more
   conflict copy (nothing is lost, and merging it changes nothing).

Devices must reach each other directly: on the same network, through a
forwarded port, or over a private network (VPN) that links your devices,
for example:

- **[Tailscale](https://tailscale.com)**: the quickest to set up; a WireGuard
  mesh whose control server is a hosted service run by Tailscale.

Or one of these open-source options, which you can fully self-host:

- **[WireGuard](https://www.wireguard.com)**: the simplest and most widely
  audited; one VPN between your devices, with a home router or small server
  as the hub.
- **[NetBird](https://github.com/netbirdio/netbird)**: a WireGuard mesh with
  direct peer-to-peer connections and a control plane you host yourself; it
  can add post-quantum keys with [Rosenpass](https://rosenpass.eu). Apps for
  Linux, macOS, Windows, Android and iOS.
- **[Headscale](https://github.com/juanfont/headscale)**: a self-hosted
  replacement for Tailscale's control server, used with the Tailscale apps
  (their macOS, iOS and Windows apps are not fully open source).
- **[Nebula](https://github.com/slackhq/nebula)**: a certificate-based mesh
  created at Slack; runs on Linux, macOS, Windows, Android and iOS.

InLines' own connection is already end-to-end encrypted, post-quantum and
mutually authenticated, so the VPN only has to let your devices reach each
other; it never sees your databases in clear. Always-on sync is easiest with
one machine running the desktop app or the CLI.

## Checking a download

InLines handles your password databases, so check that a download really comes
from its maintainer before you install it. Every release has a list of
checksums, `SHA256SUMS`, signed with the **Solo-in-Code release key**, the
OpenPGP key that signs all of Solo-in-Code's projects (SeedLock's releases
too). Its fingerprint is:

```
E435 21D9 44AE 9BAA 9FB2  D11D 08B6 5FB6 5CB1 D806
```

It is also on [keys.openpgp.org](https://keys.openpgp.org/search?q=E43521D944AE9BAA9FB2D11D08B65FB65CB1D806).
No key is ever on GitHub: the maintainer signs each release on their own
computer, so even someone who took over this GitHub page could not sign a
download.

1. Install GnuPG: usually there on Linux (`gpg`; Arch: `sudo pacman -S gnupg`),
   `brew install gnupg` on a Mac, [Gpg4win](https://gpg4win.org) on Windows.
2. Download the release's files, `SHA256SUMS`, `SHA256SUMS.asc`, and the key
   [`docs/release-key.asc`](docs/release-key.asc), into one folder.
3. In a terminal in that folder:

   ```sh
   gpg --import release-key.asc
   gpg --verify SHA256SUMS.asc SHA256SUMS
   sha256sum -c --ignore-missing SHA256SUMS     # Mac: shasum -a 256 -c --ignore-missing SHA256SUMS
   ```

4. `gpg` must say **Good signature** and show the fingerprint above (a warning
   that the key "is not certified with a trusted signature" is normal: the
   fingerprint is what counts). Each file you downloaded must say **OK**. If
   not, do not install it.

**Android** also checks every update by itself: it installs one only when it is
signed with the same key as the app already there. The SHA-256 fingerprint of
InLines' Android signing certificate is:

```
f7a71f506132767c5dde5d1faf1566fcc43b4518534397703221e0f560a13c87
```

(also in [`android/signing-certificate-sha256.txt`](android/signing-certificate-sha256.txt)).
`apksigner verify --print-certs InLines-…-android.apk` shows it for a download;
apps such as AppVerifier and Obtainium can check it on the phone.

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
Branding/           the logo (not under the GPL) and the script that draws it
LICENSE             the GNU GPL v3 text; APP_STORE_EXCEPTION.md adds the app store permission
```

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). The people who
made InLines are listed in [CONTRIBUTORS.md](CONTRIBUTORS.md). Please read
[SECURITY.md](SECURITY.md) before reporting anything security-related.

## License

Copyright © 2026 the InLines contributors ([CONTRIBUTORS.md](CONTRIBUTORS.md)).

InLines is free software: you can redistribute it and/or modify it under the terms of the GNU
General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version.

InLines is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General
Public License for more details.

You should have received a copy of the GNU General Public License along with InLines, in the
[LICENSE](LICENSE) file. If not, see <https://www.gnu.org/licenses/>.

As an additional permission under section 7 of the GNU GPL, InLines may also be distributed through
app stores such as Apple's App Store, Google Play and the Microsoft Store, under the conditions in
[APP_STORE_EXCEPTION.md](APP_STORE_EXCEPTION.md).

The InLines logo is not covered by the GNU GPL: it is Copyright © 2026 the InLines project, all
rights reserved. Builds of your own must use a different name and icon; see
[Branding/README.md](Branding/README.md).

Source files carry the identifier `SPDX-License-Identifier: GPL-3.0-or-later`; the logo files carry
`LicenseRef-InLines-Logo` instead (see [REUSE.toml](REUSE.toml)).

Third-party components keep their own licenses, all compatible with the GNU GPL v3: the Rust crates
(MIT, Apache-2.0, ISC, BSD, MPL-2.0, Unicode-3.0), AWS-LC (Apache-2.0 / ISC), JNA (Apache-2.0),
ZXing (Apache-2.0) and QRCoder (MIT).
