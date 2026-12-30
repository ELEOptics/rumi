#!/usr/bin/env sh
# oracle: user CR #1028 (accepted): scripts/setup.sh bootstraps a clone in one idempotent command. Run on a scratch repo with
# stub python3, brew, micromamba, cargo and ccx: a fresh run calls each installer once and sets the hooks path; a
# second run calls none; a wrong gmsh or ccx version, a tracked .env or a .env not mode 600 exits non-zero naming
# its step; the summary names every step.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
STUB_LOG="$tmp/log" STUB_STATE="$tmp/state" STUB_LATE="$tmp/late"
export STUB_LOG STUB_STATE STUB_LATE
mkdir -p "$tmp/bin" "$STUB_STATE" "$STUB_LATE"
# Only stubs and the system dirs: no real brew, micromamba, uv or cargo.
stub_path="$tmp/bin:$STUB_LATE:/usr/bin:/bin"

cat > "$tmp/bin/python3" <<'EOF'
#!/bin/sh
[ "$1 $2" = "-m venv" ] || { echo "stub python3: unexpected $*" >&2; exit 2; }
echo "python3 -m venv" >> "$STUB_LOG"
mkdir -p "$3/bin"
printf '#!/bin/sh\necho "pip $*" >> "$STUB_LOG"\ntouch "$(dirname "$0")/../gmsh-installed"\n' > "$3/bin/pip"
printf '#!/bin/sh\n[ -f "$(dirname "$0")/../gmsh-installed" ] || { echo "ModuleNotFoundError: gmsh" >&2; exit 1; }\necho "${GMSH_V:-4.15.2}"\n' > "$3/bin/python3"
chmod +x "$3/bin/pip" "$3/bin/python3"
EOF
cat > "$tmp/bin/brew" <<'EOF'
#!/bin/sh
[ "$1" = install ] || { echo "stub brew: unexpected $*" >&2; exit 2; }
echo "brew install $2" >> "$STUB_LOG"
cp "$STUB_STATE/$2.stub" "$STUB_LATE/$2"
chmod +x "$STUB_LATE/$2"
EOF
cat > "$STUB_STATE/micromamba.stub" <<'EOF'
#!/bin/sh
[ "$1" = create ] || { echo "stub micromamba: unexpected $*" >&2; exit 2; }
echo "micromamba $*" >> "$STUB_LOG"
while [ $# -gt 0 ]; do [ "$1" = -p ] && prefix=$2; shift; done
mkdir -p "$prefix/bin"
printf '#!/bin/sh\nprintf "\\nThis is Version %%s\\n\\n" "${CCX_V:-2.23}"\n' > "$prefix/bin/ccx"
chmod +x "$prefix/bin/ccx"
EOF
printf '#!/bin/sh\necho "uv 0.0.0"\n' > "$STUB_STATE/uv.stub"
cat > "$tmp/bin/cargo" <<'EOF'
#!/bin/sh
case "$1 $2" in
  "deny --version") [ -f "$STUB_STATE/deny" ] || { echo "error: no such command: deny" >&2; exit 101; }
                    echo "cargo-deny 0.20.2" ;;
  "install cargo-deny") echo "cargo $*" >> "$STUB_LOG"; touch "$STUB_STATE/deny" ;;
  *) echo "stub cargo: unexpected $*" >&2; exit 2 ;;
esac
EOF
chmod +x "$tmp/bin/"*

repo="$tmp/repo"
mkdir -p "$repo/scripts" "$repo/tools/oracle-gmsh" "$repo/tools/oracle-calculix"
cp "$here/setup.sh" "$repo/scripts/" 2>/dev/null || { echo "FAIL scripts/setup.sh does not exist"; exit 1; }
cp "$here/../tools/oracle-gmsh/requirements.txt" "$repo/tools/oracle-gmsh/"
printf '.env\n' > "$repo/.gitignore"
git -C "$repo" init -q

setup() { (cd "$repo" && env PATH="$stub_path" "$@" sh scripts/setup.sh 2>&1); }
fail=0
check() { # check <name> <want exit: 0|1> <grep pattern in output>
  if [ "$got" = "$2" ] && printf '%s\n' "$out" | grep -q "$3"; then
    echo "ok   $1"
  else
    echo "FAIL $1: exit $got (want $2, output matching '$3'):"; printf '%s\n' "$out" | sed 's/^/       /'; fail=1
  fi
}
count() { grep -c "$1" "$STUB_LOG" 2>/dev/null || true; }

# A fresh clone: every installer runs once.
if out=$(setup); then got=0; else got=1; fi
check "fresh run succeeds" 0 'setup.sh: all done'
for step in "python3 -m venv" "pip install -r" "brew install micromamba" "micromamba create" \
            "cargo install cargo-deny" "brew install uv"; do
  n=$(count "$step")
  if [ "$n" = 1 ]; then echo "ok   fresh run: $step once"; else echo "FAIL fresh run: $step ran $n times (want 1)"; fail=1; fi
done
if [ "$(git -C "$repo" config core.hooksPath)" = .githooks ]; then
  echo "ok   fresh run sets core.hooksPath"
else
  echo "FAIL fresh run left core.hooksPath unset"; fail=1
fi
for step in hooks gmsh calculix cargo-deny uv env; do
  if printf '%s\n' "$out" | grep -q "^  $step: "; then echo "ok   summary names $step"; else echo "FAIL summary lacks $step"; fail=1; fi
done

# A second run: nothing to install.
: > "$STUB_LOG"
if out=$(setup); then got=0; else got=1; fi
check "second run succeeds" 0 'setup.sh: all done'
if [ -s "$STUB_LOG" ]; then echo "FAIL second run installed:"; sed 's/^/       /' "$STUB_LOG"; fail=1; else echo "ok   second run installs nothing"; fi

# Wrong versions fail loudly, naming the step.
if out=$(setup GMSH_V=4.14.0); then got=0; else got=1; fi
check "wrong gmsh version fails" 1 'gmsh: FAIL'
if out=$(setup CCX_V=2.22); then got=0; else got=1; fi
check "wrong ccx version fails" 1 'calculix: FAIL'

# .env: ignored and 600 passes; 644 or tracked fails.
printf 'K=v\n' > "$repo/.env"
chmod 600 "$repo/.env"
if out=$(setup); then got=0; else got=1; fi
check ".env ignored, mode 600 passes" 0 'setup.sh: all done'
chmod 644 "$repo/.env"
if out=$(setup); then got=0; else got=1; fi
check ".env mode 644 fails" 1 'env: FAIL'
chmod 600 "$repo/.env"
git -C "$repo" add -f .env
if out=$(setup); then got=0; else got=1; fi
check "tracked .env fails" 1 'env: FAIL'
exit $fail
