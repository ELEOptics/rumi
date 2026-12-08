//! Roadmap row `modal` (R16, ADR-0066): a modal run through `rumi-jobs`, on the Tet10 Gmsh mesh of
//! `bar.step` (a 10 × 10 × 100 mm box).
//!
//! oracle: metamorphic the run reports what `rumi_fem::solve_modes` and `rumi_fem::base_shake` give for
//! its mesh and the constraints `rumi_structural::constraints` resolves (to the bit); closed-form the
//! clamped bar's first bending pair against Euler–Bernoulli (β₁L = 1.8751) and its mass ρ V; property a
//! cantilever's free end moves along the shake as a rigid section, so the RMS of its area mean equals
//! each node's RMS there; spec ADR-0066 for the files, the export's keys (read by the version 1, the
//! extended and the modal readers), the run inputs and the refusals.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{AccelerationPsd, Cte, Density, Frequency, Length, Point3, Ratio, Stress};
use rumi_fem::{BaseShake, Spectrum};
use rumi_mesh::{FieldExport, FullExport, ModalExport, VolumeMesh};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{
    Axis, ElasticMaterial, FacePlane, ModalInput, Mount, RunId, constraints, run_modal,
};
use serde_json::Value;

use common::{read_json, upstream_of};
use tolerances::{JSON_READ_REL, MODAL_MASS_REL, MODAL_RUN_BENDING_REL, TIP_FACE_UNIFORM_REL};

const E_PA: f64 = 70e9;
const RHO: f64 = 2700.0;

fn materials() -> BTreeMap<String, ElasticMaterial> {
    BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(0.3),
            alpha: Cte::new(0.0),
        },
    )])
}

fn density() -> BTreeMap<String, Density> {
    BTreeMap::from([("gmsh:1".to_string(), Density::new(RHO))])
}

/// The clamp: x, y and z held on the plane z = 0.
fn clamp() -> Vec<(FacePlane, Axis)> {
    let plane = FacePlane {
        axis: Axis::Z,
        at: Length::new(0.0),
    };
    vec![(plane, Axis::X), (plane, Axis::Y), (plane, Axis::Z)]
}

/// The bar's Tet10 mesh run at 5 mm, under a fresh `runs_root`.
fn bar(name: &str) -> (PathBuf, RunId, VolumeMesh) {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs_root);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (run, _) = rumi_mesh_gmsh::mesh_step_spec(&step, &spec, &runs_root).expect("mesh run");
    let mesh = rumi_mesh_gmsh::open_mesh(&run.dir).expect("open mesh");
    (runs_root, run.id, mesh)
}

/// The components the clamp holds, as `solve_modes` takes them.
fn held(mesh: &VolumeMesh, rollers: &[(FacePlane, Axis)]) -> Vec<(usize, Axis)> {
    constraints(mesh, rollers, &[])
        .expect("constraints")
        .into_iter()
        .map(|(n, a, _)| (n, a))
        .collect()
}

fn per_tet<T: Clone>(mesh: &VolumeMesh, value: T) -> Vec<T> {
    vec![value; mesh.tets.len()]
}

fn run_dirs(runs_root: &Path) -> usize {
    std::fs::read_dir(runs_root).map_or(0, |d| d.count())
}

/// Whether numbers read back from a run's JSON are the values the library computes: equal to the
/// parse's rounding (`11-quirks.md`, 2026-12-01: serde_json's default float parse is not exact).
fn read_back(got: &[f64], want: &[f64]) -> bool {
    got.len() == want.len()
        && got
            .iter()
            .zip(want)
            .all(|(g, w)| (g - w).abs() <= JSON_READ_REL * g.abs().max(w.abs()))
}

fn f64s(v: &Value) -> Vec<f64> {
    v.as_array()
        .expect("array")
        .iter()
        .map(|x| x.as_f64().expect("number"))
        .collect()
}

fn shake() -> BaseShake {
    BaseShake {
        direction: [Ratio::new(1.0), Ratio::new(0.0), Ratio::new(0.0)],
        damping: Ratio::new(0.05),
        spectrum: Spectrum::Flat {
            from: Frequency::new(20.0),
            to: Frequency::new(2000.0),
            level: AccelerationPsd::new(0.04),
        },
    }
}

/// oracle: metamorphic and closed-form (module comment): the clamped bar's modes in `modes.json` are
/// `solve_modes`' to the bit, its first bending pair is Euler–Bernoulli's within
/// `MODAL_RUN_BENDING_REL`, its mass is ρ V; the export carries `modes` and each face's `mode_shapes`,
/// and the version 1 and extended readers read it; the same request is the same run.
#[test]
fn a_clamped_bar_s_modes_are_the_library_s() {
    let (runs_root, mesh_run, mesh) = bar("modal_clamped");
    let (materials, density, rollers) = (materials(), density(), clamp());
    let input = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &rollers,
        mounts: &[],
        modes: 4,
        base_shake: None,
    };
    let run = run_modal(&mesh_run, &input, &runs_root).expect("modal run");
    let dir = runs_root.join(run.as_str());
    assert_eq!(
        upstream_of(&read_json(&dir.join("manifest.json"))),
        mesh_run.as_str()
    );
    let modes_json = read_json(&dir.join("modes.json"));

    let material = materials["gmsh:1"];
    let library = rumi_fem::solve_modes(
        &mesh,
        &per_tet(&mesh, material),
        &per_tet(&mesh, Density::new(RHO)),
        &held(&mesh, &rollers),
        4,
    )
    .expect("library modes");
    let modes = modes_json["modes"].as_array().expect("modes");
    assert_eq!(modes.len(), 4);
    assert_eq!(modes_json["rigid_modes"], 0);
    for (i, m) in modes.iter().enumerate() {
        let f = m["frequency_Hz"].as_f64().expect("frequency_Hz");
        assert!(
            read_back(&[f], &[library.frequency[i].value()]),
            "mode {i}: {f} Hz"
        );
        let gamma = f64s(&m["participation"]);
        assert!(
            read_back(&gamma, &library.participation[i].map(Ratio::value)),
            "mode {i}: participation {gamma:?}"
        );
    }
    // The cumulative effective-mass fraction never falls and stays at or under one.
    let mut last = [0.0; 3];
    for m in modes {
        let f = f64s(&m["effective_mass_fraction"]);
        for c in 0..3 {
            assert!(f[c] >= last[c] && f[c] <= 1.0, "{f:?} after {last:?}");
            last[c] = f[c];
        }
    }

    let mass = RHO * 10e-3 * 10e-3 * 100e-3;
    let total = modes_json["total_mass_kg"].as_f64().expect("total_mass_kg");
    assert!(
        ((total - mass) / mass).abs() <= MODAL_MASS_REL,
        "mass {total} kg, want {mass}"
    );
    let (length, side) = (0.100_f64, 0.010_f64);
    let want = 1.8751_f64.powi(2) / (2.0 * std::f64::consts::PI * length * length)
        * (E_PA / RHO * side * side / 12.0).sqrt();
    for m in &modes[..2] {
        let f = m["frequency_Hz"].as_f64().expect("frequency");
        let rel = (f - want) / want;
        println!("modal run: bending at {f} Hz, Euler–Bernoulli {want} Hz, rel {rel:e}");
        assert!(
            rel.abs() <= MODAL_RUN_BENDING_REL,
            "{f} Hz, want {want} (rel {rel:e})"
        );
    }
    assert!(modes_json.get("base_shake").is_none());

    // fields.json and export.json carry the shapes at the faces' nodes.
    let fields = read_json(&dir.join("fields.json"));
    let text = std::fs::read_to_string(dir.join("export.json")).expect("export.json");
    let export: ModalExport = serde_json::from_str(&text).expect("ModalExport");
    assert_eq!(export.run, run.as_str());
    assert_eq!(export.upstream, vec![mesh_run.as_str().to_string()]);
    assert_eq!(export.modes.len(), 4);
    assert!(export.base_shake.is_none());
    for (tag, face) in &export.faces {
        let field = &fields[tag.as_str()];
        let nodes: Vec<u64> = field["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .map(|n| n.as_u64().expect("node"))
            .collect();
        for (i, shape) in face.mode_shapes.iter().enumerate() {
            for (k, &n) in face.nodes.iter().enumerate() {
                assert!(
                    read_back(&shape[k], &library.shape[i][n as usize].map(Ratio::value)),
                    "{tag}, mode {i}, node {n}: {:?}",
                    shape[k]
                );
                let at = nodes
                    .binary_search(&n)
                    .expect("an export node is a fields.json node");
                assert_eq!(
                    f64s(&field["mode_shapes"][i][at]),
                    shape[k],
                    "{tag}, mode {i}, node {n}"
                );
            }
        }
        assert!(face.u_rms_mm.is_none() && field.get("u_rms_mm").is_none());
    }
    let v1: FieldExport = serde_json::from_str(&text).expect("a version 1 reader reads it");
    assert_eq!(v1.faces.len(), export.faces.len());
    let full: FullExport = serde_json::from_str(&text).expect("the extended reader reads it");
    assert_eq!(full.faces.len(), export.faces.len());

    // The same request is the same run; a different count is another.
    assert_eq!(
        run_modal(&mesh_run, &input, &runs_root).expect("again"),
        run
    );
    let five = ModalInput { modes: 5, ..input };
    assert_ne!(run_modal(&mesh_run, &five, &runs_root).expect("five"), run);
}

/// oracle: metamorphic and property (module comment): under a base shake along x each face node's RMS
/// relative displacement is `ShakeResponse::rms` of its shapes, to the bit; on the free end (z = 100
/// mm) every node moves alike along x, so the RMS of the face's area mean is each node's within
/// `TIP_FACE_UNIFORM_REL`; `modes.json` and the export record the shake.
#[test]
fn a_base_shake_run_reports_the_library_response() {
    let (runs_root, mesh_run, mesh) = bar("modal_shake");
    let (materials, density, rollers, shake) = (materials(), density(), clamp(), shake());
    let input = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &rollers,
        mounts: &[],
        modes: 4,
        base_shake: Some(&shake),
    };
    let run = run_modal(&mesh_run, &input, &runs_root).expect("modal run");
    let dir = runs_root.join(run.as_str());
    let library = rumi_fem::solve_modes(
        &mesh,
        &per_tet(&mesh, materials["gmsh:1"]),
        &per_tet(&mesh, Density::new(RHO)),
        &held(&mesh, &rollers),
        4,
    )
    .expect("library modes");
    let response = rumi_fem::base_shake(&library, &shake).expect("library response");

    let record = &read_json(&dir.join("modes.json"))["base_shake"];
    assert_eq!(f64s(&record["direction"]), [1.0, 0.0, 0.0]);
    assert_eq!(record["damping_ratio"].as_f64(), Some(0.05));
    assert_eq!(f64s(&record["band_Hz"]), [20.0, 2000.0]);
    let input_rms = record["input_rms_m_s2"].as_f64().expect("input_rms_m_s2");
    assert!(read_back(&[input_rms], &[response.input_rms().value()]));

    let fields = read_json(&dir.join("fields.json"));
    let mut tip_tag = None;
    for (tag, field) in fields.as_object().expect("fields") {
        let nodes = field["nodes"].as_array().expect("nodes");
        let rms = field["u_rms_mm"].as_array().expect("u_rms_mm");
        for (k, n) in nodes.iter().enumerate() {
            let n = n.as_u64().expect("node") as usize;
            let shape: Vec<[Ratio; 3]> = library.shape.iter().map(|s| s[n]).collect();
            let want = response.rms(&shape).expect("rms").map(Length::value);
            let got = f64s(&rms[k]);
            assert!(
                read_back(&got, &want),
                "{tag}, node {n}: {got:?}, want {want:?}"
            );
        }
        if nodes.iter().all(|n| {
            let p: Point3 = mesh.nodes[n.as_u64().expect("node") as usize];
            p.z.value() == 100.0
        }) {
            tip_tag = Some(tag.clone());
        }
    }
    let tip_tag = tip_tag.expect("a face on z = 100 mm");
    let tip = &fields[tip_tag.as_str()];
    let mean_x = f64s(&tip["u_mean_rms_mm"])[0];
    let mut worst = 0.0_f64;
    for node in tip["u_rms_mm"].as_array().expect("u_rms_mm") {
        let x = f64s(node)[0];
        worst = worst.max(((mean_x - x) / x).abs());
    }
    println!(
        "modal run: the free end's mean moves {mean_x} mm RMS along x; nodes within {worst:e} of it"
    );
    assert!(
        worst <= TIP_FACE_UNIFORM_REL,
        "the free end's nodes differ from its mean by {worst:e}"
    );

    let export: ModalExport =
        serde_json::from_slice(&std::fs::read(dir.join("export.json")).expect("export"))
            .expect("ModalExport");
    let b = export.base_shake.expect("base_shake");
    assert_eq!(b.band_hz, [20.0, 2000.0]);
    let face = &export.faces[&tip_tag];
    assert_eq!(
        face.u_mean_rms_mm,
        Some(f64s(&tip["u_mean_rms_mm"]).try_into().expect("3"))
    );
    assert!(face.u_rms_mm.is_some());
}

/// oracle: spec ADR-0066: a body nothing holds has six rigid-body modes at 0 Hz, and a base shake of it
/// is refused (nothing carries it) with no run left behind.
#[test]
fn a_free_bar_has_six_rigid_modes_and_refuses_a_shake() {
    let (runs_root, mesh_run, _) = bar("modal_free");
    let (materials, density, shake) = (materials(), density(), shake());
    let input = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &[],
        mounts: &[],
        modes: 8,
        base_shake: None,
    };
    let run = run_modal(&mesh_run, &input, &runs_root).expect("free modes");
    let modes_json = read_json(&runs_root.join(run.as_str()).join("modes.json"));
    assert_eq!(modes_json["rigid_modes"], 6);
    for m in &modes_json["modes"].as_array().expect("modes")[..6] {
        assert_eq!(m["frequency_Hz"].as_f64(), Some(0.0));
    }
    let before = run_dirs(&runs_root);
    let shaken = ModalInput {
        base_shake: Some(&shake),
        ..input
    };
    let err = run_modal(&mesh_run, &shaken, &runs_root).expect_err("a free body shaken");
    assert!(
        matches!(
            &err,
            rumi_core::Error::Failed {
                what: "base shake",
                ..
            }
        ),
        "{err:?}"
    );
    assert_eq!(run_dirs(&runs_root), before, "a refused run leaves nothing");
}

/// oracle: spec ADR-0066: a request the run cannot meet is refused before the run starts, naming what is
/// wrong: a mount with a non-zero value (a modal run holds components, it does not move them), a region
/// with no density or a density that is not positive, no mode asked, and a shake that no body can answer.
#[test]
fn bad_requests_are_refused_before_the_run() {
    let (runs_root, mesh_run, _) = bar("modal_refused");
    let (materials, density, rollers) = (materials(), density(), clamp());
    let good = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &rollers,
        mounts: &[],
        modes: 2,
        base_shake: None,
    };
    let before = run_dirs(&runs_root);
    // A corner of the free end, moved 0.1 mm along x.
    let moved = [Mount::Point {
        at: Point3 {
            x: Length::new(0.0),
            y: Length::new(0.0),
            z: Length::new(100.0),
        },
        u: [Some(Length::new(0.1)), None, None],
    }];
    let no_density = BTreeMap::new();
    let negative = BTreeMap::from([("gmsh:1".to_string(), Density::new(-1.0))]);
    let mut bad_shake = shake();
    bad_shake.damping = Ratio::new(0.0);
    let cases: [(ModalInput, &str); 5] = [
        (
            ModalInput {
                mounts: &moved,
                ..good
            },
            "mount",
        ),
        (
            ModalInput {
                density: &no_density,
                ..good
            },
            "material",
        ),
        (
            ModalInput {
                density: &negative,
                ..good
            },
            "material",
        ),
        (ModalInput { modes: 0, ..good }, "modes"),
        (
            ModalInput {
                base_shake: Some(&bad_shake),
                ..good
            },
            "base shake",
        ),
    ];
    for (input, want) in cases {
        let err = run_modal(&mesh_run, &input, &runs_root).expect_err(want);
        match &err {
            rumi_core::Error::Failed { what, detail } => {
                assert_eq!(*what, want, "{detail}");
                println!("refused ({what}): {detail}");
            }
            other => panic!("{want}: {other:?}"),
        }
    }
    assert_eq!(run_dirs(&runs_root), before, "no run was started");
}

/// Given the bar's mesh run; when a modal run asks for more modes than
/// `rumi_core::tolerance::MODAL_MAX_MODES`; then it is refused as `modes` and no run directory is left.
/// oracle: spec ADR-0066 (review of row `modal`: the mode count has a maximum)
#[test]
fn more_modes_than_the_maximum_are_refused_before_the_run() {
    let (runs_root, mesh_run, _) = bar("modal_too_many");
    let (materials, density, rollers) = (materials(), density(), clamp());
    let input = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &rollers,
        mounts: &[],
        modes: rumi_core::tolerance::MODAL_MAX_MODES + 1,
        base_shake: None,
    };
    let before = run_dirs(&runs_root);
    let err = run_modal(&mesh_run, &input, &runs_root).expect_err("too many modes");
    assert!(
        matches!(err, rumi_core::Error::Failed { what: "modes", .. }),
        "{err}"
    );
    assert_eq!(run_dirs(&runs_root), before, "no run left");
}
