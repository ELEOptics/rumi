#!/bin/sh
# SCRATCH (#3318): improve's own dihedral with one orientation per tet too. The tube digests (identity.rs, which
# fails naming the new digest if a mesh moved), improve's unit tests, then the listed parts both ways.
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
cargo test -p rumi-mesh-tet --lib improve 2>&1 | grep -E "^test result|FAILED|panicked" || true
cargo test -p rumi-mesh-inhouse --test identity -- --nocapture 2>&1 | grep -E "tube|digest|^test |panicked|left|right" || true
sh scratch/dihed-score.sh listed
