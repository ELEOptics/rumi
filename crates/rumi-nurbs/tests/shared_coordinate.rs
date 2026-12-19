//! Spec E1-05, the shared coordinate (flat-faces CR; #3294, ftc_08 rc's node 3833): a curve whose control points all
//! share one coordinate lies in that coordinate's plane, so every point of it has that coordinate exactly and its
//! derivatives have 0 there. Evaluated as a rational curve (A4.1 and A4.2), the weighted sum over the weight sum rounds
//! 1 or 2 ulps off it, and a planar face's edge nodes leave the face's plane.
//!
//! oracle: closed-form the convex-hull property (The NURBS Book, P4.2 and P4.3, positive weights): each point of the
//! curve is a convex combination of its control points, so a coordinate they all share is the curve's; measured
//! before the change, a full circle of radius 0.35 about (20, 20, 10) in z = 10 evaluates to 10.000000000000002 or
//! 9.999999999999998 at 436 of 1,000 parameters, and 4 more 2 ulps off

use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_nurbs::{Frame, circle_arc_3d};

fn v(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn coord(p: &Vector3, k: usize) -> f64 {
    [p.x.value(), p.y.value(), p.z.value()][k]
}

/// Given full circles of radius 0.35 in the planes z = 10, x = 146.01825 and y = 434.0098 (axis k the plane's normal);
/// when each is evaluated, with its first and second derivatives, at 1,000 parameters; then the point's coordinate k is
/// the plane's exactly and both derivatives' are 0.
#[test]
fn a_coordinate_every_control_point_shares_is_the_curves_exactly() {
    let o = |x: f64, y: f64, z: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    let planes = [
        (
            2,
            10.0,
            o(20.0, 20.0, 10.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 0.0, 1.0),
        ),
        (
            0,
            146.01825,
            o(146.01825, 13.7623, 37.239),
            v(0.0, 1.0, 0.0),
            v(1.0, 0.0, 0.0),
        ),
        (
            1,
            434.0098,
            o(-241.3, 434.0098, 12.7),
            v(0.0, 0.0, 1.0),
            v(0.0, 1.0, 0.0),
        ),
    ];
    for (k, c, origin, x_axis, z_axis) in planes {
        let frame = Frame {
            origin,
            x_axis,
            z_axis,
        };
        let curve = circle_arc_3d(
            &frame,
            Length::new(0.35),
            Param::new(0.0),
            Param::new(std::f64::consts::TAU),
        )
        .expect("a circle");
        assert!(
            curve
                .control_points()
                .iter()
                .all(|p| coord(&v(p.x.value(), p.y.value(), p.z.value()), k) == c)
        );
        let (a, b) = curve.domain();
        let mut off = 0;
        for i in 0..1000 {
            let u = Param::new(a.value() + (b.value() - a.value()) * i as f64 / 1000.0);
            let d = curve.derivatives(u, 2).expect("derivatives");
            if coord(&d[0], k) != c || coord(&d[1], k) != 0.0 || coord(&d[2], k) != 0.0 {
                off += 1;
            }
        }
        assert_eq!(
            off,
            0,
            "plane {} = {c}: parameters off it",
            ["x", "y", "z"][k]
        );
    }
}
