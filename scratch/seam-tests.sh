#!/bin/sh
# SCRATCH (#3296): the workspace tests under each seam-runaway prototype; the failing tests of each.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
for e in "RUMI_SEAM_B=1 RUMI_SEAM_SNAP=1"; do
  echo "== $e"
  rec env $e cargo test --workspace --no-fail-fast > /tmp/seam-tests.$$ 2>&1
  echo "exit $?"
  grep -E "^test .* FAILED|^test result: FAILED|panicked at|^error" /tmp/seam-tests.$$ | sort | uniq -c | head -60 || true
  grep -E "^test result" /tmp/seam-tests.$$ | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}' || true
  grep -E "tube .* mm: .* digest" /tmp/seam-tests.$$ || true
  echo "== $e done"
done
rc_exit
