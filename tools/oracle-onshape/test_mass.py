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


class TranslationRequest(unittest.TestCase):
    def test_import_does_not_override_the_onshape_format(self):
        # Docs (api-adv/translation, Imports): a recognised file is translated into ONSHAPE format by default;
        # "override the translation to ONSHAPE format by specifying a valid format in formatName". Passing
        # formatName=STEP left the STEP as a BLOB with no Part Studio (CR #1034).
        fields = mass.translation_fields()
        self.assertNotIn("formatName", fields)
        self.assertEqual(fields["storeInDocument"], "true")
        self.assertEqual(fields["flattenAssemblies"], "true")


    def test_material_update_names_the_part_and_property(self):
        body = mass.material_update("JFD", "P1")
        self.assertEqual(body["jsonType"], "metadata-part")
        self.assertEqual(body["partId"], "JFD")
        self.assertEqual(body["properties"][0]["propertyId"], "P1")
        self.assertEqual(body["properties"][0]["value"]["properties"][0]["name"], "DENS")


    def test_body_without_mass_refuses(self):
        parts = [{"partId": "JHD", "name": "bar"}]
        mass.require_mass({"bodies": {"JHD": {"hasMass": True}}}, parts)
        with self.assertRaises(mass.Refusal):
            mass.require_mass({"bodies": {"JHD": {"hasMass": False}}}, parts)

    def test_lone_part_takes_the_lone_product_name(self):
        part = [{"partId": "JFD", "name": "Part 1"}]
        self.assertEqual(mass.name_lone_part(part, {"bar"})[0]["name"], "bar")
        self.assertEqual(mass.name_lone_part(part, {"a", "b"}), part)

    def test_wires_are_not_parts_to_measure(self):
        parts = [{"partId": "A", "bodyType": "wire"}, {"partId": "B", "bodyType": "solid"}]
        self.assertEqual(mass.solid_parts(parts), [parts[1]])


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


class MainArguments(unittest.TestCase):
    def test_any_argument_is_usage_before_any_onshape_call(self):
        import contextlib
        import io
        from unittest import mock

        for argv in (["--help"], ["x"]):
            with (
                mock.patch.object(mass, "run") as run,
                mock.patch.object(mass, "Client") as client,
                mock.patch.object(mass, "load_keys") as keys,
                contextlib.redirect_stderr(io.StringIO()) as err,
            ):
                self.assertEqual(mass.main(argv), 2)
            self.assertIn("usage", err.getvalue())
            for m in (run, client, keys):
                m.assert_not_called()

    def test_no_argument_runs(self):
        import contextlib
        import io
        from unittest import mock

        with (
            mock.patch.object(mass, "run", return_value="comment") as run,
            mock.patch.object(mass, "Client") as client,
            mock.patch.object(mass, "load_keys") as keys,
            contextlib.redirect_stdout(io.StringIO()) as out,
        ):
            self.assertEqual(mass.main([]), 0)
        run.assert_called_once()
        client.assert_not_called()
        keys.assert_not_called()
        self.assertEqual(out.getvalue(), "comment\n")


if __name__ == "__main__":
    unittest.main()
