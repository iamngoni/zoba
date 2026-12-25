#!/bin/bash
# Temporary: uses what people download for the Mac the way they do, and takes
# pictures of it.
#
#   mac.sh <folder with the download> <folder for what comes of it>
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dist=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml" | head -1)
. "$here/common.sh"
shot() { screencapture -x "$out/$1.png" || true; }
app() { pgrep -x Zoba; }
work=$(mktemp -d "/tmp/zoba work é XXXX")
cd "$work" || exit 1
zoba=/Applications/Zoba.app/Contents/Resources/bin/zoba

computer() { sw_vers; uname -a; sysctl -n machdep.cpu.brand_string; system_profiler SPDisplaysDataType; }
install_it() {
    disk=$(hdiutil attach -nobrowse -mountpoint /tmp/zoba-disk "$dist"/*.dmg | awk '/Apple_HFS/ { print $1 }')
    ditto /tmp/zoba-disk/Zoba.app /Applications/Zoba.app
    hdiutil detach "${disk:-/private/tmp/zoba-disk}" || diskutil eject /private/tmp/zoba-disk || umount -f /private/tmp/zoba-disk
    lipo -archs /Applications/Zoba.app/Contents/MacOS/Zoba "$zoba"
    [ "$("$zoba" --version)" = "zoba $version" ]
}
behind() { wait_for 40 app; sleep 3; ps -axo pid,ppid,args | grep '[Z]oba.app'; shot 01-behind; }
opens() { "$zoba" open poster.zob; sleep 4; shot 02-open; [ "$(app | wc -l | tr -d ' ')" = 1 ]; }
leaves() { pkill -TERM -x Zoba; sleep 3; ! app; }

step computer computer
step install install_it
step new new
step edit edit
step read reads
step check checks
step screenshot screenshot
step export exports
step behind behind
step open opens
step mcp python3 "$here/mcp.py" "$PWD/poster.zob" "$zoba" mcp
step leave leaves
cat "$out/computer.txt"
cp ~/Library/Logs/DiagnosticReports/*oba* "$out/" 2>/dev/null
finish
