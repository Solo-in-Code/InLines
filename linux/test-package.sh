#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs the Linux package in a clean distribution container and runs it (used by CI).
#   sh linux/test-package.sh full|cli
set -eu
mode="${1:-full}"
cd /work
tar xzf InLines-linux-x86_64.tar.gz
cd InLines-linux-x86_64
if [ "$mode" = cli ]; then PREFIX=/tmp/p sh install.sh --cli-only; else PREFIX=/tmp/p sh install.sh; fi
/tmp/p/bin/inlines --version
/tmp/p/bin/inlines --data /tmp/node --name ci id
if [ "$mode" = full ]; then
    if ldd /tmp/p/bin/inlines-gtk | grep "not found"; then echo "missing libraries"; exit 1; fi
    /tmp/p/bin/inlines-gtk --version
    test -f /tmp/p/share/applications/app.inlines.InLines.desktop
    test -f /tmp/p/share/icons/hicolor/256x256/apps/app.inlines.InLines.png
fi
PREFIX=/tmp/p sh install.sh --remove
test ! -e /tmp/p/bin/inlines
. /etc/os-release
echo "OK on $PRETTY_NAME ($mode)"
