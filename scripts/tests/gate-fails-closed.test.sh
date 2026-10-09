#!/usr/bin/env sh
# oracle: spec #333 (the failure it reproduced): a text tool that breaks (exit 2) must fail the gate, not pass it. check-immutable.sh exits non-zero and prints the stub awk's error on an edited assertion; lint-predicates.sh exits non-zero on a clean tree when grep exits 2.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/stub-awk" "$tmp/stub-grep"
printf '#!/usr/bin/env sh\necho "stub awk: broken" >&2\nexit 2\n' > "$tmp/stub-awk/awk"
printf '#!/usr/bin/env sh\necho "stub grep: broken" >&2\nexit 2\n' > "$tmp/stub-grep/grep"
printf '#!/usr/bin/env sh\necho "no pull requests found" >&2\nexit 1\n' > "$tmp/stub-awk/gh"
chmod +x "$tmp/stub-awk/awk" "$tmp/stub-grep/grep" "$tmp/stub-awk/gh"
fail=0

# check-immutable.sh: a scratch repo with an edited assertion
git init -q --bare "$tmp/origin.git"
git clone -q "$tmp/origin.git" "$tmp/w" 2>/dev/null
(
  cd "$tmp/w"
  git config user.email t@t
  git config user.name t
  git checkout -q -b main
  mkdir -p scripts crates/a/tests
  cp "$here/check-immutable.sh" scripts/
  printf 'fn t() {\n    assert_eq!(x, 1.0);\n}\n' > crates/a/tests/t.rs
  git add -A && git commit -qm base && git push -q origin main 2>/dev/null
  git fetch -q origin
  git checkout -q -b work
  sed -i.bak 's/1.0/2.0/' crates/a/tests/t.rs && rm crates/a/tests/t.rs.bak
)
if out=$(cd "$tmp/w" && PATH="$tmp/stub-awk:$PATH" sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ $got = 1 ] && printf '%s\n' "$out" | grep -q 'stub awk: broken'; then
  echo "ok   check-immutable.sh fails closed on a broken awk"
else
  echo "FAIL check-immutable.sh with a broken awk: exit $got (want 1, stub's error printed); $out"; fail=1
fi

# lint-predicates.sh: a clean tree
mkdir -p "$tmp/clean/crates/a/src"
printf 'pub fn f() -> u32 {\n    1\n}\n' > "$tmp/clean/crates/a/src/lib.rs"
printf '[package]\nname = "a"\n' > "$tmp/clean/crates/a/Cargo.toml"
if out=$(PATH="$tmp/stub-grep:$PATH" sh "$here/lint-predicates.sh" "$tmp/clean" 2>&1); then got=0; else got=1; fi
if [ $got = 1 ]; then
  echo "ok   lint-predicates.sh fails closed on a broken grep"
else
  echo "FAIL lint-predicates.sh with a broken grep: exit $got (want non-zero); $out"; fail=1
fi

# lint-predicates.sh: a clean tree, the wrapped-call awk pass exits 2 (#328)
if out=$(PATH="$tmp/stub-awk:$PATH" sh "$here/lint-predicates.sh" "$tmp/clean" 2>&1); then got=0; else got=1; fi
if [ $got = 1 ] && printf '%s\n' "$out" | grep -q 'stub awk: broken'; then
  echo "ok   lint-predicates.sh fails closed on a broken awk"
else
  echo "FAIL lint-predicates.sh with a broken awk: exit $got (want 1, stub's error printed); $out"; fail=1
fi
exit $fail
