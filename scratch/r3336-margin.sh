#!/bin/sh
# SCRATCH (#3336/#3339, never for review): ctc_03 rc's CPU time under P and #3336's fix on a mini, as #3320's margin was
# measured: three runs alone, one after another, then eight copies at once. The scorer's own seconds and user CPU.
set -u
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
F=fixtures/step/nist/nist_ctc_03_asme1_rc.stp
R=$(mktemp -d)
one() { ( ulimit -t 1500; /usr/bin/time -p $B one step-at $F 29.745 alone > $R/$1.out 2> $R/$1.err ); echo "$1: $(tail -1 $R/$1.out | cut -c1-260) | $(grep -E '^(real|user)' $R/$1.err | tr '\n' ' ')"; }
echo "== alone"
for i in 1 2 3; do one alone-$i; done
echo "== eight at once"
for i in 1 2 3 4 5 6 7 8; do one load-$i & done
wait
exit 0
