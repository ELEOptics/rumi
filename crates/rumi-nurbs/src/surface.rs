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
