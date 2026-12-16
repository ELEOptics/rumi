#!/bin/sh
# SCRATCH (#3296): nist ctc_01 at the tier size, release, a 50 min CPU cap, with each face's triangulation and refine
# progress logged (RUMI_FACE_LOG): which face holds the time, its point count against the face budget, and whether the
# budget is reached.
set -u
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
L=$(mktemp)
( ulimit -t 3000; RUMI_FACE_LOG=1 /usr/bin/time -l target/release/rumi-mesh-score one step fixtures/step/nist/nist_ctc_01_asme1_rd.stp 0.05 alone ) > $L.out 2> $L
echo "exit $?"
echo "== faces done, slowest 15"; grep "^FACELOG done" $L | sort -t' ' -k9 -g -r | head -15 || true
echo "== faces started and never done"; grep "^FACELOG start" $L | sed 's/start //' | while read -r f n r k; do grep -q "^FACELOG done face $n round $k:" $L || echo "face $n round $k"; done || true
echo "== the last 25 refine lines"; grep "^FACELOG refine" $L | tail -25 || true
echo "== counts"; grep -c "^FACELOG done" $L || true
grep -E "maximum resident|peak memory|real|user|sys" $L | head -5 || true
tail -3 $L.out | cut -c1-300 || true
exit 0
