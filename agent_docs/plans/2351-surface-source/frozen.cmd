# Plan #2351 items #2362 and #2458 (O3): the spike's frozen driver on rumi's sized surfaces; go is O3's bars (ss_probe.rs).
#   run.sh <BASE> frozen [hex barrel lens1 cooke1 ...]
# frozen.deps names plan #2319's frozen.patch (refine_frozen, improve_frozen, NODES, PATCH_AREAS). ss_probe.rs is #2319's
# fb_probe.rs with rumi_mesh_surf::mesh (sized) as the surface source and Gmsh's solid counts hard-coded. One process per
# input (FB_INPUT). Each prints `<input> / surface:` (the surface table's rumi row) and `<input> / frozen:` (the record, with
# `meets go` or what it fails); also written to $T/rumi-fb-out/<input>-{surface,frozen}.txt. Unlike #2319's frozen.cmd, no
# pre-run of the crate's test targets (the `--test refinement` counts move on this base). Needs no `run.sh gmsh`.
echo "== git apply --numstat (added, deleted, file) =="
git apply --numstat "$FOLDER/../2319-frozen-boundary-spike/frozen.patch" || exit 1
st=0
for i in "$@"; do
  out=$(FB_INPUT=$i cargo test --release -p rumi-mesh-tet --test ss_probe -- --nocapture --exact frozen 2>&1) || st=1
  echo "$out" | grep -E " / surface:| / frozen:|panicked|^error" || echo "$out" | tail -30
done
exit $st
