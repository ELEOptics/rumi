//! R15: a seat that goes into tension is reported (roadmap row `kinematic`).
//!
//! A part rests on a flat ring seat, held by a retainer preload P; gravity pulls it off the seat with
//! weight W. The contacts are bilateral in the solve, so for W > P the seat's reaction turns tensile:
//! the solve reports that, and does not return the part as if it still sat.
//!
//! oracle: property a seat that goes into tension is reported (axial equilibrium: the seat carries P - W, compressive while W < P)

mod tolerances;

use rumi_core::{Acceleration, Cte, Force, Length, Mass, Point3, Temperature, Vector3};
use rumi_kinematic::{Assembly, Circle, LoadCase, Part, Preload, SeatSurface, ring_seat, solve};
use tolerances::{CLOSED_FORM_REL, ZERO_MM};

const PRELOAD_N: f64 = 12.0;
const GRAVITY: f64 = 9.806_65;

fn point(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn seated(mass_kg: f64) -> Assembly {
    let axis = Vector3 {
        x: Length::new(0.0),
        y: Length::new(0.0),
        z: Length::new(1.0),
    };
    let joints = ring_seat(
        "seat",
        1,
        0,
        Circle {
            centre: point(0.0, 0.0, 0.0),
            axis,
            radius: Length::new(25.0),
        },
        SeatSurface::Flat,
    )
    .unwrap();
    let part = |name: &str, mass: f64| Part {
        name: name.to_string(),
        datum: point(0.0, 0.0, 0.0),
        alpha: Cte::new(0.0),
        mass: Mass::new(mass),
        centre_of_mass: point(0.0, 0.0, 8.0),
    };
    Assembly {
        parts: vec![part("cell", 1.0), part("seated part", mass_kg)],
        ground: 0,
        joints,
    }
}

/// Gravity along +z, off the seat; the retainer presses along -z.
fn pulled_off_the_seat() -> LoadCase {
    let room = Temperature::from_celsius(20.0);
    LoadCase {
        reference: room,
        temperatures: vec![room; 2],
        gravity: [
            Acceleration::new(0.0),
            Acceleration::new(0.0),
            Acceleration::new(GRAVITY),
        ],
        preloads: vec![Preload {
            name: "retainer".to_string(),
            a: 1,
            b: 0,
            at: point(0.0, 0.0, 16.0),
            direction: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(-1.0),
            },
            force: Force::new(PRELOAD_N),
        }],
    }
}

#[test]
fn a_weight_below_the_preload_leaves_the_seat_in_compression() {
    // W = 0.5 kg * 9.80665 m/s² = 4.903325 N < 12 N
    let mass = 0.5;
    let solution = solve(&seated(mass), &pulled_off_the_seat()).unwrap();
    assert_eq!(solution.reactions.len(), 3);
    assert!(solution.reactions.iter().all(|r| !r.in_tension));
    let carried: f64 = solution.reactions.iter().map(|r| r.force.value()).sum();
    let want = PRELOAD_N - mass * GRAVITY;
    assert!(
        (carried - want).abs() <= CLOSED_FORM_REL * want,
        "{carried} N, want {want} N"
    );
    assert!((want - 7.096_675).abs() <= CLOSED_FORM_REL * want);
    // three contacts at 120 degrees under an axial load share it equally
    for r in &solution.reactions {
        assert!((r.force.value() - want / 3.0).abs() <= CLOSED_FORM_REL * want);
    }
}

#[test]
fn a_weight_above_the_preload_is_reported_as_a_seat_in_tension() {
    // W = 2 kg * 9.80665 m/s² = 19.6133 N > 12 N: the seat would have to pull with 7.6133 N
    let mass = 2.0;
    let solution = solve(&seated(mass), &pulled_off_the_seat()).unwrap();
    assert_eq!(solution.reactions.len(), 3);
    assert!(solution.reactions.iter().all(|r| r.in_tension));
    let carried: f64 = solution.reactions.iter().map(|r| r.force.value()).sum();
    let want = PRELOAD_N - mass * GRAVITY;
    assert!(want < 0.0);
    assert!(
        (carried - want).abs() <= CLOSED_FORM_REL * want.abs(),
        "{carried} N, want {want} N"
    );
    // the part is not returned as floating: it has not left the seat, and the tension is on record
    let lifted = solution.displacement(1, point(25.0, 0.0, 0.0)).unwrap()[2].value();
    assert!(lifted.abs() <= ZERO_MM, "{lifted} mm");
}

#[test]
fn a_weight_equal_to_the_preload_is_neither() {
    // W = P exactly: 12 N / 9.80665 m/s² of mass; the seat carries nothing and is not in tension
    let solution = solve(&seated(PRELOAD_N / GRAVITY), &pulled_off_the_seat()).unwrap();
    assert!(solution.reactions.iter().all(|r| !r.in_tension));
}
