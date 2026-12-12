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

On iPhone and iPad the app embeds a second target, **InLinesFiles** (a File
Provider extension, `apple/FileProvider/`): the "InLines" location in the Files
app. The app and the extension share an **App Group** (`group.<bundle ID>`)
that holds the vaults kept inside InLines, the node's data and, in the
Keychain, the node's keys. Code used by both is in `apple/Shared/`.

To build with your own bundle ID, change `INLINES_APP_ID` in the xcconfig, not
the target's settings in Xcode: the extension (`<bundle ID>.files`) and the
App Group follow it.

## 1. Build the Rust core (once, and after core changes)

Requirements: macOS with Xcode 16 or later, and [rustup](https://rustup.rs).

```sh
apple/scripts/build-core.sh
```

This produces `apple/Frameworks/InLinesCoreFFI.xcframework` and refreshes the
generated Swift bindings in `apple/Shared/Generated/`.

## 2a. Free edition (no App Store)

1. Open `apple/free.xcodeproj`.
2. **Mac:** pick *My Mac* and press Run. The app is signed to run locally;
   no Apple account is needed.
3. **iPhone/iPad:** in *Signing & Capabilities*, choose your team (a free
   Apple ID works) for both targets, *InLines Free* and *InLinesFiles*,
   connect the device, press Run. Xcode registers the App Group for you.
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

* **iPhone/iPad:** by default each vault is a folder in the **InLines**
  location of the Files app (*Files › Browse › InLines*). SaveKey, KeePassium,
  Strongbox and other KeePass apps open the `.kdbx` there **in place**. Every
  save goes through InLines' Files extension, which iOS starts even when the
  InLines app is closed: it writes the database into the vault and sends it to
  your other devices right away. When a database is opened from there, the
  extension first gives your other devices a few seconds to hand over a newer
  version (iOS asks the extension only when its own copy is missing or out of
  date). Vaults that earlier versions kept in *On My iPhone › InLines* are
  moved there when the app is first opened.
  You can also pick any other folder ("Use an existing folder…"); access is
  kept with a security-scoped bookmark stored in the Keychain. Such vaults
  sync as before: while InLines runs, not on every save.
* **Mac:** like Linux, *Add › New vault* offers **Inside InLines Vaults** (a
  new folder per vault in your InLines Vaults folder) and **Outside InLines
  Vaults** (any folder you pick). The app is sandboxed and only sees folders
  you pick, so it asks once for the InLines Vaults folder (for example
  `~/InLines Vaults`); *Change InLines Vaults folder…* picks another one for
  new vaults. Shared vaults can be kept there too (*Keep in InLines Vaults*).

## Background sync on iOS

iOS does not let apps stay connected in the background. Vaults in the InLines
location are sent on every save by the Files extension (above). Besides that,
InLines syncs:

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

Only one process runs the node at a time: the app holds a lock file in the App
Group while its node is open, and closes the node when it leaves the screen,
so the extension can run one; the app waits for (and asks to stop) an
extension run when it is opened.

## Regenerating the Xcode projects

The projects use Xcode 16's synchronized folders, so new files in `Sources/`
(app), `FileProvider/` (extension) and `Shared/` (both) are picked up
automatically. If you change project-level structure, edit and
run `python3 apple/scripts/gen_xcodeproj.py`.
