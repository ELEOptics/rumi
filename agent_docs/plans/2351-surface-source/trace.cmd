# Plan #2351 item #2445 (spike): trace barrel's refused tets, its under-15-degree tet and its input-derived exception.
#   run.sh <BASE> trace [barrel]      (BASE d162759 reproduces #2362's run; the input defaults to barrel)
# trace.deps = #2319's frozen.patch, then trace.patch (adds `fn trace` to ss_probe.rs). Reads Gmsh's barrel surface from
# $T/rumi-fb-gmsh/barrel.msh (made by plan #2319's `run.sh gmsh`). Prints the reading on stdout; one process, about 4 minutes
# (the frozen driver runs on rumi's surface and on Gmsh's). `TRACE_ONLY=exception run.sh <BASE> trace barrel` prints only the
# input-derived exception sections.
echo "== git apply --numstat (added, deleted, file) =="
git apply --numstat "$FOLDER/trace.patch" || exit 1
FB_INPUT=${1:-barrel} cargo test --release -p rumi-mesh-tet --test ss_probe -- --nocapture --exact trace 2>&1 | grep -v "^warning\|^ *Compiling\|^ *Finished\|^ *Running\|^$" 
exit "${PIPESTATUS[0]}"
