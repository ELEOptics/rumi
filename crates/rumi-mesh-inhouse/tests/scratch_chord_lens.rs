//! SCRATCH (B2's estimate, never for review): a lens meshed in-house, for the chord against time and size. Runs only
//! with `RUMI_CHORD_LENS` = the size in mm; the chord is `RUMI_SCRATCH_CHORD`, stages by `RUMI_STAGE_LOG`.
//!
//! oracle: measurement scratch/chord-cost.sh, time and counts against the chord

use rumi_core::units::{Length, Point3};
use rumi_parts::{CapFace, CappedDisc, Frame, PartSpec, Profile, axis_frame};

fn mm(v: f64) -> Length {
    Length::new(v)
}

#[test]
fn scratch_chord_lens() {
    let Ok(size) = std::env::var("RUMI_CHORD_LENS") else {
        return;
    };
    let size: f64 = size.parse().unwrap();
    let (rim, zb, zt, rb, ab, rt) = (6.526, 8.202, 11.507, 25.0, 5.5, 25.0);
    let lens = CappedDisc {
        name: "lens".into(),
        frame: Frame {
            origin: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(zb),
            },
            ..axis_frame()
        },
        radius: mm(rim),
        thickness: mm(zt - zb),
        front: CapFace {
            profile: Profile::Sphere { radius: mm(rb) },
            cap_radius: Some(mm(ab)),
        },
        back: CapFace {
            profile: Profile::Sphere { radius: mm(-rt) },
            cap_radius: None,
        },
        front_tag: Some("opt:2".into()),
        back_tag: Some("opt:3".into()),
    };
    let part = PartSpec::CappedDisc(lens)
        .build(rumi_brep::NoChecker)
        .unwrap();
    let t = std::time::Instant::now();
    let r = rumi_mesh_inhouse::mesh_parts(&[part], mm(size));
    match r {
        Ok(m) => eprintln!(
            "LENS size {size} total {:.1} s, {} nodes, {} tets",
            t.elapsed().as_secs_f64(),
            m.nodes.len(),
            m.tets.len()
        ),
        Err(e) => eprintln!(
            "LENS size {size} total {:.1} s, error {e}",
            t.elapsed().as_secs_f64()
        ),
    }
}
