#!/usr/bin/env sh
# oracle: spec ADR-0011 and agent_docs/testing/README.md, Immutability: scripts/check-immutable.sh fails a changed assertion, tolerance value or existing fixture unless the PR carries tests-changed-approved, and passes additions, moves and fixtures/*.md edits without calling gh.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git init -q --bare "$tmp/origin.git"
git clone -q "$tmp/origin.git" "$tmp/w" 2>/dev/null
cd "$tmp/w"
git config user.email t@t
git config user.name t
git checkout -q -b main
mkdir -p scripts crates/a/tests crates/rumi-core/src fixtures bin
cp "$here/check-immutable.sh" scripts/
printf 'fn t() {\n    assert_eq!(x, 1.0);\n}\n' > crates/a/tests/t.rs
printf 'fn m() {\n    assert!(\n        (t - want).abs() <= tolerances::TEMPERATURE_K,\n    );\n}\n' > crates/a/tests/ml.rs
printf 'fn l() {\n    assert_eq!(\n        s.trim_end_matches(%s),\n        "abc",\n    );\n}\n' "')'" > crates/a/tests/lit.rs
printf 'fn s() {\n    assert_eq!(\n        s.find(")"),\n        Some(3),\n    );\n}\n' > crates/a/tests/str.rs
printf 'fn q() {\n    assert_eq!(\n        s.replace(%s, ")"),\n        "abc",\n    );\n}\n' "'\"'" > crates/a/tests/chq.rs
printf '/// unit\npub const A: f64 = 1.0;\n' > crates/rumi-core/src/tolerance.rs
printf '/// unit\npub const B: f64 = 2.0;\n' > crates/a/tests/tolerances.rs
printf 'fn d() {\n    assert!(r.is_ok());\n    assert!(r.is_ok());\n}\n' > crates/a/tests/dup.rs
printf 'fn t() {\n    assert_eq!(x, 1.0);\n}\n' > 'crates/a/tests/my test.rs'
printf 'fn t() {\n    assert_eq!(x, 1.0);\n}\n' > 'crates/a/tests/é.rs'
printf 'fn s() {\n    let t = "\n-- (\n";\n    assert_eq!(x, 1.0);\n}\n' > crates/a/tests/dash.rs
printf 'fn v() {\n    let want = 1.0;\n    let a = 1;\n    let b = 2;\n    let c = 3;\n    let d = 4;\n    let e = 5;\n    assert_eq!(x, want);\n}\n' > crates/a/tests/val.rs
printf 'fn w() {\n    assert_eq!(\n        a,\n        1.0,\n        "m",\n        "n",\n        "o",\n        "p",\n    );\n}\n' > crates/a/tests/wide.rs
printf 'fn b() {\n\n    assert_eq!(x, 1.0);\n}\n' > crates/a/tests/blank.rs
echo '{"a":1}' > fixtures/a.json
echo readme > fixtures/README.md
git add -A && git commit -qm base && git push -q origin main 2>/dev/null
git fetch -q origin

# stub gh first on PATH: reports the label (GH_MODE=label), or no PR (GH_MODE=nopr); logs each call
cat > bin/gh <<'SH'
#!/usr/bin/env sh
echo called >> "$GH_LOG"
if [ "$GH_MODE" = label ]; then echo '{"labels":[{"name":"tests-changed-approved"}]}'; exit 0; fi
echo 'no pull requests found' >&2; exit 1
SH
chmod +x bin/gh
export GH_LOG="$tmp/gh.log"
PATH="$tmp/w/bin:$PATH"
fail=0
# run <name> <want-exit> <want-gh-called yes|no> <GH_MODE> <pattern or ->
run() {
  name=$1; want=$2; gh=$3; mode=$4; pat=$5
  : > "$GH_LOG"
  if out=$(GH_MODE=$mode sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
  called=no; [ ! -s "$GH_LOG" ] || called=yes
  ok=1
  [ "$got" = "$want" ] || ok=0
  [ "$called" = "$gh" ] || ok=0
  [ "$pat" = - ] || printf '%s\n' "$out" | grep -qE "$pat" || ok=0
  if [ $ok = 1 ]; then echo "ok   $name"; else echo "FAIL $name: exit $got (want $want), gh $called (want $gh); $out"; fail=1; fi
  git reset -q --hard origin/main; git clean -qfd -e bin
}
msg() { echo "check-immutable: $1 removed $2; needs an ADR and the tests-changed-approved label \(ADR-0011\)"; }
git checkout -q -b work

# editors
sed -i.bak 's/1.0/2.0/' crates/a/tests/t.rs && rm crates/a/tests/t.rs.bak
run 'edited assertion, no PR' 1 yes nopr "$(msg 'crates/a/tests/t.rs:[0-9]+' assertion)"
sed -i.bak 's/1.0/2.0/' crates/a/tests/t.rs && rm crates/a/tests/t.rs.bak
run 'edited assertion, label present' 0 yes label -
sed -i.bak 's/= 1.0/= 9.0/' crates/rumi-core/src/tolerance.rs && rm crates/rumi-core/src/tolerance.rs.bak
run 'edited tolerance' 1 yes nopr "$(msg 'crates/rumi-core/src/tolerance.rs:[0-9]+' tolerance)"
git config diff.noprefix true
sed -i.bak 's/= 1.0/= 9.0/' crates/rumi-core/src/tolerance.rs && rm crates/rumi-core/src/tolerance.rs.bak
run 'edited tolerance under diff.noprefix' 1 yes nopr "$(msg 'crates/rumi-core/src/tolerance.rs:[0-9]+' tolerance)"
git config --unset diff.noprefix
sed -i.bak 's/= 2.0/= 9.0/' crates/a/tests/tolerances.rs && rm crates/a/tests/tolerances.rs.bak
run 'edited tests/tolerances.rs constant' 1 yes nopr "$(msg 'crates/a/tests/tolerances.rs:[0-9]+' tolerance)"
sed -i.bak 's/TEMPERATURE_K,/TEMPERATURE_K * 100.0,/' crates/a/tests/ml.rs && rm crates/a/tests/ml.rs.bak
run 'edited continuation line of multi-line assertion' 1 yes nopr "$(msg 'crates/a/tests/ml.rs:[0-9]+' assertion)"
sed -i.bak 's/"abc"/"xyz"/' crates/a/tests/lit.rs && rm crates/a/tests/lit.rs.bak
run 'edited line after a bracket inside a string literal' 1 yes nopr "$(msg 'crates/a/tests/lit.rs:[0-9]+' assertion)"
sed -i.bak 's/Some(3)/Some(4)/' crates/a/tests/str.rs && rm crates/a/tests/str.rs.bak
run 'edited line after a bracket inside a double-quoted string literal' 1 yes nopr "$(msg 'crates/a/tests/str.rs:[0-9]+' assertion)"
sed -i.bak 's/"abc"/"xyz"/' crates/a/tests/chq.rs && rm crates/a/tests/chq.rs.bak
run 'edited line after a double-quote char literal and a bracket in a string' 1 yes nopr "$(msg 'crates/a/tests/chq.rs:4' assertion)"
sed -i.bak 's/1.0/2.0/' 'crates/a/tests/my test.rs' && rm 'crates/a/tests/my test.rs.bak'
run 'edited assertion in a path with a space' 1 yes nopr "$(msg 'crates/a/tests/my test.rs:2' assertion)"
sed -i.bak 's/1.0/2.0/' 'crates/a/tests/é.rs' && rm 'crates/a/tests/é.rs.bak'
run 'edited assertion in a non-ASCII path' 1 yes nopr "$(msg 'crates/a/tests/é.rs:2' assertion)"
sed -i.bak -e 's/-- (/-- [/' -e 's/1.0/2.0/' crates/a/tests/dash.rs && rm crates/a/tests/dash.rs.bak
run 'edited assertion after a -- line in a string literal' 1 yes nopr "$(msg 'crates/a/tests/dash.rs:5' assertion)"
git config diff.suppressBlankEmpty true
sed -i.bak 's/1.0/2.0/' crates/a/tests/blank.rs && rm crates/a/tests/blank.rs.bak
run 'edited assertion under diff.suppressBlankEmpty' 1 yes nopr "$(msg 'crates/a/tests/blank.rs:3' assertion)"
git config --unset diff.suppressBlankEmpty
printf '*.rs -diff\n' > .gitattributes
sed -i.bak 's/1.0/2.0/' crates/a/tests/t.rs && rm crates/a/tests/t.rs.bak
run 'edited assertion under *.rs -diff' 1 yes nopr "$(msg 'crates/a/tests/t.rs:[0-9]+' assertion)"
printf '*.rs diff=rust\n' > .gitattributes
git config diff.rust.textconv 'sh -c "cat /dev/null"'
sed -i.bak 's/1.0/2.0/' crates/a/tests/t.rs && rm crates/a/tests/t.rs.bak
run 'edited assertion under a diff.rust.textconv' 1 yes nopr "$(msg 'crates/a/tests/t.rs:[0-9]+' assertion)"
git config --unset diff.rust.textconv
# a local funcname or xfuncname must not shrink -W's function context
for key in diff.rust.xfuncname diff.rust.funcname; do
  printf '*.rs diff=rust\n' > .gitattributes
  git config "$key" .
  sed -i.bak 's/1.0/2.0/' crates/a/tests/val.rs && rm crates/a/tests/val.rs.bak
  run "edited expected value under $key=." 1 yes nopr 'crates/a/tests/val.rs:[0-9]+	?.*expected value'
  printf '*.rs diff=rust\n' > .gitattributes
  sed -i.bak 's/"p"/"q"/' crates/a/tests/wide.rs && rm crates/a/tests/wide.rs.bak
  run "edited continuation line under $key=." 1 yes nopr "$(msg 'crates/a/tests/wide.rs:[0-9]+' assertion)"
  git config --unset "$key"
done
printf 'fn t() {\n}\n' > crates/a/tests/t.rs
printf '    assert_eq!(x, 1.0);\n' > crates/a/scratch.txt
run 'deleted assertion, lines kept in untracked scratch.txt' 1 yes nopr "$(msg 'crates/a/tests/t.rs:[0-9]+' assertion)"
echo '{"a":2}' > fixtures/a.json
run 'edited fixture' 1 yes nopr "$(msg 'fixtures/a.json:[0-9]+' fixture)"

printf 'fn d() {\n}\n' > crates/a/tests/dup.rs
printf 'fn e() {\n    assert!(r.is_ok());\n}\n' > crates/a/tests/e.rs
run 'two copies removed, one added elsewhere' 1 yes nopr "$(msg 'crates/a/tests/dup.rs:[0-9]+' assertion)"

# non-editors never call gh
printf 'fn u() {\n    assert_eq!(y, 3.0);\n}\n' > crates/a/tests/new.rs
printf '{}\n' > fixtures/b.json
echo more >> fixtures/README.md
run 'added test, assertion, fixture, README edit' 0 no nopr -
git mv crates/a/tests/t.rs crates/a/tests/moved.rs
run 'assertion moved unchanged' 0 no nopr -

# no origin/main
git remote remove origin
if out=$(sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ $got = 1 ] && printf '%s\n' "$out" | grep -q 'origin/main'; then echo "ok   no origin/main"; else echo "FAIL no origin/main: exit $got; $out"; fail=1; fi
exit $fail
