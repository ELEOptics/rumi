//! Parts from parameters, built as tagged `rumi-brep` solids of revolution (spec E4-18, ADR-0063).
//!
//! Each part is a solid of revolution about the `z` axis of its own [`Frame`], with every face tagged from
//! construction: a face is `<name>:<face>`, a datum the caller's loads and mounts name, except a disc's front
//! and a capped disc's two cap faces, which take the tag the caller gives (`front_tag`, `back_tag`; absent,
//! `<name>:front` and `<name>:back`). The crate reads no meaning into a tag. A part's `name` is also its mesh
//! region.
//!
//! | Part | Faces |
//! | -- | -- |
//! | [`Disc`] | `front_tag` (on `z = 0`, facing `-z`), `<name>:back`, `<name>:rim0` to `rim3` (rim `k` spans `90 k` to `90 (k + 1)` degrees from `x`), `<name>:pad<k>` |
//! | [`CappedDisc`] | `front_tag` (facing `-z`), `back_tag`, `<name>:rim`, `<name>:seat0` and `<name>:seat1` (the flat around a cap that stops short of the rim) |
//! | [`Barrel`] | `<name>:outer`, `<name>:end0` (on `z = 0`), `<name>:end1`, `<name>:bore<k>` (step `k`, from `end0`), `<name>:seat<k>` (the shoulder between steps `k` and `k + 1`) |
//! | [`Ring`] (a spacer or a retainer) | `<name>:inner`, `<name>:outer`, `<name>:end0`, `<name>:end1` |
//!
//! Parameters are refused, never repaired: a value no part can have is [`PartError::Parameter`], naming the
//! part and the parameter; a sphere cap of 45 degrees or more is [`PartError::NotImplemented`].

mod revolve;

use rumi_brep::{Brep, BrepChecker, FaceId, SolidId};
use rumi_core::units::{Angle, Length, Point3, Vector3};
pub use rumi_nurbs::Frame;

use revolve::{Axes, Circle, Revolve};

/// The half-angle a sphere cap must stay under, in degrees: the angle its rim subtends at the centre of
/// curvature. Under it the cap's longitude and latitude box stays clear of the sphere's poles and the face
/// is stretched by at most `1 / cos(45 deg) = 1.41` in its parameters. Private: the error a cap at or over it
/// gets, [`CAP_TOO_STEEP`], states the value.
const CAP_HALF_ANGLE_LIMIT_DEG: f64 = 45.0;

/// What a sphere cap at or over [`CAP_HALF_ANGLE_LIMIT_DEG`] is: the `what` of its `NotImplemented`.
const CAP_TOO_STEEP: &str = "rumi_parts: a sphere cap of half-angle 45 degrees or more";

/// The arcs a disc's rim is cut into, so that the mesh has nodes on `+x`, `+y`, `-x` and `-y`.
const DISC_RIM_ARCS: usize = 4;

/// Why a part was not built.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PartError {
    /// A parameter no part can have: not finite, not positive, or inconsistent with another.
    #[error("part {part:?}: {detail}")]
    Parameter {
        /// The part's name.
        part: String,
        /// The parameter and what is wrong with it.
        detail: String,
    },
    /// A shape this crate does not build yet.
    #[error("not implemented: {what}")]
    NotImplemented {
        /// What is missing.
        what: &'static str,
    },
    /// The kernel refused the geometry or the topology built from valid parameters.
    #[error("part {part:?}: {detail}")]
    Build {
        /// The part's name.
        part: String,
        /// The kernel's error.
        detail: String,
    },
}

/// `Parameter` is `Failed { what: "parts" }` (the caller's request), `Build` is `Failed { what: "part build" }`
/// (the builder refused valid parameters: a bug, not the request's fault), `NotImplemented` stays itself.
impl From<PartError> for rumi_core::Error {
    fn from(e: PartError) -> Self {
        match e {
            PartError::NotImplemented { what } => rumi_core::Error::NotImplemented { what },
            PartError::Parameter { .. } => rumi_core::Error::Failed {
                what: "parts",
                detail: e.to_string(),
            },
            PartError::Build { .. } => rumi_core::Error::Failed {
                what: "part build",
                detail: e.to_string(),
            },
        }
    }
}

/// A built part: one solid, every face tagged.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The part's name: the prefix of its datum tags and its mesh region.
    pub name: String,
    /// The solid.
    pub brep: Brep,
}

impl Part {
    /// The part's one solid.
    pub fn solid(&self) -> SolidId {
        self.brep
            .solid_ids()
            .next()
            .expect("a part is built with one solid")
    }

    /// The faces of the solid, in the order they were built.
    pub fn face_ids(&self) -> Vec<FaceId> {
        self.brep
            .solid(self.solid())
            .shells
            .iter()
            .flat_map(|s| self.brep.shell(*s).faces.iter().copied())
            .collect()
    }

    /// The face tags, in the order the faces were built.
    pub fn tags(&self) -> Vec<&str> {
        self.face_ids()
            .into_iter()
            .filter_map(|f| self.brep.face(f).tag.as_deref())
            .collect()
    }

    /// The face tagged `tag`.
    pub fn face(&self, tag: &str) -> Option<FaceId> {
        self.face_ids()
            .into_iter()
            .find(|f| self.brep.face(*f).tag.as_deref() == Some(tag))
    }
}

/// The frame of a part on the global axes: origin at 0, `x` along `+X`, `z` along `+Z`.
pub fn axis_frame() -> Frame {
    let v = |x: f64, y: f64, z: f64| Vector3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    Frame {
        origin: Point3::default(),
        x_axis: v(1.0, 0.0, 0.0),
        z_axis: v(0.0, 0.0, 1.0),
    }
}

/// The shape of a disc's front or of a capped disc's cap face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Profile {
    /// A plane normal to the axis.
    Flat,
    /// A sphere centred on the axis, `radius` from the face's vertex to the centre along `+z`: positive when
    /// the centre is on the `+z` side of the vertex, negative on the `-z` side.
    Sphere {
        /// The signed radius of curvature.
        radius: Length,
    },
}

/// A small disc imprinted in a [`Disc`]'s back, a face of its own for a mount to name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pad {
    /// The distance of the pad's centre from the axis.
    pub radial: Length,
    /// The angle of the pad's centre from the frame's `x`, about `z`.
    pub azimuth: Angle,
    /// The pad's radius.
    pub radius: Length,
}

/// A disc whose front face, flat or spherical, has its vertex at the frame's origin and faces `-z`, with a
/// flat back on `z = thickness` and optional pads imprinted in the back.
#[derive(Debug, Clone, PartialEq)]
pub struct Disc {
    /// The part's name.
    pub name: String,
    /// Where the part is.
    pub frame: Frame,
    /// The disc's radius.
    pub radius: Length,
    /// The thickness on the axis.
    pub thickness: Length,
    /// The front face's shape.
    pub front: Profile,
    /// The front face's tag; `None` is `<name>:front`.
    pub front_tag: Option<String>,
    /// Pads imprinted in the back, tagged `<name>:pad<k>` in this order.
    pub pads: Vec<Pad>,
}

/// One cap face of a [`CappedDisc`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapFace {
    /// The face's shape.
    pub profile: Profile,
    /// The radius from the axis the sphere runs to; `None` runs it to the rim. Short of the rim, a flat
    /// annulus (a seat) joins the sphere to the rim. A flat face takes `None`.
    pub cap_radius: Option<Length>,
}

/// A disc with a cap on each side: the front cap's vertex at the frame's origin, facing `-z`, the back cap's
/// vertex at `z = thickness`, and a cylindrical rim.
#[derive(Debug, Clone, PartialEq)]
pub struct CappedDisc {
    /// The part's name.
    pub name: String,
    /// Where the part is.
    pub frame: Frame,
    /// The rim's radius.
    pub radius: Length,
    /// The distance between the two vertices, on the axis.
    pub thickness: Length,
    /// The cap at `z = 0`.
    pub front: CapFace,
    /// The cap at `z = thickness`.
    pub back: CapFace,
    /// The front cap's tag; `None` is `<name>:front`.
    pub front_tag: Option<String>,
    /// The back cap's tag; `None` is `<name>:back`.
    pub back_tag: Option<String>,
}

/// One step of a barrel's bore.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoreStep {
    /// The bore's radius over this step.
    pub radius: Length,
    /// The step's length along the axis.
    pub length: Length,
}

/// A barrel: a tube with a stepped bore, from `z = 0` (`end0`) to the sum of the steps' lengths (`end1`).
#[derive(Debug, Clone, PartialEq)]
pub struct Barrel {
    /// The part's name.
    pub name: String,
    /// Where the part is.
    pub frame: Frame,
    /// The outer radius.
    pub outer_radius: Length,
    /// The bore's steps from `end0` to `end1`; neighbours differ in radius, and the shoulder between steps
    /// `k` and `k + 1` is the seat `<name>:seat<k>`.
    pub bore: Vec<BoreStep>,
}

/// A ring of rectangular cross-section, from `z = 0` (`end0`) to `z = length` (`end1`): a spacer or a retainer.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    /// The part's name.
    pub name: String,
    /// Where the part is.
    pub frame: Frame,
    /// The inner radius.
    pub inner_radius: Length,
    /// The outer radius.
    pub outer_radius: Length,
    /// The length along the axis.
    pub length: Length,
}

/// A part to build.
#[derive(Debug, Clone, PartialEq)]
pub enum PartSpec {
    /// A disc.
    Disc(Disc),
    /// A disc with a cap on each side.
    CappedDisc(CappedDisc),
    /// A barrel.
    Barrel(Barrel),
    /// A spacer: a ring between two parts' seats.
    Spacer(Ring),
    /// A retainer: a ring that holds a part against its seat.
    Retainer(Ring),
}

impl PartSpec {
    /// The part's name.
    pub fn name(&self) -> &str {
        match self {
            PartSpec::Disc(p) => &p.name,
            PartSpec::CappedDisc(p) => &p.name,
            PartSpec::Barrel(p) => &p.name,
            PartSpec::Spacer(p) | PartSpec::Retainer(p) => &p.name,
        }
    }

    /// Builds the part; `checker` goes to the `BrepBuilder` (pass `rumi_validate::BrepChecks`).
    ///
    /// # Errors
    /// See [`PartError`].
    pub fn build(&self, checker: impl BrepChecker + 'static) -> Result<Part, PartError> {
        match self {
            PartSpec::Disc(p) => p.build(checker),
            PartSpec::CappedDisc(p) => p.build(checker),
            PartSpec::Barrel(p) => p.build(checker),
            PartSpec::Spacer(p) | PartSpec::Retainer(p) => p.build(checker),
        }
    }
}

/// The checks every part shares, with the part's name for the errors.
struct Checked<'a> {
    name: &'a str,
}

impl<'a> Checked<'a> {
    /// A name is the prefix of the part's tags: not empty, without `:`, and not `brep`, whose tags mean an
    /// untagged face (`CONVENTIONS.md`, Meshes).
    fn new(name: &'a str) -> Result<Self, PartError> {
        let c = Self { name };
        if name.is_empty() || name.contains(':') || name == "brep" {
            return Err(c.bad(format!(
                "name {name:?} is empty, holds ':' or is the reserved 'brep'"
            )));
        }
        Ok(c)
    }

    /// The tag the caller gave a face (`what`), or `<name>:<face>`: a given tag is not empty and does not
    /// start with `brep:`, which names an untagged face.
    fn tag(&self, what: &str, given: Option<&str>, face: &str) -> Result<String, PartError> {
        match given {
            None => Ok(format!("{}:{face}", self.name)),
            Some(t) if t.is_empty() || t.starts_with("brep:") => Err(self.bad(format!(
                "{what} {t:?} is empty or starts with the reserved 'brep:'"
            ))),
            Some(t) => Ok(t.to_string()),
        }
    }

    fn bad(&self, detail: String) -> PartError {
        PartError::Parameter {
            part: self.name.to_string(),
            detail,
        }
    }

    /// `value` in mm, finite and above zero.
    fn positive(&self, what: &str, value: Length) -> Result<f64, PartError> {
        let v = value.value();
        if v.is_finite() && v > 0.0 {
            Ok(v)
        } else {
            Err(self.bad(format!("{what} {v} mm is not finite and above zero")))
        }
    }

    fn axes(&self, frame: &Frame) -> Result<Axes, PartError> {
        Axes::new(frame).map_err(|detail| self.bad(detail))
    }

    /// The height, above its vertex, at which a sphere of signed `radius` meets the circle of radius `a`:
    /// positive when the centre is above the vertex. A cap of 45 degrees or more is `NotImplemented`.
    fn sag(&self, what: &str, radius: Length, a: f64) -> Result<f64, PartError> {
        let r = radius.value();
        if !(r.is_finite() && r.abs() > a) {
            return Err(self.bad(format!(
                "{what} radius of curvature {r} mm does not reach the face's edge at {a} mm"
            )));
        }
        if a / r.abs() >= CAP_HALF_ANGLE_LIMIT_DEG.to_radians().sin() {
            return Err(PartError::NotImplemented {
                what: CAP_TOO_STEEP,
            });
        }
        Ok(r.signum() * (r.abs() - (r * r - a * a).sqrt()))
    }
}

/// One front, back or cap face ready to build: its rim circle's radius and height, and its sphere if it has one.
struct Shaped {
    /// The radius the face runs to.
    reach: f64,
    /// The height of the face's edge.
    edge: f64,
    /// The sphere's centre height and signed radius; `None` for a flat face.
    sphere: Option<(f64, f64)>,
}

impl Shaped {
    fn new(
        c: &Checked,
        what: &str,
        profile: Profile,
        vertex: f64,
        reach: f64,
    ) -> Result<Self, PartError> {
        Ok(match profile {
            Profile::Flat => Self {
                reach,
                edge: vertex,
                sphere: None,
            },
            Profile::Sphere { radius } => Self {
                reach,
                edge: vertex + c.sag(what, radius, reach)?,
                sphere: Some((vertex + radius.value(), radius.value())),
            },
        })
    }

    /// Adds the face over `rim`, its outward normal with a `+z` part (`facing_up`) or a `-z` part.
    fn build(
        &self,
        r: &mut Revolve,
        rim: &Circle,
        facing_up: bool,
        tag: String,
    ) -> Result<(), PartError> {
        match self.sphere {
            None => r.plane(self.edge, facing_up, rim, &[], tag),
            // The apex (the vertex) is above the centre when the signed radius is negative.
            Some((centre, radius)) => {
                r.cap(rim, centre, radius.abs(), radius < 0.0, facing_up, tag)
            }
        }
    }
}

impl Disc {
    /// The front face's tag: `front_tag`, or `<name>:front`.
    pub fn front_face_tag(&self) -> String {
        self.front_tag
            .clone()
            .unwrap_or_else(|| format!("{}:front", self.name))
    }

    /// Builds the disc; `checker` goes to the `BrepBuilder`.
    ///
    /// # Errors
    /// [`PartError::Parameter`] for a name, radius, thickness, sphere, tag or pad no disc can have (a pad must
    /// lie inside the rim and clear of every other pad; a tag must not repeat another face's);
    /// [`PartError::NotImplemented`] for a cap of 45 degrees or more.
    pub fn build(&self, checker: impl BrepChecker + 'static) -> Result<Part, PartError> {
        let c = Checked::new(&self.name)?;
        let a = c.positive("radius", self.radius)?;
        let t = c.positive("thickness", self.thickness)?;
        let front_tag = c.tag("front_tag", self.front_tag.as_deref(), "front")?;
        let front = Shaped::new(&c, "front face", self.front, 0.0, a)?;
        if front.edge >= t {
            return Err(c.bad(format!(
                "edge thickness {} mm is not above zero",
                t - front.edge
            )));
        }
        let mut pads: Vec<([f64; 2], f64)> = Vec::with_capacity(self.pads.len());
        for (k, pad) in self.pads.iter().enumerate() {
            let p = c.positive(&format!("pad {k} radius"), pad.radius)?;
            let (rho, phi) = (pad.radial.value(), pad.azimuth.value());
            if !(rho.is_finite() && rho >= 0.0 && phi.is_finite() && rho + p < a) {
                return Err(c.bad(format!(
                    "pad {k} at {rho} mm from the axis, radius {p} mm, is not inside the rim at {a} mm"
                )));
            }
            let centre = [rho * phi.cos(), rho * phi.sin()];
            if let Some(j) = pads
                .iter()
                .position(|(o, q)| (o[0] - centre[0]).hypot(o[1] - centre[1]) <= p + q)
            {
                return Err(c.bad(format!("pad {k} touches or overlaps pad {j}")));
            }
            pads.push((centre, p));
        }
        let mut r = Revolve::new(&self.name, c.axes(&self.frame)?, checker);
        let rim_front = r.circle([0.0; 2], a, front.edge, DISC_RIM_ARCS)?;
        let rim_back = r.circle([0.0; 2], a, t, DISC_RIM_ARCS)?;
        front.build(&mut r, &rim_front, false, front_tag)?;
        r.cylinder(&rim_front, &rim_back, true, |k| {
            format!("{}:rim{k}", self.name)
        })?;
        let mut holes = Vec::with_capacity(pads.len());
        for (centre, p) in &pads {
            holes.push(r.circle(*centre, *p, t, 1)?);
        }
        let inner: Vec<&Circle> = holes.iter().collect();
        r.plane(t, true, &rim_back, &inner, format!("{}:back", self.name))?;
        for (k, hole) in holes.iter().enumerate() {
            r.plane(t, true, hole, &[], format!("{}:pad{k}", self.name))?;
        }
        r.finish(0)
    }
}

impl CappedDisc {
    /// The front cap's tag: `front_tag`, or `<name>:front`.
    pub fn front_face_tag(&self) -> String {
        self.front_tag
            .clone()
            .unwrap_or_else(|| format!("{}:front", self.name))
    }

    /// The back cap's tag: `back_tag`, or `<name>:back`.
    pub fn back_face_tag(&self) -> String {
        self.back_tag
            .clone()
            .unwrap_or_else(|| format!("{}:back", self.name))
    }

    /// Builds the capped disc; `checker` goes to the `BrepBuilder`.
    ///
    /// # Errors
    /// [`PartError::Parameter`] for a name, radius, thickness, cap radius, sphere or tag no capped disc can
    /// have (a tag must not repeat another face's), or an edge thickness that is not above zero;
    /// [`PartError::NotImplemented`] for a cap of 45 degrees or more.
    pub fn build(&self, checker: impl BrepChecker + 'static) -> Result<Part, PartError> {
        let c = Checked::new(&self.name)?;
        let rim = c.positive("radius", self.radius)?;
        let ct = c.positive("thickness", self.thickness)?;
        let front_tag = c.tag("front_tag", self.front_tag.as_deref(), "front")?;
        let back_tag = c.tag("back_tag", self.back_tag.as_deref(), "back")?;
        let cap_radius = |what: &str, face: &CapFace| -> Result<f64, PartError> {
            let Some(a) = face.cap_radius else {
                return Ok(rim);
            };
            let a = c.positive(&format!("{what} cap radius"), a)?;
            if a > rim {
                return Err(c.bad(format!(
                    "{what} cap radius {a} mm is beyond the radius {rim} mm"
                )));
            }
            if face.profile == Profile::Flat && a < rim {
                return Err(c.bad(format!(
                    "{what} cap radius {a} mm: a flat face runs to the rim and takes no cap radius"
                )));
            }
            Ok(a)
        };
        let front = Shaped::new(
            &c,
            "front",
            self.front.profile,
            0.0,
            cap_radius("front", &self.front)?,
        )?;
        let back = Shaped::new(
            &c,
            "back",
            self.back.profile,
            ct,
            cap_radius("back", &self.back)?,
        )?;
        if front.edge >= back.edge {
            return Err(c.bad(format!(
                "edge thickness {} mm is not above zero",
                back.edge - front.edge
            )));
        }
        let mut r = Revolve::new(&self.name, c.axes(&self.frame)?, checker);
        // Front: the cap, then its seat when the sphere stops short of the rim.
        let front_edge = r.circle([0.0; 2], front.reach, front.edge, 1)?;
        front.build(&mut r, &front_edge, false, front_tag)?;
        let front_rim = if front.reach < rim {
            let outer = r.circle([0.0; 2], rim, front.edge, 1)?;
            r.plane(
                front.edge,
                false,
                &outer,
                &[&front_edge],
                format!("{}:seat0", self.name),
            )?;
            outer
        } else {
            front_edge
        };
        let back_edge = r.circle([0.0; 2], back.reach, back.edge, 1)?;
        let back_rim = if back.reach < rim {
            Some(r.circle([0.0; 2], rim, back.edge, 1)?)
        } else {
            None
        };
        r.cylinder(
            &front_rim,
            back_rim.as_ref().unwrap_or(&back_edge),
            true,
            |_| format!("{}:rim", self.name),
        )?;
        if let Some(outer) = &back_rim {
            r.plane(
                back.edge,
                true,
                outer,
                &[&back_edge],
                format!("{}:seat1", self.name),
            )?;
        }
        back.build(&mut r, &back_edge, true, back_tag)?;
        r.finish(0)
    }
}

/// A tube from `z = 0` with a stepped bore: `steps` are `(radius, length)` from the lower end; `bore(k)` and
/// `seat(k)` name the faces.
fn tube(
    c: &Checked,
    frame: &Frame,
    outer: f64,
    steps: &[(f64, f64)],
    bore: impl Fn(usize) -> String,
    checker: impl BrepChecker + 'static,
) -> Result<Part, PartError> {
    let name = c.name;
    let mut r = Revolve::new(name, c.axes(frame)?, checker);
    let length: f64 = steps.iter().map(|s| s.1).sum();
    let outer_lower = r.circle([0.0; 2], outer, 0.0, 1)?;
    let outer_upper = r.circle([0.0; 2], outer, length, 1)?;
    // Each step's lower and upper circle.
    let mut circles: Vec<(Circle, Circle)> = Vec::with_capacity(steps.len());
    let mut z = 0.0;
    for (k, &(radius, l)) in steps.iter().enumerate() {
        // The last step ends on the outer wall's upper circle's height exactly, whatever the sum's rounding.
        let top = if k + 1 == steps.len() { length } else { z + l };
        circles.push((
            r.circle([0.0; 2], radius, z, 1)?,
            r.circle([0.0; 2], radius, top, 1)?,
        ));
        z = top;
    }
    let (first, last) = (&circles[0].0, &circles[circles.len() - 1].1);
    r.plane(0.0, false, &outer_lower, &[first], format!("{name}:end0"))?;
    r.cylinder(&outer_lower, &outer_upper, true, |_| {
        format!("{name}:outer")
    })?;
    r.plane(length, true, &outer_upper, &[last], format!("{name}:end1"))?;
    for (k, (lower, upper)) in circles.iter().enumerate() {
        r.cylinder(lower, upper, false, |_| bore(k))?;
        if let Some((next, _)) = circles.get(k + 1) {
            // A bore that widens upward leaves a shoulder facing up; one that narrows, a shoulder facing down.
            let tag = format!("{name}:seat{k}");
            if next.radius > upper.radius {
                r.plane(upper.z, true, next, &[upper], tag)?;
            } else {
                r.plane(upper.z, false, upper, &[next], tag)?;
            }
        }
    }
    r.finish(1)
}

impl Barrel {
    /// Builds the barrel; `checker` goes to the `BrepBuilder`.
    ///
    /// # Errors
    /// [`PartError::Parameter`] for a name, an outer radius or a bore no barrel can have: no step, a step
    /// whose radius is not inside the outer radius or whose length is not above zero, or two neighbouring
    /// steps of one radius.
    pub fn build(&self, checker: impl BrepChecker + 'static) -> Result<Part, PartError> {
        let c = Checked::new(&self.name)?;
        let outer = c.positive("outer radius", self.outer_radius)?;
        if self.bore.is_empty() {
            return Err(c.bad("bore: no step".to_string()));
        }
        let mut steps = Vec::with_capacity(self.bore.len());
        for (k, step) in self.bore.iter().enumerate() {
            let radius = c.positive(&format!("bore step {k} radius"), step.radius)?;
            let length = c.positive(&format!("bore step {k} length"), step.length)?;
            if radius >= outer {
                return Err(c.bad(format!(
                    "bore step {k} radius {radius} mm is not inside the outer radius {outer} mm"
                )));
            }
            if steps.last().is_some_and(|&(r, _)| r == radius) {
                return Err(c.bad(format!(
                    "bore step {k} has the radius of step {}: join them into one step",
                    k - 1
                )));
            }
            steps.push((radius, length));
        }
        let name = &self.name;
        tube(
            &c,
            &self.frame,
            outer,
            &steps,
            |k| format!("{name}:bore{k}"),
            checker,
        )
    }
}

impl Ring {
    /// Builds the ring; `checker` goes to the `BrepBuilder`.
    ///
    /// # Errors
    /// [`PartError::Parameter`] for a name, a radius or a length no ring can have (the inner radius must be
    /// inside the outer).
    pub fn build(&self, checker: impl BrepChecker + 'static) -> Result<Part, PartError> {
        let c = Checked::new(&self.name)?;
        let outer = c.positive("outer radius", self.outer_radius)?;
        let inner = c.positive("inner radius", self.inner_radius)?;
        let length = c.positive("length", self.length)?;
        if inner >= outer {
            return Err(c.bad(format!(
                "inner radius {inner} mm is not inside the outer radius {outer} mm"
            )));
        }
        let name = &self.name;
        tube(
            &c,
            &self.frame,
            outer,
            &[(inner, length)],
            |_| format!("{name}:inner"),
            checker,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given the cap limit; when its error text is read; then it states the limit's value, so the two cannot
    /// drift apart.
    /// oracle: spec E4-18 (Errors: a sphere cap of 45 degrees or more is `NotImplemented`)
    #[test]
    fn the_cap_error_states_the_limit() {
        assert!(
            CAP_TOO_STEEP.contains(&format!("half-angle {CAP_HALF_ANGLE_LIMIT_DEG} degrees")),
            "{CAP_TOO_STEEP}"
        );
    }
}
