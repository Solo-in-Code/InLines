#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Rust core as InLinesCoreFFI.xcframework (iOS device, iOS
# simulator, macOS universal). Run on a Mac with Xcode and rustup:
#
#   apple/scripts/build-core.sh            # release
#   PROFILE=debug apple/scripts/build-core.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT=$(pwd)
PROFILE=${PROFILE:-release}
FLAG=$([ "$PROFILE" = release ] && echo --release || echo)
OUT=apple/Frameworks/InLinesCoreFFI.xcframework
export IPHONEOS_DEPLOYMENT_TARGET=17.0 MACOSX_DEPLOYMENT_TARGET=14.0

TARGETS="aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios aarch64-apple-darwin x86_64-apple-darwin"

# Build with the Rust version in rust-toolchain.toml, through rustup (it can add the iPhone
# targets; Homebrew's Rust cannot). Mixing two Rust installations breaks the build.
command -v rustup >/dev/null || { echo "rustup is needed: https://rustup.rs (if Rust came from Homebrew: brew uninstall rust)" >&2; exit 1; }
WANT=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
rustup toolchain install "$WANT" --profile minimal --component rustfmt,clippy >/dev/null
for tool in cargo rustc; do
  have=$($tool --version | awk '{print $2}')
  if [ "$have" != "$WANT" ]; then
    echo "$tool is $have ($(command -v $tool)), but InLines builds with Rust $WANT through rustup." >&2
    echo "Another Rust installation comes first in PATH. If it is Homebrew's: brew uninstall rust, then open a new Terminal." >&2
    exit 1
  fi
done
echo "Rust $WANT ($(command -v cargo))"
rustup target add --toolchain "$WANT" $TARGETS >/dev/null
for t in $TARGETS; do
  echo "== $t"
  cargo build -p inlines-ffi --lib $FLAG --target "$t"
done

# Regenerate the Swift bindings from the host library so they always match.
cargo build -p inlines-ffi --features bindgen --bin uniffi-bindgen $FLAG
cargo build -p inlines-ffi --lib $FLAG
GEN=$(mktemp -d)
./target/$PROFILE/uniffi-bindgen generate --library ./target/$PROFILE/libinlines_ffi.dylib \
  --language swift --out-dir "$GEN" --config core/inlines-ffi/uniffi.toml
cp "$GEN/InLinesCore.swift" apple/Sources/Generated/InLinesCore.swift
cp "$GEN/InLinesCoreFFI.h" apple/FFI/InLinesCoreFFI.h
sed 's/^module InLinesCoreFFI/module InLinesCoreFFI/' "$GEN/InLinesCoreFFI.modulemap" > apple/FFI/module.modulemap

L=target/xcf; rm -rf $L; mkdir -p $L/ios $L/sim $L/mac $L/headers
cp apple/FFI/InLinesCoreFFI.h apple/FFI/module.modulemap $L/headers/
cp target/aarch64-apple-ios/$PROFILE/libinlines_ffi.a $L/ios/
lipo -create target/aarch64-apple-ios-sim/$PROFILE/libinlines_ffi.a target/x86_64-apple-ios/$PROFILE/libinlines_ffi.a -output $L/sim/libinlines_ffi.a
lipo -create target/aarch64-apple-darwin/$PROFILE/libinlines_ffi.a target/x86_64-apple-darwin/$PROFILE/libinlines_ffi.a -output $L/mac/libinlines_ffi.a

rm -rf "$OUT"
xcodebuild -create-xcframework \
  -library $L/ios/libinlines_ffi.a -headers $L/headers \
  -library $L/sim/libinlines_ffi.a -headers $L/headers \
  -library $L/mac/libinlines_ffi.a -headers $L/headers \
  -output "$OUT"
echo "built $OUT"
