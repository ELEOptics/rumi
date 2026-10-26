#!/usr/bin/env sh
# oracle: reference tools/render/test_*.py (unittest discover runs the suite's own tests)
set -u
cd "$(dirname "$0")/../.." || exit 2
if ! python3 -I -c 'import pyvista' 2>/dev/null; then
  echo "skip: #1078: setup.sh does not install pyvista"
  exit 77
fi
exec python3 -I -m unittest discover -s tools/render -p 'test_*.py'
