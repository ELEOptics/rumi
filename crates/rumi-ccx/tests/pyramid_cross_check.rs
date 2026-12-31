//! rumi's Pyramid5 conduction matches CalculiX 2.23 on the same mesh, the pyramid written as `C3D8` with the apex
//! listed four times (#3582, ADR-0106).
//!
//! oracle: reference CalculiX 2.23 (ADR-0016, `agent_docs/oracles/calculix.md`), a subprocess exchanging files.
//! It needs the CalculiX `.conda` env, not Gmsh, and fails, never skips, without it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_ccx::run_thermal_held;
use rumi_core::tolerance::XCHECK_T;
use rumi_core::{Conductivity, HeatGeneration, Length, Point3, Temperature};
use rumi_mesh::VolumeMesh;

/// A 10 mm cube of six pyramids, one on each face, their apexes one node at the middle.
fn cube_of_six_pyramids() -> VolumeMesh {
    let p = |[x, y, z]: [f64; 3]| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    let nodes = [
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 10.0],
        [10.0, 10.0, 10.0],
        [0.0, 10.0, 10.0],
        [5.0, 5.0, 5.0],
    ]
    .map(p)
    .to_vec();
    // Each base is counter-clockwise seen from the apex (VTK_PYRAMID).
    let pyramids = [
        [0, 1, 2, 3],
        [4, 7, 6, 5],
        [0, 4, 5, 1],
        [1, 5, 6, 2],
        [2, 6, 7, 3],
        [3, 7, 4, 0],
    ]
    .map(|[a, b, c, d]| [a, b, c, d, 8])
    .to_vec();
    VolumeMesh {
        nodes,
        pyramids,
        regions: vec!["cube".into(); 6],
        ..VolumeMesh::default()
    }
}

#[test]
fn pyramid_conduction_matches_calculix() {
    let mesh = cube_of_six_pyramids();
    // Three corners held at temperatures no linear field shares with the rest, so the five free corners and the
    // apex depend on the element's matrix.
    let held =
        BTreeMap::from([(0, 300.0), (1, 320.0), (6, 350.0)].map(|(n, t)| (n, Temperature::new(t))));
    let k = Conductivity::new(167.0);
    let rumi = rumi_fem::solve_conduction(
        &mesh,
        &[k; 6],
        &vec![HeatGeneration::new(0.0); mesh.nodes.len()],
        &held,
    )
    .expect("rumi's solve");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pyramid-cross-check");
    let by_region = BTreeMap::from([("cube".to_string(), k)]);
    let ccx = run_thermal_held(&mesh, &held, &by_region, &[], &root).expect("CalculiX's solve");
    assert_eq!(ccx.temperature.len(), rumi.temperature.len());
    for (node, (a, b)) in rumi.temperature.iter().zip(&ccx.temperature).enumerate() {
        let difference = (a.value() - b.value()).abs();
        println!(
            "node {node}: rumi {} ccx {} K, apart {difference:e}",
            a.value(),
            b.value()
        );
        assert!(difference <= XCHECK_T.kelvin().value(), "node {node}");
    }
}
