st=0
for i in "$@"; do
  out=$(FB_INPUT=$i cargo test --release -p rumi-mesh-tet --test fb_probe -- --nocapture --exact split 2>&1) || st=1
  echo "$out" | grep -E " / split:|panicked|^error" || echo "$out" | tail -30
done
exit $st
