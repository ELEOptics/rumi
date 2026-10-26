#!/usr/bin/env sh
# oracle: reference tools/oracle-onshape/test_*.py (unittest discover runs the suite's own tests)
set -u
cd "$(dirname "$0")/../.." || exit 2
exec python3 -I -m unittest discover -s tools/oracle-onshape -p 'test_*.py'
