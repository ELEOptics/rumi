#!/usr/bin/env sh
# oracle: spec #212 (5238 stale rumi-mesh-gmsh-* dirs counted in $TMPDIR): no .rs under crates/ roots a run in the system temp dir; unit tests use target/tmp and integration tests CARGO_TARGET_TMPDIR, which cargo clean removes.
set -u
here=$(cd "$(dirname "$0")/../.." && pwd)
if [ -z "${INCLUDE_IGNORED:-}" ]; then
  echo "skip: #342: the temp-dir roots move to target/tmp in #114 and #341"
  exit 77
fi
out=$(grep -rnF --include='*.rs' 'temp_dir(' "$here/crates")
rc=$?
if [ $rc -gt 1 ]; then
  echo "FAIL grep broke (exit $rc)"; exit 2
fi
if [ $rc = 0 ]; then
  echo "FAIL these call temp_dir():"
  printf '%s\n' "$out"
  exit 1
fi
echo "ok   no .rs under crates/ calls temp_dir()"
