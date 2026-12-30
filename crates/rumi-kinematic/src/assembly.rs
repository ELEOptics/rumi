//! Rigid parts on seats: each part's motion under temperature and gravity within its clearances
//! (ADR-0061; roadmap R15).
//!
//! # Model
//!
//! An [`Assembly`] is a list of rigid [`Part`]s, one of them the ground, and the [`Joint`]s between
//! them, all given by value. A part grows uniformly about its datum by the strain
//! `alpha (T - T_ref)` and moves as a rigid body: a small translation `t` of its datum and a small
//! rotation vector `w`, so that a point `p` of it is displaced by
//!
//! ```text
//! u(p) = t + w x (p - datum) + alpha (T - T_ref) (p - datum)
//! ```
//!
//! The ground grows and does not move. A joint is a point `at` and a unit `normal` from part `b`'s
//! material into part `a`'s; to first order its gap changes by `normal · (u_a(at) - u_b(at))`. Sliding
//! along the surfaces does not change the gap to first order, so the nominal point and normal are used
//! throughout. A [`JointKind::Contact`] keeps its gap shut (a seat point; bilateral in the solve); a
//! [`JointKind::Clearance`] has a nominal gap that may close and may not go negative under load.
//!
//! # Solve
//!
//! [`solve`] works on the twists of the parts that are not the ground, translations in mm and
//! rotations multiplied by a characteristic length (the largest distance from a datum to a point of a
//! joint or a load), so that every coefficient is of order one. Every decision uses one floor,
//! `rumi_core::tolerance::KINEMATIC_RANK`, times the quantity's own scale.
//!
//! 1. **Contacts.** The contact equations `J x = -h` (`h` the thermal gap change) are factored by
//!    Gram-Schmidt on their rows with pivoting, which gives the rank, a particular solution (the one
//!    of least length, so with no part along any free motion) and an orthonormal basis of the free
//!    motions (the null space). A dependent contact whose equation the particular solution does not
//!    satisfy is an over-constraint: the solve fails and names the contacts.
//! 2. **Clearances the temperatures close.** If some clearance is negative at the particular
//!    solution, the free motions are moved, along the steepest path, until the deepest negative gap is
//!    as shallow as possible (the same iteration as step 3 on one more unknown, that depth; the path's
//!    end is not the least movement that reaches that depth). A depth of zero means
//!    a wall has only pushed the part aside. A depth above zero is an interference: the clearances at
//!    that depth are reported with it, held shut at it from then on (the part is gripped, so it does
//!    not cross them under load), and the step repeats for what is left. The stress of the fit is the
//!    caller's to work out (`margins::shrink_fit`); nothing here is rigid-body about it.
//! 3. **Loads.** Each part's weight at its centre of mass and the preloads give a generalised force
//!    along each free motion. A free motion with no force along it stays where it is. A driven one
//!    moves until clearances close: the linear program "lower the load's potential subject to gaps
//!    not below zero", solved by gradient projection on an active set (move along the projected
//!    force until the next gap closes; stop when closed gaps balance the force, each pushing; release
//!    a gap that would pull). A driven motion that no clearance stops fails the solve.
//! 4. **Reactions.** The normal force in each contact, held clearance and closed clearance follows
//!    from equilibrium with the loads. It is unique when the mount is statically determinate; when
//!    joints are redundant it is the set of forces of least length (the even share), which is a
//!    convention, not the elastic answer. If that set has a joint pull, the set of least length among
//!    those in which every shut joint pushes is given instead (a shut clearance that carried nothing
//!    may carry in it). Only when no such set exists is a contact's reaction tensile: it is reported
//!    ([`Reaction::in_tension`]) and not released, the result then says the seat has lifted, and the
//!    motion is that of a part still seated.
//!
//! Limits: first order only (small motions on nominal geometry), no friction, rigid parts.

use rumi_core::tolerance::KINEMATIC_RANK;
use rumi_core::units::Angle;
use rumi_core::{Acceleration, Cte, Error, Force, Length, Mass, Point3, Temperature, Vector3};

use crate::linalg::{Settled, add_scaled, dot, least_within, norm, null_space, row_space, settle};

type V3 = [f64; 3];

fn failed(detail: String) -> Error {
    Error::Failed {
        what: "kinematic",
        detail,
    }
}

fn of_point(p: Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn of_vector(v: Vector3) -> V3 {
    [v.x.value(), v.y.value(), v.z.value()]
}

fn to_point(v: V3) -> Point3 {
    Point3 {
        x: Length::new(v[0]),
        y: Length::new(v[1]),
        z: Length::new(v[2]),
    }
}

fn to_vector(v: V3) -> Vector3 {
    Vector3 {
        x: Length::new(v[0]),
        y: Length::new(v[1]),
        z: Length::new(v[2]),
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scaled(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// The unit vector along `v`; `None` when `v` is zero or not finite.
fn unit(v: V3) -> Option<V3> {
    let length = norm(&v);
    (length.is_finite() && length > 0.0).then(|| scaled(v, 1.0 / length))
}

fn finite(v: V3) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// A rigid part. It grows uniformly about `datum` with the temperature and moves as a rigid body.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The part's name, used in errors.
    pub name: String,
    /// The point the part grows about, and the point its translation is reported at.
    pub datum: Point3,
    /// The part's coefficient of thermal expansion.
    pub alpha: Cte,
    /// The part's mass; its weight is this times the load case's gravity.
    pub mass: Mass,
    /// Where the weight acts.
    pub centre_of_mass: Point3,
}

/// What a [`Joint`] does to its gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JointKind {
    /// A seat point: the gap along the normal stays shut. Bilateral in the solve; a reaction that
    /// turns out tensile is reported, not released.
    Contact,
    /// A clearance: the gap is `gap` at the reference temperature, may close, and does not go
    /// negative under load.
    Clearance {
        /// The nominal gap, above zero.
        gap: Length,
    },
}

/// A point where two parts meet or nearly meet.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// The joint's name, used in errors.
    pub name: String,
    /// The part on the side the normal points into (index into [`Assembly::parts`]).
    pub a: usize,
    /// The part on the side the normal points out of.
    pub b: usize,
    /// Where the two surfaces meet (for a clearance, a point of either surface: the gap is small).
    pub at: Point3,
    /// The direction from `b`'s material into `a`'s, normal to the surfaces. Any length above zero;
    /// only the direction is read.
    pub normal: Vector3,
    /// Whether the gap is held shut or is a clearance.
    pub kind: JointKind,
}

/// Rigid parts and the joints between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Assembly {
    /// The parts; joints, loads and results name them by index.
    pub parts: Vec<Part>,
    /// The part that does not move (it still grows about its datum).
    pub ground: usize,
    /// The joints; results name them by index.
    pub joints: Vec<Joint>,
}

/// A circle in space: where a ring seat or a bore lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    /// The circle's centre.
    pub centre: Point3,
    /// The circle's axis, normal to its plane. Any length above zero; only the direction is read.
    pub axis: Vector3,
    /// The circle's radius.
    pub radius: Length,
}

/// The surface of the seated part where a ring seat touches it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeatSurface {
    /// A flat normal to the circle's axis: every contact's normal is the axis.
    Flat,
    /// A sphere: every contact's normal lies along the sphere's radius at that contact.
    Sphere {
        /// The sphere's centre of curvature.
        centre: Point3,
        /// Whether the surface is convex toward the seat (the seated part's material is on the
        /// centre's side of the surface) or concave toward it.
        convex: bool,
    },
}

/// Points equally spaced round a circle, each with the outward radial unit vector there. The first is
/// in the direction, normal to the axis, of the coordinate axis the circle's axis is least along (+x
/// for an axis along z); the rest follow counter-clockwise seen with the axis toward the viewer.
fn round(circle: Circle, count: usize, what: &str) -> Result<Vec<(V3, V3)>, Error> {
    round_from(circle, count, what, None)
}

/// [`round`] with the first point toward `toward`, when given.
fn round_from(
    circle: Circle,
    count: usize,
    what: &str,
    toward: Option<V3>,
) -> Result<Vec<(V3, V3)>, Error> {
    let centre = of_point(circle.centre);
    let radius = circle.radius.value();
    let axis = unit(of_vector(circle.axis))
        .ok_or_else(|| failed(format!("{what}: the circle's axis has no direction")))?;
    if !(finite(centre) && radius.is_finite() && radius > 0.0) {
        return Err(failed(format!(
            "{what}: the circle needs a finite centre and a radius above zero, got {radius} mm"
        )));
    }
    let mut least = 0;
    for i in 1..3 {
        if axis[i].abs() < axis[least].abs() {
            least = i;
        }
    }
    let mut first = [0.0; 3];
    first[least] = 1.0;
    add_scaled(&mut first, -axis[least], &axis);
    // the least component of a unit vector is at most 1/sqrt(3), so `first` is at least sqrt(2/3) long
    let first = match toward {
        None => scaled(first, 1.0 / norm(&first)),
        Some(toward) => {
            let along: f64 = (0..3).map(|i| toward[i] * axis[i]).sum();
            let mut across = toward;
            add_scaled(&mut across, -along, &axis);
            // Along the axis what is left is rounding, whose direction means nothing.
            let least = KINEMATIC_RANK.ratio().value() * norm(&toward);
            unit(across)
                .filter(|_| finite(toward) && norm(&across) > least)
                .ok_or_else(|| {
                    failed(format!(
                        "{what}: the direction of the first contact must be finite and not along the circle's axis"
                    ))
                })?
        }
    };
    let second = cross(axis, first);
    Ok((0..count)
        .map(|k| {
            let angle = std::f64::consts::TAU * k as f64 / count as f64;
            let (sin, cos) = angle.sin_cos();
            let radial = [
                cos * first[0] + sin * second[0],
                cos * first[1] + sin * second[1],
                cos * first[2] + sin * second[2],
            ];
            let mut at = centre;
            add_scaled(&mut at, radius, &radial);
            (at, radial)
        })
        .collect())
}

/// A ring seat: part `a` rests on part `b` along `circle`, as three contacts 120 degrees apart, named
/// `<name>/0` to `<name>/2`. The first is toward +x for a circle whose axis is z (in general, in the
/// direction, normal to the axis, of the coordinate axis the circle's axis is least along); the others
/// follow counter-clockwise seen with the axis toward the viewer.
///
/// On a [`SeatSurface::Flat`] the normals are the circle's axis, which must point from `b` into `a`.
/// On a [`SeatSurface::Sphere`] each normal lies along the sphere's radius at its contact, toward the
/// centre of curvature when the surface is convex toward the seat and away from it when concave.
///
/// # Errors
/// `Error::Failed` (`what: "kinematic"`) when the circle has no axis or no radius, or a contact of a
/// spherical seat falls on the sphere's centre.
pub fn ring_seat(
    name: &str,
    a: usize,
    b: usize,
    circle: Circle,
    surface: SeatSurface,
) -> Result<Vec<Joint>, Error> {
    seat(name, a, b, circle, surface, None)
}

/// [`ring_seat`] with its first contact toward `first`: the direction from the circle's centre, of which only the part normal to the
/// circle's axis counts. Three contacts stand for a whole ring, so where they are is a choice: turn them to see how much a result
/// depends on it.
///
/// # Errors
/// [`ring_seat`]'s, and `Error::Failed` (`what: "kinematic"`) for a `first` that is not finite or is along the axis.
pub fn ring_seat_toward(
    name: &str,
    a: usize,
    b: usize,
    circle: Circle,
    surface: SeatSurface,
    first: Vector3,
) -> Result<Vec<Joint>, Error> {
    seat(name, a, b, circle, surface, Some(of_vector(first)))
}

fn seat(
    name: &str,
    a: usize,
    b: usize,
    circle: Circle,
    surface: SeatSurface,
    first: Option<V3>,
) -> Result<Vec<Joint>, Error> {
    let points = round_from(circle, 3, name, first)?;
    let axis = unit(of_vector(circle.axis))
        .ok_or_else(|| failed(format!("{name}: the circle's axis has no direction")))?;
    points
        .into_iter()
        .enumerate()
        .map(|(k, (at, _))| {
            let normal = match surface {
                SeatSurface::Flat => axis,
                SeatSurface::Sphere { centre, convex } => {
                    let inward = unit(sub(of_point(centre), at)).ok_or_else(|| {
                        failed(format!(
                            "{name}: a contact lies on the sphere's centre of curvature"
                        ))
                    })?;
                    if convex { inward } else { scaled(inward, -1.0) }
                }
            };
            Ok(Joint {
                name: format!("{name}/{k}"),
                a,
                b,
                at: to_point(at),
                normal: to_vector(normal),
                kind: JointKind::Contact,
            })
        })
        .collect()
}

/// A bore: part `a` sits inside part `b`'s bore along `circle` with the radial clearance `gap`, as
/// `facets` clearances equally spaced round the circle, named `<name>/0` onward, the first toward +x
/// for a circle whose axis is z. Each normal is radial, toward the axis.
///
/// The facets stand for the circle: between two of them the part can travel `gap / cos(pi / facets)`,
/// so more facets follow the circle more closely.
///
/// # Errors
/// `Error::Failed` (`what: "kinematic"`) for fewer than three facets (they would not close round the
/// part), a circle with no axis or radius, or a gap that is not above zero.
pub fn bore(
    name: &str,
    a: usize,
    b: usize,
    circle: Circle,
    gap: Length,
    facets: usize,
) -> Result<Vec<Joint>, Error> {
    if facets < 3 {
        return Err(failed(format!(
            "{name}: a bore needs at least three facets to close round the part, got {facets}"
        )));
    }
    if !(gap.value().is_finite() && gap.value() > 0.0) {
        return Err(failed(format!(
            "{name}: a bore needs a clearance above zero, got {} mm",
            gap.value()
        )));
    }
    Ok(round(circle, facets, name)?
        .into_iter()
        .enumerate()
        .map(|(k, (at, radial))| Joint {
            name: format!("{name}/{k}"),
            a,
            b,
            at: to_point(at),
            normal: to_vector(scaled(radial, -1.0)),
            kind: JointKind::Clearance { gap },
        })
        .collect())
}

/// A force that presses part `a` onto part `b`: `force` on `a` along `direction` at `at`, and the
/// same force reversed on `b` at the same point (a retainer, a spring).
#[derive(Debug, Clone, PartialEq)]
pub struct Preload {
    /// The preload's name, used in errors.
    pub name: String,
    /// The part pressed.
    pub a: usize,
    /// The part it is pressed onto, which takes the reaction.
    pub b: usize,
    /// Where the force acts.
    pub at: Point3,
    /// The direction `a` is pushed in. Any length above zero; only the direction is read.
    pub direction: Vector3,
    /// The force's size.
    pub force: Force,
}

/// The temperatures and loads of one case.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadCase {
    /// The temperature at which the assembly has its nominal geometry.
    pub reference: Temperature,
    /// Each part's temperature, in the order of [`Assembly::parts`].
    pub temperatures: Vec<Temperature>,
    /// Gravity's acceleration, by component in the global frame.
    pub gravity: [Acceleration; 3],
    /// The preloads.
    pub preloads: Vec<Preload>,
}

/// A small rigid motion of one part.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motion {
    /// The translation of the part's datum.
    pub translation: [Length; 3],
    /// The rotation vector (axis times angle), about the datum.
    pub rotation: [Angle; 3],
}

/// A motion the joints leave free and no load drives: one twist per part (the ground's is zero),
/// moving together. Its size has no meaning: it is a unit vector in the solve's scaled unknowns
/// (translations in mm, rotations times the characteristic length).
#[derive(Debug, Clone, PartialEq)]
pub struct FreeMotion {
    /// The twist of each part, in the order of [`Assembly::parts`].
    pub twists: Vec<Motion>,
}

/// The normal force a joint carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reaction {
    /// The joint, by index into [`Assembly::joints`].
    pub joint: usize,
    /// The force on part `a` along the joint's normal: above zero when the parts press together. For
    /// a clearance held at an interference it is the loads' share only, not the fit's own pressure.
    pub force: Force,
    /// A contact whose force is tensile: the parts would separate there, and the solve has not let
    /// them. Never set for a clearance.
    pub in_tension: bool,
}

/// A clearance the temperatures make negative whatever the free motions do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interference {
    /// The joint, by index into [`Assembly::joints`].
    pub joint: usize,
    /// How far the two surfaces would overlap as rigid bodies.
    pub depth: Length,
}

/// What [`solve`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// Each part's rigid motion, in the order of [`Assembly::parts`]; the ground's is zero.
    pub motions: Vec<Motion>,
    /// The motions left free: no joint holds them and no load drives them. Empty for a mount that is
    /// kinematic or over-constrained.
    pub free_motions: Vec<FreeMotion>,
    /// The force in every contact, every clearance held at an interference and every clearance the
    /// loads closed, in joint order.
    pub reactions: Vec<Reaction>,
    /// The clearances whose gap is shut in the result, by index into [`Assembly::joints`].
    pub closed: Vec<usize>,
    /// The clearances the temperatures make negative.
    pub interferences: Vec<Interference>,
    /// Each part's datum and thermal strain, for [`Solution::displacement`].
    growth: Vec<(V3, f64)>,
}

impl Solution {
    /// The displacement of the point `at` of part `part`: its growth about the datum plus the
    /// part's rigid motion.
    ///
    /// # Errors
    /// `Error::Failed` (`what: "kinematic"`) when `part` is not a part of the assembly solved.
    pub fn displacement(&self, part: usize, at: Point3) -> Result<[Length; 3], Error> {
        let (Some(motion), Some(&(datum, strain))) =
            (self.motions.get(part), self.growth.get(part))
        else {
            return Err(failed(format!(
                "part {part} is not one of the {} parts",
                self.motions.len()
            )));
        };
        let arm = sub(of_point(at), datum);
        let turned = cross(motion.rotation.map(Angle::value), arm);
        let moved = motion.translation.map(Length::value);
        Ok([0, 1, 2].map(|i| Length::new(moved[i] + turned[i] + strain * arm[i])))
    }
}

/// The assembly and load case as the scaled linear system.
struct Model {
    /// The first of each part's six unknowns; `None` for the ground.
    column: Vec<Option<usize>>,
    unknowns: usize,
    /// The characteristic length, mm: rotations are multiplied by it.
    length: f64,
    /// Each joint's gap change per unit of the unknowns.
    rows: Vec<Vec<f64>>,
    /// Each joint's gap change from the temperatures alone, mm.
    thermal: Vec<f64>,
    /// Each joint's nominal gap, mm: zero for a contact.
    nominal: Vec<f64>,
    /// The loads as a generalised force on the unknowns, N.
    force: Vec<f64>,
    /// The sum of the sizes of the applied forces, N: the scale a force is compared with.
    applied: f64,
    /// Each part's datum and thermal strain.
    growth: Vec<(V3, f64)>,
}

impl Model {
    fn new(assembly: &Assembly, load: &LoadCase) -> Result<Self, Error> {
        let parts = assembly.parts.len();
        if assembly.ground >= parts {
            return Err(failed(format!(
                "the ground, part {}, is not one of the {parts} parts",
                assembly.ground
            )));
        }
        if load.temperatures.len() != parts {
            return Err(failed(format!(
                "the load case gives {} temperatures for {parts} parts: one temperature per part",
                load.temperatures.len()
            )));
        }
        let reference = load.reference.value();
        let gravity = load.gravity.map(Acceleration::value);
        if !(reference.is_finite() && finite(gravity)) {
            return Err(failed(
                "the reference temperature and gravity must be finite".to_string(),
            ));
        }
        let mut column = Vec::with_capacity(parts);
        let mut growth = Vec::with_capacity(parts);
        let mut unknowns = 0;
        for (i, part) in assembly.parts.iter().enumerate() {
            let datum = of_point(part.datum);
            let strain = part.alpha.value() * (load.temperatures[i].value() - reference);
            let mass = part.mass.value();
            let sound = finite(datum)
                && finite(of_point(part.centre_of_mass))
                && strain.is_finite()
                && mass.is_finite()
                && mass >= 0.0;
            if !sound {
                return Err(failed(format!(
                    "part '{}' needs a finite datum, centre of mass, expansion and temperature, and a mass not below zero",
                    part.name
                )));
            }
            growth.push((datum, strain));
            if i == assembly.ground {
                column.push(None);
            } else {
                column.push(Some(unknowns));
                unknowns += 6;
            }
        }
        let pair = |what: &str, name: &str, a: usize, b: usize| -> Result<(), Error> {
            if a >= parts || b >= parts || a == b {
                return Err(failed(format!(
                    "{what} '{name}' must join two different parts of the {parts}, got {a} and {b}"
                )));
            }
            Ok(())
        };

        // the points and directions, checked, before anything is scaled
        let mut joints = Vec::with_capacity(assembly.joints.len());
        for joint in &assembly.joints {
            pair("joint", &joint.name, joint.a, joint.b)?;
            let at = of_point(joint.at);
            let normal = unit(of_vector(joint.normal))
                .filter(|_| finite(at))
                .ok_or_else(|| {
                    failed(format!(
                        "joint '{}' needs a finite point and a normal with a direction",
                        joint.name
                    ))
                })?;
            let nominal = match joint.kind {
                JointKind::Contact => 0.0,
                JointKind::Clearance { gap } => {
                    let gap = gap.value();
                    if !(gap.is_finite() && gap > 0.0) {
                        return Err(failed(format!(
                            "joint '{}': a clearance needs a gap above zero, got {gap} mm",
                            joint.name
                        )));
                    }
                    gap
                }
            };
            joints.push((joint.a, joint.b, at, normal, nominal));
        }
        // every load as (part, point, force vector in N)
        let mut loads: Vec<(usize, V3, V3)> = Vec::new();
        for (i, part) in assembly.parts.iter().enumerate() {
            let weight = scaled(gravity, part.mass.value());
            loads.push((i, of_point(part.centre_of_mass), weight));
        }
        for preload in &load.preloads {
            pair("preload", &preload.name, preload.a, preload.b)?;
            let at = of_point(preload.at);
            let size = preload.force.value();
            let direction = unit(of_vector(preload.direction))
                .filter(|_| finite(at) && size.is_finite())
                .ok_or_else(|| {
                    failed(format!(
                        "preload '{}' needs a finite point and force and a direction",
                        preload.name
                    ))
                })?;
            loads.push((preload.a, at, scaled(direction, size)));
            loads.push((preload.b, at, scaled(direction, -size)));
        }

        // The characteristic length: the longest arm from a moving part's datum to a point of one of
        // its joints or loads. With no arm at all every rotation coefficient is zero whatever the
        // length, so the unit, 1 mm, serves.
        let arm = |part: usize, at: V3| sub(at, growth[part].0);
        let mut length: f64 = 0.0;
        for &(a, b, at, _, _) in &joints {
            for part in [a, b] {
                if column[part].is_some() {
                    length = length.max(norm(&arm(part, at)));
                }
            }
        }
        for &(part, at, _) in &loads {
            if column[part].is_some() {
                length = length.max(norm(&arm(part, at)));
            }
        }
        if length == 0.0 {
            length = 1.0;
        }

        let mut rows = Vec::with_capacity(joints.len());
        let mut thermal = Vec::with_capacity(joints.len());
        let mut nominal = Vec::with_capacity(joints.len());
        for &(a, b, at, normal, gap) in &joints {
            let mut row = vec![0.0; unknowns];
            let mut change = 0.0;
            for (part, sign) in [(a, 1.0), (b, -1.0)] {
                let arm = arm(part, at);
                change += sign * growth[part].1 * dot(&normal, &arm);
                if let Some(c) = column[part] {
                    // normal · (t + w x arm) = normal · t + w · (arm x normal)
                    let turn = cross(arm, normal);
                    add_scaled(&mut row[c..c + 3], sign, &normal);
                    add_scaled(&mut row[c + 3..c + 6], sign / length, &turn);
                }
            }
            rows.push(row);
            thermal.push(change);
            nominal.push(gap);
        }
        let mut force = vec![0.0; unknowns];
        let mut applied = 0.0;
        for &(part, at, push) in &loads {
            if let Some(c) = column[part] {
                // push · (t + w x arm) = push · t + w · (arm x push)
                let moment = cross(arm(part, at), push);
                add_scaled(&mut force[c..c + 3], 1.0, &push);
                add_scaled(&mut force[c + 3..c + 6], 1.0 / length, &moment);
                applied += norm(&push);
            }
        }
        Ok(Self {
            column,
            unknowns,
            length,
            rows,
            thermal,
            nominal,
            force,
            applied,
            growth,
        })
    }

    /// A vector of the scaled unknowns as one twist per part.
    fn twists(&self, x: &[f64]) -> Vec<Motion> {
        self.column
            .iter()
            .map(|column| match *column {
                None => Motion::default(),
                Some(c) => Motion {
                    translation: [0, 1, 2].map(|i| Length::new(x[c + i])),
                    rotation: [3, 4, 5].map(|i| Angle::new(x[c + i] / self.length)),
                },
            })
            .collect()
    }
}

/// The names of `joints`, quoted and joined, for an error.
fn named(assembly: &Assembly, joints: &[usize]) -> String {
    let names: Vec<String> = joints
        .iter()
        .map(|&j| format!("'{}'", assembly.joints[j].name))
        .collect();
    names.join(", ")
}

/// The forces in `joints`, all pushing (none below zero by more than half the force floor), of least
/// length among the splits that balance the load; `None` when every split that balances it has a
/// joint pull. The forces are the split of least length plus the shortest combination of the idle
/// splits (those that carry no load) that lifts every force to zero or above.
fn pushing_split(model: &Model, joints: &[usize], tol: f64) -> Result<Option<Vec<f64>>, Error> {
    let singular =
        || failed("the reactions could not be found (a singular equilibrium system)".to_string());
    let rows: Vec<Vec<f64>> = joints.iter().map(|&j| model.rows[j].clone()).collect();
    let balance: Vec<f64> = model.force.iter().map(|f| -f).collect();
    let (mut forces, _) = row_space(&rows, tol)
        .least_transposed(&balance)
        .ok_or_else(singular)?;
    if model.applied == 0.0 {
        return Ok(Some(forces));
    }
    // The idle splits: the joint forces that sum to no load, the null space of the rows transposed.
    let columns: Vec<Vec<f64>> = (0..model.unknowns)
        .map(|c| rows.iter().map(|row| row[c]).collect())
        .collect();
    let idle = null_space(&row_space(&columns, tol).basis, joints.len());
    // In units of the applied load: force_j + sum_i y_i idle[i][j] >= 0. A set of pushing splits that
    // round-off has emptied (a joint that must carry exactly nothing) is tried again with half the
    // force floor of slack, so that the flag does not turn on the last digit.
    for slack in [0.0, tol / 2.0] {
        let bounds: Vec<f64> = forces
            .iter()
            .map(|force| -force / model.applied - slack)
            .collect();
        let Some(found) = least_within(&idle, &bounds, tol) else {
            return Err(failed(
                "the reactions did not settle (joints that enter and leave the pushing split)"
                    .to_string(),
            ));
        };
        if let Some(y) = found {
            for (step, split) in y.iter().zip(&idle) {
                add_scaled(&mut forces, step * model.applied, split);
            }
            return Ok(Some(forces));
        }
    }
    Ok(None)
}

/// Each rigid part's motion on its seats under the load case's temperatures, gravity and preloads,
/// within its clearances; what is left free; the reactions, with any seat in tension; the clearances
/// that closed and those that interfere. The algorithm is in the [module documentation](self).
///
/// # Errors
/// `Error::Failed` with `what: "kinematic"` when:
/// - the input names a part that is not there, a joint has no normal, a clearance has no gap, or the
///   load case does not give one temperature per part (the detail names the joint or part);
/// - contacts cannot all stay closed (over-constrained beyond `KINEMATIC_RANK` times the
///   characteristic length): the detail names them;
/// - a load drives a part along a motion that no clearance stops: the detail names the part and says
///   it "is free to move under the load";
/// - the clearance iteration does not end (gaps that tie and cycle).
pub fn solve(assembly: &Assembly, load: &LoadCase) -> Result<Solution, Error> {
    let model = Model::new(assembly, load)?;
    let tol = KINEMATIC_RANK.ratio().value();
    let gap_floor = tol * model.length;
    let force_floor = tol * model.applied;
    let unknowns = model.unknowns;

    let contacts: Vec<usize> = (0..assembly.joints.len())
        .filter(|&j| assembly.joints[j].kind == JointKind::Contact)
        .collect();
    // the clearances still free to open and close, and those held at an interference with their gap
    let mut loose: Vec<usize> = (0..assembly.joints.len())
        .filter(|j| !contacts.contains(j))
        .collect();
    let mut held: Vec<(usize, f64)> = Vec::new();
    let mut interferences = Vec::new();

    // Steps 1 and 2: the contacts, then the clearances the temperatures close.
    let (bilateral, particular, free, gaps, open, start) = loop {
        let bilateral: Vec<usize> = contacts
            .iter()
            .copied()
            .chain(held.iter().map(|&(j, _)| j))
            .collect();
        let rows: Vec<Vec<f64>> = bilateral.iter().map(|&j| model.rows[j].clone()).collect();
        // gap = nominal + thermal + row · x: zero at a contact, the held gap at an interference
        let rhs: Vec<f64> = contacts
            .iter()
            .map(|&j| -model.thermal[j])
            .chain(
                held.iter()
                    .map(|&(j, gap)| gap - model.nominal[j] - model.thermal[j]),
            )
            .collect();
        let space = row_space(&rows, tol);
        let particular = space.least_solution(&rhs, unknowns);
        for (i, row) in rows.iter().enumerate() {
            let left = dot(row, &particular) - rhs[i];
            if left.abs() > gap_floor {
                let weights = space.in_pivot_rows(i);
                let others: Vec<usize> = space
                    .pivots
                    .iter()
                    .zip(&weights)
                    .filter(|&(_, w)| w.abs() > tol)
                    .map(|(&p, _)| bilateral[p])
                    .collect();
                return Err(failed(format!(
                    "over-constrained: joint '{}' cannot stay closed with {}: holding those leaves it {left:e} mm off",
                    assembly.joints[bilateral[i]].name,
                    named(assembly, &others)
                )));
            }
        }
        let free = null_space(&space.basis, unknowns);
        let gaps: Vec<Vec<f64>> = loose
            .iter()
            .map(|&j| free.iter().map(|v| dot(&model.rows[j], v)).collect())
            .collect();
        let open: Vec<f64> = loose
            .iter()
            .map(|&j| model.nominal[j] + model.thermal[j] + dot(&model.rows[j], &particular))
            .collect();
        let deepest = open.iter().fold(0.0_f64, |d, gap| d.max(-gap));
        if deepest <= gap_floor {
            let start = vec![0.0; free.len()];
            break (bilateral, particular, free, gaps, open, start);
        }
        // One more unknown, the depth s: every negative gap may be short by s, s is not below zero,
        // and the "force" pushes s down. Feasible at the free motions' origin with s the deepest gap.
        let mut relaxed: Vec<Vec<f64>> = gaps
            .iter()
            .zip(&open)
            .map(|(row, &gap)| {
                let mut row = row.clone();
                row.push(if gap < -gap_floor { 1.0 } else { 0.0 });
                row
            })
            .collect();
        let mut depth_row = vec![0.0; free.len()];
        depth_row.push(1.0);
        relaxed.push(depth_row);
        let mut relaxed_open = open.clone();
        relaxed_open.push(0.0);
        let mut push = vec![0.0; free.len()];
        push.push(-1.0);
        let mut from = vec![0.0; free.len()];
        from.push(deepest);
        let Settled::At { q, .. } = settle(&relaxed, &relaxed_open, &push, from, tol, tol) else {
            return Err(failed(
                "the clearances the temperatures close did not settle (gaps that tie and cycle)"
                    .to_string(),
            ));
        };
        let depth = q[free.len()];
        let start = q[..free.len()].to_vec();
        if depth <= gap_floor {
            break (bilateral, particular, free, gaps, open, start);
        }
        let before = held.len();
        let mut still = Vec::new();
        for (k, &j) in loose.iter().enumerate() {
            let gap = open[k] + dot(&gaps[k], &start);
            if gap <= -depth + gap_floor {
                interferences.push(Interference {
                    joint: j,
                    depth: Length::new(-gap),
                });
                held.push((j, gap));
            } else {
                still.push(j);
            }
        }
        if held.len() == before {
            return Err(failed(format!(
                "the clearances interfere by {depth:e} mm and none of them is at that depth"
            )));
        }
        loose = still;
    };

    // Step 3: the loads move the free motions until closed clearances balance them.
    let drive: Vec<f64> = free.iter().map(|v| dot(v, &model.force)).collect();
    let (q, carrying) = match settle(&gaps, &open, &drive, start, tol, force_floor) {
        Settled::At { q, closed } => (q, closed),
        Settled::Unstopped { direction } => {
            let mut travel = vec![0.0; unknowns];
            for (d, v) in direction.iter().zip(&free) {
                add_scaled(&mut travel, *d, v);
            }
            let share = |part: usize| model.column[part].map_or(0.0, |c| norm(&travel[c..c + 6]));
            let most = (0..assembly.parts.len()).map(share).fold(0.0, f64::max);
            let moving: Vec<String> = (0..assembly.parts.len())
                .filter(|&part| share(part) > tol * most)
                .map(|part| format!("'{}'", assembly.parts[part].name))
                .collect();
            return Err(failed(format!(
                "part {} is free to move under the load: no contact holds it and no clearance stops it",
                moving.join(", ")
            )));
        }
        Settled::Not => {
            return Err(failed(
                "the clearances did not settle under the load (gaps that tie and cycle)"
                    .to_string(),
            ));
        }
    };
    let mut x = particular;
    for (step, v) in q.iter().zip(&free) {
        add_scaled(&mut x, *step, v);
    }
    let closed: Vec<usize> = loose
        .iter()
        .enumerate()
        .filter(|&(k, _)| open[k] + dot(&gaps[k], &q) <= gap_floor)
        .map(|(_, &j)| j)
        .collect();

    // Step 4: the reactions balance the loads; what the active joints leave is free.
    let active: Vec<usize> = bilateral
        .iter()
        .copied()
        .chain(carrying.iter().map(|&k| loose[k]))
        .collect();
    let rows: Vec<Vec<f64>> = active.iter().map(|&j| model.rows[j].clone()).collect();
    let space = row_space(&rows, tol);
    let balance: Vec<f64> = model.force.iter().map(|f| -f).collect();
    let (forces, unbalanced) = space.least_transposed(&balance).ok_or_else(|| {
        failed("the reactions could not be found (a singular equilibrium system)".to_string())
    })?;
    if unbalanced > force_floor {
        return Err(failed(format!(
            "the joints leave {unbalanced:e} N of the load unbalanced"
        )));
    }
    let free_motions = null_space(&space.basis, unknowns)
        .iter()
        .map(|v| FreeMotion {
            twists: model.twists(v),
        })
        .collect();
    // The split of least length may have a joint pull although another split, as good an answer for
    // rigid parts, has every joint push: a seat is in tension only when no such split exists. The
    // closed clearances that carry nothing in the split above may carry in that one.
    let mut carried: Vec<(usize, f64)> = active.iter().copied().zip(forces).collect();
    if carried.iter().any(|&(_, force)| force < -force_floor) {
        let shut: Vec<usize> = bilateral
            .iter()
            .copied()
            .chain(closed.iter().copied().filter(|j| !bilateral.contains(j)))
            .collect();
        if let Some(pushing) = pushing_split(&model, &shut, tol)? {
            carried = shut
                .iter()
                .copied()
                .zip(pushing)
                .filter(|&(joint, force)| active.contains(&joint) || force > force_floor)
                .collect();
        }
    }
    let mut reactions: Vec<Reaction> = carried
        .iter()
        .map(|&(joint, force)| Reaction {
            joint,
            force: Force::new(force),
            in_tension: assembly.joints[joint].kind == JointKind::Contact && force < -force_floor,
        })
        .collect();
    reactions.sort_by_key(|r| r.joint);

    Ok(Solution {
        motions: model.twists(&x),
        free_motions,
        reactions,
        closed,
        interferences,
        growth: model.growth,
    })
}
