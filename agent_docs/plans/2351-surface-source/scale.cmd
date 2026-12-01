# Part (b): the default path (no sizing) with step 4's scaling only. Two reads:
#   1. the whole-crate test run in the patched copy (debug, as `cargo test -p rumi-mesh-surf -p rumi-mesh-tet`);
#      each failing assertion is listed with its text, so the moved value (crate, old, new) can be read off.
#      About an hour in debug on the first run, almost all of it `fixtures.rs` and `recovery.rs`.
#   2. `scale_probe`: the values the refinement tests assert or tabulate, scaled and unscaled (SZ_UNSCALED), in
#      release, past the first failed assertion that stops a test.
# `scale probe` runs read 2 alone (about two minutes).
if [ "${1:-}" != probe ]; then
  cargo test -p rumi-mesh-surf -p rumi-mesh-tet --no-fail-fast 2>&1 | tee "$T/rumi-sz-scale.log" \
    | grep -E "^test result|^     Running|FAILED|failed|panicked|left:|right:|^error"
  echo "full log: $T/rumi-sz-scale.log"
fi
for u in "" 1; do
  if [ -n "$u" ]; then export SZ_UNSCALED=1; else unset SZ_UNSCALED; fi
  cargo test --release -p rumi-mesh-tet --test scale_probe -- --nocapture --exact moved_values 2>&1 \
    | grep -E "^(scaled|unscaled) |panicked|^error"
done
