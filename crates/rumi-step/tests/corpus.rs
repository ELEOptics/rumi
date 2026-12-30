//! M1 acceptance (plan 1449): the committed NIST tier is scored against its recorded OCCT oracle.
//!
//! oracle: reference OCCT through `step_import` (rumi-mesh-gmsh), recorded beside each model

use std::path::{Path, PathBuf};

use rumi_core::tolerance::{
    IMPORT_BOOLEAN, MASS_OCCT_BSPLINE_REL, MASS_OCCT_REL, MESH_CHORD, ORACLE_BBOX, ORACLE_BBOX_REL,
    ORACLE_BBOX_TESS,
};
use rumi_validate::{BrepChecks, Validate};

mod common;
use common::{Mass, MassRecord, Record, Volume, bspline_class, mass_within, read_json, xyz};

/// How one STEP file scored against its record.
#[derive(Debug, Clone, PartialEq)]
enum Outcome {
    /// OCCT refused it (`.occt-refused.json`): apart, outside the denominator.
    OcctRefused,
    /// Counts, bbox, area, volume and centroid match the record.
    Matched,
    /// rumi read it and this field differs: `solids`, `free_curves`, `counts`, `bbox`, `area`, `volume` or `centroid`.
    Mismatched(&'static str),
    /// `rumi_step::read` returned this `Error` variant, on this entity (empty when the variant names none).
    Refused { variant: String, entity: String },
}

#[derive(Debug, Clone)]
struct Entry {
    file: String,
    /// `FILE_NAME`'s originating system.
    system: String,
    outcome: Outcome,
    /// What `read` widened on a matched file: edges and vertices widened, the largest `to` and the declared value, both in mm.
    widening: Option<Widening>,
}

/// A matched file's widened edges and vertices over its declared value.
#[derive(Debug, Clone, Copy)]
struct Widening {
    count: usize,
    largest: f64,
    /// The largest value a solid declares, as declared; `None` when no solid declares one.
    declared: Option<f64>,
}

impl Widening {
    /// `none widened`, or `widened <n>, largest <to> mm, declared <u> mm | none (<to/max(u, IMPORT_BOOLEAN)>x)`.
    fn line(widening: Option<Self>) -> String {
        match widening {
            Some(w) if w.count > 0 => format!(
                "widened {}, largest {:e} mm, declared {} ({:.2}×)",
                w.count,
                w.largest,
                w.declared
                    .map_or("none".to_string(), |d| format!("{d:e} mm")),
                w.largest
                    / w.declared
                        .unwrap_or(0.0)
                        .max(IMPORT_BOOLEAN.length().value())
            ),
            _ => "none widened".to_string(),
        }
    }
}

/// The widened edges and vertices of `model`'s solids over the largest declared value (`None` when none declares).
fn widening_of(model: &rumi_step::StepModel) -> Widening {
    let widened = model.solids.iter().flat_map(|s| &s.widened);
    let declared = model
        .solids
        .iter()
        .filter_map(|s| s.declared)
        .map(|d| d.length().value())
        .reduce(f64::max);
    Widening {
        count: widened.clone().count(),
        largest: widened.map(|w| w.to.length().value()).fold(0.0, f64::max),
        declared,
    }
}

/// The originating system of a Part 21 header: `FILE_NAME`'s 6th parameter (Part 21 fixes the order:
/// name, time_stamp, author, organization, preprocessor_version, originating_system, authorization).
/// Skips `/* */` comments, reads `''` inside a string as a quote, and counts parameters at depth 1.
fn originating_system(text: &str) -> String {
    let b = text.as_bytes();
    // Skip a comment starting at `i`; returns the index after it.
    let skip_comment = |i: usize| text[i + 2..].find("*/").map_or(b.len(), |e| i + 2 + e + 2);
    // Skip a string starting at `i` (the opening quote); returns the index after the closing one.
    let skip_string = |mut i: usize| {
        i += 1;
        while i < b.len() {
            if b[i] == b'\'' {
                if b.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                return i + 1;
            }
            i += 1;
        }
        b.len()
    };
    let mut i = 0;
    let mut open = None;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'*') => i = skip_comment(i),
            b'\'' => i = skip_string(i),
            b'F' if text[i..].starts_with("FILE_NAME") => {
                let rest = &text[i + 9..];
                let j = i + 9 + (rest.len() - rest.trim_start().len());
                if b.get(j) == Some(&b'(') {
                    open = Some(j + 1);
                    break;
                }
                i += 9;
            }
            _ => i += 1,
        }
    }
    let Some(mut i) = open else {
        return "(none)".into();
    };
    let (mut depth, mut index, mut value) = (1usize, 0usize, None::<String>);
    while i < b.len() && depth > 0 {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'*') => i = skip_comment(i),
            b'\'' => {
                let end = skip_string(i);
                if depth == 1 && index == 5 {
                    let raw = &text[i + 1..end.saturating_sub(1).max(i + 1)];
                    value = Some(raw.replace("''", "'"));
                }
                i = end;
            }
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                i += 1;
            }
            b',' if depth == 1 => {
                if index == 5 {
                    break;
                }
                index += 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    match value.map(|s| s.trim().to_string()) {
        Some(s) if !s.is_empty() => s,
        _ => "(unknown)".into(),
    }
}

/// `Error`'s variant name and the entity it names.
fn describe(e: &rumi_step::Error) -> (String, String) {
    let dbg = format!("{e:?}");
    let variant = dbg
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or_default()
        .to_string();
    let entity = match e {
        rumi_step::Error::Unsupported { entity, .. } => entity.clone(),
        rumi_step::Error::BadParameter { entity, .. } => (*entity).to_string(),
        rumi_step::Error::Brep(b) => format!("{b:?}")
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    };
    (variant, entity)
}

/// The largest side of a record's box.
fn extent(b: &common::Bbox) -> f64 {
    (0..3).map(|a| b.max[a] - b.min[a]).fold(0.0, f64::max)
}

/// One axis of the analytic box check: each end within `ORACLE_BBOX` of the record's, or, on a large box,
/// within `ORACLE_BBOX_REL` of its extent (Gmsh's pad grows with the box; see `ORACLE_BBOX_REL`).
fn analytic_axis_agrees(lo: f64, hi: f64, rec_lo: f64, rec_hi: f64, extent: f64) -> bool {
    let tol = ORACLE_BBOX
        .length()
        .value()
        .max(ORACLE_BBOX_REL.ratio().value() * extent);
    (lo - rec_lo).abs() <= tol && (hi - rec_hi).abs() <= tol
}

/// Score one readable model against `<stem>.oracle.json` and `<stem>.mass.json` in `dir`.
fn score_model(dir: &Path, stem: &str, bytes: &[u8]) -> Outcome {
    score_widening(dir, stem, bytes).0
}

/// [`score_model`] and, for a matched file, what `read` widened.
fn score_widening(dir: &Path, stem: &str, bytes: &[u8]) -> (Outcome, Option<Widening>) {
    let model = match rumi_step::read(bytes, IMPORT_BOOLEAN, BrepChecks) {
        Ok(m) => m,
        Err(e) => {
            let (variant, entity) = describe(&e);
            return (Outcome::Refused { variant, entity }, None);
        }
    };
    let outcome = score_read(dir, stem, bytes, &model);
    let widening = (outcome == Outcome::Matched).then(|| widening_of(&model));
    (outcome, widening)
}

/// Score a model `read` returned.
fn score_read(dir: &Path, stem: &str, bytes: &[u8], model: &rumi_step::StepModel) -> Outcome {
    let record: Record = read_json(dir, &format!("{stem}.oracle.json"));
    let masses: MassRecord = read_json(dir, &format!("{stem}.mass.json"));
    let Ok(summary) = model.summary() else {
        return Outcome::Mismatched("counts");
    };
    // Spec E3-06, Free curves: compared to the file's `GEOMETRIC_CURVE_SET` count, not to the record (which has 0).
    let text = String::from_utf8_lossy(bytes);
    if summary.free_curves != text.matches("GEOMETRIC_CURVE_SET").count() {
        return Outcome::Mismatched("free_curves");
    }
    if summary.solids.len() != record.volumes.len() || summary.solids.len() != masses.volumes.len()
    {
        return Outcome::Mismatched("solids");
    }
    // A B-spline face is compared at the tessellation box (spec E3-06), as `cooke_matches_the_oracle` does.
    // So is a torus: OCCT's `bbox` for it is a loose bound (FTC 11 rb: record 34.095, tessellation 31.5).
    let bspline = text.contains("B_SPLINE_SURFACE") || text.contains("TOROIDAL_SURFACE");
    let (tess, loose) = (
        ORACLE_BBOX_TESS.length().value(),
        ORACLE_BBOX.length().value(),
    );
    // `mass.json` lists volumes in `.oracle.json`'s order: a matched volume pairs with the entry at its index.
    let mut free: Vec<(usize, &Volume)> = record.volumes.iter().enumerate().collect();
    for (s, solid) in summary.solids.iter().zip(&model.solids) {
        let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
        let counts = |&(_, v): &(usize, &Volume)| {
            v.faces == s.faces && v.edges - v.degenerate_edges == s.edges + s.turns
        };
        let boxed = |&(_, v): &(usize, &Volume)| {
            (0..3).all(|a| {
                if bspline {
                    let t = v.tessellation_bbox.as_ref().unwrap_or(&v.bbox);
                    (lo[a] - t.min[a]).abs() <= tess
                        && (hi[a] - t.max[a]).abs() <= tess
                        && lo[a] >= v.bbox.min[a] - loose
                        && hi[a] <= v.bbox.max[a] + loose
                } else {
                    analytic_axis_agrees(
                        lo[a],
                        hi[a],
                        v.bbox.min[a],
                        v.bbox.max[a],
                        extent(&v.bbox),
                    )
                }
            })
        };
        if !free.iter().any(counts) {
            return Outcome::Mismatched("counts");
        }
        let Some(at) = free.iter().position(|v| counts(v) && boxed(v)) else {
            return Outcome::Mismatched("bbox");
        };
        let (index, _) = free.remove(at);
        // The class follows the solid (its pcurves), never the file name or the rest of the file.
        let rel = if bspline_class(&solid.brep) {
            MASS_OCCT_BSPLINE_REL
        } else {
            MASS_OCCT_REL
        }
        .ratio()
        .value();
        // The scoreboard scores every file: a solid whose mass refuses (#1874) is a mismatch, not a panic.
        let Ok(got) =
            rumi_brep::mass::properties(&solid.brep, solid.brep.solid_ids().next().unwrap())
        else {
            return Outcome::Mismatched("mass");
        };
        let got = Mass {
            area: got.area.value(),
            volume: got.volume.value(),
            centroid: xyz(got.centroid),
        };
        let m = &masses.volumes[index];
        let want = Mass {
            area: m.area,
            volume: m.volume,
            centroid: m.centroid,
        };
        if !mass_within(&got, &want, rel) {
            let near = |g: f64, w: f64| (g - w).abs() <= rel * w.abs().max(1.0);
            return Outcome::Mismatched(if !near(got.area, m.area) {
                "area"
            } else if !near(got.volume, m.volume) {
                "volume"
            } else {
                "centroid"
            });
        }
    }
    Outcome::Matched
}

/// Score every `.stp`/`.step` in `dir`, in file-name order.
fn score_tier(dir: &Path) -> Vec<Entry> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("stp" | "step")))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let (outcome, widening) = if dir.join(format!("{stem}.occt-refused.json")).exists() {
                (Outcome::OcctRefused, None)
            } else {
                score_widening(dir, &stem, &bytes)
            };
            Entry {
                file: path.file_name().unwrap().to_string_lossy().into_owned(),
                system: originating_system(&String::from_utf8_lossy(&bytes)),
                outcome,
                widening,
            }
        })
        .collect()
}

/// The tier to score: `RUMI_CORPUS`, else `fixtures/step/nist`.
fn corpus_dir() -> PathBuf {
    std::env::var_os("RUMI_CORPUS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist"),
        PathBuf::from,
    )
}

/// `read` matched <m> of <d> (OCCT-refused files are outside <d>); `over MESH_CHORD: <k> of <m>` counts the
/// matched files whose largest edge or vertex widening exceeds `MESH_CHORD`.
fn rate_line(entries: &[Entry]) -> String {
    let matched: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.outcome == Outcome::Matched)
        .collect();
    let scored = entries
        .iter()
        .filter(|e| e.outcome != Outcome::OcctRefused)
        .count();
    let over = matched
        .iter()
        .filter(|e| {
            e.widening
                .is_some_and(|w| w.largest > MESH_CHORD.length().value())
        })
        .count();
    format!(
        "read matched {} of {scored}; over MESH_CHORD: {over} of {}",
        matched.len(),
        matched.len()
    )
}

/// The summary as JSON (per file, and per originating system) and as a printed table.
fn scoreboard(entries: &[Entry]) -> serde_json::Value {
    use serde_json::json;
    let kind = |o: &Outcome| match o {
        Outcome::OcctRefused => "occt_refused",
        Outcome::Matched => "matched",
        Outcome::Mismatched(_) => "mismatched",
        Outcome::Refused { .. } => "refused",
    };
    let mut systems = std::collections::BTreeMap::<&str, [usize; 4]>::new();
    for e in entries {
        let row = systems.entry(&e.system).or_default();
        row[["matched", "mismatched", "refused", "occt_refused"]
            .iter()
            .position(|k| *k == kind(&e.outcome))
            .unwrap()] += 1;
    }
    println!(
        "{:<28} {:>7} {:>10} {:>8} {:>12}",
        "system", "matched", "mismatched", "refused", "occt-refused"
    );
    for (s, r) in &systems {
        println!("{s:<28} {:>7} {:>10} {:>8} {:>12}", r[0], r[1], r[2], r[3]);
    }
    for e in entries {
        match e.outcome {
            Outcome::Matched => println!(
                "{}: {}",
                e.file
                    .rsplit_once('.')
                    .map_or(e.file.as_str(), |(stem, _)| stem),
                Widening::line(e.widening)
            ),
            _ => println!("{:<44} {:?}", e.file, e.outcome),
        }
    }
    println!("{}", rate_line(entries));
    json!({
        "systems": systems.iter().map(|(s, r)| json!({
            "system": s, "matched": r[0], "mismatched": r[1], "refused": r[2], "occt_refused": r[3],
        })).collect::<Vec<_>>(),
        "files": entries.iter().map(|e| {
            let detail = match &e.outcome {
                Outcome::Mismatched(f) => json!({ "field": f }),
                Outcome::Refused { variant, entity } => json!({ "variant": variant, "entity": entity }),
                _ => json!({}),
            };
            json!({ "file": e.file, "system": e.system, "outcome": kind(&e.outcome), "largest_widening_mm": e.widening.map(|w| w.largest), "detail": detail })
        }).collect::<Vec<_>>(),
    })
}

/// Write the scoreboard JSON of `entries` to `CARGO_TARGET_TMPDIR/corpus-scoreboard.json`; only the
/// committed tier's tests call this. The write is atomic (a per-call temp file in the same directory,
/// renamed onto the target), so a parallel reader never sees an empty or partial file.
fn write_scoreboard(entries: &[Entry]) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let json = scoreboard(entries);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let out = dir.join("corpus-scoreboard.json");
    let tmp = dir.join(format!(
        "corpus-scoreboard.json.{}.tmp",
        CALLS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&tmp, serde_json::to_string_pretty(&json).unwrap()).unwrap();
    std::fs::rename(&tmp, &out).unwrap();
    out
}

/// A tier of `bar`, `gap`, `triplet` and `boss` (copied from `fixtures/step`): `bar`, `triplet` and
/// `boss` are matched and so is `gap`, read with its gap reported (ADR-0045, `tests/gap.rs`); its table is
/// printed, its JSON not written.
///
/// oracle: reference OCCT `step_import` (`bar.*`, `gap.*`, `triplet.*`, `boss.*`: each `.oracle.json`
/// and `.mass.json`)
#[test]
fn scores_a_tier_of_fixtures() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let tier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-tier");
    let _ = std::fs::remove_dir_all(&tier);
    std::fs::create_dir_all(&tier).unwrap();
    for stem in ["bar", "gap", "triplet", "boss"] {
        for ext in ["step", "oracle.json", "mass.json"] {
            let name = format!("{stem}.{ext}");
            std::fs::copy(src.join(&name), tier.join(&name)).unwrap();
        }
    }
    let entries = score_tier(&tier);
    scoreboard(&entries);

    let outcomes: Vec<(&str, &Outcome)> = entries
        .iter()
        .map(|e| (e.file.as_str(), &e.outcome))
        .collect();
    assert_eq!(outcomes.len(), 4, "{outcomes:?}");
    assert_eq!(outcomes[0], ("bar.step", &Outcome::Matched));
    assert_eq!(outcomes[1], ("boss.step", &Outcome::Matched));
    assert_eq!(outcomes[2], ("gap.step", &Outcome::Matched));
    assert_eq!(outcomes[3], ("triplet.step", &Outcome::Matched));
}

/// A solid whose area and volume pass and whose centroid x is 1 mm off scores `Mismatched("centroid")`.
///
/// oracle: reference OCCT `step_import` (`bar.mass.json`), centroid x shifted by 1 mm
#[test]
fn mismatch_names_the_centroid() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let tier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-centroid");
    let _ = std::fs::remove_dir_all(&tier);
    std::fs::create_dir_all(&tier).unwrap();
    for ext in ["step", "oracle.json"] {
        let name = format!("bar.{ext}");
        std::fs::copy(src.join(&name), tier.join(&name)).unwrap();
    }
    let mut mass: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(src.join("bar.mass.json")).unwrap()).unwrap();
    let x = mass["volumes"][0]["centroid"][0].as_f64().unwrap();
    mass["volumes"][0]["centroid"][0] = serde_json::json!(x + 1.0);
    std::fs::write(tier.join("bar.mass.json"), mass.to_string()).unwrap();
    let entries = score_tier(&tier);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].outcome, Outcome::Mismatched("centroid"));
}

/// A solid whose mass properties refuse scores `Mismatched("mass")` and does not panic: `bar` with every
/// `ADVANCED_FACE` orientation flag flipped is inside out, so its volume is not positive (#1874, #1876).
///
/// oracle: property `rumi_brep::mass::properties` refuses an inside-out solid (`not both positive`)
#[test]
fn a_solid_whose_mass_fails_scores_mismatched() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let tier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-mass-fails");
    let _ = std::fs::remove_dir_all(&tier);
    std::fs::create_dir_all(&tier).unwrap();
    for ext in ["oracle.json", "mass.json"] {
        let name = format!("bar.{ext}");
        std::fs::copy(src.join(&name), tier.join(&name)).unwrap();
    }
    let flipped: String = std::fs::read_to_string(src.join("bar.step"))
        .unwrap()
        .lines()
        .map(|l| {
            if l.contains("ADVANCED_FACE") {
                if l.ends_with(".T.);") {
                    l.replace(".T.);", ".F.);")
                } else {
                    l.replace(".F.);", ".T.);")
                }
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(tier.join("bar.step"), flipped).unwrap();
    let entries = score_tier(&tier);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].outcome, Outcome::Mismatched("mass"));
}

/// The analytic box check scales with the box (CR #1636): CTC 3 rc's 485 mm box against a record padded by
/// Gmsh's 4.62e-6 mm per side passes; the same pad on a unit box fails.
///
/// oracle: reference OCCT `step_import` on CTC 3 rc, pad 4.62e-6 mm per side on a 485 mm extent (CR #1636)
#[test]
fn analytic_bbox_tolerance_scales_with_the_box() {
    let pad = 4.62e-6;
    for (side, ok) in [(485.0, true), (1.0, false)] {
        let ok_all = (0..3).all(|_| analytic_axis_agrees(0.0, side, -pad, side + pad, side));
        assert_eq!(ok_all, ok, "side {side}");
    }
}

/// The mass tolerance follows the solid, not the file name: `triplet` copied as `lens` and `boss` copied as
/// `part` (records renamed with them) score `Matched`, as under their own names.
///
/// oracle: reference OCCT `step_import` (`triplet.*` and `boss.*`, copied under other names)
#[test]
fn tolerance_follows_the_solid_not_the_name() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let tier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-renamed");
    let _ = std::fs::remove_dir_all(&tier);
    std::fs::create_dir_all(&tier).unwrap();
    for (from, to) in [("triplet", "lens"), ("boss", "part")] {
        for ext in ["step", "oracle.json", "mass.json"] {
            std::fs::copy(
                src.join(format!("{from}.{ext}")),
                tier.join(format!("{to}.{ext}")),
            )
            .unwrap();
        }
    }
    let outcomes: Vec<(String, Outcome)> = score_tier(&tier)
        .into_iter()
        .map(|e| (e.file, e.outcome))
        .collect();
    assert_eq!(
        outcomes,
        [
            ("lens.step".to_string(), Outcome::Matched),
            ("part.step".to_string(), Outcome::Matched)
        ]
    );
}

/// `bspline_class` is read per solid: false on every solid of the analytic fixtures, true on every solid of
/// the B-spline-class ones (a B-spline face or fitted pcurves), whatever else the file holds.
///
/// oracle: fixture `fixtures/step` (`bar`, `cutters`, `sphere`, `two_slab` analytic; `rational` with a
/// B-spline face; `triplet` and `boss` with fitted pcurves on analytic faces), classes as `has_bspline` and `coverage.rs` record them
#[test]
fn bspline_class_follows_each_solid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    for (stem, want) in [
        ("bar", false),
        ("cutters", false),
        ("sphere", false),
        ("two_slab", false),
        ("triplet", true),
        ("boss", true),
        ("rational", true),
    ] {
        let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
        let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
        assert!(!model.solids.is_empty(), "{stem}");
        for solid in &model.solids {
            assert_eq!(bspline_class(&solid.brep), want, "{stem}");
        }
    }
}

/// Every model of `fixtures/step/nist/` OCCT reads is matched or refused with a typed `Error`,
/// none reads and mismatches, and the scoreboard JSON is written.
#[test]
fn committed_tier_scores() {
    let entries = score_tier(&corpus_dir());
    let out = write_scoreboard(&entries);
    assert!(!entries.is_empty(), "no STEP file in the tier");
    let mismatched: Vec<_> = entries
        .iter()
        .filter(|e| matches!(e.outcome, Outcome::Mismatched(_)))
        .map(|e| (&e.file, &e.outcome))
        .collect();
    assert!(mismatched.is_empty(), "read but mismatched: {mismatched:?}");
    assert!(out.exists());
}

/// On the scored tier no model is refused with `Error::Units` (a conversion-based length or angle unit), nor with
/// `Unsupported` for a solid no product reaches under an ABSR-first SRR or an SDR's plain `SHAPE_REPRESENTATION`.
/// The refusal's entity is the holding representation today and the solid's own entity (`MANIFOLD_SOLID_BREP`) or
/// an ABSR's `MAPPED_ITEM` once #902 lands: all four count.
#[test]
fn no_unit_or_chain_refusals() {
    let entries = score_tier(&corpus_dir());
    assert!(!entries.is_empty(), "no STEP file in the tier");
    let refused: Vec<_> = entries
        .iter()
        .filter(|e| match &e.outcome {
            Outcome::Refused { variant, entity } => {
                variant == "Units"
                    || (variant == "Unsupported"
                        && matches!(
                            entity.as_str(),
                            "ADVANCED_BREP_SHAPE_REPRESENTATION"
                                | "SHAPE_REPRESENTATION"
                                | "MANIFOLD_SOLID_BREP"
                                | "MAPPED_ITEM"
                        ))
            }
            _ => false,
        })
        .map(|e| (&e.file, &e.outcome))
        .collect();
    assert!(refused.is_empty(), "unit or chain refusals: {refused:?}");
}

/// No committed-tier file is refused on `PROPERTY_DEFINITION`: a geometric-validation-property SDR is not a product's
/// solid chain (CR #1509).
#[test]
fn no_validation_sdr_refusals() {
    // oracle: fixture NIST CTC 5 rd and FTC 9 rd, whose validation SDRs (#6622, #5802) name a `PROPERTY_DEFINITION`
    let entries = score_tier(&corpus_dir());
    assert!(!entries.is_empty(), "no STEP file in the tier");
    let refused: Vec<_> = entries
        .iter()
        .filter(|e| matches!(&e.outcome, Outcome::Refused { entity, .. } if entity == "PROPERTY_DEFINITION"))
        .map(|e| (&e.file, &e.outcome))
        .collect();
    assert!(refused.is_empty(), "validation SDR refusals: {refused:?}");
}

/// The scoreboard JSON the committed tier writes names every file of `fixtures/step/nist/` and no other.
#[test]
fn scoreboard_is_the_committed_tier() {
    let out = write_scoreboard(&score_tier(&corpus_dir()));
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let mut named: Vec<String> = json["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["file"].as_str().unwrap().to_owned())
        .collect();
    named.sort();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".stp") || n.ends_with(".step"))
        .collect();
    on_disk.sort();
    assert_eq!(named, on_disk);
}

/// Every STEP file of `fixtures/step/nist/` has its `step_import` record (`.oracle.json` and `.mass.json`) or the
/// `.occt-refused.json` of a file OCCT refused, and each record parses.
#[test]
fn nist_records_cover_every_file() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let parse = |p: std::path::PathBuf| {
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        serde_json::from_str::<serde_json::Value>(&text)
            .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    };
    let mut steps = 0;
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("stp" | "step")
        ) {
            continue;
        }
        steps += 1;
        let with = |ext: &str| {
            dir.join(format!(
                "{}.{ext}",
                path.file_stem().unwrap().to_string_lossy()
            ))
        };
        if with("occt-refused.json").exists() {
            parse(with("occt-refused.json"));
        } else {
            parse(with("oracle.json"));
            parse(with("mass.json"));
        }
    }
    assert!(steps > 0, "no STEP file in {}", dir.display());
}

/// A copied tier scores `OcctRefused` for a model with a `.occt-refused.json`, `Mismatched("counts")` for a
/// record with one face count off by one, and `Mismatched` for a `mass.json` whose entries 2 and 3 are
/// swapped (each volume pairs with the entry at its own index, not with any free one).
///
/// oracle: metamorphic (an edited copy of the OCCT record in `fixtures/step`; the edit decides the expected outcome)
#[test]
fn scores_occt_refused_and_mismatched() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let tier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-tier-edited");
    let _ = std::fs::remove_dir_all(&tier);
    std::fs::create_dir_all(&tier).unwrap();
    let copy = |from: &str, to: &str| std::fs::copy(src.join(from), tier.join(to)).unwrap();
    let edit = |name: &str, f: &dyn Fn(&mut serde_json::Value)| {
        let path = tier.join(name);
        let mut json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        f(&mut json);
        std::fs::write(&path, json.to_string()).unwrap();
    };
    copy("bar.step", "x.step");
    std::fs::write(tier.join("x.occt-refused.json"), "{}").unwrap();
    for ext in ["step", "oracle.json", "mass.json"] {
        copy(&format!("bar.{ext}"), &format!("bar.{ext}"));
        copy(&format!("triplet.{ext}"), &format!("triplet.{ext}"));
    }
    edit("bar.oracle.json", &|j| j["volumes"][0]["faces"] = 7.into());
    edit("triplet.mass.json", &|j| {
        j["volumes"].as_array_mut().unwrap().swap(1, 2)
    });
    let outcomes: Vec<(String, Outcome)> = score_tier(&tier)
        .into_iter()
        .map(|e| (e.file, e.outcome))
        .collect();
    assert_eq!(
        outcomes[0],
        ("bar.step".into(), Outcome::Mismatched("counts"))
    );
    assert_eq!(
        outcomes[1],
        ("triplet.step".into(), Outcome::Mismatched("area"))
    );
    assert_eq!(outcomes[2], ("x.step".into(), Outcome::OcctRefused));
}

/// A file with a `GEOMETRIC_CURVE_SET` and a record of 0 free curves scores past `free_curves`: the count is
/// compared to the file's sets, not to the record.
///
/// oracle: spec E3-06, Free curves (`agent_docs/specs/E3-06-step-reader.md`): `bar` plus one curve set is 1
#[test]
fn free_curves_are_compared_to_the_curve_sets() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let text = std::fs::read_to_string(src.join("bar.step")).unwrap();
    let at = text.rfind("ENDSEC;").unwrap();
    let with_set = format!(
        "{}#9000 = GEOMETRIC_CURVE_SET('None',());\n{}",
        &text[..at],
        &text[at..]
    );
    assert_eq!(
        score_model(&src, "bar", with_set.as_bytes()),
        Outcome::Matched
    );
}

/// A torus solid whose record `bbox` is OCCT's loose bound and whose `tessellation_bbox` is the exact box
/// scores `Matched`, as the B-spline files do.
///
/// oracle: metamorphic (`bar` with an unreferenced `TOROIDAL_SURFACE` entity; its record `bbox` widened by
/// 2.6 mm per side as FTC 11 rb's is, `tessellation_bbox` left exact)
#[test]
fn torus_file_is_scored_at_the_tessellation_box() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let tier = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-torus");
    let _ = std::fs::remove_dir_all(&tier);
    std::fs::create_dir_all(&tier).unwrap();
    for ext in ["oracle.json", "mass.json"] {
        std::fs::copy(
            src.join(format!("bar.{ext}")),
            tier.join(format!("bar.{ext}")),
        )
        .unwrap();
    }
    let path = tier.join("bar.oracle.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for (side, sign) in [("min", -1.0), ("max", 1.0)] {
        for a in 0..3 {
            let v = json["volumes"][0]["bbox"][side][a].as_f64().unwrap();
            json["volumes"][0]["bbox"][side][a] = serde_json::json!(v + sign * 2.6);
        }
    }
    std::fs::write(&path, json.to_string()).unwrap();
    let text = std::fs::read_to_string(src.join("bar.step")).unwrap();
    let at = text.rfind("ENDSEC;").unwrap();
    let torus = format!(
        "{}#9000 = TOROIDAL_SURFACE('',#11,10.,2.);\n{}",
        &text[..at],
        &text[at..]
    );
    assert_eq!(
        score_model(&tier, "bar", torus.as_bytes()),
        Outcome::Matched
    );
}

#[test]
fn originating_system_is_the_sixth_parameter() {
    assert_eq!(
        originating_system("FILE_NAME('n','t',('a'),('o'),'pre','sys',$)"),
        "sys"
    );
    // A header comment with a `'`, and a `''` inside a name, do not shift the count.
    let text = "/* it's a header */ FILE_NAME('o''n, x','t',('a','b'),('o'),'pre','sys',$);";
    assert_eq!(originating_system(text), "sys");
    assert_eq!(
        originating_system("FILE_NAME('n','t',('a'),('o'),'pre','',$)"),
        "(unknown)"
    );
    assert_eq!(originating_system("no header"), "(none)");
}

/// O3 (M2 part, plan 1569): NIST CTC 3 rc, whose seamless cylinders and ellipse edges M2 reads, scores `Matched`
/// and every solid's `validate()` passes.
#[test]
fn cylinder_file_matches() {
    // oracle: reference OCCT through `step_import`, the records beside `nist_ctc_03_asme1_rc.stp`
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let stem = "nist_ctc_03_asme1_rc";
    let bytes = std::fs::read(dir.join(format!("{stem}.stp"))).unwrap();
    assert_eq!(score_model(&dir, stem, &bytes), Outcome::Matched);
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
    for solid in &model.solids {
        let report = solid.brep.validate();
        assert!(report.is_pass(), "{report}");
    }
}

/// O3 (plan 1569): every file of the committed tier scores `Matched` and every solid's `validate()` passes.
#[test]
fn committed_tier_matches() {
    // oracle: reference OCCT through `step_import`, the records beside each file of `fixtures/step/nist/`
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let entries = score_tier(&dir);
    assert!(!entries.is_empty(), "no STEP file in the tier");
    let not_matched: Vec<_> = entries
        .iter()
        .filter(|e| e.outcome != Outcome::Matched)
        .map(|e| (&e.file, &e.outcome))
        .collect();
    assert!(not_matched.is_empty(), "not matched: {not_matched:?}");
    for e in &entries {
        let bytes = std::fs::read(dir.join(&e.file)).unwrap();
        let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
        for solid in &model.solids {
            let report = solid.brep.validate();
            assert!(report.is_pass(), "{}: {report}", e.file);
        }
    }
}

/// O4 (plan 1569): CTC 1 rd's edges lie off their surfaces by up to 5.4e-3 mm, within the 0.0508 mm it declares:
/// read at `IMPORT_BOOLEAN` it is `Matched` and no edge tolerance passes the declared value. The same file with
/// the declared uncertainty edited to 1e-3 mm, below the gap, still reads (ADR-0045) and reports the edge past 1e-3 mm.
#[test]
fn off_surface_edges_widen_within_the_uncertainty() {
    // oracle: reference OCCT through `step_import`, the records beside `nist_ctc_01_asme1_rd.stp`;
    // metamorphic: the declared uncertainty edited below the gap
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let stem = "nist_ctc_01_asme1_rd";
    let bytes = std::fs::read(dir.join(format!("{stem}.stp"))).unwrap();
    assert_eq!(score_model(&dir, stem, &bytes), Outcome::Matched);
    let declared = 0.0508;
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
    for solid in &model.solids {
        for (i, e) in solid.brep.edges().iter().enumerate() {
            let t = e.tolerance.length().value();
            assert!(t <= declared, "edge {i} tolerance {t} mm");
        }
    }
    let text = String::from_utf8(bytes).unwrap();
    let edited = text.replace("LENGTH_MEASURE(0.0508)", "LENGTH_MEASURE(1.E-03)");
    assert_ne!(edited, text, "the declared uncertainty is not edited");
    let edited = rumi_step::read(edited.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
        .unwrap_or_else(|e| panic!("reads past the edited declared value: {e}"));
    let widest = edited
        .solids
        .iter()
        .flat_map(|s| s.widened.iter())
        .map(|w| w.to.length().value())
        .fold(0.0_f64, f64::max);
    assert!(widest > 1e-3, "no edge reported past 1e-3 mm: {widest}");
}

/// O5's line names the file's own declared value, even below `IMPORT_BOOLEAN` (the ratio keeps the floor).
#[test]
fn the_print_line_names_the_declared_value_below_the_floor() {
    // oracle: spec plan 1752 O5 line format `declared <u>`; 1e-6 mm is NIST's declared uncertainty
    let w = Widening {
        count: 1,
        largest: 2e-3,
        declared: Some(1e-6),
    };
    let line = Widening::line(Some(w));
    assert!(line.contains("declared 1e-6 mm"), "{line}");
    assert!(line.contains("(2.00×)"), "{line}");
    let none = Widening {
        declared: None,
        ..w
    };
    assert!(Widening::line(Some(none)).contains("declared none"));
}

/// The print line gives the rate and the count of matched files whose largest widening is over `MESH_CHORD`.
#[test]
fn the_print_line_names_the_count_over_the_chord() {
    // oracle: property hand-built entries: 3 matched (largest 2e-2, 1e-3, none widened), 1 refused, 1 OCCT-refused
    let entry = |outcome, largest: Option<f64>| Entry {
        file: String::new(),
        system: String::new(),
        outcome,
        widening: largest.map(|largest| Widening {
            count: 1,
            largest,
            declared: None,
        }),
    };
    let refused = Outcome::Refused {
        variant: String::new(),
        entity: String::new(),
    };
    let entries = [
        entry(Outcome::Matched, Some(2e-2)),
        entry(Outcome::Matched, Some(1e-3)),
        entry(Outcome::Matched, None),
        entry(refused, None),
        entry(Outcome::OcctRefused, None),
    ];
    assert_eq!(
        rate_line(&entries),
        "read matched 3 of 4; over MESH_CHORD: 1 of 3"
    );
}
