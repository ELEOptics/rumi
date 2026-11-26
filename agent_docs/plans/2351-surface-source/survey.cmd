# Plan #2351 item #2445 (spike): the sized surfaces alone (rumi's and Gmsh's): per face, short edges, brep:9's node levels.
#   run.sh <BASE> survey [barrel]       survey.deps = trace.deps (frozen.patch, trace.patch)
echo "== git apply --numstat (added, deleted, file) =="
git apply --numstat "$FOLDER/trace.patch" || exit 1
FB_INPUT=${1:-barrel} cargo test --release -p rumi-mesh-tet --test ss_probe -- --nocapture --exact survey 2>&1 | grep -v "^warning\|^ *Compiling\|^ *Finished\|^ *Running\|^$"
exit "${PIPESTATUS[0]}"
