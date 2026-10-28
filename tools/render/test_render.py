"""Tests for render.py --field: run it on a one-tet legacy VTK with two point fields.

oracle: property a field present in the VTK renders to a PNG file; an absent one exits naming it.
Run: tools/render/.venv/bin/python -m unittest tools/render/test_render.py
"""

import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import numpy as np
import pyvista as pv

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
VECTORS u_err_mm double
0 0 0
-3 0 4
0 -1 0
1 -2 2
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


class VectorClimTest(unittest.TestCase):
    """oracle: closed-form the colour limits of a 3-component field are 0 to max |v| (5 here), as pyvista
    colours by magnitude; the min and max over components (-3 to 4) would show negative values."""

    def test_vector_field_clim_is_magnitude(self):
        sys.path.insert(0, str(RENDER.parent))
        sys.dont_write_bytecode = True  # keeps the render import from writing bytecode
        import render as render_mod

        with tempfile.TemporaryDirectory() as d:
            vtk = pathlib.Path(d) / "result.vtk"
            vtk.write_text(VTK)
            png = pathlib.Path(d) / "u.png"
            seen = {}
            real = pv.Plotter.add_mesh

            def add_mesh(self, mesh, *a, **kw):
                if "clim" in kw:
                    seen["clim"] = kw["clim"]
                return real(self, mesh, *a, **kw)

            argv = ["render.py", str(vtk), str(png), "--field", "u_err_mm"]
            with mock.patch.object(sys, "argv", argv), mock.patch.object(pv.Plotter, "add_mesh", add_mesh):
                render_mod.main()
        np.testing.assert_allclose(seen["clim"], [0.0, 5.0])


# Two triangles (VTK cell type 5) with integer cell data `face` 0 and 1, and no point data.
TRI_VTK = """# vtk DataFile Version 3.0
two tris
ASCII
DATASET UNSTRUCTURED_GRID
POINTS 4 double
0 0 0
1 0 0
1 1 0
0 1 0
CELLS 2 8
3 0 1 2
3 0 2 3
CELL_TYPES 2
5
5
CELL_DATA 2
SCALARS face int 1
LOOKUP_TABLE default
0 1
"""


class CellTest(unittest.TestCase):
    """oracle: property --cell face colours each cell by its `face` value, so two cells with two face
    values give two distinct fill colours in the image (a flat-coloured mesh would give one)."""

    def test_cell_data_renders_two_colours(self):
        with tempfile.TemporaryDirectory() as d:
            vtk = pathlib.Path(d) / "surf.vtk"
            vtk.write_text(TRI_VTK)
            png = pathlib.Path(d) / "surf.png"
            r = subprocess.run(
                [sys.executable, str(RENDER), str(vtk), "--cell", "face", str(png)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(r.returncode, 0, r.stderr)
            img = pv.read(png).point_data.active_scalars
            # Count colours covering a real share of the image: background and the two fills.
            colours, counts = np.unique(img.reshape(-1, img.shape[-1]), axis=0, return_counts=True)
            big = colours[counts > 0.02 * counts.sum()]
            self.assertGreaterEqual(len(big), 3, f"background plus two fills expected, got {len(big)}")

    def test_missing_cell_field_exits_naming_it(self):
        with tempfile.TemporaryDirectory() as d:
            vtk = pathlib.Path(d) / "surf.vtk"
            vtk.write_text(TRI_VTK)
            png = pathlib.Path(d) / "none.png"
            r = subprocess.run(
                [sys.executable, str(RENDER), str(vtk), "--cell", "nope", str(png)],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("no nope cell data", r.stderr)


if __name__ == "__main__":
    unittest.main()
