#!/usr/bin/env sh
# Everything CI runs, in one place. Green here = green in CI (modulo OS).
# --fast: per work item, only the crates the uncommitted change touches (seconds, not minutes),
#         and the script tests when scripts/ changed.
#         The orchestrator runs the full gate after each wave (agent_docs/agents/workflow.md).
# The full gate also runs the release-only brep_hook test (release_build_skips_the_checker),
#         which a debug `cargo test --workspace` compiles out.
# The full gate also type-checks the whole workspace in release (cargo check --release), which catches
#         release-only compile errors outside rumi-validate's dependency tree (#2264).
# The full gate builds the docs site (zensical.toml): needs network on a cold uvx cache.
# Docs-only: with no argument, when scripts/docs-only.sh says the commits not yet on the upstream change only
#         docs (a clean tree, every differing file matching DOCS_RE in scripts/workflow.env), the gate stops after
#         the checks above the cargo steps and the site build. A pushed head has nothing outgoing and runs in full.
# --full: everything, whatever the diff.
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
  '' | --fast | --full) ;;
  *) echo "usage: scripts/check.sh [--fast | --full]" >&2; exit 2 ;;
esac
site() { [ ! -f zensical.toml ] || uvx zensical@0.0.67 build --strict; }

# Every #[ignore] states why and names its issue: #[ignore = "#<issue>: why"] (ADR-0011).
bare=$(grep -rn --include='*.rs' '#\[ignore' crates | grep -vE '#\[ignore = "#[0-9]+: [^"]+"\]' || true)
[ -z "$bare" ] || { printf 'check.sh: #[ignore] without "#<issue>: why" (ADR-0011):\n%s\n' "$bare"; exit 1; }
# Exact predicates: no raw orientation sign tests, no `robust` outside rumi-predicates (ADR-0007).
sh scripts/lint-predicates.sh
# Tests are immutable: no removed assertion, tolerance or fixture without the approved label (ADR-0011).
sh scripts/check-immutable.sh
# No GPL-family dependency (deny.toml allow-list; clean room, ADR-0002).
cargo deny check licenses

if [ "${1:-}" = --fast ]; then
  # What the worker touched: tracked changes plus new files.
  changed=$( { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | sort -u)
  [ -n "$changed" ] || { echo "check.sh --fast: nothing changed"; exit 0; }
  # A change under scripts/ can break a gate script: run their tests.
  ! printf '%s\n' "$changed" | grep -q '^scripts/' || sh scripts/test-scripts.sh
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

if [ -z "${1:-}" ] && why=$(sh scripts/docs-only.sh); then
  echo "check.sh: $why: the site build only (--full runs everything)"
  site
  exit 0
fi

sh scripts/test-scripts.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --release --workspace --all-targets
cargo test --workspace
cargo test --release -p rumi-validate --test brep_hook
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
site
