#!/bin/sh
# SCRATCH (#3336, never for review): the boundary check's directed-edge rule against main with the red test (the nearer plane
# only): the committed tier (90 s) and the 33 fetched parts (120 s), base against the fix, plus ctc_03 rc alone.
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
R=$(mktemp -d)
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
cp target/release/rumi-mesh-score $R/fix
git show e836d3bc:crates/rumi-mesh-inhouse/src/lib.rs > crates/rumi-mesh-inhouse/src/lib.rs
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
cp target/release/rumi-mesh-score $R/base
git checkout crates/rumi-mesh-inhouse/src/lib.rs
for v in base fix; do
  $R/$v score --runs "$R/t-$v" --per-diagonal 0.05 --cpu-s 90 --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
  grep -E "^nist" $R/t.all | sed -E 's/ in [0-9.]+ s//' | sort > "$R/t-$v.txt"
  $R/$v score --runs "$R/f-$v" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
  grep -E "^nist" $R/f.all | sed -E 's/ in [0-9.]+ s//' | sort > "$R/f-$v.txt"
done
echo "== committed tier, base"; cat "$R/t-base.txt"
echo "== committed tier, base vs fix"; diff "$R/t-base.txt" "$R/t-fix.txt" || true
echo "== fetched, base"; cat "$R/f-base.txt"
echo "== fetched, base vs fix"; diff "$R/f-base.txt" "$R/f-fix.txt" || true
for v in base fix; do
  echo "== ctc_03 rc alone, $v"
  ( ulimit -t 1500; /usr/bin/time -p $R/$v one step-at fixtures/step/nist/nist_ctc_03_asme1_rc.stp 29.745 alone $R/one-$v 2>&1 | tail -4 | cut -c1-600 )
done
exit 0
