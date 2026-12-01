//! Geometry (spec E3-06, "Coverage table"): `CARTESIAN_POINT`, `DIRECTION`, `AXIS2_PLACEMENT_3D`, `LINE`,
//! `CIRCLE`, `ELLIPSE`, `PLANE`, `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE`, `SPHERICAL_SURFACE`, `TOROIDAL_SURFACE`, `B_SPLINE_CURVE_WITH_KNOTS` and
//! `B_SPLINE_SURFACE_WITH_KNOTS` become `rumi-nurbs` curves and surfaces, in mm. A B-spline curve is an edge
//! curve ([`Geometry::curve`]) and a B-spline surface a face's ([`Geometry::bspline_surface`]), rational ones with their weights;
//! any other entity named is [`Error::Unsupported`].

use std::collections::HashMap;

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::units::{Length, Param, Point3, Ratio, Vector3};
use rumi_nurbs::{Curve3D, Frame, Surface, ellipse_arc_3d};

use crate::Error;
use crate::part21::{File, Instance, Param as P};

type V = [f64; 3];

/// The parameters of one part of an instance, indexed as in the simple entity (name parameter at 0).
struct Fields<'a> {
    params: &'a [P],
    /// Subtracted from a simple-entity index: 0 for a simple instance, the part's offset plus its absent
    /// name parameter for a complex one.
    shift: usize,
}

impl<'a> Fields<'a> {
    fn get(&self, i: usize) -> Option<&'a P> {
        self.params.get(i.checked_sub(self.shift)?)
    }
}

/// The scales a file's units give: mm per file length unit, radians per file angle unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Units {
    pub length: f64,
    pub angle: f64,
}

/// A file's instances by number, and its length and angle units.
pub struct Geometry<'a> {
    by_id: HashMap<u64, &'a Instance>,
    scale: f64,
    /// Radians per file angle unit.
    angle: f64,
}

impl<'a> Geometry<'a> {
    /// Indexes `file` and reads its units from the first `LENGTH_UNIT` and `PLANE_ANGLE_UNIT` complex in file
    /// order (radians when there is none): for a fragment with no solid-holding representation. A reader of
    /// solids binds the units of their contexts instead. A length unit is an
    /// `SI_UNIT` metre with no, `.MILLI.`, `.CENTI.` or `.KILO.` prefix, or a `CONVERSION_BASED_UNIT` of one
    /// (one level); anything else is [`Error::Units`].
    pub fn new(file: &'a File) -> Result<Self, Error> {
        let g = Self::indexed(file);
        let units = g.first_units(file)?;
        Ok(g.bound(units))
    }

    /// The index alone: units are 1 until [`Geometry::bound`].
    pub(crate) fn indexed(file: &'a File) -> Self {
        Self {
            by_id: file.instances.iter().map(|i| (i.id, i)).collect(),
            scale: 1.0,
            angle: 1.0,
        }
    }

    pub(crate) fn bound(mut self, units: Units) -> Self {
        self.scale = units.length;
        self.angle = units.angle;
        self
    }

    /// The units of the representation contexts `contexts` (ids, in the order given): each context's
    /// `GLOBAL_UNIT_ASSIGNED_CONTEXT` names a length and a plane angle unit. A context without one (`$`, or
    /// not a unit-assigning complex) is skipped; contexts that disagree are [`Error::Units`] naming the
    /// second. With no context to read, the first units in `file` ([`Geometry::new`]).
    pub(crate) fn context_units(
        &self,
        file: &File,
        contexts: &[Option<u64>],
    ) -> Result<Units, Error> {
        let mut found: Option<(u64, Units)> = None;
        for &ctx in contexts.iter().flatten() {
            let Some(u) = self.context(ctx)? else {
                continue;
            };
            match found {
                Some((first, v)) if v != u => {
                    return Err(Geometry::units_err(&format!(
                        "solid-holding contexts #{first} and #{ctx} declare different units"
                    )));
                }
                Some(_) => {}
                None => found = Some((ctx, u)),
            }
        }
        match found {
            Some((_, u)) => Ok(u),
            None => self.first_units(file),
        }
    }

    /// The distance uncertainty, in mm, that representation context `ctx` declares: the first
    /// `UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(v), ..)` its `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT` lists,
    /// times the context's own length unit. `None` when `ctx` declares none, or has no units to convert by.
    pub(crate) fn context_uncertainty(&self, ctx: u64) -> Option<f64> {
        let part = self
            .by_id
            .get(&ctx)?
            .parts
            .iter()
            .find(|p| p.name == "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT")?;
        let Some(P::List(refs)) = part.params.first() else {
            return None;
        };
        let length = self.context(ctx).ok()??.length;
        refs.iter().find_map(|r| {
            let P::Ref(id) = r else { return None };
            let m = self
                .by_id
                .get(id)?
                .parts
                .iter()
                .find(|p| p.name == "UNCERTAINTY_MEASURE_WITH_UNIT")?;
            let Some(P::Typed(n, v)) = m.params.first() else {
                return None;
            };
            if n != "LENGTH_MEASURE" {
                return None;
            }
            let value = match v.as_slice() {
                [P::Real(x)] => *x,
                [P::Int(x)] => *x as f64,
                _ => return None,
            };
            (value.is_finite() && value > 0.0).then_some(value * length)
        })
    }

    fn units_err(detail: &str) -> Error {
        Error::Units {
            detail: detail.into(),
        }
    }

    /// The units a `GLOBAL_UNIT_ASSIGNED_CONTEXT` complex `ctx` lists, or `None` when `ctx` has none.
    fn context(&self, ctx: u64) -> Result<Option<Units>, Error> {
        let Some(inst) = self.by_id.get(&ctx) else {
            return Ok(None);
        };
        let Some(part) = inst
            .parts
            .iter()
            .find(|p| p.name == "GLOBAL_UNIT_ASSIGNED_CONTEXT")
        else {
            return Ok(None);
        };
        let Some(P::List(refs)) = part.params.first() else {
            return Err(Self::units_err("context's units are not a list"));
        };
        let (mut length, mut angle) = (None, None);
        for r in refs {
            let P::Ref(id) = r else { continue };
            let Some(u) = self.by_id.get(id) else {
                continue;
            };
            let has = |n: &str| u.parts.iter().any(|p| p.name == n);
            if has("LENGTH_UNIT") {
                length = Some(self.unit_scale(u, false)?);
            } else if has("PLANE_ANGLE_UNIT") {
                angle = Some(self.unit_scale(u, true)?);
            }
        }
        match (length, angle) {
            (Some(length), Some(angle)) => Ok(Some(Units { length, angle })),
            (None, _) => Err(Self::units_err("context has no LENGTH_UNIT")),
            (_, None) => Err(Self::units_err("context has no PLANE_ANGLE_UNIT")),
        }
    }

    /// The units of the first `LENGTH_UNIT` and `PLANE_ANGLE_UNIT` instances of `file` (angle: radians when none).
    fn first_units(&self, file: &File) -> Result<Units, Error> {
        let first = |n: &str| {
            file.instances
                .iter()
                .find(|i| i.parts.iter().any(|p| p.name == n))
        };
        let length = first("LENGTH_UNIT").ok_or_else(|| Self::units_err("no LENGTH_UNIT"))?;
        let angle = match first("PLANE_ANGLE_UNIT") {
            Some(a) => self.unit_scale(a, true)?,
            None => 1.0,
        };
        Ok(Units {
            length: self.unit_scale(length, false)?,
            angle,
        })
    }

    /// The scale of the unit instance `inst`: mm per unit for a length, radians per unit for an angle. An
    /// `SI_UNIT`, or a `CONVERSION_BASED_UNIT` whose measure's value times the scale of the `SI_UNIT` it
    /// names (one level; a positive value).
    fn unit_scale(&self, inst: &Instance, angle: bool) -> Result<f64, Error> {
        fn part<'i>(i: &'i Instance, n: &str) -> Option<&'i crate::part21::Part> {
            i.parts.iter().find(|p| p.name == n)
        }
        let Some(conv) = part(inst, "CONVERSION_BASED_UNIT") else {
            let si = part(inst, "SI_UNIT").ok_or_else(|| {
                Self::units_err("unit is not an SI_UNIT or a CONVERSION_BASED_UNIT")
            })?;
            return si_scale(&si.params, angle);
        };
        let bad = || Self::units_err("conversion-based unit is not a measure on an SI_UNIT");
        let Some(P::Ref(m)) = conv.params.get(1) else {
            return Err(bad());
        };
        let measure = self.by_id.get(m).ok_or_else(bad)?;
        let [mp] = measure.parts.as_slice() else {
            return Err(bad());
        };
        let (Some(P::Typed(_, v)), Some(P::Ref(u))) = (mp.params.first(), mp.params.get(1)) else {
            return Err(bad());
        };
        let factor = match v.as_slice() {
            [P::Real(x)] => *x,
            [P::Int(x)] => *x as f64,
            _ => return Err(bad()),
        };
        if !(factor.is_finite() && factor > 0.0) {
            return Err(Self::units_err("conversion factor is not positive"));
        }
        let si = self.by_id.get(u).ok_or_else(bad)?;
        if part(si, "CONVERSION_BASED_UNIT").is_some() {
            return Err(Self::units_err(
                "conversion-based unit nested past one level",
            ));
        }
        let si = part(si, "SI_UNIT").ok_or_else(bad)?;
        Ok(factor * si_scale(&si.params, angle)?)
    }

    /// The instances by number, for the topology layer (it reads entities `Geometry` does not map).
    pub(crate) fn instances(&self) -> &HashMap<u64, &'a Instance> {
        &self.by_id
    }

    fn get(&self, id: u64, expected: &'static str) -> Result<(&'a Instance, &'a [P]), Error> {
        let inst = self
            .by_id
            .get(&id)
            .ok_or(Error::Dangling { id, expected })?;
        match inst.parts.as_slice() {
            [part] if part.name == expected => Ok((inst, &part.params)),
            [first, ..] => Err(Error::Unsupported {
                entity: first.name.clone(),
                id,
            }),
            [] => Err(Error::Dangling { id, expected }),
        }
    }

    pub(crate) fn reference(
        id: u64,
        entity: &'static str,
        params: &[P],
        at: usize,
    ) -> Result<u64, Error> {
        match params.get(at) {
            Some(P::Ref(r)) => Ok(*r),
            _ => Err(Error::BadParameter {
                id,
                entity,
                detail: format!("parameter {at} is not a reference"),
            }),
        }
    }

    pub(crate) fn reals(id: u64, entity: &'static str, p: Option<&P>) -> Result<V, Error> {
        let bad = |detail: &str| Error::BadParameter {
            id,
            entity,
            detail: detail.into(),
        };
        let Some(P::List(items)) = p else {
            return Err(bad("coordinates are not a list"));
        };
        let num = |q: &P| match q {
            P::Real(x) => Ok(*x),
            P::Int(i) => Ok(*i as f64),
            _ => Err(bad("coordinate is not a number")),
        };
        match items.as_slice() {
            [x, y, z] => Ok([num(x)?, num(y)?, num(z)?]),
            _ => Err(bad("expected three coordinates")),
        }
    }

    /// A `CARTESIAN_POINT` in mm.
    pub fn point(&self, id: u64) -> Result<Point3, Error> {
        let (_, ps) = self.get(id, "CARTESIAN_POINT")?;
        let c = Self::reals(id, "CARTESIAN_POINT", ps.get(1))?;
        Ok(self.mm(c))
    }

    fn mm(&self, c: V) -> Point3 {
        Point3 {
            x: Length::new(c[0] * self.scale),
            y: Length::new(c[1] * self.scale),
            z: Length::new(c[2] * self.scale),
        }
    }

    /// A `DIRECTION`, normalised.
    pub(crate) fn direction(&self, id: u64) -> Result<V, Error> {
        let (_, ps) = self.get(id, "DIRECTION")?;
        let d = Self::reals(id, "DIRECTION", ps.get(1))?;
        unit(d).ok_or(Error::BadParameter {
            id,
            entity: "DIRECTION",
            detail: "zero or non-finite direction".into(),
        })
    }

    /// An `AXIS2_PLACEMENT_3D` as a right-handed frame: Z is `axis` (+Z when `$`), X is `ref_direction`
    /// made perpendicular to Z (any perpendicular when `$`), Y = Z x X. A zero direction or an X parallel
    /// to Z is [`Error::BadParameter`].
    pub fn frame(&self, id: u64) -> Result<Frame, Error> {
        const E: &str = "AXIS2_PLACEMENT_3D";
        let (_, ps) = self.get(id, E)?;
        let origin = self.point(Self::reference(id, E, ps, 1)?)?;
        let z = match ps.get(2) {
            Some(P::Ref(r)) => self.direction(*r)?,
            _ => [0.0, 0.0, 1.0],
        };
        let x = match ps.get(3) {
            Some(P::Ref(r)) => {
                let x0 = self.direction(*r)?;
                let d = dot(x0, z);
                unit([x0[0] - d * z[0], x0[1] - d * z[1], x0[2] - d * z[2]]).ok_or(
                    Error::BadParameter {
                        id,
                        entity: E,
                        detail: "ref_direction is parallel to axis".into(),
                    },
                )?
            }
            _ => perpendicular(z),
        };
        let v = |a: V| Vector3 {
            x: Length::new(a[0]),
            y: Length::new(a[1]),
            z: Length::new(a[2]),
        };
        Ok(Frame {
            origin,
            x_axis: v(x),
            z_axis: v(z),
        })
    }

    /// The face's surface, the analytic plane over `u` x `v` (mm along the plane's X and Y axes
    /// from its origin; the knot range is that range). `face` is an `ADVANCED_FACE`; its
    /// `face_geometry` must be a `PLANE`, anything else is [`Error::Unsupported`] naming that surface.
    pub fn face_plane(
        &self,
        face: u64,
        u: (Length, Length),
        v: (Length, Length),
    ) -> Result<Surface, Error> {
        let (_, fps) = self.get(face, "ADVANCED_FACE")?;
        let sid = Self::reference(face, "ADVANCED_FACE", fps, 2)?;
        let s = self.by_id.get(&sid).ok_or(Error::Dangling {
            id: sid,
            expected: "PLANE",
        })?;
        let name = s.parts.first().map_or("", |p| p.name.as_str());
        if name != "PLANE" {
            return Err(Error::Unsupported {
                entity: name.to_string(),
                id: sid,
            });
        }
        let (_, pps) = self.get(sid, "PLANE")?;
        let f = self.frame(Self::reference(sid, "PLANE", pps, 1)?)?;
        Ok(Surface::plane(&f, u, v)?)
    }

    /// The `LINE` `id` bounded by the points `a` and `b` (its edge's vertices): a degree-1 curve over the
    /// knot range `[0, 1]`. A `LINE` that does not exist is [`Error::Dangling`], and any other curve
    /// entity is [`Error::Unsupported`].
    pub fn line(&self, id: u64, a: Point3, b: Point3) -> Result<Curve3D, Error> {
        let inst = self.by_id.get(&id).ok_or(Error::Dangling {
            id,
            expected: "LINE",
        })?;
        let name = inst.parts.first().map_or("", |p| p.name.as_str());
        if name != "LINE" {
            return Err(Error::Unsupported {
                entity: name.to_string(),
                id,
            });
        }
        let ks = [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec();
        Ok(Curve3D::new(1, ks, vec![a, b], None)?)
    }

    /// The curve `id` of an edge from `a` to `b` along the curve's own sense: a `LINE` ([`Geometry::line`])
    /// a `CIRCLE` or an `ELLIPSE`, the arc from `a` to `b` counter-clockwise about the curve's axis (a full circle when
    /// `a` and `b` are within `COINCIDENT`). The arc's domain is its angle range, starting at the angle of
    /// `a` in `[0, 2 pi)` from the curve's X axis (an ellipse's eccentric angle). Any other entity is [`Error::Unsupported`].
    pub fn curve(&self, id: u64, a: Point3, b: Point3) -> Result<Curve3D, Error> {
        let inst = self.by_id.get(&id).ok_or(Error::Dangling {
            id,
            expected: "curve",
        })?;
        let name = inst.parts.first().map_or("", |p| p.name.as_str());
        if name == "LINE" {
            return self.line(id, a, b);
        }
        if inst
            .parts
            .iter()
            .any(|p| p.name == "B_SPLINE_CURVE_WITH_KNOTS")
        {
            return self.clipped_bspline_curve(id, a, b);
        }
        let entity = match name {
            "CIRCLE" => "CIRCLE",
            "ELLIPSE" => "ELLIPSE",
            _ => {
                return Err(Error::Unsupported {
                    entity: name.to_string(),
                    id,
                });
            }
        };
        let (_, ps) = self.get(id, entity)?;
        let major = self.radius(id, entity, ps.get(2))?;
        let minor = if entity == "ELLIPSE" {
            self.radius(id, entity, ps.get(3))?
        } else {
            major
        };
        let frame = self.frame(Self::reference(id, entity, ps, 1)?)?;
        let q = Quadric::new(Shape::Plane, frame);
        // The eccentric angle: the local coordinates over the two radii (a circle's are equal).
        let angle = |p| q.angle_scaled(p, major.value(), minor.value());
        let start = angle(a);
        let closed = dist(a, b) <= rumi_core::tolerance::COINCIDENT.length().value();
        let sweep = if closed {
            TAU
        } else {
            (angle(b) - start).rem_euclid(TAU)
        };
        let end = full_turn_floor(start, sweep);
        ellipse_arc_3d(&frame, major, minor, Param::new(start), Param::new(end)).map_err(|e| {
            Error::BadParameter {
                id,
                entity,
                detail: e.to_string(),
            }
        })
    }

    /// The `B_SPLINE_CURVE_WITH_KNOTS` `id` (simple, or a complex instance with the `B_SPLINE_CURVE` and
    /// `B_SPLINE_CURVE_WITH_KNOTS` parts) as a `Curve3D` in mm, knots expanded from their multiplicities;
    /// a `RATIONAL_B_SPLINE_CURVE` part supplies the weights. A malformed list or weight is
    /// [`Error::BadParameter`].
    pub fn bspline_curve(&self, id: u64) -> Result<Curve3D, Error> {
        let (degree, knots, points, weights) = self.bspline_curve_parts(id)?;
        Curve3D::new(degree, knots, points, weights).map_err(|e| Error::BadParameter {
            id,
            entity: "B_SPLINE_CURVE_WITH_KNOTS",
            detail: e.to_string(),
        })
    }

    /// The parts of [`Geometry::bspline_curve`]: degree, expanded knots, control points, weights.
    #[allow(clippy::type_complexity)]
    fn bspline_curve_parts(
        &self,
        id: u64,
    ) -> Result<(usize, Vec<Param>, Vec<Point3>, Option<Vec<Ratio>>), Error> {
        const E: &str = "B_SPLINE_CURVE_WITH_KNOTS";
        let base = self.part(id, E, "B_SPLINE_CURVE", 0)?;
        let knotted = self.part(id, E, E, 5)?;
        let degree = Self::degree(id, E, base.get(1))?;
        let points = self.point_list(id, E, base.get(2))?;
        let knots = Self::knots(id, E, knotted.get(6), knotted.get(7))?;
        let weights = match self.optional_part(id, "RATIONAL_B_SPLINE_CURVE") {
            Some(r) => Some(Self::weight_list(id, E, r.first(), points.len())?),
            None => None,
        };
        Ok((degree, knots, points, weights))
    }

    /// The `B_SPLINE_CURVE_WITH_KNOTS` `id` between the points of its edge's vertices `a` and `b`, in the
    /// curve's own sense (CR #1840): each vertex is projected onto the curve and the curve is cut there by
    /// knot insertion, keeping its degree, so the edge, its pcurves and the mass agree. A vertex within
    /// `COINCIDENT` of an end of the curve is that end, and `a` and `b` coincident (a closed edge) leave the whole
    /// curve. On a closed curve, `b` not after `a` is the edge across the closing point (the piece from `a` to
    /// the end joined to the piece from the start to `b`); on an open curve it is [`Error::Unsupported`].
    fn clipped_bspline_curve(&self, id: u64, a: Point3, b: Point3) -> Result<Curve3D, Error> {
        let whole = self.bspline_curve(id)?;
        let (d0, d1) = whole.domain();
        let tol = COINCIDENT.length().value();
        if dist(a, b) <= tol {
            return Ok(whole);
        }
        let ends = (whole.evaluate(d0), whole.evaluate(d1));
        let (Ok(e0), Ok(e1)) = ends else {
            return Ok(whole);
        };
        let closed = dist(e0, e1) <= tol;
        // On a closed curve both ends are one point: the edge starts at the first end and finishes at the last.
        let locate = |p: Point3, first: bool| -> f64 {
            let (at0, at1) = (dist(p, e0) <= tol, dist(p, e1) <= tol);
            if at0 && (first || !at1) {
                d0.value()
            } else if at1 {
                d1.value()
            } else {
                let t = project_onto(&whole, p);
                if closed && (t == d0.value() || t == d1.value()) {
                    off_closing_point(&whole, p).unwrap_or(t)
                } else {
                    t
                }
            }
        };
        let (mut ta, mut tb) = (locate(a, true), locate(b, false));
        // A projection onto the closing point of a closed curve is the end for an end vertex and the start for a
        // start vertex: only the vertex's role says which, and the tie of `project_onto` picks one.
        if dist(e0, e1) <= tol {
            if tb <= d0.value() {
                tb = d1.value();
            }
            if ta >= d1.value() {
                ta = d0.value();
            }
        }
        let (degree, knots, points, weights) = self.bspline_curve_parts(id)?;
        let hom: Vec<[f64; 4]> = points
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let w = weights.as_ref().map_or(1.0, |w| w[i].value());
                [q.x.value() * w, q.y.value() * w, q.z.value() * w, w]
            })
            .collect();
        let ks: Vec<f64> = knots.iter().map(|k| k.value()).collect();
        let (lo, hi) = (d0.value(), d1.value());
        let (ks, hom) = if tb > ta {
            if ta <= lo && tb >= hi {
                return Ok(whole);
            }
            cut(ks, hom, degree, ta, tb, (lo, hi))
        } else if dist(e0, e1) <= tol {
            // Across the closing point of a closed curve: the piece from `a` to the end, then the start to `b`.
            let (ka, ha) = cut(ks.clone(), hom.clone(), degree, ta, hi, (lo, hi));
            let (kb, hb) = cut(ks, hom, degree, lo, tb, (lo, hi));
            // The ends are one point (the closed-curve test above); scaling homogeneous points uniformly leaves a
            // NURBS unchanged, so `b`'s piece is scaled to the weight `a`'s piece ends with.
            let f = ha[ha.len() - 1][3] / hb[0][3];
            let hb: Vec<[f64; 4]> = hb.into_iter().map(|h| h.map(|c| c * f)).collect();
            let shift = hi - lo;
            // Joined with the end knot of `a`'s piece of multiplicity `degree` (a C0 join at the closing point).
            let mut k = ka;
            k.pop();
            k.extend(kb.iter().skip(degree + 1).map(|x| x + shift));
            let mut h = ha;
            h.extend(hb.into_iter().skip(1));
            (k, h)
        } else {
            return Err(Error::Unsupported {
                entity: "B_SPLINE_CURVE_WITH_KNOTS edge running backwards along an open curve"
                    .into(),
                id,
            });
        };
        let pts: Vec<Point3> = hom
            .iter()
            .map(|h| Point3 {
                x: Length::new(h[0] / h[3]),
                y: Length::new(h[1] / h[3]),
                z: Length::new(h[2] / h[3]),
            })
            .collect();
        let ws = weights.map(|_| hom.iter().map(|h| Ratio::new(h[3])).collect());
        Curve3D::new(degree, ks.into_iter().map(Param::new).collect(), pts, ws).map_err(|e| {
            Error::BadParameter {
                id,
                entity: "B_SPLINE_CURVE_WITH_KNOTS",
                detail: e.to_string(),
            }
        })
    }

    /// Whether `id` is a `B_SPLINE_SURFACE_WITH_KNOTS` (simple or complex), read by [`Geometry::bspline_surface`].
    pub(crate) fn is_bspline_surface(&self, id: u64) -> bool {
        self.by_id.get(&id).is_some_and(|i| {
            i.parts
                .iter()
                .any(|p| p.name == "B_SPLINE_SURFACE_WITH_KNOTS")
        })
    }

    /// The `B_SPLINE_SURFACE_WITH_KNOTS` `id` (simple, or a complex instance with the `B_SPLINE_SURFACE` and
    /// `B_SPLINE_SURFACE_WITH_KNOTS` parts) as a `Surface` in mm, knots expanded from their multiplicities;
    /// the control net is indexed `[u][v]` as STEP lists it. A `RATIONAL_B_SPLINE_SURFACE` part supplies the
    /// weights. A malformed list or weight is [`Error::BadParameter`].
    pub fn bspline_surface(&self, id: u64) -> Result<Surface, Error> {
        const E: &str = "B_SPLINE_SURFACE_WITH_KNOTS";
        let base = self.part(id, E, "B_SPLINE_SURFACE", 0)?;
        let knotted = self.part(id, E, E, 7)?;
        let bad = |detail: String| Error::BadParameter {
            id,
            entity: E,
            detail,
        };
        let (du, dv) = (
            Self::degree(id, E, base.get(1))?,
            Self::degree(id, E, base.get(2))?,
        );
        let Some(P::List(rows)) = base.get(3) else {
            return Err(bad("control points are not a list".into()));
        };
        let net = rows
            .iter()
            .map(|r| self.point_list(id, E, Some(r)))
            .collect::<Result<Vec<_>, _>>()?;
        let ku = Self::knots(id, E, knotted.get(8), knotted.get(10))?;
        let kv = Self::knots(id, E, knotted.get(9), knotted.get(11))?;
        let weights = match self.optional_part(id, "RATIONAL_B_SPLINE_SURFACE") {
            Some(r) => Some(Self::weight_net(id, E, r.first(), &net)?),
            None => None,
        };
        Surface::new(du, dv, ku, kv, net, weights).map_err(|e| bad(e.to_string()))
    }

    /// The part of instance `id` named `name`, for a reader of entity `entity`. A simple instance has one
    /// part carrying every parameter of its entity, whatever `name` is the reader asks for; a complex
    /// instance has no name parameter in its parts, so each part's parameters start `skip` places later in
    /// the simple entity's numbering (see [`Fields::get`]). A missing instance is [`Error::Dangling`]; a simple instance of another kind is [`Error::Unsupported`]; a complex instance without the part is [`Error::BadParameter`].
    fn part(
        &self,
        id: u64,
        entity: &'static str,
        name: &str,
        skip: usize,
    ) -> Result<Fields<'a>, Error> {
        let inst = self.by_id.get(&id).ok_or(Error::Dangling {
            id,
            expected: entity,
        })?;
        match inst.parts.as_slice() {
            [one] if one.name == entity => Ok(Fields {
                params: &one.params,
                shift: 0,
            }),
            [other] => Err(Error::Unsupported {
                entity: other.name.clone(),
                id,
            }),
            many => many
                .iter()
                .find(|p| p.name == name)
                .map(|p| Fields {
                    params: &p.params,
                    shift: skip + 1,
                })
                .ok_or_else(|| Error::BadParameter {
                    id,
                    entity,
                    detail: format!("complex instance has no {name} part"),
                }),
        }
    }

    /// The parameters of the complex-instance part `name` of `id`, if it has one.
    fn optional_part(&self, id: u64, name: &str) -> Option<&'a [P]> {
        let inst = self.by_id.get(&id)?;
        let p = inst.parts.iter().find(|p| p.name == name)?;
        Some(&p.params)
    }

    /// One weight per control point of a curve; a count different from `n` or a weight <= 0 is
    /// [`Error::BadParameter`], before the constructor sees it.
    fn weight_list(
        id: u64,
        entity: &'static str,
        p: Option<&P>,
        n: usize,
    ) -> Result<Vec<Ratio>, Error> {
        let bad = |detail: String| Error::BadParameter { id, entity, detail };
        let Some(P::List(items)) = p else {
            return Err(bad("weights are not a list".into()));
        };
        if items.len() != n {
            return Err(bad(format!("{} weights for {n} points", items.len())));
        }
        items
            .iter()
            .map(|q| match q {
                P::Real(x) if *x > 0.0 => Ok(Ratio::new(*x)),
                P::Int(i) if *i > 0 => Ok(Ratio::new(*i as f64)),
                _ => Err(bad("weight is not a positive number".into())),
            })
            .collect()
    }

    /// The weight net of a surface, the shape of the control `net`.
    fn weight_net(
        id: u64,
        entity: &'static str,
        p: Option<&P>,
        net: &[Vec<Point3>],
    ) -> Result<Vec<Vec<Ratio>>, Error> {
        let Some(P::List(rows)) = p else {
            return Err(Error::BadParameter {
                id,
                entity,
                detail: "weights are not a list".into(),
            });
        };
        if rows.len() != net.len() {
            return Err(Error::BadParameter {
                id,
                entity,
                detail: format!("{} weight rows for {} point rows", rows.len(), net.len()),
            });
        }
        rows.iter()
            .zip(net)
            .map(|(r, n)| Self::weight_list(id, entity, Some(r), n.len()))
            .collect()
    }

    fn degree(id: u64, entity: &'static str, p: Option<&P>) -> Result<usize, Error> {
        match p {
            Some(P::Int(d)) if *d >= 1 => Ok(*d as usize),
            _ => Err(Error::BadParameter {
                id,
                entity,
                detail: "degree is not a positive integer".into(),
            }),
        }
    }

    /// A list of `CARTESIAN_POINT` references as points in mm.
    fn point_list(
        &self,
        id: u64,
        entity: &'static str,
        p: Option<&P>,
    ) -> Result<Vec<Point3>, Error> {
        let Some(P::List(items)) = p else {
            return Err(Error::BadParameter {
                id,
                entity,
                detail: "control points are not a list".into(),
            });
        };
        items
            .iter()
            .map(|q| match q {
                P::Ref(r) => self.point(*r),
                _ => Err(Error::BadParameter {
                    id,
                    entity,
                    detail: "control point is not a reference".into(),
                }),
            })
            .collect()
    }

    /// The knot vector with each value repeated by its multiplicity.
    fn knots(
        id: u64,
        entity: &'static str,
        mults: Option<&P>,
        values: Option<&P>,
    ) -> Result<Vec<Param>, Error> {
        let bad = |detail: &str| Error::BadParameter {
            id,
            entity,
            detail: detail.into(),
        };
        let (Some(P::List(ms)), Some(P::List(vs))) = (mults, values) else {
            return Err(bad("knots or multiplicities are not lists"));
        };
        if ms.len() != vs.len() {
            return Err(bad("knots and multiplicities differ in length"));
        }
        let mut out = Vec::new();
        for (m, v) in ms.iter().zip(vs) {
            let P::Int(m) = m else {
                return Err(bad("multiplicity is not an integer"));
            };
            let v = match v {
                P::Real(x) => *x,
                P::Int(i) => *i as f64,
                _ => return Err(bad("knot is not a number")),
            };
            let m = usize::try_from(*m).map_err(|_| bad("negative multiplicity"))?;
            out.extend(std::iter::repeat_n(Param::new(v), m));
        }
        Ok(out)
    }

    /// The `CONICAL_SURFACE` `id` as an analytic cone over `angle` and `height` (axial, mm from the
    /// placement): radius at the placement and `semi_angle` (radians) from the instance. A radius of 0
    /// (or within `COINCIDENT`), or a `height` reaching the apex row, gives the apex cone, whose `v` is the height
    /// above the apex. A negative radius or a `semi_angle` [`Surface::cone`] refuses is [`Error::BadParameter`].
    pub fn cone(
        &self,
        id: u64,
        angle: (Param, Param),
        height: (Length, Length),
    ) -> Result<Surface, Error> {
        const E: &str = "CONICAL_SURFACE";
        let (_, ps) = self.get(id, E)?;
        let frame = self.frame(Self::reference(id, E, ps, 1)?)?;
        let radius = self.cone_radius(id, ps.get(2))?;
        let half = self.semi_angle(id, ps.get(3))?;
        cone_surface(&frame, radius, half, angle, height).map_err(|e| Error::BadParameter {
            id,
            entity: E,
            detail: e.to_string(),
        })
    }

    /// The `semi_angle` parameter of a `CONICAL_SURFACE` (`REAL` or `INTEGER`) in radians, by the file's angle unit.
    fn semi_angle(&self, id: u64, p: Option<&P>) -> Result<Param, Error> {
        match p {
            Some(P::Real(a)) => Ok(Param::new(*a * self.angle)),
            Some(P::Int(a)) => Ok(Param::new(*a as f64 * self.angle)),
            _ => Err(Error::BadParameter {
                id,
                entity: "CONICAL_SURFACE",
                detail: "semi_angle is not a number".into(),
            }),
        }
    }

    /// A positive radius parameter (`REAL` or `INTEGER`) in mm; anything else is [`Error::BadParameter`].
    fn radius(&self, id: u64, entity: &'static str, p: Option<&P>) -> Result<Length, Error> {
        match p {
            Some(P::Real(r)) if *r > 0.0 => Ok(Length::new(*r * self.scale)),
            Some(P::Int(r)) if *r > 0 => Ok(Length::new(*r as f64 * self.scale)),
            _ => Err(Error::BadParameter {
                id,
                entity,
                detail: "radius is not a positive number".into(),
            }),
        }
    }

    /// The radius of a `CONICAL_SURFACE` at its placement in mm: positive, or 0 for a cone placed at its apex. A
    /// radius within `COINCIDENT` of 0 (STC 7's -2.9e-11 mm) is read as 0 (spec E3-06, "The apex cone"); any
    /// other non-positive radius is [`Error::BadParameter`].
    fn cone_radius(&self, id: u64, p: Option<&P>) -> Result<Length, Error> {
        let r = match p {
            Some(P::Real(r)) => *r * self.scale,
            Some(P::Int(r)) => *r as f64 * self.scale,
            _ => f64::NAN,
        };
        if r > COINCIDENT.length().value() {
            Ok(Length::new(r))
        } else if r.abs() <= COINCIDENT.length().value() {
            Ok(Length::new(0.0))
        } else {
            Err(Error::BadParameter {
                id,
                entity: "CONICAL_SURFACE",
                detail: "radius is not a positive number".into(),
            })
        }
    }

    /// The analytic surface `id` (`PLANE`, `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE`, `SPHERICAL_SURFACE` or `TOROIDAL_SURFACE`) with its frame in
    /// mm; any other entity is [`Error::Unsupported`], a non-positive radius [`Error::BadParameter`], except a cone's radius within `COINCIDENT` of 0 (a cone at its apex); a torus whose major
    /// radius is not above its minor is [`Error::Unsupported`].
    pub(crate) fn quadric(&self, id: u64) -> Result<Quadric, Error> {
        let inst = self.by_id.get(&id).ok_or(Error::Dangling {
            id,
            expected: "surface",
        })?;
        let name = inst.parts.first().map_or("", |p| p.name.as_str());
        let kind: &'static str = match name {
            "PLANE" => "PLANE",
            "CYLINDRICAL_SURFACE" => "CYLINDRICAL_SURFACE",
            "CONICAL_SURFACE" => "CONICAL_SURFACE",
            "SPHERICAL_SURFACE" => "SPHERICAL_SURFACE",
            "TOROIDAL_SURFACE" => "TOROIDAL_SURFACE",
            _ => {
                return Err(Error::Unsupported {
                    entity: name.to_string(),
                    id,
                });
            }
        };
        let (_, ps) = self.get(id, kind)?;
        let frame = self.frame(Self::reference(id, kind, ps, 1)?)?;
        let radius = || self.radius(id, kind, ps.get(2));
        let shape = match kind {
            "PLANE" => Shape::Plane,
            "CYLINDRICAL_SURFACE" => Shape::Cylinder(radius()?),
            "CONICAL_SURFACE" => Shape::Cone(
                self.cone_radius(id, ps.get(2))?,
                self.semi_angle(id, ps.get(3))?,
            ),
            "TOROIDAL_SURFACE" => {
                let (major, minor) = (radius()?, self.radius(id, kind, ps.get(3))?);
                // Spec E3-06: a self-intersecting torus (major <= minor) is not read.
                if major.value() <= minor.value() {
                    return Err(Error::Unsupported {
                        entity: kind.to_string(),
                        id,
                    });
                }
                Shape::Torus(major, minor)
            }
            _ => Shape::Sphere(radius()?),
        };
        Ok(Quadric::new(shape, frame))
    }
}

/// `start + sweep`, but never more than one turn past `start` after rounding (`rumi-nurbs` refuses an arc
/// whose computed sweep exceeds 2 pi).
pub(crate) fn full_turn_floor(start: f64, sweep: f64) -> f64 {
    let end = start + sweep;
    if end - start > TAU {
        end.next_down()
    } else {
        end
    }
}

/// An analytic cone over `angle` and `height` (mm above the placement). A cone placed at its apex (radius 0) is
/// an apex [`Surface::cone`], the end of `height` within `COINCIDENT` of the apex (radius there at most `COINCIDENT`)
/// taken as the apex row exactly; a positive radius whose `height` reaches the apex row `h = -r / tan(half)` is
/// the same analytic cone reframed at the apex, so its `v` is the height above the apex; anything else is
/// a plain [`Surface::cone`].
fn cone_surface(
    frame: &Frame,
    radius: Length,
    half: Param,
    angle: (Param, Param),
    height: (Length, Length),
) -> Result<Surface, rumi_nurbs::Error> {
    let tan = half.value().tan();
    let reaches = |h: f64, apex: f64| ((h - apex) * tan).abs() <= COINCIDENT.length().value();
    let apex = if radius.value() == 0.0 {
        0.0
    } else if tan.is_finite() && tan != 0.0 {
        -radius.value() / tan
    } else {
        return Surface::cone(frame, radius, half, angle, height);
    };
    let (lo, hi) = (height.0.value(), height.1.value());
    let snapped = if reaches(lo, apex) {
        (apex, hi)
    } else if reaches(hi, apex) {
        (lo, apex)
    } else {
        // A radius-0 cone short of its apex, or a positive radius that does not reach it.
        return Surface::cone(frame, radius, half, angle, height);
    };
    let at = frame_along_axis(frame, apex);
    // The apex end is exactly 0, which `Surface::cone` tests for.
    let rel = |h: f64| Length::new(if h == apex { 0.0 } else { h - apex });
    Surface::cone(
        &at,
        Length::new(0.0),
        half,
        angle,
        (rel(snapped.0), rel(snapped.1)),
    )
}

/// `frame` with its origin moved `h` mm along its own Z axis.
pub(crate) fn frame_along_axis(frame: &Frame, h: f64) -> Frame {
    let (z, o) = (frame.z_axis, frame.origin);
    Frame {
        origin: Point3 {
            x: Length::new(o.x.value() + h * z.x.value()),
            y: Length::new(o.y.value() + h * z.y.value()),
            z: Length::new(o.z.value() + h * z.z.value()),
        },
        ..*frame
    }
}

/// What kind of analytic surface a [`Quadric`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Shape {
    Plane,
    Cylinder(Length),
    /// Radius at the placement and semi-angle (radians).
    Cone(Length, Param),
    Sphere(Length),
    /// Major and minor radius.
    Torus(Length, Length),
}

/// An analytic surface and its frame in mm.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quadric {
    pub shape: Shape,
    pub frame: Frame,
    /// A torus's tube angle is read into `(tube_cut - 2 pi, tube_cut]`; the default is pi.
    pub tube_cut: f64,
    o: V,
    axes: [V; 3],
}

impl Quadric {
    pub(crate) fn new(shape: Shape, frame: Frame) -> Self {
        let v = |a: Vector3| [a.x.value(), a.y.value(), a.z.value()];
        let (x, z) = (v(frame.x_axis), v(frame.z_axis));
        let o = [
            frame.origin.x.value(),
            frame.origin.y.value(),
            frame.origin.z.value(),
        ];
        Self {
            shape,
            frame,
            tube_cut: PI,
            o,
            axes: [x, cross(z, x), z],
        }
    }

    fn local(&self, p: Point3) -> V {
        let d = [
            p.x.value() - self.o[0],
            p.y.value() - self.o[1],
            p.z.value() - self.o[2],
        ];
        self.axes.map(|a| dot(d, a))
    }

    /// The angle of `p` about the frame's Z axis from its X axis, in `[0, 2 pi)`.
    pub(crate) fn angle(&self, p: Point3) -> f64 {
        let l = self.local(p);
        l[1].atan2(l[0]).rem_euclid(TAU)
    }

    /// The angle of `p` about the frame's Z axis in `[0, 2 pi)`, from local coordinates divided by `rx` and
    /// `ry` (an ellipse's eccentric angle).
    fn angle_scaled(&self, p: Point3, rx: f64, ry: f64) -> f64 {
        let l = self.local(p);
        (l[1] / ry).atan2(l[0] / rx).rem_euclid(TAU)
    }

    /// A cone with its placement moved along its axis to the apex row `h = -r / tan(half)`, so its radius is 0
    /// there and a height is the height above the apex; any other shape, or a cone already at its apex, as it is.
    pub(crate) fn at_apex(&self) -> Self {
        let Shape::Cone(r, half) = self.shape else {
            return *self;
        };
        let tan = half.value().tan();
        if r.value() == 0.0 || !tan.is_finite() || tan == 0.0 {
            return *self;
        }
        let frame = frame_along_axis(&self.frame, -r.value() / tan);
        Self {
            tube_cut: self.tube_cut,
            ..Self::new(Shape::Cone(Length::new(0.0), half), frame)
        }
    }

    /// The frame's Y axis (Z x X), a unit vector.
    pub(crate) fn y_axis(&self) -> V {
        self.axes[1]
    }

    /// Distance of `p` from the frame's Z axis, in mm.
    pub(crate) fn lateral(&self, p: Point3) -> f64 {
        let l = self.local(p);
        l[0].hypot(l[1])
    }

    /// The surface parameters `(u, v)` of `p` as the patches below take them: a plane's mm along X and Y; a
    /// cylinder's or cone's angle in `[0, 2 pi)` and height in mm; a sphere's longitude in `[0, 2 pi)` and latitude; a torus's angle in `[0, 2 pi)` and tube angle in
    /// `(tube_cut - 2 pi, tube_cut]`.
    pub(crate) fn coords(&self, p: Point3) -> [f64; 2] {
        let l = self.local(p);
        match self.shape {
            Shape::Plane => [l[0], l[1]],
            Shape::Cylinder(_) | Shape::Cone(..) => [self.angle(p), l[2]],
            Shape::Sphere(_) => [self.angle(p), l[2].atan2(l[0].hypot(l[1]))],
            Shape::Torus(major, _) => {
                let tube = l[2].atan2(l[0].hypot(l[1]) - major.value());
                [
                    self.angle(p),
                    self.tube_cut - (self.tube_cut - tube).rem_euclid(TAU),
                ]
            }
        }
    }

    /// Mm of surface per unit of `v` (a cylinder's and a plane's `v` is already mm; a sphere's and a torus's is radians).
    pub(crate) fn v_scale(&self) -> f64 {
        match self.shape {
            Shape::Sphere(r) | Shape::Torus(_, r) => r.value(),
            _ => 1.0,
        }
    }

    /// An analytic cylinder, cone, sphere or torus over the full turn `u.0 ..= u.1` and
    /// `v` (height range in mm, or latitude range in radians). A plane is not built here
    /// ([`Geometry::face_plane`]); `surface` is the STEP surface instance, named in the error for a plane.
    pub(crate) fn patch(
        &self,
        surface: u64,
        u: (f64, f64),
        v: (f64, f64),
    ) -> Result<Surface, Error> {
        let (u, lo_hi) = ((Param::new(u.0), Param::new(u.1)), v);
        Ok(match self.shape {
            Shape::Cylinder(r) => Surface::cylinder(
                &self.frame,
                r,
                u,
                (Length::new(lo_hi.0), Length::new(lo_hi.1)),
            )?,
            // A cone reaching its apex is placed at it first ([`Quadric::at_apex`]), so its `v` stays the height.
            Shape::Cone(r, half) if r.value() == 0.0 => cone_surface(
                &self.frame,
                r,
                half,
                u,
                (Length::new(lo_hi.0), Length::new(lo_hi.1)),
            )?,
            Shape::Cone(r, half) => Surface::cone(
                &self.frame,
                r,
                half,
                u,
                (Length::new(lo_hi.0), Length::new(lo_hi.1)),
            )?,
            Shape::Sphere(r) => Surface::sphere(
                &self.frame,
                r,
                u,
                (
                    Param::new(lo_hi.0.max(-FRAC_PI_2)),
                    Param::new(lo_hi.1.min(FRAC_PI_2)),
                ),
            )?,
            Shape::Torus(major, minor) => Surface::torus(
                &self.frame,
                major,
                minor,
                u,
                (Param::new(lo_hi.0), Param::new(lo_hi.1)),
            )?,
            Shape::Plane => {
                return Err(Error::Unsupported {
                    entity: "PLANE".into(),
                    id: surface,
                });
            }
        })
    }
}

/// The parameter of a point `p` a little off the closing point of the closed curve `c`, when `project_onto` has
/// clamped it to an end of the domain (a tie between the two ends): the first-order parameter on the side of the
/// closing point `p` lies on, read from the tangent at the start (a point after it) or at the end (a point before
/// it). `None` when the tangents disagree on the side (a corner), leaving the projection as it is.
fn off_closing_point(c: &Curve3D, p: Point3) -> Option<f64> {
    let (d0, d1) = c.domain();
    let offset = |t: Param| -> Option<f64> {
        let d = c.derivatives(t, 1).ok()?;
        let r = [
            p.x.value() - d[0].x.value(),
            p.y.value() - d[0].y.value(),
            p.z.value() - d[0].z.value(),
        ];
        let v = [d[1].x.value(), d[1].y.value(), d[1].z.value()];
        let vv = dot(v, v);
        (vv > 0.0).then(|| dot(r, v) / vv)
    };
    let (s0, s1) = (offset(d0)?, offset(d1)?);
    if s0 > 0.0 && s1 >= 0.0 {
        Some(d0.value() + s0)
    } else if s1 < 0.0 && s0 <= 0.0 {
        Some(d1.value() + s1)
    } else {
        None
    }
}

/// The parameter of the point of `c` nearest `p`: the best of a dense sample on every span, polished by
/// Newton steps on `(C(t) - p) . C'(t) = 0` within the span.
fn project_onto(c: &Curve3D, p: Point3) -> f64 {
    const SAMPLES: usize = 64;
    const STEPS: usize = 30;
    let spans = c.spans();
    let mut best = (f64::INFINITY, spans[0].value());
    for w in spans.windows(2) {
        let (lo, hi) = (w[0].value(), w[1].value());
        for i in 0..=SAMPLES {
            let t = lo + (hi - lo) * i as f64 / SAMPLES as f64;
            if let Ok(q) = c.evaluate(Param::new(t)) {
                let d = dist(q, p);
                if d < best.0 {
                    best = (d, t);
                }
            }
        }
    }
    let (lo, hi) = (spans[0].value(), spans[spans.len() - 1].value());
    let mut t = best.1;
    for _ in 0..STEPS {
        let Ok(d) = c.derivatives(Param::new(t), 2) else {
            break;
        };
        let r = [
            d[0].x.value() - p.x.value(),
            d[0].y.value() - p.y.value(),
            d[0].z.value() - p.z.value(),
        ];
        let v = [d[1].x.value(), d[1].y.value(), d[1].z.value()];
        let acc = [d[2].x.value(), d[2].y.value(), d[2].z.value()];
        let (f, df) = (dot(r, v), dot(v, v) + dot(r, acc));
        if df.abs() < rumi_core::tolerance::BASIS_ZERO.param().value() {
            break;
        }
        let next = (t - f / df).clamp(lo, hi);
        if (next - t).abs()
            < rumi_core::tolerance::KNOT_ROUND_OFF.param().value() * hi.abs().max(1.0)
        {
            t = next;
            break;
        }
        t = next;
    }
    // A Newton step that left the sampled basin is no better than the sample.
    match c.evaluate(Param::new(t)) {
        Ok(q) if dist(q, p) <= best.0 => t,
        _ => best.1,
    }
}

/// The part of the clamped curve `(ks, hom)` between parameters `ta < tb` of its domain `(lo, hi)`, by knot
/// insertion, keeping its degree; an end at the domain's end is left as it is.
fn cut(
    mut ks: Vec<f64>,
    mut hom: Vec<[f64; 4]>,
    degree: usize,
    ta: f64,
    tb: f64,
    (lo, hi): (f64, f64),
) -> (Vec<f64>, Vec<[f64; 4]>) {
    if ta > lo {
        insert_to(&mut ks, &mut hom, degree, ta);
        let m = ks.iter().position(|k| *k == ta).unwrap_or(0);
        ks.drain(..m);
        hom.drain(..m);
    }
    if tb < hi {
        insert_to(&mut ks, &mut hom, degree, tb);
        let m = ks.iter().position(|k| *k == tb).unwrap_or(0);
        ks.truncate(m + degree + 1);
        hom.truncate(m);
    }
    (ks, hom)
}

/// Insert the knot `u` into the homogeneous curve (`ks`, `hom`) of `degree` until its multiplicity is
/// `degree + 1` (Piegl and Tiller, A5.1, repeated), so the curve splits there.
fn insert_to(ks: &mut Vec<f64>, hom: &mut Vec<[f64; 4]>, degree: usize, u: f64) {
    let have = ks.iter().filter(|k| **k == u).count();
    for _ in have..=degree {
        let n = hom.len() - 1;
        let s = ks.iter().filter(|k| **k == u).count();
        // The span k with ks[k] <= u < ks[k + 1], p <= k <= n.
        let k = (degree..=n).rev().find(|&k| ks[k] <= u).unwrap_or(degree);
        let mut q = Vec::with_capacity(hom.len() + 1);
        for i in 0..=hom.len() {
            if i + degree <= k {
                q.push(hom[i]);
            } else if i > k - s {
                q.push(hom[i - 1]);
            } else {
                let al = (u - ks[i]) / (ks[i + degree] - ks[i]);
                let (x, y) = (hom[i], hom[i - 1]);
                q.push([0, 1, 2, 3].map(|c| al * x[c] + (1.0 - al) * y[c]));
            }
        }
        *hom = q;
        ks.insert(k + 1, u);
    }
}

pub(crate) fn dist(a: Point3, b: Point3) -> f64 {
    let d = [
        a.x.value() - b.x.value(),
        a.y.value() - b.y.value(),
        a.z.value() - b.z.value(),
    ];
    dot(d, d).sqrt()
}

/// Scale of an `SI_UNIT`'s parameters `(prefix, name)`: mm per unit for a metre (milli, centi, kilo or no
/// prefix), radians per unit for a radian with no prefix.
fn si_scale(params: &[P], angle: bool) -> Result<f64, Error> {
    match (params, angle) {
        ([prefix, P::Enum(unit)], false) if unit == "METRE" => match prefix {
            P::Enum(p) if p == "MILLI" => Ok(1.0),
            P::Enum(p) if p == "CENTI" => Ok(10.0),
            P::Enum(p) if p == "KILO" => Ok(1.0e6),
            P::Null => Ok(1000.0),
            _ => Err(Geometry::units_err(
                "length prefix is not milli, centi, kilo or none",
            )),
        },
        ([P::Null, P::Enum(unit)], true) if unit == "RADIAN" => Ok(1.0),
        (_, false) => Err(Geometry::units_err("length unit is not a metre")),
        (_, true) => Err(Geometry::units_err("angle unit is not a radian")),
    }
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V) -> Option<V> {
    let n = dot(a, a).sqrt();
    (n.is_finite() && n > 0.0).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

/// A unit vector perpendicular to the unit vector `z`: the cross product with the axis `z` is least
/// aligned with.
fn perpendicular(z: V) -> V {
    let axis = if z[0].abs() <= z[1].abs() && z[0].abs() <= z[2].abs() {
        [1.0, 0.0, 0.0]
    } else if z[1].abs() <= z[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    unit(cross(z, axis)).unwrap_or([1.0, 0.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part21::parse;

    fn file(data: &str) -> File {
        let text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('t','',(''),(''),'','','');\n\
             FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n\
             #1=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));\n{data}\nENDSEC;\nEND-ISO-10303-21;\n"
        );
        parse(text.as_bytes()).unwrap()
    }

    /// oracle: closed-form a unit z (1, 2, 2) / 3 scaled by h = 6 mm is (2, 4, 4) mm.
    #[test]
    fn frame_along_axis_moves_the_origin_along_a_tilted_z() {
        let len = |a: f64| Length::new(a);
        let vec = |a: [f64; 3]| Vector3 {
            x: len(a[0]),
            y: len(a[1]),
            z: len(a[2]),
        };
        let frame = Frame {
            origin: Point3 {
                x: len(1.0),
                y: len(-1.0),
                z: len(0.5),
            },
            x_axis: vec([2.0 / 3.0, 1.0 / 3.0, -2.0 / 3.0]),
            z_axis: vec([1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0]),
        };
        let moved = frame_along_axis(&frame, 6.0);
        let tol = COINCIDENT.length().value();
        for (got, want) in [
            (moved.origin.x.value(), 3.0),
            (moved.origin.y.value(), 3.0),
            (moved.origin.z.value(), 4.5),
        ] {
            assert!((got - want).abs() <= tol, "{got} vs {want}");
        }
        assert_eq!(moved.x_axis, frame.x_axis);
        assert_eq!(moved.z_axis, frame.z_axis);
    }

    /// A fixture's text from `fixtures/step`.
    fn fixture(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(name);
        std::fs::read_to_string(path).unwrap()
    }

    /// `text` read to the extent of its one solid: (min, max) over the vertices, in mm.
    fn read_extent(text: &str) -> Result<([f64; 3], [f64; 3]), Error> {
        let m = crate::read(
            text.as_bytes(),
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )?;
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for v in m.solids[0].brep.vertices() {
            let p = [v.point.x.value(), v.point.y.value(), v.point.z.value()];
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        Ok((lo, hi))
    }

    const BAR_MM: &str = "#346 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );";

    /// bar.step with its length unit #346 replaced by a conversion-based unit of `factor` `prefix`-metres.
    fn bar_with_conversion(factor: &str, prefix: &str) -> String {
        let unit = format!(
            "#346 = ( CONVERSION_BASED_UNIT('UNIT',#9001) LENGTH_UNIT() NAMED_UNIT(#9002) );\n\
             #9001 = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE({factor}),#9003);\n\
             #9002 = DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);\n\
             #9003 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT({prefix},.METRE.) );"
        );
        let bar = fixture("bar.step");
        assert!(bar.contains(BAR_MM));
        bar.replace(BAR_MM, &unit)
    }

    fn assert_extent(got: ([f64; 3], [f64; 3]), hi: [f64; 3]) {
        let tol = rumi_core::tolerance::ORACLE_BBOX.length().value();
        for (k, want) in hi.iter().enumerate() {
            assert!(got.0[k].abs() <= tol, "{got:?}");
            assert!((got.1[k] - want).abs() <= tol, "{got:?}");
        }
    }

    // oracle: fixture bar.step is 10 x 10 x 100 mm (bar.oracle.json); an inch is 25.4 mm (spec E3-06,
    // "Units and placements"), so the same coordinates in inches span 254 x 254 x 2540 mm.
    #[test]
    fn inch_bar_is_scaled() {
        let got = read_extent(&bar_with_conversion("25.4", ".MILLI.")).unwrap();
        assert_extent(got, [254.0, 254.0, 2540.0]);
    }

    // oracle: spec E3-06, "Units and placements": 2.54 of .CENTI. is 25.4 mm, and a context no solid
    // representation uses (here a first-in-file one in micrometres, which alone would be refused) is ignored.
    #[test]
    fn centimetre_inch_beside_unused_mm_context_reads() {
        let unused = "#9101 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNIT_ASSIGNED_CONTEXT((#9102)) \
                      REPRESENTATION_CONTEXT('unused','3D') );\n\
                      #9102 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MICRO.,.METRE.) );\n";
        let text = bar_with_conversion("2.54", ".CENTI.").replacen(
            "DATA;\n",
            &format!("DATA;\n{unused}"),
            1,
        );
        assert!(text.contains("#9101"));
        let got = read_extent(&text).unwrap();
        assert_extent(got, [254.0, 254.0, 2540.0]);
    }

    // oracle: spec E3-06, "Units and placements": 1.0 of a millimetre is a millimetre, so bar.step reads as
    // 10 x 10 x 100 mm.
    #[test]
    fn factor_one_millimetre_reads() {
        let got = read_extent(&bar_with_conversion("1.0", ".MILLI.")).unwrap();
        assert_extent(got, [10.0, 10.0, 100.0]);
    }

    // oracle: spec ISO 10303-42 `conical_surface` (radius grows by tan(semi_angle) per mm) and spec E3-06
    // "Units and placements": a semi_angle of 45 in a degree unit (pi / 180 radians) is 45 degrees, so the
    // radius at height 3 over a base radius of 2 is 5.
    #[test]
    fn degree_cone_reads_in_radians() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=CONICAL_SURFACE('',#3,2.,45.);\n\
             #5=(CONVERSION_BASED_UNIT('DEGREE',#6) NAMED_UNIT(#7) PLANE_ANGLE_UNIT());\n\
             #6=PLANE_ANGLE_MEASURE_WITH_UNIT(PLANE_ANGLE_MEASURE(0.017453292519943295),#8);\n\
             #7=DIMENSIONAL_EXPONENTS(0.,0.,0.,0.,0.,0.,0.);\n\
             #8=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));",
        );
        let g = Geometry::new(&f).unwrap();
        let s = g
            .cone(
                4,
                (Param::new(0.0), Param::new(TAU)),
                (Length::new(0.0), Length::new(3.0)),
            )
            .unwrap();
        let p = s.evaluate(Param::new(0.0), Param::new(3.0)).unwrap();
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            (p.x.value().hypot(p.y.value()) - 5.0).abs() < tol && (p.z.value() - 3.0).abs() < tol,
            "{p:?}"
        );
    }

    // oracle: spec E3-06, "Units and placements": solid-holding contexts that declare different length
    // scales are `Units`. two_slab.step holds a solid in each of two contexts; the second's unit is made
    // centimetres.
    #[test]
    fn mixed_length_units_are_refused() {
        let slab = fixture("two_slab.step");
        let mm = "#368 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );";
        assert!(slab.contains(mm));
        let text = slab.replace(
            mm,
            "#368 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.CENTI.,.METRE.) );",
        );
        let e = crate::read(
            text.as_bytes(),
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )
        .unwrap_err();
        assert!(matches!(e, Error::Units { .. }), "{e:?}");
    }

    // oracle: by construction, context_units' refusal names both contexts (#1519)
    #[test]
    fn context_units_mixed_detail() {
        let slab = fixture("two_slab.step");
        let mm = "#368 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );";
        let text = slab.replace(
            mm,
            "#368 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.CENTI.,.METRE.) );",
        );
        let e = crate::read(
            text.as_bytes(),
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )
        .unwrap_err();
        let Error::Units { detail } = e else {
            panic!("{e:?}")
        };
        assert_eq!(
            detail,
            "solid-holding contexts #367 and #716 declare different units"
        );
    }

    // oracle: closed-form. A context listing a PLANE_ANGLE_MEASURE uncertainty before a LENGTH_MEASURE one
    // gives the length one, 0.01 mm (the context's unit is millimetres, scale 1).
    #[test]
    fn context_uncertainty_skips_a_non_length_measure() {
        let f = file(
            "#2=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));\n\
             #3=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));\n\
             #4=UNCERTAINTY_MEASURE_WITH_UNIT(PLANE_ANGLE_MEASURE(0.5),#3,'a','');\n\
             #5=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.01),#2,'d','');\n\
             #6=(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#4,#5)) \
             GLOBAL_UNIT_ASSIGNED_CONTEXT((#2,#3)) REPRESENTATION_CONTEXT('c','3D'));",
        );
        let u = Geometry::indexed(&f).context_uncertainty(6).unwrap();
        assert_eq!(u, 0.01);
    }

    // oracle: by construction, si_scale's three refusal arms (#1513)
    #[test]
    fn si_scale_errors_are_units() {
        let detail = |params: &[P], angle: bool| match si_scale(params, angle).unwrap_err() {
            Error::Units { detail } => detail,
            e => panic!("{e:?}"),
        };
        let en = |s: &str| P::Enum(s.into());
        assert_eq!(
            detail(&[en("MEGA"), en("METRE")], false),
            "length prefix is not milli, centi, kilo or none"
        );
        assert_eq!(
            detail(&[P::Null, en("FOOT")], false),
            "length unit is not a metre"
        );
        assert_eq!(
            detail(&[P::Null, en("STERADIAN")], true),
            "angle unit is not a radian"
        );
    }

    // oracle: closed-form the 3-4-5 right triangle has hypotenuse 5.
    #[test]
    fn dist_is_euclidean() {
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        assert_eq!(dist(p(0.0, 0.0, 0.0), p(3.0, 4.0, 0.0)), 5.0);
    }

    // oracle: fixture bar.step edge #21 runs from vertex #22 (point #23) to vertex #24 (point #25); its
    // LINE #27 is bounded by those two points, not by its VECTOR #29.
    #[test]
    fn line_is_bounded_by_its_edge_vertices() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
        let f = parse(&std::fs::read(&path).unwrap()).unwrap();
        let g = Geometry::new(&f).unwrap();
        let (a, b) = (g.point(23).unwrap(), g.point(25).unwrap());
        let c = g.line(27, a, b).unwrap();
        assert_eq!(c.evaluate(Param::new(0.0)).unwrap(), a);
        assert_eq!(c.evaluate(Param::new(1.0)).unwrap(), b);
    }

    #[test]
    fn toroidal_surface_is_unsupported() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=TOROIDAL_SURFACE('',#3,10.,2.);\n#5=ADVANCED_FACE('',(),#4,.T.);",
        );
        let g = Geometry::new(&f).unwrap();
        let one = Length::new(1.0);
        let r = g.face_plane(5, (Length::new(-1.0), one), (Length::new(-1.0), one));
        assert_eq!(
            r.err(),
            Some(Error::Unsupported {
                entity: "TOROIDAL_SURFACE".into(),
                id: 4
            })
        );
    }

    // oracle: spec E3-06 torus row as amended (#1368): a torus with major radius not above its minor radius is Unsupported.
    #[test]
    fn toroidal_surface_with_major_not_above_minor_is_unsupported() {
        for radii in ["1.,1.", "0.5,1."] {
            let f = file(&format!(
                "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
                 #4=TOROIDAL_SURFACE('',#3,{radii});"
            ));
            let g = Geometry::new(&f).unwrap();
            assert_eq!(
                g.quadric(4).err(),
                Some(Error::Unsupported {
                    entity: "TOROIDAL_SURFACE".into(),
                    id: 4
                }),
                "radii {radii}"
            );
        }
    }

    // oracle: spec ISO 10303-42 toroidal_surface: P(u, v) = O + (R + r cos v)(cos u X + sin u Y) + r sin v Z,
    // on a hand-written instance (R 10, r 2, origin (1, 2, 3)); the tube angle is read into (cut - 2 pi, cut].
    #[test]
    fn toroidal_surface_reads_as_a_torus_quadric() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,2.,3.));\n#5=DIRECTION('',(0.,0.,1.));\n\
             #6=DIRECTION('',(1.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,#5,#6);\n\
             #4=TOROIDAL_SURFACE('',#3,10.,2.);",
        );
        let g = Geometry::new(&f).unwrap();
        let q = g.quadric(4).unwrap();
        assert_eq!(q.shape, Shape::Torus(Length::new(10.0), Length::new(2.0)));
        assert_eq!(q.v_scale(), 2.0);
        let at = |u: f64, v: f64| {
            let rho = 10.0 + 2.0 * v.cos();
            Point3 {
                x: Length::new(1.0 + rho * u.cos()),
                y: Length::new(2.0 + rho * u.sin()),
                z: Length::new(3.0 + 2.0 * v.sin()),
            }
        };
        let near =
            |a: f64, b: f64| (a - b).abs() < rumi_core::tolerance::KNOT_ROUND_OFF.param().value();
        for (u, v, cut, want) in [
            (1.0, 3.0, PI, 3.0),
            (1.0, -2.5, PI, -2.5),
            (1.0, 3.0, 0.0, 3.0 - TAU),
            (1.0, -2.5, 0.0, -2.5),
            (4.0, 0.5, 0.0, 0.5 - TAU),
        ] {
            let mut qc = q;
            qc.tube_cut = cut;
            let c = qc.coords(at(u, v));
            assert!(near(c[0], u) && near(c[1], want), "{c:?} for {u} {v} {cut}");
            let s = qc
                .patch(4, (u - 0.2, u + 0.2), (want - 0.2, want + 0.2))
                .unwrap();
            let e = s.evaluate(Param::new(c[0]), Param::new(c[1])).unwrap();
            let w = at(u, v);
            assert!(
                dist(e, w) < rumi_core::tolerance::COINCIDENT.length().value(),
                "{e:?} vs {w:?}"
            );
        }
        assert_eq!(q.tube_cut, PI);
    }

    #[test]
    fn plane_frame_is_right_handed() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,2.,3.));\n#3=DIRECTION('',(0.,1.,0.));\n#4=DIRECTION('',(1.,0.,0.));\n\
             #5=AXIS2_PLACEMENT_3D('',#2,#3,#4);\n#6=PLANE('',#5);\n#7=ADVANCED_FACE('',(),#6,.T.);",
        );
        let g = Geometry::new(&f).unwrap();
        let fr = g.frame(5).unwrap();
        let x = [
            fr.x_axis.x.value(),
            fr.x_axis.y.value(),
            fr.x_axis.z.value(),
        ];
        let z = [
            fr.z_axis.x.value(),
            fr.z_axis.y.value(),
            fr.z_axis.z.value(),
        ];
        assert_eq!(dot(x, z), 0.0);
        // axis +Y, ref_direction +X: Y = Z x X = (0,1,0) x (1,0,0) = (0,0,-1)
        assert_eq!(cross(z, x), [0.0, 0.0, -1.0]);

        // The patch's normal Su x Sv follows +Z of the frame (right-handed), at the origin.
        let one = Length::new(1.0);
        let s = g
            .face_plane(7, (Length::new(-1.0), one), (Length::new(-1.0), one))
            .unwrap();
        let d = s.partials(Param::new(0.0), Param::new(0.0), 1).unwrap();
        let su = [d[1].x.value(), d[1].y.value(), d[1].z.value()];
        let sv = [d[2].x.value(), d[2].y.value(), d[2].z.value()];
        assert_eq!(cross(su, sv), z);
    }

    // oracle: spec ISO 10303-21: an integer is a valid REAL literal's value, so radius `10` reads as 10 mm;
    // zero stays BadParameter.
    #[test]
    fn integer_sphere_radius_reads() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=SPHERICAL_SURFACE('',#3,10);\n#5=CYLINDRICAL_SURFACE('',#3,0);",
        );
        let g = Geometry::new(&f).unwrap();
        let q = g.quadric(4).unwrap();
        assert!(matches!(q.shape, Shape::Sphere(r) if r == Length::new(10.0)));
        assert!(matches!(
            g.quadric(5).err(),
            Some(Error::BadParameter { id: 5, .. })
        ));
    }

    #[test]
    fn plane_and_cylinder_read_analytic() {
        use rumi_nurbs::Analytic;
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=PLANE('',#3);\n#5=CYLINDRICAL_SURFACE('',#3,2.);\n#6=ADVANCED_FACE('',(),#4,.T.);",
        );
        let g = Geometry::new(&f).unwrap();
        let one = Length::new(1.0);
        let plane = g
            .face_plane(6, (Length::new(-1.0), one), (Length::new(-1.0), one))
            .unwrap();
        assert!(matches!(plane.analytic(), Some(Analytic::Plane { .. })));
        let cyl = g
            .quadric(5)
            .unwrap()
            .patch(5, (0.0, TAU), (0.0, 1.0))
            .unwrap();
        assert!(matches!(cyl.analytic(), Some(Analytic::Cylinder { .. })));
    }

    // oracle: closed-form cone and torus patches are `Analytic::Cone` and `Analytic::Torus`; an apex cone is
    // reframed at its apex, so its apex row is `v = 0` (spec ISO 10303-42 conical_surface, toroidal_surface).
    #[test]
    fn cone_and_torus_read_analytic() {
        use rumi_nurbs::Analytic;
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=CONICAL_SURFACE('',#3,2.,0.5);\n#5=CONICAL_SURFACE('',#3,0.,0.5);\n\
             #6=TOROIDAL_SURFACE('',#3,5.,1.);",
        );
        let g = Geometry::new(&f).unwrap();
        let cone = g
            .quadric(4)
            .unwrap()
            .patch(4, (0.0, TAU), (0.0, 1.0))
            .unwrap();
        assert!(matches!(cone.analytic(), Some(Analytic::Cone { .. })));
        let apex = g
            .quadric(5)
            .unwrap()
            .patch(5, (0.0, TAU), (0.0, 1.0))
            .unwrap();
        assert!(matches!(apex.analytic(), Some(Analytic::Cone { .. })));
        let torus = g
            .quadric(6)
            .unwrap()
            .patch(6, (0.0, TAU), (0.0, 1.0))
            .unwrap();
        assert!(matches!(torus.analytic(), Some(Analytic::Torus { .. })));
    }

    // oracle: closed-form sphere patch is `Analytic::Sphere`; a latitude range past the poles snaps to them, so
    // both are known rows (spec ISO 10303-42 spherical_surface).
    #[test]
    fn sphere_reads_analytic() {
        use rumi_nurbs::Analytic;
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=SPHERICAL_SURFACE('',#3,2.);",
        );
        let g = Geometry::new(&f).unwrap();
        let s = g
            .quadric(4)
            .unwrap()
            .patch(4, (0.0, TAU), (-2.0, 2.0))
            .unwrap();
        assert!(matches!(s.analytic(), Some(Analytic::Sphere { .. })));
        assert_eq!(s.poles().len(), 2);
    }

    #[test]
    fn plane_patch_names_its_surface_instance() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=PLANE('',#3);",
        );
        let g = Geometry::new(&f).unwrap();
        let q = g.quadric(4).unwrap();
        assert_eq!(
            q.patch(4, (0.0, 1.0), (0.0, 1.0)).err(),
            Some(Error::Unsupported {
                entity: "PLANE".into(),
                id: 4
            })
        );
    }

    // oracle: spec ISO 10303-42 `b_spline_surface_with_knots` (convex-hull property); fixture Cooke #231: degrees
    // (3, 1), a 66 x 2 net (column 0 is the points #4433, #4435, ... #4563), u knots 35 values of multiplicity 2
    // (domain 0 to 1), v knots (0, 1) of multiplicity 2. At v = 0 the surface is the degree-3 curve through
    // column 0, so its z lies between that column's smallest and largest control-point z.
    #[test]
    fn bspline_surface_maps_a_cooke_instance() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/Cooke Triplet Barrel Demo.step");
        let f = parse(&std::fs::read(&path).unwrap()).unwrap();
        let g = Geometry::new(&f).unwrap();
        let s = g.bspline_surface(231).unwrap();
        assert_eq!(s.degrees(), (3, 1));
        assert!(!s.is_rational());
        let ((u0, u1), (v0, v1)) = s.domains();
        assert_eq!(
            (u0.value(), u1.value(), v0.value(), v1.value()),
            (0.0, 1.0, 0.0, 1.0)
        );
        let zs: Vec<f64> = (0..66)
            .map(|k| g.point(4433 + 2 * k).unwrap().z.value())
            .collect();
        let (lo, hi) = zs
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| {
                (l.min(*z), h.max(*z))
            });
        let p = s.evaluate(Param::new(0.5), Param::new(0.0)).unwrap();
        assert!(
            lo <= p.z.value() && p.z.value() <= hi,
            "{p:?} outside {lo}..{hi}"
        );
    }

    // oracle: closed-form, a cone of half angle atan(0.5) placed at its apex (radius 0) has a radius of 2.5 mm at height 5;
    // the same cone placed at radius 2 reaches its apex 4 mm below the placement, where `v` is the height above it.
    #[test]
    fn cone_at_its_apex_is_the_apex_cone() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=CONICAL_SURFACE('',#3,0.,0.4636476090008061);\n\
             #5=CONICAL_SURFACE('',#3,2.,0.4636476090008061);",
        );
        let g = Geometry::new(&f).unwrap();
        let u = (Param::new(0.0), Param::new(TAU));
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let s = g.cone(4, u, (Length::new(0.0), Length::new(5.0))).unwrap();
        let p = s.evaluate(Param::new(0.0), Param::new(5.0)).unwrap();
        assert!((p.x.value().hypot(p.y.value()) - 2.5).abs() < tol, "{p:?}");
        let s = g.cone(5, u, (Length::new(-4.0), Length::new(6.0))).unwrap();
        let p = s.evaluate(Param::new(0.0), Param::new(10.0)).unwrap();
        assert!((p.x.value().hypot(p.y.value()) - 5.0).abs() < tol, "{p:?}");
        assert!((p.z.value() - 6.0).abs() < tol, "{p:?}");
        // A radius a micrometre below zero is not the apex.
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=CONICAL_SURFACE('',#3,-1.E-3,0.4636476090008061);",
        );
        let e = Geometry::new(&f).unwrap().quadric(4).unwrap_err();
        assert!(matches!(e, Error::BadParameter { id: 4, .. }), "{e:?}");
    }

    // oracle: closed-form, a radius-0 cone of half angle atan(0.5) has radius 2.5 mm at height 5 and 5 mm at height 10;
    // `v` stays the height above the placement (CTC 4 e1 face #16450, a countersink frustum).
    #[test]
    fn cone_frustum_on_a_radius_zero_cone() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=CONICAL_SURFACE('',#3,0.,0.4636476090008061);",
        );
        let g = Geometry::new(&f).unwrap();
        let u = (Param::new(0.0), Param::new(TAU));
        let s = g.cone(4, u, (Length::new(5.0), Length::new(10.0))).unwrap();
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        for (v, r) in [(5.0, 2.5), (10.0, 5.0)] {
            let p = s.evaluate(Param::new(0.0), Param::new(v)).unwrap();
            assert!((p.x.value().hypot(p.y.value()) - r).abs() < tol, "{p:?}");
            assert!((p.z.value() - v).abs() < tol, "{p:?}");
        }
    }

    // oracle: spec ISO 10303-42 `conical_surface`: radius at the placement, growing by tan(semi_angle) per mm.
    #[test]
    fn cone_radius_grows_with_height() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=AXIS2_PLACEMENT_3D('',#2,$,$);\n\
             #4=CONICAL_SURFACE('',#3,2.,0.7853981633974483);",
        );
        let g = Geometry::new(&f).unwrap();
        let s = g
            .cone(
                4,
                (Param::new(0.0), Param::new(TAU)),
                (Length::new(0.0), Length::new(3.0)),
            )
            .unwrap();
        let p = s.evaluate(Param::new(0.0), Param::new(3.0)).unwrap();
        assert!(
            (p.x.value().hypot(p.y.value()) - 5.0).abs()
                < rumi_core::tolerance::COINCIDENT.length().value()
                && (p.z.value() - 3.0).abs() < rumi_core::tolerance::COINCIDENT.length().value(),
            "{p:?}"
        );
    }

    // oracle: ADR-0033 and spec E3-06 (as amended, #1368): a weight list whose shape differs from the control
    // net is BadParameter. Here the net is empty (`((),())`) against 2x2 weights, so the check fires before
    // the constructor.
    #[test]
    fn rational_bspline_is_unsupported() {
        let f = file(
            "#2=(BOUNDED_SURFACE() B_SPLINE_SURFACE(1,1,((),()),.UNSPECIFIED.,.F.,.F.,.F.) \
             B_SPLINE_SURFACE_WITH_KNOTS((2,2),(2,2),(0.,1.),(0.,1.),.UNSPECIFIED.) \
             RATIONAL_B_SPLINE_SURFACE(((1.,1.),(1.,1.))) SURFACE());",
        );
        let g = Geometry::new(&f).unwrap();
        assert!(matches!(
            g.bspline_surface(2).err(),
            Some(Error::BadParameter { id: 2, .. })
        ));
    }

    // oracle: STEP complex-instance syntax (ISO 10303-21): a part's parameters are listed without a name
    // parameter, so the RATIONAL_B_SPLINE_CURVE part of #5 carries the weights list as its only parameter.
    #[test]
    fn optional_part_returns_the_named_parts_params() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,0.,0.));\n\
             #5=(BOUNDED_CURVE() RATIONAL_B_SPLINE_CURVE((1.,2.,1.)) REPRESENTATION_ITEM(''));",
        );
        let g = Geometry::new(&f).unwrap();
        let r = g.optional_part(5, "RATIONAL_B_SPLINE_CURVE").unwrap();
        assert!(matches!(r.first(), Some(P::List(w)) if w.len() == 3));
        assert!(g.optional_part(5, "RATIONAL_B_SPLINE_SURFACE").is_none());
        assert!(g.optional_part(2, "RATIONAL_B_SPLINE_CURVE").is_none());
        assert!(g.optional_part(99, "RATIONAL_B_SPLINE_CURVE").is_none());
    }

    // oracle: closed-form a degree-2 rational arc with weights (1, sqrt(2)/2, 1) over (1,0), (1,1), (0,1) is
    // the unit quarter circle; at t = 1/2 its point is (sqrt(2)/2, sqrt(2)/2).
    #[test]
    fn rational_quarter_circle_reads() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,1.,0.));\n\
             #4=CARTESIAN_POINT('',(0.,1.,0.));\n\
             #5=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#2,#3,#4),.UNSPECIFIED.,.F.,.F.) \
             B_SPLINE_CURVE_WITH_KNOTS((3,3),(0.,1.),.UNSPECIFIED.) CURVE() \
             RATIONAL_B_SPLINE_CURVE((1.,0.7071067811865476,1.)) REPRESENTATION_ITEM(''));",
        );
        let g = Geometry::new(&f).unwrap();
        let c = g.bspline_curve(5).unwrap();
        assert!(c.is_rational());
        let p = c.evaluate(Param::new(0.5)).unwrap();
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            (p.x.value() - h).abs() < tol && (p.y.value() - h).abs() < tol,
            "{p:?}"
        );
    }

    // oracle: spec E3-06 `RATIONAL_B_SPLINE_*` row and #1377: a weight that is not positive is BadParameter
    // from the weight check, not from the constructor.
    #[test]
    fn rational_weight_not_positive_is_bad_parameter() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,1.,0.));\n\
             #4=CARTESIAN_POINT('',(0.,1.,0.));\n\
             #5=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#2,#3,#4),.UNSPECIFIED.,.F.,.F.) \
             B_SPLINE_CURVE_WITH_KNOTS((3,3),(0.,1.),.UNSPECIFIED.) CURVE() \
             RATIONAL_B_SPLINE_CURVE((1.,0.,1.)) REPRESENTATION_ITEM(''));",
        );
        let g = Geometry::new(&f).unwrap();
        match g.bspline_curve(5).err() {
            Some(Error::BadParameter { id: 5, detail, .. }) => {
                assert_eq!(detail, "weight is not a positive number");
            }
            other => panic!("{other:?}"),
        }
    }

    // oracle: spec E3-06 `RATIONAL_B_SPLINE_*` row and #1377: a weight count different from the point count
    // is BadParameter from the weight check.
    #[test]
    fn rational_weight_count_mismatch_is_bad_parameter() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,1.,0.));\n\
             #4=CARTESIAN_POINT('',(0.,1.,0.));\n\
             #5=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#2,#3,#4),.UNSPECIFIED.,.F.,.F.) \
             B_SPLINE_CURVE_WITH_KNOTS((3,3),(0.,1.),.UNSPECIFIED.) CURVE() \
             RATIONAL_B_SPLINE_CURVE((1.,1.)) REPRESENTATION_ITEM(''));",
        );
        let g = Geometry::new(&f).unwrap();
        match g.bspline_curve(5).err() {
            Some(Error::BadParameter { id: 5, detail, .. }) => {
                assert_eq!(detail, "2 weights for 3 points");
            }
            other => panic!("{other:?}"),
        }
    }

    // oracle: closed-form a quarter-cylinder patch of radius 1 and height 1: degree (2, 1), weights
    // ((1,1),(sqrt(2)/2,sqrt(2)/2),(1,1)); at (u, v) = (1/2, 1/2) the point is (sqrt(2)/2, sqrt(2)/2, 1/2),
    // so its distance from the axis is 1.
    #[test]
    fn rational_surface_reads_its_weights() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,0.,1.));\n\
             #4=CARTESIAN_POINT('',(1.,1.,0.));\n#5=CARTESIAN_POINT('',(1.,1.,1.));\n\
             #6=CARTESIAN_POINT('',(0.,1.,0.));\n#7=CARTESIAN_POINT('',(0.,1.,1.));\n\
             #8=(BOUNDED_SURFACE() B_SPLINE_SURFACE(2,1,((#2,#3),(#4,#5),(#6,#7)),.UNSPECIFIED.,.F.,.F.,.F.) \
             B_SPLINE_SURFACE_WITH_KNOTS((3,3),(2,2),(0.,1.),(0.,1.),.UNSPECIFIED.) \
             RATIONAL_B_SPLINE_SURFACE(((1.,1.),(0.7071067811865476,0.7071067811865476),(1.,1.))) \
             REPRESENTATION_ITEM('') SURFACE());",
        );
        let g = Geometry::new(&f).unwrap();
        let s = g.bspline_surface(8).unwrap();
        assert!(s.is_rational());
        let p = s.evaluate(Param::new(0.5), Param::new(0.5)).unwrap();
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            (p.x.value() - h).abs() < tol
                && (p.y.value() - h).abs() < tol
                && (p.z.value() - 0.5).abs() < tol,
            "{p:?}"
        );
    }

    // oracle: closed-form the quadratic Bezier (0,0), (1,2), (2,0) is the parabola y = x (2 - x) at
    // (x, y) = (2 t, 4 t (1 - t)); an edge between the vertices at t = 1/4 and t = 3/4, (0.5, 0.75) and
    // (1.5, 0.75), is the part of it between them: its ends are the vertices, its mid-point the apex (1, 1),
    // every point of it on the parabola, and its degree is kept (CR #1840).
    #[test]
    fn a_bspline_edge_between_interior_vertices_is_the_sub_curve() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,2.,0.));\n\
             #4=CARTESIAN_POINT('',(2.,0.,0.));\n\
             #6=B_SPLINE_CURVE_WITH_KNOTS('',2,(#2,#3,#4),.UNSPECIFIED.,.F.,.F.,(3,3),(0.,1.),.UNSPECIFIED.);",
        );
        let g = Geometry::new(&f).unwrap();
        let pt = |x: f64, y: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let c = g.curve(6, pt(0.5, 0.75), pt(1.5, 0.75)).unwrap();
        assert_eq!(c.degree(), 2);
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let (d0, d1) = c.domain();
        let at = |t: f64| c.evaluate(Param::new(t)).unwrap();
        let (p0, p1) = (at(d0.value()), at(d1.value()));
        assert!(dist(p0, pt(0.5, 0.75)) < tol, "{p0:?}");
        assert!(dist(p1, pt(1.5, 0.75)) < tol, "{p1:?}");
        for k in 0..=10 {
            let q = at(d0.value() + (d1.value() - d0.value()) * f64::from(k) / 10.0);
            let (x, y) = (q.x.value(), q.y.value());
            assert!((y - x * (2.0 - x)).abs() < tol, "{q:?}");
            assert!((0.5 - tol..=1.5 + tol).contains(&x), "{q:?}");
        }
        let m = at(0.5 * (d0.value() + d1.value()));
        assert!(dist(m, pt(1.0, 1.0)) < tol, "{m:?}");
    }

    // oracle: closed-form the closed unit-step square polyline (0,0), (2,0), (2,2), (0,2), (0,0) at knots 0..4
    // (degree 1) has corners at t = 1, 2, 3. An edge from the interior (2,1) (t = 3/2) to the closing point (0,0)
    // is the part from t = 3/2 to 4, not the whole curve: it starts at (2,1), passes the corners (2,2) and (0,2)
    // and ends at (0,0).
    #[test]
    fn a_bspline_edge_ending_at_the_closing_point_of_a_closed_curve_is_clipped() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(2.,0.,0.));\n\
             #4=CARTESIAN_POINT('',(2.,2.,0.));\n#5=CARTESIAN_POINT('',(0.,2.,0.));\n\
             #6=CARTESIAN_POINT('',(0.,0.,0.));\n\
             #7=B_SPLINE_CURVE_WITH_KNOTS('',1,(#2,#3,#4,#5,#6),.UNSPECIFIED.,.T.,.F.,(2,1,1,1,2),(0.,1.,2.,3.,4.),.UNSPECIFIED.);",
        );
        let g = Geometry::new(&f).unwrap();
        let pt = |x: f64, y: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let c = g.curve(7, pt(2.0, 1.0), pt(0.0, 0.0)).unwrap();
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let (d0, d1) = c.domain();
        let at = |t: f64| c.evaluate(Param::new(t)).unwrap();
        assert!(dist(at(d0.value()), pt(2.0, 1.0)) < tol);
        assert!(dist(at(d1.value()), pt(0.0, 0.0)) < tol);
        assert!(dist(at(2.0), pt(2.0, 2.0)) < tol);
        assert!(dist(at(3.0), pt(0.0, 2.0)) < tol);
    }

    // oracle: closed-form the closed square polyline of the test above: an edge from (0,1) (t = 7/2) across the
    // closing point (0,0) to (2,1) (t = 3/2) is the piece (0,1) -> (0,0) -> (2,0) -> (2,1): it starts and ends
    // at the vertices, passes the corners (0,0) and (2,0), and every point of it is on the square's boundary
    // below y = 1 on x = 2 or x = 0, or on y = 0.
    #[test]
    fn a_bspline_edge_across_the_closing_point_of_a_closed_curve_is_its_piece() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(2.,0.,0.));\n\
             #4=CARTESIAN_POINT('',(2.,2.,0.));\n#5=CARTESIAN_POINT('',(0.,2.,0.));\n\
             #6=CARTESIAN_POINT('',(0.,0.,0.));\n\
             #7=B_SPLINE_CURVE_WITH_KNOTS('',1,(#2,#3,#4,#5,#6),.UNSPECIFIED.,.T.,.F.,(2,1,1,1,2),(0.,1.,2.,3.,4.),.UNSPECIFIED.);",
        );
        let g = Geometry::new(&f).unwrap();
        let pt = |x: f64, y: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let c = g.curve(7, pt(0.0, 1.0), pt(2.0, 1.0)).unwrap();
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let (d0, d1) = c.domain();
        let at = |t: f64| c.evaluate(Param::new(t)).unwrap();
        assert!(dist(at(d0.value()), pt(0.0, 1.0)) < tol);
        assert!(dist(at(d1.value()), pt(2.0, 1.0)) < tol);
        // The piece (0,1) -> (0,0) -> (2,0) -> (2,1) is 1 + 2 + 1 = 4 long. Its parameter runs from 7/2 to 11/2:
        // 1/2 for the first leg, so (0,0) is at 4, and 1 more for the second, so (2,0) is at 5.
        assert!(dist(at(4.0), pt(0.0, 0.0)) < tol);
        assert!(dist(at(5.0), pt(2.0, 0.0)) < tol);
        let n = 400;
        let mut len = 0.0;
        let mut prev = at(d0.value());
        for k in 1..=n {
            let q = at(d0.value() + (d1.value() - d0.value()) * f64::from(k) / f64::from(n));
            len += dist(prev, q);
            assert!(q.y.value() <= 1.0 + tol, "{q:?}");
            prev = q;
        }
        assert!((len - 4.0).abs() < tol, "{len}");
    }

    // oracle: closed-form the square polyline above: an edge from (0,1) to a vertex 1e-4 mm off the closing point
    // (0,0) ends where the curve is (0,0) (the domain's end, the piece from t = 3.5 to 4), and starts at (0,1).
    #[test]
    fn a_bspline_edge_ending_just_off_the_closing_point_of_a_closed_curve_is_its_piece() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(2.,0.,0.));\n\
             #4=CARTESIAN_POINT('',(2.,2.,0.));\n#5=CARTESIAN_POINT('',(0.,2.,0.));\n\
             #6=CARTESIAN_POINT('',(0.,0.,0.));\n\
             #7=B_SPLINE_CURVE_WITH_KNOTS('',1,(#2,#3,#4,#5,#6),.UNSPECIFIED.,.T.,.F.,(2,1,1,1,2),(0.,1.,2.,3.,4.),.UNSPECIFIED.);",
        );
        let g = Geometry::new(&f).unwrap();
        let pt = |x: f64, y: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let c = g.curve(7, pt(0.0, 1.0), pt(-1e-4, 0.0)).unwrap();
        let (d0, d1) = c.domain();
        let at = |t: f64| c.evaluate(Param::new(t)).unwrap();
        assert!(dist(at(d0.value()), pt(0.0, 1.0)) < tol);
        assert!(dist(at(d1.value()), pt(0.0, 0.0)) < tol);
        // The mirror of the end vertex, not of the start role: a start vertex 1e-4 mm off the closing point projects
        // to `lo` (`project_onto` keeps the first of two equal samples), so it never reaches the start-vertex guard.
        // The test below does.
        let c = g.curve(7, pt(-1e-4, 0.0), pt(0.0, 1.0)).unwrap();
        let (d0, d1) = c.domain();
        let at = |t: f64| c.evaluate(Param::new(t)).unwrap();
        assert!(dist(at(d0.value()), pt(0.0, 0.0)) < tol);
        assert!(dist(at(d1.value()), pt(0.0, 1.0)) < tol);
    }

    // oracle: closed-form the square polyline above with its last point (0,-5e-7), inside COINCIDENT of the first
    // (0,0), so the curve is closed and the end is the strictly nearer to a start vertex (0,-1e-4) below it: the
    // vertex projects to the domain's end (4), which reads as the curve's start. The edge from it to (0,1) (t = 3.5)
    // is the piece from the start: domain 0 to about 3.5, from (0,0) round (2,0), (2,2), (0,2) to (0,1).
    #[test]
    fn a_bspline_edge_starting_just_off_the_closing_point_of_a_closed_curve_is_its_piece() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(2.,0.,0.));\n\
             #4=CARTESIAN_POINT('',(2.,2.,0.));\n#5=CARTESIAN_POINT('',(0.,2.,0.));\n\
             #6=CARTESIAN_POINT('',(0.,-5.E-07,0.));\n\
             #7=B_SPLINE_CURVE_WITH_KNOTS('',1,(#2,#3,#4,#5,#6),.UNSPECIFIED.,.T.,.F.,(2,1,1,1,2),(0.,1.,2.,3.,4.),.UNSPECIFIED.);",
        );
        let g = Geometry::new(&f).unwrap();
        let pt = |x: f64, y: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let c = g.curve(7, pt(0.0, -1e-4), pt(0.0, 1.0)).unwrap();
        let (d0, d1) = c.domain();
        let at = |t: f64| c.evaluate(Param::new(t)).unwrap();
        // The last leg is 2 + 5e-7 long, so (0,1) is a hair before 3.5; the unguarded piece starts at 4 instead.
        assert_eq!(d0.value(), 0.0);
        assert!((d1.value() - 3.5).abs() < tol, "{d1:?}");
        assert!(dist(at(d0.value()), pt(0.0, 0.0)) < tol);
        assert!(dist(at(d1.value()), pt(0.0, 1.0)) < tol);
        assert!(dist(at(2.0), pt(2.0, 2.0)) < tol);
    }

    // oracle: closed-form the unit circle as a closed rational quadratic B-spline (nine control points, weights 1 and
    // sqrt(2)/2, closing point (1,0)): an edge between the closing point and a point 8.65e-5 mm along the circle
    // (CTC 2 ap203's rim b, #1963) is a sliver of that length, and the edge from there round to the closing point
    // is the rest, 2 pi - 8.65e-5 long; each side of the closing point, in both vertex orders.
    #[test]
    fn a_closed_bspline_split_near_its_closing_point_keeps_the_sliver() {
        let f = file(
            "#2=CARTESIAN_POINT('',(1.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,1.,0.));\n\
             #4=CARTESIAN_POINT('',(0.,1.,0.));\n#5=CARTESIAN_POINT('',(-1.,1.,0.));\n\
             #6=CARTESIAN_POINT('',(-1.,0.,0.));\n#7=CARTESIAN_POINT('',(-1.,-1.,0.));\n\
             #8=CARTESIAN_POINT('',(0.,-1.,0.));\n#9=CARTESIAN_POINT('',(1.,-1.,0.));\n\
             #10=CARTESIAN_POINT('',(1.,0.,0.));\n\
             #11=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#2,#3,#4,#5,#6,#7,#8,#9,#10),.UNSPECIFIED.,.T.,.F.) \
             B_SPLINE_CURVE_WITH_KNOTS((3,2,2,2,3),(0.,0.25,0.5,0.75,1.),.UNSPECIFIED.) CURVE() \
             RATIONAL_B_SPLINE_CURVE((1.,0.7071067811865476,1.,0.7071067811865476,1.,0.7071067811865476,1.,\
             0.7071067811865476,1.)) REPRESENTATION_ITEM(''));",
        );
        let g = Geometry::new(&f).unwrap();
        let pt = |x: f64, y: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let len = |c: &Curve3D| {
            let (d0, d1) = c.domain();
            let n = 20000;
            let mut prev = c.evaluate(d0).unwrap();
            let mut sum = 0.0;
            for i in 1..=n {
                let t = d0.value() + (d1.value() - d0.value()) * i as f64 / n as f64;
                let q = c.evaluate(Param::new(t)).unwrap();
                sum += dist(prev, q);
                prev = q;
            }
            sum
        };
        let sliver = 8.65e-5_f64;
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let full = 2.0 * std::f64::consts::PI;
        let p = pt(1.0, 0.0);
        for sign in [1.0, -1.0] {
            let th = sign * sliver;
            let w = pt(th.cos(), th.sin());
            let short = len(&g.curve(11, p, w).unwrap());
            let long = len(&g.curve(11, w, p).unwrap());
            let (s, l) = if sign > 0.0 {
                (short, long)
            } else {
                (long, short)
            };
            assert!((s - sliver).abs() < tol, "sign {sign}: sliver {s}");
            assert!((l - (full - sliver)).abs() < tol, "sign {sign}: rest {l}");
        }
    }

    // oracle: closed-form an open polyline (0,0), (1,0), (2,0) at knots 0..2 (degree 1) has no closing point, so an
    // edge from (1.5,0) back to (0.5,0) (b before a) has no piece of it: Unsupported, naming the curve.
    #[test]
    fn a_bspline_edge_running_backwards_along_an_open_curve_is_unsupported() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,0.,0.));\n\
             #4=CARTESIAN_POINT('',(2.,0.,0.));\n\
             #7=B_SPLINE_CURVE_WITH_KNOTS('',1,(#2,#3,#4),.UNSPECIFIED.,.F.,.F.,(2,1,2),(0.,1.,2.),.UNSPECIFIED.);",
        );
        let g = Geometry::new(&f).unwrap();
        let pt = |x: f64| Point3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(0.0),
        };
        match g.curve(7, pt(1.5), pt(0.5)) {
            Err(Error::Unsupported { id, .. }) => assert_eq!(id, 7),
            other => panic!("{other:?}"),
        }
    }

    // oracle: spec ISO 10303-42 `b_spline_curve_with_knots`: multiplicities (4, 4) over (0, 1) is a Bezier.
    #[test]
    fn bspline_curve_expands_multiplicities() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,0.,0.));\n\
             #4=CARTESIAN_POINT('',(2.,0.,0.));\n#5=CARTESIAN_POINT('',(3.,0.,0.));\n\
             #6=B_SPLINE_CURVE_WITH_KNOTS('',3,(#2,#3,#4,#5),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);",
        );
        let g = Geometry::new(&f).unwrap();
        let c = g.bspline_curve(6).unwrap();
        assert_eq!(c.degree(), 3);
        assert_eq!(c.domain().1.value(), 1.0);
        let p = c.evaluate(Param::new(1.0)).unwrap();
        assert!(
            (p.x.value() - 3.0).abs() < rumi_core::tolerance::COINCIDENT.length().value(),
            "{p:?}"
        );
    }

    // oracle: #1433 Behaviour (a complex instance lacking the asked part is BadParameter naming the part; spec E3-06: Dangling is a reference to a missing instance)
    #[test]
    fn complex_instance_missing_a_part_is_bad_parameter() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=CARTESIAN_POINT('',(1.,0.,0.));\n\
             #6=(BOUNDED_CURVE() B_SPLINE_CURVE_WITH_KNOTS((4,4),(0.,1.),.UNSPECIFIED.) REPRESENTATION_ITEM(''));",
        );
        let g = Geometry::new(&f).unwrap();
        match g.bspline_curve(6) {
            Err(Error::BadParameter { id, detail, .. }) => {
                assert_eq!(id, 6);
                assert!(detail.contains("B_SPLINE_CURVE part"), "{detail}");
            }
            other => panic!("{other:?}"),
        }
    }

    // oracle: spec E3-06 error table (agent_docs/specs/E3-06-step-reader.md:62): an instance of the wrong kind is Unsupported, naming that instance; Dangling is an absent id.
    #[test]
    fn wrong_kind_instance_is_unsupported() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n\
             #6=(BOUNDED_CURVE() B_SPLINE_CURVE_WITH_KNOTS((4,4),(0.,1.),.UNSPECIFIED.) REPRESENTATION_ITEM(''));",
        );
        let g = Geometry::new(&f).unwrap();
        // part(): a simple instance of another kind.
        match g.bspline_curve(2) {
            Err(Error::Unsupported { entity, id }) => {
                assert_eq!((entity.as_str(), id), ("CARTESIAN_POINT", 2));
            }
            other => panic!("{other:?}"),
        }
        // get(): a simple instance of another kind, and a complex instance.
        match g.direction(2) {
            Err(Error::Unsupported { entity, id }) => {
                assert_eq!((entity.as_str(), id), ("CARTESIAN_POINT", 2));
            }
            other => panic!("{other:?}"),
        }
        match g.point(6) {
            Err(Error::Unsupported { entity, id }) => {
                assert_eq!((entity.as_str(), id), ("BOUNDED_CURVE", 6));
            }
            other => panic!("{other:?}"),
        }
    }

    // oracle: spec E3-06 `ELLIPSE` row: the point at parameter t is c + a cos t X + b sin t Y, so a trim's
    // angle is the eccentric one (the vertex's coordinates over a and b). With a = 3, b = 2 the point
    // (3 cos(pi/4), 2 sin(pi/4)) has eccentric angle pi/4, where the unscaled angle would be atan(2/3).
    #[test]
    fn ellipse_edge_trims_on_the_eccentric_angle() {
        let f = file(
            "#2=CARTESIAN_POINT('',(0.,0.,0.));\n#3=DIRECTION('',(0.,0.,1.));\n\
             #4=DIRECTION('',(1.,0.,0.));\n#5=AXIS2_PLACEMENT_3D('',#2,#3,#4);\n\
             #6=ELLIPSE('',#5,3.,2.);",
        );
        let g = Geometry::new(&f).unwrap();
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        let p = |x: f64, y: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let h = std::f64::consts::FRAC_1_SQRT_2;
        // The arc from (3, 0) to the point at eccentric angle pi/4.
        let arc = g.curve(6, p(3.0, 0.0), p(3.0 * h, 2.0 * h)).unwrap();
        let (lo, hi) = arc.domain();
        assert!(lo.value().abs() < tol && (hi.value() - PI / 4.0).abs() < tol);
        let m = arc.evaluate(Param::new(PI / 8.0)).unwrap();
        let (c, s) = ((PI / 8.0).cos(), (PI / 8.0).sin());
        assert!(
            (m.x.value() - 3.0 * c).abs() < tol && (m.y.value() - 2.0 * s).abs() < tol,
            "{m:?}"
        );
        // Closed: a full turn, through (0, 2) at pi/2.
        let full = g.curve(6, p(3.0, 0.0), p(3.0, 0.0)).unwrap();
        let (lo, hi) = full.domain();
        assert!((hi.value() - lo.value() - TAU).abs() < tol);
        let q = full.evaluate(Param::new(PI / 2.0)).unwrap();
        assert!(
            q.x.value().abs() < tol && (q.y.value() - 2.0).abs() < tol,
            "{q:?}"
        );
    }
}
