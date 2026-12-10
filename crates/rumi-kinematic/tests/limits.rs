//! The edges of the kinematic solve: a clearance the temperatures close, a part pushed aside by a
//! wall, a load nothing stops, contacts that cannot all hold, and input that names nothing.
//!
//! oracle: closed-form a radius's growth alpha r dT (the interference depth r (alpha_o - alpha_i) (-dT) - c of a disc in a cooled ring, and the push of a wall that has grown past its clearance)
//! oracle: property a load that nothing stops, contacts that cannot all hold and bad input are refused, never answered

mod tolerances;

use rumi_core::{Acceleration, Cte, Error, Force, Length, Mass, Point3, Temperature, Vector3};
use rumi_kinematic::{
    Assembly, Circle, Joint, JointKind, LoadCase, Part, Preload, SeatSurface, bore, ring_seat,
    solve,
};
use tolerances::{CLOSED_FORM_REL, ZERO_MM};

const ALPHA_RING: f64 = 23.6e-6;
const ALPHA_DISC: f64 = 7.1e-6;
const RIM_RADIUS: f64 = 20.0;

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

fn part(name: &str, datum: Point3, alpha: f64) -> Part {
    Part {
        name: name.to_string(),
        datum,
        alpha: Cte::new(alpha),
        mass: Mass::new(0.1),
        centre_of_mass: point(0.0, 0.0, 0.0),
    }
}

/// A disc (1) on a flat ring seat of a cell (0, the ground), inside the cell's bore with radial
/// clearance `gap`. The cell grows about `cell_datum`.
fn disc_in_cell(cell_datum: Point3, gap: f64, with_bore: bool) -> Assembly {
    let circle = |radius: f64| Circle {
        centre: point(0.0, 0.0, 0.0),
        axis: vector(0.0, 0.0, 1.0),
        radius: Length::new(radius),
    };
    let mut joints = ring_seat("seat", 1, 0, circle(16.0), SeatSurface::Flat).unwrap();
    if with_bore {
        joints.extend(bore("bore", 1, 0, circle(RIM_RADIUS), Length::new(gap), 8).unwrap());
    }
    Assembly {
        parts: vec![
            part("cell", cell_datum, ALPHA_RING),
            part("disc", point(0.0, 0.0, 0.0), ALPHA_DISC),
        ],
        ground: 0,
        joints,
    }
}

fn load(cell_change: f64, disc_change: f64, gravity: [f64; 3]) -> LoadCase {
    let reference = Temperature::from_celsius(20.0);
    LoadCase {
        reference,
        temperatures: vec![
            Temperature::from_celsius(20.0 + cell_change),
            Temperature::from_celsius(20.0 + disc_change),
        ],
        gravity: gravity.map(Acceleration::new),
        preloads: vec![Preload {
            name: "retainer".to_string(),
            a: 1,
            b: 0,
            at: point(0.0, 0.0, 5.0),
            direction: vector(0.0, 0.0, -1.0),
            force: Force::new(30.0),
        }],
    }
}

fn refused(result: Result<rumi_kinematic::Solution, Error>) -> String {
    match result {
        Err(Error::Failed {
            what: "kinematic",
            detail,
        }) => detail,
        other => panic!("expected a kinematic failure, got {other:?}"),
    }
}

#[test]
fn a_bore_that_shrinks_past_its_clearance_is_an_interference_of_known_depth() {
    // cooled by 60 K: the bore closes by 20 mm * (23.6e-6 - 7.1e-6) /K * 60 K = 0.0198 mm on a
    // clearance of 0.004 mm: 0.0158 mm of radial interference all round
    let assembly = disc_in_cell(point(0.0, 0.0, 0.0), 0.004, true);
    let solution = solve(&assembly, &load(-60.0, -60.0, [0.0, 0.0, -9.806_65])).unwrap();
    let want = RIM_RADIUS * (ALPHA_RING - ALPHA_DISC) * 60.0 - 0.004;
    assert!((want - 0.0158).abs() <= CLOSED_FORM_REL * want);
    assert_eq!(solution.interferences.len(), 8);
    for interference in &solution.interferences {
        assert!(
            assembly.joints[interference.joint]
                .name
                .starts_with("bore/")
        );
        let depth = interference.depth.value();
        assert!((depth - want).abs() <= CLOSED_FORM_REL * want, "{depth} mm");
    }
    // an interference is not a closed clearance, and the gripped disc stays centred
    assert!(solution.closed.is_empty());
    let centre = solution.displacement(1, point(0.0, 0.0, 0.0)).unwrap();
    assert!(centre[0].value().abs() <= ZERO_MM && centre[1].value().abs() <= ZERO_MM);
}

#[test]
fn a_gripped_part_is_held_under_a_lateral_load() {
    // the same interference with gravity sideways: the grip holds the disc, the solve does not fail,
    // and the disc does not move across the bore
    let assembly = disc_in_cell(point(0.0, 0.0, 0.0), 0.004, true);
    let solution = solve(&assembly, &load(-60.0, -60.0, [9.806_65, 0.0, 0.0])).unwrap();
    assert_eq!(solution.interferences.len(), 8);
    let centre = solution.displacement(1, point(0.0, 0.0, 0.0)).unwrap();
    assert!(centre[0].value().abs() <= ZERO_MM && centre[1].value().abs() <= ZERO_MM);
    // no reaction of a gripped facet is called a seat in tension
    for reaction in &solution.reactions {
        if assembly.joints[reaction.joint].name.starts_with("bore/") {
            assert!(!reaction.in_tension);
        }
    }
}

#[test]
fn a_wall_that_grows_past_its_clearance_pushes_the_part_aside() {
    // The cell grows about a datum 200 mm away on +x and is heated by 20 K; the disc stays cold. The
    // bore's wall at +x (20 mm from the axis, 180 mm from the datum) comes toward -x by
    // 23.6e-6 * 20 * 180 = 0.08496 mm, 0.03496 mm more than the 0.05 mm clearance: the disc is pushed
    // by that much and no further, and nothing interferes (the far wall has moved away).
    let assembly = disc_in_cell(point(200.0, 0.0, 0.0), 0.05, true);
    let solution = solve(&assembly, &load(20.0, 0.0, [0.0, 0.0, -9.806_65])).unwrap();
    assert!(
        solution.interferences.is_empty(),
        "{:?}",
        solution.interferences
    );
    let want = -(ALPHA_RING * 20.0 * (200.0 - RIM_RADIUS) - 0.05);
    assert!((want + 0.034_96).abs() <= CLOSED_FORM_REL * want.abs());
    let centre = solution.displacement(1, point(0.0, 0.0, 0.0)).unwrap();
    let pushed = centre[0].value();
    assert!(
        (pushed - want).abs() <= CLOSED_FORM_REL * want.abs(),
        "{pushed} mm"
    );
    assert!(centre[1].value().abs() <= ZERO_MM);
    let closed: Vec<&str> = solution
        .closed
        .iter()
        .map(|&j| assembly.joints[j].name.as_str())
        .collect();
    assert_eq!(closed, ["bore/0"]);
}

#[test]
fn a_load_that_nothing_stops_is_refused() {
    // no bore: gravity along +x slides the disc on its flat seat without end
    let assembly = disc_in_cell(point(0.0, 0.0, 0.0), 0.004, false);
    let detail = refused(solve(&assembly, &load(0.0, 0.0, [9.806_65, 0.0, 0.0])));
    assert!(detail.contains("free to move under the load"), "{detail}");
    assert!(detail.contains("disc"), "{detail}");
}

#[test]
fn contacts_that_cannot_all_hold_are_refused_by_name() {
    // two seat points on one line of action, 10 mm apart along it, on a part that grows: both gaps
    // cannot stay shut
    let contact = |name: &str, z: f64| Joint {
        name: name.to_string(),
        a: 1,
        b: 0,
        at: point(0.0, 0.0, z),
        normal: vector(0.0, 0.0, 1.0),
        kind: JointKind::Contact,
    };
    let mut assembly = disc_in_cell(point(0.0, 0.0, 0.0), 0.004, false);
    assembly.joints = vec![contact("lower", 0.0), contact("upper", 10.0)];
    let detail = refused(solve(&assembly, &load(0.0, 40.0, [0.0, 0.0, 0.0])));
    assert!(
        detail.contains("lower") && detail.contains("upper"),
        "{detail}"
    );
    // at one temperature the same two contacts are redundant, not inconsistent
    assert!(solve(&assembly, &load(0.0, 0.0, [0.0, 0.0, 0.0])).is_ok());
}

#[test]
fn input_that_names_nothing_is_refused() {
    let good = disc_in_cell(point(0.0, 0.0, 0.0), 0.004, true);
    let case = load(0.0, 0.0, [0.0, 0.0, -9.806_65]);
    assert!(solve(&good, &case).is_ok());

    let mut no_such_part = good.clone();
    no_such_part.joints[0].a = 7;
    assert!(refused(solve(&no_such_part, &case)).contains("seat/0"));

    let mut no_normal = good.clone();
    no_normal.joints[1].normal = vector(0.0, 0.0, 0.0);
    assert!(refused(solve(&no_normal, &case)).contains("seat/1"));

    let mut no_gap = good.clone();
    no_gap.joints[4].kind = JointKind::Clearance {
        gap: Length::new(0.0),
    };
    assert!(refused(solve(&no_gap, &case)).contains("bore/1"));

    let mut short = case.clone();
    short.temperatures.pop();
    assert!(refused(solve(&good, &short)).contains("temperature"));

    let mut no_ground = good.clone();
    no_ground.ground = 2;
    assert!(refused(solve(&no_ground, &case)).contains("ground"));

    // a bore needs three facets to close a circle; a ring needs a radius and an axis
    let circle = Circle {
        centre: point(0.0, 0.0, 0.0),
        axis: vector(0.0, 0.0, 1.0),
        radius: Length::new(5.0),
    };
    assert!(bore("bore", 1, 0, circle, Length::new(0.01), 2).is_err());
    let flat = Circle {
        axis: vector(0.0, 0.0, 0.0),
        ..circle
    };
    assert!(ring_seat("seat", 1, 0, flat, SeatSurface::Flat).is_err());
}
