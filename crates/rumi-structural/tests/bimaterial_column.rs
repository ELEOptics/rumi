//! O2 (plan #60): linear thermo-elasticity with a material per part. The O1 fixture (`metal` under
//! `glass`, bonded on z = 30 mm) at a uniform 320 K against t_ref = 300 K, on rollers at the base and on
//! all four sides, expands along z only, each part at its own α.
//!
//! oracle: closed-form laterally constrained bimaterial column with ν = 0: u_x = u_y = 0 and
//! u_z = α_m·ΔT·z below the interface, α_m·ΔT·L_m + α_g·ΔT·(z − L_m) above it. With ν = 0, σ_zz
//! depends on ε_zz alone, so σ_zz = 0 gives ε_zz = αΔT in each part; the side rollers carry the uniform
//! σ_xx = σ_yy = −EαΔT per part, and the interface (normal z) carries no traction, so the 1D solution
//! satisfies the 3D equations exactly; it is piecewise linear with the interface a mesh face, so Tet4
//! reproduces it to round-off.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, Error, HeatGeneration, Length, Ratio, Stress, Temperature,
};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, run_static};

use common::{read_json, upstream_of};
use serde_json::Value;

#[test]
fn bimaterial_column() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bimaterial_column");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_ref, t) = (300.0, 320.0);
    let dt = t - t_ref;
    let (l_m, l_g, side) = (30.0, 20.0, 10.0);
    // E in Pa, α in 1/K; ν = 0 for the exact 1D solution.
    let (e_m, alpha_m) = (70e9, 23e-6);
    let (e_g, alpha_g) = (80e9, 7e-6);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Uniform 320 K: both ends at the same temperature.
    let hot = Temperature::new(t);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, l_m + l_g), hot)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    // Rollers on the base (u_z) and on all four sides (u_x, u_y): lateral expansion is held.
    let rollers = [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::X, side), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
        (plane(Axis::Y, side), Axis::Y),
    ];
    let materials: BTreeMap<String, ElasticMaterial> = [
        (
            "metal".to_string(),
            ElasticMaterial {
                e: Stress::new(e_m),
                nu: Ratio::new(0.0),
                alpha: Cte::new(alpha_m),
            },
        ),
        (
            "glass".to_string(),
            ElasticMaterial {
                e: Stress::new(e_g),
                nu: Ratio::new(0.0),
                alpha: Cte::new(alpha_g),
            },
        ),
    ]
    .into();

    // A region with no material, and a material for no region, are each an error naming it.
    let material_error =
        |materials: &BTreeMap<String, ElasticMaterial>, name: &str| match run_static(
            &thermal,
            &rumi_structural::StaticInput {
                t_ref: Temperature::new(t_ref),
                materials,
                body_force: [BodyForce::default(); 3],
                rollers: &rollers,
                mounts: &[],
                nodal_stress: false,
            },
            &rumi_structural::StaticOptions::default(),
            &runs_root,
        ) {
            Err(Error::Failed { what, detail }) => {
                assert_eq!(what, "material", "{detail}");
                assert!(detail.contains(name), "want {name} in {detail}");
                detail
            }
            other => {
                panic!("want Error::Failed {{ what: \"material\" }} naming {name}, got {other:?}")
            }
        };
    let mut no_glass = materials.clone();
    no_glass.remove("glass");
    material_error(&no_glass, "glass");
    let mut typo = materials.clone();
    typo.insert("glas".to_string(), materials["glass"]);
    let detail = material_error(&typo, "glas");
    // `glas` is in `glass`: the detail must name the unused key, not the region.
    assert!(!detail.contains("glass"), "{detail}");

    let run = run_static(
        &thermal,
        &rumi_structural::StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    assert!(
        dir.join("result.vtk").is_file(),
        "result.vtk in {}",
        dir.display()
    );

    // Every node: u = (0, 0, u_z(z)), u_z piecewise linear with its kink at the interface.
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut max_err: f64 = 0.0;
    for n in nodes {
        let z = n["xyz_mm"][2].as_f64().expect("xyz_mm");
        let u_z = if z <= l_m {
            alpha_m * dt * z
        } else {
            alpha_m * dt * l_m + alpha_g * dt * (z - l_m)
        };
        for (i, want) in [0.0, 0.0, u_z].into_iter().enumerate() {
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            max_err = max_err.max((u - want).abs());
            assert!(
                (u - want).abs() <= tolerances::DISPLACEMENT_MM,
                "node {} at z = {z} mm, component {i}: u = {u} mm, want {want} mm",
                n["id"]
            );
        }
    }
    println!("max nodal error: {max_err:e} mm");

    // Provenance: structural -> thermal -> mesh.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(manifest["tool"], "rumi-structural");
    let thermal_id = upstream_of(&manifest);
    assert_eq!(thermal_id, thermal.as_str());
    let thermal_m = read_json(&runs_root.join(thermal_id).join("manifest.json"));
    assert_eq!(thermal_m["tool"], "rumi-thermal");
    let mesh_m = read_json(
        &runs_root
            .join(upstream_of(&thermal_m))
            .join("manifest.json"),
    );
    assert_eq!(mesh_m["tool"], "gmsh");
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

#[test]
fn export_matches_nodal() {
    // O3 (plan #60): the O2 run's export.json, per ADR-0018.
    // oracle: spec ADR-0018 and its committed JSON Schema; property every export value equals the
    // run's nodal.json value at that node.
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bimaterial_column_export");
    let _ = std::fs::remove_dir_all(&runs_root);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };
    let hot = Temperature::new(320.0);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, 50.0), hot)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let material = |e: f64, alpha: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(0.0),
        alpha: Cte::new(alpha),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material(70e9, 23e-6)),
        ("glass".to_string(), material(80e9, 7e-6)),
    ]
    .into();
    let run = run_static(
        &thermal,
        &rumi_structural::StaticInput {
            t_ref: Temperature::new(300.0),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &[
                (plane(Axis::Z, 0.0), Axis::Z),
                (plane(Axis::X, 0.0), Axis::X),
                (plane(Axis::X, 10.0), Axis::X),
                (plane(Axis::Y, 0.0), Axis::Y),
                (plane(Axis::Y, 10.0), Axis::Y),
            ],
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());

    let schema = export_schema();
    let export = read_json(&dir.join("export.json"));
    assert_keys("export.json", &export, &schema);
    let _: rumi_mesh::FieldExport =
        serde_json::from_value(export.clone()).expect("export.json parses into FieldExport");
    assert_eq!(export["version"], 1);
    assert_eq!(export["run"], run.as_str());
    assert_eq!(export["frame"], "step");
    // The upstream chain, nearest first: structural -> thermal -> mesh.
    let thermal_m = read_json(&runs_root.join(thermal.as_str()).join("manifest.json"));
    let mesh_id = upstream_of(&thermal_m);
    let mesh_m = read_json(&runs_root.join(mesh_id).join("manifest.json"));
    assert!(mesh_m["upstream"].as_array().expect("upstream").is_empty());
    assert_eq!(
        export["upstream"],
        serde_json::json!([thermal.as_str(), mesh_id])
    );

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
            face.get("T_K").is_none(),
            "{tag}: a structural run has no T_K"
        );
        let nodes = face["nodes"].as_array().expect("nodes");
        assert!(!nodes.is_empty(), "{tag} has nodes");
        let (xyz, u) = (&face["xyz_mm"], &face["u_mm"]);
        assert_eq!(xyz.as_array().expect("xyz_mm").len(), nodes.len(), "{tag}");
        assert_eq!(u.as_array().expect("u_mm").len(), nodes.len(), "{tag}");
        for (i, n) in nodes.iter().enumerate() {
            let n = n.as_u64().expect("node id") as usize;
            assert_eq!(nodal[n]["id"], n, "nodal.json is in id order");
            assert_eq!(xyz[i], nodal[n]["xyz_mm"], "{tag} node {n} xyz_mm");
            assert_eq!(u[i], nodal[n]["u_mm"], "{tag} node {n} u_mm");
        }
    }
}
