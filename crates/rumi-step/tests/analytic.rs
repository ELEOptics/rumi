// oracle: spec ISO 10303-42 entity names (each face's surface read by reference from the file); fixture ADR-0042's census table
//! Plan #2171 M1 acceptance test (O3): plane and cylinder faces read to their own surfaces; sphere faces
//! stay on today's patch until row AH (#2189). Skipped until #2179.
//!
//! The expected counts come from the file, not from the reader: the `ADVANCED_FACE`s reachable from each
//! `MANIFOLD_SOLID_BREP` the reader returned, each classified by the entity its `face_geometry` references. The
//! reader makes one face per `ADVANCED_FACE` (`topology.rs:1322`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_nurbs::Analytic;
use rumi_step::part21::{File, Param, Part, parse};
use rumi_validate::{BrepChecks, Validate};

type Census = BTreeMap<String, usize>;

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

fn part(file: &File, id: u64) -> Option<&Part> {
    file.instances
        .iter()
        .find(|i| i.id == id)
        .and_then(|i| i.parts.first())
}

fn refs(p: &Param, out: &mut Vec<u64>) {
    match p {
        Param::Ref(r) => out.push(*r),
        Param::List(l) | Param::Typed(_, l) => l.iter().for_each(|q| refs(q, out)),
        _ => {}
    }
}

/// The surface entity name of every `ADVANCED_FACE` reachable from the solid instance `solid`, counted.
fn file_census(file: &File, solid: u64) -> Census {
    let mut census = Census::new();
    let mut seen = Vec::new();
    let mut todo = vec![solid];
    while let Some(id) = todo.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Some(p) = part(file, id) else { continue };
        match p.name.as_str() {
            "ADVANCED_FACE" => {
                let mut g = Vec::new();
                refs(&p.params[2], &mut g);
                let name = part(file, g[0]).map_or("?".to_string(), |s| s.name.clone());
                *census.entry(name).or_default() += 1;
            }
            "MANIFOLD_SOLID_BREP"
            | "BREP_WITH_VOIDS"
            | "CLOSED_SHELL"
            | "ORIENTED_CLOSED_SHELL" => {
                let mut r = Vec::new();
                p.params.iter().for_each(|q| refs(q, &mut r));
                todo.extend(r);
            }
            _ => {}
        }
    }
    census
}

fn add(into: &mut Census, from: &Census) {
    for (k, n) in from {
        *into.entry(k.clone()).or_default() += n;
    }
}

/// One file's faces: counted from the file, and counted on their surface kind in the B-rep read of it.
fn census_of(path: &Path) -> (Census, Census) {
    let bytes = std::fs::read(path).unwrap();
    let name = path.display();
    let import = if name.to_string().contains("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    let model =
        rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{name}: {e}"));
    let file = parse(&bytes).unwrap();
    let (mut want, mut got) = (Census::new(), Census::new());
    for s in &model.solids {
        let report = s.brep.validate();
        assert!(report.is_pass(), "{name}: {report}");
        add(&mut want, &file_census(&file, s.instance));
        let b = &s.brep;
        for sid in b.solid_ids() {
            for &sh in &b.solid(sid).shells {
                for &f in &b.shell(sh).faces {
                    let kind = match b.surface(b.face(f).surface).analytic() {
                        Some(Analytic::Plane { .. }) => "plane",
                        Some(Analytic::Cylinder { .. }) => "cylinder",
                        Some(Analytic::Sphere { .. }) => "sphere",
                        Some(Analytic::Cone { .. }) => "cone",
                        Some(Analytic::Torus { .. }) => "torus",
                        None => "patch",
                    };
                    *got.entry(kind.to_string()).or_default() += 1;
                }
            }
        }
    }
    (want, got)
}

/// (faces, on one of the five analytic entities, others). The others are the B-spline surfaces; a complex
/// instance (`BOUNDED_SURFACE` first) is one of them.
fn split(c: &Census) -> (usize, usize, usize) {
    const ANALYTIC: [&str; 5] = [
        "PLANE",
        "CYLINDRICAL_SURFACE",
        "CONICAL_SURFACE",
        "SPHERICAL_SURFACE",
        "TOROIDAL_SURFACE",
    ];
    let all: usize = c.values().sum();
    let analytic: usize = ANALYTIC.iter().filter_map(|k| c.get(*k)).sum();
    (all, analytic, all - analytic)
}

/// O3 (plane, cylinder): per file, the faces on `Surface::plane` and `Surface::cylinder` equal the file's
/// `PLANE` and `CYLINDRICAL_SURFACE` faces, and no `SPHERICAL_SURFACE` face is on `Surface::sphere` (it stays on
/// its patch). The NIST files' totals (1277 faces reachable from their solids, 1247 analytic, 30 B-spline; the file has
/// 1278 `ADVANCED_FACE`s, one of `nist_ctc_05_asme1_rd.stp`'s in no solid) and the Cooke's (26, 18, 8) are the
/// census at the plan's base head.
///
/// oracle: spec ISO 10303-42 entity names read by reference from each file; fixture ADR-0042's census table
#[test]
fn plane_and_cylinder_faces_read_to_their_own_surfaces() {
    let (mut nist, mut cooke) = (Census::new(), Census::new());
    let tiers = [
        files(fixtures(), "step"),
        files(fixtures().join("nist"), "stp"),
    ];
    for (k, paths) in tiers.iter().enumerate() {
        for path in paths {
            let (want, got) = census_of(path);
            let n = |c: &Census, k: &str| c.get(k).copied().unwrap_or(0);
            let stem = path.file_name().unwrap().to_string_lossy();
            println!(
                "{stem}: file {want:?}; B-rep plane {} cylinder {} analytic sphere {}",
                n(&got, "plane"),
                n(&got, "cylinder"),
                n(&got, "sphere"),
            );
            assert_eq!(n(&got, "plane"), n(&want, "PLANE"), "{stem}: plane faces");
            assert_eq!(
                n(&got, "cylinder"),
                n(&want, "CYLINDRICAL_SURFACE"),
                "{stem}: cylinder faces"
            );
            assert_eq!(
                n(&got, "sphere"),
                0,
                "{stem}: a sphere face stays on its patch until row AH"
            );
            assert_eq!(
                want.values().sum::<usize>(),
                got.values().sum::<usize>(),
                "{stem}: one face per ADVANCED_FACE"
            );
            if k == 1 {
                add(&mut nist, &want);
            } else if stem.contains("Cooke") {
                add(&mut cooke, &want);
            }
        }
    }
    assert_eq!(split(&nist), (1277, 1247, 30));
    assert_eq!(split(&cooke), (26, 18, 8));
}

/// O3 (all five): per file, the faces on `Surface::plane`, `cylinder`, `cone` and `torus` equal the file's
/// `PLANE`, `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE` and `TOROIDAL_SURFACE` faces, no sphere face is on
/// `Surface::sphere`, and every other face (the sphere faces and the B-spline surfaces) is on a patch. Totals as
/// in the plane and cylinder test. Skipped until #2185 (written by #2180).
///
/// oracle: spec ISO 10303-42 entity names read by reference from each file; fixture ADR-0042's census table
#[test]
#[ignore = "#2185: unskipped there (written by #2180)"]
fn every_analytic_face_reads_to_its_own_surface() {
    let (mut nist, mut cooke) = (Census::new(), Census::new());
    let tiers = [
        files(fixtures(), "step"),
        files(fixtures().join("nist"), "stp"),
    ];
    for (k, paths) in tiers.iter().enumerate() {
        for path in paths {
            let (want, got) = census_of(path);
            let n = |c: &Census, k: &str| c.get(k).copied().unwrap_or(0);
            let stem = path.file_name().unwrap().to_string_lossy();
            println!(
                "{stem}: file {want:?}; B-rep plane {} cylinder {} cone {} torus {} sphere {} patch {}",
                n(&got, "plane"),
                n(&got, "cylinder"),
                n(&got, "cone"),
                n(&got, "torus"),
                n(&got, "sphere"),
                n(&got, "patch"),
            );
            let kinds = [
                ("plane", "PLANE"),
                ("cylinder", "CYLINDRICAL_SURFACE"),
                ("cone", "CONICAL_SURFACE"),
                ("torus", "TOROIDAL_SURFACE"),
            ];
            for (kind, entity) in kinds {
                assert_eq!(n(&got, kind), n(&want, entity), "{stem}: {kind} faces");
            }
            assert_eq!(
                n(&got, "sphere"),
                0,
                "{stem}: a sphere face stays on its patch until row AH"
            );
            let on_own: usize = kinds.iter().map(|(_, e)| n(&want, e)).sum();
            assert_eq!(
                n(&got, "patch"),
                want.values().sum::<usize>() - on_own,
                "{stem}: every other face is on a patch"
            );
            assert_eq!(
                want.values().sum::<usize>(),
                got.values().sum::<usize>(),
                "{stem}: one face per ADVANCED_FACE"
            );
            if k == 1 {
                add(&mut nist, &want);
            } else if stem.contains("Cooke") {
                add(&mut cooke, &want);
            }
        }
    }
    assert_eq!(split(&nist), (1277, 1247, 30));
    assert_eq!(split(&cooke), (26, 18, 8));
}
