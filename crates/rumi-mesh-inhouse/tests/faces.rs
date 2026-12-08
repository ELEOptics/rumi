//! oracle: closed-form the surfaces of parts built from parameters (`rumi-parts`, spec E4-18: a sphere cap's centre
//! is its vertex plus its signed radius along the axis, a plane is at its height, a cylinder at its radius) and of
//! `fixtures/step/apex.py` (a cone of radius 5 mm at 10 mm from its apex): each face matched back from the same
//! parameters must be the face built with that tag (spec E3-09 v2, row `step-faces`).

use std::path::PathBuf;

use rumi_brep::Brep;
use rumi_core::Error;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::units::{Angle, Length, Point3, Vector3};
use rumi_mesh_inhouse::faces::{FaceQuery, GivenSurface, MatchedFace, match_faces};
use rumi_parts::{
    Barrel, BoreStep, CapFace, CappedDisc, Disc, Frame, Pad, Part, Profile, Ring, axis_frame,
};
use rumi_validate::BrepChecks;

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: mm(x),
        y: mm(y),
        z: mm(z),
    }
}

fn v(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3 {
        x: mm(x),
        y: mm(y),
        z: mm(z),
    }
}

fn plane(z: f64) -> GivenSurface {
    GivenSurface::Plane {
        point: p(0.0, 0.0, z),
        normal: v(0.0, 0.0, 1.0),
    }
}

fn sphere(z: f64, r: f64) -> GivenSurface {
    GivenSurface::Sphere {
        centre: p(0.0, 0.0, z),
        radius: mm(r),
    }
}

fn cylinder(r: f64) -> GivenSurface {
    GivenSurface::Cylinder {
        axis_point: p(0.0, 0.0, 0.0),
        axis: v(0.0, 0.0, 1.0),
        radius: mm(r),
    }
}

fn q(tag: &str, surface: GivenSurface) -> FaceQuery {
    FaceQuery {
        tag: tag.into(),
        surface: Some(surface),
        at: None,
        solid: None,
    }
}

/// The sag of a sphere of radius `r` over a circle of radius `a`.
fn sag(r: f64, a: f64) -> f64 {
    r - (r * r - a * a).sqrt()
}

/// Matches `queries` on `parts` and asserts each matched face was built with the query's tag.
fn matches_back(parts: &[&Part], queries: &[FaceQuery]) -> Vec<MatchedFace> {
    let solids: Vec<(&Brep, &str)> = parts.iter().map(|p| (&p.brep, p.name.as_str())).collect();
    let matched = match_faces(&solids, queries).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(matched.len(), queries.len());
    for (m, want) in matched.iter().zip(queries) {
        assert_eq!(m.tag, want.tag);
        let built = parts[m.solid].brep.face(m.face).tag.as_deref();
        assert_eq!(
            built,
            Some(want.tag.as_str()),
            "query {} matched the face built as {built:?}",
            want.tag
        );
    }
    matched
}

fn refusal(solids: &[(&Brep, &str)], queries: &[FaceQuery]) -> (&'static str, String) {
    match match_faces(solids, queries) {
        Err(Error::Failed { what, detail }) => (what, detail),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// The triplet's first lens (`fixtures/step/triplet.py`, `LENSES[0]`): rim 12.43 mm, centre thickness 4.37 mm,
/// front sphere 60 mm over an aperture of 11 mm with a seat to the rim, back sphere -40 mm to the rim.
fn lens1(frame: Frame) -> Part {
    CappedDisc {
        name: "lens1".into(),
        frame,
        radius: mm(12.43),
        thickness: mm(4.37),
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
    .build(BrepChecks)
    .expect("lens1")
}

fn ring(name: &str, z0: f64, length: f64) -> Part {
    Ring {
        name: name.into(),
        frame: Frame {
            origin: p(0.0, 0.0, z0),
            ..axis_frame()
        },
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(length),
    }
    .build(BrepChecks)
    .expect("ring")
}

/// Given a lens, a stepped barrel and a ring built from parameters; when every face is given by the surface its
/// parameters put it on (spheres, planes, cylinders); then each query matches the face built with its tag.
#[test]
fn parts_faces_match_back_from_their_parameters() {
    let lens = lens1(axis_frame());
    matches_back(
        &[&lens],
        &[
            q("opt:0", sphere(60.0, 60.0)),
            q("opt:1", sphere(4.37 - 40.0, 40.0)),
            q("lens1:seat0", plane(sag(60.0, 11.0))),
            q("lens1:rim", cylinder(12.43)),
        ],
    );
    let barrel = Barrel {
        name: "barrel".into(),
        frame: axis_frame(),
        outer_radius: mm(14.5),
        bore: vec![
            BoreStep {
                radius: mm(10.0),
                length: mm(5.0),
            },
            BoreStep {
                radius: mm(8.0),
                length: mm(4.0),
            },
        ],
    }
    .build(BrepChecks)
    .expect("barrel");
    matches_back(
        &[&barrel],
        &[
            q("barrel:outer", cylinder(14.5)),
            q("barrel:end0", plane(0.0)),
            q("barrel:end1", plane(9.0)),
            q("barrel:bore0", cylinder(10.0)),
            q("barrel:bore1", cylinder(8.0)),
            q("barrel:seat0", plane(5.0)),
        ],
    );
    let r = ring("spacer", 0.0, 2.5);
    matches_back(
        &[&r],
        &[
            q("spacer:inner", cylinder(9.0)),
            q("spacer:outer", cylinder(12.0)),
            q("spacer:end0", plane(0.0)),
            q("spacer:end1", plane(2.5)),
        ],
    );
}

/// Given the lens placed off the origin and tilted 0.3 rad about `x`; when its faces are given in the global
/// frame (centres along the tilted axis, the seat's normal the tilted axis, the normal and axis given with the
/// other sign and another length); then each matches the face built with its tag.
#[test]
fn a_placed_part_matches_in_the_global_frame() {
    let (s, c) = (0.3_f64.sin(), 0.3_f64.cos());
    let o = [1.0, 2.0, 3.0];
    let frame = Frame {
        origin: p(o[0], o[1], o[2]),
        x_axis: v(1.0, 0.0, 0.0),
        z_axis: v(0.0, -s, c),
    };
    let lens = lens1(frame);
    let along = |t: f64| p(o[0], o[1] - t * s, o[2] + t * c);
    matches_back(
        &[&lens],
        &[
            q(
                "opt:0",
                GivenSurface::Sphere {
                    centre: along(60.0),
                    radius: mm(60.0),
                },
            ),
            q(
                "opt:1",
                GivenSurface::Sphere {
                    centre: along(4.37 - 40.0),
                    radius: mm(40.0),
                },
            ),
            q(
                "lens1:seat0",
                GivenSurface::Plane {
                    point: along(sag(60.0, 11.0)),
                    normal: v(0.0, 2.0 * s, -2.0 * c),
                },
            ),
            q(
                "lens1:rim",
                GivenSurface::Cylinder {
                    axis_point: along(-7.0),
                    axis: v(0.0, s, -c),
                    radius: mm(12.43),
                },
            ),
        ],
    );
}

/// Given a mirror blank whose back holds an imprinted pad (two faces of one plane) and whose rim is four quarter
/// cylinders; when the back plane or the rim cylinder is given alone; then it is refused naming every candidate;
/// with a point on one face, that face matches.
#[test]
fn faces_of_one_surface_need_a_point() {
    let blank = Disc {
        name: "m".into(),
        frame: axis_frame(),
        radius: mm(50.0),
        thickness: mm(8.0),
        front: Profile::Flat,
        front_tag: Some("opt:0".into()),
        pads: vec![Pad {
            radial: mm(30.0),
            azimuth: Angle::new(0.0),
            radius: mm(5.0),
        }],
    }
    .build(BrepChecks)
    .expect("blank");
    let solids = [(&blank.brep, "m")];
    let (what, detail) = refusal(&solids, &[q("m:back", plane(8.0))]);
    assert_eq!(what, "face match");
    assert!(detail.contains("2 faces"), "{detail}");
    let (what, detail) = refusal(&solids, &[q("m:rim0", cylinder(50.0))]);
    assert_eq!(what, "face match");
    assert!(detail.contains("4 faces"), "{detail}");
    let at = |tag: &str, surface: Option<GivenSurface>, x: f64, y: f64, z: f64| FaceQuery {
        tag: tag.into(),
        surface,
        at: Some(p(x, y, z)),
        solid: None,
    };
    // A point off every face of the plane: the detail lists the faces on that plane, by their own surface.
    let (what, detail) = refusal(&solids, &[at("m:back", Some(plane(8.0)), 0.0, 0.0, 50.0)]);
    assert_eq!(what, "face match");
    assert_eq!(
        detail.matches("(plane through").count(),
        2,
        "the back and the pad: {detail}"
    );
    // A point alone, off every face: each face is described by its own surface, none as a B-spline.
    let (what, detail) = refusal(&solids, &[at("m:back", None, 0.0, 0.0, 50.0)]);
    assert_eq!(what, "face match");
    assert!(
        detail.contains("plane through") && !detail.contains("B-spline"),
        "{detail}"
    );
    let half = std::f64::consts::FRAC_1_SQRT_2 * 50.0;
    matches_back(
        &[&blank],
        &[
            at("m:pad0", Some(plane(8.0)), 30.0, 0.0, 8.0),
            at("m:back", Some(plane(8.0)), -20.0, 0.0, 8.0),
            at("m:rim1", Some(cylinder(50.0)), -half, half, 4.0),
            // A point alone, as `<stem>.faces.json` gives one.
            at("opt:0", None, 10.0, 10.0, 0.0),
        ],
    );
}

/// Given two rings stacked so that the first's `end1` and the second's `end0` lie on one plane; when that plane is
/// given alone; then it is refused naming both; with `solid`, the named solid's face matches.
#[test]
fn coincident_faces_of_two_solids_need_the_solid() {
    let (a, b) = (ring("r1", 0.0, 2.0), ring("r2", 2.0, 3.0));
    let solids = [(&a.brep, "r1"), (&b.brep, "r2")];
    let (what, detail) = refusal(&solids, &[q("seat", plane(2.0))]);
    assert_eq!(what, "face match");
    assert!(
        detail.contains("\"r1\"") && detail.contains("\"r2\""),
        "{detail}"
    );
    let with = |solid: &str| FaceQuery {
        solid: Some(solid.into()),
        ..q(
            &format!("{solid}:end{}", if solid == "r1" { 1 } else { 0 }),
            plane(2.0),
        )
    };
    let m = matches_back(&[&a, &b], &[with("r2"), with("r1")]);
    assert_eq!((m[0].solid, m[1].solid), (1, 0));
}

/// Given the lens; when a surface no face lies on, one surface under two tags, one tag twice, a generated tag, a
/// radius of zero, a zero normal, a query with neither surface nor point, and an unknown solid are given; then
/// each is refused: values and tags as `faces`, matching as `face match`, the detail naming what is wrong.
#[test]
fn refusals_name_what_is_wrong() {
    let lens = lens1(axis_frame());
    let solids = [(&lens.brep, "lens1")];
    let (what, detail) = refusal(&solids, &[q("opt:0", sphere(60.0, 61.0))]);
    assert_eq!(what, "face match");
    assert!(
        detail.contains("no face") && detail.contains("radius 60.000000"),
        "the nearest sphere is listed: {detail}"
    );
    let (what, detail) = refusal(
        &solids,
        &[q("a", sphere(60.0, 60.0)), q("b", sphere(60.0, 60.0))],
    );
    assert_eq!(what, "face match");
    assert!(
        detail.contains("\"a\"") && detail.contains("\"b\""),
        "{detail}"
    );
    for (queries, needle) in [
        (
            vec![q("a", sphere(60.0, 60.0)), q("a", cylinder(12.43))],
            "given twice",
        ),
        (vec![q("brep:0", sphere(60.0, 60.0))], "brep:"),
        (vec![q("gmsh:3", sphere(60.0, 60.0))], "gmsh:"),
        (vec![q("", sphere(60.0, 60.0))], "empty"),
        (vec![q("a", sphere(60.0, 0.0))], "radius"),
        (
            vec![q(
                "a",
                GivenSurface::Plane {
                    point: p(0.0, 0.0, 1.0),
                    normal: v(0.0, 0.0, 0.0),
                },
            )],
            "zero direction",
        ),
        (
            vec![FaceQuery {
                tag: "a".into(),
                surface: None,
                at: None,
                solid: None,
            }],
            "give a surface",
        ),
    ] {
        let (what, detail) = refusal(&solids, &queries);
        assert_eq!(what, "faces", "{detail}");
        assert!(detail.contains(needle), "{needle}: {detail}");
    }
    let (what, detail) = refusal(
        &solids,
        &[FaceQuery {
            solid: Some("lens9".into()),
            ..q("opt:0", sphere(60.0, 60.0))
        }],
    );
    assert_eq!(what, "face match");
    assert!(detail.contains("lens9"), "{detail}");
}

/// Given `fixtures/step/apex.step` (a cone, radius 0 at the origin growing to 5 mm at z = 10 mm, closed by a disc);
/// when its cone is given by apex, axis and half angle, and its disc by its plane; then each matches one face, the
/// cone the conical one; the same cone opening the other way (the other nappe) matches nothing.
#[test]
fn a_step_cone_matches_by_apex_axis_and_half_angle() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/apex.step");
    let bytes = std::fs::read(&path).expect("apex.step");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("apex reads");
    let solids: Vec<(&Brep, &str)> = model
        .solids
        .iter()
        .map(|s| (&s.brep, s.product.as_str()))
        .collect();
    let cone = |axis: f64| GivenSurface::Cone {
        apex: p(0.0, 0.0, 0.0),
        axis: v(0.0, 0.0, axis),
        half_angle: Angle::new(0.5_f64.atan()),
    };
    let m = match_faces(&solids, &[q("side", cone(1.0)), q("disc", plane(10.0))])
        .unwrap_or_else(|e| panic!("{e}"));
    let brep = solids[0].0;
    let kind = |f| brep.surface(brep.face(f).surface).analytic().cloned();
    assert!(matches!(
        kind(m[0].face),
        Some(rumi_nurbs::Analytic::Cone { .. })
    ));
    assert!(matches!(
        kind(m[1].face),
        Some(rumi_nurbs::Analytic::Plane { .. })
    ));
    let (what, detail) = refusal(&solids, &[q("side", cone(-1.0))]);
    assert_eq!(what, "face match", "{detail}");
}

/// Given a B-rep whose one face lies on an analytic plane but has no loop (no edge, and a plane has no curved
/// surface to sample), so `query::face_bbox` cannot bound it; when a plane query reaches it; then the kernel's own
/// failure (`brep bbox`) comes back unchanged in kind, its detail naming the tag, the solid and the face: a
/// geometry failure on a valid request is not a face the caller failed to name.
#[test]
fn a_kernel_failure_on_a_face_keeps_its_kind_and_names_the_face() {
    let mut b = rumi_brep::BrepBuilder::new(rumi_brep::NoChecker);
    let surface = rumi_nurbs::Surface::plane(&axis_frame(), (mm(0.0), mm(1.0)), (mm(0.0), mm(1.0)))
        .expect("a plane patch");
    let s = b.add_surface(surface);
    let f = b.add_face(s, false, vec![], None);
    let shell = b.add_shell(vec![f], 0);
    b.add_solid(vec![shell]);
    let brep = b.build().expect("a face with no loop builds unchecked");
    let (what, detail) = refusal(&[(&brep, "loose")], &[q("loose:face", plane(0.0))]);
    assert_eq!(what, "brep bbox", "{detail}");
    assert!(
        detail.contains("\"loose:face\"")
            && detail.contains("\"loose\"")
            && detail.contains("face 0"),
        "{detail}"
    );
}
