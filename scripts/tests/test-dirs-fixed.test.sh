#!/usr/bin/env sh
# oracle: spec #370: no test code under crates/ names a test dir with std::process::id().
# Test code = crates/*/tests/**/*.rs, and a src file from its first `#[cfg(test)]` on (the test module comes
# last by convention). Production code may use process::id() (spec E2-04's `<id>.tmp-<pid>-<n>`; CR #2823).
# Own cases first: production passes, a tests/ file and a #[cfg(test)] module fail.
set -u
here=$(cd "$(dirname "$0")/../.." && pwd)

# scan <root>: print `file:line:text` of each test-code process::id(); exit 0 = found, 1 = none, 2 = broke.
scan() {
  out=$(find "$1/crates" -name '*.rs' -exec awk -v root="$1" '
    FNR == 1 { rel = substr(FILENAME, length(root) + 1); t = (rel ~ /^\/crates\/[^\/]+\/tests\//) }
    /#\[cfg\(test\)\]/ { t = 1 }
    t && index($0, "process::id()") { print FILENAME ":" FNR ":" $0; hit = 1 }
    ' {} +) || return 2
  [ -n "$out" ] || return 1
  printf '%s\n' "$out"
}

fx=$(mktemp -d "$here/target/tmp-dirs-case.XXXXXX" 2>/dev/null) || {
  mkdir -p "$here/target" && fx=$(mktemp -d "$here/target/tmp-dirs-case.XXXXXX")
} || { echo "FAIL cannot make fixture dir"; exit 2; }
trap 'rm -rf "$fx"' EXIT
# dash runs the EXIT trap only on a normal exit: INT and TERM exit, which then runs it once.
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir -p "$fx/crates/c/src" "$fx/crates/c/tests"
printf 'fn f() { let _ = std::process::id(); }\n' > "$fx/crates/c/src/lib.rs"
if scan "$fx" >/dev/null; then echo "FAIL lint flags production process::id()"; exit 1; fi
rm "$fx/crates/c/src/lib.rs"
printf 'fn f() { let _ = std::process::id(); }\n' > "$fx/crates/c/tests/t.rs"
if ! scan "$fx" >/dev/null; then echo "FAIL lint misses process::id() in tests/"; exit 1; fi
rm "$fx/crates/c/tests/t.rs"
printf 'fn f() {}\n#[cfg(test)]\nmod t { fn g() { let _ = std::process::id(); } }\n' > "$fx/crates/c/src/lib.rs"
if ! scan "$fx" >/dev/null; then echo "FAIL lint misses process::id() in a #[cfg(test)] module"; exit 1; fi

out=$(scan "$here")
rc=$?
if [ $rc -gt 1 ]; then
  echo "FAIL scan broke (exit $rc)"; exit 2
fi
if [ $rc = 0 ]; then
  echo "FAIL these test code lines name a path with process::id():"
  printf '%s\n' "$out"
  exit 1
fi
echo "ok   no test code under crates/ names a path with process::id()"
