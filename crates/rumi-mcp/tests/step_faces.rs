//! Spec E3-09 v2 and E8-01's `faces` field (roadmap row `step-faces`): the `mesh` tool names a STEP's faces by
//! geometry on the in-house path.
//! oracle: property same inputs give the same run id (ADR-0010 content hash); a request without `faces` names the run
//! it named before; spec E8-01 (error kinds and their order)

use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::units::{Point3, Vector3};
use rumi_mcp::call;
use rumi_mesh_inhouse::faces::{FaceQuery, GivenSurface};
use rumi_mesh_inhouse::{Spec, mesh_step, mesh_step_with_faces};
use serde_json::{Value, json};

/// A fresh scratch directory holding a copy of `fixtures/step/two_slab.step` without its face map.
fn slab(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    let to = dir.join("two_slab.step");
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step"),
        &to,
    )
    .expect("copy");
    to
}

fn plane_json(tag: &str, z: f64) -> Value {
    json!({"tag": tag, "surface": {"kind": "plane", "point_mm": [0.0, 0.0, z], "normal": [0.0, 0.0, 1.0]}})
}

fn plane(tag: &str, z: f64) -> FaceQuery {
    let mm = Length::new;
    FaceQuery {
        tag: tag.into(),
        surface: Some(GivenSurface::Plane {
            point: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(z),
            },
            normal: Vector3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(1.0),
            },
        }),
        at: None,
        solid: None,
    }
}

fn spec() -> Spec {
    Spec {
        max_edge: Length::new(5.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    }
}

/// Given a copy of `two_slab.step` and `mesh` requests at 5 mm, `mesher: inhouse`, with no `faces`, with an empty
/// one, and with the glass top and the metal bottom by their planes (one by its point instead); when `call` runs
/// them; then the requests without faces name `mesh_step`'s run, the one with faces names the run
/// `mesh_step_with_faces` names for the same typed queries, and its `faces` result lists the two tags.
#[test]
fn a_mesh_with_faces_is_the_core_call() {
    let step = slab("a_mesh_with_faces_is_the_core_call");
    let root = step.parent().unwrap().join("runs");
    let base = json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
    let plain = call("mesh", &base.to_string(), &root).expect("no faces");
    let (direct, _) = mesh_step(&step, &spec(), &root).expect("mesh_step");
    assert_eq!(plain.run_id, direct.id.as_str());
    let mut empty = base.clone();
    empty["faces"] = json!([]);
    assert_eq!(
        call("mesh", &empty.to_string(), &root)
            .expect("empty")
            .run_id,
        plain.run_id
    );

    let mut named = base.clone();
    named["faces"] = json!([
        plane_json("glass:top", 50.0),
        {"tag": "metal:bottom", "at_mm": [5.0, 5.0, 0.0], "solid": "metal"},
    ]);
    let out = call("mesh", &named.to_string(), &root).expect("faces");
    let mut bottom = plane("metal:bottom", 0.0);
    bottom.surface = None;
    bottom.at = Some(Point3 {
        x: Length::new(5.0),
        y: Length::new(5.0),
        z: Length::new(0.0),
    });
    bottom.solid = Some("metal".into());
    let (direct, mesh) =
        mesh_step_with_faces(&step, &spec(), &[plane("glass:top", 50.0), bottom], &root)
            .expect("mesh_step_with_faces");
    assert!(direct.hit);
    assert_eq!(out.run_id, direct.id.as_str());
    assert_ne!(out.run_id, plain.run_id);
    let faces: Vec<&str> = out.result["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(
        faces.contains(&"glass:top") && faces.contains(&"metal:bottom"),
        "{faces:?}"
    );
    assert_eq!(faces.len(), mesh.boundary.len());
}

fn kind(tool: &str, request: &Value, root: &Path) -> (String, String) {
    let e = call(tool, &request.to_string(), root).expect_err("refused");
    (e.kind.to_string(), e.detail)
}

/// Given `faces` entries with a bad tag or value, `faces` under `mesher: gmsh` or beside `parts`, each with a
/// `step_path` that does not exist; when `mesh` and `thermal_steady` run them; then each is `invalid_request`,
/// before the STEP is looked for (never `step_not_found`). Given the real STEP and a plane no face lies on
/// (z = 20 mm), the plane two faces lie on (z = 30 mm, where the slabs touch), a solid it does not hold, or the
/// shared face of one slab (bonded over its whole area, so no boundary triangle carries it); then each is
/// `unknown_face`.
#[test]
fn bad_faces_are_refused_before_the_step_and_misses_are_unknown_face() {
    let step = slab("bad_faces_are_refused_before_the_step");
    let root = step.parent().unwrap().join("runs");
    let missing = "/nonexistent/rumi-step-faces/a.step";
    let with = |faces: Value| json!({"step_path": missing, "size_mm": 5.0, "order": "linear", "mesher": "inhouse", "faces": faces});
    for (request, needle) in [
        (with(json!([plane_json("brep:0", 0.0)])), "brep:"),
        (
            with(json!([plane_json("a", 0.0), plane_json("a", 50.0)])),
            "twice",
        ),
        (with(json!([{"tag": "a"}])), "give a surface"),
        (
            with(
                json!([{"tag": "a", "surface": {"kind": "sphere", "centre_mm": [0.0, 0.0, 0.0], "radius_mm": -1.0}}]),
            ),
            "radius",
        ),
        (
            with(
                json!([{"tag": "a", "surface": {"kind": "cone", "apex_mm": [0.0, 0.0, 0.0], "axis": [0.0, 0.0, 1.0], "half_angle_rad": 2.0}}]),
            ),
            "half angle",
        ),
        (
            with(json!([{"tag": "a", "surface": {"kind": "torus"}}])),
            "torus",
        ),
        (
            json!({"step_path": missing, "size_mm": 5.0, "order": "linear", "faces": [plane_json("a", 0.0)]}),
            "faces.json",
        ),
        (
            json!({"parts": [{"kind": "spacer", "name": "s", "inner_radius_mm": 9.0, "outer_radius_mm": 12.0, "length_mm": 2.5}],
                   "size_mm": 5.0, "order": "linear", "mesher": "inhouse", "faces": [plane_json("a", 0.0)]}),
            "parts",
        ),
    ] {
        let (k, detail) = kind("mesh", &request, &root);
        assert_eq!(k, "invalid_request", "{request}: {detail}");
        assert!(detail.contains(needle), "{needle}: {detail}");
        let thermal = json!({
            "mesh": request,
            "fixed": [{"axis": "z", "at_mm": 0.0, "t_k": 300.0}],
            "conductivity_w_per_m_k": {"metal": 1.0, "glass": 1.0}
        });
        let (k, detail) = kind("thermal_steady", &thermal, &root);
        assert_eq!(k, "invalid_request", "thermal {request}: {detail}");
    }
    let real = |faces: Value| json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse", "faces": faces});
    for faces in [
        json!([plane_json("a", 20.0)]),
        json!([plane_json("a", 30.0)]),
        json!([{"tag": "a", "at_mm": [5.0, 5.0, 50.0], "solid": "brass"}]),
        json!([{"tag": "a", "surface": {"kind": "plane", "point_mm": [0.0, 0.0, 30.0], "normal": [0.0, 0.0, 1.0]}, "solid": "metal"}]),
    ] {
        let (k, detail) = kind("mesh", &real(faces.clone()), &root);
        assert_eq!(k, "unknown_face", "{faces}: {detail}");
    }
}
