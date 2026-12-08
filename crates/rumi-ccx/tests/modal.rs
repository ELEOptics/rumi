//! Roadmap row `modal` (R16, ADR-0066), oracle `reference`: the lowest natural frequencies of the
//! two-slab column of `fixtures/step/two_slab.step` (a 10 × 10 × 30 mm `metal` under a 10 × 10 × 20 mm
//! `glass`, bonded), held at its base, from rumi's modal run and from CalculiX `*FREQUENCY` on the same
//! mesh, Tet10 and Tet4, each region with its own density.
//!
//! oracle: reference CalculiX 2.23 (ADR-0016), a subprocess exchanging files
//! (`agent_docs/oracles/calculix.md`): `*FREQUENCY` with `*DENSITY`, written from the manual's keyword
//! descriptions. CalculiX integrates the element mass with its stiffness's rule (one point for `C3D4`,
//! four for `C3D10`), not exactly: its printed total effective mass is that rule's `r_fᵀ M_ff r_f` to
//! seven digits (0.01243063 kg on the Tet4 mesh, 0.01293240 kg on the Tet10 one; the exact consistent
//! mass gives 0.01247214 and 0.01294416), measured with the pinned binary on these meshes, 2026-12-07.
//! So rumi solves the same mesh twice: with `MassQuadrature::StiffnessRule`, the same mass and
//! stiffness as CalculiX, where the frequencies differ by the eigen-solves' convergence and the `.dat`
//! print precision (`MODAL_XCHECK_REL`); and as its modal run does, with the exact consistent mass,
//! whose difference from CalculiX is printed (the mass rule's, at the order of the mesh's error).

mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_ccx::{Axis, ElasticMaterial, FacePlane, ModalCase, Mount, run_modal};
use rumi_core::{Cte, Density, Length, Point3, Ratio, Stress};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::ModalInput;
use rumi_structural::{MassQuadrature, solve_modes_with};
use serde_json::Value;

use tolerances::MODAL_XCHECK_REL;

const MODES: usize = 6;

fn materials() -> BTreeMap<String, ElasticMaterial> {
    let m = |e: f64, nu: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(0.0),
    };
    BTreeMap::from([
        ("metal".to_string(), m(70e9, 0.33)),
        ("glass".to_string(), m(82e9, 0.206)),
    ])
}

fn density() -> BTreeMap<String, Density> {
    BTreeMap::from([
        ("metal".to_string(), Density::new(2700.0)),
        ("glass".to_string(), Density::new(2510.0)),
    ])
}

fn base() -> Vec<(FacePlane, Axis)> {
    let plane = FacePlane {
        axis: Axis::Z,
        at: Length::new(0.0),
    };
    vec![(plane, Axis::X), (plane, Axis::Y), (plane, Axis::Z)]
}

/// The lowest `MODES` frequencies (Hz) of the column meshed at 5 mm with `order`: rumi's modal run (the
/// exact mass), rumi with the stiffness's mass rule, and CalculiX.
fn three(order: ElementOrder, name: &str) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs_root);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let spec = MeshSpec {
        size: Length::new(5.0),
        order,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (mesh_run, _) = rumi_mesh_gmsh::mesh_step_spec(&step, &spec, &runs_root).expect("mesh");
    let mesh = rumi_mesh_gmsh::open_mesh(&mesh_run.dir).expect("open mesh");
    let (materials, density, rollers) = (materials(), density(), base());

    let input = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &rollers,
        mounts: &[],
        modes: MODES,
        base_shake: None,
    };
    let run = rumi_structural::run_modal_on_mesh(&mesh, &mesh_run.id, &input, &runs_root)
        .expect("rumi modal run");
    let text = std::fs::read_to_string(runs_root.join(run.as_str()).join("modes.json"))
        .expect("modes.json");
    let modes: Value = serde_json::from_str(&text).expect("modes.json parses");
    let rumi: Vec<f64> = modes["modes"]
        .as_array()
        .expect("modes")
        .iter()
        .map(|m| m["frequency_Hz"].as_f64().expect("frequency_Hz"))
        .collect();

    let held: Vec<(usize, Axis)> = rumi_structural::constraints(&mesh, &rollers, &[])
        .expect("constraints")
        .into_iter()
        .map(|(n, a, _)| (n, a))
        .collect();
    let reduced = solve_modes_with(
        &mesh,
        &rumi_mesh::per_region(&mesh, &materials, "material").expect("materials"),
        &rumi_mesh::per_region(&mesh, &density, "density").expect("density"),
        &held,
        MODES,
        MassQuadrature::StiffnessRule,
    )
    .expect("rumi with the stiffness's mass rule");
    let reduced: Vec<f64> = reduced.frequency.iter().map(|f| f.value()).collect();

    let case = ModalCase {
        materials,
        density,
        rollers,
        mounts: Vec::new(),
        modes: MODES,
    };
    let ccx = run_modal(&mesh, &case, &runs_root).expect("ccx modal run");
    let job = runs_root.join(ccx.run.as_str()).join("job.inp");
    let deck = std::fs::read_to_string(job).expect("job.inp");
    assert!(deck.contains("*FREQUENCY"), "{deck}");
    assert!(
        deck.contains("*DENSITY\n2.7e3\n"),
        "metal's density in the deck"
    );
    (
        rumi,
        reduced,
        ccx.frequency.iter().map(|f| f.value()).collect(),
    )
}

/// Asserts rumi with CalculiX's mass rule within `MODAL_XCHECK_REL` of CalculiX; prints rumi's run
/// (the exact mass) against both.
fn compare(name: &str, (exact, rumi, ccx): (Vec<f64>, Vec<f64>, Vec<f64>)) {
    assert_eq!(exact.len(), MODES, "{name}: rumi {exact:?}");
    assert_eq!(rumi.len(), MODES, "{name}: rumi {rumi:?}");
    assert_eq!(ccx.len(), MODES, "{name}: ccx {ccx:?}");
    let mut worst = 0.0_f64;
    let mut worst_exact = 0.0_f64;
    for i in 0..MODES {
        let (e, r, c) = (exact[i], rumi[i], ccx[i]);
        let rel = (r - c) / c;
        println!(
            "{name}: mode {i}: rumi (CalculiX's mass rule) {r} Hz, CalculiX {c} Hz, rel {rel:e}; \
             rumi's run (exact mass) {e} Hz, rel {:e}",
            (e - c) / c
        );
        worst = worst.max(rel.abs());
        worst_exact = worst_exact.max(((e - c) / c).abs());
    }
    println!("{name}: rumi's run (exact mass) differs from CalculiX by at most {worst_exact:e}");
    println!("{name}: largest relative difference {worst:e} (tolerance {MODAL_XCHECK_REL:e})");
    assert!(
        worst <= MODAL_XCHECK_REL,
        "{name}: frequencies differ by {worst:e}"
    );
}

/// oracle: reference (module comment), Tet10 (CalculiX `C3D10`).
#[test]
fn the_column_s_tet10_modes_match_calculix() {
    compare("Tet10", three(ElementOrder::Quadratic, "ccx_modal_tet10"));
}

/// oracle: reference (module comment), Tet4 (CalculiX `C3D4`).
#[test]
fn the_column_s_tet4_modes_match_calculix() {
    compare("Tet4", three(ElementOrder::Linear, "ccx_modal_tet4"));
}

/// oracle: spec ADR-0066: a modal deck is refused before CalculiX runs when a mount moves a node (a modal
/// run only holds components), no mode is asked or a region has no density.
#[test]
fn a_modal_case_the_deck_cannot_hold_is_refused() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ccx_modal_refused");
    let _ = std::fs::remove_dir_all(&runs_root);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let spec = MeshSpec {
        size: Length::new(10.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (_, mesh) = rumi_mesh_gmsh::mesh_step_spec(&step, &spec, &runs_root).expect("mesh");
    let good = ModalCase {
        materials: materials(),
        density: density(),
        rollers: base(),
        mounts: Vec::new(),
        modes: 2,
    };
    let moved = ModalCase {
        mounts: vec![Mount::Point {
            at: Point3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(50.0),
            },
            u: [Some(Length::new(0.1)), None, None],
        }],
        ..good.clone()
    };
    let none = ModalCase {
        modes: 0,
        ..good.clone()
    };
    let mut missing = good.clone();
    missing.density.remove("glass");
    for (case, what) in [
        (moved, "a moved mount"),
        (none, "no mode"),
        (missing, "no density"),
    ] {
        let err = run_modal(&mesh, &case, &runs_root).expect_err(what);
        assert!(
            matches!(err, rumi_ccx::Error::Model { .. }),
            "{what}: {err}"
        );
        println!("{what}: {err}");
    }
}
