# shellcheck shell=bash
# Temporary: what the trials of updates share. They set $trial, $out and $data.
old=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../../Cargo.toml" | head -1)
new=9.0.0

python3 -m http.server 8765 --bind 127.0.0.1 --directory "$trial/site" >"$out/asked.txt" 2>&1 &
server=$!
trap 'kill $server' EXIT
serves() { wait_for 20 curl -fsS -o /dev/null http://127.0.0.1:8765/releases/latest/download/SHA256SUMS; }
is_old() { [ "$("$zoba" --version)" = "zoba $old" ]; }
is_new() { [ "$("$zoba" --version)" = "zoba $new" ]; }

# When the last look was over, which is when what it found is ready.
looked() { sed -n 's/.*"looked": \([0-9]*\).*/\1/p' "$data/settings.json"; }
has_looked() { [ -n "$(looked)" ] && [ "$(looked)" != "${before:-}" ]; }
# Has it look again when it is started, with its window in a place that is known.
forget() {
    before=
    mkdir -p "$data"
    python3 - "$data/settings.json" <<'END'
import json, os, sys
kept = json.load(open(sys.argv[1])) if os.path.exists(sys.argv[1]) else {}
kept.setdefault("updates", {})["looked"] = None
kept["window"] = [40, 60, 960, 640]
json.dump(kept, open(sys.argv[1], "w"), indent=2)
END
}

checks_only() {
    "$zoba" update --check | tee /dev/stderr | grep -qF "Zoba $new is out, and this is $old"
    is_old
}
refuses_while_open() {
    ! "$zoba" update 2>&1 | tee refused.txt
    grep -qF 'Zoba is open' refused.txt
    is_old
}
by_command() {
    "$zoba" update | tee /dev/stderr | grep -qF "Zoba is $new now"
    is_new
    "$zoba" update | tee /dev/stderr | grep -qF "Zoba $new is the newest"
    left
}
# Nothing of it is left where updates arrive.
left() {
    ls -la "$data/Updates"
    [ ! -e "$data/Updates/room" ] && ! ls "$data"/Updates/Zoba-* 2>/dev/null
}
damaged() {
    file=$(ls "$trial/site/releases/download/v$new/"*"$1")
    cp "$file" "$trial/kept"
    # One byte in the middle.
    python3 - "$file" <<'END'
import sys
with open(sys.argv[1], "r+b") as own:
    own.seek(0, 2)
    at = own.tell() // 2
    own.seek(at)
    byte = own.read(1)[0]
    own.seek(at)
    own.write(bytes([byte ^ 1]))
END
    ! "$zoba" update 2>&1 | tee damaged.txt
    mv "$trial/kept" "$file"
    grep -qF "what arrived isn't what was published" damaged.txt
    is_old
}
unsigned() {
    list="$trial/site/releases/latest/download/SHA256SUMS"
    cp "$list" "$trial/list"
    echo "$(printf '%064d' 0)  Zoba-$new-other" >>"$list"
    ! "$zoba" update 2>&1 | tee unsigned.txt
    mv "$trial/list" "$list"
    grep -qF "isn't signed by those who make Zoba" unsigned.txt
    is_old
}
