//! Property suites for `insphere` and `insphere_sos` against an exact `BigRational` reference.
//!
//! The reference is the 5x5 lifted determinant of the `f64` inputs, computed in exact rational
//! arithmetic by Laplace expansion. It is independent of `robust`, so it is a true oracle.
//! oracle: reference `num-rational` `BigRational`, the exact 5x5 lifted determinant (OQ-11, #1221)

use num_rational::BigRational;
use proptest::prelude::*;
use rumi_core::{Length, Point3};
use rumi_predicates::{Orientation, insphere, insphere_sos, orient3d};
use std::cmp::Ordering;

fn pt(c: [f64; 3]) -> Point3 {
    Point3 {
        x: Length::new(c[0]),
        y: Length::new(c[1]),
        z: Length::new(c[2]),
    }
}

fn coords(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn rat(x: f64) -> BigRational {
    BigRational::from_float(x).expect("generators produce finite floats")
}

/// Exact determinant by Laplace expansion along the first row.
fn det(m: &[Vec<BigRational>]) -> BigRational {
    let n = m.len();
    if n == 1 {
        return m[0][0].clone();
    }
    let mut total = rat(0.0);
    for j in 0..n {
        let minor: Vec<Vec<BigRational>> = m[1..]
            .iter()
            .map(|row| {
                row.iter()
                    .enumerate()
                    .filter(|&(k, _)| k != j)
                    .map(|(_, v)| v.clone())
                    .collect()
            })
            .collect();
        let term = &m[0][j] * det(&minor);
        if j % 2 == 0 {
            total += term;
        } else {
            total -= term;
        }
    }
    total
}

fn sign(r: &BigRational) -> Orientation {
    match r.cmp(&rat(0.0)) {
        Ordering::Greater => Orientation::Positive,
        Ordering::Less => Orientation::Negative,
        Ordering::Equal => Orientation::Zero,
    }
}

/// Exact sign of the 4x4 orientation determinant, rows `(p - a, 1)` for `b, c, d` (rumi sign).
fn exact_orient(p: &[Point3; 4]) -> Orientation {
    let a = coords(p[0]);
    let m: Vec<Vec<BigRational>> = (1..4)
        .map(|i| {
            let c = coords(p[i]);
            (0..3).map(|k| rat(c[k]) - rat(a[k])).collect()
        })
        .collect();
    sign(&det(&m))
}

/// Exact in-sphere sign for a positively oriented `abcd`: the 5x5 lifted determinant with rows
/// `(x, y, z, x^2 + y^2 + z^2, 1)`. Its sign is negated against rumi's convention (`Positive` is
/// inside) when `abcd` is positively oriented, which the unit tet with its centre calibrates.
fn exact_insphere(p: &[Point3; 5]) -> Orientation {
    let m: Vec<Vec<BigRational>> = p
        .iter()
        .map(|&q| {
            let c = coords(q).map(rat);
            let s = &c[0] * &c[0] + &c[1] * &c[1] + &c[2] * &c[2];
            vec![c[0].clone(), c[1].clone(), c[2].clone(), s, rat(1.0)]
        })
        .collect();
    match sign(&det(&m)) {
        Orientation::Positive => Orientation::Negative,
        Orientation::Negative => Orientation::Positive,
        Orientation::Zero => Orientation::Zero,
    }
}

/// Exact SoS in-sphere sign. Point `i`'s lifted height is lowered by `eps^rank(ids[i])`, so the
/// determinant is `D0 - sum eps^rank_i * C_i`, with `C_i` the determinant whose lifted column is the
/// unit vector `e_i`. For `D0 == 0` the smallest id dominates: take the first non-zero `C_i` in `ids`
/// order. The determinant is `-C_i` in sign; rumi's insphere sign negates the determinant, so it is `sign(C_i)`.
fn exact_sos(p: &[Point3; 5], ids: &[usize; 5]) -> Orientation {
    let plain = exact_insphere(p);
    if plain != Orientation::Zero {
        return plain;
    }
    let mut order = [0usize, 1, 2, 3, 4];
    order.sort_by_key(|&i| ids[i]);
    for i in order {
        let m: Vec<Vec<BigRational>> = p
            .iter()
            .enumerate()
            .map(|(k, &q)| {
                let c = coords(q).map(rat);
                let e = if k == i { rat(1.0) } else { rat(0.0) };
                vec![c[0].clone(), c[1].clone(), c[2].clone(), e, rat(1.0)]
            })
            .collect();
        let s = sign(&det(&m));
        if s != Orientation::Zero {
            return s;
        }
    }
    Orientation::Zero
}

fn scale(p: [f64; 3], s: f64) -> [f64; 3] {
    p.map(|v| v * s)
}

fn small() -> impl Strategy<Value = f64> {
    (-8i32..=8).prop_map(f64::from)
}

fn small3() -> impl Strategy<Value = [f64; 3]> {
    [small(), small(), small()]
}

/// Five points of the given family.
fn five() -> impl Strategy<Value = [[f64; 3]; 5]> {
    let uniform = prop::array::uniform5(prop::array::uniform3(-1.0e3f64..1.0e3));
    // Corners of a box are exactly cospherical; five of the eight.
    let cospherical = || {
        (
            small3(),
            (1i32..=6, 1i32..=6, 1i32..=6),
            Just((0..8usize).collect::<Vec<_>>()).prop_shuffle(),
        )
            .prop_map(|(o, (w, h, d), idx)| {
                let mut out = [[0.0; 3]; 5];
                for (k, &i) in idx.iter().take(5).enumerate() {
                    out[k] = [
                        o[0] + if i & 1 != 0 { f64::from(w) } else { 0.0 },
                        o[1] + if i & 2 != 0 { f64::from(h) } else { 0.0 },
                        o[2] + if i & 4 != 0 { f64::from(d) } else { 0.0 },
                    ];
                }
                out
            })
    };
    // `abcd` is a general tet; `e` lies on the plane of face `abc`.
    let coplanar = (prop::array::uniform4(small3()), -3i32..=3, -3i32..=3).prop_map(|(q, i, j)| {
        let e = [0, 1, 2].map(|k| {
            q[0][k] + f64::from(i) * (q[1][k] - q[0][k]) + f64::from(j) * (q[2][k] - q[0][k])
        });
        [q[0], q[1], q[2], q[3], e]
    });
    // `abcd` is a general tet; `e` lies on the line through `a` and `b`.
    let collinear = (prop::array::uniform4(small3()), -3i32..=3).prop_map(|(q, t)| {
        let e = [0, 1, 2].map(|k| q[0][k] + f64::from(t) * (q[1][k] - q[0][k]));
        [q[0], q[1], q[2], q[3], e]
    });
    // Cospherical set with one coordinate moved by one ulp.
    let near =
        (cospherical(), 0..5usize, 0..3usize, any::<bool>()).prop_map(|(mut a, i, k, up)| {
            a[i][k] = if up {
                a[i][k].next_up()
            } else {
                a[i][k].next_down()
            };
            a
        });
    let extreme = (
        prop::array::uniform5(prop::array::uniform3(-1.0f64..1.0)),
        -60i32..=60,
    )
        .prop_map(|(a, e)| a.map(|p| scale(p, 2f64.powi(e))));
    prop_oneof![uniform, cospherical(), coplanar, collinear, near, extreme]
}

/// Five points with `abcd` oriented positively, or `None` when `abcd` is flat.
fn oriented(a: [[f64; 3]; 5], ids: [usize; 5]) -> Option<([Point3; 5], [usize; 5])> {
    let mut p = a.map(pt);
    let mut ids = ids;
    match exact_orient(&[p[0], p[1], p[2], p[3]]) {
        Orientation::Zero => None,
        Orientation::Positive => Some((p, ids)),
        Orientation::Negative => {
            p.swap(0, 1);
            ids.swap(0, 1);
            Some((p, ids))
        }
    }
}

fn ids() -> impl Strategy<Value = [usize; 5]> {
    Just(vec![0usize, 1, 2, 3, 4])
        .prop_shuffle()
        .prop_map(|v| [v[0], v[1], v[2], v[3], v[4]])
}

proptest! {
    #[test]
    fn insphere_sos_matches_exact_or_perturbation(a in five(), ids in ids()) {
        let Some((p, ids)) = oriented(a, ids) else { return Ok(()); };
        let want = exact_insphere(&p);
        let got = insphere_sos(p, ids);
        if want == Orientation::Zero {
            prop_assert_ne!(got, Orientation::Zero);
        } else {
            prop_assert_eq!(got, want);
        }
    }

    #[test]
    fn insphere_sos_matches_exact_sos(a in five(), ids in ids()) {
        let Some((p, ids)) = oriented(a, ids) else { return Ok(()); };
        prop_assert_eq!(insphere_sos(p, ids), exact_sos(&p, &ids));
    }

    #[test]
    fn insphere_matches_exact(a in five(), ids in ids()) {
        let Some((p, _)) = oriented(a, ids) else { return Ok(()); };
        prop_assert_eq!(orient3d(p[0], p[1], p[2], p[3]), Orientation::Positive);
        prop_assert_eq!(insphere(p[0], p[1], p[2], p[3], p[4]), exact_insphere(&p));
    }
}
