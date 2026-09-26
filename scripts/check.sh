#!/usr/bin/env sh
# Everything CI runs, in one place. Green here = green in CI (modulo OS).
# --fast: per work item, only the crates the uncommitted change touches (seconds, not minutes).
#         The orchestrator runs the full gate after each wave (agent_docs/agents/workflow.md).
set -eu
cd "$(dirname "$0")/.."

# ponytail: cargo errors on a workspace with no members; delete this guard with the first crate.
if ! ls crates/*/Cargo.toml >/dev/null 2>&1; then echo "check.sh: no crates yet, nothing to check"; exit 0; fi

if [ "${1:-}" = --fast ]; then
  # What the worker touched: tracked changes plus new files.
  changed=$( { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | sort -u)
  [ -n "$changed" ] || { echo "check.sh --fast: nothing changed"; exit 0; }
  # A workspace-level change can break any crate: fall through to the full gate.
  if ! printf '%s\n' "$changed" | grep -qE '^Cargo\.(toml|lock)$'; then
    pkgs=""
    for c in $(printf '%s\n' "$changed" | sed -n 's#^crates/\([^/]*\)/.*#\1#p' | sort -u); do
      [ -f "crates/$c/Cargo.toml" ] && pkgs="$pkgs -p $c"   # dir name = package name
    done
    [ -n "$pkgs" ] || { echo "check.sh --fast: no crate changed"; exit 0; }
    cargo fmt --check $pkgs
    cargo clippy $pkgs --all-targets -- -D warnings
    cargo test $pkgs
    exit 0
  fi
fi

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
