#!/usr/bin/env sh
# oracle: spec #324 (first half): scripts/check-immutable.sh exits 1 on a hit when the only label is named `other` and merely carries the string tests-changed-approved in its description; only a label whose name is tests-changed-approved excuses a hit.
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
mkdir -p scripts crates/a/tests bin
cp "$here/check-immutable.sh" scripts/
echo '*.rs diff=rust' > .gitattributes
cat > crates/a/tests/w.rs <<'RS'
fn warm() {
    let want = 300.0;
    let t = measure();
    assert!((t - want).abs() <= TOL);
}
RS
git add -A && git commit -qm base && git push -q origin main 2>/dev/null
git fetch -q origin
git checkout -q -b work

# a stub gh whose only label is `other`, with the approval string in its description
cat > bin/gh <<'SH'
#!/usr/bin/env sh
echo '{"labels":[{"name":"other","description":"tests-changed-approved"}]}'
SH
chmod +x bin/gh
PATH="$tmp/w/bin:$PATH"

sed -i.bak 's/300\.0/301.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
if out=$(sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ "$got" = 1 ]; then
  echo "ok   a description holding tests-changed-approved does not excuse a hit"
else
  echo "FAIL exit $got (want 1); $out"; exit 1
fi

# a label whose name only begins with the approved name does not excuse the same hit (no reset: it would empty the hits)
cat > bin/gh <<'SH'
#!/usr/bin/env sh
echo '{"labels":[{"name":"tests-changed-approved-later"}]}'
SH
if out=$(sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ "$got" = 1 ]; then
  echo "ok   a label named tests-changed-approved-later does not excuse a hit"
else
  echo "FAIL exit $got (want 1); $out"; exit 1
fi

# oracle: user 2026-12-26 (rumi's checks run on every pull request once it is public): GitHub checks a pull request out
# with no branch, where a bare `gh pr view` finds nothing, so the script asks for the number in GITHUB_REF.
cat > bin/gh <<'SH'
#!/usr/bin/env sh
[ "$*" = "pr view 12 --json labels" ] || { echo "could not determine current branch" >&2; exit 1; }
echo '{"labels":[{"name":"tests-changed-approved"}]}'
SH
if out=$(GITHUB_REF=refs/pull/12/merge sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ "$got" = 0 ]; then
  echo "ok   on GitHub the label of pull request 12 excuses a hit"
else
  echo "FAIL exit $got (want 0); $out"; exit 1
fi
if out=$(GITHUB_REF=refs/heads/pull/12/merge sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ "$got" = 1 ]; then
  echo "ok   a branch named like a pull request does not"
else
  echo "FAIL exit $got (want 1); $out"; exit 1
fi
