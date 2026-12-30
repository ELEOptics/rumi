#!/usr/bin/env sh
# ADR-0007: every topological decision goes through rumi-predicates. Fails, one line per hit, on
# a raw float sign test of an orientation quantity, or on the `robust` crate, outside rumi-predicates.
# Usage: scripts/lint-predicates.sh [root]   (default: the repo root)
set -eu
cd "${1:-$(dirname "$0")/..}"
msg='raw float sign test of an orientation quantity; call rumi_predicates (ADR-0007)'

id='[A-Za-z0-9_]*(orient|incircle|insphere|in_circle|in_sphere|signed_volume|signed_area)[A-Za-z0-9_]*(\(([^()]|\([^()]*\))*\))?'
op='[[:space:]]*(<=|>=|==|!=|<|>)[[:space:]]*'
num='-?[0-9][0-9_.]*'
cst='([A-Za-z0-9_]+::)*[A-Z][A-Z0-9_]*'
src="(^|[^A-Za-z0-9_])$id$op($num|-?$cst([^A-Za-z0-9_:]|\$))"
src="$src|($num|(^|[^A-Za-z0-9_])$cst)$op$id"
src="$src|$id\.(signum\(\)|is_sign_positive\(\)|is_sign_negative\(\)|abs\(\)[[:space:]]*<)"
src="$src|robust::|use[[:space:]]+robust"

# A call rustfmt wrapped puts its comparison on the closing `) <op> <num or CONST>` line, which the
# one-line patterns above never see. One awk program per batch of files: a line that names an
# orientation quantity and opens a call it does not close starts tracking paren depth; the line that
# brings the depth to zero is a hit when it starts with `)` and then a comparison against a number or
# CONST, or a sign method (`.signum()`, `.is_sign_*()`, `.abs() <`). Parens inside strings and
# comments are counted (a rare false hit is better than a miss).
nm='(orient|incircle|insphere|in_circle|in_sphere|signed_volume|signed_area)[A-Za-z0-9_]*[(]'
cl="^[[:space:]]*[)]($op($num|-?$cst([^A-Za-z0-9_:]|\$))|[.](signum[(][)]|is_sign_positive[(][)]|is_sign_negative[(][)]|abs[(][)][[:space:]]*<))"
wrapped='
FNR == 1 { depth = 0 }
function net(t,   i, c, d) {
  d = 0
  for (i = 1; i <= length(t); i++) { c = substr(t, i, 1); if (c == "(") d++; else if (c == ")") d-- }
  return d
}
depth > 0 {
  if (depth == 1 && $0 ~ cl) print FILENAME ":" FNR ": wrapped"
  depth += net($0); if (depth < 0) depth = 0
  next
}
match($0, nm) { depth = net(substr($0, RSTART)); if (depth < 0) depth = 0 }
'

# POSIX sh has no pipefail and xargs maps grep's 1 and 2 both to 123, so the two grep passes
# are `find -exec` of a wrapper that passes grep's 0 and 1 (no match) and fails on anything
# above, stderr kept. The awk pass runs directly: awk exits non-zero only on an error, and
# `find -exec {} +` passes that on. Each pass writes its own file so a failure is seen.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
run='grep -nHE "$0" "$@"; s=$?; [ "$s" -le 1 ] || exit "$s"'
find crates -path 'crates/rumi-predicates' -prune -o -path '*/src/*' -name '*.rs' -exec sh -c "$run" "$src" {} + > "$tmp/src" || exit 2
find crates -path 'crates/rumi-predicates' -prune -o -path '*/src/*' -name '*.rs' -exec awk -v nm="$nm" -v cl="$cl" "$wrapped" {} + > "$tmp/wrap" || exit 2
find crates -path 'crates/rumi-predicates' -prune -o -name Cargo.toml -exec sh -c "$run" '^[[:space:]]*robust([.][a-z]+)?[[:space:]]*=' {} + > "$tmp/toml" || exit 2
out=$(sed -E "s/^([^:]*:[0-9]+):.*/\1: $msg/" "$tmp/src" "$tmp/toml" "$tmp/wrap" | sort -u)
[ -z "$out" ] || { printf '%s\n' "$out"; exit 1; }
