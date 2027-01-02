#!/usr/bin/env sh
# oracle: spec #212 (5238 stale rumi-mesh-gmsh-* dirs counted in $TMPDIR): no .rs under crates/ roots a run in the system temp dir; unit tests use target/tmp and integration tests CARGO_TARGET_TMPDIR, which cargo clean removes.
# Catches the literal `temp_dir(` and `"TMPDIR"` (std::env::var("TMPDIR"); CARGO_TARGET_TMPDIR is fine). Not caught: temp_dir passed as a
# fn pointer. Known limit (#369): the unit-test root is the fixed `../../target/tmp`, which ignores
# CARGO_TARGET_DIR; a relocated target dir leaves it in place.
# Own case first: a fixture line with `"TMPDIR"` must be reported, else the guard is blind to it.
set -u
here=$(cd "$(dirname "$0")/../.." && pwd)

# scan <dir>: print matching lines; exit 0 = found, 1 = none, 2 = grep broke.
scan() {
  grep -rnF --include='*.rs' -e 'temp_dir(' -e '"TMPDIR"' "$1"
}

fx=$(mktemp -d "$here/target/tmp-guard-case.XXXXXX" 2>/dev/null) || {
  mkdir -p "$here/target" && fx=$(mktemp -d "$here/target/tmp-guard-case.XXXXXX")
} || { echo "FAIL cannot make fixture dir"; exit 2; }
trap 'rm -rf "$fx"' EXIT
# dash runs the EXIT trap only on a normal exit: INT and TERM exit, which then runs it once.
trap 'exit 130' INT
trap 'exit 143' TERM
printf 'fn f() { let _ = std::env::var("TMPDIR"); }\n' > "$fx/a.rs"
if ! scan "$fx" >/dev/null; then
  echo "FAIL guard misses a \"TMPDIR\" line"; exit 1
fi
printf 'fn f() { let _ = env!("CARGO_TARGET_TMPDIR"); }\n' > "$fx/a.rs"
if scan "$fx" >/dev/null; then
  echo "FAIL guard flags CARGO_TARGET_TMPDIR"; exit 1
fi

out=$(scan "$here/crates")
rc=$?
if [ $rc -gt 1 ]; then
  echo "FAIL grep broke (exit $rc)"; exit 2
fi
if [ $rc = 0 ]; then
  echo "FAIL these root a run in the system temp dir (temp_dir( or \"TMPDIR\"):"
  printf '%s\n' "$out"
  exit 1
fi
echo "ok   no .rs under crates/ calls temp_dir() or reads TMPDIR"
