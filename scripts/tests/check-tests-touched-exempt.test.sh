#!/usr/bin/env sh
# oracle: spec issue #281 (user decision `hook`) and agent_docs/agents/workflow.md, TDD: scripts/check-tests-touched.sh
# passes a source diff of comment lines only, or of lines after the first `#[cfg(test)]` + `mod x {`, and
# fails any other changed source line. Exit 0 = pass, else fail.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
git init -q .
git config user.email t@t
git config user.name t
mkdir -p scripts crates/a/src tools/x
cp "$here/check-tests-touched.sh" "$here/workflow.env" scripts/
f=crates/a/src/lib.rs
cat > $f <<'RS'
pub fn a() -> u32 { 1 }
/// doc one
pub fn b() -> u32 { 2 }
#[cfg(test)]
fn helper() -> u32 { 3 }
pub fn c() -> u32 { 4 }
#[cfg(test)]
mod tests {
    #[test]
    fn t() { assert_eq!(1, 1); }
}
RS
py=tools/x/m.py
cat > $py <<'PY'
#!/usr/bin/env python3
# leading comment
"""Module docstring.

More text.
"""
import os
# trailing comment
def f():
    return os.getcwd()
PY
git add -A && git commit -qm base
git branch a

fail=0
# expect <pass|fail> <name> <sed expression...>: edit $f, stage, run the hook, restore
expect() {
  want=$1; name=$2; shift 2
  git checkout -q a -- $f
  sed "$@" $f > $f.new && mv $f.new $f
  git add -A
  if sh scripts/check-tests-touched.sh >/dev/null 2>&1; then got=pass; else got=fail; fi
  if [ "$got" = "$want" ]; then echo "ok   $name"; else echo "FAIL $name: want $want, got $got"; fail=1; fi
  git reset -q --hard a
}
expect pass '1 changed /// line passes' -e 's|/// doc one|/// doc two|'
expect pass '2 changed line in mod tests passes' -e 's|assert_eq!(1, 1)|assert_eq!(2, 2)|'
expect fail '3 changed code line fails' -e 's|{ 1 }|{ 9 }|'
expect fail '4 /// change plus code change fails' -e 's|/// doc one|/// doc two|' -e 's|{ 1 }|{ 9 }|'
expect fail '5 code change after a lone #[cfg(test)] fn fails' -e 's|{ 4 }|{ 9 }|'
expect fail '7 fn appended after mod tests fails' -e '$a\
pub fn evil() -> u32 { 9 }'

# python: a docstring-only hunk and a `#`-only hunk pass, a hunk mixing docstring and code fails
f=$py
expect pass '8 py docstring-only hunk passes' -e 's|More text.|Other text.|'
expect pass '9 py #-only hunk passes' -e 's|# trailing comment|# other comment|'
expect fail '10 py hunk mixing docstring and code fails' -e '5,7c\
New text.\
"""\
x = 1'
expect fail '11 py code change fails' -e 's|os.getcwd()|os.getpid()|'
expect pass '12 py docstring and # lines in separate hunks pass' -e 's|More text.|Other text.|' -e 's|# trailing|# other|'
expect fail '13 py line after docstring is not exempt' -e 's|^import os|import sys|'
expect fail '14 py moving the closing triple quote over code fails' -e '6d' -e '/^import os/a\
"""'
expect fail '15 py text on the closing triple-quote line fails' -e 's|^"""$|End."""|'
f=crates/a/src/lib.rs

# 6: the same comment-only change, committed, in range mode `a..` (a..HEAD)
sed -e 's|/// doc one|/// doc two|' $f > $f.new && mv $f.new $f
git add -A && git commit -qm doc
if sh scripts/check-tests-touched.sh 'a..' >/dev/null 2>&1; then got=pass; else got=fail; fi
if [ "$got" = pass ]; then echo "ok   6 comment-only passes in range mode"; else echo "FAIL 6 comment-only in range mode: want pass, got $got"; fail=1; fi
exit $fail
