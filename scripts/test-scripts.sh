#!/usr/bin/env sh
# Runs each scripts/tests/*.test.sh. Exit 0 = pass, 77 = skip (must print `skip: #<issue>: why`,
# ADR-0011's form), anything else = fail. One line per test: `<name>: pass`, `<name>: skip (#<n>: why)`,
# `<name>: FAIL`. A skipped acceptance test runs anyway under --include-ignored (INCLUDE_IGNORED=1),
# as `cargo test --include-ignored` does.
set -u
cd "$(dirname "$0")/.."
INCLUDE_IGNORED=
[ "${1:-}" != --include-ignored ] || INCLUDE_IGNORED=1
export INCLUDE_IGNORED
fail=0
for t in scripts/tests/*.test.sh; do
  [ -f "$t" ] || continue
  name=$(basename "$t" .test.sh)
  out=$(sh "$t" 2>&1)
  rc=$?
  case $rc in
    0) echo "$name: pass" ;;
    77)
      why=$(printf '%s\n' "$out" | sed -n 's/^skip: \(#[0-9][0-9]*: .*[^ ]\)$/\1/p' | head -n 1)
      if [ -n "$why" ]; then
        echo "$name: skip ($why)"
      else
        echo "$name: FAIL (skip without #<issue>: why)"; fail=1
      fi ;;
    *) echo "$name: FAIL"; printf '%s\n' "$out" | sed 's/^/    /'; fail=1 ;;
  esac
done
exit $fail
