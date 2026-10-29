//! Exact geometric predicates (ADR-0007). Every topological decision in rumi goes through here.
//!
//! Wraps the `robust` crate (adaptive-precision Shewchuk predicates, MIT OR Apache-2.0).

use rumi_core::Point3;

/// `p` as a `robust` coordinate. A NaN or infinite coordinate would compare as `Zero`, silently reported
/// as coplanar or cospherical, so it is a bug in the caller: checked by `debug_assert!`.
fn coord3(p: Point3) -> robust::Coord3D<f64> {
    debug_assert!(is_finite3(p), "predicate coordinates must be finite");
    robust::Coord3D {
        x: p.x.value(),
        y: p.y.value(),
        z: p.z.value(),
    }
}

fn is_finite3(p: Point3) -> bool {
    p.x.value().is_finite() && p.y.value().is_finite() && p.z.value().is_finite()
}

/// The exact sign of a predicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Strictly positive.
    Positive,
    /// Strictly negative.
    Negative,
    /// Exactly zero (degenerate: coplanar for `orient3d`, cospherical for `insphere`).
    Zero,
}

/// Exact sign of the signed volume of the tet `a, b, c, d`, i.e. of `(b - a) × (c - a) · (d - a)`.
///
/// `Positive` when `d` lies on the side of plane `abc` that the right-handed normal
/// `(b - a) × (c - a)` points to: a positively oriented Tet4 in VTK and Gmsh node order.
/// `Zero` when the four points are exactly coplanar. Coordinates must be finite, checked by `debug_assert!`.
pub fn orient3d(a: Point3, b: Point3, c: Point3, d: Point3) -> Orientation {
    // `robust` follows Shewchuk: positive when `d` is *below* `abc`, i.e. the negated signed volume.
    // Its sign is exact, so comparing it with 0 is not a tolerance decision.
    let s = -robust::orient3d(coord3(a), coord3(b), coord3(c), coord3(d));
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
/// Coordinates must be finite, checked by `debug_assert!`.
///
/// Precondition: `abcd` is positively oriented in the rumi sense (`orient3d(a, b, c, d)` is not
/// `Negative`); a negatively oriented tet would flip the answer. Checked by `debug_assert!`.
pub fn insphere(a: Point3, b: Point3, c: Point3, d: Point3, e: Point3) -> Orientation {
    debug_assert!(orient3d(a, b, c, d) != Orientation::Negative);
    // `robust` needs its own positive order, which is rumi-`Negative`: swapping `a` and `b` flips the
    // orientation. Its sign is exact, so comparing it with 0 is not a tolerance decision.
    let s = robust::insphere(coord3(b), coord3(a), coord3(c), coord3(d), coord3(e));
    if s > 0.0 {
        Orientation::Positive
    } else if s < 0.0 {
        Orientation::Negative
    } else {
        Orientation::Zero
    }
}

/// `insphere` with ties broken by a symbolic perturbation ordered by `ids` (Devillers and Teillaud 2011).
///
/// Returns `insphere`'s sign when it is non-zero. Otherwise each point is lifted to the paraboloid and
/// its height is lowered by `eps^rank(ids[i])`, where `rank` is the position of `ids[i]` in ascending
/// order and `eps` is a positive infinitesimal, so the perturbation of the point with the smaller id
/// dominates every later one. The determinant's derivative along the height of point `i` is, up to sign, the
/// `orient3d` of the other four points, so the answer is the first non-zero such term in id order.
/// `Zero` only when `abcd` is flat (`abcd` must otherwise be positively oriented, as for `insphere`).
/// `ids` must be pairwise distinct and the coordinates finite, both checked by `debug_assert!`.
pub fn insphere_sos(points: [Point3; 5], ids: [usize; 5]) -> Orientation {
    debug_assert!(
        (0..5).all(|i| (i + 1..5).all(|j| ids[i] != ids[j])),
        "insphere_sos ids must be pairwise distinct"
    );
    debug_assert!(
        points.iter().all(|p| is_finite3(*p)),
        "predicate coordinates must be finite"
    );
    let [a, b, c, d, e] = points;
    if orient3d(a, b, c, d) == Orientation::Zero {
        return Orientation::Zero;
    }
    let plain = insphere(a, b, c, d, e);
    if plain != Orientation::Zero {
        return plain;
    }
    let mut order = [0usize, 1, 2, 3, 4];
    order.sort_by_key(|&i| ids[i]);
    for i in order {
        let mut rest = points.into_iter().enumerate().filter(|&(k, _)| k != i);
        let mut next = || rest.next().expect("four points remain").1;
        let (p, q, r, s) = (next(), next(), next(), next());
        let o = orient3d(p, q, r, s);
        // Cofactor sign of row `i` in the lifted determinant, negated into rumi's insphere sign.
        let flip = i % 2 == 1;
        match (o, flip) {
            (Orientation::Zero, _) => {}
            (Orientation::Positive, false) | (Orientation::Negative, true) => {
                return Orientation::Positive;
            }
            _ => return Orientation::Negative,
        }
    }
    unreachable!("e completes a non-flat abcd, so its term is non-zero")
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

    #[test]
    fn insphere_sos_cube_is_nonzero_and_carries_ids() {
        let c = |i: usize| {
            p(
                f64::from((i & 1) as u8),
                f64::from(((i >> 1) & 1) as u8),
                f64::from(((i >> 2) & 1) as u8),
            )
        };
        // 0,1,2,4 is a positively oriented tet; the other cube corners are cospherical with it.
        let base = [c(0), c(1), c(2), c(4), c(7)];
        assert_eq!(
            orient3d(base[0], base[1], base[2], base[3]),
            Orientation::Positive
        );
        let mut perms: Vec<[usize; 5]> = vec![];
        let mut push = |v: &mut [usize; 5]| perms.push(*v);
        heap(&mut [0, 1, 2, 3, 4], 5, &mut push);
        assert_eq!(perms.len(), 120);
        for ids in perms {
            let want = insphere_sos(base, ids);
            assert_ne!(want, Orientation::Zero);
            // Cyclic relabelling of b, c, d is an even permutation: same tet, ids carried along.
            let pts = [base[0], base[2], base[3], base[1], base[4]];
            let ids2 = [ids[0], ids[2], ids[3], ids[1], ids[4]];
            assert_eq!(insphere_sos(pts, ids2), want);
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "finite")]
    fn orient3d_nan_coordinate_panics_in_debug() {
        let (o, x, y) = (p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.));
        let _ = orient3d(o, x, y, p(f64::NAN, 0., 1.));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "finite")]
    fn insphere_nan_coordinate_panics_in_debug() {
        let (o, x, y, z) = (p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.));
        let _ = insphere(o, x, y, z, p(0.5, f64::NAN, 0.5));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "finite")]
    fn insphere_sos_infinite_coordinate_panics_in_debug() {
        let (o, x, y, z) = (p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.));
        let _ = insphere_sos([o, x, y, z, p(f64::INFINITY, 0., 0.)], [0, 1, 2, 3, 4]);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "pairwise distinct")]
    fn insphere_sos_equal_ids_panic_in_debug() {
        let (o, x, y, z) = (p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.));
        let _ = insphere_sos([o, x, y, z, p(1., 1., 1.)], [0, 1, 2, 3, 3]);
    }

    fn heap(v: &mut [usize; 5], k: usize, f: &mut impl FnMut(&mut [usize; 5])) {
        if k == 1 {
            f(v);
            return;
        }
        for i in 0..k {
            heap(v, k - 1, f);
            let j = if k.is_multiple_of(2) { i } else { 0 };
            v.swap(j, k - 1);
        }
    }
}
