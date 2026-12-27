#!/usr/bin/env sh
# One-command bootstrap of a rumi clone: installs everything the full scripts/check.sh needs (CR #1028).
# Idempotent: a step already done is skipped. A failed step stops the script, named, with a non-zero exit.
# Summary: one line per step, `ok` (was in place), `done` (set up now) or `FAIL`.
# Needs python3 (3.11 or later: tools/corpus/fetch.py reads TOML), cargo, git, and either Homebrew (for micromamba and uv) or those two on the PATH, as on Linux
# (CONTRIBUTING.md lists the libraries that Gmsh needs there). Usage: scripts/setup.sh (no arguments).
# Afterwards, every shell that runs the tests still needs the Gmsh venv first on PATH (tools/oracle-gmsh/README.md).
set -eu
[ $# -eq 0 ] || { echo "usage: scripts/setup.sh (no arguments)" >&2; exit 2; }
cd "$(dirname "$0")/.."

# Pins. The gmsh pin is read from requirements.txt; change the others with their crates (tools/oracle-*/README.md).
CCX_VERSION=2.23
CARGO_DENY_VERSION=0.20.2
GMSH_VERSION=$(sed -n 's/^gmsh==//p' tools/oracle-gmsh/requirements.txt)

summary=""
note() { summary="$summary  $1: $2
"; }
die() {
  note "$1" "FAIL ($2)"
  printf 'setup.sh: %s: %s\nsetup.sh: summary\n%s' "$1" "$2" "$summary" >&2
  exit 1
}

# Python: refused by its version before anything is changed. The Gmsh venv keeps the Python it was made with, and the scripts
# run in it. A python3 that gives no answer is left to the Gmsh step, which names it.
venv=tools/oracle-gmsh/.venv
old_python() { # old_python <python3>: "old <version>" for one under 3.11, else nothing
  "$1" -I -c 'import sys
v = sys.version_info[:3]
print("old %d.%d.%d" % v if v < (3, 11) else "")' 2>/dev/null || true
}
old=$(old_python python3)
case $old in "old "*) die python "python3 is Python ${old#old }, want 3.11 or later: put a newer one first on PATH" ;; esac
if [ -x "$venv/bin/python3" ]; then
  old=$(old_python "$venv/bin/python3")
  case $old in
    "old "*) die python "$venv/bin/python3 is Python ${old#old }, want 3.11 or later: remove $venv and run this again" ;;
  esac
fi

# Git hooks (pre-commit runs the tests-touched check).
if [ "$(git config core.hooksPath || true)" = .githooks ]; then
  note hooks ok
else
  git config core.hooksPath .githooks || die hooks "git config core.hooksPath failed"
  note hooks done
fi

# Gmsh: the venv rumi-mesh-gmsh's tests run under.
gmsh_version() { "$venv/bin/python3" -I -c 'import gmsh; print(gmsh.__version__)' 2>/dev/null || true; }
if [ "$(gmsh_version)" = "$GMSH_VERSION" ]; then
  note gmsh ok
else
  [ -x "$venv/bin/python3" ] || python3 -m venv "$venv" || die gmsh "python3 -m venv $venv failed"
  "$venv/bin/pip" install -r tools/oracle-gmsh/requirements.txt || die gmsh "pip install failed"
  got=$(gmsh_version)
  [ "$got" = "$GMSH_VERSION" ] || die gmsh "import gmsh reports '$got', want $GMSH_VERSION"
  note gmsh "done ($GMSH_VERSION)"
fi

# CalculiX: the conda-forge build rumi-ccx runs.
ccx=tools/oracle-calculix/.conda/bin/ccx
ccx_ok() { [ -x "$ccx" ] && "$ccx" -v 2>/dev/null | grep -q "Version $CCX_VERSION\$"; }
if ccx_ok; then
  note calculix ok
else
  command -v micromamba >/dev/null || brew install micromamba || die calculix "brew install micromamba failed"
  micromamba create -y -p tools/oracle-calculix/.conda -c conda-forge "calculix=$CCX_VERSION" \
    || die calculix "micromamba create failed"
  ccx_ok || die calculix "$ccx -v does not say Version $CCX_VERSION"
  note calculix "done ($CCX_VERSION)"
fi

# cargo-deny: the license gate.
deny_ok() { [ "$(cargo deny --version 2>/dev/null || true)" = "cargo-deny $CARGO_DENY_VERSION" ]; }
if deny_ok; then
  note cargo-deny ok
else
  cargo install cargo-deny --locked --version "$CARGO_DENY_VERSION" || die cargo-deny "cargo install failed"
  deny_ok || die cargo-deny "cargo deny --version is not $CARGO_DENY_VERSION"
  note cargo-deny "done ($CARGO_DENY_VERSION)"
fi

# uv: the docs site build (uvx zensical).
if command -v uv >/dev/null; then
  note uv ok
else
  brew install uv || die uv "brew install uv failed"
  command -v uv >/dev/null || die uv "uv not on PATH after brew install"
  note uv done
fi

# .env holds secrets: never tracked, owner-only. Checked, never changed.
if [ ! -e .env ]; then
  note env "ok (no .env)"
else
  git check-ignore -q .env || die env ".env is not git-ignored, or is tracked"
  mode=$(stat -c %a .env 2>/dev/null || stat -f %Lp .env)   # Linux first: its `stat -f` prints something else
  [ "$mode" = 600 ] || die env ".env mode is $mode, want 600 (chmod 600 .env)"
  note env ok
fi

printf 'setup.sh: summary\n%ssetup.sh: all done\n' "$summary"
