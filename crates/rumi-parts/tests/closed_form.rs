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
    Barrel, BoreStep, Lens, LensFace, MirrorBlank, Pad, Part, PartError, PartSpec, Profile, Ring,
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

fn flat_mirror(pads: Vec<Pad>) -> MirrorBlank {
    MirrorBlank {
        name: "mirror".into(),
        frame: axis_frame(),
        radius: mm(100.0),
        thickness: mm(10.0),
        optical: Profile::Flat,
        optical_id: 0,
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

/// Given a flat mirror blank of radius 100 mm and thickness 10 mm; when built; then its volume is pi a^2 t,
/// the optical face and the back are pi a^2 and each rim quarter is pi a t / 2.
#[test]
fn a_flat_mirror_blank_is_a_disc() {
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

/// Given a mirror blank whose optical face is a sphere, the centre of curvature inside the glass (convex) or
/// outside it (concave); when built; then the volume is the disc less or plus what lies between the vertex
/// plane and the sphere, the optical face is the cap 2 pi R h, and the rim is as long as the edge is thick.
#[test]
fn a_spherical_mirror_blank_has_a_cap() {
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
        let part = MirrorBlank {
            name: name.into(),
            frame: axis_frame(),
            radius: mm(a),
            thickness: mm(t),
            optical: Profile::Sphere { radius: mm(radius) },
            optical_id: 3,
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
/// 4.279 mm, the seat-side sphere of radius 60 mm over an aperture of 11 mm, the other of radius 40 mm to the rim.
fn triplet_lens1() -> Lens {
    Lens {
        name: "lens1".into(),
        frame: axis_frame(),
        semi_diameter: mm(12.43),
        centre_thickness: mm(4.279 + 0.091),
        front: LensFace {
            profile: Profile::Sphere { radius: mm(60.0) },
            aperture: Some(mm(11.0)),
        },
        back: LensFace {
            profile: Profile::Sphere { radius: mm(-40.0) },
            aperture: None,
        },
        first_optical_id: 1,
    }
}

/// Given a biconvex lens with a seat flat on its front; when built; then the volume is the two caps and the
/// cylinder between their aperture planes, the optical faces are the caps, the seat an annulus and the rim a
/// cylinder wall.
#[test]
fn a_biconvex_lens_is_two_caps_and_a_cylinder() {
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

/// Given a biconcave lens with a flat on each face; when built; then each cap is taken out of the cylinder
/// between the aperture planes.
#[test]
fn a_biconcave_lens_loses_two_caps() {
    let (rim, ct, rf, af, rb, ab) = (10.0, 2.0, 30.0, 8.0, 45.0, 9.0);
    let part = Lens {
        name: "neg".into(),
        frame: axis_frame(),
        semi_diameter: mm(rim),
        centre_thickness: mm(ct),
        front: LensFace {
            profile: Profile::Sphere { radius: mm(-rf) },
            aperture: Some(mm(af)),
        },
        back: LensFace {
            profile: Profile::Sphere { radius: mm(rb) },
            aperture: Some(mm(ab)),
        },
        first_optical_id: 7,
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

/// Given a plano-convex lens (flat front to the rim, convex back to the rim); when built; then it is a
/// cylinder and one cap, with no seat.
#[test]
fn a_plano_convex_lens_has_no_seat() {
    let (rim, ct, rb) = (10.0, 5.0, 25.0);
    let part = Lens {
        name: "pcx".into(),
        frame: axis_frame(),
        semi_diameter: mm(rim),
        centre_thickness: mm(ct),
        front: LensFace {
            profile: Profile::Flat,
            aperture: None,
        },
        back: LensFace {
            profile: Profile::Sphere { radius: mm(-rb) },
            aperture: None,
        },
        first_optical_id: 0,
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

/// Given the triplet's lens 1 in a frame moved off the origin and tilted; when built; then its volume and
/// face areas are those of the same lens on the axis.
#[test]
fn a_placed_part_keeps_its_volume_and_areas() {
    let mut lens = triplet_lens1();
    lens.frame = Frame {
        origin: Point3 {
            x: mm(3.0),
            y: mm(-7.0),
            z: mm(11.0),
        },
        x_axis: Vector3 {
            x: mm(1.0),
            y: mm(2.0),
            z: mm(0.5),
        },
        z_axis: Vector3 {
            x: mm(0.3),
            y: mm(-0.4),
            z: mm(1.0),
        },
    };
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
        PartSpec::MirrorBlank(flat_mirror(Vec::new())),
        PartSpec::MirrorBlank(flat_mirror(fixture_pads())),
        PartSpec::Lens(triplet_lens1()),
        PartSpec::Barrel(triplet_barrel().0),
        PartSpec::Spacer(ring("spacer")),
        PartSpec::Retainer(ring("retainer")),
    ]
}

/// Given every kind of part; when built; then every face has a tag, no two faces share one, the optical faces
/// are `opt:<n>` and every other tag starts with the part's name.
/// oracle: property spec E4-18 (every face of a generated part is tagged once, `opt:<n>` or `<name>:<face>`)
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
    m.optical = Profile::Sphere { radius: mm(80.0) };
    parameter(m.build(BrepChecks), "radius");

    let mut l = triplet_lens1();
    l.front.aperture = Some(mm(13.0));
    parameter(l.build(BrepChecks), "aperture");
    let mut l = triplet_lens1();
    l.centre_thickness = mm(1.0);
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
    l.semi_diameter = mm(8.0);
    l.front = LensFace {
        profile: Profile::Sphere { radius: mm(10.0) },
        aperture: None,
    };
    l.back = LensFace {
        profile: Profile::Flat,
        aperture: None,
    };
    l.centre_thickness = mm(6.0);
    match l.build(BrepChecks) {
        Err(PartError::NotImplemented { what }) => assert!(what.contains("45"), "{what}"),
        other => panic!("expected NotImplemented, got {:?}", other.map(|p| p.name)),
    }
}
