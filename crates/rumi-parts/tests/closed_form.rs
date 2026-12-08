//! Parts from parameters (spec E4-18, ADR-0063): each generated part's volume, area and tagged face areas
//! against the formula, and every face tagged once.
//!
//! oracle: closed-form disc pi a^2 t, annulus pi (b^2 - a^2), cylinder wall 2 pi r l, spherical cap V = pi h^2 (3R - h)/3 and A = 2 pi R h with h = R - sqrt(R^2 - a^2)

mod tolerances;

use std::collections::BTreeSet;
use std::f64::consts::PI;

use rumi_brep::mass::{face_area, properties};
use rumi_core::units::{Angle, Length, Point3, Vector3};
use rumi_nurbs::Frame;
use rumi_parts::{
    Barrel, BoreStep, CapFace, CappedDisc, Disc, Pad, Part, PartError, PartSpec, Profile, Ring,
    axis_frame,
};
use rumi_validate::{BrepChecks, Check, Validate};
use tolerances::MASS_REL;

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn close(what: &str, got: f64, want: f64) {
    assert!(
        (got - want).abs() <= MASS_REL * want.abs(),
        "{what}: got {got}, the closed form is {want} (relative error {:e})",
        (got - want).abs() / want.abs()
    );
}

/// The part's volume and area against `volume` and the sum of `faces`, and each tagged face's area against
/// its entry; `faces` must name every face of the part.
fn check(part: &Part, volume: f64, faces: &[(&str, f64)]) {
    let report = part.brep.validate();
    assert!(report.is_pass(), "{}: {report}", part.name);
    for c in Check::BREP {
        assert!(report.ran().contains(&c), "{}: {c} did not run", part.name);
    }
    let got: BTreeSet<&str> = part.tags().into_iter().collect();
    let want: BTreeSet<&str> = faces.iter().map(|(t, _)| *t).collect();
    assert_eq!(got, want, "{}: the face tags", part.name);
    assert_eq!(
        part.tags().len(),
        faces.len(),
        "{}: one face per tag",
        part.name
    );
    let m = properties(&part.brep, part.solid()).expect("mass properties");
    println!(
        "{}: volume {:.9} mm^3 (closed form {volume:.9}), area {:.9} mm^2",
        part.name,
        m.volume.value(),
        m.area.value()
    );
    close(&format!("{} volume", part.name), m.volume.value(), volume);
    let total: f64 = faces.iter().map(|(_, a)| a).sum();
    close(&format!("{} area", part.name), m.area.value(), total);
    for (tag, area) in faces {
        let face = part.face(tag).expect("the tag names a face");
        let got = face_area(&part.brep, face).expect("face area").value();
        println!("  {tag}: area {got:.9} mm^2 (closed form {area:.9})");
        close(&format!("{} {tag} area", part.name), got, *area);
    }
}

/// The height of the cap a sphere of radius `r` cuts over a circle of radius `a`.
fn cap_height(r: f64, a: f64) -> f64 {
    r.abs() - (r * r - a * a).sqrt()
}

/// The volume of a spherical cap of height `h` on a sphere of radius `r`.
fn cap_volume(r: f64, h: f64) -> f64 {
    PI * h * h * (3.0 * r.abs() - h) / 3.0
}

/// The area of a spherical cap of height `h` on a sphere of radius `r`.
fn cap_area(r: f64, h: f64) -> f64 {
    2.0 * PI * r.abs() * h
}

fn flat_mirror(pads: Vec<Pad>) -> Disc {
    Disc {
        name: "mirror".into(),
        frame: axis_frame(),
        radius: mm(100.0),
        thickness: mm(10.0),
        front: Profile::Flat,
        front_tag: Some("opt:0".into()),
        pads,
    }
}

/// The three pads of `fixtures/mirror/README.md`: radius 3 mm, centres at radius 64.5 mm, 90, 210 and 330 degrees.
fn fixture_pads() -> Vec<Pad> {
    [90.0_f64, 210.0, 330.0]
        .into_iter()
        .map(|deg| Pad {
            radial: mm(64.5),
            azimuth: Angle::new(deg.to_radians()),
            radius: mm(3.0),
        })
        .collect()
}

/// Given a flat disc of radius 100 mm and thickness 10 mm; when built; then its volume is pi a^2 t,
/// the front and the back are pi a^2 and each rim quarter is pi a t / 2.
#[test]
fn a_flat_disc_is_a_cylinder() {
    let part = flat_mirror(Vec::new()).build(BrepChecks).unwrap();
    let (a, t) = (100.0, 10.0);
    let quarter = PI * a * t / 2.0;
    check(
        &part,
        PI * a * a * t,
        &[
            ("opt:0", PI * a * a),
            ("mirror:back", PI * a * a),
            ("mirror:rim0", quarter),
            ("mirror:rim1", quarter),
            ("mirror:rim2", quarter),
            ("mirror:rim3", quarter),
        ],
    );
}

/// Given the mirror of `fixtures/mirror/` with its three pads; when built; then the back is the disc less the
/// pads, each pad is pi p^2, and the volume is unchanged.
#[test]
fn the_fixture_mirror_has_its_pads() {
    let part = flat_mirror(fixture_pads()).build(BrepChecks).unwrap();
    let (a, t, p) = (100.0, 10.0, 3.0);
    let quarter = PI * a * t / 2.0;
    check(
        &part,
        PI * a * a * t,
        &[
            ("opt:0", PI * a * a),
            ("mirror:back", PI * (a * a - 3.0 * p * p)),
            ("mirror:pad0", PI * p * p),
            ("mirror:pad1", PI * p * p),
            ("mirror:pad2", PI * p * p),
            ("mirror:rim0", quarter),
            ("mirror:rim1", quarter),
            ("mirror:rim2", quarter),
            ("mirror:rim3", quarter),
        ],
    );
}

/// Given a disc whose front face is a sphere, the centre of curvature inside the glass (convex) or
/// outside it (concave); when built; then the volume is the disc less or plus what lies between the vertex
/// plane and the sphere, the front face is the cap 2 pi R h, and the rim is as long as the edge is thick.
#[test]
fn a_disc_with_a_spherical_front_has_a_cap() {
    let (a, t, r) = (50.0, 12.0, 200.0);
    let h = cap_height(r, a);
    for (name, radius, volume, edge) in [
        // Convex: the vertex is at z = 0 and the rim of the face at z = h, so the glass loses the cylinder
        // of height h and keeps the cap.
        ("convex", r, PI * a * a * (t - h) + cap_volume(r, h), t - h),
        // Concave: the rim of the face is at z = -h, so the glass gains that cylinder less the cap.
        (
            "concave",
            -r,
            PI * a * a * (t + h) - cap_volume(r, h),
            t + h,
        ),
    ] {
        let part = Disc {
            name: name.into(),
            frame: axis_frame(),
            radius: mm(a),
            thickness: mm(t),
            front: Profile::Sphere { radius: mm(radius) },
            front_tag: Some("opt:3".into()),
            pads: Vec::new(),
        }
        .build(BrepChecks)
        .unwrap();
        let quarter = PI * a * edge / 2.0;
        let rim: Vec<String> = (0..4).map(|k| format!("{name}:rim{k}")).collect();
        let back = format!("{name}:back");
        check(
            &part,
            volume,
            &[
                ("opt:3", cap_area(r, h)),
                (&back, PI * a * a),
                (&rim[0], quarter),
                (&rim[1], quarter),
                (&rim[2], quarter),
                (&rim[3], quarter),
            ],
        );
    }
}

/// The triplet's first lens (`fixtures/step/triplet.py`, `LENSES[0]`): rim 12.43 mm, apexes at z -0.091 and
/// 4.279 mm, the seat-side sphere of radius 60 mm over a cap radius of 11 mm, the other of radius 40 mm to the rim.
fn triplet_lens1() -> CappedDisc {
    CappedDisc {
        name: "lens1".into(),
        frame: axis_frame(),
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
        front_tag: Some("opt:1".into()),
        back_tag: Some("opt:2".into()),
    }
}

/// Given a capped disc with two convex caps and a seat flat on its front; when built; then the volume is the
/// two caps and the cylinder between their base planes, the cap faces are the caps, the seat an annulus and the rim a
/// cylinder wall.
#[test]
fn a_convex_capped_disc_is_two_caps_and_a_cylinder() {
    let part = triplet_lens1().build(BrepChecks).unwrap();
    let (rim, ct, rf, af, rb) = (12.43, 4.37, 60.0, 11.0, 40.0);
    let (hf, hb) = (cap_height(rf, af), cap_height(rb, rim));
    let edge = ct - hf - hb;
    check(
        &part,
        cap_volume(rf, hf) + PI * rim * rim * edge + cap_volume(rb, hb),
        &[
            ("opt:1", cap_area(rf, hf)),
            ("opt:2", cap_area(rb, hb)),
            ("lens1:seat0", PI * (rim * rim - af * af)),
            ("lens1:rim", 2.0 * PI * rim * edge),
        ],
    );
}

/// Given a capped disc with two concave caps and a seat on each side; when built; then each cap is taken out
/// of the cylinder between the caps' base planes.
#[test]
fn a_concave_capped_disc_loses_two_caps() {
    let (rim, ct, rf, af, rb, ab) = (10.0, 2.0, 30.0, 8.0, 45.0, 9.0);
    let part = CappedDisc {
        name: "neg".into(),
        frame: axis_frame(),
        radius: mm(rim),
        thickness: mm(ct),
        front: CapFace {
            profile: Profile::Sphere { radius: mm(-rf) },
            cap_radius: Some(mm(af)),
        },
        back: CapFace {
            profile: Profile::Sphere { radius: mm(rb) },
            cap_radius: Some(mm(ab)),
        },
        front_tag: Some("opt:7".into()),
        back_tag: Some("opt:8".into()),
    }
    .build(BrepChecks)
    .unwrap();
    let (hf, hb) = (cap_height(rf, af), cap_height(rb, ab));
    let edge = ct + hf + hb;
    check(
        &part,
        PI * rim * rim * edge - cap_volume(rf, hf) - cap_volume(rb, hb),
        &[
            ("opt:7", cap_area(rf, hf)),
            ("opt:8", cap_area(rb, hb)),
            ("neg:seat0", PI * (rim * rim - af * af)),
            ("neg:seat1", PI * (rim * rim - ab * ab)),
            ("neg:rim", 2.0 * PI * rim * edge),
        ],
    );
}

/// Given a capped disc with a flat front to the rim and a convex back to the rim; when built; then it is a
/// cylinder and one cap, with no seat.
#[test]
fn a_flat_fronted_capped_disc_has_no_seat() {
    let (rim, ct, rb) = (10.0, 5.0, 25.0);
    let part = CappedDisc {
        name: "pcx".into(),
        frame: axis_frame(),
        radius: mm(rim),
        thickness: mm(ct),
        front: CapFace {
            profile: Profile::Flat,
            cap_radius: None,
        },
        back: CapFace {
            profile: Profile::Sphere { radius: mm(-rb) },
            cap_radius: None,
        },
        front_tag: Some("opt:0".into()),
        back_tag: Some("opt:1".into()),
    }
    .build(BrepChecks)
    .unwrap();
    let hb = cap_height(rb, rim);
    check(
        &part,
        PI * rim * rim * (ct - hb) + cap_volume(rb, hb),
        &[
            ("opt:0", PI * rim * rim),
            ("opt:1", cap_area(rb, hb)),
            ("pcx:rim", 2.0 * PI * rim * (ct - hb)),
        ],
    );
}

/// The barrel of `fixtures/step/triplet.py`, from its numbers: `OUTER` 14.5 mm, `BARREL_Z` (-1.914, 19.5),
/// `CLEARANCE` 0.5 mm, `CEIL1` 6.0, `CEIL2` 12.5 and, per lens of `LENSES`, the seat plane
/// `zb + sag(rb, ab)`, the shoulder hole `(ab + rim) / 2` and the bore `rim + CLEARANCE`. The bore steps run
/// from the barrel's lower end up: hole, bore, hole, bore, hole, bore.
fn triplet_barrel() -> (Barrel, Vec<(f64, f64)>) {
    let sag = |r: f64, a: f64| r - (r * r - a * a).sqrt();
    // (rim, z_bottom_apex, R_bottom, a_bottom) of `LENSES`.
    let lenses = [
        (12.43, -0.091, 60.0, 11.0),
        (6.526, 8.202, 25.0, 5.5),
        (9.81, 14.789, 50.0, 8.5),
    ];
    let (z0, z1, ceil1, ceil2, clearance) = (-1.914, 19.5, 6.0, 12.5, 0.5);
    let seat = |k: usize| lenses[k].1 + sag(lenses[k].2, lenses[k].3);
    let hole = |k: usize| (lenses[k].3 + lenses[k].0) / 2.0;
    let bore = |k: usize| lenses[k].0 + clearance;
    // (radius, from z, to z) of each step.
    let steps = [
        (hole(0), z0, seat(0)),
        (bore(0), seat(0), ceil1),
        (hole(1), ceil1, seat(1)),
        (bore(1), seat(1), ceil2),
        (hole(2), ceil2, seat(2)),
        (bore(2), seat(2), z1),
    ];
    let barrel = Barrel {
        name: "barrel".into(),
        frame: Frame {
            origin: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(z0),
            },
            ..axis_frame()
        },
        outer_radius: mm(14.5),
        bore: steps
            .iter()
            .map(|&(r, a, b)| BoreStep {
                radius: mm(r),
                length: mm(b - a),
            })
            .collect(),
    };
    (barrel, steps.iter().map(|&(r, a, b)| (r, b - a)).collect())
}

/// Given the triplet's barrel from its fixture's numbers; when built; then its volume is the tube less each
/// bore step, each bore a cylinder wall, each seat the annulus between two steps, and the ends annuli.
#[test]
fn the_triplet_barrel_is_a_tube_with_a_stepped_bore() {
    let (barrel, steps) = triplet_barrel();
    let part = barrel.build(BrepChecks).unwrap();
    let outer = 14.5;
    let length: f64 = steps.iter().map(|s| s.1).sum();
    let volume: f64 = steps
        .iter()
        .map(|&(r, l)| PI * (outer * outer - r * r) * l)
        .sum();
    let mut faces: Vec<(String, f64)> = vec![
        ("barrel:outer".into(), 2.0 * PI * outer * length),
        (
            "barrel:end0".into(),
            PI * (outer * outer - steps[0].0 * steps[0].0),
        ),
        (
            "barrel:end1".into(),
            PI * (outer * outer - steps[5].0 * steps[5].0),
        ),
    ];
    for (k, &(r, l)) in steps.iter().enumerate() {
        faces.push((format!("barrel:bore{k}"), 2.0 * PI * r * l));
    }
    for k in 0..5 {
        let (a, b) = (steps[k].0, steps[k + 1].0);
        faces.push((format!("barrel:seat{k}"), PI * (a * a - b * b).abs()));
    }
    let faces: Vec<(&str, f64)> = faces.iter().map(|(t, a)| (t.as_str(), *a)).collect();
    check(&part, volume, &faces);
}

fn ring(name: &str) -> Ring {
    Ring {
        name: name.into(),
        frame: axis_frame(),
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(2.5),
    }
}

/// Given a spacer and a retainer (rings of rectangular cross-section); when built; then each is the annulus
/// times its length with two walls and two ends.
#[test]
fn a_spacer_and_a_retainer_are_rings() {
    let (ri, ro, l) = (9.0, 12.0, 2.5);
    for spec in [
        PartSpec::Spacer(ring("spacer")),
        PartSpec::Retainer(ring("retainer")),
    ] {
        let part = spec.build(BrepChecks).unwrap();
        let name = spec.name().to_string();
        let tag = |f: &str| format!("{name}:{f}");
        let (inner, outer, end0, end1) = (tag("inner"), tag("outer"), tag("end0"), tag("end1"));
        let end = PI * (ro * ro - ri * ri);
        check(
            &part,
            end * l,
            &[
                (&inner, 2.0 * PI * ri * l),
                (&outer, 2.0 * PI * ro * l),
                (&end0, end),
                (&end1, end),
            ],
        );
    }
}

fn vector(v: [f64; 3]) -> Vector3 {
    Vector3 {
        x: mm(v[0]),
        y: mm(v[1]),
        z: mm(v[2]),
    }
}

/// A frame moved off the origin and tilted: `z` along (0.3, -0.4, 1), `x` the unit part of (1, 2, 0.5) normal
/// to it, each normalised here in `f64`.
fn tilted_frame() -> Frame {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f64; 3]| a.map(|c| c / dot(a, a).sqrt());
    let z = unit([0.3, -0.4, 1.0]);
    let x0 = [1.0, 2.0, 0.5];
    let d = dot(x0, z);
    let x = unit([x0[0] - d * z[0], x0[1] - d * z[1], x0[2] - d * z[2]]);
    Frame {
        origin: Point3 {
            x: mm(3.0),
            y: mm(-7.0),
            z: mm(11.0),
        },
        x_axis: vector(x),
        z_axis: vector(z),
    }
}

/// Given the triplet's lens 1 in a frame moved off the origin and tilted; when built; then its volume and
/// face areas are those of the same lens on the axis.
#[test]
fn a_placed_part_keeps_its_volume_and_areas() {
    let mut lens = triplet_lens1();
    lens.frame = tilted_frame();
    let part = lens.build(BrepChecks).unwrap();
    let (rim, ct, rf, af, rb) = (12.43, 4.37, 60.0, 11.0, 40.0);
    let (hf, hb) = (cap_height(rf, af), cap_height(rb, rim));
    let edge = ct - hf - hb;
    check(
        &part,
        cap_volume(rf, hf) + PI * rim * rim * edge + cap_volume(rb, hb),
        &[
            ("opt:1", cap_area(rf, hf)),
            ("opt:2", cap_area(rb, hb)),
            ("lens1:seat0", PI * (rim * rim - af * af)),
            ("lens1:rim", 2.0 * PI * rim * edge),
        ],
    );
}

fn every_part() -> Vec<PartSpec> {
    vec![
        PartSpec::Disc(flat_mirror(Vec::new())),
        PartSpec::Disc(flat_mirror(fixture_pads())),
        PartSpec::CappedDisc(triplet_lens1()),
        PartSpec::Barrel(triplet_barrel().0),
        PartSpec::Spacer(ring("spacer")),
        PartSpec::Retainer(ring("retainer")),
    ]
}

/// Given every kind of part, the cap faces tagged `opt:<n>` by the caller; when built; then every face has a
/// tag, no two faces share one, and every tag is a caller's `opt:<n>` or starts with the part's name.
/// oracle: property spec E4-18 (every face of a generated part is tagged once, a given tag or `<name>:<face>`)
#[test]
fn every_face_of_every_part_has_one_tag() {
    for spec in every_part() {
        let part = spec.build(BrepChecks).unwrap();
        let mut seen = BTreeSet::new();
        let mut faces = 0;
        for id in part.face_ids() {
            faces += 1;
            let tag = part
                .brep
                .face(id)
                .tag
                .clone()
                .unwrap_or_else(|| panic!("{}: face {} has no tag", part.name, id.index()));
            assert!(
                tag.starts_with("opt:") || tag.starts_with(&format!("{}:", part.name)),
                "{}: tag {tag}",
                part.name
            );
            assert!(seen.insert(tag.clone()), "{}: tag {tag} twice", part.name);
        }
        assert_eq!(faces, part.tags().len());
    }
}

/// Given parameters no part can have; when built; then the error names the part and the parameter, and a
/// sphere cap of 45 degrees or more is `NotImplemented`.
/// oracle: spec E4-18 (Errors: a parameter out of range is refused, never repaired)
#[test]
fn bad_parameters_are_refused() {
    let parameter = |r: Result<Part, PartError>, word: &str| match r {
        Err(PartError::Parameter { detail, .. }) => {
            assert!(detail.contains(word), "{detail}");
        }
        other => panic!(
            "expected a parameter error about {word}, got {:?}",
            other.map(|p| p.name)
        ),
    };
    let mut m = flat_mirror(Vec::new());
    m.thickness = mm(0.0);
    match m.build(BrepChecks) {
        Err(PartError::Parameter { part, .. }) => assert_eq!(part, "mirror"),
        other => panic!(
            "expected a parameter error, got {:?}",
            other.map(|p| p.name)
        ),
    }
    parameter(m.build(BrepChecks), "thickness");
    let mut m = flat_mirror(Vec::new());
    m.radius = mm(f64::NAN);
    parameter(m.build(BrepChecks), "radius");
    // A pad that crosses the rim, and two pads that overlap.
    let mut m = flat_mirror(fixture_pads());
    m.pads[0].radial = mm(98.0);
    parameter(m.build(BrepChecks), "pad");
    let mut m = flat_mirror(fixture_pads());
    m.pads[1] = m.pads[0];
    parameter(m.build(BrepChecks), "pad");
    // A sphere that does not reach the rim.
    let mut m = flat_mirror(Vec::new());
    m.front = Profile::Sphere { radius: mm(80.0) };
    parameter(m.build(BrepChecks), "radius");

    let mut l = triplet_lens1();
    l.front.cap_radius = Some(mm(13.0));
    parameter(l.build(BrepChecks), "cap radius");
    let mut l = triplet_lens1();
    l.thickness = mm(1.0);
    parameter(l.build(BrepChecks), "edge");
    let mut l = triplet_lens1();
    l.name = String::new();
    parameter(l.build(BrepChecks), "name");

    let (mut b, _) = triplet_barrel();
    b.bore[1].radius = b.bore[0].radius;
    parameter(b.build(BrepChecks), "bore");
    let (mut b, _) = triplet_barrel();
    b.bore[2].radius = mm(14.5);
    parameter(b.build(BrepChecks), "bore");
    let (mut b, _) = triplet_barrel();
    b.bore.clear();
    parameter(b.build(BrepChecks), "bore");

    let mut r = ring("spacer");
    r.inner_radius = mm(12.0);
    parameter(PartSpec::Spacer(r).build(BrepChecks), "radius");

    // A cap of half-angle asin(8 / 10) = 53 degrees.
    let mut l = triplet_lens1();
    l.radius = mm(8.0);
    l.front = CapFace {
        profile: Profile::Sphere { radius: mm(10.0) },
        cap_radius: None,
    };
    l.back = CapFace {
        profile: Profile::Flat,
        cap_radius: None,
    };
    l.thickness = mm(6.0);
    match l.build(BrepChecks) {
        Err(PartError::NotImplemented { what }) => assert!(what.contains("45"), "{what}"),
        other => panic!("expected NotImplemented, got {:?}", other.map(|p| p.name)),
    }
}

/// Given a disc and a capped disc with no tag given for their caps, and a ring named `opt`; when built; then
/// the front is `<name>:front` and the back `<name>:back`, as `front_face_tag` and `back_face_tag` say, and a
/// part may be named `opt`: the crate gives the prefix no meaning.
/// oracle: spec E4-18 (a cap face takes the caller's tag, else `<name>:front` or `<name>:back`)
#[test]
fn an_absent_tag_names_the_face_by_the_part() {
    let mut disc = flat_mirror(Vec::new());
    disc.front_tag = None;
    assert_eq!(disc.front_face_tag(), "mirror:front");
    let part = disc.build(BrepChecks).unwrap();
    assert!(part.face("mirror:front").is_some(), "{:?}", part.tags());

    let mut capped = triplet_lens1();
    capped.front_tag = None;
    capped.back_tag = None;
    assert_eq!(capped.front_face_tag(), "lens1:front");
    assert_eq!(capped.back_face_tag(), "lens1:back");
    let part = capped.build(BrepChecks).unwrap();
    let tags: BTreeSet<&str> = part.tags().into_iter().collect();
    assert_eq!(
        tags,
        BTreeSet::from(["lens1:front", "lens1:back", "lens1:seat0", "lens1:rim"])
    );

    let part = PartSpec::Spacer(ring("opt")).build(BrepChecks).unwrap();
    assert!(part.face("opt:inner").is_some(), "{:?}", part.tags());
}

/// Given a tag that repeats another face's of the same part (front and back alike, a cap tagged as the rim, a
/// front tagged as the back or a pad), an empty tag, and a tag in the reserved `brep:` form; when built; then
/// each is `PartError::Parameter` naming the tag.
/// oracle: spec E4-18 (Errors: tags are unique within a part; a tag is refused, never renamed)
#[test]
fn a_tag_that_repeats_within_a_part_is_refused() {
    let refused = |r: Result<Part, PartError>, word: &str| match r {
        Err(PartError::Parameter { detail, .. }) => assert!(detail.contains(word), "{detail}"),
        other => panic!(
            "expected a parameter error about {word}, got {:?}",
            other.map(|p| p.tags().join(" "))
        ),
    };
    let mut c = triplet_lens1();
    c.back_tag = c.front_tag.clone();
    refused(c.build(BrepChecks), "opt:1");
    let mut c = triplet_lens1();
    c.front_tag = Some("lens1:rim".into());
    refused(c.build(BrepChecks), "lens1:rim");
    let mut d = flat_mirror(fixture_pads());
    d.front_tag = Some("mirror:back".into());
    refused(d.build(BrepChecks), "mirror:back");
    let mut d = flat_mirror(fixture_pads());
    d.front_tag = Some("mirror:pad2".into());
    refused(d.build(BrepChecks), "mirror:pad2");
    let mut d = flat_mirror(Vec::new());
    d.front_tag = Some(String::new());
    refused(d.build(BrepChecks), "front_tag");
    let mut c = triplet_lens1();
    c.back_tag = Some("brep:3".into());
    refused(c.build(BrepChecks), "brep:3");
}

/// Given a frame whose `z` is not a unit vector, whose `x` is not, whose `x` is not normal to `z`, or whose axis
/// is not finite; when a part is built in it; then `PartError::Parameter` naming the frame: a frame is refused,
/// never normalised or made orthogonal. A frame normalised in `f64` (off by round-off) is built.
/// oracle: spec E4-18 (Inputs: `x_axis`, `z_axis` unit and orthogonal; Errors: refused, never repaired)
#[test]
fn a_frame_that_is_not_orthonormal_is_refused() {
    let built = |frame: Frame| {
        let mut part = triplet_lens1();
        part.frame = frame;
        part.build(BrepChecks)
    };
    let refused = |frame: Frame, what: &str| match built(frame) {
        Err(PartError::Parameter { detail, .. }) => {
            assert!(detail.contains("frame"), "{what}: {detail}")
        }
        other => panic!(
            "{what}: expected a frame error, got {:?}",
            other.map(|p| p.name)
        ),
    };
    let mut f = axis_frame();
    f.z_axis = vector([0.0, 0.0, 2.0]);
    refused(f, "z of length 2");
    let mut f = axis_frame();
    f.x_axis = vector([0.5, 0.0, 0.0]);
    refused(f, "x of length 1/2");
    let mut f = axis_frame();
    f.x_axis = vector([0.6, 0.0, 0.8]);
    refused(f, "x at 37 degrees from z");
    let mut f = axis_frame();
    f.z_axis = vector([0.0, 0.0, f64::NAN]);
    refused(f, "z not finite");
    // A frame normalised in `f64`, off by round-off, is built.
    built(tilted_frame()).expect("a frame normalised in f64 builds");
}

/// Given a part refused for its parameters and one the kernel refused to build; when each becomes a
/// `rumi_core::Error`; then the first is `Failed` `parts` (the request's fault) and the second `Failed`
/// `part build` (the builder's), each with the part's name in the detail.
/// oracle: spec E4-18 (Errors: `Parameter` is the caller's, `Build` a bug to report)
#[test]
fn a_kernel_refusal_is_not_the_request_s_fault() {
    let parameter = rumi_core::Error::from(PartError::Parameter {
        part: "p".into(),
        detail: "radius".into(),
    });
    let build = rumi_core::Error::from(PartError::Build {
        part: "p".into(),
        detail: "a loop is open".into(),
    });
    for (e, want) in [(parameter, "parts"), (build, "part build")] {
        match e {
            rumi_core::Error::Failed { what, detail } => {
                assert_eq!(what, want);
                assert!(detail.contains("\"p\""), "{detail}");
            }
            other => panic!("expected Failed {want}, got {other:?}"),
        }
    }
}
