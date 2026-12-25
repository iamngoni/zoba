#!/bin/bash
#
#  Zoba
#  package.sh
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Makes what people download for the Mac, for the kind of processor it runs on:
# dist/Zoba-<name>-macos-<arm64 or x64>.dmg, the same as a .tar.xz, which is what
# a Zoba fetches that is there already, and SHA256SUMS.
#
#   tools/package.sh             named after the version in Cargo.toml
#   tools/package.sh <name>      named otherwise, such as 0.2.0-dev.1a2b3c4
#
# ZOBA_SIGN_IDENTITY signs it for other Macs. With these three as well, Apple
# checks it, and it opens anywhere without a warning:
#
#   APPLE_API_KEY_PATH    the .p8 file of an App Store Connect API key
#   APPLE_API_KEY_ID      its ID
#   APPLE_API_ISSUER      its issuer
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=${1:-$version}
app=target/release/Zoba.app
# Intel's is x64, as on the other systems.
case "$(uname -m)" in
arm64) processor=arm64 ;;
x86_64) processor=x64 ;;
*)
    echo "package: Zoba isn't made for $(uname -m)" >&2
    exit 1
    ;;
esac
dmg="dist/Zoba-$name-macos-$processor.dmg"
archive="dist/Zoba-$name-macos-$processor.tar.xz"

notarize=0
if [ -n "${APPLE_API_KEY_PATH:-}" ] && [ -n "${APPLE_API_KEY_ID:-}" ] && [ -n "${APPLE_API_ISSUER:-}" ]; then
    if [ -z "${ZOBA_SIGN_IDENTITY:-}" ]; then
        echo "package: Apple only checks what is signed. Set ZOBA_SIGN_IDENTITY too." >&2
        exit 1
    fi
    notarize=1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Runs a command up to five times, waiting longer each time. Apple's ticket
# service drops connections, and hdiutil finds new volumes busy.
again() {
    local try
    for try in 1 2 3 4 5; do
        "$@" && return 0
        [ "$try" = 5 ] || sleep $((try * 10))
    done
    return 1
}

# Has Apple check a file, and fails with Apple's reasons when it says no. When
# nothing comes back, which happens, it asks again.
submit() {
    local try answer id status
    for try in 1 2 3 4 5; do
        answer=$(xcrun notarytool submit "$1" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID" \
            --issuer "$APPLE_API_ISSUER" --wait --timeout 30m --output-format json) || true
        status=$(plutil -extract status raw -o - - <<<"$answer" 2>/dev/null) || status=
        [ "$status" != Accepted ] || return 0
        [ -z "$status" ] && [ "$try" != 5 ] || break
        echo "package: Apple didn't answer about $1, so it is asked again" >&2
        sleep $((try * 5))
    done
    echo "package: Apple didn't accept $1: ${answer:-no answer}" >&2
    if id=$(plutil -extract id raw -o - - <<<"$answer" 2>/dev/null); then
        xcrun notarytool log "$id" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID" \
            --issuer "$APPLE_API_ISSUER" >&2 || true
    fi
    return 1
}

tools/bundle.sh

if [ "$notarize" = 1 ]; then
    ditto -c -k --keepParent "$app" "$work/Zoba.zip"
    submit "$work/Zoba.zip"
    again xcrun stapler staple "$app"
    spctl --assess --type execute -vv "$app"
fi
codesign --verify --deep --strict "$app"

# The signed command has to start, and be the version it is sold as.
said=$("$app/Contents/Resources/bin/zoba" --version)
if [ "$said" != "zoba $version" ]; then
    echo "package: the command says \"$said\", and Cargo.toml $version" >&2
    exit 1
fi

rm -rf dist
mkdir -p dist "$work/dmg"
ditto "$app" "$work/dmg/Zoba.app"
ln -s /Applications "$work/dmg/Applications"
again hdiutil create -quiet -volname Zoba -srcfolder "$work/dmg" -fs HFS+ -format UDZO -ov "$dmg"
if [ -n "${ZOBA_SIGN_IDENTITY:-}" ]; then
    codesign --force --timestamp --sign "$ZOBA_SIGN_IDENTITY" "$dmg"
fi
if [ "$notarize" = 1 ]; then
    submit "$dmg"
    again xcrun stapler staple "$dmg"
fi

# Zoba finds the app at the top of it. What macOS notes beside files stays out,
# because it isn't signed.
tar --no-mac-metadata --no-xattrs -cJf "$archive" -C "$(dirname "$app")" Zoba.app

# What comes out of it has to be as whole as what went in.
mkdir "$work/again"
tar -xJf "$archive" -C "$work/again"
codesign --verify --deep --strict "$work/again/Zoba.app"
[ "$notarize" = 0 ] || xcrun stapler validate -q "$work/again/Zoba.app"

(cd dist && shasum -a 256 -- Zoba-* >SHA256SUMS && cat SHA256SUMS)
echo "$dmg"
