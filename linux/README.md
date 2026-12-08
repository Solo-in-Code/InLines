# In Lines for Linux

Native GTK 4 / libadwaita app. It links the Rust core directly.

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
python3 flatpak-cargo-generator.py ../Cargo.lock -o cargo-sources.json
flatpak-builder --user --install --force-clean build app.inlines.InLines.yml
```

## Headless servers

Use the CLI instead: `cargo run --release -p inlines-cli -- run`.
