//! Curve evaluation (The NURBS Book A3.2 and A4.2), moved from phos-core's `geometry/b_spline/curve.rs`
//! and `geometry/nurbs/curve.rs` (spec E1-05).
//!
//! One routine serves 2D and 3D, rational and not: a B-spline curve is the NURBS curve with every weight 1,
//! and a NURBS curve is the B-spline curve of the homogeneous points `(w P, w)` divided by its last
//! coordinate. Crate-private: the signatures take bare `f64` arrays, which ADR-0009 forbids in a public one.

use crate::{Error, basis};

/// `C^(k)(u)` for `k` in `0..=order`, `D` the dimension of the curve.
///
/// The derivatives `A^(k)` of the weighted numerator (A3.2 on `w P`) and `w^(k)` of the weight give
/// `C^(k) = (A^(k) - sum_{i=1..k} binom(k, i) w^(i) C^(k-i)) / w` (Eq. 4.8, A4.2). With no weights
/// `w = 1` and `w^(i) = 0`, which is A3.2. Derivatives above `degree` of the numerator are zero.
pub(crate) fn derivatives<const D: usize>(
    degree: usize,
    knots: &[f64],
    points: &[[f64; D]],
    weights: Option<&[f64]>,
    u: f64,
    order: usize,
) -> Result<Vec<[f64; D]>, Error> {
    let span = basis::span_index(degree, knots, u)?;
    let basis_ders = basis::derivatives(degree, knots, u, span, Some(order))?;
    let first = span - degree;
    let mut numerator = vec![[0.0; D]; order + 1];
    let mut weight = vec![0.0; order + 1];
    for k in 0..=order {
        // Rows above `degree` are absent: those derivatives of a polynomial of that degree are zero.
        let Some(row) = basis_ders.get(k) else {
            break;
        };
        for (j, &b) in row.iter().enumerate() {
            let w = weights.map_or(1.0, |ws| ws[first + j]);
            for (a, &x) in numerator[k].iter_mut().zip(&points[first + j]) {
                *a += b * w * x;
            }
            weight[k] += b * w;
        }
    }
    let mut out: Vec<[f64; D]> = Vec::with_capacity(order + 1);
    for k in 0..=order {
        let mut c = numerator[k];
        for i in 1..=k {
            let f = binomial(k, i) as f64 * weight[i];
            for (cd, &od) in c.iter_mut().zip(&out[k - i]) {
                *cd -= f * od;
            }
        }
        out.push(c.map(|x| x / weight[0]));
    }
    Ok(out)
}

/// The control points of the derivative curves (A3.3): `out[k][i]` is the `i`th control point of the `k`th
/// derivative curve, `0 <= k <= order` (clamped to `degree`), `start <= i <= end - k`; with `start = 0` and
/// `end = n + 1` all of them. Panics if `start > end`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "tested against Eq. 3.9; no evaluator needs it yet"
    )
)]
pub(crate) fn derivative_control_points<const D: usize>(
    degree: usize,
    knots: &[f64],
    points: &[[f64; D]],
    order: usize,
    start: usize,
    end: usize,
) -> Vec<Vec<[f64; D]>> {
    let order = order.min(degree);
    let r = end - start;
    let mut out = vec![points[start..end].to_vec()];
    for k in 1..=order {
        let temp = (degree - k + 1) as f64;
        let mut row = Vec::new();
        for i in 0..r.saturating_sub(k) {
            let scale = temp / (knots[start + i + degree + 1] - knots[start + i + k]);
            let (left, right) = (out[k - 1][i], out[k - 1][i + 1]);
            row.push(std::array::from_fn(|c| (right[c] - left[c]) * scale));
        }
        out.push(row);
    }
    out
}

/// `n` choose `k`, exact for the small `n` here (`n <= order`).
pub(crate) fn binomial(n: usize, k: usize) -> usize {
    (1..=k).fold(1, |acc, i| acc * (n + 1 - i) / i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::{NURBS_ORACLE, ROUNDED_4DP, RelTol};
    use std::f64::consts::PI;

    #[test]
    fn binomial_matches_pascals_triangle() {
        // oracle: closed-form Pascal's triangle
        let rows: [&[usize]; 4] = [&[1], &[1, 1], &[1, 2, 1], &[1, 3, 3, 1]];
        for (n, row) in rows.iter().enumerate() {
            for (k, &want) in row.iter().enumerate() {
                assert_eq!(binomial(n, k), want, "C({n},{k})");
            }
        }
    }

    /// `abs(a - b) <= tol * max(1, abs(b))` per component (spec E1-05, Tolerances).
    fn close<const D: usize>(a: &[f64; D], b: &[f64; D], tol: RelTol) -> bool {
        a.iter()
            .zip(b)
            .all(|(x, y)| (x - y).abs() <= tol.ratio().value() * y.abs().max(1.0))
    }

    fn unit<const D: usize>(v: [f64; D]) -> [f64; D] {
        let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        v.map(|x| x / n)
    }

    fn ex2_3_knots() -> Vec<f64> {
        vec![0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0]
    }

    fn ex2_3_pts() -> Vec<[f64; 2]> {
        vec![
            [0.0, 0.0],
            [0.0, 0.5],
            [1.0, 0.5],
            [1.5, 1.0],
            [1.0, 1.25],
            [0.75, 1.5],
            [0.25, 1.75],
            [0.75, 2.0],
        ]
    }

    /// The pentagon of Fig. 3.14 (a); the vertex at the top is doubled.
    fn pentagon() -> ([f64; 10], Vec<[f64; 2]>) {
        let c1 = (2.0 / 5.0 * PI).cos();
        let c2 = (PI / 5.0).cos();
        let s1 = (2.0 / 5.0 * PI).sin();
        let s2 = (4.0 / 5.0 * PI).sin();
        (
            [0.0, 0.0, 0.0, 0.0, 0.25, 0.75, 1.0, 1.0, 1.0, 1.0],
            vec![
                [-s2, -c2],
                [-s1, c1],
                [0.0, 1.0],
                [0.0, 1.0],
                [s1, c1],
                [s2, -c2],
            ],
        )
    }

    fn geomdl_pts() -> Vec<[f64; 2]> {
        vec![
            [5.0, 5.0],
            [10.0, 10.0],
            [20.0, 15.0],
            [35.0, 15.0],
            [45.0, 10.0],
            [50.0, 5.0],
        ]
    }

    const GEOMDL_KNOTS: [f64; 10] = [0.0, 0.0, 0.0, 0.0, 0.33, 0.66, 1.0, 1.0, 1.0, 1.0];
    const GEOMDL_WEIGHTS: [f64; 6] = [0.5, 1.0, 0.75, 1.0, 0.25, 1.0];

    /// Prop. 3.3: a clamped curve starts and ends on its end control points.
    #[test]
    fn prop3_3() {
        let (knots, pts) = (ex2_3_knots(), ex2_3_pts());
        let start = derivatives(2, &knots, &pts, None, 0.0, 0).unwrap();
        assert!(close(&start[0], &pts[0], NURBS_ORACLE));
        let end = derivatives(2, &knots, &pts, None, 5.0, 0).unwrap();
        assert!(close(&end[0], pts.last().unwrap(), NURBS_ORACLE));
    }

    /// Ex. 2.3 with 2D control points (section 3.2): the point is the basis-weighted sum of three points.
    #[test]
    fn curve_2d_ex2_3() {
        let (knots, pts) = (ex2_3_knots(), ex2_3_pts());
        let b = basis::values(2, &knots, 5.0 / 2.0).unwrap();
        let want: [f64; 2] =
            std::array::from_fn(|c| b[0] * pts[2][c] + b[1] * pts[3][c] + b[2] * pts[4][c]);
        let d = derivatives(2, &knots, &pts, None, 5.0 / 2.0, 0).unwrap();
        assert!(close(&d[0], &want, NURBS_ORACLE));
    }

    /// Ex. 2.3 with 3D control points.
    #[test]
    fn curve_3d_ex2_3() {
        let knots = ex2_3_knots();
        let pts = [
            [0.0, 0.0, -1.0],
            [0.0, 0.5, -0.75],
            [1.0, 0.5, -0.6],
            [1.5, 1.0, -0.25],
            [1.0, 1.25, 0.0],
            [0.75, 1.5, 0.25],
            [0.25, 1.75, 0.4],
            [0.75, 2.0, 0.8],
        ];
        let b = basis::values(2, &knots, 5.0 / 2.0).unwrap();
        let want: [f64; 3] =
            std::array::from_fn(|c| b[0] * pts[2][c] + b[1] * pts[3][c] + b[2] * pts[4][c]);
        let d = derivatives(2, &knots, &pts, None, 5.0 / 2.0, 0).unwrap();
        assert!(close(&d[0], &want, NURBS_ORACLE));
    }

    /// Ex. 2.3, first derivative (section 3.3): `C'(2.5) = -0.5 P2 + 0.5 P4`. Also: a derivative above the
    /// degree of a B-spline is zero.
    #[test]
    fn curve_derivative_2d_ex2_3() {
        let (knots, pts) = (ex2_3_knots(), ex2_3_pts());
        let d = derivatives(2, &knots, &pts, None, 5.0 / 2.0, 3).unwrap();
        let want: [f64; 2] = std::array::from_fn(|c| -0.5 * pts[2][c] + 0.5 * pts[4][c]);
        assert!(close(&d[1], &want, NURBS_ORACLE));
        assert!(close(&d[3], &[0.0, 0.0], NURBS_ORACLE));
    }

    /// Fig. 3.14 (a): the tangent at `u = 0.25` and `0.75` is along the edge between the adjacent points.
    #[test]
    fn curve_derivative_2d_fig3_14_a() {
        let (knots, pts) = pentagon();
        for (u, a, b) in [(0.25, 1, 2), (0.75, 3, 4)] {
            let d = derivatives(3, &knots, &pts, None, u, 1).unwrap();
            let edge = [pts[b][0] - pts[a][0], pts[b][1] - pts[a][1]];
            assert!(
                close(&unit(d[1]), &unit(edge), NURBS_ORACLE),
                "tangent at {u}"
            );
        }
    }

    /// Eq. 3.9: the second-derivative control point at the start knot.
    #[test]
    fn control_pt_derivatives_eq3_9() {
        let (knots, pts) = pentagon();
        let degree = 3;
        let ders = derivative_control_points(degree, &knots, &pts, 2, 0, 3);
        let p = degree;
        let k1 = knots[p + 1];
        let k2 = knots[p + 2];
        let want: [f64; 2] = std::array::from_fn(|c| {
            (p * (p - 1)) as f64 / k1
                * (pts[0][c] / k1 - (k1 + k2) * pts[1][c] / (k1 * k2) + pts[2][c] / k2)
        });
        assert!(close(&ders[2][0], &want, NURBS_ORACLE));
    }

    /// Ex. 4.1 of the NURBS book.
    #[test]
    fn curve_eval_ex4_1() {
        let knots = [0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0];
        let weights = [1.0, 4.0, 1.0, 1.0, 1.0];
        let pts = [[0.0, 0.0], [1.0, 1.0], [3.0, 2.0], [4.0, 1.0], [5.0, -1.0]];
        let d = derivatives(2, &knots, &pts, Some(&weights), 1.0, 0).unwrap();
        assert!(close(&d[0], &[7.0 / 5.0, 6.0 / 5.0], NURBS_ORACLE));
    }

    /// Ex. 4.2 of the NURBS book, in 2D: `C'(0) = (0, 2)`, `C''(0) = (-4, 0)`.
    #[test]
    fn curve2d_derivative_ex4_2() {
        let knots = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let pts = [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let d = derivatives(2, &knots, &pts, Some(&[1.0, 1.0, 2.0]), 0.0, 2).unwrap();
        assert!(close(&d[1], &[0.0, 2.0], NURBS_ORACLE));
        assert!(close(&d[2], &[-4.0, 0.0], NURBS_ORACLE));
    }

    /// Against geomdl, point (values rounded to 4 places).
    #[test]
    fn geomdl_compare_curve_pt() {
        for (u, want) in [
            (0.0, [5.0, 5.0]),
            (0.2, [13.8181, 11.5103]),
            (0.5, [28.1775, 14.7858]),
            (0.95, [48.7837, 6.0022]),
        ] {
            let d =
                derivatives(3, &GEOMDL_KNOTS, &geomdl_pts(), Some(&GEOMDL_WEIGHTS), u, 0).unwrap();
            assert!(close(&d[0], &want, ROUNDED_4DP), "point at {u}");
        }
    }

    /// Against geomdl, derivatives (values rounded to 4 places).
    #[test]
    fn geomdl_compare_2d_derivative() {
        let data: [(f64, usize, Vec<[f64; 2]>); 4] = [
            (0.0, 1, vec![[5.0, 5.0], [90.9090, 90.9090]]),
            (
                0.2,
                2,
                vec![[13.8181, 11.5103], [40.0602, 17.3878], [104.4062, -29.3672]],
            ),
            (
                0.5,
                3,
                vec![
                    [28.1775, 14.7858],
                    [39.7272, 2.2562],
                    [-116.9254, -49.7367],
                    [125.5276, 196.8865],
                ],
            ),
            (0.95, 1, vec![[48.7837, 6.0022], [39.5178, -29.9962]]),
        ];
        for (u, order, want) in data {
            let d = derivatives(
                3,
                &GEOMDL_KNOTS,
                &geomdl_pts(),
                Some(&GEOMDL_WEIGHTS),
                u,
                order,
            )
            .unwrap();
            assert_eq!(d.len(), want.len());
            for (k, (got, w)) in d.iter().zip(&want).enumerate() {
                assert!(close(got, w, ROUNDED_4DP), "derivative {k} at {u}");
            }
        }
    }

    /// geomdl-style fixture, non-rational: unrounded values.
    #[test]
    fn derivative_eval() {
        let data: [(f64, usize, Vec<[f64; 2]>); 4] = [
            (
                0.0,
                1,
                vec![[5.0, 5.0], [45.45454545454545, 45.45454545454545]],
            ),
            (
                0.2,
                2,
                vec![
                    [14.0853437960876, 11.61435289534463],
                    [45.371066032223055, 22.08030720427415],
                    [-0.8347942232239802, -96.00133567075714],
                ],
            ),
            (
                0.5,
                3,
                vec![
                    [27.64549230676716, 14.691702224146088],
                    [45.02416337821157, -0.25500369316014293],
                    [-1.0121112853412342, -67.81935960515743],
                    [2.148818723401746, 6.183316534238315],
                ],
            ),
            (
                0.95,
                1,
                vec![
                    [47.78947232752091, 7.049843173422952],
                    [44.29953206283881, -37.95082384027863],
                ],
            ),
        ];
        for (u, order, want) in data {
            let d = derivatives(3, &GEOMDL_KNOTS, &geomdl_pts(), None, u, order).unwrap();
            assert_eq!(d.len(), want.len());
            for (k, (got, w)) in d.iter().zip(&want).enumerate() {
                assert!(close(got, w, NURBS_ORACLE), "derivative {k} at {u}");
            }
        }
    }
}
