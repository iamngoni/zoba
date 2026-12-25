# shellcheck shell=bash
# Temporary: what the scripts beside it share. They set $out, and `shot`.
wrong=()

# Does one thing, notes what was said, and goes on when it fails.
step() {
    local name=$1 since=$SECONDS code
    shift
    (set -euo pipefail; "$@") >"$out/$name.txt" 2>&1
    code=$?
    if [ $code = 0 ]; then
        echo "ok     $name ($((SECONDS - since)) s)"
    else
        echo "WRONG  $name (ended with $code)"
        tail -30 "$out/$name.txt" | sed 's/^/       /'
        wrong+=("$name")
        shot "wrong-$name"
    fi
}

# Waits until a command says yes.
wait_for() {
    local until=$((SECONDS + $1))
    shift
    while [ $SECONDS -lt $until ]; do
        if "$@" >/dev/null 2>&1; then return 0; fi
        sleep 0.2
    done
    echo "this took too long: $*"
    return 1
}

# The command, on a design.
new() { "$zoba" new poster.zob; }
edit() { "$zoba" edit poster.zob "$here/edit.js"; }
reads() { "$zoba" read poster.zob Poster --depth 5 | tee /dev/stderr | grep -q "Hello from here"; }
checks() { "$zoba" check poster.zob; }
screenshot() { "$zoba" screenshot poster.zob Poster -o "$out/screenshot.png" && test -s "$out/screenshot.png"; }
exports() { for kind in png svg pdf jpeg webp html; do "$zoba" export poster.zob Poster --to "$out/poster.$kind"; done; }

finish() {
    if [ ${#wrong[@]} -gt 0 ]; then
        echo; echo "${#wrong[@]} things went wrong: ${wrong[*]}"
        exit 1
    fi
    echo "All is well."
}
