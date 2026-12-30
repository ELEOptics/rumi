//! R15: a seat is reported in tension only when no split of the reactions with every joint pushing
//! balances the load (roadmap row `kinematic`; review of the row, finding 1).
//!
//! With redundant joints the reactions are not unique. The split of least length can have a joint pull
//! where another split, as good an answer for rigid parts, has every joint push; the solve then gives
//! the least split among the all-pushing ones and raises no tension flag.
//!
//! oracle: closed-form force and moment balance of a rigid body, and the least sum of squares over the
//! one free parameter of each redundant case, worked by hand in each test's comment

mod tolerances;

use rumi_core::{Acceleration, Cte, Length, Mass, Point3, Temperature, Vector3};
use rumi_kinematic::{
    Assembly, Circle, Joint, JointKind, LoadCase, Part, SeatSurface, bore, ring_seat, solve,
};
use tolerances::CLOSED_FORM_REL;

const GRAVITY: f64 = 9.806_65;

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

fn part(name: &str, mass_kg: f64, centre_of_mass: Point3) -> Part {
    Part {
        name: name.to_string(),
        datum: point(0.0, 0.0, 0.0),
        alpha: Cte::new(0.0),
        mass: Mass::new(mass_kg),
        centre_of_mass,
    }
}

/// Every part at the reference temperature, under `gravity` in m/s².
fn under(gravity: [f64; 3]) -> LoadCase {
    let room = Temperature::from_celsius(20.0);
    LoadCase {
        reference: room,
        temperatures: vec![room; 2],
        gravity: gravity.map(Acceleration::new),
        preloads: Vec::new(),
    }
}

/// The force in joint `joint`, in N; zero when the solution lists no reaction for it.
fn force(solution: &rumi_kinematic::Solution, joint: usize) -> f64 {
    solution
        .reactions
        .iter()
        .find(|r| r.joint == joint)
        .map_or(0.0, |r| r.force.value())
}

#[test]
fn a_part_between_a_seat_and_a_retainer_rests_on_the_seat() {
    // A part of weight W between a flat seat below it and a flat retainer above it, no preload. The
    // split of least length over the six contacts is +W/6 on each seat point and -W/6 on each retainer
    // point: a pull. The retainer cannot pull and need not: the seat carries W, a third per point by
    // symmetry, and the retainer nothing.
    let circle = |z: f64, axis: f64| Circle {
        centre: point(0.0, 0.0, z),
        axis: vector(0.0, 0.0, axis),
        radius: Length::new(10.0),
    };
    let mut joints = ring_seat("seat", 1, 0, circle(0.0, 1.0), SeatSurface::Flat).unwrap();
    joints.extend(ring_seat("retainer", 1, 0, circle(10.0, -1.0), SeatSurface::Flat).unwrap());
    let assembly = Assembly {
        parts: vec![
            part("cell", 1.0, point(0.0, 0.0, 0.0)),
            part("lens", 0.1, point(0.0, 0.0, 5.0)),
        ],
        ground: 0,
        joints,
    };
    let solution = solve(&assembly, &under([0.0, 0.0, -GRAVITY])).unwrap();
    let weight = 0.1 * GRAVITY;
    assert!(
        solution.reactions.iter().all(|r| !r.in_tension),
        "{:?}",
        solution.reactions
    );
    for joint in 0..3 {
        let got = force(&solution, joint);
        assert!(
            (got - weight / 3.0).abs() <= CLOSED_FORM_REL * weight,
            "seat point {joint}: {got} N, want {} N",
            weight / 3.0
        );
    }
    for joint in 3..6 {
        let got = force(&solution, joint);
        assert!(
            got.abs() <= CLOSED_FORM_REL * weight,
            "retainer point {joint}: {got} N, want none"
        );
    }
}

#[test]
fn four_pads_under_an_off_centre_weight_all_push() {
    // Four coplanar pads at (10, 0), (-10, 0), (0, 10), (0, -10) mm under a weight W = 10 N at
    // (9, 0). Forces a at +x, b at -x, c at +y and -y (equal, by the moment about x):
    //   a + b + 2c = 10,   10 a - 10 b = 9 * 10, so a = 9 + b and b + c = 0.5.
    // The split of least length has b = -2: a pull. Among b >= 0, c >= 0 the sum of squares
    // (9 + b)^2 + b^2 + 2 (0.5 - b)^2 has slope 16 + 8 b > 0, so b = 0: the forces are 9, 0, 0.5, 0.5.
    let pad = |name: &str, x: f64, y: f64| Joint {
        name: name.to_string(),
        a: 1,
        b: 0,
        at: point(x, y, 0.0),
        normal: vector(0.0, 0.0, 1.0),
        kind: JointKind::Contact,
    };
    let assembly = Assembly {
        parts: vec![
            part("table", 1.0, point(0.0, 0.0, 0.0)),
            part("plate", 10.0 / GRAVITY, point(9.0, 0.0, 3.0)),
        ],
        ground: 0,
        joints: vec![
            pad("+x", 10.0, 0.0),
            pad("-x", -10.0, 0.0),
            pad("+y", 0.0, 10.0),
            pad("-y", 0.0, -10.0),
        ],
    };
    let solution = solve(&assembly, &under([0.0, 0.0, -GRAVITY])).unwrap();
    assert!(
        solution.reactions.iter().all(|r| !r.in_tension),
        "{:?}",
        solution.reactions
    );
    for (joint, want) in [9.0, 0.0, 0.5, 0.5].into_iter().enumerate() {
        let got = force(&solution, joint);
        assert!(
            (got - want).abs() <= CLOSED_FORM_REL * 10.0,
            "pad {joint}: {got} N, want {want} N"
        );
    }
}

#[test]
fn two_bores_that_close_together_share_the_side_load() {
    // A part on a flat ring seat (radius 10 mm, z = 0) inside two four-facet bores at z = 1 and
    // z = 10 mm, each with 0.01 mm of clearance; its weight acts at (0, 0, 5): 10 N along +x and 1 N
    // along -z. The part slides along +x until the +x facet of both bores closes, at once. Forces: l
    // and h in the low and high facets (along -x, at x = 10), s0 in the seat point at (10, 0) and s in
    // each of the two at x = -5:
    //   l + h = 10,   s0 + 2 s = 1,   moment about y: 50 - l - 10 h - 10 s0 + 10 s = 0,
    // so l = 10 - h, s = 0.3 h - 1, s0 = 3 - 0.6 h: every force pushes for 10/3 <= h <= 5. The sum of
    // squares (10 - h)^2 + h^2 + (3 - 0.6 h)^2 + 2 (0.3 h - 1)^2 has slope -24.8 + 5.08 h, zero at
    // h = 620/127, inside that range: l = 650/127, s = 59/127, s0 = 9/127 N. Only the low facet
    // carrying (h = 0) would need the seat to pull at s = -1.
    let circle = |z: f64| Circle {
        centre: point(0.0, 0.0, z),
        axis: vector(0.0, 0.0, 1.0),
        radius: Length::new(10.0),
    };
    let mut joints = ring_seat("seat", 1, 0, circle(0.0), SeatSurface::Flat).unwrap();
    joints.extend(bore("low", 1, 0, circle(1.0), Length::new(0.01), 4).unwrap());
    joints.extend(bore("high", 1, 0, circle(10.0), Length::new(0.01), 4).unwrap());
    let assembly = Assembly {
        parts: vec![
            part("cell", 1.0, point(0.0, 0.0, 0.0)),
            part("barrel", 1.0, point(0.0, 0.0, 5.0)),
        ],
        ground: 0,
        joints,
    };
    let solution = solve(&assembly, &under([10.0, 0.0, -1.0])).unwrap();
    assert!(
        solution.reactions.iter().all(|r| !r.in_tension),
        "{:?}",
        solution.reactions
    );
    // joints 0 to 2 the seat, 3 the low bore's +x facet, 7 the high bore's
    let want = [
        (0, 9.0 / 127.0),
        (1, 59.0 / 127.0),
        (2, 59.0 / 127.0),
        (3, 650.0 / 127.0),
        (7, 620.0 / 127.0),
    ];
    for (joint, want) in want {
        let got = force(&solution, joint);
        assert!(
            (got - want).abs() <= CLOSED_FORM_REL * 10.0,
            "joint {joint}: {got} N, want {want} N"
        );
    }
    // the facets that stay open carry nothing
    for joint in [4, 5, 6, 8, 9, 10] {
        assert_eq!(force(&solution, joint), 0.0, "joint {joint}");
    }
    assert!(solution.closed.contains(&3) && solution.closed.contains(&7));
}
