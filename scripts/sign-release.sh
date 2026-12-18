#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Signs a release on the owner's computer, so that no key is ever on GitHub
# (docs/RELEASING.md). After the Release workflow made the draft for vVERSION:
#
#   sh scripts/sign-release.sh 1.2.0 /path/to/inlines-android.jks
#
#   1. downloads the draft's files and checks them against its SHA256SUMS;
#   2. signs InLines-1.2.0-android-unsigned.apk with the Android release key
#      (apksigner in a container with no network; the key store is only read and
#      its password is typed when apksigner asks), and checks that the signing
#      certificate is the one in android/signing-certificate-sha256.txt;
#   3. writes SHA256SUMS again with the signed APK, and signs it with the
#      Solo-in-Code OpenPGP release key (gpg asks for its passphrase);
#   4. uploads InLines-1.2.0-android.apk, SHA256SUMS and SHA256SUMS.asc to the draft.
#
# Then check the draft on GitHub and press Publish.
#
#   sh scripts/sign-release.sh fingerprint /path/to/inlines-android.jks
#
# prints the Android key's certificate fingerprint (once, to publish it).
#
# Needs: gh (signed in), gpg with the release key, and Docker or Podman (or set
# APKSIGNER and KEYTOOL to the Android SDK's apksigner and Java's keytool).
set -eu
cd "$(dirname "$0")/.."

PGP_KEY=${INLINES_PGP_KEY:-E43521D944AE9BAA9FB2D11D08B65FB65CB1D806}  # the Solo-in-Code release key
REPO=Solo-in-Code/InLines
ALIAS=inlines

die() { echo "$*" >&2; exit 1; }

[ $# -eq 2 ] || die "Usage: sh scripts/sign-release.sh VERSION KEYSTORE   or   sh scripts/sign-release.sh fingerprint KEYSTORE"
mode=$1
keystore=$2
[ -f "$keystore" ] || die "The key store is not there: $keystore"
key_folder=$(cd "$(dirname "$keystore")" && pwd)
key_file=$(basename "$keystore")
case "$key_folder" in
    "$PWD"|"$PWD"/*) die "Keep the key store outside the InLines folder, where it could be committed by mistake." ;;
esac

# apksigner and keytool: from APKSIGNER/KEYTOOL, or in a container with no network
# that sees the key store's folder (read only) as /key and the work folder as /work.
engine=""
in_container() {  # in_container WORKDIR COMMAND ARGS...
    work_dir=$1; shift
    if [ -z "$engine" ]; then
        if command -v podman >/dev/null 2>&1; then engine=podman
        elif command -v docker >/dev/null 2>&1; then engine=docker
        else die "Install Docker or Podman, or set APKSIGNER and KEYTOOL (docs/RELEASING.md)."
        fi
        echo "Preparing apksigner ($engine) ..."
        "$engine" build -q -t inlines-apksigner -f scripts/apksigner.Dockerfile scripts >/dev/null
    fi
    if [ "$engine" = docker ] && [ "$(uname -s)" = Linux ]; then
        "$engine" run --rm -it --network none --user "$(id -u):$(id -g)" -e HOME=/tmp \
            -v "$key_folder:/key:ro" -v "$work_dir:/work" inlines-apksigner "$@"
    else
        "$engine" run --rm -it --network none -e HOME=/tmp \
            -v "$key_folder:/key:ro" -v "$work_dir:/work" inlines-apksigner "$@"
    fi
}
sign_apk() {  # sign_apk WORKDIR IN OUT
    if [ -n "${APKSIGNER:-}" ]; then
        "$APKSIGNER" sign --ks "$key_folder/$key_file" --ks-key-alias "$ALIAS" --v4-signing-enabled false \
            --out "$1/$3" "$1/$2"
    else
        in_container "$1" apksigner sign --ks "/key/$key_file" --ks-key-alias "$ALIAS" --v4-signing-enabled false \
            --out "/work/$3" "/work/$2"
    fi
}
apk_certificate() {  # apk_certificate WORKDIR APK -> the signer's SHA-256 fingerprint
    if [ -n "${APKSIGNER:-}" ]; then
        "$APKSIGNER" verify --print-certs "$1/$2"
    else
        in_container "$1" apksigner verify --print-certs "/work/$2"
    fi | sed -n 's/.*certificate SHA-256 digest: *//p' | head -n 1 | tr -d ': \r' | tr 'A-F' 'a-f'
}
key_certificate() {  # the key store's certificate fingerprint (keytool asks for the password; it stays visible)
    out=$(mktemp)
    if [ -n "${KEYTOOL:-}" ]; then
        "$KEYTOOL" -list -v -keystore "$key_folder/$key_file" -alias "$ALIAS" | tee "$out"
    else
        in_container "$PWD" keytool -list -v -keystore "/key/$key_file" -alias "$ALIAS" | tee "$out"
    fi >&2
    sed -n 's/^[[:space:]]*SHA256: *//p' "$out" | tr -d ': \r' | tr 'A-F' 'a-f'
    rm -f "$out"
}

if [ "$mode" = fingerprint ]; then
    fp=$(key_certificate)
    [ -n "$fp" ] || die "No certificate found for the key \"$ALIAS\"."
    echo
    echo "The certificate's SHA-256 fingerprint:"
    echo "$fp"
    echo
    echo "Add it as the last line of android/signing-certificate-sha256.txt and to the README (Checking a download)."
    exit 0
fi

version=$mode
tag="v$version"
expected=$(grep -v '^#' android/signing-certificate-sha256.txt | tr -d ': \n\r' | tr 'A-F' 'a-f')
[ -n "$expected" ] || die "android/signing-certificate-sha256.txt has no fingerprint yet: see docs/RELEASING.md (Once)."
command -v gh >/dev/null 2>&1 || die "Install GitHub's gh and sign in (gh auth login)."
command -v gpg >/dev/null 2>&1 || die "Install GnuPG."
gpg --list-secret-keys "$PGP_KEY" >/dev/null 2>&1 || die "The release key $PGP_KEY is not in this computer's GnuPG."
# Let GnuPG ask for the passphrase in this terminal: without GPG_TTY its prompt may never show,
# and signing stops with "Operation cancelled".
if [ -z "${GPG_TTY:-}" ] && tty -s; then GPG_TTY=$(tty); export GPG_TTY; fi
gpg-connect-agent updatestartuptty /bye >/dev/null 2>&1 || true
if command -v sha256sum >/dev/null 2>&1; then sha() { sha256sum "$@"; }; else sha() { shasum -a 256 "$@"; }; fi

work="$PWD/release-signing/$version"
[ ! -e "$work" ] || die "$work is there already: move it away first."
mkdir -p "$work"
echo "1. Downloading the draft $tag ..."
gh release download "$tag" --repo "$REPO" --dir "$work"
unsigned="InLines-$version-android-unsigned.apk"
signed="InLines-$version-android.apk"
[ -f "$work/$unsigned" ] || die "The draft has no $unsigned."
(cd "$work" && sha -c SHA256SUMS) || die "A download does not match the draft's SHA256SUMS: stop here."

echo
echo "2. Signing $unsigned (apksigner asks for the key store's password) ..."
sign_apk "$work" "$unsigned" "$signed"
got=$(apk_certificate "$work" "$signed")
if [ "$got" != "$expected" ]; then
    rm -f "$work/$signed"
    die "Signed with another key ($got), not InLines' ($expected): nothing uploaded."
fi
echo "   Signed with InLines' key: $got"

echo
echo "3. Signing the checksum list with the Solo-in-Code release key (gpg asks for its passphrase:"
echo "   SeedLock's release key, $PGP_KEY, not SaveKey for Desktop's) ..."
(cd "$work" && rm -f SHA256SUMS && sha InLines-* > SHA256SUMS && cat SHA256SUMS)
gpg --local-user "$PGP_KEY" --armor --detach-sign --output "$work/SHA256SUMS.asc" "$work/SHA256SUMS" ||
    die "GnuPG did not sign (wrong passphrase, or its prompt was closed): nothing uploaded. Move $work away and run this again."
gpg --verify "$work/SHA256SUMS.asc" "$work/SHA256SUMS"

echo
echo "4. Uploading to the draft ..."
gh release upload "$tag" --repo "$REPO" --clobber "$work/$signed" "$work/SHA256SUMS" "$work/SHA256SUMS.asc"
echo
echo "Done. Check the draft at https://github.com/$REPO/releases and press Publish."
