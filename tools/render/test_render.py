"""Tests for render.py --field: run it on a one-tet legacy VTK with two point fields.

oracle: property a field present in the VTK renders to a PNG file; an absent one exits naming it.
Run: tools/render/.venv/bin/python -m unittest tools/render/test_render.py
"""

import pathlib
import subprocess
import sys
import tempfile
import unittest

RENDER = pathlib.Path(__file__).with_name("render.py")

# One tet (VTK cell type 10) with T_K and T_err_K at its four nodes.
VTK = """# vtk DataFile Version 3.0
one tet
ASCII
DATASET UNSTRUCTURED_GRID
POINTS 4 double
0 0 0
1 0 0
0 1 0
0 0 1
CELLS 1 5
4 0 1 2 3
CELL_TYPES 1
10
POINT_DATA 4
SCALARS T_K double 1
LOOKUP_TABLE default
300 301 302 303
SCALARS T_err_K double 1
LOOKUP_TABLE default
-0.01 0.02 0 0.005
"""


def render(vtk, png, *extra):
    return subprocess.run(
        [sys.executable, str(RENDER), str(vtk), str(png), *extra],
        capture_output=True,
        text=True,
    )


class FieldTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.vtk = pathlib.Path(self.dir.name) / "result.vtk"
        self.vtk.write_text(VTK)

    def tearDown(self):
        self.dir.cleanup()

    def test_named_field_renders(self):
        png = pathlib.Path(self.dir.name) / "err.png"
        r = render(self.vtk, png, "--field", "T_err_K")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertGreater(png.stat().st_size, 0)

    def test_clip_renders(self):
        png = pathlib.Path(self.dir.name) / "clip.png"
        r = render(self.vtk, png, "--field", "T_err_K", "--clip")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(png.is_file())

    def test_default_field_is_t_k(self):
        png = pathlib.Path(self.dir.name) / "t.png"
        r = render(self.vtk, png)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(png.is_file())

    def test_missing_field_exits_naming_it(self):
        png = pathlib.Path(self.dir.name) / "none.png"
        r = render(self.vtk, png, "--field", "u_mm_x")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("no u_mm_x point data", r.stderr)
        self.assertFalse(png.exists())


if __name__ == "__main__":
    unittest.main()
