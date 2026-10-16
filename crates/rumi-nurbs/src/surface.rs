//! Surface evaluation to second order (The NURBS Book A3.6 and A4.4), moved from phos-core's
//! `geometry/b_spline/surface.rs` and `geometry/nurbs/surface.rs` (spec E1-05).
//!
//! As in `curve.rs`, a B-spline surface is the NURBS surface with every weight 1. Crate-private: the
//! signatures take bare `f64` arrays, which ADR-0009 forbids in a public one.

use crate::{Error, basis};

/// `n` choose `k` for `n <= 2`.
fn binomial(n: usize, k: usize) -> f64 {
    (1..=k).fold(1.0, |acc, i| acc * (n + 1 - i) as f64 / i as f64)
}

/// The partial derivatives `S_kl` with `k + l <= order`, in the order `[S, S_u, S_v, S_uu, S_uv, S_vv]`
/// (`order` at most 2): by total order, then falling power of `u`. `points[i][j]` is along `u` by `v`.
///
/// The numerator `A_kl` and weight `w_kl` derivatives come from the tensor product of the basis
/// derivatives (A3.6 on `w P` and on `w`); then Eq. 4.20 (A4.4) removes the weight:
/// `S_kl = (A_kl - sum_j C(l,j) w_0j S_k,l-j - sum_i C(k,i) w_i0 S_k-i,l
///          - sum_i sum_j C(k,i) C(l,j) w_ij S_k-i,l-j) / w_00`, `i >= 1`, `j >= 1`.
#[expect(clippy::too_many_arguments, reason = "the book's A4.4 inputs")]
pub(crate) fn partials(
    degrees: (usize, usize),
    knots_u: &[f64],
    knots_v: &[f64],
    points: &[Vec<[f64; 3]>],
    weights: Option<&[Vec<f64>]>,
    u: f64,
    v: f64,
    order: usize,
) -> Result<Vec<[f64; 3]>, Error> {
    let (pu, pv) = degrees;
    let span_u = basis::span_index(pu, knots_u, u)?;
    let span_v = basis::span_index(pv, knots_v, v)?;
    let nu = basis::derivatives(pu, knots_u, u, Some(order))?;
    let nv = basis::derivatives(pv, knots_v, v, Some(order))?;
    let (first_u, first_v) = (span_u - pu, span_v - pv);
    // Derivatives above the degree of a direction are zero: the basis rows are absent.
    let row = |rows: &[Vec<f64>], k: usize, j: usize| rows.get(k).map_or(0.0, |r| r[j]);
    let at = |k: usize, l: usize| {
        let mut a = [0.0; 3];
        let mut w = 0.0;
        for i in 0..=pu {
            for j in 0..=pv {
                let b = row(&nu, k, i) * row(&nv, l, j);
                let wt = weights.map_or(1.0, |ws| ws[first_u + i][first_v + j]);
                for (ad, &x) in a.iter_mut().zip(&points[first_u + i][first_v + j]) {
                    *ad += b * wt * x;
                }
                w += b * wt;
            }
        }
        (a, w)
    };
    let mut slots = Vec::new();
    for total in 0..=order {
        for k in (0..=total).rev() {
            slots.push((k, total - k));
        }
    }
    let numerators: Vec<([f64; 3], f64)> = slots.iter().map(|&(k, l)| at(k, l)).collect();
    let weight =
        |k: usize, l: usize| numerators[slots.iter().position(|&s| s == (k, l)).unwrap()].1;
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(slots.len());
    for (idx, &(k, l)) in slots.iter().enumerate() {
        let mut c = numerators[idx].0;
        let mut subtract = |i: usize, j: usize| {
            let f = binomial(k, i) * binomial(l, j) * weight(i, j);
            let s = out[slots.iter().position(|&s| s == (k - i, l - j)).unwrap()];
            for (cd, sd) in c.iter_mut().zip(s) {
                *cd -= f * sd;
            }
        };
        for j in 1..=l {
            subtract(0, j);
        }
        for i in 1..=k {
            subtract(i, 0);
            for j in 1..=l {
                subtract(i, j);
            }
        }
        let w0 = weight(0, 0);
        out.push(c.map(|x| x / w0));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::{NURBS_ORACLE, ROUNDED_3DP, RelTol};

    /// `abs(a - b) <= tol * max(1, abs(b))` per component (spec E1-05, Tolerances).
    fn close(a: &[f64; 3], b: &[f64; 3], tol: RelTol) -> bool {
        a.iter()
            .zip(b)
            .all(|(x, y)| (x - y).abs() <= tol.ratio().value() * y.abs().max(1.0))
    }

    fn unit(v: [f64; 3]) -> [f64; 3] {
        let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        v.map(|x| x / n)
    }

    /// `S_kl` out of `partials`, which lists `[S, S_u, S_v, S_uu, S_uv, S_vv]`: by total order, then falling
    /// power of `u`. phos-core returned the full `(k, l)` grid; only `k + l <= 2` exist here.
    fn at(out: &[[f64; 3]], k: usize, l: usize) -> [f64; 3] {
        let total = k + l;
        out[total * (total + 1) / 2 + l]
    }

    /// The bicubic net and knots of geomdl's `test_surface.py` (phos-core `setup::bspline_surface`).
    fn geomdl_net() -> (Vec<Vec<[f64; 3]>>, [f64; 10]) {
        let net = vec![
            vec![
                [-25.0, -25.0, -10.0],
                [-25.0, -15.0, -5.0],
                [-25.0, -5.0, 0.0],
                [-25.0, 5.0, 0.0],
                [-25.0, 15.0, -5.0],
                [-25.0, 25.0, -10.0],
            ],
            vec![
                [-15.0, -25.0, -8.0],
                [-15.0, -15.0, -4.0],
                [-15.0, -5.0, -4.0],
                [-15.0, 5.0, -4.0],
                [-15.0, 15.0, -4.0],
                [-15.0, 25.0, -8.0],
            ],
            vec![
                [-5.0, -25.0, -5.0],
                [-5.0, -15.0, -3.0],
                [-5.0, -5.0, -8.0],
                [-5.0, 5.0, -8.0],
                [-5.0, 15.0, -3.0],
                [-5.0, 25.0, -5.0],
            ],
            vec![
                [5.0, -25.0, -3.0],
                [5.0, -15.0, -2.0],
                [5.0, -5.0, -8.0],
                [5.0, 5.0, -8.0],
                [5.0, 15.0, -2.0],
                [5.0, 25.0, -3.0],
            ],
            vec![
                [15.0, -25.0, -8.0],
                [15.0, -15.0, -4.0],
                [15.0, -5.0, -4.0],
                [15.0, 5.0, -4.0],
                [15.0, 15.0, -4.0],
                [15.0, 25.0, -8.0],
            ],
            vec![
                [25.0, -25.0, -10.0],
                [25.0, -15.0, -5.0],
                [25.0, -5.0, 2.0],
                [25.0, 5.0, 2.0],
                [25.0, 15.0, -5.0],
                [25.0, 25.0, -10.0],
            ],
        ];
        (net, [0.0, 0.0, 0.0, 0.0, 0.33, 0.66, 1.0, 1.0, 1.0, 1.0])
    }

    const EX3_4_KNOTS_U: [f64; 8] = [0.0, 0.0, 0.0, 2.0 / 5.0, 3.0 / 5.0, 1.0, 1.0, 1.0];
    const EX3_4_KNOTS_V: [f64; 9] = [0.0, 0.0, 0.0, 1.0 / 5.0, 0.5, 4.0 / 5.0, 1.0, 1.0, 1.0];

    /// Ex. 3.4: at (1/5, 3/5) the point is the 3x3 sum of the basis products over the control points
    /// `[0..3][2..5]`; the book's manual form is the expected value.
    fn ex3_4_check(control_pts: &[Vec<[f64; 3]>]) {
        let (u, v) = (1.0 / 5.0, 3.0 / 5.0);
        let got = partials(
            (2, 2),
            &EX3_4_KNOTS_U,
            &EX3_4_KNOTS_V,
            control_pts,
            None,
            u,
            v,
            0,
        )
        .unwrap();
        let bu = basis::values(2, &EX3_4_KNOTS_U, u).unwrap();
        let bv = basis::values(2, &EX3_4_KNOTS_V, v).unwrap();
        let want: [f64; 3] = std::array::from_fn(|c| {
            (0..3)
                .map(|i| {
                    bu[i]
                        * (0..3)
                            .map(|j| bv[j] * control_pts[i][j + 2][c])
                            .sum::<f64>()
                })
                .sum()
        });
        assert!(
            close(&got[0], &want, NURBS_ORACLE),
            "{:?} vs {want:?}",
            got[0]
        );
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 3.4
    #[test]
    fn surface_ex3_4() {
        let control_pts: Vec<Vec<[f64; 3]>> = vec![
            vec![[0.0; 3]; 6],
            vec![[0.0; 3]; 6],
            vec![
                [0.0; 3],
                [0.0; 3],
                [0.0, 0.0, 1.0],
                [0.0; 3],
                [0.0; 3],
                [0.0; 3],
            ],
            vec![[0.0; 3]; 6],
            vec![[0.0; 3]; 6],
        ];
        ex3_4_check(&control_pts);
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 3.4 (a net with every control point set)
    #[test]
    fn surface_ex3_4_complex() {
        let control_pts: Vec<Vec<[f64; 3]>> = vec![
            vec![
                [-2.0, -0.5, 0.2],
                [-1.6, -0.5, 0.5],
                [-1.0, -0.5, 0.8],
                [-0.5, -0.5, 1.0],
                [-0.25, -0.5, 1.3],
                [-0.5, -0.5, 1.5],
            ],
            vec![
                [-2.0, 0.0, 0.2],
                [-1.6, 0.0, 0.5],
                [-1.0, 0.0, 0.8],
                [-0.5, 0.0, 1.0],
                [-0.25, 0.0, 1.3],
                [-0.5, 0.0, 1.5],
            ],
            vec![
                [-2.0, 0.5, 0.6],
                [-1.6, 0.5, 0.7],
                [-1.0, 0.5, 1.0],
                [-0.5, 0.5, 1.2],
                [-0.25, 0.5, 1.5],
                [-0.5, 0.5, 2.0],
            ],
            vec![
                [-2.0, 0.7, 1.0],
                [-1.6, 0.7, 1.2],
                [-1.0, 0.7, 1.5],
                [-0.5, 0.7, 1.6],
                [-0.25, 0.7, 1.8],
                [-0.5, 0.7, 2.5],
            ],
            vec![
                [-2.0, 1.0, 0.2],
                [-1.6, 1.0, 0.5],
                [-1.0, 1.0, 0.8],
                [-0.5, 1.0, 1.0],
                [-0.25, 1.0, 1.3],
                [-0.5, 1.0, 1.5],
            ],
        ];
        ex3_4_check(&control_pts);
    }

    // oracle: reference geomdl (MIT) tests/test_surface.py, 3 dp (rounded, where geomdl truncated)
    #[test]
    fn surface_eval() {
        let (net, knots) = geomdl_net();
        let cases = [
            ((0.0, 0.0), [-25.0, -25.0, -10.0]),
            ((0.0, 0.2), [-25.0, -11.404, -3.386]),
            ((0.0, 1.0), [-25.0, 25.0, -10.0]),
            ((0.3, 0.0), [-7.006, -25.0, -5.725]),
            ((0.3, 0.4), [-7.006, -3.308, -6.265]),
            ((0.3, 1.0), [-7.006, 25.0, -5.725]),
            ((0.6, 0.0), [3.533, -25.0, -4.224]),
            ((0.6, 0.6), [3.533, 3.533, -6.801]),
            ((0.6, 1.0), [3.533, 25.0, -4.224]),
            ((1.0, 0.0), [25.0, -25.0, -10.0]),
            ((1.0, 0.8), [25.0, 11.636, -2.751]),
            ((1.0, 1.0), [25.0, 25.0, -10.0]),
        ];
        for ((u, v), want) in cases {
            let got = partials((3, 3), &knots, &knots, &net, None, u, v, 0).unwrap();
            assert!(
                close(&got[0], &want, ROUNDED_3DP),
                "({u}, {v}): {:?}",
                got[0]
            );
        }
    }

    // oracle: fixture phos-core e7b5cc4 table, geomdl-sourced (`setup::bspline_surface`), 3 dp; B-spline path.
    // phos-core's grid held `S_kl` to `k, l <= order`; only `k + l <= 2` exists here, so `S_12`, `S_21`
    // and `S_22` of the order-2 case are not compared.
    #[test]
    fn derivative_eval() {
        let (net, knots) = geomdl_net();
        let at_0_25 = partials((3, 3), &knots, &knots, &net, None, 0.0, 0.25, 2).unwrap();
        let want_0_25 = [
            ((0, 0), [-25.0, -9.0771, -2.3972]),
            ((0, 1), [0.0, 43.6910, 17.5411]),
            ((1, 0), [90.9090, 0.0, -15.0882]),
            ((1, 1), [0.0, 0.0, -140.0367]),
        ];
        for ((k, l), want) in want_0_25 {
            assert!(close(&at(&at_0_25, k, l), &want, ROUNDED_3DP), "S_{k}{l}");
        }
        let at_95_75 = partials((3, 3), &knots, &knots, &net, None, 0.95, 0.75, 2).unwrap();
        let want_95_75 = [
            ((0, 0), [20.8948, 9.3097, -2.4845]),
            ((0, 1), [0.0, 43.7672, -15.0153]),
            ((0, 2), [0.0, 100.1022, -74.1165]),
            ((1, 0), [76.2308, 0.0, 18.0372]),
            ((1, 1), [0.0, 0.0, -158.5462]),
            ((2, 0), [224.5342, 0.0, 93.3843]),
        ];
        for ((k, l), want) in want_95_75 {
            assert!(close(&at(&at_95_75, k, l), &want, ROUNDED_3DP), "S_{k}{l}");
        }
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 4.3
    #[test]
    fn surface_eval_ex4_3() {
        let knots_u = [0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0];
        let knots_v = [0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0];
        let mut weights = vec![vec![1.0; 5]; 8];
        let mut pts = vec![vec![[0.0; 3]; 5]; 8];
        pts[2][1] = [0.0, 2.0, 4.0];
        pts[2][2] = [0.0, 3.0, 2.0];
        pts[2][3] = [0.0, 2.0, 0.0];
        pts[3][1] = [2.0, 3.0, 4.0];
        pts[3][2] = [2.0, 4.0, 2.0];
        pts[3][3] = [2.0, 3.0, 0.0];
        pts[4][1] = [4.0, 2.0, 4.0];
        pts[4][2] = [4.0, 3.0, 2.0];
        pts[4][3] = [4.0, 2.0, 0.0];
        weights[2][2] = 2.0;
        weights[3][1] = 2.0;
        weights[3][2] = 6.0;
        weights[3][3] = 2.0;
        weights[4][2] = 2.0;
        let got = partials(
            (2, 2),
            &knots_u,
            &knots_v,
            &pts,
            Some(&weights),
            5.0 / 2.0,
            1.0,
            0,
        )
        .unwrap();
        let want = [2.0, 98.0 / 27.0, 68.0 / 27.0];
        assert!(close(&got[0], &want, NURBS_ORACLE), "{:?}", got[0]);
    }

    // oracle: reference geomdl (MIT) tests/test_surface.py, 3 dp; all weights 1 given explicitly (rational path).
    // Same table and `S_kl` coverage as `derivative_eval`.
    #[test]
    fn python_surface_ders() {
        let (net, knots) = geomdl_net();
        let weights = vec![vec![1.0; 6]; 6];
        let at_0_25 = partials((3, 3), &knots, &knots, &net, Some(&weights), 0.0, 0.25, 2).unwrap();
        let want_0_25 = [
            ((0, 0), [-25.0, -9.0771, -2.3972]),
            ((0, 1), [0.0, 43.6910, 17.5411]),
            ((1, 0), [90.9090, 0.0, -15.0882]),
            ((1, 1), [0.0, 0.0, -140.0367]),
        ];
        for ((k, l), want) in want_0_25 {
            assert!(close(&at(&at_0_25, k, l), &want, ROUNDED_3DP), "S_{k}{l}");
        }
        let at_95_75 =
            partials((3, 3), &knots, &knots, &net, Some(&weights), 0.95, 0.75, 2).unwrap();
        let want_95_75 = [
            ((0, 0), [20.8948, 9.3097, -2.4845]),
            ((0, 1), [0.0, 43.7672, -15.0153]),
            ((0, 2), [0.0, 100.1022, -74.1165]),
            ((1, 0), [76.2308, 0.0, 18.0372]),
            ((1, 1), [0.0, 0.0, -158.5462]),
            ((2, 0), [224.5342, 0.0, 93.3843]),
        ];
        for ((k, l), want) in want_95_75 {
            assert!(close(&at(&at_95_75, k, l), &want, ROUNDED_3DP), "S_{k}{l}");
        }
    }

    // oracle: fixture phos-core e7b5cc4 table for a unit hemisphere (normalised tangents); the point is on
    // the unit sphere, so closed-form for the radius
    #[test]
    fn convex_unit_hemisphere_ders() {
        let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let weights = vec![
            vec![1.0, 1.0 / 3.0, 1.0 / 3.0, 1.0],
            vec![1.0 / 3.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 3.0],
            vec![1.0 / 3.0, 1.0 / 9.0, 1.0 / 9.0, 1.0 / 3.0],
            vec![1.0, 1.0 / 3.0, 1.0 / 3.0, 1.0],
        ];
        // Hemisphere with poles along the X axis and Z < 0 (convex: RoC = 1)
        let control_pts: Vec<Vec<[f64; 3]>> = vec![
            vec![
                [1.0, 0.0, -1.0],
                [1.0, 0.0, -1.0],
                [1.0, 0.0, -1.0],
                [1.0, 0.0, -1.0],
            ],
            vec![
                [1.0, 2.0, -1.0],
                [1.0, 2.0, 3.0],
                [1.0, -2.0, 3.0],
                [1.0, -2.0, -1.0],
            ],
            vec![
                [-1.0, 2.0, -1.0],
                [-1.0, 2.0, 3.0],
                [-1.0, -2.0, 3.0],
                [-1.0, -2.0, -1.0],
            ],
            vec![
                [-1.0, 0.0, -1.0],
                [-1.0, 0.0, -1.0],
                [-1.0, 0.0, -1.0],
                [-1.0, 0.0, -1.0],
            ],
        ];
        // phos-core's `linspace(0.1, 0.9, 5)` both ways, `u` fastest.
        let samples: Vec<f64> = (0..5).map(|i| 0.1 + 0.2 * f64::from(i)).collect();
        let test_data: [[[f64; 3]; 3]; 25] = [
            [
                [9.75609756e-01, 2.14158239e-01, -9.51814396e-01],
                [-2.19512195e-01, 9.51814396e-01, 2.14158239e-01],
                [0.00000000e+00, -2.19512195e-01, 9.75609756e-01],
            ],
            [
                [6.89655172e-01, 7.06476030e-01, -8.41042893e-01],
                [-7.24137931e-01, 6.72834315e-01, 1.51387721e-01],
                [-2.64000000e-16, -2.19512195e-01, 9.75609756e-01],
            ],
            [
                [0.00000000e+00, 9.75609756e-01, -7.80487805e-01],
                [-1.00000000e+00, 0.00000000e+00, 0.00000000e+00],
                [0.00000000e+00, -2.19512195e-01, 9.75609756e-01],
            ],
            [
                [-6.89655172e-01, 7.06476030e-01, -8.41042893e-01],
                [-7.24137931e-01, -6.72834315e-01, -1.51387721e-01],
                [0.00000000e+00, -2.19512195e-01, 9.75609756e-01],
            ],
            [
                [-9.75609756e-01, 2.14158239e-01, -9.51814396e-01],
                [-2.19512195e-01, -9.51814396e-01, -2.14158239e-01],
                [0.00000000e+00, -2.19512195e-01, 9.75609756e-01],
            ],
            [
                [9.75609756e-01, 1.51387721e-01, -8.41042893e-01],
                [-2.19512195e-01, 6.72834315e-01, 7.06476030e-01],
                [-9.25000000e-16, -7.24137931e-01, 6.89655172e-01],
            ],
            [
                [6.89655172e-01, 4.99405470e-01, -4.75624257e-01],
                [-7.24137931e-01, 4.75624257e-01, 4.99405470e-01],
                [-1.32000000e-16, -7.24137931e-01, 6.89655172e-01],
            ],
            [
                [0.00000000e+00, 6.89655172e-01, -2.75862069e-01],
                [-1.00000000e+00, 0.00000000e+00, 0.00000000e+00],
                [0.00000000e+00, -7.24137931e-01, 6.89655172e-01],
            ],
            [
                [-6.89655172e-01, 4.99405470e-01, -4.75624257e-01],
                [-7.24137931e-01, -4.75624257e-01, -4.99405470e-01],
                [1.32000000e-16, -7.24137931e-01, 6.89655172e-01],
            ],
            [
                [-9.75609756e-01, 1.51387721e-01, -8.41042893e-01],
                [-2.19512195e-01, -6.72834315e-01, -7.06476030e-01],
                [9.25000000e-16, -7.24137931e-01, 6.89655172e-01],
            ],
            [
                [9.75609756e-01, 8.46206574e-18, -7.80487805e-01],
                [-2.19512195e-01, 7.00000000e-18, 9.75609756e-01],
                [0.00000000e+00, -1.00000000e+00, 0.00000000e+00],
            ],
            [
                [6.89655172e-01, 0.00000000e+00, -2.75862069e-01],
                [-7.24137931e-01, -1.40000000e-17, 6.89655172e-01],
                [-4.60000000e-17, -1.00000000e+00, 1.80000000e-17],
            ],
            [
                [0.00000000e+00, 0.00000000e+00, 0.00000000e+00],
                [-1.00000000e+00, 0.00000000e+00, 0.00000000e+00],
                [0.00000000e+00, -1.00000000e+00, 0.00000000e+00],
            ],
            [
                [-6.89655172e-01, 0.00000000e+00, -2.75862069e-01],
                [-7.24137931e-01, 0.00000000e+00, -6.89655172e-01],
                [0.00000000e+00, -1.00000000e+00, 0.00000000e+00],
            ],
            [
                [-9.75609756e-01, 0.00000000e+00, -7.80487805e-01],
                [-2.19512195e-01, 0.00000000e+00, -9.75609756e-01],
                [0.00000000e+00, -1.00000000e+00, 0.00000000e+00],
            ],
            [
                [9.75609756e-01, -1.51387721e-01, -8.41042893e-01],
                [-2.19512195e-01, -6.72834315e-01, 7.06476030e-01],
                [-3.08000000e-16, -7.24137931e-01, -6.89655172e-01],
            ],
            [
                [6.89655172e-01, -4.99405470e-01, -4.75624257e-01],
                [-7.24137931e-01, -4.75624257e-01, 4.99405470e-01],
                [1.32000000e-16, -7.24137931e-01, -6.89655172e-01],
            ],
            [
                [0.00000000e+00, -6.89655172e-01, -2.75862069e-01],
                [-1.00000000e+00, 0.00000000e+00, 0.00000000e+00],
                [0.00000000e+00, -7.24137931e-01, -6.89655172e-01],
            ],
            [
                [-6.89655172e-01, -4.99405470e-01, -4.75624257e-01],
                [-7.24137931e-01, 4.75624257e-01, -4.99405470e-01],
                [1.32000000e-16, -7.24137931e-01, -6.89655172e-01],
            ],
            [
                [-9.75609756e-01, -1.51387721e-01, -8.41042893e-01],
                [-2.19512195e-01, 6.72834315e-01, -7.06476030e-01],
                [3.08000000e-16, -7.24137931e-01, -6.89655172e-01],
            ],
            [
                [9.75609756e-01, -2.14158239e-01, -9.51814396e-01],
                [-2.19512195e-01, -9.51814396e-01, 2.14158239e-01],
                [0.00000000e+00, -2.19512195e-01, -9.75609756e-01],
            ],
            [
                [6.89655172e-01, -7.06476030e-01, -8.41042893e-01],
                [-7.24137931e-01, -6.72834315e-01, 1.51387721e-01],
                [1.32000000e-16, -2.19512195e-01, -9.75609756e-01],
            ],
            [
                [0.00000000e+00, -9.75609756e-01, -7.80487805e-01],
                [-1.00000000e+00, 0.00000000e+00, 0.00000000e+00],
                [0.00000000e+00, -2.19512195e-01, -9.75609756e-01],
            ],
            [
                [-6.89655172e-01, -7.06476030e-01, -8.41042893e-01],
                [-7.24137931e-01, 6.72834315e-01, -1.51387721e-01],
                [0.00000000e+00, -2.19512195e-01, -9.75609756e-01],
            ],
            [
                [-9.75609756e-01, -2.14158239e-01, -9.51814396e-01],
                [-2.19512195e-01, 9.51814396e-01, -2.14158239e-01],
                [0.00000000e+00, -2.19512195e-01, -9.75609756e-01],
            ],
        ];
        for (i, want) in test_data.iter().enumerate() {
            let (u, v) = (samples[i % 5], samples[i / 5]);
            let got = partials(
                (3, 3),
                &knots,
                &knots,
                &control_pts,
                Some(&weights),
                u,
                v,
                1,
            )
            .unwrap();
            assert!(close(&got[0], &want[0], NURBS_ORACLE), "point {i}");
            assert!(
                close(&unit(got[1]), &want[1], NURBS_ORACLE),
                "u tangent {i}"
            );
            assert!(
                close(&unit(got[2]), &want[2], NURBS_ORACLE),
                "v tangent {i}"
            );
        }
    }
}
