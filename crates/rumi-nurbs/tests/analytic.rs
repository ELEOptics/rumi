// oracle: closed-form the implicit equations of the plane, cylinder and sphere; reference truck-geometry 0.5 Plane and Sphere
//! Plan #2171 M1 acceptance tests (O1, O2): the plane, cylinder and sphere in their own parameters
//! (spec E1-06, Surface row). Skipped until #2179.
//!
//! truck-geometry 0.5's parametrisation, read from `specifieds/plane.rs` and `sphere.rs`: `Plane::new(o, p, q)`
//! is `o + u (p - o) + v (q - o)`; `Sphere::new(c, r)` is `c + r (sin u cos v, sin u sin v, cos u)`, so `u` is the
//! colatitude from +z (`0..=pi`) and `v` the longitude. ISO 10303-42's sphere has latitude `lat = pi/2 - u` and
//! longitude `v`, in a frame; the test evaluates truck's axis-aligned sphere and maps it through the frame.

use rumi_core::tolerance::{INVERT_POINT, NURBS_ORACLE};
use rumi_core::units::{Length, Param, Point3 as RPoint3, Vector3 as RVector3};
use rumi_nurbs::{
    Analytic, Frame, Surface, apex_cone_patch, cone_patch, cylinder_patch, sphere_patch,
    torus_patch,
};
use std::f64::consts::{FRAC_PI_2, TAU};
use truck_geometry::prelude::*;

type V = [f64; 3];

/// Origin and orthonormal axes of the test frame: tilted and offset, `y = z x x`.
struct Axes {
    o: V,
    x: V,
    y: V,
    z: V,
}

fn axes() -> Axes {
    let z = [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0];
    let x = [2.0 / 3.0, 1.0 / 3.0, -2.0 / 3.0];
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    Axes {
        o: [1.5, -2.0, 0.75],
        x,
        y,
        z,
    }
}

fn frame(a: &Axes) -> Frame {
    let l = Length::new;
    Frame {
        origin: RPoint3 {
            x: l(a.o[0]),
            y: l(a.o[1]),
            z: l(a.o[2]),
        },
        x_axis: RVector3 {
            x: l(a.x[0]),
            y: l(a.x[1]),
            z: l(a.x[2]),
        },
        z_axis: RVector3 {
            x: l(a.z[0]),
            y: l(a.z[1]),
            z: l(a.z[2]),
        },
    }
}

fn len(v: f64) -> Length {
    Length::new(v)
}

fn pr(v: f64) -> Param {
    Param::new(v)
}

fn arr(p: RPoint3) -> V {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dist(a: V, b: V) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// `abs(a - b) <= NURBS_ORACLE * scale`, `scale = max(1, size)` (spec E1-05, Tolerances).
fn within(a: f64, b: f64, size: f64) -> bool {
    (a - b).abs() <= NURBS_ORACLE.ratio().value() * size.max(1.0)
}

/// The 9 x 9 grid over a box: `(u, v)` pairs.
fn grid(u: (f64, f64), v: (f64, f64)) -> Vec<(f64, f64)> {
    let at = |lo: f64, hi: f64, i: usize| lo + (hi - lo) * i as f64 / 8.0;
    (0..9)
        .flat_map(|i| (0..9).map(move |j| (at(u.0, u.1, i), at(v.0, v.1, j))))
        .collect()
}

/// A guess half a box away from `p`, kept inside `[lo, hi]`.
fn away(p: f64, lo: f64, hi: f64) -> f64 {
    let half = 0.5 * (hi - lo);
    if p + half <= hi { p + half } else { p - half }
}

/// Evaluates every grid point, inverts it from a guess half a box away, and checks the implicit
/// equation, the inversion and (when given) today's patch over the same box.
fn check(
    s: &Surface,
    patch: Option<&Surface>,
    u: (f64, f64),
    v: (f64, f64),
    size: f64,
    implicit: impl Fn(V) -> f64,
) {
    for (pu, pv) in grid(u, v) {
        let p = s.evaluate(pr(pu), pr(pv)).unwrap();
        let q = arr(p);
        let r = implicit(q);
        assert!(within(r, 0.0, size), "implicit {r} at ({pu}, {pv})");
        let guess = (pr(away(pu, u.0, u.1)), pr(away(pv, v.0, v.1)));
        let (iu, iv) = s.invert(p, guess).unwrap();
        let back = arr(s.evaluate(iu, iv).unwrap());
        assert!(
            dist(back, q) <= INVERT_POINT.length().value(),
            "invert ({pu}, {pv}) -> ({}, {})",
            iu.value(),
            iv.value()
        );
        if let Some(patch) = patch {
            // The patch's parameter is the angle only at its knots, so Newton starts from the angle.
            let (cu, cv) = patch.invert(p, (iu, iv)).unwrap();
            let on = arr(patch.evaluate(cu, cv).unwrap());
            assert!(
                dist(on, q) <= INVERT_POINT.length().value(),
                "({pu}, {pv}) is off today's patch"
            );
        }
    }
}

/// O1 (plane, cylinder, sphere): closed-form evaluation and inversion on a tilted, offset frame.
///
/// oracle: closed-form `(p - o).z = 0`, lateral distance `r`, `|p - o| = r`; closed-form Piegl and Tiller A7.1,
/// A8.1 (`cylinder_patch`, `sphere_patch`); reference truck-geometry 0.5 `Plane` and `Sphere`
#[test]
fn plane_cylinder_and_sphere_are_closed_form() {
    let a = axes();
    let f = frame(&a);
    let local = |p: V| {
        let d = sub(p, a.o);
        [dot(d, a.x), dot(d, a.y), dot(d, a.z)]
    };
    let world = |l: V| {
        let mut w = a.o;
        for (k, c) in w.iter_mut().enumerate() {
            *c += l[0] * a.x[k] + l[1] * a.y[k] + l[2] * a.z[k];
        }
        w
    };

    // Plane over [-2, 3] x [-1, 4].
    let (pu, pv) = ((-2.0, 3.0), (-1.0, 4.0));
    let plane = Surface::plane(&f, (len(pu.0), len(pu.1)), (len(pv.0), len(pv.1))).unwrap();
    assert!(matches!(plane.analytic(), Some(Analytic::Plane { .. })));
    check(&plane, None, pu, pv, 5.0, |q| local(q)[2]);
    let tp = Plane::new(
        Point3::new(a.o[0], a.o[1], a.o[2]),
        Point3::new(a.o[0] + a.x[0], a.o[1] + a.x[1], a.o[2] + a.x[2]),
        Point3::new(a.o[0] + a.y[0], a.o[1] + a.y[1], a.o[2] + a.y[2]),
    );
    for (u, v) in grid(pu, pv) {
        let got = arr(plane.evaluate(pr(u), pr(v)).unwrap());
        let want = tp.subs(u, v);
        for (k, w) in [want.x, want.y, want.z].into_iter().enumerate() {
            assert!(within(got[k], w, w.abs()), "plane vs truck at ({u}, {v})");
        }
    }

    // Cylinder of radius 2.5 over angles [0.3, 5.3] and heights [-1, 3].
    let (cu, cv, r) = ((0.3, 5.3), (-1.0, 3.0), 2.5);
    let cyl = Surface::cylinder(&f, len(r), (pr(cu.0), pr(cu.1)), (len(cv.0), len(cv.1))).unwrap();
    assert!(matches!(cyl.analytic(), Some(Analytic::Cylinder { .. })));
    let cpatch = cylinder_patch(&f, len(r), (pr(cu.0), pr(cu.1)), (len(cv.0), len(cv.1))).unwrap();
    check(&cyl, Some(&cpatch), cu, cv, 5.0, |q| {
        let l = local(q);
        l[0].hypot(l[1]) - r
    });

    // Sphere of radius 3 over longitudes [0.2, 5.0] and latitudes [-1.2, 1.3].
    let (su, sv, r) = ((0.2, 5.0), (-1.2, 1.3), 3.0);
    let sph = Surface::sphere(&f, len(r), (pr(su.0), pr(su.1)), (pr(sv.0), pr(sv.1))).unwrap();
    assert!(matches!(sph.analytic(), Some(Analytic::Sphere { .. })));
    let spatch = sphere_patch(&f, len(r), (pr(su.0), pr(su.1)), (pr(sv.0), pr(sv.1))).unwrap();
    check(&sph, Some(&spatch), su, sv, 6.0, |q| dist(q, a.o) - r);
    let ts = Sphere::new(Point3::new(0.0, 0.0, 0.0), r);
    for (lon, lat) in grid(su, sv) {
        let got = arr(sph.evaluate(pr(lon), pr(lat)).unwrap());
        let t = ts.subs(FRAC_PI_2 - lat, lon);
        let want = world([t.x, t.y, t.z]);
        for k in 0..3 {
            assert!(
                within(got[k], want[k], want[k].abs()),
                "sphere vs truck at ({lon}, {lat})"
            );
        }
    }
}

/// O2 (sphere): the poles are the rows `v = -+pi/2`, none on a box cut short of them, and a pole point
/// inverts to its row with the guess's `u`.
///
/// oracle: closed-form ISO 10303-42 `spherical_surface`: the pole is `o -+ r z` at latitude `-+pi/2`
#[test]
fn sphere_poles_are_known_rows() {
    let a = axes();
    let f = frame(&a);
    let r = 3.0;
    let full = Surface::sphere(
        &f,
        len(r),
        (pr(0.0), pr(TAU)),
        (pr(-FRAC_PI_2), pr(FRAC_PI_2)),
    )
    .unwrap();
    let poles = full.poles();
    assert_eq!(poles.len(), 2);
    let guess_u = 1.0;
    for (pole, (lat, sign)) in poles.iter().zip([(-FRAC_PI_2, -1.0), (FRAC_PI_2, 1.0)]) {
        assert_eq!(pole.axis, 1);
        assert_eq!(pole.value.value(), lat);
        let want: V = std::array::from_fn(|k| a.o[k] + sign * r * a.z[k]);
        assert!(dist(arr(pole.point), want) <= INVERT_POINT.length().value());
        let (u, v) = full
            .invert(pole.point, (pr(guess_u), pr(0.0)))
            .expect("a pole inverts Ok, not Error::Inversion");
        assert_eq!(v.value(), lat);
        assert_eq!(u.value(), guess_u);
    }

    let short = Surface::sphere(
        &f,
        len(r),
        (pr(0.0), pr(TAU)),
        (pr(-FRAC_PI_2 + 0.1), pr(FRAC_PI_2 - 0.1)),
    )
    .unwrap();
    assert!(short.poles().is_empty());
}

/// O1 (cone, torus): closed-form evaluation and inversion on a tilted, offset frame, the cone also with its
/// apex row in the box. Skipped until #2185 (written by #2180).
///
/// oracle: closed-form lateral distance `r + h tan a`, `(rho - R)^2 + z^2 = r^2`; closed-form Piegl and Tiller
/// A7.1, A8.1 (`cone_patch`, `apex_cone_patch`, `torus_patch`); reference truck-geometry 0.5 `Torus`
#[test]
#[ignore = "#2185: unskipped there (written by #2180)"]
fn cone_and_torus_are_closed_form() {
    let a = axes();
    let f = frame(&a);
    let local = |p: V| {
        let d = sub(p, a.o);
        [dot(d, a.x), dot(d, a.y), dot(d, a.z)]
    };
    let world = |l: V| {
        let mut w = a.o;
        for (k, c) in w.iter_mut().enumerate() {
            *c += l[0] * a.x[k] + l[1] * a.y[k] + l[2] * a.z[k];
        }
        w
    };

    // Cone of radius 1.2 at height 0, half angle 0.4, over angles [0.3, 5.3] and heights [-1, 3].
    let (nu, nv, r, ha) = ((0.3, 5.3), (-1.0, 3.0), 1.2, 0.4_f64);
    let cone = Surface::cone(
        &f,
        len(r),
        pr(ha),
        (pr(nu.0), pr(nu.1)),
        (len(nv.0), len(nv.1)),
    )
    .unwrap();
    assert!(matches!(cone.analytic(), Some(Analytic::Cone { .. })));
    let npatch = cone_patch(
        &f,
        len(r),
        pr(ha),
        (pr(nu.0), pr(nu.1)),
        (len(nv.0), len(nv.1)),
    )
    .unwrap();
    check(&cone, Some(&npatch), nu, nv, 5.0, |q| {
        let l = local(q);
        l[0].hypot(l[1]) - (r + l[2] * ha.tan())
    });

    // The apex cone: radius 0, so the row v = 0 is the apex, at the box's end.
    let av = (0.0, 3.0);
    let apex = Surface::cone(
        &f,
        len(0.0),
        pr(ha),
        (pr(nu.0), pr(nu.1)),
        (len(av.0), len(av.1)),
    )
    .unwrap();
    assert!(matches!(apex.analytic(), Some(Analytic::Cone { .. })));
    let apatch = apex_cone_patch(&f, pr(ha), (pr(nu.0), pr(nu.1)), (len(av.0), len(av.1))).unwrap();
    // The patch is off its own apex row for Newton, so the point set is compared off that row.
    check(&apex, None, nu, av, 5.0, |q| {
        let l = local(q);
        l[0].hypot(l[1]) - l[2] * ha.tan()
    });
    for (pu, pv) in grid(nu, av).into_iter().filter(|g| g.1 != 0.0) {
        let p = apex.evaluate(pr(pu), pr(pv)).unwrap();
        let (cu, cv) = apatch.invert(p, (pr(pu), pr(pv))).unwrap();
        let on = arr(apatch.evaluate(cu, cv).unwrap());
        assert!(
            dist(on, arr(p)) <= INVERT_POINT.length().value(),
            "({pu}, {pv}) is off today's apex patch"
        );
    }

    // Torus R = 4, r = 1.5 over angles [0.2, 5.0] and tube angles [-1.0, 4.5].
    let (tu, tv, big, small) = ((0.2, 5.0), (-1.0, 4.5), 4.0, 1.5);
    let tor = Surface::torus(
        &f,
        len(big),
        len(small),
        (pr(tu.0), pr(tu.1)),
        (pr(tv.0), pr(tv.1)),
    )
    .unwrap();
    assert!(matches!(tor.analytic(), Some(Analytic::Torus { .. })));
    let tpatch = torus_patch(
        &f,
        len(big),
        len(small),
        (pr(tu.0), pr(tu.1)),
        (pr(tv.0), pr(tv.1)),
    )
    .unwrap();
    check(&tor, Some(&tpatch), tu, tv, 6.0, |q| {
        let l = local(q);
        let rho = l[0].hypot(l[1]);
        (rho - big).powi(2) + l[2].powi(2) - small * small
    });
    let tt = Torus::new(Point3::new(0.0, 0.0, 0.0), big, small);
    for (u, v) in grid(tu, tv) {
        let got = arr(tor.evaluate(pr(u), pr(v)).unwrap());
        let t = tt.subs(u, v);
        let want = world([t.x, t.y, t.z]);
        for k in 0..3 {
            assert!(
                within(got[k], want[k], want[k].abs()),
                "torus vs truck at ({u}, {v})"
            );
        }
    }
}

/// O2 (cone): the apex is the row `v = 0` of a cone of radius 0 whose box ends there, none on a box that stops
/// short or on a cone with a radius, and the apex point inverts to its row with the guess's `u`.
///
/// oracle: closed-form ISO 10303-42 `conical_surface`: the radius `r + v tan a` is 0 at `v = -r / tan a`, which
/// is `v = 0` at radius 0 (the reader reframes a cone at its apex)
#[test]
#[ignore = "#2185: unskipped there (written by #2180)"]
fn poles_and_apex_are_known_rows() {
    let a = axes();
    let f = frame(&a);
    let (nu, guess_u) = ((pr(0.3), pr(5.3)), 1.0);
    // Below the apex the radius `v tan a` is positive only for a negative half angle.
    let cone = |r: f64, h: (f64, f64)| {
        let ha = pr(if h.1 <= 0.0 { -0.4 } else { 0.4 });
        Surface::cone(&f, len(r), ha, nu, (len(h.0), len(h.1))).unwrap()
    };

    // The apex at either end of the box.
    for h in [(0.0, 3.0), (-3.0, 0.0)] {
        let s = cone(0.0, h);
        let poles = s.poles();
        assert_eq!(poles.len(), 1, "box {h:?}");
        assert_eq!(poles[0].axis, 1);
        assert_eq!(poles[0].value.value(), 0.0);
        assert!(dist(arr(poles[0].point), a.o) <= INVERT_POINT.length().value());
        let (u, v) = s
            .invert(poles[0].point, (pr(guess_u), pr(h.0.abs().max(h.1.abs()))))
            .expect("the apex inverts Ok, not Error::Inversion");
        assert_eq!(v.value(), 0.0, "box {h:?}");
        assert_eq!(u.value(), guess_u, "box {h:?}");
    }

    // Short of the apex, or a cone with a radius at height 0: no row.
    assert!(cone(0.0, (0.1, 3.0)).poles().is_empty());
    assert!(cone(0.0, (-3.0, -0.1)).poles().is_empty());
    assert!(cone(1.2, (-1.0, 3.0)).poles().is_empty());
}
