#!/usr/bin/env sh
# ADR-0011: tests are immutable. Fails on a removed assertion line, or a removed line inside a
# multi-line assertion macro, under crates/*.rs, a removed `const` line in crates/rumi-core/src/tolerance.rs
# or crates/*/tests/tolerances.rs, a removed `let <name> = <literal>` statement (continuation lines
# included) that an assertion in the same diff hunk reads (`expected value`; .gitattributes makes a hunk
# one function), or a modified or deleted non-.md file under fixtures/, against the
# merge base with origin/<default branch>. A removed line that is added elsewhere in the diff is a move
# and passes; each added line excuses one removed copy. Only after a hit does it ask GitHub
# (`gh pr view`) for the `tests-changed-approved` label, which is the human's approval; the label counts
# only as a `"name"` value, not as text in another label's description; no PR counts as no label. On GitHub, where a
# pull request is checked out with no branch, its number comes from GITHUB_REF (refs/pull/<n>/merge).
# It also fails on a removed `#[test]` function: the names under crates/*.rs form a multiset (a count per
# name, any file), read from the merge base and from the working tree with untracked files, and a name
# whose count fell is a hit, so a deleted test, a renamed one (the old name's count fell) and a deleted
# file all fail, while a test moved to another file under crates/ passes.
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
# diff.rust.xfuncname is pinned (-c is read after the local config, and xfuncname wins over funcname), so a
# local pattern cannot shrink -W's function context. It matches a line that starts with optional
# `pub(...)`, `async`, `const`, `unsafe`, `extern "..."` and then `fn`, from Rust's grammar.
fnpat='^[[:space:]]*(pub([[:space:]]*\([^)]*\))?[[:space:]]+)?((async|const|unsafe)[[:space:]]+)*(extern([[:space:]]+"[^"]*")?[[:space:]]+)?fn[[:space:]]'
git -c core.quotePath=false -c diff.suppressBlankEmpty=false -c "diff.rust.xfuncname=$fnpat" diff --text --no-textconv -W --src-prefix=a/ --dst-prefix=b/ --no-color --no-ext-diff --no-renames "$base" -- crates > "$tmp/diff" || exit 1
awk -v untracked="$tmp/untracked" -v ASSERT='(^|[^A-Za-z0-9_])(prop_)?assert(_eq|_ne)?!|(^|[^A-Za-z0-9_])assert_(relative|abs_diff)_eq!' '
      function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
      BEGIN { while ((getline l < untracked) > 0) added[trim(l)]++ }
      # Old-side bracket depth from an assertion macro line, through context and removed lines,
      # until it closes: a removed line inside that span counts as an assertion.
      function track(line,   o, c, x, lit) {
        # Char literals, then string literals, are stripped first (a quote char literal must not pair with a real quote): a bracket inside one is not code.
        lit = line; gsub(/\047([^\047\\]|\\.)\047/, "", lit); gsub(/"([^"\\]|\\.)*"/, "", lit)
        x = lit; o = gsub(/[(\[{]/, "", x)
        x = lit; c = gsub(/[)\]}]/, "", x)
        depth += o - c
        if (depth < 0) depth = 0
      }
      function readsname(h, name) {
        return match(reads[h], "(^|[^A-Za-z0-9_])" name "([^A-Za-z0-9_]|$)")
      }
      # True when a `let` right-hand side is only literals: numbers, strings, chars, bool, and
      # arrays or tuples of them, plain or wrapped as the block below says.
      function islit(r,   lead, trail) {
        gsub(/r#"([^"]|"[^#])*"#/, "~", r); gsub(/r"[^"]*"/, "~", r); gsub(/"([^"\\]|\\.)*"/, "~", r)
        gsub(/\047([^\047\\]|\\.)\047/, "~", r)
        # A trailing `// comment` after the `;` (strings are already gone, so a `//` inside one cannot match).
        sub(/;[ \t]*\/\/[^\n]*$/, ";", r)
        sub(/;[ \t\n]*$/, "", r)
        while (match(r, /(^|[^A-Za-z0-9_.])(0[xob][0-9a-fA-F_]+|[0-9][0-9_]*(\.[0-9_]+)?([eE][-+]?[0-9]+)?([iuf](8|16|32|64|128|size))?)/)) {
          lead = substr(r, RSTART, 1); if (lead ~ /[0-9]/) lead = ""
          r = substr(r, 1, RSTART - 1) lead "~" substr(r, RSTART + RLENGTH)
        }
        while (match(r, /(^|[^A-Za-z0-9_])(true|false)([^A-Za-z0-9_]|$)/)) {
          lead = substr(r, RSTART, 1); if (lead ~ /[tf]/) lead = ""
          trail = substr(r, RSTART + RLENGTH - 1, 1); if (trail ~ /[el]/) trail = ""
          r = substr(r, 1, RSTART - 1) lead "~" trail substr(r, RSTART + RLENGTH)
        }
        # Wrappers around literals: `vec![...]`, `&[...]`, `Path::new(...)`, `Path::from(...)` and a CamelCase
        # tuple-struct `Name(...)` become a bare group; `Path::Variant` and a path constant
        # (`tolerance::COINCIDENT`) become a literal. A snake_case call keeps its letters, so the final test
        # rejects it.
        gsub(/vec!/, "", r); gsub(/&/, "", r)
        gsub(/([A-Za-z0-9_]+::)*[A-Z][A-Za-z0-9_]*::(new|from)\(/, "(", r)
        gsub(/([A-Za-z0-9_]+::)*[A-Z][A-Za-z0-9_]*\(/, "(", r)
        gsub(/([A-Za-z0-9_]+::)+[A-Z][A-Za-z0-9_]*/, "~", r)
        return r ~ /^[] \t\n,()+[-]*~[]~ \t\n,()+[-]*$/
      }
      # Old-side `let <name> = <literal>` statements, with continuation lines up to the closing `;`.
      function letscan(body,   x) {
        if (!inlet) {
          if (body !~ /^[ \t]*let[ \t]+(mut[ \t]+)?[A-Za-z_][A-Za-z0-9_]*[ \t]*(:[^=]*)?=[^=>]/) return 0
          x = body; sub(/^[ \t]*let[ \t]+(mut[ \t]+)?/, "", x)
          lname = x; sub(/[^A-Za-z0-9_].*$/, "", lname)
          sub(/^[A-Za-z0-9_]+[ \t]*(:[^=]*)?=/, "", x)
          acc = x; nspan++; inlet = 1
        } else acc = acc "\n" body
        cur = nspan; sname[cur] = lname; shunk[cur] = hunk
        x = acc; gsub(/\047([^\047\\]|\\.)\047/, "", x); gsub(/r#"([^"]|"[^#])*"#/, "", x); gsub(/r"[^"]*"/, "", x); gsub(/"([^"\\]|\\.)*"/, "", x)
        # Strings are gone, so any `//` left starts a comment; a lone `"` in one must not hold the `let` open.
        gsub(/\/\/[^\n]*/, "", x)
        if (x ~ /"/) return cur
        if (x ~ /;/) { inlet = 0; slit[cur] = islit(acc) }
        return cur
      }
      # `---` and `+++` are file headers only between `diff --git` and the first `@@`; after that a
      # removed line that starts with `-- ` also shows as `--- `.
      /^diff --git / { inhdr = 1; next }
      inhdr && /^--- / {
        file = substr($0, 5); sub(/\t$/, "", file); sub(/^a\//, "", file)
        depth = 0; hunk++; inlet = 0
        # A name git still quotes is not parsed: report it rather than let its edits pass.
        if (file ~ /^"/) print file ":1\tunparsable path"
        next
      }
      inhdr && /^\+\+\+ / { next }
      /^@@ / { inhdr = 0; split($2, a, /[-,]/); old = a[2]; depth = 0; hunk++; inlet = 0; next }
      /^\+/ { added[trim(substr($0, 2))]++; next }
      /^[- ]/ {
        body = substr($0, 2); inml = (depth > 0)
        if (depth > 0 || body ~ ASSERT) { track(body); reads[hunk] = reads[hunk] "\n" body }
        sp = letscan(body)
        if ($0 ~ /^-/) { n++; f[n] = file; ln[n] = old; t[n] = trim(body); ml[n] = inml; span[n] = sp }
        old++
      }
      END {
        for (i = 1; i <= n; i++) {
          if (added[t[i]]-- > 0) continue
          tol = (f[i] == "crates/rumi-core/src/tolerance.rs" || f[i] ~ /^crates\/[^\/]+\/tests\/tolerances\.rs$/)
          if (tol && t[i] ~ /(^|[ \t])const[ \t]/) print f[i] ":" ln[i] "\ttolerance"
          else if (f[i] ~ /\.rs$/ && (ml[i] || t[i] ~ ASSERT))
            print f[i] ":" ln[i] "\tassertion"
          else if (f[i] ~ /\.rs$/ && span[i] && slit[span[i]] && readsname(shunk[span[i]], sname[span[i]]))
            print f[i] ":" ln[i] "\texpected value"
        }
      }' "$tmp/diff" > "$tmp/hits-assert" || exit 1
git -c core.quotePath=false diff --name-status --no-renames "$base" -- fixtures > "$tmp/names" || exit 1
awk -F'\t' '$1 ~ /^[MD]/ && $2 !~ /\.md$/ { print $2 ":1\tfixture" }' "$tmp/names" > "$tmp/hits-fixture" || exit 1
# A removed `#[test]` function, by name. git grep exits 1 for "no match" (an empty side) and above 1 on
# error, which fails the gate. --no-recurse-submodules because submodule.recurse=true makes `git grep --untracked` fatal.
testpat='^[[:space:]]*#\[test\]'
rc=0; git grep --no-color -n -A3 -E "$testpat" "$base" -- 'crates/*.rs' > "$tmp/tests-base" || rc=$?
[ "$rc" -le 1 ] || exit 1
rc=0; git grep --no-color --untracked --no-recurse-submodules -n -A3 -E "$testpat" -- 'crates/*.rs' > "$tmp/tests-work" || rc=$?
[ "$rc" -le 1 ] || exit 1
# Lines are `<path>:<n>:<text>` (a match) or `<path>-<n>-<text>` (context), the base side prefixed `<base>:`.
# After a `#[test]` line, attribute, comment and blank lines are skipped and the identifier after `fn` is the name.
awk -v bfile="$tmp/tests-base" -v prefix="$base:" '
      {
        line = $0
        if (line == "--") { want = 0; next }
        if (FILENAME == bfile && index(line, prefix) == 1) line = substr(line, length(prefix) + 1)
        if (!match(line, /\.rs[:-][0-9]+[:-]/)) next
        file = substr(line, 1, RSTART + 2)
        num = substr(line, RSTART + 4, RLENGTH - 5)
        text = substr(line, RSTART + RLENGTH)
        if (substr(line, RSTART + 3, 1) == ":") { want = 1; next }
        if (!want) next
        if (match(text, /^[ \t]*(pub([ \t]*\([^)]*\))?[ \t]+)?((async|const|unsafe)[ \t]+)*(extern([ \t]+"[^"]*")?[ \t]+)?fn[ \t]+[A-Za-z_][A-Za-z0-9_]*/)) {
          name = substr(text, RSTART, RLENGTH); sub(/^.*fn[ \t]+/, "", name)
          want = 0
          if (FILENAME == bfile) { nb++; bname[nb] = name; bwhere[nb] = file ":" num }
          else wcount[name]++
        } else if (text !~ /^[ \t]*(#|\/\/|$)/) want = 0
      }
      END {
        for (i = 1; i <= nb; i++) {
          seen[bname[i]]++
          if (seen[bname[i]] > wcount[bname[i]]) print bwhere[i] "\ttest " bname[i]
        }
      }' "$tmp/tests-base" "$tmp/tests-work" > "$tmp/hits-test" || exit 1
sort -u "$tmp/hits-assert" "$tmp/hits-fixture" "$tmp/hits-test" > "$tmp/hits" || exit 1

[ -s "$tmp/hits" ] || exit 0

while IFS="$(printf '\t')" read -r where kind; do
  case $kind in
    "expected value") what="$kind (a literal an assertion reads) removed" ;;
    *) what="removed $kind" ;;
  esac
  echo "check-immutable: $where $what; needs an ADR and the tests-changed-approved label (ADR-0011)"
done < "$tmp/hits"

pr=$(printf '%s\n' "${GITHUB_REF:-}" | sed -n 's#^refs/pull/\([0-9][0-9]*\)/merge$#\1#p')
if labels=$(CLICOLOR_FORCE=0 NO_COLOR=1 gh pr view ${pr:+"$pr"} --json labels 2>/dev/null) && printf '%s\n' "$labels" | grep -Eq '"name": *"tests-changed-approved"'; then
  echo "check-immutable: tests-changed-approved label present"
  exit 0
fi
exit 1
