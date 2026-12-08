//! oracle: reference OCCT through Gmsh 4.15.2 (`rumi_mesh_gmsh::mesh_step` with the fixture's `<stem>.faces.json`:
//! the surface OCCT's `getClosestPoint` and `isInside` pick for each tag, with its nodes and triangles); closed-form
//! the triplet's sphere caps `A = 2 pi R h` (`fixtures/step/triplet.py`), the sphere's `4 pi R^2`, a slab face's
//! rectangle (spec E3-09 v2, row `step-faces`, R17's STEP oracle).
//!
//! For each fixture whose faces Gmsh names by `<stem>.faces.json` and which `rumi-step` reads: each tag given by
//! value (and by its map point), the face the matcher picks must be the face OCCT picks for the same tag: every node
//! Gmsh put on that face lies on it within `PROBE`, the box of those nodes is the face's box within `PROBE` plus the
//! sagitta `e^2 / (8 r)` of Gmsh's longest edge `e` on the face over the face's smallest radius `r` (a box extreme
//! can fall between nodes by that much), and the area of Gmsh's triangles is the face's exact area within the chord
//! bound with that sagitta. The face's exact area is itself checked against the closed form.

mod tolerances;

use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_brep::mass::face_area;
use rumi_brep::{Brep, query};
use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE, MASS_OCCT_REL, PROBE};
use rumi_core::units::{Length, Point3, Vector3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::faces::{FaceQuery, GivenSurface, MatchedFace, match_faces};
use rumi_step::StepModel;
use rumi_validate::BrepChecks;
use tolerances::AREA_CHORD_FACTOR;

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

fn zdir() -> Vector3 {
    Vector3 {
        x: mm(0.0),
        y: mm(0.0),
        z: mm(1.0),
    }
}

/// The fixture `stem`: `fixtures/<stem>/<stem>.step` for the mirror and the disc, else `fixtures/step/<stem>.step`.
fn step(stem: &str) -> PathBuf {
    let dir = if matches!(stem, "mirror" | "disc") {
        stem
    } else {
        "step"
    };
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(dir)
        .join(format!("{stem}.step"))
}

fn read(stem: &str) -> StepModel {
    let bytes = std::fs::read(step(stem)).expect("the fixture");
    rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the fixture reads")
}

fn gmsh(stem: &str, size: f64) -> VolumeMesh {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("step_faces_gmsh");
    rumi_mesh_gmsh::mesh_step(&step(stem), mm(size), &root)
        .unwrap_or_else(|e| panic!("Gmsh's {stem}: {e}"))
        .1
}

/// The face map `<stem>.faces.json` as queries by point alone (the Gmsh path's form).
fn map_points(stem: &str) -> Vec<FaceQuery> {
    let text =
        std::fs::read_to_string(step(stem).with_extension("faces.json")).expect("the face map");
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&text).expect("an object");
    map.into_iter()
        .map(|(tag, at)| {
            let c: Vec<f64> = at
                .as_array()
                .expect("[x, y, z]")
                .iter()
                .map(|x| x.as_f64().expect("a number"))
                .collect();
            FaceQuery {
                tag,
                surface: None,
                at: Some(p(c[0], c[1], c[2])),
                solid: None,
            }
        })
        .collect()
}

/// What a face's closed form says: its area, and the length of its curved boundary `P` and its radius of
/// curvature `R` for the chord bound (`R` infinite on a plane), and the smallest radius of a curved edge of it
/// (infinite when all are straight).
struct Expected {
    area: f64,
    boundary: f64,
    radius: f64,
    edge_radius: f64,
}

/// The face matched for `tag` against the face OCCT gave `tag` in Gmsh's mesh `gm`, and its exact area against
/// `want`.
fn same_face(stem: &str, model: &StepModel, m: &MatchedFace, gm: &VolumeMesh, want: &Expected) {
    let brep: &Brep = &model.solids[m.solid].brep;
    let tag = &m.tag;
    let exact = face_area(brep, m.face).expect("face area").value();
    assert!(
        (exact - want.area).abs() <= MASS_OCCT_REL.ratio().value() * want.area,
        "{stem} {tag}: exact area {exact} against the closed form {}",
        want.area
    );
    let tris = gm
        .boundary
        .get(tag)
        .unwrap_or_else(|| panic!("{stem}: Gmsh has no {tag}"));
    let nodes: BTreeSet<usize> = tris.iter().flatten().copied().collect();
    let (lo, hi) = query::face_bbox(brep, m.face).expect("face box");
    let (lo, hi) = (
        [lo.x, lo.y, lo.z].map(Length::value),
        [hi.x, hi.y, hi.z].map(Length::value),
    );
    let longest = tris
        .iter()
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .map(|(a, b)| {
            let (a, b) = (gm.nodes[a], gm.nodes[b]);
            let d = [
                a.x.value() - b.x.value(),
                a.y.value() - b.y.value(),
                a.z.value() - b.z.value(),
            ];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(0.0_f64, f64::max);
    let sagitta = longest * longest / (8.0 * want.radius.min(want.edge_radius));
    let probe = PROBE.length().value();
    let mut worst = 0.0_f64;
    let (mut nlo, mut nhi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for &n in &nodes {
        let at = gm.nodes[n];
        let d = query::closest_point(brep, m.face, at)
            .expect("closest point")
            .distance
            .value();
        worst = worst.max(d);
        let c = [at.x, at.y, at.z].map(Length::value);
        for k in 0..3 {
            nlo[k] = nlo[k].min(c[k]);
            nhi[k] = nhi[k].max(c[k]);
        }
    }
    let box_gap = (0..3)
        .map(|k| (nlo[k] - lo[k]).abs().max((nhi[k] - hi[k]).abs()))
        .fold(0.0_f64, f64::max);
    let area: f64 = tris
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| {
                let q = gm.nodes[i];
                [q.x, q.y, q.z].map(Length::value)
            });
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let x = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            0.5 * (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt()
        })
        .sum();
    let bound = AREA_CHORD_FACTOR * (probe + sagitta) * (want.boundary + want.area / want.radius);
    println!(
        "{stem:9} {tag:13} solid {} face {:3}  Gmsh nodes {:5} worst off the face {worst:.2e} mm  longest edge {longest:.3} mm  box gap {box_gap:.2e} mm (bound {:.2e})  \
         area exact {exact:10.4} Gmsh {area:10.4} mm^2 (diff {:.3e}, bound {bound:.3e})",
        m.solid,
        m.face.index(),
        nodes.len(),
        probe + sagitta,
        (area - exact).abs()
    );
    assert!(
        worst <= probe,
        "{stem} {tag}: a Gmsh node is {worst} mm off the matched face"
    );
    assert!(
        box_gap <= probe + sagitta,
        "{stem} {tag}: Gmsh's node box is {box_gap} mm from the face's box, bound {}",
        probe + sagitta
    );
    assert!(
        (area - exact).abs() <= bound,
        "{stem} {tag}: Gmsh's area {area} against the face's {exact}, bound {bound}"
    );
}

/// `(rim, z_bottom_apex, z_top_apex, R_bottom, a_bottom, R_top)` per lens, mm (`fixtures/step/triplet.py`, `LENSES`).
const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];

/// The area of a sphere cap of radius `r` over a circle of radius `a`: `2 pi r h`, `h = r - sqrt(r^2 - a^2)`.
fn cap_area(r: f64, a: f64) -> f64 {
    2.0 * PI * r * (r - (r * r - a * a).sqrt())
}

/// Given `triplet.step` (a barrel and three lenses) and its face map; when each of the six `opt:` faces is given by
/// its sphere (centre on the axis at the apex plus the radius, from `triplet.py`), and again by its map point
/// alone; then both name the same face, and that face is the one OCCT names in Gmsh's mesh (1 mm): its nodes on
/// the face, the same box, the same area within the chord bound; its exact area is the cap's closed form.
#[test]
fn triplet_optical_faces_are_occts() {
    let model = read("triplet");
    let solids: Vec<(&Brep, &str)> = model
        .solids
        .iter()
        .map(|s| (&s.brep, s.product.as_str()))
        .collect();
    let mut queries = Vec::new();
    let mut expected = Vec::new();
    for (k, &(rim, zb, zt, rb, ab, rt)) in LENSES.iter().enumerate() {
        for (i, (centre, r, a)) in [(zb + rb, rb, ab), (zt - rt, rt, rim)]
            .into_iter()
            .enumerate()
        {
            queries.push(FaceQuery {
                tag: format!("opt:{}", 2 * k + i),
                surface: Some(GivenSurface::Sphere {
                    centre: p(0.0, 0.0, centre),
                    radius: mm(r),
                }),
                at: None,
                solid: None,
            });
            expected.push(Expected {
                area: cap_area(r, a),
                boundary: 2.0 * PI * a,
                radius: r,
                edge_radius: a,
            });
        }
    }
    let by_value = match_faces(&solids, &queries).unwrap_or_else(|e| panic!("{e}"));
    let mut points = map_points("triplet");
    points.sort_by(|a, b| a.tag.cmp(&b.tag));
    let by_point = match_faces(&solids, &points).unwrap_or_else(|e| panic!("{e}"));
    for (v, pt) in by_value.iter().zip(&by_point) {
        assert_eq!(v, pt, "{}: by value and by the map's point", v.tag);
    }
    let gm = gmsh("triplet", 1.0);
    for (m, want) in by_value.iter().zip(&expected) {
        same_face("triplet", &model, m, &gm, want);
    }
}

/// Given `triplet.step`; when the barrel's outer cylinder and end plane are given by value, and lens 1's seat flat
/// (coplanar with the barrel's shoulder) by its plane and `solid`; then each matches one face of the named or only
/// solid, with the closed-form area (a cylinder wall `2 pi r l`, an annulus).
#[test]
fn triplet_datum_faces_match_by_value() {
    let model = read("triplet");
    let solids: Vec<(&Brep, &str)> = model
        .solids
        .iter()
        .map(|s| (&s.brep, s.product.as_str()))
        .collect();
    let (rim, zb, _, rb, ab, _) = LENSES[0];
    let seat = zb + rb - (rb * rb - ab * ab).sqrt();
    let plane = |z: f64| GivenSurface::Plane {
        point: p(0.0, 0.0, z),
        normal: zdir(),
    };
    let queries = [
        FaceQuery {
            tag: "barrel:outer".into(),
            surface: Some(GivenSurface::Cylinder {
                axis_point: p(0.0, 0.0, 0.0),
                axis: zdir(),
                radius: mm(14.5),
            }),
            at: None,
            solid: None,
        },
        FaceQuery {
            tag: "barrel:end0".into(),
            surface: Some(plane(-1.914)),
            at: None,
            solid: None,
        },
        FaceQuery {
            tag: "lens1:seat".into(),
            surface: Some(plane(seat)),
            at: None,
            solid: Some("lens1".into()),
        },
    ];
    let m = match_faces(&solids, &queries).unwrap_or_else(|e| panic!("{e}"));
    let names: Vec<&str> = m.iter().map(|m| solids[m.solid].1).collect();
    assert_eq!(names, ["barrel", "barrel", "lens1"]);
    // Barrel end: the annulus from the shoulder hole of lens 1, (a + rim) / 2, to the outer radius.
    let hole = (ab + rim) / 2.0;
    for (m, want) in m.iter().zip([
        2.0 * PI * 14.5 * (19.5 + 1.914),
        PI * (14.5 * 14.5 - hole * hole),
        PI * (rim * rim - ab * ab),
    ]) {
        let got = face_area(&model.solids[m.solid].brep, m.face)
            .expect("area")
            .value();
        println!(
            "triplet   {:13} area {got:.9} mm^2, closed form {want:.9}",
            m.tag
        );
        assert!(
            (got - want).abs() <= MASS_OCCT_REL.ratio().value() * want,
            "{}: {got} against {want}",
            m.tag
        );
    }
    // Without the solid, the seat plane holds lens 1's flat and the barrel's shoulder.
    let open = FaceQuery {
        solid: None,
        ..queries[2].clone()
    };
    match match_faces(&solids, &[open]) {
        Err(rumi_core::Error::Failed {
            what: "face match",
            detail,
        }) => assert!(
            detail.contains("\"barrel\"") && detail.contains("\"lens1\""),
            "{detail}"
        ),
        other => panic!("expected two candidates, got {other:?}"),
    }
}

/// A face by its tag, its surface and its closed form.
type Named = (&'static str, GivenSurface, Expected);

/// Given `sphere.step` (R = 10 mm at the origin) and `two_slab.step` (metal under glass) with their face maps; when
/// each mapped face is given by value (the sphere, the planes z = 50 and z = 0) and by its point; then both name
/// the face OCCT names in Gmsh's mesh (2 mm for the sphere, 5 mm for the slabs).
#[test]
fn sphere_and_slab_faces_are_occts() {
    let plane = |z: f64| GivenSurface::Plane {
        point: p(0.0, 0.0, z),
        normal: zdir(),
    };
    let cases: [(&str, f64, Vec<Named>); 2] = [
        (
            "sphere",
            2.0,
            vec![(
                "sphere:outer",
                GivenSurface::Sphere {
                    centre: p(0.0, 0.0, 0.0),
                    radius: mm(10.0),
                },
                Expected {
                    area: 4.0 * PI * 100.0,
                    boundary: 0.0,
                    radius: 10.0,
                    edge_radius: 10.0,
                },
            )],
        ),
        (
            "two_slab",
            5.0,
            vec![
                (
                    "glass:top",
                    plane(50.0),
                    Expected {
                        area: 100.0,
                        boundary: 40.0,
                        radius: f64::INFINITY,
                        edge_radius: f64::INFINITY,
                    },
                ),
                (
                    "metal:bottom",
                    plane(0.0),
                    Expected {
                        area: 100.0,
                        boundary: 40.0,
                        radius: f64::INFINITY,
                        edge_radius: f64::INFINITY,
                    },
                ),
            ],
        ),
    ];
    for (stem, size, faces) in cases {
        let model = read(stem);
        let solids: Vec<(&Brep, &str)> = model
            .solids
            .iter()
            .map(|s| (&s.brep, s.product.as_str()))
            .collect();
        let queries: Vec<FaceQuery> = faces
            .iter()
            .map(|(tag, s, _)| FaceQuery {
                tag: (*tag).into(),
                surface: Some(*s),
                at: None,
                solid: None,
            })
            .collect();
        let by_value = match_faces(&solids, &queries).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let points = map_points(stem);
        let by_point = match_faces(&solids, &points).unwrap_or_else(|e| panic!("{stem}: {e}"));
        for m in &by_value {
            let pt = by_point
                .iter()
                .find(|q| q.tag == m.tag)
                .expect("in the map");
            assert_eq!(m, pt, "{stem} {}: by value and by the map's point", m.tag);
        }
        let gm = gmsh(stem, size);
        for (m, (_, _, want)) in by_value.iter().zip(&faces) {
            same_face(stem, &model, m, &gm, want);
        }
    }
}

/// A face of the mirror or the disc: its tag, its surface, whether its map point is needed beside the surface (the
/// surface holds several faces), and its closed form.
type Case = (&'static str, GivenSurface, bool, Expected);

fn axis_cylinder(radius: f64) -> GivenSurface {
    GivenSurface::Cylinder {
        axis_point: p(0.0, 0.0, 0.0),
        axis: zdir(),
        radius: mm(radius),
    }
}

fn flat(point: Point3, normal: Vector3) -> GivenSurface {
    GivenSurface::Plane { point, normal }
}

/// The mirror (`fixtures/mirror/README.md`): radius 100 mm, 10 mm thick, `opt:0` on z = 0, the back on z = 10 with
/// three pads of radius 3 mm cut into it, the rim as four quarter cylinders.
fn mirror_cases() -> Vec<Case> {
    let (r, t, pad): (f64, f64, f64) = (100.0, 10.0, 3.0);
    let plane = |z: f64| flat(p(0.0, 0.0, z), zdir());
    let disc = |a: f64| Expected {
        area: PI * a * a,
        boundary: 2.0 * PI * a,
        radius: f64::INFINITY,
        edge_radius: a,
    };
    let mut cases: Vec<Case> = vec![
        ("opt:0", plane(0.0), false, disc(r)),
        (
            "mirror:back",
            plane(t),
            true,
            Expected {
                area: PI * (r * r - 3.0 * pad * pad),
                boundary: 2.0 * PI * (r + 3.0 * pad),
                radius: f64::INFINITY,
                edge_radius: pad,
            },
        ),
    ];
    for tag in ["mirror:pad0", "mirror:pad1", "mirror:pad2"] {
        cases.push((tag, plane(t), true, disc(pad)));
    }
    for tag in ["mirror:rim0", "mirror:rim1", "mirror:rim2", "mirror:rim3"] {
        cases.push((
            tag,
            axis_cylinder(r),
            true,
            Expected {
                area: PI / 2.0 * r * t,
                boundary: PI * r,
                radius: r,
                edge_radius: r,
            },
        ));
    }
    cases
}

/// The disc (`fixtures/disc/README.md`): diameter 100 mm, 10 mm thick on z = 0 to 10, two flats w = 6 mm wide,
/// half-width `c` 3 mm, on the planes y = +-d with `d = sqrt(R^2 - c^2)` (49.909919 mm as the README rounds it),
/// the rest of the rim as four arcs.
fn disc_cases() -> Vec<Case> {
    let (r, t, c): (f64, f64, f64) = (50.0, 10.0, 3.0);
    let d = (r * r - c * c).sqrt();
    let segment = r * r * (d / r).acos() - d * c;
    let arc = PI / 2.0 - (c / r).asin();
    let ydir = Vector3 {
        x: mm(0.0),
        y: mm(1.0),
        z: mm(0.0),
    };
    let face = Expected {
        area: PI * r * r - 2.0 * segment,
        boundary: 4.0 * r * arc + 4.0 * c,
        radius: f64::INFINITY,
        edge_radius: r,
    };
    let side = || Expected {
        area: 2.0 * c * t,
        boundary: 2.0 * (2.0 * c + t),
        radius: f64::INFINITY,
        edge_radius: f64::INFINITY,
    };
    let mut cases: Vec<Case> = vec![
        ("disc:front", flat(p(0.0, 0.0, 0.0), zdir()), false, face),
        (
            "disc:back",
            flat(p(0.0, 0.0, t), zdir()),
            false,
            Expected {
                area: PI * r * r - 2.0 * segment,
                boundary: 4.0 * r * arc + 4.0 * c,
                radius: f64::INFINITY,
                edge_radius: r,
            },
        ),
        ("disc:top", flat(p(0.0, d, 0.0), ydir), false, side()),
        ("disc:bottom", flat(p(0.0, -d, 0.0), ydir), false, side()),
    ];
    for tag in ["disc:rim0", "disc:rim1", "disc:rim2", "disc:rim3"] {
        cases.push((
            tag,
            axis_cylinder(r),
            true,
            Expected {
                area: r * arc * t,
                boundary: 2.0 * r * arc,
                radius: r,
                edge_radius: r,
            },
        ));
    }
    cases
}

/// Given `fixtures/mirror/mirror.step` and `fixtures/disc/disc.step` with their face maps; when each mapped face is
/// given by its plane or cylinder, with the map's point beside it where the surface holds several faces (the
/// mirror's back and pads on z = 10, the quarter rims of one cylinder); then each names the face its map point
/// names, the face OCCT names in Gmsh's mesh (10 mm for the mirror, 5 mm for the disc, their committed sizes), with
/// the closed-form area.
#[test]
fn mirror_and_disc_faces_are_occts() {
    for (stem, size, cases) in [
        ("mirror", 10.0, mirror_cases()),
        ("disc", 5.0, disc_cases()),
    ] {
        let model = read(stem);
        let solids: Vec<(&Brep, &str)> = model
            .solids
            .iter()
            .map(|s| (&s.brep, s.product.as_str()))
            .collect();
        let points = map_points(stem);
        assert_eq!(
            points.len(),
            cases.len(),
            "{stem}: every mapped face has a case"
        );
        let queries: Vec<FaceQuery> = cases
            .iter()
            .map(|(tag, surface, at, _)| FaceQuery {
                tag: (*tag).into(),
                surface: Some(*surface),
                at: if *at {
                    points
                        .iter()
                        .find(|q| q.tag == *tag)
                        .expect("in the map")
                        .at
                } else {
                    None
                },
                solid: None,
            })
            .collect();
        let by_value = match_faces(&solids, &queries).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let by_point = match_faces(&solids, &points).unwrap_or_else(|e| panic!("{stem}: {e}"));
        for m in &by_value {
            let pt = by_point
                .iter()
                .find(|q| q.tag == m.tag)
                .expect("in the map");
            assert_eq!(m, pt, "{stem} {}: by value and by the map's point", m.tag);
        }
        let gm = gmsh(stem, size);
        for (m, (_, _, _, want)) in by_value.iter().zip(&cases) {
            same_face(stem, &model, m, &gm, want);
        }
    }
}

/// Given the Cooke triplet (`Cooke Triplet Barrel Demo.step`, read at `IMPORT_COOKE`) and its face map; when its four
/// mapped optical faces are named by their map points; then each names one face, and none of the four is an analytic
/// surface (they are B-spline patches), so a surface given by value cannot name them: on the Cooke, `at` is the
/// only form today. Prints each solid's faces by kind.
#[test]
fn the_cookes_optical_faces_match_by_point_only() {
    let stem = "Cooke Triplet Barrel Demo";
    let bytes = std::fs::read(step(stem)).expect("the fixture");
    let model = rumi_step::read(&bytes, IMPORT_COOKE, BrepChecks).expect("the Cooke reads");
    let solids: Vec<(&Brep, &str)> = model
        .solids
        .iter()
        .map(|s| (&s.brep, s.product.as_str()))
        .collect();
    for (k, (brep, name)) in solids.iter().enumerate() {
        let (mut analytic, mut patch) = (0, 0);
        let faces: Vec<_> = brep
            .solid_ids()
            .flat_map(|s| brep.solid(s).shells.clone())
            .flat_map(|sh| brep.shell(sh).faces.clone())
            .collect();
        for f in faces {
            match brep.surface(brep.face(f).surface).analytic() {
                Some(_) => analytic += 1,
                None => patch += 1,
            }
        }
        println!("Cooke solid {k} {name:?}: {analytic} analytic faces, {patch} B-spline faces");
    }
    let points = map_points(stem);
    let matched = match_faces(&solids, &points).unwrap_or_else(|e| panic!("{e}"));
    for m in &matched {
        let brep = solids[m.solid].0;
        let analytic = brep.surface(brep.face(m.face).surface).analytic();
        println!(
            "Cooke {}: solid {} {:?} face {}, analytic {}",
            m.tag,
            m.solid,
            solids[m.solid].1,
            m.face.index(),
            analytic.is_some()
        );
        assert!(analytic.is_none(), "{}: an analytic surface", m.tag);
    }
}
