//! Exact geometric predicates (ADR-0007). Every topological decision in rumi goes through here.
//!
//! Wraps the `robust` crate (adaptive-precision Shewchuk predicates, MIT OR Apache-2.0).

use rumi_core::Point3;

/// The exact sign of a predicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Strictly positive.
    Positive,
    /// Strictly negative.
    Negative,
    /// Exactly zero (degenerate: coplanar points).
    Zero,
}

/// Exact sign of the signed volume of the tet `a, b, c, d`, i.e. of `(b - a) × (c - a) · (d - a)`.
///
/// `Positive` when `d` lies on the side of plane `abc` that the right-handed normal
/// `(b - a) × (c - a)` points to: a positively oriented Tet4 in VTK and Gmsh node order.
/// `Zero` when the four points are exactly coplanar.
pub fn orient3d(a: Point3, b: Point3, c: Point3, d: Point3) -> Orientation {
    let c3 = |p: Point3| robust::Coord3D {
        x: p.x.value(),
        y: p.y.value(),
        z: p.z.value(),
    };
    // `robust` follows Shewchuk: positive when `d` is *below* `abc`, i.e. the negated signed volume.
    // Its sign is exact, so comparing it with 0 is not a tolerance decision.
    let s = -robust::orient3d(c3(a), c3(b), c3(c), c3(d));
    if s > 0.0 {
        Orientation::Positive
    } else if s < 0.0 {
        Orientation::Negative
    } else {
        Orientation::Zero
    }
}

/// Exact sign of the in-sphere test: `Positive` when `e` lies strictly inside the circumsphere of the tet
/// `a, b, c, d`, `Negative` when strictly outside, `Zero` when the five points are cospherical.
///
/// Precondition: `abcd` is positively oriented in the rumi sense (`orient3d(a, b, c, d)` is not
/// `Negative`); a negatively oriented tet would flip the answer. Checked by `debug_assert!`.
pub fn insphere(a: Point3, b: Point3, c: Point3, d: Point3, e: Point3) -> Orientation {
    debug_assert!(orient3d(a, b, c, d) != Orientation::Negative);
    let c3 = |p: Point3| robust::Coord3D {
        x: p.x.value(),
        y: p.y.value(),
        z: p.z.value(),
    };
    // `robust` needs its own positive order, which is rumi-`Negative`: swapping `a` and `b` flips the
    // orientation. Its sign is exact, so comparing it with 0 is not a tolerance decision.
    let s = robust::insphere(c3(b), c3(a), c3(c), c3(d), c3(e));
    if s > 0.0 {
        Orientation::Positive
    } else if s < 0.0 {
        Orientation::Negative
    } else {
        Orientation::Zero
    }
}

/// `insphere` with ties broken by a symbolic perturbation ordered by `ids` (Devillers and Teillaud 2011).
/// Not implemented yet (#1225).
pub fn insphere_sos(points: [Point3; 5], ids: [usize; 5]) -> Orientation {
    let _ = (points, ids);
    todo!("#1225")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Length;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    #[test]
    fn orient3d_signs_positive_negative_and_coplanar_tets() {
        let (o, x, y, z) = (p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.));
        assert_eq!(orient3d(o, x, y, z), Orientation::Positive);
        assert_eq!(orient3d(o, y, x, z), Orientation::Negative);
        assert_eq!(orient3d(o, x, y, p(0.3, 0.7, 0.)), Orientation::Zero);
    }

    #[test]
    fn insphere_signs_inside_outside_and_cospherical() {
        let (o, x, y, z) = (p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.));
        assert_eq!(
            insphere(o, x, y, z, p(0.5, 0.5, 0.5)),
            Orientation::Positive
        );
        assert_eq!(insphere(o, x, y, z, p(2., 2., 2.)), Orientation::Negative);
        assert_eq!(insphere(o, x, y, z, p(1., 1., 1.)), Orientation::Zero);
    }
}
