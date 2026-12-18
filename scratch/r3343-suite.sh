#!/bin/bash
# SCRATCH (#3343 direction (a), never for review): the whole workspace suite, no fail-fast, with the carved flip
# (r3343-carved.patch) on #3371's head (ee1f7e94). Lists every failed test. Every `cargo test` runs under `rec`, which
# records a nonzero exit; `rc_exit` ends with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
git apply scratch/r3343-carved.patch || { echo "carved patch failed"; exit 1; }
L=$(mktemp)
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
rec cargo test --workspace --no-fail-fast > $L 2>&1
grep -E '^test result:' $L | awk '{p+=$4; f+=$6; i+=$8} END {print "binaries " NR ", passed " p ", failed " f ", ignored " i}'
echo "== failed tests"
grep -E '^test .* FAILED$|^    [a-z_:0-9]+$' $L
echo "== failures"
sed -n '/^failures:$/,/^test result/p' $L | head -300
git checkout -- crates
rc_exit
