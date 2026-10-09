#!/usr/bin/env sh
# oracle: spec gitrevisions(7): `a..` is `a..HEAD`; scripts/check-tests-touched.sh a.. checks a test file as committed at HEAD (#125, #128), so it agrees with a..HEAD.
[ -n "${INCLUDE_IGNORED:-}" ] || { echo "skip: #265: M3 acceptance"; exit 77; }
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
git init -q .
git config user.email t@t
git config user.name t
mkdir -p scripts crates/a/tests
cp "$here/check-tests-touched.sh" "$here/workflow.env" scripts/
echo base > README
git add -A && git commit -qm base
git branch a
f=crates/a/tests/t.rs
printf '// oracle: spec gitrevisions(7)\n#[test]\nfn t() {}\n' > $f
git add -A && git commit -qm "add test"
# a staged edit removes the oracle line; HEAD's copy still has it
sed 1d $f > $f.new && mv $f.new $f
git add -A
fail=0
sh scripts/check-tests-touched.sh 'a..' >/dev/null 2>&1 || { echo "FAIL: a.. should exit 0 (HEAD's copy has the oracle line)"; fail=1; }
sh scripts/check-tests-touched.sh 'a..HEAD' >/dev/null 2>&1 || { echo "FAIL: a..HEAD should exit 0"; fail=1; }
exit $fail
