#!/bin/bash
# SCRATCH (#3343, never for review): at engines/carved-flip's head 62dc8bda, release: the committed tier at its
# baseline's sizes, the fetched parts at 0.05 x diagonal and 120 CPU s, and stc_08's graded test, a one-off run of the
# ignored fetched-tier test (the evidence #3371 points to). Prints every line.
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
R=$(mktemp -d)
cargo build --release -p rumi-mesh-score 2>&1 | tail -1
cp target/release/rumi-mesh-score $R/s
$R/s score --runs "$R/t" --baseline fixtures/step/nist/inhouse.baseline.json --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
echo "tier exit $?"
echo "== t"; grep -E "^regressed|^nist" $R/t.all | sort | cut -c1-260
$R/s score --runs "$R/f" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
echo "== f"; grep -E "^nist" $R/f.all | sort | cut -c1-260
echo "== stc_08 graded"
RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-mesh-inhouse --test graded_stc08 -- --ignored --nocapture 2>&1 | grep -E "^solid |test result|panicked|recovers"
exit 0
