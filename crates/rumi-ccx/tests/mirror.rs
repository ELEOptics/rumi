//! R12 (roadmap row `mirror-under-load`): the flat mirror of `fixtures/mirror/` on its three pads, under its
//! own weight and a 1 K front-to-back gradient, Tet10 at 5 mm. rumi and the pinned CalculiX solve the mesh
//! rumi's run read, with rumi's constraints and its nodal T.
//!
//! oracle: reference CalculiX 2.23 (ADR-0016), a subprocess exchanging files
//! (`agent_docs/oracles/calculix.md`), on the same mesh; the two differ by round-off, the `.dat` print
//! precision and, on the rim's curved elements, the quadrature rule (`rumi_core::tolerance::XCHECK_U_REL`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_ccx::{Axis, ElasticMaterial, FacePlane, Mount, StaticCase, run_static};
use rumi_core::tolerance::XCHECK_U_REL;
use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::StaticInput;
use serde_json::Value;

/// The mirror's radius, mm (`fixtures/mirror/mirror.py`).
const A_MM: f64 = 100.0;
const H_MM: f64 = 10.0;

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A run's `nodal.json` key (`T_K` or `u_mm`) by node id.
fn nodal(run: &rumi_jobs::RunId, runs_root: &Path, key: &str) -> Vec<Value> {
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    let mut out = vec![Value::Null; nodes.len()];
    for node in nodes {
        out[node["id"].as_u64().expect("id") as usize] = node[key].clone();
    }
    out
}

#[test]
fn mirror_on_three_pads_agrees_with_calculix() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mirror/mirror.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mirror_pads");
    let _ = std::fs::remove_dir_all(&runs_root);
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    // The front at T_ref, the back 1 K warmer.
    let t_ref = Temperature::new(293.15);
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &spec,
        &[(plane(0.0), t_ref), (plane(H_MM), Temperature::new(294.15))],
        &[],
        &BTreeMap::from([("mirror".to_string(), Conductivity::new(1.38))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("rumi thermal run");
    let manifest = read_json(&runs_root.join(thermal.as_str()).join("manifest.json"));
    let mesh_run = manifest["upstream"][0].as_str().expect("the mesh run");
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run)).expect("open the mesh run");
    assert!(!mesh.tet_mids.is_empty(), "a Tet10 mesh");

    // Fused-silica-like constants by value; gravity along −Z.
    let materials = BTreeMap::from([(
        "mirror".to_string(),
        ElasticMaterial {
            e: Stress::new(73e9),
            nu: Ratio::new(0.17),
            alpha: Cte::new(0.55e-6),
        },
    )]);
    let body_force = [
        BodyForce::new(0.0),
        BodyForce::new(0.0),
        BodyForce::new(-2200.0 * 9.81),
    ];
    // The three pads held in z; three rim vertices hold x, y and the rotation about z.
    let zero = Some(Length::new(0.0));
    let rim_point = |x: f64, y: f64, u| Mount::Point {
        at: Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        },
        u,
    };
    let mut mounts: Vec<Mount> = (0..3)
        .map(|k| Mount::Face {
            name: format!("mirror:pad{k}"),
            u: [None, None, zero],
        })
        .collect();
    mounts.push(rim_point(A_MM, 0.0, [None, zero, None]));
    mounts.push(rim_point(-A_MM, 0.0, [None, zero, None]));
    mounts.push(rim_point(0.0, A_MM, [zero, None, None]));

    let structural = rumi_structural::run_static(
        &thermal,
        &StaticInput {
            t_ref,
            materials: &materials,
            body_force,
            rollers: &[],
            mounts: &mounts,
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("rumi structural run");
    let u_rumi: Vec<[f64; 3]> = nodal(&structural, &runs_root, "u_mm")
        .iter()
        .map(|u| [0, 1, 2].map(|i| u[i].as_f64().expect("u_mm")))
        .collect();
    let temperature: Vec<Temperature> = nodal(&thermal, &runs_root, "T_K")
        .iter()
        .map(|t| Temperature::new(t.as_f64().expect("T_K")))
        .collect();
    assert_eq!(u_rumi.len(), mesh.nodes.len());

    let case = StaticCase {
        t_ref,
        materials,
        body_force,
        rollers: vec![],
        mounts,
    };
    let ccx = run_static(&mesh, &case, &temperature, &runs_root).expect("ccx static run");
    println!(
        "calculix static run: {}",
        runs_root.join(ccx.run.as_str()).display()
    );
    let (mut diff, mut norm) = (0.0, 0.0);
    for (a, b) in u_rumi.iter().zip(&ccx.u) {
        for i in 0..3 {
            diff += (a[i] - b[i].value()).powi(2);
            norm += b[i].value().powi(2);
        }
    }
    let du = (diff / norm).sqrt();
    let tol = XCHECK_U_REL.ratio().value();
    println!(
        "mirror on three pads: {} nodes, relative L2 |du| {du:.3e} (tolerance {tol:e})",
        mesh.nodes.len()
    );
    assert!(du <= tol, "relative L2 du {du} > {tol}");
}
