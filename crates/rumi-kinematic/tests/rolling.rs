//! R15: a part seated on a spherical surface rolls on its seat about that surface's centre of curvature
//! (roadmap row `kinematic`).
//!
//! The part's seated surface is a sphere of radius 50 mm, convex toward a ring seat of the ground; its
//! centre of curvature C is on the axis. A bore with radial clearance c surrounds the part's rim.
//! Gravity is lateral, so the part rolls until the rim meets the bore.
//!
//! oracle: closed-form a lens rolling on its seat about that surface's centre (a rotation about C by c / l, l the axial distance from C to the bore's contact; the other surface's centre moves by angle * |C2 - C|)

mod tolerances;

use rumi_core::units::Angle;
use rumi_core::{Acceleration, Cte, Force, Length, Mass, Point3, Temperature, Vector3};
use rumi_kinematic::{
    Assembly, Circle, LoadCase, Part, Preload, SeatSurface, Solution, bore, ring_seat, solve,
};
use tolerances::{CLOSED_FORM_REL, ZERO_MM, ZERO_RAD};

fn point(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn vector(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// Radius of the seated sphere, mm; its vertex is at the origin and its centre of curvature at +z.
const RADIUS: f64 = 50.0;
/// Radius of the ring seat, mm.
const SEAT_RADIUS: f64 = 10.0;
/// The bore: radial clearance, mm, around a rim of radius 15 mm at z = 4 mm.
const CLEARANCE: f64 = 0.02;
const RIM_RADIUS: f64 = 15.0;
const RIM_Z: f64 = 4.0;
/// The other surface's centre of curvature, on the axis, mm.
const OTHER_CENTRE_Z: f64 = -80.0;

fn seated_part() -> Assembly {
    // the seat circle lies on the sphere: z = R - sqrt(R² - y²)
    let seat_z = RADIUS - (RADIUS * RADIUS - SEAT_RADIUS * SEAT_RADIUS).sqrt();
    let axis = vector(0.0, 0.0, 1.0);
    let mut joints = ring_seat(
        "seat",
        1,
        0,
        Circle {
            centre: point(0.0, 0.0, seat_z),
            axis,
            radius: Length::new(SEAT_RADIUS),
        },
        SeatSurface::Sphere {
            centre: point(0.0, 0.0, RADIUS),
            convex: true,
        },
    )
    .unwrap();
    joints.extend(
        bore(
            "bore",
            1,
            0,
            Circle {
                centre: point(0.0, 0.0, RIM_Z),
                axis,
                radius: Length::new(RIM_RADIUS),
            },
            Length::new(CLEARANCE),
            8,
        )
        .unwrap(),
    );
    Assembly {
        parts: vec![
            Part {
                name: "cell".to_string(),
                datum: point(0.0, 0.0, 0.0),
                alpha: Cte::new(23.6e-6),
                mass: Mass::new(0.2),
                centre_of_mass: point(0.0, 0.0, 0.0),
            },
            Part {
                name: "seated part".to_string(),
                // the datum is the vertex, not C: the rotation about C then shows as a translation here
                datum: point(0.0, 0.0, 0.0),
                alpha: Cte::new(7.1e-6),
                mass: Mass::new(0.04),
                centre_of_mass: point(0.0, 0.0, 3.0),
            },
        ],
        ground: 0,
        joints,
    }
}

/// Gravity along +x; a retainer presses the part onto its seat along the axis, through C.
fn lateral_gravity() -> LoadCase {
    let room = Temperature::from_celsius(20.0);
    LoadCase {
        reference: room,
        temperatures: vec![room; 2],
        gravity: [
            Acceleration::new(9.806_65),
            Acceleration::new(0.0),
            Acceleration::new(0.0),
        ],
        preloads: vec![Preload {
            name: "retainer".to_string(),
            a: 1,
            b: 0,
            at: point(0.0, 0.0, 6.0),
            direction: vector(0.0, 0.0, -1.0),
            force: Force::new(20.0),
        }],
    }
}

fn moved(solution: &Solution, at: Point3) -> [f64; 3] {
    solution.displacement(1, at).unwrap().map(Length::value)
}

#[test]
fn the_part_rolls_about_the_seated_surfaces_centre_until_the_rim_meets_the_bore() {
    let assembly = seated_part();
    let solution = solve(&assembly, &lateral_gravity()).unwrap();

    // the centre of curvature does not move
    let centre = moved(&solution, point(0.0, 0.0, RADIUS));
    assert!(centre.iter().all(|u| u.abs() <= ZERO_MM), "{centre:?}");

    // the angle is c / l, l = 50 - 4 = 46 mm: 0.02 / 46 = 4.347826e-4 rad, about -y (the rim, below C,
    // goes toward +x)
    let want = CLEARANCE / (RADIUS - RIM_Z);
    let rotation = solution.motions[1].rotation.map(Angle::value);
    assert!(
        (rotation[1] + want).abs() <= CLOSED_FORM_REL * want,
        "{rotation:?}, want -{want} about y"
    );
    assert!(rotation[0].abs() <= ZERO_RAD, "{rotation:?}");
    // the spin about the axis is not driven and stays where it was
    assert!(rotation[2].abs() <= ZERO_RAD, "{rotation:?}");

    // the rim has crossed the clearance at the +x facet, which is reported closed
    let rim = moved(&solution, point(RIM_RADIUS, 0.0, RIM_Z));
    assert!(
        (rim[0] - CLEARANCE).abs() <= CLOSED_FORM_REL * CLEARANCE,
        "{rim:?}"
    );
    let closed: Vec<&str> = solution
        .closed
        .iter()
        .map(|&j| assembly.joints[j].name.as_str())
        .collect();
    assert_eq!(closed, ["bore/0"]);

    // the other surface's centre of curvature moves sideways by angle * |C2 - C| = 0.02 / 46 * 130 mm
    let other = moved(&solution, point(0.0, 0.0, OTHER_CENTRE_Z));
    let shift = want * (RADIUS - OTHER_CENTRE_Z);
    assert!(
        (other[0] - shift).abs() <= CLOSED_FORM_REL * shift,
        "{other:?}"
    );
    assert!((shift - 0.02 / 46.0 * 130.0).abs() <= CLOSED_FORM_REL * shift);
    assert!(
        other[1].abs() <= ZERO_MM && other[2].abs() <= ZERO_MM,
        "{other:?}"
    );
}

#[test]
fn the_bore_and_the_seat_carry_the_load() {
    let assembly = seated_part();
    let solution = solve(&assembly, &lateral_gravity()).unwrap();
    let carried = |prefix: &str| -> f64 {
        solution
            .reactions
            .iter()
            .filter(|r| assembly.joints[r.joint].name.starts_with(prefix))
            .map(|r| r.force.value())
            .sum()
    };
    // Moments about C, through which every seat force and the retainer's force pass: the weight
    // 0.04 kg * 9.80665 m/s² = 0.392266 N at 47 mm below C, the bore's force at 46 mm below it.
    let weight = 0.04 * 9.806_65;
    let at_bore = weight * (RADIUS - 3.0) / (RADIUS - RIM_Z);
    assert!(
        (carried("bore") - at_bore).abs() <= CLOSED_FORM_REL * at_bore,
        "{} N, want {at_bore} N",
        carried("bore")
    );
    // Along the axis: the three seat forces, each inclined to the axis by asin(10 / 50), carry the
    // 20 N of the retainer: their sum is 20 / sqrt(1 - 0.2²) = 20.41241 N, pressing.
    let at_seat = 20.0 / (1.0 - (SEAT_RADIUS / RADIUS).powi(2)).sqrt();
    assert!(
        (carried("seat") - at_seat).abs() <= CLOSED_FORM_REL * at_seat,
        "{} N, want {at_seat} N",
        carried("seat")
    );
    assert!(solution.reactions.iter().all(|r| !r.in_tension));
    assert_eq!(solution.reactions.len(), 4);
}

#[test]
fn the_seated_surface_is_unchanged() {
    let solution = solve(&seated_part(), &lateral_gravity()).unwrap();
    // points of the seated sphere, by polar angle from the axis and azimuth: the displacement has no
    // component along the sphere's radius, so the surface maps onto itself
    for (polar, azimuth) in [(0.0_f64, 0.0_f64), (0.1, 0.3), (0.2, 2.0), (0.25, 4.5)] {
        let radial = [
            polar.sin() * azimuth.cos(),
            polar.sin() * azimuth.sin(),
            -polar.cos(),
        ];
        let at = point(
            RADIUS * radial[0],
            RADIUS * radial[1],
            RADIUS + RADIUS * radial[2],
        );
        let u = moved(&solution, at);
        let along: f64 = (0..3).map(|i| u[i] * radial[i]).sum();
        assert!(
            along.abs() <= ZERO_MM,
            "{along} mm along the radius at {at:?}"
        );
    }
}

#[test]
fn the_spin_about_the_axis_is_reported_free() {
    let solution = solve(&seated_part(), &lateral_gravity()).unwrap();
    // left free: the spin about the axis, and the roll about x that this load does not drive
    assert_eq!(solution.free_motions.len(), 2);
    let mut rotations = Vec::new();
    for free in &solution.free_motions {
        let twist = &free.twists[1];
        // every free motion is a rotation about C: C itself stays (t + w x (C - datum) = 0)
        let t = twist.translation.map(Length::value);
        let w = twist.rotation.map(Angle::value);
        let c = [0.0, 0.0, RADIUS];
        let at_centre = [
            t[0] + w[1] * c[2] - w[2] * c[1],
            t[1] + w[2] * c[0] - w[0] * c[2],
            t[2] + w[0] * c[1] - w[1] * c[0],
        ];
        // a free motion is a unit twist, its translations at most a few mm: compare with the radius
        assert!(
            at_centre
                .iter()
                .all(|u| u.abs() <= CLOSED_FORM_REL * RADIUS),
            "{at_centre:?}"
        );
        // neither rolls about y: the closed bore facet holds that
        assert!(w[1].abs() <= CLOSED_FORM_REL, "{w:?}");
        // the ground does not move in a free motion
        assert_eq!(free.twists[0], Default::default());
        rotations.push([w[0], w[2]]);
    }
    // Two independent rotations about C, neither about y, span the rotations about x and about z: the
    // spin about the axis is among them. Independent: their (x, z) rotation vectors are not parallel.
    let [a, b] = [rotations[0], rotations[1]];
    let cross = a[0] * b[1] - a[1] * b[0];
    let sizes = (a[0].hypot(a[1])) * (b[0].hypot(b[1]));
    assert!(
        cross.abs() > CLOSED_FORM_REL * sizes,
        "{a:?} and {b:?} are parallel"
    );
}
