//! The deck `rumi-ccx` writes for a gmsh-meshed body is read in full by the pinned ccx 2.23 (CR #547).
//!
//! oracle: property ccx returns `NT` for each of the mesh's nodes with no `*ERROR` (a short read of the
//! `*NODE` / `*ELEMENT` blocks drops nodes, so `dat::read` finds fewer than the mesh has).

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_ccx::{Axis, Convection, FacePlane, ThermalCase, run_thermal};
use rumi_core::{Conductivity, HeatTransferCoeff, Length, Temperature};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};

#[test]
fn bar_tet4_thermal_reads_every_node() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("meshed_deck_bar");
    let _ = std::fs::remove_dir_all(&root);
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (_, mesh) = rumi_mesh_gmsh::mesh_step_spec(&step, &spec, &root).expect("mesh");
    let plane = |axis, at| FacePlane {
        axis,
        at: Length::new(at),
    };
    // Convection on every boundary tag, as the bar cross-check puts it on the lateral ones.
    let convection: Vec<Convection> = mesh
        .boundary
        .keys()
        .map(|tag| Convection {
            face: tag.clone(),
            h: HeatTransferCoeff::new(10.0),
            ambient: Temperature::new(293.15),
        })
        .collect();
    let case = ThermalCase {
        fixed: vec![
            (plane(Axis::Z, 0.0), Temperature::new(293.15)),
            (plane(Axis::Z, 100.0), Temperature::new(313.15)),
        ],
        convection,
        k: BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(167.0))]),
    };
    let out = run_thermal(&mesh, &case, &root).expect("ccx reads the deck in full");
    assert_eq!(out.temperature.len(), mesh.nodes.len());
}
