<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Releasing InLines

GitHub Actions builds a release from a version tag and puts it on a **draft**
release page. The keys never go to GitHub: on your own computer,
`scripts/sign-release.sh` signs the Android app and the checksum list, and
uploads them to the draft. Then you publish it. Nothing is published by itself.

The draft has the Android APK (unsigned until you sign it), the Linux package
and Flatpak, the Mac app, the unsigned iPhone app, the Windows app (x64 and
ARM64 zips), `SHA256SUMS`, and the version's notes from
[CHANGELOG.md](../CHANGELOG.md).

Two keys, both kept only by you:

| Key | Signs | Expires |
|---|---|---|
| **Solo-in-Code release key** (OpenPGP, the one SeedLock's releases use), fingerprint `E435 21D9 44AE 9BAA 9FB2  D11D 08B6 5FB6 5CB1 D806` | `SHA256SUMS`, so anyone can check that every download comes from you | Every two years: extend it (below) |
| **InLines' Android key** (`inlines-android.jks`) | The APK; Android installs an update only with the same key | Never in practice (100 years) |

## Once

### The Solo-in-Code name on the release key

The key that signs SeedLock's releases signs InLines' too. Give it a second
name, so it reads as the key of all of Solo-in-Code's projects. Its fingerprint
does not change, so nothing in SeedLock changes:

```sh
gpg --quick-add-uid E43521D944AE9BAA9FB2D11D08B65FB65CB1D806 "Solo-in-Code releases <ADDRESS>"
gpg --quick-set-primary-uid E43521D944AE9BAA9FB2D11D08B65FB65CB1D806 "Solo-in-Code releases <ADDRESS>"
gpg --armor --export E43521D944AE9BAA9FB2D11D08B65FB65CB1D806 > release-key.asc
```

(`ADDRESS` is an email address for Solo-in-Code; it is public, as the key's
first address is.) Then put that `release-key.asc` in place of
`docs/release-key.asc` here **and** in SeedLock's repository, upload it at
[keys.openpgp.org/upload](https://keys.openpgp.org/upload), and confirm the new
address with the link in the email it sends.

### InLines' Android key

Make it on your computer, in a folder outside the InLines repository (for
example on the encrypted USB stick that keeps SeedLock's keys). `keytool` comes
with Java (Arch: `sudo pacman -S jdk-openjdk`; Mac: `brew install openjdk`):

```sh
keytool -genkeypair -v -keystore inlines-android.jks -alias inlines \
  -keyalg RSA -keysize 4096 -validity 36500 -dname "CN=Solo-in-Code"
```

It asks for a password twice: a strong one from your password manager (the key
has the same password). What `-dname` says is inside every copy of the app, for
everyone to read.

Keep two copies (the USB stick and your password manager, with the password):
if the key is lost, no update can ever be installed over the app; if it is
stolen, someone could sign an app that Android takes as an update of InLines.
Never put it in the repository (`.gitignore` leaves out `*.jks`).

Then publish its fingerprint:

```sh
sh scripts/sign-release.sh fingerprint /path/to/inlines-android.jks
```

Add the fingerprint it shows as the last line of
`android/signing-certificate-sha256.txt` and commit it.
`scripts/sign-release.sh` refuses to upload an APK signed with any other key.

### What the signing script needs

Docker or Podman (it runs `apksigner` from Debian's packages, with no network
while the key is there), GitHub's `gh` signed in (`gh auth login`), and GnuPG
with the release key. With the Android SDK installed, it can use that instead
of a container: set `APKSIGNER` to its `apksigner` and `KEYTOOL` to `keytool`.

## Each release

1. Optional trial: *Actions › Release › Run workflow*. Everything is built (the
   APK signed with the public test key, to try on a phone) and kept as the
   artifact `inlines-release-trial`; nothing is published.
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

6. *Actions › Release* builds everything (about 45 minutes) and makes the
   draft. It stops at once if a version in the repository differs from the tag.
7. Sign it on your computer, with the USB stick in:

   ```sh
   sh scripts/sign-release.sh 1.2.0 /path/to/inlines-android.jks
   ```

   It downloads the draft and checks it, signs the APK (`apksigner` asks for the
   Android key's password), signs `SHA256SUMS` (`gpg` asks for the release
   key's passphrase: SeedLock's release key, which also has the Solo-in-Code
   name; not SaveKey for Desktop's key, which is a different one), and uploads `InLines-1.2.0-android.apk`, `SHA256SUMS` and
   `SHA256SUMS.asc` to the draft. Its working folder, `release-signing/`, is
   never committed; delete it afterwards.
8. Open the draft on the *Releases* page, check it, and press **Publish**. A
   version with a dash (`1.2.0-beta.1`) is marked as a pre-release.

## Every two years: extend the release key

It expires on 9 October 2028. Before then, on the computer that has it:

```sh
gpg --quick-set-expire E43521D944AE9BAA9FB2D11D08B65FB65CB1D806 2y
gpg --quick-set-expire E43521D944AE9BAA9FB2D11D08B65FB65CB1D806 2y '*'
gpg --armor --export E43521D944AE9BAA9FB2D11D08B65FB65CB1D806 > release-key.asc
```

Put `release-key.asc` in place of `docs/release-key.asc` here and in SeedLock,
and upload it to keys.openpgp.org again. Signatures made before keep checking
as good.
