//! A ring seat's first contact is the caller's to choose (`ring_seat_toward`; the user's "any parameter should be able to be set by
//! the user", 2026-12-26).
//!
//! oracle: closed-form three points 120 degrees apart round a circle, the first in the direction given; identity +x for an axis
//! along z is `ring_seat`'s own

mod tolerances;

use rumi_core::{Length, Point3, Vector3};
use rumi_kinematic::{Circle, SeatSurface, ring_seat, ring_seat_toward};
use tolerances::ZERO_MM;

fn vector(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn circle() -> Circle {
    Circle {
        centre: Point3 {
            x: Length::new(0.0),
            y: Length::new(0.0),
            z: Length::new(3.0),
        },
        axis: vector(0.0, 0.0, 1.0),
        radius: Length::new(25.0),
    }
}

/// Given a flat seat of 25 mm; when its first contact is to be toward (0, 2, 7), whose part normal to the axis is +y; then the
/// contacts are at 90, 210 and 330 degrees, and toward +x they are `ring_seat`'s.
#[test]
fn the_first_contact_is_where_the_caller_says() {
    let toward =
        |first| ring_seat_toward("seat", 1, 0, circle(), SeatSurface::Flat, first).unwrap();
    for (k, joint) in toward(vector(0.0, 2.0, 7.0)).iter().enumerate() {
        let angle = (90.0 + 120.0 * k as f64).to_radians();
        let off = (joint.at.x.value() - 25.0 * angle.cos())
            .hypot(joint.at.y.value() - 25.0 * angle.sin());
        assert!(off <= ZERO_MM, "contact {k} is {off} mm off");
    }
    let plain = ring_seat("seat", 1, 0, circle(), SeatSurface::Flat).unwrap();
    assert_eq!(toward(vector(1.0, 0.0, 0.0)), plain);
}

/// Given a first direction along the axis, of no length, or not finite; when a seat is asked for; then it is refused.
/// oracle: property a direction along the axis has no part normal to it
#[test]
fn a_first_direction_along_the_axis_is_refused() {
    for first in [
        vector(0.0, 0.0, 1.0),
        vector(0.0, 0.0, 0.0),
        vector(f64::NAN, 0.0, 0.0),
    ] {
        let refused = ring_seat_toward("seat", 1, 0, circle(), SeatSurface::Flat, first)
            .expect_err("no direction")
            .to_string();
        assert!(refused.contains("first contact"), "{refused}");
    }
}
