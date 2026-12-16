#!/bin/sh
# SCRATCH (#3332, never pushed): stc_10 ap242-e2 at 8.881 mm, base against R, with the angle log, per-stage timing
# and the per-stage boundary check.
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
F=$(ls fixtures/fetched/nist/nist_stc_10_asme1_ap242-e2*.stp | head -1)
for m in RUMI_X=1 RUMI_ANGLE_REQUEUE=1; do
  ( ulimit -t 900; env $m RUMI_ANGLE_LOG=1 RUMI_STAGE_LOG=1 RUMI_STAGE_CHECK=1 target/release/rumi-mesh-score one step-at $F 8.881 alone > /tmp/s10.out 2> /tmp/s10.err )
  echo "== $m: $(tail -1 /tmp/s10.out | cut -c1-500)"
  grep -E "^STAGE" /tmp/s10.err
  echo "ANGLEEND $(grep -c ANGLEEND /tmp/s10.err), ANGLEHELD $(grep -c ANGLEHELD /tmp/s10.err)"
  grep -E "^ANGLE" /tmp/s10.err | sed -E 's/.*FaceId\(([0-9]+)\).*/\1/' | sort -n | uniq -c | sort -rn | head -8 | tr '\n' ' '; echo
  grep -E "^ANGLE" /tmp/s10.err | tail -8
done
exit 0
