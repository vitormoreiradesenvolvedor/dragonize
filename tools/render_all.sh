#!/usr/bin/env bash
# Draw every product's window, headless, and report the ones that fail.
#
# The app panics rather than degrades when it cannot draw something: a missing photo, a key
# rectangle it cannot place, an image name that does not resolve. None of that shows on the
# machine this is built on, which has no Redragon device, so the only way to find it is to
# ask the app to draw all 391 products and see which ones it cannot.
#
# Usage: tools/render_all.sh [scene ...]   (default: main light info dpi)
# Needs a build first: cargo build
set -u
bin=${BIN:-target/debug/dragonize}
[ -x "$bin" ] || { echo "build it first: cargo build"; exit 2; }
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
scenes=("$@")
[ ${#scenes[@]} -eq 0 ] && scenes=(main light info dpi)
fail=0
total=0
while read -r key; do
    for scene in "${scenes[@]}"; do
        total=$((total + 1))
        if ! "$bin" --screenshot "$out/shot.png" --scene "$scene" --model "$key" --no-device \
             >/dev/null 2>"$out/err"; then
            fail=$((fail + 1))
            printf '%s / %s: %s\n' "$key" "$scene" "$(head -c 200 "$out/err" | tr '\n' ' ')"
        fi
    done
done < <("$bin" --list-models 2>/dev/null | awk '{print $1}')
printf '%d of %d drew; %d failed\n' "$((total - fail))" "$total" "$fail"
[ "$fail" -eq 0 ]
