//! O1 (plan #60): steady conduction through two bonded parts of different materials, `metal` under
//! `glass`, on one conformal Gmsh mesh, with a conductivity per part.
//!
//! oracle: closed-form series conduction through a composite wall (Incropera, *Fundamentals of Heat and
//! Mass Transfer*, ch. 3): T is linear in each part, the interface sits at
//! T_i = (T₀·k_m/L_m + T₁·k_g/L_g)/(k_m/L_m + k_g/L_g), and the heat flow is (T₁ − T₀)·A/(L_m/k_m + L_g/k_g).
//! Exact for Tet4: the solution is piecewise linear and the interface is a mesh face.

mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Conductivity, HeatGeneration, Length, Temperature};
use rumi_thermal::{Axis, FacePlane, run_steady_from_step};
use serde_json::Value;

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn z_of(xyz: &Value) -> f64 {
    xyz[2].as_f64().expect("xyz_mm[2] is a number")
}

#[test]
fn series_wall() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("two_slab");
    // k in W/(m·K), lengths in mm, the section A in m².
    let (t0, t1) = (300.0, 320.0);
    let (k_m, k_g) = (200.0, 1.0);
    let (l_m, l_g, area_m2) = (30.0, 20.0, 1e-4);
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(k_m)),
        ("glass".to_string(), Conductivity::new(k_g)),
    ]
    .into();

    let run = run_steady_from_step(
        &step,
        Length::new(5.0),
        &[
            (plane(0.0), Temperature::new(t0)),
            (plane(l_m + l_g), Temperature::new(t1)),
        ],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());

    // Every node: linear in each part, through the interface temperature.
    let (l_m_m, l_g_m) = (Length::new(l_m).m(), Length::new(l_g).m());
    let (g_m, g_g) = (k_m / l_m_m, k_g / l_g_m);
    let t_i = (t0 * g_m + t1 * g_g) / (g_m + g_g);
    println!("interface temperature: {t_i} K");
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut max_err: f64 = 0.0;
    for n in nodes {
        let z = z_of(&n["xyz_mm"]);
        let t = n["T_K"].as_f64().expect("T_K");
        let want = if z <= l_m {
            t0 + (t_i - t0) * z / l_m
        } else {
            t_i + (t1 - t_i) * (z - l_m) / l_g
        };
        max_err = max_err.max((t - want).abs());
        assert!(
            (t - want).abs() <= tolerances::SERIES_WALL_TEMPERATURE_K,
            "node {} at z = {z} mm: T = {t} K, want {want} K",
            n["id"]
        );
    }
    println!("max nodal error: {max_err:e} K");

    // End reactions: ±(T₁ − T₀)·A/(L_m/k_m + L_g/k_g), in W, opposite in sign.
    let tol = COINCIDENT.length().value();
    let fields = read_json(&dir.join("fields.json"));
    let fields = fields.as_object().expect("fields.json is an object");
    let tag_at = |z: f64| {
        fields
            .iter()
            .find(|(_, f)| {
                let xyz = f["xyz_mm"].as_array().expect("xyz_mm");
                !xyz.is_empty() && xyz.iter().all(|p| (z_of(p) - z).abs() <= tol)
            })
            .map(|(tag, _)| tag.clone())
            .unwrap_or_else(|| panic!("a tag on z = {z} mm: {:?}", fields.keys()))
    };
    let reactions = read_json(&dir.join("reactions.json"));
    let reaction = |z: f64| {
        let tag = tag_at(z);
        reactions[tag.as_str()]
            .as_f64()
            .unwrap_or_else(|| panic!("heat flow at {tag}"))
    };
    let (q0, q1) = (reaction(0.0), reaction(l_m + l_g));
    let want_q = (t1 - t0) * area_m2 / (l_m_m / k_m + l_g_m / k_g);
    for (z, q) in [(0.0, q0), (l_m + l_g, q1)] {
        assert!(
            (q.abs() - want_q).abs() <= tolerances::SERIES_WALL_HEAT_FLOW_REL * want_q,
            "Q at z = {z} mm = {q} W, want ±{want_q} W"
        );
    }
    assert!(
        q0 * q1 < 0.0,
        "end reactions {q0} W and {q1} W have one sign"
    );
}

/// The committed ADR-0018 schema (`crates/rumi-mesh/schema/export.schema.json`).
fn export_schema() -> Value {
    read_json(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rumi-mesh/schema/export.schema.json"),
    )
}

/// Asserts `obj` has every key `schema` requires and no key outside its `properties`.
fn assert_keys(what: &str, obj: &Value, schema: &Value) {
    let obj = obj
        .as_object()
        .unwrap_or_else(|| panic!("{what} is an object"));
    let props = schema["properties"].as_object().expect("schema properties");
    for key in schema["required"].as_array().expect("schema required") {
        let key = key.as_str().expect("required key");
        assert!(obj.contains_key(key), "{what} has no {key}");
    }
    for key in obj.keys() {
        assert!(
            props.contains_key(key),
            "{what} has {key}, not in the schema"
        );
    }
}

/// The run's upstream chain, nearest first, read from each run's `manifest.json`.
fn chain(runs_root: &Path, run: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut id = run.to_string();
    loop {
        let manifest = read_json(&runs_root.join(&id).join("manifest.json"));
        let up = manifest["upstream"].as_array().expect("upstream");
        match up.as_slice() {
            [] => return out,
            [one] => {
                id = one.as_str().expect("upstream id").to_string();
                out.push(id.clone());
            }
            _ => panic!("{id}: one upstream run, got {up:?}"),
        }
    }
}

#[test]
fn export_matches_nodal() {
    // O3 (plan #60): the O1 run's export.json, per ADR-0018.
    // oracle: spec ADR-0018 and its committed JSON Schema; property every export value equals the
    // run's nodal.json value at that node.
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("two_slab_export");
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(200.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let run = run_steady_from_step(
        &step,
        Length::new(5.0),
        &[
            (plane(0.0), Temperature::new(300.0)),
            (plane(50.0), Temperature::new(320.0)),
        ],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());

    let schema = export_schema();
    let export = read_json(&dir.join("export.json"));
    assert_keys("export.json", &export, &schema);
    let _: rumi_mesh::FieldExport =
        serde_json::from_value(export.clone()).expect("export.json parses into FieldExport");
    assert_eq!(export["version"], 1);
    assert_eq!(export["run"], run.as_str());
    assert_eq!(export["frame"], "step");
    let upstream: Vec<String> = export["upstream"]
        .as_array()
        .expect("upstream")
        .iter()
        .map(|u| u.as_str().expect("upstream id").to_string())
        .collect();
    assert_eq!(upstream, chain(&runs_root, run.as_str()));

    // Every boundary face, named or `gmsh:<id>`, as in fields.json.
    let faces = export["faces"].as_object().expect("faces");
    let fields = read_json(&dir.join("fields.json"));
    let tags: Vec<&String> = fields.as_object().expect("fields.json").keys().collect();
    assert_eq!(faces.keys().collect::<Vec<_>>(), tags);
    for name in ["glass:top", "metal:bottom"] {
        assert!(faces.contains_key(name), "{name} in {:?}", faces.keys());
    }

    // Every value equals nodal.json's at that node.
    let nodal = read_json(&dir.join("nodal.json"));
    let nodal = nodal.as_array().expect("nodal.json is an array");
    let face_schema = &schema["definitions"]["FaceField"];
    for (tag, face) in faces {
        assert_keys(tag, face, face_schema);
        assert!(
            face.get("u_mm").is_none(),
            "{tag}: a thermal run has no u_mm"
        );
        let nodes = face["nodes"].as_array().expect("nodes");
        assert!(!nodes.is_empty(), "{tag} has nodes");
        let (xyz, t) = (&face["xyz_mm"], &face["T_K"]);
        assert_eq!(xyz.as_array().expect("xyz_mm").len(), nodes.len(), "{tag}");
        assert_eq!(t.as_array().expect("T_K").len(), nodes.len(), "{tag}");
        for (i, n) in nodes.iter().enumerate() {
            let n = n.as_u64().expect("node id") as usize;
            assert_eq!(nodal[n]["id"], n, "nodal.json is in id order");
            assert_eq!(xyz[i], nodal[n]["xyz_mm"], "{tag} node {n} xyz_mm");
            assert_eq!(t[i], nodal[n]["T_K"], "{tag} node {n} T_K");
        }
    }
}
