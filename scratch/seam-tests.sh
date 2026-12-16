#!/bin/sh
# SCRATCH (#3296): the workspace tests under each seam-runaway prototype; the failing tests of each.
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
for e in "RUMI_SEAM_B=1 RUMI_SEAM_SNAP=1"; do
  echo "== $e"
  env $e cargo test --workspace --no-fail-fast > /tmp/seam-tests.$$ 2>&1
  echo "exit $?"
  grep -E "^test .* FAILED|^test result: FAILED|panicked at|^error" /tmp/seam-tests.$$ | sort | uniq -c | head -60 || true
  grep -E "^test result" /tmp/seam-tests.$$ | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}' || true
  grep -E "tube .* mm: .* digest" /tmp/seam-tests.$$ || true
  echo "== $e done"
done
exit 0
