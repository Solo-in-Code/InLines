# In Lines for Linux

Native GTK 4 / libadwaita app. It links the Rust core directly.

## Test builds from GitHub

Every push builds the app on GitHub (Actions › **Linux**), like the Android app. Two downloads:

- **`inlines-linux-flatpak`** — `InLines.flatpak`, for any distribution with Flatpak:
  ```sh
  flatpak install --user InLines.flatpak     # GNOME 49 runtime comes from Flathub
  flatpak run app.inlines.InLines
  ```
- **`inlines-linux-x86_64`** — a tarball with the app and the `inlines` CLI, for Ubuntu 24.04+,
  Debian 13+, Fedora 40+:
  ```sh
  tar xzf InLines-linux-x86_64.tar.gz && cd InLines-linux-x86_64 && ./install.sh
  ```
  (`./install.sh --remove` uninstalls; your vaults and settings are kept.)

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
