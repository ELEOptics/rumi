//! B-spline basis functions and their derivatives (The NURBS Book, A2.1-A2.3), moved from phos-core's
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
/// `None` is `degree`), A2.3. `out[k][j]` is the `k`th derivative of `N_{i-p+j,p}`.
pub(crate) fn derivatives(
    degree: usize,
    knots: &[f64],
    knot_pt: f64,
    derivative_order: Option<usize>,
) -> Result<Vec<Vec<f64>>, Error> {
    let max_derivative = derivative_order.unwrap_or(degree).min(degree);
    let span_index = span_index(degree, knots, knot_pt)?;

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
        let d = derivatives(degree, &EX2_3_KNOTS, 5.0 / 2.0, None).unwrap();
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
            let d = derivatives(degree, &knots, t, Some(2)).unwrap();
            prop_assert!(close(d[0].iter().sum::<f64>(), 1.0));
            for (k, row) in d.iter().enumerate().skip(1) {
                prop_assert!(close(row.iter().sum::<f64>(), 0.0), "k = {k}");
            }
        }
    }
}
