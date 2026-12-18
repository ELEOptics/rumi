#!/bin/bash
# SCRATCH (#3343 direction (a), never for review): the carved 2-2 boundary flip (r3343-carved.patch) against #3371's
# head (ee1f7e94), release: the committed tier at its baseline's sizes and the fetched parts at 0.05 x diagonal and
# 120 CPU s, without and with the patch. The identity check: every model whose line differs must have a carved flip
# recorded (RUMI_CARVED_DIR, the process's arguments name the model). Then stc_08's graded test at the patched head.
set -u
python3 tools/corpus/fetch.py > /dev/null || { echo "fetch failed"; exit 1; }
R=$(mktemp -d)
cp fixtures/step/nist/inhouse.baseline.json $R/baseline.json
build() {
  git checkout -- crates
  for p in "$@"; do git apply "scratch/$p" || { echo "$p failed"; exit 1; }; done
  cargo build --release -p rumi-mesh-score 2>&1 | tail -1
}
build
cp target/release/rumi-mesh-score $R/base
build r3343-carved.patch
cp target/release/rumi-mesh-score $R/proto
for v in base proto; do
  mkdir -p $R/carved-$v
  RUMI_CARVED_DIR=$R/carved-$v $R/$v score --runs "$R/t-$v" --baseline $R/baseline.json --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
  echo "tier $v exit $?"
  grep -E "^regressed|^nist" $R/t.all | sort > "$R/t-$v.raw"
  RUMI_CARVED_DIR=$R/carved-$v $R/$v score --runs "$R/f-$v" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
  grep -E "^nist" $R/f.all | sort > "$R/f-$v.raw"
done
strip() { sed -E 's/ in [0-9.]+ s//' "$1"; }
for k in t f; do
  echo "== $k: base"; cut -c1-260 $R/$k-base.raw
  echo "== $k: proto"; cut -c1-260 $R/$k-proto.raw
  echo "== $k: lines that differ, times aside"
  diff <(strip $R/$k-base.raw) <(strip $R/$k-proto.raw) || true
done
for v in base proto; do
  echo "== carved flips, $v"
  cat $R/carved-$v/*.txt 2>/dev/null | sed -E 's#[^ ]*/(nist_[^ ]*)#\1#g' | sort | uniq -c
done
echo "== stc_08 graded, patched"
RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-mesh-inhouse --test graded_stc08 -- --ignored --nocapture 2>&1 | grep -E "^solid |test result|panicked|recovers"
git checkout -- crates
exit 0
