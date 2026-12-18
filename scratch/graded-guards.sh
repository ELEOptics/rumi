#!/bin/sh
# SCRATCH (never for review): graded-size's guards at slope 0.4 (the user's oracle, 2026-12-17: R6's triplet bar, the
# committed tier no worse), and the thin-tube digests it moves. Applies scratch/graded.patch (the env-gated prototype).
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
git apply scratch/graded.patch || { echo "patch does not apply"; exit 2; }
echo "== graded 0.4: r6"
rec env RUMI_GRADE=0.4 cargo test -p rumi-mesh-inhouse --test r6 -- --nocapture > /tmp/gg-r6.$$ 2>&1
echo "exit $?"; grep -E "^test |test result|panicked|min dihedral|deg" /tmp/gg-r6.$$ | head -30
echo "== graded 0.4: committed tier"
rec env RUMI_GRADE=0.4 cargo test -p rumi-mesh-score --test committed -- --nocapture > /tmp/gg-tier.$$ 2>&1
echo "exit $?"; grep -E "^test |test result|panicked|outcome|\"model\"" /tmp/gg-tier.$$ | head -40
echo "== graded 0.4: thin-tube digests (expected to move)"
env RUMI_GRADE=0.4 cargo test -p rumi-mesh-inhouse --test identity -- --nocapture > /tmp/gg-id.$$ 2>&1
echo "exit $? (not counted: the digests are expected to move)"; grep -E "^test |test result|panicked|left|right|0x" /tmp/gg-id.$$ | head -20
rc_exit
