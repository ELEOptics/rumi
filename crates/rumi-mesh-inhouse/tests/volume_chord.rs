//! #3364 (the user's "Document now, fix next", then "Split to recover", 2026-12-16): a wall quad the volume stage leaves on
//! its other diagonal past its face's chord is split at the true-surface point nearest that diagonal's midpoint and the
//! solid meshed again, so every boundary triangle of the volume mesh is within its face's chord at its centroid, as the
//! surface mesh's are.
//!
//! oracle: closed-form cylinder: a boundary triangle's sag at its centroid is R minus the centroid's distance from the
//! axis (spec E4-05's chord test); measured before the fix on #3364: the bore at 0.002 mm reached 3.881e-3 mm (1.94 times)
//! where the surface mesh's worst is 1.994e-3 mm

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::tolerance::DistTol;
use rumi_core::units::Length;
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Chords, Order, mesh_parts_run_chords};
use rumi_parts::{PartSpec, Ring, axis_frame};
use rumi_validate::{Check, Validate};

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn spacer() -> PartSpec {
    PartSpec::Spacer(Ring {
        name: "spacer".into(),
        frame: axis_frame(),
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(2.5),
    })
}

/// The largest of R minus the distance of a boundary triangle's centroid from the z axis, over `tag`'s triangles.
fn worst_sag(m: &VolumeMesh, tag: &str, radius: f64) -> f64 {
    m.boundary[tag]
        .iter()
        .map(|t| {
            let c = [0, 1].map(|k| {
                t.iter()
                    .map(|&i| [m.nodes[i].x.value(), m.nodes[i].y.value()][k])
                    .sum::<f64>()
                    / 3.0
            });
            radius - c[0].hypot(c[1])
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Given the spacer at 1 mm; when it is meshed with every face at 0.002 mm and at the default 0.01 mm; then on both
/// cylinders every boundary triangle of the volume mesh is within that chord at its centroid, and the mesh passes every
/// `rumi-validate` check.
#[test]
fn the_volume_mesh_holds_the_chord_on_both_cylinders() {
    for (chord, name) in [(0.002, "fine"), (0.01, "default")] {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("volume_chord_{name}"));
        let _ = std::fs::remove_dir_all(&root);
        let chords = Chords {
            default: Some(DistTol::new(mm(chord))),
            by_tag: BTreeMap::new(),
        };
        let (_, m) = mesh_parts_run_chords(&[spacer()], mm(1.0), Order::Linear, &chords, &root)
            .expect("the spacer meshes");
        let report = m.validate();
        assert!(
            report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
            "{report}"
        );
        for (tag, r) in [("spacer:inner", 9.0), ("spacer:outer", 12.0)] {
            let sag = worst_sag(&m, tag, r);
            assert!(
                sag <= chord,
                "{tag} at {chord} mm: worst sag {sag:e} mm, {:.2} times the chord",
                sag / chord
            );
        }
    }
}
