#!/bin/bash
# Temporary: builds Zoba twice, the second time as a newer version, with a key
# that is thrown away. Both look for updates on this computer. Then it lays the
# newer one out the way GitHub does.
#
#   two.sh <folder>      <folder>/old, <folder>/new, <folder>/site, <folder>/key.pem
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p "$1"/{old,new}
to=$(cd "$1" && pwd)
openssl=openssl
for own in /opt/homebrew/opt/openssl@3/bin/openssl /usr/local/opt/openssl@3/bin/openssl; do
    [ ! -x "$own" ] || openssl=$own
done
"$openssl" version
"$openssl" genpkey -algorithm ed25519 -out "$to/key.pem"
ZOBA_UPDATES_KEYS=$("$openssl" pkey -in "$to/key.pem" -pubout)
export ZOBA_UPDATES_KEYS ZOBA_RELEASED=1 ZOBA_UPDATES_AT=http://127.0.0.1:8765/releases

build() {
    case "$(uname -s)" in
    Darwin) tools/package.sh "$1" ;;
    Linux) tools/bundle-linux.sh "$1" ;;
    *) powershell -NoProfile -ExecutionPolicy Bypass -File tools/bundle-windows.ps1 -Name "$1" ;;
    esac
}

old=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
new=9.0.0
build "$old"
mv dist/* "$to/old/"
sed "s/^version = \"$old\"/version = \"$new\"/" Cargo.toml >"$to/Cargo.toml"
mv "$to/Cargo.toml" Cargo.toml
cargo update --workspace
build "$new"
mv dist/* "$to/new/"
git checkout -q Cargo.toml Cargo.lock

# Where a Zoba looks first, and where it fetches from.
latest="$to/site/releases/latest/download"
files="$to/site/releases/download/v$new"
mkdir -p "$latest" "$files"
cp "$to"/new/Zoba-* "$files/"
cp "$to/new/SHA256SUMS" "$latest/"
"$openssl" pkeyutl -sign -rawin -inkey "$to/key.pem" -in "$latest/SHA256SUMS" -out "$to/signature"
"$openssl" base64 -in "$to/signature" -out "$latest/SHA256SUMS.sig"
rm "$to/key.pem"
ls -l "$to/old" "$to/new" "$latest"
