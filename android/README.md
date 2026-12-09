# InLines for Android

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

Vaults live in the app's private storage. InLines publishes them through a
**Documents provider**: in KeePassDX, Keepass2Android or any app that uses the
system file picker, choose **InLines vaults** and open the `.kdbx` file. The
KeePass app reads and saves it **in place**, and InLines notices the change
when the file is closed. Neither app needs any storage permission, and other
apps can only reach files you explicitly pick.

You can also import an existing database into a vault from the vault screen.

## Security notes

* Keys: the identity seed and storage key are encrypted with a non-exportable
  AES-256-GCM key in the Android Keystore (StrongBox when available) and kept
  in no-backup storage. `allowBackup=false` and the data-extraction rules
  exclude everything from cloud backup and device transfer.
* `FLAG_SECURE` keeps pairing codes out of screenshots and the recents screen
  (Settings → Block screenshots, on by default).
* No Google Play services: QR scanning uses ZXing, so the app can ship on
  F-Droid.

## Background sync

With **Settings → Synchronize in the background** (on by default), InLines keeps
running in a foreground service with a small notification, so changes from
your other devices arrive within seconds while the app is closed. It starts
again after the phone restarts or InLines is updated. The service type is
`connectedDevice` (connections to your own devices over the network): unlike
`dataSync`, it has no daily time limit and may start at boot on Android 15+.

Phone makers stop background apps in their own ways. Set **Settings → Battery
use** to *Not restricted*; on Xiaomi (MIUI, HyperOS) also turn on **Autostart**
for InLines, and on Samsung add it to **Never sleeping apps**.

With the setting off, the node runs while the app is open and for ~20 s after
you leave it, and `WorkManager` runs a short sync pass about every 15 minutes.

## Languages

English, German, Spanish, French, Italian, Norwegian (Bokmål and Nynorsk) and Portuguese (Brazil
and Portugal), the same as SaveKey. **Settings → Language** changes the language of InLines only
(on Android 13+ also in Android Settings › Apps › InLines › Language). The texts come from
[`i18n/`](../i18n/README.md).

## Vault folders

Each vault folder created by InLines holds a hidden `.inlines-vault` file with
the vault's ID (never shown to KeePass apps, never synchronized). After *Stop
synchronizing*, the folder stays on the phone unless you choose to delete it;
if the same vault is shared with the phone again, that folder is used again
instead of a new "Name 2" copy. Folders no vault uses are listed under
**Vaults → Folders not synchronized**, where they can be deleted.
