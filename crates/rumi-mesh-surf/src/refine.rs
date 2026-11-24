//! The insertion loop of a face (spec E4-05, algorithm step 6).

use crate::Params;
use crate::edges::EdgeCache;
use rumi_brep::query::{face_normal, surface_periods, wrap_period};
use rumi_brep::{Brep, FaceId};
use rumi_core::Error;
use rumi_core::units::{Param, Point3};
use spade::handles::FixedVertexHandle;
use spade::{
    AngleLimit, ConstrainedDelaunayTriangulation, InsertionError, MIN_ALLOWED_VALUE, Point2,
    PositionInTriangulation, RefinementParameters, Triangulation,
};
use std::collections::HashSet;

pub(crate) type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

/// The per-face scale of step 4: the CDT runs in `(su * u, sv * v)`, so a stretched patch is triangulated near
/// its 3D shape. `to_cdt` maps a surface uv to the CDT's coordinates and `to_uv` maps a CDT position back; every
/// read of a CDT position as a uv, and every insertion of a uv, goes through them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UvScale {
    su: f64,
    sv: f64,
}

impl UvScale {
    /// No scaling: the CDT coordinates are the uv.
    pub(crate) fn identity() -> Self {
        Self { su: 1.0, sv: 1.0 }
    }

    /// The scale of `face`: the mean `|S_u|` and `|S_v|` (mm per unit of u and of v) over a 3x3 grid of the
    /// unwrapped uv box `(lo, hi)`, which is the outer ring's, clamped to the surface domain.
    ///
    /// # Errors
    /// `Error::Failed` when a mean is zero or not finite, or the surface cannot be evaluated.
    pub(crate) fn of_face(
        brep: &Brep,
        face: FaceId,
        (lo, hi): ([f64; 2], [f64; 2]),
    ) -> Result<Self, Error> {
        let fail = |detail: String| Error::Failed {
            what: "mesh-surf face",
            detail: format!("face {}: {detail}", face.index()),
        };
        let f = brep.face(face);
        let surface = brep.surface(f.surface);
        let ((u0, u1), (v0, v1)) = surface.domains();
        let periods = surface_periods(brep, f, "mesh-surf face")?;
        let (mut su, mut sv) = (0.0, 0.0);
        for i in 0..3 {
            for j in 0..3 {
                let at = |k: usize, n: usize| lo[k] + (hi[k] - lo[k]) * n as f64 / 2.0;
                let w = wrap_period(
                    periods,
                    [Param::new(at(0, i)), Param::new(at(1, j))],
                    [u0, v0],
                );
                // An open direction is clamped to the domain, as the boundary uv is.
                let w = [
                    Param::new(w[0].value().clamp(u0.value(), u1.value())),
                    Param::new(w[1].value().clamp(v0.value(), v1.value())),
                ];
                let d = surface
                    .partials(w[0], w[1], 1)
                    .map_err(|e| fail(format!("surface: {e}")))?;
                let norm = |v: &rumi_core::units::Vector3| {
                    (v.x.value().powi(2) + v.y.value().powi(2) + v.z.value().powi(2)).sqrt()
                };
                su += norm(&d[1]) / 9.0;
                sv += norm(&d[2]) / 9.0;
            }
        }
        if !(su.is_finite() && sv.is_finite() && su > 0.0 && sv > 0.0) {
            return Err(fail(format!(
                "the surface's mean |S_u| {su} and |S_v| {sv} over the outer ring's box are not positive"
            )));
        }
        Ok(Self { su, sv })
    }

    /// The CDT coordinates of the surface uv `uv`.
    pub(crate) fn to_cdt(self, uv: [f64; 2]) -> [f64; 2] {
        [uv[0] * self.su, uv[1] * self.sv]
    }

    /// The surface uv of the CDT position `p`.
    pub(crate) fn to_uv(self, p: Point2<f64>) -> [f64; 2] {
        [p.x / self.su, p.y / self.sv]
    }
}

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

/// The plane a face's CDT lives in, for steps 5 and 6: how a CDT point is read as a uv, how a triangle's chord is
/// read, and how a CDT vertex is lifted to a node. [`UvScale`] is the uv plane (step 4's scaled `(u, v)`); a
/// face with a pole runs in a projected chart (`chart.rs`).
pub(crate) trait Plane {
    /// The (unwrapped) uv of CDT vertex `i`, for the normals at a triangle's corners.
    fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2];

    /// The CDT position of the centroid of triangle `t`, whose corners' uv are `uv`.
    fn centroid(&self, cdt: &Cdt, t: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2];

    /// The chord read of triangle `t` (spec E4-05, step 6, "Chord read"): the distance from `g`, the mean of
    /// its lifted corners, to the surface. A uv face reads the surface at the uv centroid of `uv`, a chart face
    /// the surface point nearest `g`.
    ///
    /// # Errors
    /// `Error::Failed` when the surface cannot be evaluated.
    fn miss(
        &self,
        brep: &Brep,
        face: FaceId,
        uv: &[[f64; 2]; 3],
        g: [f64; 3],
    ) -> Result<f64, Error>;

    /// True when triangle `t` is too small to split: an edge below `min_edge` in uv (a chart face: below
    /// `COINCIDENT` in mm).
    fn tiny(&self, cdt: &Cdt, t: [usize; 3], min_edge: f64) -> bool;

    /// Lifts every CDT vertex from `node_of.len()` on to a new node, in vertex order, pushing it on `node_of`.
    ///
    /// # Errors
    /// `Error::Failed` when a lift misses or the surface cannot be evaluated.
    fn lift_new(
        &mut self,
        brep: &Brep,
        face: FaceId,
        cdt: &Cdt,
        node_of: &mut Vec<usize>,
        cache: &mut EdgeCache<'_>,
    ) -> Result<(), Error>;
}

impl<P: Plane + ?Sized> Plane for &mut P {
    fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
        (**self).corner_uv(cdt, i)
    }
    fn centroid(&self, cdt: &Cdt, t: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
        (**self).centroid(cdt, t, uv)
    }
    fn miss(
        &self,
        brep: &Brep,
        face: FaceId,
        uv: &[[f64; 2]; 3],
        g: [f64; 3],
    ) -> Result<f64, Error> {
        (**self).miss(brep, face, uv, g)
    }
    fn tiny(&self, cdt: &Cdt, t: [usize; 3], min_edge: f64) -> bool {
        (**self).tiny(cdt, t, min_edge)
    }
    fn lift_new(
        &mut self,
        brep: &Brep,
        face: FaceId,
        cdt: &Cdt,
        node_of: &mut Vec<usize>,
        cache: &mut EdgeCache<'_>,
    ) -> Result<(), Error> {
        (**self).lift_new(brep, face, cdt, node_of, cache)
    }
}

impl Plane for UvScale {
    fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
        self.to_uv(cdt.vertex(FixedVertexHandle::from_index(i)).position())
    }

    fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
        self.to_cdt([
            (uv[0][0] + uv[1][0] + uv[2][0]) / 3.0,
            (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0,
        ])
    }

    fn miss(
        &self,
        brep: &Brep,
        face: FaceId,
        uv: &[[f64; 2]; 3],
        g: [f64; 3],
    ) -> Result<f64, Error> {
        let fail = |detail: String| Error::Failed {
            what: "mesh-surf face",
            detail: format!("face {}: {detail}", face.index()),
        };
        let f = brep.face(face);
        let surface = brep.surface(f.surface);
        let ((u0, _), (v0, _)) = surface.domains();
        let periods = surface_periods(brep, f, "mesh-surf face")?;
        let c = [
            (uv[0][0] + uv[1][0] + uv[2][0]) / 3.0,
            (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0,
        ];
        let w = wrap_period(periods, [Param::new(c[0]), Param::new(c[1])], [u0, v0]);
        let s = surface
            .evaluate(w[0], w[1])
            .map_err(|e| fail(format!("surface: {e}")))?;
        Ok((0..3)
            .map(|k| (xyz(s)[k] - g[k]).powi(2))
            .sum::<f64>()
            .sqrt())
    }

    fn tiny(&self, cdt: &Cdt, t: [usize; 3], min_edge: f64) -> bool {
        let uv = t.map(|i| self.corner_uv(cdt, i));
        (0..3).any(|k| {
            let (p, q) = (uv[k], uv[(k + 1) % 3]);
            (p[0] - q[0]).hypot(p[1] - q[1]) < min_edge
        })
    }

    fn lift_new(
        &mut self,
        brep: &Brep,
        face: FaceId,
        cdt: &Cdt,
        node_of: &mut Vec<usize>,
        cache: &mut EdgeCache<'_>,
    ) -> Result<(), Error> {
        let fail = |detail: String| Error::Failed {
            what: "mesh-surf face",
            detail: format!("face {}: {detail}", face.index()),
        };
        let f = brep.face(face);
        let surface = brep.surface(f.surface);
        let ((u0, _), (v0, _)) = surface.domains();
        let periods = surface_periods(brep, f, "mesh-surf face")?;
        for i in node_of.len()..cdt.num_vertices() {
            let uv = self.corner_uv(cdt, i);
            let w = wrap_period(periods, [Param::new(uv[0]), Param::new(uv[1])], [u0, v0]);
            let s = surface
                .evaluate(w[0], w[1])
                .map_err(|e| fail(format!("surface: {e}")))?;
            node_of.push(cache.add_node(s));
        }
        Ok(())
    }
}

/// Steps 5 and 6 of a face's CDT: sized, step 5 ([`size`]), then step 6 ([`refine`]), then step 5 again until it
/// adds nothing; not sized, step 6 alone. `boundary` is `node_of.len()` before the face added any point.
///
/// # Errors
/// As [`size`] and [`refine`].
#[allow(clippy::too_many_arguments)] // the face's CDT, its nodes and the budget's origin travel together
pub(crate) fn run<P: Plane>(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    mut plane: P,
    node_of: &mut Vec<usize>,
    boundary: usize,
    cache: &mut EdgeCache<'_>,
    params: &Params,
) -> Result<(), Error> {
    if params.sizing.is_some() {
        size(
            brep, face, cdt, &mut plane, node_of, boundary, cache, params,
        )?;
        loop {
            refine(
                brep, face, cdt, &mut plane, node_of, boundary, cache, params,
            )?;
            let added = size(
                brep, face, cdt, &mut plane, node_of, boundary, cache, params,
            )?;
            if added == 0 {
                return Ok(());
            }
        }
    } else {
        refine(brep, face, cdt, plane, node_of, boundary, cache, params)
    }
}

/// Inserts the centroid of every bad triangle of `face` until none is bad (spec E4-05, step 6). A
/// triangle is bad when its lifted centroid `G` (the mean of its corner nodes) is farther than the chord
/// from the surface ([`Plane::miss`]), or its corner normals differ by more than the angle. A corner
/// whose normal cannot be evaluated (a pole or apex) is left out of the angle test, never the chord test.
///
/// The CDT is in `plane`'s coordinates; `uv` here is the surface's.
///
/// `node_of` maps a CDT vertex index to its node in `cache`; a point inserted here gets a new node ([`Plane::lift_new`]). `boundary` is `node_of.len()` before the face added any point: the budget counts every
/// point since, an earlier [`size`] call's included. A centroid on a constraint edge or a vertex is not inserted: a boundary is
/// never split here, because the neighbouring face shares it.
///
/// # Errors
/// `Error::Failed` when more than `params.max_points_per_face` points are inserted (the kill signal of plan
/// #1077), when a bad triangle cannot be split, or when a surface or the CDT fails.
#[allow(clippy::too_many_arguments)] // the face's CDT, its nodes and the budget's origin travel together
pub(crate) fn refine<P: Plane>(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    mut plane: P,
    node_of: &mut Vec<usize>,
    boundary: usize,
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
    loop {
        let tris = kept(cdt);
        let live: HashSet<[usize; 3]> = tris.iter().map(|t| sorted(*t)).collect();
        let mut bad: Vec<[f64; 2]> = Vec::new();
        for t in &tris {
            let uv = t.map(|i| plane.corner_uv(cdt, i));
            let pos = cache.positions();
            let g =
                [0, 1, 2].map(|k| t.iter().map(|&i| xyz(pos[node_of[i]])[k]).sum::<f64>() / 3.0);
            let miss = plane.miss(brep, face, &uv, g)?;
            if miss > chord || normals_differ(brep, face, &uv.map(wrap), angle) {
                bad.push(plane.centroid(cdt, *t, &uv));
                if plane.tiny(cdt, *t, min_edge) {
                    let c = [
                        (uv[0][0] + uv[1][0] + uv[2][0]) / 3.0,
                        (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0,
                    ];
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
        let before = cdt.num_vertices();
        for [x, y] in bad {
            if !in_live_face(cdt, Point2::new(x, y), &live) {
                continue;
            }
            let expected = cdt.num_vertices();
            let v = insert_uv(cdt, x, y).map_err(|e| fail(format!("insert: {e}")))?;
            if v.index() != expected {
                return Err(fail("a new vertex has an unexpected index".to_string()));
            }
            if cdt.num_vertices() - boundary > params.max_points_per_face {
                return Err(fail(format!(
                    "over its insertion budget of {}",
                    params.max_points_per_face
                )));
            }
        }
        if cdt.num_vertices() == before {
            return Err(fail(format!(
                "no bad triangle can be split; over its insertion budget of {}",
                params.max_points_per_face
            )));
        }
        plane.lift_new(brep, face, cdt, node_of, cache)?;
    }
}

/// spade's step 5 when sized: refines `cdt` until every kept triangle has at most the area of 1.5 equilateral
/// triangles on `h` (`1.5 * (sqrt(3) / 4) * h^2`, in the plane, about mm^2), with spade's angle limit off,
/// and lifts each vertex it added to a node ([`Plane::lift_new`]): a new node id from `node_of.len()` on.
/// Constraint edges are kept, so no boundary is split. Returns the number of vertices added.
/// With `params.sizing` `None` it does nothing and returns 0.
///
/// `boundary` is `node_of.len()` before the face added any point; spade may add at most
/// `max_points_per_face` less the points added since.
///
/// # Errors
/// `Error::Failed` when spade runs out of vertices before the area holds (over the insertion budget), or the
/// surface cannot be evaluated.
#[allow(clippy::too_many_arguments)] // as `refine`
pub(crate) fn size<P: Plane>(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    mut plane: P,
    node_of: &mut Vec<usize>,
    boundary: usize,
    cache: &mut EdgeCache<'_>,
    params: &Params,
) -> Result<usize, Error> {
    let Some(sizing) = params.sizing else {
        return Ok(0);
    };
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf face",
        detail: format!("face {}: {detail}", face.index()),
    };
    let over = || {
        fail(format!(
            "over its insertion budget of {}",
            params.max_points_per_face
        ))
    };
    let used = node_of.len() - boundary;
    let h = sizing.max_edge.value();
    let area = 1.5 * (3f64.sqrt() / 4.0) * h * h;
    let Some(room) = params.max_points_per_face.checked_sub(used) else {
        return Err(over());
    };
    let done = cdt.refine(
        RefinementParameters::new()
            .exclude_outer_faces(true)
            .keep_constraint_edges()
            .with_angle_limit(AngleLimit::from_rad(0.0))
            .with_max_allowed_area(area)
            .with_max_additional_vertices(room),
    );
    if !done.refinement_complete {
        return Err(over());
    }
    let first = node_of.len();
    plane.lift_new(brep, face, cdt, node_of, cache)?;
    Ok(node_of.len() - first)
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
    use rumi_nurbs::{Curve2D, Curve3D, Frame, circle_arc_3d, cylinder_patch, sphere_patch};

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

    /// A cylinder face of radius `RC` mm over `ARC` rad and `HEIGHT` mm, so `|S_u|` is 100 mm per unit of u and
    /// `|S_v|` is 1: a 20 mm square in 3D that is 0.2 by 20 in uv.
    const RC: f64 = 100.0;
    const ARC: f64 = 0.2;
    const HEIGHT: f64 = 20.0;

    fn cylinder_face() -> (Brep, FaceId) {
        let mut b = BrepBuilder::new(NoChecker);
        let frame = |z: f64| Frame {
            origin: pt(0., 0., z),
            x_axis: vec3(1., 0., 0.),
            z_axis: vec3(0., 0., 1.),
        };
        let patch = cylinder_patch(
            &frame(0.0),
            Length::new(RC),
            (Param::new(0.0), Param::new(ARC)),
            (Length::new(0.0), Length::new(HEIGHT)),
        )
        .unwrap();
        let s = b.add_surface(patch);
        let at = |a: f64, z: f64| pt(RC * a.cos(), RC * a.sin(), z);
        let corners = [(0.0, 0.0), (ARC, 0.0), (ARC, HEIGHT), (0.0, HEIGHT)];
        let vs: Vec<VertexId> = corners
            .iter()
            .map(|&(a, z)| b.add_vertex(at(a, z)))
            .collect();
        let knots: Vec<Param> = [0., 0., 1., 1.].map(Param::new).to_vec();
        let uv = |(a, z): (f64, f64)| P2 {
            x: Length::new(a),
            y: Length::new(z),
        };
        let line = |p: Point3, q: Point3| Curve3D::new(1, knots.clone(), vec![p, q], None).unwrap();
        let arcs = |z: f64| {
            circle_arc_3d(&frame(z), Length::new(RC), Param::new(0.0), Param::new(ARC)).unwrap()
        };
        // Each edge runs with its parameter increasing; the last two are travelled against it.
        let edges = [
            (arcs(0.0), 0, 1, false),
            (line(at(ARC, 0.0), at(ARC, HEIGHT)), 1, 2, false),
            (arcs(HEIGHT), 3, 2, true),
            (line(at(0.0, 0.0), at(0.0, HEIGHT)), 0, 3, true),
        ];
        let mut trims = Vec::new();
        for (curve, i, j, rev) in edges {
            let dom = curve.domain();
            let c3 = b.add_curve3d(curve);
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
        let f = b.add_face(s, false, vec![l], None);
        (b.build().unwrap(), f)
    }

    #[test]
    fn scaled_cdt_on_a_stretched_cylinder() {
        // oracle: closed form. The cylinder's |S_u| = R = 100 and |S_v| = 1 everywhere, so the scale is
        // about (100, 1) and the scaled uv box is the 20 mm square it is in 3D. The same points triangulated in raw
        // uv (0.2 by 20, a 100:1 stretch) give slivers in 3D; in the scaled uv the smallest 3D angle is larger.
        let (brep, f) = cylinder_face();
        let scale = UvScale::of_face(&brep, f, ([0.0, 0.0], [ARC, HEIGHT])).unwrap();
        let [su, sv] = scale.to_cdt([1.0, 1.0]);
        // The patch is a rational quadratic arc, whose speed in u varies by under 1% from R.
        assert!(
            (su / RC - 1.0).abs() < 0.01 && (sv - 1.0).abs() < 1e-9,
            "{su} {sv}"
        );
        // Fixed points inside the box, from a linear congruential sequence, plus the corners.
        let mut seed = 12345u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut uvs = vec![[0.0, 0.0], [ARC, 0.0], [ARC, HEIGHT], [0.0, HEIGHT]];
        for _ in 0..40 {
            uvs.push([ARC * next(), HEIGHT * next()]);
        }
        let surface = brep.surface(brep.face(f).surface);
        let min_angle = |scale: UvScale| {
            let mut cdt = Cdt::new();
            for uv in &uvs {
                let [x, y] = scale.to_cdt(*uv);
                insert_uv(&mut cdt, x, y).unwrap();
            }
            let mut worst = f64::INFINITY;
            for tri in cdt.inner_faces() {
                let p = tri.vertices().map(|v| {
                    let [u, w] = scale.to_uv(v.position());
                    xyz(surface.evaluate(Param::new(u), Param::new(w)).unwrap())
                });
                for k in 0..3 {
                    let (a, b, c) = (p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
                    let d = |q: [f64; 3], r: [f64; 3]| [0, 1, 2].map(|i| q[i] - r[i]);
                    let (ab, ac) = (d(b, a), d(c, a));
                    let dot: f64 = (0..3).map(|i| ab[i] * ac[i]).sum();
                    let norm = |x: [f64; 3]| x.iter().map(|y| y * y).sum::<f64>().sqrt();
                    worst = worst.min((dot / (norm(ab) * norm(ac))).clamp(-1.0, 1.0).acos());
                }
            }
            worst
        };
        let (raw, scaled) = (min_angle(UvScale::identity()), min_angle(scale));
        assert!(
            scaled > raw,
            "smallest 3D angle: scaled {scaled}, unscaled {raw}"
        );
    }

    fn params(chord: f64, budget: usize) -> Params {
        Params {
            chord: DistTol::new(Length::new(chord)),
            angle: MESH_ANGLE,
            max_points_per_face: budget,
            sizing: None,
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

    #[test]
    fn spade_vertices_lie_on_the_face() {
        // oracle: closed form. The cylinder of radius 100 mm is 20 mm square in the scaled plane, so with h 5 mm
        // spade's bound is 1.5 * (sqrt 3 / 4) * 25 = 16.2 mm^2 on triangles of the 400 mm^2 box. Its vertices lie
        // on the cylinder x^2 + y^2 = 100^2, are numbered after the existing nodes, and with its angle limit off
        // spade adds fewer vertices than with the 30 degree limit on.
        let (brep, f) = cylinder_face();
        let sized = |budget: usize| Params {
            max_points_per_face: budget,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(5.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        let p = sized(100_000);
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let scale = UvScale::of_face(&brep, f, ([0.0, 0.0], [ARC, HEIGHT])).unwrap();
        let surface = brep.surface(brep.face(f).surface);
        // The boundary: each side cut into five unequal pieces of at most 5 mm (h), so no piece is encroached by spade's refinement
        // (it never splits a constraint edge). Points in the unscaled uv, counter-clockwise.
        let corners = [[0.0, 0.0], [ARC, 0.0], [ARC, HEIGHT], [0.0, HEIGHT]];
        let ring: Vec<[f64; 2]> = (0..20)
            .map(|k| {
                let (a, b, t) = (
                    corners[k / 5],
                    corners[(k / 5 + 1) % 4],
                    [0.0, 0.15, 0.4, 0.65, 0.9][k % 5],
                );
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })
            .collect();
        let mut cdt = Cdt::new();
        let mut node_of: Vec<usize> = Vec::new();
        let hs: Vec<_> = ring
            .iter()
            .map(|c| {
                let [x, y] = scale.to_cdt(*c);
                node_of.push(
                    cache.add_node(
                        surface
                            .evaluate(Param::new(c[0]), Param::new(c[1]))
                            .unwrap(),
                    ),
                );
                insert_uv(&mut cdt, x, y).unwrap()
            })
            .collect();
        for k in 0..hs.len() {
            cdt.add_constraint(hs[k], hs[(k + 1) % hs.len()]);
        }
        let boundary = node_of.len();
        let nodes_before = cache.positions().len();
        // The same CDT, refined by spade with its angle limit on, for the count.
        let mut with_angle = cdt.clone();
        let reference = with_angle.refine(
            RefinementParameters::new()
                .exclude_outer_faces(true)
                .keep_constraint_edges()
                .with_angle_limit(spade::AngleLimit::from_deg(30.0))
                .with_max_allowed_area(1.5 * 3f64.sqrt() / 4.0 * 25.0),
        );
        assert!(reference.refinement_complete);
        let added = size(
            &brep,
            f,
            &mut cdt,
            scale,
            &mut node_of,
            boundary,
            &mut cache,
            &p,
        )
        .unwrap();
        assert!(added > 0, "nothing added");
        assert!(
            added < with_angle.num_vertices() - boundary,
            "{added} vertices, {} with the angle limit on",
            with_angle.num_vertices() - boundary
        );
        assert_eq!(cdt.num_vertices(), boundary + added);
        assert_eq!(node_of.len(), boundary + added);
        for (i, &node) in node_of.iter().enumerate().skip(boundary) {
            // Numbered after the existing nodes, in order.
            assert_eq!(node, nodes_before + i - boundary);
            let q = cache.positions()[node];
            let [u, v] = scale.to_uv(cdt.vertex(FixedVertexHandle::from_index(i)).position());
            let s = surface.evaluate(Param::new(u), Param::new(v)).unwrap();
            assert_eq!(xyz(q), xyz(s), "vertex {i}");
            let r = q.x.value().hypot(q.y.value());
            assert!((r - RC).abs() < 1e-6, "vertex {i} at radius {r}");
        }
        // spade's bound, in the scaled plane.
        let bound = 1.5 * 3f64.sqrt() / 4.0 * 25.0;
        for t in kept(&mut cdt) {
            let p = t.map(|i| cdt.vertex(FixedVertexHandle::from_index(i)).position());
            let a = 0.5
                * ((p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[1].y - p[0].y) * (p[2].x - p[0].x))
                    .abs();
            assert!(a <= bound * (1.0 + 1e-9), "area {a} over {bound}");
        }
        // A second call has nothing to add.
        let again = size(
            &brep,
            f,
            &mut cdt,
            scale,
            &mut node_of,
            boundary,
            &mut cache,
            &p,
        )
        .unwrap();
        assert_eq!(again, 0);
        // A budget smaller than what the area needs is Failed and names the face.
        let tight = sized(added - 1);
        let mut cdt2 = Cdt::new();
        let hs: Vec<_> = ring
            .iter()
            .map(|c| {
                let [x, y] = scale.to_cdt(*c);
                insert_uv(&mut cdt2, x, y).unwrap()
            })
            .collect();
        for k in 0..hs.len() {
            cdt2.add_constraint(hs[k], hs[(k + 1) % hs.len()]);
        }
        let mut node2: Vec<usize> = node_of[..boundary].to_vec();
        let err = size(
            &brep, f, &mut cdt2, scale, &mut node2, boundary, &mut cache, &tight,
        )
        .unwrap_err();
        assert!(
            matches!(&err, Error::Failed { what: "mesh-surf face", detail }
                if detail.contains(&format!("face {}", f.index()))
                    && detail.contains(&format!("insertion budget of {}", added - 1))),
            "{err:?}"
        );
        // Unsized, it does nothing.
        let none = size(
            &brep,
            f,
            &mut cdt2,
            scale,
            &mut node2,
            boundary,
            &mut cache,
            &Params::default(),
        )
        .unwrap();
        assert_eq!(none, 0);
    }

    #[test]
    fn a_sized_face_runs_the_step_5_and_6_loop_and_meets_the_chord() {
        // oracle: closed form, as the unsized octant test: the sag of a flat triangle on the sphere r 10.
        // Sized at h 1 mm the octant (about 15 x 8 mm) holds more nodes than at the chord alone, and a
        // budget under what it needs is Failed naming the face.
        let chord = 0.05;
        let sized = |budget: usize| Params {
            chord: DistTol::new(Length::new(chord)),
            max_points_per_face: budget,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(1.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..params(chord, 0)
        };
        let (brep, f, vs) = octant(false);
        let p = sized(100_000);
        let mut cache = EdgeCache::new(&brep, vs.clone(), &p);
        let tris = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap();
        let pos = cache.positions();
        let plain = params(chord, 100_000);
        let mut c0 = EdgeCache::new(&brep, vs.clone(), &plain);
        crate::face::triangulate(&brep, f, &mut c0, &plain).unwrap();
        assert!(
            pos.len() > c0.positions().len(),
            "{} nodes, {} unsized",
            pos.len(),
            c0.positions().len()
        );
        for t in &tris {
            let g: [f64; 3] = [0, 1, 2].map(|k| {
                t.iter()
                    .map(|&i| [pos[i].x, pos[i].y, pos[i].z][k].value())
                    .sum::<f64>()
                    / 3.0
            });
            let sag = R - g.iter().map(|x| x * x).sum::<f64>().sqrt();
            assert!(sag <= chord, "sag {sag} at {g:?}");
        }
        let tight = sized(5);
        let mut cache = EdgeCache::new(&brep, vs, &tight);
        let err = crate::face::triangulate(&brep, f, &mut cache, &tight).unwrap_err();
        assert!(
            matches!(&err, Error::Failed { what: "mesh-surf face", detail }
                if detail.contains(&format!("face {}", f.index()))
                    && detail.contains("insertion budget of 5")),
            "{err:?}"
        );
    }
}
