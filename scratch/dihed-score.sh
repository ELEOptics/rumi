#!/bin/sh
# SCRATCH (#3318): each listed part meshed once (release), judged with main's per-face side test (old) and the tet's
# one orientation (new) on the same mesh. Arg: "listed" (ftc_09's sizes, the committed tier, triplet-2816, the
# tubes, ftc_11 at 1.93 mm; 600 CPU s each) or "fetched" (the 33 fetched parts at the tier size; 120 CPU s each).
set -u
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
B=$PWD/target/release/rumi-mesh-score
R=$(mktemp -d)
N=fixtures/step/nist
one() { # one <label> <cpu s> <args...>
  label=$1; cpu=$2; shift 2
  t=$(mktemp)
  out=$( (ulimit -t "$cpu"; /usr/bin/time -p -o "$t" "$B" one "$@" alone) 2>&1)
  c=$(awk '/^(user|sys)/ { s += $2 } END { printf "%.1f CPU s", s }' "$t")
  # The last entry: `one` prints a provisional over-budget entry first.
  o=$(printf '%s\n' "$out" | grep -o '"outcome":"[^"]*"' | tail -1)
  q=$(printf '%s\n' "$out" | grep -o '"min_dihedral_rad":[^,]*' | head -1)
  d=$(printf '%s\n' "$out" | grep '^DIHEDFIX' | head -1)
  echo "$label | ${o:-no outcome} | $c | $q | ${d:-no DIHEDFIX: never judged}"
}
case "${1:-listed}" in
listed)
  for s in 3.79 3.54 3.53568 3.04 3.0 2.5 1.90 1.76784; do echo "one 'ftc_09 at $s mm' 600 step-at $N/nist_ftc_09_asme1_rd.stp $s"; done > $R/jobs
  for f in $N/*.stp; do echo "one 'tier $(basename $f .stp) at 0.05 of the diagonal' 600 step $f 0.05"; done >> $R/jobs
  echo "one 'triplet-2816 at 5 mm' 600 step-at fixtures/repro/triplet-2816.stp 5" >> $R/jobs
  echo "one 'triplet-2816 at 1 mm' 600 step-at fixtures/repro/triplet-2816.stp 1" >> $R/jobs
  echo "one 'tube 2 mm' 600 tube 2 0.05" >> $R/jobs
  echo "one 'tube 5 mm' 600 tube 5 0.05" >> $R/jobs
  echo "one 'ftc_11 at 1.93 mm' 600 step-at $N/nist_ftc_11_asme1_rb.stp 1.93" >> $R/jobs
  ;;
fetched)
  python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
  for f in fixtures/fetched/nist/*.stp; do echo "one '$(basename $f .stp)' 120 step $f 0.05"; done > $R/jobs
  ;;
esac
wc -l < $R/jobs
k=0
while read -r line; do
  k=$((k + 1))
  ( eval "$line" > $R/out.$k ) &
  [ $((k % 4)) -ne 0 ] || wait
done < $R/jobs
wait
cat $R/out.* | sort
echo "== judged differently:"; grep -E "DIHEDFIX old [0-9.]+ deg [a-z-]+ \| new [0-9.]+ deg" $R/out.* | awk '{ for (i = 1; i <= NF; i++) { if ($i == "old") o = $(i + 3); if ($i == "new") n = $(i + 3) } if (o != n) print }' | sort || true
exit 0
