// oracle: closed-form the plane's and the cylinder's inversion of an edge point (agent_docs/specs/E3-06-step-reader.md, "Pcurves"); reference OCCT `.mass.json` residuals measured at base head 746581c; fixture plan #1994's seed.py (the surface swap)
//! Plan #2278 M1 acceptance tests (O1 to O4) for planes and cylinders: a trim on an analytic face carries no fitted
//! curve, each loop closes by whole turns, no solid's mass residual rises, and the surface swap is still caught.
//!
//! The cone, torus and sphere are M2's (`every_analytic_trim_carries_no_fitted_curve`, `pole_trims_stay_on_known_rows`).

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::path::PathBuf;

use rumi_brep::{Brep, FaceId, Trim, TrimKind};
use rumi_core::tolerance::{
    COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE, KNOT_ROUND_OFF, MASS_OCCT_REL,
};
use rumi_nurbs::{Analytic, Frame};
use rumi_step::Error;
use rumi_validate::{BrepChecks, Validate};

mod common;
use common::{MassRecord, mass_of};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

/// The files of `dir` with extension `ext`, sorted.
fn files(dir: PathBuf, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect();
    v.sort();
    v
}

/// `fixtures/step/*.step` (not `defects/`) and the committed NIST tier `fixtures/step/nist/*.stp`.
fn all_files() -> Vec<PathBuf> {
    let mut v = files(fixtures(), "step");
    v.extend(files(fixtures().join("nist"), "stp"));
    v
}

/// Every file read as `fixtures.rs` reads it: the Cooke at `IMPORT_COOKE`, the rest at `IMPORT_BOOLEAN`.
fn read_file(path: &std::path::Path) -> (String, rumi_step::StepModel) {
    let stem = path.file_stem().unwrap().to_string_lossy().to_string();
    let import = if stem.starts_with("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    let bytes = std::fs::read(path).unwrap();
    let model =
        rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"));
    (stem, model)
}

fn faces(b: &Brep) -> Vec<FaceId> {
    b.solid_ids()
        .flat_map(|s| b.solid(s).shells.clone())
        .flat_map(|sh| b.shell(sh).faces.clone())
        .collect()
}

type V = [f64; 3];

fn arr(p: rumi_core::units::Point3) -> V {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The frame's origin and orthonormal axes `x, y = z cross x, z`.
fn axes(f: &Frame) -> (V, [V; 3]) {
    let v = |w: rumi_core::units::Vector3| [w.x.value(), w.y.value(), w.z.value()];
    let (x, z) = (v(f.x_axis), v(f.z_axis));
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    (arr(f.origin), [x, y, z])
}

/// The edge point of `trim` at the fraction `s` of the trim (the edge's `PcurveOnEdge` map, spec E1-06), in the
/// frame `frame`: `(x, y, z)` of `edge(t(s)) - origin`.
fn local(b: &Brep, trim: &Trim, frame: &Frame, s: f64) -> V {
    let edge = b.edge(trim.edge.expect("a non-singular trim has an edge"));
    let (lo, hi) = (edge.domain.0.value(), edge.domain.1.value());
    let t = if trim.reversed {
        hi - s * (hi - lo)
    } else {
        lo + s * (hi - lo)
    };
    let p = arr(b
        .curve3d(edge.curve)
        .evaluate(rumi_core::units::Param::new(t))
        .unwrap());
    let (o, [x, y, z]) = axes(frame);
    let d = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
    [dot(d, x), dot(d, y), dot(d, z)]
}

/// The pcurve of `trim` at the fraction `s` of its domain.
fn at(b: &Brep, trim: &Trim, s: f64) -> (f64, f64) {
    let (d0, d1) = (trim.domain.0.value(), trim.domain.1.value());
    let p = b
        .curve2d(trim.curve)
        .evaluate(rumi_core::units::Param::new(d0 + s * (d1 - d0)))
        .unwrap();
    (p.x.value(), p.y.value())
}

/// O1 (plane, cylinder): every trim on a plane is a NURBS of its edge's degree and knots whose `(u, v)` is the
/// plane's affine inversion of the edge, and every trim on a cylinder is the lifted kind whose `(u, v)` is
/// `(atan2(y, x), z)` of the edge point plus a whole number of turns, the count changing only where the raw angle
/// crosses the cut, at 65 fractions `s = k/64`; each `Brep` passes the full check.
///
/// oracle: closed-form the plane's `(x, y)` and the cylinder's `(atan2(y, x), z)` of the edge point in the surface's
/// frame; spec E3-06 "Pcurves" as amended
#[test]
fn plane_and_cylinder_trims_carry_no_fitted_curve() {
    let round_off = KNOT_ROUND_OFF.param().value();
    let (mut plane_trims, mut cylinder_trims) = (0, 0);
    for path in all_files() {
        let (stem, model) = read_file(&path);
        for s in &model.solids {
            let b = &s.brep;
            let report = b.validate();
            assert!(report.is_pass(), "{stem}: {report}");
            for f in faces(b) {
                let face = b.face(f);
                let analytic = b.surface(face.surface).analytic();
                for &l in &face.loops {
                    for &t in &b.loop_(l).trims {
                        let trim = b.trim(t);
                        if trim.kind == TrimKind::Singular {
                            continue;
                        }
                        let pcurve = b.curve2d(trim.curve);
                        match analytic {
                            Some(Analytic::Plane { frame }) => {
                                plane_trims += 1;
                                let edge = b.edge(trim.edge.unwrap());
                                let curve = b.curve3d(edge.curve);
                                assert!(
                                    pcurve.lifted().is_none(),
                                    "{stem}: a plane trim is not lifted"
                                );
                                assert_eq!(
                                    pcurve.degree(),
                                    curve.degree(),
                                    "{stem}: plane trim degree"
                                );
                                let norm = |spans: Vec<rumi_core::units::Param>| {
                                    let (a, z) = (spans[0].value(), spans.last().unwrap().value());
                                    spans
                                        .iter()
                                        .map(|k| (k.value() - a) / (z - a))
                                        .collect::<Vec<f64>>()
                                };
                                // A line and a B-spline edge keep the edge's knots; a circle's image is
                                // `circle_arc_2d`, which cuts the same arc into finer pieces, so its knots refine
                                // the edge's and the two parametrisations agree at the edge's own knots.
                                let (ks, ke) = (norm(pcurve.spans()), norm(curve.spans()));
                                assert!(
                                    ke.iter()
                                        .all(|e| ks.iter().any(|a| (a - e).abs() <= round_off)),
                                    "{stem}: plane trim knots do not contain the edge's"
                                );
                                let samples: Vec<f64> = if ks.len() == ke.len() {
                                    (0..=64).map(|k| f64::from(k) / 64.0).collect()
                                } else {
                                    ke.clone()
                                };
                                for f in samples {
                                    let sf = if trim.reversed { 1.0 - f } else { f };
                                    let [x, y, _] = local(b, trim, frame, sf);
                                    let (u, v) = at(b, trim, sf);
                                    assert!(
                                        (u - x).abs() <= round_off * x.abs().max(1.0)
                                            && (v - y).abs() <= round_off * y.abs().max(1.0),
                                        "{stem}: plane trim at s = {sf}: ({u}, {v}) vs ({x}, {y})"
                                    );
                                }
                            }
                            Some(Analytic::Cylinder { frame, .. }) => {
                                cylinder_trims += 1;
                                assert!(
                                    pcurve.lifted().is_some(),
                                    "{stem}: a cylinder trim is a fitted curve, not the lifted kind"
                                );
                                let mut previous: Option<(f64, i64)> = None;
                                for k in 0..=64 {
                                    let sf = f64::from(k) / 64.0;
                                    let [x, y, z] = local(b, trim, frame, sf);
                                    let raw = y.atan2(x);
                                    let (u, v) = at(b, trim, sf);
                                    assert!(
                                        (v - z).abs() <= round_off * z.abs().max(1.0),
                                        "{stem}: cylinder trim v at s = {k}/64: {v} vs {z}"
                                    );
                                    let turns = ((u - raw) / TAU).round();
                                    assert!(
                                        (u - raw - turns * TAU).abs()
                                            <= round_off * u.abs().max(1.0),
                                        "{stem}: cylinder trim u at s = {k}/64 is {u}, the raw angle {raw} plus no whole turns"
                                    );
                                    if let Some((before, count)) = previous {
                                        assert!(
                                            count == turns as i64 || (raw - before).abs() > PI,
                                            "{stem}: the turn count changed from {count} to {turns} off the cut at s = {k}/64"
                                        );
                                    }
                                    previous = Some((raw, turns as i64));
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    println!("plane trims {plane_trims}, cylinder trims {cylinder_trims}");
    assert!(plane_trims > 0 && cylinder_trims > 0);
}

/// O2 (cylinder): each of a face's file loops, the chain of a built loop between its seam trims (a loop with no
/// seam trim is one chain), turns -1, 0 or +1 times round the axis, within the sum of its trims' `ParamTol`; every
/// non-singular trim is lifted; each built loop closes in `(u, v)` (the full check's `LoopClosure`).
///
/// oracle: reference plan #1994 (AD) Verdict, every loop of 34 files closed to -1, 0 or +1 turns (#1997's comment);
/// property a closed loop's net change of `u` is a whole number of periods
#[test]
fn every_loop_closes_by_whole_turns() {
    let mut turns_seen: BTreeMap<i64, usize> = BTreeMap::new();
    for path in all_files() {
        let (stem, model) = read_file(&path);
        for s in &model.solids {
            let b = &s.brep;
            let report = b.validate();
            assert!(report.is_pass(), "{stem}: {report}");
            for f in faces(b) {
                let face = b.face(f);
                if !matches!(
                    b.surface(face.surface).analytic(),
                    Some(Analytic::Cylinder { .. })
                ) {
                    continue;
                }
                for &l in &face.loops {
                    let trims = &b.loop_(l).trims;
                    assert!(
                        trims.iter().all(|&t| b.trim(t).kind == TrimKind::Singular
                            || b.curve2d(b.trim(t).curve).lifted().is_some()),
                        "{stem}: a cylinder loop has a fitted trim"
                    );
                    // The chains between seam trims, round the loop from the first seam trim.
                    let first = trims.iter().position(|&t| b.trim(t).kind == TrimKind::Seam);
                    let n = trims.len();
                    let order: Vec<_> = (0..n)
                        .map(|i| trims[(first.unwrap_or(0) + i) % n])
                        .collect();
                    let mut chains: Vec<Vec<_>> = vec![Vec::new()];
                    for &t in &order {
                        if b.trim(t).kind == TrimKind::Seam {
                            chains.push(Vec::new());
                        } else {
                            chains.last_mut().unwrap().push(t);
                        }
                    }
                    for chain in chains.iter().filter(|c| !c.is_empty()) {
                        let (mut du, mut slack) = (0.0, 0.0);
                        for &t in chain {
                            let trim = b.trim(t);
                            du += at(b, trim, 1.0).0 - at(b, trim, 0.0).0;
                            slack += trim.tolerance[0].param().value();
                        }
                        let turns = (du / TAU).round();
                        assert!(
                            (du - turns * TAU).abs() <= slack.max(KNOT_ROUND_OFF.param().value()),
                            "{stem}: a loop on face {f:?} winds {} turns, not a whole number",
                            du / TAU
                        );
                        assert!(
                            turns.abs() <= 1.0,
                            "{stem}: a loop on face {f:?} winds {turns} turns"
                        );
                        *turns_seen.entry(turns as i64).or_default() += 1;
                    }
                }
            }
        }
    }
    println!("file loops by turns round the axis: {turns_seen:?}");
}

/// `got` against `raw` plus a whole number of periods within `KNOT_ROUND_OFF`, the count changing between two
/// samples only where `raw` crossed the cut.
fn check_turns(what: &str, k: u32, raw: f64, got: f64, previous: &mut Option<(f64, i64)>) {
    let round_off = KNOT_ROUND_OFF.param().value();
    let turns = ((got - raw) / TAU).round();
    assert!(
        (got - raw - turns * TAU).abs() <= round_off * got.abs().max(1.0),
        "{what} at s = {k}/64 is {got}, the raw value {raw} plus no whole turns"
    );
    if let Some((before, count)) = *previous {
        assert!(
            count == turns as i64 || (raw - before).abs() > PI,
            "{what}: the turn count changed from {count} to {turns} off the cut at s = {k}/64"
        );
    }
    *previous = Some((raw, turns as i64));
}

/// O1 (cone, torus, sphere): every non-singular trim on one of the three is the lifted kind whose `(u, v)` is the
/// closed-form inversion of the edge point in the surface's frame plus a whole number of periods in each closed
/// direction (the cone's and the sphere's `u`, the torus's `u` and `v`), at 65 fractions `s = k/64`. A point on the
/// axis has no `u`: the sample is skipped for `u` there (a meridian's angle is its own, from its interior).
///
/// oracle: closed-form the cone's `(atan2(y, x), ((rho - R) tan a + z) / (1 + tan^2 a))`, the foot on the generator (ADR-0047, #2498), the sphere's `(atan2(y, x), atan2(z, rho))` and the torus's
/// `(atan2(y, x), atan2(z, rho - R))` of the edge point in the surface's frame; spec E3-06 "Pcurves" as amended
#[test]
fn every_analytic_trim_carries_no_fitted_curve() {
    let round_off = KNOT_ROUND_OFF.param().value();
    let (mut cone, mut torus, mut sphere) = (0, 0, 0);
    for path in all_files() {
        let (stem, model) = read_file(&path);
        for s in &model.solids {
            let b = &s.brep;
            let report = b.validate();
            assert!(report.is_pass(), "{stem}: {report}");
            for f in faces(b) {
                let face = b.face(f);
                let analytic = b.surface(face.surface).analytic();
                for &l in &face.loops {
                    for &t in &b.loop_(l).trims {
                        let trim = b.trim(t);
                        if trim.kind == TrimKind::Singular {
                            continue;
                        }
                        let (frame, count) = match analytic {
                            Some(Analytic::Cone { frame, .. }) => (frame, &mut cone),
                            Some(Analytic::Torus { frame, .. }) => (frame, &mut torus),
                            Some(Analytic::Sphere { frame, .. }) => (frame, &mut sphere),
                            _ => continue,
                        };
                        *count += 1;
                        assert!(
                            b.curve2d(trim.curve).lifted().is_some(),
                            "{stem}: a trim on face {f:?} is a fitted curve, not the lifted kind"
                        );
                        let (mut pu, mut pv) = (None, None);
                        for k in 0..=64 {
                            let sf = f64::from(k) / 64.0;
                            let [x, y, z] = local(b, trim, frame, sf);
                            let rho = x.hypot(y);
                            let (u, v) = at(b, trim, sf);
                            let what = format!("{stem}: face {f:?}");
                            if rho > round_off * rho.max(z.abs()).max(1.0) {
                                check_turns(&format!("{what} u"), k, y.atan2(x), u, &mut pu);
                            } else {
                                pu = None;
                            }
                            match analytic {
                                Some(Analytic::Cone {
                                    radius, half_angle, ..
                                }) => {
                                    // The foot of the edge point on the generator (ADR-0047, #2498).
                                    let t = half_angle.value().tan();
                                    let foot = ((rho - radius.value()) * t + z) / (1.0 + t * t);
                                    assert!(
                                        (v - foot).abs() <= round_off * z.abs().max(1.0),
                                        "{what}: cone v at s = {k}/64: {v} vs {foot}"
                                    );
                                }
                                Some(Analytic::Sphere { .. }) => assert!(
                                    (v - z.atan2(rho)).abs() <= round_off,
                                    "{what}: sphere v at s = {k}/64: {v} vs {}",
                                    z.atan2(rho)
                                ),
                                Some(Analytic::Torus { major, .. }) => check_turns(
                                    &format!("{what} v"),
                                    k,
                                    z.atan2(rho - major.value()),
                                    v,
                                    &mut pv,
                                ),
                                _ => unreachable!(),
                            }
                        }
                    }
                }
            }
        }
    }
    println!("cone trims {cone}, torus trims {torus}, sphere trims {sphere}");
    assert!(cone > 0 && torus > 0 && sphere > 0);
}

/// Whether both `ends` hold coordinate `axis` (0 for `u`, 1 for `v`) at one end of the surface's box, and the surface
/// maps that whole row to one point within `COINCIDENT` (five samples along it).
fn collapsed_row(surface: &rumi_nurbs::Surface, axis: usize, ends: [(f64, f64); 2]) -> bool {
    let round_off = KNOT_ROUND_OFF.param().value();
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (fixed, along) = if axis == 0 {
        ((u0, u1), (v0, v1))
    } else {
        ((v0, v1), (u0, u1))
    };
    let c = |e: (f64, f64)| if axis == 0 { e.0 } else { e.1 };
    let Some(row) = [fixed.0, fixed.1].into_iter().find(|r| {
        ends.iter()
            .all(|&e| (c(e) - r.value()).abs() <= round_off * r.value().abs().max(1.0))
    }) else {
        return false;
    };
    let at = |k: u32| {
        let t = rumi_core::units::Param::new(
            along.0.value() + f64::from(k) / 4.0 * (along.1.value() - along.0.value()),
        );
        let p = if axis == 0 {
            surface.evaluate(row, t)
        } else {
            surface.evaluate(t, row)
        };
        arr(p.unwrap())
    };
    let first = at(0);
    (1..=4).all(|k| {
        let q = at(k);
        let d = (0..3)
            .map(|i| (q[i] - first[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        d <= COINCIDENT.length().value()
    })
}

/// The `Singular` trims per file at plan #2278's base head `746581c`, measured by reading every file as
/// `read_file` does; a file not listed has none.
const BASE_SINGULAR: [(&str, usize); 10] = [
    ("apex", 1),
    ("nist_ctc_01_asme1_rd", 2),
    ("nist_ctc_05_asme1_rd", 20),
    ("nist_ftc_06_asme1_rd", 8),
    ("nist_ftc_07_asme1_rd", 8),
    ("nist_ftc_10_asme1_rb", 8),
    ("octant", 1),
    ("pole_row", 4),
    ("sphere", 2),
    ("triplet", 6),
];

/// O2 (poles): every `Singular` trim lies on a collapsed row of its surface (a box end that the surface maps to one
/// point, `collapsed_row`), and each file's count of them equals `BASE_SINGULAR`.
///
/// oracle: measurement the `Singular` trims per file at base head `746581c`; property a pole row maps to one point (evaluated on the surface, not read from `Surface::poles()`, which a patch sphere such as `octant`'s reports empty)
#[test]
fn pole_trims_stay_on_known_rows() {
    for path in all_files() {
        let (stem, model) = read_file(&path);
        let mut count = 0;
        for s in &model.solids {
            let b = &s.brep;
            for f in faces(b) {
                let face = b.face(f);
                let surface = b.surface(face.surface);
                for &l in &face.loops {
                    for &t in &b.loop_(l).trims {
                        let trim = b.trim(t);
                        if trim.kind != TrimKind::Singular {
                            continue;
                        }
                        count += 1;
                        let ends = [at(b, trim, 0.0), at(b, trim, 1.0)];
                        assert!(
                            (0..2).any(|axis| collapsed_row(surface, axis, ends)),
                            "{stem}: a singular trim on face {f:?} is on no collapsed row: {ends:?}"
                        );
                    }
                }
            }
        }
        let want = BASE_SINGULAR
            .iter()
            .find(|(n, _)| *n == stem)
            .map_or(0, |&(_, c)| c);
        assert_eq!(count, want, "{stem}: Singular trims");
    }
}

/// Each solid's residual against OCCT at plan #2278's base head `746581c`, rounded up to four digits: the largest
/// of area, volume and each centroid coordinate, `|got - want| / max(1, |want|)`, against the nearest volume of
/// the file's `.mass.json`. `<stem>#<k>` is the file's `k`th solid. `nist_ftc_07_asme1_rd#0`,
/// `Cooke Triplet Barrel Demo#3` and `nist_ftc_10_asme1_rb#0` alone were re-measured after the lift removed the old
/// fitted rim pcurves' fit error (ADR-0047): 1.6045e-6 (#2287), 1.2760e-4 (#2365) and 3.0916e-6 (#2287), rounded up.
/// `hex_prism#0`, a fixture main added after `746581c`, was measured at main `72bad9fe` (ADR-0052). `cut_hole#0` and
/// `cut_hole#1` (plan #2664, #2679) were measured at the commit that added the file, as `ring#0` (2026-12-09, for
/// `rumi-parts`' ring comparison) was.
const BASE_RESIDUAL: [(&str, f64); 43] = [
    ("Cooke Triplet Barrel Demo#0", 4.199e-3),
    ("Cooke Triplet Barrel Demo#1", 3.615e-3),
    ("Cooke Triplet Barrel Demo#2", 7.974e-14),
    ("Cooke Triplet Barrel Demo#3", 1.277e-4),
    ("Cooke Triplet Barrel Demo#4", 3.255e-15),
    ("apex#0", 4.829e-13),
    ("band#0", 7.917e-4),
    ("band_skew#0", 2.071e-4),
    ("bar#0", 3.553e-16),
    ("beyond#0", 8.333e-5),
    ("beyond_far#0", 1.667e-4),
    ("boss#0", 1.139e-14),
    ("closure_gap#0", 5.073e-4),
    ("cut_hole#0", 4.717e-6),
    ("cut_hole#1", 3.676e-5),
    ("cutters#0", 4.873e-16),
    ("cutters#1", 3.553e-16),
    ("cutters#2", 1.913e-15),
    ("gap#0", 3.334e-5),
    ("hex_prism#0", 3.101e-13),
    ("ring#0", 2.354e-13),
    ("octant#0", 3.359e-13),
    ("overlap3#0", 3.790e-16),
    ("overlap3#1", 3.790e-16),
    ("overlap3#2", 3.790e-16),
    ("pole_row#0", 3.553e-16),
    ("rational#0", 5.425e-8),
    ("seam_fillet#0", 2.970e-6),
    ("sphere#0", 4.303e-16),
    ("triplet#0", 3.647e-13),
    ("triplet#1", 2.002e-13),
    ("triplet#2", 1.793e-13),
    ("triplet#3", 1.704e-13),
    ("two_slab#0", 4.873e-16),
    ("two_slab#1", 2.274e-16),
    ("nist_ctc_01_asme1_rd#0", 1.459e-5),
    ("nist_ctc_03_asme1_rc#0", 5.322e-7),
    ("nist_ctc_05_asme1_rd#0", 1.592e-3),
    ("nist_ftc_06_asme1_rd#0", 1.673e-9),
    ("nist_ftc_07_asme1_rd#0", 1.605e-6),
    ("nist_ftc_09_asme1_rd#0", 1.239e-13),
    ("nist_ftc_10_asme1_rb#0", 3.092e-6),
    ("nist_ftc_11_asme1_rb#0", 7.706e-15),
];

/// Cooke solid 3's bound after CR #2125 (AF), looser than its base figure above.
const COOKE_SOLID_3_BOUND: f64 = 3.562e-4;

/// The files with a `.mass.json` beside them: `fixtures/step/*.step` and the committed NIST tier.
fn mass_files() -> Vec<PathBuf> {
    let mut v = all_files();
    v.retain(|p| p.with_extension("mass.json").exists());
    v
}

/// Each solid's residual against OCCT, as `fixtures.rs` computes it: the largest of area, volume and each centroid
/// coordinate, `|got - want| / max(1, |want|)`, taken against the nearest of the file's OCCT volumes.
fn residuals() -> Vec<(String, f64)> {
    let mut out = Vec::new();
    for path in mass_files() {
        let (stem, model) = read_file(&path);
        let record: MassRecord = serde_json::from_str(
            &std::fs::read_to_string(path.with_extension("mass.json")).unwrap(),
        )
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
        for (k, s) in model.solids.iter().enumerate() {
            let got = mass_of(&s.brep, s.brep.solid_ids().next().unwrap());
            let d = |g: f64, w: f64| (g - w).abs() / w.abs().max(1.0);
            let nearest = record
                .volumes
                .iter()
                .map(|v| {
                    [d(got.area, v.area), d(got.volume, v.volume)]
                        .into_iter()
                        .chain((0..3).map(|a| d(got.centroid[a], v.centroid[a])))
                        .fold(0.0, f64::max)
                })
                .fold(f64::INFINITY, f64::min);
            out.push((format!("{stem}#{k}"), nearest));
        }
    }
    out
}

/// O3: no solid's mass residual rises above its figure at the base head (a figure below `MASS_OCCT_REL`, the
/// analytic solids' bound, is held to that bound), and Cooke solid 3's stays at most 3.562e-4.
///
/// oracle: reference OCCT `.mass.json` (`record_oracle`); measurement each solid's residual at `746581c`, `hex_prism#0`'s at main `72bad9fe` (ADR-0052)
#[test]
fn no_mass_residual_rises() {
    let base: BTreeMap<&str, f64> = BASE_RESIDUAL.into_iter().collect();
    let got = residuals();
    assert_eq!(got.len(), base.len(), "one figure per solid");
    for (name, residual) in &got {
        let figure = *base
            .get(name.as_str())
            .unwrap_or_else(|| panic!("{name}: no base figure"));
        let bound = figure.max(MASS_OCCT_REL.ratio().value());
        println!("{name}: residual {residual:e}, base {figure:e}");
        assert!(
            *residual <= bound,
            "{name}: residual {residual:e} rose above its base figure {figure:e}"
        );
        if name == "Cooke Triplet Barrel Demo#3" {
            assert!(*residual <= COOKE_SOLID_3_BOUND, "{name}: {residual:e}");
        }
    }
}

/// O4: `surface_swap.step`, NIST FTC 11's plane face #115 given its neighbour's cylinder #72, is refused naming
/// face #115 (spec E3-06, "The surface swap"): `Unsupported { entity: "ADVANCED_FACE", id: 115 }`.
///
/// oracle: fixture plan #1994's `seed.py` (the defect as AD's Verdict defined it); spec E3-06 "The surface swap"
#[test]
fn a_surface_swapped_face_is_caught_naming_it() {
    let bytes = std::fs::read(fixtures().join("defects/surface_swap.step")).unwrap();
    match rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks) {
        Err(Error::Unsupported { entity, id }) => {
            println!("refused: unsupported entity {entity} (#{id})");
            assert_eq!((entity.as_str(), id), ("ADVANCED_FACE", 115));
        }
        Err(e) => panic!("refused, but not naming face #115: {e}"),
        Ok(_) => panic!("the swapped face was read"),
    }
}
