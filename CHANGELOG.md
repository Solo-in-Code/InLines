<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Changelog

What changes in each InLines release. The newest is at the top; each release
page on GitHub shows its section from here.

## Unreleased

## 1.0.0

The first release: InLines keeps KeePass databases (`.kdbx`) identical on your
own devices, directly between them, with no server or account.

### Everywhere
- Pair two devices with a QR code; share a vault (a folder of `.kdbx` files)
  and choose where the other device keeps it.
- Post-quantum connections: TLS 1.3 with X25519MLKEM768 only; device identities
  with Ed25519 and ML-DSA-65.
- A device reachable at several addresses (Wi-Fi, IPv6, found on the network)
  is connected once, at the first address that answers.
- Every received database is checked (SHA-256 and KeePass structure) before it
  replaces anything; earlier versions are kept and can be restored.
- When two devices change the same database, both versions are kept as a
  conflict copy; SaveKey merges it with one tap (**Merge**).
- Every download can be checked: `SHA256SUMS` is signed with the Solo-in-Code
  release key, on the maintainer's own computer (README, Checking a download).
- SaveKey's look (dark and light), its Settings layout, and its nine languages:
  English, German, Spanish, French, Italian, Norwegian Bokmål and Nynorsk,
  Portuguese (Brazil and Portugal).

### Android
- Synchronizes in the background (a foreground service that starts with the
  phone); vaults live in the "InLines vaults" provider, where SaveKey,
  KeePassDX and Keepass2Android open them.

### iPhone and iPad
- The **InLines** location in the Files app: iOS hands every save from SaveKey,
  KeePassium or Strongbox to InLines, which sends it on at once, even with the
  app closed. Old test vault folders can be deleted there once stopped.
- Background sync when iOS allows it, and for about half a minute after leaving.

### Mac
- Laid out like the Linux app. Stays in the menu bar and starts at login
  (*Settings › Synchronize in the background*). *New vault* inside an InLines
  Vaults folder you choose once, or in any folder.

### Linux
- Universal package (Arch, Debian, Ubuntu, Fedora, openSUSE…) and Flatpak;
  keeps running after its window closes and starts at login; vaults in
  `~/InLines Vaults`.
- A command-line program for servers and NAS.

### Windows
- Windows 10 and 11, x64 and ARM64: a zip to unpack and run, nothing to
  install. Keeps running in the notification area
  after its window closes and starts at sign-in; vaults in "InLines Vaults" in
  your user folder, or in any folder.

### Known limits
- The Windows app is not signed with a code-signing certificate: Windows
  blocks it while Smart App Control is on (turn it off to run InLines);
  otherwise SmartScreen may ask the first time (*More info › Run anyway*).
- iPhone and Mac builds are not from the App Store: the iPhone app is built
  with Xcode or signed by you (a free Apple account renews it every 7 days);
  macOS asks once before opening the Mac app.
- Devices must reach each other: the same network, a forwarded port, or a VPN
  such as Tailscale, Headscale, NetBird or WireGuard.
