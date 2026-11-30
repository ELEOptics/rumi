//! Plan #2470 acceptance tests of the in-house volume mesher, run in the gate.
//!
//! oracle: user R6 as written, kept on #2471 (2026-11-26); property `rumi-validate` checkers

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_core::units::Length;
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Spec, mesh_solids};
use rumi_mesh_surf::{Params, Sizing, mesh};
use rumi_step::StepModel;
use rumi_validate::{BrepChecks, Check, Validate};

/// R6's bar: the smallest dihedral of every tet, in degrees, must be above this.
const R6_MIN_DIHEDRAL_DEG: f64 = 15.0;
/// The smallest triangle angle the surface mesh aims for, in degrees (spec E4-09).
const SURFACE_MIN_ANGLE_DEG: f64 = 20.0;

fn read(stem: &str, import: rumi_core::tolerance::DistTol) -> StepModel {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

/// A triangle as its corners' coordinate bits, rotated to start at the smallest corner.
fn key(m_nodes: &[rumi_core::units::Point3], t: &[usize; 3]) -> [[u64; 3]; 3] {
    let c = t.map(|i| {
        let p = m_nodes[i];
        [
            p.x.value().to_bits(),
            p.y.value().to_bits(),
            p.z.value().to_bits(),
        ]
    });
    let k = (0..3).min_by_key(|&k| c[k]).unwrap();
    [c[k], c[(k + 1) % 3], c[(k + 2) % 3]]
}

/// Checks `m` against R6 and against the surface mesh of solid 0 of `model` at the same size.
fn meets_r6(model: &StepModel, m: &VolumeMesh, max_edge: Length) {
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    let min = report
        .min_dihedral()
        .expect("a dihedral range")
        .radians()
        .to_degrees();
    assert!(min > R6_MIN_DIHEDRAL_DEG, "minimum dihedral {min} degrees");

    let brep = &model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    let params = Params {
        sizing: Some(Sizing {
            max_edge,
            min_angle: rumi_core::units::Angle::new(SURFACE_MIN_ANGLE_DEG.to_radians()),
        }),
        ..Params::default()
    };
    let surface = mesh(brep, solid, &params).expect("the surface mesh");
    let keys = |nodes: &[rumi_core::units::Point3],
                b: &std::collections::BTreeMap<String, Vec<[usize; 3]>>| {
        let mut v: Vec<_> = b.values().flatten().map(|t| key(nodes, t)).collect();
        v.sort();
        v
    };
    assert_eq!(
        keys(&m.nodes, &m.boundary),
        keys(&surface.nodes, &surface.boundary),
        "the volume mesh's boundary is the surface mesh's triangles"
    );
}

/// Given the hex prism (5 mm) and Cooke Lens 1 (1 mm, `IMPORT_COOKE`); when each is meshed in-house alone;
/// then every tet's minimum dihedral is above 15 degrees, every `Check::ALL` passes, and the volume mesh's
/// boundary is the surface mesh's triangles unchanged.
/// oracle: user R6 as written, kept on #2471 (2026-11-26); property `rumi-validate`
#[test]
fn single_solids_meet_r6() {
    let cases = [
        ("hex_prism", IMPORT_BOOLEAN, 5.0),
        ("Cooke Triplet Barrel Demo", IMPORT_COOKE, 1.0),
    ];
    for (stem, import, h) in cases {
        let mut model = read(stem, import);
        // Each solid alone: keep the one named product (the hex prism's only solid, the Cooke's Lens 1).
        let want = if stem.starts_with("Cooke") {
            "Lens 1"
        } else {
            stem
        };
        model.solids.retain(|s| s.product == want);
        assert_eq!(model.solids.len(), 1, "{stem}: product {want}");
        let max_edge = Length::new(h);
        let spec = Spec {
            max_edge,
            import_tolerance: import.length(),
        };
        let t0 = std::time::Instant::now();
        let m = mesh_solids(&model, &spec).unwrap_or_else(|e| panic!("{stem}: {e}"));
        println!("{stem}: mesh_solids wall time {:?}", t0.elapsed());
        meets_r6(&model, &m, max_edge);
    }
}
