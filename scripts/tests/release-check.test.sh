#!/usr/bin/env sh
# oracle: fixture CR #2263 (plan #1772, 7887f06: #2250's `debug_assert!` read a `#[cfg(debug_assertions)] let`; release-only
# error[E0425], fixed by #2265 in 0dac0b6). scripts/check.sh's full section must hold exactly one
# `cargo check --release --workspace --all-targets` line and its --fast block none; that line, run on a scratch
# package with the defect, must fail with E0425, and with the fix must pass.
# Skipped until check.sh has the line (#2271); the unskip item removes the guard.
set -u
here=$(cd "$(dirname "$0")/../.." && pwd)
check="$here/scripts/check.sh"
line='cargo check --release --workspace --all-targets'

if [ -z "${INCLUDE_IGNORED:-}" ]; then
  echo "skip: #2271: no release line in check.sh yet"; exit 77
fi

# The --fast block runs from its `--fast` test to the `fi` closing it (first line `^fi$`); the rest is the full section.
fast=$(sed -n '/^if \[ "\${1:-}" = --fast \]/,/^fi$/p' "$check")
[ -n "$fast" ] || { echo "FAIL cannot find the --fast block in check.sh"; exit 1; }
full=$(sed '/^if \[ "\${1:-}" = --fast \]/,/^fi$/d' "$check")
if printf '%s\n' "$fast" | grep -q -e '--release'; then
  echo "FAIL the --fast block has a --release"; exit 1
fi
n=$(printf '%s\n' "$full" | grep -c "^$line\$")
if [ "$n" != 1 ]; then
  echo "FAIL full section has $n lines '$line', want exactly 1"; exit 1
fi

mkdir -p "$here/target" || exit 2
pkg=$(mktemp -d "$here/target/release-check.XXXXXX") || { echo "FAIL cannot make scratch dir"; exit 2; }
trap 'rm -rf "$pkg"' EXIT
mkdir "$pkg/src"
# Empty [workspace]: cargo does not attach the scratch package to the rumi workspace; no dependencies (no network).
printf '[package]\nname = "scratch"\nversion = "0.0.0"\nedition = "2024"\n\n[workspace]\n' > "$pkg/Cargo.toml"
cp "$here/rust-toolchain.toml" "$pkg/" 2>/dev/null || true

# CR #2263's defect: a debug-only binding read by an assertion that release still type-checks.
cat > "$pkg/src/lib.rs" <<'RS'
pub fn f(v: &mut Vec<u32>) {
    #[cfg(debug_assertions)]
    let kept = v.len();
    v.push(1);
    debug_assert!(v.len() > kept);
}
RS
out=$(cd "$pkg" && eval "$line" 2>&1)
rc=$?
if [ $rc -eq 0 ]; then
  echo "FAIL release line passed the defect"; exit 1
fi
printf '%s\n' "$out" | grep -q 'E0425' || { echo "FAIL defect run lacks E0425:"; printf '%s\n' "$out"; exit 1; }

# #2265's fix: one cfg on the assertion.
cat > "$pkg/src/lib.rs" <<'RS'
pub fn f(v: &mut Vec<u32>) {
    #[cfg(debug_assertions)]
    let kept = v.len();
    v.push(1);
    #[cfg(debug_assertions)]
    debug_assert!(v.len() > kept);
}
RS
out=$(cd "$pkg" && eval "$line" 2>&1) || { echo "FAIL release line failed the fix:"; printf '%s\n' "$out"; exit 1; }
exit 0
