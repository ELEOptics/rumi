#!/bin/sh
# SCRATCH (#3332, never for review): each rank regression under P or R on main, read as time or a new failure: the
# part alone, no budget (CPU capped at 1,500 s), base against the candidate, with per-stage timing and the boundary
# check after each volume stage. All runs at once on one mini (CPU time is per process).
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
D=$(mktemp -d)
run() { # name mode file size
  ( ulimit -t 1500; env $2 RUMI_STAGE_LOG=1 RUMI_STAGE_CHECK=1 $B one step-at $3 $4 alone > $D/$1.out 2> $D/$1.err; echo "exit $?" >> $D/$1.out ) &
}
F2=$(ls fixtures/fetched/nist/nist_ctc_02_asme1_ap242-e2*.stp | head -1)
F3a=$(ls fixtures/fetched/nist/nist_ctc_03_asme1_ap203*.stp | head -1)
F3r=$(ls fixtures/fetched/nist/nist_ctc_03_asme1_rc*.stp | head -1)
run ctc02-base RUMI_X=1 $F2 58.352
run ctc02-P RUMI_ANGLE_PATIENCE=1 $F2 58.352
run ctc03ap203-base RUMI_X=1 $F3a 29.745
run ctc03ap203-R RUMI_ANGLE_REQUEUE=1 $F3a 29.745
run ctc03ap203-P RUMI_ANGLE_PATIENCE=1 $F3a 29.745
run ctc03rc-R RUMI_ANGLE_REQUEUE=1 $F3r 29.745
wait
for n in ctc02-base ctc02-P ctc03ap203-base ctc03ap203-R ctc03ap203-P ctc03rc-R; do
  echo "== $n: $(grep -v '^exit' $D/$n.out | tail -1 | cut -c1-600) ($(tail -1 $D/$n.out))"
  grep -E "^STAGE|CHECK|check" $D/$n.err | cut -c1-400 | head -20
  grep -iE "error|refus|panick" $D/$n.err | cut -c1-400 | tail -5
done
exit 0
