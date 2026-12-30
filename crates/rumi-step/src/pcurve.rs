//! Pcurves computed by inversion and fit (spec E3-06, "Pcurves").

use rumi_core::units::{Length, Param, Point3, Ratio};
use rumi_nurbs::{Analytic, Curve2D, Curve3D, Surface};

use crate::Error;
use crate::geometry::dist;

/// One trim to fit: the edge's curve laid on the face's surface.
pub struct Trim<'a> {
    /// The face's surface.
    pub surface: &'a Surface,
    /// The edge's 3D curve.
    pub edge: &'a Curve3D,
    /// True when the trim runs opposite to the edge (E1-06, trim-to-edge map).
    pub reversed: bool,
    /// The edge's distance tolerance.
    pub tolerance: Length,
    /// The largest edge-to-surface distance the fit accepts (the builder's ceiling, ADR-0027): an edge off its
    /// surface by more than `tolerance` and within this reads, and the builder widens its tolerance to the gap.
    pub ceiling: Length,
    /// The face's instance number, for errors.
    pub face: u64,
    /// The edge's instance number, for errors.
    pub edge_id: u64,
}

/// Samples of the first fit; doubled until the fit is accepted (spec E3-06, "A B-spline surface keeps the fit").
const N0: usize = 8;
/// Most spans a fit may use before it is `PcurveFit` (spec E3-06, "A B-spline surface keeps the fit").
const MAX_SPANS: usize = 64;
/// Half the samples of the gap check: it runs at `2 * CHECK_SAMPLES + 1` = 65 fractions, 8 times
/// `PcurveOnEdge`'s `N` (spec E3-06, "A B-spline surface keeps the fit"; CR #2204).
const CHECK_SAMPLES: usize = 32;
/// First-guess grid points per direction over the surface's domain.
const GUESS_GRID: usize = 16;
/// Samples along an edge when [`crossing`] looks for where it meets an iso-line.
const CROSSING_SAMPLES: usize = 32;
/// Halvings of the sample interval [`crossing`] bisects (2^-50 of it, past the f64 noise of a parameter).
const BISECTIONS: usize = 50;

type Uv = [f64; 2];

fn nurbs(e: impl ToString) -> Error {
    Error::Nurbs(rumi_nurbs::Error::Inversion(e.to_string()))
}

/// A collapsed row of a surface's domain: the whole row sits at one point (a cone's apex, a sphere's pole, a
/// B-spline net's repeated row).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pole {
    /// The coordinate the row fixes: 0 for a collapsed `u` end, 1 for a collapsed `v` end.
    pub(crate) axis: usize,
    /// That coordinate's value, the domain end the row lies on.
    pub(crate) value: f64,
    /// The point the row collapses to.
    pub(crate) point: rumi_core::units::Point3,
}

/// The collapsed rows at the four ends of `surface`'s domain, `v` ends first: an analytic surface's known rows
/// (`Surface::poles`), else (E3-06 "Pole") a row is collapsed only if all five samples along it meet.
pub(crate) fn poles(surface: &Surface) -> Result<Vec<Pole>, Error> {
    // An analytic surface knows its collapsed rows exactly; only a B-spline is sampled.
    if surface.analytic().is_some() {
        return Ok(surface
            .poles()
            .into_iter()
            .map(|q| Pole {
                axis: q.axis,
                value: q.value.value(),
                point: q.point,
            })
            .collect());
    }
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (lo, hi) = ([u0.value(), v0.value()], [u1.value(), v1.value()]);
    let coincident = rumi_core::tolerance::COINCIDENT.length().value();
    let mut out = Vec::new();
    for axis in [1, 0] {
        let free = 1 - axis;
        for value in [lo[axis], hi[axis]] {
            let row: Vec<_> = [0.0, 0.25, 0.5, 0.75, 1.0]
                .iter()
                .map(|f| {
                    let x = lo[free] + f * (hi[free] - lo[free]);
                    let (u, v) = if axis == 1 { (x, value) } else { (value, x) };
                    surface
                        .evaluate(Param::new(u), Param::new(v))
                        .map_err(nurbs)
                })
                .collect::<Result<_, _>>()?;
            if row.iter().all(|p| dist(*p, row[0]) <= coincident) {
                out.push(Pole {
                    axis,
                    value,
                    point: row[0],
                });
            }
        }
    }
    Ok(out)
}

/// A surface with its domain and which directions close on themselves.
struct Face<'a> {
    surface: &'a Surface,
    lo: Uv,
    hi: Uv,
    closed: [bool; 2],
    /// The collapsed rows of the domain (a cone's apex row, a sphere's pole, a B-spline's repeated row).
    poles: Vec<Pole>,
}

impl<'a> Face<'a> {
    fn new(surface: &'a Surface) -> Result<Self, Error> {
        let ((u0, u1), (v0, v1)) = surface.domains();
        let (lo, hi) = ([u0.value(), v0.value()], [u1.value(), v1.value()]);
        let at = |u: f64, v: f64| {
            surface
                .evaluate(Param::new(u), Param::new(v))
                .map_err(nurbs)
        };
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        let mut closed = [true; 2];
        for f in [0.0, 0.5, 1.0] {
            let (um, vm) = (lo[0] + f * (hi[0] - lo[0]), lo[1] + f * (hi[1] - lo[1]));
            closed[0] &= dist(at(lo[0], vm)?, at(hi[0], vm)?) <= coincident;
            closed[1] &= dist(at(um, lo[1])?, at(um, hi[1])?) <= coincident;
        }
        Ok(Self {
            surface,
            lo,
            hi,
            closed,
            poles: poles(surface)?,
        })
    }

    /// The surface at `uv`, wrapped into the domain in a closed direction (a pcurve is unwrapped).
    fn eval(&self, uv: Uv) -> Result<rumi_core::units::Point3, Error> {
        let q = self.fit_into(uv);
        self.surface
            .evaluate(Param::new(q[0]), Param::new(q[1]))
            .map_err(nurbs)
    }

    /// The best of a regular grid over the domain to `p`.
    fn grid_guess(&self, p: rumi_core::units::Point3) -> Result<Uv, Error> {
        self.grid_guess_off_poles(p, None)
    }

    /// `grid_guess`, skipping the nodes within `tol` of a pole when given (their Jacobian is singular).
    fn grid_guess_off_poles(
        &self,
        p: rumi_core::units::Point3,
        tol: Option<f64>,
    ) -> Result<Uv, Error> {
        let mut best = (f64::INFINITY, self.lo);
        for i in 0..=GUESS_GRID {
            for j in 0..=GUESS_GRID {
                let f = |k: usize, n: usize| {
                    self.lo[k] + (n as f64 / GUESS_GRID as f64) * (self.hi[k] - self.lo[k])
                };
                let uv = [f(0, i), f(1, j)];
                let q = self.eval(uv)?;
                if tol.is_some_and(|t| self.pole_at(q, t).is_some()) {
                    continue;
                }
                let d = dist(q, p);
                if d < best.0 {
                    best = (d, uv);
                }
            }
        }
        Ok(best.1)
    }

    /// Shifts `uv` by whole periods of a closed direction to lie within half a period of `prev`.
    fn unwrap_near(&self, mut uv: Uv, prev: Uv) -> Uv {
        for k in 0..2 {
            if self.closed[k] {
                let w = self.hi[k] - self.lo[k];
                uv[k] += w * ((prev[k] - uv[k]) / w).round();
            }
        }
        uv
    }
}

/// The edge point at the trim fraction `s`, through the E1-06 trim-to-edge map.
fn edge_at(trim: &Trim, s: f64) -> Result<rumi_core::units::Point3, Error> {
    let (c, d) = trim.edge.domain();
    let s = if trim.reversed { 1.0 - s } else { s };
    trim.edge
        .evaluate(Param::new(c.value() + s * (d.value() - c.value())))
        .map_err(nurbs)
}

/// The pcurve points for the `n + 1` samples `s = k / n`, unwrapped along the trim; the first is shifted
/// by whole periods of a closed direction to lie within half a period of `start` when given.
///
/// A sample at a pole or apex has no coordinate along the collapsed row (the Jacobian is singular there): it
/// takes the pole's coordinate (`v` at a collapsed `v` end, `u` at a collapsed `u` end) and the other one from
/// its neighbouring sample on the same edge, the previous one, else the next (spec E3-06, the pole-sample rule of "Pcurves"),
/// so a generator through the apex is a straight pcurve of constant `u`.
fn invert_samples(trim: &Trim, face: &Face, n: usize, start: Option<Uv>) -> Result<Vec<Uv>, Error> {
    let tol = trim.tolerance.value();
    let mut out: Vec<Uv> = Vec::with_capacity(n + 1);
    let mut last: Option<Uv> = None;
    let mut at_pole: Option<Pole> = None;
    for k in 0..=n {
        let p = edge_at(trim, k as f64 / n as f64)?;
        if let Some(pole) = face.pole_at(p, tol) {
            let mut uv = [f64::NAN; 2];
            uv[pole.axis] = pole.value;
            at_pole = Some(*pole);
            out.push(uv);
            continue;
        }
        let guess = match last {
            Some(prev) => prev,
            None => face.grid_guess(p)?,
        };
        let mut g = face.fit_into(guess);
        // A guess on a pole row has a singular Jacobian: start from the grid's best node off every pole.
        if face.pole_at(face.eval(g)?, tol).is_some() {
            g = face.fit_into(face.grid_guess_off_poles(p, Some(tol))?);
        }
        let (u, v) = face
            .surface
            .invert(p, (Param::new(g[0]), Param::new(g[1])))
            .map_err(Error::Nurbs)?;
        let uv = [u.value(), v.value()];
        let uv = match (last, start) {
            (Some(prev), _) => face.unwrap_near(uv, prev),
            (None, Some(hint)) => face.unwrap_near(uv, hint),
            (None, None) => uv,
        };
        let uv = face.snap_into(uv, tol)?;
        last = Some(uv);
        out.push(uv);
    }
    // The pole samples take the other coordinate of the nearest earlier sample, else the nearest later one.
    for k in 0..2 {
        let anchor = out.iter().map(|q| q[k]).find(|x| !x.is_nan());
        let mut prev = anchor.ok_or_else(|| {
            let p = at_pole.expect("a NaN coordinate comes from a pole sample");
            nurbs(format!(
                "every sample of edge {} on face {} is at a pole: pole {} = {} at {:?}",
                trim.edge_id,
                trim.face,
                ["u", "v"][p.axis],
                p.value,
                p.point
            ))
        })?;
        for q in &mut out {
            if q[k].is_nan() {
                q[k] = prev;
            } else {
                prev = q[k];
            }
        }
    }
    Ok(out)
}

impl Face<'_> {
    /// The pole whose point `p` lies within `tol` of, if any.
    fn pole_at(&self, p: rumi_core::units::Point3, tol: f64) -> Option<&Pole> {
        self.poles.iter().find(|q| dist(q.point, p) <= tol)
    }

    /// `uv` clamped into the domain when it lies outside and the surface point moves by no more than
    /// `tol` (inversion of 12-digit file coordinates lands about 1e-10 outside a knot range, and a pcurve
    /// must lie inside it); a coordinate unwrapped by whole periods moves the point's parameter, not the
    /// point, but is far outside, so stays: a closed direction's coordinate half a period or more out is kept
    /// as it is, though clamping it would move the surface point by nothing.
    fn snap_into(&self, uv: Uv, tol: f64) -> Result<Uv, Error> {
        let mut c = [
            uv[0].clamp(self.lo[0], self.hi[0]),
            uv[1].clamp(self.lo[1], self.hi[1]),
        ];
        for k in 0..2 {
            if self.closed[k] && (uv[k] - c[k]).abs() >= (self.hi[k] - self.lo[k]) / 2.0 {
                c[k] = uv[k];
            }
        }
        if c == uv {
            return Ok(uv);
        }
        let moved = dist(self.eval(uv)?, self.eval(c)?);
        Ok(if moved <= tol { c } else { uv })
    }

    /// `uv` wrapped or clamped into the domain (a guess must lie inside it).
    fn fit_into(&self, uv: Uv) -> Uv {
        let mut q = uv;
        for (k, x) in q.iter_mut().enumerate() {
            let w = self.hi[k] - self.lo[k];
            *x = if self.closed[k] {
                self.lo[k] + (*x - self.lo[k]).rem_euclid(w)
            } else {
                x.clamp(self.lo[k], self.hi[k])
            };
        }
        q
    }
}

/// Anchor intervals of a lifted trim: `Curve2D::new_lifted` takes at least 32.
const LIFT_INTERVALS: usize = 32;

/// The lifted curves of one file loop (they deref as a slice) and the arc of its open joints.
#[derive(Debug)]
pub struct LiftedLoop {
    /// The lifted curves, in loop order.
    pub curves: Vec<Curve2D>,
    /// The steps of the joints that are not a pole's as a signed arc length, each joint's at its own radius
    /// (`-r * step`, summed per closed direction; the larger direction's).
    pub remainder: Length,
    /// The whole periods the loop travels in `u` and in `v` (the rounded sums of its trims' lifted shifts): a rim of
    /// a full-turn face is `+1` or `-1` in the closed direction (spec E3-06, "Seam-free analytic faces").
    pub turns: [i32; 2],
}

impl std::ops::Deref for LiftedLoop {
    type Target = [Curve2D];
    fn deref(&self) -> &[Curve2D] {
        &self.curves
    }
}

/// The `(u, v)` anchors of a lifted trim at `s = k / LIFT_INTERVALS`, unwrapped along the trim. `u` is the angle
/// about the frame's axis; `v` is the height (a cylinder, and a cone's foot on its generator), the latitude (a
/// sphere) or the tube angle (a torus, unwrapped with the tube's period). A sample on the frame's axis (within
/// the trim's tolerance, a pole) takes the angle of its neighbour on the same edge, the previous sample's, else
/// the next one's, so a meridian keeps its own angle to the pole.
fn lift_anchors(trim: &Trim, frame: &rumi_nurbs::Frame) -> Result<Vec<[f64; 2]>, Error> {
    let tau = std::f64::consts::TAU;
    let c = |v: rumi_core::units::Vector3| [v.x.value(), v.y.value(), v.z.value()];
    let (x, z) = (c(frame.x_axis), c(frame.z_axis));
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let o = frame.origin;
    let tol = trim.tolerance.value();
    let kind = trim.surface.analytic();
    // `(angle about the axis if off it, v)`; a torus's `v` is unwrapped below.
    let mut raw: Vec<(Option<f64>, f64)> = Vec::with_capacity(LIFT_INTERVALS + 1);
    for k in 0..=LIFT_INTERVALS {
        let p = edge_at(trim, k as f64 / LIFT_INTERVALS as f64)?;
        let d = [
            p.x.value() - o.x.value(),
            p.y.value() - o.y.value(),
            p.z.value() - o.z.value(),
        ];
        let (radial, h) = (dot(d, x).hypot(dot(d, y)), dot(d, z));
        // A sample on the axis (a pole) has no angle of its own.
        let angle = (radial > tol).then(|| dot(d, y).atan2(dot(d, x)));
        let v = match kind {
            Some(Analytic::Sphere { .. }) => h.atan2(radial),
            Some(Analytic::Torus { major, .. }) => h.atan2(radial - major.value()),
            // The foot on the generator, as `Curve2D::new_lifted` evaluates it: the height for an edge on the cone.
            Some(Analytic::Cone {
                radius, half_angle, ..
            }) => {
                let t = half_angle.value().tan();
                ((radial - radius.value()) * t + h) / (1.0 + t * t)
            }
            _ => h,
        };
        raw.push((angle, v));
    }
    let mut prev = raw.iter().find_map(|r| r.0).ok_or_else(|| {
        nurbs(format!(
            "every sample of edge {} on face {} is on the axis",
            trim.edge_id, trim.face
        ))
    })?;
    let torus = matches!(kind, Some(Analytic::Torus { .. }));
    let mut prev_v = raw[0].1;
    let mut anchors: Vec<[f64; 2]> = Vec::with_capacity(raw.len());
    for (angle, mut v) in raw {
        let mut u = angle.unwrap_or(prev);
        u += tau * ((prev - u) / tau).round();
        prev = u;
        if torus {
            v += tau * ((prev_v - v) / tau).round();
            prev_v = v;
        }
        anchors.push([u, v]);
    }
    Ok(anchors)
}

/// The radii in mm that turn a change in `(u, v)` into a gap: the cylinder's radius, the cone's at the trim's
/// last foot, the sphere's (at its equator), and the torus's circle at the trim's last tube angle for `u` and its minor radius
/// for `v` (unused where `v` is not closed).
fn gap_radii(kind: &Analytic, last: [f64; 2]) -> [f64; 2] {
    match kind {
        Analytic::Cone {
            radius, half_angle, ..
        } => [
            (radius.value() + last[1] * half_angle.value().tan()).abs(),
            0.0,
        ],
        Analytic::Torus { major, minor, .. } => {
            [major.value() + minor.value() * last[1].cos(), minor.value()]
        }
        Analytic::Cylinder { radius, .. } | Analytic::Sphere { radius, .. } => {
            [radius.value(), 0.0]
        }
        Analytic::Plane { .. } => [0.0; 2],
    }
}

/// The radii in mm of an open joint at the trim's last point `last`: [`gap_radii`], the sphere's scaled by
/// `cos(v)` there, the radius of its parallel. The cosine is for the joints only: `LoopNotClosed`'s gap keeps
/// [`gap_radii`].
fn joint_radii(kind: &Analytic, last: [f64; 2]) -> [f64; 2] {
    let mut r = gap_radii(kind, last);
    if matches!(kind, Analytic::Sphere { .. }) {
        r[0] *= last[1].cos();
    }
    r
}

/// The lifted curves of one file loop on a cylinder, cone, sphere or torus, in loop order (spec E3-06,
/// "Pcurves": the period by continuity and the integer test). The first trim starts at the whole period of `u`
/// nearest `u0` (and of a torus's `v` nearest `v0`, the middle of the face's tube range, so every bound of a face
/// lands in one period), each later one where the previous ended. The loop's turns,
/// the sum of its trims' own changes in a closed direction in periods (the joints' steps are not in it), are
/// rounded to the nearest integer per closed direction (`u`, and a torus's `v`), and only a rounded sum outside
/// -1, 0, +1 is [`Error::LoopNotClosed`], with the gap of the arc of the missing turns at the last trim's end
/// radius.
/// The caller gives the pole joints, the one definition of a pole joint: `poles[i]` is true if the joint after trim
/// `i` (the closing joint for the last) is a pole's, by the predicate `insert_pole_trims` uses (the trims share the
/// vertex and it lies on a known row within its own tolerance). The step in `u` between the two meridians at a
/// pole is closed by the `Singular` trim of zero length, so a pole joint adds nothing to the remainder (spec E3-06,
/// "The integer test").
/// The fractional remainder is no error: it comes back as [`LiftedLoop::remainder`], for the widening of ADR-0045.
/// Per closed direction it is the sum over the joints that are not a pole's of the joint's own step (the next start
/// minus the previous end, the closing joint to the nearest period) times that joint's radius (the previous
/// trim's end), so a gap at a cone's small end is not scaled to its rim, whichever trim is listed last; the
/// remainder is the larger direction's sum. A sphere's joint is scaled by the radius times `cos(v)` at the joint
/// (see `joint_radii`), a cone's and a torus's by theirs; `LoopNotClosed`'s `gap` keeps `gap_radii`, the cosine
/// applying to the joints only.
pub(crate) fn lift_loop(
    trims: &[Trim],
    u0: Param,
    v0: Param,
    poles: &[bool],
) -> Result<LiftedLoop, Error> {
    let tau = std::f64::consts::TAU;
    let mut curves = Vec::with_capacity(trims.len());
    let mut at = [u0.value(), v0.value()];
    let mut turned = [0.0; 2];
    let mut radius = [0.0; 2];
    let mut joints = [0.0; 2];
    // The open joints' steps times their radii, per direction (the sign of the turns they close).
    let mut open_arc = [0.0_f64; 2];
    let mut closed_v = false;
    let mut first_at = None;
    for (i, trim) in trims.iter().enumerate() {
        let Some(
            kind @ (Analytic::Cylinder { frame, .. }
            | Analytic::Cone { frame, .. }
            | Analytic::Sphere { frame, .. }
            | Analytic::Torus { frame, .. }),
        ) = trim.surface.analytic()
        else {
            return Err(Error::Unsupported {
                entity: "lifted pcurve on a surface that is not a cylinder, cone, sphere or torus (not implemented)"
                    .into(),
                id: trim.face,
            });
        };
        closed_v = matches!(kind, Analytic::Torus { .. });
        let anchors = lift_anchors(trim, frame)?;
        let (first, last) = (anchors[0], anchors[LIFT_INTERVALS]);
        let joint_radius = joints;
        radius = gap_radii(kind, last);
        joints = joint_radii(kind, last);
        let period_u = ((at[0] - first[0]) / tau).round();
        let period_v = if closed_v {
            ((at[1] - first[1]) / tau).round()
        } else {
            0.0
        };
        let curve = Curve2D::new_lifted(
            trim.edge.clone(),
            trim.edge.domain(),
            trim.reversed,
            kind.clone(),
            (period_u as i32, period_v as i32),
            anchors
                .iter()
                .map(|q| (Param::new(q[0]), Param::new(q[1])))
                .collect(),
            trim.tolerance,
        )?;
        turned[0] += (last[0] - first[0]) / tau;
        turned[1] += (last[1] - first[1]) / tau;
        if i > 0 && poles.get(i - 1) != Some(&true) {
            open_arc[0] -= (first[0] + tau * period_u - at[0]) * joint_radius[0];
            if closed_v {
                open_arc[1] -= (first[1] + tau * period_v - at[1]) * joint_radius[1];
            }
        }
        if first_at.is_none() {
            first_at = Some([first[0] + tau * period_u, first[1] + tau * period_v]);
        }
        at = [last[0] + tau * period_u, last[1] + tau * period_v];
        curves.push(curve);
    }
    // The closing joint, last trim to first, if it is not a pole's: the step to the first start's nearest period.
    if poles.last() != Some(&true)
        && let Some(start) = first_at
    {
        for k in 0..if closed_v { 2 } else { 1 } {
            let d = start[k] - at[k];
            open_arc[k] -= (d - tau * (d / tau).round()) * joints[k];
        }
    }
    let dirs = if closed_v { 2 } else { 1 };
    let mut remainder = 0.0_f64;
    for k in 0..dirs {
        let whole = turned[k].round();
        if whole.abs() > 1.0 {
            let missing = (turned[k].abs().ceil() / 2.0).ceil().max(1.0);
            return Err(Error::LoopNotClosed {
                face: trims[0].face,
                gap: Length::new(radius[k] * tau * missing),
            });
        }
        let arc = open_arc[k];
        if arc.abs() > remainder.abs() {
            remainder = arc;
        }
    }
    Ok(LiftedLoop {
        curves,
        remainder: Length::new(remainder),
        turns: [turned[0].round() as i32, turned[1].round() as i32],
    })
}

fn point2(p: Uv) -> rumi_core::units::Point2 {
    rumi_core::units::Point2 {
        x: Length::new(p[0]),
        y: Length::new(p[1]),
    }
}

/// Degree-1 curve through `pts` at uniform parameters on `[0, 1]`.
fn polyline(pts: &[Uv]) -> Result<Curve2D, Error> {
    let n = pts.len() - 1;
    let mut knots = vec![0.0];
    knots.extend((0..=n).map(|k| k as f64 / n as f64));
    knots.push(1.0);
    let knots = knots.into_iter().map(Param::new).collect();
    Ok(Curve2D::new(
        1,
        knots,
        pts.iter().map(|&p| point2(p)).collect(),
        None,
    )?)
}

/// Cubic basis functions `N_{i,3}(t)` over `knots` by Cox-de Boor, for every `i`.
fn basis(knots: &[f64], t: f64, count: usize) -> Vec<f64> {
    // Degree 0 with the last non-empty span closed on the right, so t = 1 is covered.
    let last = knots.len() - 5;
    let mut b: Vec<f64> = (0..knots.len() - 1)
        .map(|i| {
            let inside = knots[i] <= t && t < knots[i + 1];
            let end = t >= knots[knots.len() - 1] && i == last;
            f64::from(u8::from(inside || end))
        })
        .collect();
    for p in 1..=3 {
        for i in 0..knots.len() - 1 - p {
            let term = |num: f64, den: f64, v: f64| if den > 0.0 { num / den * v } else { 0.0 };
            b[i] = term(t - knots[i], knots[i + p] - knots[i], b[i])
                + term(
                    knots[i + p + 1] - t,
                    knots[i + p + 1] - knots[i + 1],
                    b[i + 1],
                );
        }
    }
    b.truncate(count);
    b
}

/// Global cubic interpolation through `pts` (points of any dimension `D`) at uniform parameters on `[0, 1]`
/// (Piegl and Tiller A9.2, averaged knots), the system solved by Gaussian elimination with partial pivoting.
/// Returns the knots and the control points.
fn interpolate_points<const D: usize>(
    pts: &[[f64; D]],
) -> Result<(Vec<Param>, Vec<[f64; D]>), Error> {
    let n = pts.len(); // control points
    let spans = n - 1;
    let ubar: Vec<f64> = (0..n).map(|k| k as f64 / spans as f64).collect();
    let mut knots = vec![0.0; 4];
    knots.extend((1..=spans - 3).map(|j| (ubar[j] + ubar[j + 1] + ubar[j + 2]) / 3.0));
    knots.extend([1.0; 4]);
    let mut a: Vec<Vec<f64>> = ubar
        .iter()
        .zip(pts)
        .map(|(&t, q)| {
            let mut row = basis(&knots, t, n);
            row.extend(q.iter().copied());
            row
        })
        .collect();
    for c in 0..n {
        let piv = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap_or(c);
        a.swap(c, piv);
        if a[c][c].abs() < rumi_core::tolerance::BASIS_ZERO.param().value() {
            return Err(nurbs("singular interpolation matrix"));
        }
        let pivot_row = a[c].clone();
        for (r, row) in a.iter_mut().enumerate() {
            if r != c {
                let f = row[c] / pivot_row[c];
                for (x, p) in row.iter_mut().zip(&pivot_row).skip(c) {
                    *x -= f * p;
                }
            }
        }
    }
    let ctrl = (0..n)
        .map(|i| std::array::from_fn(|j| a[i][n + j] / a[i][i]))
        .collect();
    Ok((knots.into_iter().map(Param::new).collect(), ctrl))
}

/// Cubic interpolation through `pts` in the plane.
fn interpolate(pts: &[Uv]) -> Result<Curve2D, Error> {
    let (knots, ctrl) = interpolate_points(pts)?;
    Ok(Curve2D::new(
        3,
        knots,
        ctrl.into_iter().map(point2).collect(),
        None,
    )?)
}

/// The point of `surface` nearest `p`, as `(u, v)` inside the domain: inversion from the best of a grid,
/// skipping the nodes within `tolerance` of a pole (as `crossing` does at its caller's tolerance).
pub(crate) fn invert_point(surface: &Surface, p: Point3, tolerance: f64) -> Result<Uv, Error> {
    let face = Face::new(surface)?;
    // A node on a pole row has a singular Jacobian: start from the best node off every pole.
    let g = face.grid_guess_off_poles(p, Some(tolerance))?;
    let (u, v) = surface
        .invert(p, (Param::new(g[0]), Param::new(g[1])))
        .map_err(Error::Nurbs)?;
    Ok([u.value(), v.value()])
}

/// The iso-curve of `surface` along the direction `1 - axis`, with the `axis` coordinate fixed at `at`, from
/// the other coordinate `from` to `to`, as a cubic through its points (spec E3-06, "Poles, seams, the whole
/// sphere"): the curve at parameter `s` is meant to lie at the other coordinate `from + s (to - from)`. It is
/// the chord when the surface runs straight along it (at `N0 = 8` samples), else interpolated at `N0 = 8` samples, doubled until the curve lies within `tolerance` of the surface at the
/// samples' midpoints; more than 64 spans is an error.
pub(crate) fn iso_curve(
    surface: &Surface,
    axis: usize,
    at: f64,
    from: f64,
    to: f64,
    tolerance: f64,
) -> Result<Curve3D, Error> {
    let on = |x: f64| {
        let [u, v] = if axis == 0 { [at, x] } else { [x, at] };
        surface
            .evaluate(Param::new(u), Param::new(v))
            .map_err(nurbs)
    };
    let xyz = |p: Point3| [p.x.value(), p.y.value(), p.z.value()];
    // A ruled surface's iso-curve is straight: the chord, as one segment, when it follows the surface.
    let (p0, p1) = (on(from)?, on(to)?);
    let mut straight = true;
    for k in 1..N0 {
        let s = k as f64 / N0 as f64;
        let q = Point3 {
            x: Length::new(p0.x.value() + s * (p1.x.value() - p0.x.value())),
            y: Length::new(p0.y.value() + s * (p1.y.value() - p0.y.value())),
            z: Length::new(p0.z.value() + s * (p1.z.value() - p0.z.value())),
        };
        straight &= dist(q, on(from + (to - from) * s)?) <= tolerance;
    }
    if straight {
        let ks = [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec();
        return Ok(Curve3D::new(1, ks, vec![p0, p1], None)?);
    }
    let mut n = N0;
    while n <= MAX_SPANS {
        let pts = (0..=n)
            .map(|k| on(from + (to - from) * k as f64 / n as f64).map(xyz))
            .collect::<Result<Vec<_>, _>>()?;
        let (knots, ctrl) = interpolate_points(&pts)?;
        let curve = Curve3D::new(
            3,
            knots,
            ctrl.into_iter()
                .map(|[x, y, z]| Point3 {
                    x: Length::new(x),
                    y: Length::new(y),
                    z: Length::new(z),
                })
                .collect(),
            None,
        )?;
        let mut worst: f64 = 0.0;
        for k in 0..n {
            let s = (k as f64 + 0.5) / n as f64;
            let q = curve.evaluate(Param::new(s)).map_err(nurbs)?;
            worst = worst.max(dist(q, on(from + (to - from) * s)?));
        }
        if worst <= tolerance {
            return Ok(curve);
        }
        n *= 2;
    }
    Err(nurbs(format!(
        "the iso-curve at {at} is not within {tolerance} of a cubic in {MAX_SPANS} spans"
    )))
}

/// Where the closed edge `edge`, which winds once round the closed direction `axis` of `surface`, crosses the
/// iso-line with that coordinate at `target` (modulo the period), as the point of the edge: `None` when the
/// edge's start, projected onto the surface, lies within `tolerance` of that line (the edge's own distance off
/// the surface is not counted). An edge that crosses it other than once at its
/// `CROSSING_SAMPLES` samples is an error. The crossing is found by bisection on the edge's parameter, the
/// surface inverted along the edge as [`fit`] does.
pub(crate) fn crossing(
    surface: &Surface,
    edge: &Curve3D,
    axis: usize,
    target: f64,
    tolerance: f64,
) -> Result<Option<Point3>, Error> {
    let face = Face::new(surface)?;
    let width = face.hi[axis] - face.lo[axis];
    let (c, d) = edge.domain();
    let at = |s: f64| {
        edge.evaluate(Param::new(c.value() + s * (d.value() - c.value())))
            .map_err(nurbs)
    };
    let invert = |p: Point3, prev: Option<Uv>| -> Result<Uv, Error> {
        let g = match prev {
            Some(q) => q,
            None => face.grid_guess_off_poles(p, Some(tolerance))?,
        };
        let g = face.fit_into(g);
        let (u, v) = surface
            .invert(p, (Param::new(g[0]), Param::new(g[1])))
            .map_err(Error::Nurbs)?;
        let uv = [u.value(), v.value()];
        Ok(prev.map_or(uv, |q| face.unwrap_near(uv, q)))
    };
    let start = at(0.0)?;
    let mut samples: Vec<Uv> = Vec::with_capacity(CROSSING_SAMPLES + 1);
    for k in 0..=CROSSING_SAMPLES {
        let p = if k == 0 {
            start
        } else {
            at(k as f64 / CROSSING_SAMPLES as f64)?
        };
        let uv = invert(p, samples.last().copied())?;
        samples.push(uv);
    }
    let mut line = samples[0];
    line[axis] = target;
    // Two surface points: the edge's own distance off the surface is not the vertex's distance from the line.
    if dist(face.eval(line)?, face.eval(samples[0])?) <= tolerance {
        return Ok(None);
    }
    // In periods from the target: the line is an integer.
    let level = |x: f64| (x - target) / width;
    let crossings: Vec<usize> = (0..CROSSING_SAMPLES)
        .filter(|&k| level(samples[k][axis]).floor() != level(samples[k + 1][axis]).floor())
        .collect();
    let [k] = crossings.as_slice() else {
        return Err(nurbs(format!(
            "the edge crosses the iso-line at {target} {} times, not once",
            crossings.len()
        )));
    };
    let m = level(samples[*k][axis])
        .floor()
        .max(level(samples[*k + 1][axis]).floor());
    let (mut lo, mut hi) = (
        *k as f64 / CROSSING_SAMPLES as f64,
        (*k + 1) as f64 / CROSSING_SAMPLES as f64,
    );
    let below = level(samples[*k][axis]) < m;
    let mut guess = samples[*k];
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (lo + hi);
        let uv = invert(at(mid)?, Some(guess))?;
        guess = uv;
        if (level(uv[axis]) < m) == below {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(0.5 * (lo + hi)).map(Some)
}

/// At `2 * CHECK_SAMPLES + 1` evenly spaced fractions of the trim, `(fit, off)`: the largest distance from the pcurve's
/// surface point to the projection `S(invert(p))` of the edge point `p` (how well the pcurve follows the
/// surface), and the largest distance from `p` to that projection (how far the edge lies off the surface).
fn gap(trim: &Trim, face: &Face, c: &Curve2D) -> Result<(f64, f64), Error> {
    let (a, b) = c.domain();
    let tol = trim.tolerance.value();
    let (mut fit, mut off): (f64, f64) = (0.0, 0.0);
    let mut prev: Option<Uv> = None;
    for k in 0..2 * CHECK_SAMPLES + 1 {
        let s = k as f64 / (2 * CHECK_SAMPLES) as f64;
        let q = c
            .evaluate(Param::new(a.value() + s * (b.value() - a.value())))
            .map_err(nurbs)?;
        let on_pcurve = face.eval([q.x.value(), q.y.value()])?;
        let p = edge_at(trim, s)?;
        // A pole has no inverse; the edge point there is its own projection.
        let projection = if face.pole_at(p, tol).is_some() {
            p
        } else {
            let mut g = face.fit_into([q.x.value(), q.y.value()]);
            // A guess on a pole row has a singular Jacobian: start from the previous inverse, else a grid guess.
            if face.pole_at(face.eval(g)?, tol).is_some() {
                g = face.fit_into(match prev {
                    Some(q) => q,
                    None => face.grid_guess_off_poles(p, Some(tol))?,
                });
            }
            let (u, v) = face
                .surface
                .invert(p, (Param::new(g[0]), Param::new(g[1])))
                .map_err(Error::Nurbs)?;
            prev = Some([u.value(), v.value()]);
            face.eval([u.value(), v.value()])?
        };
        fit = fit.max(dist(on_pcurve, projection));
        off = off.max(dist(projection, p));
    }
    Ok((fit, off))
}

/// The exact pcurve of a rational quadratic edge (a circle or ellipse arc) on a plane: the plane is an affine
/// map of `(u, v)`, so the edge's conic in the plane is the same conic, one rational quadratic Bezier per span
/// with the same knots (scaled onto `[0, 1]`). A span's middle point and weight come from the edge's point and
/// tangent at the span start and its point at the span middle. `None` when the edge is not a rational quadratic
/// or a span is degenerate (collinear points); the caller then fits.
fn conic_on_plane(trim: &Trim, face: &Face) -> Result<Option<Curve2D>, Error> {
    let edge = trim.edge;
    if edge.degree() != 2 || !edge.is_rational() {
        return Ok(None);
    }
    let at = |u: f64, v: f64| {
        let p = face
            .surface
            .evaluate(Param::new(u), Param::new(v))
            .map_err(nurbs)?;
        Ok::<_, Error>([p.x.value(), p.y.value(), p.z.value()])
    };
    let o = at(face.lo[0], face.lo[1])?;
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let x = sub(at(face.hi[0], face.lo[1])?, o).map(|c| c / (face.hi[0] - face.lo[0]));
    let y = sub(at(face.lo[0], face.hi[1])?, o).map(|c| c / (face.hi[1] - face.lo[1]));
    let (xx, xy, yy) = (dot(x, x), dot(x, y), dot(y, y));
    let det = xx * yy - xy * xy;
    // The plane's linear part inverted (least squares): a 3D vector to its (u, v) components.
    let lin = |d: [f64; 3]| -> Uv {
        let (a, b) = (dot(d, x), dot(d, y));
        [(yy * a - xy * b) / det, (xx * b - xy * a) / det]
    };
    let pt = |t: f64| -> Result<Uv, Error> {
        let p = edge.evaluate(Param::new(t)).map_err(nurbs)?;
        let q = lin(sub([p.x.value(), p.y.value(), p.z.value()], o));
        Ok([face.lo[0] + q[0], face.lo[1] + q[1]])
    };
    let tangent = |t: f64| -> Result<Uv, Error> {
        let d = edge.derivatives(Param::new(t), 1).map_err(nurbs)?[1];
        Ok(lin([d.x.value(), d.y.value(), d.z.value()]))
    };
    // Each edge span is split in `SPLIT` equal parameter pieces: the exact conic is the same curve, but `rumi-brep`'s
    // face queries polygonise a pcurve at 16 points per span, so a quarter-circle span alone puts the face
    // boundary 0.02 mm inside the circle.
    const SPLIT: usize = 4;
    let knots: Vec<f64> = edge.spans().iter().map(|p| p.value()).collect();
    let mut spans = vec![knots[0]];
    for w in knots.windows(2) {
        spans.extend((1..=SPLIT).map(|i| w[0] + (w[1] - w[0]) * i as f64 / SPLIT as f64));
    }
    let (c, d) = (spans[0], spans[spans.len() - 1]);
    let (mut points, mut weights): (Vec<Uv>, Vec<f64>) = (vec![pt(c)?], vec![1.0]);
    let mut carry = 1.0;
    for w in spans.windows(2) {
        let (a, b) = (w[0], w[1]);
        let h = b - a;
        let (p0, p2, m, d0) = (pt(a)?, pt(b)?, pt((a + b) / 2.0)?, tangent(a)?);
        // With w0 = 1: w1 P1 = w1 P0 + h D0 / 2, and the span middle gives, for the weights w1, w2,
        // w1 / 2 (M - P0) + w2 / 4 (M - P2) = (P0 - M + h D0) / 4.
        let (e0, e2) = ([m[0] - p0[0], m[1] - p0[1]], [m[0] - p2[0], m[1] - p2[1]]);
        let rhs = [
            (p0[0] - m[0] + h * d0[0]) / 4.0,
            (p0[1] - m[1] + h * d0[1]) / 4.0,
        ];
        let det = e0[0] / 2.0 * e2[1] / 4.0 - e2[0] / 4.0 * e0[1] / 2.0;
        if det == 0.0 {
            return Ok(None);
        }
        let w1 = (rhs[0] * e2[1] / 4.0 - e2[0] / 4.0 * rhs[1]) / det;
        let w2 = (e0[0] / 2.0 * rhs[1] - rhs[0] * e0[1] / 2.0) / det;
        if !(w1.is_finite() && w2.is_finite() && w1 > 0.0 && w2 > 0.0) {
            return Ok(None);
        }
        let p1 = [
            p0[0] + h * d0[0] / (2.0 * w1),
            p0[1] + h * d0[1] / (2.0 * w1),
        ];
        points.extend([p1, p2]);
        weights.extend([w1 * carry, w2 * carry]);
        carry *= w2;
    }
    let n = spans.len() - 1;
    let mut knots = vec![0.0; 3];
    for &k in &spans[1..n] {
        knots.extend([(k - c) / (d - c); 2]);
    }
    knots.extend([1.0; 3]);
    if trim.reversed {
        points.reverse();
        weights.reverse();
        knots = knots.iter().rev().map(|k| 1.0 - k).collect();
    }
    let norm = weights[0];
    Ok(Some(Curve2D::new(
        2,
        knots.into_iter().map(Param::new).collect(),
        points.into_iter().map(point2).collect(),
        Some(weights.into_iter().map(|w| Ratio::new(w / norm)).collect()),
    )?))
}

/// The exact pcurve of a B-spline edge on a plane: the plane is an affine map of `(u, v)`, so the edge's control
/// points map to the plane's `(u, v)` with the same degree, weights and knots (scaled onto `[0, 1]`). `None` when
/// the surface's `(u, v)` map is not invertible.
fn bspline_on_plane(trim: &Trim, face: &Face) -> Result<Option<Curve2D>, Error> {
    let edge = trim.edge;
    let at = |u: f64, v: f64| {
        let p = face
            .surface
            .evaluate(Param::new(u), Param::new(v))
            .map_err(nurbs)?;
        Ok::<_, Error>([p.x.value(), p.y.value(), p.z.value()])
    };
    let o = at(face.lo[0], face.lo[1])?;
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let x = sub(at(face.hi[0], face.lo[1])?, o).map(|c| c / (face.hi[0] - face.lo[0]));
    let y = sub(at(face.lo[0], face.hi[1])?, o).map(|c| c / (face.hi[1] - face.lo[1]));
    let (xx, xy, yy) = (dot(x, x), dot(x, y), dot(y, y));
    let det = xx * yy - xy * xy;
    // A bilinear patch with a collapsed side is no plane parametrisation: the caller fits.
    if det.is_nan() || det <= 0.0 {
        return Ok(None);
    }
    let mut points: Vec<Uv> = edge
        .control_points()
        .into_iter()
        .map(|p| {
            let d = sub([p.x.value(), p.y.value(), p.z.value()], o);
            let (a, b) = (dot(d, x), dot(d, y));
            [
                face.lo[0] + (yy * a - xy * b) / det,
                face.lo[1] + (xx * b - xy * a) / det,
            ]
        })
        .collect();
    let (d0, d1) = edge.domain();
    let (d0, d1) = (d0.value(), d1.value());
    let mut knots: Vec<f64> = edge
        .knots()
        .iter()
        .map(|k| (k.value() - d0) / (d1 - d0))
        .collect();
    let mut weights = edge.weights();
    if trim.reversed {
        points.reverse();
        knots = knots.iter().rev().map(|k| 1.0 - k).collect();
        if let Some(w) = weights.as_mut() {
            w.reverse();
        }
    }
    Ok(Some(Curve2D::new(
        edge.degree(),
        knots.into_iter().map(Param::new).collect(),
        points.into_iter().map(point2).collect(),
        weights,
    )?))
}

/// A pcurve over `[0, 1]` for `trim`, parametrised linearly in the trim fraction `s`, with
/// `dist(surface(pcurve(s)), S(invert(edge(e(s))))) <= trim.tolerance` at 65 evenly spaced fractions `s = k/64`
/// (E1-06's `PcurveOnEdge` samples and midpoints are among them; spec E3-06, "A B-spline surface keeps the fit"), and the edge within `trim.ceiling` of its projection there. A plane with a straight edge is
/// one segment, a rational quadratic edge (a circle or ellipse arc) or any other B-spline edge of degree 2 or more, or polyline of more than two points, on a plane is its exact image; any other trim is inverted at `N0 = 8` samples (doubled until accepted) and interpolated by a
/// cubic. More than 64 spans, or an edge farther from the surface than the ceiling, is [`Error::PcurveFit`].
pub fn fit(trim: &Trim) -> Result<Curve2D, Error> {
    fit_from(trim, None)
}

/// [`fit`] with a uv hint for where the pcurve starts: its first point is shifted by whole periods of a
/// closed direction to lie within half a period of `start` (so a loop of trims is one run of consecutive
/// pcurves, not each from the grid guess's period). `None` is [`fit`].
pub fn fit_from(trim: &Trim, start: Option<[f64; 2]>) -> Result<Curve2D, Error> {
    let face = Face::new(trim.surface)?;
    let plane = trim.surface.degrees() == (1, 1) && !trim.surface.is_rational();
    let ceiling = trim.ceiling.value();
    let mut worst = f64::INFINITY;
    let mut n = N0;
    // `Some(c)` when the pcurve follows the surface and the edge lies within the ceiling of it.
    let mut check = |c: Curve2D| -> Result<Option<Curve2D>, Error> {
        let (fit, off) = gap(trim, &face, &c)?;
        worst = fit.max(off);
        Ok((fit <= trim.tolerance.value() && off <= ceiling).then_some(c))
    };
    if plane
        && let Some(c) = conic_on_plane(trim, &face)?
        && let Some(c) = check(c)?
    {
        return Ok(c);
    }
    if plane
        && (trim.edge.degree() > 1 || trim.edge.control_points().len() > 2)
        && let Some(c) = bspline_on_plane(trim, &face)?
        && let Some(c) = check(c)?
    {
        return Ok(c);
    }
    if plane && trim.edge.degree() == 1 {
        let ends = invert_samples(trim, &face, 1, start)?;
        if let Some(c) = check(polyline(&ends)?)? {
            return Ok(c);
        }
    }
    while n <= MAX_SPANS {
        if let Some(c) = check(interpolate(&invert_samples(trim, &face, n, start)?)?)? {
            return Ok(c);
        }
        n *= 2;
    }
    Err(Error::PcurveFit {
        face: trim.face,
        edge: trim.edge_id,
        gap: Length::new(worst),
        spans: MAX_SPANS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::units::{Point2, Point3, Vector3};
    use rumi_nurbs::{Frame, circle_arc_3d, cylinder_patch, ellipse_arc_3d};

    /// `super::lift_loop` with the pole joints found here by the axis test, for the tests of the lifting alone:
    /// the import reads them from `PoleRows` (spec E3-06, one comparison for every site).
    fn lift_loop(trims: &[Trim], u0: Param) -> Result<LiftedLoop, Error> {
        let n = trims.len();
        let mut poles = Vec::with_capacity(n);
        for (i, t) in trims.iter().enumerate() {
            let next = &trims[(i + 1) % n];
            poles.push(match (t.surface.analytic(), next.surface.analytic()) {
                (
                    Some(
                        Analytic::Cylinder { frame, .. }
                        | Analytic::Cone { frame, .. }
                        | Analytic::Sphere { frame, .. }
                        | Analytic::Torus { frame, .. },
                    ),
                    Some(_),
                ) => on_axis(t, frame, 1.0)? && on_axis(next, frame, 0.0)?,
                _ => false,
            });
        }
        super::lift_loop(trims, u0, Param::new(0.0), &poles)
    }

    /// Whether the end of `trim` (`s` = 1) or its start (`s` = 0) is on the frame's axis within the trim's tolerance.
    fn on_axis(trim: &Trim, frame: &rumi_nurbs::Frame, s: f64) -> Result<bool, Error> {
        let p = edge_at(trim, s)?;
        let (o, z) = (frame.origin, frame.z_axis);
        let d = [
            p.x.value() - o.x.value(),
            p.y.value() - o.y.value(),
            p.z.value() - o.z.value(),
        ];
        let h = d[0] * z.x.value() + d[1] * z.y.value() + d[2] * z.z.value();
        let r2 = d.iter().map(|c| c * c).sum::<f64>() - h * h;
        Ok(r2 <= trim.tolerance.value().powi(2))
    }

    /// The edge tolerance of a fresh edge.
    const TOL: f64 = rumi_core::tolerance::BREP_DEFAULT.length().value();
    /// Angles of a lifted loop agree to round-off.
    const ROUND_OFF: f64 = rumi_core::tolerance::KNOT_ROUND_OFF.param().value();

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }
    fn ks(v: &[f64]) -> Vec<Param> {
        v.iter().map(|&k| Param::new(k)).collect()
    }
    /// `dist` here is `geometry::dist`: the Euclidean distance, a 3-4-12 box diagonal is 13 mm.
    #[test]
    fn dist_is_the_shared_euclidean_distance() {
        assert_eq!(dist(p3(0.0, 0.0, 0.0), p3(3.0, 4.0, 12.0)), 13.0);
    }

    /// E1-06 `PcurveOnEdge` at `s = k/8` and the midpoints: the largest gap, and the pcurve domain.
    fn worst_gap(t: &Trim, c: &Curve2D) -> f64 {
        let (a, b) = c.domain();
        let (e0, e1) = t.edge.domain();
        let ((u0, u1), (v0, v1)) = t.surface.domains();
        let wrap = |x: f64, lo: f64, hi: f64| lo + (x - lo).rem_euclid(hi - lo);
        let mut worst: f64 = 0.0;
        for k in 0..=16 {
            let s = f64::from(k) / 16.0;
            let q: Point2 = c
                .evaluate(Param::new(a.value() + s * (b.value() - a.value())))
                .unwrap();
            let es = if t.reversed { 1.0 - s } else { s };
            let on_edge = t
                .edge
                .evaluate(Param::new(e0.value() + es * (e1.value() - e0.value())))
                .unwrap();
            let on_surface = t
                .surface
                .evaluate(
                    Param::new(wrap(q.x.value(), u0.value(), u1.value())),
                    Param::new(wrap(q.y.value(), v0.value(), v1.value())),
                )
                .unwrap();
            worst = worst.max(dist(on_surface, on_edge));
        }
        worst
    }

    /// E3-06 "Pole": a row is collapsed only if all five samples meet, not just the ends and the middle.
    #[test]
    fn row_meeting_at_ends_and_middle_but_not_quarters_is_not_a_pole() {
        // Cubic in u: at v = 0 the control points 0, a, -a, 0 give B(0) = B(1/2) = B(1) = 0 but B(1/4) != 0.
        let row = |v: f64| [0.0, 5.0, -5.0, 0.0].map(|x| p3(x, v, 0.0)).to_vec();
        let net = (0..4)
            .map(|i| {
                let r = row(0.0);
                vec![r[i], p3([0.0, 1.0, 2.0, 3.0][i], 10.0, 0.0)]
            })
            .collect();
        let ku = ks(&[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
        let kv = ks(&[0.0, 0.0, 1.0, 1.0]);
        let s = Surface::new(3, 1, ku, kv, net, None).unwrap();
        assert!(Face::new(&s).unwrap().poles.is_empty());
    }

    #[test]
    fn pole_samples_take_the_u_of_a_neighbouring_sample() {
        // oracle: spec E3-06, the pole-sample rule of "Pcurves": a pole sample has v of the pole and the u of the previous
        // sample, else the next. S(u, v) = v * ((1 - u) (10, 0, 0) + u (0, 10, 0)) has its v = 0 row at the
        // origin; the edge leaves the origin along u = 1/2 to (5, 5, 0) and returns, so S(1/2, v) = v (5, 5, 0)
        // and the samples at s = k/4 sit at v = 0, 3/4, 1, 3/4, 0.
        let net = vec![
            vec![p3(0.0, 0.0, 0.0), p3(10.0, 0.0, 0.0)],
            vec![p3(0.0, 0.0, 0.0), p3(0.0, 10.0, 0.0)],
        ];
        let k = ks(&[0.0, 0.0, 1.0, 1.0]);
        let cone = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        let edge = Curve3D::new(
            2,
            ks(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
            vec![p3(0.0, 0.0, 0.0), p3(10.0, 10.0, 0.0), p3(0.0, 0.0, 0.0)],
            None,
        )
        .unwrap();
        let t = Trim {
            surface: &cone,
            edge: &edge,
            reversed: false,
            tolerance: Length::new(TOL),
            ceiling: Length::new(TOL),
            face: 1,
            edge_id: 2,
        };
        let face = Face::new(&cone).unwrap();
        assert_eq!(face.poles.len(), 1);
        let out = invert_samples(&t, &face, 4, None).unwrap();
        for (q, v) in out.iter().zip([0.0, 0.75, 1.0, 0.75, 0.0]) {
            assert!(
                (q[0] - 0.5).abs() <= TOL && (q[1] - v).abs() <= TOL,
                "{q:?}"
            );
        }
        // The first sample took the next one's u, the last the previous one's: exactly.
        assert_eq!(out[0][0], out[1][0]);
        assert_eq!(out[4][0], out[3][0]);
    }

    /// A cone-like patch `S(u, v) = (1 - u) * (v-line) ...` per pole axis: `axis` 1 collapses `v = 0`
    /// (`S = v ((1 - u) (10, 0, 0) + u (0, 10, 0))`), axis 0 collapses `u = 0` (the same with u and v swapped).
    fn cone(axis: usize) -> Surface {
        let (a, b, o) = (p3(10.0, 0.0, 0.0), p3(0.0, 10.0, 0.0), p3(0.0, 0.0, 0.0));
        let net = if axis == 1 {
            vec![vec![o, a], vec![o, b]]
        } else {
            vec![vec![o, o], vec![a, b]]
        };
        let k = ks(&[0.0, 0.0, 1.0, 1.0]);
        Surface::new(1, 1, k.clone(), k, net, None).unwrap()
    }

    #[test]
    fn gap_starts_off_a_pole_row_guess() {
        // The edge runs along S(1/2, v) = v (5, 5, 0) from v = 1/5 to 1. The pcurve dips below the v = 0 row at its
        // middle, so that sample's guess is clamped onto the pole row while the edge point (3, 3, 0) is 4 mm off it.
        let s = cone(1);
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(1.0, 1.0, 0.0), p3(5.0, 5.0, 0.0)],
            None,
        )
        .unwrap();
        let t = trim_of(&s, &edge);
        let face = Face::new(&s).unwrap();
        let c = polyline(&[[0.5, 0.2], [0.5, -0.6], [0.5, 1.0]]).unwrap();
        let (_, off) = gap(&t, &face, &c).unwrap();
        assert!(off <= TOL);
    }

    #[test]
    fn gap_first_sample_starts_off_a_pole_row_guess() {
        // The first sample clamps onto the v = 0 apex row and `prev` is `None`: the fallback must skip the pole row.
        let s = cone(1);
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(0.1, 0.1, 0.0), p3(5.0, 5.0, 0.0)],
            None,
        )
        .unwrap();
        let t = trim_of(&s, &edge);
        let face = Face::new(&s).unwrap();
        let c = polyline(&[[0.5, -0.6], [0.5, 1.0]]).unwrap();
        let r = gap(&t, &face, &c);
        assert!(r.is_ok(), "{r:?}");
    }

    #[test]
    fn invert_samples_starts_off_a_pole_row_guess() {
        // The edge runs along S(1/2, v) = v (5, 5, 0) from v = 1/50, 0.14 mm from the apex (beyond TOL), so the
        // grid's nearest node to the first sample is the apex row, whose Jacobian is singular.
        let s = cone(1);
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(0.1, 0.1, 0.0), p3(5.0, 5.0, 0.0)],
            None,
        )
        .unwrap();
        let t = trim_of(&s, &edge);
        let face = Face::new(&s).unwrap();
        let out = invert_samples(&t, &face, 4, None).unwrap();
        assert!((out[0][1] - 0.1 / 5.0).abs() <= TOL, "{:?}", out[0]);
    }

    #[test]
    fn invert_point_starts_off_a_pole_row() {
        // 0.14 mm from the apex (beyond TOL): the grid's nearest node is the apex row, whose Jacobian is singular.
        let s = cone(1);
        let uv = invert_point(&s, p3(0.1, 0.1, 0.0), TOL).unwrap();
        assert!((uv[1] - 0.1 / 5.0).abs() <= TOL, "{uv:?}");
    }

    #[test]
    fn invert_point_skips_nodes_within_its_tolerance() {
        // The cone's apex row is a pole; the next row's nodes lie 5 sqrt(2) / GUESS_GRID to 10 / GUESS_GRID from
        // it, beyond `TOL` but inside the passed tolerance, so the passed tolerance skips them as poles. The
        // point is that row's middle node; the inversion converges to it from the next row up.
        let s = cone(1);
        let row = 1.0 / GUESS_GRID as f64;
        let p = p3(10.0 * row / 2.0, 10.0 * row / 2.0, 0.0);
        let wide = 10.0 * row * 1.01;
        let uv = invert_point(&s, p, wide).unwrap();
        assert!(
            (uv[0] - 0.5).abs() <= TOL && (uv[1] - row).abs() <= TOL,
            "{uv:?}"
        );
        // A tolerance beyond the cone's extent skips every node: the start falls back to the domain corner on the
        // apex row, whose Jacobian is singular, so the inversion is refused.
        let all = invert_point(&s, p, 100.0);
        assert!(all.is_err(), "{all:?}");
    }

    #[test]
    fn crossing_starts_off_a_pole_row() {
        // The edge starts 0.14 mm from the apex, so its first sample's grid guess is the apex row.
        let s = cone(1);
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(0.1, 0.1, 0.0), p3(5.0, 5.0, 0.0)],
            None,
        )
        .unwrap();
        // The edge lies on the iso-line u = 1/2: no crossing, once its inversions succeed.
        let r = crossing(&s, &edge, 0, 0.5, TOL);
        assert!(matches!(r, Ok(None)), "{r:?}");
    }

    fn trim_of<'a>(surface: &'a Surface, edge: &'a Curve3D) -> Trim<'a> {
        Trim {
            surface,
            edge,
            reversed: false,
            tolerance: Length::new(TOL),
            ceiling: Length::new(TOL),
            face: 7,
            edge_id: 9,
        }
    }

    #[test]
    fn a_collapsed_u_row_is_a_pole() {
        // oracle: spec E3-06, the pole-sample rule of "Pcurves" and case F: a collapsed row at a `u` end is a pole as a `v` end
        // is. S(u, v) = u ((1 - v) (10, 0, 0) + v (0, 10, 0)) has its u = 0 row at the origin; the edge leaves
        // the origin along v = 1/2 to (5, 5, 0) and returns, so S(u, 1/2) = u (5, 5, 0) and the samples at
        // s = k/4 sit at u = 0, 3/4, 1, 3/4, 0. The pole samples take v of their neighbour.
        let s = cone(0);
        let found = poles(&s).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].axis, found[0].value), (0, 0.0));
        let edge = Curve3D::new(
            2,
            ks(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
            vec![p3(0.0, 0.0, 0.0), p3(10.0, 10.0, 0.0), p3(0.0, 0.0, 0.0)],
            None,
        )
        .unwrap();
        let t = trim_of(&s, &edge);
        let face = Face::new(&s).unwrap();
        let out = invert_samples(&t, &face, 4, None).unwrap();
        for (q, u) in out.iter().zip([0.0, 0.75, 1.0, 0.75, 0.0]) {
            assert!(
                (q[1] - 0.5).abs() <= TOL && (q[0] - u).abs() <= TOL,
                "{q:?}"
            );
        }
        assert_eq!(out[0][1], out[1][1]);
        assert_eq!(out[4][1], out[3][1]);
        // The fit's gap check skips the pole sample too.
        assert!(fit(&t).is_ok());
    }

    #[test]
    fn an_edge_wholly_at_a_pole_is_refused_naming_it() {
        // oracle: spec E3-06, the pole-sample rule of "Pcurves": an edge with every sample at a pole has no neighbour to take a coordinate
        // from. A degenerate edge at the origin, on a surface collapsed at a `v` end and at a `u` end.
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(0.0, 0.0, 0.0), p3(0.0, 0.0, 0.0)],
            None,
        )
        .unwrap();
        for axis in [0, 1] {
            let s = cone(axis);
            let t = trim_of(&s, &edge);
            let face = Face::new(&s).unwrap();
            let e = invert_samples(&t, &face, 4, None).unwrap_err().to_string();
            assert!(
                e.contains("edge 9") && e.contains("face 7") && e.contains("pole"),
                "axis {axis}: {e}"
            );
        }
    }

    #[test]
    fn an_edge_wholly_at_a_pole_is_refused_naming_the_pole() {
        // oracle: spec E3-06, the pole-sample rule of "Pcurves": the refusal names the pole, its axis and value. The degenerate edge at the
        // origin on the surface collapsed at a `v` end and at a `u` end; the pole is the one the surface has.
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(0.0, 0.0, 0.0), p3(0.0, 0.0, 0.0)],
            None,
        )
        .unwrap();
        for axis in [0, 1] {
            let s = cone(axis);
            let t = trim_of(&s, &edge);
            let face = Face::new(&s).unwrap();
            let pole = face
                .poles
                .iter()
                .find(|q| q.axis == axis)
                .expect("the cone's pole");
            let e = invert_samples(&t, &face, 4, None).unwrap_err().to_string();
            let named = format!("pole {} = {}", ["u", "v"][axis], pole.value);
            assert!(e.contains(&named), "axis {axis}: want {named:?} in {e}");
            // The analytic value, not `Face::new`'s: `cone(axis)` collapses its row at the domain start.
            let literal = ["pole u = 0 at ", "pole v = 0 at "][axis];
            assert!(e.contains(literal), "axis {axis}: want {literal:?} in {e}");
        }
    }

    #[test]
    fn edge_on_plane_fits_one_segment() {
        // The plane z = 2 over [0, 10]^2, uv = xy; the edge a line from (1, 2, 2) to (7, 5, 2).
        let net = vec![
            vec![p3(0.0, 0.0, 2.0), p3(0.0, 10.0, 2.0)],
            vec![p3(10.0, 0.0, 2.0), p3(10.0, 10.0, 2.0)],
        ];
        let k = ks(&[0.0, 0.0, 10.0, 10.0]);
        let plane = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(1.0, 2.0, 2.0), p3(7.0, 5.0, 2.0)],
            None,
        )
        .unwrap();
        for reversed in [false, true] {
            let t = Trim {
                surface: &plane,
                edge: &edge,
                reversed,
                tolerance: Length::new(TOL),
                ceiling: Length::new(TOL),
                face: 1,
                edge_id: 2,
            };
            let c = fit(&t).unwrap();
            assert_eq!(c.degree(), 1);
            // One segment: two control points, so the domain ends are the only knots.
            assert!(worst_gap(&t, &c) <= TOL);
            let (a, b) = c.domain();
            let start = c.evaluate(a).unwrap();
            let end = c.evaluate(b).unwrap();
            let (sx, ex) = if reversed { (7.0, 1.0) } else { (1.0, 7.0) };
            assert!((start.x.value() - sx).abs() <= TOL && (end.x.value() - ex).abs() <= TOL);
        }
    }

    #[test]
    fn a_polyline_edge_on_a_plane_is_its_exact_image() {
        // The plane z = 2 over [0, 10]^2, uv = xy; a three-span polyline whose corners are off any one line,
        // so the 2-point segment branch (ends only) cannot fit it and a cubic fit is not exact.
        let net = vec![
            vec![p3(0.0, 0.0, 2.0), p3(0.0, 10.0, 2.0)],
            vec![p3(10.0, 0.0, 2.0), p3(10.0, 10.0, 2.0)],
        ];
        let k = ks(&[0.0, 0.0, 10.0, 10.0]);
        let plane = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        let corners = [(1.0, 1.0), (4.0, 6.0), (7.0, 2.0), (9.0, 8.0)];
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 2.0, 3.0, 3.0]),
            corners.iter().map(|&(x, y)| p3(x, y, 2.0)).collect(),
            None,
        )
        .unwrap();
        let t = Trim {
            surface: &plane,
            edge: &edge,
            reversed: false,
            tolerance: Length::new(TOL),
            ceiling: Length::new(TOL),
            face: 1,
            edge_id: 2,
        };
        let c = fit(&t).unwrap();
        assert_eq!(c.degree(), 1);
        let spans = c.spans();
        assert_eq!(spans.len(), 4, "the edge's knots: {spans:?}");
        for (s, &(x, y)) in spans.iter().zip(&corners) {
            let q = c.evaluate(*s).unwrap();
            assert!((q.x.value() - x).abs() <= TOL && (q.y.value() - y).abs() <= TOL);
        }
    }

    #[test]
    fn analytic_sphere_and_apex_poles_are_known_rows() {
        // oracle: closed-form a sphere's v = -pi/2 and v = +pi/2 rows are the points origin -/+ r z; an apex
        // cone's v = 0 row is the frame's origin; a latitude 1e-9 rad short of the pole is a circle of radius
        // 1e-8 mm, which the sampled test (COINCIDENT 1e-6 mm) would call a pole and the known rows do not.
        use std::f64::consts::FRAC_PI_2;
        let frame = Frame {
            origin: p3(1.0, 2.0, 3.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let sphere = |lat: (f64, f64)| {
            Surface::sphere(
                &frame,
                Length::new(10.0),
                (Param::new(0.0), Param::new(tau)),
                (Param::new(lat.0), Param::new(lat.1)),
            )
            .unwrap()
        };
        let got: Vec<_> = poles(&sphere((-FRAC_PI_2, FRAC_PI_2)))
            .unwrap()
            .iter()
            .map(|q| (q.axis, q.value, q.point))
            .collect();
        assert_eq!(
            got,
            vec![
                (1, -FRAC_PI_2, p3(1.0, 2.0, -7.0)),
                (1, FRAC_PI_2, p3(1.0, 2.0, 13.0)),
            ]
        );
        let near = poles(&sphere((-1.0, FRAC_PI_2 - 1e-9))).unwrap();
        assert!(near.is_empty(), "{near:?}");
        let apex = Surface::cone(
            &frame,
            Length::new(0.0),
            Param::new(0.5),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(5.0)),
        )
        .unwrap();
        let got: Vec<_> = poles(&apex)
            .unwrap()
            .iter()
            .map(|q| (q.axis, q.value, q.point))
            .collect();
        assert_eq!(got, vec![(1, 0.0, p3(1.0, 2.0, 3.0))]);
    }

    #[test]
    fn arc_on_cylinder_meets_pcurve_on_edge() {
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let surf = cylinder_patch(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at3 = Frame {
            origin: p3(0.0, 0.0, 3.0),
            ..frame
        };
        // One arc inside the angle range, one across the seam at angle 2 pi.
        for (a0, a1) in [
            (0.5, 3.0),
            (1.5 * std::f64::consts::PI, 2.5 * std::f64::consts::PI),
        ] {
            let edge =
                circle_arc_3d(&at3, Length::new(5.0), Param::new(a0), Param::new(a1)).unwrap();
            for reversed in [false, true] {
                let t = Trim {
                    surface: &surf,
                    edge: &edge,
                    reversed,
                    tolerance: Length::new(TOL),
                    ceiling: Length::new(TOL),
                    face: 1,
                    edge_id: 2,
                };
                let c = fit(&t).unwrap();
                assert!(
                    worst_gap(&t, &c) <= TOL,
                    "arc {a0}..{a1} reversed {reversed}"
                );
            }
        }
    }

    #[test]
    fn fit_from_checks_its_gap_at_65_samples() {
        // oracle: spec E3-06, "A B-spline surface keeps the fit" (CR #2204): a fit's gap to its edge is checked at 65 samples, not only at the
        // 17 of `PcurveOnEdge`'s points and midpoints. Property: on an analytic cylinder `u` is the angle, so the
        // rational circle's pcurve leaves its edge between samples; the fit lies within the import tolerance at
        // 65 fractions of the trim, for arcs inside the angle range and across the seam, either way round.
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let surf = Surface::cylinder(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at3 = Frame {
            origin: p3(0.0, 0.0, 3.0),
            ..frame
        };
        for (a0, a1) in [(0.0, tau), (0.5, 3.0), (3.0, 3.0 + 0.75 * tau)] {
            let edge =
                circle_arc_3d(&at3, Length::new(5.0), Param::new(a0), Param::new(a1)).unwrap();
            for reversed in [false, true] {
                let t = Trim {
                    surface: &surf,
                    edge: &edge,
                    reversed,
                    tolerance: Length::new(TOL),
                    ceiling: Length::new(TOL),
                    face: 1,
                    edge_id: 2,
                };
                let c = fit(&t).unwrap();
                let (a, b) = c.domain();
                let (e0, e1) = edge.domain();
                let ((u0, u1), (v0, v1)) = surf.domains();
                let wrap = |x: f64, lo: f64, hi: f64| lo + (x - lo).rem_euclid(hi - lo);
                for k in 0..=64 {
                    let s = f64::from(k) / 64.0;
                    let q: Point2 = c
                        .evaluate(Param::new(a.value() + s * (b.value() - a.value())))
                        .unwrap();
                    let es = if reversed { 1.0 - s } else { s };
                    let on_edge = edge
                        .evaluate(Param::new(e0.value() + es * (e1.value() - e0.value())))
                        .unwrap();
                    let on_surface = surf
                        .evaluate(
                            Param::new(wrap(q.x.value(), u0.value(), u1.value())),
                            Param::new(wrap(q.y.value(), v0.value(), v1.value())),
                        )
                        .unwrap();
                    assert!(
                        dist(on_surface, on_edge) <= TOL,
                        "arc {a0}..{a1} reversed {reversed}: sample {k} is {} mm off",
                        dist(on_surface, on_edge)
                    );
                }
            }
        }
    }

    #[test]
    fn a_circle_crosses_an_iso_line_where_the_angle_says_and_the_iso_curve_runs_along_it() {
        // oracle: reference, the surface's own evaluation (`rumi-nurbs`, not the code under test). A cylinder of
        // radius 5 over u in [0, 2 pi], v the height; the circle at height 3 crosses the generator at u = 1.5 at
        // S(1.5, 3), and starts on the one at its own u (no crossing). The generator at u = 1.5 from v = 0 to 10
        // is a line, whose parameter 0.3 is at height 3 (the cylinder's z is linear in v).
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let surf = cylinder_patch(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at3 = Frame {
            origin: p3(0.0, 0.0, 3.0),
            ..frame
        };
        let circle = circle_arc_3d(
            &at3,
            Length::new(5.0),
            Param::new(0.5),
            Param::new(0.5 + tau),
        )
        .unwrap();
        let want = surf.evaluate(Param::new(1.5), Param::new(3.0)).unwrap();
        let w = crossing(&surf, &circle, 0, 1.5, TOL).unwrap().unwrap();
        assert!(dist(w, want) <= TOL, "{w:?} vs {want:?}");
        let u0 = invert_point(&surf, circle.evaluate(circle.domain().0).unwrap(), TOL).unwrap()[0];
        assert!(crossing(&surf, &circle, 0, u0, TOL).unwrap().is_none());
        let line = iso_curve(&surf, 0, 1.5, 0.0, 10.0, TOL).unwrap();
        let q = line.evaluate(Param::new(0.3)).unwrap();
        assert!(dist(q, want) <= TOL);
    }

    #[test]
    fn a_rim_off_its_band_with_its_vertex_on_the_line_is_not_split() {
        // oracle: reference, the surface's own evaluation. A cylinder of radius 5; the circle at height 3 has
        // radius 5 + 2e-5, so it lies 2e-5 mm off the surface (inside the import tolerance, over `BAND_SPLIT`)
        // and starts on the generator at its own u. The vertex is on the iso-line through its projection.
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let surf = cylinder_patch(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at3 = Frame {
            origin: p3(0.0, 0.0, 3.0),
            ..frame
        };
        let off = 2e-5;
        assert!(off > rumi_core::tolerance::BAND_SPLIT.length().value());
        let circle = circle_arc_3d(
            &at3,
            Length::new(5.0 + off),
            Param::new(0.5),
            Param::new(0.5 + tau),
        )
        .unwrap();
        let band = rumi_core::tolerance::BAND_SPLIT.length().value();
        let u0 = invert_point(&surf, circle.evaluate(circle.domain().0).unwrap(), TOL).unwrap()[0];
        assert!(crossing(&surf, &circle, 0, u0, band).unwrap().is_none());
    }

    #[test]
    fn fit_snaps_an_end_just_outside_the_knot_range() {
        // oracle: spec E3-06, pcurves lie in the surface's knot range. A cylinder over u in [0, 2 pi]
        // (closed in u); the arc ends 1e-10 rad before the seam, as inversion of 12-digit file coordinates
        // lands (the Cooke's surface #231 inverts to u = -8.16e-11).
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let surf = cylinder_patch(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at3 = Frame {
            origin: p3(0.0, 0.0, 3.0),
            ..frame
        };
        let out = 1e-10;
        // Each arc with the u its trim starts at, by direction: the hint keeps the run inside the range.
        for (a0, a1, starts) in [
            (-out, 1.0, [0.0, 1.0]),
            (tau - 1.0, tau + out, [tau - 1.0, tau]),
        ] {
            let edge =
                circle_arc_3d(&at3, Length::new(5.0), Param::new(a0), Param::new(a1)).unwrap();
            for (reversed, start) in [false, true].into_iter().zip(starts) {
                let t = Trim {
                    surface: &surf,
                    edge: &edge,
                    reversed,
                    tolerance: Length::new(TOL),
                    ceiling: Length::new(TOL),
                    face: 1,
                    edge_id: 2,
                };
                let c = fit_from(&t, Some([start, 0.0])).unwrap();
                let (a, b) = c.domain();
                for end in [a, b] {
                    let q = c.evaluate(end).unwrap();
                    assert!(
                        (0.0..=tau).contains(&q.x.value()),
                        "arc {a0}..{a1} reversed {reversed}: u = {:e}",
                        q.x.value()
                    );
                }
            }
        }
    }

    #[test]
    fn reversed_full_turn_hinted_at_the_near_end_keeps_its_whole_period() {
        // oracle: a full-turn rim of a cylinder over u in [0, 2 pi] (closed in u), reversed, hinted at u = 0,
        // runs from 0 to -2 pi: the last sample is a whole period out, the same surface point, and stays.
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let surf = cylinder_patch(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at3 = Frame {
            origin: p3(0.0, 0.0, 3.0),
            ..frame
        };
        let edge = circle_arc_3d(&at3, Length::new(5.0), Param::new(0.0), Param::new(tau)).unwrap();
        let t = Trim {
            surface: &surf,
            edge: &edge,
            reversed: true,
            tolerance: Length::new(TOL),
            ceiling: Length::new(TOL),
            face: 1,
            edge_id: 2,
        };
        let c = fit_from(&t, Some([0.0, 0.0])).unwrap();
        let (a, b) = c.domain();
        let first = c.evaluate(a).unwrap().x.value();
        let last = c.evaluate(b).unwrap().x.value();
        assert!(first.abs() <= TOL, "first u = {first:e}");
        assert!((last + tau).abs() <= TOL, "last u = {last:e}");
    }

    /// `conic_on_plane` directly: a full circle (several spans) and an ellipse arc on the plane z = 2 (uv = xy),
    /// forward and reversed, fit as degree 2 (a cubic fit would be degree 3) with every point on the conic.
    #[test]
    fn a_conic_on_a_plane_is_its_exact_image() {
        let net = vec![
            vec![p3(0.0, 0.0, 2.0), p3(0.0, 10.0, 2.0)],
            vec![p3(10.0, 0.0, 2.0), p3(10.0, 10.0, 2.0)],
        ];
        let k = ks(&[0.0, 0.0, 10.0, 10.0]);
        let plane = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        let frame = Frame {
            origin: p3(5.0, 5.0, 2.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let (a, b) = (3.0, 2.0);
        let circle =
            circle_arc_3d(&frame, Length::new(a), Param::new(0.0), Param::new(tau)).unwrap();
        let ellipse = ellipse_arc_3d(
            &frame,
            Length::new(a),
            Length::new(b),
            Param::new(0.4),
            Param::new(2.5),
        )
        .unwrap();
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        for (edge, (ra, rb)) in [(&circle, (a, a)), (&ellipse, (a, b))] {
            for reversed in [false, true] {
                let t = Trim {
                    surface: &plane,
                    edge,
                    reversed,
                    tolerance: Length::new(TOL),
                    ceiling: Length::new(TOL),
                    face: 1,
                    edge_id: 2,
                };
                let c = fit(&t).unwrap();
                assert_eq!(c.degree(), 2, "rx {ra} ry {rb} reversed {reversed}");
                let (d0, d1) = c.domain();
                for i in 0..=64 {
                    let s = d0.value() + (d1.value() - d0.value()) * f64::from(i) / 64.0;
                    let q: Point2 = c.evaluate(Param::new(s)).unwrap();
                    let (x, y) = (q.x.value() - 5.0, q.y.value() - 5.0);
                    // Implicit residual over its gradient: the distance to the conic to first order.
                    let f = (x / ra).powi(2) + (y / rb).powi(2) - 1.0;
                    let g = 2.0 * ((x / (ra * ra)).powi(2) + (y / (rb * rb)).powi(2)).sqrt();
                    assert!(
                        f.abs() / g <= tol,
                        "rx {ra} ry {rb} reversed {reversed} s {s}: {}",
                        f.abs() / g
                    );
                }
            }
        }
    }

    /// A rational cubic B-spline edge (three spans, domain `[0, 6]`) on the plane z = 2 (uv = xy), forward and
    /// reversed: the pcurve keeps the edge's degree and spans, and every point is the edge's point.
    #[test]
    fn a_bspline_edge_on_a_plane_is_its_exact_image() {
        let net = vec![
            vec![p3(0.0, 0.0, 2.0), p3(0.0, 10.0, 2.0)],
            vec![p3(10.0, 0.0, 2.0), p3(10.0, 10.0, 2.0)],
        ];
        let k = ks(&[0.0, 0.0, 10.0, 10.0]);
        let plane = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        let edge = Curve3D::new(
            3,
            ks(&[0.0, 0.0, 0.0, 0.0, 1.0, 4.0, 6.0, 6.0, 6.0, 6.0]),
            [
                (1.0, 1.0),
                (2.0, 7.0),
                (4.0, 2.0),
                (6.0, 8.0),
                (8.0, 3.0),
                (9.0, 9.0),
            ]
            .map(|(x, y)| p3(x, y, 2.0))
            .to_vec(),
            Some([1.0, 2.0, 1.0, 0.5, 1.0, 1.5].map(Ratio::new).to_vec()),
        )
        .unwrap();
        for reversed in [false, true] {
            let t = Trim {
                surface: &plane,
                edge: &edge,
                reversed,
                tolerance: Length::new(TOL),
                ceiling: Length::new(TOL),
                face: 1,
                edge_id: 2,
            };
            let c = fit(&t).unwrap();
            assert_eq!(c.degree(), 3, "reversed {reversed}");
            assert_eq!(c.spans().len(), edge.spans().len(), "reversed {reversed}");
            assert!(c.is_rational(), "reversed {reversed}");
            let (d0, d1) = c.domain();
            let (e0, e1) = edge.domain();
            for i in 0..=64 {
                let s = f64::from(i) / 64.0;
                let q: Point2 = c
                    .evaluate(Param::new(d0.value() + s * (d1.value() - d0.value())))
                    .unwrap();
                let es = if reversed { 1.0 - s } else { s };
                let p = edge
                    .evaluate(Param::new(e0.value() + es * (e1.value() - e0.value())))
                    .unwrap();
                let gap = (q.x.value() - p.x.value()).hypot(q.y.value() - p.y.value());
                assert!(gap <= TOL, "reversed {reversed} s {s}: {gap}");
            }
        }
    }

    #[test]
    fn unreachable_tolerance_is_pcurve_fit() {
        // An edge 1 mm off the surface can never meet the tolerance.
        let net = vec![
            vec![p3(0.0, 0.0, 0.0), p3(0.0, 10.0, 0.0)],
            vec![p3(10.0, 0.0, 0.0), p3(10.0, 10.0, 0.0)],
        ];
        let k = ks(&[0.0, 0.0, 10.0, 10.0]);
        let plane = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(1.0, 2.0, 1.0), p3(7.0, 5.0, 1.0)],
            None,
        )
        .unwrap();
        let t = Trim {
            surface: &plane,
            edge: &edge,
            reversed: false,
            tolerance: Length::new(TOL),
            ceiling: Length::new(TOL),
            face: 1,
            edge_id: 2,
        };
        match fit(&t) {
            Err(Error::PcurveFit {
                face: 1,
                edge: 2,
                gap,
                spans,
            }) => {
                assert!(
                    (gap.value() - 1.0).abs() < rumi_core::tolerance::COINCIDENT.length().value()
                );
                assert_eq!(spans, 64);
            }
            other => panic!("{other:?}"),
        }
    }

    /// A cylinder of radius 5 about +Z, with `n` full circles at height 3 as one file loop.
    fn cylinder_loop(arcs: &[(f64, f64)]) -> (Surface, Vec<Curve3D>) {
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let tau = std::f64::consts::TAU;
        let surf = Surface::cylinder(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at3 = Frame {
            origin: p3(0.0, 0.0, 3.0),
            ..frame
        };
        let edges = arcs
            .iter()
            .map(|&(a, b)| {
                circle_arc_3d(&at3, Length::new(5.0), Param::new(a), Param::new(b)).unwrap()
            })
            .collect();
        (surf, edges)
    }

    fn loop_trims<'a>(surf: &'a Surface, edges: &'a [Curve3D], reversed: bool) -> Vec<Trim<'a>> {
        edges
            .iter()
            .map(|edge| Trim {
                surface: surf,
                edge,
                reversed,
                tolerance: Length::new(TOL),
                ceiling: Length::new(TOL),
                face: 7,
                edge_id: 9,
            })
            .collect()
    }

    /// Spec E3-06 "Pcurves" 1 and 2: a rim round a cylinder in two arcs starts at the anchor, each arc
    /// starts where the last ended, and the loop turns once; reversed it turns the other way.
    #[test]
    fn a_loop_round_a_cylinder_turns_once() {
        let tau = std::f64::consts::TAU;
        let (surf, edges) = cylinder_loop(&[(4.0, 5.5), (5.5, 4.0 + tau)]);
        let trims = loop_trims(&surf, &edges, false);
        let curves = lift_loop(&trims, Param::new(0.0)).unwrap();
        let ends = |c: &Curve2D| {
            let (a, b) = c.domain();
            (
                c.evaluate(a).unwrap().x.value(),
                c.evaluate(b).unwrap().x.value(),
            )
        };
        let (s0, e0) = ends(&curves[0]);
        let (s1, e1) = ends(&curves[1]);
        // The anchor 0 puts the first start at 4.0 - tau (nearest 0), not 4.0.
        assert!((s0 - (4.0 - tau)).abs() < ROUND_OFF, "start {s0}");
        assert!(
            (s1 - e0).abs() < ROUND_OFF,
            "second starts at {s1}, first ended {e0}"
        );
        assert!(
            (e1 - s0 - tau).abs() < ROUND_OFF,
            "turns {}",
            (e1 - s0) / tau
        );
        let back = loop_trims(&surf, &edges, true);
        let back: Vec<Trim> = back.into_iter().rev().collect();
        let curves = lift_loop(&back, Param::new(0.0)).unwrap();
        let (s, _) = ends(&curves[0]);
        let (_, e) = ends(curves.last().unwrap());
        assert!(
            (e - s + tau).abs() < ROUND_OFF,
            "reversed turns {}",
            (e - s) / tau
        );
    }

    /// Spec E3-06 "Pcurves" 2: the turn sum is rounded; a loop short of closing by 3.1e-3 mm lifts, and the
    /// remainder (the open joints' arc, here the closing joint's, a signed arc length at the radius) is returned.
    #[test]
    fn a_loop_closing_within_its_tolerance_lifts() {
        let tau = std::f64::consts::TAU;
        let gap = 3.1e-3;
        let (surf, edges) = cylinder_loop(&[(4.0, 5.5), (5.5, 4.0 + tau - gap / 5.0)]);
        let trims = loop_trims(&surf, &edges, false);
        let lifted = lift_loop(&trims, Param::new(0.0)).unwrap();
        assert_eq!(lifted.len(), 2);
        assert!(
            (lifted.remainder.value() + gap).abs() < ROUND_OFF,
            "remainder {}",
            lifted.remainder.value()
        );
    }

    /// A sphere of radius 5 and the three edges of a loop through its north pole: the meridian chord `A` from
    /// the equator at `u = 0` to the pole, the chord `B` from the pole to the equator at `u = 1`, and the
    /// equator arc `C` from `u = c0` to 1 (walked backwards in the loop, so the loop closes at `c0`).
    fn pole_loop(c0: f64) -> (Surface, [Curve3D; 3]) {
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        };
        let half = std::f64::consts::FRAC_PI_2;
        let surf = Surface::sphere(
            &frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(std::f64::consts::TAU)),
            (Param::new(-half), Param::new(half)),
        )
        .unwrap();
        let line = |a: Point3, b: Point3| {
            Curve3D::new(1, ks(&[0.0, 0.0, 1.0, 1.0]), vec![a, b], None).unwrap()
        };
        let (eq0, pole, eq1) = (
            p3(5.0, 0.0, 0.0),
            p3(0.0, 0.0, 5.0),
            p3(5.0 * 1.0_f64.cos(), 5.0 * 1.0_f64.sin(), 0.0),
        );
        let arc = circle_arc_3d(&frame, Length::new(5.0), Param::new(c0), Param::new(1.0)).unwrap();
        (surf, [line(eq0, pole), line(pole, eq1), arc])
    }

    fn pole_trims<'a>(surf: &'a Surface, e: &'a [Curve3D; 3], order: [usize; 3]) -> Vec<Trim<'a>> {
        order
            .iter()
            .map(|&k| Trim {
                surface: surf,
                edge: &e[k],
                reversed: k == 2,
                tolerance: Length::new(TOL),
                ceiling: Length::new(TOL),
                face: 7,
                edge_id: 9,
            })
            .collect()
    }

    /// Spec E3-06 "The integer test" (a pole's joint adds nothing to the remainder): the step in `u` between the meridians is the pole's own, so a
    /// loop through a pole whose joints all meet has no remainder, whichever joint is the pole (the closing
    /// one included), and a loop with a real gap of 3e-3 mm elsewhere keeps exactly that remainder.
    #[test]
    fn a_pole_joint_is_not_a_remainder_and_an_open_joint_is() {
        // [A, B, C]: the pole is the middle joint; [B, C, A]: the closing joint; [C, A, B]: the first joint.
        for order in [[0, 1, 2], [1, 2, 0], [2, 0, 1]] {
            let (surf, e) = pole_loop(0.0);
            let lifted = lift_loop(&pole_trims(&surf, &e, order), Param::new(0.0)).unwrap();
            assert!(
                lifted.remainder.value().abs() < ROUND_OFF,
                "{order:?}: {}",
                lifted.remainder.value()
            );
            let (surf, e) = pole_loop(6e-4);
            let lifted = lift_loop(&pole_trims(&surf, &e, order), Param::new(0.0)).unwrap();
            assert!(
                (lifted.remainder.value().abs() - 5.0 * 6e-4).abs() < ROUND_OFF,
                "{order:?}: {}",
                lifted.remainder.value()
            );
        }
    }

    /// An apex cone (half angle 45 degrees, rim radius 5 at height 5) and the three edges of a loop through its
    /// apex: the generator `A` from the rim at `u = 0` to the apex, the generator `B` from the apex to the rim
    /// at `u = 1`, and the rim arc `C` from `u = c0` to 1 (walked backwards in the loop, so the loop closes at `c0`).
    fn apex_cone_loop(c0: f64) -> (Surface, [Curve3D; 3]) {
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = |z| Frame {
            origin: p3(0.0, 0.0, z),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        };
        let surf = Surface::cone(
            &frame(0.0),
            Length::new(0.0),
            Param::new(std::f64::consts::FRAC_PI_4),
            (Param::new(0.0), Param::new(std::f64::consts::TAU)),
            (Length::new(0.0), Length::new(5.0)),
        )
        .unwrap();
        let line = |a: Point3, b: Point3| {
            Curve3D::new(1, ks(&[0.0, 0.0, 1.0, 1.0]), vec![a, b], None).unwrap()
        };
        let (rim0, apex, rim1) = (
            p3(5.0, 0.0, 5.0),
            p3(0.0, 0.0, 0.0),
            p3(5.0 * 1.0_f64.cos(), 5.0 * 1.0_f64.sin(), 5.0),
        );
        let arc = circle_arc_3d(
            &frame(5.0),
            Length::new(5.0),
            Param::new(c0),
            Param::new(1.0),
        )
        .unwrap();
        (surf, [line(rim0, apex), line(apex, rim1), arc])
    }

    /// Spec E3-06 "The integer test" (a pole's joint adds nothing to the remainder): an open joint on an apex cone is a remainder at the rim's
    /// radius, the joint's own, whichever trim the file lists last (the apex end's radius is 0).
    #[test]
    fn an_open_joint_on_an_apex_cone_is_a_remainder_in_every_order() {
        for order in [[0, 1, 2], [1, 2, 0], [2, 0, 1]] {
            let (surf, e) = apex_cone_loop(0.06);
            let lifted = lift_loop(&pole_trims(&surf, &e, order), Param::new(0.0)).unwrap();
            // oracle: closed-form, radius 5 mm times the 0.06 rad of the open rim joint.
            assert!(
                (lifted.remainder.value().abs() - 5.0 * 0.06).abs() < ROUND_OFF,
                "{order:?}: {}",
                lifted.remainder.value()
            );
        }
    }

    /// Spec E3-06 "The integer test": a truncated cone (45 degrees, radius 0.05 mm at the small end, 50 mm at the
    /// rim) whose only open joint is at the small end is a remainder at the small radius, the joint's own, in
    /// every rotation of the loop (the rim's radius, the largest, is not the open joint's).
    #[test]
    fn an_open_joint_at_a_cones_small_end_keeps_its_own_radius() {
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = |z| Frame {
            origin: p3(0.0, 0.0, z),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        };
        let (small, rim, c0) = (0.05, 50.0, 0.06);
        let h = rim - small;
        let surf = Surface::cone(
            &frame(0.0),
            Length::new(small),
            Param::new(std::f64::consts::FRAC_PI_4),
            (Param::new(0.0), Param::new(std::f64::consts::TAU)),
            (Length::new(0.0), Length::new(h)),
        )
        .unwrap();
        let line = |a: Point3, b: Point3| {
            Curve3D::new(1, ks(&[0.0, 0.0, 1.0, 1.0]), vec![a, b], None).unwrap()
        };
        let at = |r: f64, z: f64, u: f64| p3(r * u.cos(), r * u.sin(), z);
        let edges = [
            circle_arc_3d(
                &frame(h),
                Length::new(rim),
                Param::new(0.0),
                Param::new(1.0),
            )
            .unwrap(),
            line(at(rim, h, 1.0), at(small, 0.0, 1.0)),
            circle_arc_3d(
                &frame(0.0),
                Length::new(small),
                Param::new(c0),
                Param::new(1.0),
            )
            .unwrap(),
            line(at(small, 0.0, 0.0), at(rim, h, 0.0)),
        ];
        for shift in 0..4 {
            let trims: Vec<Trim> = (0..4)
                .map(|i| (i + shift) % 4)
                .map(|k| Trim {
                    surface: &surf,
                    edge: &edges[k],
                    reversed: k == 2,
                    tolerance: Length::new(TOL),
                    ceiling: Length::new(TOL),
                    face: 7,
                    edge_id: 9,
                })
                .collect();
            let lifted = lift_loop(&trims, Param::new(0.0)).unwrap();
            // oracle: closed-form, radius 0.05 mm times the 0.06 rad of the open joint.
            assert!(
                (lifted.remainder.value().abs() - small * c0).abs() < ROUND_OFF,
                "shift {shift}: {}",
                lifted.remainder.value()
            );
        }
    }

    /// Spec E3-06 "Pcurves" 2: two turns is no loop of a face; the gap is one full turn at the radius.
    #[test]
    fn a_loop_that_winds_twice_is_refused() {
        let tau = std::f64::consts::TAU;
        let (surf, edges) = cylinder_loop(&[(0.0, tau), (0.0, tau)]);
        let trims = loop_trims(&surf, &edges, false);
        match lift_loop(&trims, Param::new(0.0)) {
            Err(Error::LoopNotClosed { face, gap }) => {
                assert_eq!(face, 7);
                assert!(
                    (gap.value() - 5.0 * tau).abs() < ROUND_OFF,
                    "gap {}",
                    gap.value()
                );
            }
            other => panic!("expected LoopNotClosed, got {other:?}"),
        }
    }

    /// Spec E3-06 "Pcurves" (the pole-sample rule): a meridian of a sphere to its pole keeps its own angle
    /// there, not the `atan2(0, 0)` of the axis point.
    #[test]
    fn a_meridian_to_the_pole_keeps_its_angle() {
        let phi: f64 = 0.7;
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let sphere_frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        };
        // A chord of the meridian at angle phi, from the equator to the north pole at the axis exactly.
        let half = std::f64::consts::FRAC_PI_2;
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 1.0, 1.0]),
            vec![p3(5.0 * phi.cos(), 5.0 * phi.sin(), 0.0), p3(0.0, 0.0, 5.0)],
            None,
        )
        .unwrap();
        let surf = Surface::sphere(
            &sphere_frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(std::f64::consts::TAU)),
            (Param::new(-half), Param::new(half)),
        )
        .unwrap();
        let trim = Trim {
            surface: &surf,
            edge: &edge,
            reversed: false,
            tolerance: Length::new(TOL),
            ceiling: Length::new(TOL),
            face: 7,
            edge_id: 9,
        };
        let anchors = lift_anchors(&trim, &sphere_frame).unwrap();
        let curve = Curve2D::new_lifted(
            edge.clone(),
            edge.domain(),
            false,
            surf.analytic().unwrap().clone(),
            (0, 0),
            anchors
                .iter()
                .map(|q| (Param::new(q[0]), Param::new(q[1])))
                .collect(),
            trim.tolerance,
        )
        .unwrap();
        let (a, b) = curve.domain();
        for s in [a, b] {
            let u = curve.evaluate(s).unwrap().x.value();
            assert!((u - phi).abs() < ROUND_OFF, "u {u} at {s:?}, want {phi}");
        }
    }

    /// A pole end 1e-5 mm off the axis, within the trim's tolerance, keeps the meridian's angle.
    #[test]
    fn a_pole_end_off_the_axis_keeps_its_angle() {
        let phi: f64 = 0.7;
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let sphere_frame = Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        };
        // A trim tolerance a decade above the offset.
        let (off, tol, half) = (1e-5, Length::new(1e-4), std::f64::consts::FRAC_PI_2);
        let edge = Curve3D::new(
            1,
            ks(&[0.0, 0.0, 0.99, 1.0, 1.0]),
            vec![
                p3(5.0 * phi.cos(), 5.0 * phi.sin(), 0.0),
                // On the meridian, so every anchor but the last is at phi.
                p3(0.05 * phi.cos(), 0.05 * phi.sin(), 5.0),
                p3(off * (phi + 2.5).cos(), off * (phi + 2.5).sin(), 5.0),
            ],
            None,
        )
        .unwrap();
        let surf = Surface::sphere(
            &sphere_frame,
            Length::new(5.0),
            (Param::new(0.0), Param::new(std::f64::consts::TAU)),
            (Param::new(-half), Param::new(half)),
        )
        .unwrap();
        let trim = Trim {
            surface: &surf,
            edge: &edge,
            reversed: false,
            tolerance: tol,
            ceiling: tol,
            face: 7,
            edge_id: 9,
        };
        let anchors = lift_anchors(&trim, &sphere_frame).unwrap();
        let curve = Curve2D::new_lifted(
            edge.clone(),
            edge.domain(),
            false,
            surf.analytic().unwrap().clone(),
            (0, 0),
            anchors
                .iter()
                .map(|q| (Param::new(q[0]), Param::new(q[1])))
                .collect(),
            trim.tolerance,
        )
        .unwrap();
        let (_, b) = curve.domain();
        let u = curve.evaluate(b).unwrap().x.value();
        assert!((u - phi).abs() < ROUND_OFF, "u {u} at {b:?}, want {phi}");
    }

    /// A frame about +Z at the origin.
    fn z_frame() -> Frame {
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        Frame {
            origin: p3(0.0, 0.0, 0.0),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        }
    }

    /// The lifted `(u, v)` at the start, midpoint and end of every curve of `trims` (in loop order), and
    /// whether each differs from `want(edge parameter)` by whole periods `(tau, tau_v)` only.
    /// Returns `(first start, last end)` of the loop for its turn sums.
    fn check_lifted(
        trims: &[Trim],
        want: impl Fn(f64) -> (f64, f64),
        v_closed: bool,
    ) -> ([f64; 2], [f64; 2]) {
        let tau = std::f64::consts::TAU;
        let same = |a: f64, b: f64, closed: bool| {
            if closed {
                ((a - b) / tau - ((a - b) / tau).round()).abs() * tau < ROUND_OFF
            } else {
                (a - b).abs() < ROUND_OFF
            }
        };
        let lifted = lift_loop(trims, Param::new(0.0)).unwrap();
        assert_eq!(lifted.len(), trims.len());
        let mut first = [0.0; 2];
        let mut last = [0.0; 2];
        for (k, (c, t)) in lifted.iter().zip(trims).enumerate() {
            let (a, b) = c.domain();
            let (e0, e1) = t.edge.domain();
            for s in [0.0, 0.5, 1.0] {
                let q = c
                    .evaluate(Param::new(a.value() + s * (b.value() - a.value())))
                    .unwrap();
                let e = e0.value() + s * (e1.value() - e0.value());
                let (u, v) = want(e);
                assert!(same(q.x.value(), u, true), "u {} want {u}", q.x.value());
                assert!(same(q.y.value(), v, v_closed), "v {} want {v}", q.y.value());
                if k == 0 && s == 0.0 {
                    first = [q.x.value(), q.y.value()];
                }
                if k == trims.len() - 1 && s == 1.0 {
                    last = [q.x.value(), q.y.value()];
                }
            }
        }
        (first, last)
    }

    /// Spec E3-06 "Pcurves": a rim round a cone lifts, `v` the height of the foot on the generator.
    #[test]
    fn a_cone_trim_lifts() {
        let tau = std::f64::consts::TAU;
        let (frame, ha, h) = (z_frame(), 0.3_f64, 3.0);
        let surf = Surface::cone(
            &frame,
            Length::new(5.0),
            Param::new(ha),
            (Param::new(0.0), Param::new(tau)),
            (Length::new(0.0), Length::new(10.0)),
        )
        .unwrap();
        let at = Frame {
            origin: p3(0.0, 0.0, h),
            ..frame
        };
        let r = 5.0 + h * ha.tan();
        let edges: Vec<_> = [(4.0, 5.5), (5.5, 4.0 + tau)]
            .iter()
            .map(|&(a, b)| {
                circle_arc_3d(&at, Length::new(r), Param::new(a), Param::new(b)).unwrap()
            })
            .collect();
        let trims = loop_trims(&surf, &edges, false);
        let (first, last) = check_lifted(&trims, |t| (t, h), false);
        assert!((last[0] - first[0] - tau).abs() < ROUND_OFF);
    }

    /// Spec E3-06 "Pcurves": a loop round a torus's tube (across the cut of `v`) turns once in `v` and
    /// not in `u`, `v` unwrapped with the tube's period.
    #[test]
    fn a_torus_trim_lifts_across_its_tube_cut() {
        let tau = std::f64::consts::TAU;
        let (major, minor) = (6.0, 2.0);
        let surf = Surface::torus(
            &z_frame(),
            Length::new(major),
            Length::new(minor),
            (Param::new(0.0), Param::new(tau)),
            (Param::new(0.0), Param::new(tau)),
        )
        .unwrap();
        // The tube circle in the xz plane: x_axis +X, normal +Y, so its angle runs down: z = -r sin t.
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let at = Frame {
            origin: p3(major, 0.0, 0.0),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 1.0, 0.0),
        };
        let edges: Vec<_> = [(1.0, 2.5), (2.5, 1.0 + tau)]
            .iter()
            .map(|&(a, b)| {
                circle_arc_3d(&at, Length::new(minor), Param::new(a), Param::new(b)).unwrap()
            })
            .collect();
        let trims = loop_trims(&surf, &edges, false);
        let (first, last) = check_lifted(&trims, |t| (0.0, -t), true);
        assert!((last[0] - first[0]).abs() < ROUND_OFF, "u turns");
        assert!((last[1] - first[1] + tau).abs() < ROUND_OFF, "v turns");
    }

    /// Spec E3-06 "The integer test": a loop round a torus's tube (closed in `u`, at `u = 0`) with one joint open
    /// in `v` by 0.06 rad is a remainder of the minor radius times that gap, in every rotation (the open joint
    /// is the closing one, or an interior one).
    #[test]
    fn a_torus_joint_open_in_v_is_a_remainder_at_the_minor_radius() {
        let tau = std::f64::consts::TAU;
        let (major, minor, gap) = (6.0, 2.0, 0.06);
        let surf = Surface::torus(
            &z_frame(),
            Length::new(major),
            Length::new(minor),
            (Param::new(0.0), Param::new(tau)),
            (Param::new(0.0), Param::new(tau)),
        )
        .unwrap();
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let at = Frame {
            origin: p3(major, 0.0, 0.0),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 1.0, 0.0),
        };
        let edges: Vec<_> = [(1.0, 2.5), (2.5, 4.0), (4.0, 1.0 + tau - gap)]
            .iter()
            .map(|&(a, b)| {
                circle_arc_3d(&at, Length::new(minor), Param::new(a), Param::new(b)).unwrap()
            })
            .collect();
        for shift in 0..3 {
            let rotated: Vec<_> = (0..3).map(|i| edges[(i + shift) % 3].clone()).collect();
            let trims = loop_trims(&surf, &rotated, false);
            let lifted = lift_loop(&trims, Param::new(0.0)).unwrap();
            // oracle: closed-form, the minor radius 2 mm times the 0.06 rad of the open joint.
            assert!(
                (lifted.remainder.value().abs() - minor * gap).abs() < ROUND_OFF,
                "shift {shift}: {}",
                lifted.remainder.value()
            );
        }
    }

    /// Spec E3-06 "Pcurves": a parallel of a sphere lifts, `v` its latitude.
    #[test]
    fn a_sphere_trim_lifts() {
        let tau = std::f64::consts::TAU;
        let (frame, radius, lat) = (z_frame(), 5.0_f64, 0.4_f64);
        let half = std::f64::consts::FRAC_PI_2;
        let surf = Surface::sphere(
            &frame,
            Length::new(radius),
            (Param::new(0.0), Param::new(tau)),
            (Param::new(-half), Param::new(half)),
        )
        .unwrap();
        let at = Frame {
            origin: p3(0.0, 0.0, radius * lat.sin()),
            ..frame
        };
        let edges: Vec<_> = [(4.0, 5.5), (5.5, 4.0 + tau)]
            .iter()
            .map(|&(a, b)| {
                circle_arc_3d(
                    &at,
                    Length::new(radius * lat.cos()),
                    Param::new(a),
                    Param::new(b),
                )
                .unwrap()
            })
            .collect();
        let trims = loop_trims(&surf, &edges, false);
        let (first, last) = check_lifted(&trims, |t| (t, lat), false);
        assert!((last[0] - first[0] - tau).abs() < ROUND_OFF);
    }

    /// Spec E3-06 "The integer test": a parallel of a sphere near its pole (latitude 1.4 rad) with one joint open by
    /// 0.06 rad is a remainder at the parallel's own radius, the sphere's radius times `cos(v)`, in every rotation.
    #[test]
    fn an_open_joint_on_a_sphere_near_its_pole_keeps_its_own_radius() {
        let tau = std::f64::consts::TAU;
        let (frame, radius, lat, gap) = (z_frame(), 5.0_f64, 1.4_f64, 0.06_f64);
        let half = std::f64::consts::FRAC_PI_2;
        let surf = Surface::sphere(
            &frame,
            Length::new(radius),
            (Param::new(0.0), Param::new(tau)),
            (Param::new(-half), Param::new(half)),
        )
        .unwrap();
        let at = Frame {
            origin: p3(0.0, 0.0, radius * lat.sin()),
            ..frame
        };
        let edges: Vec<_> = [(4.0, 5.5), (5.5, 4.0 + tau - gap)]
            .iter()
            .map(|&(a, b)| {
                circle_arc_3d(
                    &at,
                    Length::new(radius * lat.cos()),
                    Param::new(a),
                    Param::new(b),
                )
                .unwrap()
            })
            .collect();
        for shift in 0..2 {
            let rotated: Vec<_> = (0..2).map(|i| edges[(i + shift) % 2].clone()).collect();
            let trims = loop_trims(&surf, &rotated, false);
            let lifted = lift_loop(&trims, Param::new(0.0)).unwrap();
            // oracle: closed-form, the step 0.06 rad times r cos(v) at the joint.
            assert!(
                (lifted.remainder.value().abs() - gap * radius * lat.cos()).abs() < ROUND_OFF,
                "shift {shift}: {}",
                lifted.remainder.value()
            );
        }
    }
}
