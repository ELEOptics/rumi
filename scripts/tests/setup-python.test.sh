#!/usr/bin/env sh
# oracle: spec tools/corpus/README.md: the full scripts/check.sh needs Python 3.11 or later (`tomllib`), so scripts/setup.sh
# refuses an older one, by its version, before it changes anything. Run on a scratch repo with a python3 that reports the
# version in STUB_PY and otherwise does nothing.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
real=$(command -v python3)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/bin"
# The stub answers `-c` with the real Python, told that it is STUB_PY; `-m venv` makes no venv, so an accepted version
# stops at the next step, which names the venv.
cat > "$tmp/bin/python3" <<'EOF2'
#!/bin/sh
[ "$1" = -I ] && shift
if [ "$1" = -c ]; then
  exec "$REAL_PYTHON" -I -c "import sys; sys.version_info = tuple(int(n) for n in '$STUB_PY'.split('.')); $2"
fi
echo "stub: no venv" >&2
exit 1
EOF2
chmod +x "$tmp/bin/python3"
repo="$tmp/repo"
mkdir -p "$repo/scripts" "$repo/tools/oracle-gmsh"
cp "$here/setup.sh" "$repo/scripts/"
cp "$here/../tools/oracle-gmsh/requirements.txt" "$repo/tools/oracle-gmsh/"
git -C "$repo" init -q
fail=0
run() { # run <version>: sets out and got
  if out=$(cd "$repo" && env PATH="$tmp/bin:/usr/bin:/bin" REAL_PYTHON="$real" STUB_PY="$1" sh scripts/setup.sh 2>&1); then got=0; else got=1; fi
}
want() { # want <name> <pattern>: the run failed and says so
  if [ "$got" = 1 ] && printf '%s\n' "$out" | grep -q "$2"; then echo "ok   $1"; else
    echo "FAIL $1: exit $got, want 1 and output matching '$2':"; printf '%s\n' "$out" | sed 's/^/       /'; fail=1
  fi
}
for v in 3.9.6 3.10.11; do
  run "$v"
  want "Python $v is refused by its version" "python: FAIL (python3 is Python $v, want 3.11 or later"
  if [ -z "$(git -C "$repo" config --local core.hooksPath || true)" ]; then echo "ok   Python $v: nothing was changed"; else
    echo "FAIL Python $v: core.hooksPath was set before the refusal"; fail=1
  fi
done
for v in 3.11.0 3.14.7 3.15.0; do
  run "$v"
  want "Python $v is accepted" "gmsh: FAIL (python3 -m venv"
done

# A Gmsh venv made earlier with an older Python: the scripts run in it, so it is refused too.
mkdir -p "$repo/tools/oracle-gmsh/.venv/bin"
sed 's/\$STUB_PY/3.10.11/' "$tmp/bin/python3" > "$repo/tools/oracle-gmsh/.venv/bin/python3"
chmod +x "$repo/tools/oracle-gmsh/.venv/bin/python3"
run 3.14.7
want "a venv of Python 3.10 is refused" "python: FAIL (tools/oracle-gmsh/.venv/bin/python3 is Python 3.10.11, want 3.11 or later"

# One made with a newer Python is what the scripts run in, so an old python3 on PATH does not matter.
sed 's/\$STUB_PY/3.11.0/' "$tmp/bin/python3" > "$repo/tools/oracle-gmsh/.venv/bin/python3"
run 3.9.6
if printf '%s\n' "$out" | grep -q "python: FAIL"; then
  echo "FAIL a venv of Python 3.11 is refused for the python3 on PATH:"; printf '%s\n' "$out" | sed 's/^/       /'; fail=1
else echo "ok   a venv of Python 3.11 is accepted with an old python3 on PATH"; fi
exit $fail
