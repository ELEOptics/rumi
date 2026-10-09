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

out=$({
  find crates -path 'crates/rumi-predicates' -prune -o -path '*/src/*' -name '*.rs' -print |
    xargs -r grep -nHE "$src" 2>/dev/null || true
  find crates -path 'crates/rumi-predicates' -prune -o -name Cargo.toml -print |
    xargs -r grep -nHE '^[[:space:]]*robust([.][a-z]+)?[[:space:]]*=' 2>/dev/null || true
} | sed -E "s/^([^:]*:[0-9]+):.*/\1: $msg/" | sort -u)
[ -z "$out" ] || { printf '%s\n' "$out"; exit 1; }
