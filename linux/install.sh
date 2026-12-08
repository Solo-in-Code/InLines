#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs InLines for the current user (no root needed):
#   ./install.sh            install into ~/.local
#   ./install.sh --remove   uninstall
# Needs GTK 4.14+, libadwaita 1.5+ and a Secret Service (GNOME Keyring or KWallet):
# Ubuntu 24.04+, Debian 13+, Fedora 40+, Arch, openSUSE Tumbleweed.
set -euo pipefail
cd "$(dirname "$0")"
P="${PREFIX:-$HOME/.local}"
FILES=(
  "bin/inlines-gtk" "bin/inlines"
  "share/applications/app.inlines.InLines.desktop"
  "share/metainfo/app.inlines.InLines.metainfo.xml"
)
if [ "${1:-}" = "--remove" ]; then
  for f in "${FILES[@]}"; do rm -f "$P/$f"; done
  find "$P/share/icons/hicolor" -name 'app.inlines.InLines.*' -delete 2>/dev/null || true
  echo "InLines removed from $P (your vaults and settings are kept)."
  exit 0
fi
for f in "${FILES[@]}"; do install -Dm"$([[ $f == bin/* ]] && echo 755 || echo 644)" "$f" "$P/$f"; done
cp -r share/icons "$P/share/"
update-desktop-database "$P/share/applications" 2>/dev/null || true
gtk-update-icon-cache -q -t "$P/share/icons/hicolor" 2>/dev/null || true
echo "InLines installed in $P. Start it from your applications menu, or run: $P/bin/inlines-gtk"
case ":$PATH:" in *":$P/bin:"*) ;; *) echo "Note: $P/bin is not in your PATH." ;; esac
