//! Roadmap row `interface-layers` (R14, ADR-0067): a bond between two regions through the structural run, on a
//! thermal run with and without a joint there.
//!
//! oracle: closed-form a bond of thickness t and expansion α between two blocks of zero expansion grows α t ΔT
//! across its thickness, ΔT the mean of its two sides' temperatures against t_ref, and with one block held the
//! other moves by that, rigidly, with no stress. On `two_slab.step` held at T₀ and T₁ with a joint h between
//! `metal` and `glass`, the joint's sides sit at T₀ + q L₁/k₁ and T₁ − q L₂/k₂ (q = (T₁ − T₀) /
//! (L₁/k₁ + 1/h + L₂/k₂), the wall with a joint resistance), uniform over the interface, so `glass` moves by
//! α t ((T_a + T_b)/2 − t_ref). Exact for Tet4 and Tet10 (rigid motions and zero strain).
//! oracle: spec ADR-0067: the structural run splits as the thermal run did (its temperatures are per split
//! node), a joint with no bond is refused, and the bonds are a run input only when given (ADR-0010).

mod common;
mod tolerances;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rumi_core::{
    BodyForce, Conductivity, Cte, Error, HeatGeneration, HeatTransferCoeff, Length, Ratio,
    StiffnessPerArea, Stress, Temperature,
};
use rumi_structural::{
    Axis, Bond, BondLayer, ElasticMaterial, ExportDetail, FacePlane, Mount, RunId, StaticInput,
    StaticOptions, run_static,
};
use rumi_thermal::{ElementOrder, Joint, MeshSpec, SteadyLoads};

use common::{read_json, upstream_of};
use tolerances::{DISPLACEMENT_MM, TEMPERATURE_K};

const T0: f64 = 300.0;
const T1: f64 = 400.0;
const T_REF: f64 = 300.0;
const L1_MM: f64 = 30.0;
const L2_MM: f64 = 20.0;
const K1: f64 = 10.0;
const K2: f64 = 1.0;
const H: f64 = 500.0;

const LAYER: BondLayer = BondLayer {
    k_n: StiffnessPerArea::new(2e12),
    k_s: StiffnessPerArea::new(5e11),
    thickness: Length::new(0.1),
    alpha: Cte::new(2e-4),
};

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// The thermal run of `two_slab.step` held at T₀ and T₁, with a joint between `metal` and `glass` when `joint`.
fn thermal(order: ElementOrder, joint: bool, runs_root: &Path) -> RunId {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let fixed = [
        (plane(0.0), Temperature::new(T0)),
        (plane(L1_MM + L2_MM), Temperature::new(T1)),
    ];
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(K1)),
        ("glass".to_string(), Conductivity::new(K2)),
    ]
    .into();
    let joints = if joint {
        vec![Joint {
            between: ["metal".into(), "glass".into()],
            h: HeatTransferCoeff::new(H),
        }]
    } else {
        Vec::new()
    };
    rumi_thermal::run_steady_meshed_joined(
        &step,
        &MeshSpec {
            size: Length::new(5.0),
            order,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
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
        &joints,
        runs_root,
    )
    .expect("thermal run")
}

/// Stiff blocks of zero expansion, ν = 0.
fn materials() -> BTreeMap<String, ElasticMaterial> {
    let m = ElasticMaterial {
        e: Stress::new(1e11),
        nu: Ratio::new(0.0),
        alpha: Cte::new(0.0),
    };
    BTreeMap::from([("metal".to_string(), m), ("glass".to_string(), m)])
}

fn clamp() -> [Mount; 1] {
    [Mount::Face {
        name: "metal:bottom".into(),
        u: [Some(Length::new(0.0)); 3],
    }]
}

fn bond(a: &str, b: &str, layer: BondLayer) -> Bond {
    Bond {
        between: [a.into(), b.into()],
        layer,
    }
}

fn structural(thermal: &RunId, bonds: &[Bond], runs_root: &Path) -> Result<RunId, Error> {
    let (materials, mounts) = (materials(), clamp());
    run_static(
        thermal,
        &StaticInput {
            t_ref: Temperature::new(T_REF),
            materials: &materials,
            body_force: [BodyForce::new(0.0); 3],
            rollers: &[],
            mounts: &mounts,
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions {
            general: Some(&BTreeMap::new()),
            bonds,
            ..StaticOptions {
                export: ExportDetail::Regions,
                ..StaticOptions::default()
            }
        },
        runs_root,
    )
}

/// A node's place and displacement, mm.
type Moved = ([f64; 3], [f64; 3]);

/// The structural run's `u_mm`, the temperatures its export carries by node id, and the nodes of `glass`
/// (side b): the export's region `glass`, the nodes its tets use.
fn solved(runs_root: &Path, run: &RunId) -> (Vec<Moved>, BTreeMap<usize, f64>, BTreeSet<usize>) {
    let dir = runs_root.join(run.as_str());
    let nodal = read_json(&dir.join("nodal.json"));
    let u = nodal
        .as_array()
        .expect("nodal")
        .iter()
        .map(|n| {
            let v = |key: &str, c: usize| n[key][c].as_f64().expect("number");
            (
                std::array::from_fn(|c| v("xyz_mm", c)),
                std::array::from_fn(|c| v("u_mm", c)),
            )
        })
        .collect();
    let export = read_json(&dir.join("export.json"));
    let mut t = BTreeMap::new();
    for region in export["regions"].as_object().expect("regions").values() {
        for (id, tk) in region["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .zip(region["T_K"].as_array().unwrap())
        {
            t.insert(id.as_u64().unwrap() as usize, tk.as_f64().unwrap());
        }
    }
    let glass = export["regions"]["glass"]["nodes"]
        .as_array()
        .expect("glass nodes")
        .iter()
        .map(|id| id.as_u64().unwrap() as usize)
        .collect();
    (u, t, glass)
}

/// `glass` (the nodes `glass` lists) moved along +z by `grow` mm and `metal` held, every node.
fn assert_moved(u: &[Moved], glass: &BTreeSet<usize>, grow: f64) {
    let mut worst: f64 = 0.0;
    for (n, (x, un)) in u.iter().enumerate() {
        let want = [0.0, 0.0, if glass.contains(&n) { grow } else { 0.0 }];
        for c in 0..3 {
            let err = (un[c] - want[c]).abs();
            worst = worst.max(err);
            assert!(
                err <= DISPLACEMENT_MM,
                "node {n} at {x:?}: u {un:?}, want {want:?}"
            );
        }
    }
    println!("glass moved {grow:e} mm, worst error {worst:e} mm");
}

fn joint_then_bond(order: ElementOrder) {
    let runs_root = fresh(&format!("bonds-joint-{order:?}"));
    let thermal = thermal(order, true, &runs_root);
    let run =
        structural(&thermal, &[bond("metal", "glass", LAYER)], &runs_root).expect("bonded run");
    let dir = runs_root.join(run.as_str());
    let manifest = read_json(&dir.join("manifest.json"));
    assert!(
        manifest["inputs"].get("bonds").is_some(),
        "bonds is a run input"
    );
    assert_eq!(upstream_of(&manifest), thermal.as_str());
    // The same split as the thermal run: its interfaces, and its temperature at every node id.
    let ti = read_json(&runs_root.join(thermal.as_str()).join("interfaces.json"));
    let si = read_json(&dir.join("interfaces.json"));
    assert_eq!(ti[0]["first"], si[0]["first"]);
    assert_eq!(ti[0]["copied"], si[0]["copied"]);
    let thermal_t = read_json(&runs_root.join(thermal.as_str()).join("nodal.json"));
    let (u, t, glass) = solved(&runs_root, &run);
    assert_eq!(u.len(), thermal_t.as_array().unwrap().len());
    for n in thermal_t.as_array().unwrap() {
        let id = n["id"].as_u64().unwrap() as usize;
        assert!(
            (t[&id] - n["T_K"].as_f64().unwrap()).abs() <= TEMPERATURE_K,
            "node {id}"
        );
    }
    // The bond's mean temperature: the joint's two sides.
    let (l1, l2) = (L1_MM / 1000.0, L2_MM / 1000.0);
    let q = (T1 - T0) / (l1 / K1 + 1.0 / H + l2 / K2);
    let (ta, tb) = (T0 + q * l1 / K1, T1 - q * l2 / K2);
    let grow = LAYER.alpha.value() * LAYER.thickness.value() * (0.5 * (ta + tb) - T_REF);
    assert_moved(&u, &glass, grow);
}

#[test]
fn joint_then_bond_tet4() {
    joint_then_bond(ElementOrder::Linear);
}

#[test]
fn joint_then_bond_tet10() {
    joint_then_bond(ElementOrder::Quadratic);
}

/// A bond where the thermal run has no joint: the copies take the temperature of the node they copy, which is
/// continuous there, so the bond's ΔT is the interface's T_i − t_ref of the bonded wall.
#[test]
fn bond_without_a_joint() {
    let runs_root = fresh("bonds-no-joint");
    let thermal = thermal(ElementOrder::Linear, false, &runs_root);
    let run =
        structural(&thermal, &[bond("metal", "glass", LAYER)], &runs_root).expect("bonded run");
    let (u, t, glass) = solved(&runs_root, &run);
    let si = read_json(&runs_root.join(run.as_str()).join("interfaces.json"));
    let first = si[0]["first"].as_u64().unwrap() as usize;
    let copied = si[0]["copied"].as_array().unwrap();
    for (i, c) in copied.iter().enumerate() {
        let c = c.as_u64().unwrap() as usize;
        assert_eq!(t[&(first + i)], t[&c], "copy {} of {c}", first + i);
    }
    let (l1, l2) = (L1_MM / 1000.0, L2_MM / 1000.0);
    let (g1, g2) = (K1 / l1, K2 / l2);
    let t_i = (T0 * g1 + T1 * g2) / (g1 + g2);
    let grow = LAYER.alpha.value() * LAYER.thickness.value() * (t_i - T_REF);
    assert_moved(&u, &glass, grow);
}

fn static_input<'a>(
    materials: &'a BTreeMap<String, ElasticMaterial>,
    mounts: &'a [Mount],
) -> StaticInput<'a> {
    StaticInput {
        t_ref: Temperature::new(T_REF),
        materials,
        body_force: [BodyForce::new(0.0); 3],
        rollers: &[],
        mounts,
        nodal_stress: false,
    }
}

/// The structural run directories under `runs_root`.
fn structural_runs(runs_root: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(runs_root)
        .map(|d| d.map(|e| e.expect("entry").path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| {
            std::fs::read_to_string(p.join("manifest.json"))
                .is_ok_and(|m| m.contains("rumi-structural"))
        })
        .collect()
}

/// A thermal run with a joint and a structural run with no bond there: refused, naming the joint, by the
/// runs that existed before bonds too; and bad bonds are refused before the run.
#[test]
fn joint_without_bond_and_bad_bonds_are_refused() {
    let runs_root = fresh("bonds-refused");
    let thermal_run = thermal(ElementOrder::Linear, true, &runs_root);
    let (materials, mounts) = (materials(), clamp());
    match run_static(
        &thermal_run,
        &static_input(&materials, &mounts),
        &StaticOptions::default(),
        &runs_root,
    ) {
        Err(Error::Failed {
            what: "bond",
            detail,
        }) => {
            assert!(detail.contains("joint between metal and glass"), "{detail}")
        }
        other => panic!("want Failed bond, got {other:?}"),
    }
    let with = |k_n: f64, k_s: f64, t: f64, alpha: f64| BondLayer {
        k_n: StiffnessPerArea::new(k_n),
        k_s: StiffnessPerArea::new(k_s),
        thickness: Length::new(t),
        alpha: Cte::new(alpha),
    };
    for (bonds, want) in [
        (
            vec![bond("glass", "metal", LAYER)],
            "joint between metal and glass",
        ),
        (
            vec![bond("metal", "glass", with(0.0, 1.0, 0.1, 0.0))],
            "k_n",
        ),
        (
            vec![bond("metal", "glass", with(1.0, f64::NAN, 0.1, 0.0))],
            "k_s",
        ),
        (
            vec![bond("metal", "glass", with(1.0, 1.0, -0.1, 0.0))],
            "thickness",
        ),
        (
            vec![bond("metal", "glass", with(1.0, 1.0, 0.1, f64::INFINITY))],
            "alpha",
        ),
        (
            vec![bond("metal", "glass", LAYER), bond("metal", "steel", LAYER)],
            "no region \"steel\"",
        ),
    ] {
        match structural(&thermal_run, &bonds, &runs_root) {
            Err(Error::Failed {
                what: "bond",
                detail,
            }) => {
                assert!(detail.contains(want), "{detail}")
            }
            other => panic!("want Failed bond naming {want:?}, got {other:?}"),
        }
    }
    assert!(
        structural_runs(&runs_root).is_empty(),
        "a refused bond left a run"
    );
}

/// No bond, on a thermal run without joints, is the run as before: `run_static_bonded` with no bonds gives
/// `run_static_general`'s run id, and the files are the same bytes.
#[test]
fn no_bond_is_the_run_as_before() {
    let runs_root = fresh("bonds-none");
    let thermal_run = thermal(ElementOrder::Linear, false, &runs_root);
    let run = structural(&thermal_run, &[], &runs_root).expect("run");
    let dir = runs_root.join(run.as_str());
    let files = |dir: &Path| -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().is_some_and(|n| n != "manifest.json"))
            .map(|p| {
                (
                    p.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read(&p).unwrap(),
                )
            })
            .collect()
    };
    let written = files(&dir);
    assert!(!written.contains_key("interfaces.json"));
    std::fs::remove_dir_all(&dir).unwrap();
    let (materials, mounts) = (materials(), clamp());
    let before = run_static(
        &thermal_run,
        &static_input(&materials, &mounts),
        &rumi_structural::StaticOptions {
            general: Some(&BTreeMap::new()),
            ..StaticOptions {
                export: ExportDetail::Regions,
                ..StaticOptions::default()
            }
        },
        &runs_root,
    )
    .expect("run");
    assert_eq!(run, before);
    assert_eq!(files(&runs_root.join(before.as_str())), written);
}

/// The thermal run's `interfaces.json` rewritten to bytes that do not parse is `stale run`, not a JSON error:
/// the stale check runs before the upstream's files are opened (spec E8-01), so the joints are read, and the
/// mesh split, only on a miss.
#[test]
fn a_rewritten_interfaces_json_under_a_thermal_run_is_stale() {
    let runs_root = fresh("bonds-stale-interfaces");
    let thermal_run = thermal(ElementOrder::Linear, true, &runs_root);
    std::fs::write(
        runs_root.join(thermal_run.as_str()).join("interfaces.json"),
        b"not json",
    )
    .expect("rewrite");
    match structural(&thermal_run, &[bond("metal", "glass", LAYER)], &runs_root) {
        Err(Error::Failed {
            what: "stale run",
            detail,
        }) => assert!(detail.contains("interfaces.json"), "{detail}"),
        other => panic!("want Failed stale run, got {other:?}"),
    }
    assert!(
        structural_runs(&runs_root).is_empty(),
        "a stale run left a run"
    );
}
