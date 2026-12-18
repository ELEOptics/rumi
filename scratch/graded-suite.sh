#!/bin/sh
# SCRATCH (never for review): the whole workspace suite at engines/graded-size's head, to list every assertion the graded
# interior moves. Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
rec cargo test --workspace --no-fail-fast > /tmp/gs.$$ 2>&1
echo "exit $?"
grep -E "^test .* FAILED|panicked at|^---- " /tmp/gs.$$ | head -60 || true
grep -A12 -E "^---- " /tmp/gs.$$ | grep -E "left|right|assertion|panicked" | head -40 || true
grep -E "^test result" /tmp/gs.$$ | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}' || true
grep -cE "^test result" /tmp/gs.$$ || true
rc_exit
