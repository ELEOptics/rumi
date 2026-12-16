#!/bin/sh
# SCRATCH (engines/mesh-quality-1, never for review): the group's head against main (2d8b4f80): the committed tier at
# the baseline's sizes and budget (90 s), and the 33 fetched parts (120 s, 0.05 x diagonal).
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
R=$(mktemp -d)
B=fixtures/step/nist/inhouse.baseline.json
cp $B $R/baseline.json
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
cp target/release/rumi-mesh-score $R/head
git checkout c498a881 -- crates
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
cp target/release/rumi-mesh-score $R/base
git checkout HEAD -- crates
for v in base head; do
  echo "== committed tier, $v, against the head's baseline"
  $R/$v score --runs "$R/t-$v" --baseline $R/baseline.json --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
  grep -E "^regressed|^nist" $R/t.all | tee "$R/t-$v.raw" | cut -c1-200
  grep -E "^nist" "$R/t-$v.raw" | sed -E 's/ in [0-9.]+ s//' | sort > "$R/t-$v.txt"
  $R/$v score --runs "$R/f-$v" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
  grep -E "^nist" $R/f.all | sed -E 's/ in [0-9.]+ s//' | sort > "$R/f-$v.txt"
done
echo "== committed tier, base vs head"; diff "$R/t-base.txt" "$R/t-head.txt" || true
echo "== fetched, base"; cat "$R/f-base.txt"
echo "== fetched, base vs head"; diff "$R/f-base.txt" "$R/f-head.txt" || true
exit 0
