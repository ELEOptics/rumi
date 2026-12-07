//! R15: a 3-2-1 mount leaves a rigid part no free motion, and taking any one of its six contacts away
//! leaves exactly one (roadmap row `kinematic`).
//!
//! oracle: property a 3-2-1 mount leaves no free motion (six independent point contacts on a rigid body; five leave one)

use rumi_core::{Acceleration, Cte, Length, Mass, Point3, Temperature, Vector3};
use rumi_kinematic::{Assembly, Joint, JointKind, LoadCase, Part, solve};

/// One 3-2-1 layout in its own frame: three contacts on the plane z = 0 (normal +z), two on y = 0
/// (normal +y), one on x = 0 (normal +x); then the whole mount is turned by `turn` (rad) about z, by
/// `tilt` about the turned y, and moved by `shift` (mm).
struct Layout {
    three: [[f64; 2]; 3],
    two: [[f64; 2]; 2],
    one: [f64; 2],
    turn: f64,
    tilt: f64,
    shift: [f64; 3],
}

/// Fixed, irregular geometries: none has its three points in line or its two points on one normal.
const LAYOUTS: [Layout; 6] = [
    Layout {
        three: [[10.0, 5.0], [90.0, 12.0], [40.0, 70.0]],
        two: [[15.0, 8.0], [85.0, 11.0]],
        one: [35.0, 9.0],
        turn: 0.0,
        tilt: 0.0,
        shift: [0.0, 0.0, 0.0],
    },
    Layout {
        three: [[3.0, 4.0], [61.0, -7.0], [22.0, 48.0]],
        two: [[-12.0, 20.0], [70.0, 3.0]],
        one: [18.0, 31.0],
        turn: 0.7,
        tilt: 0.0,
        shift: [5.0, -3.0, 11.0],
    },
    Layout {
        three: [[-30.0, -20.0], [45.0, -25.0], [5.0, 60.0]],
        two: [[-25.0, 14.0], [33.0, 40.0]],
        one: [-8.0, 27.0],
        turn: 2.1,
        tilt: 0.4,
        shift: [-40.0, 12.0, 6.0],
    },
    Layout {
        three: [[0.0, 0.0], [250.0, 3.0], [120.0, 180.0]],
        two: [[20.0, 60.0], [230.0, 15.0]],
        one: [100.0, 45.0],
        turn: -1.3,
        tilt: 1.1,
        shift: [300.0, 200.0, -150.0],
    },
    Layout {
        three: [[1.0, 0.5], [4.0, 0.2], [2.5, 3.0]],
        two: [[0.4, 1.0], [3.6, 2.2]],
        one: [1.7, 0.9],
        turn: 0.25,
        tilt: -0.9,
        shift: [0.0, 0.0, 2.0],
    },
    Layout {
        three: [[12.0, 30.0], [80.0, 31.0], [47.0, 90.0]],
        two: [[14.0, 55.0], [79.0, 5.0]],
        one: [44.0, 62.0],
        turn: 3.0,
        tilt: 2.4,
        shift: [-7.0, -9.0, 4.0],
    },
];

impl Layout {
    /// A vector of the mount's own frame, in the global frame.
    fn turned(&self, v: [f64; 3]) -> [f64; 3] {
        let (st, ct) = self.turn.sin_cos();
        let (si, ci) = self.tilt.sin_cos();
        // about y by `tilt`, then about z by `turn`
        let w = [ci * v[0] + si * v[2], v[1], -si * v[0] + ci * v[2]];
        [ct * w[0] - st * w[1], st * w[0] + ct * w[1], w[2]]
    }

    fn contact(&self, name: &str, at: [f64; 3], normal: [f64; 3]) -> Joint {
        let at = self.turned(at);
        let normal = self.turned(normal);
        let length = |v: f64| Length::new(v);
        Joint {
            name: name.to_string(),
            a: 1,
            b: 0,
            at: Point3 {
                x: length(at[0] + self.shift[0]),
                y: length(at[1] + self.shift[1]),
                z: length(at[2] + self.shift[2]),
            },
            normal: Vector3 {
                x: length(normal[0]),
                y: length(normal[1]),
                z: length(normal[2]),
            },
            kind: JointKind::Contact,
        }
    }

    fn contacts(&self) -> Vec<Joint> {
        let mut joints = Vec::new();
        for (i, p) in self.three.iter().enumerate() {
            joints.push(self.contact(&format!("three/{i}"), [p[0], p[1], 0.0], [0.0, 0.0, 1.0]));
        }
        for (i, p) in self.two.iter().enumerate() {
            joints.push(self.contact(&format!("two/{i}"), [p[0], 0.0, p[1]], [0.0, 1.0, 0.0]));
        }
        joints.push(self.contact("one", [0.0, self.one[0], self.one[1]], [1.0, 0.0, 0.0]));
        joints
    }
}

fn mount(joints: Vec<Joint>) -> Assembly {
    let part = |name: &str| Part {
        name: name.to_string(),
        datum: Point3::default(),
        alpha: Cte::new(0.0),
        mass: Mass::new(1.0),
        centre_of_mass: Point3::default(),
    };
    Assembly {
        parts: vec![part("base"), part("mounted part")],
        ground: 0,
        joints,
    }
}

fn no_load() -> LoadCase {
    let room = Temperature::from_celsius(20.0);
    LoadCase {
        reference: room,
        temperatures: vec![room; 2],
        gravity: [Acceleration::new(0.0); 3],
        preloads: Vec::new(),
    }
}

#[test]
fn six_contacts_leave_no_free_motion() {
    for (case, layout) in LAYOUTS.iter().enumerate() {
        let solution = solve(&mount(layout.contacts()), &no_load()).unwrap();
        assert!(
            solution.free_motions.is_empty(),
            "layout {case}: {} free motions",
            solution.free_motions.len()
        );
    }
}

#[test]
fn any_five_of_the_six_leave_exactly_one() {
    for (case, layout) in LAYOUTS.iter().enumerate() {
        for removed in 0..6 {
            let mut joints = layout.contacts();
            let gone = joints.remove(removed);
            let solution = solve(&mount(joints), &no_load()).unwrap();
            assert_eq!(
                solution.free_motions.len(),
                1,
                "layout {case} without {}",
                gone.name
            );
            // the motion left is the mounted part's; the base is the ground
            let free = &solution.free_motions[0];
            assert_eq!(free.twists.len(), 2);
            assert_eq!(free.twists[0], Default::default());
            assert_ne!(free.twists[1], Default::default());
        }
    }
}
