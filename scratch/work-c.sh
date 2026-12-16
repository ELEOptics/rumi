#!/bin/sh
# SCRATCH (W, never for review): release, alone. ctc_01 rd at 46.503 mm with chord 0.04 (seam rule in): every improve
# round's node-rounds and time, and the run's CPU; ftc_09 rd at 1.76784 mm (#3320's size): its pass's node-rounds.
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
L=$PWD/work-c.log; rm -f $L
echo "== ctc_01 rd at 46.503 mm, chord 0.04, alone"
( ulimit -t 1500; /usr/bin/time -p env RUMI_SCRATCH_CHORD=0.04 RUMI_WORK_LOG=$L $B one step-at fixtures/step/nist/nist_ctc_01_asme1_rd.stp 46.503 alone > /tmp/wc1 2> /tmp/wc1e )
tail -1 /tmp/wc1 | cut -c1-400; grep -E "^(real|user|sys)" /tmp/wc1e; tail -3 /tmp/wc1e | cut -c1-300
grep -E "^WORK" $L
echo "== ftc_09 rd at 1.76784 mm, alone"
( ulimit -t 1500; /usr/bin/time -p env RUMI_WORK_LOG=$L.2 $B one step-at fixtures/step/nist/nist_ftc_09_asme1_rd.stp 1.76784 alone > /tmp/wc2 2> /tmp/wc2e )
tail -1 /tmp/wc2 | cut -c1-400; grep -E "^(real|user|sys)" /tmp/wc2e
grep -E "^WORKEND" $L.2
exit 0
