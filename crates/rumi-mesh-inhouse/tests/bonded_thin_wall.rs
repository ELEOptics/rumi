//! Row graded-surface, the thin-wall cap on bonded solids: the surface size field a thin wall asks for is one field for
//! every solid bonded, directly or through others, to the solid that has the wall, so an edge two solids share is cut into the same
//! pieces on both sides and the overlay (spec E4-09, step 3) finds one sampling. A piece that a face of one solid asks to
//! have split (spec E4-05, step 6) is split in the others too.
//!
//! oracle: closed-form the pair's planes and edges; property every `rumi-validate` check passes; fixture
//! `fixtures/step/thin/thin_fin.step` (`thin_fin.py`, Gmsh 4.15.2), a 10 mm cube `block` bonded on x = 0 to `finned`, a
//! 5 x 10 x 10 mm slab with a fin 0.5 mm thick and 20 mm long at its foot

use std::collections::BTreeSet;
use std::path::PathBuf;

use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN};
use rumi_core::units::Length;
use rumi_mesh::SurfaceMesh;
use rumi_mesh_inhouse::{Spec, mesh_solids, solid_surfaces};
use rumi_step::StepModel;
use rumi_validate::{BrepChecks, Check, Validate};

/// The mesh size, mm: ten times the fin's thickness, so the fin is a thin wall (under h / 3) and nothing else is.
const H: f64 = 5.0;

fn model() -> StepModel {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/thin/thin_fin.step");
    let bytes = std::fs::read(path).expect("the fixture");
    rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("reads")
}

fn spec() -> Spec {
    Spec {
        max_edge: Length::new(H),
        import_tolerance: IMPORT_BOOLEAN.length(),
    }
}

/// The y of every node of `m` on the edge x = z = 0 the two solids share, as bits, in order.
fn on_the_shared_edge(m: &SurfaceMesh) -> BTreeSet<u64> {
    let tol = COINCIDENT.length().value();
    m.nodes
        .iter()
        .filter(|p| p.x.value().abs() <= tol && p.z.value().abs() <= tol)
        .map(|p| p.y.value().to_bits())
        .collect()
}

/// Given the block bonded to the finned slab, at 5 mm; when their surfaces are made; then both solids have the same
/// nodes, bit for bit, on the edge they share by the fin, and more than the three a 10 mm edge has at 5 mm: the fin's
/// field reached it on both sides.
/// oracle: closed-form a 10 mm edge at h = 5 mm has nodes at 0, 5 and 10; property the field is one function of the
/// point, so a shared edge is cut alike from both sides
#[test]
fn a_thin_fin_cuts_the_edge_its_solid_shares_with_a_block_alike_in_both() {
    let surfaces = solid_surfaces(&model(), &spec()).expect("the pair's surfaces");
    let [block, finned] = &surfaces[..] else {
        panic!("{} surfaces", surfaces.len());
    };
    let (a, b) = (on_the_shared_edge(block), on_the_shared_edge(finned));
    assert_eq!(a, b, "the two solids' nodes on the shared edge");
    assert!(a.len() > 3, "{} nodes: the field did not reach it", a.len());
}

/// Given the same pair; when it is meshed; then it is one bonded mesh: every checker passes, its regions are the two
/// solids, and no boundary triangle lies on x = 0, where the two 10 x 10 mm faces cover each other.
/// oracle: property `rumi-validate`'s checks and ADR-0054 (a wholly bonded face is no boundary); closed-form the plane
#[test]
fn a_block_bonded_to_a_finned_slab_meshes() {
    let m = mesh_solids(&model(), &spec()).expect("the pair meshes");
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    assert!(Check::ALL.iter().all(|c| report.ran().contains(c)));
    let regions: BTreeSet<&str> = m.regions.iter().map(String::as_str).collect();
    assert_eq!(regions, BTreeSet::from(["block", "finned"]));
    let tol = COINCIDENT.length().value();
    let left = m
        .boundary
        .values()
        .flatten()
        .filter(|t| t.iter().all(|&i| m.nodes[i].x.value().abs() <= tol))
        .count();
    assert_eq!(left, 0, "boundary triangles on the bonded plane");
}

/// Given the same pair at 8 mm, where a face of the block asks to have pieces of the bonded face's upright edges split and
/// no face of the finned slab does; when their surfaces are made; then both solids have the same nodes, bit for bit, on
/// both uprights.
/// oracle: property a shared edge is cut alike from both sides; measurement before the split was shared, the block had
/// nodes at z = 1.25 and 3.75 mm on both and the slab none (this file's commit)
#[test]
fn a_piece_one_solid_splits_on_a_shared_edge_is_split_in_the_other() {
    let at_8 = Spec {
        max_edge: Length::new(8.0),
        ..spec()
    };
    let surfaces = solid_surfaces(&model(), &at_8).expect("the pair's surfaces");
    let tol = COINCIDENT.length().value();
    for y in [0.0, 10.0] {
        let upright = |m: &SurfaceMesh| -> BTreeSet<u64> {
            m.nodes
                .iter()
                .filter(|p| p.x.value().abs() <= tol && (p.y.value() - y).abs() <= tol)
                .map(|p| p.z.value().to_bits())
                .collect()
        };
        assert_eq!(upright(&surfaces[0]), upright(&surfaces[1]), "y = {y}");
    }
}
