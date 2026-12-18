#!/bin/sh
# SCRATCH (never for review): the whole workspace suite at engines/carved-flip's head 7f3674c4, no fail-fast, listing
# every failed test. Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends with the tests'
# status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
L=$(mktemp)
rec cargo test --workspace --no-fail-fast > $L 2>&1
grep -E '^test result:' $L | awk '{p+=$4; f+=$6; i+=$8} END {print "binaries " NR ", passed " p ", failed " f ", ignored " i}'
echo "== failed tests"
grep -E '^test .* FAILED$' $L || true
sed -n '/^failures:$/,/^test result/p' $L | head -200
rc_exit
