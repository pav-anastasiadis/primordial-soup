#!/bin/sh
# Replays seed 6 and keeps its first 4,096 programs at many epochs, in
# runs/crash. Needs a release build. Pass epochs, in order, to choose others.
set -e
cd "$(dirname "$0")/.."

HEADER_BYTES=48
PROGRAMS=4096
PROGRAM_LEN=64
KEEP=$((HEADER_BYTES + PROGRAMS * PROGRAM_LEN))
OUT="${OUT:-runs/crash}"

if [ $# -eq 0 ]; then
  set -- $(seq 1900 4 2100) $(seq 2120 20 2540) $(seq 2544 2 2604)
fi

mkdir -p "$OUT"
for epoch in "$@"; do
  target/release/primordial-soup --seed 6 --epochs "$epoch" \
    --after-takeover continue --out "$OUT/replay" > /dev/null
  head -c "$KEEP" "$OUT/replay/seed-6/latest.soup" > "$OUT/$epoch.part"
done
