# InLines for Linux

Native GTK 4 / libadwaita app. It links the Rust core directly.

## Test builds from GitHub

Every push builds the app on GitHub (Actions › **Linux**), like the Android app. Two downloads:

- **`inlines-linux-flatpak`** — `InLines.flatpak`, for any distribution with Flatpak:
  ```sh
  flatpak install --user InLines.flatpak     # GNOME 49 runtime comes from Flathub
  flatpak run app.inlines.InLines
  ```
- **`inlines-linux-x86_64`** — the universal package, for **every distribution** (x86-64):
  ```sh
  tar xzf InLines-linux-x86_64.tar.gz && cd InLines-linux-x86_64 && sh install.sh
  ```
  It holds the desktop app and the command-line program `inlines`. Like SeedLock's Linux program,
  `inlines` is **static** (musl inside): it runs on any x86-64 Linux as it is. The desktop app uses
  the system's GTK 4 (4.14+) and libadwaita (1.5+); if they are missing, `install.sh` prints the
  command for your distribution:

  | Distribution | Command |
  |---|---|
  | Arch Linux, Manjaro, EndeavourOS | `sudo pacman -S --needed gtk4 libadwaita gnome-keyring` |
  | Debian 13+, Ubuntu 24.04+ | `sudo apt install libgtk-4-1 libadwaita-1-0 gnome-keyring` |
  | Fedora 40+ | `sudo dnf install gtk4 libadwaita gnome-keyring` |
  | openSUSE Tumbleweed | `sudo zypper install libgtk-4-1 libadwaita-1-0 gnome-keyring` |

  `sh install.sh --cli-only` installs only `inlines` (servers, NAS, Alpine); `sh install.sh
  --remove` uninstalls (your vaults, keys and settings are kept). Every build is installed and run
  in clean Arch, Debian, Ubuntu, Fedora, openSUSE and Alpine (CLI) systems before it is published.


## Vault folders

Like the "InLines vaults" folder on Android, InLines keeps **one folder per vault** in
`~/InLines Vaults`: **New vault · Inside InLines Vaults** creates `~/InLines Vaults/Name`, and accepting a shared vault
puts it in `~/InLines Vaults/<its name>` (or the folder it used before, if you stopped and shared
it again). Open them from KeePassXC or any KeePass app; **Open folder** in a vault's row shows the
folder. You can still use any other folder (**New vault · Outside InLines Vaults**, or **Choose
folder…** when accepting), but two vaults can never share one folder.

## Background sync

With **Settings → Synchronize in the background** (on by default), closing the window keeps
InLines running, and it starts without a window when you log in, so changes from your other
devices arrive at any time. Open InLines from the applications menu to show the window again;
choose **Quit InLines** in the menu (or press Ctrl+Q) to stop it. The login start is an entry in
`~/.config/autostart` (in Flatpak, the desktop's Background permission).

## Look and languages

The app uses the same colours as SaveKey (slate and ivory in dark mode, grey and white in light
mode, a blue accent and green switches). **Settings → Appearance** chooses Automatic, Light or
Dark. **Settings → Language** chooses English, German, Spanish, French, Italian, Norwegian
(Bokmål, Nynorsk) or Portuguese (Brazil, Portugal); by default the app follows the system
language. Both are kept in `~/.config/inlines/settings.ini`. The texts come from
[`i18n/`](../i18n/README.md).

## Another device shows "not connected"

Each device in the **Devices** tab now says why the last attempts failed, and **This device ›
Reachable at** lists the addresses the other device should use.

- **"refused"** or **"no answer"**: usually a firewall. Open InLines' ports (TCP 22100 for
  connections, UDP 22101 for finding devices on the network):
  - firewalld (Fedora, EndeavourOS, openSUSE):
    `sudo firewall-cmd --permanent --add-port=22100/tcp --add-port=22101/udp && sudo firewall-cmd --reload`
  - ufw / **Gufw** (Ubuntu, Manjaro, Arch with ufw), only for your home network (replace
    `192.168.1.0/24` with yours):
    ```sh
    sudo ufw allow from 192.168.1.0/24 to any port 22100 proto tcp comment 'InLines'
    sudo ufw allow from 192.168.1.0/24 to any port 22101 proto udp comment 'InLines discovery'
    ```
    In Gufw: **Rules › + › Advanced**, Policy *Allow*, Direction *In*, Protocol *TCP*, From
    `192.168.1.0/24`, To port `22100`; then the same with Protocol *UDP* and port `22101`.
  - plain nftables/iptables: allow TCP 22100 and UDP 22101 inbound.
- **"no answer"** can also mean the two devices are on different networks: the phone on mobile
  data or a guest Wi-Fi, or a router that keeps Wi-Fi devices apart ("AP/client isolation"). Put
  both on the same network, or link them with a VPN (see the main README).
- **"blocked on this device"** (Android "Permission denied", os error 13): Android or a VPN stops
  local-network traffic. On Android, **Block connections without VPN** (Settings › Network › VPN ›
  your VPN) blocks it even when the VPN allows the local network: turn it off. In the VPN app, turn
  on its local-network option (Mullvad: **Settings › VPN settings › Local network sharing**).
- **"the invitation may have expired"**: invitations work once and for 15 minutes, and only while
  InLines is open on the device that shows the code. Remove the device and pair again.
- InLines must be **open on the computer** while you pair, and while you want it to sync.

## Build and run

```sh
# Debian/Ubuntu: sudo apt install libgtk-4-dev libadwaita-1-dev
# Fedora:        sudo dnf install gtk4-devel libadwaita-devel
cargo run --release -p inlines-gtk
```

Requirements: GTK ≥ 4.14, libadwaita ≥ 1.5, and a Secret Service provider
(GNOME Keyring or KWallet). Keys are never written to plain files.

## Flatpak

```sh
# flatpak-cargo-generator.py: https://github.com/flatpak/flatpak-builder-tools (folder cargo/)
python3 flatpak-cargo-generator.py Cargo.lock -o linux/cargo-sources.json
flatpak-builder --user --install --force-clean --install-deps-from=flathub build linux/app.inlines.InLines.yml
```

## Headless servers

Use the CLI instead: `cargo run --release -p inlines-cli -- run`.
