//! Plan #3304, M1 (ADR-0079): a bolt's pretension through `run_static` on `two_slab.step` held at `t_ref`,
//! the bar of `crates/rumi-cli/tests/pretension.rs` at the library entry.
//!
//! oracle: closed-form the pretensioned bar (ADR-0079: `g = -F L / (E A)`, uniform `F / A`, `ν` free so the
//! stress is uniaxial); property a run without a pretension keeps its inputs; spec ADR-0079's refusals

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, MPC_ROUND_OFF_REL};
use rumi_core::{
    BodyForce, Conductivity, Cte, Error, Force, HeatGeneration, Length, Point3, Ratio,
    StiffnessPerArea, Stress, Temperature,
};
use rumi_structural::{
    Axis, Bond, BondLayer, ElasticMaterial, ExportDetail, FacePlane, Mount, Pretension, RunId,
    StaticInput, StaticOptions, run_static,
};
use rumi_thermal::{ElementOrder, MeshSpec, SteadyLoads};

use common::read_json;

const T_REF: f64 = 300.0;
const FORCE_N: f64 = 1000.0;
/// `two_slab.step`: 10 x 10 mm, `metal` z 0..30, `glass` z 30..50; E in N/mm^2.
const E_N_MM2: f64 = 200e3;
const LENGTH_MM: f64 = 50.0;
const AREA_MM2: f64 = 100.0;

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn plane(z: f64) -> FacePlane {
    FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    }
}

/// The thermal run of `two_slab.step` with both ends held at `t_ref`.
fn thermal(runs_root: &Path) -> RunId {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let held = Temperature::new(T_REF);
    let fixed = [(plane(0.0), held), (plane(LENGTH_MM), held)];
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(10.0)),
        ("glass".to_string(), Conductivity::new(10.0)),
    ]
    .into();
    rumi_thermal::run_steady_meshed_joined(
        &step,
        &MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Linear,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        },
        &SteadyLoads {
            fixed: &fixed,
            fixed_faces: &[],
            convection: &[],
            flux: &[],
            power: &[],
            k: &k,
            q: HeatGeneration::default(),
            source: None,
        },
        ExportDetail::Faces,
        &BTreeMap::new(),
        &[],
        runs_root,
    )
    .expect("thermal run")
}

fn steel() -> BTreeMap<String, ElasticMaterial> {
    let m = ElasticMaterial {
        e: Stress::new(E_N_MM2 * 1e6),
        nu: Ratio::new(0.3),
        alpha: Cte::new(1.2e-5),
    };
    BTreeMap::from([("metal".to_string(), m), ("glass".to_string(), m)])
}

fn pretension(force: f64) -> Pretension {
    Pretension {
        between: ["metal".into(), "glass".into()],
        force: Force::new(force),
    }
}

/// The bar held axially at both ends (rollers) and laterally 3-2-1 at its z = 0 end, then `extra_mounts`.
fn run(
    thermal: &RunId,
    pretension: &[Pretension],
    bonds: &[Bond],
    extra_mounts: &[Mount],
    runs_root: &Path,
) -> Result<RunId, Error> {
    let materials = steel();
    let rollers = [(plane(0.0), Axis::Z), (plane(LENGTH_MM), Axis::Z)];
    let at = |x: f64| Point3 {
        x: Length::new(x),
        y: Length::new(0.0),
        z: Length::new(0.0),
    };
    let zero = Some(Length::new(0.0));
    let mut mounts = vec![
        Mount::Point {
            at: at(0.0),
            u: [zero, zero, None],
        },
        Mount::Point {
            at: at(10.0),
            u: [None, zero, None],
        },
    ];
    mounts.extend_from_slice(extra_mounts);
    run_static(
        thermal,
        &StaticInput {
            t_ref: Temperature::new(T_REF),
            materials: &materials,
            body_force: [BodyForce::new(0.0); 3],
            rollers: &rollers,
            mounts: &mounts,
            nodal_stress: false,
        },
        &StaticOptions {
            export: ExportDetail::Regions,
            pretension,
            bonds,
            ..StaticOptions::default()
        },
        runs_root,
    )
}

fn failed(r: Result<RunId, Error>) -> String {
    match r {
        Err(Error::Failed {
            what: "pretension",
            detail,
        }) => detail,
        other => panic!("want Failed pretension, got {other:?}"),
    }
}

/// Given the bar and a pretension of 1000 N across `metal`/`glass`; when `run_static` runs; then
/// `pretension.json` has `g_mm = -F L / (E A)`, the cut's unit normal +z and its area, every tet's stress is
/// `F / A` along z and zero in the other components, and `interfaces.json` lists the split with `pretension` 0
/// and no `bond`; each within `MPC_ROUND_OFF_REL`.
/// oracle: closed-form the pretensioned bar (ADR-0079, Decision)
#[test]
fn bar_pretension_closed_form() {
    let root = fresh("pretension-bar");
    let t = thermal(&root);
    let id = run(&t, &[pretension(FORCE_N)], &[], &[], &root).expect("pretension run");
    let dir = root.join(id.as_str());
    let tol = MPC_ROUND_OFF_REL.ratio().value();
    let p = read_json(&dir.join("pretension.json"));
    assert_eq!(p.as_array().expect("array").len(), 1);
    assert_eq!(p[0]["between"], serde_json::json!(["metal", "glass"]));
    let close = |got: f64, want: f64| {
        assert!(
            (got - want).abs() <= tol * want.abs().max(1.0),
            "got {got:e}, want {want:e}"
        );
    };
    close(p[0]["force_n"].as_f64().unwrap(), FORCE_N);
    close(p[0]["area_mm2"].as_f64().unwrap(), AREA_MM2);
    close(
        p[0]["g_mm"].as_f64().unwrap(),
        -FORCE_N * LENGTH_MM / (E_N_MM2 * AREA_MM2),
    );
    for (c, want) in [0.0, 0.0, 1.0].into_iter().enumerate() {
        close(p[0]["normal"][c].as_f64().unwrap(), want);
    }
    let sigma_zz = FORCE_N / AREA_MM2 * 1e6;
    let stress = read_json(&dir.join("stress.json"));
    for tet in stress.as_array().expect("stress") {
        for (c, want) in [0.0, 0.0, sigma_zz, 0.0, 0.0, 0.0].into_iter().enumerate() {
            let got = tet["sigma_Pa"][c].as_f64().unwrap();
            assert!(
                (got - want).abs() <= tol * sigma_zz,
                "tet {} component {c}: {got:e}, want {want:e}",
                tet["id"]
            );
        }
    }
    let interfaces = read_json(&dir.join("interfaces.json"));
    assert_eq!(interfaces[0]["pretension"], 0);
    assert!(interfaces[0].get("bond").is_none());
    let manifest = read_json(&dir.join("manifest.json"));
    assert!(manifest["inputs"].get("pretension").is_some());
}

/// Given a run without a pretension; then the run has no `pretension` input and no `pretension.json`, and a
/// pretension is a different run with the input.
/// oracle: property (ADR-0010, a run input only when given: existing run ids hold)
#[test]
fn no_pretension_keeps_the_run_id() {
    let root = fresh("pretension-none");
    let t = thermal(&root);
    let plain = run(&t, &[], &[], &[], &root).expect("plain run");
    let dir = root.join(plain.as_str());
    let manifest = read_json(&dir.join("manifest.json"));
    assert!(manifest["inputs"].get("pretension").is_none());
    assert!(!dir.join("pretension.json").exists());
    let with = run(&t, &[pretension(FORCE_N)], &[], &[], &root).expect("pretension run");
    assert_ne!(plain, with);
}

/// Given a bond and a pretension on the same pair; then the run is refused as `pretension` naming
/// `pretension[0]` and the pair.
/// oracle: spec the plan's refusals (a pair a bond names)
#[test]
fn a_bonded_pair_is_refused() {
    let root = fresh("pretension-bonded");
    let t = thermal(&root);
    let bond = Bond {
        between: ["metal".into(), "glass".into()],
        layer: BondLayer {
            k_n: StiffnessPerArea::new(2e12),
            k_s: StiffnessPerArea::new(5e11),
            thickness: Length::new(0.1),
            alpha: Cte::new(0.0),
        },
    };
    let detail = failed(run(&t, &[pretension(FORCE_N)], &[bond], &[], &root));
    assert!(detail.contains("pretension[0]"), "{detail}");
    assert!(
        detail.contains("metal") && detail.contains("glass"),
        "{detail}"
    );
}

/// Given a bond on `glass` and `metal` at index 0 and a pretension on `metal` and `glass`; then the refusal
/// names `pretension[0]` and `bonds[0]`.
/// oracle: spec CR #3329 (the refusal names the bond)
#[test]
fn a_bonded_pair_names_the_bond() {
    let root = fresh("pretension-bond-index");
    let t = thermal(&root);
    let bond = Bond {
        between: ["glass".into(), "metal".into()],
        layer: BondLayer {
            k_n: StiffnessPerArea::new(2e12),
            k_s: StiffnessPerArea::new(5e11),
            thickness: Length::new(0.1),
            alpha: Cte::new(0.0),
        },
    };
    let detail = failed(run(&t, &[pretension(FORCE_N)], &[bond], &[], &root));
    assert!(detail.contains("pretension[0]"), "{detail}");
    assert!(detail.contains("bonds[0]"), "{detail}");
}

/// Given the bar and a pretension on `metal` and `metal`; or `metal`/`glass` followed by `glass`/`metal`; then
/// the first is refused naming `pretension[0]` and "two regions", the second naming `pretension[1]` and
/// `pretension[0]`.
/// oracle: review M1 round 1, finding 4 (#3349)
#[test]
fn a_self_or_repeated_pair_is_named() {
    let root = fresh("pretension-self-repeat");
    let t = thermal(&root);
    let same = Pretension {
        between: ["metal".into(), "metal".into()],
        force: Force::new(FORCE_N),
    };
    let detail = failed(run(&t, &[same], &[], &[], &root));
    assert!(detail.contains("pretension[0]"), "{detail}");
    assert!(detail.contains("two regions"), "{detail}");
    let back = Pretension {
        between: ["glass".into(), "metal".into()],
        force: Force::new(FORCE_N),
    };
    let detail = failed(run(&t, &[pretension(FORCE_N), back], &[], &[], &root));
    assert!(detail.contains("pretension[1]"), "{detail}");
    assert!(detail.contains("pretension[0]"), "{detail}");
}

/// The face tag of the thermal run's mesh that lies on `glass` alone and reaches the cut at z = 30: a side
/// face, whose cut nodes are the glass copies after the split.
fn glass_side_tag(thermal: &RunId, runs_root: &Path) -> String {
    let manifest = read_json(&runs_root.join(thermal.as_str()).join("manifest.json"));
    let mesh_run = common::upstream_of(&manifest).to_string();
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run)).expect("mesh");
    let z = |n: usize| mesh.nodes[n].z.value();
    mesh.face_tags()
        .into_iter()
        .find(|tag| {
            let nodes = mesh.face_nodes(tag, true);
            let tol = COINCIDENT.length().value();
            nodes.iter().all(|&n| z(n) >= 30.0 - tol)
                && nodes.iter().any(|&n| (z(n) - 30.0).abs() <= tol)
        })
        .expect("a glass side tag")
        .to_string()
}

/// Given a mount on a glass side face (it holds glass copies on the cut); then the run is refused as
/// `pretension` naming `pretension[0]`, the pair and the mount; and a force of zero is refused as
/// `pretension[0]`.
/// oracle: spec ADR-0079 (a fixed slave is refused)
#[test]
fn a_fixed_copy_names_the_support() {
    let root = fresh("pretension-fixed");
    let t = thermal(&root);
    let name = glass_side_tag(&t, &root);
    let held = Mount::Face {
        name: name.clone(),
        u: [Some(Length::new(0.0)), None, None],
    };
    let detail = failed(run(&t, &[pretension(FORCE_N)], &[], &[held], &root));
    assert!(detail.contains("pretension[0]"), "{detail}");
    assert!(
        detail.contains("metal") && detail.contains("glass"),
        "{detail}"
    );
    assert!(detail.contains(&format!("mount {name}")), "{detail}");
    let detail = failed(run(&t, &[pretension(0.0)], &[], &[], &root));
    assert!(detail.contains("pretension[0]"), "{detail}");
}

/// Given the joint (`bolted_joint.step`) and a pretension on `bolt_nut` and `plate_top`, regions that share no
/// face; when `run_static` runs; then it is refused as `pretension` naming `pretension[0]`, both regions and
/// that they share no face.
/// oracle: spec the plan's refusals (CR #3327)
#[test]
fn regions_that_share_no_face_are_named() {
    let root = fresh("pretension-no-face");
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/bolt/bolted_joint.step");
    let held = [("plate_bottom:bottom".to_string(), Temperature::new(T_REF))];
    let k: BTreeMap<String, Conductivity> = ["plate_top", "plate_bottom", "bolt_head", "bolt_nut"]
        .map(|r| (r.to_string(), Conductivity::new(10.0)))
        .into();
    let t = rumi_thermal::run_steady_meshed_joined(
        &step,
        &MeshSpec {
            size: Length::new(3.0),
            order: ElementOrder::Linear,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        },
        &SteadyLoads {
            fixed: &[],
            fixed_faces: &held,
            convection: &[],
            flux: &[],
            power: &[],
            k: &k,
            q: HeatGeneration::default(),
            source: None,
        },
        ExportDetail::Faces,
        &BTreeMap::new(),
        &[],
        &root,
    )
    .expect("thermal run");
    let m = ElasticMaterial {
        e: Stress::new(E_N_MM2 * 1e6),
        nu: Ratio::new(0.3),
        alpha: Cte::new(1.2e-5),
    };
    let materials: BTreeMap<String, ElasticMaterial> = k.keys().map(|r| (r.clone(), m)).collect();
    let zero = Some(Length::new(0.0));
    let at = |x: f64, y: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(0.0),
    };
    let mounts = [
        Mount::Point {
            at: at(0.0, 0.0),
            u: [zero, zero, zero],
        },
        Mount::Point {
            at: at(40.0, 0.0),
            u: [None, zero, zero],
        },
        Mount::Point {
            at: at(0.0, 40.0),
            u: [None, None, zero],
        },
    ];
    let pretension = [Pretension {
        between: ["bolt_nut".into(), "plate_top".into()],
        force: Force::new(FORCE_N),
    }];
    let r = run_static(
        &t,
        &StaticInput {
            t_ref: Temperature::new(T_REF),
            materials: &materials,
            body_force: [BodyForce::new(0.0); 3],
            rollers: &[],
            mounts: &mounts,
            nodal_stress: false,
        },
        &StaticOptions {
            export: ExportDetail::Regions,
            pretension: &pretension,
            ..StaticOptions::default()
        },
        &root,
    );
    let detail = failed(r);
    for want in ["pretension[0]", "bolt_nut", "plate_top", "share no face"] {
        assert!(detail.contains(want), "{want}: {detail}");
    }
}
