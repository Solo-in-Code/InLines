#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs InLines for the current user, on any Linux distribution (x86-64):
#
#   sh install.sh               the desktop app and the command-line program, into ~/.local
#   sh install.sh --cli-only    only the command-line program (servers, NAS; no desktop needed)
#   sh install.sh --remove      uninstall (your vaults, keys and settings are kept)
#   PREFIX=/usr/local sudo -E sh install.sh   for every user
#
# The command-line program "inlines" is static: it runs on every distribution as it is.
# The desktop app "inlines-gtk" uses the system's GTK 4 (4.14 or newer) and libadwaita (1.5 or
# newer), and keeps its keys in the Secret Service (GNOME Keyring or KWallet). This script tells
# you the command that installs them on your distribution if they are missing.
set -eu
cd "$(dirname "$0")"
P="${PREFIX:-$HOME/.local}"
MODE="${1:-}"

app_files="share/applications/app.inlines.InLines.desktop share/metainfo/app.inlines.InLines.metainfo.xml"

if [ "$MODE" = "--remove" ]; then
    rm -f "$P/bin/inlines-gtk" "$P/bin/inlines"
    for f in $app_files; do rm -f "$P/$f"; done
    find "$P/share/icons/hicolor" -name 'app.inlines.InLines.*' -delete 2>/dev/null || true
    echo "InLines removed from $P. Your vaults, keys and settings are kept."
    exit 0
fi

# Which distribution? (for the hint below)
. /etc/os-release 2>/dev/null || true
family="${ID:-} ${ID_LIKE:-}"
deps_hint() {
    case "$family" in
        *arch*|*manjaro*|*endeavouros*)
            echo "  sudo pacman -S --needed gtk4 libadwaita gnome-keyring" ;;
        *debian*|*ubuntu*)
            echo "  sudo apt install libgtk-4-1 libadwaita-1-0 gnome-keyring" ;;
        *fedora*|*rhel*|*centos*)
            echo "  sudo dnf install gtk4 libadwaita gnome-keyring" ;;
        *suse*)
            echo "  sudo zypper install libgtk-4-1 libadwaita-1-0 gnome-keyring" ;;
        *alpine*)
            echo "  The desktop app needs glibc; on Alpine use the command-line program (--cli-only) or the Flatpak." ;;
        *)
            echo "  Install GTK 4 (4.14+), libadwaita (1.5+) and GNOME Keyring or KWallet with your package manager,"
            echo "  or use the Flatpak (InLines.flatpak), which brings its own." ;;
    esac
}

install -Dm755 bin/inlines "$P/bin/inlines"
echo "Installed the command-line program: $P/bin/inlines"

if [ "$MODE" != "--cli-only" ]; then
    install -Dm755 bin/inlines-gtk "$P/bin/inlines-gtk"
    for f in $app_files; do install -Dm644 "$f" "$P/$f"; done
    mkdir -p "$P/share/icons"
    cp -r share/icons/hicolor "$P/share/icons/"
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$P/share/applications" || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$P/share/icons/hicolor" || true
    echo "Installed the desktop app: $P/bin/inlines-gtk (also in your applications menu)"

    missing=$(ldd "$P/bin/inlines-gtk" 2>/dev/null | grep "not found" || true)
    if [ -n "$missing" ] || ! "$P/bin/inlines-gtk" --version >/dev/null 2>&1; then
        echo
        echo "The desktop app needs libraries that are missing or too old on this computer:"
        [ -n "$missing" ] && echo "$missing" | sed 's/^/  /'
        echo "Install them with:"
        deps_hint
    fi
fi

# A firewall that blocks InLines' ports is the usual reason other devices cannot connect.
if command -v firewall-cmd >/dev/null 2>&1 && [ "$(firewall-cmd --state 2>/dev/null)" = running ]; then
    echo
    echo "firewalld is running. To let your other devices connect, open InLines' ports:"
    echo "  sudo firewall-cmd --permanent --add-port=22100/tcp --add-port=22101/udp && sudo firewall-cmd --reload"
elif command -v systemctl >/dev/null 2>&1 && systemctl is-active --quiet ufw 2>/dev/null; then
    echo
    echo "ufw is active. To let your other devices connect, open InLines' ports:"
    echo "  sudo ufw allow 22100/tcp && sudo ufw allow 22101/udp"
fi

case ":$PATH:" in *":$P/bin:"*) ;; *) echo "Note: $P/bin is not in your PATH; add it to run 'inlines' by name." ;; esac
