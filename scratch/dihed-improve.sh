#!/bin/sh
# SCRATCH (#3318): improve's own dihedral with one orientation per tet too. The tube digests (identity.rs, which
# fails naming the new digest if a mesh moved), improve's unit tests, then the listed parts both ways.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
rec cargo test -p rumi-mesh-tet --lib improve 2>&1 | grep -E "^test result|FAILED|panicked"
rec cargo test -p rumi-mesh-inhouse --test identity -- --nocapture 2>&1 | grep -E "tube|digest|^test |panicked|left|right"
sh scratch/dihed-score.sh listed
rc_exit
