#!/usr/bin/env sh
# ADR-0011: tests are immutable. Fails on a removed assertion line, or a removed line inside a
# multi-line assertion macro, under crates/*.rs, a removed `const` line in crates/rumi-core/src/tolerance.rs
# or crates/*/tests/tolerances.rs, or a modified or deleted non-.md file under fixtures/, against the
# merge base with origin/<default branch>. A removed line that is added elsewhere in the diff is a move
# and passes; each added line excuses one removed copy. Only after a hit does it ask GitHub
# (`gh pr view`) for the `tests-changed-approved` label, which is the human's approval; no PR counts as
# no label.
set -eu
cd "$(dirname "$0")/.."

def=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null | sed 's#^origin/##' || true)
def=${def:-main}
base=$(git merge-base HEAD "origin/$def" 2>/dev/null) || {
  echo "check-immutable: no merge base with origin/$def; fetch it (git fetch origin $def)"
  exit 1
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Lines added in new untracked .rs files under crates/ count for the move check.
git ls-files --others --exclude-standard -z -- 'crates/*.rs' | xargs -r -0 cat 2>/dev/null > "$tmp/untracked" || true

# POSIX sh has no pipefail: each stage writes its own file and its status is checked, so a
# broken git or awk fails the gate instead of reading as "no hits".
git diff -W --src-prefix=a/ --dst-prefix=b/ --no-color --no-ext-diff --no-renames "$base" -- crates > "$tmp/diff" || exit 1
awk -v untracked="$tmp/untracked" -v ASSERT='(^|[^A-Za-z0-9_])(prop_)?assert(_eq|_ne)?!|(^|[^A-Za-z0-9_])assert_(relative|abs_diff)_eq!' '
      function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
      BEGIN { while ((getline l < untracked) > 0) added[trim(l)]++ }
      # Old-side bracket depth from an assertion macro line, through context and removed lines,
      # until it closes: a removed line inside that span counts as an assertion.
      function track(line,   o, c, x, lit) {
        # String and char literals are stripped first: a bracket inside one is not code.
        lit = line; gsub(/"([^"\\]|\\.)*"/, "", lit); gsub(/\047([^\047\\]|\\.)\047/, "", lit)
        x = lit; o = gsub(/[(\[{]/, "", x)
        x = lit; c = gsub(/[)\]}]/, "", x)
        depth += o - c
        if (depth < 0) depth = 0
      }
      /^--- / { file = substr($0, 7); depth = 0; next }
      /^\+\+\+ / { next }
      /^@@ / { split($2, a, /[-,]/); old = a[2]; depth = 0; next }
      /^\+/ { added[trim(substr($0, 2))]++; next }
      /^[- ]/ {
        body = substr($0, 2); inml = (depth > 0)
        if (depth > 0 || body ~ ASSERT) track(body)
        if ($0 ~ /^-/) { n++; f[n] = file; ln[n] = old; t[n] = trim(body); ml[n] = inml }
        old++
      }
      END {
        for (i = 1; i <= n; i++) {
          if (added[t[i]]-- > 0) continue
          tol = (f[i] == "crates/rumi-core/src/tolerance.rs" || f[i] ~ /^crates\/[^\/]+\/tests\/tolerances\.rs$/)
          if (tol && t[i] ~ /(^|[ \t])const[ \t]/) print f[i] ":" ln[i] " tolerance"
          else if (f[i] ~ /\.rs$/ && (ml[i] || t[i] ~ ASSERT))
            print f[i] ":" ln[i] " assertion"
        }
      }' "$tmp/diff" > "$tmp/hits-assert" || exit 1
git diff --name-status --no-renames "$base" -- fixtures > "$tmp/names" || exit 1
awk -F'\t' '$1 ~ /^[MD]/ && $2 !~ /\.md$/ { print $2 ":1 fixture" }' "$tmp/names" > "$tmp/hits-fixture" || exit 1
sort -u "$tmp/hits-assert" "$tmp/hits-fixture" > "$tmp/hits" || exit 1

[ -s "$tmp/hits" ] || exit 0

while read -r where kind; do
  echo "check-immutable: $where removed $kind; needs an ADR and the tests-changed-approved label (ADR-0011)"
done < "$tmp/hits"

if labels=$(gh pr view --json labels 2>/dev/null) && printf '%s\n' "$labels" | grep -q '"tests-changed-approved"'; then
  echo "check-immutable: tests-changed-approved label present"
  exit 0
fi
exit 1
