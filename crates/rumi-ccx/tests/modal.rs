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
use rumi_structural::{MassQuadrature, inertia_force_with, solve_modes_with};
use serde_json::Value;

use tolerances::{MODAL_EXACT_MASS_TET10_REL, MODAL_XCHECK_REL};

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

/// `r_fᵀ M_ff r_f` along x, y and z (kg) of the column meshed at 5 mm with `order`, with `quadrature`:
/// the unit translation on the components the base's rollers leave free, summed over those components.
fn free_translation_mass(mesh: &rumi_mesh::VolumeMesh, quadrature: MassQuadrature) -> [f64; 3] {
    let held: std::collections::BTreeSet<(usize, usize)> =
        rumi_structural::constraints(mesh, &base(), &[])
            .expect("constraints")
            .into_iter()
            .map(|(n, a, _)| (n, a as usize))
            .collect();
    let free = |n: usize, c: usize| !held.contains(&(n, c));
    let density = rumi_mesh::per_region(mesh, &density(), "density").expect("density");
    std::array::from_fn(|axis| {
        let a: Vec<[rumi_core::Acceleration; 3]> = (0..mesh.nodes.len())
            .map(|n| {
                std::array::from_fn(|c| {
                    let on = c == axis && free(n, c);
                    rumi_core::Acceleration::new(if on { 1.0 } else { 0.0 })
                })
            })
            .collect();
        let f = inertia_force_with(mesh, &density, &a, quadrature).expect("inertia force");
        (0..mesh.nodes.len())
            .filter(|&n| free(n, axis))
            .map(|n| f[n][axis].value())
            .sum()
    })
}

/// The column meshed at 5 mm with `order` under `name`, and CalculiX's modal result on it.
fn calculix(order: ElementOrder, name: &str) -> (rumi_mesh::VolumeMesh, rumi_ccx::ModalResult) {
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
    let case = ModalCase {
        materials: materials(),
        density: density(),
        rollers: base(),
        mounts: Vec::new(),
        modes: MODES,
    };
    let result = run_modal(&mesh, &case, &runs_root).expect("ccx modal run");
    (mesh, result)
}

/// Given the column, Tet10 and Tet4; when CalculiX prints its total effective mass; then each component
/// is rumi's `r_fᵀ M_ff r_f` with the stiffness's mass rule within `MODAL_XCHECK_REL`, and not the exact
/// mass's (the fact `MassQuadrature::StiffnessRule` rests on).
/// oracle: reference CalculiX 2.23's `TOTAL EFFECTIVE MASS` (module comment; review of row `modal`)
#[test]
fn calculix_s_total_effective_mass_is_the_stiffness_rule_s() {
    for (order, name) in [
        (ElementOrder::Quadratic, "ccx_modal_mass_tet10"),
        (ElementOrder::Linear, "ccx_modal_mass_tet4"),
    ] {
        let (mesh, ccx) = calculix(order, name);
        let rule = free_translation_mass(&mesh, MassQuadrature::StiffnessRule);
        let exact = free_translation_mass(&mesh, MassQuadrature::Exact);
        for c in 0..3 {
            let printed = ccx.total_effective_mass[c].value();
            let (rel, rel_exact) = (
                (rule[c] - printed) / printed,
                (exact[c] - printed) / printed,
            );
            println!(
                "{name}: axis {c}: CalculiX {printed} kg, rumi with its rule {} kg (rel {rel:e}), exact {} kg (rel {rel_exact:e})",
                rule[c], exact[c]
            );
            assert!(
                rel.abs() <= MODAL_XCHECK_REL,
                "{name}: axis {c}: rel {rel:e}"
            );
            assert!(
                rel_exact.abs() > MODAL_XCHECK_REL,
                "{name}: axis {c}: the exact mass matches too (rel {rel_exact:e})"
            );
        }
    }
}

/// Given the Tet10 column; when rumi's modal run (the exact mass) and CalculiX compute its lowest modes;
/// then they differ by at most `MODAL_EXACT_MASS_TET10_REL`, half the relative difference of the two mass
/// rules' `r_fᵀ M_ff r_f` rounded up, and half the difference measured here is under it.
/// oracle: reference CalculiX 2.23 (module comment), with the bound of `tests/tolerances.rs`
#[test]
fn the_tet10_run_is_within_the_mass_rule_s_bound_of_calculix() {
    let (exact, _, ccx) = three(ElementOrder::Quadratic, "ccx_modal_bound_tet10");
    let (mesh, _) = calculix(ElementOrder::Quadratic, "ccx_modal_bound_tet10_mass");
    let (rule, full) = (
        free_translation_mass(&mesh, MassQuadrature::StiffnessRule),
        free_translation_mass(&mesh, MassQuadrature::Exact),
    );
    let half = (0..3)
        .map(|c| 0.5 * ((full[c] - rule[c]) / full[c]).abs())
        .fold(0.0, f64::max);
    println!("half the mass rules' difference: {half:e} (bound {MODAL_EXACT_MASS_TET10_REL:e})");
    assert!(half <= MODAL_EXACT_MASS_TET10_REL, "{half:e}");
    let worst = exact
        .iter()
        .zip(&ccx)
        .map(|(e, c)| ((e - c) / c).abs())
        .fold(0.0, f64::max);
    println!("rumi's run against CalculiX: {worst:e}");
    assert!(worst <= MODAL_EXACT_MASS_TET10_REL, "{worst:e}");
}
