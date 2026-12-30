#!/usr/bin/env sh
# oracle: user the widened fast gate the user approved on 2026-12-09 (through the director): for a change, scripts/fast-plan.sh
# picks the steps the two misses of the full gate needed: a crate's reverse dependents are tested (a change in a
# crate another one depends on), a crate whose source names a fixtures folder is tested when that folder changes
# (7a70120: a new fixtures/step file broke rumi-mesh-surf's sweep of the folder), the touched crates' docs are
# built with warnings denied (5e2a3d1: a public doc linking a private item), and a root manifest, toolchain or
# gate script tests the whole workspace. The scratch workspace: crate b depends on a, c depends on neither and its
# test names fixtures/step.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

mkdir -p "$tmp/w/scripts" "$tmp/w/crates/a/src" "$tmp/w/crates/b/src" "$tmp/w/crates/c/src" "$tmp/w/crates/c/tests" \
  "$tmp/w/fixtures/step" "$tmp/w/fixtures/other"
cp "$here/fast-plan.sh" "$tmp/w/scripts/"
cd "$tmp/w"
printf '[workspace]\nresolver = "2"\nmembers = ["crates/a", "crates/b", "crates/c"]\n' > Cargo.toml
for c in a c; do
  printf '[package]\nname = "%s"\nversion = "0.0.0"\nedition = "2021"\n' "$c" > "crates/$c/Cargo.toml"
done
printf '[package]\nname = "b"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\na = { path = "../a" }\n' \
  > crates/b/Cargo.toml
for c in a b c; do printf '' > "crates/$c/src/lib.rs"; done
printf 'const DIR: &str = "../../fixtures/step";\n' > crates/c/tests/sweep.rs

# expect <label> <want plan> <changed file>...: the plan fast-plan.sh prints for those changed files.
expect() {
  label=$1 want=$2
  shift 2
  got=$(printf '%s\n' "$@" | sh scripts/fast-plan.sh 2>&1 | tr '\n' ';') || got="exit $?: $got"
  if [ "$got" = "$want" ]; then
    echo "ok   $label"
  else
    echo "FAIL $label: got '$got', want '$want'"; fail=1
  fi
}

expect "a crate's reverse dependents are tested; its docs are built" \
  "test a b;doc a;" crates/a/src/lib.rs
expect "a change to a crate's tests or Markdown alone tests that crate, not its dependents" \
  "test a;doc a;" crates/a/tests/t.rs crates/a/README.md
expect "a crate's source with its tests still tests its dependents" \
  "test a b;doc a;" crates/a/tests/t.rs crates/a/src/lib.rs
expect "one crate's tests and another's source: both, and the second's dependents" \
  "test a c;doc a c;" crates/a/tests/t.rs crates/c/src/lib.rs
expect "a crate nothing depends on is tested alone" \
  "test c;doc c;" crates/c/src/lib.rs
expect "a fixtures folder tests the crates that name it, and builds no docs" \
  "test c;" fixtures/step/new.step
expect "a fixtures folder no crate names tests nothing" \
  "" fixtures/other/x.json
expect "a crate and a fixtures folder together" \
  "test a b c;doc a;" crates/a/src/lib.rs fixtures/step/new.step
expect "Cargo.lock tests the whole workspace" \
  "workspace;" Cargo.lock crates/a/src/lib.rs
expect "the root Cargo.toml tests the whole workspace" \
  "workspace;" Cargo.toml
expect "the toolchain tests the whole workspace" \
  "workspace;" rust-toolchain.toml
expect ".cargo/config.toml tests the whole workspace" \
  "workspace;" .cargo/config.toml
expect "a gate script tests the whole workspace and the script tests" \
  "workspace;scripts;" scripts/check.sh
expect "a doc outside the crates tests nothing" \
  "" agent_docs/roadmap.md
exit $fail
