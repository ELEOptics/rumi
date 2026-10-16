// oracle: reference truck-geometry 0.5 NurbsCurve/NurbsSurface; closed-form circle and cylinder
//! O3 and O4 acceptance tests (plan #729, spec E1-05 Test plan).

use proptest::prelude::*;
use rumi_core::tolerance::{NURBS_FD_ORACLE, NURBS_FD_STEP, NURBS_ORACLE};
use rumi_core::units::{Length, Param, Point2, Point3 as RPoint3, Ratio};
use rumi_nurbs::{Curve2D, Curve3D, Surface};
use truck_geometry::prelude::*;

/// `abs(a - b) <= NURBS_ORACLE * max(1, abs(b))` (spec E1-05, Tolerances).
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= NURBS_ORACLE.ratio().value() * b.abs().max(1.0)
}

/// The same bound for a second partial taken as a difference of truck's first partials.
fn close_fd(a: f64, b: f64) -> bool {
    (a - b).abs() <= NURBS_FD_ORACLE.ratio().value() * b.abs().max(1.0)
}

/// Which parameter a second pure partial differentiates.
#[derive(Clone, Copy)]
enum Dir {
    U,
    V,
}

/// `S_uu` or `S_vv` from truck's first partial `uder` or `vder`: truck-geometry 0.5's own `uuder` and
/// `vvder` are wrong at degree 3 in that direction, rational or not (`11-quirks.md`, #766). Central
/// difference with step `NURBS_FD_STEP`; at either end of the knot range the one-sided three-point form,
/// so no point leaves the range.
fn truck_second_pure(s: &NurbsSurface<Vector4>, u: f64, v: f64, dir: Dir) -> Vector3 {
    let h = NURBS_FD_STEP.param().value();
    let (x, lo, hi) = match dir {
        Dir::U => (u, s.uknot_vec()[0], *s.uknot_vec().last().unwrap()),
        Dir::V => (v, s.vknot_vec()[0], *s.vknot_vec().last().unwrap()),
    };
    let first = |t: f64| match dir {
        Dir::U => s.uder(t, v),
        Dir::V => s.vder(u, t),
    };
    if x - h < lo {
        (first(x) * -3.0 + first(x + h) * 4.0 - first(x + 2.0 * h)) / (2.0 * h)
    } else if x + h > hi {
        (first(x) * 3.0 - first(x - h) * 4.0 + first(x - 2.0 * h)) / (2.0 * h)
    } else {
        (first(x + h) - first(x - h)) / (2.0 * h)
    }
}

fn pr(v: f64) -> Param {
    Param::new(v)
}

fn len(v: f64) -> Length {
    Length::new(v)
}

fn p3(x: f64, y: f64, z: f64) -> RPoint3 {
    RPoint3 {
        x: len(x),
        y: len(y),
        z: len(z),
    }
}

/// Clamped knot vector for `n` points of degree `p` on `0..=l`, interior knots strictly increasing
/// (a sorted subsequence of 19 distinct slots).
fn knots_strategy(n: usize, p: usize) -> impl Strategy<Value = Vec<f64>> {
    let slots: Vec<u32> = (1..=19).collect();
    (
        proptest::sample::subsequence(slots, n - p - 1),
        1.0f64..=10.0,
    )
        .prop_map(move |(sel, l)| {
            let mut k = vec![0.0; p + 1];
            k.extend(sel.iter().map(|&s| l * f64::from(s) / 20.0));
            k.extend(vec![l; p + 1]);
            k
        })
}

/// Evaluation parameters: both ends and the midpoint of every distinct knot span.
fn sample_params(knots: &[f64]) -> Vec<f64> {
    let mut d = knots.to_vec();
    d.dedup();
    let mut out = vec![d[0], *d.last().unwrap()];
    out.extend(d.windows(2).map(|w| 0.5 * (w[0] + w[1])));
    out
}

const COORD: std::ops::RangeInclusive<f64> = -10.0..=10.0;
const WEIGHT: std::ops::RangeInclusive<f64> = 0.5..=2.0;

type CurveCase = (usize, Vec<f64>, Vec<[f64; 3]>, Vec<f64>);

fn curve_strategy() -> impl Strategy<Value = CurveCase> {
    (1usize..=3, 4usize..=8).prop_flat_map(|(p, n)| {
        (
            Just(p),
            knots_strategy(n, p),
            proptest::collection::vec([COORD, COORD, COORD], n),
            proptest::collection::vec(WEIGHT, n),
        )
    })
}

type SurfaceCase = (
    (usize, usize),
    (Vec<f64>, Vec<f64>),
    Vec<Vec<[f64; 3]>>,
    Vec<Vec<f64>>,
);

fn surface_strategy() -> impl Strategy<Value = SurfaceCase> {
    (3usize..=5, 3usize..=5)
        .prop_flat_map(|(nu, nv)| {
            (
                1usize..=3.min(nu - 1),
                1usize..=3.min(nv - 1),
                Just(nu),
                Just(nv),
            )
        })
        .prop_flat_map(|(pu, pv, nu, nv)| {
            (
                Just((pu, pv)),
                (knots_strategy(nu, pu), knots_strategy(nv, pv)),
                proptest::collection::vec(proptest::collection::vec([COORD, COORD, COORD], nv), nu),
                proptest::collection::vec(proptest::collection::vec(WEIGHT, nv), nu),
            )
        })
}

fn to_params(k: &[f64]) -> Vec<Param> {
    k.iter().map(|&v| pr(v)).collect()
}

fn to_ratios(w: &[f64]) -> Vec<Ratio> {
    w.iter().map(|&v| Ratio::new(v)).collect()
}

fn homogeneous4(pts: &[[f64; 3]], ws: &[f64]) -> Vec<Vector4> {
    pts.iter()
        .zip(ws)
        .map(|(c, &w)| Vector4::new(w * c[0], w * c[1], w * c[2], w))
        .collect()
}

proptest! {
    #[test]
    fn curves_match_truck((p, knots, pts, ws) in curve_strategy()) {
        let kv = || KnotVec::from(knots.clone());
        // 3D: truck's NurbsCurve<Vector4> holds (w x, w y, w z, w)
        let rumi = Curve3D::new(
            p,
            to_params(&knots),
            pts.iter().map(|c| p3(c[0], c[1], c[2])).collect(),
            Some(to_ratios(&ws)),
        )
        .unwrap();
        let truck = NurbsCurve::new(BSplineCurve::new(kv(), homogeneous4(&pts, &ws)));
        // 2D: truck's NurbsCurve<Vector3> holds (w x, w y, w)
        let rumi2 = Curve2D::new(
            p,
            to_params(&knots),
            pts.iter().map(|c| Point2 { x: len(c[0]), y: len(c[1]) }).collect(),
            Some(to_ratios(&ws)),
        )
        .unwrap();
        let homog3: Vec<Vector3> = pts
            .iter()
            .zip(&ws)
            .map(|(c, &w)| Vector3::new(w * c[0], w * c[1], w))
            .collect();
        let truck2 = NurbsCurve::new(BSplineCurve::new(kv(), homog3));
        for u in sample_params(&knots) {
            let want = [truck.subs(u).to_vec(), truck.der(u), truck.der2(u)];
            let at = rumi.evaluate(pr(u)).unwrap();
            prop_assert!(
                close(at.x.value(), want[0].x)
                    && close(at.y.value(), want[0].y)
                    && close(at.z.value(), want[0].z),
                "3D evaluate at {u}"
            );
            let got = rumi.derivatives(pr(u), 2).unwrap();
            prop_assert_eq!(got.len(), 3);
            for k in 0..=2 {
                prop_assert!(close(got[k].x.value(), want[k].x), "3D k={k} x at {u}");
                prop_assert!(close(got[k].y.value(), want[k].y), "3D k={k} y at {u}");
                prop_assert!(close(got[k].z.value(), want[k].z), "3D k={k} z at {u}");
            }
            let want2 = [truck2.subs(u).to_vec(), truck2.der(u), truck2.der2(u)];
            let at2 = rumi2.evaluate(pr(u)).unwrap();
            prop_assert!(
                close(at2.x.value(), want2[0].x) && close(at2.y.value(), want2[0].y),
                "2D evaluate at {u}"
            );
            let got2 = rumi2.derivatives(pr(u), 2).unwrap();
            prop_assert_eq!(got2.len(), 3);
            for k in 0..=2 {
                prop_assert!(close(got2[k].x.value(), want2[k].x), "2D k={k} x at {u}");
                prop_assert!(close(got2[k].y.value(), want2[k].y), "2D k={k} y at {u}");
            }
        }
    }

    #[test]
    fn surfaces_match_truck((d, (ku, kv), pts, ws) in surface_strategy()) {
        let rumi = Surface::new(
            d.0,
            d.1,
            to_params(&ku),
            to_params(&kv),
            pts.iter().map(|r| r.iter().map(|c| p3(c[0], c[1], c[2])).collect()).collect(),
            Some(ws.iter().map(|r| to_ratios(r)).collect()),
        )
        .unwrap();
        let net: Vec<Vec<Vector4>> = pts.iter().zip(&ws).map(|(r, w)| homogeneous4(r, w)).collect();
        let truck = NurbsSurface::new(BSplineSurface::new(
            (KnotVec::from(ku.clone()), KnotVec::from(kv.clone())),
            net,
        ));
        for u in sample_params(&ku) {
            for v in sample_params(&kv) {
                let want = [
                    truck.subs(u, v).to_vec(),
                    truck.uder(u, v),
                    truck.vder(u, v),
                    truck_second_pure(&truck, u, v, Dir::U),
                    truck.uvder(u, v),
                    truck_second_pure(&truck, u, v, Dir::V),
                ];
                let at = rumi.evaluate(pr(u), pr(v)).unwrap();
                prop_assert!(
                    close(at.x.value(), want[0].x)
                        && close(at.y.value(), want[0].y)
                        && close(at.z.value(), want[0].z),
                    "evaluate at ({u}, {v})"
                );
                let got = rumi.partials(pr(u), pr(v), 2).unwrap();
                prop_assert_eq!(got.len(), 6);
                for k in 0..6 {
                    // S_uu and S_vv (3 and 5) are differences of truck's first partials
                    let ok = if k == 3 || k == 5 { close_fd } else { close };
                    prop_assert!(ok(got[k].x.value(), want[k].x), "partial {k} x at ({u}, {v})");
                    prop_assert!(ok(got[k].y.value(), want[k].y), "partial {k} y at ({u}, {v})");
                    prop_assert!(ok(got[k].z.value(), want[k].z), "partial {k} z at ({u}, {v})");
                }
            }
        }
    }
}

/// CR #760's minimal input: degrees (3, 1), one nonzero corner control point z = -3.3164, all weights 0.5.
/// The weights are equal, so they cancel and z = -3.3164 u^3 v: S_uu = -19.898 u v at v = 1.
fn cr760_surface() -> NurbsSurface<Vector4> {
    let mut net = vec![vec![Vector4::new(0.0, 0.0, 0.0, 0.5); 2]; 4];
    net[3][1] = Vector4::new(0.0, 0.0, 0.5 * -3.3164, 0.5);
    NurbsSurface::new(BSplineSurface::new(
        (
            KnotVec::from(vec![0., 0., 0., 0., 1., 1., 1., 1.]),
            KnotVec::from(vec![0., 0., 1., 1.]),
        ),
        net,
    ))
}

#[test]
fn truck_second_partials_by_difference_match_closed_form() {
    // oracle: closed-form z = -3.3164 u^3, S_uu = 6 * -3.3164 u = -19.8984 u (CR #760); truck's own uuder gives -8.954 at 0.9
    let s = cr760_surface();
    for u in [0.9, 1.0] {
        let got = truck_second_pure(&s, u, 1.0, Dir::U);
        let want = 6.0 * -3.3164 * u;
        assert!(
            close_fd(got.z, want),
            "S_uu z at u = {u}: {} vs {want}",
            got.z
        );
        assert!(
            close_fd(got.x, 0.0) && close_fd(got.y, 0.0),
            "S_uu x, y at u = {u}"
        );
    }
}

#[test]
fn fd_second_partial_matches_on_a_narrow_rational_span() {
    // oracle: truck-geometry 0.5 `vvder` at degree 2 (correct there, `11-quirks.md`); CR #763's shrunk case (its y and weights;
    // the issue's S_vv.y = -13.66653647236 does not reproduce from them, the rest of the net is a guess).
    // Degrees (1, 2), v knots [0, 0, 0, 0.05, 1, 1, 1], one row y = 8.03 / 2.87 / 0.85, weights
    // 1.44 / 0.63 / 0.5. The fourth control point and the other row lie outside the span at u = 1.
    let ys = [8.03, 2.87, 0.85, 0.0];
    let ws = [1.44, 0.63, 0.5, 1.0];
    let row = |live: bool| -> Vec<Vector4> {
        (0..4)
            .map(|j| {
                let y = if live { ys[j] } else { 0.0 };
                Vector4::new(0.0, y * ws[j], 0.0, ws[j])
            })
            .collect()
    };
    let s = NurbsSurface::new(BSplineSurface::new(
        (
            KnotVec::from(vec![0., 0., 1., 1.]),
            KnotVec::from(vec![0., 0., 0., 0.05, 1., 1., 1.]),
        ),
        vec![row(false), row(true)],
    ));
    let got = truck_second_pure(&s, 1.0, 0.025, Dir::V);
    let want = s.vvder(1.0, 0.025);
    assert!(
        close_fd(got.y, want.y),
        "S_vv y: difference {} vs vvder {}",
        got.y,
        want.y
    );
}

/// The unit circle as the rational quadratic of The NURBS Book, section 7.3 (nine control points).
fn unit_circle_data() -> (Vec<Param>, Vec<(f64, f64)>, Vec<f64>) {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let knots = to_params(&[0., 0., 0., 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1., 1., 1.]);
    let pts = vec![
        (1., 0.),
        (1., 1.),
        (0., 1.),
        (-1., 1.),
        (-1., 0.),
        (-1., -1.),
        (0., -1.),
        (1., -1.),
        (1., 0.),
    ];
    let ws = vec![1., s, 1., s, 1., s, 1., s, 1.];
    (knots, pts, ws)
}

#[test]
fn circle_is_exact() {
    let (knots, pts, ws) = unit_circle_data();
    let c = Curve2D::new(
        2,
        knots,
        pts.iter()
            .map(|&(x, y)| Point2 {
                x: len(x),
                y: len(y),
            })
            .collect(),
        Some(to_ratios(&ws)),
    )
    .unwrap();
    for i in 0..=40 {
        let u = f64::from(i) / 40.0;
        let d = c.derivatives(pr(u), 1).unwrap();
        let (x, y) = (d[0].x.value(), d[0].y.value());
        assert!(close(x.hypot(y), 1.0), "radius at {u}");
        let dot = x * d[1].x.value() + y * d[1].y.value();
        assert!(close(dot, 0.0), "C' not perpendicular to C at {u}");
    }
}

#[test]
fn cylinder_is_exact() {
    let (knots, pts, ws) = unit_circle_data();
    let height = 2.0;
    let net = pts
        .iter()
        .map(|&(x, y)| vec![p3(x, y, 0.0), p3(x, y, height)])
        .collect();
    let weights = ws.iter().map(|&w| to_ratios(&[w, w])).collect();
    let s = Surface::new(
        2,
        1,
        knots,
        to_params(&[0., 0., 1., 1.]),
        net,
        Some(weights),
    )
    .unwrap();
    for i in 0..=20 {
        for j in 0..=4 {
            let (u, v) = (f64::from(i) / 20.0, f64::from(j) / 4.0);
            let d = s.partials(pr(u), pr(v), 1).unwrap();
            let (x, y) = (d[0].x.value(), d[0].y.value());
            assert!(close(x.hypot(y), 1.0), "radius at ({u}, {v})");
            let sv = d[2];
            assert!(
                close(sv.x.value(), 0.0) && close(sv.y.value(), 0.0),
                "S_v off axis"
            );
            assert!(close(sv.z.value(), height), "S_v along the axis");
        }
    }
}
