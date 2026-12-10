//! The one engine behind every part: faces of revolution about the part's axis, built through `BrepBuilder`.
//!
//! A part is a closed chain of profile segments in the `(r, z)` half-plane, walked with the material on the
//! left. Each segment is one kind of face: a plane (`z` constant), a cylinder (`r` constant) or a sphere cap (an
//! arc from the axis to a circle). Each profile point off the axis is a circle of `n` arcs and `n` vertices.
//! With `n = 1` a cylinder is one full-turn face whose two loops are its rims, with no seam edge (the form the
//! STEP reader gives it, plan #2664); with `n > 1` it is `n` faces, each a quarter or less, and has no seam.
//!
//! Surfaces are the analytic kinds of `rumi-nurbs`. A pcurve on a plane is the exact affine image of its edge
//! (the same rational arc); on a cylinder or a sphere it is the lifted kind (the closed-form inversion of the
//! edge), as the STEP reader builds them. A sphere cap takes its sphere's poles off the part's axis (the
//! sphere's own axis is the part's `x`), so the cap has no pole and no seam: its one loop is the rim circle.

use std::f64::consts::{FRAC_PI_2, TAU};

use rumi_brep::{
    BrepBuilder, BrepChecker, EdgeId, FaceId, LoopId, LoopKind, SurfaceId, TrimId, TrimInput,
    VertexId,
};
use rumi_core::tolerance::{BREP_DEFAULT, MATERIAL_TENSOR};
use rumi_core::units::{Length, Param, Point2, Point3, Ratio, Vector3};
use rumi_nurbs::{Curve2D, Curve3D, Frame, Surface};

use crate::{Part, PartError};

/// Anchor intervals of a lifted pcurve: `Curve2D::new_lifted` takes at least 32.
const LIFT_INTERVALS: usize = 32;
/// A plane's `(u, v)` box is this many times its outer circle's reach from the axis, so every loop is inside it.
const PLANE_BOX_FACTOR: f64 = 1.5;
/// A cap's longitude and latitude box is this many times the cap's half-angle (under 45 degrees, so the box
/// stays short of the sphere's poles at 90).
const CAP_BOX_FACTOR: f64 = 1.25;

const DOM: (Param, Param) = (Param::new(0.0), Param::new(1.0));

type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn vector(a: V) -> Vector3 {
    Vector3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    }
}

fn params(k: &[f64]) -> Vec<Param> {
    k.iter().map(|&v| Param::new(v)).collect()
}

fn ratios(w: &[f64]) -> Vec<Ratio> {
    w.iter().map(|&v| Ratio::new(v)).collect()
}

/// `(cos, sin)` of `num / den` of a turn, exact on the quarter turns (an integer test, no tolerance), so a
/// vertex at 0, 90, 180 or 270 degrees has a coordinate that is exactly 0.
fn turn(num: usize, den: usize) -> (f64, f64) {
    if (4 * num).is_multiple_of(den) {
        return match (4 * num / den) % 4 {
            0 => (1.0, 0.0),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        };
    }
    let a = TAU * num as f64 / den as f64;
    (a.cos(), a.sin())
}

/// The part's frame as an origin and three orthonormal axes.
pub(crate) struct Axes {
    o: V,
    x: V,
    y: V,
    z: V,
}

impl Axes {
    /// The frame's origin and axes as given, `y = z x x`. Refused, never repaired: an error (what is wrong)
    /// for a value that is not finite, or axes that are not unit and orthogonal within `MATERIAL_TENSOR` (each
    /// dot product of two axes within it of 0, of an axis with itself within it of 1: the bound
    /// `rumi-core::tolerance` gives a triad of unit axes, here the part's as a material frame's).
    pub(crate) fn new(frame: &Frame) -> Result<Self, String> {
        let arr = |v: Vector3| [v.x.value(), v.y.value(), v.z.value()];
        let o = [
            frame.origin.x.value(),
            frame.origin.y.value(),
            frame.origin.z.value(),
        ];
        let (x, z) = (arr(frame.x_axis), arr(frame.z_axis));
        if !o.iter().chain(&x).chain(&z).all(|c| c.is_finite()) {
            return Err("frame: the origin or an axis is not finite".to_string());
        }
        let tol = MATERIAL_TENSOR.ratio().value();
        let (xx, zz, xz) = (dot(x, x), dot(z, z), dot(x, z));
        if (xx - 1.0).abs() > tol || (zz - 1.0).abs() > tol || xz.abs() > tol {
            return Err(format!(
                "frame: x_axis and z_axis must be unit and orthogonal (x.x = {xx}, z.z = {zz}, x.z = {xz}; each within {tol} of 1, 1 and 0); a frame is refused, never normalised"
            ));
        }
        Ok(Self {
            o,
            x,
            y: cross(z, x),
            z,
        })
    }

    /// The point at the part's own coordinates `p`.
    fn point(&self, p: V) -> Point3 {
        let c = |i: usize| self.o[i] + (p[0] * self.x[i] + p[1] * self.y[i] + p[2] * self.z[i]);
        Point3 {
            x: Length::new(c(0)),
            y: Length::new(c(1)),
            z: Length::new(c(2)),
        }
    }

    /// The part's own coordinates of `p`.
    fn local(&self, p: Point3) -> V {
        let d = [
            p.x.value() - self.o[0],
            p.y.value() - self.o[1],
            p.z.value() - self.o[2],
        ];
        [dot(d, self.x), dot(d, self.y), dot(d, self.z)]
    }

    /// The part's frame.
    fn frame(&self) -> Frame {
        Frame {
            origin: self.point([0.0; 3]),
            x_axis: vector(self.x),
            z_axis: vector(self.z),
        }
    }
}

/// One rational quadratic arc over `[0, 1]`: its knots, its control points in the part's coordinates and
/// their weights (Piegl and Tiller, The NURBS Book, A7.1: each piece of at most a quarter turn is one Bezier
/// segment with the middle weight `cos(half the piece)`).
struct Arc {
    knots: Vec<f64>,
    points: Vec<V>,
    weights: Vec<f64>,
}

/// A circle about an axis parallel to the part's: `n` vertices and `n` arcs, arc `k` from vertex `k` to vertex
/// `k + 1` counter-clockwise about `+z`.
pub(crate) struct Circle {
    pub(crate) radius: f64,
    pub(crate) z: f64,
    centre: [f64; 2],
    verts: Vec<VertexId>,
    edges: Vec<EdgeId>,
    arcs: Vec<Arc>,
    curves: Vec<Curve3D>,
}

impl Circle {
    fn n(&self) -> usize {
        self.verts.len()
    }

    /// The largest distance of the circle from the part's axis.
    fn reach(&self) -> f64 {
        self.centre[0].hypot(self.centre[1]) + self.radius
    }
}

/// The builder of one part.
pub(crate) struct Revolve {
    name: String,
    b: BrepBuilder,
    ax: Axes,
    faces: Vec<FaceId>,
    /// The tag of each of `faces`.
    tags: Vec<String>,
}

impl Revolve {
    pub(crate) fn new(name: &str, ax: Axes, checker: impl BrepChecker + 'static) -> Self {
        Self {
            name: name.to_string(),
            b: BrepBuilder::new(checker),
            ax,
            faces: Vec::new(),
            tags: Vec::new(),
        }
    }

    fn build_error(&self, e: impl ToString) -> PartError {
        PartError::Build {
            part: self.name.clone(),
            detail: e.to_string(),
        }
    }

    /// A circle of `radius` at height `z` about the part's axis moved to `centre`, cut into `n` arcs.
    pub(crate) fn circle(
        &mut self,
        centre: [f64; 2],
        radius: f64,
        z: f64,
        n: usize,
    ) -> Result<Circle, PartError> {
        // Pieces per arc: each at most a quarter turn.
        let m = 4_usize.div_ceil(n).max(1);
        let den = n * m;
        let on = |i: usize| {
            let (c, s) = turn(i % den, den);
            [centre[0] + radius * c, centre[1] + radius * s, z]
        };
        let half = TAU / (2.0 * den as f64);
        let w = half.cos();
        let mid = |i: usize| {
            let (c, s) = turn((2 * i + 1) % (2 * den), 2 * den);
            [centre[0] + radius / w * c, centre[1] + radius / w * s, z]
        };
        let verts: Vec<VertexId> = (0..n)
            .map(|k| self.b.add_vertex(self.ax.point(on(k * m))))
            .collect();
        let mut circle = Circle {
            radius,
            z,
            centre,
            verts,
            edges: Vec::new(),
            arcs: Vec::new(),
            curves: Vec::new(),
        };
        for k in 0..n {
            let mut knots = vec![0.0; 3];
            let mut points = vec![on(k * m)];
            let mut weights = vec![1.0];
            for j in 0..m {
                points.push(mid(k * m + j));
                weights.push(w);
                points.push(on(k * m + j + 1));
                weights.push(1.0);
                if j + 1 < m {
                    let t = (j + 1) as f64 / m as f64;
                    knots.extend([t, t]);
                }
            }
            knots.extend([1.0; 3]);
            let arc = Arc {
                knots,
                points,
                weights,
            };
            let curve = Curve3D::new(
                2,
                params(&arc.knots),
                arc.points.iter().map(|&p| self.ax.point(p)).collect(),
                Some(ratios(&arc.weights)),
            )
            .map_err(|e| self.build_error(e))?;
            let id = self.b.add_curve3d(curve.clone());
            let ends = [circle.verts[k], circle.verts[(k + 1) % n]];
            circle.edges.push(self.b.add_edge(id, DOM, ends));
            circle.arcs.push(arc);
            circle.curves.push(curve);
        }
        Ok(circle)
    }

    /// The trims of `circle` as one loop: counter-clockwise about `+z` (each arc along its edge, in order) or
    /// clockwise (each arc against its edge, in reverse order); `pcurve(arc, reversed)` makes each pcurve.
    fn ring(
        &mut self,
        circle: &Circle,
        ccw: bool,
        mut pcurve: impl FnMut(&mut Self, usize, bool) -> Result<Curve2D, PartError>,
    ) -> Result<Vec<TrimId>, PartError> {
        let n = circle.n();
        let order: Vec<usize> = if ccw {
            (0..n).collect()
        } else {
            (0..n).rev().collect()
        };
        let mut trims = Vec::with_capacity(n);
        for k in order {
            let curve = pcurve(self, k, !ccw)?;
            let curve = self.b.add_curve2d(curve);
            let (a, z) = (circle.verts[k], circle.verts[(k + 1) % n]);
            trims.push(self.b.add_trim(TrimInput {
                edge: Some(circle.edges[k]),
                vertices: if ccw { [a, z] } else { [z, a] },
                reversed: !ccw,
                kind: None,
                curve,
                domain: DOM,
            }));
        }
        Ok(trims)
    }

    /// The pcurve of arc `k` of `circle` on a plane whose `v` is the part's `y` times `sign`: the arc's own
    /// control points, reversed for a trim against the edge (the knots are symmetric about 1/2).
    fn plane_pcurve(
        &self,
        circle: &Circle,
        k: usize,
        reversed: bool,
        sign: f64,
    ) -> Result<Curve2D, PartError> {
        let arc = &circle.arcs[k];
        let mut points: Vec<Point2> = arc
            .points
            .iter()
            .map(|p| Point2 {
                x: Length::new(p[0]),
                y: Length::new(sign * p[1]),
            })
            .collect();
        let mut weights = arc.weights.clone();
        if reversed {
            points.reverse();
            weights.reverse();
        }
        Curve2D::new(2, params(&arc.knots), points, Some(ratios(&weights)))
            .map_err(|e| self.build_error(e))
    }

    /// A planar face at height `z` whose outward normal is `+z` (`up`) or `-z`: `outer` is its outer loop and
    /// each of `inner` a hole.
    pub(crate) fn plane(
        &mut self,
        z: f64,
        up: bool,
        outer: &Circle,
        inner: &[&Circle],
        tag: String,
    ) -> Result<(), PartError> {
        let sign = if up { 1.0 } else { -1.0 };
        // The surface normal is the outward normal, so the face is never reversed: `v` is `y` seen from outside.
        let frame = Frame {
            origin: self.ax.point([0.0, 0.0, z]),
            x_axis: vector(self.ax.x),
            z_axis: vector(self.ax.z.map(|c| sign * c)),
        };
        let reach = Length::new(PLANE_BOX_FACTOR * outer.reach());
        let range = (Length::new(-reach.value()), reach);
        let surface = Surface::plane(&frame, range, range).map_err(|e| self.build_error(e))?;
        let surface = self.b.add_surface(surface);
        let mut loops: Vec<LoopId> = Vec::with_capacity(1 + inner.len());
        for (kind, circle, ccw) in std::iter::once((LoopKind::Outer, outer, up))
            .chain(inner.iter().map(|c| (LoopKind::Inner, *c, !up)))
        {
            let trims = self.ring(circle, ccw, |s, k, reversed| {
                s.plane_pcurve(circle, k, reversed, sign)
            })?;
            loops.push(self.b.add_loop(kind, trims));
        }
        self.face(surface, false, loops, tag);
        Ok(())
    }

    /// The lifted pcurve of arc `k` of `circle` on `surface` (a cylinder or a sphere), `uv` giving the surface
    /// parameters of a point in the part's coordinates. `start` is where an angle that turns about the
    /// surface's axis is unwrapped from, along the edge; `None` for one that does not turn.
    fn lifted(
        &self,
        circle: &Circle,
        k: usize,
        reversed: bool,
        surface: &Surface,
        start: Option<f64>,
        uv: impl Fn(V) -> (f64, f64),
    ) -> Result<Curve2D, PartError> {
        let edge = &circle.curves[k];
        let mut prev = start;
        let mut anchors = Vec::with_capacity(LIFT_INTERVALS + 1);
        for i in 0..=LIFT_INTERVALS {
            let t = Param::new(i as f64 / LIFT_INTERVALS as f64);
            let p = edge.evaluate(t).map_err(|e| self.build_error(e))?;
            let (mut u, v) = uv(self.ax.local(p));
            if let Some(at) = prev {
                u += TAU * ((at - u) / TAU).round();
                prev = Some(u);
            }
            anchors.push((Param::new(u), Param::new(v)));
        }
        if reversed {
            anchors.reverse();
        }
        let analytic = surface
            .analytic()
            .cloned()
            .ok_or_else(|| self.build_error("a lifted pcurve needs an analytic surface"))?;
        Curve2D::new_lifted(
            edge.clone(),
            DOM,
            reversed,
            analytic,
            (0, 0),
            anchors,
            BREP_DEFAULT.length(),
        )
        .map_err(|e| self.build_error(e))
    }

    /// The cylinder between `lower` and `upper` (circles of one radius about the part's axis, cut alike), its
    /// outward normal away from the axis (`outward`) or toward it (a bore). One full-turn face with no seam for
    /// a circle of one arc ([`Self::full_turn_cylinder`]), else one face per arc; `tag(k)` names face `k`.
    pub(crate) fn cylinder(
        &mut self,
        lower: &Circle,
        upper: &Circle,
        outward: bool,
        tag: impl Fn(usize) -> String,
    ) -> Result<(), PartError> {
        let n = lower.n();
        if n == 1 {
            return self.full_turn_cylinder(lower, upper, outward, tag(0));
        }
        let r = lower.radius;
        // The generators: line `k` from the lower circle's vertex `k` up to the upper circle's.
        let mut lines = Vec::with_capacity(n);
        for k in 0..n {
            let (c, s) = turn(k, n);
            let at = |z: f64| self.ax.point([r * c, r * s, z]);
            let curve = Curve3D::new(
                1,
                params(&[0., 0., 1., 1.]),
                vec![at(lower.z), at(upper.z)],
                None,
            )
            .map_err(|e| self.build_error(e))?;
            let id = self.b.add_curve3d(curve);
            lines.push(self.b.add_edge(id, DOM, [lower.verts[k], upper.verts[k]]));
        }
        for k in 0..n {
            let (a0, a1) = (
                TAU * k as f64 / n as f64,
                if k + 1 == n {
                    TAU
                } else {
                    TAU * (k + 1) as f64 / n as f64
                },
            );
            let surface = Surface::cylinder(
                &self.ax.frame(),
                Length::new(r),
                (Param::new(a0), Param::new(a1)),
                (Length::new(lower.z), Length::new(upper.z)),
            )
            .map_err(|e| self.build_error(e))?;
            let arc = |s: &Self, c: &Circle, reversed: bool| {
                s.lifted(c, k, reversed, &surface, Some(a0), |p| {
                    (p[1].atan2(p[0]), p[2])
                })
            };
            let line = |s: &Self, angle: f64, up: bool| {
                let (from, to) = if up {
                    (lower.z, upper.z)
                } else {
                    (upper.z, lower.z)
                };
                let at = |z: f64| Point2 {
                    x: Length::new(angle),
                    y: Length::new(z),
                };
                Curve2D::new(1, params(&[0., 0., 1., 1.]), vec![at(from), at(to)], None)
                    .map_err(|e| s.build_error(e))
            };
            let next = (k + 1) % n;
            // (edge, start and end vertex in travel order, against the edge, pcurve), counter-clockwise in
            // (angle, height) for an outward face and clockwise for a bore.
            let sides: [(EdgeId, [VertexId; 2], bool, Curve2D); 4] = if outward {
                [
                    (
                        lower.edges[k],
                        [lower.verts[k], lower.verts[next]],
                        false,
                        arc(self, lower, false)?,
                    ),
                    (
                        lines[next],
                        [lower.verts[next], upper.verts[next]],
                        false,
                        line(self, a1, true)?,
                    ),
                    (
                        upper.edges[k],
                        [upper.verts[next], upper.verts[k]],
                        true,
                        arc(self, upper, true)?,
                    ),
                    (
                        lines[k],
                        [upper.verts[k], lower.verts[k]],
                        true,
                        line(self, a0, false)?,
                    ),
                ]
            } else {
                [
                    (
                        lines[k],
                        [lower.verts[k], upper.verts[k]],
                        false,
                        line(self, a0, true)?,
                    ),
                    (
                        upper.edges[k],
                        [upper.verts[k], upper.verts[next]],
                        false,
                        arc(self, upper, false)?,
                    ),
                    (
                        lines[next],
                        [upper.verts[next], lower.verts[next]],
                        true,
                        line(self, a1, false)?,
                    ),
                    (
                        lower.edges[k],
                        [lower.verts[next], lower.verts[k]],
                        true,
                        arc(self, lower, true)?,
                    ),
                ]
            };
            let surface = self.b.add_surface(surface);
            let mut trims = Vec::with_capacity(4);
            for (edge, vertices, reversed, curve) in sides {
                let curve = self.b.add_curve2d(curve);
                trims.push(self.b.add_trim(TrimInput {
                    edge: Some(edge),
                    vertices,
                    reversed,
                    kind: None,
                    curve,
                    domain: DOM,
                }));
            }
            let l = self.b.add_loop(LoopKind::Outer, trims);
            self.face(surface, !outward, vec![l], tag(k));
        }
        Ok(())
    }

    /// The full-turn cylinder between `lower` and `upper` (circles of one arc each, one radius, about the part's
    /// axis): one face over the angle's whole period with the two rims as its loops and no seam edge, the form
    /// the STEP reader gives a full-turn face (`CONVENTIONS.md`, Frames and orientation; plan #2664). The lower
    /// rim is the outer loop: along its edge (turning `+1` in angle) for an outward face, against it (`-1`) for a
    /// bore, which is a reversed face; the upper rim, the inner loop, turns the other way. Each pcurve is lifted
    /// from angle 0, where the rims' vertices are.
    fn full_turn_cylinder(
        &mut self,
        lower: &Circle,
        upper: &Circle,
        outward: bool,
        tag: String,
    ) -> Result<(), PartError> {
        let surface = Surface::cylinder(
            &self.ax.frame(),
            Length::new(lower.radius),
            (Param::new(0.0), Param::new(TAU)),
            (Length::new(lower.z), Length::new(upper.z)),
        )
        .map_err(|e| self.build_error(e))?;
        let mut loops = Vec::with_capacity(2);
        for (kind, circle, ccw) in [
            (LoopKind::Outer, lower, outward),
            (LoopKind::Inner, upper, !outward),
        ] {
            let trims = self.ring(circle, ccw, |s, k, reversed| {
                s.lifted(circle, k, reversed, &surface, Some(0.0), |p| {
                    (p[1].atan2(p[0]), p[2])
                })
            })?;
            loops.push(self.b.add_loop(kind, trims));
        }
        let surface = self.b.add_surface(surface);
        self.face(surface, !outward, loops, tag);
        Ok(())
    }

    /// The sphere cap over `rim` (a circle about the part's axis): the sphere of `radius` centred on the axis
    /// at height `centre`, the cap's apex above the centre (`apex_up`) or below it, the face's outward normal
    /// with a `+z` part (`facing_up`) or a `-z` part.
    pub(crate) fn cap(
        &mut self,
        rim: &Circle,
        centre: f64,
        radius: f64,
        apex_up: bool,
        facing_up: bool,
        tag: String,
    ) -> Result<(), PartError> {
        let toward = if apex_up { 1.0 } else { -1.0 };
        // The sphere's poles lie on the part's x, off the cap; its longitude and latitude are 0 at the apex.
        let frame = Frame {
            origin: self.ax.point([0.0, 0.0, centre]),
            x_axis: vector(self.ax.z.map(|c| toward * c)),
            z_axis: vector(self.ax.x),
        };
        let half = (CAP_BOX_FACTOR * (rim.radius / radius).asin()).min(FRAC_PI_2);
        let range = (Param::new(-half), Param::new(half));
        let surface = Surface::sphere(&frame, Length::new(radius), range, range)
            .map_err(|e| self.build_error(e))?;
        // In the sphere's frame: x toward the apex, z the part's x, y = z x x.
        let uv = |p: V| {
            let (lx, ly, lz) = (toward * (p[2] - centre), -toward * p[1], p[0]);
            (ly.atan2(lx), lz.atan2(lx.hypot(ly)))
        };
        let trims = self.ring(rim, facing_up, |s, k, reversed| {
            s.lifted(rim, k, reversed, &surface, None, uv)
        })?;
        let surface = self.b.add_surface(surface);
        let l = self.b.add_loop(LoopKind::Outer, trims);
        // The sphere's own normal points away from its centre, which is up exactly when the apex is.
        self.face(surface, facing_up != apex_up, vec![l], tag);
        Ok(())
    }

    /// Adds a face tagged `tag`.
    fn face(&mut self, surface: SurfaceId, reversed: bool, loops: Vec<LoopId>, tag: String) {
        let face = self.b.add_face(surface, reversed, loops, Some(tag.clone()));
        self.faces.push(face);
        self.tags.push(tag);
    }

    /// The part: one shell of the faces made, of `genus` (0 for a part that meets its axis, 1 for a ring).
    /// A tag given to two faces is [`PartError::Parameter`]: tags are unique within a part.
    pub(crate) fn finish(mut self, genus: u32) -> Result<Part, PartError> {
        for (k, tag) in self.tags.iter().enumerate() {
            if self.tags[..k].contains(tag) {
                return Err(PartError::Parameter {
                    part: self.name.clone(),
                    detail: format!(
                        "tag {tag:?} is given to two faces: tags are unique within a part"
                    ),
                });
            }
        }
        let faces = std::mem::take(&mut self.faces);
        let shell = self.b.add_shell(faces, genus);
        self.b.add_solid(vec![shell]);
        let name = self.name.clone();
        match self.b.build() {
            Ok(brep) => Ok(Part { name, brep }),
            Err(e) => Err(PartError::Build {
                part: name,
                detail: e.to_string(),
            }),
        }
    }
}
