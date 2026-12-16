//! Spec E4-05 step 6's angle loop on a ring's planar ends (#3332): the loop's "no lower" end waits for three passes in
//! a row with no fewer triangles under the floor, so the ends' first passes of slivers do not end it.
//!
//! oracle: property spec E4-05 step 6 (the angle rule's floor, the user's 20 degrees) as amended by CR #3332; the ring
//! of #3332, whose ends stopped after one pass with no fewer under the floor, at 20 mm with 238 of 268 and 237 of 265 triangles
//! under it

use rumi_core::units::{Angle, Length};
use rumi_mesh_surf::{Params, Sizing};
use rumi_parts::{PartSpec, Ring, axis_frame};

/// The smallest corner angle of triangle `t` in 3D, in radians.
fn min_corner(p: [[f64; 3]; 3]) -> f64 {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    (0..3)
        .map(|i| {
            let (u, v) = (sub(p[(i + 1) % 3], p[i]), sub(p[(i + 2) % 3], p[i]));
            (dot(u, v) / (dot(u, u) * dot(v, v)).sqrt())
                .clamp(-1.0, 1.0)
                .acos()
        })
        .fold(f64::INFINITY, f64::min)
}

/// Given the ring 17.5 x 40 x 100 at a size of 20 mm and the 20 degree floor, whose planar ends left the angle loop
/// after one pass with no fewer under the floor, with 238 of 268 and 237 of 265 triangles under it (#3332); when its surface is meshed; then no triangle of
/// either end is under the floor.
#[test]
fn a_ring_s_planar_ends_reach_the_angle_floor() {
    let part = PartSpec::Spacer(Ring {
        name: "ring".into(),
        frame: axis_frame(),
        inner_radius: Length::new(17.5),
        outer_radius: Length::new(40.0),
        length: Length::new(100.0),
    })
    .build(rumi_brep::NoChecker)
    .expect("the ring builds");
    let floor = 20f64.to_radians();
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(20.0),
            min_angle: Angle::new(floor),
        }),
        ..Params::default()
    };
    let m = rumi_mesh_surf::mesh(&part.brep, part.solid(), &params).expect("the ring meshes");
    let p = |i: usize| {
        [
            m.nodes[i].x.value(),
            m.nodes[i].y.value(),
            m.nodes[i].z.value(),
        ]
    };
    // The ring's planar ends, by their tags (`rumi_parts`' table: `<name>:end0` on z = 0, `<name>:end1` on z = length).
    for tag in ["ring:end0", "ring:end1"] {
        let tris = &m.boundary[tag];
        let under = tris
            .iter()
            .filter(|t| min_corner([p(t[0]), p(t[1]), p(t[2])]) < floor)
            .count();
        assert_eq!(
            under,
            0,
            "{tag}: triangles under the floor, of {}",
            tris.len()
        );
    }
}
