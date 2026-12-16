#!/bin/sh
# SCRATCH (#3325, never for review): B1's movers alone, no budget (CPU capped at 1,500 s), base against
# RUMI_CHORD_PER_SIZE=0.001, with the outcome's detail: ctc_04 ap203 (rank loss at 120 s), ftc_08 e2 and stc_08 (new
# mesh-tet refusals), ctc_01 rd. Each run in parallel on one mini (CPU time is per process).
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
R=$(mktemp -d)
run() { # name env file size
  ( ulimit -t 1500; env $2 /usr/bin/time -p $B one step-at $3 $4 alone > $R/$1.out 2> $R/$1.err; echo "exit $?" >> $R/$1.out ) &
}
f() { ls fixtures/fetched/nist/$1*.stp fixtures/step/nist/$1*.stp 2>/dev/null | head -1; }
run c4-base RUMI_X=1 $(f nist_ctc_04_asme1_ap203) 46.783
run c4-b1 RUMI_CHORD_PER_SIZE=0.001 $(f nist_ctc_04_asme1_ap203) 46.783
run f8-base RUMI_X=1 $(f nist_ftc_08_asme1_ap242-e2) 19.302
run f8-b1 RUMI_CHORD_PER_SIZE=0.001 $(f nist_ftc_08_asme1_ap242-e2) 19.302
run s8-b1 RUMI_CHORD_PER_SIZE=0.001 $(f nist_stc_08_asme1_ap242-e3) 19.301
run c1-b1 RUMI_CHORD_PER_SIZE=0.001 $(f nist_ctc_01_asme1_rd) 46.503
wait
for n in c4-base c4-b1 f8-base f8-b1 s8-b1 c1-b1; do
  echo "== $n: $(grep -v '^exit' $R/$n.out | tail -1 | cut -c1-500) ($(tail -1 $R/$n.out)) $(grep -E '^user' $R/$n.err)"
done
exit 0
