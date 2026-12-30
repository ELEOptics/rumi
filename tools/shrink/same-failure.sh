#!/bin/sh
# Shrinkray's interestingness test for a STEP repro (row AZ, E4-12): exits 0 only when the in-house mesher still fails
# on the file "$1" with the same error: the outcome kind SHRINK_KIND (`refused:mesh-tet`, as `rumi-mesh-score`
# writes it) and a detail that, digits removed, contains SHRINK_DETAIL. Any other outcome (a pass, another kind, a
# crash, the budget) is not interesting, so the reducer cannot drift to another bug.
#
# Environment (tools/shrink/shrink.sh sets it): RUMI_MESH_SCORE, the absolute path of the rumi-mesh-score binary;
# SHRINK_SIZE_MM, the mesh size; SHRINK_KIND; SHRINK_DETAIL; SHRINK_CPU_S, the CPU budget of one try.
set -u
file="$1"
out=$(sh -c 'ulimit -t "$0" && exec "$@"' "$SHRINK_CPU_S" "$RUMI_MESH_SCORE" one step-at "$file" "$SHRINK_SIZE_MM" alone 2>/dev/null) || exit 1
printf '%s\n' "$out" | python3 -I -c '
import json, re, sys
want_kind, want_detail = sys.argv[1], re.sub(r"[0-9]", "", sys.argv[2])
line = [l for l in sys.stdin.read().splitlines() if l.startswith("{")][-1:]
if not line:
    sys.exit(1)
e = json.loads(line[0])
sys.exit(0 if e["outcome"] == want_kind and want_detail in re.sub(r"[0-9]", "", e["detail"]) else 1)
' "$SHRINK_KIND" "$SHRINK_DETAIL"
