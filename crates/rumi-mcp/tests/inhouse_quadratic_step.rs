//! ADR-0068: the `mesh` tool takes `order: quadratic` with `mesher: inhouse` and a `step_path`. A STEP of one
//! solid is a Tet10 mesh run (the in-house Tet4 mesh promoted by `promote_solids`); a STEP of more than one solid
//! is `not_implemented` and no run is written; a linear request names the run it named before.
//!
//! oracle: property ADR-0068 and spec E8-01 (`order` with `mesher: inhouse`): one solid gives Tet10, its mid-edge
//! nodes on their straight edges' midpoints (every face of the hex prism is planar, ADR-0064's rule for a plane),
//! and it passes every mesh check; more than one solid is `not_implemented`

use std::path::PathBuf;

use rumi_core::tolerance::COINCIDENT;
use rumi_mcp::call;
use rumi_mesh_inhouse::{Spec, mesh_step};
use rumi_validate::{Check, Validate};
use serde_json::json;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

fn runs(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// VTK_QUADRATIC_TETRA's edges, in `tet_mids` order.
const EDGES: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];

/// Given `hex_prism.step` (one solid) with `mesher: inhouse` at 5 mm; when `mesh` runs it with `order: quadratic`
/// and with the default order; then the quadratic run is a Tet10 mesh (ten nodes per tet, each mid-edge node at
/// its edge's midpoint within `COINCIDENT`, every mesh check passed, the boundary's Tri6 mid-edge nodes present),
/// its `params.json` names the order, and it is a run of its own; the linear run is the one
/// `rumi_mesh_inhouse::mesh_step` names, as before this change.
#[test]
fn a_quadratic_inhouse_mesh_of_one_solid_is_tet10() {
    let root = runs("a_quadratic_inhouse_mesh_of_one_solid_is_tet10");
    let step = fixtures().join("hex_prism.step");
    let request = |order: &str| {
        json!({"step_path": step, "size_mm": 5.0, "mesher": "inhouse", "order": order}).to_string()
    };
    let quadratic = call("mesh", &request("quadratic"), &root).expect("Tet10 mesh of one solid");
    let dir = root.join(&quadratic.run_id);
    let mesh = rumi_mesh_inhouse::open_mesh(&dir).expect("open the Tet10 run");
    assert!(!mesh.tets.is_empty());
    assert_eq!(
        mesh.tet_mids.len(),
        mesh.tets.len(),
        "one mid-edge set per tet"
    );
    assert!(
        !mesh.boundary_mids.is_empty(),
        "Tri6 mid-edge nodes on the boundary"
    );
    let report = mesh.validate();
    assert!(
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
        "{report}"
    );
    let mut worst = 0.0_f64;
    for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for ((i, j), m) in EDGES.iter().zip(mids) {
            let (a, b, p) = (mesh.nodes[tet[*i]], mesh.nodes[tet[*j]], mesh.nodes[*m]);
            let off = [
                (a.x.value() + b.x.value()) / 2.0 - p.x.value(),
                (a.y.value() + b.y.value()) / 2.0 - p.y.value(),
                (a.z.value() + b.z.value()) / 2.0 - p.z.value(),
            ];
            worst = worst.max(off.iter().map(|c| c * c).sum::<f64>().sqrt());
        }
    }
    println!(
        "hex prism 5 mm Tet10 in-house: {} tets, {} nodes, worst mid-edge node {worst:e} mm off its edge's midpoint",
        mesh.tets.len(),
        mesh.nodes.len()
    );
    assert!(worst <= COINCIDENT.length().value(), "{worst} mm");
    let params = std::fs::read_to_string(dir.join("params.json")).expect("params.json");
    assert!(params.contains(r#""order":"quadratic""#), "{params}");

    let linear = call("mesh", &request("linear"), &root).expect("Tet4 mesh");
    assert_ne!(linear.run_id, quadratic.run_id);
    let spec = Spec {
        max_edge: rumi_core::Length::new(5.0),
        import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (core, _) = mesh_step(&step, &spec, &root).expect("core Tet4 run");
    assert_eq!(linear.run_id, core.id.as_str());
}

/// Given a copy of `two_slab.step` (two solids) without its face map, with `mesher: inhouse` and
/// `order: quadratic`; when `mesh` runs it; then a Tet10 mesh run that passes every mesh check, each mid-edge node
/// at its edge's midpoint within `COINCIDENT` (every face of the slabs is planar), its `params.json` naming the
/// order: a Tet10 of more than one solid is offered (ADR-0070).
#[test]
fn a_quadratic_inhouse_mesh_of_two_solids_is_tet10() {
    let dir = runs("a_quadratic_inhouse_mesh_of_two_solids_is_tet10");
    std::fs::create_dir_all(&dir).expect("scratch");
    let step = dir.join("two_slab.step");
    std::fs::copy(fixtures().join("two_slab.step"), &step).expect("copy");
    let root = dir.join("runs");
    let request =
        json!({"step_path": step, "size_mm": 5.0, "mesher": "inhouse", "order": "quadratic"});
    let out = call("mesh", &request.to_string(), &root).expect("Tet10 of two solids");
    let run = root.join(&out.run_id);
    let mesh = rumi_mesh_inhouse::open_mesh(&run).expect("open the Tet10 run");
    assert!(!mesh.tets.is_empty());
    assert_eq!(
        mesh.tet_mids.len(),
        mesh.tets.len(),
        "one mid-edge set per tet"
    );
    assert!(
        !mesh.boundary_mids.is_empty(),
        "Tri6 mid-edge nodes on the boundary"
    );
    let report = mesh.validate();
    assert!(
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
        "{report}"
    );
    let mut worst = 0.0_f64;
    for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for ((i, j), m) in EDGES.iter().zip(mids) {
            let (a, b, p) = (mesh.nodes[tet[*i]], mesh.nodes[tet[*j]], mesh.nodes[*m]);
            let off = [
                (a.x.value() + b.x.value()) / 2.0 - p.x.value(),
                (a.y.value() + b.y.value()) / 2.0 - p.y.value(),
                (a.z.value() + b.z.value()) / 2.0 - p.z.value(),
            ];
            worst = worst.max(off.iter().map(|c| c * c).sum::<f64>().sqrt());
        }
    }
    println!(
        "two slabs 5 mm Tet10 in-house: {} tets, {} nodes, worst mid-edge node {worst:e} mm off its edge's midpoint",
        mesh.tets.len(),
        mesh.nodes.len()
    );
    assert!(worst <= COINCIDENT.length().value(), "{worst} mm");
    let params = std::fs::read_to_string(run.join("params.json")).expect("params.json");
    assert!(params.contains(r#""order":"quadratic""#), "{params}");
}
