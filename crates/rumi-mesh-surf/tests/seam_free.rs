// oracle: reference cylinder-face areas of today's mesh, recorded (spike table of plan #2664, base cc6a3c00; the five NIST files that did not mesh there are recorded at 5f0dcc85, the head of #2786, a comment only); closed form 2 pi r h for the four of them that did not mesh at cc6a3c00; reference OCCT `cut_hole.mass.json` (ADR-0004); closed forms for the other full-turn faces (`non_cylinder_full_turn_areas_match`, `boss_meshes`); property `Check::SURFACE`
//! Plan #2664 M1 and M2 acceptance tests (O3 and O6): `seam_free_faces_mesh_watertight`, `a_hole_across_the_cut_is_meshed`
//! and `nist_cylinder_areas_match_closed_form` for cylinders, `non_cylinder_full_turn_areas_match` for every other
//! full-turn face, and `boss_meshes` (#2064). They run with no `--ignored`.
//!
//! Run them with `cargo test -p rumi-mesh-surf --test seam_free -- --nocapture`.

use std::path::PathBuf;

use rumi_brep::{Brep, FaceId, query};
use rumi_core::tolerance::{
    IMPORT_BOOLEAN, IMPORT_COOKE, IMPORT_HEAL, MESH_OCCT_REL, mesh_area_rel,
};
use rumi_core::units::{Length, Param};
use rumi_mesh_surf::{Params, mesh};
use rumi_nurbs::Analytic;
use rumi_validate::{BrepChecks, Check, Validate};
use serde::Deserialize;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

fn files(dir: PathBuf, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect();
    v.sort();
    v
}

/// The area of `tris`, a face's triangles of `m`.
fn area(m: &rumi_mesh::SurfaceMesh, tris: &[[usize; 3]]) -> f64 {
    tris.iter()
        .map(|tri| {
            let [a, b, c] = tri.map(|i| {
                let p = m.nodes[i];
                [p.x.value(), p.y.value(), p.z.value()]
            });
            let (u, w) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                u[1] * w[2] - u[2] * w[1],
                u[2] * w[0] - u[0] * w[2],
                u[0] * w[1] - u[1] * w[0],
            ];
            0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
        })
        .sum()
}

/// The cylinder faces of `solid` whose loops turn: two that go round in `u`, one each way. The seam-free band.
fn bands(b: &Brep, solid: rumi_brep::SolidId) -> Vec<FaceId> {
    b.solid(solid)
        .shells
        .iter()
        .flat_map(|&sh| b.shell(sh).faces.clone())
        .filter(|&f| {
            let face = b.face(f);
            matches!(
                b.surface(face.surface).analytic(),
                Some(Analytic::Cylinder { .. })
            ) && face
                .loops
                .iter()
                .filter(|&&l| query::turns(b, l).is_ok_and(|t| t[0] != 0))
                .count()
                == 2
        })
        .collect()
}

/// Each full-turn cylinder face's area on the default mesh of today's seam mesher, sorted, per file and solid
/// (rounded to 1e-6 mm^2), recorded by `cargo test` at `5f0dcc85` (a comment only). `nist_ctc_01`, `ftc_06`,
/// `ftc_07` and `ftc_10` did not mesh at the base `cc6a3c00`: `nist_cylinder_areas_match_closed_form` checks them
/// against closed form.
/// `boss` (M2) is not in it. `ring` (`fixtures/step/ring.step`, added 2026-12-09 for `rumi-parts`' ring comparison) was
/// recorded on its addition; its closed forms are 2 pi r l = 141.371669 and 188.495559 mm^2, which the recorded
/// areas undershoot by the chord's sag (1.6e-4 and 1.0e-4 of them).
const AREAS: &[(&str, usize, &[f64])] = &[
    ("ring", 0, &[141.348762, 188.476511]),
    ("Cooke Triplet Barrel Demo", 2, &[11.417064]),
    ("Cooke Triplet Barrel Demo", 3, &[68.939169]),
    (
        "Cooke Triplet Barrel Demo",
        4,
        &[
            95.275752,
            97.645492,
            120.403071,
            177.806837,
            341.634758,
            1459.285163,
        ],
    ),
    (
        "triplet",
        0,
        &[
            106.291189,
            162.632935,
            173.505766,
            209.020657,
            258.004391,
            412.182084,
            1950.750736,
        ],
    ),
    ("triplet", 1, &[107.198253]),
    ("triplet", 2, &[74.830724]),
    ("triplet", 3, &[95.427824]),
    (
        "nist_ctc_01_asme1_rd",
        0,
        &[
            2827.147665,
            2827.147665,
            3926.593979,
            3926.593979,
            3926.593979,
            3926.593979,
            10994.463140,
            10994.463140,
            10994.463140,
            10994.463140,
        ],
    ),
    (
        "nist_ctc_03_asme1_rc",
        0,
        &[
            28.800807, 28.800807, 28.800807, 28.800807, 66.643193, 66.643193, 66.643193, 66.643193,
            95.108193, 95.108193, 95.108193, 95.108193, 163.242755, 228.299317, 304.399090,
        ],
    ),
    (
        "nist_ftc_06_asme1_rd",
        0,
        &[
            253.251348,
            253.251348,
            253.251348,
            253.251348,
            253.251348,
            253.251348,
            630.595856,
            630.595856,
            630.595856,
            630.595856,
            633.210340,
            633.210340,
            633.210340,
            633.210340,
            676.054473,
            676.054473,
            676.054473,
            676.054473,
            783.496358,
            783.496358,
            926.231001,
            926.231001,
            1173.657897,
            1173.657897,
            1203.308651,
            1203.308651,
            3405.143730,
            3405.144189,
            3405.144713,
            3405.144809,
        ],
    ),
    (
        "nist_ftc_07_asme1_rd",
        0,
        &[
            131.296653, 131.296653, 131.296653, 131.296653, 151.950809, 151.950809, 151.950809,
            151.950809, 151.950809, 151.950809, 151.950809, 151.950809, 256.189064, 256.189064,
            256.189064, 256.189064, 265.913915, 265.913915, 265.913915, 265.913915, 450.864593,
            450.864593, 450.864593, 450.864593, 664.548243, 664.548243, 664.548243,
        ],
    ),
    (
        "nist_ftc_10_asme1_rb",
        0,
        &[
            20.499248,
            20.499248,
            20.499248,
            20.499248,
            20.499248,
            20.499248,
            20.499248,
            20.499248,
            62.806460,
            62.806460,
            62.806460,
            62.806460,
            92.552361,
            92.552361,
            92.552361,
            92.552361,
            92.552361,
            92.552361,
            104.934308,
            104.935660,
            104.937238,
            113.051628,
            113.051628,
            113.051628,
            113.051628,
            115.920370,
            115.920646,
            115.921265,
            314.032299,
            314.032299,
            314.032299,
            314.032299,
            314.032299,
            314.032299,
            314.032299,
            314.032299,
            444.370229,
            573.858392,
            1198.901519,
            1198.905558,
            1198.910766,
            1198.914891,
        ],
    ),
    ("nist_ftc_11_asme1_rb", 0, &[150.781209, 296.860111]),
];

/// O3 (cylinders): in every file, each solid meshes at default `Params` with `Check::SURFACE` passing, and its
/// full-turn cylinder faces' areas equal the recorded ones within `MESH_OCCT_REL` (the chord bound), pair by pair
/// in order. `nist_ctc_05_asme1_rd` is read with `read_healed` (#2786). The table's faces are found, so the test
/// cannot pass by reading a seam and finding none.
///
/// oracle: reference areas recorded at the base; property `Check::SURFACE`
#[test]
fn seam_free_faces_mesh_watertight() {
    let rel = MESH_OCCT_REL.ratio().value();
    let mut found = 0;
    let mut paths = files(fixtures(), "step");
    paths.extend(files(fixtures().join("nist"), "stp"));
    for path in paths {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if stem == "boss" {
            continue; // M2's `boss_meshes` (#2064)
        }
        if stem == "cut_hole" {
            continue; // O6: a_hole_across_the_cut_is_meshed
        }
        if stem == "rational" {
            continue; // #2831, fails on main
        }
        let bytes = std::fs::read(&path).unwrap();
        let model = if stem == "nist_ctc_05_asme1_rd" {
            rumi_step::read_healed(&bytes, IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks).map(|h| h.model)
        } else {
            let import = if stem.starts_with("Cooke") {
                IMPORT_COOKE
            } else {
                IMPORT_BOOLEAN
            };
            rumi_step::read(&bytes, import, BrepChecks)
        }
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
        for (k, s) in model.solids.iter().enumerate() {
            let b = &s.brep;
            let solid = b.solid_ids().next().unwrap();
            let meshed = mesh(b, solid, &Params::default());
            if stem == "beyond_far" {
                assert!(
                    matches!(&meshed, Err(rumi_core::Error::Failed { what, .. }) if *what == "mesh-surf gap"),
                    "{stem} {k}: {meshed:?}"
                );
                continue;
            }
            let m = meshed.unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
            let report = m.validate();
            assert!(report.is_pass(), "{stem} {k}: {report}");
            assert_eq!(report.ran(), Check::SURFACE, "{stem} {k}");
            let mut got: Vec<f64> = bands(b, solid)
                .into_iter()
                .map(|f| {
                    let tag = b
                        .face(f)
                        .tag
                        .clone()
                        .unwrap_or_else(|| format!("brep:{}", f.index()));
                    area(&m, m.boundary.get(&tag).map_or(&[][..], Vec::as_slice))
                })
                .collect();
            got.sort_by(f64::total_cmp);
            let want: &[f64] = AREAS
                .iter()
                .find(|(n, i, _)| *n == stem && *i == k)
                .map_or(&[], |r| r.2);
            assert_eq!(
                got.len(),
                want.len(),
                "{stem} {k}: full-turn cylinder faces {got:?}"
            );
            for (g, w) in got.iter().zip(want) {
                assert!(
                    (g - w).abs() <= rel * w.max(1.0),
                    "{stem} {k}: area {g} vs recorded {w}"
                );
            }
            found += got.len();
            println!(
                "{stem} / solid {k}: {} full-turn cylinder faces, areas {got:?}",
                got.len()
            );
        }
    }
    let recorded: usize = AREAS.iter().map(|r| r.2.len()).sum();
    assert_eq!(found, recorded);
}

/// `<stem>.mass.json`, recorded by `step_import`: one entry per OCCT volume.
#[derive(Debug, Deserialize)]
struct MassRecord {
    volumes: Vec<MassVolume>,
}

#[derive(Debug, Deserialize)]
struct MassVolume {
    volume: f64,
}

/// O6: `cut_hole.step` holds a cylinder with a radial hole over the file's seam angle and the same hole clear of
/// it. Both read, both mesh with `Check::SURFACE` passing, and each solid's mesh volume is within `MESH_OCCT_REL`
/// of one of OCCT's, so the mesher moved its cut off the hole.
///
/// oracle: reference OCCT (`cut_hole.mass.json`); property `Check::SURFACE`
#[test]
fn a_hole_across_the_cut_is_meshed() {
    let rel = MESH_OCCT_REL.ratio().value();
    let dir = fixtures();
    let bytes = std::fs::read(dir.join("cut_hole.step")).unwrap();
    let model =
        rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    let text = std::fs::read_to_string(dir.join("cut_hole.mass.json")).unwrap();
    let record: MassRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(
        model.solids.len(),
        2,
        "the hole over the seam and the hole clear of it"
    );
    assert_eq!(model.solids.len(), record.volumes.len());
    let mut free: Vec<f64> = record.volumes.iter().map(|v| v.volume).collect();
    for (k, s) in model.solids.iter().enumerate() {
        let b = &s.brep;
        let solid = b.solid_ids().next().unwrap();
        let m = mesh(b, solid, &Params::default()).unwrap_or_else(|e| panic!("{k}: {e}"));
        let report = m.validate();
        assert!(report.is_pass(), "{k}: {report}");
        assert_eq!(report.ran(), Check::SURFACE, "{k}");
        let volume: f64 = m
            .boundary
            .values()
            .flatten()
            .map(|tri| {
                let [a, b, c] = tri.map(|i| {
                    let p = m.nodes[i];
                    [p.x.value(), p.y.value(), p.z.value()]
                });
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum();
        let Some(at) = free
            .iter()
            .position(|w| (volume - w).abs() <= rel * w.abs().max(1.0))
        else {
            panic!("solid {k}: volume {volume} matches none of {free:?}");
        };
        println!("cut_hole / solid {k}: volume {volume} OCCT {}", free[at]);
        free.remove(at);
    }
}

/// O3's oracle for a file that did not mesh at `cc6a3c00`: each full-turn cylinder face of `nist_ctc_01`,
/// `nist_ftc_06`, `nist_ftc_07` and `nist_ftc_10` meshes to an area within `MESH_OCCT_REL` (the chord bound) of
/// closed form, `2 pi r h`, `h` the axial distance between its two rims. A face with another loop (a hole of a
/// non-circular boundary: a circle on a cylinder wall is a rim) or a rim that is not a circle square to the axis
/// has no closed form this test states: it is skipped with its reason, printed, and counted.
///
/// oracle: closed form 2 pi r h (O3)
#[test]
fn nist_cylinder_areas_match_closed_form() {
    let rel = MESH_OCCT_REL.ratio().value();
    let square = IMPORT_BOOLEAN.length().value();
    for stem in [
        "nist_ctc_01_asme1_rd",
        "nist_ftc_06_asme1_rd",
        "nist_ftc_07_asme1_rd",
        "nist_ftc_10_asme1_rb",
    ] {
        let bytes = std::fs::read(fixtures().join("nist").join(format!("{stem}.stp"))).unwrap();
        let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("{stem}: {e}"));
        let (mut checked, mut skipped) = (0, 0);
        for (k, s) in model.solids.iter().enumerate() {
            let b = &s.brep;
            let solid = b.solid_ids().next().unwrap();
            let m =
                mesh(b, solid, &Params::default()).unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
            for f in bands(b, solid) {
                let face = b.face(f);
                let Some(Analytic::Cylinder { frame, radius }) = b.surface(face.surface).analytic()
                else {
                    unreachable!("bands are cylinders")
                };
                let z = [
                    frame.z_axis.x.value(),
                    frame.z_axis.y.value(),
                    frame.z_axis.z.value(),
                ];
                let o = [
                    frame.origin.x.value(),
                    frame.origin.y.value(),
                    frame.origin.z.value(),
                ];
                // The axial height of each of the face's turning loops, `Err` with the reason when its
                // curves do not all lie at one height.
                let mut rims = Vec::new();
                let mut reason = None;
                for &l in &face.loops {
                    if query::turns(b, l).is_ok_and(|t| t[0] == 0) {
                        reason = Some("a hole of a non-circular boundary");
                        continue;
                    }
                    let mut heights = Vec::new();
                    for &t in &b.loop_(l).trims {
                        let e = b.edge(b.trim(t).edge.unwrap());
                        let (a, c) = (e.domain.0.value(), e.domain.1.value());
                        for i in 0..=8 {
                            let u = a + (c - a) * f64::from(i) / 8.0;
                            let p = b.curve3d(e.curve).evaluate(Param::new(u)).unwrap();
                            heights.push(
                                (p.x.value() - o[0]) * z[0]
                                    + (p.y.value() - o[1]) * z[1]
                                    + (p.z.value() - o[2]) * z[2],
                            );
                        }
                    }
                    let lo = heights.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    if hi - lo > square {
                        reason = Some("a rim not square to the axis");
                    }
                    rims.push(lo);
                }
                let tag = face
                    .tag
                    .clone()
                    .unwrap_or_else(|| format!("brep:{}", f.index()));
                if let Some(why) = reason {
                    println!("{stem} / solid {k} / {tag}: skipped, {why}");
                    skipped += 1;
                    continue;
                }
                assert_eq!(rims.len(), 2, "{stem} {k} {tag}");
                let want = std::f64::consts::TAU * radius.value() * (rims[0] - rims[1]).abs();
                let got = area(&m, m.boundary.get(&tag).map_or(&[][..], Vec::as_slice));
                assert!(
                    (got - want).abs() <= rel * want,
                    "{stem} {k} {tag}: area {got} vs closed form {want}"
                );
                checked += 1;
            }
        }
        println!("{stem}: {checked} checked against closed form, {skipped} skipped");
        assert!(checked > 0, "{stem}: no face was checked");
    }
}

/// #2064: `boss.step` meshes at default `Params` with `Check::SURFACE` passing, and its three full-turn faces
/// have the closed-form areas of `boss.py` (R = 5 boss of 10 mm over a 5 mm plate, 1 mm fillets), within
/// `MESH_OCCT_REL` (the chord bound). The file names no face's figure, so each is matched by kind and dimensions
/// of the face's own surface: the cylinder of radius 5, `80 pi` (`2 pi 5 8`); the torus of major radius 4 (the
/// convex fillet), `4 pi^2 + 2 pi`; the torus of major radius 6 (the concave one), `6 pi^2 - 2 pi`. It meshed at
/// `5f0dcc85` already, so this one cannot be red before M2.
///
/// oracle: closed form (O3, AF's table); property `Check::SURFACE`
#[test]
fn boss_meshes() {
    use std::f64::consts::PI;
    let rel = MESH_OCCT_REL.ratio().value();
    let tol = IMPORT_BOOLEAN.length().value();
    let bytes = std::fs::read(fixtures().join("boss.step")).unwrap();
    let model =
        rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    assert!(!model.solids.is_empty());
    let mut checked = 0;
    for (k, s) in model.solids.iter().enumerate() {
        let b = &s.brep;
        let solid = b.solid_ids().next().unwrap();
        let m = mesh(b, solid, &Params::default()).unwrap_or_else(|e| panic!("{k}: {e}"));
        let report = m.validate();
        assert!(report.is_pass(), "{k}: {report}");
        assert_eq!(report.ran(), Check::SURFACE, "{k}");
        for &sh in &b.solid(solid).shells {
            for &f in &b.shell(sh).faces {
                let face = b.face(f);
                let want = match b.surface(face.surface).analytic() {
                    Some(Analytic::Cylinder { radius, .. })
                        if (radius.value() - 5.0).abs() < tol =>
                    {
                        80.0 * PI
                    }
                    Some(Analytic::Torus { major, .. }) if (major.value() - 4.0).abs() < tol => {
                        4.0 * PI * PI + 2.0 * PI
                    }
                    Some(Analytic::Torus { major, .. }) if (major.value() - 6.0).abs() < tol => {
                        6.0 * PI * PI - 2.0 * PI
                    }
                    _ => continue,
                };
                let tag = face
                    .tag
                    .clone()
                    .unwrap_or_else(|| format!("brep:{}", f.index()));
                let got = area(&m, m.boundary.get(&tag).map_or(&[][..], Vec::as_slice));
                assert!(
                    (got - want).abs() <= rel * want,
                    "{tag}: area {got} vs closed form {want}"
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 3, "the cylinder and the two fillets");
}

/// The closed-form area and the radius `mesh_area_rel` takes, of a non-cylinder full-turn face `f`: a band between
/// its two rims, each a circle square to the surface's axis, found as the (radial distance, axial height) of the
/// rim's curve samples. `Err` with the reason when a rim is not such a circle.
///
/// - Cone: the frustum between the rims, `pi (r1 + r2) s`, `s` the slant between them (an apex cone's apex rim has
///   `r = 0`). The radius is the smaller rim radius: the bound grows as the radius falls, so it is the
///   conservative one, and it is 0 (the capped bound) for an apex cone.
/// - Sphere: Archimedes' zone, `2 pi R |h1 - h2|`, heights from the centre. The radius is the smaller of `R` and
///   the smallest rim radius above 0, as the cone's: a small cap's deficit is its rim polygon's, on a circle of
///   radius `R cos lat0` (`11-quirks.md`), not the facet tilt at `R`.
/// - Torus: `2 pi r (R (v2 - v1) + r (sin v2 - sin v1))` over the tube-angle arc between the rims, `v = atan2(h,
///   rho - R)`, the arc shorter than a half turn (a fillet's). The radius is the minor radius `r`, the smaller
///   principal radius (every torus here has `R >= r`).
fn closed_form(b: &Brep, f: FaceId) -> Result<(f64, Length), String> {
    use std::f64::consts::{PI, TAU};
    let face = b.face(f);
    let a = b.surface(face.surface).analytic().unwrap();
    let (Analytic::Cone { frame, .. }
    | Analytic::Sphere { frame, .. }
    | Analytic::Torus { frame, .. }) = a
    else {
        unreachable!("not a cylinder, plane or free-form")
    };
    let v3 = |p: rumi_core::units::Point3| [p.x.value(), p.y.value(), p.z.value()];
    let (o, z) = (
        v3(frame.origin),
        [
            frame.z_axis.x.value(),
            frame.z_axis.y.value(),
            frame.z_axis.z.value(),
        ],
    );
    let square = IMPORT_BOOLEAN.length().value();
    let mut rims = Vec::new();
    for &l in &face.loops {
        let mut rh = Vec::new();
        for &t in &b.loop_(l).trims {
            let trim = b.trim(t);
            let mut points = Vec::new();
            if let Some(e) = trim.edge {
                let e = b.edge(e);
                let (lo, hi) = (e.domain.0.value(), e.domain.1.value());
                for i in 0..=8 {
                    let u = lo + (hi - lo) * f64::from(i) / 8.0;
                    points.push(v3(b.curve3d(e.curve).evaluate(Param::new(u)).unwrap()));
                }
            } else {
                // A degenerate trim (an apex): the surface at the pcurve's start.
                let q = b.curve2d(trim.curve).evaluate(trim.domain.0).unwrap();
                points.push(v3(b
                    .surface(face.surface)
                    .evaluate(Param::new(q.x.value()), Param::new(q.y.value()))
                    .unwrap()));
            }
            for p in points {
                let d = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
                let h = d[0] * z[0] + d[1] * z[1] + d[2] * z[2];
                let rho2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - h * h;
                rh.push((rho2.max(0.0).sqrt(), h));
            }
        }
        let spread = |k: fn(&(f64, f64)) -> f64| {
            let lo = rh.iter().map(k).fold(f64::INFINITY, f64::min);
            let hi = rh.iter().map(k).fold(f64::NEG_INFINITY, f64::max);
            hi - lo
        };
        if spread(|x| x.0) > square || spread(|x| x.1) > square {
            return Err("a rim that is not a circle square to the axis".into());
        }
        rims.push(rh[0]);
    }
    assert_eq!(rims.len(), 2);
    let ((r1, h1), (r2, h2)) = (rims[0], rims[1]);
    Ok(match a {
        Analytic::Cone { .. } => (
            PI * (r1 + r2) * (r1 - r2).hypot(h1 - h2),
            Length::new(r1.min(r2)),
        ),
        Analytic::Sphere { radius, .. } => {
            let rim = [r1, r2]
                .into_iter()
                .filter(|&r| r > 0.0)
                .fold(radius.value(), f64::min);
            (TAU * radius.value() * (h1 - h2).abs(), Length::new(rim))
        }
        Analytic::Torus { major, minor, .. } => {
            let (big, r) = (major.value(), minor.value());
            let (v1, v2) = (h1.atan2(r1 - big), (h2).atan2(r2 - big));
            let mut dv = (v2 - v1).rem_euclid(TAU);
            if dv > PI {
                dv -= TAU;
            }
            (
                TAU * r * (big * dv + r * ((v1 + dv).sin() - v1.sin())).abs(),
                *minor,
            )
        }
        _ => unreachable!(),
    })
}

/// O3 (every other full-turn face, CR #2935): each non-cylinder face of the committed fixtures whose two loops
/// turn (cone bands and apex cones, sphere caps and zones, the whole sphere, tori) meshes at the default chord to an
/// area within `max(MESH_OCCT_REL, mesh_area_rel(R))` of its closed form, `R` the face's radius as `closed_form`
/// takes it (CR #2952: a small face's chord bound exceeds `MESH_OCCT_REL`, whose derivation assumes R >= 10 mm).
/// Faces are found, counted, and a face with a rim that is not a circle square to the axis is skipped with its
/// reason, printed.
///
/// oracle: closed form (O3)
#[test]
fn non_cylinder_full_turn_areas_match() {
    let mut paths = files(fixtures(), "step");
    paths.extend(files(fixtures().join("nist"), "stp"));
    let (mut checked, mut skipped) = (0, 0);
    for path in paths {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if ["beyond_far", "cut_hole", "rational"].contains(&stem.as_str()) {
            continue; // as `seam_free_faces_mesh_watertight`
        }
        let bytes = std::fs::read(&path).unwrap();
        let model = if stem == "nist_ctc_05_asme1_rd" {
            rumi_step::read_healed(&bytes, IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks).map(|h| h.model)
        } else {
            let import = if stem.starts_with("Cooke") {
                IMPORT_COOKE
            } else {
                IMPORT_BOOLEAN
            };
            rumi_step::read(&bytes, import, BrepChecks)
        }
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
        for (k, s) in model.solids.iter().enumerate() {
            let b = &s.brep;
            let solid = b.solid_ids().next().unwrap();
            let faces: Vec<FaceId> = b
                .solid(solid)
                .shells
                .iter()
                .flat_map(|&sh| b.shell(sh).faces.clone())
                .filter(|&f| {
                    let face = b.face(f);
                    matches!(
                        b.surface(face.surface).analytic(),
                        Some(
                            Analytic::Cone { .. }
                                | Analytic::Sphere { .. }
                                | Analytic::Torus { .. }
                        )
                    ) && face
                        .loops
                        .iter()
                        .filter(|&&l| query::turns(b, l).is_ok_and(|t| t[0] != 0))
                        .count()
                        == 2
                })
                .collect();
            if faces.is_empty() {
                continue;
            }
            let m =
                mesh(b, solid, &Params::default()).unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
            for f in faces {
                let tag = b
                    .face(f)
                    .tag
                    .clone()
                    .unwrap_or_else(|| format!("brep:{}", f.index()));
                let (want, radius) = match closed_form(b, f) {
                    Ok(x) => x,
                    Err(why) => {
                        println!("{stem} / solid {k} / {tag}: skipped, {why}");
                        skipped += 1;
                        continue;
                    }
                };
                let rel = MESH_OCCT_REL
                    .ratio()
                    .value()
                    .max(mesh_area_rel(radius).ratio().value());
                let got = area(&m, m.boundary.get(&tag).map_or(&[][..], Vec::as_slice));
                assert!(
                    (got - want).abs() <= rel * want,
                    "{stem} {k} {tag}: area {got} vs closed form {want} (R {radius:?}, bound {rel})"
                );
                checked += 1;
            }
        }
    }
    println!("{checked} checked against closed form, {skipped} skipped");
    assert_eq!((checked, skipped), (43, 0));
}
