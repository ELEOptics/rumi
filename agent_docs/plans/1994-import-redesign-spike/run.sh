#!/usr/bin/env bash
# Plan #1994 harness: run one probe of the import-redesign spike on a pinned export of the repo.
#   run.sh <name> [args...]
# Exports BASE with `git archive` into $TMPDIR (so `pub(crate)` items are reachable and HEAD can move), copies this
# folder's *.rs into the scratch crates/rumi-step/src/, applies the patches <name>.deps lists (one file name per line,
# in order; no .deps file means <name>.patch if it exists), then runs <name>.cmd with `bash` in the scratch root.
# <name>.cmd sees: CALLER_PWD (where run.sh was called from), SCRATCH (the export), CORPUS (absolute fetched NIST tier), FOLDER (this folder), REPO, and "$@".
# Built-in: `baseline` = the unpatched scoreboard, the printing test `committed_tier_scores` only.
# Nothing is written to the repo: scratch and the Cargo target live under $TMPDIR.
set -euo pipefail

# Pinned base: main at e1450ff ("Roadmap: pin AD to Isaacs-MacBook-Pro"). The reader paths differ from row AA's final
# scoreboard head (9098f88) only inside two topology.rs tests and one tolerance constant, so that scoreboard stands.
BASE=e1450ff74d62f5ff2eb54475d8269af4d320e6ee

FOLDER=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(git -C "$FOLDER" rev-parse --show-toplevel)
name=${1:?usage: run.sh <name> [args...]}
shift
T=${TMPDIR:-/tmp}
T=${T%/}
SCRATCH=$T/rumi-ad-scratch
export CARGO_TARGET_DIR=$T/rumi-ad-target
CORPUS=${RUMI_CORPUS:-$REPO/fixtures/fetched/nist}
case $CORPUS in /*) ;; *) CORPUS=$PWD/$CORPUS ;; esac
export RUMI_CORPUS=$CORPUS
export PATH="$REPO/tools/oracle-gmsh/.venv/bin:$PATH"

# Export BASE into a fresh dir, then sync by checksum into the stable scratch so unchanged files keep their mtimes
# (the Cargo cache survives) and a patch from an earlier run never lingers.
fresh=$(mktemp -d "$T/rumi-ad-export.XXXXXX")
trap 'rm -rf "$fresh"' EXIT
git -C "$REPO" archive "$BASE" | tar -x -C "$fresh"
mkdir -p "$SCRATCH"
rsync -rlc --delete "$fresh"/ "$SCRATCH"/

for f in "$FOLDER"/*.rs; do
  [ -e "$f" ] && cp "$f" "$SCRATCH/crates/rumi-step/src/"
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
  cmd='cargo test --release -p rumi-step --test corpus committed_tier_scores -- --nocapture --exact'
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
echo "corpus:  $CORPUS ($(ls "$CORPUS"/*.stp 2>/dev/null | wc -l | tr -d ' ') .stp)"
echo "command: run.sh $name $* -> $cmd"
echo
CALLER_PWD=$PWD
cd "$SCRATCH"
export CALLER_PWD SCRATCH CORPUS FOLDER REPO
set +e
bash -c "$cmd" bash "$@"
status=$?
echo
echo "exit: $status"
exit $status
