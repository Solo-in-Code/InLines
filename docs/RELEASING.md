<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Releasing InLines

A release is built by GitHub Actions from a version tag and put on a **draft**
release page: you look at it, then publish it. Nothing is published by itself.

The draft has the Android APK, the Linux package and Flatpak, the Mac app, the
unsigned iPhone app, `SHA256SUMS`, and the version's notes from
[CHANGELOG.md](../CHANGELOG.md). Windows is not part of releases yet.

## Once: the Android release key

Test APKs are signed with a public key (`android/app/debug.keystore`). Releases
need your own private key, which only you have. Make it on your computer:

```sh
keytool -genkeypair -v -keystore inlines-release.jks -alias inlines \
  -keyalg RSA -keysize 4096 -validity 10000
```

Keep `inlines-release.jks` and its passwords safe, with a backup: every update
of the app must be signed with the same key, and a lost key cannot be replaced.
Never commit it.

Then give it to the release workflow as four repository secrets (*Settings ›
Secrets and variables › Actions › New repository secret*), or with `gh`:

```sh
base64 -w0 inlines-release.jks | gh secret set ANDROID_KEYSTORE_BASE64   # macOS: base64 -i inlines-release.jks
gh secret set ANDROID_KEYSTORE_PASSWORD
gh secret set ANDROID_KEY_ALIAS          # inlines
gh secret set ANDROID_KEY_PASSWORD
```

The release app is `app.inlines`; test APKs are `app.inlines.test`. They install
side by side and do not share vaults or pairings.

## Each release

1. Optional trial: *Actions › Release › Run workflow*. Everything is built (the
   APK signed with the test key) and kept as the artifact
   `inlines-release-trial`; nothing is published.
2. Set the version everywhere (build numbers go up by one):

   ```sh
   python3 scripts/version.py set 1.2.0       # a pre-release: 1.2.0-beta.1
   ```

3. In `CHANGELOG.md`, rename `## Unreleased` to `## 1.2.0` (and start a new
   empty `## Unreleased` above it).
4. Open a pull request, let the checks pass (run the Apple workflow too), merge.
5. Tag the merge and push the tag:

   ```sh
   git checkout main && git pull
   git tag v1.2.0 && git push origin v1.2.0
   ```

6. *Actions › Release* builds everything (about 45 minutes). It stops at once
   if a version in the repository differs from the tag.
7. Open the draft on the *Releases* page, check it, and press **Publish**. A
   version with a dash (`1.2.0-beta.1`) is marked as a pre-release.
