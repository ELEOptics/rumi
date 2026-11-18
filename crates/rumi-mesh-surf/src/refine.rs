//! The insertion loop of a face (spec E4-05, algorithm step 6).

use crate::Params;
use crate::edges::EdgeCache;
use rumi_brep::query::{face_normal, surface_periods, wrap_period};
use rumi_brep::{Brep, FaceId};
use rumi_core::Error;
use rumi_core::units::{Param, Point3};
use spade::handles::FixedVertexHandle;
use spade::{
    ConstrainedDelaunayTriangulation, InsertionError, MIN_ALLOWED_VALUE, Point2,
    PositionInTriangulation, RefinementParameters, Triangulation,
};
use std::collections::HashSet;

pub(crate) type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

/// Inserts the uv point `(u, v)` into `cdt`. spade refuses a nonzero coordinate under `MIN_ALLOWED_VALUE`
/// (about 1.8e-43) as `TooSmall`; a pcurve along a domain edge evaluates to such a residue (1e-58) where the
/// exact coordinate is 0, so a coordinate that small is the exact 0, far under any tolerance.
pub(crate) fn insert_uv(
    cdt: &mut Cdt,
    u: f64,
    v: f64,
) -> Result<FixedVertexHandle, InsertionError> {
    let snap = |x: f64| if x.abs() < MIN_ALLOWED_VALUE { 0.0 } else { x };
    cdt.insert(Point2::new(snap(u), snap(v)))
}

/// The faces of `cdt` inside the constraints (outer faces and holes excluded: spade's odd winding), as the
/// three vertex indices of each, counter-clockwise in uv (spec E4-05, step 5).
pub(crate) fn kept(cdt: &mut Cdt) -> Vec<[usize; 3]> {
    let refined = cdt.refine(
        RefinementParameters::new()
            .exclude_outer_faces(true)
            .keep_constraint_edges()
            .with_max_additional_vertices(0),
    );
    // With no vertex allowed, refinement only classifies the faces; it reports itself incomplete by design.
    let excluded: HashSet<usize> = refined.excluded_faces.iter().map(|h| h.index()).collect();
    cdt.inner_faces()
        .filter(|tri| !excluded.contains(&tri.fix().index()))
        .map(|tri| tri.vertices().map(|v| v.fix().index()))
        .collect()
}

/// Inserts the uv centroid of every bad triangle of `face` until none is bad (spec E4-05, step 6). A
/// triangle is bad when its lifted centroid `G` (the mean of its corner nodes) is farther than the chord
/// from the surface point at its uv centroid, or its corner normals differ by more than the angle. A corner
/// whose normal cannot be evaluated (a pole or apex) is left out of the angle test, never the chord test.
///
/// `node_of` maps a CDT vertex index to its node in `cache`; a point inserted here gets a new node at the
/// surface point of its uv. A centroid on a constraint edge or a vertex is not inserted: a boundary is
/// never split here, because the neighbouring face shares it.
///
/// # Errors
/// `Error::Failed` when more than `params.max_points_per_face` points are inserted (the kill signal of plan
/// #1077), when a bad triangle cannot be split, or when a surface or the CDT fails.
pub(crate) fn refine(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    node_of: &mut Vec<usize>,
    cache: &mut EdgeCache<'_>,
    params: &Params,
) -> Result<(), Error> {
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf face",
        detail: format!("face {}: {detail}", face.index()),
    };
    let f = brep.face(face);
    let surface = brep.surface(f.surface);
    let ((u0, u1), (v0, v1)) = surface.domains();
    // The CDT's uv is unwrapped in a closed direction; the surface is evaluated at the wrapped uv.
    let periods = surface_periods(brep, f, "mesh-surf face")?;
    let wrap = |c: [f64; 2]| wrap_period(periods, [Param::new(c[0]), Param::new(c[1])], [u0, v0]);
    // A triangle with a uv edge below this is not split: it is a sliver or a degenerate corner.
    let min_edge = rumi_core::tolerance::KNOT_ROUND_OFF.param().value()
        * (u1.value() - u0.value()).max(v1.value() - v0.value());
    let (chord, angle) = (params.chord.length().value(), params.angle.radians());
    let mut inserted = 0usize;
    loop {
        let tris = kept(cdt);
        let live: HashSet<[usize; 3]> = tris.iter().map(|t| sorted(*t)).collect();
        let mut bad: Vec<[f64; 2]> = Vec::new();
        for t in &tris {
            let uv = t.map(|i| {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            });
            let c = [
                (uv[0][0] + uv[1][0] + uv[2][0]) / 3.0,
                (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0,
            ];
            let w = wrap(c);
            let s = surface
                .evaluate(w[0], w[1])
                .map_err(|e| fail(format!("surface: {e}")))?;
            let pos = cache.positions();
            let g = |k: usize| t.iter().map(|&i| xyz(pos[node_of[i]])[k]).sum::<f64>() / 3.0;
            let miss = (0..3)
                .map(|k| (xyz(s)[k] - g(k)).powi(2))
                .sum::<f64>()
                .sqrt();
            if miss > chord || normals_differ(brep, face, &uv.map(wrap), angle) {
                bad.push(c);
                let short = (0..3).any(|k| {
                    let (p, q) = (uv[k], uv[(k + 1) % 3]);
                    (p[0] - q[0]).hypot(p[1] - q[1]) < min_edge
                });
                if short {
                    return Err(fail(format!(
                        "a triangle at uv ({}, {}) misses the chord or angle but is too small to split; \
                         over its insertion budget of {}",
                        c[0], c[1], params.max_points_per_face
                    )));
                }
            }
        }
        if bad.is_empty() {
            return Ok(());
        }
        let before = inserted;
        for c in bad {
            let at = Point2::new(c[0], c[1]);
            if !in_live_face(cdt, at, &live) {
                continue;
            }
            let w = wrap(c);
            let s = surface
                .evaluate(w[0], w[1])
                .map_err(|e| fail(format!("surface: {e}")))?;
            let v = insert_uv(cdt, c[0], c[1]).map_err(|e| fail(format!("insert: {e}")))?;
            if v.index() != node_of.len() {
                return Err(fail("a new vertex has an unexpected index".to_string()));
            }
            node_of.push(cache.add_node(s));
            inserted += 1;
            if inserted > params.max_points_per_face {
                return Err(fail(format!(
                    "over its insertion budget of {}",
                    params.max_points_per_face
                )));
            }
        }
        if inserted == before {
            return Err(fail(format!(
                "no bad triangle can be split; over its insertion budget of {}",
                params.max_points_per_face
            )));
        }
    }
}

/// True when `at` is inside a face of `cdt` (not on an edge, a constraint included, or a vertex) that is one of
/// `live`, the kept triangles as sorted vertex indices. An earlier insertion may have re-cut a triangle, or
/// the point may fall into an excluded face; either way it is not inserted.
fn in_live_face(cdt: &Cdt, at: Point2<f64>, live: &HashSet<[usize; 3]>) -> bool {
    let PositionInTriangulation::OnFace(h) = cdt.locate(at) else {
        return false;
    };
    live.contains(&sorted(cdt.face(h).vertices().map(|v| v.fix().index())))
}

fn sorted(mut t: [usize; 3]) -> [usize; 3] {
    t.sort_unstable();
    t
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// True when two of the face's unit normals at the corners `uv` differ by more than `angle` radians.
/// A corner whose normal cannot be evaluated (a pole) is left out; the remaining pairs are compared.
fn normals_differ(brep: &Brep, face: FaceId, uv: &[[Param; 2]; 3], angle: f64) -> bool {
    let n: Vec<[f64; 3]> = uv
        .iter()
        .filter_map(|p| face_normal(brep, face, p[0], p[1]).ok())
        .map(|v| [v.x.value(), v.y.value(), v.z.value()])
        .collect();
    (0..n.len()).any(|i| {
        (i + 1..n.len()).any(|j| {
            let (a, b) = (n[i], n[j]);
            let cross = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let sin = cross.iter().map(|x| x * x).sum::<f64>().sqrt();
            let cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            sin.atan2(cos) > angle
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput, VertexId};
    use rumi_core::tolerance::{DistTol, MESH_ANGLE};
    use rumi_core::units::{Length, Param, Point2 as P2, Point3, Vector3};
    use rumi_nurbs::{Curve2D, Curve3D, Frame, circle_arc_3d, sphere_patch};

    /// oracle: spec spade 2.15.1, `InsertionError::TooSmall`: a nonzero coordinate under `MIN_ALLOWED_VALUE`.
    /// A refinement point goes in through the same snap as a boundary sample (`face::tests`).
    #[test]
    fn a_refinement_point_under_spade_minimum_inserts() {
        let mut cdt = Cdt::new();
        let h = insert_uv(&mut cdt, 1.2920420609627106, 1.1916896226341108e-58).unwrap();
        assert_eq!(cdt.vertex(h).position().y, 0.0);
    }

    const R: f64 = 10.0;
    const LON: (f64, f64) = (0.0, std::f64::consts::FRAC_PI_2);
    const LAT: (f64, f64) = (0.1, 0.9);

    fn vec3(x: f64, y: f64, z: f64) -> Vector3 {
        Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// An edge of the patch on the sphere r 10 about the origin: the parallel at latitude `lat` over
    /// `LON`, or the meridian at longitude `lon` over `LAT`. Its domain is in radians, as the surface's.
    enum Side {
        Parallel(f64),
        Meridian(f64),
    }

    fn arc(side: Side) -> Curve3D {
        match side {
            Side::Parallel(lat) => {
                let f = Frame {
                    origin: pt(0., 0., R * lat.sin()),
                    x_axis: vec3(1., 0., 0.),
                    z_axis: vec3(0., 0., 1.),
                };
                let r = Length::new(R * lat.cos());
                circle_arc_3d(&f, r, Param::new(LON.0), Param::new(LON.1)).unwrap()
            }
            Side::Meridian(lon) => {
                // x along the meridian's foot, y = +Z, so the frame angle is the latitude.
                let f = Frame {
                    origin: pt(0., 0., 0.),
                    x_axis: vec3(lon.cos(), lon.sin(), 0.),
                    z_axis: vec3(lon.sin(), -lon.cos(), 0.),
                };
                circle_arc_3d(&f, Length::new(R), Param::new(LAT.0), Param::new(LAT.1)).unwrap()
            }
        }
    }

    fn on_sphere(lon: f64, lat: f64) -> Point3 {
        pt(
            R * lat.cos() * lon.cos(),
            R * lat.cos() * lon.sin(),
            R * lat.sin(),
        )
    }

    /// The sphere patch `LON` x `LAT` of radius 10 (clear of the pole) as one face, and its four corners.
    fn octant(reversed: bool) -> (Brep, FaceId, Vec<VertexId>) {
        let mut b = BrepBuilder::new(NoChecker);
        let frame = Frame {
            origin: pt(0., 0., 0.),
            x_axis: vec3(1., 0., 0.),
            z_axis: vec3(0., 0., 1.),
        };
        let patch = sphere_patch(
            &frame,
            Length::new(R),
            (Param::new(LON.0), Param::new(LON.1)),
            (Param::new(LAT.0), Param::new(LAT.1)),
        )
        .unwrap();
        let s = b.add_surface(patch);
        let corners = [
            (LON.0, LAT.0),
            (LON.1, LAT.0),
            (LON.1, LAT.1),
            (LON.0, LAT.1),
        ];
        let vs: Vec<VertexId> = corners
            .iter()
            .map(|&(lo, la)| b.add_vertex(on_sphere(lo, la)))
            .collect();
        let knots: Vec<Param> = [0., 0., 1., 1.].map(Param::new).to_vec();
        let uv = |(lo, la): (f64, f64)| P2 {
            x: Length::new(lo),
            y: Length::new(la),
        };
        // Each edge runs with its parameter increasing; the last two are travelled against it.
        let edges = [
            (arc(Side::Parallel(LAT.0)), 0, 1, false),
            (arc(Side::Meridian(LON.1)), 1, 2, false),
            (arc(Side::Parallel(LAT.1)), 3, 2, true),
            (arc(Side::Meridian(LON.0)), 0, 3, true),
        ];
        let mut trims = Vec::new();
        for (curve, i, j, rev) in edges {
            let dom = curve.domain();
            let c3 = b.add_curve3d(curve);
            // The pcurve runs in the travel direction.
            let (a, z) = if rev { (j, i) } else { (i, j) };
            let pc =
                Curve2D::new(1, knots.clone(), vec![uv(corners[a]), uv(corners[z])], None).unwrap();
            let c2 = b.add_curve2d(pc);
            let e = b.add_edge(c3, dom, [vs[i], vs[j]]);
            trims.push(b.add_trim(TrimInput {
                edge: Some(e),
                vertices: if rev { [vs[j], vs[i]] } else { [vs[i], vs[j]] },
                reversed: rev,
                kind: None,
                curve: c2,
                domain: (Param::new(0.0), Param::new(1.0)),
            }));
        }
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(s, reversed, vec![l], None);
        (b.build().unwrap(), f, vs)
    }

    fn params(chord: f64, budget: usize) -> Params {
        Params {
            chord: DistTol::new(Length::new(chord)),
            angle: MESH_ANGLE,
            max_points_per_face: budget,
        }
    }

    #[test]
    fn a_sphere_octant_patch_meets_the_chord_at_every_centroid() {
        // oracle: closed form. A flat triangle with its three corners on the sphere r 10 has its centroid
        // G inside the sphere, and the gap R - |G| is the sag; the loop bounds the distance |S(c) - G|,
        // which is at least that gap.
        let chord = 0.05;
        let (brep, f, vs) = octant(false);
        let p = params(chord, 100_000);
        let mut cache = EdgeCache::new(&brep, vs, &p);
        let tris = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap();
        let pos = cache.positions();
        assert!(pos.len() > 20, "{} nodes: nothing was inserted", pos.len());
        for t in &tris {
            let c = |k: usize| {
                t.iter()
                    .map(|&i| [pos[i].x, pos[i].y, pos[i].z][k].value())
                    .sum::<f64>()
                    / 3.0
            };
            let g = [c(0), c(1), c(2)];
            let sag = R - g.iter().map(|x| x * x).sum::<f64>().sqrt();
            assert!(sag <= chord, "sag {sag} at {g:?}");
        }
    }

    #[test]
    fn a_corner_whose_normal_fails_is_skipped_and_the_other_pairs_compared() {
        // oracle: closed-form the sphere normal is radial, so the corners at longitudes 0 and pi/2 on one
        // parallel differ by pi/2. The third corner is outside the surface domain, so its normal fails.
        let (brep, f, _) = octant(false);
        let q = |u: f64, v: f64| [Param::new(u), Param::new(v)];
        let uv = [q(LON.0, 0.5), q(LON.1, 0.5), q(0.5, 2.0)];
        assert!(normals_differ(&brep, f, &uv, MESH_ANGLE.radians()));
        let same = [q(0.5, 0.5), q(0.5, 0.5), q(0.5, 2.0)];
        assert!(!normals_differ(&brep, f, &same, MESH_ANGLE.radians()));
    }

    #[test]
    fn a_point_on_a_constraint_edge_or_outside_the_kept_faces_is_not_inserted() {
        // A constrained unit square: the midpoint of its bottom side is on a constraint edge.
        let mut cdt = Cdt::new();
        let h: Vec<_> = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
            .iter()
            .map(|p| cdt.insert(Point2::new(p[0], p[1])).unwrap())
            .collect();
        for k in 0..4 {
            cdt.add_constraint(h[k], h[(k + 1) % 4]);
        }
        let live: HashSet<[usize; 3]> = kept(&mut cdt).into_iter().map(sorted).collect();
        assert_eq!(live.len(), 2);
        assert!(!in_live_face(&cdt, Point2::new(0.5, 0.0), &live));
        assert!(in_live_face(&cdt, Point2::new(0.8, 0.3), &live));
        assert!(!in_live_face(&cdt, Point2::new(0.8, 0.3), &HashSet::new()));
    }

    #[test]
    fn a_face_over_its_budget_is_failed_naming_it() {
        let (brep, f, vs) = octant(false);
        let p = params(0.05, 1);
        let mut cache = EdgeCache::new(&brep, vs, &p);
        let err = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap_err();
        assert!(
            matches!(&err, Error::Failed { what: "mesh-surf face", detail }
                if detail.contains(&format!("face {}", f.index()))
                    && detail.contains("insertion budget of 1")),
            "{err:?}"
        );
    }
}
