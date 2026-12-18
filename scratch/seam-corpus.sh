#!/bin/sh
# SCRATCH (#3296): the seam-runaway prototypes against main's behaviour. Per variant (base; A wrap; B no cut asked off
# the face; F a cut piece floored at the face's shortest other piece; C a boundary over the face budget refused):
# nist ctc_01 rd alone at the tier size with 900 CPU s, then the committed tier (90 s) and the 33 fetched parts (120 s).
# Every `cargo test` runs under `rec`, which records a nonzero exit; `rc_exit` ends the script with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=target/release/rumi-mesh-score
R=$(mktemp -d)
env_of() { case $1 in base) echo RUMI_X=1;; A) echo RUMI_SEAM_WRAP=1;; B) echo RUMI_SEAM_B=1;; F) echo RUMI_SEAM_FLOOR=1;; C) echo RUMI_SEAM_GUARD=1;; BG) echo RUMI_SEAM_B=1 RUMI_SEAM_SNAP=1;; V2) echo RUMI_SEAM_V2=1;; esac; }
echo "== ctc_01 rd alone, 900 CPU s, the five at once"
for m in ${CTC01:-base A B F C}; do
  ( env $(env_of $m) $B score --runs "$R/c1-$m" --per-diagonal 0.05 --cpu-s 900 fixtures/step/nist/nist_ctc_01_asme1_rd.stp 2>&1 | grep -E "^nist" | sed "s/^/$m: /" || true ) &
done
wait
for m in ${TIER:-base A B F}; do
  env $(env_of $m) $B score --runs "$R/t-$m" --per-diagonal 0.05 --cpu-s 90 --jobs 4 fixtures/step/nist/*.stp > $R/t-$m.all 2>&1
  grep -E "^nist" $R/t-$m.all | sed -E 's/ in [0-9.]+ s//' | sort > $R/t-$m.txt
  env $(env_of $m) $B score --runs "$R/f-$m" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f-$m.all 2>&1
  grep -E "^nist" $R/f-$m.all | sed -E 's/ in [0-9.]+ s//' | sort > $R/f-$m.txt
done
echo "== committed tier, base"; cat $R/t-base.txt
echo "== fetched, base"; cat $R/f-base.txt
for m in ${CMP:-A B F}; do
  echo "== committed tier, base vs $m"; diff $R/t-base.txt $R/t-$m.txt || true
  echo "== fetched, base vs $m"; diff $R/f-base.txt $R/f-$m.txt || true
done
if [ -n "${SURVEY:-}" ]; then
  echo "== fetched: faces with a seam edge (surface alone at 30 mm, 40 CPU s each)"
  for f in fixtures/fetched/nist/*.stp; do
    ( ulimit -t 40; rec env RUMI_FACE_LOG=1 SCRATCH_SURF_STEP=$PWD/$f,30 cargo test --release -q -p rumi-mesh-surf --test scratch_step_surf -- --nocapture 2>&1 ) | grep -E "^SEAMKIND .* seam-edge" | sed "s|^|$(basename $f): |" | sort -u
  done
fi
rc_exit
