#!/bin/sh
#
#  Zoba
#  icon.sh
#
#  Created by Ngonidzashe Mangudya on 24/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Makes assets/icon/Zoba.icns from the design beside it, with Zoba itself.
# Run it after the design has changed.
set -eu
cd "$(dirname "$0")/.."

cargo build --quiet -p zoba-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
icon="$work/Zoba.iconset"
mkdir -p "$icon" "$work/home"

# Each size is drawn by itself: a small one made from a large one is blurry.
for size in 16 32 128 256 512; do
    for times in 1 2; do
        name="icon_${size}x${size}"
        [ "$times" = 1 ] || name="$name@2x"
        scale=$(echo "scale=6; $size * $times / 1024" | bc)
        ZOBA_HOME="$work/home" target/debug/zoba export assets/icon/zoba.zob Icon \
            --to "$icon/$name.png" --scale "$scale" >/dev/null
    done
done
iconutil -c icns "$icon" -o assets/icon/Zoba.icns
echo "assets/icon/Zoba.icns"
