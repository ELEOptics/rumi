echo "== git apply --numstat (added, deleted, file) =="
git apply --numstat "$FOLDER/frozen.patch" || exit 1
echo "== the crate's named test targets in the patched copy =="
out=$(cargo test --release -p rumi-mesh-tet --lib --test acceptance --test recovery --test refinement 2>&1) || { echo "$out" | tail -60; exit 1; }
echo "$out" | grep "^test result"
st=0
for i in "$@"; do
  out=$(FB_INPUT=$i cargo test --release -p rumi-mesh-tet --test fb_probe -- --nocapture --exact frozen 2>&1) || st=1
  echo "$out" | grep -E " / frozen:|panicked|^error" || echo "$out" | tail -30
done
exit $st
