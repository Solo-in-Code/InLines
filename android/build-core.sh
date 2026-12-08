#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Rust core for Android and refresh the Kotlin bindings.
# Needs: rustup, the Android NDK (ANDROID_NDK_HOME), and cargo-ndk
#   cargo install cargo-ndk
set -euo pipefail
cd "$(dirname "$0")/.."
PROFILE=${PROFILE:-release}
FLAG=$([ "$PROFILE" = release ] && echo --release || echo)
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android >/dev/null
# 16 KB page alignment, required by Android 15+ devices and Google Play.
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --platform 26 \
  -o android/app/src/main/jniLibs build -p inlines-ffi --lib $FLAG
cargo build -p inlines-ffi --features bindgen --bin uniffi-bindgen $FLAG
cargo build -p inlines-ffi --lib $FLAG
LIB=target/$PROFILE/libinlines_ffi.so
[ -f "$LIB" ] || LIB=target/$PROFILE/libinlines_ffi.dylib
./target/$PROFILE/uniffi-bindgen generate --library "$LIB" --language kotlin \
  --out-dir android/app/src/main/java --config core/inlines-ffi/uniffi.toml --no-format
echo "Android core built into android/app/src/main/jniLibs"
