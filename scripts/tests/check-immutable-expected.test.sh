#!/usr/bin/env sh
# oracle: spec ADR-0011 ("an existing ... expected value") and #327's scratch-repo evidence: scripts/check-immutable.sh exits 1, naming `<file>:<line> expected value`, when a literal `let` that an unchanged assertion reads is edited, and exits 0 when the binding only moves, when a literal no assertion reads is edited, or when a non-literal `let` an assertion reads is rewritten.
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
mkdir -p scripts crates/a/tests crates/a/src bin
cp "$here/check-immutable.sh" scripts/
echo '*.rs diff=rust' > .gitattributes
cat > crates/a/tests/w.rs <<'RS'
fn warm() {
    let want = 300.0;
    let t = measure();
    assert!((t - want).abs() <= TOL);
}

fn spare() {
    let spare = 7.0;
    let r = build(spare);
    assert!(r.is_ok());
}

fn commented() {
    let warmth = 400.0; // K
    let t = measure();
    assert!((t - warmth).abs() <= TOL);
}

fn quoted() {
    let q = '"';
    let cold = 500.0;
    let t = measure();
    assert!((t - cold).abs() <= TOL);
}

fn inched() {
    let n = 5; // 5" disc
    let tall = 600.0;
    let t = measure();
    assert!((t - tall).abs() <= TOL);
}

fn rawq() {
    let want = r#"{"k": 1}"#;
    assert_eq!(got(), want);
}

fn rawlet() {
    let u = r#"see "http://x" now"#;
    let high = 900.0;
    let t = measure();
    assert!((t - high).abs() <= TOL);
}

fn rooted() {
    let root = temp_root();
    let e = f().unwrap_err();
    assert!(e.contains(&root));
}
RS
cat > crates/a/src/v.rs <<'RS'
pub fn g() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        let want = "line one
line two";
        assert_eq!(got(), want);
    }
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

sed -i.bak 's/300.0/301.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited numeric literal an assertion reads' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'
sed -i.bak 's/line two/line 2/' crates/a/src/v.rs && rm crates/a/src/v.rs.bak
run 'edited multi-line string literal in a src test module' 1 'crates/a/src/v\.rs:[0-9]+ expected value'

sed -i.bak 's/400.0/401.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited literal let with a trailing comment' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'

sed -i.bak 's/500.0/501.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited literal let after a quote char literal' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'

sed -i.bak 's/600.0/601.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited literal let after a trailing comment with a lone quote' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'

sed -i.bak 's/{"k": 1}/{"k": 2}/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited raw string with inner quotes an assertion reads' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'

sed -i.bak 's/900.0/901.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'edited literal let after a raw string with inner quotes' 1 'crates/a/tests/w\.rs:[0-9]+ expected value'

# the binding moves below another line; the assertion is unchanged
sed -i.bak -e '/let want = 300.0;/d' -e 's/let t = measure();/let t = measure();\n    let want = 300.0;/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'binding moved' 0 -
sed -i.bak 's/7.0/8.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'literal no assertion reads edited' 0 -
sed -i.bak -e 's/let root = temp_root();/let root = other_root();/' -e 's/f().unwrap_err()/g().unwrap_err()/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
run 'non-literal let an assertion reads rewritten' 0 -
exit $fail
