#!/bin/sh
# SCRATCH (W, never for review): node-rounds of every improve pass in the workspace suite, debug as the gate runs it.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
L=$PWD/work-a.log; rm -f $L
rec env RUMI_WORK_LOG=$L cargo test --workspace --no-fail-fast > /tmp/wa.$$ 2>&1
echo "exit $?"
grep -E "^test .* FAILED|panicked at" /tmp/wa.$$ | head -20 || true
grep -E "^test result" /tmp/wa.$$ | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}' || true
echo "== passes: $(grep -c ^WORKEND $L), labels $(grep ^WORKEND $L | cut -f2 | sort -u | wc -l)"
echo "== top 40 passes by node-rounds (label, rounds, node-rounds, worst deg, s)"
grep ^WORKEND $L | sort -t"$(printf '\t')" -k4,4nr | head -40
echo "== labels with rounds: $(grep '^WORK	' $L | cut -f2 | sort -u | wc -l); with an end: $(grep ^WORKEND $L | cut -f2 | sort -u | wc -l)"
rc_exit
