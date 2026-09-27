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
}
