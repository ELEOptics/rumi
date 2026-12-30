//! The limits a request can set (spec E8-01; the user's "any parameter should be able to be set by the user" and "Approve all groups",
//! 2026-12-26): `max_nodes` and `max_face_points` of a mesh, `max_modes` of `modal`. One left out keeps the run, one given is in the
//! run, one reached stops it by its name, and one for the other mesher or out of its range is `invalid_request` by its name.
//!
//! oracle: property spec E2-04 (the same inputs give the same run id); spec E8-01 for the fields, the ranges and the error kinds

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// A mesh request of the 10 x 10 x 100 mm bar with the field `name` at `value`, unless that is null.
fn bar(mesher: &str, size: f64, name: &str, value: &Value) -> Value {
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let mut request =
        json!({"step_path": step, "size_mm": size, "order": "linear", "mesher": mesher});
    if !value.is_null() {
        request[name] = value.clone();
    }
    request
}

fn made(tool: &str, request: &Value, runs: &Path) -> String {
    let out = call(tool, &request.to_string(), runs);
    out.unwrap_or_else(|e| panic!("{request}: {e:?}")).run_id
}

/// The kind and the text of a refusal.
fn refused(tool: &str, request: &Value, runs: &Path) -> (&'static str, String) {
    let e = call(tool, &request.to_string(), runs).expect_err("a refusal");
    (e.kind, e.detail)
}

/// Given the bar by each mesher; when a limit it doesn't reach is given; then the run is another than without it, its `params.json`
/// holds the limit, and its mesh is the same.
#[test]
fn a_limit_given_is_a_run_of_its_own_with_the_same_mesh() {
    let runs = fresh("mcp_limits_own_run");
    for (mesher, name, file) in [
        ("inhouse", "max_nodes", "mesh.vtk"),
        ("inhouse", "max_face_points", "mesh.vtk"),
        ("gmsh", "max_nodes", "mesh.msh"),
    ] {
        let without = made("mesh", &bar(mesher, 5.0, name, &Value::Null), &runs);
        let run = made("mesh", &bar(mesher, 5.0, name, &json!(200_000)), &runs);
        assert_ne!(run, without, "{mesher} {name}");
        let read = |run: &str, file: &str| std::fs::read(runs.join(run).join(file)).expect(file);
        let params = |run| serde_json::from_slice::<Value>(&read(run, "params.json")).unwrap();
        assert_eq!(params(&run)[name], 200_000);
        assert!(params(&without).get(name).is_none());
        assert_eq!(read(&run, file), read(&without, file), "{mesher} {name}");
    }
}

/// Given the bar with quadratic elements by each mesher; when `max_nodes` is over its nodes at corners and under all its nodes; then it is
/// made, and the result's `nodes`, which has those on edges too, is over the limit.
/// oracle: spec E8-01, `max_nodes`: the nodes on the edges of quadratic elements are not counted
#[test]
fn the_nodes_on_edges_do_not_count() {
    for mesher in ["inhouse", "gmsh"] {
        let runs = fresh(&format!("mcp_limits_quadratic_{mesher}"));
        let nodes = |order: &str, most: Value| {
            let mut request = bar(mesher, 5.0, "max_nodes", &most);
            request["order"] = json!(order);
            let out = call("mesh", &request.to_string(), &runs);
            let out = out.unwrap_or_else(|e| panic!("{request}: {e:?}"));
            out.result["nodes"].as_u64().unwrap()
        };
        let corners = nodes("linear", Value::Null);
        let limit = 2 * corners;
        let all = nodes("quadratic", json!(limit));
        assert!(all > limit, "{mesher}: {all} nodes, {corners} at corners");
    }
}

/// Given the bar by each mesher; when `max_nodes` is under what it needs; then both refuse it as `invalid_mesh` with the same words, and
/// leave no run; and so do the most points of a face, by their name.
#[test]
fn a_limit_reached_is_named() {
    for mesher in ["inhouse", "gmsh"] {
        let runs = fresh(&format!("mcp_limits_reached_{mesher}"));
        let (kind, detail) = refused("mesh", &bar(mesher, 5.0, "max_nodes", &json!(50)), &runs);
        assert_eq!(kind, "invalid_mesh", "{detail}");
        let text = "max_nodes: making the mesh takes more than the 50 nodes allowed";
        assert!(detail.contains(text), "{detail}");
        let left = std::fs::read_dir(&runs).map_or(0, |d| d.flatten().count());
        assert_eq!(left, 0, "{mesher} leaves a run");
    }
    let runs = fresh("mcp_limits_points");
    let points = bar("inhouse", 2.0, "max_face_points", &json!(3));
    let (kind, detail) = refused("mesh", &points, &runs);
    assert_eq!(kind, "invalid_mesh", "{detail}");
    assert!(detail.contains("max_face_points is 3"), "{detail}");
}

/// Given a lens in its barrel with the lens as hexahedra, which has more nodes at corners than the Gmsh mesh it is made from; when `max_nodes`
/// is one less than it has; then `mesh` and `thermal_steady` refuse it in the words of any other mesh, and the mesh isn't kept; at its own
/// number it is made.
/// oracle: spec E8-01, `max_nodes`: the most nodes at element corners in the whole mesh, all parts together
#[test]
fn the_nodes_of_hex_lenses_count() {
    let runs = fresh("mcp_limits_hex_lenses");
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step");
    // `lens1` of `fixtures/step/triplet.py`.
    let mut mesh = json!({"step_path": step, "size_mm": 2.0, "order": "quadratic", "hex_solids": [{
        "kind": "capped_disc", "name": "lens1", "frame": {"origin_mm": [0.0, 0.0, -0.091]},
        "radius_mm": 12.43, "thickness_mm": 4.37, "back": {"curvature_radius_mm": -40.0},
        "front": {"curvature_radius_mm": 60.0, "cap_radius_mm": 11.0}}]});
    let free = runs.join(made("mesh", &mesh, &runs)).join("mesh.vtk");
    let free = rumi_mesh::vtk::read_vtk(&std::fs::read_to_string(free).unwrap()).unwrap();
    let corners: std::collections::BTreeSet<usize> = (free.tets.iter().flatten())
        .chain(free.hexes.iter().flatten())
        .chain(free.wedges.iter().flatten())
        .copied()
        .collect();
    let lenses = || {
        let of_lenses = |run: &std::fs::DirEntry| {
            let text = std::fs::read_to_string(run.path().join("manifest.json"));
            text.is_ok_and(|t| t.contains("hex-lenses"))
        };
        let all = std::fs::read_dir(&runs).unwrap().flatten();
        all.filter(of_lenses).count()
    };
    assert_eq!(lenses(), 1);

    let most = corners.len() - 1;
    mesh["max_nodes"] = json!(most);
    let steady = json!({"mesh": mesh, "fixed": [], "conductivity_w_per_m_k":
        {"barrel": 167.0, "lens1": 1.1, "lens2": 1.1, "lens3": 1.1}});
    for (tool, request) in [("mesh", &mesh), ("thermal_steady", &steady)] {
        let (kind, detail) = refused(tool, request, &runs);
        assert_eq!(kind, "invalid_mesh", "{tool}: {detail}");
        let text = format!("max_nodes: making the mesh takes more than the {most} nodes allowed");
        assert!(detail.starts_with(&text), "{tool}: {detail}");
        assert_eq!(lenses(), 1, "{tool} keeps the mesh");
    }
    mesh["max_nodes"] = json!(corners.len());
    made("mesh", &mesh, &runs);
    assert_eq!(lenses(), 2);
}

/// Given a tube by the in-house mesher; when `max_nodes` stops only the last pass; then a thermal result warns of it in the words of the
/// `mesh` result.
/// oracle: spec E8-01, `thermal_steady` and `thermal_transient`: `warnings` are what the mesh run warns of
#[test]
fn a_thermal_result_warns_of_a_pass_that_was_stopped() {
    let runs = fresh("mcp_limits_thermal");
    let result = |tool: &str, request: &Value| {
        let out = call(tool, &request.to_string(), &runs);
        out.unwrap_or_else(|e| panic!("{request}: {e:?}")).result
    };
    let mut mesh = json!({"mesher": "inhouse", "order": "linear", "size_mm": 25, "parts": [{"kind": "spacer", "name": "tube",
        "inner_radius_mm": 38, "outer_radius_mm": 40, "length_mm": 100}]});
    let free = result("mesh", &mesh)["nodes"].as_u64().unwrap();
    // The pass adds about 4% of the nodes here.
    mesh["max_nodes"] = json!(free - free / 50);
    let made = result("mesh", &mesh);
    let warned = |result: &Value| {
        let texts: Vec<String> = serde_json::from_value(result["warnings"].clone()).unwrap();
        texts.into_iter().find(|t| t.contains("max_nodes"))
    };
    let text = warned(&made).unwrap_or_else(|| panic!("no warning: {made}"));
    let region = &made["regions"][0];
    let steady = json!({"mesh": mesh, "fixed": [],
        "conductivity_w_per_m_k": {region.as_str().unwrap(): 1.0}});
    assert_eq!(warned(&result("thermal_steady", &steady)), Some(text));
}

/// Given a limit that is no whole number in its range, or is the other mesher's; when a mesh is asked for; then it is `invalid_request`
/// naming the limit, and nothing is made.
#[test]
fn a_bad_limit_is_an_invalid_request_by_name() {
    let runs = fresh("mcp_limits_refused");
    let bad = [
        json!(-1),
        json!(0),
        json!(2.5),
        json!(1e10),
        json!(4_294_967_296_u64),
        json!("9"),
    ];
    for (mesher, name) in [
        ("inhouse", "max_nodes"),
        ("gmsh", "max_nodes"),
        ("inhouse", "max_face_points"),
    ] {
        for value in &bad {
            let (kind, detail) = refused("mesh", &bar(mesher, 5.0, name, value), &runs);
            assert_eq!(kind, "invalid_request", "{value}: {detail}");
            assert!(detail.contains(name), "{value}: {detail}");
        }
        let largest = bar(mesher, 5.0, name, &json!(u32::MAX));
        made("mesh", &largest, &fresh("mcp_limits_largest"));
    }
    let (kind, detail) = refused("mesh", &bar("inhouse", 5.0, "max_nodes", &json!(3)), &runs);
    assert_eq!(kind, "invalid_request");
    assert!(
        detail.contains("max_nodes: 3 must be at least 4"),
        "{detail}"
    );
    let (kind, detail) = refused(
        "mesh",
        &bar("gmsh", 5.0, "max_face_points", &json!(9)),
        &runs,
    );
    assert_eq!(kind, "invalid_request");
    let text = "max_face_points: mesher inhouse only";
    assert!(detail.contains(text), "{detail}");
    assert!(!runs.exists(), "a refused request makes no run");
}

/// Given the bar with nothing held; when 101 modes are asked for; then they are refused as today; with `max_modes` 101 they are found, in a
/// run that holds the limit, and the lowest of them are those of a run without it. More modes than the limit given are refused by its
/// name, and more than the model has by the solver.
/// oracle: reference the frequencies of the same bar without the limit
#[test]
fn the_most_modes_can_be_raised_and_lowered() {
    let runs = fresh("mcp_limits_modes");
    let mesh = made("mesh", &bar("gmsh", 10.0, "", &Value::Null), &runs);
    let request = |modes: Value, most: Value| {
        let mut request = json!({
            "mesh_run_id": mesh,
            "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33}},
            "density_kg_per_m3": {"gmsh:1": 2700.0},
            "rollers": [],
            "modes": modes
        });
        if !most.is_null() {
            request["max_modes"] = most;
        }
        request
    };
    let none = Value::Null;
    let (kind, detail) = refused("modal", &request(json!(101), none.clone()), &runs);
    assert_eq!(
        (kind, detail.as_str()),
        ("invalid_request", "modes must be at most 100, got 101")
    );
    let frequencies = |run: &str| {
        let bytes = std::fs::read(runs.join(run).join("modes.json")).expect("modes.json");
        let modes: Value = serde_json::from_slice(&bytes).expect("JSON");
        (modes["modes"].as_array().expect("modes").iter())
            .map(|m| m["frequency_Hz"].as_f64().expect("a number"))
            .collect::<Vec<_>>()
    };
    let many = made("modal", &request(json!(101), json!(101)), &runs);
    let few = made("modal", &request(json!(12), none.clone()), &runs);
    let (many_hz, few_hz) = (frequencies(&many), frequencies(&few));
    assert_eq!((many_hz.len(), few_hz.len()), (101, 12));
    let close = rumi_core::tolerance::MODAL_RESIDUAL.ratio().value();
    for (a, b) in many_hz.iter().zip(&few_hz) {
        assert!((a - b).abs() <= close * b, "{a} against {b}");
    }
    let held: Value =
        serde_json::from_slice(&std::fs::read(runs.join(&many).join("manifest.json")).unwrap())
            .unwrap();
    assert!(held["inputs"].get("max_modes").is_some(), "{held}");
    assert_ne!(made("modal", &request(json!(12), json!(100)), &runs), few);

    let (kind, detail) = refused("modal", &request(json!(4), json!(3)), &runs);
    assert_eq!(kind, "invalid_request");
    assert_eq!(
        detail,
        "modes must be at most 3, the max_modes given, got 4"
    );
    let (_, detail) = refused("modal", &request(json!(9_999), json!(u32::MAX)), &runs);
    assert!(detail.contains("free displacement components"), "{detail}");
    for value in [json!(0), json!(-1), json!(2.5), json!(1e10), json!("9")] {
        let (kind, detail) = refused("modal", &request(json!(1), value), &runs);
        assert_eq!(kind, "invalid_request", "{detail}");
        assert!(detail.contains("max_modes"), "{detail}");
    }
}
