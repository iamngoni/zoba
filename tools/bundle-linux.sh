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
#   tools/bundle-linux.sh --glibc 2.35 --glibcxx 3.4.30
#                                     ...and fails when it needs newer ones
#
# It runs on systems whose C and C++ libraries are as new as those of the one it
# is made on. So what is published is best made on the oldest one that is still
# looked after. The script says which versions it needs in the end, and the two
# above are those of Ubuntu 22.04.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=$version
install=0
most_glibc=
most_glibcxx=
while [ $# -gt 0 ]; do
    case "$1" in
    --install) install=1 ;;
    --glibc | --glibcxx)
        case "${2:-}" in
        '' | *[!0-9.]*)
            echo "bundle-linux: $1 takes a version, such as 2.35" >&2
            exit 1
            ;;
        esac
        if [ "$1" = --glibc ]; then most_glibc=$2; else most_glibcxx=$2; fi
        shift
        ;;
    -*)
        echo "bundle-linux: there is no option $1" >&2
        exit 1
        ;;
    *) name=$1 ;;
    esac
    shift
done
if [ "$(uname -sm)" != "Linux x86_64" ]; then
    echo "bundle-linux: this makes Zoba for Linux x64, on such a system" >&2
    exit 1
fi

# The newest version of a library that these programs don't start without. What
# they can do without is marked with 0x02.
newest() {
    family=$1
    shift
    objdump -p "$@" | awk -v family="${family}_" '
        /^Version References:/ { is_in = 1; next }
        /^$/ { is_in = 0 }
        is_in && $2 == "0x00" && index($4, family) == 1 {
            print substr($4, length(family) + 1)
        }' | sort -V | tail -1
}

# Says which version is needed, and fails when that is newer than the most.
check() {
    family=$1
    most=$2
    shift 2
    needs=$(newest "$family" "$@")
    if [ -z "$needs" ]; then
        echo "bundle-linux: can't tell which $family the programs need" >&2
        exit 1
    fi
    echo "needs $family $needs"
    if [ -n "$most" ] && [ "$(printf '%s\n' "$needs" "$most" | sort -V | tail -1)" != "$most" ]; then
        echo "bundle-linux: that is newer than $most, because of:" >&2
        objdump -T "$@" | awk -v version="${family}_$needs" '
            NF > 1 && ($(NF - 1) == version || $(NF - 1) == "(" version ")") { print "  " $NF }
        ' | sort -u >&2
        exit 1
    fi
}

cargo build --release --locked -p zoba-app -p zoba-cli

target=${CARGO_TARGET_DIR:-target}
whole="Zoba-$name-linux-x64"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
to="$work/$whole"
mkdir -p "$to/bin" "$to/share/applications" "$to/share/mime/packages" "$work/home"
# `zoba` finds the app beside it, and the app finds `zoba` there.
for program in zoba zoba-app; do
    install -m 755 "$target/release/$program" "$to/bin/$program"
    strip --strip-unneeded "$to/bin/$program"
done
check GLIBC "$most_glibc" "$to/bin/zoba" "$to/bin/zoba-app"
check GLIBCXX "$most_glibcxx" "$to/bin/zoba" "$to/bin/zoba-app"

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
