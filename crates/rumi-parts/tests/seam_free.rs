//! Spec E4-18 step 4 and ADR-0063, as amended with row AI (plan #2664): a one-face cylinder of a generated part is a
//! full-turn face with its two rim loops and no seam edge, as the STEP reader gives it; a disc's quarter faces and
//! the sphere caps keep their form.
//!
//! oracle: property `CONVENTIONS.md` (a full-turn face of a periodic analytic surface has no seam edge; its two
//! loops turn, `+1` outer and `-1` inner, swapped on a reversed face) and the topology of a solid of revolution
//! with no generator line (one vertex and one closed edge per circle); closed-form ring and stepped tube volume
//! pi (b^2 - a^2) l summed, wall 2 pi r l, centroid on the axis at half the length
//! oracle: reference OCCT through Gmsh (`fixtures/step/ring.py`) as `rumi_step::read` gives it: the generated ring's
//! faces, their surfaces, outward sides, loops and turns, edges, vertices, areas and mass are the read ring's

mod tolerances;

use std::f64::consts::PI;

use rumi_brep::mass::{face_area, properties};
use rumi_brep::query::{surface_periods, turns};
use rumi_brep::{Edge, FaceId, LoopKind, TrimKind};
use rumi_core::units::{Length, Point3, Vector3};
use rumi_nurbs::{Analytic, Frame};
use rumi_parts::{
    Barrel, BoreStep, CapFace, CappedDisc, Disc, Part, PartSpec, Profile, Ring, axis_frame,
};
use rumi_validate::{BrepChecks, Check, Validate};
use tolerances::MASS_REL;

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn ring() -> Ring {
    Ring {
        name: "spacer".into(),
        frame: axis_frame(),
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(2.5),
    }
}

/// A barrel of three bore steps, (radius, length) each, under an outer radius of 14.5 mm: it widens, then narrows.
const STEPS: [(f64, f64); 3] = [(8.0, 3.0), (12.0, 6.5), (10.0, 4.0)];
const OUTER: f64 = 14.5;

fn barrel() -> Barrel {
    Barrel {
        name: "barrel".into(),
        frame: axis_frame(),
        outer_radius: mm(OUTER),
        bore: STEPS
            .iter()
            .map(|&(r, l)| BoreStep {
                radius: mm(r),
                length: mm(l),
            })
            .collect(),
    }
}

/// A capped disc with a seat on its front (the sphere stops at 8 mm, short of the 10 mm rim) and a cap to the rim
/// at its back: its rim is a one-face cylinder.
fn capped_disc() -> CappedDisc {
    CappedDisc {
        name: "blank".into(),
        frame: axis_frame(),
        radius: mm(10.0),
        thickness: mm(5.0),
        front: CapFace {
            profile: Profile::Sphere { radius: mm(60.0) },
            cap_radius: Some(mm(8.0)),
        },
        back: CapFace {
            profile: Profile::Sphere { radius: mm(-40.0) },
            cap_radius: None,
        },
        front_tag: None,
        back_tag: None,
    }
}

fn disc() -> Disc {
    Disc {
        name: "disc".into(),
        frame: axis_frame(),
        radius: mm(20.0),
        thickness: mm(4.0),
        front: Profile::Flat,
        front_tag: None,
        pads: Vec::new(),
    }
}

/// Builds `spec` with the full B-rep checks and asserts every check ran and passed.
fn built(spec: &PartSpec) -> Part {
    let part = spec.build(BrepChecks).unwrap();
    let report = part.brep.validate();
    assert!(report.is_pass(), "{}: {report}", part.name);
    for c in Check::BREP {
        assert!(report.ran().contains(&c), "{}: {c} did not run", part.name);
    }
    part
}

fn tag(part: &Part, face: FaceId) -> &str {
    part.brep.face(face).tag.as_deref().unwrap_or("?")
}

fn is_cylinder(part: &Part, face: FaceId) -> bool {
    matches!(
        part.brep.surface(part.brep.face(face).surface).analytic(),
        Some(Analytic::Cylinder { .. })
    )
}

/// Whether `face`'s surface closes on itself in `u` (the angle about the axis): a full-turn face.
fn full_turn(part: &Part, face: FaceId) -> bool {
    surface_periods(&part.brep, part.brep.face(face), "seam_free test").unwrap()[0].is_some()
}

/// Whether an edge is a straight line (a generator of a cylinder): degree 1 with two control points.
fn line(part: &Part, edge: &Edge) -> bool {
    let curve = part.brep.curve3d(edge.curve);
    curve.degree() == 1 && curve.control_points().len() == 2
}

/// Asserts `face` is a full-turn cylinder with no seam: no trim is `Seam`, no edge is used twice in the face, two
/// loops, the outer turning `+1` (`-1` on a reversed face) and the inner the other way, each loop one closed
/// edge (a rim circle). Returns the face's area.
fn assert_seam_free(part: &Part, face: FaceId) -> f64 {
    let b = &part.brep;
    let f = b.face(face);
    let name = format!("{} {}", part.name, tag(part, face));
    assert!(full_turn(part, face), "{name}: not a full-turn face");
    assert_eq!(f.loops.len(), 2, "{name}: two rim loops");
    let mut edges = Vec::new();
    for l in &f.loops {
        for t in &b.loop_(*l).trims {
            let trim = b.trim(*t);
            assert_ne!(trim.kind, TrimKind::Seam, "{name}: a seam trim");
            let edge = trim.edge.expect("a rim trim has an edge");
            assert!(!edges.contains(&edge), "{name}: an edge used twice");
            edges.push(edge);
            let [a, z] = b.edge(edge).vertices;
            assert_eq!(a, z, "{name}: a rim is one closed edge");
            assert!(!line(part, b.edge(edge)), "{name}: a generator line");
        }
    }
    let s = if f.reversed { -1 } else { 1 };
    let (outer, inner) = (f.loops[0], f.loops[1]);
    assert_eq!(b.loop_(outer).kind, LoopKind::Outer, "{name}");
    assert_eq!(b.loop_(inner).kind, LoopKind::Inner, "{name}");
    let (to, ti) = (turns(b, outer).unwrap(), turns(b, inner).unwrap());
    assert_eq!(to, [s, 0], "{name}: the outer loop's turns");
    assert_eq!(ti, [-s, 0], "{name}: the inner loop's turns");
    let area = face_area(b, face).unwrap().value();
    println!(
        "{name}: reversed {}, loops {:?} {:?}, turns {to:?} {ti:?}, {} edges, area {area:.9} mm^2",
        f.reversed,
        b.loop_(outer).kind,
        b.loop_(inner).kind,
        edges.len()
    );
    area
}

fn close(what: &str, got: f64, want: f64) {
    assert!(
        (got - want).abs() <= MASS_REL * want.abs(),
        "{what}: got {got}, the closed form is {want} (relative error {:e})",
        (got - want).abs() / want.abs()
    );
}

/// Given a ring, a stepped barrel and a capped disc; when built with the full B-rep checks; then each passes them,
/// every cylinder face is a full-turn face with two rim loops that turn opposite ways and no seam edge, no edge
/// of the part is a straight line, and the part has one vertex and one edge per circle of its profile.
#[test]
fn one_face_cylinders_have_no_seam_edge() {
    // (part, its circles: a ring 4; the barrel 2 outer and 2 per bore step; the capped disc its front cap's edge,
    // the seat's outer circle and the back cap's edge, 3; its cylinder faces)
    let cases = [
        (PartSpec::Spacer(ring()), 4, 2),
        (
            PartSpec::Barrel(barrel()),
            2 + 2 * STEPS.len(),
            1 + STEPS.len(),
        ),
        (PartSpec::CappedDisc(capped_disc()), 3, 1),
    ];
    for (spec, circles, cylinders) in cases {
        let part = built(&spec);
        let b = &part.brep;
        let mut seen = 0;
        for face in part.face_ids() {
            if is_cylinder(&part, face) {
                assert_seam_free(&part, face);
                seen += 1;
            }
        }
        assert_eq!(seen, cylinders, "{}: cylinder faces", part.name);
        for (i, e) in b.edges().iter().enumerate() {
            assert!(!line(&part, e), "{}: edge {i} is a line", part.name);
        }
        println!(
            "{}: {} vertices, {} edges, {} faces, {} loops",
            part.name,
            b.vertices().len(),
            b.edges().len(),
            b.faces().len(),
            b.loops().len()
        );
        assert_eq!(b.vertices().len(), circles, "{}: vertices", part.name);
        assert_eq!(b.edges().len(), circles, "{}: edges", part.name);
    }
}

/// Given a ring placed in a frame moved off the origin and tilted, and the stepped barrel on the axis; when built;
/// then the volume, the area, each wall's area and the centroid are the closed forms.
#[test]
fn seam_free_parts_keep_their_mass() {
    let mut placed = ring();
    let z = {
        let v: [f64; 3] = [0.3, -0.4, 1.0];
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|c| c / n)
    };
    let x = {
        let v = [1.0, 2.0, 0.5];
        let d = v[0] * z[0] + v[1] * z[1] + v[2] * z[2];
        let w = [v[0] - d * z[0], v[1] - d * z[1], v[2] - d * z[2]];
        let n = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
        w.map(|c| c / n)
    };
    let origin = [3.0, -7.0, 11.0];
    placed.frame = Frame {
        origin: Point3 {
            x: mm(origin[0]),
            y: mm(origin[1]),
            z: mm(origin[2]),
        },
        x_axis: Vector3 {
            x: mm(x[0]),
            y: mm(x[1]),
            z: mm(x[2]),
        },
        z_axis: Vector3 {
            x: mm(z[0]),
            y: mm(z[1]),
            z: mm(z[2]),
        },
    };
    let (ri, ro, l) = (9.0, 12.0, 2.5);
    let annulus = PI * (ro * ro - ri * ri);
    let ring_walls = [("spacer:inner", ri, l), ("spacer:outer", ro, l)];
    let ring_area = 2.0 * annulus + 2.0 * PI * (ri + ro) * l;
    let ring_centroid: [f64; 3] = std::array::from_fn(|i| origin[i] + z[i] * l / 2.0);

    let length: f64 = STEPS.iter().map(|s| s.1).sum();
    let mut barrel_walls = vec![("barrel:outer".to_string(), OUTER, length)];
    let mut volume = PI * OUTER * OUTER * length;
    let mut area = 2.0 * PI * OUTER * length + 2.0 * PI * OUTER * OUTER;
    for (k, &(r, s)) in STEPS.iter().enumerate() {
        barrel_walls.push((format!("barrel:bore{k}"), r, s));
        volume -= PI * r * r * s;
        area += 2.0 * PI * r * s;
    }
    // The ends lose the first and the last bore's disc; each seat is the annulus between two neighbouring steps,
    // so the ends and seats together are the outer disc twice less the bore's first and last discs plus the
    // seats' annuli.
    let (first, last) = (STEPS[0].0, STEPS[STEPS.len() - 1].0);
    area -= PI * (first * first + last * last);
    for w in STEPS.windows(2) {
        area += PI * (w[0].0 * w[0].0 - w[1].0 * w[1].0).abs();
    }
    // The volume's centroid on the axis: each solid slice's first moment over the volume.
    let mut moment = PI * OUTER * OUTER * length * length / 2.0;
    let mut at = 0.0;
    for &(r, s) in &STEPS {
        moment -= PI * r * r * s * (at + s / 2.0);
        at += s;
    }
    let barrel_centroid = [0.0, 0.0, moment / volume];

    let ring_walls: Vec<(String, f64, f64)> = ring_walls
        .iter()
        .map(|&(t, r, h)| (t.to_string(), r, h))
        .collect();
    for (spec, volume, area, walls, centroid, scale) in [
        (
            PartSpec::Spacer(placed),
            annulus * l,
            ring_area,
            ring_walls,
            ring_centroid,
            ro,
        ),
        (
            PartSpec::Barrel(barrel()),
            volume,
            area,
            barrel_walls,
            barrel_centroid,
            OUTER,
        ),
    ] {
        let part = built(&spec);
        let m = properties(&part.brep, part.solid()).unwrap();
        let c = [
            m.centroid.x.value(),
            m.centroid.y.value(),
            m.centroid.z.value(),
        ];
        println!(
            "{}: volume {:.9} mm^3 (closed form {volume:.9}), area {:.9} mm^2 (closed form {area:.9}), centroid {c:?} (closed form {centroid:?})",
            part.name,
            m.volume.value(),
            m.area.value()
        );
        close(&format!("{} volume", part.name), m.volume.value(), volume);
        close(&format!("{} area", part.name), m.area.value(), area);
        // The centroid's distance from the closed form, relative to the part's radius (a centroid can be 0).
        let off = (0..3)
            .map(|i| (c[i] - centroid[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(
            off <= MASS_REL * scale,
            "{}: centroid {c:?}, the closed form {centroid:?} ({off:e} mm off)",
            part.name
        );
        for (t, r, h) in walls {
            let face = part.face(&t).expect("the tag names a face");
            let got = assert_seam_free(&part, face);
            close(&format!("{} {t} area", part.name), got, 2.0 * PI * r * h);
        }
    }
}

/// Given a disc; when built; then its rim is four quarter cylinders as before: none closes on itself, each one
/// loop of four trims that does not turn, and the four generator lines at the quarter turns are edges.
#[test]
fn a_disc_rim_keeps_its_quarter_faces() {
    let part = built(&PartSpec::Disc(disc()));
    let b = &part.brep;
    let mut quarters = 0;
    for face in part.face_ids() {
        if !is_cylinder(&part, face) {
            continue;
        }
        quarters += 1;
        let f = b.face(face);
        assert!(
            !full_turn(&part, face),
            "{}: a quarter turns",
            tag(&part, face)
        );
        assert_eq!(f.loops.len(), 1);
        assert_eq!(b.loop_(f.loops[0]).trims.len(), 4);
        assert_eq!(turns(b, f.loops[0]).unwrap(), [0, 0]);
    }
    assert_eq!(quarters, 4);
    let lines = b.edges().iter().filter(|e| line(&part, e)).count();
    assert_eq!(lines, 4, "the rim's generator lines");
}

/// Given a capped disc; when built with the full checks; then each sphere cap keeps ADR-0063's form, which row
/// AI's checker accepts: the sphere's poles off the part's axis, so the face does not close on itself and has one
/// rim loop that does not turn, with no `Singular` (pole) trim and no seam.
#[test]
fn sphere_caps_keep_their_poles_off_the_axis() {
    let part = built(&PartSpec::CappedDisc(capped_disc()));
    let b = &part.brep;
    let mut caps = 0;
    for face in part.face_ids() {
        let f = b.face(face);
        if !matches!(
            b.surface(f.surface).analytic(),
            Some(Analytic::Sphere { .. })
        ) {
            continue;
        }
        caps += 1;
        let name = tag(&part, face);
        assert!(!full_turn(&part, face), "{name}: the cap closes on itself");
        assert_eq!(f.loops.len(), 1, "{name}: one rim loop");
        assert_eq!(turns(b, f.loops[0]).unwrap(), [0, 0], "{name}");
        for t in &b.loop_(f.loops[0]).trims {
            let kind = b.trim(*t).kind;
            assert!(
                !matches!(kind, TrimKind::Seam | TrimKind::Singular),
                "{name}: a {kind:?} trim"
            );
        }
    }
    assert_eq!(caps, 2);
}

/// One face of a ring, as compared: its surface kind and size (a cylinder's radius, a plane's height), which way
/// its outward normal points (a cylinder's away from the axis `+1`; a plane's along `+z` `+1`), each loop's turns,
/// and its area.
#[derive(Debug)]
struct FaceForm {
    kind: &'static str,
    size: f64,
    outward: i32,
    turns: Vec<[i32; 2]>,
    area: f64,
}

/// `part`'s faces as compared, sorted by kind, size and side. A cylinder's surface is `o + r (cos u x + sin u y) +
/// v z`, whose `u`-by-`v` normal points away from the axis for a right-handed frame, so its outward side is `+1`
/// unless the face is reversed; a plane's normal is its frame's `z`, flipped on a reversed face. Every surface must
/// be about, or across, the `z` axis through the origin.
fn forms(part: &Part) -> Vec<FaceForm> {
    let b = &part.brep;
    let faces: Vec<FaceId> = b
        .solid_ids()
        .flat_map(|sid| b.solid(sid).shells.clone())
        .flat_map(|sh| b.shell(sh).faces.clone())
        .collect();
    assert_eq!(
        faces.len(),
        b.faces().len(),
        "{}: a face in no shell",
        part.name
    );
    let mut out: Vec<FaceForm> = faces
        .into_iter()
        .map(|face| {
            let (f, i) = (b.face(face), face.index());
            let s = if f.reversed { -1 } else { 1 };
            let (kind, size, outward) = match b.surface(f.surface).analytic() {
                Some(Analytic::Cylinder { frame, radius }) => {
                    let (o, z) = (frame.origin, frame.z_axis);
                    assert!(
                        o.x.value() == 0.0
                            && o.y.value() == 0.0
                            && z.x.value() == 0.0
                            && z.y.value() == 0.0,
                        "{}: a cylinder off the z axis: {frame:?}",
                        part.name
                    );
                    ("cylinder", radius.value(), s)
                }
                Some(Analytic::Plane { frame }) => {
                    let z = frame.z_axis;
                    assert!(
                        z.x.value() == 0.0 && z.y.value() == 0.0,
                        "{}: a plane not across z: {frame:?}",
                        part.name
                    );
                    (
                        "plane",
                        frame.origin.z.value(),
                        s * z.z.value().signum() as i32,
                    )
                }
                other => panic!("{}: face {i} is {other:?}", part.name),
            };
            let mut turns: Vec<[i32; 2]> = f.loops.iter().map(|l| turns(b, *l).unwrap()).collect();
            turns.sort_unstable();
            FaceForm {
                kind,
                size,
                outward,
                turns,
                area: face_area(b, face).unwrap().value(),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        (a.kind, a.size, a.outward)
            .partial_cmp(&(b.kind, b.size, b.outward))
            .unwrap()
    });
    out
}

/// Given `fixtures/step/ring.step` (OCC's ring of `ring()`'s radii and length, from z = 0, by `ring.py`) read by
/// `rumi_step::read`, and `ring()` built; when their faces are set side by side; then they have the same faces (two
/// planes facing out of the ends, the outer cylinder facing away from the axis and the inner towards it), the same
/// loops with the same turns, the same numbers of edges and vertices, the same areas, volume and centroid: the
/// generated ring is the form the STEP reader gives (the reviewer's backlog of the seam-free step; the user,
/// 2026-12-09).
#[test]
fn a_generated_ring_is_the_ring_the_step_reader_gives() {
    let path =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/ring.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model = rumi_step::read(&bytes, rumi_core::tolerance::IMPORT_BOOLEAN, BrepChecks)
        .expect("ring.step reads");
    assert_eq!(model.solids.len(), 1, "one solid");
    let read = Part {
        name: "ring.step".into(),
        brep: model.solids[0].brep.clone(),
    };
    let made = built(&PartSpec::Spacer(ring()));

    let (a, b) = (forms(&made), forms(&read));
    println!("generated {a:?}\nread {b:?}");
    assert_eq!(a.len(), b.len(), "face counts");
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(
            (x.kind, x.outward, &x.turns),
            (y.kind, y.outward, &y.turns),
            "{x:?} against {y:?}"
        );
        close(&format!("{} {} size", x.kind, x.size), x.size, y.size);
        close(&format!("{} {} area", x.kind, x.size), x.area, y.area);
    }
    assert_eq!(
        made.brep.edges().len(),
        read.brep.edges().len(),
        "edge counts"
    );
    assert_eq!(
        made.brep.vertices().len(),
        read.brep.vertices().len(),
        "vertex counts"
    );

    let solid = |p: &Part| properties(&p.brep, p.brep.solid_ids().next().unwrap()).unwrap();
    let (pm, pr) = (solid(&made), solid(&read));
    close("volume", pm.volume.value(), pr.volume.value());
    close("area", pm.area.value(), pr.area.value());
    close("centroid z", pm.centroid.z.value(), pr.centroid.z.value());
}
