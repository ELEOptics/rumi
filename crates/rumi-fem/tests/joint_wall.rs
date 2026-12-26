//! Roadmap row `interface-layers` (R14): the wall with a joint resistance (ADR-0067).
//!
//! oracle: closed-form series conduction through a composite wall with a contact resistance (Incropera,
//! *Fundamentals of Heat and Mass Transfer*, ch. 3, "Contact resistance"): two slabs (k₁, L₁) and (k₂, L₂)
//! between fixed temperatures T₀ and T₁ with a joint of conductance h carry the flux
//! q = (T₁ − T₀) / (L₁/k₁ + 1/h + L₂/k₂); T is linear in each slab and jumps by q / h across the joint. The
//! solution is piecewise linear with the jump on a mesh face, so Tet4 (and Tet10's corners, its mid-edge nodes
//! their edge's mean) hold it to round-off. As h grows the joint becomes the bonded wall (`two_slab.rs` of
//! `rumi-thermal`), within q / h.

mod tolerances;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use rumi_core::{Conductivity, HeatGeneration, HeatTransferCoeff, Length, Temperature};
use rumi_fem::{
    ConductivityTensor, Joint, joint_heat_flow, solve_conduction, solve_conduction_general,
    solve_conduction_general_joined, solve_conduction_joined, solve_conduction_loaded,
};
use rumi_mesh::{VolumeMesh, split_interface};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};

use tolerances::{HEAT_FLOW_REL, JOINT_BONDED_K, TEMPERATURE_K};

/// `two_slab.step`: `metal` from z = 0 to 30 mm under `glass` to z = 50 mm, a 10 × 10 mm section.
const L1_MM: f64 = 30.0;
const L2_MM: f64 = 20.0;
const AREA_M2: f64 = 1e-4;
const K1: f64 = 10.0;
const K2: f64 = 1.0;
const T0: f64 = 300.0;
const T1: f64 = 400.0;

/// Meshed once per order and shared: the tests run in parallel, and clearing a run directory another
/// test's Gmsh is writing to fails that test.
fn two_slab(order: ElementOrder) -> &'static VolumeMesh {
    static LINEAR: OnceLock<VolumeMesh> = OnceLock::new();
    static QUADRATIC: OnceLock<VolumeMesh> = OnceLock::new();
    let cell = match order {
        ElementOrder::Linear => &LINEAR,
        ElementOrder::Quadratic => &QUADRATIC,
        _ => panic!("two_slab: no mesh for {order:?}"),
    };
    cell.get_or_init(|| {
        let step =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("joint-wall-{order:?}"));
        let _ = std::fs::remove_dir_all(&root);
        let spec = MeshSpec {
            size: Length::new(5.0),
            order,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        };
        mesh_step_spec(&step, &spec, &root)
            .unwrap_or_else(|e| panic!("two_slab: {e}"))
            .1
    })
}

fn conductivity(mesh: &VolumeMesh) -> Vec<Conductivity> {
    mesh.regions
        .iter()
        .map(|r| Conductivity::new(if r == "metal" { K1 } else { K2 }))
        .collect()
}

/// `metal:bottom` at T₀ and `glass:top` at T₁, every node of each (mid-edge nodes included).
fn ends(mesh: &VolumeMesh) -> BTreeMap<usize, Temperature> {
    let mut fixed = BTreeMap::new();
    for (tag, t) in [("metal:bottom", T0), ("glass:top", T1)] {
        let nodes = mesh.face_nodes(tag, true);
        assert!(!nodes.is_empty(), "{tag}");
        for n in nodes {
            fixed.insert(n, Temperature::new(t));
        }
    }
    fixed
}

/// The nodes `region`'s tets use in `mesh`, corners and mid-edge nodes: a node's side of a split interface.
fn region_nodes(mesh: &VolumeMesh, region: &str) -> BTreeSet<usize> {
    let mut nodes = BTreeSet::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        if mesh.regions[e] == region {
            nodes.extend(t);
            nodes.extend(mesh.tet_mids.get(e).into_iter().flatten());
        }
    }
    nodes
}

fn wall_with_joint(order: ElementOrder) {
    let mesh = two_slab(order);
    let (split, iface) = split_interface(mesh, "metal", "glass").expect("split");
    let h = 500.0;
    let joint = Joint {
        pairs: &iface,
        h: HeatTransferCoeff::new(h),
    };
    let fixed = ends(&split);
    let solved = solve_conduction_joined(
        &split,
        &conductivity(&split),
        &vec![HeatGeneration::default(); split.nodes.len()],
        &fixed,
        &[],
        &[],
        &[joint],
    )
    .expect("joined solve");
    let (l1, l2) = (L1_MM / 1000.0, L2_MM / 1000.0);
    let q = (T1 - T0) / (l1 / K1 + 1.0 / h + l2 / K2); // W/m², from glass to metal
    let glass = region_nodes(&split, "glass");
    let mut worst: f64 = 0.0;
    for (n, p) in split.nodes.iter().enumerate() {
        let z = p.z.value() / 1000.0;
        let on_b = glass.contains(&n);
        let want = if on_b {
            T1 - q * (l1 + l2 - z) / K2
        } else {
            T0 + q * z / K1
        };
        let err = (solved.temperature[n].value() - want).abs();
        worst = worst.max(err);
        assert!(
            err <= TEMPERATURE_K,
            "node {n} at z {z} m: {} K, want {want} K",
            solved.temperature[n].value()
        );
    }
    // The jump across the joint is q / h at every pair.
    for (a, b) in iface
        .a_side
        .iter()
        .flatten()
        .zip(iface.b_side.iter().flatten())
    {
        let jump = solved.temperature[*b].value() - solved.temperature[*a].value();
        assert!(
            (jump - q / h).abs() <= TEMPERATURE_K,
            "jump {jump} K, want {} K",
            q / h
        );
    }
    // The flux: out at the cold end, through the joint, in at the hot end.
    let face_flow = |tag: &str| -> f64 {
        split
            .face_nodes(tag, false)
            .iter()
            .map(|n| solved.reaction[n].value())
            .sum()
    };
    let qa = q * AREA_M2;
    let through = joint_heat_flow(&split, &joint, &solved.temperature).expect("flow");
    for (got, want, what) in [
        (face_flow("glass:top"), qa, "hot end"),
        (face_flow("metal:bottom"), -qa, "cold end"),
        (through.value(), -qa, "joint, metal to glass"),
    ] {
        assert!(
            (got - want).abs() <= HEAT_FLOW_REL * qa,
            "{what}: {got} W, want {want} W"
        );
    }
    println!(
        "{order:?}: q = {q} W/m², jump {} K, worst nodal error {worst:e} K",
        q / h
    );
}

// oracle: spec agent_docs/roadmap.md row BA
#[test]
fn two_slab_is_meshed_once_per_order() {
    for order in [ElementOrder::Linear, ElementOrder::Quadratic] {
        let (first, second) = (two_slab(order), two_slab(order));
        assert_eq!(first.nodes.as_ptr(), second.nodes.as_ptr(), "{order:?}");
        assert_eq!(
            first.tet_mids.is_empty(),
            order == ElementOrder::Linear,
            "{order:?}"
        );
    }
}

#[test]
fn wall_with_joint_tet4() {
    wall_with_joint(ElementOrder::Linear);
}

#[test]
fn wall_with_joint_tet10() {
    wall_with_joint(ElementOrder::Quadratic);
}

/// h = 1e8 W/(m²·K): the joint's resistance 1/h = 1e-8 m²·K/W against the wall's 0.023, so the split wall
/// is the bonded one within q / h (`JOINT_BONDED_K`).
fn stiff_joint_is_bonded(order: ElementOrder) {
    let mesh = two_slab(order);
    let source = vec![HeatGeneration::default(); mesh.nodes.len()];
    let bonded =
        solve_conduction(mesh, &conductivity(mesh), &source, &ends(mesh)).expect("bonded solve");
    let (split, iface) = split_interface(mesh, "metal", "glass").expect("split");
    let joint = Joint {
        pairs: &iface,
        h: HeatTransferCoeff::new(1e8),
    };
    let solved = solve_conduction_joined(
        &split,
        &conductivity(&split),
        &vec![HeatGeneration::default(); split.nodes.len()],
        &ends(&split),
        &[],
        &[],
        &[joint],
    )
    .expect("joined solve");
    let first = iface.first;
    let mut worst: f64 = 0.0;
    for n in 0..split.nodes.len() {
        let original = if n >= first {
            iface.copied[n - first]
        } else {
            n
        };
        let err = (solved.temperature[n].value() - bonded.temperature[original].value()).abs();
        worst = worst.max(err);
    }
    println!("{order:?}: h = 1e8, largest difference from the bonded wall {worst:e} K");
    assert!(worst <= JOINT_BONDED_K, "{worst} K");
}

#[test]
fn stiff_joint_is_bonded_tet4() {
    stiff_joint_is_bonded(ElementOrder::Linear);
}

#[test]
fn stiff_joint_is_bonded_tet10() {
    stiff_joint_is_bonded(ElementOrder::Quadratic);
}

/// With no joint the joined solves are the solves they extend, to the bit: the isotropic one and the
/// tensor one (review: the old entry points are their twins with no layer).
#[test]
fn no_joint_is_the_conduction_solve_to_the_bit() {
    let mesh = two_slab(ElementOrder::Linear);
    let k = conductivity(mesh);
    let source = vec![HeatGeneration::default(); mesh.nodes.len()];
    let fixed = ends(mesh);
    let plain = solve_conduction_loaded(mesh, &k, &source, &fixed, &[], &[]).expect("plain");
    let joined = solve_conduction_joined(mesh, &k, &source, &fixed, &[], &[], &[]).expect("joined");
    assert_eq!(plain, joined);
    let tensors: Vec<ConductivityTensor> = k
        .iter()
        .map(|&c| ConductivityTensor::isotropic(c))
        .collect();
    let per_tet: Vec<&ConductivityTensor> = tensors.iter().collect();
    let plain =
        solve_conduction_general(mesh, &per_tet, &source, &fixed, &[], &[]).expect("general");
    let joined = solve_conduction_general_joined(mesh, &per_tet, &source, &fixed, &[], &[], &[])
        .expect("general joined");
    assert_eq!(plain, joined);
}
