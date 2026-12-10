#!/bin/sh
# Shrinks a STEP file on which the in-house mesher fails to a smaller one failing the same way (row AZ, E4-12), with
# shrinkray (MIT) run through uvx at the pinned version below: nothing is installed system-wide.
#
#   tools/shrink/shrink.sh <source.step> <size_mm> <kind> <detail words> <out.stp>
#
# <kind> and <detail words> are as `rumi-mesh-score one step-at <source> <size_mm> alone` prints them (digits in the
# detail are ignored). Builds rumi-mesh-score (release), copies the source to <out.stp>, and reduces it in place.
# The user chose shrinkray on 2026-12-09 ("shrinkray (Recommended)", to the director, on PR #3115).
set -eu
SHRINKRAY="shrinkray==26.9.13.0"
# Its dependencies as of its release day: tree-sitter-language-pack 2.x (2026-12) dropped an API this shrinkray calls.
RESOLVED_BEFORE="2026-09-14T00:00:00Z"
[ $# -eq 5 ] || { echo "usage: $0 <source.step> <size_mm> <kind> <detail words> <out.stp>" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
(cd "$root" && cargo build -q --release -p rumi-mesh-score)
cp "$1" "$5"
RUMI_MESH_SCORE="$root/target/release/rumi-mesh-score" SHRINK_SIZE_MM="$2" SHRINK_KIND="$3" SHRINK_DETAIL="$4" \
SHRINK_CPU_S="${SHRINK_CPU_S:-120}" \
    sh "$here/same-failure.sh" "$5" || { echo "$1 does not fail with $3 / $4 at $2 mm" >&2; exit 1; }
export RUMI_MESH_SCORE="$root/target/release/rumi-mesh-score" SHRINK_SIZE_MM="$2" SHRINK_KIND="$3" SHRINK_DETAIL="$4"
export SHRINK_CPU_S="${SHRINK_CPU_S:-120}"
# --timeout 0: shrinkray's own wall timeout off (its adaptive one killed a 288 s try under load 90 and so refused
# the source); same-failure.sh's CPU budget bounds each try instead. Run from <out.stp>'s directory, where shrinkray
# leaves its .shrinkray/ work folder, not in the tree.
cd "$(dirname "$5")"
uvx --exclude-newer "$RESOLVED_BEFORE" --from "$SHRINKRAY" shrinkray --ui basic --input-type arg --timeout 0 \
    --parallelism "${SHRINK_JOBS:-2}" "$here/same-failure.sh" "$(basename "$5")"
