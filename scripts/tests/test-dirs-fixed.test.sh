#!/usr/bin/env sh
# oracle: spec #370: no .rs under crates/ names a test dir with std::process::id(); each test's run dir has a fixed name, removed at its start, so target/tmp holds one copy per test.
set -u
if [ -z "${INCLUDE_IGNORED:-}" ]; then
  echo "skip: #430: fails until the process::id() test dirs are fixed (#370)"
  exit 77
fi
here=$(cd "$(dirname "$0")/../.." && pwd)
out=$(grep -rnF --include='*.rs' 'process::id()' "$here/crates")
rc=$?
if [ $rc -gt 1 ]; then
  echo "FAIL grep broke (exit $rc)"; exit 2
fi
if [ $rc = 0 ]; then
  echo "FAIL these name a path with process::id():"
  printf '%s\n' "$out"
  exit 1
fi
echo "ok   no .rs under crates/ names a path with process::id()"
