//! The insertion loop of a face (spec E4-05, algorithm step 6).
//!
//! [`outer_faces`] is ported from spade 2.15.1 (`delaunay_core/refinement.rs`, `calculate_outer_faces`), under the
//! MIT license (spade is MIT OR Apache-2.0); its notice, as ADR-0013 asks of a port:
//!
//! Copyright (c) 2017 The Spade Developers
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
//! documentation files (the "Software"), to deal in the Software without restriction, including without limitation
//! the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and
//! to permit persons to whom the Software is furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all copies or substantial portions of
//! the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
//! THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
//! CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
//! DEALINGS IN THE SOFTWARE.

use crate::Params;
use crate::edges::EdgeCache;
use rumi_brep::query::{face_normal, surface_periods, wrap_period};
use rumi_brep::{Brep, FaceId};
use rumi_core::Error;
use rumi_core::tolerance::OVERLAY_AREA_FACTOR;
use rumi_core::units::{Param, Point3};
use spade::handles::FixedVertexHandle;
use spade::{
    AngleLimit, ConstrainedDelaunayTriangulation, InsertionError, MIN_ALLOWED_VALUE, Point2,
    PositionInTriangulation, RefinementParameters, Triangulation,
};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, BuildHasherDefault, Hasher};

/// A multiply-rotate hasher for `refine`'s maps and sets of node-index keys (row uv-step6-speed): none of them is
/// iterated, so the hasher changes no answer, and the std hasher's keyed SipHash was a tenth of the surface stage on
/// NIST ctc_04 ap203. Each word is folded in as `(h rotl 5 xor w) * K`, `K` an odd 64-bit constant (the golden ratio's
/// fraction).
#[derive(Default, Clone, Copy)]
struct Fold(u64);

impl Fold {
    const K: u64 = 0x9e37_79b9_7f4a_7c15;

    fn add(&mut self, w: u64) {
        self.0 = (self.0.rotate_left(5) ^ w).wrapping_mul(Self::K);
    }
}

impl Hasher for Fold {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(w));
        }
    }

    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type Fast = BuildHasherDefault<Fold>;

pub(crate) type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

#[cfg(test)]
thread_local! {
    /// How many times this thread read a face's periods through [`face_periods`].
    static PERIODS_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The periods of `face`'s surface (`surface_periods`), counted in tests: a read is 20 surface evaluations.
fn face_periods(brep: &Brep, face: FaceId) -> Result<[Option<Param>; 2], Error> {
    #[cfg(test)]
    PERIODS_READS.with(|n| n.set(n.get() + 1));
    surface_periods(brep, brep.face(face), "mesh-surf face")
}

/// The per-face scale of step 4: the CDT runs in `(su * u, sv * v)`, so a stretched patch is triangulated near
/// its 3D shape. `to_cdt` maps a surface uv to the CDT's coordinates and `to_uv` maps a CDT position back; every
/// read of a CDT position as a uv, and every insertion of a uv, goes through them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UvScale {
    su: f64,
    sv: f64,
    /// The face's periods and the lower corner of its surface domain, read once: [`Plane::miss`], [`Plane::place`]
    /// and [`Plane::lift_new`] wrap a uv with them for every triangle of every round.
    periods: [Option<Param>; 2],
    lo: [Param; 2],
}

impl UvScale {
    /// No scaling: the CDT coordinates are the uv of `face`.
    ///
    /// # Errors
    /// `Error::Failed` when the surface's periods cannot be read.
    pub(crate) fn unscaled(brep: &Brep, face: FaceId) -> Result<Self, Error> {
        let ((u0, _), (v0, _)) = brep.surface(brep.face(face).surface).domains();
        Ok(Self {
            su: 1.0,
            sv: 1.0,
            periods: face_periods(brep, face)?,
            lo: [u0, v0],
        })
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
        let periods = face_periods(brep, face)?;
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
        Ok(Self {
            su,
            sv,
            periods,
            lo: [u0, v0],
        })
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

/// [`kept`] as spade gives it: a refinement allowed no vertex, which only classifies the faces.
#[cfg(test)]
fn kept_by_refine(cdt: &mut Cdt) -> Vec<[usize; 3]> {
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

/// The faces of `cdt` inside the constraints (outer faces and holes excluded: spade's odd winding), as the
/// three vertex indices of each, counter-clockwise in uv (spec E4-05, step 5), in face order.
///
/// The classification is spade's (`calculate_outer_faces`, which its refinement runs first; [`kept_by_refine`]): from
/// the convex hull, peel a layer of faces reached without crossing a constraint edge, the faces across one starting the
/// next layer, the two kinds swapping sets each layer; the set of the last layer's kind is excluded. Done here on face
/// indices, it skips the refinement's set-up of every hull edge and face (row uv-step6-speed).
pub(crate) fn kept(cdt: &mut Cdt) -> Vec<[usize; 3]> {
    let excluded = outer_faces(cdt);
    cdt.inner_faces()
        .filter(|tri| !excluded[tri.fix().index()])
        .map(|tri| tri.vertices().map(|v| v.fix().index()))
        .collect()
}

/// spade's outer faces of `cdt`, by face index: the peeling of [`kept`], step for step. Ported from spade 2.15.1's
/// `calculate_outer_faces` (notice in this file's header).
fn outer_faces(cdt: &Cdt) -> Vec<bool> {
    let n = cdt.num_all_faces();
    if cdt.all_vertices_on_line() {
        return vec![false; n];
    }
    let mut inner = vec![false; n];
    let mut outer = vec![false; n];
    let mut current: Vec<_> = cdt.convex_hull().map(|edge| edge.rev()).collect();
    let mut next = Vec::new();
    let mut return_outer = true;
    loop {
        while let Some(edge) = current.pop() {
            let (list, set) = if edge.is_constraint_edge() {
                (&mut next, &mut inner)
            } else {
                (&mut current, &mut outer)
            };
            if let Some(face) = edge.face().as_inner() {
                let i = face.fix().index();
                if !set[i] {
                    set[i] = true;
                    list.push(edge.prev().rev());
                    list.push(edge.next().rev());
                }
            }
        }
        if next.is_empty() {
            break;
        }
        std::mem::swap(&mut inner, &mut outer);
        std::mem::swap(&mut next, &mut current);
        return_outer = !return_outer;
    }
    if return_outer { outer } else { inner }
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

    /// The CDT position of the 3D point `c`, the circumcentre of triangle `t` (spec E4-05, step 6, "3D-angle
    /// rule"), or `None` when it has none. A uv face inverts `c` with `Surface::invert` seeded from the uv
    /// centroid of `uv` (a uv that does not converge is `None`); a chart face projects `c` into its frame, and
    /// [`Plane::lift_new`] lifts the vertex.
    fn place(&self, brep: &Brep, face: FaceId, uv: &[[f64; 2]; 3], c: [f64; 3])
    -> Option<[f64; 2]>;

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
        let surface = brep.surface(brep.face(face).surface);
        let c = [
            (uv[0][0] + uv[1][0] + uv[2][0]) / 3.0,
            (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0,
        ];
        let w = wrap_period(self.periods, [Param::new(c[0]), Param::new(c[1])], self.lo);
        let s = surface
            .evaluate(w[0], w[1])
            .map_err(|e| fail(format!("surface: {e}")))?;
        Ok((0..3)
            .map(|k| (xyz(s)[k] - g[k]).powi(2))
            .sum::<f64>()
            .sqrt())
    }

    fn place(
        &self,
        brep: &Brep,
        face: FaceId,
        uv: &[[f64; 2]; 3],
        c: [f64; 3],
    ) -> Option<[f64; 2]> {
        let surface = brep.surface(brep.face(face).surface);
        let periods = self.periods;
        let mean = [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0);
        let seed = wrap_period(periods, mean.map(Param::new), self.lo);
        let target = Point3 {
            x: rumi_core::units::Length::new(c[0]),
            y: rumi_core::units::Length::new(c[1]),
            z: rumi_core::units::Length::new(c[2]),
        };
        let (u, v) = surface.invert(target, (seed[0], seed[1])).ok()?;
        let mut at = [u.value(), v.value()];
        // The CDT's uv is unwrapped in a closed direction: the copy of the inverted uv nearest the centroid.
        for k in 0..2 {
            if let Some(p) = periods[k] {
                at[k] += p.value() * ((mean[k] - at[k]) / p.value()).round();
            }
        }
        at.iter().all(|x| x.is_finite()).then(|| self.to_cdt(at))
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
        let surface = brep.surface(brep.face(face).surface);
        for i in node_of.len()..cdt.num_vertices() {
            let uv = self.corner_uv(cdt, i);
            let w = wrap_period(
                self.periods,
                [Param::new(uv[0]), Param::new(uv[1])],
                self.lo,
            );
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
pub(crate) fn run<P: Plane + ?Sized>(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    plane: &mut P,
    node_of: &mut Vec<usize>,
    boundary: usize,
    cache: &mut EdgeCache<'_>,
    params: &Params,
) -> Result<(), Error> {
    // Each of its edges is within the limit, but not their sum, and the time goes with its square.
    if boundary > cache.most_pieces {
        return Err(Error::Failed {
            what: "mesh-surf face",
            detail: format!(
                "face {}: over {} points on its boundary",
                face.index(),
                cache.most_pieces
            ),
        });
    }
    if params.sizing.is_some() {
        let mut graded = Graded::default();
        let mut grade = |cdt: &mut Cdt, plane: &mut P, node_of: &mut Vec<usize>, cache: &mut _| {
            grade(
                brep,
                face,
                cdt,
                plane,
                node_of,
                boundary,
                cache,
                params,
                &mut graded,
            )
        };
        size(brep, face, cdt, plane, node_of, boundary, cache, params)?;
        grade(cdt, plane, node_of, cache)?;
        loop {
            refine(brep, face, cdt, plane, node_of, boundary, cache, params)?;
            // A face that asked for a boundary piece to be split runs steps 5 and 6 on, collecting its asks, and is
            // abandoned for the round when they add nothing (spec E4-05, step 6; CR #3150).
            let added = size(brep, face, cdt, plane, node_of, boundary, cache, params)?
                + grade(cdt, plane, node_of, cache)?;
            if added == 0 {
                return Ok(());
            }
        }
    } else {
        refine(brep, face, cdt, plane, node_of, boundary, cache, params)
    }
}

/// The wide poles of `face`, whose fan the normal test leaves out (spec E4-05 step 6 (b), CR #3362): each `Singular` trim's vertex whose
/// limit normals spread past `angle`. A pole's limit normal along the meridian at `w` is the unit normal's limit as
/// the meridian reaches the pole: with the pole on a line of `v` (where `S_u` vanishes) it is along `S_uv x S_v`, on a
/// line of `u` along `S_u x S_uv` (L'Hopital on `S_u x S_v`). It is read at `POLE_RING` meridians, the midpoints of
/// equal steps over the trim's span; the spread is the largest angle between two of them. A sphere's pole has one
/// limit normal (spread 0) and is never returned; a cone's apex has a circle of them (spread 180 degrees less the
/// cone's angle).
///
/// `periods` are the face's ([`face_periods`]), read once by the caller.
///
/// # Errors
/// `Error::Failed` when a trim's curve or the surface cannot be evaluated.
pub(crate) fn wide_poles(
    brep: &Brep,
    face: FaceId,
    periods: [Option<Param>; 2],
    angle: f64,
) -> Result<Vec<[f64; 3]>, Error> {
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf face",
        detail: format!("face {}: pole: {detail}", face.index()),
    };
    let f = brep.face(face);
    let surface = brep.surface(f.surface);
    let ((u0, _), (v0, _)) = surface.domains();
    let mut out = Vec::new();
    for &l in &f.loops {
        for &t in &brep.loop_(l).trims {
            let tr = brep.trim(t);
            if !matches!(tr.kind, rumi_brep::TrimKind::Singular) {
                continue;
            }
            let curve = brep.curve2d(tr.curve);
            let at = |s: Param| {
                curve
                    .evaluate(s)
                    .map(|p| [p.x.value(), p.y.value()])
                    .map_err(|e| fail(format!("trim curve: {e}")))
            };
            let (a, b) = (at(tr.domain.0)?, at(tr.domain.1)?);
            let along_u = (b[0] - a[0]).abs() >= (b[1] - a[1]).abs();
            let mut normals: Vec<[f64; 3]> = Vec::new();
            for i in 0..crate::chart::POLE_RING {
                let s = (i as f64 + 0.5) / crate::chart::POLE_RING as f64;
                let uv = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
                let w = wrap_period(periods, [Param::new(uv[0]), Param::new(uv[1])], [u0, v0]);
                let d = surface
                    .partials(w[0], w[1], 2)
                    .map_err(|e| fail(format!("surface: {e}")))?;
                let v3 = |k: usize| [d[k].x.value(), d[k].y.value(), d[k].z.value()];
                let (su, sv, suv) = (v3(1), v3(2), v3(4));
                let n = if along_u {
                    cross3(suv, sv)
                } else {
                    cross3(su, suv)
                };
                let len = n.iter().map(|x| x * x).sum::<f64>().sqrt();
                if len > 0.0 && len.is_finite() {
                    normals.push(n.map(|x| x / len));
                }
            }
            let mut spread: f64 = 0.0;
            for i in 0..normals.len() {
                for j in i + 1..normals.len() {
                    let (x, y) = (normals[i], normals[j]);
                    let c = cross3(x, y);
                    let sin = c.iter().map(|q| q * q).sum::<f64>().sqrt();
                    spread = spread.max(sin.atan2(x[0] * y[0] + x[1] * y[1] + x[2] * y[2]));
                }
            }
            if spread > angle {
                let p = brep.vertex(tr.vertices[0]).point;
                out.push([p.x.value(), p.y.value(), p.z.value()]);
            }
        }
    }
    Ok(out)
}

/// Whether the 3D triangle `corners` lies in the fan of the pole at `pole` (spec E4-05 step 6 (b), CR #3362): its nearest corner is
/// closer to the pole than its longest edge. A triangle with a corner on the pole is in it.
fn in_pole_fan(corners: &[[f64; 3]; 3], pole: [f64; 3]) -> bool {
    let dist = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let nearest = corners
        .iter()
        .map(|&c| dist(c, pole))
        .fold(f64::INFINITY, f64::min);
    let longest = (0..3)
        .map(|k| dist(corners[k], corners[(k + 1) % 3]))
        .fold(0.0, f64::max);
    nearest < longest
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Inserts the centroid of every bad triangle of `face` until none is bad (spec E4-05, step 6). A
/// triangle is bad when its lifted centroid `G` (the mean of its corner nodes) is farther than the chord
/// from the surface ([`Plane::miss`]), or its corner normals differ by more than the angle. A corner
/// whose normal cannot be evaluated (a pole or apex) is left out of the angle test, never the chord test. So is a
/// triangle whose longest 3D edge is under `MESH_MIN_PIECE`, or that lies in a wide pole's fan ([`wide_poles`],
/// [`in_pole_fan`], CR #3362): about a cone's apex a triangle turns its normals by about its size over its distance from
/// the apex whatever its size, so the normal test would refine the fan down to `MESH_MIN_PIECE` (#2776 cause 1).
///
/// A corner at a file gap (an edge or vertex whose tolerance is over the chord, ADR-0093) is read as if put back on the face
/// ([`seat`]); beside a piece of such an edge too short to split, the limit is the chord plus the gap and the normals at the
/// piece's two ends are not compared ([`fixed_sides`]).
///
/// Sized (`params.sizing`), a bad triangle gets its circumcentre ([`Plane::place`]) in place of its centroid, placed, skipped
/// and split as the angle rule's below (CR #2449); where that skips it, or its piece is refused, the centroid is inserted.
///
/// Sized (`params.sizing`), a triangle not bad by those whose smallest 3D angle is under `min_angle` is bad by angle
/// only and gets its 3D circumcentre ([`Plane::place`]), inserted under the same rules; a skipped one, or one whose
/// piece is refused, is left as it is. The loop ends when no triangle is bad, or, in a round with no chord- or
/// normal-bad triangle, when every one bad by angle only was skipped or refused, or their count has been no lower in
/// `MESH_FLOOR_PATIENCE` such rounds in a row ([`angle_loop_ends`], CR #3332).
///
/// A circumcentre outside the face, or inside the diametral sphere of one of its triangle's boundary pieces, asks for
/// that piece to be split instead ([`choose_piece`], spec E4-05, step 6, "Boundary-piece split"): the piece is recorded
/// in `cache` ([`EdgeCache::ask`]) and that triangle takes no point. The face keeps refining: the triangles that do not
/// ask take their points, until a pass inserts nothing (or one round of the angle rule's "no lower", counted on the
/// triangles that do not ask; CR #3332's patience is not applied there), and `refine` returns with the face's asks held for the round (CR #3150); the caller (`mesh`) splits the
/// asked pieces and triangulates the faces again. A piece under its floor ([`piece_floor`]: `MESH_MIN_PIECE`, or its
/// edge's tolerance over `tan(MESH_PIECE_TURN)` when that is longer) is refused
/// instead ([`EdgeCache::refuse`]): its triangle is left as it is, except that one bad by chord or normal gets its
/// centroid. A round where a chord- or normal-bad triangle exists but no node can be inserted asks for the longest
/// boundary side of each bad triangle instead, and returns the same way.
///
/// The CDT is in `plane`'s coordinates; `uv` here is the surface's.
///
/// `node_of` maps a CDT vertex index to its node in `cache`; a point inserted here gets a new node ([`Plane::lift_new`]). `boundary` is `node_of.len()` before the face added any point: the budget counts every
/// point since, an earlier [`size`] call's included. A centroid on a constraint edge or a vertex is not inserted: a boundary is
/// never split here, because the neighbouring face shares it.
///
/// # Errors
/// `Error::Failed` when more than `params.max_points_per_face` points are inserted (the kill signal of plan
/// #1077), when a bad triangle cannot be split and has no boundary piece to ask for, or when a surface or the CDT fails.
#[allow(clippy::too_many_arguments)] // the face's CDT, its nodes and the budget's origin travel together
pub(crate) fn refine<P: Plane + ?Sized>(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    plane: &mut P,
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
    let periods = face_periods(brep, face)?;
    let wrap = |c: [f64; 2]| wrap_period(periods, [Param::new(c[0]), Param::new(c[1])], [u0, v0]);
    // A triangle with a uv edge below this is not split: it is a sliver or a degenerate corner.
    let min_edge = rumi_core::tolerance::KNOT_ROUND_OFF.param().value()
        * (u1.value() - u0.value()).max(v1.value() - v0.value());
    let (chord, angle) = (params.chord.length().value(), params.angle.radians());
    // The wide poles, whose fan is left out of the normal test (step 6 (b), CR #3362).
    let wide = wide_poles(brep, face, periods, angle)?;
    // How far the file puts each boundary vertex at a file gap off the face (step 6, "File gap", ADR-0093); empty for a face
    // with none.
    let gap_nodes = cache.gap_nodes(face, chord);
    let mut offsets: Offsets = HashMap::default();
    for (i, node) in node_of.iter().enumerate().take(boundary) {
        if gap_nodes.contains(node) {
            let [u, v] = wrap(plane.corner_uv(cdt, i));
            let on = surface
                .evaluate(u, v)
                .map_err(|e| fail(format!("surface: {e}")))?;
            let (p, on) = (xyz(cache.positions()[*node]), xyz(on));
            offsets.insert(i, [0, 1, 2].map(|k| p[k] - on[k]));
        }
    }
    // The 3D-angle rule is part of the sized loop only; unsized, the loop is the chord and normal tests alone.
    let floor = params.sizing.map(|s| s.min_angle.value());
    // The number of triangles under the floor in the last round that left no chord- or normal-bad triangle ("no lower").
    let mut last_under = usize::MAX;
    // The angle-only passes in a row that left no fewer triangles under the floor than the last such pass; a pass with a
    // chord- or normal-bad triangle in between is not counted and does not reset it (CR #3332).
    let mut flat = 0usize;
    // Each triangle's chord-or-normal verdict, by its corners as `kept` gives them: a function of those corners, which
    // no insertion moves, so it is read once and kept while the triangle stays (a chart face's read is `closest_point`).
    let mut verdict: HashMap<[usize; 3], bool, Fast> = HashMap::default();
    // Each triangle's circumcentre's CDT position ([`Plane::place`]), by its corners as `kept` gives them: a function of
    // those corners too, so it is placed once while the triangle stays (a uv face's place is `Surface::invert`; row
    // uv-step6-speed).
    let mut placed: HashMap<[usize; 3], Option<[f64; 2]>, Fast> = HashMap::default();
    // Each boundary side's own chord read ([`bowed_piece`]), by its two CDT vertices, which no insertion moves.
    let mut bows: HashMap<[usize; 2], f64, Fast> = HashMap::default();
    // Whether the face has asked for a piece in any pass (CR #3150): it keeps refining, and returns when nothing more
    // can be inserted.
    let mut face_asked = false;
    // Where each chord-bad triangle's circumcentre was last found, by its corners: a vertex of the face, edge or vertex
    // spade's walk ended on, from which the next pass's walk to the same point starts (row uv-step6-speed). The
    // circumcentre is a function of the corners, and a point's position does not depend on where the walk starts.
    let mut found: HashMap<[usize; 3], FixedVertexHandle, Fast> = HashMap::default();
    loop {
        let tris = kept(cdt);
        let live: HashSet<[usize; 3], Fast> = tris.iter().map(|t| sorted(*t)).collect();
        // Each chord- or normal-bad triangle's centroid, and (sized) its circumcentre with a CDT position.
        let mut bad: Vec<[f64; 2]> = Vec::new();
        // The same triangles, with their corners, for the boundary-piece split when none takes a node.
        let mut bad_tris: Vec<([usize; 3], [[f64; 3]; 3])> = Vec::new();
        let mut chord_cc: Vec<(usize, AngleBad)> = Vec::new();
        // The triangles bad by angle only whose circumcentre has a CDT position, and how many are bad.
        let mut angle_only: Vec<AngleBad> = Vec::new();
        let mut under = 0usize;
        for t in &tris {
            let uv = t.map(|i| plane.corner_uv(cdt, i));
            let pos = cache.positions();
            let corners = t.map(|i| xyz(pos[node_of[i]]));
            let seated = seat(&offsets, *t, &corners);
            let g = [0, 1, 2].map(|k| seated.iter().map(|c| c[k]).sum::<f64>() / 3.0);
            let chord_or_normal = match verdict.get(t) {
                Some(&v) => v,
                None => {
                    let miss = plane.miss(brep, face, &uv, g)?;
                    let fixed = if offsets.is_empty() {
                        Vec::new()
                    } else {
                        fixed_sides(cdt, *t, &corners, node_of, cache, chord)
                    };
                    // A side no split may shorten can stay off the face by its edge's gap as well.
                    let limit = chord + fixed.iter().map(|(_, gap)| *gap).fold(0.0, f64::max);
                    // A triangle whose longest 3D edge is under `MESH_MIN_PIECE` sags under the chord anyway; its
                    // normal test is skipped, as a cone's normal depends on u only and the apex fan would be bad at any
                    // size (#2776).
                    let longest = (0..3)
                        .map(|k| {
                            let (a, b) = (corners[k], corners[(k + 1) % 3]);
                            (0..3).map(|d| (a[d] - b[d]).powi(2)).sum::<f64>().sqrt()
                        })
                        .fold(0.0, f64::max);
                    let tiny_3d = longest < rumi_core::tolerance::MESH_MIN_PIECE.length().value();
                    let fan = wide.iter().any(|&p| in_pole_fan(&corners, p));
                    let turned = || {
                        let uv = uv.map(wrap);
                        if fixed.is_empty() {
                            return normals_differ(brep, face, &uv, angle);
                        }
                        (0..3)
                            .filter(|j| !fixed.iter().any(|(side, _)| side == j))
                            .any(|j| normals_differ(brep, face, &[uv[j], uv[(j + 1) % 3]], angle))
                    };
                    let v = miss > limit || (!tiny_3d && !fan && turned());
                    verdict.insert(*t, v);
                    v
                }
            };
            if chord_or_normal {
                bad.push(plane.centroid(cdt, *t, &uv));
                bad_tris.push((*t, corners));
                // Sized, the circumcentre goes in first (CR #2449); the centroid stays as its fallback.
                if floor.is_some()
                    && let Some((_, centre)) = triangle_angle_and_circumcentre(corners)
                    && let Some(at) = *placed
                        .entry(*t)
                        .or_insert_with(|| plane.place(brep, face, &uv, centre))
                {
                    chord_cc.push((
                        bad.len() - 1,
                        AngleBad {
                            t: *t,
                            corners,
                            centre,
                            at,
                        },
                    ));
                }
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
            } else if let Some(floor) = floor
                && let Some((smallest, centre)) = triangle_angle_and_circumcentre(corners)
                && smallest < floor
                && !at_input_corner(cdt, *t, &corners)
            {
                under += 1;
                if let Some(at) = *placed
                    .entry(*t)
                    .or_insert_with(|| plane.place(brep, face, &uv, centre))
                {
                    angle_only.push(AngleBad {
                        t: *t,
                        corners,
                        centre,
                        at,
                    });
                }
            }
        }
        if bad.is_empty() && under == 0 {
            return Ok(());
        }
        if bad.is_empty() && !face_asked {
            // Only the angle rule is left: `MESH_FLOOR_PATIENCE` such rounds in a row that each leave no fewer triangles
            // under the floor than the last such round end the loop (CR #3332).
            if angle_loop_ends(&mut flat, under, last_under) {
                return Ok(());
            }
            last_under = under;
        }
        // The circumcentres to insert, each with the kept triangle it was found strictly inside before this pass's
        // insertions, if any ([`found_in_kept`]); a triangle that asks for a piece, or whose piece is refused, has none.
        let mut circumcentres: Vec<([f64; 2], Test)> = Vec::new();
        let mut asked = false;
        // A chord-bad triangle's circumcentre is placed, skipped and split as an angle-bad one's; where it is skipped
        // (or its piece is refused) the centroid stays.
        let ask_piece = |cache: &mut EdgeCache<'_>, piece: [usize; 2], asked: &mut bool| {
            let pos = cache.positions();
            let len = (0..3)
                .map(|k| (xyz(pos[piece[0]])[k] - xyz(pos[piece[1]])[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            if cache.is_refused(piece) {
                return false;
            }
            if len < piece_floor(cache.piece_tolerance(piece)) {
                cache.refuse(piece);
                return false;
            }
            cache.ask(piece);
            *asked = true;
            true
        };
        // The face's two-use pieces this pass (CR #3296).
        let two_use = two_use_pieces(cdt, node_of);
        let on_two_use = |position, at: [f64; 2]| {
            found_in_kept(cdt, position, &live)
                .is_some_and(|t| on_two_use_side(cdt, t, node_of, &two_use, at))
        };
        let mut chord_circum: Vec<Option<([f64; 2], Test)>> = vec![None; bad.len()];
        // The chord-bad triangles that asked: they take no point this pass (CR #3150).
        let mut asking = vec![false; bad.len()];
        for (i, a) in &chord_cc {
            let near = found
                .get(&a.t)
                .copied()
                .unwrap_or(FixedVertexHandle::from_index(a.t[0]));
            let position = on_near_vertex(
                cdt,
                cdt.locate_with_hint(Point2::new(a.at[0], a.at[1]), near),
                a.at,
            );
            let near = near_of(cdt, position).unwrap_or(near);
            found.insert(a.t, near);
            let outside = !kept_at(cdt, position, &live);
            let sides = piece_sides(cdt, a.t, &a.corners, node_of);
            match ask_for(
                &sides,
                a.centre,
                outside,
                on_two_use(position, a.at),
                &two_use,
            ) {
                None => {
                    // In a kept triangle but on a side of one (not `OnFace`), it is not inserted (step 6d): the
                    // centroid is, as where it is off the face.
                    if let Some(t) = found_in_kept(cdt, position, &live) {
                        chord_circum[*i] = Some((a.at, Test::Found(Some(t))));
                    }
                }
                Some(piece) => {
                    asking[*i] = ask_piece(cache, piece, &mut asked);
                }
            }
        }
        // The triangles bad by angle only that asked: the "no lower" end counts the others.
        let mut angle_asking = 0usize;
        for a in &angle_only {
            let near = FixedVertexHandle::from_index(a.t[0]);
            let position = on_near_vertex(
                cdt,
                cdt.locate_with_hint(Point2::new(a.at[0], a.at[1]), near),
                a.at,
            );
            let outside = !kept_at(cdt, position, &live);
            let sides = piece_sides(cdt, a.t, &a.corners, node_of);
            match ask_for(
                &sides,
                a.centre,
                outside,
                on_two_use(position, a.at),
                &two_use,
            ) {
                None => {
                    circumcentres.push((a.at, Test::Found(found_in_kept(cdt, position, &live))))
                }
                Some(piece) => {
                    if ask_piece(cache, piece, &mut asked) {
                        angle_asking += 1;
                    }
                }
            }
        }
        // A chord-bad triangle with a side on a bowed boundary piece asks for that piece and takes no point: its
        // centroids would converge on the piece's uv midpoint, where its miss tends to 2/3 of the piece's own read, over
        // the chord, so no interior point ends it (spec E4-05, step 6, "Bowed piece").
        // The face then gives its asks to the round at once: the triangles fanning from the piece's ends towards its uv
        // segment are chord-bad too, and cascade in the same way, until the piece is split.
        let mut bowed = false;
        for (i, (t, corners)) in bad_tris.iter().enumerate() {
            if asking[i] {
                continue;
            }
            let seated = seat(&offsets, *t, corners);
            if let Some(piece) = bowed_piece(
                &*plane, brep, face, cdt, *t, &seated, node_of, chord, &mut bows,
            )? && ask_piece(cache, piece, &mut asked)
            {
                asking[i] = true;
                bowed = true;
            }
        }
        if bowed {
            return Ok(());
        }
        let free = asking.iter().filter(|&&a| !a).count();
        if face_asked && free == 0 {
            // A face that has asked, with no chord-bad triangle left but those that ask: one round of the angle rule's
            // "no lower", on the triangles under the floor that do not ask (CR #3150; CR #3332's patience is not applied).
            let under_free = under - angle_asking;
            if under_free >= last_under {
                return Ok(());
            }
            last_under = under_free;
        }
        face_asked |= asked;
        let before = cdt.num_vertices();
        let chord_bad = free > 0;
        // A chord-bad triangle that did not ask gives its circumcentre where it has one, else its centroid (not found
        // yet; inside the triangle, so its walk starts at a corner of it).
        let chord_points = bad
            .iter()
            .zip(&bad_tris)
            .zip(&chord_circum)
            .zip(&asking)
            .filter(|(_, a)| !**a)
            .map(|(((centroid, (t, _)), cc), _)| {
                cc.unwrap_or((*centroid, Test::Walk(FixedVertexHandle::from_index(t[0]))))
            });
        // Row uv-step6-speed: a point found before the insertions is in a kept triangle now exactly when the kept
        // triangle it was found strictly inside is still a face ([`still_a_face`]), with no second walk; a centroid's walk
        // starts at a vertex near it, not at spade's last-used vertex (the answer is the same, `in_live_face_near`). A
        // point goes in only strictly inside a face, so the insertion is the same whatever vertex spade's walk starts from.
        for ([x, y], test) in chord_points.chain(circumcentres) {
            let in_face = match test {
                Test::Found(t) => t.is_some_and(|t| still_a_face(cdt, t)),
                Test::Walk(near) => in_live_face_near(cdt, Point2::new(x, y), &live, near),
            };
            if !in_face {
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
            // A face that asked and can insert nothing more gives its asks to the round (CR #3150).
            if face_asked {
                return Ok(());
            }
            if chord_bad {
                // No bad triangle can take a node (a sliver of three nearly collinear boundary samples, its centroid
                // on a constraint edge): ask the longest boundary side of each, and the caller redoes the face
                // (spec E4-05, step 6).
                for (t, corners) in &bad_tris {
                    let mut sides = piece_sides(cdt, *t, corners, node_of);
                    let len = |s: &Side| (0..3).map(|k| (s.p[k] - s.q[k]).powi(2)).sum::<f64>();
                    sides.sort_by(|a, b| len(b).total_cmp(&len(a)));
                    for side in &sides {
                        if ask_piece(cache, side.piece, &mut asked) {
                            break;
                        }
                    }
                }
                if asked {
                    return Ok(());
                }
                return Err(fail(format!(
                    "no bad triangle can be split; over its insertion budget of {}",
                    params.max_points_per_face
                )));
            }
            // Every triangle under the floor was skipped (spec E4-05, step 6, "The loop's end").
            return Ok(());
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
pub(crate) fn size<P: Plane + ?Sized>(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    plane: &mut P,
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
    // The overlay triangulates bonded faces again, and by the same rule.
    let area = OVERLAY_AREA_FACTOR.ratio().value() * (3f64.sqrt() / 4.0) * h * h;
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

/// What [`grade`] keeps while a face is refined.
#[derive(Default)]
struct Graded {
    /// Each triangle's too-big verdict, by its corners as [`kept`] gives them. No entry is iterated over.
    too_big: HashMap<[usize; 3], bool, Fast>,
    /// The face's [`long_pieces`]: its boundary does not change while it is refined.
    long: Option<Vec<([f64; 3], f64)>>,
}

/// The thin-wall cap's too-big pass after step 5 (spec E4-05, row graded-surface): under a surface field, a kept
/// triangle whose longest 3D side is over `MESH_GRADE_TOO_BIG` times the field at its centroid, where the field is
/// under h, takes its uv centroid, until none does. Returns the vertices added; with no field, none.
///
/// A triangle whose centroid (the mean of its corners) is inside the diametral sphere of a boundary piece too long for
/// the field ([`long_pieces`]) is left, as Ruppert's rule leaves a circumcentre that encroaches: only the edge's own
/// samples may cut the piece, in every face that has it, and centroids would close on it for ever. A centroid goes in as
/// step 6's points do, only strictly inside a kept triangle ([`in_live_face_near`]); one whose triangle an earlier
/// centroid re-cut waits for the next round.
///
/// The verdict is a function of the corners, which no insertion moves (a node and a CDT vertex's node are only ever
/// added), so it is read once and kept in `graded` while the face is refined, over this pass's rounds and over the
/// passes [`run`] makes. The corners' order is part of the key: the centroid's rounding depends on it.
#[allow(clippy::too_many_arguments)]
fn grade<P: Plane + ?Sized>(
    brep: &Brep,
    face: FaceId,
    cdt: &mut Cdt,
    plane: &mut P,
    node_of: &mut Vec<usize>,
    boundary: usize,
    cache: &mut EdgeCache<'_>,
    params: &Params,
    graded: &mut Graded,
) -> Result<usize, Error> {
    if cache.field.is_none() {
        return Ok(0);
    }
    let first = node_of.len();
    let k = rumi_core::tolerance::MESH_GRADE_TOO_BIG.value();
    loop {
        let tris = kept(cdt);
        let mut pts: Vec<([f64; 2], FixedVertexHandle)> = Vec::new();
        {
            let field = cache.field.as_ref().expect("a field");
            let pos = cache.positions();
            let Graded { too_big, long } = &mut *graded;
            let long = long.get_or_insert_with(|| long_pieces(cdt, node_of, cache));
            for t in &tris {
                let too_big = *too_big.entry(*t).or_insert_with(|| {
                    let c = t.map(|i| xyz(pos[node_of[i]]));
                    let d = |a: [f64; 3], b: [f64; 3]| {
                        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))
                            .sqrt()
                    };
                    let longest = d(c[0], c[1]).max(d(c[1], c[2])).max(d(c[2], c[0]));
                    let g = [0, 1, 2].map(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0);
                    let hs = field.at(g);
                    let near = |&(m, r2): &([f64; 3], f64)| {
                        (0..3).map(|i| (g[i] - m[i]).powi(2)).sum::<f64>() < r2
                    };
                    hs < field.h() && longest > k * hs && !long.iter().any(near)
                });
                if too_big {
                    let uv = t.map(|i| plane.corner_uv(cdt, i));
                    let near = FixedVertexHandle::from_index(t[0]);
                    pts.push((plane.centroid(cdt, *t, &uv), near));
                }
            }
        }
        if pts.is_empty() {
            break;
        }
        let live: HashSet<[usize; 3], Fast> = tris.iter().map(|&t| sorted(t)).collect();
        let before = cdt.num_vertices();
        for ([x, y], near) in pts {
            if !in_live_face_near(cdt, Point2::new(x, y), &live, near) {
                continue;
            }
            insert_uv(cdt, x, y).map_err(|e| Error::Failed {
                what: "mesh-surf face",
                detail: format!("face {}: graded insert: {e}", face.index()),
            })?;
            if cdt.num_vertices() - boundary > params.max_points_per_face {
                return Err(Error::Failed {
                    what: "mesh-surf face",
                    detail: format!(
                        "face {}: over its insertion budget of {} (graded)",
                        face.index(),
                        params.max_points_per_face
                    ),
                });
            }
        }
        if cdt.num_vertices() == before {
            break;
        }
        plane.lift_new(brep, face, cdt, node_of, cache)?;
    }
    Ok(node_of.len() - first)
}

/// The diametral spheres (centre, squared radius) of the boundary pieces of `cdt` longer than `MESH_GRADE_TOO_BIG` times
/// the field at their midpoints: those step 2 left whole, at the piece floor of a loose edge.
fn long_pieces(cdt: &Cdt, node_of: &[usize], cache: &EdgeCache<'_>) -> Vec<([f64; 3], f64)> {
    let Some(field) = cache.field.as_ref() else {
        return Vec::new();
    };
    let k = rumi_core::tolerance::MESH_GRADE_TOO_BIG.value();
    let pos = cache.positions();
    cdt.undirected_edges()
        .filter(|e| e.is_constraint_edge())
        .filter_map(|e| {
            let [a, b] = e.vertices().map(|v| xyz(pos[node_of[v.fix().index()]]));
            let mid = [0, 1, 2].map(|i| 0.5 * (a[i] + b[i]));
            let len2: f64 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
            (len2.sqrt() > k * field.at(mid)).then_some((mid, 0.25 * len2))
        })
        .collect()
}

/// A kept bad triangle (sized) with its 3D circumcentre and that point's CDT position ([`Plane::place`]); since #2456
/// this includes the chord-bad ones.
struct AngleBad {
    t: [usize; 3],
    corners: [[f64; 3]; 3],
    centre: [f64; 3],
    at: [f64; 2],
}

/// A side of a triangle that is a boundary piece: the corner it starts at, its key ([`crate::edges::piece_key`]) and its two
/// end points in 3D.
pub(crate) struct Side {
    pub(crate) from: usize,
    pub(crate) piece: [usize; 2],
    pub(crate) p: [f64; 3],
    pub(crate) q: [f64; 3],
}

/// How far each CDT vertex at a file gap is off the face, in mm (spec E4-05, step 6, "File gap").
type Offsets = HashMap<usize, [f64; 3], Fast>;

/// The corners of triangle `t`, each at a file gap put back on the face: its sag is read from there, since no finer mesh
/// takes away the distance the file puts them off (spec E4-05, step 6, "File gap", ADR-0093). With no gap they are `corners`.
fn seat(offsets: &Offsets, t: [usize; 3], corners: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = *corners;
    for (corner, i) in out.iter_mut().zip(t) {
        if let Some(d) = offsets.get(&i) {
            *corner = [0, 1, 2].map(|k| corner[k] - d[k]);
        }
    }
    out
}

/// The sides of triangle `t` that no split may shorten and whose edge is a file gap: a piece under its floor
/// ([`piece_floor`]) of an edge whose tolerance is over `chord`. Each as `j`, the side from corner `j` to the next, with that
/// tolerance in mm (spec E4-05, step 6, "File gap").
fn fixed_sides(
    cdt: &Cdt,
    t: [usize; 3],
    corners: &[[f64; 3]; 3],
    node_of: &[usize],
    cache: &EdgeCache<'_>,
    chord: f64,
) -> Vec<(usize, f64)> {
    piece_sides(cdt, t, corners, node_of)
        .iter()
        .filter_map(|s| {
            let gap = cache.piece_tolerance(s.piece);
            let len = (0..3)
                .map(|k| (s.p[k] - s.q[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            (gap > chord && len < piece_floor(gap)).then_some((s.from, gap))
        })
        .collect()
}

/// The boundary piece among triangle `t`'s sides that the surface bows away from so far that no interior point can
/// meet `chord` beside it, the longest (3D chord) if several, as step 6 asks a sliver's longest side (spec E4-05, step 6,
/// "Bowed piece"). A side's read is [`Plane::miss`] at its uv midpoint `M` against its 3D midpoint; a triangle on the
/// side with third corner `P` has its centroid at `P / 3 + 2 M / 3`, so step 6's centroids converge on `M` and the
/// triangle's miss on 2/3 of the read: the side is bowed when that is over `chord`. The read is
/// kept in `bows` by its two CDT vertices. A pole's singular segment (equal end nodes) is never one.
///
/// # Errors
/// `Error::Failed` when the surface cannot be evaluated.
#[allow(clippy::too_many_arguments)] // as `refine`
fn bowed_piece<P: Plane + ?Sized>(
    plane: &P,
    brep: &Brep,
    face: FaceId,
    cdt: &Cdt,
    t: [usize; 3],
    corners: &[[f64; 3]; 3],
    node_of: &[usize],
    chord: f64,
    bows: &mut HashMap<[usize; 2], f64, Fast>,
) -> Result<Option<[usize; 2]>, Error> {
    let mut best: Option<(f64, [usize; 2])> = None;
    for j in 0..3 {
        let k = (j + 1) % 3;
        let (a, b) = (
            FixedVertexHandle::from_index(t[j]),
            FixedVertexHandle::from_index(t[k]),
        );
        let Some(e) = cdt.get_edge_from_neighbors(a, b) else {
            continue;
        };
        if !cdt.is_constraint_edge(e.fix().as_undirected()) {
            continue;
        }
        let (na, nb) = (node_of[t[j]], node_of[t[k]]);
        if na == nb {
            continue;
        }
        let key = [t[j].min(t[k]), t[j].max(t[k])];
        let read = match bows.get(&key) {
            Some(&r) => r,
            None => {
                let (p, q) = (plane.corner_uv(cdt, t[j]), plane.corner_uv(cdt, t[k]));
                let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
                let g = [0, 1, 2].map(|d| (corners[j][d] + corners[k][d]) / 2.0);
                let r = plane.miss(brep, face, &[m, m, m], g)?;
                bows.insert(key, r);
                r
            }
        };
        let len = (0..3)
            .map(|d| (corners[j][d] - corners[k][d]).powi(2))
            .sum::<f64>();
        // The cascade's triangles tend to a miss of 2/3 of the read: past the chord, no interior point ends it.
        if 2.0 * read > 3.0 * chord && best.is_none_or(|(l, _)| len > l) {
            best = Some((len, crate::edges::piece_key(na, nb)));
        }
    }
    Ok(best.map(|(_, piece)| piece))
}

/// The sides of triangle `t` that are constraint edges of `cdt` (the boundary pieces), as [`Side`]s; one whose end
/// nodes are equal (a pole's singular segment) is never asked for, so it is left out.
fn piece_sides(cdt: &Cdt, t: [usize; 3], corners: &[[f64; 3]; 3], node_of: &[usize]) -> Vec<Side> {
    let mut out = Vec::new();
    for j in 0..3 {
        let k = (j + 1) % 3;
        let (a, b) = (
            FixedVertexHandle::from_index(t[j]),
            FixedVertexHandle::from_index(t[k]),
        );
        let Some(e) = cdt.get_edge_from_neighbors(a, b) else {
            continue;
        };
        if !cdt.is_constraint_edge(e.fix().as_undirected()) {
            continue;
        }
        let (na, nb) = (node_of[t[j]], node_of[t[k]]);
        if na != nb {
            out.push(Side {
                from: j,
                piece: crate::edges::piece_key(na, nb),
                p: corners[j],
                q: corners[k],
            });
        }
    }
    out
}

/// The boundary piece a triangle with the 3D circumcentre `c` asks to have split, or `None` (spec E4-05, step 6,
/// "Boundary-piece split"): among `sides`, the piece whose diametral sphere (diameter its chord) holds `c` deepest,
/// least squared distance from the sphere's centre over its squared radius, whether `c` lands in the face or outside
/// it; else, when `c` is `outside` the face, the side nearest `c` (3D distance to the segment); else none, and `c` is
/// inserted as any circumcentre.
///
/// Both tests are metric ones on `c`, itself a rounded point of `Surface::invert` or a chart lift, not topological
/// decisions on exact input, and `rumi-predicates` has no diametral-sphere predicate: they are plain float tests.
pub(crate) fn choose_piece(sides: &[Side], c: [f64; 3], outside: bool) -> Option<[usize; 2]> {
    let mut deepest: Option<(f64, [usize; 2])> = None;
    let mut nearest: Option<(f64, [usize; 2])> = None;
    for s in sides {
        let mid = [0, 1, 2].map(|k| 0.5 * (s.p[k] + s.q[k]));
        let r2 = (0..3).map(|k| (s.p[k] - s.q[k]).powi(2)).sum::<f64>() / 4.0;
        let d2 = (0..3).map(|k| (c[k] - mid[k]).powi(2)).sum::<f64>();
        if d2 < r2 && deepest.is_none_or(|d| d2 / r2 < d.0) {
            deepest = Some((d2 / r2, s.piece));
        }
        let pq = [0, 1, 2].map(|k| s.q[k] - s.p[k]);
        let pc = [0, 1, 2].map(|k| c[k] - s.p[k]);
        let len2 = pq.iter().map(|x| x * x).sum::<f64>();
        let along = if len2 > 0.0 {
            ((0..3).map(|k| pq[k] * pc[k]).sum::<f64>() / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dist2 = (0..3).map(|k| (pc[k] - along * pq[k]).powi(2)).sum::<f64>();
        if nearest.is_none_or(|n| dist2 < n.0) {
            nearest = Some((dist2, s.piece));
        }
    }
    deepest
        .or(nearest.filter(|_| outside))
        .map(|(_, piece)| piece)
}

/// The most passes of the flip pass ([`flip_pass`]); the 200th that still flips is `Failed` (spec E4-05, step 6,
/// "Flip pass"). A count, not a tolerance.
const FLIP_PASS_CAP: usize = 200;

/// The flip pass (spec E4-05, step 6, "Flip pass"), sized only: `tris` are the face's kept triangles as CDT vertex
/// indices (as [`kept`] returns them), and the result is the same list with some edges flipped. An interior edge
/// (shared by two triangles, not a constraint edge of `cdt`, so neither a boundary piece nor a plain face's seam
/// piece) is flipped when its two opposite angles, measured in 3D from the lifted corners, sum to over 180 degrees,
/// its quad is convex, and both new triangles' 3D centroids are within `chord` of the face by
/// [`rumi_brep::query::closest_point`] (a read that fails refuses the flip). A pole sliver (two corners at one node)
/// takes no part: it is kept as it is and none of its edges is flipped, as if it were already dropped. A flip adds no
/// node. Unsized (`params.sizing` `None`) it returns `tris` as it is.
///
/// # Errors
/// `Error::Failed` when the 200th pass still flips.
pub(crate) fn flip_pass(
    brep: &Brep,
    face: FaceId,
    cdt: &Cdt,
    tris: Vec<[usize; 3]>,
    node_of: &[usize],
    cache: &EdgeCache<'_>,
    params: &Params,
) -> Result<Vec<[usize; 3]>, Error> {
    if params.sizing.is_none() {
        return Ok(tris);
    }
    let fixed: HashSet<(usize, usize)> = cdt
        .undirected_edges()
        .filter(|e| e.is_constraint_edge())
        .map(|e| {
            let [a, b] = e.vertices().map(|v| v.fix().index());
            (a.min(b), a.max(b))
        })
        .collect();
    let positions = cache.positions();
    let at = |v: usize| xyz(positions[node_of[v]]);
    let mut sag = |t: &[usize; 3]| {
        let g = [0, 1, 2].map(|k| t.iter().map(|&v| at(v)[k]).sum::<f64>() / 3.0);
        let p = Point3 {
            x: rumi_core::units::Length::new(g[0]),
            y: rumi_core::units::Length::new(g[1]),
            z: rumi_core::units::Length::new(g[2]),
        };
        rumi_brep::query::closest_point(brep, face, p)
            .ok()
            .map(|c| c.distance.value())
    };
    flip_loop(
        tris,
        &fixed,
        node_of,
        &at,
        &mut sag,
        params.chord.length().value(),
        face.index(),
    )
}

/// [`flip_pass`] on plain data: `at` gives a CDT vertex's 3D position, `sag` the distance of a triangle's 3D centroid
/// from the face (`None` when it cannot be read), `fixed` the constraint edges as `(min, max)` vertex pairs.
fn flip_loop(
    mut tris: Vec<[usize; 3]>,
    fixed: &HashSet<(usize, usize)>,
    node_of: &[usize],
    at: &dyn Fn(usize) -> [f64; 3],
    sag: &mut dyn FnMut(&[usize; 3]) -> Option<f64>,
    chord: f64,
    face: usize,
) -> Result<Vec<[usize; 3]>, Error> {
    let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let is_sliver = |t: &[usize; 3]| {
        let n = t.map(|v| node_of[v]);
        n[0] == n[1] || n[1] == n[2] || n[0] == n[2]
    };
    // Directed edge -> (triangle, corner index of its start), for the triangles that take part.
    let mut dir: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    let add = |dir: &mut HashMap<(usize, usize), (usize, usize)>, i: usize, t: [usize; 3]| {
        for j in 0..3 {
            dir.insert((t[j], t[(j + 1) % 3]), (i, j));
        }
    };
    for (i, t) in tris.iter().enumerate() {
        if !is_sliver(t) {
            add(&mut dir, i, *t);
        }
    }
    // The pair of triangles an edge was refused on: it is asked again only when a neighbour changed them.
    let mut refused: HashMap<(usize, usize), ([usize; 3], [usize; 3])> = HashMap::new();
    for pass in 1..=FLIP_PASS_CAP {
        let mut flips = 0usize;
        let mut keys: Vec<(usize, usize)> = dir.keys().copied().filter(|&(a, b)| a < b).collect();
        keys.sort_unstable();
        for (a, b) in keys {
            if fixed.contains(&(a, b)) {
                continue;
            }
            let (Some(&(t1, j1)), Some(&(t2, j2))) = (dir.get(&(a, b)), dir.get(&(b, a))) else {
                continue;
            };
            let (c, d) = (tris[t1][(j1 + 2) % 3], tris[t2][(j2 + 2) % 3]);
            if c == d
                || node_of[c] == node_of[d]
                || dir.contains_key(&(c, d))
                || dir.contains_key(&(d, c))
            {
                continue;
            }
            let (pa, pb, pc, pd) = (at(a), at(b), at(c), at(d));
            // cot of the angle at `apex` between `x` and `y`: the two sum below zero when the angles sum over 180 degrees.
            let cot = |apex: [f64; 3], x: [f64; 3], y: [f64; 3]| {
                let (u, v) = (sub(x, apex), sub(y, apex));
                let n = cross(u, v);
                let len = dot(n, n).sqrt();
                (len > 0.0).then(|| dot(u, v) / len)
            };
            let (Some(cc), Some(cd)) = (cot(pc, pa, pb), cot(pd, pb, pa)) else {
                continue;
            };
            let sum = cc + cd;
            if sum.is_nan() || sum >= 0.0 {
                continue;
            }
            // The new diagonal must not itself have opposite angles over 180 degrees: else a non-planar quad (or
            // round-off on a cocircular one) lets the pair of flips undo each other and the pass never ends.
            let (Some(ca), Some(cb)) = (cot(pa, pd, pc), cot(pb, pc, pd)) else {
                continue;
            };
            let after = ca + cb;
            if after.is_nan() || after < 0.0 {
                continue;
            }
            let nrm = |x: [f64; 3], y: [f64; 3], z: [f64; 3]| cross(sub(y, x), sub(z, x));
            let (o1, o2) = (nrm(pa, pb, pc), nrm(pb, pa, pd));
            let old = [0, 1, 2].map(|k| o1[k] + o2[k]);
            let (n1, n2) = ([a, d, c], [d, b, c]);
            let (m1, m2) = (nrm(pa, pd, pc), nrm(pd, pb, pc));
            // A convex quad: both new triangles face the way the old pair did.
            if dot(m1, old) <= 0.0 || dot(m2, old) <= 0.0 {
                continue;
            }
            let state = (sorted(tris[t1]), sorted(tris[t2]));
            if refused.get(&(a, b)) == Some(&state) {
                continue;
            }
            let mut held = |t: &[usize; 3]| sag(t).is_some_and(|s| s <= chord);
            if !(held(&n1) && held(&n2)) {
                refused.insert((a, b), state);
                continue;
            }
            for t in [t1, t2] {
                let q = tris[t];
                for j in 0..3 {
                    dir.remove(&(q[j], q[(j + 1) % 3]));
                }
            }
            tris[t1] = n1;
            tris[t2] = n2;
            add(&mut dir, t1, n1);
            add(&mut dir, t2, n2);
            flips += 1;
        }
        if flips == 0 {
            return Ok(tris);
        }
        if pass == FLIP_PASS_CAP {
            return Err(Error::Failed {
                what: "mesh-surf face",
                detail: format!(
                    "face {face} still flips an edge after the pass cap of {FLIP_PASS_CAP}"
                ),
            });
        }
    }
    Ok(tris)
}

/// True when `at` is inside a face of `cdt` (not on an edge, a constraint included, or a vertex) that is one of
/// `live`, the kept triangles as sorted vertex indices. An earlier insertion may have re-cut a triangle, or
/// the point may fall into an excluded face; either way it is not inserted.
#[cfg(test)]
fn in_live_face<S: BuildHasher>(cdt: &Cdt, at: Point2<f64>, live: &HashSet<[usize; 3], S>) -> bool {
    live_at(cdt, cdt.locate(at), live)
}

/// [`in_live_face`], with spade's walk started at `near`, a vertex close to `at` (where `at` was found before this pass's
/// insertions, or a corner of the triangle whose centroid it is): the same answer, from fewer steps than spade's
/// last-used vertex in a large face. `refine`'s insertion test.
fn in_live_face_near<S: BuildHasher>(
    cdt: &Cdt,
    at: Point2<f64>,
    live: &HashSet<[usize; 3], S>,
    near: FixedVertexHandle,
) -> bool {
    live_at(cdt, cdt.locate_with_hint(at, near), live)
}

/// True when `at` is in a kept triangle of `cdt` taken as closed, one of `live`: inside one, or on a side that is not
/// a boundary piece and that a kept triangle has; spade's walk starts at `near`, as in [`in_live_face_near`]. This is
/// the boundary-piece split's "outside the face" test, negated (spec E4-05 step 6: `c` "is in no kept triangle";
/// ADR-0075): a right triangle's circumcentre is on its hypotenuse, inside the face, and is not read as off it. On a
/// boundary piece or a vertex it is. Which way spade names the edge does not matter: both of its sides are read.
/// `refine` does this inline (`locate_with_hint`, then [`kept_at`] on the position; for a chord-bad triangle's
/// circumcentre, that vertex starts the next pass's walk).
#[cfg(test)]
fn in_kept_triangle<S: BuildHasher>(
    cdt: &Cdt,
    at: Point2<f64>,
    live: &HashSet<[usize; 3], S>,
    near: FixedVertexHandle,
) -> bool {
    kept_at(cdt, cdt.locate_with_hint(at, near), live)
}

/// A vertex of where spade's walk ended (the face, the edge's start or the vertex), from which a later walk to a point
/// nearby starts; `None` for an empty triangulation.
fn near_of(cdt: &Cdt, position: PositionInTriangulation) -> Option<FixedVertexHandle> {
    match position {
        PositionInTriangulation::OnFace(f) => Some(cdt.face(f).vertices()[0].fix()),
        PositionInTriangulation::OnEdge(e) | PositionInTriangulation::OutsideOfConvexHull(e) => {
            Some(cdt.directed_edge(e).from().fix())
        }
        PositionInTriangulation::OnVertex(v) => Some(v),
        PositionInTriangulation::NoTriangulation => None,
    }
}

/// How `refine`'s insertion test reads a point: from the kept triangle (sorted) it was found strictly inside before the
/// pass's insertions (`None`: in none), or by a walk from this vertex.
#[derive(Clone, Copy)]
enum Test {
    Found(Option<[usize; 3]>),
    Walk(FixedVertexHandle),
}

/// The face's two-use pieces: the pieces two or more constraint edges of `cdt` carry, one at each end of the face's
/// period (its cut, or a seam edge's two trims; spec E4-05 step 3), as node keys ([`crate::edges::piece_key`]).
fn two_use_pieces(cdt: &Cdt, node_of: &[usize]) -> HashSet<[usize; 2]> {
    let mut seen: HashMap<[usize; 2], usize> = HashMap::new();
    for e in cdt.undirected_edges() {
        if !cdt.is_constraint_edge(e.fix()) {
            continue;
        }
        let [a, b] = e.vertices().map(|v| v.fix().index());
        let (Some(&na), Some(&nb)) = (node_of.get(a), node_of.get(b)) else {
            continue;
        };
        if na != nb {
            *seen.entry(crate::edges::piece_key(na, nb)).or_default() += 1;
        }
    }
    seen.into_iter()
        .filter(|&(_, n)| n >= 2)
        .map(|(k, _)| k)
        .collect()
}

/// Whether `at` is on a two-use piece (CR #3296's G): within `COINCIDENT`, in the CDT's plane (the face's step-4 plane,
/// mm on a cylinder and mm on average elsewhere), of a side of the kept triangle `t` that is a constraint edge carrying
/// one of `two_use`. A tolerance test on a point the exact walk already put inside `t`, not a topological decision.
fn on_two_use_side(
    cdt: &Cdt,
    t: [usize; 3],
    node_of: &[usize],
    two_use: &HashSet<[usize; 2]>,
    at: [f64; 2],
) -> bool {
    let v = |i: usize| FixedVertexHandle::from_index(i);
    let coincident = rumi_core::tolerance::COINCIDENT.length().value();
    (0..3).any(|j| {
        let (a, b) = (t[j], t[(j + 1) % 3]);
        let Some(e) = cdt.get_edge_from_neighbors(v(a), v(b)) else {
            return false;
        };
        let (Some(&na), Some(&nb)) = (node_of.get(a), node_of.get(b)) else {
            return false;
        };
        if !cdt.is_constraint_edge(e.fix().as_undirected())
            || !two_use.contains(&crate::edges::piece_key(na, nb))
        {
            return false;
        }
        let (p, q) = (cdt.vertex(v(a)).position(), cdt.vertex(v(b)).position());
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let len2 = dx * dx + dy * dy;
        let s = if len2 > 0.0 {
            (((at[0] - p.x) * dx + (at[1] - p.y) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (at[0] - p.x - s * dx).hypot(at[1] - p.y - s * dy) < coincident
    })
}

/// The piece a bad triangle asks for (spec E4-05 step 6 as amended by CR #3296): [`choose_piece`] with `c` outside the
/// face when it is off it or on a two-use piece (G); and none when `c` is off the face, in no diametral sphere, and the
/// nearest piece is a two-use piece `c` is not on (B: a point across the cut is the face's own one period over, and no
/// split of the cut brings it into the strip).
fn ask_for(
    sides: &[Side],
    centre: [f64; 3],
    outside: bool,
    on_two_use: bool,
    two_use: &HashSet<[usize; 2]>,
) -> Option<[usize; 2]> {
    let chosen = choose_piece(sides, centre, outside || on_two_use);
    let across = outside
        && !on_two_use
        && choose_piece(sides, centre, false).is_none()
        && chosen.is_some_and(|p| two_use.contains(&p));
    if across { None } else { chosen }
}

/// Whether the angle loop's "no lower" end is reached (spec E4-05 step 6, CR #3332): `flat` counts the angle-only passes
/// in a row whose count under the floor, `under`, is no lower than the last such pass's, `last_under`; a lower count
/// resets it, and the end is the `MESH_FLOOR_PATIENCE`th such pass in a row.
fn angle_loop_ends(flat: &mut usize, under: usize, last_under: usize) -> bool {
    if under >= last_under {
        *flat += 1;
    } else {
        *flat = 0;
    }
    *flat >= rumi_core::tolerance::MESH_FLOOR_PATIENCE
}

/// `position`, where spade found `at`, read as on a vertex of the triangle it is in when `at` is within `COINCIDENT` of
/// it in the CDT's plane (as [`on_two_use_side`] measures): a node there would be one the finished surface is refused
/// for. A tolerance test on a point the exact walk already put in the triangle, not a topological decision.
fn on_near_vertex(
    cdt: &Cdt,
    position: PositionInTriangulation,
    at: [f64; 2],
) -> PositionInTriangulation {
    let PositionInTriangulation::OnFace(h) = position else {
        return position;
    };
    let coincident = rumi_core::tolerance::COINCIDENT.length().value();
    cdt.face(h)
        .vertices()
        .into_iter()
        .find(|v| {
            let p = v.position();
            (at[0] - p.x).hypot(at[1] - p.y) <= coincident
        })
        .map_or(position, |v| PositionInTriangulation::OnVertex(v.fix()))
}

/// The kept triangle (one of `live`, sorted) that `position` is strictly inside, or `None` (on a side or a vertex, off
/// the face, or in a triangle not kept): [`live_at`]'s answer, with the triangle.
fn found_in_kept<S: BuildHasher>(
    cdt: &Cdt,
    position: PositionInTriangulation,
    live: &HashSet<[usize; 3], S>,
) -> Option<[usize; 3]> {
    let PositionInTriangulation::OnFace(h) = position else {
        return None;
    };
    let t = sorted(cdt.face(h).vertices().map(|v| v.fix().index()));
    live.contains(&t).then_some(t)
}

/// True when the vertices `t` are a face of `cdt`: the face on one side of the edge `t[0]` to `t[1]` has `t[2]` as its
/// third vertex. Kept triangles do not overlap and a triangle is its region, so a point found strictly inside kept
/// triangle `t` before some insertions is strictly inside a kept triangle after them exactly when this holds.
fn still_a_face(cdt: &Cdt, t: [usize; 3]) -> bool {
    let v = |i: usize| FixedVertexHandle::from_index(i);
    cdt.get_edge_from_neighbors(v(t[0]), v(t[1]))
        .is_some_and(|e| {
            [e, e.rev()]
                .iter()
                .any(|d| d.opposite_vertex().is_some_and(|o| o.fix().index() == t[2]))
        })
}

/// [`in_kept_triangle`] at a position spade has already located, so a caller that also needs [`live_at`] walks once.
fn kept_at<S: BuildHasher>(
    cdt: &Cdt,
    position: PositionInTriangulation,
    live: &HashSet<[usize; 3], S>,
) -> bool {
    match position {
        PositionInTriangulation::OnEdge(e) if !cdt.is_constraint_edge(e.as_undirected()) => {
            let d = cdt.directed_edge(e);
            [d.face(), d.rev().face()].into_iter().any(|f| {
                f.as_inner()
                    .is_some_and(|f| live.contains(&sorted(f.vertices().map(|v| v.fix().index()))))
            })
        }
        position => live_at(cdt, position, live),
    }
}

fn live_at<S: BuildHasher>(
    cdt: &Cdt,
    position: PositionInTriangulation,
    live: &HashSet<[usize; 3], S>,
) -> bool {
    let PositionInTriangulation::OnFace(h) = position else {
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
fn normals_differ(brep: &Brep, face: FaceId, uv: &[[Param; 2]], angle: f64) -> bool {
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

/// The shortest boundary piece step 6 splits, in mm, for a piece of an edge of tolerance `tol` mm (spec E4-05, step 6,
/// "Smallest piece", CR #3377): `MESH_MIN_PIECE`, or `tol / tan(MESH_PIECE_TURN)` when that is longer. Under it, the
/// edge's own tolerance can turn the piece by more than `MESH_PIECE_TURN`, so splitting it chases the file's noise:
/// on NIST stc_10 ap242-e2 the asks went down to 1.2 um on edges of tolerance 1.9 and 4.1 um, and pieces split that far
/// leave nodes that read as one point in the volume mesher.
pub(crate) fn piece_floor(tol: f64) -> f64 {
    let turn = rumi_core::tolerance::MESH_PIECE_TURN.radians();
    rumi_core::tolerance::MESH_MIN_PIECE
        .length()
        .value()
        .max(tol / turn.tan())
}

/// True when the smallest angle of the kept triangle `t` (lifted corners `corners`), at the corner opposite its
/// shortest 3D side, lies between two constraint edges that are both its sides: the angle is the corner's input angle,
/// and no split of a piece or point inside lifts it (spec E4-05, step 6, "Input corner", CR #3377; Ruppert 1995,
/// Shewchuk 2002). Such a triangle is not bad by angle.
fn at_input_corner(cdt: &Cdt, t: [usize; 3], corners: &[[f64; 3]; 3]) -> bool {
    let len2 = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>();
    // Side j joins corners j and j + 1, so corner k is between sides k and k + 2 and opposite side k + 1.
    let sides = [0, 1, 2].map(|j| len2(corners[j], corners[(j + 1) % 3]));
    let shortest = (0..3)
        .min_by(|&a, &b| sides[a].total_cmp(&sides[b]))
        .expect("three sides");
    let k = (shortest + 2) % 3;
    let constraint = |j: usize| {
        let (a, b) = (
            FixedVertexHandle::from_index(t[j]),
            FixedVertexHandle::from_index(t[(j + 1) % 3]),
        );
        cdt.get_edge_from_neighbors(a, b)
            .is_some_and(|e| cdt.is_constraint_edge(e.fix().as_undirected()))
    };
    constraint(k) && constraint((k + 2) % 3)
}

/// The smallest angle, in radians, and the circumcentre of the 3D triangle `p`; `None` for a degenerate one
/// (zero or non-finite area). The smallest angle is opposite the shortest side: `sin(angle) = shortest / (2 R)`
/// with the circumradius `R = |ab| |ac| |bc| / (2 |ab x ac|)`; the circumcentre is
/// `a + (|ac|^2 (n x ab) + |ab|^2 (ac x n)) / (2 |n|^2)` with `n = ab x ac` (Shewchuk 2002, Delaunay refinement).
fn triangle_angle_and_circumcentre(p: [[f64; 3]; 3]) -> Option<(f64, [f64; 3])> {
    let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let len2 = |a: [f64; 3]| a.iter().map(|x| x * x).sum::<f64>();
    let (ab, ac, bc) = (sub(p[1], p[0]), sub(p[2], p[0]), sub(p[2], p[1]));
    let n = cross(ab, ac);
    let nn = len2(n);
    if nn == 0.0 || !nn.is_finite() {
        return None;
    }
    let shortest = len2(ab).min(len2(ac)).min(len2(bc)).sqrt();
    let radius = (len2(ab) * len2(ac) * len2(bc)).sqrt() / (2.0 * nn.sqrt());
    let angle = (shortest / (2.0 * radius)).clamp(0.0, 1.0).asin();
    let (x, y) = (cross(n, ab), cross(ac, n));
    let centre = [0, 1, 2].map(|k| p[0][k] + (len2(ac) * x[k] + len2(ab) * y[k]) / (2.0 * nn));
    Some((angle, centre))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::size_field::SizeField;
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
        // The patch is a rational quadratic arc, whose speed in u varies by under 0.1% from R (the bound asserted).
        assert!(
            (su / RC - 1.0).abs() < rumi_core::tolerance::ROUNDED_3DP.ratio().value()
                && (sv - 1.0).abs() < rumi_core::tolerance::NURBS_ORACLE.ratio().value(),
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
        let (raw, scaled) = (
            min_angle(UvScale::unscaled(&brep, f).unwrap()),
            min_angle(scale),
        );
        assert!(
            scaled > raw,
            "smallest 3D angle: scaled {scaled}, unscaled {raw}"
        );
    }

    /// oracle: closed form. Vertices a=(-1,0,0), b=(1,0,0), c=(0,0.3,0), d=(0,-0.3,0): the angles opposite the edge
    /// ab are each 2 atan(1/0.3) = 147 degrees, 294 in all (over 180), and the quad is convex, so ab flips to cd.
    /// The sag is a stand-in: `far` per triangle that has the new diagonal cd, `near` on every other.
    #[test]
    fn flip_past_the_chord_is_refused() {
        let chord = rumi_core::tolerance::MESH_CHORD.length().value();
        let pts = [
            [-1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.3, 0.0],
            [0.0, -0.3, 0.0],
        ];
        let flipped = vec![[0, 3, 2], [3, 1, 2]];
        let old = vec![[0, 1, 2], [1, 0, 3]];
        let run = |pts: [[f64; 3]; 4],
                   tris: Vec<[usize; 3]>,
                   fixed: &[(usize, usize)],
                   sag: &mut dyn FnMut(&[usize; 3]) -> Option<f64>| {
            let fixed: HashSet<(usize, usize)> = fixed.iter().copied().collect();
            flip_loop(tris, &fixed, &[0, 1, 2, 3], &|v| pts[v], sag, chord, 0).unwrap()
        };
        let near = |_: &[usize; 3]| Some(0.001);
        // The longer diagonal case: a new triangle on the diagonal cd sags past the chord, so the edge is left.
        let across = |t: &[usize; 3]| {
            Some(if t.contains(&2) && t.contains(&3) {
                0.02
            } else {
                0.001
            })
        };
        // Both new triangles sit within the chord: the flip is made.
        assert_eq!(run(pts, old.clone(), &[], &mut { near }), flipped);
        assert_eq!(
            run(pts, old.clone(), &[], &mut { across }),
            old,
            "flipped past the chord"
        );
        // A read that fails refuses the flip.
        assert_eq!(
            run(pts, old.clone(), &[], &mut |_| None),
            old,
            "flipped on a failed read"
        );
        // A constraint edge (a boundary piece, or a plain face's seam piece) is never flipped.
        assert_eq!(
            run(pts, old.clone(), &[(0, 1)], &mut { near }),
            old,
            "flipped a constraint edge"
        );
        // An edge of one triangle only is a boundary.
        assert_eq!(run(pts, vec![old[0]], &[], &mut { near }), vec![old[0]]);
        // A non-convex quad: d on c's side of ab, so a new triangle faces against the old pair.
        let bent = [pts[0], pts[1], pts[2], [1.1, 0.4, 0.0]];
        assert_eq!(
            run(bent, old.clone(), &[], &mut { near }),
            old,
            "flipped a non-convex quad"
        );
        // A pole sliver (two corners at one node) takes no part: its edge is not flipped.
        let nodes = [0, 1, 2, 2];
        let sliver = flip_loop(
            vec![[0, 1, 2], [1, 0, 3]],
            &HashSet::new(),
            &nodes,
            &|v| pts[v],
            &mut { near },
            chord,
            0,
        )
        .unwrap();
        assert_eq!(sliver, vec![[0, 1, 2], [1, 0, 3]]);
    }

    /// oracle: closed form, as above. A square-ish pair whose angles sum to under 180 degrees (a Delaunay edge) is kept.
    #[test]
    fn a_delaunay_edge_is_not_flipped() {
        let pts = [
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.5, 0.0],
            [1.0, 0.5, 0.0],
        ];
        let tris = vec![[0, 1, 3], [1, 0, 2]];
        let out = flip_loop(
            tris.clone(),
            &HashSet::new(),
            &[0, 1, 2, 3],
            &|v| pts[v],
            &mut |_| Some(0.0),
            rumi_core::tolerance::MESH_CHORD.length().value(),
            0,
        )
        .unwrap();
        assert_eq!(out, tris);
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

    /// Given a face said to have one point more on its boundary than allowed; when it is to be refined; then it is refused by its name and
    /// the limit: the default's, also under a smaller number of the caller's, or the caller's larger one.
    /// oracle: property the larger of `DEFAULT_FACE_BUDGET` and `Params::max_points_per_face`
    #[test]
    fn a_boundary_of_too_many_points_is_refused() {
        let (brep, f, vs) = octant(false);
        for (most, limit) in [(5, 100_000), (100_000, 100_000), (150_000, 150_000)] {
            let p = params(0.05, most);
            let mut cache = EdgeCache::new(&brep, vs.clone(), &p);
            let mut plane = UvScale::unscaled(&brep, f).unwrap();
            let (mut cdt, mut node_of) = (Cdt::new(), Vec::new());
            let refused = run(
                &brep,
                f,
                &mut cdt,
                &mut plane,
                &mut node_of,
                limit + 1,
                &mut cache,
                &p,
            );
            let error = refused.unwrap_err().to_string();
            let text = format!("face {}: over {limit} points on its boundary", f.index());
            assert!(error.contains(&text), "{error}");
        }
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
        let mut scale = UvScale::of_face(&brep, f, ([0.0, 0.0], [ARC, HEIGHT])).unwrap();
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
            &mut scale,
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
            assert!(
                (r - RC).abs() < rumi_core::tolerance::COINCIDENT.length().value(),
                "vertex {i} at radius {r}"
            );
        }
        // spade's bound, in the scaled plane.
        let bound = 1.5 * 3f64.sqrt() / 4.0 * 25.0;
        for t in kept(&mut cdt) {
            let p = t.map(|i| cdt.vertex(FixedVertexHandle::from_index(i)).position());
            let a = 0.5
                * ((p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[1].y - p[0].y) * (p[2].x - p[0].x))
                    .abs();
            assert!(
                a <= bound * (1.0 + rumi_core::tolerance::NURBS_ORACLE.ratio().value()),
                "area {a} over {bound}"
            );
        }
        // A second call has nothing to add.
        let again = size(
            &brep,
            f,
            &mut cdt,
            &mut scale,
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
            &brep, f, &mut cdt2, &mut scale, &mut node2, boundary, &mut cache, &tight,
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
            &mut scale,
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
    #[test]
    fn a_point_on_an_edge_between_two_kept_triangles_is_in_the_face() {
        // oracle: closed form, spec E4-05 step 6 ("is in no kept triangle"). Row hypotenuse (ADR-0075): a right
        // triangle's circumcentre is the midpoint of its hypotenuse. Where that side is not a boundary piece it is
        // shared with another kept triangle, so the point is in a kept (closed) triangle and in the face. Read as
        // outside, the triangle asked for its nearest piece round after round (NIST ftc_08's cylinder faces, at the
        // round cap). The unit square's centre is on its one diagonal; the answer is the same from every start vertex.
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
        let centre = Point2::new(0.5, 0.5);
        assert!(matches!(
            cdt.locate(centre),
            PositionInTriangulation::OnEdge(_)
        ));
        let one: HashSet<[usize; 3]> = live.iter().take(1).copied().collect();
        for v in 0..cdt.num_vertices() {
            let near = FixedVertexHandle::from_index(v);
            assert!(in_kept_triangle(&cdt, centre, &live, near), "from {v}");
            assert!(
                in_kept_triangle(&cdt, centre, &one, near),
                "one kept side is enough, from {v}"
            );
            assert!(
                !in_kept_triangle(&cdt, centre, &HashSet::new(), near),
                "from {v}"
            );
            // On a boundary piece, or off the square, it is not.
            assert!(
                !in_kept_triangle(&cdt, Point2::new(0.5, 0.0), &live, near),
                "from {v}"
            );
            assert!(
                !in_kept_triangle(&cdt, Point2::new(2.0, 0.5), &live, near),
                "from {v}"
            );
        }
        // No point is inserted off `OnFace` (step 6d): the insertion test is unchanged.
        assert!(!in_live_face(&cdt, centre, &live));
    }

    #[test]
    fn the_inside_test_seeded_at_any_vertex_agrees_with_the_unseeded_one() {
        // oracle: property. Row step6-speed: the inside test of a bad triangle's circumcentre walks spade's CDT from a
        // corner of that triangle (`in_live_face_near`) instead of from spade's last-used vertex; a point's position in
        // the CDT does not depend on where the walk starts, so the answer is the same. On NIST ctc_04 the unseeded walk
        // was most of step 6's time on its large cylinder faces. A constrained 10 by 10 square with 60 scattered points
        // (a fixed linear congruential sequence), queried at 400 points from every vertex.
        let mut cdt = Cdt::new();
        let hs: Vec<_> = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]]
            .iter()
            .map(|p| cdt.insert(Point2::new(p[0], p[1])).unwrap())
            .collect();
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        let mut state = 12_345u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..60 {
            let (x, y) = (0.5 + 9.0 * next(), 0.5 + 9.0 * next());
            cdt.insert(Point2::new(x, y)).unwrap();
        }
        let tris = kept(&mut cdt);
        // Every other kept triangle is live, so both answers occur.
        let live: HashSet<[usize; 3]> = tris.iter().step_by(2).map(|t| sorted(*t)).collect();
        let (mut inside, mut outside) = (0, 0);
        for _ in 0..400 {
            let at = Point2::new(-1.0 + 12.0 * next(), -1.0 + 12.0 * next());
            let want = in_live_face(&cdt, at, &live);
            if want {
                inside += 1;
            } else {
                outside += 1;
            }
            for v in 0..cdt.num_vertices() {
                assert_eq!(
                    in_live_face_near(&cdt, at, &live, FixedVertexHandle::from_index(v)),
                    want,
                    "{at:?} seeded at vertex {v}"
                );
            }
        }
        assert!(
            inside > 50 && outside > 50,
            "{inside} inside, {outside} outside"
        );
    }

    #[test]
    fn each_triangle_is_read_against_the_chord_once() {
        // oracle: property. Row step6-speed: a triangle's chord read is a function of its three corners, which no later
        // insertion moves, so `refine` reads each triangle once and keeps the answer while the triangle stays; a chart
        // face's read is `closest_point` (about 1 ms), and re-reading every kept triangle on each pass was most of NIST
        // ctc_04's time. A stand-in plane (the mm plane z = 0) whose miss is a triangle's area over 20, against a chord
        // of 1, refines the 20 mm square for several passes; each (uv, centroid) it is asked about is asked once.
        use std::cell::RefCell;
        let (brep, f) = cylinder_face();
        struct Counting(RefCell<HashMap<Vec<u64>, usize>>);
        impl Plane for Counting {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                uv: &[[f64; 2]; 3],
                g: [f64; 3],
            ) -> Result<f64, Error> {
                let key = uv.iter().flatten().chain(&g).map(|x| x.to_bits()).collect();
                *self.0.borrow_mut().entry(key).or_default() += 1;
                let (a, b, c) = (uv[0], uv[1], uv[2]);
                let area =
                    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0;
                Ok(area / 20.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let p = Params {
            chord: DistTol::new(Length::new(1.0)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: None,
        };
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = [[0., 0.], [20., 0.], [20., 20.], [0., 20.]]
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        let mut plane = Counting(RefCell::new(HashMap::new()));
        refine(
            &brep,
            f,
            &mut cdt,
            &mut plane,
            &mut node_of,
            4,
            &mut cache,
            &p,
        )
        .unwrap();
        assert!(
            cdt.num_vertices() > 20,
            "{} vertices: the square was not refined over several passes",
            cdt.num_vertices()
        );
        let reads = plane.0.into_inner();
        let twice = reads.values().filter(|&&n| n > 1).count();
        assert_eq!(
            twice,
            0,
            "{twice} of {} triangles read more than once",
            reads.len()
        );
    }

    /// A flat face in its own plane, z = 0, in mm.
    struct Flat;
    impl Plane for Flat {
        fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
            let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
            [p.x, p.y]
        }
        fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
            [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
        }
        fn miss(&self, _: &Brep, _: FaceId, _: &[[f64; 2]; 3], _: [f64; 3]) -> Result<f64, Error> {
            Ok(0.0)
        }
        fn place(&self, _: &Brep, _: FaceId, _: &[[f64; 2]; 3], c: [f64; 3]) -> Option<[f64; 2]> {
            Some([c[0], c[1]])
        }
        fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
            false
        }
        fn lift_new(
            &mut self,
            _: &Brep,
            _: FaceId,
            cdt: &Cdt,
            node_of: &mut Vec<usize>,
            cache: &mut EdgeCache<'_>,
        ) -> Result<(), Error> {
            for i in node_of.len()..cdt.num_vertices() {
                let [x, y] = self.corner_uv(cdt, i);
                node_of.push(cache.add_node(pt(x, y, 0.0)));
            }
            Ok(())
        }
    }

    /// Given a flat 60 x 20 mm face (the mm plane z = 0) in 1 mm pieces, no longer than the field anywhere (as step 2
    /// leaves them), h = 10 mm, and a feature point of size 1 mm in it; when steps 5 and 6 run on it; then `grade`
    /// refines it round the point over several passes, and the field is read once at each triangle's centroid, however
    /// many passes the triangle stays for.
    /// oracle: property a triangle's too-big verdict is a function of its three corners, which no insertion moves, so
    /// reading it again cannot change it
    #[test]
    fn each_triangle_is_read_against_the_size_field_once() {
        let h = 10.0;
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(h)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(h),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
        };
        let ring: Vec<[f64; 2]> = (0..60)
            .map(|k| [k as f64, 0.])
            .chain((0..20).map(|k| [60., k as f64]))
            .chain((0..60).map(|k| [60. - k as f64, 20.]))
            .chain((0..20).map(|k| [0., 20. - k as f64]))
            .collect();
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        cache.field = Some(SizeField::new(
            vec![[23.0, 11.0, 0.0]],
            vec![1.0],
            h,
            rumi_core::tolerance::GRADE_SLOPE.value(),
        ));
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = ring
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..ring.len() {
            cdt.add_constraint(hs[k], hs[(k + 1) % ring.len()]);
        }
        run(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            ring.len(),
            &mut cache,
            &p,
        )
        .unwrap();
        let mut reads: HashMap<[u64; 3], usize> = HashMap::new();
        for at in cache.field.as_ref().unwrap().reads.at.borrow().iter() {
            *reads.entry(*at).or_default() += 1;
        }
        // Every triangle left was read, and so were ones refined away since: `grade` went over the face more than once.
        let left = kept(&mut cdt);
        assert!(
            reads.len() > left.len(),
            "{} triangles read, {} left",
            reads.len(),
            left.len()
        );
        for t in left {
            let c = t.map(|i| xyz(cache.positions()[node_of[i]]));
            let g = [0, 1, 2].map(|k| ((c[0][k] + c[1][k] + c[2][k]) / 3.0).to_bits());
            assert!(reads.contains_key(&g), "triangle {t:?} was never read");
        }
        let twice = reads.values().filter(|&&n| n > 1).count();
        assert_eq!(
            twice,
            0,
            "{twice} of {} triangles read more than once",
            reads.len()
        );
    }

    /// Given a flat 1 x 1 mm square of two triangles, both too big for the field on their diagonal alone; when `grade` runs
    /// on it; then it adds one point: the first centroid re-cuts both triangles into four with no side over 1 mm, so the
    /// second triangle, no longer there, gives none.
    /// oracle: closed-form the diagonal is 2^0.5 mm; the field at a centroid, 0.236 mm from the middle, is 0.8 + 0.35 x
    /// 0.236 = 0.883 mm, times `MESH_GRADE_TOO_BIG` 1.248 mm, between 1 and 2^0.5; a centroid is inside the square's circle
    #[test]
    fn a_triangle_an_earlier_centroid_recut_gives_no_centroid() {
        let h = 10.0;
        let (brep, f) = cylinder_face();
        let p = Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(h),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        cache.field = Some(SizeField::new(
            vec![[0.5, 0.5, 0.0]],
            vec![0.8],
            h,
            rumi_core::tolerance::GRADE_SLOPE.value(),
        ));
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]].map(|c| {
            node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
            insert_uv(&mut cdt, c[0], c[1]).unwrap()
        });
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        let added = grade(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            4,
            &mut cache,
            &p,
            &mut Graded::default(),
        )
        .unwrap();
        assert_eq!(added, 1);
    }

    /// Given a flat 60 x 20 mm face in 1 mm pieces but for one of 20 mm in the middle of its bottom, and a feature point of
    /// size 1 mm by that piece; when `grade` runs on it alone; then it ends within 5,000 points, the piece is still whole,
    /// and every triangle left too big has its centroid in the piece's diametral circle.
    /// oracle: property a boundary piece is split in every face that has it or in none (spec E4-05, step 6), so a face's
    /// own points neither cut it nor close on it (Ruppert 1995: no vertex goes inside a segment's diametral circle)
    #[test]
    fn grading_leaves_a_boundary_piece_longer_than_the_field_whole() {
        let h = 10.0;
        let (brep, f) = cylinder_face();
        let p = Params {
            max_points_per_face: 5_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(h),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        let ring: Vec<[f64; 2]> = (0..=20)
            .chain(40..60)
            .map(|k| [k as f64, 0.])
            .chain((0..20).map(|k| [60., k as f64]))
            .chain((0..60).map(|k| [60. - k as f64, 20.]))
            .chain((0..20).map(|k| [0., 20. - k as f64]))
            .collect();
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let slope = rumi_core::tolerance::GRADE_SLOPE.value();
        let field = || SizeField::new(vec![[30.0, 1.0, 0.0]], vec![1.0], h, slope);
        cache.field = Some(field());
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = ring
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..ring.len() {
            cdt.add_constraint(hs[k], hs[(k + 1) % ring.len()]);
        }
        let added = grade(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            ring.len(),
            &mut cache,
            &p,
            &mut Graded::default(),
        )
        .expect("ends within its budget");
        assert!(added > 0);
        assert!(
            cdt.get_edge_from_neighbors(hs[20], hs[21])
                .is_some_and(|e| cdt.is_constraint_edge(e.fix().as_undirected())),
            "the 20 mm piece is cut"
        );
        let too_big = rumi_core::tolerance::MESH_GRADE_TOO_BIG.value();
        for t in kept(&mut cdt) {
            let c = t.map(|i| xyz(cache.positions()[node_of[i]]));
            let side = |j: usize| {
                let (a, b) = (c[j], c[(j + 1) % 3]);
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
            };
            let longest = side(0).max(side(1)).max(side(2));
            let g = [0, 1, 2].map(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0);
            let hs = field().at(g);
            let in_circle = (g[0] - 30.0).powi(2) + g[1].powi(2) < 100.0;
            assert!(
                hs >= h || longest <= too_big * hs || in_circle,
                "a side of {longest} mm where the field is {hs} mm"
            );
        }
    }

    #[test]
    fn a_triangle_on_a_piece_the_surface_bows_away_from_asks_for_the_piece() {
        // oracle: closed-form. Flat faces (#3294), ftc_07 rd's face 108: a boundary piece whose uv segment the surface
        // bows away from, past the chord, leaves every triangle on it chord-bad at any size: with the piece's ends A and
        // B, the centroid of (P, A, B) is P / 3 + 2 M / 3 (M the piece's uv midpoint), so step 6's centroids converge on
        // M and the triangle's miss on 2/3 of the piece's own, |S(M) - (A + B) / 2|; only the piece's split ends it.
        // The stand-in surface S(u, v) = (u, v, 3 sin(pi u / 20) (1 - v / 20)) on the 20 mm square has a straight 3D
        // bottom piece from (0, 0, 0) to (20, 0, 0) and S(10, 0) = (10, 0, 3): its own miss is 3 mm, against a chord of
        // 1 mm, and the cascade's triangles miss by about 3 (2/3) = 2 mm in the limit (S(M) against G = (S(M) + A + B) / 3).
        // The left, top and right pieces lie on the surface. So refine asks for the bottom piece and inserts no point
        // within 1 mm of it.
        let (brep, f) = cylinder_face();
        let s = |u: f64, v: f64| {
            [
                u,
                v,
                3.0 * (std::f64::consts::PI * u / 20.0).sin() * (1.0 - v / 20.0),
            ]
        };
        struct Bowed;
        impl Plane for Bowed {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                uv: &[[f64; 2]; 3],
                g: [f64; 3],
            ) -> Result<f64, Error> {
                let c = [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0);
                let z = 3.0 * (std::f64::consts::PI * c[0] / 20.0).sin() * (1.0 - c[1] / 20.0);
                Ok(((c[0] - g[0]).powi(2) + (c[1] - g[1]).powi(2) + (z - g[2]).powi(2)).sqrt())
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Option<[f64; 2]> {
                None
            }
            fn tiny(&self, cdt: &Cdt, t: [usize; 3], min_edge: f64) -> bool {
                let uv = t.map(|i| self.corner_uv(cdt, i));
                (0..3).any(|k| {
                    (uv[k][0] - uv[(k + 1) % 3][0]).hypot(uv[k][1] - uv[(k + 1) % 3][1]) < min_edge
                })
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [u, v] = self.corner_uv(cdt, i);
                    let z = 3.0 * (std::f64::consts::PI * u / 20.0).sin() * (1.0 - v / 20.0);
                    node_of.push(cache.add_node(pt(u, v, z)));
                }
                Ok(())
            }
        }
        let p = Params {
            chord: DistTol::new(Length::new(1.0)),
            angle: rumi_core::tolerance::AngTol::new(std::f64::consts::FRAC_PI_2).unwrap(),
            max_points_per_face: 100_000,
            sizing: None,
        };
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let ring = [[0., 0.], [20., 0.], [20., 20.], [0., 20.]];
        let hs: Vec<_> = ring
            .iter()
            .map(|c| {
                let q = s(c[0], c[1]);
                node_of.push(cache.add_node(pt(q[0], q[1], q[2])));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        let bottom = crate::edges::piece_key(node_of[0], node_of[1]);
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Bowed,
            &mut node_of,
            4,
            &mut cache,
            &p,
        )
        .unwrap();
        let near: Vec<[f64; 2]> = (4..cdt.num_vertices())
            .map(|i| Bowed.corner_uv(&cdt, i))
            .filter(|q| q[1] < 1.0)
            .collect();
        assert!(
            near.is_empty(),
            "{} points inserted within 1 mm of the bowed piece, the first {:?}",
            near.len(),
            near.first()
        );
        assert!(
            cache.take_asks().contains(&bottom),
            "the bowed piece was not asked for"
        );
    }

    #[test]
    fn a_face_that_asks_keeps_refining_and_asks_for_the_pieces_of_later_passes() {
        // oracle: property, spec E4-05 step 6, "Boundary-piece split" as CR #3150 amends it. A face that asks keeps
        // running step 6: it inserts the points of the triangles that do not ask and skips the ones that do, until no
        // more can be inserted; then it gives all its asks to the round. So the round's asks hold the first pass's and
        // more (pieces that only a later pass's triangles reach), and points were inserted after the first ask. On a stand-in plane (the mm plane z = 0, exact circumcentres) a 60 by 20 mm
        // rectangle with the point (11, 10) near its bottom-left (four triangles under a 40-degree floor, whose
        // circumcentres encroach the pieces) and a skinny fan of interior points on the right (triangles whose
        // circumcentres are inside the face, in no piece's sphere).
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(10.0)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(40f64.to_radians()),
            }),
        };
        struct Flat;
        impl Plane for Flat {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(0.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        // The boundary in 10 mm pieces, counter-clockwise, then the interior points.
        let ring: Vec<[f64; 2]> = (0..6)
            .map(|k| [10. * k as f64, 0.])
            .chain((0..2).map(|k| [60., 10. * k as f64]))
            .chain((0..6).map(|k| [60. - 10. * k as f64, 20.]))
            .chain((0..2).map(|k| [0., 20. - 10. * k as f64]))
            .collect();
        let interior = [[11., 10.], [40., 10.], [44., 10.6], [48., 9.5], [52., 10.4]];
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = ring
            .iter()
            .chain(&interior)
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..ring.len() {
            cdt.add_constraint(hs[k], hs[(k + 1) % ring.len()]);
        }
        // The pieces the first pass asks for: those of the triangles under the floor in the CDT as given.
        let floor = 40f64.to_radians();
        let asks_of = |cdt: &mut Cdt, cache: &EdgeCache<'_>, node_of: &[usize]| {
            let tris = kept(cdt);
            let live: HashSet<[usize; 3]> = tris.iter().map(|t| sorted(*t)).collect();
            let mut asks = std::collections::BTreeSet::new();
            for t in &tris {
                let corners = t.map(|i| xyz(cache.positions()[node_of[i]]));
                let Some((smallest, centre)) = triangle_angle_and_circumcentre(corners) else {
                    continue;
                };
                if smallest >= floor {
                    continue;
                }
                let near = FixedVertexHandle::from_index(t[0]);
                let outside =
                    !in_kept_triangle(cdt, Point2::new(centre[0], centre[1]), &live, near);
                let sides = piece_sides(cdt, *t, &corners, node_of);
                asks.extend(choose_piece(&sides, centre, outside));
            }
            asks
        };
        let first = asks_of(&mut cdt, &cache, &node_of);
        assert!(!first.is_empty(), "the first pass asks for nothing");
        let start = cdt.num_vertices();
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            ring.len(),
            &mut cache,
            &p,
        )
        .unwrap();
        assert!(
            cdt.num_vertices() > start,
            "nothing was inserted: the face stopped at its first ask"
        );
        let all = cache.take_asks();
        assert!(
            all.is_superset(&first) && all.len() > first.len(),
            "the round's asks {all:?} are not more than the first pass's {first:?}"
        );
    }

    #[test]
    fn bad_by_angle_inserts_the_circumcentre() {
        // oracle: closed form. On the cylinder r 100 the foot of a 3D point (x, y, z) is (100 (x, y) / |(x, y)|, z).
        // The face is the 20 mm square patch (a 0.2 rad arc, 20 mm tall); chord and angle are loose, so a triangle is
        // bad by the angle rule alone. (1) A centre point makes four right isosceles triangles (45 degrees) whose
        // circumcentres are the midpoints of the four constraint edges: with the floor at 50 degrees every one is bad
        // and none is inserted. (2) Two interior points, at (10.6, 4.3) and (13, 10.5) mm in the square, make one triangle of 19.8 degrees
        // whose circumcentre is inside the face: with the floor at 20 degrees the first point inserted is its foot.
        let (brep, f) = cylinder_face();
        let loose = |floor_deg: f64| Params {
            chord: DistTol::new(Length::new(10.0)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(floor_deg.to_radians()),
            }),
        };
        let mut scale = UvScale::of_face(&brep, f, ([0.0, 0.0], [ARC, HEIGHT])).unwrap();
        let surface = brep.surface(brep.face(f).surface);
        // The ring's corners, then the interior points, in uv (u in arc length / RC).
        let build = |interior: &[[f64; 2]], p: &Params| {
            let corners = [[0.0, 0.0], [ARC, 0.0], [ARC, HEIGHT], [0.0, HEIGHT]];
            let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), p);
            let mut cdt = Cdt::new();
            let mut node_of = Vec::new();
            let mut hs = Vec::new();
            for (k, c) in corners.iter().chain(interior).enumerate() {
                let [x, y] = scale.to_cdt(*c);
                node_of.push(
                    cache.add_node(
                        surface
                            .evaluate(Param::new(c[0]), Param::new(c[1]))
                            .unwrap(),
                    ),
                );
                let h = insert_uv(&mut cdt, x, y).unwrap();
                if k < 4 {
                    hs.push(h);
                }
            }
            for k in 0..4 {
                cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
            }
            (cache, cdt, node_of)
        };
        // (1) On a flat plane (a stand-in `Plane` whose CDT is the mm plane z = 0, so the circumcentres are exact).
        struct Flat;
        impl Plane for Flat {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(0.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        // A 20 mm square with its centre: four right isosceles triangles (45 degrees) whose circumcentres are the
        // midpoints of the four constraint edges. With the floor at 50 degrees every one is bad and none is inserted.
        let flat = |pts: &[[f64; 2]], p: &Params| {
            let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), p);
            let mut cdt = Cdt::new();
            let mut node_of = Vec::new();
            let hs: Vec<_> = pts
                .iter()
                .map(|c| {
                    node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                    insert_uv(&mut cdt, c[0], c[1]).unwrap()
                })
                .collect();
            for k in 0..4 {
                cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
            }
            (cache, cdt, node_of)
        };
        let p = loose(50.0);
        let square = [[0., 0.], [20., 0.], [20., 20.], [0., 20.], [10., 10.]];
        let (mut cache, mut cdt, mut node_of) = flat(&square, &p);
        assert_eq!(kept(&mut cdt).len(), 4);
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            4,
            &mut cache,
            &p,
        )
        .unwrap();
        assert_eq!(
            cdt.num_vertices(),
            5,
            "a circumcentre on a constraint edge was inserted"
        );
        // Moving the centre to (11, 10) makes the bottom triangle acute with a smallest angle of 42.3 degrees, under
        // the floor, and its circumcentre (10, 0.05) is inside the square. It is also inside the diametral circle of the
        // bottom piece (its apex angle is 89 degrees, in (45, 135)), so the spec as amended (step 6, "Boundary-piece
        // split") splits the piece in place of inserting the circumcentre: nothing is inserted, and every piece whose
        // triangle is under the floor is asked for. (This assertion was `cdt.num_vertices() > 5` before the split; the
        // interior circumcentre that is inserted is case (2) below.)
        let tri = [[0., 0.], [20., 0.], [20., 20.], [0., 20.], [11., 10.]];
        let (mut cache, mut cdt, mut node_of) = flat(&tri, &p);
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            4,
            &mut cache,
            &p,
        )
        .unwrap();
        assert_eq!(
            cdt.num_vertices(),
            5,
            "an encroaching circumcentre was inserted"
        );
        assert!(
            cache.take_asks().contains(&[0, 1]),
            "the bottom piece was not asked for"
        );
        // (2) The expected feet come from `triangle_angle_and_circumcentre`, whose circumcentre and angle
        // `circumcentre_of_a_closed_form_triangle` checks against closed forms.
        let p = loose(20.0);
        let (mut cache, mut cdt, mut node_of) = build(&[[10.6 / RC, 4.3], [13.0 / RC, 10.5]], &p);
        let floor = 20f64.to_radians();
        let first_feet: Vec<[f64; 3]> = kept(&mut cdt)
            .iter()
            .filter_map(|t| {
                let c = t.map(|i| xyz(cache.positions()[node_of[i]]));
                let (a, cc) = triangle_angle_and_circumcentre(c)?;
                let r = cc[0].hypot(cc[1]);
                (a < floor).then(|| [RC * cc[0] / r, RC * cc[1] / r, cc[2]])
            })
            .collect();
        assert!(!first_feet.is_empty(), "no triangle is under the floor");
        refine(
            &brep,
            f,
            &mut cdt,
            &mut scale,
            &mut node_of,
            4,
            &mut cache,
            &p,
        )
        .unwrap();
        assert!(node_of.len() > 6, "nothing was inserted");
        let q = xyz(cache.positions()[node_of[6]]);
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            first_feet
                .iter()
                .any(|f| (0..3).all(|k| (f[k] - q[k]).abs() < tol)),
            "first inserted {q:?} is no circumcentre's foot among {first_feet:?}"
        );
    }

    #[test]
    fn sized_bad_by_chord_inserts_the_circumcentre() {
        // oracle: closed form, on a flat stand-in `Plane` (the mm plane z = 0) whose chord read says "over the chord"
        // only for a triangle whose 3D centroid is within 0.5 mm of (10, 10). The square (0,0)..(20,20) holds three
        // interior points A (7, 8), B (13, 8), C (10, 14): the triangle ABC is the chord-bad one. Its circumcentre is
        // on x = 10 at y with 9 + (y - 8)^2 = (14 - y)^2, so y = 10.25 (R about 4.0, 6 mm clear of every piece:
        // inside no piece's sphere); its centroid is (10, 10). Sized, the first point inserted is the circumcentre.
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(0.05)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(1f64.to_radians()),
            }),
        };
        struct Flat;
        impl Plane for Flat {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                g: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(if (g[0] - 10.0).hypot(g[1] - 10.0) < 0.5 {
                    1.0
                } else {
                    0.0
                })
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let pts = [
            [0., 0.],
            [20., 0.],
            [20., 20.],
            [0., 20.],
            [7., 8.],
            [13., 8.],
            [10., 14.],
        ];
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = pts
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        assert!(
            kept(&mut cdt).iter().any(|t| sorted(*t) == [4, 5, 6]),
            "ABC is not a triangle of the CDT"
        );
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            4,
            &mut cache,
            &p,
        )
        .unwrap();
        assert!(node_of.len() > 7, "nothing was inserted");
        let q = xyz(cache.positions()[node_of[7]]);
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            (q[0] - 10.0).abs() < tol && (q[1] - 10.25).abs() < tol,
            "first inserted {q:?} is not the circumcentre (10, 10.25), the centroid is (10, 10)"
        );
    }

    #[test]
    fn sized_bad_by_chord_with_a_skipped_circumcentre_inserts_the_centroid() {
        // oracle: closed form, on a flat stand-in `Plane` (the mm plane z = 0) whose chord read says "over the chord"
        // only for a triangle whose 3D centroid is within 0.5 mm of (10, 10). The square (0,0)..(20,20) holds three
        // interior points A (7, 8), B (13, 8), C (10, 14): the triangle ABC is the chord-bad one. Its circumcentre is
        // on x = 10 at y with 9 + (y - 8)^2 = (14 - y)^2, so y = 10.25 (R about 4.0, 6 mm clear of every piece:
        // inside no piece's sphere); its centroid is (10, 10). Here `place` returns `None`, so the circumcentre is skipped and the first point inserted is the centroid (10, 10).
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(0.05)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(1f64.to_radians()),
            }),
        };
        struct Flat;
        impl Plane for Flat {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                g: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(if (g[0] - 10.0).hypot(g[1] - 10.0) < 0.5 {
                    1.0
                } else {
                    0.0
                })
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Option<[f64; 2]> {
                None
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let pts = [
            [0., 0.],
            [20., 0.],
            [20., 20.],
            [0., 20.],
            [7., 8.],
            [13., 8.],
            [10., 14.],
        ];
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = pts
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        assert!(
            kept(&mut cdt).iter().any(|t| sorted(*t) == [4, 5, 6]),
            "ABC is not a triangle of the CDT"
        );
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            4,
            &mut cache,
            &p,
        )
        .unwrap();
        assert!(node_of.len() > 7, "nothing was inserted");
        let q = xyz(cache.positions()[node_of[7]]);
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            (q[0] - 10.0).abs() < tol && (q[1] - 10.0).abs() < tol,
            "first inserted {q:?} is not the centroid (10, 10) the skipped circumcentre falls back to"
        );
    }

    #[test]
    fn circumcentre_of_a_closed_form_triangle() {
        // oracle: closed form. (1) The 3-4-5 right triangle (0,0,0), (4,0,0), (0,3,0): the circumcentre of a right
        // triangle is the midpoint of the hypotenuse, (2, 1.5, 0), at R = 2.5 from each corner, and the smallest
        // angle is opposite the side 3: asin(3/5). (2) The equilateral triangle (1,0,0), (0,1,0), (0,0,1), out of the
        // coordinate planes: the circumcentre is the centroid (1/3, 1/3, 1/3) and every angle is pi/3.
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        let angle_tol = rumi_core::tolerance::NURBS_ORACLE.ratio().value();
        let dist =
            |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let cases = [
            (
                [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 3.0, 0.0]],
                [2.0, 1.5, 0.0],
                2.5,
                (3.0f64 / 5.0).asin(),
            ),
            (
                [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                [1.0 / 3.0; 3],
                (2.0f64 / 3.0).sqrt(),
                std::f64::consts::FRAC_PI_3,
            ),
            // (3) The obtuse triangle (0,0,0), (10,0,0), (5,0.5,0) (the one face.rs's asking-face test uses): the
            // circumcentre is on the perpendicular bisector x = 5 at y = c with 25 + c^2 = (0.5 - c)^2, so
            // c = -24.75 (outside the triangle, below its base), R = 25.25, and the smallest angle is
            // atan(0.5/5) at the base corners.
            (
                [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [5.0, 0.5, 0.0]],
                [5.0, -24.75, 0.0],
                25.25,
                (0.5f64 / 5.0).atan(),
            ),
        ];
        for (p, centre, radius, angle) in cases {
            let (a, c) = triangle_angle_and_circumcentre(p).unwrap();
            assert!(
                dist(c, centre) < coincident,
                "{p:?}: centre {c:?} vs {centre:?}"
            );
            for corner in p {
                assert!(
                    (dist(c, corner) - radius).abs() < coincident,
                    "{p:?}: radius to {corner:?}"
                );
            }
            assert!(
                (a - angle).abs() < angle_tol * angle,
                "{p:?}: angle {a} vs {angle}"
            );
        }
        // A degenerate (collinear) triangle has none.
        assert!(
            triangle_angle_and_circumcentre([[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]).is_none()
        );
    }

    /// The solid of `fixtures/step/triplet.step` the O2 acceptance test calls the barrel (solid 0).
    fn barrel() -> (Brep, rumi_brep::SolidId) {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/triplet.step");
        let bytes = std::fs::read(&path).unwrap();
        let model = rumi_step::read(
            &bytes,
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )
        .unwrap();
        let brep = model.solids.into_iter().next().unwrap().brep;
        let solid = brep.solid_ids().next().unwrap();
        (brep, solid)
    }

    fn barrel_params() -> Params {
        Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(1.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        }
    }

    #[test]
    fn encroached_piece_splits_in_both_faces() {
        // oracle: property spec E4-05 as amended, step 6's boundary-piece split: the barrel at 20 degrees has pieces whose
        // diametral sphere holds a bad triangle's circumcentre (#2377 counted 4 splits there; the count moved with
        // CR #2449 and is not asserted, #2465); each split piece of a mated edge has its midpoint node as a corner of
        // triangles of both faces of its edge (two tags), no triangle still uses the old piece, and every edge of the
        // mesh is shared by exactly two triangles. The seam exception (ADR-0050): a piece on a seam edge (two `Seam`
        // trims in one face) has that face's one tag. The edge is classified from the B-rep topology, never from the
        // tag count.
        let (brep, solid) = barrel();
        let params = barrel_params();
        let (m, report) = crate::mesh_with_report(&brep, solid, &params).unwrap();
        let mut edges: Vec<rumi_brep::EdgeId> = Vec::new();
        let mut verts: Vec<VertexId> = Vec::new();
        for sh in brep.shells() {
            for f in &sh.faces {
                for l in &brep.face(*f).loops {
                    for t in &brep.loop_(*l).trims {
                        if let Some(e) = brep.trim(*t).edge
                            && !edges.contains(&e)
                        {
                            edges.push(e);
                            for v in brep.edge(e).vertices {
                                if !verts.contains(&v) {
                                    verts.push(v);
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut samples = EdgeCache::new(&brep, verts, &params);
        // The seam face of a piece's edge (the edge nearest the piece's midpoint on the unsplit samples), if any.
        let mut seam_face = |ends: [usize; 2]| -> Option<FaceId> {
            let (a, b) = (xyz(m.nodes[ends[0]]), xyz(m.nodes[ends[1]]));
            let mid = [0, 1, 2].map(|k| 0.5 * (a[k] + b[k]));
            let mut best = (f64::MAX, edges[0]);
            for &e in &edges {
                for w in samples.samples(e).unwrap().points.windows(2) {
                    let (u, v) = (xyz(w[0]), xyz(w[1]));
                    let d = [0, 1, 2].map(|k| v[k] - u[k]);
                    let l2: f64 = d.iter().map(|x| x * x).sum();
                    let t = if l2 > 0.0 {
                        ((0..3).map(|k| (mid[k] - u[k]) * d[k]).sum::<f64>() / l2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let dist = (0..3)
                        .map(|k| (u[k] + t * d[k] - mid[k]).powi(2))
                        .sum::<f64>()
                        .sqrt();
                    if dist < best.0 {
                        best = (dist, e);
                    }
                }
            }
            let trims = &brep.edge(best.1).trims;
            let faces: Vec<FaceId> = trims
                .iter()
                .map(|t| brep.loop_(brep.trim(*t).loop_).face)
                .collect();
            (trims
                .iter()
                .all(|t| brep.trim(*t).kind == rumi_brep::TrimKind::Seam)
                && faces.len() == 2
                && faces[0] == faces[1])
                .then_some(faces[0])
        };
        assert!(!report.pieces.is_empty(), "no piece was split: {report:?}");
        assert!(report.rounds > 1, "{report:?}");
        let mut uses: std::collections::BTreeMap<[usize; 2], usize> = Default::default();
        let mut tags_at: std::collections::BTreeMap<usize, std::collections::BTreeSet<&str>> =
            Default::default();
        for (tag, tris) in &m.boundary {
            for t in tris {
                for j in 0..3 {
                    let (a, b) = (t[j], t[(j + 1) % 3]);
                    *uses.entry([a.min(b), a.max(b)]).or_default() += 1;
                    tags_at.entry(a).or_default().insert(tag);
                }
            }
        }
        assert!(
            uses.values().all(|&n| n == 2),
            "the surface is not watertight"
        );
        for p in &report.pieces {
            assert!(
                !uses.contains_key(&p.ends),
                "a triangle still uses the old piece {:?}",
                p.ends
            );
            let tags = tags_at
                .get(&p.node)
                .unwrap_or_else(|| panic!("node {} is in no triangle", p.node));
            if let Some(face) = seam_face(p.ends) {
                // The mesh's tag for a face with none is `brep:<index>` (`lib.rs`).
                let tag = brep
                    .face(face)
                    .tag
                    .clone()
                    .unwrap_or_else(|| format!("brep:{}", face.index()));
                let tag = tag.as_str();
                assert!(
                    tags.len() == 1 && tags.contains(tag),
                    "the seam midpoint {} is in faces {tags:?}, not {tag} alone",
                    p.node
                );
            } else {
                // A piece on a cut (plan #2664, ADR-0057 E) is on no edge: its midpoint is in the one face
                // whose loops turn, a seam or a cut edge carrying one tag as ADR-0050 says.
                let on_cut = tags.len() == 1
                    && brep.faces().iter().enumerate().any(|(i, f)| {
                        let tag = f.tag.clone().unwrap_or_else(|| format!("brep:{i}"));
                        tags.contains(tag.as_str())
                            && f.loops.iter().any(|&l| {
                                rumi_brep::query::turns(&brep, l).is_ok_and(|t| t[0] != 0)
                            })
                    });
                assert!(
                    tags.len() >= 2 || on_cut,
                    "the midpoint {} is in faces {tags:?} only",
                    p.node
                );
            }
        }
        assert_eq!(report.refused, 0);
    }

    #[test]
    fn a_cap_of_one_on_the_barrel_at_20_degrees_is_failed_naming_the_face_and_the_cap() {
        // oracle: spec E4-05 step 6 "Termination": a round past the cap that still has asks is
        // `Failed { what: "mesh-surf face", detail: "face <i> still asks to split a boundary piece after the round cap of <cap>" }`.
        // The barrel at 20 degrees asks in round 1 (the test above), so a cap of 1 stops it there.
        let (brep, solid) = barrel();
        let err = crate::mesh_capped(&brep, solid, &barrel_params(), 1).unwrap_err();
        assert!(
            matches!(&err, Error::Failed { what: "mesh-surf face", detail }
                if detail.starts_with("face ")
                    && detail.contains("still asks to split a boundary piece after the round cap of 1")),
            "{err:?}"
        );
    }

    fn side(piece: [usize; 2], p: [f64; 3], q: [f64; 3]) -> super::Side {
        super::Side {
            from: 0,
            piece,
            p,
            q,
        }
    }

    #[test]
    fn the_angle_loop_ends_on_the_third_pass_in_a_row_with_no_fewer_under() {
        // oracle: spec E4-05 step 6 as amended by CR #3332 ("P"): three passes in a row, each with no fewer triangles
        // under the floor than the pass before, end the loop; a pass with fewer starts the count again.
        assert_eq!(rumi_core::tolerance::MESH_FLOOR_PATIENCE, 3);
        let mut flat = 0;
        let mut ends = |under, last| angle_loop_ends(&mut flat, under, last);
        assert!(!ends(10, usize::MAX));
        assert!(
            !ends(10, 10),
            "one flat pass, as main ended on, no longer ends it"
        );
        assert!(!ends(12, 10), "two");
        assert!(!ends(9, 12), "a lower count starts again");
        assert!(!ends(9, 9));
        assert!(!ends(9, 9));
        assert!(ends(11, 9), "the third in a row ends it");
    }

    #[test]
    fn a_circumcentre_picks_the_deepest_sphere_else_the_nearest_piece_outside_else_none() {
        // oracle: closed form (spec E4-05, step 6, "Boundary-piece split"). Side A runs (0,0,0) to (2,0,0): its
        // diametral sphere has centre (1,0,0) and radius 1. Side B runs (2,0,0) to (2,2,0): centre (2,1,0), radius 1.
        let a = side([0, 1], [0., 0., 0.], [2., 0., 0.]);
        let b = side([1, 2], [2., 0., 0.], [2., 2., 0.]);
        let sides = [a, b];
        // (1.9, 0.4, 0): squared distance .97 from A's centre and .37 from B's, both inside: the deeper, B, whether the
        // point lands in the face or outside it.
        for outside in [false, true] {
            assert_eq!(choose_piece(&sides, [1.9, 0.4, 0.], outside), Some([1, 2]));
        }
        // (1.0, -3.0, 0): in no sphere. Outside the face, A is the nearest (distance 3 against B's 3.16); inside it,
        // the circumcentre is inserted as any other, so no piece is asked for.
        assert_eq!(choose_piece(&sides, [1., -3., 0.], true), Some([0, 1]));
        assert_eq!(choose_piece(&sides, [1., -3., 0.], false), None);
        // A triangle with no boundary side asks for nothing.
        assert_eq!(choose_piece(&[], [1., 0., 0.], true), None);
    }

    #[test]
    fn a_two_use_piece_is_asked_for_a_point_on_it_or_in_its_sphere_never_for_one_across_it() {
        // oracle: closed form (spec E4-05, step 6, "Boundary-piece split", as amended by CR #3296), on the sides of the
        // test above with A, piece [0, 1], a two-use piece: (1, -3, 0) is in no sphere and A is its nearest piece.
        let a = side([0, 1], [0., 0., 0.], [2., 0., 0.]);
        let b = side([1, 2], [2., 0., 0.], [2., 2., 0.]);
        let sides = [a, b];
        let two: HashSet<[usize; 2]> = HashSet::from([[0, 1]]);
        let none: HashSet<[usize; 2]> = HashSet::new();
        // Off the face across A: A is not asked for when it is a two-use piece (B), as before when it is not.
        assert_eq!(ask_for(&sides, [1., -3., 0.], true, false, &two), None);
        assert_eq!(
            ask_for(&sides, [1., -3., 0.], true, false, &none),
            Some([0, 1])
        );
        // In the face but on A (G): it is asked for, as a point off the face.
        assert_eq!(
            ask_for(&sides, [1., -3., 0.], false, true, &two),
            Some([0, 1])
        );
        // In the face, not on A, in no sphere: nothing, as before.
        assert_eq!(ask_for(&sides, [1., -3., 0.], false, false, &two), None);
        // In a sphere: the deepest piece, two-use or not, in the face or off it (rule 1 is unchanged).
        let deep_in_a = [1., -0.1, 0.];
        for outside in [false, true] {
            assert_eq!(
                ask_for(&sides, deep_in_a, outside, false, &two),
                Some([0, 1])
            );
        }
    }

    #[test]
    fn a_sliver_of_three_collinear_boundary_samples_splits_its_piece() {
        // oracle: closed form (spec E4-05, step 6). A sphere triangle with a corner 0.0175 rad from the pole is, in
        // the CDT, a sliver of three nearly collinear boundary samples: its centroid lies on the constraint edge
        // joining the outer two, so it cannot take a node. Stood in by a flat plane `z = 0`: the nodes (0,0), (10,
        // 0.001), (20,0) mm, all three sides constraints, every triangle missing the chord, a centroid on the long
        // side (10, 0) and no circumcentre. Nothing can be inserted, so the longest side, the piece [0, 2], is asked
        // for and `refine` returns Ok (it was `Failed`, "no bad triangle can be split").
        let (brep, f) = cylinder_face();
        let p = params(0.05, 100_000);
        struct Flat;
        impl Plane for Flat {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let q = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [q.x, q.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], _: &[[f64; 2]; 3]) -> [f64; 2] {
                [10.0, 0.0]
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(1.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Option<[f64; 2]> {
                None
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                _: &Cdt,
                _: &mut Vec<usize>,
                _: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                Ok(())
            }
        }
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = [[0., 0.], [10., 0.001], [20., 0.]]
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..3 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 3]);
        }
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Flat,
            &mut node_of,
            3,
            &mut cache,
            &p,
        )
        .unwrap();
        assert_eq!(cdt.num_vertices(), 3, "a vertex was inserted");
        assert!(
            cache.take_asks().contains(&[0, 2]),
            "the long side was not asked for"
        );
    }

    #[test]
    fn a_piece_under_the_smallest_is_refused_and_a_longer_one_is_asked_for() {
        // oracle: closed form. The obtuse triangle (0,0), (w,0), (w/2, w/5) on the plane z = 0 has its smallest angle
        // atan(2/5) = 21.8 degrees, under the 30 degree floor, and its circumcentre (w/2, -21 w / 40) is outside it, in no
        // diametral sphere (the base's has radius w/2), so the nearest piece is the base. Its apex is a point inside the
        // face, the triangle (0,0), (w,0), (w/2, w/5 + w sqrt(29) / 10), so its legs are not constraint edges and
        // neither 21.8 degree corner is an input corner (CR #3377, ADR-0087: as the face itself, both were). The face's
        // other two triangles are isosceles about the apex, with angles of 111.8, 34.1 and 34.1 degrees, over the floor.
        // At w = 0.0005 mm it is under
        // `MESH_MIN_PIECE` (1e-3): refused, nothing asked for, nothing inserted, and `refine` returns. At w = 0.05 mm
        // the base is asked for.
        let (brep, f) = cylinder_face();
        let floor = Params {
            chord: DistTol::new(Length::new(10.0)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(30f64.to_radians()),
            }),
        };
        struct Flat;
        impl Plane for Flat {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(0.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let triangle = |w: f64| {
            let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &floor);
            let mut cdt = Cdt::new();
            let mut node_of = Vec::new();
            let top = w / 5.0 + w * 29f64.sqrt() / 10.0;
            let hs: Vec<_> = [[0., 0.], [w, 0.], [w / 2.0, top], [w / 2.0, w / 5.0]]
                .iter()
                .map(|c| {
                    node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                    insert_uv(&mut cdt, c[0], c[1]).unwrap()
                })
                .collect();
            for k in 0..3 {
                cdt.add_constraint(hs[k], hs[(k + 1) % 3]);
            }
            refine(
                &brep,
                f,
                &mut cdt,
                &mut Flat,
                &mut node_of,
                3,
                &mut cache,
                &floor,
            )
            .unwrap();
            assert_eq!(cdt.num_vertices(), 4, "a vertex was inserted at w = {w}");
            cache
        };
        let mut short = triangle(0.0005);
        assert_eq!(short.refused(), 1);
        assert!(short.is_refused([0, 1]));
        assert!(!short.has_asks());
        assert!(short.take_asks().is_empty());
        let mut long = triangle(0.05);
        assert_eq!(long.refused(), 0);
        assert_eq!(
            long.take_asks().into_iter().collect::<Vec<_>>(),
            vec![[0, 1]]
        );
    }

    #[test]
    fn sized_chord_bad_with_a_refused_piece_inserts_the_centroid() {
        // oracle: closed form, on a flat stand-in `Plane` (the mm plane z = 0). The triangle (0,0), (w,0),
        // (w/2, w/5) at w = 0.0005 mm has its circumcentre (w/2, -21 w / 40) outside it, in no diametral sphere, so it
        // asks for its base, whose chord w is under `MESH_MIN_PIECE`: refused. The chord read says 1 mm, over the
        // 0.5 mm chord, for a triangle whose centroid is within `COINCIDENT` of (w/2, w/15), the triangle's own. Bad by
        // chord, it gets its centroid, so exactly one vertex is added, there; nothing is asked for.
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(0.5)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(1f64.to_radians()),
            }),
        };
        let w = 0.0005;
        struct Flat(f64);
        impl Plane for Flat {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                g: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(
                    if (g[0] - self.0 / 2.0).hypot(g[1] - self.0 / 15.0)
                        < rumi_core::tolerance::COINCIDENT.length().value()
                    {
                        1.0
                    } else {
                        0.0
                    },
                )
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = [[0., 0.], [w, 0.], [w / 2.0, w / 5.0]]
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..3 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 3]);
        }
        refine(
            &brep,
            f,
            &mut cdt,
            &mut Flat(w),
            &mut node_of,
            3,
            &mut cache,
            &p,
        )
        .unwrap();
        assert_eq!(cache.refused(), 1);
        assert!(cache.is_refused([0, 1]));
        assert!(!cache.has_asks());
        assert_eq!(node_of.len(), 4, "not exactly one vertex was inserted");
        let q = xyz(cache.positions()[node_of[3]]);
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            (q[0] - w / 2.0).abs() < tol && (q[1] - w / 15.0).abs() < tol,
            "inserted {q:?} is not the centroid ({}, {})",
            w / 2.0,
            w / 15.0
        );
    }

    /// oracle: closed form. `periods_f64` is 20 surface evaluations; a triangle must not pay for them. On the
    /// stretched cylinder (chord 0.01 mm, so many triangles) a face reads the
    /// periods twice: once in `UvScale::of_face`, once in `refine`; not once per triangle in `miss`, `place` and
    /// `lift_new`.
    #[test]
    fn uv_scale_reads_periods_once() {
        let (brep, f) = cylinder_face();
        let p = params(0.01, 100_000);
        let verts: Vec<VertexId> = brep
            .loop_(brep.face(f).loops[0])
            .trims
            .iter()
            .flat_map(|&t| brep.edge(brep.trim(t).edge.unwrap()).vertices)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut cache = EdgeCache::new(&brep, verts, &p);
        PERIODS_READS.with(|n| n.set(0));
        let tris = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap();
        assert!(tris.len() > 10, "{} triangles", tris.len());
        assert_eq!(PERIODS_READS.with(|n| n.get()), 2);
    }

    /// The faces of `step`'s first solid with a `Singular` trim, each with its wide poles at `MESH_ANGLE`.
    fn poles_of(step: &str) -> Vec<(FaceId, Vec<[f64; 3]>)> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(step);
        let model = rumi_step::read(
            &std::fs::read(path).unwrap(),
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )
        .unwrap();
        let brep = &model.solids[0].brep;
        let solid = brep.solid_ids().next().unwrap();
        brep.solid(solid)
            .shells
            .iter()
            .flat_map(|&sh| brep.shell(sh).faces.clone())
            .filter(|&f| {
                brep.face(f).loops.iter().any(|&l| {
                    brep.loop_(l)
                        .trims
                        .iter()
                        .any(|&t| brep.trim(t).kind == rumi_brep::TrimKind::Singular)
                })
            })
            .map(|f| {
                let periods = face_periods(brep, f).unwrap();
                (
                    f,
                    wide_poles(brep, f, periods, MESH_ANGLE.radians()).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn a_cones_apex_is_a_wide_pole_and_a_spheres_poles_are_not() {
        // oracle: closed-form. Spec E4-05 step 6 (b), CR #3362: a pole is wide when its limit normals spread past the
        // angle. The committed 60-degree cone (`cone/apex_wide.step`) has outward normals 30 degrees off its axis all
        // round the apex, a spread of 60 degrees, past `MESH_ANGLE` (0.3 rad): its apex at the origin is wide. The
        // committed sphere (`sphere.step`) has one limit normal at each pole (spread 0): it has none, so its faces
        // refine exactly as before the CR.
        let cone = poles_of("cone/apex_wide.step");
        assert_eq!(cone.len(), 1, "one face with a Singular trim");
        let wide = &cone[0].1;
        assert_eq!(wide.len(), 1, "the apex is wide");
        let d = wide[0].iter().map(|x| x * x).sum::<f64>().sqrt();
        assert!(
            d < rumi_core::tolerance::COINCIDENT.length().value(),
            "the apex is the origin: {:?}",
            wide[0]
        );
        let sphere = poles_of("sphere.step");
        assert!(!sphere.is_empty(), "the sphere has a Singular trim");
        for (f, wide) in sphere {
            assert!(wide.is_empty(), "face {}: wide poles {wide:?}", f.index());
        }
    }

    #[test]
    fn a_full_turn_cone_apex_has_no_two_nodes_within_coincident() {
        // oracle: property spec E4-05 step 6 and `Check::SURFACE`: the committed `apex` solid (a full-turn cone with a
        // `Singular` trim at its apex) meshes with no two nodes within `COINCIDENT` (#2776 cause 1: a cone's normal
        // depends on u only, so the apex fan was bad by normal at any size and nodes piled up toward the apex).
        use rumi_validate::{Check, Validate};
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/apex.step");
        let model = rumi_step::read(
            &std::fs::read(path).unwrap(),
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )
        .unwrap();
        let brep = &model.solids[0].brep;
        let solid = brep.solid_ids().next().unwrap();
        let m = crate::mesh(brep, solid, &Params::default()).unwrap();
        let report = m.validate();
        assert!(report.is_pass(), "{report}");
        assert_eq!(report.ran(), Check::SURFACE);
    }

    #[test]
    fn refine_inserts_the_same_points_whatever_vertex_spades_walk_starts_from() {
        // oracle: property. Row uv-step6-speed: a point's position in spade's CDT does not depend on where the walk
        // starts, and `refine` inserts a point only strictly inside a face (step 6d), so the points `refine` inserts,
        // and their order, do not depend on spade's last-used vertex; the insertion test may then walk from a vertex
        // near each point instead (on NIST ctc_04 ap203 the walk from the last-used vertex was about a quarter of the
        // surface stage). A stand-in plane (the mm plane z = 0, exact circumcentres) whose miss is a triangle's area
        // over 20 against a chord of 0.1, sized at a 25-degree floor, refines a 20 mm square with four interior points from each of its
        // eight vertices as spade's last-used one; each run inserts the same coordinates, bit for bit.
        use spade::HintGenerator;
        struct Area;
        impl Plane for Area {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                uv: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Result<f64, Error> {
                let (a, b, c) = (uv[0], uv[1], uv[2]);
                let area =
                    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0;
                Ok(area / 20.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(0.1)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(25f64.to_radians()),
            }),
        };
        let given = [
            [0., 0.],
            [20., 0.],
            [20., 20.],
            [0., 20.],
            [3., 4.],
            [15., 2.5],
            [11., 17.],
            [6., 13.],
        ];
        let run = |start: usize| {
            let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
            let mut cdt = Cdt::new();
            let mut node_of = Vec::new();
            let hs: Vec<_> = given
                .iter()
                .map(|c| {
                    node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                    insert_uv(&mut cdt, c[0], c[1]).unwrap()
                })
                .collect();
            for k in 0..4 {
                cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
            }
            <spade::LastUsedVertexHintGenerator as HintGenerator<f64>>::notify_vertex_lookup(
                cdt.hint_generator(),
                FixedVertexHandle::from_index(start),
            );
            refine(
                &brep,
                f,
                &mut cdt,
                &mut Area,
                &mut node_of,
                given.len(),
                &mut cache,
                &p,
            )
            .unwrap();
            cdt.vertices()
                .map(|v| [v.position().x.to_bits(), v.position().y.to_bits()])
                .collect::<Vec<_>>()
        };
        let first = run(0);
        assert!(
            first.len() > given.len() + 20,
            "{} vertices: the square was not refined over several passes",
            first.len()
        );
        for start in 1..given.len() {
            assert_eq!(run(start), first, "from vertex {start}");
        }
    }

    #[test]
    fn a_circumcentre_on_an_existing_node_goes_in_no_triangle() {
        // oracle: property. No two nodes of a surface mesh are within `COINCIDENT` of each other (`Check::SURFACE`), so a
        // circumcentre that close to a vertex of the kept triangle it lands in is on that vertex, and a point on a
        // vertex is not inserted (spec E4-05 step 6d). A stand-in plane (the mm plane z = 0, no chord miss) puts every
        // circumcentre a given distance from one interior vertex of a 20 mm square that has a thin triangle away from
        // its sides: at half of `COINCIDENT` no node goes in, in any direction, and at ten times it nodes do.
        struct Near([f64; 2]);
        impl Plane for Near {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Result<f64, Error> {
                Ok(0.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                _: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Option<[f64; 2]> {
                Some(self.0)
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(0.1)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(25f64.to_radians()),
            }),
        };
        let on = [6., 10.];
        // The thin triangle is the last three: its angles at the ends are about 7 degrees.
        let given = [
            [0., 0.],
            [20., 0.],
            [20., 20.],
            [0., 20.],
            on,
            [14., 10.],
            [10., 10.5],
        ];
        let added = |off: [f64; 2]| {
            let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
            let mut cdt = Cdt::new();
            let mut node_of = Vec::new();
            let hs: Vec<_> = given
                .iter()
                .map(|c| {
                    node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                    insert_uv(&mut cdt, c[0], c[1]).unwrap()
                })
                .collect();
            for k in 0..4 {
                cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
            }
            refine(
                &brep,
                f,
                &mut cdt,
                &mut Near([on[0] + off[0], on[1] + off[1]]),
                &mut node_of,
                given.len(),
                &mut cache,
                &p,
            )
            .unwrap();
            cdt.num_vertices() - given.len()
        };
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        for k in 0..8 {
            // Off the axes, where the triangles' sides at the vertex are.
            let a = (f64::from(k) + 0.3) * std::f64::consts::FRAC_PI_4;
            let at = |r: f64| [r * a.cos(), r * a.sin()];
            assert_eq!(added(at(0.5 * coincident)), 0, "direction {k}");
            assert!(added(at(10.0 * coincident)) > 0, "direction {k}");
        }
    }

    #[test]
    fn a_point_found_in_a_kept_triangle_is_in_the_face_after_insertions_iff_that_triangle_is_still_a_face()
     {
        // oracle: property. Row uv-step6-speed: the kept triangles at a pass's start do not overlap, and a triangle is
        // its region whatever else changes, so a point found before the pass's insertions is in a kept triangle after
        // them exactly when it was found strictly inside one (`OnFace`) and that triangle's three vertices are still a
        // face; a point found anywhere else (on a side, a vertex, off the face, in a triangle not kept) is in none.
        // `refine` then tests a circumcentre without a second walk (on NIST ctc_04 ap203 the second walk was about a
        // quarter of the surface stage). A constrained 10 by 10 square with 60 scattered points (a fixed linear
        // congruential sequence), every other kept triangle taken as kept, 400 points found, then 40 points
        // inserted, some on sides of triangles; each point's answer is the one the walk gives.
        let mut cdt = Cdt::new();
        let hs: Vec<_> = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]]
            .iter()
            .map(|p| cdt.insert(Point2::new(p[0], p[1])).unwrap())
            .collect();
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        let mut state = 54_321u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..60 {
            let (x, y) = (0.5 + 9.0 * next(), 0.5 + 9.0 * next());
            cdt.insert(Point2::new(x, y)).unwrap();
        }
        let tris = kept(&mut cdt);
        let live: HashSet<[usize; 3]> = tris.iter().step_by(2).map(|t| sorted(*t)).collect();
        // The points: scattered, and the midpoints of some kept triangles' sides (on an edge).
        let mut points: Vec<Point2<f64>> = (0..400)
            .map(|_| Point2::new(-1.0 + 12.0 * next(), -1.0 + 12.0 * next()))
            .collect();
        for t in tris.iter().take(20) {
            let [a, b] =
                [t[0], t[1]].map(|i| cdt.vertex(FixedVertexHandle::from_index(i)).position());
            points.push(Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
        }
        let found: Vec<Option<[usize; 3]>> = points
            .iter()
            .map(|&at| found_in_kept(&cdt, cdt.locate(at), &live))
            .collect();
        // Insertions: scattered points and the midpoints of other kept triangles' sides.
        for _ in 0..30 {
            let (x, y) = (0.5 + 9.0 * next(), 0.5 + 9.0 * next());
            cdt.insert(Point2::new(x, y)).unwrap();
        }
        for t in tris.iter().skip(20).take(10) {
            let [a, b] =
                [t[1], t[2]].map(|i| cdt.vertex(FixedVertexHandle::from_index(i)).position());
            cdt.insert(Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0))
                .unwrap();
        }
        let (mut kept_still, mut gone) = (0, 0);
        for (at, f) in points.iter().zip(&found) {
            let want = in_live_face(&cdt, *at, &live);
            let got = f.is_some_and(|t| still_a_face(&cdt, t));
            assert_eq!(got, want, "{at:?} found in {f:?}");
            match (f, want) {
                (Some(_), true) => kept_still += 1,
                (Some(_), false) => gone += 1,
                _ => {}
            }
        }
        assert!(
            kept_still > 20 && gone > 20,
            "{kept_still} still in their kept triangle, {gone} whose triangle went"
        );
    }

    #[test]
    fn each_triangles_circumcentre_is_placed_once() {
        // oracle: property. Row uv-step6-speed: a triangle's circumcentre and its CDT position (`Plane::place`, a
        // uv face's `Surface::invert`) are functions of its three corners, which no later insertion moves, so `refine`
        // places each triangle's circumcentre once and keeps the answer while the triangle stays (as its chord verdict);
        // re-placing every bad triangle on each pass was about a fifth of NIST ctc_02 ap242-e2's surface stage. A
        // stand-in plane (the mm plane z = 0) whose miss is a triangle's area over 20 against a chord of 0.1, sized at
        // a 25-degree floor, refines a 20 mm square with four interior points over several passes; each (uv, centre)
        // it is asked to place is asked once.
        use std::cell::RefCell;
        struct Counting(RefCell<HashMap<Vec<u64>, usize>>);
        impl Plane for Counting {
            fn corner_uv(&self, cdt: &Cdt, i: usize) -> [f64; 2] {
                let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
                [p.x, p.y]
            }
            fn centroid(&self, _: &Cdt, _: [usize; 3], uv: &[[f64; 2]; 3]) -> [f64; 2] {
                [0, 1].map(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.0)
            }
            fn miss(
                &self,
                _: &Brep,
                _: FaceId,
                uv: &[[f64; 2]; 3],
                _: [f64; 3],
            ) -> Result<f64, Error> {
                let (a, b, c) = (uv[0], uv[1], uv[2]);
                let area =
                    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0;
                Ok(area / 20.0)
            }
            fn place(
                &self,
                _: &Brep,
                _: FaceId,
                uv: &[[f64; 2]; 3],
                c: [f64; 3],
            ) -> Option<[f64; 2]> {
                let key = uv.iter().flatten().chain(&c).map(|x| x.to_bits()).collect();
                *self.0.borrow_mut().entry(key).or_default() += 1;
                Some([c[0], c[1]])
            }
            fn tiny(&self, _: &Cdt, _: [usize; 3], _: f64) -> bool {
                false
            }
            fn lift_new(
                &mut self,
                _: &Brep,
                _: FaceId,
                cdt: &Cdt,
                node_of: &mut Vec<usize>,
                cache: &mut EdgeCache<'_>,
            ) -> Result<(), Error> {
                for i in node_of.len()..cdt.num_vertices() {
                    let [x, y] = self.corner_uv(cdt, i);
                    node_of.push(cache.add_node(pt(x, y, 0.0)));
                }
                Ok(())
            }
        }
        let (brep, f) = cylinder_face();
        let p = Params {
            chord: DistTol::new(Length::new(0.1)),
            angle: rumi_core::tolerance::AngTol::new(1.0).unwrap(),
            max_points_per_face: 100_000,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(25f64.to_radians()),
            }),
        };
        let given = [
            [0., 0.],
            [20., 0.],
            [20., 20.],
            [0., 20.],
            [3., 4.],
            [15., 2.5],
            [11., 17.],
            [6., 13.],
        ];
        let mut cache = EdgeCache::new(&brep, Vec::<VertexId>::new(), &p);
        let mut cdt = Cdt::new();
        let mut node_of = Vec::new();
        let hs: Vec<_> = given
            .iter()
            .map(|c| {
                node_of.push(cache.add_node(pt(c[0], c[1], 0.0)));
                insert_uv(&mut cdt, c[0], c[1]).unwrap()
            })
            .collect();
        for k in 0..4 {
            cdt.add_constraint(hs[k], hs[(k + 1) % 4]);
        }
        let mut plane = Counting(RefCell::new(HashMap::new()));
        refine(
            &brep,
            f,
            &mut cdt,
            &mut plane,
            &mut node_of,
            given.len(),
            &mut cache,
            &p,
        )
        .unwrap();
        assert!(
            cdt.num_vertices() > given.len() + 20,
            "{} vertices: the square was not refined over several passes",
            cdt.num_vertices()
        );
        let placed = plane.0.into_inner();
        let twice = placed.values().filter(|&&n| n > 1).count();
        assert!(placed.len() > 20, "{} circumcentres placed", placed.len());
        assert_eq!(
            twice,
            0,
            "{twice} of {} circumcentres placed more than once",
            placed.len()
        );
    }

    #[test]
    fn kept_is_spades_classification_of_the_faces() {
        // oracle: property. Row uv-step6-speed: `kept` peels the CDT's faces in layers from its convex hull, crossing a
        // constraint edge into the next layer, as spade's own refinement does before it inserts anything (its
        // `calculate_outer_faces`, run by a `refine` allowed no vertex), and keeps the faces spade keeps, in face
        // order; without spade's set-up of every hull edge and face, which a refinement allowed no vertex never reads.
        // Four constrained regions with scattered interior points (a fixed linear congruential sequence): an L shape
        // (concave, so faces between it and its hull are out), a square with a square hole, the same hole with an
        // island in it, and an island touching nothing; each gives spade's list exactly.
        let mut state = 777u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let l_shape = vec![vec![
            [0., 0.],
            [10., 0.],
            [10., 4.],
            [4., 4.],
            [4., 10.],
            [0., 10.],
        ]];
        let square = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
        let holed = vec![square(0., 10.), square(3., 7.)];
        let island = vec![square(0., 10.), square(3., 7.), square(4., 6.)];
        let apart = vec![square(0., 4.), square(6., 10.)];
        for (name, rings) in [
            ("L shape", l_shape),
            ("holed", holed),
            ("island", island),
            ("apart", apart),
        ] {
            let mut cdt = Cdt::new();
            for ring in &rings {
                let hs: Vec<_> = ring
                    .iter()
                    .map(|p| cdt.insert(Point2::new(p[0], p[1])).unwrap())
                    .collect();
                for k in 0..hs.len() {
                    cdt.add_constraint(hs[k], hs[(k + 1) % hs.len()]);
                }
            }
            for _ in 0..80 {
                cdt.insert(Point2::new(0.2 + 9.6 * next(), 0.2 + 9.6 * next()))
                    .unwrap();
            }
            let want = kept_by_refine(&mut cdt);
            let got = kept(&mut cdt);
            assert!(
                !want.is_empty() && want.len() < cdt.num_inner_faces(),
                "{name}"
            );
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn the_fold_hasher_spreads_the_triangles_of_a_grid() {
        // oracle: property. Row uv-step6-speed: `refine`'s maps and sets hash sorted node-index triples with `Fold`;
        // none is iterated, so the hasher changes no answer, only the time, which needs the keys spread over the
        // table. The two triangles of each cell of a 100 by 100 vertex grid (19,602 triples) give as many distinct
        // hashes, and so do their low 16 bits within a few percent of a uniform draw's (19,602 keys over 65,536
        // buckets leave about 16,780 occupied).
        let n = 100usize;
        let mut keys = Vec::new();
        for i in 0..n - 1 {
            for j in 0..n - 1 {
                let v = |a: usize, b: usize| a * n + b;
                keys.push(sorted([v(i, j), v(i + 1, j), v(i + 1, j + 1)]));
                keys.push(sorted([v(i, j), v(i + 1, j + 1), v(i, j + 1)]));
            }
        }
        let hash = |k: &[usize; 3]| Fast::default().hash_one(k);
        let full: HashSet<u64> = keys.iter().map(hash).collect();
        assert_eq!(full.len(), keys.len());
        let low: HashSet<u64> = keys.iter().map(|k| hash(k) & 0xffff).collect();
        assert!(low.len() > 16_000, "{} of 65,536 buckets", low.len());
    }
}
