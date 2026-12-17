#!/bin/bash
# SCRATCH (corner-fan CR, never for review): base (RUMI_NO_CORNER_FAN) against the prototype, one binary built at
# bcab99b4 + cusp-cornern-split.patch, release, local, one model at a time: the committed tier at its baseline's sizes
# and the fetched corpus at 0.05 x diagonal and 120 CPU s, with each sub-floor corner's nodes within 0.01 mm; then
# ctc_04 ap203 alone with the flattest tets and the four corners' worst dihedrals (cusp-worst.patch's binary).
set -u
S=/private/tmp/claude-501/s/137361942163/scratchpad
R=$S/cusp-runs; mkdir -p $R
cp fixtures/step/nist/inhouse.baseline.json $R/baseline.json
for v in base proto; do
  if [ $v = base ]; then export RUMI_NO_CORNER_FAN=1; else unset RUMI_NO_CORNER_FAN; fi
  mkdir -p $R/cn-$v
  RUMI_CORNERN_DIR=$R/cn-$v $S/score-cusp score --runs "$R/t-$v" --baseline $R/baseline.json --jobs 1 fixtures/step/nist/*.stp > $R/t-$v.all 2>&1
  grep -E "^regressed|^nist" $R/t-$v.all | sort > "$R/t-$v.raw"
  RUMI_CORNERN_DIR=$R/cn-$v $S/score-cusp score --runs "$R/f-$v" --per-diagonal 0.05 --cpu-s 120 --jobs 1 fixtures/fetched/nist/*.stp > $R/f-$v.all 2>&1
  grep -E "^nist" $R/f-$v.all | sort > "$R/f-$v.raw"
  RUMI_WORST=1 RUMI_CORNER_PTS="60,225,-40;-60,225,-40;130,225,-40;-130,225,-40" $S/score-cusp-worst one step fixtures/fetched/nist/nist_ctc_04_asme1_ap203.stp 0.05 alone > $R/w-$v.out 2> $R/w-$v.err
done
unset RUMI_NO_CORNER_FAN
echo done > $R/DONE
