#!/bin/sh
#
#  Zoba
#  bundle-linux.sh
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Makes what people download for Linux: dist/Zoba-<name>-linux-x64.tar.gz, with
# the app, the `zoba` command, what a desktop has to know, and install.sh.
#
#   tools/bundle-linux.sh             named after the version in Cargo.toml
#   tools/bundle-linux.sh <name>      named otherwise, such as 0.2.0-dev.1a2b3c4
#   tools/bundle-linux.sh --install   ...and installs it for this user
#
# It runs on systems whose C library is as new as that of the one it is made on.
# So what is published is best made on the oldest one that is still looked after.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=$version
install=0
for arg in "$@"; do
    case "$arg" in
    --install) install=1 ;;
    -*)
        echo "bundle-linux: there is no option $arg" >&2
        exit 1
        ;;
    *) name=$arg ;;
    esac
done
if [ "$(uname -sm)" != "Linux x86_64" ]; then
    echo "bundle-linux: this makes Zoba for Linux x64, on such a system" >&2
    exit 1
fi

cargo build --release --locked -p zoba-app -p zoba-cli

whole="Zoba-$name-linux-x64"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
to="$work/$whole"
mkdir -p "$to/bin" "$to/share/applications" "$to/share/mime/packages" "$work/home"
# `zoba` finds the app beside it, and the app finds `zoba` there.
for program in zoba zoba-app; do
    install -m 755 "target/release/$program" "$to/bin/$program"
    strip --strip-unneeded "$to/bin/$program"
done

# Each size is drawn by itself: a small one made from a large one is blurry.
for size in 16 24 32 48 64 128 256 512; do
    folder="$to/share/icons/hicolor/${size}x${size}"
    mkdir -p "$folder/apps" "$folder/mimetypes"
    scale=$(awk "BEGIN { printf \"%.6f\", $size / 1024 }")
    ZOBA_HOME="$work/home" "$to/bin/zoba" export assets/icon/zoba.zob Icon \
        --to "$folder/apps/zoba.png" --scale "$scale" >/dev/null
    cp "$folder/apps/zoba.png" "$folder/mimetypes/application-x-zoba.png"
done
install -m 644 tools/linux/zoba.desktop "$to/share/applications/zoba.desktop"
install -m 644 tools/linux/zoba.xml "$to/share/mime/packages/zoba.xml"
install -m 755 tools/linux/install.sh "$to/install.sh"
install -m 644 LICENSE "$to/LICENSE"

# The command has to start, and be the version it is given out as.
said=$("$to/bin/zoba" --version)
if [ "$said" != "zoba $version" ]; then
    echo "bundle-linux: the command says \"$said\", and Cargo.toml $version" >&2
    exit 1
fi

mkdir -p dist
tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "dist/$whole.tar.gz" "$whole"
if [ "$install" = 1 ]; then
    "$to/install.sh"
fi
(cd dist && sha256sum -- "$whole.tar.gz")
echo "dist/$whole.tar.gz"
