"""Tests for fetch.py: a local file:// zip, no network.

oracle: fixture the manifest's checksum (this test builds a two-file archive and hashes it with hashlib).
Run: python3 -I -m unittest discover -s tools/corpus -p 'test_fetch.py'
"""

import hashlib
import pathlib
import runpy
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
import zipfile

FETCH = pathlib.Path(__file__).with_name("fetch.py")
FILES = {"pkg/a.stp": b"ISO-10303-21;\nA\n", "pkg/sub/b.stp": b"ISO-10303-21;\nBB\n"}


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Fetch(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.tmp = pathlib.Path(self._tmp.name)
        self.zip = self.tmp / "src.zip"
        with zipfile.ZipFile(self.zip, "w") as z:
            for name, data in FILES.items():
                z.writestr(name, data)
        self.dest = self.tmp / "out"

    def run_fetch(self, *, archive_sha=None, file_shas=None, extra=()):
        data = self.zip.read_bytes()
        file_shas = file_shas or {n: sha(d) for n, d in FILES.items()}
        rows = "".join(f'[[nist.files]]\npath = "{n}"\nsha256 = "{h}"\n' for n, h in file_shas.items())
        manifest = self.tmp / "corpus.toml"
        manifest.write_text(
            f'[nist]\nurl = "{self.zip.as_uri()}"\nsize = {len(data)}\n'
            f'sha256 = "{archive_sha or sha(data)}"\nlicence = "test"\n{rows}'
        )
        return subprocess.run(
            [sys.executable, "-I", str(FETCH), "--manifest", str(manifest), "--dest", str(self.dest), *extra],
            capture_output=True,
            text=True,
        )

    def test_good_archive_is_extracted_and_reported(self):
        r = self.run_fetch()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout.strip(), f"nist: {self.zip.stat().st_size} bytes, sha256 ok, 2 files, 2 sha256 ok")
        self.assertEqual((self.dest / "nist" / "a.stp").read_bytes(), FILES["pkg/a.stp"])
        self.assertEqual((self.dest / "nist" / "b.stp").read_bytes(), FILES["pkg/sub/b.stp"])

    def test_wrong_archive_sha_is_refused(self):
        r = self.run_fetch(archive_sha="0" * 64)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("sha256", r.stderr)
        self.assertFalse((self.dest / "nist").exists())

    def test_wrong_file_sha_is_refused(self):
        bad = {n: sha(d) for n, d in FILES.items()}
        bad["pkg/a.stp"] = "0" * 64
        r = self.run_fetch(file_shas=bad)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("pkg/a.stp", r.stderr)

    def test_unknown_argument_is_refused(self):
        r = self.run_fetch(extra=("--record",))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("--record", r.stderr)
        self.assertFalse((self.dest / "nist").exists())


class PythonGuard(unittest.TestCase):
    def test_old_python_exits_with_one_line(self):
        with unittest.mock.patch.object(sys, "version_info", (3, 10)):
            with self.assertRaises(SystemExit) as cm:
                runpy.run_path(str(FETCH))
        self.assertEqual(cm.exception.code, "fetch.py needs Python 3.11 or later (tomllib)")


if __name__ == "__main__":
    unittest.main()
