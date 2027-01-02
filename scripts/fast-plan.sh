#!/usr/bin/env sh
# The steps of `scripts/check.sh --fast` for a change (the user's widened fast gate, 2026-12-09). Reads the changed
# paths, one per line, on stdin; prints the plan, one step per line:
#   workspace        a root manifest, the toolchain, cargo's config or a gate script changed: every crate
#   scripts          a gate script changed: the script tests too
#   test <pkg>...    these crates: each touched crate, every workspace crate that depends on one whose change
#                    reaches its dependents (normal, dev or build, transitively; `cargo metadata`; a change only to
#                    a crate's tests/, benches/, examples/ or Markdown reaches none), and every crate whose files
#                    name a changed fixtures folder (`fixtures/<dir>`)
#   doc <pkg>...     the touched crates' docs, with warnings denied
# Nothing printed: nothing to test. Run from the workspace root.
set -eu
changed=$(cat)
[ -n "$changed" ] || exit 0

if printf '%s\n' "$changed" | grep -qE '^(Cargo\.(toml|lock)|rust-toolchain(\.toml)?|\.cargo/config(\.toml)?|scripts/.*)$'; then
  echo workspace
  ! printf '%s\n' "$changed" | grep -q '^scripts/' || echo scripts
  exit 0
fi

# Touched crates: a directory under crates/ with its own manifest (directory name = package name).
touched=""
for c in $(printf '%s\n' "$changed" | sed -n 's#^crates/\([^/]*\)/.*#\1#p' | sort -u); do
  [ -f "crates/$c/Cargo.toml" ] && touched="$touched $c"
done

# Crates whose files name a changed fixtures folder.
readers=""
for d in $(printf '%s\n' "$changed" | sed -n 's#^fixtures/\([^/]*\)/.*#\1#p' | sort -u); do
  for c in $(grep -rlF "fixtures/$d" crates 2>/dev/null | sed -n 's#^crates/\([^/]*\)/.*#\1#p' | sort -u); do
    [ -f "crates/$c/Cargo.toml" ] && readers="$readers $c"
  done
done

# Touched crates whose change reaches their dependents: a file outside tests/, benches/, examples/ and Markdown.
reaching=""
for c in $(printf '%s\n' "$changed" | grep -vE '^crates/[^/]*/((tests|benches|examples)/.*|.*\.md)$' |
  sed -n 's#^crates/\([^/]*\)/.*#\1#p' | sort -u); do
  [ -f "crates/$c/Cargo.toml" ] && reaching="$reaching $c"
done

tested="$touched"
if [ -n "$reaching" ]; then
  # Reverse dependents in the workspace, transitively.
  users=$(cargo metadata --format-version 1 --no-deps --offline 2>/dev/null | python3 -I -c '
import json, sys
meta = json.load(sys.stdin)
names = {p["name"] for p in meta["packages"]}
users = {}
for p in meta["packages"]:
    for d in p["dependencies"]:
        if d["name"] in names:
            users.setdefault(d["name"], set()).add(p["name"])
out, stack = set(), sys.argv[1:]
while stack:
    n = stack.pop()
    if n not in out:
        out.add(n)
        stack.extend(users.get(n, ()))
print(" ".join(sorted(out)))
' $reaching)
  [ -n "$users" ] || { echo "fast-plan.sh: cargo metadata gave no crates" >&2; exit 1; }
  tested="$tested $users"
fi
tested=$(printf '%s\n' $tested $readers | sed '/^$/d' | sort -u | tr '\n' ' ' | sed 's/ $//')
[ -z "$tested" ] || echo "test $tested"
[ -z "$touched" ] || echo "doc$(printf ' %s' $(printf '%s\n' $touched | sort -u))"
