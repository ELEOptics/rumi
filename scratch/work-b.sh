#!/bin/sh
# SCRATCH (W, never for review): release. ctc_01 rd at chord 0.04 (seam rule in) alone, every round's node-rounds and
# time; ftc_09 rd at 1.76784 mm; then the committed tier (90 s) and the 33 fetched parts (120 s), outcomes and each
# pass's node-rounds.
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
L=$PWD/work-b.log; rm -f $L
R=$(mktemp -d)
echo "== ctc_01 rd at 46.503 mm, chord 0.04, alone"
( ulimit -t 1500; /usr/bin/time -p env RUMI_SCRATCH_CHORD=0.04 RUMI_WORK_LOG=$L $B one step-at fixtures/step/nist/nist_ctc_01_asme1_rd.stp 46.503 alone $R > /tmp/wb1 2> /tmp/wb1e )
tail -1 /tmp/wb1 | cut -c1-400; grep -E "^(real|user|sys)" /tmp/wb1e
grep -E "^WORK" $L | grep ctc_01
echo "== ftc_09 rd at 1.76784 mm, alone"
( ulimit -t 1500; /usr/bin/time -p env RUMI_WORK_LOG=$L $B one step-at fixtures/step/nist/nist_ftc_09_asme1_rd.stp 1.76784 alone $R > /tmp/wb2 2> /tmp/wb2e )
tail -1 /tmp/wb2 | cut -c1-400; grep -E "^(real|user|sys)" /tmp/wb2e
grep -E "^WORKEND" $L | grep ftc_09
RUMI_WORK_LOG=$L $B score --runs "$R/t" --per-diagonal 0.05 --cpu-s 90 --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
echo "== committed tier"; grep -E "^nist" $R/t.all
RUMI_WORK_LOG=$L $B score --runs "$R/f" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
echo "== fetched"; grep -E "^nist" $R/f.all
echo "== every pass's end (label, rounds, node-rounds, worst deg, s)"
grep ^WORKEND $L
echo "== the last round of each pass with no end (killed)"
grep '^WORK	' $L | awk -F'\t' '{last[$2]=$0} END {for (k in last) print last[k]}' > /tmp/wblast
grep ^WORKEND $L | cut -f2 | sort -u > /tmp/wbend
awk -F'\t' 'NR==FNR {e[$0]=1; next} !($2 in e)' /tmp/wbend /tmp/wblast
exit 0
