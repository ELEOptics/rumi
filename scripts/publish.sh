#!/usr/bin/env sh
# Publishes the workspace's crates to crates.io (dev_docs/releasing.md, ADR-0101). For a person: it needs their login,
# and a published version is permanent.
#   scripts/publish.sh            lists the crates in dependency order and which are on crates.io; uploads nothing
#   scripts/publish.sh --publish  uploads the missing ones, in that order; waits out crates.io's limit on new crates
# Only from a clean commit of origin's main: cargo writes the commit in every package, and rumi-jobs records it.
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
  '' | --publish) ;;
  *) echo "usage: scripts/publish.sh [--publish]" >&2; exit 2 ;;
esac

# `<name> <version>` per line, a crate after those it depends on (a dev-dependency by path alone is not published).
crates=$(cargo metadata --format-version 1 --no-deps | python3 -I -c '
import json, sys
packages = {p["name"]: p for p in json.load(sys.stdin)["packages"] if p["publish"] != []}
done = []
def visit(name):
    if name in done:
        return
    for d in sorted(d["name"] for d in packages[name]["dependencies"] if d["kind"] != "dev"):
        if d in packages:
            visit(d)
    done.append(name)
for name in sorted(packages):
    visit(name)
for name in done:
    print(name, packages[name]["version"])
')

# Whether crates.io has crate $1 at version $2. Anything but a clear answer stops the script.
published() {
  url=https://index.crates.io/$(printf '%s' "$1" | cut -c1-2)/$(printf '%s' "$1" | cut -c3-4)/$1
  body=$(mktemp)
  code=$(curl -s -m 30 -o "$body" -w '%{http_code}' "$url") || code=000
  if [ "$code" = 200 ] && grep -qF "\"vers\":\"$2\"" "$body"; then has=yes; else has=no; fi
  rm -f "$body"
  case $code in
    200 | 404) ;;
    *) echo "publish.sh: crates.io's index answered $code for $1" >&2; exit 1 ;;
  esac
}

if [ "${1:-}" = --publish ]; then
  [ -z "$(git status --porcelain)" ] || { echo "publish.sh: uncommitted changes" >&2; exit 1; }
  git fetch -q origin main
  git merge-base --is-ancestor HEAD origin/main || { echo "publish.sh: HEAD is not on origin's main" >&2; exit 1; }
fi

log=$(mktemp)
trap 'rm -f "$log"' EXIT
printf '%s\n' "$crates" | while read -r name version; do
  published "$name" "$version"
  if [ "$has" = yes ]; then
    echo "$name $version: on crates.io"
    continue
  fi
  if [ "${1:-}" != --publish ]; then
    echo "$name $version: not on crates.io"
    continue
  fi
  until cargo publish --locked -p "$name" < /dev/null > "$log" 2>&1; do
    if ! grep -q '429 Too Many Requests' "$log"; then
      cat "$log" >&2
      exit 1
    fi
    echo "$name $version: crates.io asks to wait; trying again in 10 minutes"
    sleep 605
  done
  echo "$name $version: published"
done
