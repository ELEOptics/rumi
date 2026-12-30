#!/usr/bin/env sh
# Exit 0, printing why, when the commits not yet on the upstream change only docs: the tree is clean and every
# file that differs between the upstream head and HEAD matches DOCS_RE (scripts/workflow.env), the paths no
# test, lint or build but the docs site reads. scripts/check.sh then builds only the site: the code is the
# upstream's, which was gated or merged before. Anything else exits 1 and check.sh runs everything: a dirty
# tree, nothing outgoing (a pushed head is still gated in full), an upstream that is not an ancestor of HEAD,
# no DOCS_RE, or a git or grep that fails. The upstream is the branch's, else origin's default branch, else
# origin/main, as scripts/push.sh picks it. A rename counts under both of its paths.
set -u
cd "$(dirname "$0")/.." || exit 1
DOCS_RE=
[ ! -f scripts/workflow.env ] || . scripts/workflow.env
[ -n "$DOCS_RE" ] || exit 1
dirty=$(git status --porcelain --untracked-files=all) || exit 1
[ -z "$dirty" ] || exit 1
base=$(git rev-parse -q --verify '@{u}' 2>/dev/null) \
  || base=$(git rev-parse -q --verify refs/remotes/origin/HEAD 2>/dev/null) \
  || base=$(git rev-parse -q --verify refs/remotes/origin/main 2>/dev/null) \
  || exit 1
git merge-base --is-ancestor "$base" HEAD 2>/dev/null || exit 1
changed=$(git -c core.quotePath=true diff --name-only --no-renames "$base" HEAD) || exit 1
[ -n "$changed" ] || exit 1
total=$(printf '%s\n' "$changed" | wc -l) || exit 1
# grep -c exits 1 on no match and 2 when it breaks: both mean "not docs-only".
docs=$(printf '%s\n' "$changed" | grep -Ec -- "$DOCS_RE") || exit 1
[ "$docs" -eq "$total" ] 2>/dev/null || exit 1
echo "docs-only: $docs file(s) differ from $(git rev-parse --short "$base"), all matching DOCS_RE"
