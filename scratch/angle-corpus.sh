#!/bin/sh
# SCRATCH (#3332): the angle loop's candidates against main's behaviour (seam rule off): the workspace tests under each,
# then the committed tier (90 s) and the 33 fetched parts (120 s), base against each.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
for e in RUMI_ANGLE_REQUEUE=1 RUMI_ANGLE_PATIENCE=1; do
  echo "== workspace, $e"
  rec env $e cargo test --workspace --no-fail-fast > /tmp/ang-tests.$$ 2>&1
  echo "exit $?"
  grep -E "^test .* FAILED|panicked at" /tmp/ang-tests.$$ | sort | uniq -c | head -30 || true
  grep -E "^test result" /tmp/ang-tests.$$ | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}' || true
done
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
R=$(mktemp -d)
for m in "RUMI_X=1" "RUMI_ANGLE_REQUEUE=1" "RUMI_ANGLE_PATIENCE=1"; do
  env $m $B score --runs "$R/t-$m" --per-diagonal 0.05 --cpu-s 90 --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
  grep -E "^nist" $R/t.all | sed -E 's/ in [0-9.]+ s//' | sort > "$R/t-$m.txt"
  env $m $B score --runs "$R/f-$m" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
  grep -E "^nist" $R/f.all | sed -E 's/ in [0-9.]+ s//' | sort > "$R/f-$m.txt"
done
echo "== committed tier, base"; cat "$R/t-RUMI_X=1.txt"
echo "== fetched, base"; cat "$R/f-RUMI_X=1.txt"
for m in "RUMI_ANGLE_REQUEUE=1" "RUMI_ANGLE_PATIENCE=1"; do
  echo "== committed tier, base vs $m"; diff "$R/t-RUMI_X=1.txt" "$R/t-$m.txt" || true
  echo "== fetched, base vs $m"; diff "$R/f-RUMI_X=1.txt" "$R/f-$m.txt" || true
done
rc_exit
