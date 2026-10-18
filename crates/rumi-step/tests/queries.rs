//! Plan #965 O3: the E3-05 geometric queries on the fixtures match their closed forms.
//!
//! oracle: closed-form `fixtures/step/bar.geo` (a 10 x 10 x 100 mm box at the origin), `sphere.py` (R = 10 mm about
//! the origin) and `triplet.py` (lens 1's seat circle: radius 11 mm about Z at z = -0.091 + sag(60, 11))
//!
//! The four queries below `bbox` are not built yet (#972, #973). `point_on_face`, `closest_point`, `face_normal` and
//! `edge_tangent` here are local stand-ins with the signatures of spec E3-05; #974 deletes them and calls
//! `rumi_brep::query` so the test unskips against the real functions.

use std::path::PathBuf;

use rumi_brep::{Brep, EdgeId, FaceId, query};
use rumi_core::Error;
use rumi_core::tolerance::{IMPORT_BOOLEAN, ORACLE_BBOX};
use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_validate::BrepChecks;

/// Spec E3-05 `ClosestPoint`.
#[allow(dead_code)]
struct ClosestPoint {
    point: Point3,
    uv: (Param, Param),
    distance: Length,
    on_edge: Option<(EdgeId, Param)>,
}

fn point_on_face(_: &Brep, _: FaceId, _: Point3) -> Result<bool, Error> {
    unimplemented!("#972: query::point_on_face")
}

fn closest_point(_: &Brep, _: FaceId, _: Point3) -> Result<ClosestPoint, Error> {
    unimplemented!("#973: query::closest_point")
}

fn face_normal(_: &Brep, _: FaceId, _: Param, _: Param) -> Result<Vector3, Error> {
    unimplemented!("#973: query::face_normal")
}

fn edge_tangent(_: &Brep, _: EdgeId, _: Param) -> Result<Vector3, Error> {
    unimplemented!("#973: query::edge_tangent")
}

fn read(stem: &str) -> rumi_step::StepModel {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn vec3(v: Vector3) -> [f64; 3] {
    [v.x.value(), v.y.value(), v.z.value()]
}

fn faces(brep: &Brep) -> Vec<FaceId> {
    brep.solid_ids()
        .flat_map(|s| brep.solid(s).shells.clone())
        .flat_map(|sh| brep.shell(sh).faces.clone())
        .collect()
}

fn edges(brep: &Brep) -> Vec<EdgeId> {
    faces(brep)
        .into_iter()
        .flat_map(|f| brep.face(f).loops.clone())
        .flat_map(|l| brep.loop_(l).trims.clone())
        .filter_map(|t| brep.trim(t).edge)
        .collect()
}

#[test]
#[ignore = "#974: red until #972 and #973 build the queries"]
fn queries_match_the_fixture_geometry() {
    let tol = ORACLE_BBOX.length().value();

    // Sphere: the closest point is radial, and so is the outward normal there.
    let model = read("sphere");
    let brep = &model.solids[0].brep;
    let face = faces(brep)[0];
    let q = [20.0, 5.0, 3.0];
    let len = q.iter().map(|c| c * c).sum::<f64>().sqrt();
    let radial = q.map(|c| c / len);
    let cp = closest_point(brep, face, pt(q[0], q[1], q[2])).unwrap();
    let got = xyz(cp.point);
    let want = radial.map(|c| 10.0 * c);
    println!("sphere closest point {got:?}, closed form {want:?}");
    for a in 0..3 {
        assert!((got[a] - want[a]).abs() <= tol, "{got:?} vs {want:?}");
    }
    assert!((cp.distance.value() - (len - 10.0)).abs() <= tol);
    let n = vec3(face_normal(brep, face, cp.uv.0, cp.uv.1).unwrap());
    println!("sphere normal {n:?}, closed form {radial:?}");
    for a in 0..3 {
        assert!((n[a] - radial[a]).abs() <= tol, "{n:?} vs {radial:?}");
    }

    // Sphere box: +-10 on every axis.
    let solid = brep.solid_ids().next().unwrap();
    let (lo, hi) = query::bbox(brep, solid).unwrap();
    println!("sphere box {:?} {:?}, closed form +-10", xyz(lo), xyz(hi));
    for a in 0..3 {
        assert!((xyz(lo)[a] + 10.0).abs() <= tol && (xyz(hi)[a] - 10.0).abs() <= tol);
    }

    // Bar: the centre of the z = 100 face is on it; 1 mm off it is not.
    let model = read("bar");
    let brep = &model.solids[0].brep;
    let top = faces(brep)
        .into_iter()
        .find(|f| {
            let s = brep.surface(brep.face(*f).surface);
            let ((u0, _), (v0, _)) = s.domains();
            (s.evaluate(u0, v0).unwrap().z.value() - 100.0).abs() <= tol
        })
        .expect("a face in the plane z = 100");
    let on = point_on_face(brep, top, pt(5.0, 5.0, 100.0)).unwrap();
    let off = point_on_face(brep, top, pt(5.0, 5.0, 101.0)).unwrap();
    println!(
        "bar top face: centre on = {on} (closed form true), 1 mm off = {off} (closed form false)"
    );
    assert!(on && !off);

    // Bar box: 0..10, 0..10, 0..100.
    let solid = brep.solid_ids().next().unwrap();
    let (lo, hi) = query::bbox(brep, solid).unwrap();
    println!(
        "bar box {:?} {:?}, closed form 0..10, 0..10, 0..100",
        xyz(lo),
        xyz(hi)
    );
    for (a, top) in [10.0, 10.0, 100.0].into_iter().enumerate() {
        assert!(xyz(lo)[a].abs() <= tol && (xyz(hi)[a] - top).abs() <= tol);
    }

    // Triplet: lens 1's seat circle, radius 11 about Z at z = -0.091 + sag(60, 11). Its tangent is
    // (-y, x, 0) / r, up to the edge's direction.
    let model = read("triplet");
    let seat_r = 11.0_f64;
    let seat_z = -0.091 + (60.0 - (60.0_f64.powi(2) - seat_r.powi(2)).sqrt());
    let mut checked = 0;
    for s in &model.solids {
        let brep = &s.brep;
        for e in edges(brep) {
            let edge = brep.edge(e);
            let curve = brep.curve3d(edge.curve);
            let (t0, t1) = edge.domain;
            let start = xyz(curve.evaluate(t0).unwrap());
            if (start[0].hypot(start[1]) - seat_r).abs() > tol || (start[2] - seat_z).abs() > tol {
                continue;
            }
            for k in 1..4 {
                let t = Param::new(t0.value() + (t1.value() - t0.value()) * f64::from(k) / 4.0);
                let p = xyz(curve.evaluate(t).unwrap());
                let want = [-p[1] / seat_r, p[0] / seat_r, 0.0];
                let got = vec3(edge_tangent(brep, e, t).unwrap());
                let sign = if got[0] * want[0] + got[1] * want[1] >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                println!("seat tangent {got:?}, closed form +-{want:?}");
                for a in 0..3 {
                    assert!(
                        (got[a] - sign * want[a]).abs() <= tol,
                        "{got:?} vs {want:?}"
                    );
                }
            }
            checked += 1;
        }
    }
    assert!(checked > 0, "no edge on the seat circle");
}
