//! The settings of the tools' requests (spec E8-01; the user's "any parameter should be able to be set by the user" and
//! "Approve all groups", 2026-12-26): one left out keeps the run, one given is in the run and reaches the mesh, and one for the other
//! mesher or out of its range is `invalid_request` by its name.
//!
//! oracle: property spec E2-04 (the same inputs give the same run id); spec E8-01 for the fields, the ranges and the error kinds

use std::path::{Path, PathBuf};

use rumi_mcp::{ToolOutput, call};
use serde_json::{Value, json};

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

fn step(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

/// `base` with the fields of `more`.
fn with(base: &Value, more: &Value) -> Value {
    let mut all = base.clone();
    for (k, v) in more.as_object().expect("an object") {
        all[k] = v.clone();
    }
    all
}

fn made(tool: &str, request: &Value, runs: &Path) -> ToolOutput {
    call(tool, &request.to_string(), runs).unwrap_or_else(|e| panic!("{request}: {e:?}"))
}

/// The `params.json` of a run.
fn params(run: &str, runs: &Path) -> Value {
    let bytes = std::fs::read(runs.join(run).join("params.json")).expect("params.json");
    serde_json::from_slice(&bytes).expect("JSON")
}

/// Given a bar by each mesher; when a setting is given; then the run is another than without it and its `params.json` holds the
/// value given, whose name none of the default's has.
#[test]
fn a_setting_given_is_a_run_of_its_own() {
    let runs = fresh("mcp_settings_own_run");
    let base = json!({"step_path": step("bar.step"), "size_mm": 5.0, "order": "linear"});
    for (mesher, settings) in [
        (
            "inhouse",
            vec![
                (json!({"import_tolerance_mm": 0.002}), json!(0.002)),
                (json!({"min_angle_deg": 25}), json!(25.0)),
                (json!({"surface_angle_rad": 0.2}), json!(0.2)),
                (json!({"growth": 0.5}), json!(0.5)),
                (json!({"thin_walls": false}), json!(false)),
                (
                    json!({"thin_walls": {"size_per_thickness": 2.0}}),
                    json!({"size_per_thickness": 2.0, "thinnest_per_size": 0.1 / 3.0}),
                ),
            ],
        ),
        (
            "gmsh",
            vec![
                (json!({"elements_per_turn": 12}), json!(12)),
                (json!({"min_size_mm": 1.5}), json!(1.5)),
            ],
        ),
    ] {
        let base = with(&base, &json!({"mesher": mesher}));
        let default = made("mesh", &base, &runs).run_id;
        let without = params(&default, &runs);
        for (setting, written) in settings {
            let name = setting.as_object().unwrap().keys().next().unwrap().clone();
            let run = made("mesh", &with(&base, &setting), &runs).run_id;
            assert_ne!(run, default, "{setting}");
            assert_eq!(params(&run, &runs)[&name], written, "{setting}");
            // An in-house run has always held these two.
            if name != "min_angle_deg" && name != "import_tolerance_mm" {
                assert!(without.get(&name).is_none(), "{name}: {without}");
            }
        }
    }
}

/// Given a bar by Gmsh with `elements_per_turn` and no `min_size_mm`; when it is meshed; then its `params.json` holds a hundredth of
/// `size_mm`, it is the run that gives that value, and a value of the caller's own is kept.
/// oracle: spec E8-01, Request fields, `min_size_mm`
#[test]
fn elements_per_turn_brings_a_smallest_size() {
    let runs = fresh("mcp_settings_smallest");
    let base = json!({"step_path": step("bar.step"), "size_mm": 5.0, "order": "linear", "mesher": "gmsh", "elements_per_turn": 12});
    let left_out = made("mesh", &base, &runs).run_id;
    assert_eq!(params(&left_out, &runs)["min_size_mm"], 0.05);
    let given = |mm: f64| made("mesh", &with(&base, &json!({"min_size_mm": mm})), &runs).run_id;
    assert_eq!(given(0.05), left_out);
    assert_eq!(params(&given(0.01), &runs)["min_size_mm"], 0.01);
}

/// Given a bar whose worst angle is over 15 and under 60 degrees; when `mesh` is asked to warn under 60; then it does, naming 60, and
/// the run is the default's; given the 0.3 mm sheet, whose mesh is warned of; when the angle is 0; then no angle is warned of.
/// oracle: closed-form a mesh of a box has a dihedral angle under 60 degrees, since equilateral tets do not fill space
#[test]
fn the_warning_s_angle_is_the_caller_s() {
    let runs = fresh("mcp_settings_warn_angle");
    let angle = |out: &ToolOutput| {
        (out.result["warnings"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .find(|w| w.contains("worst angle"))
            .map(str::to_string)
    };
    for mesher in ["inhouse", "gmsh"] {
        let bar = json!({"step_path": step("bar.step"), "size_mm": 5.0, "order": "linear", "mesher": mesher});
        let plain = made("mesh", &bar, &runs);
        assert_eq!(angle(&plain), None, "{mesher}");
        let asked = made("mesh", &with(&bar, &json!({"warn_angle_deg": 60})), &runs);
        let text = angle(&asked).expect("a warning");
        assert!(text.contains("under 60 ("), "{text}");
        assert_eq!(asked.run_id, plain.run_id);
        assert_eq!(asked.result["hit"], true);

        let sheet = json!({"step_path": step("thin/sheet.step"), "size_mm": 30.0, "order": "linear", "mesher": mesher});
        assert!(angle(&made("mesh", &sheet, &runs)).is_some(), "{mesher}");
        let off = made("mesh", &with(&sheet, &json!({"warn_angle_deg": 0})), &runs);
        assert_eq!(angle(&off), None, "{mesher}");
    }
}

/// Given a setting for the other mesher, or out of its range; when `mesh` is called; then it is `invalid_request`, its text names the
/// setting, and nothing is made.
#[test]
fn a_bad_setting_is_an_invalid_request_by_name() {
    let runs = fresh("mcp_settings_refused");
    let cases = [
        ("gmsh", "import_tolerance_mm", json!(0.002)),
        ("gmsh", "min_angle_deg", json!(25)),
        ("gmsh", "surface_angle_rad", json!(0.2)),
        ("gmsh", "growth", json!(0.5)),
        ("gmsh", "thin_walls", json!(false)),
        ("inhouse", "elements_per_turn", json!(12)),
        ("inhouse", "min_size_mm", json!(1.0)),
        ("gmsh", "warn_angle_deg", json!(-1)),
        ("inhouse", "warn_angle_deg", json!(70.5)),
        ("inhouse", "import_tolerance_mm", json!(0)),
        // Under what the reader takes, and over the default chord at 5 mm, 0.01.
        ("inhouse", "import_tolerance_mm", json!(1e-10)),
        ("inhouse", "import_tolerance_mm", json!(0.0101)),
        ("inhouse", "min_angle_deg", json!(0)),
        ("inhouse", "min_angle_deg", json!(31)),
        ("inhouse", "surface_angle_rad", json!(0)),
        ("inhouse", "surface_angle_rad", json!(1.6)),
        ("inhouse", "growth", json!(-0.1)),
        ("inhouse", "thin_walls", json!(true)),
        (
            "inhouse",
            "thin_walls",
            json!({"size_per_thickness": 4.0, "thinnest_per_size": 0.3}),
        ),
        // The default thinnest_per_size, 1/30, is over 1/40.
        ("inhouse", "thin_walls", json!({"size_per_thickness": 40.0})),
        ("gmsh", "elements_per_turn", json!(2)),
        ("gmsh", "elements_per_turn", json!(-1)),
        ("gmsh", "elements_per_turn", json!(2.5)),
        ("gmsh", "elements_per_turn", json!(1e10)),
        ("inhouse", "thin_walls", json!({"size_per_thicknes": 4.0})),
        ("inhouse", "thin_walls", json!("off")),
        ("gmsh", "min_size_mm", json!(5.5)),
    ];
    for (mesher, name, value) in cases {
        let request = json!({"step_path": step("bar.step"), "size_mm": 5.0, "order": "linear", "mesher": mesher, name: value});
        let e = call("mesh", &request.to_string(), &runs).expect_err(name);
        assert_eq!(e.kind, "invalid_request", "{request}: {}", e.detail);
        assert!(e.detail.contains(name), "{request}: {}", e.detail);
    }
    // The limit a refusal gives is in range when it is sent back.
    let walls = |m: Value| json!({"step_path": step("bar.step"), "size_mm": 5.0, "order": "linear", "mesher": "inhouse", "thin_walls": {"size_per_thickness": 11, "thinnest_per_size": m}});
    let e = call("mesh", &walls(json!(0.5)).to_string(), &runs).expect_err("over 1/11");
    let limit = e
        .detail
        .split_once("size_per_thickness (")
        .expect("the limit")
        .1;
    let limit = serde_json::from_str(limit.split_once(')').unwrap().0).unwrap();
    made("mesh", &walls(limit), &fresh("mcp_settings_limit"));
    let gap = json!({"step_path": step("bar.step"), "size_mm": 5.0, "order": "linear", "mesher": "gmsh", "import_tolerance_mm": 0.002});
    let e = call("mesh", &gap.to_string(), &runs).expect_err("the in-house mesher's");
    assert!(e.detail.contains("boolean_tolerance_mm"), "{}", e.detail);
    let parts = json!({
        "parts": [{"kind": "spacer", "name": "s", "inner_radius_mm": 5.0, "outer_radius_mm": 8.0, "length_mm": 4.0}],
        "size_mm": 2.0, "order": "linear", "mesher": "inhouse", "import_tolerance_mm": 0.002
    });
    let e = call("mesh", &parts.to_string(), &runs).expect_err("parts are not read");
    assert!(e.detail.contains("import_tolerance_mm"), "{}", e.detail);
    assert!(!runs.exists(), "a refused request makes no run");
}

/// Given a bar at the default chord, at a chord of its own and with one face at a finer one; when `import_tolerance_mm` is the smallest
/// of the request's chords, or its own default of 0.001 under a chord finer than that; then the bar is meshed, with no
/// gap told of at a chord of the request, and in the run without the field at its default; and when it is over both,
/// it is refused by name, with the chord it may be.
/// oracle: property over the chord a point the reader takes for one on its face would be told of as a gap in the file (spec E8-01)
#[test]
fn the_import_tolerance_is_at_most_the_chord() {
    let runs = fresh("mcp_settings_import_limit");
    let base = json!({"step_path": step("bar.step"), "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let by_tag = json!({"chord_mm": 0.05, "chord_by_tag": [{"tag": "brep:0", "chord_mm": 0.004}]});
    for (chords, most) in [
        (json!({}), 0.01),
        (json!({"size_mm": 20.0}), 0.02),
        // 0.001 x 12.2 is a little under 0.0122 as a float.
        (json!({"size_mm": 12.2}), 0.0122),
        (json!({"chord_mm": 0.05}), 0.05),
        (by_tag, 0.004),
        (json!({"chord_mm": 0.0005}), 0.001),
    ] {
        let at = |mm: f64| with(&with(&base, &chords), &json!({"import_tolerance_mm": mm}));
        let run = made("mesh", &at(most), &runs);
        if most == 0.001 {
            assert_eq!(
                run.run_id,
                made("mesh", &with(&base, &chords), &runs).run_id
            );
        } else {
            assert!(
                run.result.get("warnings").is_none(),
                "{chords}: {:?}",
                run.result
            );
        }
        let e = call("mesh", &at(most * 1.01).to_string(), &runs).expect_err("over the chord");
        assert_eq!(e.kind, "invalid_request", "{chords}: {}", e.detail);
        assert!(
            e.detail.contains("import_tolerance_mm"),
            "{chords}: {}",
            e.detail
        );
        assert!(
            e.detail.contains(&format!("to {most} mm, ")),
            "{chords}: {}",
            e.detail
        );
    }
}

/// Given `thermal_steady` with a setting in its `mesh`, by each mesher; when it runs; then the mesh it stands on is the run the
/// `mesh` tool makes with that setting; and `warn_angle_deg`, which would say nothing there, is refused.
#[test]
fn a_thermal_run_s_mesh_takes_the_settings() {
    let runs = fresh("mcp_settings_thermal");
    for (mesher, region, setting) in [
        ("gmsh", "gmsh:1", json!({"elements_per_turn": 12})),
        ("inhouse", "bar", json!({"growth": 0.5})),
    ] {
        let base = json!({"step_path": step("bar.step"), "size_mm": 10.0, "order": "linear", "mesher": mesher});
        let mesh = with(&base, &setting);
        let meshed = made("mesh", &mesh, &runs);
        let region = meshed.result["regions"][0].as_str().unwrap_or(region);
        let request = |mesh: &Value| {
            json!({
                "mesh": mesh,
                "fixed": [
                    {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
                    {"axis": "z", "at_mm": 100.0, "t_k": 400.0}
                ],
                "conductivity_w_per_m_k": {region: 1.0}
            })
        };
        let thermal = made("thermal_steady", &request(&mesh), &runs).run_id;
        let manifest: Value = serde_json::from_slice(
            &std::fs::read(runs.join(&thermal).join("manifest.json")).expect("a manifest"),
        )
        .expect("JSON");
        assert_eq!(manifest["upstream"], json!([meshed.run_id]), "{mesher}");
        assert_ne!(
            made("thermal_steady", &request(&base), &runs).run_id,
            thermal
        );

        let warned = request(&with(&base, &json!({"warn_angle_deg": 20})));
        let e = call("thermal_steady", &warned.to_string(), &runs).expect_err("no warnings there");
        assert_eq!(e.kind, "invalid_request");
        assert!(e.detail.contains("warn_angle_deg"), "{}", e.detail);
    }
}

/// Given the bar held at a point 0.25 mm from its corner node; when `modal` and `structural_static` run with `within_mm` 0.5; then
/// each result names the mount, the node and the 0.25 mm; with the point on the node and no `within_mm` the result has no `mounts`.
/// With 0.125 it is `bad_mount` naming the nearest node, and with 0 `invalid_request`.
/// oracle: closed-form the distance from (0, 0, -0.25) to the corner (0, 0, 0)
#[test]
fn a_mount_near_a_node_names_it() {
    let runs = fresh("mcp_settings_within");
    let mesh = json!({"step_path": step("bar.step"), "size_mm": 10.0, "order": "linear"});
    let mesh_run = made("mesh", &mesh, &runs).run_id;
    let thermal = json!({
        "mesh": mesh,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 100.0, "t_k": 300.0}
        ],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let thermal_run = made("thermal_steady", &thermal, &runs).run_id;
    let rollers = json!([
        {"axis": "z", "at_mm": 0.0, "fix": "y"},
        {"axis": "z", "at_mm": 0.0, "fix": "z"}
    ]);
    let modal = json!({
        "mesh_run_id": mesh_run,
        "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33}},
        "density_kg_per_m3": {"gmsh:1": 2700.0},
        "rollers": rollers.clone(),
        "modes": 1
    });
    let fixed = json!({
        "thermal_run_id": thermal_run,
        "t_ref_k": 293.15,
        "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "rollers": rollers
    });
    // Two points along y hold x, so the bar cannot turn about z.
    let held = |z: f64, within: Value| {
        let mut first = json!({"at_mm": [0.0, 0.0, z], "u_mm": [0.0, null, null]});
        if !within.is_null() {
            first["within_mm"] = within;
        }
        json!({"mounts": [first, {"at_mm": [0.0, 10.0, 0.0], "u_mm": [0.0, null, null]}]})
    };
    for (tool, request) in [("modal", modal), ("structural_static", fixed)] {
        let plain = made(tool, &with(&request, &held(0.0, Value::Null)), &runs);
        assert!(plain.result.get("mounts").is_none(), "{tool}");
        let near = made(tool, &with(&request, &held(-0.25, json!(0.5))), &runs);
        let mounts = near.result["mounts"].as_array().expect("mounts");
        assert_eq!(mounts.len(), 1, "{tool}: {mounts:?}");
        assert_eq!(mounts[0]["mount"], 0);
        assert_eq!(mounts[0]["node_mm"], json!([0.0, 0.0, 0.0]));
        assert_eq!(mounts[0]["distance_mm"], 0.25);
        assert!(mounts[0]["node"].is_u64(), "{mounts:?}");

        let far = with(&request, &held(-0.25, json!(0.125)));
        let e = call(tool, &far.to_string(), &runs).expect_err("no node there");
        assert_eq!(e.kind, "bad_mount", "{}", e.detail);
        assert!(e.detail.contains("nearest node"), "{}", e.detail);
        let zero = with(&request, &held(0.0, json!(0)));
        let e = call(tool, &zero.to_string(), &runs).expect_err("zero");
        assert_eq!(e.kind, "invalid_request", "{}", e.detail);
        assert!(e.detail.contains("within_mm"), "{}", e.detail);
    }
}
