"""Offline tests for mass.py (closed-form, no network, no keys).

oracle: closed-form fixtures/step/bar.geo (bar is 10 x 10 x 100 mm: 10000 mm3, 4200 mm2, centroid (5, 5, 50) mm).
Run: python3 -I -m unittest discover -s tools/oracle-onshape -p 'test_*.py'
"""

import pathlib
import subprocess
import tempfile
import unittest

import mass

# A canned Onshape reply for bar, in SI: [value, lower, upper] per quantity.
PARTS = [{"partId": "JHD", "name": "bar"}]
MASS = {
    "bodies": {
        "JHD": {
            "volume": [1.0e-5, 1.0e-5, 1.0e-5],
            "periphery": [4.2e-3, 4.2e-3, 4.2e-3],
            "centroid": [0.005, 0.005, 0.05, 0.005, 0.005, 0.05, 0.005, 0.005, 0.05],
        }
    }
}


class Dotenv(unittest.TestCase):
    def test_parse(self):
        text = "# c\n\nONSHAPE_ACCESS_KEY=abc\nexport ONSHAPE_SECRET_KEY='s=1'\nbad line\n"
        self.assertEqual(
            mass.parse_dotenv(text), {"ONSHAPE_ACCESS_KEY": "abc", "ONSHAPE_SECRET_KEY": "s=1"}
        )

    def test_environment_wins_over_file(self):
        with tempfile.TemporaryDirectory() as d:
            pathlib.Path(d, ".env").write_text("ONSHAPE_ACCESS_KEY=file\nONSHAPE_SECRET_KEY=file2\n")
            keys = mass.load_keys({"ONSHAPE_ACCESS_KEY": "env"}, d)
        self.assertEqual(keys, {"ONSHAPE_ACCESS_KEY": "env", "ONSHAPE_SECRET_KEY": "file2"})

    def test_missing_key_refuses(self):
        with tempfile.TemporaryDirectory() as d, self.assertRaises(mass.Refusal):
            mass.load_keys({}, d)


class IgnoreCheck(unittest.TestCase):
    def test_refuses_when_env_not_ignored(self):
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["git", "init", "-q", d], check=True)
            with self.assertRaises(mass.Refusal):
                mass.require_env_ignored(d)
            pathlib.Path(d, ".gitignore").write_text(".env\n")
            mass.require_env_ignored(d)


class Conversion(unittest.TestCase):
    def test_bar_in_mm(self):
        products = mass.step_products("#7 = PRODUCT('bar',\n  'bar','',(#8));")
        (rec,) = mass.part_records(PARTS, MASS, products)
        self.assertEqual(rec["name"], "bar")
        self.assertAlmostEqual(rec["volume_mm3"], 10000.0, delta=1e-6)
        self.assertAlmostEqual(rec["area_mm2"], 4200.0, delta=1e-6)
        for g, w in zip(rec["centroid_mm"], (5.0, 5.0, 50.0)):
            self.assertAlmostEqual(g, w, delta=1e-9)
        mass.check_closed_form("bar", [rec])

    def test_wrong_centroid_layout_is_refused_by_bar(self):
        body = dict(MASS["bodies"]["JHD"], centroid=[0.005, 0.005, 0.005, 0.005, 0.005, 0.005, 0.05, 0.05, 0.05])
        (rec,) = mass.part_records(PARTS, {"bodies": {"JHD": body}}, {"bar"})
        with self.assertRaises(mass.Refusal):
            mass.check_closed_form("bar", [rec])

    def test_imported_part_studio_found_without_result_element_ids(self):
        before = [{"id": "E0", "elementType": "PARTSTUDIO"}]
        after = before + [{"id": "E1", "elementType": "PARTSTUDIO"}, {"id": "E2", "elementType": "BLOB"}]
        self.assertEqual(mass.new_part_studios(before, after), ["E1"])

    def test_unknown_part_name_refuses(self):
        with self.assertRaises(mass.Refusal):
            mass.part_records(PARTS, MASS, {"other"})

    def test_closed_form_miss_refuses(self):
        rec = {"name": "bar", "volume_mm3": 10001.0, "area_mm2": 4200.0, "centroid_mm": [5.0, 5.0, 50.0]}
        with self.assertRaises(mass.Refusal):
            mass.check_closed_form("bar", [rec])


if __name__ == "__main__":
    unittest.main()
