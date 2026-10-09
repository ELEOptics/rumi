#!/usr/bin/env sh
# oracle: spec ADR-0007 (all topological decisions call rumi-predicates; CI lints for raw comparisons) and CLAUDE.md, Exact predicates invariant: scripts/lint-predicates.sh <root> exits 1 with one `<file>:<line>: raw float sign test of an orientation quantity; call rumi_predicates (ADR-0007)` line per planted raw sign test, and exits 0 on clean code.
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

# second planted tree: nested call arguments, path-qualified constants, `robust.workspace`
mkdir -p "$tmp/bad2/crates/rumi-mesh/src"
cat > "$tmp/bad2/crates/rumi-mesh/src/lib.rs" <<'RS'
fn a() {
    if signed_volume(&mesh.tet(i)) < 0.0 {}
    if orient_det > f64::EPSILON {}
    if signed_volume(t) < -EPS {}
    if orient_det <= -tolerance::COINCIDENT {}
}
RS
cat > "$tmp/bad2/crates/rumi-mesh/Cargo.toml" <<'TOML'
[dependencies]
robust.workspace = true
TOML
out=$(sh "$here/lint-predicates.sh" "$tmp/bad2" 2>&1) && { echo "FAIL: nested tree exited 0"; exit 1; }
for loc in crates/rumi-mesh/src/lib.rs:2 crates/rumi-mesh/src/lib.rs:3 crates/rumi-mesh/src/lib.rs:4 crates/rumi-mesh/src/lib.rs:5 crates/rumi-mesh/Cargo.toml:2; do
  printf '%s\n' "$out" | grep -qF "$loc: $msg" || { echo "FAIL: no line '$loc: $msg'"; fail=1; }
done
n=$(printf '%s\n' "$out" | grep -cF "$msg" || true)
[ "$n" = 5 ] || { echo "FAIL: want 5 lines in nested tree, got $n"; fail=1; }

# wrapped call: rustfmt moved the comparison onto the closing `) <op> <num or CONST>` line
mkdir -p "$tmp/wrap/crates/rumi-mesh/src"
cat > "$tmp/wrap/crates/rumi-mesh/src/lib.rs" <<'RS'
fn a() {
    if orient_raw(
        &nodes[tet[0]],
        &nodes[tet[1]],
        &nodes[tet[2]],
        &nodes[tet[3]],
    ) < 0.0 {}
    if signed_volume(
        t,
    ) >= f64::EPSILON {}
    if other(
        x,
    ) < 0.0 {}
    if orient3d(
        a,
    ) != Orientation::Positive {}
}
RS
out=$(sh "$here/lint-predicates.sh" "$tmp/wrap" 2>&1) && { echo "FAIL: wrapped tree exited 0"; exit 1; }
for loc in crates/rumi-mesh/src/lib.rs:7 crates/rumi-mesh/src/lib.rs:10; do
  printf '%s\n' "$out" | grep -qF "$loc: $msg" || { echo "FAIL: no line '$loc: $msg'"; fail=1; }
done
n=$(printf '%s\n' "$out" | grep -cF "$msg" || true)
[ "$n" = 2 ] || { echo "FAIL: want 2 lines in wrapped tree, got $n"; fail=1; }

# wrapped call whose closing line is a method: `).signum() < 0.0`, `).is_sign_positive()`, `).abs() <`
mkdir -p "$tmp/wrapm/crates/rumi-mesh/src"
cat > "$tmp/wrapm/crates/rumi-mesh/src/lib.rs" <<'RS'
fn a() {
    if orient_raw(
        a,
        b,
    ).signum() < 0.0 {}
    if orient_raw(
        a,
    ).is_sign_positive() {}
    if orient_raw(
        a,
    ).is_sign_negative() {}
    if orient_raw(
        a,
    ).abs() < 1.0 {}
    if other(
        a,
    ).signum() < 0.0 {}
}
RS
out=$(sh "$here/lint-predicates.sh" "$tmp/wrapm" 2>&1) && { echo "FAIL: wrapped-method tree exited 0"; exit 1; }
n=$(printf '%s\n' "$out" | grep -cF "$msg" || true)
[ "$n" = 4 ] || { echo "FAIL: want 4 lines in wrapped-method tree, got $n"; fail=1; }
exit $fail
