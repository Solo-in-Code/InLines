<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Changelog

What changes in each InLines release. The newest is at the top; each release
page on GitHub shows its section from here.

## Unreleased

The first release: InLines keeps KeePass databases (`.kdbx`) identical on your
own devices, directly between them, with no server or account.

### Everywhere
- Pair two devices with a QR code; share a vault (a folder of `.kdbx` files)
  and choose where the other device keeps it.
- Post-quantum connections: TLS 1.3 with X25519MLKEM768 only; device identities
  with Ed25519 and ML-DSA-65.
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
- Stays in the menu bar. *New vault* inside an InLines Vaults folder you choose
  once, or in any folder.

### Linux
- Universal package (Arch, Debian, Ubuntu, Fedora, openSUSE…) and Flatpak;
  keeps running after its window closes and starts at login; vaults in
  `~/InLines Vaults`.
- A command-line program for servers and NAS.

### Known limits
- Windows comes later.
- iPhone and Mac builds are not from the App Store: the iPhone app is built
  with Xcode or signed by you (a free Apple account renews it every 7 days);
  macOS asks once before opening the Mac app.
- Devices must reach each other: the same network, a forwarded port, or a VPN
  such as Tailscale, Headscale, NetBird or WireGuard.
