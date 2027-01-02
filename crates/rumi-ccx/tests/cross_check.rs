//! O4 and O5 (plan #472) and O2 (plan #3128): rumi and the pinned CalculiX 2.23 agree on one mesh, for the bar
//! (Tet4 thermal, Tet10 static) and the lens assembly (Tet4, both). Each test meshes first, runs rumi, and gives
//! CalculiX the mesh rumi's run read, with rumi's selections and its nodal T.
//!
//! oracle: reference CalculiX 2.23 (ADR-0016), a subprocess exchanging files
//! (`agent_docs/oracles/calculix.md`); both codes integrate every term here exactly, so they differ by
//! round-off and `.dat` print precision (`rumi_core::tolerance::XCHECK_T`, `XCHECK_U_REL`). The transient test
//! (O2) differs: its gap is rumi's lumped capacity matrix against CalculiX's consistent one, bounded by
//! `TRANSIENT_XCHECK_T`, not round-off.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_ccx::{
    Axis, Convection, ElasticMaterial, FacePlane, Mount, StaticCase, ThermalCase, TransientCase,
    run_static, run_thermal, run_thermal_transient,
};
use rumi_core::tolerance::{TRANSIENT_XCHECK_T, XCHECK_T, XCHECK_U_REL};
use rumi_core::{
    BodyForce, Conductivity, Cte, Density, HeatGeneration, HeatTransferCoeff, Length, Point3,
    Ratio, SpecificHeat, Stress, Temperature, Time,
};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use serde_json::Value;

/// The barrel planes of `triplet.step`, mm, and the mount vertices (`rumi-structural/tests/triplet_run.rs`).
const Z_BOTTOM: f64 = -1.914;
const Z_TOP: f64 = 19.5;
const X_OUTER: f64 = 14.5;
const X_INNER: f64 = 11.715;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

fn plane(axis: Axis, at: f64) -> FacePlane {
    FacePlane {
        axis,
        at: Length::new(at),
    }
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The mesh a rumi run read: its one upstream mesh run, opened.
fn mesh_of(run: &rumi_jobs::RunId, runs_root: &Path) -> VolumeMesh {
    let manifest = read_json(&runs_root.join(run.as_str()).join("manifest.json"));
    let up = manifest["upstream"].as_array().expect("upstream");
    assert_eq!(up.len(), 1, "one upstream mesh run: {up:?}");
    let dir = runs_root.join(up[0].as_str().expect("upstream id"));
    rumi_mesh_gmsh::open_mesh(&dir).expect("open the mesh run")
}

/// rumi's nodal T by node id, from a thermal run's `nodal.json`.
fn rumi_t(run: &rumi_jobs::RunId, runs_root: &Path, n: usize) -> Vec<Temperature> {
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let mut t = vec![None; n];
    for node in nodal.as_array().expect("nodal.json is an array") {
        let id = node["id"].as_u64().expect("id") as usize;
        t[id] = Some(Temperature::new(node["T_K"].as_f64().expect("T_K")));
    }
    t.into_iter()
        .map(|t| t.expect("every node has T"))
        .collect()
}

/// rumi's nodal u (mm) by node id, from a static run's `nodal.json`.
fn rumi_u(run: &rumi_jobs::RunId, runs_root: &Path, n: usize) -> Vec<[f64; 3]> {
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let mut u = vec![None; n];
    for node in nodal.as_array().expect("nodal.json is an array") {
        let id = node["id"].as_u64().expect("id") as usize;
        let v = &node["u_mm"];
        u[id] = Some([0, 1, 2].map(|i| v[i].as_f64().expect("u_mm")));
    }
    u.into_iter()
        .map(|u| u.expect("every node has u"))
        .collect()
}

/// max |T_a - T_b| in K.
fn max_dt(a: &[Temperature], b: &[Temperature]) -> f64 {
    assert_eq!(a.len(), b.len(), "node counts");
    a.iter()
        .zip(b)
        .map(|(a, b)| (a.value() - b.value()).abs())
        .fold(0.0, f64::max)
}

/// ‖u_a − u_b‖₂ / ‖u_b‖₂.
fn rel_du(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    assert_eq!(a.len(), b.len(), "node counts");
    let (mut diff, mut norm) = (0.0, 0.0);
    for (a, b) in a.iter().zip(b) {
        for i in 0..3 {
            diff += (a[i] - b[i]).powi(2);
            norm += b[i].powi(2);
        }
    }
    (diff / norm).sqrt()
}

fn check(name: &str, nodes_t: usize, dt: f64, nodes_u: usize, du: f64) {
    let (tol_t, tol_u) = (XCHECK_T.kelvin().value(), XCHECK_U_REL.ratio().value());
    println!("{name}: {nodes_t} Tet4 nodes, max |dT| {dt:.3e} K (tolerance {tol_t:e})");
    println!("{name}: {nodes_u} nodes, relative L2 |du| {du:.3e} (tolerance {tol_u:e})");
    assert!(dt <= tol_t, "{name}: max |dT| {dt} K > {tol_t} K");
    assert!(du <= tol_u, "{name}: relative L2 du {du} > {tol_u}");
}

/// The unit conversions the nodal CalculiX displacement carries: mm.
fn ccx_u(u: &[[Length; 3]]) -> Vec<[f64; 3]> {
    u.iter().map(|u| u.map(Length::value)).collect()
}

#[test]
fn bar_agrees_with_calculix() {
    let step = fixture("bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cross_check_bar");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_cold, t_hot, t_amb) = (293.15, 313.15, 293.15);
    let k = BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(167.0))]);
    let ends = [
        (plane(Axis::Z, 0.0), Temperature::new(t_cold)),
        (plane(Axis::Z, 100.0), Temperature::new(t_hot)),
    ];

    // Thermal: Tet4 at 5 mm, the four lateral faces under convection. The lateral `gmsh:` tags are the
    // boundary tags whose nodes all lie on x = 0, x = 10, y = 0 or y = 10 mm.
    let tet4 = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (_, meshed) = rumi_mesh_gmsh::mesh_step_spec(&step, &tet4, &runs_root).expect("mesh");
    let laterals = [
        plane(Axis::X, 0.0),
        plane(Axis::X, 10.0),
        plane(Axis::Y, 0.0),
        plane(Axis::Y, 10.0),
    ];
    let convection: Vec<Convection> = meshed
        .boundary
        .iter()
        .filter(|(_, tris)| {
            laterals
                .iter()
                .any(|p| tris.iter().flatten().all(|&n| p.contains(&meshed.nodes[n])))
        })
        .map(|(tag, _)| Convection {
            face: tag.clone(),
            h: HeatTransferCoeff::new(10.0),
            ambient: Temperature::new(t_amb),
        })
        .collect();
    assert_eq!(convection.len(), 4, "four lateral faces: {convection:?}");
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &tet4,
        &ends,
        &convection,
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("rumi thermal run");
    let mesh4 = mesh_of(&thermal, &runs_root);
    let t_rumi = rumi_t(&thermal, &runs_root, mesh4.nodes.len());
    let case = ThermalCase {
        fixed: ends.to_vec(),
        convection,
        k,
    };
    let ccx_t = run_thermal(&mesh4, &case, &runs_root).expect("ccx thermal run");
    println!(
        "calculix thermal run: {}",
        runs_root.join(ccx_t.run.as_str()).display()
    );
    let dt = max_dt(&t_rumi, &ccx_t.temperature);

    // Structural: Tet10 at 5 mm; rumi's thermal run with the two end temperatures only, so T is linear.
    let tet10 = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let thermal10 = rumi_thermal::run_steady_meshed(
        &step,
        &tet10,
        &ends,
        &[],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(167.0))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("rumi thermal run on Tet10");
    let mesh10 = mesh_of(&thermal10, &runs_root);
    let t10 = rumi_t(&thermal10, &runs_root, mesh10.nodes.len());
    let rho_g = 2700.0 * 9.81;
    let clamp = vec![
        (plane(Axis::Z, 0.0), Axis::X),
        (plane(Axis::Z, 0.0), Axis::Y),
        (plane(Axis::Z, 0.0), Axis::Z),
    ];
    let materials = BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(69e9),
            nu: Ratio::new(0.33),
            alpha: Cte::new(2.3e-5),
        },
    )]);
    let body_force = [
        BodyForce::new(-rho_g),
        BodyForce::new(0.0),
        BodyForce::new(0.0),
    ];
    let t_ref = Temperature::new(t_cold);
    let structural = rumi_structural::run_static(
        &thermal10,
        &rumi_structural::StaticInput {
            t_ref,
            materials: &materials,
            body_force,
            rollers: &clamp,
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("rumi structural run");
    let u_rumi = rumi_u(&structural, &runs_root, mesh10.nodes.len());
    let case = StaticCase {
        t_ref,
        materials,
        body_force,
        rollers: clamp,
        mounts: vec![],
    };
    let ccx_u_run = run_static(&mesh10, &case, &t10, &runs_root).expect("ccx static run");
    println!(
        "calculix static run: {}",
        runs_root.join(ccx_u_run.run.as_str()).display()
    );
    let du = rel_du(&u_rumi, &ccx_u(&ccx_u_run.u));
    check("bar", mesh4.nodes.len(), dt, mesh10.nodes.len(), du);
}

#[test]
fn triplet_agrees_with_calculix() {
    let step = fixture("triplet.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cross_check_triplet");
    let _ = std::fs::remove_dir_all(&runs_root);
    let t_ref = Temperature::new(293.15);
    let fixed = [
        (plane(Axis::Z, Z_BOTTOM), Temperature::new(293.15)),
        (plane(Axis::Z, Z_TOP), Temperature::new(313.15)),
    ];
    // 6061-T6 barrel from the cited record; N-BK7 lenses (Schott datasheet of 2023, as
    // `rumi-structural/tests/triplet_run.rs`).
    let al = rumi_materials::lookup("6061-T6", t_ref).expect("6061-T6 at 293.15 K");
    let glass = ElasticMaterial {
        e: Stress::new(82e9),
        nu: Ratio::new(0.206),
        alpha: Cte::new(7.1e-6),
    };
    let glass_k = Conductivity::new(1.114);
    let regions = ["barrel", "lens1", "lens2", "lens3"];
    let k: BTreeMap<String, Conductivity> = regions
        .iter()
        .map(|r| (r.to_string(), if *r == "barrel" { al.k } else { glass_k }))
        .collect();
    let materials: BTreeMap<String, ElasticMaterial> = regions
        .iter()
        .map(|r| {
            let m = if *r == "barrel" {
                ElasticMaterial {
                    e: al.e,
                    nu: al.nu,
                    alpha: al.alpha,
                }
            } else {
                glass
            };
            (r.to_string(), m)
        })
        .collect();

    let spec = MeshSpec {
        size: Length::new(2.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &spec,
        &fixed,
        &[],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("rumi thermal run");
    let mesh = mesh_of(&thermal, &runs_root);
    let t_rumi = rumi_t(&thermal, &runs_root, mesh.nodes.len());

    let point = |x: f64| Point3 {
        x: Length::new(x),
        y: Length::new(0.0),
        z: Length::new(Z_BOTTOM),
    };
    let zero = Some(Length::new(0.0));
    let mounts = vec![
        Mount::Point {
            at: point(X_OUTER),
            u: [zero, zero, None],
        },
        Mount::Point {
            at: point(X_INNER),
            u: [None, zero, None],
        },
    ];
    let rollers = vec![(plane(Axis::Z, Z_BOTTOM), Axis::Z)];
    let structural = rumi_structural::run_static(
        &thermal,
        &rumi_structural::StaticInput {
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
    .expect("rumi structural run");
    let u_rumi = rumi_u(&structural, &runs_root, mesh.nodes.len());

    let ccx_t = run_thermal(
        &mesh,
        &ThermalCase {
            fixed: fixed.to_vec(),
            convection: vec![],
            k,
        },
        &runs_root,
    )
    .expect("ccx thermal run");
    println!(
        "calculix thermal run: {}",
        runs_root.join(ccx_t.run.as_str()).display()
    );
    let case = StaticCase {
        t_ref,
        materials,
        body_force: [BodyForce::default(); 3],
        rollers,
        mounts,
    };
    let ccx_s = run_static(&mesh, &case, &t_rumi, &runs_root).expect("ccx static run");
    println!(
        "calculix static run: {}",
        runs_root.join(ccx_s.run.as_str()).display()
    );
    let dt = max_dt(&t_rumi, &ccx_t.temperature);
    let du = rel_du(&u_rumi, &ccx_u(&ccx_s.u));
    check("triplet", mesh.nodes.len(), dt, mesh.nodes.len(), du);
}

/// The bar's transient: rumi's `run_transient_on_mesh` against CalculiX's `*HEAT TRANSFER, DIRECT` on the
/// same Tet4 mesh (5 mm), from 293.15 K with z = 0 stepped to 313.15 K and the four lateral faces under a
/// film, at dt = 1 s and 0.25 s, every node at 10, 20 and 40 s. Prints the largest |dT| per dt and time.
///
/// oracle: reference CalculiX 2.23 (ADR-0016), plan #3128 O2.
#[test]
fn bar_transient_matches_calculix() {
    let step = fixture("bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cross_check_bar_transient");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_hot, t_amb) = (313.15, 293.15);
    let region = "gmsh:1".to_string();
    let k = BTreeMap::from([(region.clone(), Conductivity::new(167.0))]);
    let rho = BTreeMap::from([(region.clone(), Density::new(2330.0))]);
    let cp = BTreeMap::from([(region, SpecificHeat::new(700.0))]);
    let fixed = vec![(plane(Axis::Z, 0.0), Temperature::new(t_hot))];
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (mesh_run, mesh) = rumi_mesh_gmsh::mesh_step_spec(&step, &spec, &runs_root).expect("mesh");
    let laterals = [
        plane(Axis::X, 0.0),
        plane(Axis::X, 10.0),
        plane(Axis::Y, 0.0),
        plane(Axis::Y, 10.0),
    ];
    let convection: Vec<Convection> = mesh
        .boundary
        .iter()
        .filter(|(_, tris)| {
            laterals
                .iter()
                .any(|p| tris.iter().flatten().all(|&n| p.contains(&mesh.nodes[n])))
        })
        .map(|(tag, _)| Convection {
            face: tag.clone(),
            h: HeatTransferCoeff::new(10.0),
            ambient: Temperature::new(t_amb),
        })
        .collect();
    assert_eq!(convection.len(), 4, "four lateral faces: {convection:?}");
    let tol = TRANSIENT_XCHECK_T.kelvin().value();
    let times: Vec<Time> = [10.0, 20.0, 40.0].map(Time::new).to_vec();
    for dt in [1.0, 0.25] {
        let input = rumi_thermal::TransientRunInput {
            fixed: &fixed,
            convection: &convection,
            k: &k,
            q: HeatGeneration::default(),
            t0: Temperature::new(t_amb),
            dt: Time::new(dt),
            times: &times,
            rho: &rho,
            cp: &cp,
        };
        let rumi = rumi_thermal::run_transient_on_mesh(&mesh, &mesh_run.id, &input, &runs_root)
            .expect("rumi transient run");
        let case = TransientCase {
            fixed: fixed.clone(),
            convection: convection.clone(),
            k: k.clone(),
            density: rho.clone(),
            specific_heat: cp.clone(),
            t0: Temperature::new(t_amb),
            dt: Time::new(dt),
            times: times.clone(),
        };
        let ccx = run_thermal_transient(&mesh, &case, &runs_root).expect("ccx transient run");
        println!(
            "calculix transient run: {}",
            runs_root.join(ccx.run.as_str()).display()
        );
        assert_eq!(ccx.series.len(), times.len(), "one field per output time");
        for (time, (_, ccx_t)) in times.iter().zip(&ccx.series) {
            let nodal = read_json(
                &runs_root
                    .join(rumi.as_str())
                    .join("t")
                    .join(format!("{}", time.value()))
                    .join("nodal.json"),
            );
            let mut t_rumi = vec![None; mesh.nodes.len()];
            for node in nodal.as_array().expect("nodal.json is an array") {
                let id = node["id"].as_u64().expect("id") as usize;
                t_rumi[id] = Some(Temperature::new(node["T_K"].as_f64().expect("T_K")));
            }
            let t_rumi: Vec<Temperature> = t_rumi
                .into_iter()
                .map(|t| t.expect("every node has T"))
                .collect();
            let d = max_dt(&t_rumi, ccx_t);
            println!(
                "bar transient: dt {dt} s, t {} s: max |dT| {d:.3e} K (tolerance {tol:e})",
                time.value()
            );
            assert!(
                d <= tol,
                "dt {dt} s, t {} s: max |dT| {d} K > {tol} K",
                time.value()
            );
        }
    }
}
