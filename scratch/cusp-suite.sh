#!/bin/bash
# SCRATCH (corner-fan CR, never for review): the whole workspace suite, no fail-fast, at this commit (the prototype on
# e175b60a). Lists every failed test.
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
L=$(mktemp)
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
cargo test --workspace --no-fail-fast > $L 2>&1
rc=$?
grep -E '^test result:' $L | awk '{p+=$4; f+=$6; i+=$8} END {print "binaries " NR ", passed " p ", failed " f ", ignored " i}'
echo "== failed tests"
grep -E '^test .* FAILED$' $L
echo "== failures"
sed -n '/^failures:$/,/^test result/p' $L | head -300
grep -E 'error: test failed|error\[' $L | head -20
echo "cargo test exit $rc"
exit $rc
