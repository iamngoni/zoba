#!/bin/bash
# Temporary: has Zoba update itself on a Mac, in every way there is.
#
#   update-mac.sh <folder from two.sh> <folder for what comes of it>
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
trial=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
data="$HOME/Library/Application Support/Zoba"
. "$here/common.sh"
. "$here/update-common.sh"
shot() { screencapture -x "$out/$1.png" || true; }
app() { pgrep -x Zoba; }
gone() { ! app; }
work=$(mktemp -d "/tmp/zoba work é XXXX")
cd "$work" || exit 1
installed=/Applications/Zoba.app
zoba="$installed/Contents/Resources/bin/zoba"

# Ends it the way the Dock does.
leave() {
    osascript -l JavaScript -e 'ObjC.import("AppKit");
        const all = $.NSRunningApplication.runningApplicationsWithBundleIdentifier("cc.antonlabs.zoba");
        for (let at = 0; at < all.count; at++) all.objectAtIndex(at).terminate;'
    wait_for 40 gone
}
install_old() {
    if app; then leave; fi
    rm -rf "$installed"
    disk=$(hdiutil attach -nobrowse -mountpoint /tmp/zoba-disk "$trial"/old/*.dmg | awk '/Apple_HFS/ { print $1 }')
    ditto /tmp/zoba-disk/Zoba.app "$installed"
    hdiutil detach "${disk:-/private/tmp/zoba-disk}" || diskutil eject /private/tmp/zoba-disk || umount -f /private/tmp/zoba-disk
    codesign -d -r- "$installed"
    is_old
}
begin() {
    [ -e poster.zob ] || { new; edit; }
    reads
}
# Clicks somewhere, counted from the right and the top of the window, whose place
# Zoba keeps.
click() {
    python3 - "$data/settings.json" "$1" "$2" >place.txt <<'END'
import json, sys
x, y, w, h = json.load(open(sys.argv[1]))["window"] or [0, 0, 0, 0]
print(x + w - float(sys.argv[2]), y + float(sys.argv[3]))
END
    read -r x y <place.txt
    echo "click at $x $y"
    osascript -l JavaScript -e "ObjC.import('CoreGraphics');
        for (const kind of [\$.kCGEventMouseMoved, \$.kCGEventLeftMouseDown, \$.kCGEventLeftMouseUp]) {
            \$.CGEventPost(\$.kCGHIDEventTap, \$.CGEventCreateMouseEvent(\$(), kind, { x: $x, y: $y }, \$.kCGMouseButtonLeft));
            delay(0.1);
        }"
    sleep 1
}
another() { app && ! app | diff -q first.txt -; }
restarts() {
    "$zoba" open poster.zob
    wait_for 60 has_looked
    # Its place is only kept when it has moved.
    sleep 1
    cat "$data/settings.json"
    shot 01-ready
    click 57 20
    shot 02-card
    app >first.txt
    click 74 144
    sleep 1
    shot 03-restarting
    wait_for 60 another
    sleep 6
    shot 04-after
    ps -axo pid,ppid,args | grep '[Z]oba.app'
    is_new
    reads
    [ "$(app | wc -l | tr -d ' ')" = 1 ]
    left
}
quits() {
    open -a "$installed" "$PWD/poster.zob"
    wait_for 60 has_looked
    sleep 1
    is_old
    leave
    is_new
    codesign --verify --deep --strict "$installed"
    open -a "$installed" "$PWD/poster.zob"
    sleep 6
    shot 05-after-quitting
    reads
    leave
    left
}
only_when_asked() {
    python3 - "$data/settings.json" <<'END'
import json, sys
kept = json.load(open(sys.argv[1]))
kept["updates"]["when"] = "asked"
json.dump(kept, open(sys.argv[1], "w"), indent=2)
END
    asked=$(grep -c SHA256SUMS "$out/asked.txt")
    open -a "$installed" "$PWD/poster.zob"
    sleep 10
    [ "$(grep -c SHA256SUMS "$out/asked.txt")" = "$asked" ]
    leave
    is_old
}
step serve serves
step install install_old
step check checks_only
step unsigned unsigned
step damaged damaged .tar.xz
step by-command by_command
step still-signed codesign --verify --deep --strict "$installed"
step install-again install_old
forget
step begin begin
step refuses refuses_while_open
step restart restarts
step install-once-more install_old
forget
step quit quits
step install-the-last-time install_old
forget
step only-when-asked only_when_asked
cp ~/Library/Logs/DiagnosticReports/*oba* "$out/" 2>/dev/null
finish
