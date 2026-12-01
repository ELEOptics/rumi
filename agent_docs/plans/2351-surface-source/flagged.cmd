# Plan #2351 item #2445 (spike): the exception rule's flagged feature edges on the surfaces alone (no refinement), convex and
# concave, with the cosine of the inward angle and the two triangles' shapes. flagged.deps = trace.deps.
#   run.sh <BASE> flagged [barrel]
echo "== git apply --numstat (added, deleted, file) =="
git apply --numstat "$FOLDER/trace.patch" || exit 1
FB_INPUT=${1:-barrel} cargo test --release -p rumi-mesh-tet --test ss_probe -- --nocapture --exact flagged 2>&1 | grep -v "^warning\|^ *Compiling\|^ *Finished\|^ *Running\|^$"
exit "${PIPESTATUS[0]}"
