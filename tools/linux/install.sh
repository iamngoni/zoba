#!/bin/sh
#
#  Zoba
#  install.sh
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Installs Zoba for this user, in ~/.local, without asking for a password.
#
#   ./install.sh                 installs it, or puts this version over another
#   ./install.sh --uninstall     takes it away again, and leaves your designs
#
# ZOBA_PREFIX puts it somewhere else than ~/.local.
set -eu
from=$(cd "$(dirname "$0")" && pwd)
prefix=${ZOBA_PREFIX:-$HOME/.local}
sizes="16 24 32 48 64 128 256 512"

# Tells the desktop that something is there, or isn't any more.
tell() {
    if command -v update-desktop-database >/dev/null; then
        update-desktop-database -q "$prefix/share/applications" 2>/dev/null || true
    fi
    if command -v update-mime-database >/dev/null; then
        update-mime-database "$prefix/share/mime" 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache >/dev/null; then
        gtk-update-icon-cache -qtf "$prefix/share/icons/hicolor" 2>/dev/null || true
    fi
}

# Puts a file in its place in one go, also while the one there is in use.
put() {
    mkdir -p "$(dirname "$3")"
    install -m "$1" "$2" "$3.new"
    mv -f "$3.new" "$3"
}

case "${1:-}" in
"") ;;
--uninstall)
    rm -f "$prefix/bin/zoba" "$prefix/bin/zoba-app" \
        "$prefix/share/applications/zoba.desktop" "$prefix/share/mime/packages/zoba.xml"
    for size in $sizes; do
        folder="$prefix/share/icons/hicolor/${size}x${size}"
        rm -f "$folder/apps/zoba.png" "$folder/mimetypes/application-x-zoba.png"
    done
    tell
    echo "Zoba is gone. Your designs are where they were."
    exit 0
    ;;
*)
    echo "install: there is no option $1" >&2
    exit 1
    ;;
esac

for program in zoba zoba-app; do
    missing=$(ldd "$from/bin/$program" 2>&1 | sed -n 's/^[[:space:]]*\(.*\) => not found.*/\1/p; /version.*not found/p')
    if [ -n "$missing" ]; then
        echo "install: this system lacks something Zoba needs:" >&2
        echo "$missing" >&2
        exit 1
    fi
done

put 755 "$from/bin/zoba" "$prefix/bin/zoba"
put 755 "$from/bin/zoba-app" "$prefix/bin/zoba-app"
for size in $sizes; do
    folder="share/icons/hicolor/${size}x${size}"
    put 644 "$from/$folder/apps/zoba.png" "$prefix/$folder/apps/zoba.png"
    put 644 "$from/$folder/mimetypes/application-x-zoba.png" "$prefix/$folder/mimetypes/application-x-zoba.png"
done
put 644 "$from/share/mime/packages/zoba.xml" "$prefix/share/mime/packages/zoba.xml"
# Desktops don't look in ~/.local/bin by themselves, so it says the whole path.
entry="$prefix/share/applications/zoba.desktop"
mkdir -p "$prefix/share/applications"
while IFS= read -r line; do
    case "$line" in
    Exec=zoba-app*) printf 'Exec="%s"%s\n' "$prefix/bin/zoba-app" "${line#Exec=zoba-app}" ;;
    TryExec=*) printf 'TryExec=%s\n' "$prefix/bin/zoba-app" ;;
    *) printf '%s\n' "$line" ;;
    esac
done <"$from/share/applications/zoba.desktop" >"$entry.new"
mv -f "$entry.new" "$entry"
tell

echo "Zoba is installed. You find it among your apps."
case ":$PATH:" in
*":$prefix/bin:"*) ;;
*) echo "To use the zoba command in a terminal, add $prefix/bin to your PATH." ;;
esac
echo "To tell your agents about it: $prefix/bin/zoba connect"
