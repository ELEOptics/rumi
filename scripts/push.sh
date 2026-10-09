#!/usr/bin/env sh
# The one way to push: runs the full scripts/check.sh, then `git push -u origin HEAD`. Red gate: nothing pushed.
# Why a script and not a `pre-push` hook (#619): git runs that hook after it opens the connection, so a long
# gate times it out. The gate's output is not redirected: callers quote it. Usage: scripts/push.sh (no arguments).
set -eu
[ $# -eq 0 ] || { echo "usage: scripts/push.sh (no arguments)" >&2; exit 2; }
cd "$(git rev-parse --show-toplevel)"
dirty=$(git status --porcelain --untracked-files=all)
if [ -n "$dirty" ]; then
  echo "push.sh: the tree is not clean; commit or remove: $(printf '%s\n' "$dirty" | cut -c4- | tr '\n' ' ')" >&2
  exit 1
fi
if ! scripts/check.sh; then
  echo "push.sh: scripts/check.sh is red; nothing pushed" >&2
  exit 1
fi
git push -u origin HEAD
echo "push.sh: gate green, pushed $(git rev-parse --abbrev-ref HEAD)"
