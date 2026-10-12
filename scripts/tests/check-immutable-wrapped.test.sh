#!/usr/bin/env sh
# oracle: spec #349 (scratch repo shaped like mount.rs:198): scripts/check-immutable.sh exits 1, naming `<file>:<line> expected value`, when a `let` bound to a wrapped literal (`vec![...]`, `&[...]`, `Length::new(<literal>)`) that an unchanged assertion reads is edited, and exits 0 when the binding only moves or when a `let dir = scratch("x");` an assertion reads is renamed (a snake_case call is not a literal).
set -u
if [ -z "${INCLUDE_IGNORED:-}" ]; then
  echo "skip: #433: fails until check-immutable.sh treats wrapped literals as literals (#349)"
  exit 77
fi
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git init -q --bare "$tmp/origin.git"
git clone -q "$tmp/origin.git" "$tmp/w" 2>/dev/null
cd "$tmp/w" || exit 2
git config user.email t@t
git config user.name t
git checkout -q -b main
mkdir -p scripts crates/a/tests bin
cp "$here/check-immutable.sh" scripts/
echo '*.rs diff=rust' > .gitattributes
cat > crates/a/tests/w.rs <<'RS'
fn tuples() {
    let want = vec![(0, Axis::Z, Length::new(0.5))];
    let got = measure();
    assert_eq!(got, want);
}

fn slice() {
    let want = &[1.5, 2.5];
    let got = measure();
    assert_eq!(got, want);
}

fn newtype() {
    let want = Length::new(3.5);
    let got = measure();
    assert_eq!(got, want);
}

fn scratchdir() {
    let dir = scratch("x");
    let r = build(&dir);
    assert!(dir.exists());
}
RS
git add -A && git commit -qm base && git push -q origin main 2>/dev/null
git fetch -q origin

# a stub gh reports no pull request, so the label never excuses a hit
cat > bin/gh <<'SH'
#!/usr/bin/env sh
echo 'no pull requests found' >&2
exit 1
SH
chmod +x bin/gh
PATH="$tmp/w/bin:$PATH"
fail=0
# run <name> <want-exit> <pattern or ->
run() {
  name=$1; want=$2; pat=$3
  if out=$(sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
  ok=1
  [ "$got" = "$want" ] || ok=0
  [ "$pat" = - ] || printf '%s\n' "$out" | grep -qE "$pat" || ok=0
  if [ $ok = 1 ]; then echo "ok   $name"; else echo "FAIL $name: exit $got (want $want); $out"; fail=1; fi
  git reset -q --hard origin/main; git clean -qfd -e bin
}
git checkout -q -b work

sed -i.bak 's/0\.5/0.6/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited literal inside vec! of tuples' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'
sed -i.bak 's/1\.5/1.6/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited literal inside &[...]' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'
sed -i.bak 's/3\.5/3.6/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited literal inside Length::new(...)' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'

# the vec! binding moves below another line; the assertion is unchanged
awk 'NR == 2 { held = $0; next } { print } NR == 3 { print held }' crates/a/tests/w.rs > w.new && mv w.new crates/a/tests/w.rs
run 'vec! binding moved' 0 -
sed -i.bak 's/scratch("x")/scratch("y")/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'scratch("x") renamed' 0 -
exit $fail
