#!/usr/bin/env bash
# Plan #2063 harness: run one probe of the seam-free mesh spike on a pinned export of the repo.
#   run.sh <name> [args...]
# Exports BASE with `git archive` into $TMPDIR (so `pub(crate)` items are reachable and HEAD can move), copies this
# folder's *.rs into the scratch crates/rumi-mesh-surf/tests/, applies the patches <name>.deps lists (one file name per
# line, in order; no .deps file means <name>.patch if it exists), then runs <name>.cmd with `bash` in the scratch root.
# <name>.cmd sees: CALLER_PWD (where run.sh was called from), SCRATCH (the export), FOLDER (this folder), REPO, and "$@".
# Built-in: `baseline` = the unpatched counts, tables and the boss.step refusal (no patch, no .cmd file).
# Nothing is written to the repo: scratch and the Cargo target live under $TMPDIR.
set -euo pipefail

# Pinned base: main at fff63b8 ("Roadmap: AF row-pinned to Isaacs-MacBook-Pro"), the row's pin commit.
BASE=fff63b8e88391ece5ab4d94a610ed90cff8b6ff4

FOLDER=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(git -C "$FOLDER" rev-parse --show-toplevel)
name=${1:?usage: run.sh <name> [args...]}
shift
T=${TMPDIR:-/tmp}
T=${T%/}
SCRATCH=$T/rumi-af-scratch
export CARGO_TARGET_DIR=$T/rumi-af-target
export PATH="$REPO/tools/oracle-gmsh/.venv/bin:$PATH"

# Export BASE into a fresh dir, then sync by checksum into the stable scratch so unchanged files keep their mtimes
# (the Cargo cache survives) and a patch from an earlier run never lingers.
fresh=$(mktemp -d "$T/rumi-af-export.XXXXXX")
trap 'rm -rf "$fresh"' EXIT
git -C "$REPO" archive "$BASE" | tar -x -C "$fresh"
mkdir -p "$SCRATCH"
rsync -rlc --delete "$fresh"/ "$SCRATCH"/

for f in "$FOLDER"/*.rs; do
  [ -e "$f" ] && cp "$f" "$SCRATCH/crates/rumi-mesh-surf/tests/"
done

patches=()
if [ -f "$FOLDER/$name.deps" ]; then
  while IFS= read -r p; do [ -n "$p" ] && patches+=("$p"); done <"$FOLDER/$name.deps"
elif [ -f "$FOLDER/$name.patch" ]; then
  patches+=("$name.patch")
fi
for p in ${patches[@]+"${patches[@]}"}; do
  GIT_CEILING_DIRECTORIES="$T" git -C "$SCRATCH" apply "$FOLDER/$p"
done

gmsh_version=$("$REPO/tools/oracle-gmsh/.venv/bin/python" -c 'import gmsh; print(gmsh.__version__)' 2>/dev/null || echo unknown)
cmd_file=$FOLDER/$name.cmd
if [ "$name" = baseline ]; then
  cmd='
set -e
# The three tests that hold today'"'"'s counts: pass or fail, no table.
cargo test --release -p rumi-step --test fixtures --test coverage -- --exact \
  analytic_fixtures_match_the_oracle cooke_matches_the_oracle boss_matches_the_oracle >"$T/af-counts.log" 2>&1 \
  || { cat "$T/af-counts.log"; echo "baseline: a count test FAILED at BASE: stop"; exit 1; }
echo "3 count tests: ok"
echo
# The two tests that print a table (triplet'"'"'s residual rows; per-fixture mesh checks).
cargo test --release -p rumi-step --test fixtures -- --nocapture --exact mass_properties_match_the_oracle
cargo test --release -p rumi-mesh-surf --test fixtures -- --nocapture --exact every_fixture_meshes_watertight_within_chord
echo
# boss.step must refuse today; one that meshes means the plan'"'"'s Ground truth is wrong.
if out=$(cargo run --release -q -p rumi-mesh-surf --example mesh_fixture -- fixtures/step/boss.step "$T/af-boss.vtk" 2>&1); then
  echo "boss: MESHED at BASE (Ground truth is wrong): $out"; exit 1
fi
echo "$out" | sed -n "s/^Error: \"\\(.*\\)\"\$/boss: \\1/p"
'
elif [ -f "$cmd_file" ]; then
  cmd=$(cat "$cmd_file")
else
  echo "run.sh: no $name.cmd in $FOLDER" >&2
  exit 2
fi

echo "date:    $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "machine: $(uname -n)"
echo "BASE:    $BASE"
echo "Gmsh:    $gmsh_version"
echo "command: run.sh $name $* -> $(printf '%s' "$cmd" | tr '\n' ' ' | tr -s ' ' | cut -c1-200)"
echo
CALLER_PWD=$PWD
cd "$SCRATCH"
export CALLER_PWD SCRATCH FOLDER REPO T
set +e
bash -c "$cmd" bash "$@"
status=$?
echo
echo "exit: $status"
exit $status
