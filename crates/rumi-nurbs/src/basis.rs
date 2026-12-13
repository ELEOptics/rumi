//! B-spline basis functions and their derivatives (The NURBS Book, A2.1-A2.5), moved from phos-core's
//! `geometry/b_spline.rs` (spec E1-05).
//!
//! Crate-private: the signatures take bare `f64` slices, which ADR-0009 forbids in a public one. The
//! curve and surface evaluators call them with the raw values of their `Param` knots.

use crate::Error;
use rumi_core::tolerance::{BASIS_ZERO, KNOT_ROUND_OFF};
use rumi_core::units::Param;

/// The number of control points a knot vector of `num_knots` knots and `degree` needs: `n + 1` with
/// `m = n + p + 1` (Eq. 3.2).
fn num_control_pts(degree: usize, num_knots: usize) -> usize {
    num_knots - degree - 1
}

/// The knot span index `i` with `knots[i] <= knot_pt < knots[i + 1]` (A2.1, binary search).
///
/// A `knot_pt` within `KNOT_ROUND_OFF` of either end of `[knots[degree], knots[n + 1]]` is taken as
/// that end, symmetrically; farther outside, or NaN, is `Error::OutOfDomain`. The last knot belongs
/// to the last span.
pub(crate) fn span_index(degree: usize, knots: &[f64], knot_pt: f64) -> Result<usize, Error> {
    let n = num_control_pts(degree, knots.len()) - 1;
    let (first, last) = (knots[degree], knots[n + 1]);
    let outside = || Error::OutOfDomain {
        param: Param::new(knot_pt),
        first: Param::new(first),
        last: Param::new(last),
    };
    let tolerance = KNOT_ROUND_OFF.param().value() * first.abs().max(last.abs()).max(last - first);
    if knot_pt.is_nan() || knot_pt < first - tolerance || knot_pt > last + tolerance {
        return Err(outside());
    }
    let knot_pt = knot_pt.max(first);
    // The last knot, or round-off of it, belongs to the last span.
    if knot_pt >= last - tolerance {
        return Ok(n);
    }

    let mut low = degree;
    let mut high = n + 1;
    let mut mid = (low + high) / 2;
    // Capped at `knots.len()` halvings, more than a binary search over the knots can take.
    for _ in 0..=knots.len() {
        if knot_pt >= knots[mid] && knot_pt < knots[mid + 1] {
            return Ok(mid);
        }
        if high == low {
            break;
        }
        if knot_pt < knots[mid] {
            high = mid;
        } else {
            low = mid;
        }
        mid = (low + high) / 2;
    }
    Err(outside())
}

/// The `degree + 1` non-zero basis functions `N_{i-p..=i,p}` at `knot_pt` (A2.2), `i` the span index,
/// in order of increasing index.
pub(crate) fn values(degree: usize, knots: &[f64], knot_pt: f64) -> Result<Vec<f64>, Error> {
    let span_index = span_index(degree, knots, knot_pt)?;
    let mut fn_vals = vec![1.0];
    let mut left = Vec::with_capacity(degree);
    let mut right = Vec::with_capacity(degree);
    for j in 1..degree + 1 {
        left.push(knot_pt - knots[span_index + 1 - j]);
        right.push(knots[span_index + j] - knot_pt);
        let mut saved = 0.0;
        for r in 0..j {
            // The book's `j` starts at 1 and `left`/`right` here at 0, so their indices are one less.
            let denominator = right[r] + left[j - r - 1];
            // A zero knot span (repeated knots): A2.2's 0/0 := 0.
            let temp = if denominator.abs() <= BASIS_ZERO.param().value() {
                0.0
            } else {
                fn_vals[r] / denominator
            };
            fn_vals[r] = saved + right[r] * temp;
            saved = left[j - r - 1] * temp;
        }
        fn_vals.push(saved);
    }
    Ok(fn_vals)
}

/// The derivatives of the non-zero basis functions up to `derivative_order` (clamped to `degree`;
/// `None` is `degree`), A2.3, `span_index` the span of `knot_pt` the caller found with [`span_index`].
/// `out[k][j]` is the `k`th derivative of `N_{i-p+j,p}`.
pub(crate) fn derivatives(
    degree: usize,
    knots: &[f64],
    knot_pt: f64,
    span_index: usize,
    derivative_order: Option<usize>,
) -> Result<Vec<Vec<f64>>, Error> {
    let max_derivative = derivative_order.unwrap_or(degree).min(degree);

    // The book's `ndu`, `left` and `right`, indexed as the book does; `ndu` flat, row by row (`nd(j, r)` its row `j`,
    // column `r`), so the tables are two allocations, not `degree + 3` (row uv-step6-speed: the allocations were about
    // a fifth of a surface stage); every value is computed as before, in the same order.
    let n = degree + 1;
    let mut diff_store = vec![1.0; n * n];
    let nd = |j: usize, r: usize| j * n + r;
    let mut left_right = vec![1.0; 2 * n];
    let (left, right) = left_right.split_at_mut(n);
    for j in 1..degree + 1 {
        left[j] = knot_pt - knots[span_index + 1 - j];
        right[j] = knots[span_index + j] - knot_pt;
        let mut saved = 0.0;
        for r in 0..j {
            // Lower triangle of the diff matrix.
            diff_store[nd(j, r)] = right[r + 1] + left[j - r];
            let temp = diff_store[nd(r, j - 1)] / diff_store[nd(j, r)];

            // Upper triangle of the diff matrix.
            diff_store[nd(r, j)] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        diff_store[nd(j, j)] = saved;
    }
    let mut derivatives = vec![vec![0.0; degree + 1]; max_derivative + 1];
    for (j, derivative) in derivatives[0].iter_mut().enumerate() {
        *derivative = diff_store[nd(j, degree)];
    }
    // Eq. 2.9, `r` the function index; `row_store` is the book's `a`, its two rows flat (`a(s, j)`).
    let mut row_store = vec![1.0; 2 * n];
    let a = |s: usize, j: usize| s * n + j;
    for r in 0..degree + 1 {
        let mut s1 = 0;
        let mut s2 = 1;
        row_store[a(0, 0)] = 1.0;
        for (k, ders) in derivatives
            .iter_mut()
            .enumerate()
            .skip(1)
            .take(max_derivative)
        {
            let mut derivative = 0.0;
            let r_minus_k = r as i64 - k as i64;
            let p_minus_k = degree as i64 - k as i64;
            if r >= k {
                row_store[a(s2, 0)] = row_store[a(s1, 0)]
                    / diff_store[nd((p_minus_k + 1) as usize, r_minus_k as usize)];
                derivative =
                    row_store[a(s2, 0)] * diff_store[nd(r_minus_k as usize, p_minus_k as usize)];
            }
            let j1 = if r_minus_k >= -1 {
                1
            } else {
                (-r_minus_k) as usize
            };
            let j2 = if r as i64 <= p_minus_k + 1 {
                k - 1
            } else {
                degree - r
            };
            for j in j1..j2 + 1 {
                let index = (r_minus_k + j as i64) as usize;
                row_store[a(s2, j)] = (row_store[a(s1, j)] - row_store[a(s1, j - 1)])
                    / diff_store[nd((p_minus_k + 1) as usize, index)];
                derivative += row_store[a(s2, j)] * diff_store[nd(index, p_minus_k as usize)];
            }
            if r as i64 <= p_minus_k {
                row_store[a(s2, k)] =
                    -row_store[a(s1, k - 1)] / diff_store[nd((p_minus_k + 1) as usize, r)];
                derivative += row_store[a(s2, k)] * diff_store[nd(r, p_minus_k as usize)];
            }
            ders[r] = derivative;
            std::mem::swap(&mut s1, &mut s2);
        }
    }

    // Multiply through by the factors of Eq. 2.9.
    let mut scale = degree as f64;
    for (k, derivative_vec) in derivatives.iter_mut().enumerate().skip(1) {
        for derivative in derivative_vec {
            *derivative *= scale;
        }
        scale *= degree as f64 - k as f64;
    }
    Ok(derivatives)
}

#[cfg(test)]
/// [`derivatives`] as it was before row uv-step6-speed, with the book's tables as nested `Vec`s: the test's reference.
/// The derivatives of the non-zero basis functions up to `derivative_order` (clamped to `degree`;
/// `None` is `degree`), A2.3, `span_index` the span of `knot_pt` the caller found with [`span_index`].
/// `out[k][j]` is the `k`th derivative of `N_{i-p+j,p}`.
fn derivatives_nested(
    degree: usize,
    knots: &[f64],
    knot_pt: f64,
    span_index: usize,
    derivative_order: Option<usize>,
) -> Result<Vec<Vec<f64>>, Error> {
    let max_derivative = derivative_order.unwrap_or(degree).min(degree);

    // The book's `ndu`, `left` and `right`, indexed as the book does.
    let mut diff_store = vec![vec![1.0; degree + 1]; degree + 1];
    let mut left = vec![1.0; degree + 1];
    let mut right = vec![1.0; degree + 1];
    for j in 1..degree + 1 {
        left[j] = knot_pt - knots[span_index + 1 - j];
        right[j] = knots[span_index + j] - knot_pt;
        let mut saved = 0.0;
        for r in 0..j {
            // Lower triangle of the diff matrix.
            diff_store[j][r] = right[r + 1] + left[j - r];
            let temp = diff_store[r][j - 1] / diff_store[j][r];

            // Upper triangle of the diff matrix.
            diff_store[r][j] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        diff_store[j][j] = saved;
    }
    let mut derivatives = vec![vec![0.0; degree + 1]; max_derivative + 1];
    for (j, derivative) in derivatives[0].iter_mut().enumerate() {
        *derivative = diff_store[j][degree];
    }
    // Eq. 2.9, `r` the function index; `row_store` is the book's `a`.
    let mut row_store = vec![vec![1.0; degree + 1]; 2];
    for r in 0..degree + 1 {
        let mut s1 = 0;
        let mut s2 = 1;
        row_store[0][0] = 1.0;
        for (k, ders) in derivatives
            .iter_mut()
            .enumerate()
            .skip(1)
            .take(max_derivative)
        {
            let mut derivative = 0.0;
            let r_minus_k = r as i64 - k as i64;
            let p_minus_k = degree as i64 - k as i64;
            if r >= k {
                row_store[s2][0] =
                    row_store[s1][0] / diff_store[(p_minus_k + 1) as usize][r_minus_k as usize];
                derivative = row_store[s2][0] * diff_store[r_minus_k as usize][p_minus_k as usize];
            }
            let j1 = if r_minus_k >= -1 {
                1
            } else {
                (-r_minus_k) as usize
            };
            let j2 = if r as i64 <= p_minus_k + 1 {
                k - 1
            } else {
                degree - r
            };
            for j in j1..j2 + 1 {
                let index = (r_minus_k + j as i64) as usize;
                row_store[s2][j] = (row_store[s1][j] - row_store[s1][j - 1])
                    / diff_store[(p_minus_k + 1) as usize][index];
                derivative += row_store[s2][j] * diff_store[index][p_minus_k as usize];
            }
            if r as i64 <= p_minus_k {
                row_store[s2][k] = -row_store[s1][k - 1] / diff_store[(p_minus_k + 1) as usize][r];
                derivative += row_store[s2][k] * diff_store[r][p_minus_k as usize];
            }
            ders[r] = derivative;
            std::mem::swap(&mut s1, &mut s2);
        }
    }

    // Multiply through by the factors of Eq. 2.9.
    let mut scale = degree as f64;
    for (k, derivative_vec) in derivatives.iter_mut().enumerate().skip(1) {
        for derivative in derivative_vec {
            *derivative *= scale;
        }
        scale *= degree as f64 - k as f64;
    }
    Ok(derivatives)
}

/// Compute the basis function `N_i,p`, where `i` is the `span_index` input and
/// `p` is the `degree` input. The `knots` are the `U` vector, and `knot_pt` is
/// `u` in the NURBS book notation.
///
/// The output is `N_i,p` evaluated at `knot_pt`
///
/// This function is implemented based on the algorithm in The NURBS book A2.4.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "A2.4, moved with its tests; no caller yet (spec E1-05)"
    )
)]
pub(crate) fn value(degree: usize, knots: &[f64], knot_pt: f64, span_index: usize) -> f64 {
    // Special cases of indices
    if (span_index == 0 && knot_pt == knots[0])
        || (span_index == knots.len() - degree - 2 && knot_pt == knots[knots.len() - 1])
    {
        return 1.0;
    }
    // Local property of the basis fns. Zero outsize of the knots
    if knot_pt < knots[span_index] || knot_pt >= knots[span_index + degree + 1] {
        return 0.0;
    }

    // Initialize the zeroth degree functions
    let mut fn_vals = Vec::with_capacity(degree + 1);
    for j in 0..degree + 1 {
        if knot_pt >= knots[span_index + j] && knot_pt < knots[span_index + j + 1] {
            fn_vals.push(1.0);
        } else {
            fn_vals.push(0.0);
        }
    }

    // Compute the triangular table
    for k in 1..degree + 1 {
        let mut saved = if is_zero(fn_vals[0]) {
            0.0
        } else {
            (knot_pt - knots[span_index]) * fn_vals[0] / (knots[span_index + k] - knots[span_index])
        };
        for j in 0..degree - k + 1 {
            let knot_left = knots[span_index + j + 1];
            let knot_right = knots[span_index + j + k + 1];
            if is_zero(fn_vals[j + 1]) {
                fn_vals[j] = saved;
                saved = 0.0;
            } else {
                let temp = fn_vals[j + 1] / (knot_right - knot_left);
                fn_vals[j] = saved + (knot_right - knot_pt) * temp;
                saved = (knot_pt - knot_left) * temp;
            }
        }
    }
    fn_vals[0]
}

/// Compute the `k`th derivative, `N(k)_i,p` where `i` is the `span_index` and `p`
/// is the `degree` input. The `knots` are the `U` vector, and `knot_pt` is `u`
/// in the NURBS book notation.
///
/// The output is a vector of derivatives, where the `k`th derivative is `out[k]`.
///
/// This function is implemented based on the algorithm in The NURBS book A2.5.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "A2.5, moved with its tests; no caller yet (spec E1-05)"
    )
)]
pub(crate) fn derivative(
    degree: usize,
    knots: &[f64],
    knot_pt: f64,
    span_index: usize,
    derivative_order: usize,
) -> Vec<f64> {
    // At the last knot the last basis function takes its left limit: the last
    // non-empty span counts as containing `knot_pt` (A2.5 as printed returns zeros).
    let at_end = span_index == knots.len() - degree - 2 && knot_pt == knots[knots.len() - 1];

    // Local property of the basis fns. Zero outsize of the knots.
    if knot_pt < knots[span_index] || (!at_end && knot_pt >= knots[span_index + degree + 1]) {
        return vec![0.0; derivative_order + 1];
    }

    // Initialize the zeroth degree functions
    let mut fn_vals = Vec::with_capacity(degree + 1);
    for j in 0..degree + 1 {
        fn_vals.push(vec![0.0; degree + 1]);
        let (lo, hi) = (knots[span_index + j], knots[span_index + j + 1]);
        if (knot_pt >= lo && knot_pt < hi) || (at_end && lo < hi && knot_pt == hi) {
            fn_vals[j][0] = 1.0;
        }
    }

    // Compute the full triangular table, note that this is different than the
    // triangular table when computing the basis fn value.
    for k in 1..degree + 1 {
        let mut saved = if is_zero(fn_vals[0][k - 1]) {
            0.0
        } else {
            (knot_pt - knots[span_index]) * fn_vals[0][k - 1]
                / (knots[span_index + k] - knots[span_index])
        };
        for j in 0..degree - k + 1 {
            let knot_left = knots[span_index + j + 1];
            let knot_right = knots[span_index + j + k + 1];
            if is_zero(fn_vals[j + 1][k - 1]) {
                fn_vals[j][k] = saved;
                saved = 0.0;
            } else {
                let temp = fn_vals[j + 1][k - 1] / (knot_right - knot_left);
                fn_vals[j][k] = saved + (knot_right - knot_pt) * temp;
                saved = (knot_pt - knot_left) * temp;
            }
        }
    }

    // Compute the derivatives
    // The zeroth derivative is just the function value
    let mut derivatives = vec![fn_vals[0][degree]];
    for k in 1..derivative_order.min(degree) + 1 {
        let mut fn_column = fn_vals.iter().map(|v| v[degree - k]).collect::<Vec<_>>();
        // Compute table of width k
        for j in 1..k + 1 {
            let mut saved = if is_zero(fn_column[0]) {
                0.0
            } else {
                fn_column[0] / (knots[span_index + degree - k + j] - knots[span_index])
            };
            for i in 0..k - j + 1 {
                let knot_left = knots[span_index + i + 1];
                // Wrong in the NURBS book: -k is missing. The correct expression
                // is the same as saved above with the added j offset
                let knot_right = knots[span_index + i + degree - k + j + 1];
                if is_zero(fn_column[i + 1]) {
                    fn_column[i] = (degree - k + j) as f64 * saved;
                    saved = 0.0;
                } else {
                    let temp = fn_column[i + 1] / (knot_right - knot_left);
                    fn_column[i] = (degree - k + j) as f64 * (saved - temp);
                    saved = temp;
                }
            }
        }
        derivatives.push(fn_column[0]);
    }
    // Orders above the degree are zero (A2.5 requires `n <= p`).
    derivatives.resize(derivative_order + 1, 0.0);
    derivatives
}

/// A basis value at or below `BASIS_ZERO` is zero in the A2.4 and A2.5 `saved` updates.
fn is_zero(x: f64) -> bool {
    x.abs() <= BASIS_ZERO.param().value()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rumi_core::tolerance::NURBS_ORACLE;

    /// `abs(a - b) <= NURBS_ORACLE * max(1, abs(b))` (spec E1-05, Tolerances).
    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= NURBS_ORACLE.ratio().value() * b.abs().max(1.0)
    }

    const EX2_3_KNOTS: [f64; 11] = [0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0];

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 2.3
    #[test]
    fn basis_fn_gen_ex2_3() {
        let basis = values(2, &EX2_3_KNOTS, 5.0 / 2.0).unwrap();
        // Only the non-zero functions N_2,2, N_3,2, N_4,2 are returned.
        assert_eq!(basis.len(), 3);
        for (got, want) in basis.iter().zip([1.0 / 8.0, 6.0 / 8.0, 1.0 / 8.0]) {
            assert!(close(*got, want), "{got} vs {want}");
        }
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 2.4
    #[test]
    fn basis_derivative_gen_ex2_4() {
        let degree = 2;
        let d = derivatives(
            degree,
            &EX2_3_KNOTS,
            5.0 / 2.0,
            span_index(degree, &EX2_3_KNOTS, 5.0 / 2.0).unwrap(),
            None,
        )
        .unwrap();
        assert_eq!(d.len(), degree + 1);
        assert_eq!(d[0].len(), degree + 1);
        let want0 = [1.0 / 8.0, 6.0 / 8.0, 1.0 / 8.0];
        let want1 = [-0.5, 0.0, 0.5];
        for j in 0..3 {
            assert!(close(d[0][j], want0[j]), "N[{j}] = {}", d[0][j]);
            assert!(close(d[1][j], want1[j]), "N'[{j}] = {}", d[1][j]);
        }
    }

    // oracle: property -- the span index brackets the parameter; outside the round-off band is an error.
    #[test]
    fn span_index_brackets_and_rejects() {
        assert_eq!(span_index(2, &EX2_3_KNOTS, 2.5).unwrap(), 4);
        assert_eq!(span_index(2, &EX2_3_KNOTS, 5.0).unwrap(), 7);
        for u in [-1e-9, 5.0 + 1e-9, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                span_index(2, &EX2_3_KNOTS, u),
                Err(Error::OutOfDomain { .. })
            ));
        }
        // Round-off either side of the ends is on that end.
        assert_eq!(span_index(2, &EX2_3_KNOTS, -f64::EPSILON).unwrap(), 2);
        assert_eq!(span_index(2, &EX2_3_KNOTS, 5.0 + f64::EPSILON).unwrap(), 7);
    }

    // oracle: spec ADR-0009, E1-05 Outputs -- the error carries `Param`s, not bare floats.
    #[test]
    fn out_of_domain_carries_params() {
        match span_index(2, &EX2_3_KNOTS, 6.0) {
            Err(Error::OutOfDomain { param, first, last }) => {
                assert_eq!(param, Param::new(6.0));
                assert_eq!(first, Param::new(0.0));
                assert_eq!(last, Param::new(5.0));
            }
            other => panic!("expected OutOfDomain, got {other:?}"),
        }
    }

    // oracle: property -- B-spline basis functions sum to 1 and their derivatives sum to 0.
    proptest! {
        #[test]
        fn basis_is_a_partition_of_unity(
            degree in 1usize..5,
            interior in proptest::collection::vec(0.01f64..0.99, 0..6),
            t in 0.0f64..=1.0,
        ) {
            let mut interior = interior;
            interior.sort_by(f64::total_cmp);
            let mut knots = vec![0.0; degree + 1];
            knots.extend(interior);
            knots.extend(vec![1.0; degree + 1]);
            let v = values(degree, &knots, t).unwrap();
            prop_assert!(close(v.iter().sum::<f64>(), 1.0));
            let d = derivatives(degree, &knots, t, span_index(degree, &knots, t).unwrap(), Some(2)).unwrap();
            prop_assert!(close(d[0].iter().sum::<f64>(), 1.0));
            for (k, row) in d.iter().enumerate().skip(1) {
                prop_assert!(close(row.iter().sum::<f64>(), 0.0), "k = {k}");
            }
        }
    }
    /// A parameter outside the knot vector by more than `KNOT_ROUND_OFF` of its range, above it,
    /// below it or NaN, is an error. Above the last knot the binary search set `low = mid` with
    /// `mid = (low + high) / 2 == low` and never terminated; NaN failed both comparisons and was
    /// handed a span.
    // oracle: spec E1-05 Inputs (knot round-off band)
    #[test]
    fn a_parameter_outside_the_knots_is_an_error() {
        let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        for u in [3.62, 1.0 + 1e-9, -1e-9, -0.5, f64::NAN, f64::INFINITY] {
            assert!(span_index(3, &knots, u).is_err(), "span_index accepted {u}");
        }
    }

    /// Both ends of the knot range take a parameter exactly on the end knot and one round-off step
    /// either side of it, and give it the end span. The check was lopsided: a hair above the last
    /// knot was accepted and handled as the last knot, a hair BELOW the first passed the check and
    /// then fell out of the binary search as an error, so round-off at the start edge failed.
    #[test]
    fn a_parameter_a_round_off_step_past_either_end_is_on_that_end() {
        let knots = [0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
        let (first_span, last_span) = (3, 4);
        for u in [0.0, -1e-17, 1e-17, -f64::EPSILON, f64::EPSILON] {
            assert_eq!(span_index(3, &knots, u).unwrap(), first_span, "u = {u:e}");
        }
        for u in [1.0, 1.0 - f64::EPSILON / 2.0, 1.0 + f64::EPSILON] {
            assert_eq!(
                span_index(3, &knots, u).unwrap(),
                last_span,
                "u = 1 {:+e}",
                u - 1.0
            );
        }
        // A knot range that does not start at zero, where round-off is relative.
        let shifted = [10.0, 10.0, 10.0, 20.0, 30.0, 30.0, 30.0];
        for u in [10.0, 10.0 - 4.0 * f64::EPSILON, 30.0 + 8.0 * f64::EPSILON] {
            assert!(span_index(2, &shifted, u).is_ok(), "u = {u}");
        }
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 2.3
    #[test]
    /// Using the definition that `n = m - p - 1`, where `p` is the degree, and
    /// `m = knots.len() - 1`
    fn num_control_pts_ex2_3() {
        let degree = 2;
        let knots = [0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0];
        let num_pts = num_control_pts(degree, knots.len());
        assert_eq!(num_pts, 8)
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 2.3
    #[test]
    /// The stated span index from Ex2.3 in the NURBS book
    fn span_index_ex2_3() {
        let degree = 2;
        let knots = vec![0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0];
        let knot_pt = 5.0 / 2.0;
        let index = span_index(degree, &knots, knot_pt).unwrap();
        assert_eq!(index, 4);
    }

    #[test]
    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 2.5
    /// Ex2.5 from the NURBS book
    fn one_basis_fn_ex2_5() {
        let degree = 2;
        let knots = vec![0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0];
        let knot_pt = 5.0 / 2.0;

        // N_2,2
        let span_index = 2;
        let fn_val = value(degree, &knots, knot_pt, span_index);
        assert!(close(fn_val, 1.0 / 8.0), "{} vs {}", fn_val, 1.0 / 8.0);

        // N_3,2
        let span_index = 3;
        let fn_val = value(degree, &knots, knot_pt, span_index);
        assert!(close(fn_val, 6.0 / 8.0), "{} vs {}", fn_val, 6.0 / 8.0);

        // N_4,2
        let span_index = 4;
        let fn_val = value(degree, &knots, knot_pt, span_index);
        assert!(close(fn_val, 1.0 / 8.0), "{} vs {}", fn_val, 1.0 / 8.0);
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, A2.4 and Ex. 2.3 local support
    #[test]
    fn last_basis_fn_is_zero_outside_its_support() {
        // N_7,2 has support [4, 5]; it is 1 only at the last knot.
        assert_eq!(value(2, &EX2_3_KNOTS, 2.5, 7), 0.0);
        assert_eq!(value(2, &EX2_3_KNOTS, 5.0, 7), 1.0);
    }

    // oracle: paper Piegl and Tiller, The NURBS Book, Ex. 2.4
    #[test]
    /// Repeat Ex2.4 from the NURBS book, computing each derivative on its own
    fn one_derivative_ex2_4() {
        let degree = 2;
        let knots = vec![0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0];
        let knot_pt = 5.0 / 2.0;

        // The 0th derivative is the value of the fn
        let derivative_order = 0;

        // N_2,2
        let span_index = 2;
        let der_vals = derivative(degree, &knots, knot_pt, span_index, derivative_order);
        assert_eq!(der_vals.len(), 1);
        assert!(
            close(der_vals[0], 1.0 / 8.0),
            "{} vs {}",
            der_vals[0],
            1.0 / 8.0
        );

        // N_3,2
        let span_index = 3;
        let der_vals = derivative(degree, &knots, knot_pt, span_index, derivative_order);
        assert_eq!(der_vals.len(), 1);
        assert!(
            close(der_vals[0], 6.0 / 8.0),
            "{} vs {}",
            der_vals[0],
            6.0 / 8.0
        );

        // N_4,2
        let span_index = 4;
        let der_vals = derivative(degree, &knots, knot_pt, span_index, derivative_order);
        assert_eq!(der_vals.len(), 1);
        assert!(
            close(der_vals[0], 1.0 / 8.0),
            "{} vs {}",
            der_vals[0],
            1.0 / 8.0
        );

        // First derivative
        let derivative_order = 1;

        // N(1)_2,2
        let span_index = 2;
        let der_vals = derivative(degree, &knots, knot_pt, span_index, derivative_order);
        assert_eq!(der_vals.len(), 2);
        assert!(
            close(der_vals[0], 1.0 / 8.0),
            "{} vs {}",
            der_vals[0],
            1.0 / 8.0
        );
        assert!(close(der_vals[1], -0.5), "{} vs {}", der_vals[1], -0.5);

        // N(1)_3,2
        let span_index = 3;
        let der_vals = derivative(degree, &knots, knot_pt, span_index, derivative_order);
        assert_eq!(der_vals.len(), 2);
        assert!(
            close(der_vals[0], 6.0 / 8.0),
            "{} vs {}",
            der_vals[0],
            6.0 / 8.0
        );
        assert!(close(der_vals[1], 0.0), "{} vs {}", der_vals[1], 0.0);

        // N(1)_4,2
        let span_index = 4;
        let der_vals = derivative(degree, &knots, knot_pt, span_index, derivative_order);
        assert_eq!(der_vals.len(), 2);
        assert!(
            close(der_vals[0], 1.0 / 8.0),
            "{} vs {}",
            der_vals[0],
            1.0 / 8.0
        );
        assert!(close(der_vals[1], 0.5), "{} vs {}", der_vals[1], 0.5);
    }

    /// Compare against the Python library geomdl
    #[test]

    // oracle: fixture phos-core e7b5cc4 (geomdl values)
    fn derivative_eval() {
        let degree = 2;
        let knots = vec![0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0, 5.0, 5.0];
        let span = 4;
        let knot_pt = 5.0 / 2.0;
        let derivative_order = 2;

        let s = span_index(degree, &knots, knot_pt).unwrap();
        assert_eq!(s, span);

        let ders = derivatives(degree, &knots, knot_pt, s, Some(derivative_order)).unwrap();
        let test = vec![
            vec![0.125, 0.75, 0.125],
            vec![-0.5, 0.0, 0.5],
            vec![1.0, -2.0, 1.0],
        ];

        assert_eq!(ders.len(), test.len());
        for (der, test) in ders.into_iter().zip(test) {
            assert_eq!(der.len(), test.len());
            for (d, t) in der.into_iter().zip(test) {
                assert!(close(d, t), "{} vs {}", d, t);
            }
        }
    }

    // oracle: fixture phos-core e7b5cc4 (recorded table)
    #[test]
    fn derivative_all_orders_eval() {
        let degree = 3;
        let knots = [0.0, 0.0, 0.0, 0.0, 0.33, 0.66, 1.0, 1.0, 1.0, 1.0];
        let knot_pt = 0.2;
        let span = 3;
        let derivative_order = degree;
        let test = [
            [
                0.06113476361410245,
                0.5548598937028689,
                0.34727439686117373,
                0.03673094582185492,
            ],
            [
                -1.410802237248518,
                -1.5944569663577925,
                2.454295016278487,
                0.5509641873278237,
            ],
            [
                21.704649803823354,
                -24.209032473495277,
                -3.005259203606313,
                5.509641873278237,
            ],
            [
                -166.95884464479502,
                292.1779781283913,
                -152.76734284998744,
                27.548209366391184,
            ],
        ];

        let s = span_index(degree, &knots, knot_pt).unwrap();
        let ders = derivatives(degree, &knots, knot_pt, s, Some(derivative_order)).unwrap();

        assert_eq!(s, span);
        assert_eq!(ders.len(), test.len());
        for (der, test) in ders.into_iter().zip(test) {
            assert_eq!(der.len(), test.len());
            for (d, t) in der.into_iter().zip(test) {
                assert!(close(d, t), "{} vs {}", d, t);
            }
        }
    }

    // oracle: closed-form Bernstein derivatives at u = 1, Piegl and Tiller eq. 1.9 and section 2.3
    #[test]
    fn derivative_at_last_knot_is_the_left_limit() {
        let knots = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        // The last basis function is B_2,2 = u^2: 1, 2u, 2 at u = 1.
        let last = derivative(2, &knots, 1.0, 2, 2);
        assert_eq!(last.len(), 3);
        for (d, t) in last.iter().zip([1.0, 2.0, 2.0]) {
            assert!(close(*d, t), "{d} vs {t}");
        }
        assert!(close(last[0], value(2, &knots, 1.0, 2)));
        assert!(close(
            derivative(2, &knots, 1.0, 1, 2)[0],
            value(2, &knots, 1.0, 1)
        ));
    }

    // oracle: paper Piegl and Tiller, A2.5 precondition n <= p (a degree-p polynomial's derivatives above p are 0)
    #[test]
    fn derivative_above_degree_is_zero() {
        let at_degree = derivative(2, &EX2_3_KNOTS, 2.5, 4, 2);
        let above = derivative(2, &EX2_3_KNOTS, 2.5, 4, 3);
        assert_eq!(above.len(), 4);
        assert_eq!(above[..3], at_degree[..]);
        assert_eq!(above[3], 0.0);
    }

    #[test]
    fn the_flat_tables_give_the_nested_tables_derivatives_bit_for_bit() {
        // oracle: property. Row uv-step6-speed: `derivatives` keeps A2.3's tables flat (two allocations instead of
        // `degree + 3`) and computes every value as before, in the same order, so each derivative is the same `f64`.
        // Degrees 1 to 5 on clamped knot vectors with interior knots (one repeated), at 101 points across the
        // domain (the knots themselves included), every derivative order: equal bits to `derivatives_nested`.
        for degree in 1..=5usize {
            let mut knots = vec![0.0; degree + 1];
            knots.extend([0.7, 1.3, 1.3, 2.9, 3.1]);
            knots.extend(vec![4.0; degree + 1]);
            let at: Vec<f64> = (0..=100)
                .map(|k| 4.0 * k as f64 / 100.0)
                .chain([0.7, 1.3, 2.9, 3.1])
                .collect();
            for &u in &at {
                let span = span_index(degree, &knots, u).unwrap();
                for order in 0..=degree + 1 {
                    let flat = derivatives(degree, &knots, u, span, Some(order)).unwrap();
                    let nested = derivatives_nested(degree, &knots, u, span, Some(order)).unwrap();
                    let bits = |d: &[Vec<f64>]| {
                        d.iter()
                            .map(|r| r.iter().map(|x| x.to_bits()).collect::<Vec<_>>())
                            .collect::<Vec<_>>()
                    };
                    assert_eq!(
                        bits(&flat),
                        bits(&nested),
                        "degree {degree}, u {u}, order {order}"
                    );
                }
            }
        }
    }
}
