#!/usr/bin/env bash
# Plan #2351 harness (copied from plan #2319's, which stays as it is): run one scratch probe on an export of BASE.
#   run.sh <BASE> <name> [args...]     BASE: any commit-ish of the repo (the sha is printed in the record)
# Exports BASE with `git archive` into $TMPDIR (so `pub(crate)` items are reachable and HEAD can move), copies this
# folder's *.rs into the scratch crates/rumi-mesh-tet/tests/, applies the patches <name>.deps lists (one file name per
# line, in order; no .deps file means <name>.patch if it exists), then runs <name>.cmd with `bash` in the scratch root.
# <name>.cmd sees: CALLER_PWD (where run.sh was called from), SCRATCH (the export), FOLDER (this folder), REPO, and "$@".
# Nothing is written to the repo: scratch and the Cargo target live under $TMPDIR.
set -euo pipefail

FOLDER=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(git -C "$FOLDER" rev-parse --show-toplevel)
BASE=$(git -C "$REPO" rev-parse --verify "${1:?usage: run.sh <BASE> <name> [args...]}^{commit}")
name=${2:?usage: run.sh <BASE> <name> [args...]}
shift 2
T=${TMPDIR:-/tmp}
T=${T%/}
SCRATCH=$T/rumi-sz-scratch
export CARGO_TARGET_DIR=$T/rumi-sz-target
export PATH="$REPO/tools/oracle-gmsh/.venv/bin:$PATH"

# Export BASE into a fresh dir, then sync by checksum into the stable scratch so unchanged files keep their mtimes
# (the Cargo cache survives) and a patch from an earlier run never lingers.
fresh=$(mktemp -d "$T/rumi-sz-export.XXXXXX")
trap 'rm -rf "$fresh"' EXIT
git -C "$REPO" archive "$BASE" | tar -x -C "$fresh"
mkdir -p "$SCRATCH"
rsync -rlc --delete "$fresh"/ "$SCRATCH"/

for f in "$FOLDER"/*.rs; do
  [ -e "$f" ] && cp "$f" "$SCRATCH/crates/rumi-mesh-tet/tests/"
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
if [ -f "$cmd_file" ]; then
  cmd=$(cat "$cmd_file")
else
  echo "run.sh: no $name.cmd in $FOLDER" >&2
  exit 2
fi

echo "date:    $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "machine: $(uname -n)"
echo "BASE:    $BASE"
echo "Gmsh:    $gmsh_version"
echo "command: run.sh $BASE $name $* -> $(printf '%s' "$cmd" | tr '\n' ' ' | tr -s ' ' | cut -c1-200)"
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
