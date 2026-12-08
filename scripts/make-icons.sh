#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Generate every platform's app icons from the project logo.
#   Input : Branding/inlines-logo.png (1024x1024, preferred) or
#           Branding/inlines-logo.svg, falling back to the placeholder
#           Branding/inlines-icon.svg
# The logo is not covered by the GPL: see Branding/README.md.
#   Needs : ImageMagick 7 (`magick`) or 6 (`convert`)
set -euo pipefail
cd "$(dirname "$0")/.."
SRC=Branding/inlines-logo.png
[ -f "$SRC" ] || SRC=Branding/inlines-logo.svg
[ -f "$SRC" ] || SRC=Branding/inlines-icon.svg
IM=$(command -v magick || command -v convert)
r() { "$IM" -background none -density 384 "$SRC" -resize "$1x$1" "$2"; }

# Apple (iOS + macOS asset catalog)
A=apple/Sources/Resources/Assets.xcassets/AppIcon.appiconset
mkdir -p "$A"
r 1024 "$A/icon-1024.png"
for s in 16 32 64 128 256 512 1024; do r $s "$A/mac-$s.png"; done

# Android (adaptive icon foreground + legacy)
for d in mdpi:48 hdpi:72 xhdpi:96 xxhdpi:144 xxxhdpi:192; do
  n=${d%%:*}; s=${d##*:}
  mkdir -p android/app/src/main/res/mipmap-$n
  r $s android/app/src/main/res/mipmap-$n/ic_launcher.png
  r $s android/app/src/main/res/mipmap-$n/ic_launcher_round.png
done
r 512 android/app/src/main/res/playstore-icon.png 2>/dev/null || true

# Linux (hicolor)
for s in 48 64 128 256 512; do
  mkdir -p linux/data/icons/hicolor/${s}x${s}/apps
  r $s linux/data/icons/hicolor/${s}x${s}/apps/app.inlines.InLines.png
done

# Windows (MSIX visual assets + .ico)
W=windows/InLines/Assets
mkdir -p "$W"
r 44  "$W/Square44x44Logo.png"
r 150 "$W/Square150x150Logo.png"
r 50  "$W/StoreLogo.png"
"$IM" -background none -density 384 "$SRC" -resize 310x150 -gravity center -extent 310x150 "$W/Wide310x150Logo.png"
"$IM" -background none -density 384 "$SRC" -resize 620x300 -gravity center -extent 620x300 "$W/SplashScreen.png"
"$IM" -background none -density 384 "$SRC" -define icon:auto-resize=256,64,48,32,16 "$W/InLines.ico"
echo "icons generated from $SRC"
