"""Offline tests for tess.py (canned replies, no network, no keys).

oracle: closed-form a sphere of radius 10 mm about the origin (fixtures/step/sphere.py), and the Onshape
REST docs for the request fields (spec E4-05, "Onshape tolerance mapping").
Run: python3 -I -m unittest discover -s tools/oracle-onshape -p 'test_*.py'
"""

import math
import pathlib
import subprocess
import sys
import unittest
import urllib.parse

import tess

PARTS = [{"partId": "JHD", "name": "bar"}]
PRODUCTS = {"bar"}


def facet(*pts_mm):
    """A BTExportTessellatedFacesFacet: `vertices` are BTVector3d {x, y, z} in m."""
    return {"vertices": [{"x": p[0] / 1000.0, "y": p[1] / 1000.0, "z": p[2] / 1000.0} for p in pts_mm]}


def sphere_body(radius_mm, scale=1.0):
    """An octahedron inscribed in a sphere of `radius_mm` (vertices scaled by `scale` to put them off-surface)."""
    r = radius_mm * scale
    px, nx, py, ny, pz, nz = (r, 0, 0), (-r, 0, 0), (0, r, 0), (0, -r, 0), (0, 0, r), (0, 0, -r)
    tris = [(px, py, pz), (py, nx, pz), (nx, ny, pz), (ny, px, pz), (py, px, nz), (nx, py, nz), (ny, nx, nz), (px, ny, nz)]
    body = {"id": "JHD", "bodyType": "SOLID", "faces": [{"id": "F1", "facets": [facet(*t) for t in tris]}]}
    return {"bodies": [body]}


class Request(unittest.TestCase):
    def test_fields(self):
        path = tess.tessellation_path("D", "W", "E", 0.01, 0.3)
        base, query = path.split("?")
        self.assertEqual(base, "/api/v9/partstudios/d/D/w/W/e/E/tessellatedfaces")
        q = urllib.parse.parse_qs(query)
        self.assertEqual(set(q), {"chordTolerance", "angleTolerance"})  # maxFacetWidth unset
        self.assertAlmostEqual(float(q["chordTolerance"][0]), 1e-5)  # mm to m
        self.assertEqual(float(q["angleTolerance"][0]), 0.3)

    def test_golden_tolerances_follow_rumi_core(self):
        self.assertEqual(tess.golden_tolerances(), (0.01, 0.3))

    def test_coincident_mm_follows_rumi_core(self):
        self.assertEqual(tess.coincident_mm(), 1e-6)


class FakeClient:
    def __init__(self, keys):
        pass

    def json(self, *args, **kwargs):
        raise AssertionError("no Onshape call may be made")

    def call(self, *args, **kwargs):
        raise AssertionError("no Onshape call may be made")


class RunWithoutSphere(unittest.TestCase):
    def test_refused_when_no_sphere_fixture(self):
        import tempfile
        from unittest import mock

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "fixtures" / "step").mkdir(parents=True)
            (root / "fixtures" / "step" / "bar.step").write_text("")
            tol = root / "crates" / "rumi-core" / "src"
            tol.mkdir(parents=True)
            (tol / "tolerance.rs").write_text((tess.ROOT / "crates/rumi-core/src/tolerance.rs").read_text())
            with mock.patch.object(tess.mass, "require_env_ignored"), mock.patch.object(
                tess.mass, "load_keys", return_value={}
            ), mock.patch.object(tess.mass, "Client", FakeClient):
                with self.assertRaisesRegex(tess.Refusal, "sphere"):
                    tess.run(environ={}, root=root)
            self.assertEqual(list((root / "fixtures" / "step").glob("*.tess.json")), [])


class RecordingClient:
    """Counts constructions and calls; the real mass.Client is never built (this clone's .env holds live keys)."""

    made = 0
    calls = 0

    def __init__(self, keys):
        RecordingClient.made += 1

    def json(self, *args, **kwargs):
        RecordingClient.calls += 1
        raise AssertionError("no Onshape call may be made")

    call = json


class Cli(unittest.TestCase):
    def setUp(self):
        from unittest import mock

        RecordingClient.made = RecordingClient.calls = 0
        for target, kw in (
            ("require_env_ignored", {}),
            ("load_keys", {"return_value": {}}),
            ("Client", {"new": RecordingClient}),
        ):
            p = mock.patch.object(tess.mass, target, **kw)
            p.start()
            self.addCleanup(p.stop)

    def assert_no_client(self):
        self.assertEqual((RecordingClient.made, RecordingClient.calls), (0, 0))

    def test_help_exits_2_without_a_call(self):
        self.assertEqual(tess.main(["--help"]), 2)
        self.assert_no_client()

    def test_unknown_argument_exits_2_without_a_call(self):
        for argv in (["--bogus"], ["x"], ["--out"], ["--out", "a", "b"]):
            self.assertEqual(tess.main(argv), 2, argv)
        self.assert_no_client()

    def test_parse_out_default_and_given(self):
        self.assertEqual(tess.parse_args([]), None)
        self.assertEqual(tess.parse_args(["--out", "d"]), pathlib.Path("d"))

    def test_existing_target_refused_before_any_call(self):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "fixtures" / "step").mkdir(parents=True)
            (root / "fixtures" / "step" / "sphere.step").write_text("")
            (root / "crates" / "rumi-core" / "src").mkdir(parents=True)
            (root / "crates" / "rumi-core" / "src" / "tolerance.rs").write_text(
                (tess.ROOT / "crates/rumi-core/src/tolerance.rs").read_text()
            )
            out = root / "out"
            out.mkdir()
            (out / "sphere.tess.json").write_text("{}")
            with self.assertRaisesRegex(tess.Refusal, "sphere.tess.json"):
                tess.run(environ={}, root=root, out=out)
            self.assert_no_client()

    def test_out_naming_a_file_refused_before_any_call(self):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "fixtures" / "step").mkdir(parents=True)
            (root / "fixtures" / "step" / "sphere.step").write_text("")
            (root / "crates" / "rumi-core" / "src").mkdir(parents=True)
            (root / "crates" / "rumi-core" / "src" / "tolerance.rs").write_text(
                (tess.ROOT / "crates/rumi-core/src/tolerance.rs").read_text()
            )
            out = root / "out.json"
            out.write_text("")
            with self.assertRaisesRegex(tess.Refusal, "not a directory"):
                tess.run(environ={}, root=root, out=out)
            self.assert_no_client()

    def refused_out(self, make_out):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "fixtures" / "step").mkdir(parents=True)
            (root / "fixtures" / "step" / "sphere.step").write_text("")
            (root / "crates" / "rumi-core" / "src").mkdir(parents=True)
            (root / "crates" / "rumi-core" / "src" / "tolerance.rs").write_text(
                (tess.ROOT / "crates/rumi-core/src/tolerance.rs").read_text()
            )
            out = make_out(root)
            with self.assertRaises(tess.Refusal):
                tess.run(environ={}, root=root, out=out)
            self.assert_no_client()

    def test_out_under_a_file_refused_before_any_call(self):
        def make(root):
            (root / "some.json").write_text("")
            return root / "some.json" / "sub"

        self.refused_out(make)

    def test_out_dangling_symlink_refused_before_any_call(self):
        def make(root):
            (root / "dangling").symlink_to(root / "missing")
            return root / "dangling"

        self.refused_out(make)


class Convert(unittest.TestCase):
    def test_m_to_mm_and_vertex_merge(self):
        bodies = {"bodies": [
            {
                "id": "JHD",
                "bodyType": "SOLID",
                "faces": [
                    {
                        "id": "F1",
                        "facets": [facet((0, 0, 0), (10, 0, 0), (0, 10, 0)), facet((10, 0, 0), (10, 10, 0), (0, 10, 0))],
                    }
                ],
            },
            {"id": "JHD2", "bodyType": "WIRE", "faces": []},
        ]}
        (rec,) = tess.part_tessellations(bodies, PARTS, PRODUCTS)
        self.assertEqual(rec["name"], "bar")
        self.assertEqual(len(rec["vertices"]), 4)
        self.assertEqual(rec["triangles"], [[0, 1, 2], [1, 3, 2]])
        self.assertEqual(rec["face_ids"], ["F1", "F1"])
        self.assertAlmostEqual(rec["vertices"][1][0], 10.0)

    def test_microversion(self):
        self.assertEqual(tess.microversion({"microversionId": "abc123", "bodies": {}}), "abc123")
        with self.assertRaises(tess.Refusal):
            tess.microversion({"bodies": {}})

    def test_facet_without_vertices_refused(self):
        body = {"bodies": [{"id": "JHD", "faces": [{"id": "F", "facets": [{"indices": [0, 1, 2]}]}]}]}
        with self.assertRaises(tess.Refusal):
            tess.part_tessellations(body, PARTS, PRODUCTS)

    def test_bare_list_reply_refused(self):
        with self.assertRaises(tess.Refusal):
            tess.part_tessellations(sphere_body(10)["bodies"], PARTS, PRODUCTS)

    def test_reply_without_bodies_refused(self):
        with self.assertRaises(tess.Refusal):
            tess.part_tessellations({}, PARTS, PRODUCTS)

    def test_non_product_name_refused(self):
        with self.assertRaises(tess.Refusal):
            tess.part_tessellations(sphere_body(10), [{"partId": "JHD", "name": "x"}, {"partId": "B", "name": "y"}], {"z"})


class Sphere(unittest.TestCase):
    def records(self, **kw):
        return tess.part_tessellations(sphere_body(10.0, **kw), [{"partId": "JHD", "name": "sphere"}], {"sphere"})

    def test_off_radius_refused(self):
        with self.assertRaisesRegex(tess.Refusal, "off r = 10"):
            tess.check_sphere(self.records(scale=1.01), 0.01)

    def test_coarse_facets_refused_on_sag(self):
        # The octahedron is on r = 10 mm but its sag is 10 - 10 / sqrt(3) mm, far over 1.5 x 0.01 mm.
        with self.assertRaisesRegex(tess.Refusal, "sag"):
            tess.check_sphere(self.records(), 0.01)

    def test_fine_enough_passes(self):
        # Same octahedron against a chord that admits its sag.
        tess.check_sphere(self.records(), 10.0 - 10.0 / math.sqrt(3.0))


class Isolated(unittest.TestCase):
    def test_top_level_imports_under_dash_I(self):
        """The documented `python3 -I` command gets past `import mass`; runs the top level only, never main()."""
        path = pathlib.Path(__file__).resolve().with_name("tess.py")
        code = f"import runpy; runpy.run_path({str(path)!r}, run_name='tess_import')"
        run = subprocess.run([sys.executable, "-I", "-c", code], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stderr)


if __name__ == "__main__":
    unittest.main()
