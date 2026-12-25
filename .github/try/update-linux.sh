#!/bin/bash
# Temporary: has Zoba update itself on Linux, in every way there is.
#
#   update-linux.sh <folder from two.sh> <folder for what comes of it>
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
trial=$(cd "$1" && pwd)
mkdir -p "$2" "$HOME/Apps"
out=$(cd "$2" && pwd)
data="$HOME/.local/share/zoba"
. "$here/common.sh"
. "$here/update-common.sh"
shot() { import -window root "$out/$1.png" || true; }
app() { pgrep -x zoba-app; }
window() { xdotool search --onlyvisible --class zoba; }
gone() { ! app; }
leave() { if app; then pkill -TERM -x zoba-app; wait_for 20 gone; fi; }

openbox >/dev/null 2>&1 &
sleep 1
xsetroot -solid '#456789'
work=$(mktemp -d "/tmp/zoba work é XXXX")
cd "$work" || exit 1
zoba="$HOME/.local/bin/zoba"

install_old() {
    leave
    rm -rf open && mkdir open
    tar -xzf "$trial"/old/Zoba-*.tar.gz -C open
    ./open/*/install.sh
    is_old
}
begin() {
    [ -e poster.zob ] || { new; edit; }
    reads
}
# Clicks on what is blue at the right end of the window, from one height to
# another: the sign, or the button in the card under it. The window is told to
# be a little lower than it is, by as much as its title is high.
click_blue() {
    eval "$(xdotool getwindowgeometry --shell "$(window | tail -1)")"
    left=$((X + WIDTH - 220)) top=$((Y + $1))
    read -r w h x y < <(import -window root png:- | convert - -crop "220x$(($2 - $1))+$left+$top" +repage \
        -fuzz 4% -fill white +opaque '#2D6BFF' -trim -format '%w %h %X %Y\n' info:)
    echo "blue: $w x $h at $x $y"
    [ "$w" -gt 40 ] && [ "$h" -gt 14 ]
    xdotool mousemove $((left + x + w / 2)) $((top + y + h / 2)) click 1
    sleep 1
}
restarts() {
    "$1" open poster.zob
    wait_for 60 has_looked
    sleep 1
    shot "$2-ready"
    click_blue -30 30
    shot "$2-card"
    app >first.txt
    click_blue 45 250
    wait_for 60 another
    wait_for 40 window
    sleep 4
    shot "$2-after"
    ps -eo pid,ppid,args | grep -i '[z]oba'
    is_new
    reads
    [ "$(app | wc -l)" = 1 ]
    wait_for 20 left
}
another() { app && ! app | diff -q first.txt -; }
quits() {
    leave
    forget
    "$app" "$PWD/poster.zob" &
    wait_for 40 window
    wait_for 60 has_looked
    sleep 1
    is_old
    # The way a user does it.
    xdotool key ctrl+q
    wait_for 40 gone
    is_new
    reads
    # The new one tidies up, a moment after it was started.
    wait_for 20 left
    leave
}
only_when_asked() {
    forget
    python3 - "$data/settings.json" <<'END'
import json, sys
kept = json.load(open(sys.argv[1]))
kept["updates"]["when"] = "asked"
json.dump(kept, open(sys.argv[1], "w"), indent=2)
END
    asked=$(grep -c SHA256SUMS "$out/asked.txt")
    "$app" "$PWD/poster.zob" &
    wait_for 40 window
    sleep 8
    [ "$(grep -c SHA256SUMS "$out/asked.txt")" = "$asked" ]
    xdotool key ctrl+q
    wait_for 40 gone
    is_old
    sed -i 's/"when": "asked"/"when": "by-itself"/' "$data/settings.json"
}

step serve serves
app="$HOME/.local/bin/zoba-app"
step install install_old
step check checks_only
step unsigned unsigned
step damaged damaged .tar.gz
step by-command by_command
step install-again install_old
forget
step begin begin
step refuses refuses_while_open
step restart restarts "$zoba" 01-installed
step nothing-kept bash -c '! ls -A "$HOME/.local/bin" | grep -F .old'
step install-once-more install_old
step quit quits
step install-the-last-time install_old
step only-when-asked only_when_asked

# The same as an AppImage, whose name stays.
zoba="$HOME/Apps/My Zoba.AppImage"
app=$zoba
image() {
    leave
    cp "$trial"/old/Zoba-*.AppImage "$zoba"
    chmod 755 "$zoba"
    is_old
}
step image image
step image-damaged damaged .AppImage
step image-by-command by_command
step image-again image
forget
step image-begin begin
step image-restart restarts "$zoba" 02-image
step image-once-more image
step image-quit quits
leave
cp "$data"/*.log "$out/" 2>/dev/null
finish
