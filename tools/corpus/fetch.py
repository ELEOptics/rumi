#!/usr/bin/env python3
"""Fetch the corpus archives named in fixtures/corpus.toml into fixtures/fetched/<name>/ (ADR-0034).

Standard library only. For each source: download to a temp file, check its size and sha256, check the sha256 of
every listed file inside the zip, and only then write those files (flat, by basename) to <dest>/<name>/.
It does not record oracles. Prints `<name>: <n> bytes, sha256 ok, <k> files, <k> sha256 ok`.
Options: --manifest <toml> (default fixtures/corpus.toml), --dest <dir> (default fixtures/fetched).
Any other argument is refused. Run: python3 tools/corpus/fetch.py
"""

import hashlib
import io
import pathlib
import sys
import tempfile
import urllib.request
import zipfile

if sys.version_info < (3, 11):
    sys.exit("fetch.py needs Python 3.11 or later (tomllib)")
import tomllib  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]


def fail(msg):
    sys.exit(f"fetch.py: {msg}")


def parse(argv):
    opts = {"--manifest": ROOT / "fixtures" / "corpus.toml", "--dest": ROOT / "fixtures" / "fetched"}
    it = iter(argv)
    for arg in it:
        if arg not in opts:
            fail(f"unknown argument {arg}")
        try:
            opts[arg] = pathlib.Path(next(it))
        except StopIteration:
            fail(f"{arg} needs a value")
    return opts["--manifest"], opts["--dest"]


def fetch(name, src, dest):
    with tempfile.NamedTemporaryFile() as tmp:
        # nist.gov answers 403 to urllib's default User-Agent.
        req = urllib.request.Request(src["url"], headers={"User-Agent": "rumi-corpus-fetch"})
        with urllib.request.urlopen(req) as r:
            while chunk := r.read(1 << 20):
                tmp.write(chunk)
        tmp.flush()
        data = pathlib.Path(tmp.name).read_bytes()
    if len(data) != src["size"]:
        fail(f"{name}: size {len(data)}, expected {src['size']}")
    if hashlib.sha256(data).hexdigest() != src["sha256"]:
        fail(f"{name}: archive sha256 mismatch")
    out = {}
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        for f in src["files"]:
            body = z.read(f["path"])
            if hashlib.sha256(body).hexdigest() != f["sha256"]:
                fail(f"{name}: sha256 mismatch for {f['path']}")
            base = pathlib.PurePosixPath(f["path"]).name
            if base in out:
                fail(f"{name}: two files named {base}")
            out[base] = body
    target = dest / name
    target.mkdir(parents=True, exist_ok=True)
    for base, body in out.items():
        (target / base).write_bytes(body)
    print(f"{name}: {len(data)} bytes, sha256 ok, {len(out)} files, {len(out)} sha256 ok")


def main(argv):
    manifest, dest = parse(argv)
    with open(manifest, "rb") as f:
        sources = tomllib.load(f)
    for name, src in sources.items():
        fetch(name, src, dest)


if __name__ == "__main__":
    main(sys.argv[1:])
