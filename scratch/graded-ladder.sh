#!/bin/sh
# SCRATCH (never for review): graded-size's guards for each slope in $GS (default "none 0.5 0.35 0.3"; "none" is
# ungraded): R6's triplet (per-region min dihedral), the committed tier, and the thin-tube digests (expected to move,
# not counted). Applies scratch/graded.patch (the env-gated prototype; RUMI_GRADE is the slope).
# Every counted `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
git apply scratch/graded.patch || { echo "patch does not apply"; exit 2; }
for g in ${GS:-none 0.5 0.35 0.3}; do
  if [ "$g" = none ]; then E="RUMI_NO_GRADE=1"; else E="RUMI_GRADE=$g"; fi
  echo "==== slope $g"
  t0=$(date +%s)
  rec env $E cargo test -p rumi-mesh-inhouse --test r6 -- --nocapture > /tmp/gl-r6.$$ 2>&1
  echo "r6 exit $? ($(( $(date +%s) - t0 )) s)"
  grep -E "^test .*(ok|FAILED)$|test result|panicked|region .*min dihedral|wall time" /tmp/gl-r6.$$ | head -30
  t0=$(date +%s)
  rec env $E cargo test -p rumi-mesh-score --test committed -- --nocapture > /tmp/gl-tier.$$ 2>&1
  echo "tier exit $? ($(( $(date +%s) - t0 )) s)"
  grep -E "^test .*(ok|FAILED)$|test result|panicked|outcome" /tmp/gl-tier.$$ | head -30
  env $E cargo test -p rumi-mesh-inhouse --test identity -- --nocapture > /tmp/gl-id.$$ 2>&1
  echo "identity exit $? (not counted: graded digests are expected to move)"
  grep -E "test result|left|right|0x" /tmp/gl-id.$$ | head -8
done
rc_exit
