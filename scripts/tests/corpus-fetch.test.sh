#!/usr/bin/env sh
# oracle: fixture the manifest's checksum (tools/corpus/test_fetch.py builds a local archive)
set -u
cd "$(dirname "$0")/../.." || exit 2
exec python3 -I -m unittest discover -s tools/corpus -p 'test_fetch.py'
