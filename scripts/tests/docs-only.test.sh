#!/usr/bin/env sh
# oracle: user the docs-only rule the user asked for on 2026-11-13 (a roadmap-only push ran the whole gate): scripts/docs-only.sh exits 0 only when the tree is clean and every file that differs from the upstream head matches DOCS_RE (scripts/workflow.env); any other state, or a broken git or grep, exits non-zero, so scripts/check.sh runs everything. scripts/check.sh on such a diff builds the site and runs no cargo fmt, clippy, test or doc; --full runs them.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0

# A scratch repo with an origin, the gate scripts, one crate and one doc, pushed as the base.
git init -q --bare "$tmp/origin.git"
git clone -q "$tmp/origin.git" "$tmp/w" 2>/dev/null
cd "$tmp/w"
git config user.email t@t
git config user.name t
git checkout -q -b main
mkdir -p scripts/tests crates/a/src agent_docs dev_docs docs
for f in check.sh docs-only.sh lint-predicates.sh check-immutable.sh test-scripts.sh workflow.env; do
  [ ! -f "$here/$f" ] || cp "$here/$f" scripts/
done
printf 'pub fn f() -> u32 {\n    1\n}\n' > crates/a/src/lib.rs
printf '[package]\nname = "a"\n' > crates/a/Cargo.toml
printf 'roadmap\n' > agent_docs/roadmap.md
printf 'index\n' > dev_docs/index.md
printf 'guide\n' > docs/agent-guide.md
printf 'readme\n' > README.md
printf 'site\n' > zensical.toml
git add -A && git commit -qm base && git push -q -u origin main 2>/dev/null

# expect <want exit: 0 or 1> <label>: runs docs-only.sh in the scratch repo.
expect() {
  if out=$(sh scripts/docs-only.sh 2>&1); then got=0; else got=1; fi
  if [ "$got" = "$1" ]; then
    echo "ok   $2"
  else
    echo "FAIL $2: exit $got (want $1); $out"; fail=1
  fi
}
# Back to the pushed base, with a clean tree.
reset() { git checkout -q main && git reset -q --hard origin/main && git clean -qfd; }

expect 1 "a pushed head has nothing outgoing: not docs-only"

printf 'row AE\n' >> agent_docs/roadmap.md && git commit -qam roadmap
expect 0 "one outgoing commit on agent_docs/roadmap.md is docs-only"

printf 'more\n' >> dev_docs/index.md && git commit -qam site
expect 0 "two outgoing commits on agent_docs and dev_docs Markdown are docs-only"

printf 'x\n' > scratch.txt
expect 1 "an untracked file in the tree is not docs-only"
rm scratch.txt
printf 'pub fn g() {}\n' >> crates/a/src/lib.rs
expect 1 "an uncommitted source edit is not docs-only"
git checkout -q crates/a/src/lib.rs

printf 'pub fn g() {}\n' >> crates/a/src/lib.rs && git commit -qam code
expect 1 "a source file among the outgoing commits is not docs-only"

reset
printf 'more\n' >> README.md && git commit -qam readme
expect 1 "README.md is not docs-only (a contract test reads it)"

reset
printf 'more\n' >> docs/agent-guide.md && git commit -qam guide
expect 1 "docs/agent-guide.md is not docs-only (a contract test reads it)"

reset
mkdir -p agent_docs/plans/1
printf 'fn main() {}\n' > agent_docs/plans/1/probe.rs && git add -A && git commit -qm probe
expect 1 "a non-Markdown file under agent_docs is not docs-only"

reset
git mv crates/a/src/lib.rs agent_docs/lib.md && git commit -qm rename
expect 1 "a source file renamed into agent_docs is not docs-only (its old path counts)"

reset
git checkout -q -b work
printf 'row AF\n' >> agent_docs/roadmap.md && git commit -qam roadmap
expect 0 "a branch with no upstream is compared with origin/main"

reset
git branch -q -D work
printf 'row AE\n' >> agent_docs/roadmap.md && git commit -qam roadmap
git clone -q "$tmp/origin.git" "$tmp/other" 2>/dev/null
(
  cd "$tmp/other"
  git config user.email t@t
  git config user.name t
  git checkout -q main
  printf 'pub fn h() {}\n' >> crates/a/src/lib.rs
  git commit -qam upstream && git push -q origin main 2>/dev/null
)
git fetch -q origin
expect 1 "an upstream that moved is not docs-only (it is not an ancestor of HEAD)"
git push -q -f origin HEAD~1:main 2>/dev/null && git fetch -q origin

mkdir -p "$tmp/stub-grep"
printf '#!/usr/bin/env sh\necho "stub grep: broken" >&2\nexit 2\n' > "$tmp/stub-grep/grep"
chmod +x "$tmp/stub-grep/grep"
if out=$(PATH="$tmp/stub-grep:$PATH" sh scripts/docs-only.sh 2>&1); then got=0; else got=1; fi
if [ $got = 1 ]; then
  echo "ok   docs-only.sh fails closed on a broken grep"
else
  echo "FAIL docs-only.sh with a broken grep: exit $got (want 1); $out"; fail=1
fi
expect 0 "the same docs-only diff with a working grep"

# scripts/check.sh on that docs-only diff, with cargo, uvx and gh stubbed: each call is one line of the log.
mkdir -p "$tmp/stub"
for tool in cargo uvx; do
  printf '#!/usr/bin/env sh\necho "%s $*" >> "%s/calls"\n' "$tool" "$tmp" > "$tmp/stub/$tool"
done
printf '#!/usr/bin/env sh\necho "no pull requests found" >&2\nexit 1\n' > "$tmp/stub/gh"
chmod +x "$tmp/stub/cargo" "$tmp/stub/uvx" "$tmp/stub/gh"

: > "$tmp/calls"
if out=$(PATH="$tmp/stub:$PATH" sh scripts/check.sh 2>&1); then got=0; else got=1; fi
if [ $got = 0 ] && grep -q '^uvx zensical' "$tmp/calls" && ! grep -Eq '^cargo (fmt|clippy|test|doc)' "$tmp/calls"; then
  echo "ok   check.sh on a docs-only diff builds the site and runs no cargo fmt, clippy, test or doc"
else
  echo "FAIL check.sh on a docs-only diff: exit $got; calls: $(tr '\n' ';' < "$tmp/calls"); $out"; fail=1
fi

: > "$tmp/calls"
if out=$(PATH="$tmp/stub:$PATH" sh scripts/check.sh --full 2>&1); then got=0; else got=1; fi
if [ $got = 0 ] && grep -q '^cargo test --workspace' "$tmp/calls" && grep -q '^cargo clippy' "$tmp/calls" && grep -q '^uvx zensical' "$tmp/calls"; then
  echo "ok   check.sh --full on a docs-only diff runs the whole gate"
else
  echo "FAIL check.sh --full on a docs-only diff: exit $got; calls: $(tr '\n' ';' < "$tmp/calls"); $out"; fail=1
fi

git push -q origin main 2>/dev/null && git fetch -q origin
: > "$tmp/calls"
if out=$(PATH="$tmp/stub:$PATH" sh scripts/check.sh 2>&1); then got=0; else got=1; fi
if [ $got = 0 ] && grep -q '^cargo test --workspace' "$tmp/calls"; then
  echo "ok   check.sh on a pushed head runs the whole gate"
else
  echo "FAIL check.sh on a pushed head: exit $got; calls: $(tr '\n' ';' < "$tmp/calls"); $out"; fail=1
fi
exit $fail
