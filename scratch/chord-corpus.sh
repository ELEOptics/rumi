#!/bin/sh
# SCRATCH (#3325): what the default chord costs. With the seam rule on (RUMI_SEAM_V2), per chord (mm): ctc_01 rd alone at
# the tier size with 900 CPU s, ctc_01's surface alone, then the committed tier (90 s) against chord 0.01.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
R=$(mktemp -d)
echo "== ctc_01 rd alone, 900 CPU s"
for c in ${CHORDS:-0.01 0.04 0.16}; do
  ( RUMI_SEAM_V2=1 RUMI_SCRATCH_CHORD=$c $B score --runs "$R/c1-$c" --per-diagonal 0.05 --cpu-s 900 fixtures/step/nist/nist_ctc_01_asme1_rd.stp 2>&1 | grep -E "^nist" | sed "s/^/chord $c: /" || true ) &
done
wait
echo "== ctc_01 rd surface alone"
for c in ${CHORDS:-0.01 0.04 0.16}; do
  ( ulimit -t 300; rec env RUMI_SEAM_V2=1 RUMI_SCRATCH_CHORD=$c SCRATCH_SURF_STEP=$PWD/fixtures/step/nist/nist_ctc_01_asme1_rd.stp,46.503 cargo test --release -q -p rumi-mesh-surf --test scratch_step_surf -- --nocapture 2>&1 ) | grep -E "^STEPSURF" | sed -E "s|^STEPSURF [^ ]* |chord $c: |"
done
for c in ${CHORDS:-0.01 0.04 0.16}; do
  RUMI_SEAM_V2=1 RUMI_SCRATCH_CHORD=$c $B score --runs "$R/t-$c" --per-diagonal 0.05 --cpu-s 90 --jobs 4 fixtures/step/nist/*.stp > $R/t-$c.all 2>&1
  grep -E "^nist" $R/t-$c.all | sort > $R/t-$c.txt
  echo "== committed tier, chord $c"; cat $R/t-$c.txt
done
rc_exit
