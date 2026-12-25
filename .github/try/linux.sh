#!/bin/bash
# Temporary: uses what people download for Linux the way they do, and takes
# pictures of it.
#
#   linux.sh <folder with the downloads> <folder for what comes of it>
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dist=$(cd "$1" && pwd)
mkdir -p "$2" "$HOME/Apps"
out=$(cd "$2" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml" | head -1)
. "$here/common.sh"
shot() { import -window root "$out/$1.png" || true; }
app() { pgrep -x zoba-app; }
window() { xdotool search --onlyvisible --class zoba; }
# One that an agent opens stays out of the way, among the small ones.
small() { xdotool search --class zoba && ! window; }
gone() { ! app; }
leave() { if app; then pkill -TERM -x zoba-app; wait_for 20 gone; fi; }

openbox >/dev/null 2>&1 &
sleep 1
xsetroot -solid '#456789'
work=$(mktemp -d "/tmp/zoba work é XXXX")
cd "$work" || exit 1

unpack() { mkdir open && tar -xzf "$dist"/Zoba-*.tar.gz -C open && ls -lR open; }
install_it() {
    ./open/*/install.sh
    [ "$("$HOME/.local/bin/zoba" --version)" = "zoba $version" ]
    desktop-file-validate "$HOME/.local/share/applications/zoba.desktop"
    file "$HOME/.local/bin/zoba-app"
}
behind() {
    wait_for 40 small
    sleep 3
    small
    ps -eo pid,ppid,args | grep -i '[z]oba'
    pgrep -af 'zoba-app --behind'
    shot 01-behind
}
opens() {
    "$zoba" open poster.zob
    sleep 3
    shot 02-open
    [ "$(app | wc -l)" = 1 ]
    # It is in front.
    [ "$(xdotool getactivewindow)" = "$(window | tail -1)" ]
}
draws() {
    xdotool key r; sleep 0.3
    xdotool mousemove 700 700 mousedown 1 mousemove 760 740 mousemove 820 780 mouseup 1
    sleep 1.5; shot 03-drawn
    "$zoba" read poster.zob Poster --depth 5 | tee /dev/stderr | grep -q '"type":"rect","w":[0-9]*,"h":[0-9]*,"fill":"#D9D9D9"'
}
smiles() {
    # Emoji are pictures inside a font, and have many colours.
    echo 'insert({type: "text", name: "Smile", text: "😀", size: 200})' >smile.js
    "$zoba" new smile.zob
    "$zoba" edit smile.zob smile.js
    "$zoba" export smile.zob Smile --to "$out/smile.png"
    colours=$(identify -format %k "$out/smile.png")
    echo "$colours colours"
    [ "$colours" -gt 100 ]
}
in_an_editor() {
    # What an editor that is an AppImage starts hears of that one.
    mkdir -p stand editor
    printf '#!/bin/sh\necho "$@" >>"%s"\n' "$PWD/told-installed.txt" >stand/claude
    chmod +x stand/claude
    touch Editor.AppImage
    PATH="$PWD/stand:$PATH" APPIMAGE="$PWD/Editor.AppImage" APPDIR="$PWD/editor" "$zoba" connect claude
    cat told-installed.txt
    grep -qF -- "zoba -- $HOME/.local/bin/zoba mcp" told-installed.txt
}
uninstall() {
    leave
    ./open/*/install.sh --uninstall
    [ ! -e "$HOME/.local/bin/zoba" ] && [ -f poster.zob ]
}

zoba="$HOME/.local/bin/zoba"
step unpack unpack
step install install_it
step new new
step edit edit
step read reads
step check checks
step screenshot screenshot
step export exports
step behind behind
step open opens
step draw draws
step emoji smiles
step in-an-editor in_an_editor
step mcp python3 "$here/mcp.py" "$PWD/poster.zob" "$zoba" mcp
step uninstall uninstall

image="$HOME/Apps/Zoba.AppImage"
mounts() { grep -c mount_Zoba /proc/mounts; }
closed() { [ "$(mounts)" = 0 ]; }
image_says() {
    cp "$dist"/Zoba-*.AppImage "$image"
    chmod +x "$image"
    [ "$("$image" --version)" = "zoba $version" ]
    wait_for 10 closed
    # What puts AppImages among the apps reads these.
    "$image" --appimage-extract zoba.desktop
    cat squashfs-root/zoba.desktop
    desktop-file-validate squashfs-root/zoba.desktop
}
image_connects() {
    printf '#!/bin/sh\necho "$@" >>"%s"\n' "$PWD/told-image.txt" >stand/claude
    PATH="$PWD/stand:$PATH" "$image" connect claude
    cat told-image.txt
    grep -qF -- "zoba -- $image mcp" told-image.txt
}
image_mcp() {
    python3 "$here/mcp.py" "$PWD/poster.zob" "$image" mcp
    wait_for 40 small
    sleep 2
    # The app goes on when the agent has gone.
    ps -eo pid,ppid,args | grep -i '[z]oba'
    app >first.txt
    readlink "/proc/$(cat first.txt)/exe"
    python3 "$here/mcp.py" "$PWD/poster.zob" "$image" mcp
    app | diff first.txt -
    shot 04-image-behind
}
image_opens() {
    "$image" "$PWD/poster.zob"
    sleep 3
    shot 05-image-open
    app | diff first.txt -
    "$image" open poster.zob
    [ "$(xdotool getactivewindow)" = "$(window | tail -1)" ]
}
image_ends() {
    leave
    wait_for 20 closed
}
image_alone() {
    # A click on it, with nothing running.
    "$image" >"$out/image-alone-said.txt" 2>&1 &
    wait_for 40 window
    sleep 3
    shot 06-image-alone
    leave
    wait_for 20 closed
}
image_elsewhere() {
    # Another home has a Zoba without a window.
    ZOBA_HOME="$PWD/home" "$image" new other.zob
    ZOBA_HOME="$PWD/home" "$image" read other.zob
    pgrep -af 'zoba serve'
    pkill -TERM -f 'zoba serve'
}
image_without_keyboards() {
    # A desktop that hasn't got the library that reads keyboards.
    own=$(ldconfig -p | awk '/libxkbcommon-x11.so.0/ { print $NF; exit }')
    echo "$own"
    sudo mv "$own" "$own.away"
    sudo ldconfig
    code=0
    { "$image" >"$out/without-keyboards-said.txt" 2>&1 & } ; wait_for 40 window || code=1
    sleep 2
    grep -o '[^ ]*libxkb[^ ]*' "/proc/$(app)/maps" | sort -u || code=1
    leave || code=1
    sudo mv "$own.away" "$own"
    sudo ldconfig
    return $code
}

step image-says image_says
step image-connect image_connects
step image-mcp image_mcp
step image-open image_opens
step image-ends image_ends
step image-alone image_alone
step image-elsewhere image_elsewhere
step image-without-keyboards image_without_keyboards
finish
