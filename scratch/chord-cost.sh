#!/bin/sh
# SCRATCH (B2's estimate, never for review): time per stage and counts against the chord, one run at a time on one
# mini (main with #3335). Tier parts at their tier size and a lens at 1, 0.5 and 0.25 mm, chords 0.01 to 0.08 mm.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
rec cargo test --release -p rumi-mesh-inhouse --test scratch_chord_lens --no-run 2>&1 | tail -1
B=target/release/rumi-mesh-score
f() { ls fixtures/step/nist/$1*.stp fixtures/fetched/nist/$1*.stp 2>/dev/null | head -1; }
for c in 0.08 0.04 0.02 0.01; do
  for p in "nist_ftc_11_asme1_rb 4.457" "nist_ftc_09_asme1_rd 16.909" "nist_stc_09_asme1_ap242-e3 16.909" "nist_ctc_03_asme1_ap242-e2 29.745" "nist_ctc_01_asme1_rd 46.503"; do
    set -- $p
    echo "== $1 at $2 mm, chord $c"
    ( ulimit -t 1800; RUMI_SCRATCH_CHORD=$c RUMI_STAGE_LOG=1 /usr/bin/time -p $B one step-at $(f $1) $2 alone 2>&1 ) | grep -E "^STAGE|^\{\"detail|^user" | grep -v '"seconds":0.0,' | sed -E 's/"quality":\{([^}]*)\}/\1/' | cut -c1-300
  done
  for s in 1 0.5 0.25; do
    echo "== lens at $s mm, chord $c"
    ( ulimit -t 1800; rec env RUMI_SCRATCH_CHORD=$c RUMI_STAGE_LOG=1 RUMI_CHORD_LENS=$s cargo test -q --release -p rumi-mesh-inhouse --test scratch_chord_lens -- --nocapture 2>&1 ) | grep -E "^STAGE|^LENS" | cut -c1-300
  done
done
rc_exit
