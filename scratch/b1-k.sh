#!/bin/sh
# SCRATCH (#3325, B1's k, never for review): main with #3335, base against RUMI_CHORD_PER_SIZE=0.001: the workspace,
# the committed tier (90 s), the 33 fetched parts (120 s), and ctc_01 rd alone at its default size.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
K=0.001
echo "== workspace, RUMI_CHORD_PER_SIZE=$K"
rec env RUMI_CHORD_PER_SIZE=$K cargo test --workspace --no-fail-fast > /tmp/b1-tests.$$ 2>&1
echo "exit $?"
grep -E "^test .* FAILED|panicked at|regressions" -A3 /tmp/b1-tests.$$ | head -40 || true
grep -E "^test result" /tmp/b1-tests.$$ | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}' || true
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
R=$(mktemp -d)
for m in "RUMI_X=1" "RUMI_CHORD_PER_SIZE=$K"; do
  env $m $B score --runs "$R/t-$m" --per-diagonal 0.05 --cpu-s 90 --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
  grep -E "^nist" $R/t.all | sort > "$R/t-$m.txt"
  env $m $B score --runs "$R/f-$m" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
  grep -E "^nist" $R/f.all | sort > "$R/f-$m.txt"
done
strip() { sed -E 's/ in [0-9.]+ s//' "$1"; }
echo "== committed tier, base (with times)"; cat "$R/t-RUMI_X=1.txt"
echo "== committed tier, B1 (with times)"; cat "$R/t-RUMI_CHORD_PER_SIZE=$K.txt"
echo "== committed tier, base vs B1"; diff "$(strip "$R/t-RUMI_X=1.txt" > $R/a; echo $R/a)" "$(strip "$R/t-RUMI_CHORD_PER_SIZE=$K.txt" > $R/b; echo $R/b)" || true
echo "== fetched, base (with times)"; cat "$R/f-RUMI_X=1.txt"
echo "== fetched, B1 (with times)"; cat "$R/f-RUMI_CHORD_PER_SIZE=$K.txt"
echo "== fetched, base vs B1"; diff "$(strip "$R/f-RUMI_X=1.txt" > $R/c; echo $R/c)" "$(strip "$R/f-RUMI_CHORD_PER_SIZE=$K.txt" > $R/d; echo $R/d)" || true
echo "== ctc_01 rd alone at 46.503 mm, B1"
( ulimit -t 1500; RUMI_CHORD_PER_SIZE=$K /usr/bin/time -p $B one step-at fixtures/step/nist/nist_ctc_01_asme1_rd.stp 46.503 alone $R/one 2>&1 | tail -4 | cut -c1-600 )
rc_exit
