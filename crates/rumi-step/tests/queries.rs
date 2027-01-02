//! Plan #965 O3: the E3-05 geometric queries on the fixtures match their closed forms.
//!
//! oracle: closed-form `fixtures/step/bar.geo` (a 10 x 10 x 100 mm box at the origin), `sphere.py` (R = 10 mm about
//! the origin) and `triplet.py` (lens 1's seat circle: radius 11 mm about Z at z = -0.091 + sag(60, 11))

use std::path::PathBuf;

use rumi_brep::query::{closest_point, edge_tangent, face_normal, point_on_face};
use rumi_brep::{Brep, EdgeId, FaceId, query};
use rumi_core::tolerance::{BREP_DEFAULT, COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE, ORACLE_BBOX};
use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_validate::BrepChecks;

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

/// Plan #1208 O1. oracle: property (the trim's pcurve point is a point of the face, so the nearest point is no
/// farther than the trim's own surface point) and closed-form (the surface at the returned `uv`).
#[test]
fn closest_point_on_every_cooke_edge_is_on_its_face() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/Cooke Triplet Barrel Demo.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model = rumi_step::read(&bytes, IMPORT_COOKE, BrepChecks).unwrap();
    let tol = BREP_DEFAULT.length().value();
    let mut worst = 0.0_f64;
    let mut failures = Vec::new();
    for (si, solid) in model.solids.iter().enumerate() {
        let brep = &solid.brep;
        for (fi, f) in faces(brep).into_iter().enumerate() {
            let surface = brep.surface(brep.face(f).surface);
            for l in brep.face(f).loops.clone() {
                for (ei, tr) in brep.loop_(l).trims.clone().into_iter().enumerate() {
                    let trim = brep.trim(tr);
                    let Some(eid) = trim.edge else { continue };
                    let edge = brep.edge(eid);
                    let curve = brep.curve3d(edge.curve);
                    let (a, z) = (edge.domain.0.value(), edge.domain.1.value());
                    let (ta, tz) = (trim.domain.0.value(), trim.domain.1.value());
                    for i in 0..9 {
                        let s = if i == 8 { 0.999 } else { f64::from(i) / 8.0 };
                        let c = xyz(curve.evaluate(Param::new(a + (z - a) * s)).unwrap());
                        let q = pt(c[0], c[1], c[2]);
                        let tp = if trim.reversed {
                            tz - s * (tz - ta)
                        } else {
                            ta + s * (tz - ta)
                        };
                        let uv = brep.curve2d(trim.curve).evaluate(Param::new(tp)).unwrap();
                        let own = surface
                            .evaluate(Param::new(uv.x.value()), Param::new(uv.y.value()))
                            .map_or(f64::INFINITY, |p| {
                                let p = xyz(p);
                                (0..3).map(|k| (p[k] - c[k]).powi(2)).sum::<f64>().sqrt()
                            });
                        let cp = closest_point(brep, f, q).unwrap();
                        let sp = xyz(surface.evaluate(cp.uv.0, cp.uv.1).unwrap());
                        let got = xyz(cp.point);
                        let dist = (0..3).map(|k| (got[k] - c[k]).powi(2)).sum::<f64>().sqrt();
                        let off = (0..3).map(|k| (sp[k] - got[k]).powi(2)).sum::<f64>().sqrt();
                        worst = worst.max(cp.distance.value() - own);
                        let ok = off <= tol
                            && (cp.distance.value() - dist).abs() <= tol
                            && cp.distance.value() <= own + tol;
                        if !ok {
                            failures.push(format!(
                                "solid {si} face {fi} edge {ei} s {s}: point-vs-S(uv) {off:.3e}, distance {:.3e} vs {dist:.3e}, trim gap {own:.3e}",
                                cp.distance.value()
                            ));
                        }
                    }
                }
            }
        }
    }
    println!("worst distance over the trim's own gap: {worst:.3e} mm");
    assert!(
        failures.is_empty(),
        "{} failures, first: {:?}",
        failures.len(),
        failures
            .iter()
            .filter(|f| f.contains("e-2"))
            .take(3)
            .collect::<Vec<_>>()
    );
}

/// Given the flat end of a cylinder of 5 mm radius (`band.step`); when the middle of it is asked for; then it is on that face.
///
/// oracle: closed-form the cylinder's axis is Z, and the end meets it at z = 0.05
#[test]
fn the_middle_of_a_cylinders_end_is_on_it() {
    let model = read("band");
    let brep = &model.solids[0].brep;
    let end = faces(brep)[1];
    let middle = pt(0.0, 0.0, 0.05);
    let near = closest_point(brep, end, middle).unwrap().distance.value();
    assert!(near <= ORACLE_BBOX.length().value(), "{near} mm off");
    assert!(point_on_face(brep, end, middle).unwrap());
}

/// Given the faces with a loop that ends at another `v` than it starts at; when points along that `v` are asked for; then each is on
/// the face where the points a little above and below it are.
///
/// oracle: property a face holds the points between two of its points this close
#[test]
fn a_point_level_with_the_gap_of_a_loop_is_on_its_face() {
    let step = COINCIDENT.length().value();
    let mut wrong = Vec::new();
    let mut asked = 0;
    for stem in [
        "apex",
        "band",
        "band_skew",
        "boss",
        "cut_hole",
        "ring",
        "triplet",
    ] {
        for (k, solid) in read(stem).solids.iter().enumerate() {
            let brep = &solid.brep;
            for f in faces(brep) {
                let face = brep.face(f);
                let surface = brep.surface(face.surface);
                let on = |u: f64, v: f64| {
                    let at = surface.evaluate(Param::new(u), Param::new(v));
                    at.is_ok_and(|at| point_on_face(brep, f, at).unwrap())
                };
                for &l in &face.loops {
                    if query::turns(brep, l).unwrap() != [0, 0] {
                        continue;
                    }
                    let mut path = Vec::new();
                    for &t in &brep.loop_(l).trims {
                        let t = brep.trim(t);
                        let (a, z) = (t.domain.0.value(), t.domain.1.value());
                        for i in 0..=16 {
                            let at = Param::new(a + (z - a) * f64::from(i) / 16.0);
                            let q = brep.curve2d(t.curve).evaluate(at).unwrap();
                            path.push([q.x.value(), q.y.value()]);
                        }
                    }
                    let (first, last) = (path[0], path[path.len() - 1]);
                    if first[1] == last[1] {
                        continue;
                    }
                    let v = first[1].min(last[1]);
                    let lo = path.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min);
                    let hi = path.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max);
                    let level: Vec<f64> = (1..20)
                        .map(|i| lo + (hi - lo) * f64::from(i) / 20.0)
                        .filter(|&u| on(u, v - step) && on(u, v + step))
                        .collect();
                    asked += level.len();
                    let off = level.iter().filter(|&&u| !on(u, v)).count();
                    if off > 0 {
                        wrong.push(format!("{stem} {k} face {}: {off} of 19", f.index()));
                    }
                }
            }
        }
    }
    assert!(asked > 0, "no loop has a gap, so nothing was asked");
    assert!(wrong.is_empty(), "{} faces: {wrong:#?}", wrong.len());
}
