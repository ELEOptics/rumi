//! Plan #3227, M2: a tied bar through `rumi_thermal::run_steady_on_mesh_tied` (ADR-0079). O2 (a linear
//! temperature on Tet4 and on Tet10) and O4 (a fixed temperature on a slave face is refused naming both).
//! Written first and ignored; #3244 unskips them once `run_steady_on_mesh_tied` (#3239) exists. Until then
//! `Tie` below stands in for `rumi_structural::Tie` (this crate does not depend on it) and is only named in
//! the messages, and the runs are the untied ones, which #3244 swaps for the tied entry.
//!
//! The bar: 10 x 10 x 100 mm, block A (z 0..50, 5 mm) and block B (z 50..100, 3 mm), each meshed alone from
//! `fixtures/tie/` and joined by `rumi_mesh::merge`, so their z = 50 faces do not match. B's face (the
//! finer) is the slave, A's the master. 300 K on z = 0, 400 K on z = 100, sides adiabatic.
//!
//! oracle: closed-form steady conduction along a bar, T(z) = 300 + z K (Incropera and DeWitt, the plane
//! wall); spec ADR-0079, Decision ("refused naming both rows")

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, MPC_ROUND_OFF_REL, TIE_COLLOCATION_REL};
use rumi_core::{Conductivity, HeatGeneration, Length, Temperature};
use rumi_mesh::VolumeMesh;
use rumi_thermal::{
    Axis, ElementOrder, ExportDetail, FacePlane, MeshSpec, RunId, SteadyLoads,
    run_steady_on_mesh_exporting,
};

use common::read_json;

const LENGTH_MM: f64 = 100.0;
const T_COLD: f64 = 300.0;
const T_HOT: f64 = 400.0;

/// Stands in for `rumi_structural::Tie`, named only in messages.
struct Tie<'a> {
    slave: &'a str,
    master: &'a str,
}

impl Tie<'_> {
    fn arrow(&self) -> String {
        format!("{}→{}", self.slave, self.master)
    }
}

struct Bar {
    mesh: VolumeMesh,
    /// Block A's mesh run, the thermal run's upstream.
    mesh_run: RunId,
    /// B's z = 50 face tag.
    slave: String,
    /// A's z = 50 face tag.
    master: String,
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

fn tied_bar(order: ElementOrder, runs_root: &Path) -> Bar {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tie");
    let block = |step: &str, size: f64| {
        let spec = MeshSpec {
            size: Length::new(size),
            order,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        rumi_mesh_gmsh::mesh_step_spec(&fixtures.join(step), &spec, runs_root).expect("mesh block")
    };
    let (run_a, mut a) = block("block_a.step", 5.0);
    let (_, mut b) = block("block_b.step", 3.0);
    relabel(&mut a, "A");
    relabel(&mut b, "B");
    let (master, slave) = (tag_at(&a, LENGTH_MM / 2.0), tag_at(&b, LENGTH_MM / 2.0));
    Bar {
        mesh: rumi_mesh::merge(&a, &b).expect("merge"),
        mesh_run: run_a.id,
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

fn conductivity() -> BTreeMap<String, Conductivity> {
    BTreeMap::from([
        ("A".to_string(), Conductivity::new(50.0)),
        ("B".to_string(), Conductivity::new(50.0)),
    ])
}

/// The bar's thermal run, 300 K on z = 0 and 400 K on z = 100, plus `fixed_faces`.
fn thermal_run(
    bar: &Bar,
    fixed_faces: &[(String, Temperature)],
    runs_root: &Path,
) -> Result<RunId, rumi_core::Error> {
    let ends = [
        (plane(0.0), Temperature::new(T_COLD)),
        (plane(LENGTH_MM), Temperature::new(T_HOT)),
    ];
    let k = conductivity();
    let loads = SteadyLoads {
        fixed: &ends,
        fixed_faces,
        convection: &[],
        flux: &[],
        power: &[],
        k: &k,
        q: HeatGeneration::default(),
        source: None,
    };
    run_steady_on_mesh_exporting(
        &bar.mesh,
        &bar.mesh_run,
        &loads,
        ExportDetail::Faces,
        runs_root,
    )
}

/// O2 on `order`: the relative L2 miss of nodal T from 300 + z K, and the heat balance of `reactions.json`.
fn linear_temperature(order: ElementOrder, name: &str) {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(order, &runs_root);
    let tie = Tie {
        slave: &bar.slave,
        master: &bar.master,
    };
    let run = thermal_run(&bar, &[], &runs_root).expect("tied thermal run");
    let dir = runs_root.join(run.as_str());

    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut diff2, mut norm2) = (0.0_f64, 0.0_f64);
    for n in nodes {
        let z = n["xyz_mm"][2].as_f64().expect("xyz_mm");
        let want = T_COLD + (T_HOT - T_COLD) * z / LENGTH_MM;
        let t = n["T_K"].as_f64().expect("T_K");
        diff2 += (t - want).powi(2);
        norm2 += want * want;
    }
    let miss = (diff2 / norm2).sqrt();
    println!(
        "tie {} ({order:?}): relative L2 miss of T {miss:.3e}, bound {:.3e}",
        tie.arrow(),
        TIE_COLLOCATION_REL.ratio().value()
    );
    assert!(
        miss <= TIE_COLLOCATION_REL.ratio().value(),
        "miss {miss:e} against {:e}",
        TIE_COLLOCATION_REL.ratio().value()
    );

    // The heat entering at z = 0 leaves at z = 100: the reactions sum to zero, the residual moved from each
    // slave to its masters.
    let reactions = read_json(&dir.join("reactions.json"));
    let flows: Vec<f64> = reactions
        .as_object()
        .expect("reactions.json is an object")
        .values()
        .map(|v| v.as_f64().expect("heat flow"))
        .collect();
    let sum: f64 = flows.iter().sum();
    let flow = flows.iter().fold(0.0_f64, |m, q| m.max(q.abs()));
    println!(
        "reactions sum {sum:.3e} W of {flow:.3e} W, bound {:.1e}",
        MPC_ROUND_OFF_REL.ratio().value()
    );
    assert!(
        sum.abs() <= MPC_ROUND_OFF_REL.ratio().value() * flow,
        "reactions sum {sum:e} W against a flow of {flow:e} W"
    );
}

#[test]
#[ignore = "#3237: run_steady_on_mesh_tied does not exist until #3239; unskipped by #3244"]
fn tied_bar_carries_a_linear_temperature() {
    // oracle: closed-form T(z) = 300 + z K on the Tet4 bar; the bound is TIE_COLLOCATION_REL, from row AR's
    // 3.72e-5 on Tet4 (#3058)
    linear_temperature(ElementOrder::Linear, "tied_bar_tet4");
}

#[test]
#[ignore = "#3237: run_steady_on_mesh_tied does not exist until #3239; unskipped by #3244"]
fn tied_tet10_bar() {
    // oracle: closed-form T(z) = 300 + z K on the Tet10 bar, the run O2's tied static run reads
    linear_temperature(ElementOrder::Quadratic, "tied_bar_tet10");
}

#[test]
#[ignore = "#3237: run_steady_on_mesh_tied does not exist until #3239; unskipped by #3244"]
fn a_fixed_slave_names_both() {
    // oracle: spec ADR-0079, Decision: a node two constraints would fix is refused naming both. A fixed
    // temperature on the slave tag is refused naming the face and the tie.
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tied_bar_o4");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(ElementOrder::Linear, &runs_root);
    let tie = Tie {
        slave: &bar.slave,
        master: &bar.master,
    };
    let fixed = [(bar.slave.clone(), Temperature::new(350.0))];
    let detail = match thermal_run(&bar, &fixed, &runs_root) {
        Err(rumi_core::Error::Failed {
            what: "tie",
            detail,
        }) => detail,
        other => panic!("want Error::Failed {{ what: \"tie\" }}, got {other:?}"),
    };
    assert!(
        detail.contains(&format!("of tie {}", tie.arrow()))
            && detail.contains(&format!("is also held by fixed face {}", bar.slave)),
        "{detail}"
    );
    println!("{detail}");
}
