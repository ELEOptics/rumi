#!/bin/sh
# SCRATCH (#3296): the workspace tests under each seam-runaway prototype; the failing tests of each.
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
for e in RUMI_SEAM_WRAP RUMI_SEAM_B RUMI_SEAM_FLOOR; do
  echo "== $e"
  env $e=1 cargo test --workspace --no-fail-fast 2>&1 | grep -E "^test .* FAILED|^test result: FAILED|panicked at" | sort | uniq -c | head -60 || true
  echo "== $e done"
done
exit 0
