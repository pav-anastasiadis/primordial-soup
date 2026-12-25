#!/bin/sh
# Replays a seed and keeps its first 4,096 programs at many epochs. Needs a
# release build. Defaults to the seed 6 crash. For others:
#   SEED=4 OUT=runs/seed-4-snaps analysis/snapshots.sh 4200 4204 ...
# PROGRAMS=131072 keeps the whole soup, which backtrace.js needs.
set -e
cd "$(dirname "$0")/.."

HEADER_BYTES=48
PROGRAMS="${PROGRAMS:-4096}"
PROGRAM_LEN=64
KEEP=$((HEADER_BYTES + PROGRAMS * PROGRAM_LEN))
OUT="${OUT:-runs/crash}"
SEED="${SEED:-6}"

if [ $# -eq 0 ]; then
  set -- $(seq 1900 4 2100) $(seq 2120 20 2540) $(seq 2544 2 2604)
fi

mkdir -p "$OUT"
for epoch in "$@"; do
  target/release/primordial-soup --seed "$SEED" --epochs "$epoch" \
    --after-takeover continue --out "$OUT/replay" > /dev/null
  head -c "$KEEP" "$OUT/replay/seed-$SEED/latest.soup" > "$OUT/$epoch.part"
done
