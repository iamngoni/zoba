#!/bin/sh
#
#  Zoba
#  bundle-linux.sh
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Makes what people download for Linux, for the kind of processor it runs on: in
# dist, Zoba-<name>-linux-<x64 or arm64>
#
#   .tar.gz      with the app, the `zoba` command, what a desktop has to know, and
#                install.sh
#   .AppImage    the same in one file that runs as it is
#
# and SHA256SUMS.
#
#   tools/bundle-linux.sh                  named after the version in Cargo.toml
#   tools/bundle-linux.sh <name>           named otherwise, such as 0.2.0-dev.1a2b3c4
#   tools/bundle-linux.sh --no-appimage    only the tarball
#   tools/bundle-linux.sh --install        only the tarball, and installs it for this user
#   tools/bundle-linux.sh --glibc 2.35 --glibcxx 3.4.30
#                                          ...and fails when it needs newer ones
#
# It runs on systems whose C and C++ libraries are as new as those of the one it
# is made on. So what is published is best made on the oldest one that is still
# looked after. The script says which versions it needs in the end, and the two
# above are those of Ubuntu 22.04.
#
# An AppImage is a small program and a packed folder, one after the other. The
# program opens the folder and runs AppRun in it. It is the AppImage project's,
# downloaded the first time, and only used when it is the one that is meant.
set -eu
cd "$(dirname "$0")/.."

opener=https://github.com/AppImage/type2-runtime/releases/download/20251108
case "$(uname -sm)" in
"Linux x86_64")
    processor=x64
    opener="$opener/runtime-x86_64"
    opener_hash=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    ;;
"Linux aarch64")
    processor=arm64
    opener="$opener/runtime-aarch64"
    opener_hash=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
    ;;
*)
    echo "bundle-linux: this makes Zoba for Linux on x64 and arm64, on such a system" >&2
    exit 1
    ;;
esac

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=$version
install=0
appimage=1
most_glibc=
most_glibcxx=
while [ $# -gt 0 ]; do
    case "$1" in
    --install)
        install=1
        appimage=0
        ;;
    --no-appimage) appimage=0 ;;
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
if [ "$appimage" = 1 ]; then
    for tool in curl mksquashfs; do
        if ! command -v "$tool" >/dev/null; then
            echo "bundle-linux: an AppImage takes $tool (mksquashfs is in squashfs-tools). --no-appimage does without" >&2
            exit 1
        fi
    done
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

# The libraries that these programs are linked to.
libraries() {
    objdump -p "$@" | sed -n 's/^  NEEDED *//p' | sort -u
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

target=${CARGO_TARGET_DIR:-target}

# What reads fonts for the window wants a FreeType that is a little newer than
# Ubuntu 22.04's. Where it finds none, it quietly makes the app one of its own,
# which can't read emoji. The system's has everything that is used, so it is told
# that it is new enough.
wanted=24.3.18
has=$(pkg-config --modversion freetype2)
if [ "$(printf '%s\n' "$has" "$wanted" | sort -V | head -1)" != "$wanted" ]; then
    mkdir -p "$target/told"
    told=$(cd "$target/told" && pwd)
    sed "s/^Version:.*/Version: $wanted/" "$(pkg-config --variable=pcfiledir freetype2)/freetype2.pc" \
        >"$told/freetype2.pc"
    export PKG_CONFIG_PATH="$told${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
fi

cargo build --release --locked -p zoba-app -p zoba-cli

whole="Zoba-$name-linux-$processor"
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
for program in zoba zoba-app; do
    if ! libraries "$to/bin/$program" | grep -qx libfreetype.so.6; then
        echo "bundle-linux: $program has a FreeType of its own, and that can't read emoji" >&2
        exit 1
    fi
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

# Where this system has one of them.
place_of() {
    ldd "$to/bin/zoba-app" | awk -v library="$1" '$1 == library && $2 == "=>" { print $3; exit }'
}

# Makes the AppImage out of what the tarball has.
make_appimage() {
    folder="$work/AppDir"
    mkdir -p "$folder/usr/lib"
    cp -R "$to/bin" "$to/share" "$folder/usr/"
    cp "$to/LICENSE" "$folder/"
    install -m 755 tools/linux/AppRun "$folder/AppRun"

    # What reads keyboards isn't on every desktop. AppRun only uses these where
    # it is missing.
    for library in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
        install -m 644 "$(place_of "$library")" "$folder/usr/lib/$library"
    done
    # These are on all of them, and have to be the system's own.
    common=" libc.so.6 libm.so.6 libdl.so.2 libpthread.so.0 librt.so.1 libgcc_s.so.1 libstdc++.so.6 ld-linux-x86-64.so.2 ld-linux-aarch64.so.1 libfontconfig.so.1 libfreetype.so.6 libX11.so.6 libX11-xcb.so.1 libxcb.so.1 libwayland-client.so.0 "
    for library in $(libraries "$folder"/usr/bin/* "$folder"/usr/lib/*); do
        case "$common" in *" $library "*) continue ;; esac
        if [ ! -f "$folder/usr/lib/$library" ]; then
            echo "bundle-linux: the AppImage needs $library, which not every desktop has" >&2
            exit 1
        fi
    done

    # What puts AppImages among the apps looks for these three. It writes the
    # file's own path into the first, where another program would hide it.
    sed -e '/^TryExec=/d' -e "s/^\\[Desktop Entry\\]\$/&\nX-AppImage-Version=$name/" \
        "$to/share/applications/zoba.desktop" >"$folder/zoba.desktop"
    cp "$to/share/icons/hicolor/512x512/apps/zoba.png" "$folder/zoba.png"
    ln -s zoba.png "$folder/.DirIcon"

    kept="$target/appimage-$opener_hash"
    if [ ! -f "$kept" ]; then
        curl --proto '=https' --tlsv1.2 -fsSL --retry 5 -o "$work/opener" "$opener"
        echo "$opener_hash  $work/opener" | sha256sum --check --quiet --strict
        mv "$work/opener" "$kept"
    fi
    mksquashfs "$folder" "$work/packed" -root-owned -noappend -no-progress -quiet \
        -comp zstd -Xcompression-level 22
    cat "$kept" "$work/packed" >"$1"
    chmod 755 "$1"

    # It has to open, and give the command's words to the command. Where nothing
    # can be mounted, such as in a container, it unpacks itself instead.
    said=$(TMPDIR="$work" APPIMAGE_EXTRACT_AND_RUN=1 "$1" --version)
    if [ "$said" != "zoba $version" ]; then
        echo "bundle-linux: the AppImage says \"$said\", and Cargo.toml $version" >&2
        exit 1
    fi
}

rm -rf dist
mkdir -p dist
tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "dist/$whole.tar.gz" "$whole"
if [ "$appimage" = 1 ]; then
    make_appimage "dist/$whole.AppImage"
fi
if [ "$install" = 1 ]; then
    "$to/install.sh"
fi
(cd dist && sha256sum -- Zoba-* >SHA256SUMS && cat SHA256SUMS)
