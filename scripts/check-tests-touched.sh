#!/usr/bin/env sh
# Fails when a change touches source without touching a test. TDD enforcement, not a suggestion.
# Usage: check-tests-touched.sh [<git range>]   (default: staged changes). Paths: scripts/workflow.env.
set -eu
cd "$(git rev-parse --show-toplevel)"
. scripts/workflow.env
range=${1:-}
changed() { if [ -n "$range" ]; then git diff "$range" "$@"; else git diff --cached "$@"; fi; }

files=$(changed --name-only)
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
