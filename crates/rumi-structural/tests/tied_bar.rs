//! Plan #3227, M1: a tied Tet10 bar through `run_static` (ADR-0079): O1 (uniform strain) and O4 (a node
//! constrained twice, two ties sharing a slave, a slave off every master triangle).
//!
//! The bar: 10 x 10 x 100 mm, block A (z 0..50, 5 mm) and block B (z 50..100, 3 mm), each meshed alone from
//! `fixtures/tie/` as Tet10 and joined by `rumi_mesh::merge`, so their z = 50 faces do not match. B's face
//! (the finer) is the slave, A's the master.
//!
//! O2's chained case is `tied_thermal_feeds_tied_static` (plan #3227 M2).
//!
//! oracle: closed-form uniform strain, free thermal expansion; spec ADR-0079

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::{IMPORT_BOOLEAN, TIE_COLLOCATION_REL};
use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh::VolumeMesh;
use rumi_structural::{
    Axis, ElasticMaterial, FacePlane, Mount, StaticInput, StaticOptions, Tie, run_static,
};
use rumi_thermal::{ElementOrder, MeshSpec};

use common::{read_json, upstream_of};

const STRAIN: f64 = 1e-4;
const LENGTH_MM: f64 = 100.0;
const NU: f64 = 0.3;
const T_REF: f64 = 300.0;

fn tie_of(bar: &Bar) -> Tie {
    Tie {
        slave: bar.slave.clone(),
        master: bar.master.clone(),
    }
}

fn arrow(tie: &Tie) -> String {
    format!("{}→{}", tie.slave, tie.master)
}

struct Bar {
    mesh: VolumeMesh,
    /// Block A's mesh run, the thermal run's upstream.
    mesh_run: rumi_jobs::RunId,
    bottom: String,
    top: String,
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
        mesh.face_nodes(tag, true).iter().all(|&n| {
            (mesh.nodes[n].z.value() - z).abs() <= rumi_core::tolerance::COINCIDENT.length().value()
        })
    };
    let tags: Vec<&str> = mesh.face_tags().into_iter().filter(on).collect();
    assert_eq!(tags.len(), 1, "one face tag on z = {z}: {tags:?}");
    tags[0].to_string()
}

fn tied_bar(runs_root: &Path) -> Bar {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tie");
    let block = |step: &str, size: f64| {
        let spec = MeshSpec {
            size: Length::new(size),
            order: ElementOrder::Quadratic,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        rumi_mesh_gmsh::mesh_step_spec(&fixtures.join(step), &spec, runs_root).expect("mesh block")
    };
    let (run_a, mut a) = block("block_a.step", 5.0);
    let (_, mut b) = block("block_b.step", 3.0);
    relabel(&mut a, "A");
    relabel(&mut b, "B");
    let (bottom, master) = (tag_at(&a, 0.0), tag_at(&a, LENGTH_MM / 2.0));
    let (slave, top) = (tag_at(&b, LENGTH_MM / 2.0), tag_at(&b, LENGTH_MM));
    let mesh = rumi_mesh::merge(&a, &b).expect("merge");
    Bar {
        mesh,
        mesh_run: run_a.id,
        bottom,
        top,
        slave,
        master,
    }
}

/// The thermal run holding both ends at `t_ref`: each block is fixed, so no thermal tie is needed.
fn thermal_run(bar: &Bar, runs_root: &Path) -> rumi_jobs::RunId {
    let t = Temperature::new(T_REF);
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let k = BTreeMap::from([
        ("A".to_string(), Conductivity::new(50.0)),
        ("B".to_string(), Conductivity::new(50.0)),
    ]);
    rumi_thermal::run_steady_on_mesh(
        &bar.mesh,
        &bar.mesh_run,
        &[(plane(0.0), t), (plane(LENGTH_MM), t)],
        &[],
        &k,
        HeatGeneration::default(),
        runs_root,
    )
    .expect("thermal run")
}

fn steel() -> BTreeMap<String, ElasticMaterial> {
    let m = ElasticMaterial {
        e: Stress::new(200e9),
        nu: Ratio::new(NU),
        alpha: Cte::new(1.2e-5),
    };
    BTreeMap::from([("A".to_string(), m), ("B".to_string(), m)])
}

/// z = 0 held axially, z = 100 moved by the strain times the length, and the 3-2-1 lateral points: the
/// origin held in x and y, (10, 0, 0) in y.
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

fn static_input<'a>(
    materials: &'a BTreeMap<String, ElasticMaterial>,
    mounts: &'a [Mount],
) -> StaticInput<'a> {
    StaticInput {
        t_ref: Temperature::new(T_REF),
        materials,
        body_force: [BodyForce::default(); 3],
        rollers: &[],
        mounts,
        nodal_stress: false,
    }
}

#[test]
fn tied_bar_carries_a_uniform_strain() {
    // oracle: closed-form uniform strain u_z = 1e-4 z, u_x,y = -nu 1e-4 (x, y) on a bar held in 3-2-1; the
    // bound is TIE_COLLOCATION_REL, from row AR's 1.415e-4 at s = 5 mm (#3058)
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tied_bar_o1");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(&runs_root);
    let thermal = thermal_run(&bar, &runs_root);
    let materials = steel();
    let mounts = uniform_strain_mounts(&bar);
    let tie = tie_of(&bar);
    let run = run_static(
        &thermal,
        &static_input(&materials, &mounts),
        &StaticOptions {
            mesh: Some(&bar.mesh),
            ties: std::slice::from_ref(&tie),
            ..Default::default()
        },
        &runs_root,
    )
    .expect("tied static run");

    let manifest = read_json(&runs_root.join(run.as_str()).join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut diff2, mut norm2) = (0.0_f64, 0.0_f64);
    for n in nodes {
        let xyz = |k: usize| n["xyz_mm"][k].as_f64().expect("xyz_mm");
        let want = [
            -NU * STRAIN * xyz(0),
            -NU * STRAIN * xyz(1),
            STRAIN * xyz(2),
        ];
        for (k, w) in want.iter().enumerate() {
            let u = n["u_mm"][k].as_f64().expect("u_mm");
            diff2 += (u - w).powi(2);
            norm2 += w * w;
        }
    }
    let miss = (diff2 / norm2).sqrt();
    println!(
        "slave nodes: {}",
        bar.mesh.face_nodes(&bar.slave, true).len()
    );
    println!(
        "tie {}: relative L2 miss {miss:.3e}, bound {:.3e}",
        arrow(&tie),
        TIE_COLLOCATION_REL.ratio().value()
    );
    assert!(
        miss <= TIE_COLLOCATION_REL.ratio().value(),
        "miss {miss:e} against {:e}",
        TIE_COLLOCATION_REL.ratio().value()
    );
}

/// The detail of a refused tied run: `run_static` is `Error::Failed { what: "tie" }`.
fn tie_refusal(r: Result<rumi_jobs::RunId, rumi_core::Error>) -> String {
    match r {
        Err(rumi_core::Error::Failed {
            what: "tie",
            detail,
        }) => detail,
        other => panic!("want Error::Failed {{ what: \"tie\" }}, got {other:?}"),
    }
}

#[test]
fn a_node_constrained_twice_names_both() {
    // oracle: spec ADR-0079, Decision: a dof two constraints would fix is refused naming both rows
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tied_bar_o4");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(&runs_root);
    let thermal = thermal_run(&bar, &runs_root);
    let materials = steel();
    let tie = tie_of(&bar);
    let run_with = |mounts: &[Mount], ties: &[Tie]| {
        run_static(
            &thermal,
            &static_input(&materials, mounts),
            &StaticOptions {
                mesh: Some(&bar.mesh),
                ties,
                ..Default::default()
            },
            &runs_root,
        )
    };
    let run = |mounts: &[Mount]| run_with(mounts, std::slice::from_ref(&tie));

    // a face mount on the slave tag
    let mut mounts = uniform_strain_mounts(&bar);
    mounts.push(Mount::Face {
        name: bar.slave.clone(),
        u: [None, None, Some(Length::new(0.0))],
    });
    let detail = tie_refusal(run(&mounts));
    assert!(
        detail.contains(&format!("of tie {}", arrow(&tie)))
            && detail.contains(&format!("is also held by mount {}", bar.slave)),
        "{detail}"
    );
    println!("{detail}");

    // a point mount on a slave node with no coincident node (a corner has one in each block, which `mount`
    // refuses as ambiguous before any tie)
    let eps = rumi_core::tolerance::COINCIDENT.length().value();
    let dist = |p: &Point3, q: &Point3| {
        ((p.x.value() - q.x.value()).powi(2)
            + (p.y.value() - q.y.value()).powi(2)
            + (p.z.value() - q.z.value()).powi(2))
        .sqrt()
    };
    let alone = bar
        .mesh
        .face_nodes(&bar.slave, true)
        .into_iter()
        .find(|&n| {
            let others = bar.mesh.nodes.iter().enumerate();
            others
                .filter(|&(m, q)| m != n && dist(&bar.mesh.nodes[n], q) <= eps)
                .count()
                == 0
        })
        .expect("a slave node with no coincident node");
    let mut mounts = uniform_strain_mounts(&bar);
    mounts.push(Mount::Point {
        at: bar.mesh.nodes[alone],
        u: [None, None, Some(Length::new(0.0))],
    });
    let detail = tie_refusal(run(&mounts));
    assert!(detail.contains("is also held by mount"), "{detail}");
    println!("{detail}");
}

#[test]
fn two_ties_sharing_a_slave_name_both() {
    // oracle: spec ADR-0079, Decision: a slave node two ties share is refused naming both ties
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tied_bar_o4_two");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(&runs_root);
    let thermal = thermal_run(&bar, &runs_root);
    let materials = steel();
    let mounts = uniform_strain_mounts(&bar);
    let ties = [tie_of(&bar), tie_of(&bar)];
    let detail = tie_refusal(run_static(
        &thermal,
        &static_input(&materials, &mounts),
        &StaticOptions {
            mesh: Some(&bar.mesh),
            ties: &ties,
            ..Default::default()
        },
        &runs_root,
    ));
    let a = arrow(&ties[0]);
    assert!(
        detail.contains(&format!("is the slave of tie {a} and of tie {a}")),
        "{detail}"
    );
    println!("{detail}");
}

#[test]
fn a_slave_off_every_master_triangle_names_node_and_tie() {
    // oracle: spec ADR-0079, Decision: no projection search; a slave node off every master triangle is refused.
    // The slave tag onto the bar's far end (z = 100) is 50 mm off.
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tied_bar_o4_off");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(&runs_root);
    let thermal = thermal_run(&bar, &runs_root);
    let materials = steel();
    let mounts = uniform_strain_mounts(&bar);
    let tie = Tie {
        slave: bar.slave.clone(),
        master: bar.top.clone(),
    };
    let detail = tie_refusal(run_static(
        &thermal,
        &static_input(&materials, &mounts),
        &StaticOptions {
            mesh: Some(&bar.mesh),
            ties: std::slice::from_ref(&tie),
            ..Default::default()
        },
        &runs_root,
    ));
    assert!(
        detail.contains(&format!("tie {}: slave node ", arrow(&tie)))
            && detail.contains("is off every master triangle by more than COINCIDENT"),
        "{detail}"
    );
    println!("{detail}");
}

/// The thermal run of O2: 300 K on z = 0 and 400 K on z = 100. Plan #3227, M2: through `run_steady_on_mesh_tied`.
fn gradient_thermal_run(bar: &Bar, runs_root: &Path) -> rumi_jobs::RunId {
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let k = BTreeMap::from([
        ("A".to_string(), Conductivity::new(50.0)),
        ("B".to_string(), Conductivity::new(50.0)),
    ]);
    let ends = [
        (plane(0.0), Temperature::new(T_REF)),
        (plane(LENGTH_MM), Temperature::new(T_REF + LENGTH_MM)),
    ];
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
    let tie = tie_of(bar);
    rumi_thermal::run_steady_on_mesh_tied(
        &bar.mesh,
        &bar.mesh_run,
        &loads,
        rumi_thermal::ExportDetail::Faces,
        &BTreeMap::new(),
        &[],
        std::slice::from_ref(&tie),
        runs_root,
    )
    .expect("thermal run")
}

#[test]
fn tied_thermal_feeds_tied_static() {
    // oracle: closed-form free thermal expansion, eps = alpha (T - t_ref) with T = t_ref + z K: the compatible
    // field u = alpha (z x, z y, (z^2 - x^2 - y^2) / 2), whose strain is alpha z I and whose stress is zero.
    // Held at three points with its own values (3-2-1), the bar is free to expand; the bound is
    // TIE_COLLOCATION_REL.
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tied_bar_o2_chain");
    let _ = std::fs::remove_dir_all(&runs_root);
    let bar = tied_bar(&runs_root);
    let thermal = gradient_thermal_run(&bar, &runs_root);
    let materials = steel();
    let alpha = materials["A"].alpha.value();
    let point = |x: f64, y: f64, u: [Option<f64>; 3]| Mount::Point {
        at: Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        },
        u: u.map(|c| c.map(Length::new)),
    };
    let held = alpha * 50.0;
    let mounts = vec![
        point(0.0, 0.0, [Some(0.0), Some(0.0), Some(0.0)]),
        point(10.0, 0.0, [None, Some(0.0), Some(-held)]),
        point(0.0, 10.0, [None, None, Some(-held)]),
    ];
    let tie = tie_of(&bar);
    let run = run_static(
        &thermal,
        &static_input(&materials, &mounts),
        &StaticOptions {
            mesh: Some(&bar.mesh),
            ties: std::slice::from_ref(&tie),
            ..Default::default()
        },
        &runs_root,
    )
    .expect("tied static run");

    let manifest = read_json(&runs_root.join(run.as_str()).join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut diff2, mut norm2) = (0.0_f64, 0.0_f64);
    for n in nodes {
        let xyz = |k: usize| n["xyz_mm"][k].as_f64().expect("xyz_mm");
        let (x, y, z) = (xyz(0), xyz(1), xyz(2));
        let want = [
            alpha * z * x,
            alpha * z * y,
            alpha * (z * z - x * x - y * y) / 2.0,
        ];
        for (k, w) in want.iter().enumerate() {
            let u = n["u_mm"][k].as_f64().expect("u_mm");
            diff2 += (u - w).powi(2);
            norm2 += w * w;
        }
    }
    let miss = (diff2 / norm2).sqrt();
    println!(
        "tie {}: free thermal expansion, relative L2 miss {miss:.3e}, bound {:.3e}",
        arrow(&tie),
        TIE_COLLOCATION_REL.ratio().value()
    );
    assert!(
        miss <= TIE_COLLOCATION_REL.ratio().value(),
        "miss {miss:e} against {:e}",
        TIE_COLLOCATION_REL.ratio().value()
    );
}
