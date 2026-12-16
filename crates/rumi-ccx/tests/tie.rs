//! Plan #3227, M2, O3: the tie matches CalculiX, on the same rows (`*EQUATION`) and against CalculiX's own
//! `*TIE`. The CalculiX side is `run_static_tied` / `run_thermal_tied`: the two `equation_rows_*` tests pass
//! the rows `rumi_fem::tie_rows` gives for the same tie (`*EQUATION` cards, no tie), `tie_card_*` passes the
//! tie (`*TIE`). rumi's thermal side is `run_steady_on_mesh_tied`.
//!
//! The bar (`rumi-structural/tests/tied_bar.rs`): 10 x 10 x 100 mm, block A (z 0..50, master mesh `s`) and
//! block B (z 50..100, 0.6 s, so the slave is the finer side), each meshed alone from `fixtures/tie/` and
//! joined by `rumi_mesh::merge`. B's z = 50 face is the slave, A's the master.
//!
//! oracle: reference CalculiX 2.23 `*EQUATION` and `*TIE` (ADR-0016, `agent_docs/oracles/calculix.md`); the
//! rows agree to round-off and print precision (`XCHECK_U_REL`, `XCHECK_T`), while CalculiX's own `*TIE`
//! agrees only within the tie's own change under a halving of `s` (ADR-0079, Consequences).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_ccx::{
    Axis, ElasticMaterial, FacePlane, Mount, StaticCase, ThermalCase, run_static_tied,
    run_thermal_tied,
};
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, XCHECK_T, XCHECK_U_REL};
use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{StaticInput, StaticOptions, Tie};
use serde_json::Value;

const STRAIN: f64 = 1e-4;
const LENGTH_MM: f64 = 100.0;
const T_REF: f64 = 300.0;

struct Bar {
    mesh: VolumeMesh,
    /// Block A's mesh run, the upstream of rumi's thermal run.
    mesh_run: rumi_jobs::RunId,
    bottom: String,
    top: String,
    slave: String,
    master: String,
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `mesh` with its region and every boundary tag under `name`, so two blocks merge (`merge` refuses a shared one).
fn relabel(mesh: &mut VolumeMesh, name: &str) {
    let tag = |t: &String| format!("{name}:{t}");
    mesh.regions.iter_mut().for_each(|r| *r = name.to_string());
    mesh.boundary = std::mem::take(&mut mesh.boundary)
        .into_iter()
        .map(|(t, v)| (tag(&t), v))
        .collect();
    mesh.boundary_mids = std::mem::take(&mut mesh.boundary_mids)
        .into_iter()
        .map(|(t, v)| (tag(&t), v))
        .collect();
    mesh.boundary_quads = std::mem::take(&mut mesh.boundary_quads)
        .into_iter()
        .map(|(t, v)| (tag(&t), v))
        .collect();
}

/// The one tag of `mesh` whose nodes all lie on z = `z`.
fn tag_at(mesh: &VolumeMesh, z: f64) -> String {
    let on = |tag: &&str| {
        mesh.face_nodes(tag, true)
            .iter()
            .all(|&n| (mesh.nodes[n].z.value() - z).abs() <= COINCIDENT.length().value())
    };
    let tags: Vec<&str> = mesh.face_tags().into_iter().filter(on).collect();
    assert_eq!(tags.len(), 1, "one face tag on z = {z}: {tags:?}");
    tags[0].to_string()
}

/// The tied bar with block A at `master_size` mm and block B at 0.6 × `master_size` mm (the finer, slave side).
fn tied_bar(order: ElementOrder, master_size: f64, runs_root: &Path) -> Bar {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tie");
    let block = |step: &str, size: f64| {
        let spec = MeshSpec {
            size: Length::new(size),
            order,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        rumi_mesh_gmsh::mesh_step_spec(&fixtures.join(step), &spec, runs_root).expect("mesh block")
    };
    let (run_a, mut a) = block("block_a.step", master_size);
    let (_, mut b) = block("block_b.step", 0.6 * master_size);
    relabel(&mut a, "A");
    relabel(&mut b, "B");
    let (bottom, master) = (tag_at(&a, 0.0), tag_at(&a, LENGTH_MM / 2.0));
    let (slave, top) = (tag_at(&b, LENGTH_MM / 2.0), tag_at(&b, LENGTH_MM));
    Bar {
        mesh: rumi_mesh::merge(&a, &b).expect("merge"),
        mesh_run: run_a.id,
        bottom,
        top,
        slave,
        master,
    }
}

fn plane(at: f64) -> FacePlane {
    FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    }
}

fn steel() -> BTreeMap<String, ElasticMaterial> {
    let m = ElasticMaterial {
        e: Stress::new(200e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(1.2e-5),
    };
    BTreeMap::from([("A".to_string(), m), ("B".to_string(), m)])
}

fn conductivity() -> BTreeMap<String, Conductivity> {
    BTreeMap::from([
        ("A".to_string(), Conductivity::new(50.0)),
        ("B".to_string(), Conductivity::new(50.0)),
    ])
}

/// rumi's thermal run holding both ends at `t_ref`, the upstream of a static run.
fn uniform_thermal(bar: &Bar, runs_root: &Path) -> rumi_jobs::RunId {
    let t = Temperature::new(T_REF);
    rumi_thermal::run_steady_on_mesh(
        &bar.mesh,
        &bar.mesh_run,
        &[(plane(0.0), t), (plane(LENGTH_MM), t)],
        &[],
        &conductivity(),
        HeatGeneration::default(),
        runs_root,
    )
    .expect("thermal run")
}

/// The load of O1: z = 0 held axially, z = 100 moved by the strain times the length, the 3-2-1 lateral points.
fn uniform_strain_mounts(bar: &Bar) -> Vec<Mount> {
    let zero = Some(Length::new(0.0));
    let point = |x: f64, u| Mount::Point {
        at: Point3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(0.0),
        },
        u,
    };
    vec![
        Mount::Face {
            name: bar.bottom.clone(),
            u: [None, None, zero],
        },
        Mount::Face {
            name: bar.top.clone(),
            u: [None, None, Some(Length::new(STRAIN * LENGTH_MM))],
        },
        point(0.0, [zero, zero, None]),
        point(10.0, [None, zero, None]),
    ]
}

/// Load (c) of row AR: a lateral body force 1e6 N/m^3, z = 0 clamped.
fn lateral_body_force_mounts(bar: &Bar) -> Vec<Mount> {
    let zero = Some(Length::new(0.0));
    vec![Mount::Face {
        name: bar.bottom.clone(),
        u: [zero, zero, zero],
    }]
}

fn rumi_u(run: &rumi_jobs::RunId, runs_root: &Path, n: usize) -> Vec<[f64; 3]> {
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let mut u = vec![None; n];
    for node in nodal.as_array().expect("nodal.json is an array") {
        let id = node["id"].as_u64().expect("id") as usize;
        u[id] = Some([0, 1, 2].map(|i| node["u_mm"][i].as_f64().expect("u_mm")));
    }
    u.into_iter()
        .map(|u| u.expect("every node has u"))
        .collect()
}

fn rumi_t(run: &rumi_jobs::RunId, runs_root: &Path, n: usize) -> Vec<f64> {
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let mut t = vec![None; n];
    for node in nodal.as_array().expect("nodal.json is an array") {
        let id = node["id"].as_u64().expect("id") as usize;
        t[id] = Some(node["T_K"].as_f64().expect("T_K"));
    }
    t.into_iter()
        .map(|t| t.expect("every node has T"))
        .collect()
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

/// How CalculiX is given the tie: as rumi's rows (`*EQUATION`) or as the tie (`*TIE`).
#[derive(Clone, Copy)]
enum Card {
    Equation,
    Tie,
}

/// rumi's tied static run of `bar` under `mounts` and `body_force`, and CalculiX's on the same model: both
/// nodal u in mm. The CalculiX run writes the tie as `*SURFACE` and `*TIE`.
fn static_pair(
    bar: &Bar,
    mounts: &[Mount],
    body_force: [BodyForce; 3],
    card: Card,
    runs_root: &Path,
) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let thermal = uniform_thermal(bar, runs_root);
    let materials = steel();
    let tie = Tie {
        slave: bar.slave.clone(),
        master: bar.master.clone(),
    };
    let t_ref = Temperature::new(T_REF);
    let run = rumi_structural::run_static(
        &thermal,
        &StaticInput {
            t_ref,
            materials: &materials,
            body_force,
            rollers: &[],
            mounts,
            nodal_stress: false,
        },
        &StaticOptions {
            mesh: Some(&bar.mesh),
            ties: std::slice::from_ref(&tie),
            ..Default::default()
        },
        runs_root,
    )
    .expect("rumi tied static run");
    let n = bar.mesh.nodes.len();
    let case = StaticCase {
        t_ref,
        materials,
        body_force,
        rollers: vec![],
        mounts: mounts.to_vec(),
    };
    let rows = match card {
        Card::Equation => {
            let interp = if bar.mesh.tet_mids.is_empty() {
                rumi_fem::Interp::Tri3
            } else {
                rumi_fem::Interp::Tri6
            };
            rumi_fem::tie_rows(&bar.mesh, &tie, interp, 3).expect("tie rows")
        }
        Card::Tie => vec![],
    };
    let ties = match card {
        Card::Equation => &[],
        Card::Tie => std::slice::from_ref(&tie),
    };
    let ccx = run_static_tied(&bar.mesh, &case, &vec![t_ref; n], &rows, ties, runs_root)
        .expect("ccx static run");
    let ccx_u = ccx.u.iter().map(|u| u.map(Length::value)).collect();
    (rumi_u(&run, runs_root, n), ccx_u)
}

#[test]
fn equation_rows_match_structural() {
    // oracle: reference CalculiX 2.23 *EQUATION cards written from rumi's rows; both integrate every term
    // exactly, so they differ by round-off and .dat print precision (XCHECK_U_REL)
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tie_equation_static");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(ElementOrder::Quadratic, 5.0, &runs_root);
    let tol = XCHECK_U_REL.ratio().value();
    let mut body = [BodyForce::default(); 3];
    for (name, mounts, force) in [
        ("O1 uniform strain", uniform_strain_mounts(&bar), body),
        ("load (c)", lateral_body_force_mounts(&bar), {
            body[0] = BodyForce::new(1e6);
            body
        }),
    ] {
        let (u_rumi, u_ccx) = static_pair(&bar, &mounts, force, Card::Equation, &runs_root);
        let du = rel_du(&u_rumi, &u_ccx);
        println!("{name}: relative L2 |du| {du:.3e} (tolerance {tol:e})");
        assert!(du <= tol, "{name}: relative L2 du {du} > {tol}");
    }
}

#[test]
fn equation_rows_match_thermal() {
    // oracle: reference CalculiX 2.23 *EQUATION cards (temperature, dof 11) written from rumi's rows; the
    // temperatures differ by round-off and .dat print precision (XCHECK_T)
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tie_equation_thermal");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(ElementOrder::Linear, 5.0, &runs_root);
    let ends = vec![
        (plane(0.0), Temperature::new(300.0)),
        (plane(LENGTH_MM), Temperature::new(400.0)),
    ];
    let k = conductivity();
    let tie = Tie {
        slave: bar.slave.clone(),
        master: bar.master.clone(),
    };
    // rumi's side: the tied thermal run
    let loads = rumi_thermal::SteadyLoads {
        fixed: &ends,
        fixed_faces: &[],
        convection: &[],
        flux: &[],
        power: &[],
        k: &k,
        q: HeatGeneration::default(),
        source: None,
    };
    let run = rumi_thermal::run_steady_on_mesh_tied(
        &bar.mesh,
        &bar.mesh_run,
        &loads,
        rumi_thermal::ExportDetail::Faces,
        &BTreeMap::new(),
        &[],
        std::slice::from_ref(&tie),
        &runs_root,
    )
    .expect("rumi thermal run");
    let n = bar.mesh.nodes.len();
    let t_rumi = rumi_t(&run, &runs_root, n);
    // the rows rumi's thermal run uses: one component on the corner nodes (`Tri3`)
    let rows = rumi_fem::tie_rows(&bar.mesh, &tie, rumi_fem::Interp::Tri3, 1).expect("tie rows");
    let case = ThermalCase {
        fixed: ends,
        convection: vec![],
        k,
    };
    let ccx = run_thermal_tied(&bar.mesh, &case, &rows, &[], &runs_root).expect("ccx thermal run");
    let dt = t_rumi
        .iter()
        .zip(&ccx.temperature)
        .map(|(a, b)| (a - b.value()).abs())
        .fold(0.0, f64::max);
    let tol = XCHECK_T.kelvin().value();
    println!("equation rows, thermal: {n} Tet4 nodes, max |dT| {dt:.3e} K (tolerance {tol:e})");
    assert!(dt <= tol, "max |dT| {dt} K > {tol} K");
    // The tie carries heat: on the slave face (z = 50) T is 350 K, not the 400 K of an untied block B.
    for &s in &bar.mesh.face_nodes(&bar.slave, true) {
        let t = ccx.temperature[s].value();
        assert!(
            (t - 350.0).abs() <= 0.1,
            "slave node {s}: T = {t} K, want 350 K"
        );
    }
}

/// The mean `u_x` of the free end (z = 100), mm.
fn free_end_mean_ux(bar: &Bar, u: &[[f64; 3]]) -> f64 {
    let nodes = bar.mesh.face_nodes(&bar.top, true);
    nodes.iter().map(|&n| u[n][0]).sum::<f64>() / nodes.len() as f64
}

#[test]
fn tie_card_within_the_halving() {
    // oracle: reference CalculiX 2.23 *TIE, ADJUST=NO, at s = 2.5 mm under load (c): its free-end mean u_x
    // differs from rumi's by at most rumi's own change of that mean between s = 5 and 2.5 mm (ADR-0079,
    // Consequences; row AR measured 1.1e-10 against a band of 1.3e-5)
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tie_card");
    let _ = std::fs::remove_dir_all(&runs_root);
    let mut force = [BodyForce::default(); 3];
    force[0] = BodyForce::new(1e6);
    let mean_at = |s: f64| {
        let bar = tied_bar(ElementOrder::Quadratic, s, &runs_root);
        let mounts = lateral_body_force_mounts(&bar);
        let (u_rumi, u_ccx) = static_pair(&bar, &mounts, force, Card::Tie, &runs_root);
        (
            free_end_mean_ux(&bar, &u_rumi),
            free_end_mean_ux(&bar, &u_ccx),
        )
    };
    let (rumi_5, _) = mean_at(5.0);
    let (rumi_25, ccx_25) = mean_at(2.5);
    let halving = (rumi_5 - rumi_25).abs();
    let gap = (ccx_25 - rumi_25).abs();
    println!(
        "load (c), free-end mean u_x: rumi {rumi_5:.6e} mm at 5, {rumi_25:.6e} at 2.5; CalculiX *TIE \
         {ccx_25:.6e}; |ccx - rumi| {gap:.3e} against the halving {halving:.3e}"
    );
    assert!(gap <= halving, "gap {gap:e} mm > halving {halving:e} mm");
}
