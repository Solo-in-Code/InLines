# In Lines for Android

Native Kotlin + Jetpack Compose app on top of the Rust core (through UniFFI/JNA).

## Build

Requirements: Android Studio (or the Android SDK + JDK 17), the Android NDK,
[rustup](https://rustup.rs) and `cargo install cargo-ndk`.

```sh
android/build-core.sh          # builds libinlines_ffi.so for arm64/armv7/x86_64
cd android && ./gradlew assembleDebug   # or open the folder in Android Studio
```

(`gradle wrapper` creates `./gradlew` if it is missing.)

## How your databases are reached

Vaults live in the app's private storage. In Lines publishes them through a
**Documents provider**: in KeePassDX, Keepass2Android or any app that uses the
system file picker, choose **In Lines vaults** and open the `.kdbx` file. The
KeePass app reads and saves it **in place**, and In Lines notices the change
when the file is closed. Neither app needs any storage permission, and other
apps can only reach files you explicitly pick.

You can also import an existing database into a vault from the vault screen.

## Security notes

* Keys: the identity seed and storage key are encrypted with a non-exportable
  AES-256-GCM key in the Android Keystore (StrongBox when available) and kept
  in no-backup storage. `allowBackup=false` and the data-extraction rules
  exclude everything from cloud backup and device transfer.
* `FLAG_SECURE` keeps pairing codes out of screenshots and the recents screen.
* No Google Play services: QR scanning uses ZXing, so the app can ship on
  F-Droid.

## Background sync

The node runs while the app is open and for ~20 s after you leave it. Android
`WorkManager` runs a short sync pass about every 15 minutes in the background.
