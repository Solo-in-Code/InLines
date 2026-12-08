#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Writes every platform's app icon files from the logo masters in Branding/
# (drawn by Branding/make_logo.py). The images are covered by Branding/README.md,
# not by the GPL.
# Needs: rsvg-convert (librsvg) and ImageMagick (`magick` or `convert`).
set -euo pipefail
cd "$(dirname "$0")/.."
ICON=Branding/inlines-icon.svg
FG=Branding/inlines-icon-foreground.svg
IM=$(command -v magick || command -v convert)
command -v rsvg-convert >/dev/null || { echo "needs rsvg-convert"; exit 1; }
r()  { rsvg-convert -w "$1" -h "$1" -o "$2" "$ICON"; }
rf() { rsvg-convert -w "$1" -h "$1" -o "$2" "$FG"; }

# Apple (iOS + macOS asset catalog)
A=apple/Sources/Resources/Assets.xcassets/AppIcon.appiconset
mkdir -p "$A"
r 1024 "$A/icon-1024.png"
for s in 16 32 64 128 256 512 1024; do r $s "$A/mac-$s.png"; done

# Android: legacy icons (Android 7 and older) + adaptive icon foreground (8+)
RES=android/app/src/main/res
for d in mdpi:48:108 hdpi:72:162 xhdpi:96:216 xxhdpi:144:324 xxxhdpi:192:432; do
  IFS=: read -r n s f <<<"$d"
  mkdir -p $RES/mipmap-$n
  r $s $RES/mipmap-$n/ic_launcher.png
  r $s $RES/mipmap-$n/ic_launcher_round.png
  rf $f $RES/mipmap-$n/ic_launcher_foreground.png
done
mkdir -p $RES/mipmap-anydpi-v26 $RES/values
for name in ic_launcher ic_launcher_round; do
  cat > $RES/mipmap-anydpi-v26/$name.xml <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
</adaptive-icon>
XML
done
cat > $RES/values/ic_launcher_background.xml <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#283438</color>
</resources>
XML
r 512 $RES/playstore-icon.png

# Linux (hicolor)
for s in 48 64 128 256 512; do
  mkdir -p linux/data/icons/hicolor/${s}x${s}/apps
  r $s linux/data/icons/hicolor/${s}x${s}/apps/app.inlines.InLines.png
done
mkdir -p linux/data/icons/hicolor/scalable/apps
cp "$ICON" linux/data/icons/hicolor/scalable/apps/app.inlines.InLines.svg

# Windows (MSIX visual assets + .ico)
W=windows/InLines/Assets
mkdir -p "$W"
r 44  "$W/Square44x44Logo.png"
r 150 "$W/Square150x150Logo.png"
r 50  "$W/StoreLogo.png"
WM=Branding/inlines-wordmark.svg
T=$(mktemp -d)
rsvg-convert -h 70 -o "$T/w.png" "$WM";  "$IM" "$T/w.png" -background '#283438' -gravity center -extent 310x150 "$W/Wide310x150Logo.png"
rsvg-convert -h 140 -o "$T/s.png" "$WM"; "$IM" "$T/s.png" -background '#283438' -gravity center -extent 620x300 "$W/SplashScreen.png"
for s in 16 32 48 64 256; do r $s "$T/i$s.png"; done
"$IM" "$T"/i16.png "$T"/i32.png "$T"/i48.png "$T"/i64.png "$T"/i256.png "$W/InLines.ico"
rm -rf "$T"
echo "icons written from $ICON"
