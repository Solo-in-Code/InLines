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
