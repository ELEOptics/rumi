#!/usr/bin/env sh
# oracle: spec ADR-0011, #1063 and roadmap row S: scripts/check-immutable.sh exits 1, naming `<file>:<line> removed test <name>`, when a `#[test] fn` under crates/ is deleted or renamed (whatever sits between `#[test]` and `fn`, whole files included, a same-named test in another file not excusing it) even when its only check is a helper call; exits 0 when the test moves to another file under crates/, when the tests-changed-approved label is present, and, without calling gh, when the tree is unchanged or the base has no test.
set -u
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git init -q --bare "$tmp/origin.git"
git clone -q "$tmp/origin.git" "$tmp/w" 2>/dev/null
cd "$tmp/w" || exit 2
git config user.email t@t
git config user.name t
git checkout -q -b main
mkdir -p scripts crates/a/src crates/a/tests bin
cp "$here/check-immutable.sh" scripts/
echo '*.rs diff=rust' > .gitattributes
cat > crates/a/src/lib.rs <<'RS'
fn helper() {}

#[cfg(test)]
mod tests {
    #[test]
    fn a() {
        check(1);
    }

    #[test]
    fn b() {
        check(2);
    }

    #[test]
    #[should_panic]
    fn sp() {
        check(3);
    }

    #[test]
    #[ignore = "#1: why"]
    fn ig() {
        check(4);
    }

    #[test]
    /// documented
    fn doc() {
        check(5);
    }
}
RS
cat > crates/a/src/x.rs <<'RS'
#[cfg(test)]
mod tests {
    #[test]
    fn dup() {
        check(6);
    }
}
RS
cp crates/a/src/x.rs crates/a/src/y.rs
cat > crates/a/tests/t.rs <<'RS'
#[test]
fn whole() {
    check(7);
}
RS
git add -A && git commit -qm base && git push -q origin main 2>/dev/null
git fetch -q origin

# The stub gh records each call; its labels come from $tmp/labels.
: > "$tmp/labels"
cat > bin/gh <<SH
#!/usr/bin/env sh
echo called >> "$tmp/called"
if [ -s "$tmp/labels" ]; then cat "$tmp/labels"; else echo 'no pull requests found' >&2; exit 1; fi
SH
chmod +x bin/gh
PATH="$tmp/w/bin:$PATH"
fail=0
# run <name> <want-exit> <pattern or -> [gh-called]  (the fourth argument "no" asserts gh was not called)
run() {
  name=$1; want=$2; pat=$3; gh=${4:-any}
  rm -f "$tmp/called"
  if out=$(sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
  ok=1
  [ "$got" = "$want" ] || ok=0
  [ "$pat" = - ] || printf '%s\n' "$out" | grep -qE "$pat" || ok=0
  [ "$gh" != no ] || [ ! -e "$tmp/called" ] || ok=0
  if [ $ok = 1 ]; then echo "ok   $name"; else echo "FAIL $name: exit $got (want $want); $out"; fail=1; fi
  git reset -q --hard origin/main; git clean -qfd -e bin
  : > "$tmp/labels"
}
# drop <file> <fn>: delete that test whole, with the attribute and doc lines above its `fn`
drop() {
  awk -v want="fn $2(" '
    /^    (#|\/\/\/)/ { buf = buf $0 "\n"; next }
    index($0, want) { skip = 1; buf = ""; next }
    skip { if ($0 ~ /^    }$/) skip = 0; next }
    { printf "%s", buf; buf = ""; print }' "$1" > "$1.new" && mv "$1.new" "$1"
}
git checkout -q -b work

run 'unchanged tree' 0 - no

drop crates/a/src/lib.rs a
printf '    #[test]\n    fn c() {\n        check(1);\n    }\n' > "$tmp/c"
awk -v addf="$tmp/c" '{ print } /fn b\(\)/ { inb = 1 } inb && /^    }$/ { print ""; while ((getline l < addf) > 0) print l; inb = 0 }' crates/a/src/lib.rs > crates/a/src/lib.new && mv crates/a/src/lib.new crates/a/src/lib.rs
run 'a deleted, c added with the same helper call' 1 'crates/a/src/lib\.rs:[0-9]+ removed test a'

drop crates/a/src/lib.rs a
echo '{"name":"tests-changed-approved"}' > "$tmp/labels"
run 'a deleted, label present' 0 -

sed -i.bak 's/fn a()/fn a2()/' crates/a/src/lib.rs && rm crates/a/src/lib.rs.bak
run 'a renamed to a2' 1 'removed test a'

drop crates/a/src/lib.rs a
printf '#[cfg(test)]\nmod moved {\n    #[test]\n    fn a() {\n        check(1);\n    }\n}\n' > crates/a/src/moved.rs
run 'a moved to another file' 0 -

drop crates/a/src/lib.rs sp
run 'should_panic test deleted' 1 'removed test sp'
drop crates/a/src/lib.rs ig
run 'ignore test deleted' 1 'removed test ig'
drop crates/a/src/lib.rs doc
run 'doc-comment test deleted' 1 'removed test doc'

drop crates/a/src/x.rs dup
run 'one of two same-named tests deleted' 1 'removed test dup'

rm crates/a/tests/t.rs
run 'whole test file removed, unstaged' 1 'removed test whole'

drop crates/a/src/lib.rs a
GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=color.ui GIT_CONFIG_VALUE_0=always \
  run 'a deleted under color.ui=always' 1 'removed test a'
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0 # bash's POSIX mode keeps them set past a function call

# a .gitignore'd file holding a copy of the deleted test does not excuse the deletion
drop crates/a/src/lib.rs a
echo 'ignored.rs' > .gitignore
printf '#[cfg(test)]\nmod copy {\n    #[test]\n    fn a() {\n        check(1);\n    }\n}\n' > crates/a/src/ignored.rs
run 'a deleted, a copy in an ignored file' 1 'removed test a'
rm -f crates/a/src/ignored.rs

# a base with no #[test] under crates/
git checkout -q main
printf 'fn helper() {}\n' > crates/a/src/lib.rs
git rm -q crates/a/src/x.rs crates/a/src/y.rs crates/a/tests/t.rs
git add -A && git commit -qm notests && git push -q origin main 2>/dev/null
git fetch -q origin
git checkout -q work && git reset -q --hard origin/main
printf 'fn helper() { let _ = 1; }\n' > crates/a/src/lib.rs
run 'base without tests' 0 - no
exit $fail
