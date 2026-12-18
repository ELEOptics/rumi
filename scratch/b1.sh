#!/bin/sh
# SCRATCH (#3325, B1): the chord max(MESH_CHORD, k * size), with the seam rule on: the workspace tests, ctc_01 rd at
# 900 CPU s, and the committed tier (90 s), against the seam rule alone.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
K=${K:-0.001}
echo "== workspace, RUMI_SEAM_V2=1 RUMI_CHORD_PER_SIZE=$K"
rec env RUMI_SEAM_V2=1 RUMI_CHORD_PER_SIZE=$K cargo test --workspace --no-fail-fast > /tmp/b1-tests.$$ 2>&1
echo "exit $?"
grep -E "^test .* FAILED|panicked at" /tmp/b1-tests.$$ | sort | uniq -c | head -40 || true
grep -E "^test result" /tmp/b1-tests.$$ | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}' || true
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
R=$(mktemp -d)
echo "== ctc_01 rd alone, 900 CPU s"
RUMI_SEAM_V2=1 RUMI_CHORD_PER_SIZE=$K $B score --runs "$R/c1" --per-diagonal 0.05 --cpu-s 900 fixtures/step/nist/nist_ctc_01_asme1_rd.stp 2>&1 | grep -E "^nist" || true
for m in "RUMI_X=1" "RUMI_CHORD_PER_SIZE=$K"; do
  RUMI_SEAM_V2=1 env $m $B score --runs "$R/t-$m" --per-diagonal 0.05 --cpu-s 90 --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
  echo "== committed tier, seam rule, $m"; grep -E "^nist" $R/t.all | sort
done
rc_exit
