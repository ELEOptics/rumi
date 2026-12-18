#!/bin/bash
# SCRATCH (#3294, never for review): direction D (scratch/r3294-D.patch, applied first) on c8ac3ac9 (a face that has asked returns when its free chord-bad count stalls,
# MESH_FLOOR_PATIENCE passes). The workspace suite (debug, no fail-fast), the committed tier and the fetched corpus (release), and
# ftc_10 rb alone with a long budget. Every `cargo test` runs under `rec`; `rc_exit` ends with the tests' status.
RCF=$(mktemp)
rec() { "$@"; r=$?; [ $r -eq 0 ] || echo "$r" >> "$RCF"; return $r; }
rc_exit() { if [ -s "$RCF" ]; then echo "a cargo test command failed (exit codes: $(tr '\n' ' ' < "$RCF"))"; exit 1; fi; exit 0; }
set -u
git apply scratch/r3294-D.patch || { echo "the patch does not apply"; exit 1; }
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
python3 tools/corpus/fetch.py > /dev/null || echo "fetch failed"
L=$(mktemp)
rec cargo test --workspace --no-fail-fast > $L 2>&1
grep -E '^test result:' $L | awk '{p+=$4; f+=$6; i+=$8} END {print "binaries " NR ", passed " p ", failed " f ", ignored " i}'
echo "== failed tests"; grep -E '^test .* FAILED$' $L || true
sed -n '/^failures:$/,/^test result/p' $L | grep -vE "^nist_" | head -120
echo "== suite tier lines"; grep -E "^nist_" $L | cut -c1-200
R=$(mktemp -d)
cargo build -q --release -p rumi-mesh-score 2>/dev/null; cp target/release/rumi-mesh-score $R/s
$R/s score --runs "$R/t" --baseline fixtures/step/nist/inhouse.baseline.json --jobs 4 fixtures/step/nist/*.stp > $R/t.all 2>&1
echo "== t (exit $?)"; grep -E "^regressed|^nist" $R/t.all | sort | cut -c1-260
$R/s score --runs "$R/f" --per-diagonal 0.05 --cpu-s 120 --jobs 4 fixtures/fetched/nist/*.stp > $R/f.all 2>&1
echo "== f"; grep -E "^nist" $R/f.all | sort | cut -c1-260
echo "== ftc_10 rb alone, 1200 CPU s"
(ulimit -t 1200; /usr/bin/time -p $R/s one step fixtures/step/nist/nist_ftc_10_asme1_rb.stp 0.05 alone 2>&1 | grep -E 'outcome|^user' | cut -c1-300)
rc_exit
