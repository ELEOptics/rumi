//! O1 (plan #453): a uniform-temperature thermal run of the scripted triplet (`fixtures/step/triplet.step`)
//! drives a static solve on one roller and two point mounts, giving T = 313.15 K and stress-free free
//! expansion u = α·ΔT·(x − 14.5, y, z + 1.914) at every node, the optical faces `opt:0` ... `opt:5` included.
//!
//! oracle: closed-form uniform temperature (constant Dirichlet data, no source) and free expansion about the
//! mounts: one α in every region gives zero elastic strain whatever E, and Tet4 holds the linear field
//! exactly (plan #4, O2).
//!
//! O2 (plan #453, `triplet_run_exports_fields_on_optical_faces`): the triplet at 1 mm with real materials
//! (6061-T6 barrel, N-BK7 lenses), the barrel bottom held at 293.15 K and its top at 313.15 K. A thermal run
//! chains into a structural run on O1's mounts, and both runs' `export.json` carry fields on `opt:0` ... `opt:5`.
//!
//! oracle: spec ADR-0018 and `crates/rumi-mesh/schema/export.schema.json` (the export's keys and shape);
//! property: steady-state energy balance (no source: heat in equals heat out).

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount, StaticInput, run_static};
use serde_json::Value;

use common::{read_json, upstream_of};

/// The barrel's end planes, mm (`fixtures/step/triplet.py`): the roller plane and the far end.
const Z_BOTTOM: f64 = -1.914;
const Z_TOP: f64 = 19.5;
/// The barrel vertices the point mounts sit on, mm: (x, 0, `Z_BOTTOM`).
const X_OUTER: f64 = 14.5;
const X_INNER: f64 = 11.715;

#[test]
fn triplet_uniform_heating_expands_freely() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("triplet_run");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_ref, t) = (293.15, 313.15);
    let dt = t - t_ref;
    let alpha = 2.3e-5;
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };

    // Uniform 313.15 K: both barrel end planes at the same temperature, one conductivity.
    let hot = Temperature::new(t);
    let k: BTreeMap<String, Conductivity> = ["barrel", "lens1", "lens2", "lens3"]
        .iter()
        .map(|r| (r.to_string(), Conductivity::new(1.0)))
        .collect();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(2.0),
        &[(plane(Z_BOTTOM), hot), (plane(Z_TOP), hot)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    // One α, E by region: zero elastic strain whatever E.
    let material = |e: f64, nu: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("barrel", material(69e9, 0.33)),
        ("lens1", material(82e9, 0.21)),
        ("lens2", material(60e9, 0.22)),
        ("lens3", material(90e9, 0.25)),
    ]
    .into_iter()
    .map(|(r, m)| (r.to_string(), m))
    .collect();

    // A roller (z) on the bottom plane; point mounts on two barrel vertices fix x, y and the rotation about z.
    let point = |x: f64| Point3 {
        x: Length::new(x),
        y: Length::new(0.0),
        z: Length::new(Z_BOTTOM),
    };
    let zero = Some(Length::new(0.0));
    let mounts = [
        Mount::Point {
            at: point(X_OUTER),
            u: [zero, zero, None],
        },
        Mount::Point {
            at: point(X_INNER),
            u: [None, zero, None],
        },
    ];
    let rollers = [(plane(Z_BOTTOM), Axis::Z)];
    let run = run_static(
        &thermal,
        &StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &mounts,
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let thermal_dir = runs_root.join(thermal.as_str());
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", thermal_dir.display());
    println!("structural run: {}", dir.display());
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    let want_u = |xyz: [f64; 3]| {
        [
            alpha * dt * (xyz[0] - X_OUTER),
            alpha * dt * xyz[1],
            alpha * dt * (xyz[2] - Z_BOTTOM),
        ]
    };
    let xyz_of = |v: &Value| -> [f64; 3] {
        std::array::from_fn(|i| v["xyz_mm"][i].as_f64().expect("xyz_mm"))
    };
    let (mut max_t_all, mut max_u_all): (f64, f64) = (0.0, 0.0);
    let (mut max_t_opt, mut max_u_opt): (f64, f64) = (0.0, 0.0);

    // Every node of both nodal.json files: T from the thermal run, u from the structural run. The mounts sit
    // off the optical faces, so a wrong mount shows there.
    let thermal_nodal = read_json(&thermal_dir.join("nodal.json"));
    let thermal_nodes = thermal_nodal
        .as_array()
        .expect("thermal nodal.json is an array");
    assert!(!thermal_nodes.is_empty());
    for n in thermal_nodes {
        let te = (n["T_K"].as_f64().expect("T_K") - t).abs();
        max_t_all = max_t_all.max(te);
        assert!(
            te <= tolerances::TEMPERATURE_K,
            "node {}: T off by {te} K",
            n["id"]
        );
    }
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert_eq!(nodes.len(), thermal_nodes.len(), "one mesh, one node count");
    for n in nodes {
        let want = want_u(xyz_of(n));
        for (i, w) in want.iter().enumerate() {
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            max_u_all = max_u_all.max((u - w).abs());
            assert!(
                (u - w).abs() <= tolerances::DISPLACEMENT_MM,
                "node {} component {i}: u = {u} mm, want {w} mm",
                n["id"]
            );
        }
    }

    // The optical faces of each run's export.json (the file phos-core reads, ADR-0018).
    for (label, run_dir) in [("thermal", &thermal_dir), ("structural", &dir)] {
        let export = read_json(&run_dir.join("export.json"));
        let faces = export["faces"].as_object().expect("export.json faces");
        for k in 0..6 {
            let tag = format!("opt:{k}");
            let face = faces.get(&tag).unwrap_or_else(|| {
                panic!("{label} export.json has no {tag}; has {:?}", faces.keys())
            });
            let count = face["nodes"].as_array().expect("nodes").len();
            assert!(count > 0, "{label} {tag}: no nodes");
            let xyz = face["xyz_mm"].as_array().expect("xyz_mm");
            assert_eq!(xyz.len(), count, "{label} {tag}: xyz_mm length");
            if label == "thermal" {
                let ts = face["T_K"].as_array().expect("thermal T_K");
                assert_eq!(ts.len(), count, "{label} {tag}: T_K length");
                for v in ts {
                    let te = (v.as_f64().expect("T_K") - t).abs();
                    max_t_opt = max_t_opt.max(te);
                    assert!(te <= tolerances::TEMPERATURE_K, "{tag}: T off by {te} K");
                }
            } else {
                let us = face["u_mm"].as_array().expect("structural u_mm");
                assert_eq!(us.len(), count, "{label} {tag}: u_mm length");
                for (p, u) in xyz.iter().zip(us) {
                    let want = want_u(std::array::from_fn(|i| p[i].as_f64().expect("xyz")));
                    for (i, w) in want.iter().enumerate() {
                        let got = u[i].as_f64().expect("u_mm");
                        max_u_opt = max_u_opt.max((got - w).abs());
                        assert!(
                            (got - w).abs() <= tolerances::DISPLACEMENT_MM,
                            "{tag} component {i}: u = {got} mm, want {w} mm"
                        );
                    }
                }
            }
        }
    }
    println!("largest |T - 313.15|: all nodes {max_t_all:e} K, opt faces {max_t_opt:e} K");
    println!(
        "largest |u - alpha dT (x - 14.5, y, z + 1.914)|: all nodes {max_u_all:e} mm, opt faces {max_u_opt:e} mm"
    );
}

/// N-BK7 by value, Schott "Optical Glass Data Sheets" (N-BK7, 517642.251, datasheet of 2023): E = 82 GPa,
/// nu = 0.206, alpha(-30 to 70 C) = 7.1e-6 /K, lambda (90 C, SCHOTT TIE-31 section 8) = 1.114 W/(m K).
fn n_bk7() -> (ElasticMaterial, Conductivity) {
    (
        ElasticMaterial {
            e: Stress::new(82e9),
            nu: Ratio::new(0.206),
            alpha: Cte::new(7.1e-6),
        },
        Conductivity::new(1.114),
    )
}

/// The keys of `schema`'s `properties` object at `path` (a JSON pointer).
fn schema_keys(schema: &Value, pointer: &str) -> Vec<String> {
    schema
        .pointer(pointer)
        .and_then(Value::as_object)
        .unwrap_or_else(|| panic!("schema has no object at {pointer}"))
        .keys()
        .cloned()
        .collect()
}

/// The keys of the object `v` that `allowed` lacks.
fn extra_keys(v: &Value, allowed: &[String]) -> Vec<String> {
    v.as_object()
        .expect("object")
        .keys()
        .filter(|k| !allowed.contains(k))
        .cloned()
        .collect()
}

// oracle: spec ADR-0018 and `crates/rumi-mesh/schema/export.schema.json`; property: steady-state energy
// balance (no source: heat in equals heat out).
#[test]
fn triplet_run_exports_fields_on_optical_faces() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step");
    let schema_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rumi-mesh/schema/export.schema.json");
    let schema = read_json(&schema_path);
    let top_keys = schema_keys(&schema, "/properties");
    let face_keys = schema_keys(&schema, "/definitions/FaceField/properties");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("triplet_run_o2");
    let _ = std::fs::remove_dir_all(&runs_root);
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };

    // The barrel: 6061-T6 from the cited record at the reference temperature; the lenses: N-BK7.
    let t_ref = Temperature::new(293.15);
    let al = rumi_materials::lookup("6061-T6", t_ref).expect("6061-T6 at 293.15 K");
    let (glass, glass_k) = n_bk7();
    let k: BTreeMap<String, Conductivity> = [
        ("barrel", al.k),
        ("lens1", glass_k),
        ("lens2", glass_k),
        ("lens3", glass_k),
    ]
    .into_iter()
    .map(|(r, k)| (r.to_string(), k))
    .collect();
    let materials: BTreeMap<String, ElasticMaterial> = [
        (
            "barrel",
            ElasticMaterial {
                e: al.e,
                nu: al.nu,
                alpha: al.alpha,
            },
        ),
        ("lens1", glass),
        ("lens2", glass),
        ("lens3", glass),
    ]
    .into_iter()
    .map(|(r, m)| (r.to_string(), m))
    .collect();

    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(1.0),
        &[
            (plane(Z_BOTTOM), Temperature::new(293.15)),
            (plane(Z_TOP), Temperature::new(313.15)),
        ],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    let point = |x: f64| Point3 {
        x: Length::new(x),
        y: Length::new(0.0),
        z: Length::new(Z_BOTTOM),
    };
    let zero = Some(Length::new(0.0));
    let mounts = [
        Mount::Point {
            at: point(X_OUTER),
            u: [zero, zero, None],
        },
        Mount::Point {
            at: point(X_INNER),
            u: [None, zero, None],
        },
    ];
    let rollers = [(plane(Z_BOTTOM), Axis::Z)];
    let run = run_static(
        &thermal,
        &StaticInput {
            t_ref,
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &mounts,
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let thermal_dir = runs_root.join(thermal.as_str());
    let dir = runs_root.join(run.as_str());
    println!(
        "thermal export.json: {}",
        thermal_dir.join("export.json").display()
    );
    println!(
        "structural export.json: {}",
        dir.join("export.json").display()
    );

    // The mesh run, the thermal run's one upstream.
    let mesh_id = upstream_of(&read_json(&thermal_dir.join("manifest.json"))).to_string();

    for (label, run_dir, id, want_upstream) in [
        (
            "thermal",
            &thermal_dir,
            thermal.as_str(),
            vec![mesh_id.clone()],
        ),
        (
            "structural",
            &dir,
            run.as_str(),
            vec![thermal.as_str().to_string(), mesh_id.clone()],
        ),
    ] {
        let json = read_json(&run_dir.join("export.json"));
        let export: rumi_mesh::FieldExport = serde_json::from_value(json.clone())
            .unwrap_or_else(|e| panic!("{label} export.json does not parse: {e}"));
        assert_eq!(export.version, 1, "{label} version");
        assert_eq!(export.frame, "step", "{label} frame");
        assert_eq!(export.run, id, "{label} run id");
        assert_eq!(export.upstream, want_upstream, "{label} upstream chain");

        let extra = extra_keys(&json, &top_keys);
        assert!(
            extra.is_empty(),
            "{label} export.json keys outside the schema: {extra:?}"
        );
        for (tag, face) in json["faces"].as_object().expect("faces") {
            let extra = extra_keys(face, &face_keys);
            assert!(
                extra.is_empty(),
                "{label} {tag}: keys outside the schema: {extra:?}"
            );
        }
        for k in 0..6 {
            let tag = format!("opt:{k}");
            let face = export
                .faces
                .get(&tag)
                .unwrap_or_else(|| panic!("{label} has no {tag}; has {:?}", export.faces.keys()));
            let count = face.nodes.len();
            assert!(count > 0, "{label} {tag}: no nodes");
            assert_eq!(face.xyz_mm.len(), count, "{label} {tag}: xyz_mm length");
            let field_len = if label == "thermal" {
                face.t_k.as_ref().map(Vec::len)
            } else {
                face.u_mm.as_ref().map(Vec::len)
            };
            assert_eq!(field_len, Some(count), "{label} {tag}: field length");
        }
    }

    // Steady and source-free: the heat in at the hot end equals the heat out at the cold end.
    let reactions = read_json(&thermal_dir.join("reactions.json"));
    let q: Vec<f64> = reactions
        .as_object()
        .expect("reactions.json is an object")
        .values()
        .map(|v| v.as_f64().expect("heat flow"))
        .collect();
    assert_eq!(q.len(), 2, "two reactions: {reactions}");
    let larger = q[0].abs().max(q[1].abs());
    println!("reactions: {q:?} W, sum {:e} W", q[0] + q[1]);
    assert!(larger > 0.0, "no heat flows");
    assert!(
        (q[0] + q[1]).abs() <= tolerances::HEAT_FLOW_REL * larger,
        "heat in {} W, out {} W",
        q[0],
        q[1]
    );
}
