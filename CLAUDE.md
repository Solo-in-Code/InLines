<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# InLines

Post-quantum, peer-to-peer synchronization of KeePass (`.kdbx`) files between your own devices, with
no server or account. One Rust core (`core/`) holds every security decision; native apps for
iPhone, iPad and Mac (SwiftUI), Android (Jetpack Compose), Linux (GTK 4 + libadwaita, Rust) and
Windows (WinUI 3). Released: v1.0.0 (18 December 2026), on GitHub Releases.

## The SaveKey family

Four projects by Solo-in-Code. All four repositories are public: any session can read the others
with `git clone --depth 1 https://github.com/Solo-in-Code/<repo>` (writing to one needs that repo
attached to the session with push access).

| Project | Repository | What it is | Status |
|---|---|---|---|
| SaveKey for iPhone | [SaveKey-for-Iphone](https://github.com/Solo-in-Code/SaveKey-for-Iphone) | SwiftUI app. **The reference**: complete in every feature. | Released (v1.0.0, v1.1.0) |
| SaveKey for Android | [SaveKey-for-Android](https://github.com/Solo-in-Code/SaveKey-for-Android) | Kotlin, Jetpack Compose. Owns the shared engine (`core/`). | Released (v1.0.0, v1.1.0) |
| SaveKey for Desktop | [SaveKey-for-Desktop](https://github.com/Solo-in-Code/SaveKey-for-Desktop) | KeePass password manager for Linux, Windows and macOS (Kotlin, Compose for Desktop), with SaveKey for Android's engine. | Released (v1.0.0, v1.0.1) |
| InLines | [InLines](https://github.com/Solo-in-Code/InLines) | This repository. The SaveKey apps open the files it keeps in step. | Released (v1.0.0) |

**Parity rule.** SaveKey for iPhone is the reference. Android and Desktop follow it: same features,
same behaviour, same words, same database files. Anything one of them is missing, can't have on its
platform, or has that is unique to it is recorded in
[FEATURES.md](https://github.com/Solo-in-Code/SaveKey-for-Iphone/blob/main/FEATURES.md), the shared
feature list, kept in the SaveKey for iPhone repository. When in doubt about how something should
work, read the iPhone code (`Shared/`, `App/`, `Packages/KeePassCore/`), then Android's.

InLines is the family's sync tool, not a password manager, so it has no column in FEATURES.md. Its
apps follow the family's look instead: SaveKey's colours (slate `#283438` and ivory in dark mode,
grey and white in light mode, blue accent, green switches, orange icon tiles), the same Settings
layout (Appearance, Language, Block screenshots, About, License) and the same nine languages.

**Requests between projects** go as GitHub issues in the repository that has to act, linking back
to the one that asked (for example an engine change for Desktop is an issue in SaveKey for Android).

## How the parts fit

- **Core:** `core/inlines-core` (sync engine, TLS 1.3 with X25519MLKEM768 only, Ed25519 + ML-DSA-65
  identities, KDBX checks, versions, conflict copies) and `core/inlines-ffi` (UniFFI 0.28.3 bindings).
  Generated bindings are committed: `apple/Shared/Generated/`, `apple/FFI/` and
  `android/app/src/main/java/app/inlines/core/`; CI fails if Android's are stale.
- **Texts:** every platform's texts come from the tables in `i18n/strings_*.py`;
  `python3 i18n/make_strings.py` writes Android `strings.xml`, Apple `Localizable.strings` and
  `InfoPlist.strings`, and Linux `strings.rs`. Languages: en, de, es, fr, it, nb, nn, pt-BR, pt-PT.
  Words shared with SaveKey use SaveKey's translations. See `i18n/README.md`.
- **Look:** Android `ui/Theme.kt` and `ui/Grouped.kt`, Apple `Sources/Theme.swift`, Linux
  `linux/inlines-gtk/src/prefs.rs` (CSS for libadwaita 1.5 and 1.6+).
- **Vault folders:** Android keeps one folder per vault in its "InLines vaults" provider, Linux in
  `~/InLines Vaults`, Windows in `%USERPROFILE%\InLines Vaults`; they mark them with a hidden `.inlines-vault` file so a vault that is stopped
  and shared again reuses its folder.
- **Background:** Android runs a `connectedDevice` foreground service (starts at boot); Linux keeps
  running after its window closes and starts at login; iOS syncs while open, ~25 s after leaving,
  and in `BGAppRefreshTask` / `BGProcessingTask` runs; the Mac app stays in the menu bar; Windows
  stays in the notification area (`Services/Tray.cs`) and starts at sign-in (Run key).
- **Windows:** WinUI 3, .NET 10, Windows App SDK 2, unpackaged and self-contained; pages built in
  code like the Linux app's (`windows/InLines/Pages/`); texts via `L.Tr` from
  `Generated/Strings.cs`; C# bindings committed in `Generated/InLinesCore.cs`
  (`windows/build-core.ps1 -Bindings`; CI fails if stale). Published on GitHub only: the
  Microsoft Store is on hold (it asks for identity documents, like Google Play). The zips are
  unsigned, so Smart App Control blocks them (said in the README and release notes).
  `-p:InLinesStore=true` still builds a Store package (MSIX, startup task instead of the Run
  key), not built in CI; steps for later in `docs/APP_STORE.md`.

## Working agreements

- **Commits** as `Solo in Code <327895949+Solo-in-Code@users.noreply.github.com>`, with the Claude
  co-author trailer. Work on a branch, open the pull request with `gh api`, and merge it (merge
  commit) once its checks pass: Core and Linux, Android, Linux. The Apple workflow runs only by hand
  (`gh workflow run apple.yml --ref <branch>`): run it for changes under `apple/` before merging.
- **Test builds** come from GitHub Actions; send the owner direct artifact links
  (`…/actions/runs/<run>/artifacts/<id>`), since a re-run attempt hides the first attempt's
  downloads. Android: `inlines-android-test-apk`; Linux: `inlines-linux-x86_64` (universal package
  for every distribution, Arch included) and `inlines-linux-flatpak`; Apple: `InLines-mac.zip` and
  `InLines-unsigned.ipa`; Windows: `InLines-windows-x64.zip` and `InLines-windows-arm64.zip` (these
  four are uploaded as they are, `archive: false`, so they download without an extra zip around them).
- **Releases**: `python3 scripts/version.py set <version>` and a `CHANGELOG.md` section, then a
  `v<version>` tag; the Release workflow builds a draft GitHub release (APK unsigned). The owner
  signs it on their own computer with `scripts/sign-release.sh` (Android key; `SHA256SUMS` with the
  Solo-in-Code OpenPGP key `E435 21D9 … 5CB1 D806`, shared with SeedLock) and publishes it
  (`docs/RELEASING.md`). No key is ever on GitHub.
- A job that failed on a mirror or runner hiccup (an apt 404, a queued macOS runner) is re-run once.
- **Keys and secrets:** never ask for or handle private keys or their passwords.
- **Licence:** GPL-3.0-or-later with an app-store permission (`APP_STORE_EXCEPTION.md`); the InLines
  logo is excluded (`Branding/README.md`). Files carry SPDX headers (`REUSE.toml`).
- **Rust** is pinned in `rust-toolchain.toml` (1.98.1; 1.97 cannot build macros with Xcode 27).
- The owner uses **Arch Linux** (Gufw firewall), a Xiaomi Mi 8 and a Samsung Galaxy XCover 5, an
  iPhone, and a Mac with Xcode 27.

## Later (decided, waiting)

- **Windows code signing.** The zips stay unsigned for now (Smart App Control blocks them). The
  chosen route is the SignPath Foundation: free for open-source projects, signs in its own service
  so no key is on GitHub, the certificate names SignPath Foundation as publisher, and a new
  signature may still need time to earn Smart App Control's trust. Needs the owner's application,
  a published code-signing policy, and two-step sign-in on SignPath and GitHub.
- **Microsoft Store.** On hold: Partner Center asks for identity documents. The Store package and
  the owner's steps are ready (`docs/APP_STORE.md`); once InLines is live there, README,
  `windows/README.md` and the release notes link to it.

## Building and checking

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 i18n/make_strings.py --check        # translations up to date, every Swift text translated
android/build-core.sh                       # Rust core for Android (then ./gradlew assembleDebug)
apple/scripts/build-core.sh                 # Rust core XCFramework (then Xcode: InLines Free)
sh linux/test-package.sh full                # inside a clean distribution container, as CI tests the Linux package
```
