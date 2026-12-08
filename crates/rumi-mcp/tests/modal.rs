//! R16 (roadmap row `modal`, ADR-0066): the `modal` tool reaches `rumi_structural::run_modal`: a request
//! names the run the core call names, with and without a base shake; a value the request alone shows to
//! be bad is `invalid_request` before the mesh run is looked up; what the core refuses comes back as an
//! existing error kind.
//!
//! oracle: property same inputs give the same run id (ADR-0010 content hash), so a request and the core
//! call it stands for name one run; spec E8-01 for the request fields and the error kinds
//! (`agent_docs/specs/E8-01-mcp-tools.md`, as amended by this row).

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{AccelerationPsd, Density, Frequency, Length, Point3, Ratio, Stress};
use rumi_mcp::call;
use rumi_structural::{
    Axis, BaseShake, ElasticMaterial, FacePlane, ModalInput, Mount, RunId, Spectrum, run_modal,
};
use serde_json::{Value, json};

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// The Gmsh mesh run of `bar.step` (10 × 10 × 100 mm, one region `gmsh:1`) at 10 mm, Tet4.
fn bar_mesh(runs: &std::path::Path) -> String {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let req = json!({"step_path": step, "size_mm": 10.0, "order": "linear"});
    call("mesh", &req.to_string(), runs).expect("mesh").run_id
}

/// A `modal` request on `mesh_run`: the bar held at `z = 0` by three rollers and a point mount at the
/// origin that holds x, with a base shake when `shake`.
fn request(mesh_run: &str, shake: bool) -> Value {
    let mut req = json!({
        "mesh_run_id": mesh_run,
        "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33}},
        "density_kg_per_m3": {"gmsh:1": 2700.0},
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "x"},
            {"axis": "z", "at_mm": 0.0, "fix": "y"},
            {"axis": "z", "at_mm": 0.0, "fix": "z"}
        ],
        "mounts": [{"at_mm": [0.0, 0.0, 0.0], "u_mm": [0.0, null, null]}],
        "modes": 4
    });
    if shake {
        req["base_shake"] = json!({
            "direction": [1.0, 0.0, 0.0],
            "damping_ratio": 0.05,
            "spectrum": {"table": [
                {"f_hz": 20.0, "asd_m2_per_s4_per_hz": 0.1},
                {"f_hz": 80.0, "asd_m2_per_s4_per_hz": 0.4},
                {"f_hz": 2000.0, "asd_m2_per_s4_per_hz": 0.4}
            ]}
        });
    }
    req
}

fn materials() -> BTreeMap<String, ElasticMaterial> {
    BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(69e9),
            nu: Ratio::new(0.33),
            alpha: rumi_core::Cte::new(0.0),
        },
    )])
}

/// Given the bar's mesh run; when `modal` runs with and without a base shake; then each returns the run id
/// `rumi_structural::run_modal` gives for the same inputs, the two differ, and a repeated request names
/// the same run.
#[test]
fn a_modal_request_names_the_core_call_s_run() {
    let runs = fresh("mcp_modal_same_run");
    let mesh_run = bar_mesh(&runs);
    let mesh_id: RunId = serde_json::from_value(Value::String(mesh_run.clone())).expect("run id");

    let materials = materials();
    let density = BTreeMap::from([("gmsh:1".to_string(), Density::new(2700.0))]);
    let plane = FacePlane {
        axis: Axis::Z,
        at: Length::new(0.0),
    };
    let rollers = [(plane, Axis::X), (plane, Axis::Y), (plane, Axis::Z)];
    let zero = Length::new(0.0);
    let mounts = [Mount::Point {
        at: Point3 {
            x: zero,
            y: zero,
            z: zero,
        },
        u: [Some(zero), None, None],
    }];
    let shake = BaseShake {
        direction: [Ratio::new(1.0), Ratio::new(0.0), Ratio::new(0.0)],
        damping: Ratio::new(0.05),
        spectrum: Spectrum::Table(vec![
            (Frequency::new(20.0), AccelerationPsd::new(0.1)),
            (Frequency::new(80.0), AccelerationPsd::new(0.4)),
            (Frequency::new(2000.0), AccelerationPsd::new(0.4)),
        ]),
    };
    let mut ids = Vec::new();
    for with_shake in [false, true] {
        let input = ModalInput {
            materials: &materials,
            density: &density,
            rollers: &rollers,
            mounts: &mounts,
            modes: 4,
            base_shake: with_shake.then_some(&shake),
        };
        let core = run_modal(&mesh_id, &input, &runs).expect("core modal run");
        let req = request(&mesh_run, with_shake).to_string();
        let tool = call("modal", &req, &runs).expect("modal tool");
        assert_eq!(tool.run_id, core.as_str(), "shake {with_shake}");
        assert_eq!(tool.result["run_id"], core.as_str());
        let again = call("modal", &req, &runs).expect("modal again");
        assert_eq!(again.run_id, tool.run_id);
        assert!(
            runs.join(&tool.run_id).join("modes.json").is_file(),
            "modes.json"
        );
        ids.push(tool.run_id);
    }
    assert_ne!(ids[0], ids[1], "the shake is a run input");
}

/// Given requests whose `mesh_run_id` names no run, each with one bad value; when `modal` runs; then each
/// is `invalid_request` (not `run_not_found`): the values are checked before the lookup.
#[test]
fn bad_modal_values_are_invalid_request_before_any_lookup() {
    let runs = fresh("mcp_modal_bad_values");
    let nowhere = "0".repeat(64);
    let good = request(&nowhere, true);
    assert_eq!(
        call("modal", &good.to_string(), &runs)
            .expect_err("no such run")
            .kind,
        "run_not_found",
        "the good request reaches the lookup"
    );
    let mut cases: Vec<(&str, Value)> = Vec::new();
    let mut with = |what: &'static str, edit: &dyn Fn(&mut Value)| {
        let mut req = good.clone();
        edit(&mut req);
        cases.push((what, req));
    };
    with("no mode", &|r| r["modes"] = json!(0));
    with("a zero density", &|r| {
        r["density_kg_per_m3"]["gmsh:1"] = json!(0.0)
    });
    with("a negative density", &|r| {
        r["density_kg_per_m3"]["gmsh:1"] = json!(-1.0)
    });
    with("a zero modulus", &|r| {
        r["materials"]["gmsh:1"]["e_pa"] = json!(0.0)
    });
    with("nu at 0.5", &|r| {
        r["materials"]["gmsh:1"]["nu"] = json!(0.5)
    });
    with("an expansion", &|r| {
        r["materials"]["gmsh:1"]["alpha_per_k"] = json!(2.3e-5)
    });
    with("a moving mount", &|r| {
        r["mounts"][0]["u_mm"] = json!([0.1, null, null])
    });
    with("damping 1", &|r| {
        r["base_shake"]["damping_ratio"] = json!(1.0)
    });
    with("no direction", &|r| {
        r["base_shake"]["direction"] = json!([0.0, 0.0, 0.0])
    });
    with("a decreasing table", &|r| {
        r["base_shake"]["spectrum"]["table"][2]["f_hz"] = json!(50.0)
    });
    with("a one-point table", &|r| {
        r["base_shake"]["spectrum"]["table"] = json!([{"f_hz": 20.0, "asd_m2_per_s4_per_hz": 0.1}])
    });
    with(
        "a flat band upside down",
        &|r| {
            r["base_shake"]["spectrum"] =
                json!({"flat": {"from_hz": 2000.0, "to_hz": 20.0, "asd_m2_per_s4_per_hz": 0.4}})
        },
    );
    with("an unknown field", &|r| r["stress"] = json!(true));
    with("a malformed id", &|r| r["mesh_run_id"] = json!("abc"));
    for (what, req) in cases {
        let e = call("modal", &req.to_string(), &runs).expect_err(what);
        assert_eq!(e.kind, "invalid_request", "{what}: {}", e.detail);
        println!("{what}: {}", e.detail);
    }
    assert!(
        std::fs::read_dir(&runs).map_or(true, |mut d| d.next().is_none()),
        "no run written"
    );
}

/// Given the bar's mesh run; when `modal` runs with a flat spectrum, with no support under a shake, with a
/// region missing, and on a run that is not a mesh run; then the first is a run and the others are
/// `solve_failed`, `unknown_region` and `run_not_found`.
#[test]
fn what_the_core_refuses_keeps_its_kind() {
    let runs = fresh("mcp_modal_core_refusals");
    let mesh_run = bar_mesh(&runs);
    let mut flat = request(&mesh_run, true);
    flat["base_shake"]["spectrum"] =
        json!({"flat": {"from_hz": 20.0, "to_hz": 2000.0, "asd_m2_per_s4_per_hz": 0.4}});
    let flat = call("modal", &flat.to_string(), &runs).expect("a flat spectrum");

    let mut free = request(&mesh_run, true);
    free["rollers"] = json!([]);
    free["mounts"] = json!([]);
    free["modes"] = json!(8);
    let e = call("modal", &free.to_string(), &runs).expect_err("a free body under a shake");
    assert_eq!(e.kind, "solve_failed", "{}", e.detail);

    let mut missing = request(&mesh_run, false);
    missing["materials"] = json!({"gmsh:2": {"e_pa": 69e9, "nu": 0.33}});
    let e = call("modal", &missing.to_string(), &runs).expect_err("no material for gmsh:1");
    assert_eq!(e.kind, "unknown_region", "{}", e.detail);

    let not_mesh = request(&flat.run_id, false);
    let e = call("modal", &not_mesh.to_string(), &runs).expect_err("a modal run as the mesh run");
    assert_eq!(e.kind, "run_not_found", "{}", e.detail);
}

/// Given the bar's mesh run; when `modal` runs with a base shake whose `damping_ratio` is left out, and
/// with the same shake at `damping_ratio` 0.05; then both name one run.
/// oracle: spec E8-01 (row `modal`, review): `damping_ratio` defaults to 0.05 (ADR-0066, Q = 10)
#[test]
fn an_absent_damping_ratio_is_0_05() {
    let runs = fresh("mcp_modal_default_damping");
    let mesh_run = bar_mesh(&runs);
    let given = request(&mesh_run, true);
    assert_eq!(given["base_shake"]["damping_ratio"], json!(0.05));
    let mut absent = given.clone();
    absent["base_shake"]
        .as_object_mut()
        .expect("base_shake")
        .remove("damping_ratio");
    let given = call("modal", &given.to_string(), &runs).expect("damping given");
    let absent = call("modal", &absent.to_string(), &runs).expect("damping absent");
    assert_eq!(absent.run_id, given.run_id);
}

/// Given requests whose `mesh_run_id` names no run and that ask for more modes than
/// `rumi_core::tolerance::MODAL_MAX_MODES`; when `modal` runs; then each is `invalid_request` before the
/// lookup.
/// oracle: spec E8-01 (row `modal`, review): `modes` is at most `MODAL_MAX_MODES`
#[test]
fn too_many_modes_are_invalid_request_before_any_lookup() {
    let runs = fresh("mcp_modal_too_many");
    let max = rumi_core::tolerance::MODAL_MAX_MODES;
    let mut at_max = request(&"0".repeat(64), false);
    at_max["modes"] = json!(max);
    let e = call("modal", &at_max.to_string(), &runs).expect_err("no such run");
    assert_eq!(
        e.kind, "run_not_found",
        "the maximum reaches the lookup: {}",
        e.detail
    );
    for modes in [max + 1, 100_000] {
        let mut req = at_max.clone();
        req["modes"] = json!(modes);
        let e = call("modal", &req.to_string(), &runs).expect_err("too many modes");
        assert_eq!(e.kind, "invalid_request", "{modes}: {}", e.detail);
        assert!(e.detail.contains(&max.to_string()), "{}", e.detail);
    }
}
