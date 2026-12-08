//! Roadmap row `own-meshers` (R17), spec E4-18 and ADR-0054: several parts built from parameters bonded into one
//! in-house mesh where their planar faces coincide.
//!
//! oracle: property `rumi-validate` checkers and R6's 15 degrees; closed-form areas of the exposed and bonded
//! annuli, cylinders and sphere caps

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use rumi_core::tolerance::MESH_CHORD;
use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::mesh_parts;
use rumi_parts::{
    Barrel, BoreStep, CapFace, CappedDisc, Frame, Part, PartSpec, Profile, Ring, axis_frame,
};
use rumi_validate::{BrepChecks, Check, Validate};

mod tolerances;
use tolerances::AREA_CHORD_FACTOR;

/// R6's bar: the smallest dihedral of every tet, in degrees, must be above this (as `tests/r6.rs`).
const R6_MIN_DIHEDRAL_DEG: f64 = 15.0;

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn at_z(z: f64) -> Frame {
    Frame {
        origin: Point3 {
            x: mm(0.0),
            y: mm(0.0),
            z: mm(z),
        },
        ..axis_frame()
    }
}

/// A face's closed form: its tag, its area in mm^2, the length of its circular edges in mm, and its radius of
/// curvature in mm (`None` on a plane).
struct Face {
    tag: String,
    area: f64,
    arcs: f64,
    radius: Option<f64>,
}

fn face(tag: &str, area: f64, arcs: f64, radius: Option<f64>) -> Face {
    Face {
        tag: tag.to_string(),
        area,
        arcs,
        radius,
    }
}

fn v(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn triangle_area(m: &VolumeMesh, t: [usize; 3]) -> f64 {
    let [a, b, c] = t.map(|i| v(m.nodes[i]));
    let (u, w) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
}

/// The triangles where tets of two regions meet: each tet face that one tet of each of two regions has.
fn interface(m: &VolumeMesh) -> Vec<[usize; 3]> {
    let mut by_face: BTreeMap<[usize; 3], BTreeSet<&str>> = BTreeMap::new();
    for (t, region) in m.tets.iter().zip(&m.regions) {
        for f in [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]] {
            let mut k = f.map(|i| t[i]);
            k.sort_unstable();
            by_face.entry(k).or_default().insert(region);
        }
    }
    by_face
        .into_iter()
        .filter(|(_, r)| r.len() == 2)
        .map(|(k, _)| k)
        .collect()
}

/// The bound on a face's area error: the chord's sag along its circular edges and its tilt on a curved face
/// (`tests/tolerances.rs`, `AREA_CHORD_FACTOR`).
fn bound(f: &Face) -> f64 {
    AREA_CHORD_FACTOR
        * MESH_CHORD.length().value()
        * (f.arcs + f.radius.map_or(0.0, |r| f.area / r))
}

/// Every checker of `m` ran and passed, its smallest dihedral is above R6's 15 degrees, its regions are
/// `regions`, its boundary tags are exactly `faces`' (no tag for a wholly bonded face, ADR-0054), each with its
/// closed-form area within the chord bound, and the triangles between the two regions have the bonded annulus'
/// area within its bound.
fn bonded_meets_r6(name: &str, m: &VolumeMesh, regions: &[&str], faces: &[Face], bonded: &Face) {
    let report = m.validate();
    assert!(report.is_pass(), "{name}: {report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{name}: {check} did not run");
    }
    let min = report
        .min_dihedral()
        .expect("a dihedral range")
        .radians()
        .to_degrees();
    assert!(
        min > R6_MIN_DIHEDRAL_DEG,
        "{name}: minimum dihedral {min} degrees"
    );
    let have: BTreeSet<&str> = m.regions.iter().map(String::as_str).collect();
    assert_eq!(
        have,
        regions.iter().copied().collect::<BTreeSet<_>>(),
        "{name}: regions"
    );
    let want: BTreeSet<&str> = faces.iter().map(|f| f.tag.as_str()).collect();
    let tags: BTreeSet<&str> = m.boundary.keys().map(String::as_str).collect();
    assert_eq!(tags, want, "{name}: boundary tags");
    let mut worst = 0.0_f64;
    for f in faces {
        let got: f64 = m.boundary[&f.tag]
            .iter()
            .map(|t| triangle_area(m, *t))
            .sum();
        let b = bound(f);
        worst = worst.max((got - f.area).abs() / b);
        assert!(
            (got - f.area).abs() <= b,
            "{name} {}: area {got} mm^2 vs closed form {} mm^2, bound {b}",
            f.tag,
            f.area
        );
    }
    let shared = interface(m);
    let got: f64 = shared.iter().map(|t| triangle_area(m, *t)).sum();
    let b = bound(bonded);
    assert!(
        (got - bonded.area).abs() <= b,
        "{name}: bonded area {got} mm^2 vs closed form {} mm^2, bound {b}",
        bonded.area
    );
    println!(
        "{name}: {} nodes, {} tets, minimum dihedral {min:.2} degrees, {} tags, worst area error {worst:.3} of its \
         bound, {} bonded triangles of {got:.4} mm^2 against {:.4} ({:.3} of its bound)",
        m.nodes.len(),
        m.tets.len(),
        faces.len(),
        shared.len(),
        bonded.area,
        (got - bonded.area).abs() / b
    );
}

fn annulus(a: f64, b: f64) -> f64 {
    PI * (a * a - b * b).abs()
}

fn circles(a: f64, b: f64) -> f64 {
    2.0 * PI * (a + b)
}

/// A ring of radii 9 and 12 mm, 2.5 mm long, from `z`.
fn ring(name: &str, z: f64) -> Ring {
    Ring {
        name: name.into(),
        frame: at_z(z),
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(2.5),
    }
}

/// Given a spacer (radii 9 and 12 mm, 2.5 mm long, from z = 0) and a retainer of the same section on its end
/// (from z = 2.5 mm), the spacer's `end1` and the retainer's `end0` the same annulus; when `mesh_parts` meshes
/// them at 1 mm; then one bonded mesh: every checker passes, the smallest dihedral is above R6's 15 degrees, the
/// regions are the two names, the two bonded ends carry no tag (wholly bonded, ADR-0054), each other face keeps
/// its tag with its closed-form area, and the triangles between the regions are the annulus.
/// oracle: property `rumi-validate` checkers and R6's 15 degrees; closed-form annulus and cylinder areas
#[test]
fn a_retainer_on_a_spacer_bonds_as_tet4() {
    let parts: Vec<Part> = [
        PartSpec::Spacer(ring("spacer", 0.0)),
        PartSpec::Retainer(ring("retainer", 2.5)),
    ]
    .iter()
    .map(|s| s.build(BrepChecks).expect("the ring builds"))
    .collect();
    let m = mesh_parts(&parts, mm(1.0)).expect("the spacer and the retainer mesh bonded");
    let (ri, ro, l) = (9.0, 12.0, 2.5);
    let mut faces = Vec::new();
    for (name, end) in [("spacer", "end0"), ("retainer", "end1")] {
        faces.push(face(
            &format!("{name}:inner"),
            2.0 * PI * ri * l,
            2.0 * 2.0 * PI * ri,
            Some(ri),
        ));
        faces.push(face(
            &format!("{name}:outer"),
            2.0 * PI * ro * l,
            2.0 * 2.0 * PI * ro,
            Some(ro),
        ));
        faces.push(face(
            &format!("{name}:{end}"),
            annulus(ro, ri),
            circles(ro, ri),
            None,
        ));
    }
    let bonded = face("bond", annulus(ro, ri), circles(ro, ri), None);
    bonded_meets_r6(
        "spacer and retainer 1 mm",
        &m,
        &["retainer", "spacer"],
        &faces,
        &bonded,
    );
}

fn sag(r: f64, a: f64) -> f64 {
    r - (r * r - a * a).sqrt()
}

/// The triplet's first lens (`fixtures/step/triplet.py`, `LENSES[0]`) as a capped disc: rim 12.43 mm, vertices
/// at z -0.091 and 4.279 mm, the front a sphere of radius 60 mm to a cap radius of 11 mm (then the seat), the
/// back a sphere of radius 40 mm to the rim.
fn lens1() -> CappedDisc {
    CappedDisc {
        name: "lens1".into(),
        frame: at_z(-0.091),
        radius: mm(12.43),
        thickness: mm(4.279 + 0.091),
        front: CapFace {
            profile: Profile::Sphere { radius: mm(60.0) },
            cap_radius: Some(mm(11.0)),
        },
        back: CapFace {
            profile: Profile::Sphere { radius: mm(-40.0) },
            cap_radius: None,
        },
        front_tag: Some("opt:0".into()),
        back_tag: Some("opt:1".into()),
    }
}

/// The first cell of the triplet's barrel (`fixtures/step/triplet.py`): outer radius 14.5 mm from `BARREL_Z`'s
/// -1.914 mm, a hole of radius (11 + 12.43) / 2 up to lens 1's seat plane (its front vertex plus the sag of
/// its front at the cap radius), then the bore of radius 12.43 + 0.5 up to `CEIL1`, 6 mm.
fn cell() -> (Barrel, [(f64, f64, f64); 2]) {
    let (z0, ceil, seat) = (-1.914, 6.0, -0.091 + sag(60.0, 11.0));
    let steps = [((11.0 + 12.43) / 2.0, z0, seat), (12.43 + 0.5, seat, ceil)];
    let barrel = Barrel {
        name: "barrel".into(),
        frame: at_z(z0),
        outer_radius: mm(14.5),
        bore: steps
            .iter()
            .map(|&(r, a, b)| BoreStep {
                radius: mm(r),
                length: mm(b - a),
            })
            .collect(),
    };
    (barrel, steps)
}

/// Given the triplet's first lens as a capped disc whose seat (the annulus from 11 to 12.43 mm) lies on the
/// seat of the barrel's first cell (the shoulder from 11.715 to 12.93 mm), both built from `triplet.py`'s
/// numbers; when `mesh_parts` meshes them at 1 mm; then one bonded mesh: every checker passes, the smallest
/// dihedral is above R6's 15 degrees, each part keeps its tags, the two seats keep theirs on what is exposed
/// (the lens's from 11 to 11.715 mm, the barrel's from 12.43 to 12.93 mm) with that closed-form area, and the
/// triangles between the regions are the overlap, the annulus from 11.715 to 12.43 mm.
/// oracle: property `rumi-validate` checkers and R6's 15 degrees; closed-form annulus, cylinder and cap areas
#[test]
fn a_capped_disc_on_a_barrel_seat_bonds_as_tet4() {
    let (barrel, steps) = cell();
    let parts: Vec<Part> = [PartSpec::CappedDisc(lens1()), PartSpec::Barrel(barrel)]
        .iter()
        .map(|s| s.build(BrepChecks).expect("the part builds"))
        .collect();
    let m = mesh_parts(&parts, mm(1.0)).expect("the lens and the barrel mesh bonded");
    let (rim, a, rf, rb) = (12.43, 11.0, 60.0, 40.0);
    let (hole, bore) = (steps[0].0, steps[1].0);
    let (z0, z1) = (steps[0].1, steps[1].2);
    let edge = 4.279 + 0.091 - sag(rf, a) - sag(rb, rim);
    let ro = 14.5;
    let faces = vec![
        face("opt:0", 2.0 * PI * rf * sag(rf, a), 2.0 * PI * a, Some(rf)),
        face(
            "opt:1",
            2.0 * PI * rb * sag(rb, rim),
            2.0 * PI * rim,
            Some(rb),
        ),
        face(
            "lens1:rim",
            2.0 * PI * rim * edge,
            2.0 * 2.0 * PI * rim,
            Some(rim),
        ),
        face("lens1:seat0", annulus(hole, a), circles(hole, a), None),
        face(
            "barrel:outer",
            2.0 * PI * ro * (z1 - z0),
            2.0 * 2.0 * PI * ro,
            Some(ro),
        ),
        face("barrel:end0", annulus(ro, hole), circles(ro, hole), None),
        face("barrel:end1", annulus(ro, bore), circles(ro, bore), None),
        face(
            "barrel:bore0",
            2.0 * PI * hole * (steps[0].2 - steps[0].1),
            2.0 * 2.0 * PI * hole,
            Some(hole),
        ),
        face(
            "barrel:bore1",
            2.0 * PI * bore * (steps[1].2 - steps[1].1),
            2.0 * 2.0 * PI * bore,
            Some(bore),
        ),
        face("barrel:seat0", annulus(bore, rim), circles(bore, rim), None),
    ];
    let bonded = face("bond", annulus(rim, hole), circles(rim, hole), None);
    bonded_meets_r6(
        "lens 1 on the barrel's seat 1 mm",
        &m,
        &["barrel", "lens1"],
        &faces,
        &bonded,
    );
}

/// `fixtures/step/triplet.py`'s `LENSES`: per lens its rim radius, the `z` of its front (lower) and back (upper)
/// vertices, the front's radius of curvature and cap radius (the seat runs from it to the rim) and the back's
/// radius of curvature (to the rim), in mm.
const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];

/// Lens `k` of the triplet as a capped disc named `lens<k + 1>`, its front tagged `opt:<2 k>` and its back
/// `opt:<2 k + 1>` (`fixtures/step/triplet.faces.json`'s numbering).
fn triplet_lens(k: usize) -> CappedDisc {
    let (rim, zb, zt, rb, ab, rt) = LENSES[k];
    CappedDisc {
        name: format!("lens{}", k + 1),
        frame: at_z(zb),
        radius: mm(rim),
        thickness: mm(zt - zb),
        front: CapFace {
            profile: Profile::Sphere { radius: mm(rb) },
            cap_radius: Some(mm(ab)),
        },
        back: CapFace {
            profile: Profile::Sphere { radius: mm(-rt) },
            cap_radius: None,
        },
        front_tag: Some(format!("opt:{}", 2 * k)),
        back_tag: Some(format!("opt:{}", 2 * k + 1)),
    }
}

/// The triplet's barrel steps as `tests/parts.rs` builds them from `triplet.py` (`BARREL_Z` -1.914 to 19.5 mm,
/// `CEIL1` 6, `CEIL2` 12.5, `CLEARANCE` 0.5): per lens a hole of radius (cap radius + rim) / 2 up to its seat
/// plane, then a bore of the rim plus the clearance up to the next ceiling. (radius, from z, to z), in mm.
fn triplet_steps() -> Vec<(f64, f64, f64)> {
    let (z0, z1, ceil1, ceil2, clearance) = (-1.914, 19.5, 6.0, 12.5, 0.5);
    let seat = |k: usize| LENSES[k].1 + sag(LENSES[k].3, LENSES[k].4);
    let hole = |k: usize| (LENSES[k].4 + LENSES[k].0) / 2.0;
    let bore = |k: usize| LENSES[k].0 + clearance;
    vec![
        (hole(0), z0, seat(0)),
        (bore(0), seat(0), ceil1),
        (hole(1), ceil1, seat(1)),
        (bore(1), seat(1), ceil2),
        (hole(2), ceil2, seat(2)),
        (bore(2), seat(2), z1),
    ]
}

fn triplet_barrel() -> Barrel {
    let steps = triplet_steps();
    Barrel {
        name: "barrel".into(),
        frame: at_z(steps[0].1),
        outer_radius: mm(14.5),
        bore: steps
            .iter()
            .map(|&(r, a, b)| BoreStep {
                radius: mm(r),
                length: mm(b - a),
            })
            .collect(),
    }
}

/// The triplet's exposed faces in closed form (each lens's seat and the barrel's three lens seats only where the
/// other part does not cover them), and the bonded overlaps: per lens the annulus from the barrel's hole to the
/// lens's rim.
fn triplet_faces() -> (Vec<Face>, Face) {
    let steps = triplet_steps();
    let ro = 14.5;
    let mut faces = vec![
        face(
            "barrel:outer",
            2.0 * PI * ro * (steps[5].2 - steps[0].1),
            2.0 * 2.0 * PI * ro,
            Some(ro),
        ),
        face(
            "barrel:end0",
            annulus(ro, steps[0].0),
            circles(ro, steps[0].0),
            None,
        ),
        face(
            "barrel:end1",
            annulus(ro, steps[5].0),
            circles(ro, steps[5].0),
            None,
        ),
    ];
    for (k, &(r, a, b)) in steps.iter().enumerate() {
        faces.push(face(
            &format!("barrel:bore{k}"),
            2.0 * PI * r * (b - a),
            2.0 * 2.0 * PI * r,
            Some(r),
        ));
    }
    let (mut bonded, mut bonded_arcs) = (0.0, 0.0);
    for (k, &(rim, zb, zt, rb, ab, rt)) in LENSES.iter().enumerate() {
        let (hole, bore) = (steps[2 * k].0, steps[2 * k + 1].0);
        let name = format!("lens{}", k + 1);
        let edge = zt - zb - sag(rb, ab) - sag(rt, rim);
        faces.push(face(
            &format!("opt:{}", 2 * k),
            2.0 * PI * rb * sag(rb, ab),
            2.0 * PI * ab,
            Some(rb),
        ));
        faces.push(face(
            &format!("opt:{}", 2 * k + 1),
            2.0 * PI * rt * sag(rt, rim),
            2.0 * PI * rim,
            Some(rt),
        ));
        faces.push(face(
            &format!("{name}:rim"),
            2.0 * PI * rim * edge,
            2.0 * 2.0 * PI * rim,
            Some(rim),
        ));
        faces.push(face(
            &format!("{name}:seat0"),
            annulus(hole, ab),
            circles(hole, ab),
            None,
        ));
        faces.push(face(
            &format!("barrel:seat{}", 2 * k),
            annulus(bore, rim),
            circles(bore, rim),
            None,
        ));
        bonded += annulus(rim, hole);
        bonded_arcs += circles(rim, hole);
    }
    // The two ceilings, whole: no part touches them.
    for k in [1, 3] {
        faces.push(face(
            &format!("barrel:seat{k}"),
            annulus(steps[k].0, steps[k + 1].0),
            circles(steps[k].0, steps[k + 1].0),
            None,
        ));
    }
    (faces, face("bond", bonded, bonded_arcs, None))
}

/// The triplet's barrel and three lenses built from `triplet.py`'s numbers.
fn triplet() -> Vec<PartSpec> {
    let mut specs = vec![PartSpec::Barrel(triplet_barrel())];
    specs.extend((0..3).map(|k| PartSpec::CappedDisc(triplet_lens(k))));
    specs
}

/// Given the triplet from parameters (`triplet.py`'s barrel and its three lenses as capped discs, each seated on
/// its shoulder, the caps tagged `opt:0` to `opt:5`); when `mesh_parts` meshes them at 1 mm; then one bonded mesh:
/// every checker passes, the smallest dihedral is above R6's 15 degrees, the regions are the four names, every
/// face keeps its tag with its closed-form area (each seat only where it is exposed), and the triangles between
/// regions are the three seat overlaps.
/// oracle: property `rumi-validate` checkers and R6's 15 degrees; closed-form annulus, cylinder and cap areas
#[test]
fn the_triplet_from_parameters_bonds_as_tet4() {
    let parts: Vec<Part> = triplet()
        .iter()
        .map(|s| s.build(BrepChecks).expect("the part builds"))
        .collect();
    let m = mesh_parts(&parts, mm(1.0)).expect("the triplet meshes bonded");
    let (faces, bonded) = triplet_faces();
    bonded_meets_r6(
        "triplet from parameters 1 mm",
        &m,
        &["barrel", "lens1", "lens2", "lens3"],
        &faces,
        &bonded,
    );
}
