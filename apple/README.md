# InLines for iPhone, iPad and Mac

One native SwiftUI app for iOS, iPadOS and macOS, built on the Rust core
(`core/`) through a static XCFramework.

There are **two Xcode projects**. They build the same sources and differ only
in signing and distribution settings:

| Project | Config | Bundle ID | For |
|---|---|---|---|
| `free.xcodeproj` | `Config/Free.xcconfig` | `app.inlines.free` | Installing directly on your own devices, without the App Store |
| `InLines.xcodeproj` | `Config/AppStore.xcconfig` | `app.inlines.InLines` | App Store and TestFlight distribution |

Because the bundle IDs differ, both editions can be installed side by side.

## 1. Build the Rust core (once, and after core changes)

Requirements: macOS with Xcode 16 or later, and [rustup](https://rustup.rs).

```sh
apple/scripts/build-core.sh
```

This produces `apple/Frameworks/InLinesCoreFFI.xcframework` and refreshes the
generated Swift bindings in `apple/Sources/Generated/`.

## 2a. Free edition (no App Store)

1. Open `apple/free.xcodeproj`.
2. **Mac:** pick *My Mac* and press Run. The app is signed to run locally;
   no Apple account is needed.
3. **iPhone/iPad:** in *Signing & Capabilities*, choose your team (a free
   Apple ID works), connect the device, press Run.
   With a free Apple ID, iOS requires re-signing every 7 days; a paid
   developer account, [AltStore](https://altstore.io) or
   [SideStore](https://sidestore.io) avoids this. Builds can also be shared as
   an `.ipa` for those tools (Product › Archive › Distribute › Custom ›
   Development/Ad Hoc).

## 2b. App Store edition

1. Open `apple/InLines.xcodeproj`.
2. Set `DEVELOPMENT_TEAM` in `Config/AppStore.xcconfig` (or in Xcode).
3. Register the bundle ID `app.inlines.InLines` in App Store Connect.
4. Product › Archive, then upload.
5. **Export compliance:** the app uses encryption (TLS 1.3, ML-KEM, ML-DSA)
   for its core function. Answer App Store Connect's encryption questions
   accordingly; open-source encryption may require a notification under the
   U.S. EAR (§742.15(b)). See `docs/APP_STORE.md`.
6. `PrivacyInfo.xcprivacy` declares no tracking and no collected data.

## Where your databases live

* **iPhone/iPad:** by default each vault is a folder in *Files › On My
  iPhone › InLines*. KeePassium, Strongbox and other KeePass apps can open
  the `.kdbx` there **in place**, so edits sync back. You can also pick any
  other folder; access is kept with a security-scoped bookmark stored in the
  Keychain.
* **Mac:** any folder you choose. The app is sandboxed and only sees folders
  you pick.

## Background sync on iOS

iOS does not let apps stay connected in the background, so InLines syncs:

- while it is open;
- for about 25 seconds after you leave it (`beginBackgroundTask`), so a change
  you just saved still reaches your other devices;
- when iOS wakes it: short runs of about 22 seconds (`BGAppRefreshTask`) and
  longer runs of up to 2 minutes when the phone is idle, usually at night
  while charging (`BGProcessingTask`). iOS decides when; it also launches
  InLines for these if it was not running.

Background App Refresh must be on for InLines (Settings → General), Low Power
Mode pauses it, and closing InLines from the app switcher stops it until you
open it again. Changes made on other devices meanwhile wait there; nothing is
lost. The Mac app keeps running from the menu bar.

## Regenerating the Xcode projects

The projects use Xcode 16's synchronized folders, so new files in `Sources/`
are picked up automatically. If you change project-level structure, edit and
run `python3 apple/scripts/gen_xcodeproj.py`.
