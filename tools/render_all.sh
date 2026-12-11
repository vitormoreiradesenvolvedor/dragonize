#!/usr/bin/env bash
# Draw every product's window, headless, and report the ones that fail.
#
# The app panics rather than degrades when it cannot draw something: a missing photo, a key
# rectangle it cannot place, an image name that does not resolve. None of that shows on the
# machine this is built on, which has no Redragon device, so the only way to find it is to
# ask the app to draw all 391 products and see which ones it cannot.
#
# One product in one scene takes a couple of seconds, and 391 products over five scenes
# serially is hours, which is too slow to run on a push. The draws share nothing, so they
# run one per core; JOBS overrides that.
#
# Usage: tools/render_all.sh [scene ...]   (default: main light info dpi)
# Needs a build first: cargo build
set -u
bin=${BIN:-target/debug/dragonize}
[ -x "$bin" ] || { echo "build it first: cargo build"; exit 2; }
case $bin in /*) ;; *) bin=$PWD/$bin ;; esac
export bin
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
scenes=("$@")
[ ${#scenes[@]} -eq 0 ] && scenes=(main light info dpi)
jobs=${JOBS:-$(nproc 2>/dev/null || echo 4)}

# one line per draw, so the work is a flat list xargs can spread over the cores
for key in $("$bin" --list-models 2>/dev/null | awk '{print $1}'); do
    for scene in "${scenes[@]}"; do
        printf '%s %s\n' "$key" "$scene"
    done
done > "$out/work"
total=$(wc -l < "$out/work")

# Each draw gets its own png and its own stderr file: the workers write at the same time.
# A failure prints the product, the scene and the start of what it said; nothing else
# prints, so an empty report means every product drew.
export fails=$out/fails
: > "$fails"
cat > "$out/one" <<'INNER'
#!/usr/bin/env bash
set -u
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
if ! "$bin" --screenshot "$d/shot.png" --scene "$2" --model "$1" --no-device \
     >/dev/null 2>"$d/err"; then
    printf '%s / %s: %s\n' "$1" "$2" "$(head -c 200 "$d/err" | tr '\n' ' ')"
    echo x >> "$fails"
fi
INNER
chmod +x "$out/one"
xargs -a "$out/work" -n 2 -P "$jobs" "$out/one"

fail=$(wc -l < "$fails")
printf '%d of %d drew; %d failed\n' "$((total - fail))" "$total" "$fail"
[ "$fail" -eq 0 ]
