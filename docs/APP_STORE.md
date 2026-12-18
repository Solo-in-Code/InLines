# Store submission notes

## License

InLines is GPL-3.0-or-later. Store distribution relies on the section 7 permission in
[`APP_STORE_EXCEPTION.md`](../APP_STORE_EXCEPTION.md): every store listing must link to the source
code (<https://github.com/Solo-in-Code/InLines>), and every app shows links to the source, the
license and that permission (Security/About screen). Builds published by anyone other than the In
Lines project must use another name and icon (see [`Branding/README.md`](../Branding/README.md)).

## Apple App Store (`apple/InLines.xcodeproj`)

* **Bundle ID:** `app.inlines.InLines` (the free edition uses `app.inlines.free`).
* **Privacy nutrition label:** *Data Not Collected*. The app has no analytics,
  no accounts and no servers. `PrivacyInfo.xcprivacy` declares file-timestamp
  (C617.1, 3B52.1) and system-boot-time (35F9.1) API use by the Rust core.
* **Encryption / export compliance:** the app uses encryption for its core
  function (TLS 1.3 with ML-KEM, ML-DSA signatures). When App Store Connect
  asks, answer that the app uses encryption that is not exempt only for
  authentication, and complete the export documentation. Because the source
  code is publicly available, the U.S. EAR (§742.15(b)) requires a one-time
  e-mail notification to BIS and the ENC Encryption Request Coordinator.
  France also requires a declaration for distribution there. Check the
  current rules before submitting; this note is not legal advice.
* **Local network:** `NSLocalNetworkUsageDescription` and
  `NSBonjourServices` (`_inlines._tcp`) are set. UDP broadcast discovery on
  iOS would need the `com.apple.developer.networking.multicast` entitlement,
  which Apple must approve; the app works without it using Bonjour.
* **Review notes:** tell reviewers that pairing needs two devices running In
  Lines, and provide a short screen recording.

## Google Play / F-Droid (`android/`)

* The app contains no proprietary dependencies (ZXing for QR codes, no Play
  services), so it qualifies for F-Droid.
* Data safety form: no data collected or shared; data is encrypted in transit.

## Microsoft Store (`windows/`)

**On hold (December 2026):** Partner Center asks for personal identity
documents, as Google Play does, so InLines for Windows is published on GitHub
only for now. The Store package can still be built (`-p:InLinesStore=true`;
the Windows workflow no longer builds it) and the steps below stay for later.

The Store app is the Windows app packaged as MSIX (`-p:InLinesStore=true`):
Microsoft signs it, so Smart App Control lets it run, and the Store keeps it
up to date. The GitHub zips stay as they are, unsigned.

### Once: the account and the name

1. Open <https://storedeveloper.microsoft.com>, choose **Get started for
   free** › **Individual developer**, and sign in with your Microsoft account
   (with two-step verification on). Registration is free for individuals.
2. In Partner Center: **Apps and games › New product › MSIX or PWA app**, and
   reserve the name **InLines** (if it is taken, tell Claude which name you
   reserved instead).
3. Open the app's **Product management › Product identity** page. It shows
   three values; they are public, not secrets. Send them to Claude, or put
   them in `windows/InLines/Package.appxmanifest`:
   * `Package/Identity/Name` › `Identity Name="…"`
   * `Package/Identity/Publisher` (starts with `CN=`) › `Identity Publisher="…"`
   * `Package/Properties/PublisherDisplayName` › `<PublisherDisplayName>`

### Each version: the upload files

Build both packages on Windows from the release tag, so the Store version is
the GitHub version (`dotnet build windows/InLines/InLines.csproj -c Release
-p:Platform=x64 -r win-x64 -p:InLinesStore=true`, then the same with ARM64 and
`win-arm64`): `dist/store/` then holds
`InLines_<version>.0_x64.msixupload` and `…_arm64.msixupload`.

### Each version: the submission

In Partner Center, open InLines and start a submission (**Start update** for
later versions):

* **Pricing and availability:** Free; all markets.
* **Properties:** category *Utilities & tools* (subcategory *Security* if
  offered); privacy policy URL
  <https://github.com/Solo-in-Code/InLines/blob/main/docs/PRIVACY.md>; website
  <https://github.com/Solo-in-Code/InLines>; support contact: the repository's
  issues page.
* **Age ratings:** fill in the questionnaire (no user content, no purchases,
  no sharing of personal data).
* **Packages:** upload both `.msixupload` files.
* **Store listings** (English first; other languages can follow):
  * Description: *InLines keeps your KeePass databases (.kdbx) in step
    between your own devices: directly from device to device, with no server,
    no account and no cloud. Connections use TLS 1.3 with post-quantum key
    exchange (ML-KEM) and devices prove who they are with Ed25519 and ML-DSA.
    Every received database is checked before it replaces anything, and
    earlier versions are kept. Free and open source (GPL-3.0-or-later):
    https://github.com/Solo-in-Code/InLines*
  * At least one screenshot (1366×768 or larger): the Vaults and Devices pages.
  * Logo: the Store uses the package's icons.
* **Submission options › Notes for certification:** *InLines synchronizes
  KeePass files between the user's own paired devices. Testing pairing needs
  a second device running InLines (Windows, Linux, Mac, iPhone or Android);
  without one, the app can be checked on its own: create a vault and look at
  Devices and Settings. runFullTrust: InLines is a WinUI 3 desktop app; it
  listens for and opens TCP connections to the user's paired devices, keeps
  running in the notification area and starts at sign-in through the
  package's startup task.*
* **Submit.** Certification usually takes a few days. Once InLines is live,
  send Claude the Store link: README, the Windows README and the release notes
  then point to it.
