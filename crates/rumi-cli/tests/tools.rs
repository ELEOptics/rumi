//! E8-01 (#574) tool table: a request JSON gives the run id of the direct core call.
//! oracle: property same inputs give the same run id (ADR-0010 content hash)

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mcp::{call, tools};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount, RunId, StaticInput, run_static};
use rumi_thermal::run_steady_meshed;

fn bar() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step")
}

/// Given `bar.step`, a `mesh` request and a `thermal_steady` request (both ends fixed, k = 1 on `gmsh:1`);
/// when `call` runs each; then each run id is the one the direct core call gives, and the tool table names
/// both tools with an object schema.
#[test]
fn requests_match_core_calls() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("requests_match_core_calls");
    let _ = std::fs::remove_dir_all(&runs);
    let step = bar();
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let mesh_json = serde_json::json!({
        "step_path": step, "size_mm": 5.0, "order": "linear"
    });

    let out = call("mesh", &mesh_json.to_string(), &runs).expect("mesh call");
    let (direct, _) = mesh_step_spec(&step, &spec, &runs).expect("direct mesh");
    assert_eq!(out.run_id, direct.id.as_str());
    assert_eq!(out.result["run_id"], direct.id.as_str());
    assert!(out.result["nodes"].as_u64().unwrap() > 0);
    assert!(out.result["tets"].as_u64().unwrap() > 0);
    assert_eq!(out.result["regions"], serde_json::json!(["gmsh:1"]));
    assert_eq!(out.result["faces"].as_array().unwrap().len(), 6);

    let thermal_json = serde_json::json!({
        "mesh": mesh_json,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 100.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let out = call("thermal_steady", &thermal_json.to_string(), &runs).expect("thermal call");
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let direct = run_steady_meshed(
        &step,
        &spec,
        &[
            (plane(0.0), Temperature::new(300.0)),
            (plane(100.0), Temperature::new(400.0)),
        ],
        &[],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        &runs,
    )
    .expect("direct thermal");
    assert_eq!(out.run_id, direct.as_str());

    let names: Vec<_> = tools().iter().map(|t| t.name).collect();
    assert!(
        names.contains(&"mesh") && names.contains(&"thermal_steady"),
        "{names:?}"
    );
    for t in tools() {
        assert_eq!(t.input_schema["type"], "object", "{}", t.name);
    }
}

/// Given the thermal run of `bar.step` held at 350 K and a `structural_static` request with rollers on three
/// planes, a point mount, a material, a body force and `nodal_stress`; when `call` runs it; then the run id
/// is the one `run_static` with default options gives for the same inputs, and the nodal stress file exists.
#[test]
fn structural_request_matches_core_call() {
    let runs =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("structural_request_matches_core_call");
    let _ = std::fs::remove_dir_all(&runs);
    let step = bar();
    let thermal_json = serde_json::json!({
        "mesh": {"step_path": step, "size_mm": 5.0, "order": "linear"},
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 350.0},
            {"axis": "z", "at_mm": 100.0, "t_k": 350.0}
        ],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let thermal = call("thermal_steady", &thermal_json.to_string(), &runs).expect("thermal call");

    let request = serde_json::json!({
        "thermal_run_id": thermal.run_id,
        "t_ref_k": 293.15,
        "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "body_force_n_per_m3": [0.0, 0.0, -26487.0],
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "z"},
            {"axis": "x", "at_mm": 0.0, "fix": "x"},
            {"axis": "y", "at_mm": 0.0, "fix": "y"}
        ],
        "mounts": [{"at_mm": [10.0, 0.0, 0.0], "u_mm": [0.0, null, null]}],
        "nodal_stress": true
    });
    let out = call("structural_static", &request.to_string(), &runs).expect("structural call");

    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };
    let materials = BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(69e9),
            nu: Ratio::new(0.33),
            alpha: Cte::new(2.3e-5),
        },
    )]);
    let thermal_id: RunId = serde_json::from_value(thermal.run_id.clone().into()).unwrap();
    let direct = run_static(
        &thermal_id,
        &StaticInput {
            t_ref: Temperature::new(293.15),
            materials: &materials,
            body_force: [
                BodyForce::new(0.0),
                BodyForce::new(0.0),
                BodyForce::new(-26487.0),
            ],
            rollers: &[
                (plane(Axis::Z, 0.0), Axis::Z),
                (plane(Axis::X, 0.0), Axis::X),
                (plane(Axis::Y, 0.0), Axis::Y),
            ],
            mounts: &[Mount::Point {
                at: Point3 {
                    x: Length::new(10.0),
                    y: Length::new(0.0),
                    z: Length::new(0.0),
                },
                u: [Some(Length::new(0.0)), None, None],
            }],
            nodal_stress: true,
        },
        &rumi_structural::StaticOptions::default(),
        &runs,
    )
    .expect("direct structural");
    assert_eq!(out.run_id, direct.as_str());
    assert_eq!(out.result["run_id"], direct.as_str());
    assert!(
        runs.join(direct.as_str())
            .join("stress_nodal.json")
            .exists()
    );
    assert!(tools().iter().any(|t| t.name == "structural_static"));

    let missing = serde_json::json!({
        "thermal_run_id": "0".repeat(64), "t_ref_k": 293.15, "materials": {}, "rollers": []
    });
    let err = call("structural_static", &missing.to_string(), &runs).expect_err("no such run");
    assert_eq!(err.kind, "run_not_found");
}

/// Given a `thermal_steady` request with no `fixed` faces and no convection; when `call` runs it; then the
/// singular conduction solve is `solve_failed`, not `internal` (spec E8-01 Error kinds, CR #592).
/// oracle: spec E8-01 Error kinds: solve_failed is a singular or non-finite solve
#[test]
fn singular_thermal_is_solve_failed() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("singular_thermal_is_solve_failed");
    let _ = std::fs::remove_dir_all(&runs);
    let request = serde_json::json!({
        "mesh": {"step_path": bar(), "size_mm": 5.0, "order": "linear"},
        "fixed": [],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let err = call("thermal_steady", &request.to_string(), &runs).expect_err("singular");
    assert_eq!(err.kind, "solve_failed", "{}", err.detail);
    assert!(err.detail.contains("conduction solve"), "{}", err.detail);
}

/// Given a `mesh`, a `thermal_steady` and a `thermal_transient` request, each sound but for a mesh without an
/// `order`, and a `mesh` request whose `order` is null; when `call` runs each; then each is `invalid_request`, the
/// message names the field and both of its values, and no run is written.
/// oracle: spec E8-01 `order` is required (ADR-0097)
#[test]
fn an_omitted_order_is_an_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("an_omitted_order");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh = serde_json::json!({"step_path": bar(), "size_mm": 5.0});
    let steady = serde_json::json!({
        "mesh": mesh,
        "fixed": [{"axis": "z", "at_mm": 0.0, "t_k": 393.15}],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let transient = serde_json::json!({
        "mesh": mesh,
        "fixed": [{"axis": "z", "at_mm": 0.0, "t_k": 393.15}],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0},
        "density_kg_per_m3": {"gmsh:1": 2700.0},
        "specific_heat_j_per_kg_k": {"gmsh:1": 900.0},
        "t0_k": 293.15, "dt_s": 1.0, "output_times_s": [1.0]
    });
    let null = serde_json::json!({"step_path": bar(), "size_mm": 5.0, "order": null});
    for (tool, request) in [
        ("mesh", &mesh),
        ("thermal_steady", &steady),
        ("thermal_transient", &transient),
        ("mesh", &null),
    ] {
        let err = call(tool, &request.to_string(), &runs).expect_err(tool);
        assert_eq!(err.kind, "invalid_request", "{tool}: {}", err.detail);
        for name in ["`order`", "`linear`", "`quadratic`"] {
            assert!(err.detail.contains(name), "{tool}: {}", err.detail);
        }
    }
    assert!(!runs.exists(), "a refused request wrote a run");
}

/// Given the tool table; when the JSON Schemas of the three tools that take a mesh request are read; then each lists
/// `order` among that request's required fields, so a client sees it before its first call.
/// oracle: spec E8-01 `order` is required (ADR-0097)
#[test]
fn the_schemas_require_an_order() {
    for (tool, required) in [
        ("mesh", "/required"),
        ("thermal_steady", "/$defs/MeshRequest/required"),
        ("thermal_transient", "/$defs/MeshRequest/required"),
    ] {
        let table = tools();
        let schema = &table
            .iter()
            .find(|t| t.name == tool)
            .expect(tool)
            .input_schema;
        let fields = schema.pointer(required).and_then(|r| r.as_array());
        assert!(
            fields.is_some_and(|f| f.contains(&serde_json::json!("order"))),
            "{tool}: {fields:?}"
        );
    }
}

/// Given a `mesh` request whose `size_mm` overflows to infinity (`1e999`); when `call` runs it; then the
/// parser refuses it as `invalid_request` before any meshing, so no finite check is needed (#606).
/// oracle: spec serde_json refuses numbers out of f64 range while parsing
#[test]
fn overflowing_number_is_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("overflowing_number");
    let _ = std::fs::remove_dir_all(&runs);
    let request = r#"{"step_path": "x.step", "size_mm": 1e999, "order": "linear"}"#;
    let err = call("mesh", request, &runs).expect_err("overflow");
    assert_eq!(err.kind, "invalid_request", "{}", err.detail);
}

/// Given a `mesh` request whose `step_path` is a directory; when `call` runs it; then it is
/// `step_not_found`, not an `io` error from the gmsh run (spec E8-01: does not exist or cannot be read; #596).
/// oracle: spec E8-01 step_not_found covers a STEP that does not exist or cannot be read
#[test]
fn step_path_directory_is_step_not_found() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("step_path_directory");
    let _ = std::fs::remove_dir_all(&runs);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let request = serde_json::json!({"step_path": dir, "size_mm": 5.0, "order": "linear"});
    let err = call("mesh", &request.to_string(), &runs).expect_err("directory");
    assert_eq!(err.kind, "step_not_found", "{}", err.detail);
}

/// Given a `structural_static` request whose `thermal_run_id` is 64 uppercase hex digits; when `call` runs it;
/// then it is `invalid_request`, so case-insensitive filesystems cannot mint a second run id (#597, ADR-0010).
/// oracle: spec E8-01 run ids are lowercase hex
#[test]
fn uppercase_run_id_is_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("uppercase_run_id");
    let _ = std::fs::remove_dir_all(&runs);
    let request = serde_json::json!({
        "thermal_run_id": "A".repeat(64), "t_ref_k": 293.15, "materials": {}, "rollers": []
    });
    let err = call("structural_static", &request.to_string(), &runs).expect_err("uppercase");
    assert_eq!(err.kind, "invalid_request", "{}", err.detail);
}

/// Given a `mesh` request whose `step_path` is a regular file with mode 000; when `call` runs it; then it is
/// `step_not_found`, not an `io` error from the gmsh run (spec E8-01: cannot be read; #609).
/// oracle: spec E8-01 step_not_found covers a STEP that does not exist or cannot be read
#[cfg(unix)]
#[test]
fn unreadable_step_is_step_not_found() {
    use std::os::unix::fs::PermissionsExt;

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("unreadable_step");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let step = dir.join("locked.step");
    // An earlier run leaves the file at mode 000: it cannot be written, but it can be removed.
    let _ = std::fs::remove_file(&step);
    std::fs::write(&step, b"ISO-10303-21;").expect("write step");
    std::fs::set_permissions(&step, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");
    // Root opens a mode-000 file, so the branch cannot be reached: skip the assertion then.
    let readable = std::fs::File::open(&step).is_ok();
    let request = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear"});
    let result = call("mesh", &request.to_string(), &dir.join("runs"));
    if readable {
        return;
    }
    let err = result.expect_err("unreadable");
    assert_eq!(err.kind, "step_not_found", "{}", err.detail);
}

/// Given the `mesh` run of `bar.step` whose `mesh.msh` then holds one tet twice; when `inspect` runs on it;
/// then it is `invalid_mesh`, as `open_mesh` refuses it (#646: `inspect` reads with `read_run` and judges
/// the report of its own single validation).
/// oracle: property a face shared by three tets is not conforming, so `rumi-validate` refuses the copy
#[test]
fn inspect_of_an_invalid_run_is_invalid_mesh() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_of_an_invalid_run");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh_json = serde_json::json!({"step_path": bar(), "size_mm": 5.0, "order": "linear"});
    let meshed = call("mesh", &mesh_json.to_string(), &runs).expect("mesh call");
    let path = runs.join(&meshed.run_id).join("mesh.msh");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let at = lines.iter().position(|l| l == "$Elements").unwrap();
    // The first block of tets (`3 <tag> 4 <count>`) takes a copy of its last tet, under a new id.
    let head = (at + 2..lines.len())
        .find(|&i| {
            let w: Vec<&str> = lines[i].split_whitespace().collect();
            w.len() == 4 && w[0] == "3" && w[2] == "4"
        })
        .expect("a tet block");
    let mut w: Vec<String> = lines[head].split_whitespace().map(String::from).collect();
    let count: usize = w[3].parse().unwrap();
    w[3] = (count + 1).to_string();
    lines[head] = w.join(" ");
    let mut copy: Vec<String> = lines[head + count]
        .split_whitespace()
        .map(String::from)
        .collect();
    copy[0] = "999999".into();
    lines.insert(head + count + 1, copy.join(" "));
    let mut totals: Vec<String> = lines[at + 1].split_whitespace().map(String::from).collect();
    totals[1] = (totals[1].parse::<usize>().unwrap() + 1).to_string();
    totals[3] = "999999".into();
    lines[at + 1] = totals.join(" ");
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    // The run's manifest records the edited file's new hash, so the mesh run matches its own files.
    rehash_output(&runs, &meshed.run_id, "mesh.msh");

    let request = serde_json::json!({"mesh_run_id": meshed.run_id});
    let err = call("inspect", &request.to_string(), &runs).expect_err("an invalid mesh");
    assert_eq!(err.kind, "invalid_mesh", "{}", err.detail);
}

/// Given the `mesh` run of `bar.step`; when `inspect` runs on its id; then the run's upstream is the mesh run,
/// `report.txt` holds the returned report text, and `quality.vtk` has one `min_dihedral_rad` and one
/// `aspect_ratio` per tet, equal to `rumi_validate::inspect` on the same mesh; a missing mesh run is
/// `run_not_found` (spec E8-01, ADR-0010).
/// oracle: property the cell data are the typed core call's per-tet values (exact: same function)
#[test]
fn inspect_writes_report_and_cells() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_writes_report_and_cells");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh_json = serde_json::json!({"step_path": bar(), "size_mm": 5.0, "order": "linear"});
    let meshed = call("mesh", &mesh_json.to_string(), &runs).expect("mesh call");

    let request = serde_json::json!({"mesh_run_id": meshed.run_id});
    let out = call("inspect", &request.to_string(), &runs).expect("inspect call");
    assert_ne!(out.run_id, meshed.run_id);
    let again = call("inspect", &request.to_string(), &runs).expect("inspect again");
    assert_eq!(out.run_id, again.run_id);

    let dir = runs.join(&out.run_id);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["upstream"], serde_json::json!([meshed.run_id]));
    let report = std::fs::read_to_string(dir.join("report.txt")).expect("report.txt");
    assert_eq!(out.result["report"], report.as_str());
    assert_eq!(out.result["run_id"], out.run_id.as_str());
    assert!(report.contains("dihedral histogram"), "{report}");

    let mesh = rumi_mesh_gmsh::open_mesh(&runs.join(&meshed.run_id)).expect("open mesh");
    let direct = rumi_validate::inspect(&mesh);
    let vtk = std::fs::read_to_string(dir.join("quality.vtk")).expect("quality.vtk");
    assert!(
        vtk.contains(&format!("CELL_DATA {}", mesh.tets.len())),
        "cell data block"
    );
    let block = |name: &str| -> Vec<f64> {
        let head = format!("SCALARS {name} double 1\nLOOKUP_TABLE default\n");
        let start = vtk.find(&head).unwrap_or_else(|| panic!("{name} block")) + head.len();
        vtk[start..]
            .lines()
            .take(mesh.tets.len())
            .map(|l| l.parse().unwrap())
            .collect()
    };
    let lows = block("min_dihedral_rad");
    let aspects = block("aspect_ratio");
    assert_eq!(direct.tets().len(), mesh.tets.len());
    for q in direct.tets() {
        assert_eq!(lows[q.tet], q.min_dihedral.radians());
        assert_eq!(aspects[q.tet], q.aspect_ratio.value());
    }

    // `worst` above 10 lists that many tets, or all of them.
    let want = mesh.tets.len().min(25);
    assert!(want > 10, "the bar has more than 10 tets");
    let many = call(
        "inspect",
        &serde_json::json!({"mesh_run_id": meshed.run_id, "worst": 25}).to_string(),
        &runs,
    )
    .expect("inspect worst 25");
    let listed = many.result["report"]
        .as_str()
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("tet "))
        .count();
    assert_eq!(listed, want);

    let missing = serde_json::json!({"mesh_run_id": "0".repeat(64)});
    let err = call("inspect", &missing.to_string(), &runs).expect_err("no such run");
    assert_eq!(err.kind, "run_not_found");
    assert!(tools().iter().any(|t| t.name == "inspect"));
}

/// Given the `mesh` run of `bar.step`; when `inspect` runs twice on it; then the first result says `hit` false and
/// the second `hit` true, with the same `run_id` and the same report.
/// oracle: plan #2794 O1 (a repeated step is a hit)
#[test]
fn inspect_twice_is_a_hit() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_twice_is_a_hit");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh_json = serde_json::json!({"step_path": bar(), "size_mm": 5.0, "order": "linear"});
    let meshed = call("mesh", &mesh_json.to_string(), &runs).expect("mesh call");
    let request = serde_json::json!({"mesh_run_id": meshed.run_id}).to_string();
    let first = call("inspect", &request, &runs).expect("first inspect");
    assert_eq!(first.result["hit"], false);
    let second = call("inspect", &request, &runs).expect("second inspect");
    assert_eq!(second.result["hit"], true);
    assert_eq!(second.run_id, first.run_id);
    assert_eq!(second.result["report"], first.result["report"]);
}

/// Given the `mesh` run of `bar.step` whose `mesh.msh` then holds garbage; when `inspect` runs on it; then it
/// fails and the runs root holds no `.tmp-` entry.
/// oracle: plan #2794 (a failed miss leaves nothing behind)
#[test]
fn failed_inspect_leaves_no_temporary_run() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("failed_inspect_leaves_no_tmp");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh_json = serde_json::json!({"step_path": bar(), "size_mm": 5.0, "order": "linear"});
    let meshed = call("mesh", &mesh_json.to_string(), &runs).expect("mesh call");
    std::fs::write(runs.join(&meshed.run_id).join("mesh.msh"), "garbage\n").unwrap();
    let request = serde_json::json!({"mesh_run_id": meshed.run_id}).to_string();
    call("inspect", &request, &runs).expect_err("a damaged mesh");
    let tmp: Vec<_> = std::fs::read_dir(&runs)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp-"))
        .collect();
    assert!(tmp.is_empty(), "{tmp:?}");
}

/// Given a well-formed 64-hex `mesh_run_id` with no run under the runs root; when `call` runs `inspect`; then it is
/// `run_not_found` and its detail starts with the field's name.
/// oracle: issue #649 Behaviour: a missing run's error names the request field that is wrong
#[test]
fn run_not_found_names_field() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run_not_found_names_field");
    let _ = std::fs::remove_dir_all(&runs);
    let missing = serde_json::json!({"mesh_run_id": "0".repeat(64)});
    let err = call("inspect", &missing.to_string(), &runs).expect_err("no such run");
    assert_eq!(err.kind, "run_not_found");
    assert!(err.detail.starts_with("mesh_run_id"), "{}", err.detail);
}

/// Given an `inspect` request with a malformed `mesh_run_id` and a `structural_static` request with a malformed
/// `thermal_run_id`; when `call` runs each; then each is `invalid_request` and its detail starts with the field's name.
/// oracle: issue #643 Behaviour: an error names the request field that is wrong ("thermal_run_id must be 64 lowercase hex digits")
#[test]
fn run_id_error_names_field() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run_id_error_names_field");
    let _ = std::fs::remove_dir_all(&runs);
    let inspect = serde_json::json!({"mesh_run_id": "xyz"});
    let err = call("inspect", &inspect.to_string(), &runs).expect_err("malformed mesh_run_id");
    assert_eq!(err.kind, "invalid_request");
    assert!(err.detail.starts_with("mesh_run_id"), "{}", err.detail);
    let structural = serde_json::json!({
        "thermal_run_id": "xyz", "t_ref_k": 293.15, "materials": {}, "rollers": []
    });
    let err = call("structural_static", &structural.to_string(), &runs).expect_err("malformed");
    assert_eq!(err.kind, "invalid_request");
    assert!(err.detail.starts_with("thermal_run_id"), "{}", err.detail);
}

/// Given a `mesh` request with `boolean_tolerance_mm: 0.002`; when `call` runs it; then the run's
/// `params.json` holds 0.002 (CR #686, the request overrides `IMPORT_BOOLEAN`).
/// oracle: spec E8-01 mesh request fields; agent_docs/oracles/gmsh.md protocol v7 (the `params.json` key)
#[test]
fn mesh_boolean_tolerance_reaches_the_run() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mesh_boolean_tolerance");
    let _ = std::fs::remove_dir_all(&runs);
    let request = serde_json::json!({
        "step_path": bar(), "size_mm": 5.0, "order": "linear", "boolean_tolerance_mm": 0.002
    });
    let out = call("mesh", &request.to_string(), &runs).expect("mesh call");
    let params: serde_json::Value = serde_json::from_slice(
        &std::fs::read(runs.join(&out.run_id).join("params.json")).expect("params.json"),
    )
    .expect("params json");
    assert_eq!(params["boolean_tolerance_mm"], 0.002);
}

/// Given a `mesh` request; when `call` runs it twice on one runs root; then the first result says
/// `hit` false and the second `hit` true with the same `run_id`.
/// oracle: spec E8-01 Outputs (the `mesh` result's `hit`)
#[test]
fn mesh_result_says_hit() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mesh_result_says_hit");
    let _ = std::fs::remove_dir_all(&runs);
    let request =
        serde_json::json!({ "step_path": bar(), "size_mm": 5.0, "order": "linear" }).to_string();
    let first = call("mesh", &request, &runs).expect("first mesh call");
    assert_eq!(first.result["hit"], false);
    let second = call("mesh", &request, &runs).expect("second mesh call");
    assert_eq!(second.result["hit"], true);
    assert_eq!(second.result["run_id"], first.run_id.as_str());
}

/// Given `mesh` requests whose `boolean_tolerance_mm` is 0, negative, or `1e999` (the JSON parse rejects it
/// as out of f64 range); when `call` runs each; then each is `invalid_request` and no run is created (as `size_mm`).
/// oracle: spec E8-01 invalid_request row
#[test]
fn nonpositive_boolean_tolerance_is_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("nonpositive_boolean_tolerance");
    let _ = std::fs::remove_dir_all(&runs);
    for tol in ["0.0", "-0.001", "1e999"] {
        let request = format!(
            r#"{{"step_path": {:?}, "size_mm": 5.0, "order": "linear", "boolean_tolerance_mm": {tol}}}"#,
            bar()
        );
        let err = call("mesh", &request, &runs).expect_err(tol);
        assert_eq!(err.kind, "invalid_request", "{tol}: {}", err.detail);
    }
    assert!(!runs.exists(), "no run was created");
}

/// Given a valid `thermal_steady` request whose convection has `h_w_per_m2_k: -1`; when `call` runs it; then it is
/// `invalid_request` and no run is created (spec E8-01 Error kinds: `h_w_per_m2_k < 0`; #601).
/// oracle: spec E8-01 invalid_request row, as `size_mm <= 0`
#[test]
fn negative_h_is_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("negative_h");
    let _ = std::fs::remove_dir_all(&runs);
    let request = serde_json::json!({
        "mesh": {"step_path": bar(), "size_mm": 5.0, "order": "linear"},
        "fixed": [{"axis": "z", "at_mm": 0.0, "t_k": 300.0}],
        "convection": [{"face": "gmsh:1", "h_w_per_m2_k": -1.0, "ambient_k": 293.15}],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let err = call("thermal_steady", &request.to_string(), &runs).expect_err("negative h");
    assert_eq!(err.kind, "invalid_request", "{}", err.detail);
    assert!(!runs.exists(), "no run was created");
}

/// Given the `thermal_steady` run of `bar.step`; when `inspect` runs with its id as `mesh_run_id`; then it is
/// `run_not_found` and its detail starts with `mesh_run_id` (spec E8-01 Error kinds: a run of another tool; #647).
/// oracle: spec E8-01 Error kinds as amended in #664
#[test]
fn inspect_of_a_thermal_run_is_run_not_found() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_of_thermal_run");
    let _ = std::fs::remove_dir_all(&runs);
    let request = serde_json::json!({
        "mesh": {"step_path": bar(), "size_mm": 5.0, "order": "linear"},
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 100.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let thermal = call("thermal_steady", &request.to_string(), &runs).expect("thermal call");
    let inspect = serde_json::json!({"mesh_run_id": thermal.run_id});
    let err =
        call("inspect", &inspect.to_string(), &runs).expect_err("thermal run is not a mesh run");
    assert_eq!(err.kind, "run_not_found", "{}", err.detail);
    assert!(err.detail.starts_with("mesh_run_id"), "{}", err.detail);
}

/// Given the `mesh` run of `bar.step`; when `structural_static` runs with its id as `thermal_run_id`; then it is
/// `run_not_found` and its detail starts with `thermal_run_id` (spec E8-01 Error kinds: a run of another tool; #647).
/// oracle: spec E8-01 Error kinds as amended in #664
#[test]
fn structural_on_a_mesh_run_is_run_not_found() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("structural_on_mesh_run");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh = serde_json::json!({"step_path": bar(), "size_mm": 5.0, "order": "linear"});
    let mesh = call("mesh", &mesh.to_string(), &runs).expect("mesh call");
    let request = serde_json::json!({
        "thermal_run_id": mesh.run_id,
        "t_ref_k": 293.15,
        "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "body_force_n_per_m3": [0.0, 0.0, 0.0],
        "rollers": [],
        "mounts": []
    });
    let err = call("structural_static", &request.to_string(), &runs)
        .expect_err("mesh run is not a thermal run");
    assert_eq!(err.kind, "run_not_found", "{}", err.detail);
    assert!(err.detail.starts_with("thermal_run_id"), "{}", err.detail);
}

/// Given the hex prism's in-house run with `tags.json` overwritten by a file whose counts disagree with `mesh.vtk`;
/// when `inspect` runs on it; then it is `io` (a damaged run is a file error), and the detail names `tags.json`
/// (review M1 round 1, CR #2738).
/// oracle: spec E8-01, the `io` row, "any other file error"
#[test]
fn inspect_of_an_inhouse_run_with_mismatched_tags_is_io() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_inhouse_mismatched_tags");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let request = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let meshed = call("mesh", &request.to_string(), &runs).expect("inhouse mesh call");
    let tags = runs.join(&meshed.run_id).join("tags.json");
    std::fs::write(&tags, r#"{"regions":["x"],"boundary":{}}"#).expect("overwrite tags.json");
    // The run's manifest records the edited file's new hash, so the run matches its own files (CR #2905).
    rehash_output(&runs, &meshed.run_id, "tags.json");

    let inspect = serde_json::json!({"mesh_run_id": meshed.run_id});
    let err = call("inspect", &inspect.to_string(), &runs).expect_err("damaged run");
    assert_eq!(err.kind, "io", "{}", err.detail);
    assert!(err.detail.contains("tags.json"), "{}", err.detail);
}

/// Given an in-house `mesh` run whose `mesh.vtk` had a byte appended after it was finished; when `inspect` runs on
/// its id; then the error kind is `stale_run`, not `io` (CR #2896).
/// oracle: spec E8-01:115, the `stale_run` row
#[test]
fn inspect_of_a_rewritten_mesh_is_stale_run() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_rewritten_mesh");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let request = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let meshed = call("mesh", &request.to_string(), &runs).expect("inhouse mesh call");
    let vtk = runs.join(&meshed.run_id).join("mesh.vtk");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&vtk)
        .expect("open mesh.vtk");
    std::io::Write::write_all(&mut file, b"\n").expect("append a byte");
    drop(file);

    let inspect = serde_json::json!({"mesh_run_id": meshed.run_id});
    let err = call("inspect", &inspect.to_string(), &runs).expect_err("rewritten run");
    assert_eq!(err.kind, "stale_run", "{}", err.detail);
}

/// Given an in-house `mesh` run whose `mesh.vtk` had a byte appended; when `inspect` runs on its id; then the
/// `stale_run` detail starts `inspect: inhouse run ` (the mesh tool without its `rumi-` prefix) and names `mesh.vtk`.
/// oracle: property the stale detail names the upstream by its manifest tool without the rumi- prefix (check_upstream doc, rumi-mesh-inhouse TOOL)
#[test]
fn inspect_stale_detail_names_the_mesh_tool() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_stale_detail");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let request = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let meshed = call("mesh", &request.to_string(), &runs).expect("inhouse mesh call");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(runs.join(&meshed.run_id).join("mesh.vtk"))
        .expect("open mesh.vtk");
    std::io::Write::write_all(&mut file, b"\n").expect("append a byte");
    drop(file);

    let inspect = serde_json::json!({"mesh_run_id": meshed.run_id});
    let err = call("inspect", &inspect.to_string(), &runs).expect_err("rewritten run");
    assert_eq!(err.kind, "stale_run", "{}", err.detail);
    assert!(
        err.detail.starts_with("inspect: inhouse run "),
        "{}",
        err.detail
    );
    assert!(err.detail.contains("mesh.vtk"), "{}", err.detail);
}

/// Given the hex prism's in-house `mesh` run (5 mm); when `inspect` runs on its id; then the report's first line
/// says `no violation`, the inspect run's upstream is the mesh run, and `quality.vtk` holds one `min_dihedral_rad`
/// and one `aspect_ratio` per tet of the run's mesh (plan #2718 O2).
/// oracle: spec E8-01, the `inspect` row (as `inspect_writes_report_and_cells`)
#[test]
fn inspect_of_an_inhouse_run() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_of_an_inhouse_run");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let request = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let meshed = call("mesh", &request.to_string(), &runs).expect("inhouse mesh call");

    let inspect = serde_json::json!({"mesh_run_id": meshed.run_id});
    let out = call("inspect", &inspect.to_string(), &runs).expect("inspect call");
    let dir = runs.join(&out.run_id);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["upstream"], serde_json::json!([meshed.run_id]));
    let report = std::fs::read_to_string(dir.join("report.txt")).expect("report.txt");
    let first = report.lines().next().unwrap_or("");
    assert!(first.ends_with("no violation"), "{report}");

    let mesh = rumi_mesh_inhouse::open_mesh(&runs.join(&meshed.run_id)).expect("open mesh");
    let vtk = std::fs::read_to_string(dir.join("quality.vtk")).expect("quality.vtk");
    let tets = mesh.tets.len();
    assert!(
        vtk.contains(&format!("CELL_DATA {tets}")),
        "cell data block"
    );
    for name in ["min_dihedral_rad", "aspect_ratio"] {
        let head = format!("SCALARS {name} double 1\nLOOKUP_TABLE default\n");
        let start = vtk.find(&head).unwrap_or_else(|| panic!("{name} block")) + head.len();
        let n = vtk[start..]
            .lines()
            .take(tets)
            .filter(|l| l.parse::<f64>().is_ok())
            .count();
        assert_eq!(n, tets, "{name}");
    }
}

/// Given `fixtures/step/hex_prism.step` at 5 mm; when `mesh` runs with `"mesher": "inhouse"`; then it returns a
/// run id written through `rumi-jobs` (tool `inhouse`), the mesh passes every `Check::ALL`, region `hex_prism`,
/// faces `brep:0` to `brep:7`; with no `mesher` the request gives the Gmsh run it gave before (same run id).
/// `Check::ALL` is enforced by the pipeline (`mesh_step` validates and errors on a failed check, #2477) and
/// asserted on the hex prism directly by `r6.rs::single_solids_meet_r6`; `inspect` of an in-house run is `inspect_of_an_inhouse_run`.
/// oracle: property `rumi-validate` checkers; fixture hex_prism.py (eight planar faces)
#[test]
fn inhouse_mesh_of_the_hex_prism() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inhouse_mesh_of_the_hex_prism");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let request = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let out = call("mesh", &request.to_string(), &runs).expect("inhouse mesh call");
    assert_eq!(out.result["regions"], serde_json::json!(["hex_prism"]));
    let faces: Vec<String> = (0..8).map(|i| format!("brep:{i}")).collect();
    assert_eq!(out.result["faces"], serde_json::json!(faces));
    let dir = runs.join(&out.run_id);
    let manifest = std::fs::read_to_string(dir.join("manifest.json")).expect("manifest.json");
    assert!(manifest.contains("\"inhouse\""), "{manifest}");
    assert!(out.result["nodes"].as_u64().unwrap() > 0);
    assert!(out.result["tets"].as_u64().unwrap() > 0);
    assert!(dir.join("mesh.vtk").is_file(), "mesh.vtk in the run");

    let plain = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear"});
    let gmsh = call("mesh", &plain.to_string(), &runs).expect("gmsh mesh call");
    let explicit =
        serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "gmsh"});
    let again = call("mesh", &explicit.to_string(), &runs).expect("explicit gmsh");
    assert_eq!(gmsh.run_id, again.run_id);
}

/// Given `mesher: inhouse`; when the request has `boolean_tolerance_mm`, or the STEP has a
/// `<stem>.faces.json` or `<stem>.heal.json` beside it, or a `thermal_steady` convection names a `gmsh:<id>` face;
/// then the tool returns `invalid_request` naming the field or file, and no run is written. (`order: quadratic`
/// is no longer refused for a STEP of one solid, ADR-0068: `tests/inhouse_quadratic_step.rs`.)
/// oracle: property typed errors (roadmap `### AK`, finding 10)
#[test]
fn inhouse_refuses_gmsh_only_inputs() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inhouse_refuses_gmsh_only_inputs");
    let _ = std::fs::remove_dir_all(&runs);
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let hex = fixtures.join("hex_prism.step");
    let base = |extra: serde_json::Value| {
        let mut r = serde_json::json!({"step_path": hex, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
        r.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        r
    };

    let err = call(
        "mesh",
        &base(serde_json::json!({"boolean_tolerance_mm": 0.002})).to_string(),
        &runs,
    )
    .expect_err("boolean_tolerance_mm");
    assert_eq!(err.kind, "invalid_request");
    assert!(
        err.detail.contains("boolean_tolerance_mm"),
        "{}",
        err.detail
    );

    // A face map beside the STEP: the sphere fixture has a `sphere.faces.json`.
    let sphere = serde_json::json!({
        "step_path": fixtures.join("sphere.step"), "size_mm": 5.0, "order": "linear", "mesher": "inhouse"
    });
    let err = call("mesh", &sphere.to_string(), &runs).expect_err("faces.json beside");
    assert_eq!(err.kind, "invalid_request");
    assert!(err.detail.contains("faces.json"), "{}", err.detail);

    // A heal map beside the STEP, alone: a copy of the hex prism with a `<stem>.heal.json`.
    let beside = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inhouse_refuses_heal_beside");
    std::fs::create_dir_all(&beside).unwrap();
    std::fs::copy(&hex, beside.join("hex.step")).unwrap();
    std::fs::write(beside.join("hex.heal.json"), r#"{"drop": [], "cut": []}"#).unwrap();
    let healed = serde_json::json!({
        "step_path": beside.join("hex.step"), "size_mm": 5.0, "order": "linear", "mesher": "inhouse"
    });
    let err = call("mesh", &healed.to_string(), &runs).expect_err("heal.json beside");
    assert_eq!(err.kind, "invalid_request");
    assert!(err.detail.contains("heal.json"), "{}", err.detail);

    // The Cooke export has both files; the detail names one of them.
    let cooke = serde_json::json!({
        "step_path": fixtures.join("Cooke Triplet Barrel Demo.step"), "size_mm": 5.0, "order": "linear", "mesher": "inhouse"
    });
    let err = call("mesh", &cooke.to_string(), &runs).expect_err("both beside");
    assert_eq!(err.kind, "invalid_request");
    assert!(
        err.detail.contains("faces.json") || err.detail.contains("heal.json"),
        "{}",
        err.detail
    );

    let thermal = serde_json::json!({
        "mesh": {"step_path": hex, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"},
        "fixed": [{"axis": "z", "at_mm": 0.0, "t_k": 300.0}],
        "convection": [{"face": "gmsh:1", "h_w_per_m2_k": 10.0, "ambient_k": 293.15}],
        "conductivity_w_per_m_k": {"hex_prism": 1.0}
    });
    let err = call("thermal_steady", &thermal.to_string(), &runs).expect_err("gmsh face");
    assert_eq!(err.kind, "invalid_request");
    assert!(err.detail.contains("gmsh:1"), "{}", err.detail);

    assert!(!runs.exists(), "no run was written");
}

/// Nodal temperature error of the O7 prism, in K. A Tet4 Galerkin solve reproduces a linear field exactly, so only
/// the direct solve's roundoff remains (about 1e-16 x cond(K) x 400 K, with cond(K) under 1e6 for a 5 mm mesh of a
/// 10 mm prism: under 1e-7 K); the bound 1e-6 K sits clear of that, is the same value as `rumi-thermal`'s
/// `TEMPERATURE_K` (not reachable from this crate) and is far below the 10 K/mm gradient, which a wrong face or
/// unit misses by far more.
const PRISM_TEMPERATURE_K: f64 = 1e-6;

/// Given `hex_prism.step` (5 mm), `mesher: inhouse`, 300 K on z = 0 and 400 K on z = 10, no source; when
/// `thermal_steady` runs; then every node's temperature is 300 + 10 z (K, z in mm), and the thermal run's
/// upstream is the in-house mesh run.
/// oracle: closed-form 1D conduction (a linear field is exact on Tet4)
#[test]
fn inhouse_thermal_of_the_hex_prism() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inhouse_thermal_of_the_hex_prism");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let mesh = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let request = serde_json::json!({
        "mesh": mesh,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 10.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"hex_prism": 1.0}
    });
    let out = call("thermal_steady", &request.to_string(), &runs).expect("in-house thermal call");
    let meshed = call("mesh", &mesh.to_string(), &runs).expect("in-house mesh call");

    let dir = runs.join(&out.run_id);
    let read = |path: PathBuf| -> serde_json::Value {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let nodal = read(dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty(), "no nodes");
    for n in nodes {
        let z = n["xyz_mm"][2].as_f64().unwrap();
        let t = n["T_K"].as_f64().unwrap();
        assert!(
            (t - (300.0 + 10.0 * z)).abs() <= PRISM_TEMPERATURE_K,
            "node {}: T {t} at z {z}",
            n["id"]
        );
    }
    let manifest = read(dir.join("manifest.json"));
    assert_eq!(manifest["upstream"], serde_json::json!([meshed.run_id]));
}

/// The hex prism's in-house `mesh` and `thermal_steady` runs under `runs`: the thermal run's id, the mesh run's id
/// and the mesh call's region names.
fn inhouse_prism_thermal(runs: &std::path::Path) -> (String, String, Vec<String>) {
    let _ = std::fs::remove_dir_all(runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let mesh = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let meshed = call("mesh", &mesh.to_string(), runs).expect("in-house mesh call");
    let regions: Vec<String> = meshed.result["regions"]
        .as_array()
        .expect("regions")
        .iter()
        .map(|r| r.as_str().expect("region name").to_string())
        .collect();
    let conductivity: serde_json::Map<String, serde_json::Value> = regions
        .iter()
        .map(|r| (r.clone(), serde_json::json!(1.0)))
        .collect();
    let thermal = serde_json::json!({
        "mesh": mesh,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 10.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": conductivity
    });
    let t = call("thermal_steady", &thermal.to_string(), runs).expect("in-house thermal call");
    (t.run_id, meshed.run_id, regions)
}

/// A `structural_static` request on thermal run `thermal` with the steel-like material on every region.
fn inhouse_structural_request(
    thermal: &str,
    regions: &[String],
    mounts: serde_json::Value,
) -> String {
    let materials: serde_json::Map<String, serde_json::Value> = regions
        .iter()
        .map(|r| {
            (
                r.clone(),
                serde_json::json!({"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}),
            )
        })
        .collect();
    serde_json::json!({
        "thermal_run_id": thermal,
        "t_ref_k": 293.15,
        "materials": materials,
        "body_force_n_per_m3": [0.0, 0.0, 0.0],
        "rollers": [],
        "mounts": mounts
    })
    .to_string()
}

/// Given an in-house hex prism `thermal_steady` run, materials keyed from the `mesh` call's regions and a `brep:0`
/// face mount; when `structural_static` runs on it; then it returns a run id whose `nodal.json` has one entry per
/// node of the mesh, and whose upstream is the thermal run.
/// oracle: spec E8-01 `structural_static` (plan #2718 O3); node count from the mesh run
#[test]
fn structural_on_an_inhouse_run_solves() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("structural_on_inhouse_run_solves");
    let _ = std::fs::remove_dir_all(&runs);
    let (thermal, mesh_run, regions) = inhouse_prism_thermal(&runs);
    let mounts = serde_json::json!([{"face": "brep:0", "u_mm": [0.0, 0.0, 0.0]}]);
    let request = inhouse_structural_request(&thermal, &regions, mounts);
    let out = call("structural_static", &request, &runs).expect("in-house structural call");
    let dir = runs.join(&out.run_id);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["upstream"], serde_json::json!([thermal]));
    let nodal: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("nodal.json")).expect("nodal.json"))
            .unwrap();
    let mesh = rumi_mesh_inhouse::open_mesh(&runs.join(mesh_run)).expect("open mesh");
    assert_eq!(nodal.as_array().expect("array").len(), mesh.nodes.len());
}

/// Given an in-house thermal run; when `structural_static` mounts the face `gmsh:1`; then it is `unknown_face` and
/// the detail lists the `brep:` tags.
/// oracle: spec E8-01 Error kinds, `unknown_face`
#[test]
fn inhouse_structural_gmsh_face_is_unknown_face() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inhouse_structural_gmsh_face");
    let _ = std::fs::remove_dir_all(&runs);
    let (thermal, _, regions) = inhouse_prism_thermal(&runs);
    let mounts = serde_json::json!([{"face": "gmsh:1", "u_mm": [0.0, 0.0, 0.0]}]);
    let request = inhouse_structural_request(&thermal, &regions, mounts);
    let err = call("structural_static", &request, &runs).expect_err("no gmsh face in-house");
    assert_eq!(err.kind, "unknown_face", "{}", err.detail);
    assert!(err.detail.contains("brep:0"), "{}", err.detail);
}

/// Given an in-house thermal run whose mesh run's `mesh.vtk` has one tet's nodes swapped; when `structural_static`
/// runs on it; then it is `invalid_mesh`, as `inspect` of the run is.
/// oracle: property a swapped tet has negative orientation, so `rumi-validate` refuses it
#[test]
fn structural_on_an_invalid_inhouse_run_is_invalid_mesh() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("structural_on_invalid_inhouse");
    let _ = std::fs::remove_dir_all(&runs);
    let (thermal, mesh_run, regions) = inhouse_prism_thermal(&runs);
    let dir = runs.join(&mesh_run);
    let mut m = rumi_mesh_inhouse::read_run(&dir).unwrap();
    m.tets[0].swap(0, 1);
    std::fs::write(dir.join("mesh.vtk"), rumi_mesh::write_vtk(&m, None, None)).unwrap();
    rewrite_listed_mesh_vtk(&runs, &thermal, &mesh_run);
    let request = inhouse_structural_request(&thermal, &regions, serde_json::json!([]));
    let err = call("structural_static", &request, &runs).expect_err("invalid mesh");
    assert_eq!(err.kind, "invalid_mesh", "{}", err.detail);
}

/// Given a thermal run whose mesh run directory was deleted; when `structural_static` runs on it; then it is
/// `run_not_found` and its detail starts with `thermal_run_id` (review M3 round 2).
/// oracle: spec E8-01 Error kinds (a run that does not exist)
#[test]
fn structural_on_a_missing_mesh_run_is_run_not_found() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("structural_on_missing_mesh_run");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let mesh = serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let thermal = serde_json::json!({
        "mesh": mesh,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 10.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"hex_prism": 1.0}
    });
    let t = call("thermal_steady", &thermal.to_string(), &runs).expect("thermal call");
    let meshed = call("mesh", &mesh.to_string(), &runs).expect("mesh call");
    std::fs::remove_dir_all(runs.join(&meshed.run_id)).expect("delete the mesh run");
    let request = serde_json::json!({
        "thermal_run_id": t.run_id,
        "t_ref_k": 293.15,
        "materials": {"hex_prism": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "body_force_n_per_m3": [0.0, 0.0, 0.0],
        "rollers": [],
        "mounts": []
    });
    let err =
        call("structural_static", &request.to_string(), &runs).expect_err("the mesh run is gone");
    assert_eq!(err.kind, "run_not_found", "{}", err.detail);
    assert!(err.detail.starts_with("thermal_run_id"), "{}", err.detail);
    assert!(err.detail.contains("no run"), "{}", err.detail);
}

/// Writes the SHA-256 of the run's current `file` into that run's `manifest.json` `outputs`, so the run matches its
/// own files, and returns the digest. The manifest must already list `file`: a missing key is a setup error, never
/// inserted.
fn rehash_output(runs: &std::path::Path, run_id: &str, file: &str) -> String {
    let out = std::process::Command::new("shasum")
        .args(["-a", "256"])
        .arg(runs.join(run_id).join(file))
        .output()
        .expect("shasum");
    let text = String::from_utf8(out.stdout).unwrap();
    let hash = text.split_whitespace().next().expect("a digest");
    let path = runs.join(run_id).join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    *manifest
        .get_mut("outputs")
        .and_then(|o| o.get_mut(file))
        .unwrap_or_else(|| panic!("{file} listed")) = serde_json::json!(hash);
    std::fs::write(path, manifest.to_string()).unwrap();
    hash.to_string()
}

/// Writes the SHA-256 of the mesh run's current `mesh.vtk` wherever the mesh run's `outputs` and the thermal run's
/// `upstream_outputs` list it, so both manifests match the file on disk (CR #2885).
fn rewrite_listed_mesh_vtk(runs: &std::path::Path, thermal: &str, mesh_run: &str) {
    let hash = rehash_output(runs, mesh_run, "mesh.vtk");
    let path = runs.join(thermal).join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    *manifest
        .get_mut("upstream_outputs")
        .and_then(|u| u.get_mut(mesh_run))
        .and_then(|o| o.get_mut("mesh.vtk"))
        .expect("the manifest lists mesh.vtk") = serde_json::json!(hash);
    std::fs::write(path, manifest.to_string()).unwrap();
}

/// Given an in-house thermal run whose mesh run's `mesh.vtk` gained a trailing newline after the thermal run read it
/// (a mesh that still parses); when `structural_static` runs on the thermal run; then it is `stale_run`, and the
/// detail names the thermal run, the mesh run and `mesh.vtk`.
/// oracle: spec E2-04 `check_upstream` (plan #2794 O2): a rewritten upstream is refused, not read
#[test]
fn stale_upstream_is_stale_run() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stale_upstream_is_stale_run");
    let _ = std::fs::remove_dir_all(&runs);
    let (thermal, mesh_run, regions) = inhouse_prism_thermal(&runs);
    let path = runs.join(&mesh_run).join("mesh.vtk");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.push(b'\n');
    std::fs::write(&path, bytes).unwrap();
    let request = inhouse_structural_request(&thermal, &regions, serde_json::json!([]));
    let err = call("structural_static", &request, &runs).expect_err("stale mesh run");
    assert_eq!(err.kind, "stale_run", "{}", err.detail);
    assert!(
        err.detail.starts_with(&format!("thermal run {thermal}: ")),
        "{}",
        err.detail
    );
    assert!(
        err.detail.ends_with(&format!(
            "run {mesh_run}: mesh.vtk changed since it was read"
        )),
        "{}",
        err.detail
    );
}

/// Given an in-house thermal run whose mesh run's `mesh.vtk` was overwritten with text that does not parse; when
/// `structural_static` runs on the thermal run; then it is `stale_run`, not `io`: the staleness is checked before
/// the mesh is opened.
/// oracle: plan #2794 O2, "checked before the in-house mesh is opened"
#[test]
fn stale_inhouse_mesh_is_stale_run() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stale_inhouse_mesh_is_stale_run");
    let _ = std::fs::remove_dir_all(&runs);
    let (thermal, mesh_run, regions) = inhouse_prism_thermal(&runs);
    std::fs::write(runs.join(&mesh_run).join("mesh.vtk"), "not a vtk file").unwrap();
    let request = inhouse_structural_request(&thermal, &regions, serde_json::json!([]));
    let err = call("structural_static", &request, &runs).expect_err("stale mesh run");
    assert_eq!(err.kind, "stale_run", "{}", err.detail);
}

/// Given the tool list; when `structural_static`'s schema is read; then it lists `pretension`, an array whose
/// items name `between` and `force_n`.
/// oracle: spec the plan's #3308 request field (`"pretension": [{"between": [a, b], "force_n": F}]`)
#[test]
fn structural_static_schema_lists_pretension() {
    let tool = tools()
        .into_iter()
        .find(|t| t.name == "structural_static")
        .expect("structural_static");
    let text = tool.input_schema.to_string();
    assert!(
        tool.input_schema["properties"]["pretension"].is_object(),
        "{text}"
    );
    let mut item = &tool.input_schema["properties"]["pretension"]["items"];
    if let Some(r) = item["$ref"].as_str() {
        let name = r.rsplit('/').next().expect("ref name");
        item = tool
            .input_schema
            .pointer(&format!("/$defs/{name}"))
            .or_else(|| tool.input_schema.pointer(&format!("/definitions/{name}")))
            .unwrap_or_else(|| panic!("unresolved {r} in: {text}"));
    }
    for part in ["between", "force_n"] {
        assert!(
            item["properties"][part].is_object(),
            "{part} missing from pretension item: {item}"
        );
    }
}
