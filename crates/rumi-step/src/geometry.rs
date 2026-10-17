//! Geometry (spec E3-06, "Coverage table"): `CARTESIAN_POINT`, `DIRECTION`, `AXIS2_PLACEMENT_3D`, `LINE`,
//! `CIRCLE`, `PLANE`, `CYLINDRICAL_SURFACE` and `SPHERICAL_SURFACE` become `rumi-nurbs` curves and
//! surfaces, in mm. Any other entity named is [`Error::Unsupported`].

use std::collections::HashMap;

use std::f64::consts::{FRAC_PI_2, TAU};

use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_nurbs::{Curve3D, Frame, Surface, circle_arc_3d, cylinder_patch, sphere_patch};

use crate::Error;
use crate::part21::{File, Instance, Param as P};

type V = [f64; 3];

/// A file's instances by number, and its length unit.
pub struct Geometry<'a> {
    by_id: HashMap<u64, &'a Instance>,
    scale: f64,
}

impl<'a> Geometry<'a> {
    /// Indexes `file` and reads its length unit (`SI_UNIT` with `.METRE.` and no, `.MILLI.`, `.CENTI.`
    /// or `.KILO.` prefix; anything else is [`Error::Units`]).
    pub fn new(file: &'a File) -> Result<Self, Error> {
        let by_id = file.instances.iter().map(|i| (i.id, i)).collect();
        let scale = length_scale(file)?;
        Ok(Self { by_id, scale })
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
            _ => Err(Error::Dangling { id, expected }),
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

    /// The face's surface, as a degree-1 bilinear patch over `u` x `v` (mm along the plane's X and Y axes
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
        let x = [f.x_axis.x.value(), f.x_axis.y.value(), f.x_axis.z.value()];
        let z = [f.z_axis.x.value(), f.z_axis.y.value(), f.z_axis.z.value()];
        let y = cross(z, x);
        let at = |a: Length, b: Length| Point3 {
            x: Length::new(f.origin.x.value() + a.value() * x[0] + b.value() * y[0]),
            y: Length::new(f.origin.y.value() + a.value() * x[1] + b.value() * y[1]),
            z: Length::new(f.origin.z.value() + a.value() * x[2] + b.value() * y[2]),
        };
        let knots = |r: (Length, Length)| {
            vec![
                Param::new(r.0.value()),
                Param::new(r.0.value()),
                Param::new(r.1.value()),
                Param::new(r.1.value()),
            ]
        };
        Ok(Surface::new(
            1,
            1,
            knots(u),
            knots(v),
            vec![
                vec![at(u.0, v.0), at(u.0, v.1)],
                vec![at(u.1, v.0), at(u.1, v.1)],
            ],
            None,
        )?)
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
    /// or a `CIRCLE`, the arc from `a` to `b` counter-clockwise about the circle's axis (a full circle when
    /// `a` and `b` are within `COINCIDENT`). The arc's domain is its angle range, starting at the angle of
    /// `a` in `[0, 2 pi)` from the circle's X axis. Any other entity is [`Error::Unsupported`].
    pub fn curve(&self, id: u64, a: Point3, b: Point3) -> Result<Curve3D, Error> {
        let inst = self.by_id.get(&id).ok_or(Error::Dangling {
            id,
            expected: "curve",
        })?;
        let name = inst.parts.first().map_or("", |p| p.name.as_str());
        if name == "LINE" {
            return self.line(id, a, b);
        }
        if name != "CIRCLE" {
            return Err(Error::Unsupported {
                entity: name.to_string(),
                id,
            });
        }
        let (_, ps) = self.get(id, "CIRCLE")?;
        let radius = self.radius(id, "CIRCLE", ps.get(2))?;
        let frame = self.frame(Self::reference(id, "CIRCLE", ps, 1)?)?;
        let q = Quadric::new(Shape::Plane, frame);
        let start = q.angle(a);
        let closed = dist(a, b) <= rumi_core::tolerance::COINCIDENT.length().value();
        let sweep = if closed {
            TAU
        } else {
            (q.angle(b) - start).rem_euclid(TAU)
        };
        let end = full_turn_floor(start, sweep);
        circle_arc_3d(&frame, radius, Param::new(start), Param::new(end)).map_err(|e| {
            Error::BadParameter {
                id,
                entity: "CIRCLE",
                detail: e.to_string(),
            }
        })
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

    /// The analytic surface `id` (`PLANE`, `CYLINDRICAL_SURFACE` or `SPHERICAL_SURFACE`) with its frame in
    /// mm; any other entity is [`Error::Unsupported`], a non-positive radius [`Error::BadParameter`].
    pub(crate) fn quadric(&self, id: u64) -> Result<Quadric, Error> {
        let inst = self.by_id.get(&id).ok_or(Error::Dangling {
            id,
            expected: "surface",
        })?;
        let name = inst.parts.first().map_or("", |p| p.name.as_str());
        let kind: &'static str = match name {
            "PLANE" => "PLANE",
            "CYLINDRICAL_SURFACE" => "CYLINDRICAL_SURFACE",
            "SPHERICAL_SURFACE" => "SPHERICAL_SURFACE",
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

/// What kind of analytic surface a [`Quadric`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Shape {
    Plane,
    Cylinder(Length),
    Sphere(Length),
}

/// An analytic surface and its frame in mm.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quadric {
    pub shape: Shape,
    pub frame: Frame,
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
    /// cylinder's angle in `[0, 2 pi)` and height in mm; a sphere's longitude in `[0, 2 pi)` and latitude.
    pub(crate) fn coords(&self, p: Point3) -> [f64; 2] {
        let l = self.local(p);
        match self.shape {
            Shape::Plane => [l[0], l[1]],
            Shape::Cylinder(_) => [self.angle(p), l[2]],
            Shape::Sphere(_) => [self.angle(p), l[2].atan2(l[0].hypot(l[1]))],
        }
    }

    /// Mm of surface per unit of `v` (a cylinder's and a plane's `v` is already mm; a sphere's is radians).
    pub(crate) fn v_scale(&self) -> f64 {
        match self.shape {
            Shape::Sphere(r) => r.value(),
            _ => 1.0,
        }
    }

    /// A cylinder or sphere patch over the full turn `u.0 ..= u.1` and `v` (height range in mm, or latitude
    /// range in radians). A plane is not built here ([`Geometry::face_plane`]); `surface` is the STEP
    /// surface instance, named in the error for a plane.
    pub(crate) fn patch(
        &self,
        surface: u64,
        u: (f64, f64),
        v: (f64, f64),
    ) -> Result<Surface, Error> {
        let (u, lo_hi) = ((Param::new(u.0), Param::new(u.1)), v);
        Ok(match self.shape {
            Shape::Cylinder(r) => cylinder_patch(
                &self.frame,
                r,
                u,
                (Length::new(lo_hi.0), Length::new(lo_hi.1)),
            )?,
            Shape::Sphere(r) => sphere_patch(
                &self.frame,
                r,
                u,
                (
                    Param::new(lo_hi.0.max(-FRAC_PI_2)),
                    Param::new(lo_hi.1.min(FRAC_PI_2)),
                ),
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

fn dist(a: Point3, b: Point3) -> f64 {
    let d = [
        a.x.value() - b.x.value(),
        a.y.value() - b.y.value(),
        a.z.value() - b.z.value(),
    ];
    dot(d, d).sqrt()
}

/// Millimetres per file length unit, from the first `LENGTH_UNIT` complex instance.
fn length_scale(file: &File) -> Result<f64, Error> {
    let units = |detail: &str| Error::Units {
        detail: detail.into(),
    };
    let inst = file
        .instances
        .iter()
        .find(|i| i.parts.iter().any(|p| p.name == "LENGTH_UNIT"))
        .ok_or_else(|| units("no LENGTH_UNIT"))?;
    let si = inst
        .parts
        .iter()
        .find(|p| p.name == "SI_UNIT")
        .ok_or_else(|| units("length unit is not SI_UNIT"))?;
    match si.params.as_slice() {
        [prefix, P::Enum(unit)] if unit == "METRE" => match prefix {
            P::Enum(p) if p == "MILLI" => Ok(1.0),
            P::Enum(p) if p == "CENTI" => Ok(10.0),
            P::Enum(p) if p == "KILO" => Ok(1.0e6),
            P::Null => Ok(1000.0),
            _ => Err(units("length prefix is not milli, centi, kilo or none")),
        },
        _ => Err(units("length unit is not a metre")),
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
}
