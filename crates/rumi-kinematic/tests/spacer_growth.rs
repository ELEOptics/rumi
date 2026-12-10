//! R15: a stack of rigid parts on flat ring seats grows by alpha L dT (roadmap row `kinematic`).
//!
//! A grounded barrel carries a spacer on a flat ring seat; a second part sits on the spacer's far end,
//! held down by a retainer preload, inside a bore of the barrel. Everything is heated by dT.
//!
//! oracle: closed-form a spacer's growth alpha L dT (the far part rises by the barrel's seat growth plus the spacer's)

mod tolerances;

use rumi_core::{Acceleration, Cte, Force, Length, Mass, Point3, Temperature, Vector3};
use rumi_kinematic::{
    Assembly, Circle, LoadCase, Part, Preload, SeatSurface, Solution, bore, ring_seat, solve,
};
use tolerances::{CLOSED_FORM_REL, ZERO_MM};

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

/// The barrel's seat is 30 mm above the barrel's datum, the spacer is 12 mm long.
const SEAT_Z: f64 = 30.0;
const SPACER_LENGTH: f64 = 12.0;
const HEATING_K: f64 = 40.0;
const ALPHA_SPACER: f64 = 23.0e-6;
const ALPHA_PART: f64 = 7.1e-6;
const PRELOAD_N: f64 = 80.0;
const SPACER_KG: f64 = 0.02;
const PART_KG: f64 = 0.05;
const GRAVITY: f64 = 9.806_65;

/// Barrel (ground, 0), spacer (1), far part (2). The spacer's datum is off the axis and off its seats
/// on purpose: a flat seat's gap sees only the growth along its normal.
fn stack(alpha_barrel: f64) -> Assembly {
    let part = |name: &str, datum: Point3, alpha: f64, mass: f64, centre: Point3| Part {
        name: name.to_string(),
        datum,
        alpha: Cte::new(alpha),
        mass: Mass::new(mass),
        centre_of_mass: centre,
    };
    let top = SEAT_Z + SPACER_LENGTH;
    let seat = |z: f64| Circle {
        centre: point(0.0, 0.0, z),
        axis: vector(0.0, 0.0, 1.0),
        radius: Length::new(14.0),
    };
    let mut joints = ring_seat("barrel seat", 1, 0, seat(SEAT_Z), SeatSurface::Flat).unwrap();
    joints.extend(ring_seat("spacer seat", 2, 1, seat(top), SeatSurface::Flat).unwrap());
    let rim = Circle {
        centre: point(0.0, 0.0, top + 3.0),
        axis: vector(0.0, 0.0, 1.0),
        radius: Length::new(15.0),
    };
    joints.extend(bore("bore", 2, 0, rim, Length::new(0.02), 8).unwrap());
    Assembly {
        parts: vec![
            part(
                "barrel",
                point(0.0, 0.0, 0.0),
                alpha_barrel,
                0.3,
                point(0.0, 0.0, 20.0),
            ),
            part(
                "spacer",
                point(3.0, -2.0, SEAT_Z + 5.0),
                ALPHA_SPACER,
                SPACER_KG,
                point(0.0, 0.0, SEAT_Z + 6.0),
            ),
            part(
                "far part",
                point(0.0, 0.0, top + 3.0),
                ALPHA_PART,
                PART_KG,
                point(0.0, 0.0, top + 3.0),
            ),
        ],
        ground: 0,
        joints,
    }
}

fn heated() -> LoadCase {
    let reference = Temperature::from_celsius(20.0);
    let hot = Temperature::from_celsius(20.0 + HEATING_K);
    LoadCase {
        reference,
        temperatures: vec![hot; 3],
        gravity: [
            Acceleration::new(0.0),
            Acceleration::new(0.0),
            Acceleration::new(-GRAVITY),
        ],
        preloads: vec![Preload {
            name: "retainer".to_string(),
            a: 2,
            b: 0,
            at: point(0.0, 0.0, SEAT_Z + SPACER_LENGTH + 6.0),
            direction: vector(0.0, 0.0, -1.0),
            force: Force::new(PRELOAD_N),
        }],
    }
}

fn rise_of_far_part_at_its_seat(solution: &Solution) -> [f64; 3] {
    let at = point(14.0, 0.0, SEAT_Z + SPACER_LENGTH);
    solution.displacement(2, at).unwrap().map(Length::value)
}

fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= CLOSED_FORM_REL * want.abs()
}

#[test]
fn on_a_barrel_that_does_not_grow_the_far_part_rises_by_alpha_l_dt() {
    let solution = solve(&stack(0.0), &heated()).unwrap();
    // 23.0e-6 /K * 12 mm * 40 K = 0.01104 mm
    let want = ALPHA_SPACER * SPACER_LENGTH * HEATING_K;
    let got = rise_of_far_part_at_its_seat(&solution);
    assert!(close(got[2], want), "{} mm, want {want} mm", got[2]);
    assert!(close(want, 0.011_04), "the hand value: {want}");
    // Nothing pushes sideways: the lateral freedoms carry no load and stay where they were. The seat
    // point, 14 mm off the axis, moves outward by the far part's own growth only:
    // 7.1e-6 /K * 14 mm * 40 K = 0.003976 mm.
    let outward = ALPHA_PART * 14.0 * HEATING_K;
    assert!(close(got[0], outward), "{got:?}");
    assert!(close(outward, 0.003_976));
    assert!(got[1].abs() <= ZERO_MM, "{got:?}");
    let on_axis = point(0.0, 0.0, SEAT_Z + SPACER_LENGTH);
    let centre = solution
        .displacement(2, on_axis)
        .unwrap()
        .map(Length::value);
    assert!(
        centre[0].abs() <= ZERO_MM && centre[1].abs() <= ZERO_MM,
        "{centre:?}"
    );
}

#[test]
fn the_far_part_rises_by_the_sum_of_the_growths_below_it() {
    let alpha_barrel = 17.0e-6;
    let solution = solve(&stack(alpha_barrel), &heated()).unwrap();
    // barrel seat: 17.0e-6 * 30 * 40 = 0.0204 mm; spacer: 0.01104 mm; sum 0.03144 mm
    let want = alpha_barrel * SEAT_Z * HEATING_K + ALPHA_SPACER * SPACER_LENGTH * HEATING_K;
    let got = rise_of_far_part_at_its_seat(&solution);
    assert!(close(got[2], want), "{} mm, want {want} mm", got[2]);
    assert!(close(want, 0.031_44), "the hand value: {want}");
    // 8 mm above its seat the far part has also grown by its own alpha: 7.1e-6 * 8 * 40 = 0.002272 mm
    let above = point(0.0, 0.0, SEAT_Z + SPACER_LENGTH + 8.0);
    let higher = solution.displacement(2, above).unwrap()[2].value();
    let own = ALPHA_PART * 8.0 * HEATING_K;
    assert!(
        close(higher, want + own),
        "{higher} mm, want {} mm",
        want + own
    );
    // the spacer's foot rises with the barrel's seat only
    let foot = point(0.0, 14.0, SEAT_Z);
    let low = solution.displacement(1, foot).unwrap()[2].value();
    assert!(close(low, alpha_barrel * SEAT_Z * HEATING_K), "{low} mm");
}

#[test]
fn each_seat_carries_the_preload_and_the_weight_above_it() {
    let assembly = stack(17.0e-6);
    let solution = solve(&assembly, &heated()).unwrap();
    let carried = |prefix: &str| -> f64 {
        solution
            .reactions
            .iter()
            .filter(|r| assembly.joints[r.joint].name.starts_with(prefix))
            .map(|r| r.force.value())
            .sum()
    };
    // spacer seat: 80 N + 0.05 kg * 9.80665 m/s² = 80.4903325 N
    let on_spacer = PRELOAD_N + PART_KG * GRAVITY;
    assert!(
        close(carried("spacer seat"), on_spacer),
        "{}",
        carried("spacer seat")
    );
    assert!(close(on_spacer, 80.490_332_5));
    // barrel seat: that plus the spacer's weight, 0.02 kg * 9.80665 m/s² = 0.196133 N
    let on_barrel = on_spacer + SPACER_KG * GRAVITY;
    assert!(
        close(carried("barrel seat"), on_barrel),
        "{}",
        carried("barrel seat")
    );
    assert!(solution.reactions.iter().all(|r| !r.in_tension));
    // the bore stays open (the barrel grows more than the part) and nothing interferes
    assert!(solution.closed.is_empty(), "{:?}", solution.closed);
    assert!(solution.interferences.is_empty());
    // what is left free carries no load: both parts' two lateral shifts and spin
    assert_eq!(solution.free_motions.len(), 6);
}

#[test]
fn a_preload_between_two_moving_parts_does_not_reach_the_ground() {
    // a clip presses the far part onto the spacer with 25 N: equal and opposite on the two, so the
    // spacer's seat carries it and the barrel's seat does not
    let assembly = stack(17.0e-6);
    let mut case = heated();
    case.preloads.push(Preload {
        name: "clip".to_string(),
        a: 2,
        b: 1,
        at: point(0.0, 0.0, SEAT_Z + SPACER_LENGTH + 2.0),
        direction: vector(0.0, 0.0, -1.0),
        force: Force::new(25.0),
    });
    let solution = solve(&assembly, &case).unwrap();
    let carried = |prefix: &str| -> f64 {
        solution
            .reactions
            .iter()
            .filter(|r| assembly.joints[r.joint].name.starts_with(prefix))
            .map(|r| r.force.value())
            .sum()
    };
    // spacer seat: 80 N + 25 N + 0.05 kg * 9.80665 m/s²; barrel seat: 80 N + (0.05 + 0.02) kg * 9.80665 m/s²
    let on_spacer = PRELOAD_N + 25.0 + PART_KG * GRAVITY;
    let on_barrel = PRELOAD_N + (PART_KG + SPACER_KG) * GRAVITY;
    assert!(
        close(carried("spacer seat"), on_spacer),
        "{}",
        carried("spacer seat")
    );
    assert!(
        close(carried("barrel seat"), on_barrel),
        "{}",
        carried("barrel seat")
    );
}
