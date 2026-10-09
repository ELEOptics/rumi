#!/usr/bin/env sh
# oracle: spec ADR-0007 (all topological decisions call rumi-predicates; CI lints for raw comparisons) and CLAUDE.md, Exact predicates invariant: scripts/lint-predicates.sh <root> exits 1 with one `<file>:<line>: raw float sign test of an orientation quantity; call rumi_predicates (ADR-0007)` line per planted raw sign test, and exits 0 on clean code.
[ -n "${INCLUDE_IGNORED:-}" ] || { echo "skip: #265: M3 acceptance"; exit 77; }
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
msg='raw float sign test of an orientation quantity; call rumi_predicates (ADR-0007)'

# clean tree: exact-predicate comparisons and a doc comment saying "robust"
mkdir -p "$tmp/clean/crates/rumi-mesh/src"
cat > "$tmp/clean/crates/rumi-mesh/src/lib.rs" <<'RS'
//! Uses robust predicates through rumi_predicates.
pub fn f() {
    if orient3d(a, b, c, d) != Orientation::Positive {}
}
RS
sh "$here/lint-predicates.sh" "$tmp/clean" || { echo "FAIL: clean tree did not exit 0"; exit 1; }

# planted tree: one violation per line
mkdir -p "$tmp/bad/crates/rumi-mesh/src"
cat > "$tmp/bad/crates/rumi-mesh/src/lib.rs" <<'RS'
fn a() {
    if signed_volume(t) < 0.0 {}
    if 0.0 > orient_raw(a, b, c, d) {}
    if insphere_det.abs() < EPS {}
    let s = orient_raw(a, b, c, d).signum();
    let r = robust::orient3d(a, b, c);
}
use robust::orient3d;
RS
cat > "$tmp/bad/crates/rumi-mesh/Cargo.toml" <<'TOML'
[dependencies]
robust = "1"
TOML
out=$(sh "$here/lint-predicates.sh" "$tmp/bad" 2>&1) && { echo "FAIL: planted tree exited 0"; exit 1; }
fail=0
for loc in crates/rumi-mesh/src/lib.rs:2 crates/rumi-mesh/src/lib.rs:3 crates/rumi-mesh/src/lib.rs:4 \
  crates/rumi-mesh/src/lib.rs:5 crates/rumi-mesh/src/lib.rs:6 crates/rumi-mesh/src/lib.rs:8 \
  crates/rumi-mesh/Cargo.toml:2; do
  printf '%s\n' "$out" | grep -qF "$loc: $msg" || { echo "FAIL: no line '$loc: $msg'"; fail=1; }
done
n=$(printf '%s\n' "$out" | grep -cF "$msg" || true)
[ "$n" = 7 ] || { echo "FAIL: want 7 lines, got $n"; fail=1; }
exit $fail
