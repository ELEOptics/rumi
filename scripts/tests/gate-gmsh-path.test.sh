#!/usr/bin/env sh
# oracle: spec agent_docs/roadmap.md row BB, exit criterion
# scripts/check.sh --full and --fast put tools/oracle-gmsh/.venv/bin first on PATH, so cargo test and a script test
# start the venv's python3 although another python3 is first on the caller's PATH. With no .venv, PATH is the caller's.
set -eu
here=$(cd "$(dirname "$0")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
fail=0

# A scratch repo with the gate scripts, one crate and a script test that records which python3 it starts.
git init -q "$tmp/w"
cd "$tmp/w"
git config user.email t@t
git config user.name t
mkdir -p scripts/tests crates/a/src
for f in check.sh docs-only.sh fast-plan.sh lint-predicates.sh check-immutable.sh test-scripts.sh workflow.env; do
  cp "$here/scripts/$f" scripts/
done
printf 'pub fn f() -> u32 {\n    1\n}\n' > crates/a/src/lib.rs
printf '[package]\nname = "a"\n' > crates/a/Cargo.toml
git add -A && git commit -qm base
git update-ref refs/remotes/origin/main HEAD
# Untracked and under scripts/: --fast tests the whole workspace and runs the script tests.
printf 'echo "script-test $(python3)" >> "%s/calls"\n' "$tmp" > scripts/tests/probe.test.sh

# stub <path> <body>
stub() {
  mkdir -p "$(dirname "$1")"
  printf '#!/usr/bin/env sh\n%s\n' "$2" > "$1"
  chmod +x "$1"
}
stub "$tmp/stub/python3" 'echo caller'
stub "$tmp/stub/cargo" "[ \"\$1\" != test ] || { echo \"cargo-test \$(python3)\"; echo \"PATH \$PATH\"; } >> \"$tmp/calls\""
stub "$tmp/stub/uvx" 'exit 0'
stub "$tmp/stub/gh" 'exit 1'
caller=$tmp/stub:$PATH

# run <flag>: check.sh under the caller's PATH, into a fresh log.
run() {
  : > "$tmp/calls"
  if out=$(PATH="$caller" sh scripts/check.sh "$1" 2>&1); then got=0; else got=1; fi
}
# expect <label> <line>...: check.sh passed and the log has each line, whole.
expect() {
  label=$1
  shift
  for line in "$@"; do
    if [ $got != 0 ] || ! grep -qxF -- "$line" "$tmp/calls"; then
      echo "FAIL $label: exit $got, no line '$line'; calls: $(tr '\n' ';' < "$tmp/calls"); $out"
      fail=1
      return 0
    fi
  done
  echo "ok   $label"
}

for flag in --full --fast; do
  run "$flag"
  expect "check.sh $flag with no .venv leaves PATH alone" "cargo-test caller" "script-test caller" "PATH $caller"
done

stub tools/oracle-gmsh/.venv/bin/python3 'echo venv'
for flag in --full --fast; do
  run "$flag"
  expect "check.sh $flag starts the venv's python3 in cargo test and a script test" "cargo-test venv" "script-test venv"
done
exit $fail
