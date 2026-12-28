#!/usr/bin/env sh
# Everything CI runs, in one place. Green here = green in CI (modulo OS).
# --fast: per work item and before a push that runs no gate of its own (the user's widened fast gate, 2026-12-09):
#         the change is the uncommitted one and the commits not yet on the upstream (or on origin's default
#         branch, before a first push); scripts/fast-plan.sh picks the touched crates, their reverse
#         dependents and the crates naming a changed fixtures folder (fmt, clippy, test), and the touched crates'
#         docs (warnings denied); a root manifest, the toolchain, cargo's config or a gate script tests the whole
#         workspace (and the script tests). The immutable-test check above runs on every gate.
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
# The clone's Gmsh venv (tools/oracle-gmsh/.venv/bin), when it exists, goes first on PATH, so no caller has to export it.
set -eu
cd "$(dirname "$0")/.."
v=$PWD/tools/oracle-gmsh/.venv/bin
[ ! -d "$v" ] || export PATH="$v:$PATH"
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
  # The change: tracked changes, new files and the commits not yet on the upstream, or on origin's default branch
  # before a first push (the base docs-only.sh picks). A rename counts under both paths.
  up=$(git rev-parse -q --verify '@{u}' 2>/dev/null) ||
    up=$(git rev-parse -q --verify "$(git symbolic-ref -q --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/main)" 2>/dev/null) ||
    up=
  changed=$( {
    git diff --no-renames --name-only HEAD
    git ls-files --others --exclude-standard
    [ -z "$up" ] || git diff --no-renames --name-only "$(git merge-base "$up" HEAD)" HEAD
  } | sort -u)
  [ -n "$changed" ] || { echo "check.sh --fast: nothing changed"; exit 0; }
  # Which crates, whether the whole workspace, which docs (scripts/fast-plan.sh; tested by its script test).
  plan=$(printf '%s\n' "$changed" | sh scripts/fast-plan.sh)
  [ -n "$plan" ] || { echo "check.sh --fast: no crate changed"; exit 0; }
  echo "check.sh --fast: $(printf '%s\n' "$plan" | tr '\n' ';')"
  if printf '%s\n' "$plan" | grep -qx workspace; then
    ! printf '%s\n' "$plan" | grep -qx scripts || sh scripts/test-scripts.sh
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
    exit 0
  fi
  tests=$(printf '%s\n' "$plan" | sed -n 's/^test //p' | sed 's/\([^ ]*\)/-p \1/g')
  docs=$(printf '%s\n' "$plan" | sed -n 's/^doc //p' | sed 's/\([^ ]*\)/-p \1/g')
  if [ -n "$tests" ]; then
    cargo fmt --check $tests
    cargo clippy $tests --all-targets -- -D warnings
    cargo test $tests
  fi
  [ -z "$docs" ] || RUSTDOCFLAGS="-D warnings" cargo doc --no-deps $docs
  exit 0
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
