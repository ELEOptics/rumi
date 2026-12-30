#!/usr/bin/env sh
# oracle: spec #450 (M3 review round 2, finding 1) and gh's documented behaviour: with GH_FORCE_TTY set, `gh pr view --json` colours its JSON with escape codes unless NO_COLOR is set; scripts/check-immutable.sh exits 0 with "tests-changed-approved label present" on a hit when the PR carries that label, whatever the colour environment.
# oracle: spec #451 (M3 review round 3, finding 1) and gh's documented behaviour: CLICOLOR_FORCE overrides NO_COLOR, so only CLICOLOR_FORCE=0 with NO_COLOR set gives plain JSON; the label check must still pass with CLICOLOR_FORCE=1 exported.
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

# a stub gh that carries the approval label, colouring its JSON as gh does under GH_FORCE_TTY unless NO_COLOR is set
cat > bin/gh <<'SH'
#!/usr/bin/env sh
if [ -n "${NO_COLOR:-}" ]; then
  echo '{"labels":[{"name":"tests-changed-approved"}]}'
else
  esc=$(printf '\033')
  echo "{\"labels\":[{${esc}[1;34m\"name\"${esc}[m${esc}[1;37m:${esc}[m ${esc}[32m\"tests-changed-approved\"${esc}[m}]}"
fi
SH
chmod +x bin/gh
PATH="$tmp/w/bin:$PATH"
GH_FORCE_TTY=1
export GH_FORCE_TTY

sed -i.bak 's/300\.0/301.0/' crates/a/tests/w.rs && rm crates/a/tests/w.rs.bak
if out=$(sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ "$got" = 0 ] && printf '%s\n' "$out" | grep -q 'tests-changed-approved label present'; then
  echo "ok   a coloured label JSON still excuses a hit"
else
  echo "FAIL exit $got (want 0 with the label present); $out"; exit 1
fi

# #451: CLICOLOR_FORCE overrides NO_COLOR in gh; the stub colours unless NO_COLOR is set and CLICOLOR_FORCE is unset or 0
cat > bin/gh <<'SH'
#!/usr/bin/env sh
if [ -n "${NO_COLOR:-}" ] && [ "${CLICOLOR_FORCE:-0}" = 0 ]; then
  echo '{"labels":[{"name":"tests-changed-approved"}]}'
else
  esc=$(printf '\033')
  echo "{\"labels\":[{${esc}[1;34m\"name\"${esc}[m${esc}[1;37m:${esc}[m ${esc}[32m\"tests-changed-approved\"${esc}[m}]}"
fi
SH
CLICOLOR_FORCE=1
export CLICOLOR_FORCE
if out=$(sh scripts/check-immutable.sh 2>&1); then got=0; else got=1; fi
if [ "$got" = 0 ] && printf '%s\n' "$out" | grep -q 'tests-changed-approved label present'; then
  echo "ok   a set CLICOLOR_FORCE still gives plain label JSON"
else
  echo "FAIL exit $got (want 0 with the label present); $out"; exit 1
fi
