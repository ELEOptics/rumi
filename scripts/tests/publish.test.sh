#!/usr/bin/env sh
# scripts/publish.sh against stand-ins for cargo, crates.io's index and sleep: nothing is uploaded or fetched.
# oracle: spec ADR-0102 and dev_docs/releasing.md (order, what is skipped, when it waits, when it stops)
set -u
root=$(cd "$(dirname "$0")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail=0
expect() { # <what> <expected> <actual>
  if [ "$2" = "$3" ]; then echo "ok   $1"; else printf 'FAIL %s\n  expected: %s\n  actual:   %s\n' "$1" "$2" "$3"; fail=1; fi
}

mkdir -p "$tmp/bin" "$tmp/repo/scripts" "$tmp/state"
cp "$root/scripts/publish.sh" "$tmp/repo/scripts/"
# rumi-top needs rumi-mid needs rumi-base; rumi-base names rumi-top for its tests only; rumi-tool is not published.
cat > "$tmp/bin/cargo" <<'E2'
#!/usr/bin/env sh
if [ "$1" = metadata ]; then
  p() { printf '{"name":"%s","version":"0.1.0","publish":%s,"dependencies":[%s]}' "$1" "$2" "$3"; }
  printf '{"packages":[%s,%s,%s,%s]}' \
    "$(p rumi-top null '{"name":"rumi-mid","kind":null}')" \
    "$(p rumi-base null '{"name":"rumi-top","kind":"dev"}')" \
    "$(p rumi-mid null '{"name":"rumi-base","kind":null}')" \
    "$(p rumi-tool '[]' '{"name":"rumi-top","kind":null}')"
  exit 0
fi
name=$4
[ "$1 $2 $3" = "publish --locked -p" ] || exit 9
if [ -f "$STATE/limit-$name" ]; then
  rm "$STATE/limit-$name"
  echo "error: the remote server responded with an error (status 429 Too Many Requests): wait" >&2
  exit 101
fi
[ ! -f "$STATE/break-$name" ] || { echo "error: broken 429" >&2; exit 101; }
echo "$name" >> "$STATE/uploaded"
E2
cat > "$tmp/bin/curl" <<'E2'
#!/usr/bin/env sh
while [ $# -gt 1 ]; do [ "$1" != -o ] || out=$2; shift; done
[ ! -f "$STATE/down" ] || { printf 503; exit 0; }
if [ -f "$STATE/index-${1##*/}" ]; then echo '{"vers":"0.1.0"}' > "$out"; printf 200; else printf 404; fi
E2
printf '#!/usr/bin/env sh\necho "$1" >> "$STATE/slept"\n' > "$tmp/bin/sleep"
chmod +x "$tmp/bin/"*
STATE=$tmp/state; PATH=$tmp/bin:$PATH; export STATE PATH

git init -q --bare "$tmp/origin"
cd "$tmp/repo" || exit 2
git init -q && git checkout -q -b main && git add -A
git -c user.name=t -c user.email=t@example.invalid -c core.hooksPath=/dev/null commit -q -m one
git remote add origin "$tmp/origin" && git -c core.hooksPath=/dev/null push -q origin main
run() { rm -f "$STATE/uploaded" "$STATE/slept"; out=$(sh scripts/publish.sh "$@" 2>&1); rc=$?; }
up() { [ ! -f "$STATE/uploaded" ] || tr "\n" " " < "$STATE/uploaded"; }

run
expect "the list uploads nothing" "0 " "$rc $(up)"
expect "the list is in dependency order, without the crate that is not published" \
  "rumi-base 0.1.0: not on crates.io,rumi-mid 0.1.0: not on crates.io,rumi-top 0.1.0: not on crates.io," \
  "$(printf '%s\n' "$out" | tr '\n' ',')"
run --publish
expect "--publish uploads in dependency order" "0 rumi-base rumi-mid rumi-top " "$rc $(up)"
touch "$STATE/index-rumi-base"
run --publish
expect "a crate already on crates.io is skipped" "0 rumi-mid rumi-top " "$rc $(up)"
touch "$STATE/limit-rumi-mid"
run --publish
expect "the limit on new crates is waited out" "0 rumi-mid rumi-top 605" "$rc $(up)$(cat "$STATE/slept" 2>/dev/null)"
touch "$STATE/break-rumi-mid"
run --publish
expect "any other error stops it" "1 " "$rc $(up)"
rm "$STATE/break-rumi-mid"; touch "$STATE/down"
run --publish
expect "an index that does not answer stops it" "1 " "$rc $(up)"
rm "$STATE/down"; touch new-file
run --publish
expect "uncommitted changes stop it" "1 " "$rc $(up)"
git add -A && git -c user.name=t -c user.email=t@example.invalid -c core.hooksPath=/dev/null commit -q -m two
run --publish
expect "a commit that is not on origin's main stops it" "1 " "$rc $(up)"
exit $fail
