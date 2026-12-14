//! The transient step of the pinned CalculiX 2.23 on the bar: one table per output time (plan #3128 M2).
//!
//! oracle: reference CalculiX 2.23 (ADR-0016), a subprocess exchanging files
//! (`agent_docs/oracles/calculix.md`, "Transient step"); the expected tables are the output times the
//! case names, which ccx prints to 8 digits (spec E5-06).

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_ccx::{Axis, FacePlane, TransientCase, run_thermal_transient};
use rumi_core::{Conductivity, Density, Length, SpecificHeat, Temperature, Time};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};

#[test]
fn transient_run_keeps_the_output_times() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("transient_bar");
    let _ = std::fs::remove_dir_all(&runs_root);
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (_, mesh) = rumi_mesh_gmsh::mesh_step_spec(&step, &spec, &runs_root).expect("mesh");
    let region = "gmsh:1".to_string();
    let case = TransientCase {
        fixed: vec![(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(0.0),
            },
            Temperature::new(393.15),
        )],
        convection: Vec::new(),
        k: BTreeMap::from([(region.clone(), Conductivity::new(167.0))]),
        density: BTreeMap::from([(region.clone(), Density::new(2330.0))]),
        specific_heat: BTreeMap::from([(region, SpecificHeat::new(700.0))]),
        t0: Temperature::new(293.15),
        dt: Time::new(1.0),
        times: vec![Time::new(2.0), Time::new(4.0)],
    };
    let result = run_thermal_transient(&mesh, &case, &runs_root).expect("ccx transient run");
    let times: Vec<f64> = result.series.iter().map(|(t, _)| t.value()).collect();
    assert_eq!(times, vec![2.0, 4.0], "one table per output time");
    for (t, table) in &result.series {
        assert_eq!(
            table.len(),
            mesh.nodes.len(),
            "a temperature per node at {t:?}"
        );
    }
    // The far end of the bar (node 0 may sit on the fixed face) warms between 2 s and 4 s.
    let far = (0..mesh.nodes.len())
        .max_by(|&a, &b| mesh.nodes[a].z.partial_cmp(&mesh.nodes[b].z).unwrap())
        .unwrap();
    let tip = |i: usize| result.series[i].1[far].value();
    assert!(
        tip(1) > tip(0),
        "the far end warms: {} then {}",
        tip(0),
        tip(1)
    );
}
