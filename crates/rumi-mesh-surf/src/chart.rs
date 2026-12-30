//! The projected chart of a face with one pole (spec E4-05, algorithm step 4, "Sized, a face with a singular trim").
//!
//! One scale `(k_u, k_v)` cannot hold at a pole, where a whole parallel of `u` shrinks to a point, so a face
//! with a pole is triangulated in an orthographic chart instead: the tangent plane at the pole along the mean
//! outward normal of the boundary nodes' normals. A node is the chart point `((x - o) . e1, (x - o) . e2)`, in
//! mm; the pole is one ordinary interior point and the seam is no constraint. Steps 5 and 6 run on the chart's
//! CDT, and a vertex they add is lifted back to the surface ([`Lifter::lift`]).
//!
//! No plane is such a chart for a face that turns too far. Where that chart is refused and the surface is a sphere, the
//! face gets a stereographic one instead ([`Ball`], CR #3429), which covers any part of a sphere but one point.

use crate::Params;
use crate::edges::EdgeCache;
use crate::refine::{Cdt, Plane, insert_uv, kept};
use rumi_brep::query::{closest_point, face_normal, surface_periods, wrap_period};
use rumi_brep::{Brep, FaceId};
use rumi_core::Error;
use rumi_core::tolerance::COINCIDENT;
use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_nurbs::Analytic;
use spade::Triangulation;
use spade::handles::FixedVertexHandle;
use std::collections::{BTreeMap, BTreeSet};

/// The widest a boundary normal may tilt from the chart's normal, in rad: 75 degrees, where the radial direction is
/// foreshortened by its cosine, 0.26 (spec E4-05, step 4; CR #3147). A choice, not a derived value: the widest pole
/// face of the NIST parts that meshes at all tilts 62.3 degrees after its splits, and lens 1's caps about 18.
const MAX_TILT: f64 = 5.0 * std::f64::consts::PI / 12.0;

/// The widest an outline node of a sphere face may tilt from the middle of its stereographic chart, in rad: 150 degrees,
/// where lengths are stretched 15 times (spec E4-05, step 4; CR #3429). A choice, not a derived value: the widest sphere
/// face of the NIST parts is at 130 degrees, stretched 5.6 times.
const MAX_BALL_TILT: f64 = 5.0 * std::f64::consts::PI / 6.0;

/// How near a pole of its sphere a face with no pole of its own must end to get the stereographic chart, in rad: 30 degrees
/// (spec E4-05, step 4; CR #3436). A choice, not a derived value: made-up faces that end under that from both poles go over the
/// insertion budget in (u, v) or end under the minimum angle, and from 30 degrees out none did; no sphere face of the NIST
/// parts ends between 9 and 35 degrees from a pole.
const POLE_REACH: f64 = std::f64::consts::PI / 6.0;

/// The refusal of a face too wide for its chart.
const WIDE: &str = "rumi_mesh_surf::mesh: sized pole face wider than its chart";

/// The refusal of a face with no pole or more than one, and of a whole sphere.
const POLES: &str = "rumi_mesh_surf::mesh: sized face with more than one pole";

/// Newton's iteration limit for a lift (spec E4-05, step 4).
const LIFT_ITERATIONS: usize = 30;

/// A Newton step is at most this fraction of the surface's domain in each direction, so a step near a pole
/// (where the Jacobian is nearly singular) cannot throw the point across the surface.
const LIFT_STEP: f64 = 0.25;

/// The seeds a lift tries about a pole where Newton's Jacobian is singular (`Lifter::off_pole`): a choice, not a
/// derived value: 16 values of the angle parameter, 22.5 degrees apart in parameter, and Newton corrects the rest.
pub(crate) const POLE_RING: usize = 16;

/// One boundary point of a face: its unwrapped uv (for the normal there), its mesh node, and whether it is
/// the point of the face's singular trim.
pub(crate) struct Boundary {
    pub(crate) uv: [f64; 2],
    pub(crate) node: usize,
    pub(crate) pole: bool,
}

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn xyz(p: Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn xyz_v(v: &Vector3) -> V3 {
    [v.x.value(), v.y.value(), v.z.value()]
}

fn point(p: V3) -> Point3 {
    Point3 {
        x: Length::new(p[0]),
        y: Length::new(p[1]),
        z: Length::new(p[2]),
    }
}

/// The chart's right-handed frame `(e1, e2, n)` at the pole `o`: `n` the outward normal.
#[derive(Clone, Copy, Debug)]
struct Frame {
    o: V3,
    e1: V3,
    e2: V3,
    n: V3,
}

impl Frame {
    /// A frame at `o` with unit normal `n`; `e1` is `n` crossed with the coordinate axis it is least aligned with.
    fn new(o: V3, n: V3) -> Self {
        let axis = if n[0].abs() < n[1].abs() && n[0].abs() < n[2].abs() {
            [1.0, 0.0, 0.0]
        } else if n[1].abs() < n[2].abs() {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let e1 = unit(cross(n, axis));
        Self {
            o,
            e1,
            e2: cross(n, e1),
            n,
        }
    }

    /// The chart point of the 3D point `p`.
    fn project(&self, p: V3) -> [f64; 2] {
        let r = sub(p, self.o);
        [dot(r, self.e1), dot(r, self.e2)]
    }

    /// The height of `p` above the tangent plane.
    fn height(&self, p: V3) -> f64 {
        dot(sub(p, self.o), self.n)
    }

    /// The 3D point at chart point `xy` and height `z`.
    fn target(&self, xy: [f64; 2], z: f64) -> V3 {
        [0, 1, 2].map(|k| self.o[k] + xy[0] * self.e1[k] + xy[1] * self.e2[k] + z * self.n[k])
    }
}

fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    a.map(|x| x / l)
}

/// The stereographic chart of a face on a sphere (CR #3429; the projection's formulas: E. W. Weisstein, "Stereographic
/// Projection", MathWorld, eqs. 1 to 7): the sphere seen from its point opposite the face's middle, on the plane that
/// touches it at the middle.
#[derive(Clone, Copy, Debug)]
struct Ball {
    /// The sphere's centre and radius.
    c: V3,
    r: f64,
    /// `(e1, e2, a)` is right-handed, `a` the mean outward normal of the face.
    e1: V3,
    e2: V3,
    /// The direction from `c` to the face's middle, `side` times `a`.
    m: V3,
    /// `+1` where the face's outward normal points away from `c`, `-1` where it points to it.
    side: f64,
}

impl Ball {
    /// The chart of the sphere about `c` of radius `r` for a face of mean outward normal `a`.
    fn new(c: V3, r: f64, a: V3, side: f64) -> Self {
        let f = Frame::new(c, a);
        Self {
            c,
            r,
            e1: f.e1,
            e2: f.e2,
            m: a.map(|x| side * x),
            side,
        }
    }

    /// The chart of the face whose outline is `outline`, node positions `at`; `None` where it is too wide: an outline node tilted
    /// `MAX_BALL_TILT` or more from the middle, or an outline that does not go round the face in the chart (its signed area is not
    /// positive), which then holds the point the sphere is seen from.
    fn over(
        outline: &[(usize, usize)],
        at: impl Fn(usize) -> V3,
        c: V3,
        r: f64,
        side: f64,
    ) -> Option<Self> {
        let ball = Self::new(c, r, middle(outline, &at, c)?, side);
        let twice_area: f64 = outline
            .iter()
            .map(|&(p, q)| {
                let (x, y) = (ball.project(at(p)), ball.project(at(q)));
                x[0] * y[1] - x[1] * y[0]
            })
            .sum();
        let near = outline
            .iter()
            .all(|&(p, _)| ball.tilt(at(p)) < MAX_BALL_TILT);
        (near && twice_area > 0.0).then_some(ball)
    }

    /// The chart point of the 3D point `p`, taken along its direction from the centre.
    fn project(&self, p: V3) -> [f64; 2] {
        let d = unit(sub(p, self.c));
        let k = 2.0 * self.r / (1.0 + dot(d, self.m));
        [k * dot(d, self.e1), k * dot(d, self.e2)]
    }

    /// The sphere point at the chart point `xy`: the inverse of [`Ball::project`].
    fn target(&self, xy: [f64; 2]) -> V3 {
        let [x, y] = xy.map(|t| t / (2.0 * self.r));
        let q = x * x + y * y;
        [0, 1, 2].map(|k| {
            let d = (2.0 * (x * self.e1[k] + y * self.e2[k]) + (1.0 - q) * self.m[k]) / (1.0 + q);
            self.c[k] + self.r * d
        })
    }

    /// The angle at the centre between `p` and the face's middle.
    fn tilt(&self, p: V3) -> f64 {
        dot(unit(sub(p, self.c)), self.m).clamp(-1.0, 1.0).acos()
    }
}

/// How a chart's points and the surface's correspond.
#[derive(Clone, Copy, Debug)]
enum Map {
    /// The tangent plane at the pole (spec E4-05, step 4).
    Tangent(Frame),
    /// The stereographic chart of a sphere face the tangent plane is refused for (CR #3429).
    Ball(Ball),
}

impl Map {
    /// The chart point of the 3D point `p`.
    fn project(&self, p: V3) -> [f64; 2] {
        match self {
            Map::Tangent(frame) => frame.project(p),
            Map::Ball(ball) => ball.project(p),
        }
    }

    /// Whether the triangle `p`, counter-clockwise in the chart, faces the surface's outward side: along the chart's
    /// normal, or on a sphere along the normal at its own centroid.
    fn outward(&self, p: [V3; 3]) -> bool {
        let n = match self {
            Map::Tangent(frame) => frame.n,
            Map::Ball(b) => {
                [0, 1, 2].map(|k| b.side * ((p[0][k] + p[1][k] + p[2][k]) / 3.0 - b.c[k]))
            }
        };
        dot(cross(sub(p[1], p[0]), sub(p[2], p[0])), n) > 0.0
    }
}

/// Lifts chart points to the face's surface.
struct Lifter<'a> {
    brep: &'a Brep,
    face: FaceId,
    periods: [Option<Param>; 2],
    lo: [Param; 2],
    hi: [Param; 2],
}

impl<'a> Lifter<'a> {
    fn new(brep: &'a Brep, face: FaceId) -> Result<Self, Error> {
        let ((u0, u1), (v0, v1)) = brep.surface(brep.face(face).surface).domains();
        Ok(Self {
            brep,
            face,
            periods: surface_periods(brep, brep.face(face), "mesh-surf face")?,
            lo: [u0, v0],
            hi: [u1, v1],
        })
    }

    fn fail(&self, detail: String) -> Error {
        Error::Failed {
            what: "mesh-surf face",
            detail: format!("face {}: {detail}", self.face.index()),
        }
    }

    /// `uv` moved into the domain: whole periods in a closed direction, a clamp in an open one.
    fn wrap(&self, uv: [f64; 2]) -> [Param; 2] {
        let w = wrap_period(self.periods, uv.map(Param::new), self.lo);
        [0, 1].map(|k| Param::new(w[k].value().clamp(self.lo[k].value(), self.hi[k].value())))
    }

    /// The surface point at the chart point `xy`, seeded at height `z` above the tangent plane: the surface
    /// point nearest the 3D target is the start of Newton's iteration on "the chart point of `S(u, v)` is
    /// `xy`" (Jacobian `(e_i . S_u, e_i . S_v)`). Where that Jacobian is singular (a seed on a pole, such as a cone's
    /// apex) the iteration restarts once from [`Lifter::off_pole`]'s seed. Returns the unwrapped `uv` and the surface
    /// point.
    ///
    /// # Errors
    /// `Error::Failed` when the lift ends more than `COINCIDENT` from `xy`, or the surface cannot be evaluated.
    fn lift(&self, frame: &Frame, xy: [f64; 2], z: f64) -> Result<([f64; 2], Point3), Error> {
        let surface = self.brep.surface(self.brep.face(self.face).surface);
        let seed = closest_point(self.brep, self.face, point(frame.target(xy, z)))?;
        let mut w = [seed.uv.0.value(), seed.uv.1.value()];
        let tol = COINCIDENT.length().value();
        let mut miss = f64::INFINITY;
        let mut restarted = false;
        for step in 0..=LIFT_ITERATIONS {
            let q = self.wrap(w);
            let d = surface
                .partials(q[0], q[1], 1)
                .map_err(|e| self.fail(format!("surface: {e}")))?;
            let (s, su, sv) = (xyz_v(&d[0]), xyz_v(&d[1]), xyz_v(&d[2]));
            let p = frame.project(s);
            let r = [p[0] - xy[0], p[1] - xy[1]];
            miss = r[0].hypot(r[1]);
            if miss <= tol || step == LIFT_ITERATIONS {
                break;
            }
            let (e1, e2) = (frame.e1, frame.e2);
            let j = [[dot(e1, su), dot(e1, sv)], [dot(e2, su), dot(e2, sv)]];
            let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
            if det == 0.0 || !det.is_finite() {
                // A pole (a cone's apex, row pole-face): one parameter's chart column vanishes. Restart once from
                // the ring of seeds about it, else give up.
                match (!restarted)
                    .then(|| self.off_pole(frame, xy, w, j))
                    .flatten()
                {
                    Some(seed) => {
                        restarted = true;
                        w = seed;
                        continue;
                    }
                    None => break,
                }
            }
            let dw = [
                (j[1][1] * r[0] - j[0][1] * r[1]) / det,
                (-j[1][0] * r[0] + j[0][0] * r[1]) / det,
            ];
            w = [0, 1].map(|k| {
                let cap = LIFT_STEP * (self.hi[k].value() - self.lo[k].value());
                w[k] - dw[k].clamp(-cap, cap)
            });
        }
        if miss.is_nan() || miss > tol {
            return Err(self.fail(format!(
                "a lifted chart point ({}, {}) is {miss} mm from its chart point, past {tol} mm",
                xy[0], xy[1]
            )));
        }
        let q = self.wrap(w);
        let s = surface
            .evaluate(q[0], q[1])
            .map_err(|e| self.fail(format!("surface: {e}")))?;
        Ok((w, s))
    }

    /// A seed off the pole at `w` for the chart point `xy`, where the Jacobian `j` is singular: the parameter
    /// whose chart column is shorter (`k`, the angle about the pole) moves nothing, so Newton cannot choose it.
    /// The other (`m`) steps by `|xy|` over its column's length, to first order out to `xy`'s distance from the
    /// pole, either way; of `POLE_RING` values of `k` over its domain, the seed is the surface point whose chart
    /// point is nearest `xy`. `None` when both columns vanish or no seed is off the pole.
    fn off_pole(
        &self,
        frame: &Frame,
        xy: [f64; 2],
        w: [f64; 2],
        j: [[f64; 2]; 2],
    ) -> Option<[f64; 2]> {
        let surface = self.brep.surface(self.brep.face(self.face).surface);
        let column = |c: usize| j[0][c].hypot(j[1][c]);
        let (k, m) = if column(0) <= column(1) {
            (0, 1)
        } else {
            (1, 0)
        };
        let reach = column(m);
        if reach == 0.0 || !reach.is_finite() {
            return None;
        }
        let dm = xy[0].hypot(xy[1]) / reach;
        let (lo, hi) = (self.lo[k].value(), self.hi[k].value());
        // The seeds are laid out from the pole itself: `w` may be a step past it that the domain clamped back
        // (row pole-lift), and from there the nearer seed would sit short of `dm`.
        let pole = self.wrap(w).map(Param::value);
        let mut best: Option<(f64, [f64; 2])> = None;
        for i in 0..POLE_RING {
            for sign in [1.0, -1.0] {
                let mut c = pole;
                c[k] = lo + (hi - lo) * (i as f64 + 0.5) / POLE_RING as f64;
                c[m] = pole[m] + sign * dm;
                let q = self.wrap(c);
                if q[m].value() == pole[m] {
                    continue; // clamped back onto the pole
                }
                let Ok(s) = surface.evaluate(q[0], q[1]) else {
                    continue;
                };
                let p = frame.project(xyz(s));
                let off = (p[0] - xy[0]).hypot(p[1] - xy[1]);
                if best.is_none_or(|(b, _)| off < b) {
                    best = Some((off, q.map(Param::value)));
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// The surface point at the sphere point `x`, with its unwrapped `uv`.
    ///
    /// # Errors
    /// `Error::Failed` when the surface point is more than `COINCIDENT` from `x`, or the surface cannot be evaluated.
    fn on_ball(&self, x: V3) -> Result<([f64; 2], Point3), Error> {
        let near = closest_point(self.brep, self.face, point(x))?;
        let w = [near.uv.0.value(), near.uv.1.value()];
        let q = self.wrap(w);
        let s = self
            .brep
            .surface(self.brep.face(self.face).surface)
            .evaluate(q[0], q[1])
            .map_err(|e| self.fail(format!("surface: {e}")))?;
        let off = sub(xyz(s), x);
        let (miss, tol) = (dot(off, off).sqrt(), COINCIDENT.length().value());
        if miss.is_nan() || miss > tol {
            return Err(self.fail(format!(
                "a lifted point of the sphere's chart is {miss} mm from its sphere point, past {tol} mm"
            )));
        }
        Ok((w, s))
    }

    /// The face's outward unit normal at an unwrapped `uv`, `None` at a pole.
    fn normal(&self, uv: [f64; 2]) -> Option<V3> {
        let q = self.wrap(uv);
        face_normal(self.brep, self.face, q[0], q[1])
            .ok()
            .map(|v| xyz_v(&v))
    }
}

/// The boundary segments of `rings` between two nodes, each with how often it is traversed: a seam's twice, once per
/// trim, so an odd count is a constraint.
fn segments(rings: &[Vec<Boundary>]) -> BTreeMap<(usize, usize), usize> {
    let mut count = BTreeMap::new();
    for (p, q) in steps(rings) {
        *count.entry((p.min(q), p.max(q))).or_default() += 1;
    }
    count
}

/// The segments of `rings` between two nodes, in travel order.
fn steps(rings: &[Vec<Boundary>]) -> impl Iterator<Item = (usize, usize)> + '_ {
    rings.iter().flat_map(|ring| {
        (0..ring.len())
            .map(|k| (ring[k].node, ring[(k + 1) % ring.len()].node))
            .filter(|(p, q)| p != q)
    })
}

/// The direction of the mean outward normal over the area of a face whose outline is `outline`: the unit vector along
/// `sum (p - c) x (q - c)` over its segments, which a loop winds counter-clockwise about the outward normal. `None` when
/// there is no such direction (no outline).
fn middle(outline: &[(usize, usize)], at: impl Fn(usize) -> V3, c: V3) -> Option<V3> {
    let sum = outline.iter().fold([0.0; 3], |s, &(p, q)| {
        let x = cross(sub(at(p), c), sub(at(q), c));
        [0, 1, 2].map(|k| s[k] + x[k])
    });
    let a = unit(sum);
    a.iter().all(|x| x.is_finite()).then_some(a)
}

/// The face the tangent-plane chart refuses with `what`: triangulated in the stereographic chart when its surface is a
/// sphere (CR #3429), else that refusal.
///
/// # Errors
/// `Error::NotImplemented` with `what` when the surface is no sphere, for a whole sphere, and for a face an outline node of
/// which is `MAX_BALL_TILT` or more from its middle; `Error::Failed` as [`triangulate`].
fn on_a_sphere(
    brep: &Brep,
    face: FaceId,
    rings: &[Vec<Boundary>],
    cache: &mut EdgeCache<'_>,
    params: &Params,
    what: &'static str,
) -> Result<Vec<[usize; 3]>, Error> {
    let Some((c, r, _)) = sphere_of(brep, face) else {
        return Err(Error::NotImplemented { what });
    };
    match ball_of(brep, face, rings, cache, c, r)? {
        Ok((lifter, ball)) => fill(brep, face, rings, cache, params, lifter, Map::Ball(ball)),
        Err(what) => Err(Error::NotImplemented { what }),
    }
}

/// The center, the radius and the axis of the sphere `face` lies on; `None` when its surface is no analytic sphere.
fn sphere_of(brep: &Brep, face: FaceId) -> Option<(V3, f64, V3)> {
    match brep.surface(brep.face(face).surface).analytic() {
        Some(Analytic::Sphere { frame, radius }) => Some((
            xyz(frame.origin),
            radius.value(),
            unit(xyz_v(&frame.z_axis)),
        )),
        _ => None,
    }
}

/// Whether the point `x` of a sphere of center `c` is less than `POLE_REACH` from a pole, an end of its `axis` (a unit vector).
fn is_near_a_pole(x: V3, c: V3, axis: V3) -> bool {
    dot(unit(sub(x, c)), axis).abs() > POLE_REACH.cos()
}

/// The sized face with no pole of its own that ends near one: triangulated in the stereographic chart when its surface is a
/// sphere, a node of its loops is near a pole ([`is_near_a_pole`]) and that chart takes it (CR #3436). `None` for every other
/// face, which keeps the (u, v) plane.
///
/// # Errors
/// `Error::Failed` as [`triangulate`].
pub(crate) fn near_a_pole(
    brep: &Brep,
    face: FaceId,
    rings: &[Vec<Boundary>],
    cache: &mut EdgeCache<'_>,
    params: &Params,
) -> Result<Option<Vec<[usize; 3]>>, Error> {
    let Some((c, r, axis)) = sphere_of(brep, face) else {
        return Ok(None);
    };
    let near = |p: &Boundary| is_near_a_pole(xyz(cache.positions()[p.node]), c, axis);
    if !rings.iter().flatten().any(near) {
        return Ok(None);
    }
    match ball_of(brep, face, rings, cache, c, r)? {
        Ok((lifter, ball)) => {
            fill(brep, face, rings, cache, params, lifter, Map::Ball(ball)).map(Some)
        }
        Err(_) => Ok(None),
    }
}

/// The stereographic chart of a face on the sphere of center `c` and radius `r`, or the name of its refusal: `POLES` for a whole
/// sphere, `WIDE` for a face it does not reach round ([`Ball::over`]).
///
/// # Errors
/// `Error::Failed` when no boundary node has a normal.
fn ball_of<'a>(
    brep: &'a Brep,
    face: FaceId,
    rings: &[Vec<Boundary>],
    cache: &EdgeCache<'_>,
    c: V3,
    r: f64,
) -> Result<Result<(Lifter<'a>, Ball), &'static str>, Error> {
    let lifter = Lifter::new(brep, face)?;
    let count = segments(rings);
    let outline: Vec<(usize, usize)> = steps(rings)
        .filter(|&(p, q)| count[&(p.min(q), p.max(q))] % 2 == 1)
        .collect();
    let at = |i: usize| xyz(cache.positions()[i]);
    if outline.is_empty() {
        return Ok(Err(POLES));
    }
    let side = rings
        .iter()
        .flatten()
        .filter(|p| !p.pole)
        .find_map(|p| Some(dot(lifter.normal(p.uv)?, sub(at(p.node), c)).signum()))
        .ok_or_else(|| lifter.fail("no boundary node has a normal".to_string()))?;
    Ok(Ball::over(&outline, at, c, r, side)
        .map(|ball| (lifter, ball))
        .ok_or(WIDE))
}

/// Triangulates a sized face with one pole in the chart. `rings` are the face's loops' boundary points in travel
/// order, wound by the loops: a segment whose two nodes occur an odd number of times among them is a constraint.
///
/// # Errors
/// `Error::NotImplemented`, unless the face is on a sphere and [`on_a_sphere`] takes it, for a face with more than one pole, one whose boundary normals' mean is short or one of
/// them is 75 degrees or more from the chart's normal (wider than its chart), or one of them is 90 degrees or more
/// from it (past a hemisphere); `Error::Failed` when
/// a lift misses, the face is over its insertion budget, or a chart triangle faces away from the chart's normal.
pub(crate) fn triangulate(
    brep: &Brep,
    face: FaceId,
    rings: &[Vec<Boundary>],
    cache: &mut EdgeCache<'_>,
    params: &Params,
) -> Result<Vec<[usize; 3]>, Error> {
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf face",
        detail: format!("face {}: {detail}", face.index()),
    };
    if params.sizing.is_none() {
        return Err(fail("the chart is for a sized mesh".to_string()));
    }
    let poles: BTreeSet<usize> = rings
        .iter()
        .flatten()
        .filter(|p| p.pole)
        .map(|p| p.node)
        .collect();
    if poles.len() != 1 {
        return on_a_sphere(brep, face, rings, cache, params, POLES);
    }
    let pole = *poles.first().expect("one pole");
    let lifter = Lifter::new(brep, face)?;
    // The mean of the boundary nodes' outward normals (the pole's is undefined and left out): `n`.
    let mut seen = BTreeSet::new();
    let mut normals: Vec<V3> = Vec::new();
    for p in rings.iter().flatten() {
        if !p.pole && seen.insert(p.node) {
            normals.extend(lifter.normal(p.uv));
        }
    }
    if normals.is_empty() {
        return Err(fail("no boundary node has a normal".to_string()));
    }
    let mean = [0, 1, 2].map(|k| normals.iter().map(|v| v[k]).sum::<f64>() / normals.len() as f64);
    // When every normal is within `MAX_TILT` of the mean direction the mean is longer than `cos(MAX_TILT)`.
    let cos = MAX_TILT.cos();
    let len = dot(mean, mean).sqrt();
    if len.is_nan() || len <= cos {
        return on_a_sphere(brep, face, rings, cache, params, WIDE);
    }
    let n = unit(mean);
    // A boundary normal at 90 degrees or more from `n`: no plane is a chart for the face (CR #3147).
    if normals.iter().any(|v| dot(*v, n) <= 0.0) {
        let past = "rumi_mesh_surf::mesh: sized pole face past a hemisphere";
        return on_a_sphere(brep, face, rings, cache, params, past);
    }
    if normals.iter().any(|v| dot(*v, n) <= cos) {
        return on_a_sphere(brep, face, rings, cache, params, WIDE);
    }
    let o = xyz(cache.positions()[pole]);
    let map = Map::Tangent(Frame::new(o, n));
    fill(brep, face, rings, cache, params, lifter, map)
}

/// Triangulates the face in the chart `map`: the CDT of its boundary nodes, then steps 5 and 6 in the chart's plane.
///
/// # Errors
/// `Error::Failed` when two nodes are one chart point, a loop crosses itself, a lift misses, the face is over its insertion
/// budget, or a triangle does not face outward.
fn fill(
    brep: &Brep,
    face: FaceId,
    rings: &[Vec<Boundary>],
    cache: &mut EdgeCache<'_>,
    params: &Params,
    lifter: Lifter<'_>,
    map: Map,
) -> Result<Vec<[usize; 3]>, Error> {
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf face",
        detail: format!("face {}: {detail}", face.index()),
    };
    // The chart's CDT: one vertex per node.
    let mut cdt = Cdt::new();
    let mut node_of: Vec<usize> = Vec::new();
    let mut uv_of: Vec<[f64; 2]> = Vec::new();
    let mut handle: BTreeMap<usize, FixedVertexHandle> = BTreeMap::new();
    for p in rings.iter().flatten() {
        if handle.contains_key(&p.node) {
            continue;
        }
        let pos = xyz(cache.positions()[p.node]);
        let [x, y] = map.project(pos);
        let h = insert_uv(&mut cdt, x, y).map_err(|e| fail(format!("insert: {e}")))?;
        if h.index() < node_of.len() {
            return Err(fail(format!(
                "node {} is at the chart point of node {}",
                p.node,
                node_of[h.index()]
            )));
        }
        node_of.push(p.node);
        uv_of.push(lifter.wrap(p.uv).map(Param::value));
        handle.insert(p.node, h);
    }
    // A segment whose nodes occur an odd number of times among the trims is a constraint: the seam is
    // traversed once per trim, so it is not one.
    for ((a, b), c) in segments(rings) {
        if c % 2 == 1 {
            let (ha, hb) = (handle[&a], handle[&b]);
            if !cdt.can_add_constraint(ha, hb) {
                return Err(fail("a loop crosses another constraint".to_string()));
            }
            cdt.add_constraint(ha, hb);
        }
    }
    let boundary = node_of.len();
    let mut plane = ChartPlane { lifter, map, uv_of };
    // Steps 5 and 6, as on a uv face, in the chart's plane.
    crate::refine::run(
        brep,
        face,
        &mut cdt,
        &mut plane,
        &mut node_of,
        boundary,
        cache,
        params,
    )?;
    // A face that asked for a boundary piece to be split is discarded by the caller: no orientation check, no flip.
    if cache.has_asks() {
        return Ok(Vec::new());
    }
    let mut tris = Vec::new();
    // The flip pass, on CDT vertex indices: the chart's seam is no constraint, so it flips like any edge.
    let tris_cdt = kept(&mut cdt);
    let tris_cdt = crate::refine::flip_pass(brep, face, &cdt, tris_cdt, &node_of, cache, params)?;
    for t in tris_cdt {
        let [a, b, c] = t.map(|i| node_of[i]);
        if a == b || b == c || a == c {
            return Err(fail("a chart triangle repeats a node".to_string()));
        }
        // Counter-clockwise in the chart is counter-clockwise seen along the outward normal: no swap.
        let p = [a, b, c].map(|i| xyz(cache.positions()[i]));
        if !map.outward(p) {
            return Err(fail(format!(
                "chart triangle {a}, {b}, {c} does not face along the chart's normal"
            )));
        }
        tris.push([a, b, c]);
    }
    Ok(tris)
}

/// The chart as the plane of steps 5 and 6: CDT points are chart points in mm, a vertex is lifted by
/// [`Lifter::lift`], and the chord is read by `closest_point` (spec E4-05, step 6, "Chord read").
struct ChartPlane<'a> {
    lifter: Lifter<'a>,
    map: Map,
    /// The (wrapped) uv of each CDT vertex, for the normals at a triangle's corners.
    uv_of: Vec<[f64; 2]>,
}

impl ChartPlane<'_> {
    fn xy(cdt: &Cdt, i: usize) -> [f64; 2] {
        let p = cdt.vertex(FixedVertexHandle::from_index(i)).position();
        [p.x, p.y]
    }
}

impl Plane for ChartPlane<'_> {
    fn corner_uv(&self, _: &Cdt, i: usize) -> [f64; 2] {
        self.uv_of[i]
    }

    fn centroid(&self, cdt: &Cdt, t: [usize; 3], _: &[[f64; 2]; 3]) -> [f64; 2] {
        let p = t.map(|i| Self::xy(cdt, i));
        [0, 1].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0)
    }

    fn miss(
        &self,
        brep: &Brep,
        face: FaceId,
        _: &[[f64; 2]; 3],
        g: [f64; 3],
    ) -> Result<f64, Error> {
        Ok(closest_point(brep, face, point(g))?.distance.value())
    }

    fn place(
        &self,
        brep: &Brep,
        face: FaceId,
        uv: &[[f64; 2]; 3],
        c: [f64; 3],
    ) -> Option<[f64; 2]> {
        let at = match &self.map {
            Map::Tangent(frame) => frame.project(c),
            // The centre of the triangle's circle on the sphere lies along the triangle's own normal. The direction of its 3D
            // circumcentre is the opposite one when the circle is wider than a hemisphere, and lost when it is one.
            Map::Ball(b) => {
                let surface = brep.surface(brep.face(face).surface);
                let mut p = [[0.0; 3]; 3];
                for (p, uv) in p.iter_mut().zip(uv) {
                    let q = self.lifter.wrap(*uv);
                    *p = xyz(surface.evaluate(q[0], q[1]).ok()?);
                }
                let n = unit(cross(sub(p[1], p[0]), sub(p[2], p[0])));
                b.project([0, 1, 2].map(|k| b.c[k] + b.r * b.side * n[k]))
            }
        };
        at.iter().all(|x| x.is_finite()).then_some(at)
    }

    fn tiny(&self, cdt: &Cdt, t: [usize; 3], _: f64) -> bool {
        let p = t.map(|i| Self::xy(cdt, i));
        (0..3).any(|k| {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            (a[0] - b[0]).hypot(a[1] - b[1]) < COINCIDENT.length().value()
        })
    }

    fn lift_new(
        &mut self,
        _: &Brep,
        face: FaceId,
        cdt: &Cdt,
        node_of: &mut Vec<usize>,
        cache: &mut EdgeCache<'_>,
    ) -> Result<(), Error> {
        let first = node_of.len();
        let frame = match &self.map {
            Map::Tangent(frame) => *frame,
            Map::Ball(ball) => {
                for i in first..cdt.num_vertices() {
                    let (w, s) = self.lifter.on_ball(ball.target(Self::xy(cdt, i)))?;
                    node_of.push(cache.add_node(s));
                    self.uv_of.push(self.lifter.wrap(w).map(Param::value));
                }
                return Ok(());
            }
        };
        // The height above the tangent plane of each vertex: its node's, or, for a vertex not yet lifted, the
        // mean of its neighbours' (spread outward from the lifted ones).
        let mut at: Vec<Option<f64>> = (0..cdt.num_vertices())
            .map(|i| {
                node_of
                    .get(i)
                    .map(|&n| frame.height(xyz(cache.positions()[n])))
            })
            .collect();
        let mut pending: Vec<usize> = (first..cdt.num_vertices()).collect();
        while !pending.is_empty() {
            let mut next = Vec::new();
            let mut done = Vec::new();
            for &i in &pending {
                let hs: Vec<f64> = cdt
                    .vertex(FixedVertexHandle::from_index(i))
                    .out_edges()
                    .filter_map(|e| at[e.to().fix().index()])
                    .collect();
                if hs.is_empty() {
                    next.push(i);
                } else {
                    done.push((i, hs.iter().sum::<f64>() / hs.len() as f64));
                }
            }
            if done.is_empty() {
                return Err(Error::Failed {
                    what: "mesh-surf face",
                    detail: format!(
                        "face {}: an added vertex has no neighbour with a height",
                        face.index()
                    ),
                });
            }
            for (i, z) in done {
                at[i] = Some(z);
            }
            pending = next;
        }
        for (i, z) in at.iter().enumerate().skip(first) {
            let (w, s) = self
                .lifter
                .lift(&frame, Self::xy(cdt, i), z.expect("seeded height"))?;
            node_of.push(cache.add_node(s));
            self.uv_of.push(self.lifter.wrap(w).map(Param::value));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput, TrimKind, VertexId};
    use rumi_core::units::{Length, Param, Point2, Point3, Vector3};
    use rumi_nurbs::{Curve2D, Frame, Surface, circle_arc_3d, sphere_patch};
    use std::collections::BTreeMap;
    use std::f64::consts::{FRAC_PI_2, TAU};

    const R: f64 = 10.0;

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn vec3(x: f64, y: f64, z: f64) -> Vector3 {
        Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A latitude band of the sphere of radius `R` about the origin, all the way round, as one face with a
    /// seam at longitude 0: the parallel at `lat0` (a singular trim when it is `-pi/2`), the seam up, the
    /// parallel at `lat1` (singular at `pi/2`), the seam down. Returns the face and its vertices.
    fn band(lat0: f64, lat1: f64) -> (Brep, FaceId, Vec<VertexId>) {
        let mut b = BrepBuilder::new(NoChecker);
        let z = vec3(0., 0., 1.);
        let frame = Frame {
            origin: pt(0., 0., 0.),
            x_axis: vec3(1., 0., 0.),
            z_axis: z,
        };
        let s = b.add_surface(
            sphere_patch(
                &frame,
                Length::new(R),
                (Param::new(0.0), Param::new(TAU)),
                (Param::new(lat0), Param::new(lat1)),
            )
            .unwrap(),
        );
        let on = |lat: f64| pt(R * lat.cos(), 0., R * lat.sin());
        let (va, vb) = (b.add_vertex(on(lat0)), b.add_vertex(on(lat1)));
        let knots: Vec<Param> = [0., 0., 1., 1.].map(Param::new).to_vec();
        let uv = |u: f64, v: f64| Point2 {
            x: Length::new(u),
            y: Length::new(v),
        };
        let mut line = |from: (f64, f64), to: (f64, f64)| {
            b.add_curve2d(
                Curve2D::new(
                    1,
                    knots.clone(),
                    vec![uv(from.0, from.1), uv(to.0, to.1)],
                    None,
                )
                .unwrap(),
            )
        };
        let (c_bottom, c_right, c_top, c_left) = (
            line((0., lat0), (TAU, lat0)),
            line((TAU, lat0), (TAU, lat1)),
            line((TAU, lat1), (0., lat1)),
            line((0., lat1), (0., lat0)),
        );
        let unit = (Param::new(0.0), Param::new(1.0));
        let parallel = |b: &mut BrepBuilder, lat: f64, v: VertexId| {
            let f = Frame {
                origin: pt(0., 0., R * lat.sin()),
                x_axis: vec3(1., 0., 0.),
                z_axis: z,
            };
            let c = circle_arc_3d(
                &f,
                Length::new(R * lat.cos()),
                Param::new(0.0),
                Param::new(TAU),
            )
            .unwrap();
            let dom = c.domain();
            let c3 = b.add_curve3d(c);
            b.add_edge(c3, dom, [v, v])
        };
        let meridian = Frame {
            origin: pt(0., 0., 0.),
            x_axis: vec3(1., 0., 0.),
            z_axis: vec3(0., -1., 0.),
        };
        let arc = circle_arc_3d(
            &meridian,
            Length::new(R),
            Param::new(lat0),
            Param::new(lat1),
        )
        .unwrap();
        let dom = arc.domain();
        let c3 = b.add_curve3d(arc);
        let seam = b.add_edge(c3, dom, [va, vb]);
        let end = |lat: f64| {
            (lat.abs() - FRAC_PI_2).abs() < rumi_core::tolerance::KNOT_ROUND_OFF.param().value()
        };
        let mut trims = Vec::new();
        for (lat, v, c2, rev) in [(lat0, va, c_bottom, false), (lat1, vb, c_top, true)] {
            if end(lat) {
                trims.push((None, [v, v], false, Some(TrimKind::Singular), c2));
            } else {
                let e = parallel(&mut b, lat, v);
                trims.push((Some(e), [v, v], rev, None, c2));
            }
        }
        let [bottom, top] = [trims.remove(0), trims.remove(0)];
        let order = [
            bottom,
            (Some(seam), [va, vb], false, None, c_right),
            top,
            (Some(seam), [vb, va], true, None, c_left),
        ];
        let ids: Vec<_> = order
            .into_iter()
            .map(|(edge, vertices, reversed, kind, curve)| {
                b.add_trim(TrimInput {
                    edge,
                    vertices,
                    reversed,
                    kind,
                    curve,
                    domain: unit,
                })
            })
            .collect();
        let l = b.add_loop(LoopKind::Outer, ids);
        let f = b.add_face(s, false, vec![l], None);
        (b.build().unwrap(), f, vec![va, vb])
    }

    fn sized(budget: usize) -> Params {
        Params {
            chord: rumi_core::tolerance::DistTol::new(Length::new(0.05)),
            angle: rumi_core::tolerance::AngTol::new(0.5).unwrap(),
            max_points_per_face: budget,
            sizing: Some(crate::Sizing {
                max_edge: Length::new(1.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
        }
    }

    fn mesh_band(lat0: f64, lat1: f64) -> Result<(Vec<Point3>, Vec<[usize; 3]>), Error> {
        let (brep, f, vs) = band(lat0, lat1);
        let p = sized(100_000);
        let mut cache = EdgeCache::new(&brep, vs, &p);
        let tris = crate::face::triangulate(&brep, f, &mut cache, &p)?;
        Ok((cache.positions().to_vec(), tris))
    }

    #[test]
    fn sphere_cap_pole_is_one_interior_node() {
        // oracle: closed form. The cap is the sphere r 10 above latitude 72 degrees (18 degrees of half-width,
        // inside the 45 degree bound); the pole is (0, 0, 10) and every node lies on the sphere. In the chart
        // the pole is one ordinary vertex and the seam (the meridian at longitude 0) is no constraint, so
        // every edge of the mesh but the rim's pieces borders two triangles, and the pole's fan is closed.
        two_poles_and_a_hemisphere_are_not_implemented();
        let lat0 = 72f64.to_radians();
        let (pos, tris) = mesh_band(lat0, FRAC_PI_2).unwrap();
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        let radius = |i: usize| {
            let p = pos[i];
            (p.x.value().powi(2) + p.y.value().powi(2) + p.z.value().powi(2)).sqrt()
        };
        let used: std::collections::BTreeSet<usize> = tris.iter().flatten().copied().collect();
        for &i in &used {
            assert!(
                (radius(i) - R).abs() <= coincident,
                "node {i} off the sphere"
            );
        }
        let at_pole = |i: usize| (pos[i].z.value() - R).abs() <= coincident;
        assert_eq!(used.iter().filter(|&&i| at_pole(i)).count(), 1);
        // No triangle repeats a node: none is a pole sliver that was dropped.
        assert!(
            tris.iter()
                .all(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
        );
        let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for t in &tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let on_rim = |i: usize| (pos[i].z.value() - R * lat0.sin()).abs() <= coincident;
        for (&(a, b), &n) in &edges {
            let rim = on_rim(a) && on_rim(b);
            assert_eq!(n, if rim { 1 } else { 2 }, "edge {a}-{b}");
        }
        // Every triangle faces outward: its normal has a positive component along its centroid.
        for t in &tris {
            let p = t.map(|i| pos[i]);
            let d = |a: Point3, b: Point3| {
                [
                    b.x.value() - a.x.value(),
                    b.y.value() - a.y.value(),
                    b.z.value() - a.z.value(),
                ]
            };
            let (u, v) = (d(p[0], p[1]), d(p[0], p[2]));
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let g: Vec<f64> = (0..3)
                .map(|k| p.iter().map(|q| [q.x, q.y, q.z][k].value()).sum::<f64>())
                .collect();
            assert!(n.iter().zip(&g).map(|(a, b)| a * b).sum::<f64>() > 0.0);
        }
    }

    /// oracle: spec E4-05 step 6, "Boundary-piece split". The cap above latitude 50 degrees (40 degrees of half-width), sized with a
    /// 20 degree floor and a coarse `max_edge`, asks to have a rim piece split (a circumcentre falls off the face or encroaches a piece); a face
    /// that asks is discarded by `mesh`, so it returns no triangles, with no flip pass or orientation check.
    #[test]
    fn an_asking_chart_face_returns_no_triangles() {
        let (brep, f, vs) = band(50f64.to_radians(), FRAC_PI_2);
        let p = Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..sized(100_000)
        };
        let mut cache = EdgeCache::new(&brep, vs, &p);
        let tris = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap();
        assert!(cache.has_asks(), "the cap asked for nothing");
        assert!(tris.is_empty(), "{} triangles", tris.len());
    }

    /// The spec's two refusals, run by `sphere_cap_pole_is_one_interior_node`.
    fn two_poles_and_a_hemisphere_are_not_implemented() {
        // oracle: the spec's two refusals. A band from pole to pole has two singular trims; the hemisphere
        // above latitude 0 has an equator whose normals are 90 degrees from the mean normal.
        let two = mesh_band(-FRAC_PI_2, FRAC_PI_2).unwrap_err();
        assert!(
            matches!(&two, Error::NotImplemented { what }
                if *what == "rumi_mesh_surf::mesh: sized face with more than one pole"),
            "{two:?}"
        );
        let half = mesh_band(0.0, FRAC_PI_2).unwrap_err();
        assert!(
            matches!(&half, Error::NotImplemented { what }
                if *what == "rumi_mesh_surf::mesh: sized pole face wider than its chart"),
            "{half:?}"
        );
    }

    /// The cap of the sphere above `lat0` with no seam: the rim as one outer loop of one trim, the pole as an
    /// inner loop of one singular trim.
    fn seam_free_cap(lat0: f64) -> (Brep, FaceId, Vec<VertexId>) {
        let mut b = BrepBuilder::new(NoChecker);
        let z = vec3(0., 0., 1.);
        let frame = Frame {
            origin: pt(0., 0., 0.),
            x_axis: vec3(1., 0., 0.),
            z_axis: z,
        };
        let s = b.add_surface(
            sphere_patch(
                &frame,
                Length::new(R),
                (Param::new(0.0), Param::new(TAU)),
                (Param::new(lat0), Param::new(FRAC_PI_2)),
            )
            .unwrap(),
        );
        let (va, vb) = (
            b.add_vertex(pt(R * lat0.cos(), 0., R * lat0.sin())),
            b.add_vertex(pt(0., 0., R)),
        );
        let knots: Vec<Param> = [0., 0., 1., 1.].map(Param::new).to_vec();
        let mut line = |from: (f64, f64), to: (f64, f64)| {
            let uv = |(u, v): (f64, f64)| Point2 {
                x: Length::new(u),
                y: Length::new(v),
            };
            b.add_curve2d(Curve2D::new(1, knots.clone(), vec![uv(from), uv(to)], None).unwrap())
        };
        let (c_rim, c_pole) = (
            line((0., lat0), (TAU, lat0)),
            line((TAU, FRAC_PI_2), (0., FRAC_PI_2)),
        );
        let f = Frame {
            origin: pt(0., 0., R * lat0.sin()),
            x_axis: vec3(1., 0., 0.),
            z_axis: z,
        };
        let c = circle_arc_3d(
            &f,
            Length::new(R * lat0.cos()),
            Param::new(0.0),
            Param::new(TAU),
        )
        .unwrap();
        let dom = c.domain();
        let c3 = b.add_curve3d(c);
        let e = b.add_edge(c3, dom, [va, va]);
        let unit = (Param::new(0.0), Param::new(1.0));
        let rim = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [va, va],
            reversed: false,
            kind: None,
            curve: c_rim,
            domain: unit,
        });
        let pole = b.add_trim(TrimInput {
            edge: None,
            vertices: [vb, vb],
            reversed: false,
            kind: Some(TrimKind::Singular),
            curve: c_pole,
            domain: unit,
        });
        let outer = b.add_loop(LoopKind::Outer, vec![rim]);
        let inner = b.add_loop(LoopKind::Inner, vec![pole]);
        let face = b.add_face(s, false, vec![outer, inner], None);
        (b.build().unwrap(), face, vec![va, vb])
    }

    #[test]
    fn a_cap_with_no_seam_meshes_in_the_chart() {
        // oracle: closed form. The cap above latitude 72 degrees of the sphere r 10: area 2 pi R^2 (1 - sin 72),
        // every node on the sphere, the pole one node, every edge but the rim's pieces borders two triangles.
        let lat0 = 72f64.to_radians();
        let (brep, f, vs) = seam_free_cap(lat0);
        let p = sized(100_000);
        let mut cache = EdgeCache::new(&brep, vs, &p);
        let tris = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap();
        let pos = cache.positions();
        assert!(!tris.is_empty());
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        let used: std::collections::BTreeSet<usize> = tris.iter().flatten().copied().collect();
        for &i in &used {
            let q = pos[i];
            let r = (q.x.value().powi(2) + q.y.value().powi(2) + q.z.value().powi(2)).sqrt();
            assert!((r - R).abs() <= coincident, "node {i} off the sphere");
        }
        let at_pole = |i: usize| (pos[i].z.value() - R).abs() <= coincident;
        assert_eq!(used.iter().filter(|&&i| at_pole(i)).count(), 1);
        let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for t in &tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let on_rim = |i: usize| (pos[i].z.value() - R * lat0.sin()).abs() <= coincident;
        for (&(a, b), &n) in &edges {
            assert_eq!(
                n,
                if on_rim(a) && on_rim(b) { 1 } else { 2 },
                "edge {a}-{b}"
            );
        }
        let area: f64 = tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| pos[i]);
                let d = |p: Point3, q: Point3| {
                    [
                        q.x.value() - p.x.value(),
                        q.y.value() - p.y.value(),
                        q.z.value() - p.z.value(),
                    ]
                };
                let (u, v) = (d(a, b), d(a, c));
                let n = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
            })
            .sum();
        let exact = TAU * R * R * (1.0 - lat0.sin());
        // The rim is a polygon within the chord bound of its circle of radius R cos(lat0): its area, and the cap's,
        // fall short by at most about 2 * chord / (R cos lat0), relative.
        assert!(
            (area - exact).abs() <= 2.0 * p.chord.length().value() / (R * lat0.cos()) * exact,
            "area {area} vs {exact}"
        );
    }

    #[test]
    fn a_cap_60_degrees_wide_meshes_in_the_chart() {
        // oracle: closed form, CR #3147. The cap above latitude 30 degrees of the sphere r 10: its rim normals are 60
        // degrees from the axis, and the mean normal `n` leans about 8 degrees toward the seam whose nodes `face.rs`
        // samples (normals up to the pole), so the widest rim normal is about 68 degrees from `n`: past the old
        // 45-degree limit, inside the 75-degree one. Its area is 2 pi R^2 (1 - sin 30), within the rim polygon's
        // shortfall (as `a_cap_with_no_seam_meshes_in_the_chart`).
        let lat0 = 30f64.to_radians();
        let (brep, f, vs) = seam_free_cap(lat0);
        let p = sized(100_000);
        let mut cache = EdgeCache::new(&brep, vs, &p);
        let tris = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap();
        let pos = cache.positions();
        assert!(!tris.is_empty());
        let area: f64 = tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| xyz(pos[i]));
                0.5 * dot(cross(sub(b, a), sub(c, a)), cross(sub(b, a), sub(c, a))).sqrt()
            })
            .sum();
        let exact = TAU * R * R * (1.0 - lat0.sin());
        assert!(
            (area - exact).abs() <= 2.0 * p.chord.length().value() / (R * lat0.cos()) * exact,
            "area {area} vs {exact}"
        );
    }

    #[test]
    fn a_cap_past_the_limit_is_wider_than_its_chart_and_one_past_a_hemisphere_is_named() {
        // oracle: the spec's two refusals, CR #3147. The cap above latitude 20 degrees has rim normals 70 degrees from
        // the axis, and about 82 from the mean normal `n`, which leans toward the sampled seam: past the 75-degree
        // limit, short of 90. The cap above latitude -30 degrees is past a hemisphere: its rim normals point below
        // the equator, and some is 90 degrees or more from `n` (about 137), so no plane is a chart for it.
        let refusal = |deg: f64| {
            let (brep, f, vs) = seam_free_cap(deg.to_radians());
            let p = sized(100_000);
            let mut cache = EdgeCache::new(&brep, vs, &p);
            crate::face::triangulate(&brep, f, &mut cache, &p).unwrap_err()
        };
        let wide = refusal(20.0);
        assert!(
            matches!(&wide, Error::NotImplemented { what }
                if *what == "rumi_mesh_surf::mesh: sized pole face wider than its chart"),
            "{wide:?}"
        );
        let past = refusal(-30.0);
        assert!(
            matches!(&past, Error::NotImplemented { what }
                if *what == "rumi_mesh_surf::mesh: sized pole face past a hemisphere"),
            "{past:?}"
        );
    }

    /// One face on the analytic sphere of radius `R` about the origin: longitudes 0 to `width`, latitudes `lat0` to
    /// `lat1`. A full turn has a seam at longitude 0; a latitude of a pole is a singular trim. `hollow`: the face's
    /// outward normal points to the centre, and its loop runs the other way (`CONVENTIONS.md`, Loop orientation).
    fn ball_face(width: f64, lat0: f64, lat1: f64, hollow: bool) -> (Brep, FaceId, Vec<VertexId>) {
        let mut b = BrepBuilder::new(NoChecker);
        let z = vec3(0., 0., 1.);
        let frame = |lon: f64, h: f64, z: Vector3| Frame {
            origin: pt(0., 0., h),
            x_axis: vec3(lon.cos(), lon.sin(), 0.),
            z_axis: z,
        };
        let full = width == TAU;
        let is_pole = |lat: f64| lat.abs() == FRAC_PI_2;
        let range = |a: f64, b: f64| (Param::new(a), Param::new(b));
        let s = b.add_surface(
            Surface::sphere(
                &frame(0., 0., z),
                Length::new(R),
                range(0., width),
                range(lat0, lat1),
            )
            .unwrap(),
        );
        // The corners: one vertex a latitude where its two ends are one point.
        let mut vertices = Vec::new();
        let ends = [lat0, lat1].map(|lat| {
            let mut at = |lon: f64| {
                let v = b.add_vertex(pt(
                    R * lat.cos() * lon.cos(),
                    R * lat.cos() * lon.sin(),
                    R * lat.sin(),
                ));
                vertices.push(v);
                v
            };
            let first = at(0.0);
            [
                first,
                if full || is_pole(lat) {
                    first
                } else {
                    at(width)
                },
            ]
        });
        let arc = |b: &mut BrepBuilder, f: Frame, r: f64, a: (f64, f64), v: [VertexId; 2]| {
            let c = circle_arc_3d(&f, Length::new(r), Param::new(a.0), Param::new(a.1)).unwrap();
            let dom = c.domain();
            let c = b.add_curve3d(c);
            b.add_edge(c, dom, v)
        };
        let parallels = [(lat0, ends[0]), (lat1, ends[1])].map(|(lat, v)| {
            (!is_pole(lat)).then(|| {
                let f = frame(0., R * lat.sin(), z);
                arc(&mut b, f, R * lat.cos(), (0., width), v)
            })
        });
        let mut meridian = |lon: f64, k: usize| {
            let f = frame(lon, 0., vec3(lon.sin(), -lon.cos(), 0.));
            arc(&mut b, f, R, (lat0, lat1), [ends[0][k], ends[1][k]])
        };
        let left = meridian(0., 0);
        let right = if full { left } else { meridian(width, 1) };
        // (edge, against the edge, from (u, v), to (u, v), vertices), counter-clockwise in (u, v).
        let w = width;
        let mut sides = vec![
            (parallels[0], false, (0., lat0), (w, lat0), ends[0]),
            (
                Some(right),
                false,
                (w, lat0),
                (w, lat1),
                [ends[0][1], ends[1][1]],
            ),
            (
                parallels[1],
                true,
                (w, lat1),
                (0., lat1),
                [ends[1][1], ends[1][0]],
            ),
            (
                Some(left),
                true,
                (0., lat1),
                (0., lat0),
                [ends[1][0], ends[0][0]],
            ),
        ];
        if hollow {
            sides.reverse();
            for (_, against, from, to, v) in &mut sides {
                *against = !*against;
                std::mem::swap(from, to);
                v.reverse();
            }
        }
        let trims = sides
            .into_iter()
            .map(|(edge, against, from, to, vertices)| {
                let uv = |(u, v): (f64, f64)| Point2 {
                    x: Length::new(u),
                    y: Length::new(v),
                };
                let knots = [0., 0., 1., 1.].map(Param::new).to_vec();
                let line = Curve2D::new(1, knots, vec![uv(from), uv(to)], None).unwrap();
                let curve = b.add_curve2d(line);
                b.add_trim(TrimInput {
                    edge,
                    vertices,
                    reversed: against && edge.is_some(),
                    kind: edge.is_none().then_some(TrimKind::Singular),
                    curve,
                    domain: range(0., 1.),
                })
            })
            .collect();
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(s, hollow, vec![l], None);
        (b.build().unwrap(), f, vertices)
    }

    /// The parameters of `mesh_ball`. The size is coarse: the chart's area limit asks for ever finer triangles towards a wide
    /// rim (spec E4-05, step 4), so a cap of 149 degrees at `sized`'s 1 mm is 38,000 of them.
    fn coarse() -> Params {
        Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(4.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..sized(100_000)
        }
    }

    /// `ball_face` meshed sized: its nodes and triangles.
    fn mesh_ball(
        width: f64,
        lat0: f64,
        lat1: f64,
        hollow: bool,
    ) -> Result<(Vec<Point3>, Vec<[usize; 3]>), Error> {
        let (brep, f, vs) = ball_face(width, lat0, lat1, hollow);
        let p = coarse();
        let mut cache = EdgeCache::new(&brep, vs, &p);
        // As `mesh` does: a face that asks for boundary pieces to be split is triangulated again after they are.
        for _ in 0..crate::SPLIT_ROUND_CAP {
            let tris = crate::face::triangulate(&brep, f, &mut cache, &p)?;
            if !cache.has_asks() {
                return Ok((cache.positions().to_vec(), tris));
            }
            for piece in cache.take_asks() {
                cache.split_piece(piece)?;
            }
        }
        panic!(
            "the face still asks after {} rounds",
            crate::SPLIT_ROUND_CAP
        );
    }

    /// Checks a sized mesh of `ball_face`: its area against the closed form `R^2 width (sin lat1 - sin lat0)`, every
    /// node on the sphere, every triangle facing outward, and a border no triangle side of which lies inside the face.
    fn check_ball(what: &str, width: f64, lat0: f64, lat1: f64) {
        for hollow in [false, true] {
            let what = format!("{what}, hollow {hollow}");
            let (pos, tris) =
                mesh_ball(width, lat0, lat1, hollow).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert!(!tris.is_empty(), "{what}: no triangles");
            let coincident = COINCIDENT.length().value();
            let mut area = 0.0;
            let mut sides: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            for t in &tris {
                let p = t.map(|i| xyz(pos[i]));
                for q in p {
                    assert!((dot(q, q).sqrt() - R).abs() <= coincident, "{what}: {q:?}");
                }
                let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                area += 0.5 * dot(n, n).sqrt();
                let out = dot(n, p[0]) * if hollow { -1.0 } else { 1.0 };
                assert!(out > 0.0, "{what}: triangle {t:?} faces inward");
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *sides.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            // On the outline: on a parallel that is not a pole, or on an end meridian of a face short of a full turn.
            let on_outline = |i: usize| {
                let q = xyz(pos[i]);
                let rim = [lat0, lat1]
                    .iter()
                    .any(|l| l.abs() != FRAC_PI_2 && (q[2] - R * l.sin()).abs() <= coincident);
                let end = |lon: f64| (q[0] * lon.sin() - q[1] * lon.cos()).abs() <= coincident;
                rim || (width != TAU && (end(0.0) || end(width)))
            };
            for (&(a, b), &n) in &sides {
                assert!(n <= 2, "{what}: {n} triangles at {a}-{b}");
                assert!(
                    n == 2 || (on_outline(a) && on_outline(b)),
                    "{what}: a hole at {a}-{b}"
                );
            }
            // The outline is a polygon within the chord of its circles, the smallest of radius `r`: the area falls short
            // by at most about 2 chord / r, relative (as `a_cap_with_no_seam_meshes_in_the_chart`).
            let r = [lat0, lat1]
                .iter()
                .filter(|l| l.abs() != FRAC_PI_2)
                .map(|l| R * l.cos())
                .fold(R, f64::min);
            let exact = R * R * width * (lat1.sin() - lat0.sin());
            let bound = 2.0 * coarse().chord.length().value() / r * exact;
            assert!(
                (area - exact).abs() <= bound,
                "{what}: area {area} vs {exact}"
            );
        }
    }

    /// oracle: closed form (CR #3429). Caps of 70 and 90 degrees (a hemisphere), and of 120, 130 and 149 degrees, past one: the
    /// three refusals of the tangent-plane chart. On an analytic sphere each meshes in the stereographic chart.
    #[test]
    fn a_wide_cap_of_an_analytic_sphere_meshes() {
        for deg in [70.0f64, 90.0, 120.0, 130.0, 149.0] {
            let lat0 = (90.0 - deg).to_radians();
            check_ball(&format!("cap of {deg} degrees"), TAU, lat0, FRAC_PI_2);
        }
    }

    /// oracle: closed form (CR #3429). A slice from pole to pole, 28.6 degrees wide (NIST ftc_06 ap242-e2's faces 11 and 12): two
    /// poles, both on the outline.
    #[test]
    fn a_slice_with_two_poles_meshes() {
        check_ball("slice", 28.6f64.to_radians(), -FRAC_PI_2, FRAC_PI_2);
    }

    /// oracle: closed form (CR #3429). Half a cap of 130 degrees (NIST ftc_06 ap242-e2's faces 6, 7, 62 and 79): the pole lies on
    /// the outline.
    #[test]
    fn half_a_wide_cap_meshes() {
        check_ball("half cap", TAU / 2.0, -40f64.to_radians(), FRAC_PI_2);
    }

    /// `check_ball` of a face with no pole of its own, and no angle of its triangles under the smallest asked for.
    fn check_near(what: &str, width: f64, lat0: f64, lat1: f64) {
        check_ball(what, width, lat0, lat1);
        let floor = coarse().sizing.unwrap().min_angle.value();
        for hollow in [false, true] {
            let (pos, tris) = mesh_ball(width, lat0, lat1, hollow).unwrap();
            for t in &tris {
                let p = t.map(|i| xyz(pos[i]));
                for k in 0..3 {
                    let (u, v) = (sub(p[(k + 1) % 3], p[k]), sub(p[(k + 2) % 3], p[k]));
                    let n = cross(u, v);
                    let angle = dot(n, n).sqrt().atan2(dot(u, v));
                    assert!(
                        angle >= floor,
                        "{what}, hollow {hollow}: {angle} rad at {t:?}"
                    );
                }
            }
        }
    }

    /// oracle: closed form (CR #3436). A slice 60 degrees wide that ends 5 degrees short of a pole, where a step in longitude is a
    /// twelfth of its length at the equator: no pole on its loops, so the tangent-plane chart never sees it.
    #[test]
    fn a_slice_that_ends_near_a_pole_meshes() {
        check_near(
            "near slice",
            TAU / 6.0,
            -10f64.to_radians(),
            85f64.to_radians(),
        );
    }

    /// oracle: closed form (CR #3436). Half a turn that ends 25 degrees from both poles.
    #[test]
    fn a_half_turn_that_ends_near_both_poles_meshes() {
        let lat = 65f64.to_radians();
        check_near("half turn", TAU / 2.0, -lat, lat);
    }

    /// oracle: closed form (CR #3436). A full ring that ends 28 degrees from both poles has no middle to see it from, so the
    /// stereographic chart refuses it; it keeps the (u, v) plane, where it meshes.
    #[test]
    fn a_ring_near_both_poles_keeps_its_plane() {
        let lat = 62f64.to_radians();
        check_ball("ring", TAU, -lat, lat);
    }

    /// oracle: closed form (CR #3436). A node is near a pole under 30 degrees from the sphere's axis, at either end of it.
    #[test]
    fn near_a_pole_is_under_30_degrees_at_either_end() {
        let (c, axis) = ([3.0, -2.0, 5.0], unit([1.0, 2.0, -2.0]));
        let side = unit(cross(axis, [0.0, 0.0, 1.0]));
        let at = |deg: f64| {
            let t = deg.to_radians();
            [0, 1, 2].map(|k| c[k] + R * (t.cos() * axis[k] + t.sin() * side[k]))
        };
        for (deg, near) in [(1.0, true), (29.9, true), (30.1, false), (90.0, false)] {
            assert_eq!(is_near_a_pole(at(deg), c, axis), near, "{deg}");
            assert_eq!(
                is_near_a_pole(at(180.0 - deg), c, axis),
                near,
                "{deg} from the other"
            );
        }
    }

    /// oracle: closed form (CR #3429). The mean outward normal over the cap's area is the axis, `(0, 0, 1)`, whatever the seam: its
    /// segments, one each way, are not in the outline. With the seam's in one direction only it leans.
    #[test]
    fn a_seam_does_not_tilt_the_middle_of_a_cap() {
        // The rim at latitude -40 degrees, then (node 36, the pole) the seam up and down between node 0 and the pole.
        let lat = -40f64.to_radians();
        let mut nodes: Vec<V3> = (0..36)
            .map(|i| {
                let u = TAU * f64::from(i) / 36.0;
                [
                    R * lat.cos() * u.cos(),
                    R * lat.cos() * u.sin(),
                    R * lat.sin(),
                ]
            })
            .collect();
        nodes.push([0.0, 0.0, R]);
        let ring = |order: &[usize]| -> Vec<Boundary> {
            let at = |&node: &usize| Boundary {
                uv: [0.0; 2],
                node,
                pole: node == 36,
            };
            order.iter().map(at).collect()
        };
        let rim: Vec<usize> = (0..36).collect();
        let seamed: Vec<usize> = (0..36).chain([0, 36]).collect();
        let outline = |order: &[usize]| {
            let rings = [ring(order)];
            let count = segments(&rings);
            steps(&rings)
                .filter(|&(p, q)| count[&(p.min(q), p.max(q))] % 2 == 1)
                .collect::<Vec<_>>()
        };
        let axis = |o: &[(usize, usize)]| middle(o, |i| nodes[i], [0.0; 3]).expect("a middle");
        assert_eq!(outline(&rim), outline(&seamed));
        let a = axis(&outline(&seamed));
        let coincident = COINCIDENT.length().value();
        assert!(a[0].hypot(a[1]) * R <= coincident && a[2] > 0.0, "{a:?}");
        // One side of the seam alone would tilt it: the pole's segment closes no loop with the rim.
        let one_way: Vec<_> = outline(&rim).into_iter().chain([(0, 36)]).collect();
        let b = axis(&one_way);
        assert!(b[0].hypot(b[1]) * R > coincident, "{b:?}");
    }

    /// oracle: closed form (CR #3429). A point tilted `t` from the middle lies `2 R tan(t / 2)` from the chart's origin (MathWorld,
    /// "Stereographic Projection", eq. 7), and its chart point lifts back to it.
    #[test]
    fn a_ball_charts_a_tilt_at_twice_the_tangent_of_its_half() {
        let c = [3.0, -2.0, 5.0];
        let coincident = COINCIDENT.length().value();
        for side in [1.0, -1.0] {
            let ball = Ball::new(c, R, unit([1.0, 2.0, -2.0]), side);
            for deg in [0.0f64, 30.0, 90.0, 130.0, 149.0] {
                let (sin, cos) = deg.to_radians().sin_cos();
                let p = [0, 1, 2].map(|k| c[k] + R * (cos * ball.m[k] + sin * ball.e1[k]));
                let xy = ball.project(p);
                let want = 2.0 * R * (0.5 * deg.to_radians()).tan();
                assert!(
                    (xy[0] - want).abs() <= coincident,
                    "{deg}: {xy:?} vs {want}"
                );
                assert!(xy[1].abs() <= coincident, "{deg}: {xy:?}");
                let off = sub(ball.target(xy), p);
                assert!(dot(off, off).sqrt() <= coincident, "{deg}: off by {off:?}");
            }
        }
    }

    /// oracle: closed form (CR #3429). At a point tilted `t` a step along the sphere is stretched by `1 / cos^2(t / 2)` in the chart,
    /// the same along the tilt and across it, and the two steps stay square: the chart keeps angles.
    #[test]
    fn a_ball_stretches_a_step_the_same_in_every_direction() {
        let c = [3.0, -2.0, 5.0];
        // A central difference of `h` rad is off by a relative `h^2` times the function's third derivative over its first, under
        // 100 at 149 degrees: `h` puts that at the bound below.
        let bound = rumi_core::tolerance::MESH_OCCT_REL.ratio().value();
        let h = (bound / 100.0).sqrt();
        for side in [1.0, -1.0] {
            let ball = Ball::new(c, R, unit([1.0, 2.0, -2.0]), side);
            let at = |t: f64, lon: f64| {
                let p = [0, 1, 2].map(|k| {
                    c[k] + R
                        * (t.cos() * ball.m[k]
                            + t.sin() * (lon.cos() * ball.e1[k] + lon.sin() * ball.e2[k]))
                });
                ball.project(p)
            };
            for deg in [30.0f64, 90.0, 130.0, 149.0] {
                let (t, lon) = (deg.to_radians(), 0.7);
                let slope = |a: [f64; 2], b: [f64; 2], step: f64| {
                    [0, 1].map(|k| (b[k] - a[k]) / (2.0 * step * R))
                };
                let along = slope(at(t - h, lon), at(t + h, lon), h);
                let across = slope(at(t, lon - h), at(t, lon + h), h * t.sin());
                let want = 1.0 / (0.5 * t).cos().powi(2);
                for (what, v) in [("along", along), ("across", across)] {
                    let got = v[0].hypot(v[1]);
                    assert!(
                        (got - want).abs() <= bound * want,
                        "{what} {deg}: {got} vs {want}"
                    );
                }
                let square = along[0] * across[0] + along[1] * across[1];
                assert!(square.abs() <= bound * want * want, "{deg}: {square}");
            }
        }
    }

    /// oracle: closed form (CR #3429). The sphere less three discs of 44 degrees about directions 75 degrees from `-z`, a third of a turn
    /// apart. Its middle is `+z`, no outline node is more than 180 - (75 - 44) = 149 degrees from it, and `-z`, the point the
    /// sphere is seen from, is in the face: too wide by the outline's area alone. The three discs themselves are not.
    #[test]
    fn a_face_that_holds_the_point_it_is_seen_from_is_too_wide() {
        let mut nodes: Vec<V3> = Vec::new();
        let mut holes = Vec::new();
        for i in 0..3 {
            let (lon, tilt) = (TAU * f64::from(i) / 3.0, 75f64.to_radians());
            let axis = [tilt.sin() * lon.cos(), tilt.sin() * lon.sin(), -tilt.cos()];
            let f = super::Frame::new([0.0; 3], axis);
            let (sin, cos) = 44f64.to_radians().sin_cos();
            let first = nodes.len();
            for k in 0..36 {
                let u = TAU * f64::from(k) / 36.0;
                nodes.push(
                    [0, 1, 2].map(|j| {
                        R * (cos * f.n[j] + sin * (u.cos() * f.e1[j] + u.sin() * f.e2[j]))
                    }),
                );
            }
            // Counter-clockwise about the disc's axis is round the disc; the other way is round the rest.
            holes.extend((0..36).map(|k| (first + (k + 1) % 36, first + k)));
        }
        let at = |i: usize| nodes[i];
        let m = middle(&holes, at, [0.0; 3]).expect("a middle");
        assert!(m[2] > 0.999, "{m:?}");
        let ball = Ball::new([0.0; 3], R, m, 1.0);
        let widest = nodes.iter().map(|&p| ball.tilt(p)).fold(0.0, f64::max);
        assert!(widest < MAX_BALL_TILT, "{}", widest.to_degrees());
        assert!(Ball::over(&holes, at, [0.0; 3], R, 1.0).is_none());
        for disc in holes.chunks(36) {
            let round: Vec<_> = disc.iter().map(|&(p, q)| (q, p)).collect();
            assert!(Ball::over(&round, at, [0.0; 3], R, 1.0).is_some());
        }
    }

    /// oracle: closed form (CR #3429). Three points of the parallel at latitude -30 degrees, counter-clockwise seen from above: the
    /// circle through them, taken round the pole, has its middle at the pole, the chart's origin. Its 3D circumcenter is below the
    /// sphere's center, in the opposite direction.
    #[test]
    fn a_triangle_wider_than_a_hemisphere_has_its_circle_center_on_its_own_side() {
        let lat = -30f64.to_radians();
        let (brep, face, _) = ball_face(TAU, lat, FRAC_PI_2, false);
        let plane = ChartPlane {
            lifter: Lifter::new(&brep, face).unwrap(),
            map: Map::Ball(Ball::new([0.0; 3], R, [0.0, 0.0, 1.0], 1.0)),
            uv_of: Vec::new(),
        };
        let uv = [0.0, 1.0, 2.0].map(|k| [TAU * k / 3.0, lat]);
        let at = plane
            .place(&brep, face, &uv, [0.0, 0.0, R * lat.sin()])
            .expect("a place");
        assert!(at[0].hypot(at[1]) <= COINCIDENT.length().value(), "{at:?}");
    }

    /// oracle: the spec's refusals (CR #3429). A whole sphere has no outline, and a cap of 160 degrees is past the 150 degree limit;
    /// each is refused by name, as is the same cap seen from inside.
    #[test]
    fn a_whole_sphere_and_a_cap_past_150_degrees_are_refused() {
        for hollow in [false, true] {
            for (lat0, want) in [
                (
                    -FRAC_PI_2,
                    "rumi_mesh_surf::mesh: sized face with more than one pole",
                ),
                (
                    -70f64.to_radians(),
                    "rumi_mesh_surf::mesh: sized pole face wider than its chart",
                ),
            ] {
                let e = mesh_ball(TAU, lat0, FRAC_PI_2, hollow).unwrap_err();
                assert!(
                    matches!(&e, Error::NotImplemented { what } if *what == want),
                    "from latitude {lat0}, hollow {hollow}: {e:?}"
                );
            }
        }
    }

    #[test]
    fn a_small_sphere_cap_meets_the_rim_radius_bound() {
        // oracle: closed form. The cap above latitude lat0 of the sphere r 10, meshed at the default chord: area
        // 2 pi R^2 (1 - sin lat0) within max(MESH_OCCT_REL, mesh_area_rel(R cos lat0)), the rim polygon's radius
        // (CR #2957), not R's: the rim's circle is the smaller one, so the bound is the looser.
        for deg in [80.0f64, 85.0, 88.0] {
            let lat0 = deg.to_radians();
            let (brep, f, vs) = seam_free_cap(lat0);
            let p = Params::default();
            let mut cache = EdgeCache::new(&brep, vs, &p);
            let tris = crate::face::triangulate(&brep, f, &mut cache, &p).unwrap();
            let pos = cache.positions();
            let area: f64 = tris
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| pos[i]);
                    let d = |p: Point3, q: Point3| {
                        [
                            q.x.value() - p.x.value(),
                            q.y.value() - p.y.value(),
                            q.z.value() - p.z.value(),
                        ]
                    };
                    let (u, v) = (d(a, b), d(a, c));
                    let n = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
                })
                .sum();
            let exact = TAU * R * R * (1.0 - lat0.sin());
            let bound = rumi_core::tolerance::MESH_OCCT_REL.ratio().value().max(
                rumi_core::tolerance::mesh_area_rel(Length::new(R * lat0.cos()))
                    .ratio()
                    .value(),
            );
            assert!(
                (area - exact).abs() <= bound * exact,
                "lat {deg}: area {area} vs {exact}, rel {} over bound {bound}",
                (area - exact).abs() / exact
            );
        }
    }

    /// The cone with its apex at the origin, opening up `+Z` at `half_angle` from the axis, up to height `h`: one
    /// face, its apex a singular trim (a pole), its rim a circle, a seam along the `x` axis's generator.
    fn apex_cone(half_angle: f64, h: f64) -> (Brep, FaceId) {
        let mut b = BrepBuilder::new(NoChecker);
        let z = vec3(0., 0., 1.);
        let axis = Frame {
            origin: pt(0., 0., 0.),
            x_axis: vec3(1., 0., 0.),
            z_axis: z,
        };
        let s = b.add_surface(
            rumi_nurbs::apex_cone_patch(
                &axis,
                Param::new(half_angle),
                (Param::new(0.0), Param::new(TAU)),
                (Length::new(0.0), Length::new(h)),
            )
            .unwrap(),
        );
        let rho = h * half_angle.tan();
        let (apex, rim) = (b.add_vertex(pt(0., 0., 0.)), b.add_vertex(pt(rho, 0., h)));
        let knots: Vec<Param> = [0., 0., 1., 1.].map(Param::new).to_vec();
        let uv = |u: f64, v: f64| Point2 {
            x: Length::new(u),
            y: Length::new(v),
        };
        let mut line = |from: (f64, f64), to: (f64, f64)| {
            b.add_curve2d(
                Curve2D::new(
                    1,
                    knots.clone(),
                    vec![uv(from.0, from.1), uv(to.0, to.1)],
                    None,
                )
                .unwrap(),
            )
        };
        let (c_bottom, c_right, c_top, c_left) = (
            line((0., 0.), (TAU, 0.)),
            line((TAU, 0.), (TAU, h)),
            line((TAU, h), (0., h)),
            line((0., h), (0., 0.)),
        );
        let top = Frame {
            origin: pt(0., 0., h),
            x_axis: vec3(1., 0., 0.),
            z_axis: z,
        };
        let circle =
            circle_arc_3d(&top, Length::new(rho), Param::new(0.0), Param::new(TAU)).unwrap();
        let dom = circle.domain();
        let c3 = b.add_curve3d(circle);
        let rim_edge = b.add_edge(c3, dom, [rim, rim]);
        let generator =
            rumi_nurbs::Curve3D::new(1, knots.clone(), vec![pt(0., 0., 0.), pt(rho, 0., h)], None)
                .unwrap();
        let dom = generator.domain();
        let c3 = b.add_curve3d(generator);
        let seam = b.add_edge(c3, dom, [apex, rim]);
        let unit = (Param::new(0.0), Param::new(1.0));
        let order = [
            (
                None,
                [apex, apex],
                false,
                Some(TrimKind::Singular),
                c_bottom,
            ),
            (Some(seam), [apex, rim], false, None, c_right),
            (Some(rim_edge), [rim, rim], true, None, c_top),
            (Some(seam), [rim, apex], true, None, c_left),
        ];
        let ids: Vec<_> = order
            .into_iter()
            .map(|(edge, vertices, reversed, kind, curve)| {
                b.add_trim(TrimInput {
                    edge,
                    vertices,
                    reversed,
                    kind,
                    curve,
                    domain: unit,
                })
            })
            .collect();
        let l = b.add_loop(LoopKind::Outer, ids);
        let f = b.add_face(s, false, vec![l], None);
        (b.build().unwrap(), f)
    }

    #[test]
    fn the_pole_restart_seeds_from_the_pole_when_newton_stepped_past_it() {
        // oracle: closed form, spec E4-05 step 4 (CR #3147): the restart's seeds are "`|(x, y)|` out along the other
        // parameter" from the pole. Row pole-lift: on NIST ctc_04 rd's face 115 (a cone) Newton's first step from a seed
        // on the far generator ran through the apex to v = -0.000358 (clamped onto the apex, v = 0), and the seeds were
        // laid out from that unclamped v, so the nearer sat at v = 5e-6 instead of 0.00036 and the lift failed at a
        // chart point 0.6 um from the apex. On the cone z = rho / tan(50 degrees) (v is the height, the apex at v = 0)
        // with the chart at the apex along -Z, the seed for a chart point at |(x, y)| = 0.6 um from a step that ended at
        // v = -0.000358 is |(x, y)| over the v column's chart length out from the apex, at whichever angle is best.
        let ha = 50f64.to_radians();
        let (brep, f) = apex_cone(ha, 5.0);
        let frame = super::Frame::new([0., 0., 0.], [0., 0., -1.]);
        let lifter = Lifter::new(&brep, f).unwrap();
        let surface = brep.surface(brep.face(f).surface);
        let past = [std::f64::consts::PI, -0.000_358];
        let q = lifter.wrap(past);
        assert_eq!(
            q[1].value(),
            0.0,
            "the step past the apex is clamped onto it"
        );
        let d = surface.partials(q[0], q[1], 1).unwrap();
        let (su, sv) = (xyz_v(&d[1]), xyz_v(&d[2]));
        let j = [
            [dot(frame.e1, su), dot(frame.e1, sv)],
            [dot(frame.e2, su), dot(frame.e2, sv)],
        ];
        let xy = [-0.000_158_705_579_429_339_26, -0.000_577_196_353_953_884_4];
        let seed = lifter.off_pole(&frame, xy, past, j).expect("a seed");
        let want = xy[0].hypot(xy[1]) / j[0][1].hypot(j[1][1]);
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            (seed[1] - want).abs() <= coincident * want,
            "seed v {} vs {want}",
            seed[1]
        );
        // And the lift seeded there reaches the chart point.
        let s = surface
            .evaluate(Param::new(seed[0]), Param::new(seed[1]))
            .unwrap();
        let p = frame.project(xyz(s));
        assert!(
            (p[0] - xy[0]).hypot(p[1] - xy[1]) < xy[0].hypot(xy[1]),
            "{p:?}"
        );
    }

    #[test]
    fn a_chart_point_beside_a_cones_apex_lifts_to_the_surface() {
        // oracle: closed form. On the cone z = rho / tan(50 degrees) about +Z with its apex at the origin, the chart
        // at the apex with n = -Z (the outward side) takes (x, y) to (x, -y) seen along n, and lifts it to the cone
        // point above it: rho = |(x, y)|, z = rho / tan(50 degrees). The points are within 0.1 mm of the apex, where
        // the NIST cones' lifts missed by exactly their distance from it (ctc_02 face 433, ctc_04_rd face 65; row
        // pole-face); heights on the outward side put `closest_point`'s seed on the apex, where `S_u` is zero and
        // Newton's Jacobian singular.
        let ha = 50f64.to_radians();
        let (brep, f) = apex_cone(ha, 5.0);
        let frame = super::Frame::new([0., 0., 0.], [0., 0., -1.]);
        let lifter = Lifter::new(&brep, f).unwrap();
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        for xy in [
            [-0.008_470_041_793_682_465, 0.005_832_509_647_093_574_5],
            [-0.063_040_621_863_653_33, 0.037_937_082_443_505_62],
            [1e-3, 0.0],
            [0.0, -2e-5],
            [0.05, 0.05],
        ] {
            for height in [0.0, 0.5, 2.0] {
                let (_, s) = lifter.lift(&frame, xy, height).unwrap();
                let p = frame.project(xyz(s));
                assert!(
                    (p[0] - xy[0]).hypot(p[1] - xy[1]) <= coincident,
                    "{xy:?} at {height}: {p:?}"
                );
                let rho = xy[0].hypot(xy[1]);
                assert!(
                    (s.z.value() - rho / ha.tan()).abs() <= coincident,
                    "{xy:?} at {height}: z {} vs {}",
                    s.z.value(),
                    rho / ha.tan()
                );
            }
        }
    }

    #[test]
    fn a_lifted_chart_point_is_within_coincident_of_its_chart_point() {
        // oracle: closed form. On the sphere r 10 about the origin with the chart at the pole (0, 0, 10) and
        // n = +Z, the chart point (x, y) lifts to z = sqrt(100 - x^2 - y^2); the lift's chart point is (x, y).
        let (brep, f, _) = band(72f64.to_radians(), FRAC_PI_2);
        let frame = super::Frame::new([0., 0., R], [0., 0., 1.]);
        let lifter = Lifter::new(&brep, f).unwrap();
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        for xy in [[0.0, 0.0], [1.0, 0.0], [-2.0, 1.5], [0.3, -2.9], [0.0, 2.5]] {
            let (_, s) = lifter.lift(&frame, xy, 0.0).unwrap();
            let p = frame.project(xyz(s));
            assert!(
                (p[0] - xy[0]).hypot(p[1] - xy[1]) <= coincident,
                "{xy:?} -> {p:?}"
            );
            let z = (R * R - xy[0] * xy[0] - xy[1] * xy[1]).sqrt();
            assert!(
                (s.z.value() - z).abs() <= coincident,
                "{xy:?}: z {} vs {z}",
                s.z.value()
            );
        }
    }
}
