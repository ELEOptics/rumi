# Plan #2351 item #2445 (spike): the two small cylinders (rumi brep:9, brep:7; Gmsh's) unrolled, to $T/rumi-fb-out/unroll-*.txt.
#   run.sh <BASE> unroll [barrel]       unroll.deps = trace.deps
echo "== git apply --numstat (added, deleted, file) =="
git apply --numstat "$FOLDER/trace.patch" || exit 1
FB_INPUT=${1:-barrel} cargo test --release -p rumi-mesh-tet --test ss_probe -- --nocapture --exact unroll 2>&1 | grep -v "^warning\|^ *Compiling\|^ *Finished\|^ *Running\|^$"
exit "${PIPESTATUS[0]}"
