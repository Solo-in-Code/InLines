# Store submission notes

## License

In Lines is GPL-3.0-or-later. Store distribution relies on the section 7 permission in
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

* Replace `Identity Name/Publisher` in `Package.appxmanifest` with the values
  from Partner Center.
* Capabilities used: `internetClientServer`, `privateNetworkClientServer`,
  `runFullTrust`.
