#!/bin/sh
# SCRATCH (#3325): ctc_01 rd at the tier size with the seam rule on. At chord 0.04 the aspect probe (the worst-aspect
# tets, read independently) with each volume stage and improve round timed; at chord 0.01 the same timing within
# 900 CPU s. Both at once.
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
F=$PWD/fixtures/step/nist/nist_ctc_01_asme1_rd.stp
rec cargo test --release -p rumi-mesh-score --test scratch_aspect --no-run 2>&1 | tail -1
( ulimit -t 1500; rec env RUMI_SEAM_V2=1 RUMI_SCRATCH_CHORD=0.04 RUMI_STAGE_LOG=1 SCRATCH_ASPECT=$F,46.503 cargo test --release -q -p rumi-mesh-score --test scratch_aspect -- --nocapture > /tmp/asp.04 2>&1; echo "chord 0.04 exit $?" >> /tmp/asp.04 ) &
( ulimit -t 900; rec env RUMI_SEAM_V2=1 RUMI_STAGE_LOG=1 SCRATCH_ASPECT=$F,46.503 cargo test --release -q -p rumi-mesh-score --test scratch_aspect -- --nocapture > /tmp/asp.01 2>&1; echo "chord 0.01 exit $?" >> /tmp/asp.01 ) &
wait
echo "== chord 0.04"; grep -E "^ASPECT|^STAGE|^IMPROVE|exit" /tmp/asp.04 || true
echo "== chord 0.01"; grep -E "^ASPECT|^STAGE|^IMPROVE|exit" /tmp/asp.01 || true
rc_exit
