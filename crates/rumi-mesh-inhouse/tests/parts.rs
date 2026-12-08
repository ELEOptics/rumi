//! Roadmap row `own-meshers` (R17), spec E4-18: parts built from parameters, meshed in-house, keep their tags.
//!
//! oracle: property `rumi-validate` checkers and R6's 15 degrees; closed-form face areas (disc, annulus, cylinder)

use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_core::tolerance::MESH_CHORD;
use rumi_core::units::{Angle, Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Order, mesh_parts, mesh_parts_run, open_mesh};
use rumi_parts::{Barrel, BoreStep, Disc, Frame, Pad, PartSpec, Profile, Ring, axis_frame};
use rumi_validate::{BrepChecks, Check, Validate};

mod tolerances;
use tolerances::AREA_CHORD_FACTOR;

/// R6's bar: the smallest dihedral of every tet, in degrees, must be above this (as `tests/r6.rs`).
const R6_MIN_DIHEDRAL_DEG: f64 = 15.0;

fn mm(v: f64) -> Length {
    Length::new(v)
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

/// The summed area of `tag`'s boundary triangles, in mm^2.
fn tag_area(m: &VolumeMesh, tag: &str) -> f64 {
    let v = |p: Point3| [p.x.value(), p.y.value(), p.z.value()];
    m.boundary[tag]
        .iter()
        .map(|t| {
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
        })
        .sum()
}

/// R6 on `m`, and each of `faces` a boundary tag of `m` whose triangles have the face's closed-form area within
/// the chord bound (`AREA_CHORD_FACTOR`); no other boundary tag.
fn meets_r6_with_tags(name: &str, m: &VolumeMesh, faces: &[Face]) {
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
    let want: BTreeSet<&str> = faces.iter().map(|f| f.tag.as_str()).collect();
    let have: BTreeSet<&str> = m.boundary.keys().map(String::as_str).collect();
    assert_eq!(have, want, "{name}: boundary tags");
    let chord = MESH_CHORD.length().value();
    let mut worst = 0.0_f64;
    for f in faces {
        let got = tag_area(m, &f.tag);
        let bound = AREA_CHORD_FACTOR * chord * (f.arcs + f.radius.map_or(0.0, |r| f.area / r));
        worst = worst.max((got - f.area).abs() / bound);
        assert!(
            (got - f.area).abs() <= bound,
            "{name} {}: area {got} mm^2 vs closed form {} mm^2, bound {bound}",
            f.tag,
            f.area
        );
    }
    println!(
        "{name}: {} nodes, {} tets, minimum dihedral {min:.2} degrees, {} tags, worst area error {worst:.3} of its bound",
        m.nodes.len(),
        m.tets.len(),
        faces.len()
    );
}

/// `fixtures/mirror/README.md`'s blank from parameters, a disc: radius 100 mm, 10 mm thick, the front `opt:0` at
/// `z = 0` facing `-z`, three pads of radius 3 mm at 64.5 mm from the axis at 90, 210 and 330 degrees.
fn mirror() -> PartSpec {
    PartSpec::Disc(Disc {
        name: "mirror".into(),
        frame: axis_frame(),
        radius: mm(100.0),
        thickness: mm(10.0),
        front: Profile::Flat,
        front_tag: Some("opt:0".into()),
        pads: [90.0_f64, 210.0, 330.0]
            .into_iter()
            .map(|deg| Pad {
                radial: mm(64.5),
                azimuth: Angle::new(deg.to_radians()),
                radius: mm(3.0),
            })
            .collect(),
    })
}

/// The mirror's faces in closed form: two discs (the back less its pads), four quarter cylinders, three pads.
fn mirror_faces() -> Vec<Face> {
    let (r, t, pad) = (100.0, 10.0, 3.0);
    let mut faces = vec![
        face("opt:0", PI * r * r, 2.0 * PI * r, None),
        face(
            "mirror:back",
            PI * r * r - 3.0 * PI * pad * pad,
            2.0 * PI * r + 3.0 * 2.0 * PI * pad,
            None,
        ),
    ];
    for k in 0..4 {
        // A quarter of the rim: two quarter circles and two straight edges.
        faces.push(face(
            &format!("mirror:rim{k}"),
            PI / 2.0 * r * t,
            PI * r,
            Some(r),
        ));
    }
    for k in 0..3 {
        faces.push(face(
            &format!("mirror:pad{k}"),
            PI * pad * pad,
            2.0 * PI * pad,
            None,
        ));
    }
    faces
}

/// The Cooke triplet's barrel from the numbers of `fixtures/step/triplet.py`: `OUTER` 14.5 mm, `BARREL_Z`
/// (-1.914, 19.5) mm, `CLEARANCE` 0.5 mm, `CEIL1` 6.0 and `CEIL2` 12.5 mm, and of each lens in `LENSES` its rim
/// radius, front vertex `z`, front radius of curvature and front aperture. As `barrel_profile` there: for
/// lens `k`, a hole of radius (aperture + rim) / 2 up to the lens's seat (`z` of the front vertex plus the sag
/// of the front face at its aperture), then a bore of radius rim + clearance up to the next ceiling. The steps
/// as (radius, from z, to z), in mm.
fn barrel_steps() -> Vec<(f64, f64, f64)> {
    // (rim radius, z of the front vertex, front radius of curvature, front aperture), `LENSES` columns 0, 1, 3, 4.
    let lenses = [
        (12.43, -0.091, 60.0, 11.0),
        (6.526, 8.202, 25.0, 5.5),
        (9.81, 14.789, 50.0, 8.5),
    ];
    let (z0, z1, ceil1, ceil2, clearance) = (-1.914, 19.5, 6.0, 12.5, 0.5);
    let sag = |r: f64, a: f64| r - (r * r - a * a).sqrt();
    let seat = |k: usize| lenses[k].1 + sag(lenses[k].2, lenses[k].3);
    let hole = |k: usize| (lenses[k].3 + lenses[k].0) / 2.0;
    let bore = |k: usize| lenses[k].0 + clearance;
    vec![
        (hole(0), z0, seat(0)),
        (bore(0), seat(0), ceil1),
        (hole(1), ceil1, seat(1)),
        (bore(1), seat(1), ceil2),
        (hole(2), ceil2, seat(2)),
        (bore(2), seat(2), z1),
    ]
}

const BARREL_OUTER_MM: f64 = 14.5;

fn barrel() -> PartSpec {
    let steps = barrel_steps();
    PartSpec::Barrel(Barrel {
        name: "barrel".into(),
        frame: Frame {
            origin: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(steps[0].1),
            },
            ..axis_frame()
        },
        outer_radius: mm(BARREL_OUTER_MM),
        bore: steps
            .iter()
            .map(|&(r, a, b)| BoreStep {
                radius: mm(r),
                length: mm(b - a),
            })
            .collect(),
    })
}

/// The barrel's faces in closed form: the outer cylinder, two end annuli, a cylinder per bore step and an
/// annulus per shoulder.
fn barrel_faces() -> Vec<Face> {
    let steps = barrel_steps();
    let ro = BARREL_OUTER_MM;
    let length = steps[steps.len() - 1].2 - steps[0].1;
    let annulus = |a: f64, b: f64| PI * (a * a - b * b).abs();
    let circles = |a: f64, b: f64| 2.0 * PI * (a + b);
    let (first, last) = (steps[0].0, steps[steps.len() - 1].0);
    let mut faces = vec![
        face(
            "barrel:outer",
            2.0 * PI * ro * length,
            2.0 * 2.0 * PI * ro,
            Some(ro),
        ),
        face("barrel:end0", annulus(ro, first), circles(ro, first), None),
        face("barrel:end1", annulus(ro, last), circles(ro, last), None),
    ];
    for (k, &(r, a, b)) in steps.iter().enumerate() {
        faces.push(face(
            &format!("barrel:bore{k}"),
            2.0 * PI * r * (b - a),
            2.0 * 2.0 * PI * r,
            Some(r),
        ));
    }
    for (k, w) in steps.windows(2).enumerate() {
        faces.push(face(
            &format!("barrel:seat{k}"),
            annulus(w[0].0, w[1].0),
            circles(w[0].0, w[1].0),
            None,
        ));
    }
    faces
}

/// Given the fixture mirror's blank built from parameters (radius 100 mm, 10 mm thick, three pads); when
/// `mesh_parts` meshes it at 10 mm; then every mesh checker passes, the smallest dihedral is above R6's 15
/// degrees, and the boundary tags are `opt:0`, `mirror:back`, `mirror:rim0` to `rim3` and `mirror:pad0` to
/// `pad2`, each with its face's closed-form area within the chord bound.
/// oracle: property `rumi-validate` checkers and R6's 15 degrees; closed-form areas of a disc and a cylinder
#[test]
fn the_fixture_mirror_from_parameters_meets_r6_with_its_tags() {
    let part = mirror().build(BrepChecks).expect("the mirror builds");
    let m = mesh_parts(&[part], mm(10.0)).expect("the mirror meshes");
    assert_eq!(
        m.regions.iter().collect::<BTreeSet<_>>(),
        BTreeSet::from([&"mirror".to_string()])
    );
    meets_r6_with_tags("mirror 10 mm", &m, &mirror_faces());
}

/// Given the Cooke triplet's barrel built from `fixtures/step/triplet.py`'s numbers; when `mesh_parts` meshes
/// it at 1 mm (the size `tests/r6.rs` meshes the triplet at); then every mesh checker passes, the smallest
/// dihedral is above 15 degrees, and the boundary tags are `barrel:outer`, `end0`, `end1`, `bore0` to `bore5`
/// and `seat0` to `seat4`, each with its closed-form area within the chord bound.
/// oracle: property `rumi-validate` checkers and R6's 15 degrees; closed-form areas of an annulus and a cylinder
#[test]
fn the_triplet_barrel_from_parameters_meets_r6_with_its_tags() {
    let part = barrel().build(BrepChecks).expect("the barrel builds");
    let m = mesh_parts(&[part], mm(1.0)).expect("the barrel meshes");
    assert_eq!(
        m.regions.iter().collect::<BTreeSet<_>>(),
        BTreeSet::from([&"barrel".to_string()])
    );
    meets_r6_with_tags("barrel 1 mm", &m, &barrel_faces());
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Given a spacer's parameters (inner radius 9 mm, outer 12 mm, 2.5 mm long) at 1 mm into a fresh root; when
/// `mesh_parts_run` runs twice; then the first run is a miss holding `parts.json`, `params.json`, `tags.json`
/// and `mesh.vtk`, the second a hit with the same id and mesh, `open_mesh` reads the run back as the mesh, and
/// the same parameters under another name are another run.
/// oracle: spec E2-04 (a hit is the existing run, untouched); metamorphic write then read is the identity
#[test]
fn a_run_of_parameters_is_a_hit_the_second_time() {
    let ring = |name: &str| {
        PartSpec::Spacer(Ring {
            name: name.into(),
            frame: axis_frame(),
            inner_radius: mm(9.0),
            outer_radius: mm(12.0),
            length: mm(2.5),
        })
    };
    let root = scratch("a_run_of_parameters_is_a_hit_the_second_time");
    let (run, mesh) =
        mesh_parts_run(&[ring("spacer")], mm(1.0), Order::Linear, &root).expect("the first run");
    assert!(!run.hit, "a fresh root has no run to hit");
    for file in ["parts.json", "params.json", "tags.json", "mesh.vtk"] {
        assert!(run.dir.join(file).is_file(), "{file} is missing");
    }
    let parts = std::fs::read_to_string(run.dir.join("parts.json")).unwrap();
    assert!(parts.contains("\"inner_radius_mm\":9.0"), "{parts}");
    let tags: BTreeSet<&str> = mesh.boundary.keys().map(String::as_str).collect();
    assert_eq!(
        tags,
        BTreeSet::from(["spacer:end0", "spacer:end1", "spacer:inner", "spacer:outer"])
    );
    assert!(open_mesh(&run.dir).expect("the run opens") == mesh);

    let (again, same) =
        mesh_parts_run(&[ring("spacer")], mm(1.0), Order::Linear, &root).expect("the second run");
    assert!(again.hit, "the same parameters are the same run");
    assert_eq!(again.id, run.id);
    assert!(same == mesh);

    let (other, _) =
        mesh_parts_run(&[ring("ring")], mm(1.0), Order::Linear, &root).expect("another name");
    assert!(!other.hit);
    assert_ne!(other.id, run.id);
}

/// Given parameters no part can have (an inner radius over the outer); when `mesh_parts_run` runs; then it is
/// `Failed` `parts` naming the part, and the runs root is not created.
/// oracle: spec E4-18 (Errors: parameters are refused before the runs root is touched)
#[test]
fn bad_parameters_leave_no_run() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bad_parameters_leave_no_run");
    let _ = std::fs::remove_dir_all(&root);
    let ring = PartSpec::Retainer(Ring {
        name: "retainer".into(),
        frame: axis_frame(),
        inner_radius: mm(12.0),
        outer_radius: mm(9.0),
        length: mm(2.5),
    });
    match mesh_parts_run(&[ring], mm(1.0), Order::Linear, &root) {
        Err(rumi_core::Error::Failed {
            what: "parts",
            detail,
        }) => assert!(detail.contains("retainer"), "{detail}"),
        other => panic!("expected parts, got {:?}", other.map(|(r, _)| r.id)),
    }
    assert!(!root.exists(), "a refused request made {}", root.display());
}

/// Given two discs, apart, that are both given the front tag `opt:0`; when `mesh_parts_run` runs them and
/// `mesh_parts` meshes them built; then each is
/// `Failed` `parts` naming the tag and both parts, and the runs root is not created: tags are unique across
/// parts, never merged under one key.
/// oracle: spec E4-18 (Errors: a tag given by two parts is refused before the runs root is touched)
#[test]
fn a_tag_two_parts_give_is_refused() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_tag_two_parts_give_is_refused");
    let _ = std::fs::remove_dir_all(&root);
    let disc = |name: &str, z: f64| {
        PartSpec::Disc(Disc {
            name: name.into(),
            frame: Frame {
                origin: Point3 {
                    x: mm(0.0),
                    y: mm(0.0),
                    z: mm(z),
                },
                ..axis_frame()
            },
            radius: mm(10.0),
            thickness: mm(2.0),
            front: Profile::Flat,
            front_tag: Some("opt:0".into()),
            pads: Vec::new(),
        })
    };
    let twice = [disc("a", 0.0), disc("b", 10.0)];
    let refused = |r: Result<VolumeMesh, rumi_core::Error>, what: &str| match r {
        Err(rumi_core::Error::Failed {
            what: "parts",
            detail,
        }) => {
            assert!(detail.contains("opt:0"), "{what}: {detail}");
            assert!(
                detail.contains("\"a\"") && detail.contains("\"b\""),
                "{what}: {detail}"
            );
        }
        other => panic!(
            "{what}: expected parts, got {:?}",
            other.map(|m| m.nodes.len())
        ),
    };
    refused(
        mesh_parts_run(&twice, mm(1.0), Order::Linear, &root).map(|(_, m)| m),
        "mesh_parts_run",
    );
    let built: Vec<_> = twice
        .iter()
        .map(|s| s.build(BrepChecks).expect("each disc builds"))
        .collect();
    refused(mesh_parts(&built, mm(1.0)), "mesh_parts");
    assert!(!root.exists(), "a refused request made {}", root.display());
}
