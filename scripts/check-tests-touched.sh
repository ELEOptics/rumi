#!/usr/bin/env sh
# Fails when a change touches source without touching a test. TDD enforcement, not a suggestion.
# Usage: check-tests-touched.sh [<git range>]   (default: staged changes). Paths: scripts/workflow.env.
set -eu
cd "$(git rev-parse --show-toplevel)"
. scripts/workflow.env
range=${1:-}
# a merge commit passes: it brings in the other parent's whole diff, and CI skips merges (git rev-list --no-merges)
[ -n "$range" ] || [ ! -e "$(git rev-parse --git-dir)/MERGE_HEAD" ] || exit 0
# quotePath=false: a non-ASCII path comes out as itself, not quoted past TEST_RE
changed() { if [ -n "$range" ]; then git -c core.quotePath=false diff "$range" "$@"; else git -c core.quotePath=false diff --cached "$@"; fi; }
# a file as staged, as committed at an `a..b` range's end, or in the working tree for a single ref
blob() {
  case $range in
    '') git show ":$1" ;;
    *..*) git show "${range##*..}:$1" ;;
    *) cat "$1" ;;
  esac
}

files=$(changed --name-only)

# every added test file names its oracle: a comment line `oracle: <kind> <source>` of a known kind.
# Data under tests/ can't carry one (its oracle is on the test that reads it): binary files (numstat `-`)
# and ORACLE_SKIP_RE matches (ignoring case) are skipped. Set ORACLE_SKIP_RE in workflow.env to override; empty skips none.
skip=${ORACLE_SKIP_RE-'\.(json|csv|tsv|txt|md|yaml|yml|toml|xml|snap)$'}
kinds='spec|paper|url|fixture|closed-form|property|metamorphic|reference|measurement|user'
bad=0
for t in $(changed --numstat --diff-filter=A | awk -F '\t' '$1 != "-" { print $3 }' | grep -E "$TEST_RE" | grep -viE "${skip:-^$}" || true); do
  lines=$(blob "$t" | grep -E '^[^[:alnum:]]*oracle:' || true)
  printf '%s\n' "$lines" | grep -qE "oracle: ($kinds) [^ ]" \
    && ! printf '%s\n' "$lines" | grep -vqE "oracle: ($kinds) [^ ]" && continue
  echo "check-tests-touched: $t needs one comment line 'oracle: <kind> <source>', kind one of: ${kinds}" >&2
  bad=1
done
[ "$bad" = 0 ] || { echo "See TDD > Oracles in agent_docs/agents/workflow.md." >&2; exit 1; }

src=$(printf '%s\n' "$files" | grep -E "$SRC_RE" | grep -vE "$TEST_RE" || true)
[ -z "$src" ] && exit 0

# a test file changed
printf '%s\n' "$files" | grep -qE "$TEST_RE" && exit 0
# or a source diff adds an inline test (Rust #[cfg(test)], ...)
[ -n "$INLINE_RE" ] && changed -- $src | grep -qE "^\+.*($INLINE_RE)" && exit 0

echo "check-tests-touched: source changed without a test${range:+ in $range}:" >&2
printf '  %s\n' $src >&2
echo "Write the failing test first (agent_docs/agents/workflow.md). Do not use --no-verify." >&2
exit 1
