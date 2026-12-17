//! B2 of #3325 (the user's "Both: B1 default, B2 override" and "Allow finer", 2026-12-16): a mesh run takes the
//! caller's chord, for every face (`Chords::default`) or for the faces of a mesh tag (`Chords::by_tag`), records it in
//! the run, and refuses a chord it cannot honour or a tag no face has, before anything is meshed.
//!
//! The chord bounds the surface mesh (`rumi-mesh-surf`'s `chord_by_face.rs` holds each face to it exactly); the volume
//! stage may give a wall quad its other diagonal within `MESH_ANGLE` (spec E4-09), which split to recover holds to the
//! chord on a face that is not bonded (#3364, `volume_chord.rs`), so here a face given a finer chord is tested denser
//! and with a worst sag below the default's.
//!
//! oracle: closed-form cylinder: a boundary triangle's sag at its centroid is R minus the centroid's distance from the
//! axis (spec E4-05's chord test); property `rumi-validate` checkers; spec E2-04 (a run of the same inputs is the same
//! run)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::Error;
use rumi_core::tolerance::{COINCIDENT, DistTol, IMPORT_BOOLEAN};
use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{
    Chords, Order, Spec, mesh_parts_run, mesh_parts_run_chords, mesh_step_chords,
};
use rumi_parts::{PartSpec, Ring, axis_frame};
use rumi_validate::{Check, Validate};

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn chord(v: f64) -> DistTol {
    DistTol::new(mm(v))
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A ring of bore 9 and outside 12 mm, 2.5 mm long, from `z`.
fn ring(name: &str, z: f64) -> Ring {
    Ring {
        name: name.into(),
        frame: rumi_parts::Frame {
            origin: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(z),
            },
            ..axis_frame()
        },
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(2.5),
    }
}

fn spacer() -> PartSpec {
    PartSpec::Spacer(ring("spacer", 0.0))
}

/// The largest of R minus the distance of a boundary triangle's centroid from the z axis, over `tag`'s triangles.
fn worst_sag(m: &VolumeMesh, tag: &str, radius: f64) -> f64 {
    m.boundary[tag]
        .iter()
        .map(|t| {
            let c = [0, 1].map(|k| {
                t.iter()
                    .map(|&i| [m.nodes[i].x.value(), m.nodes[i].y.value()][k])
                    .sum::<f64>()
                    / 3.0
            });
            radius - c[0].hypot(c[1])
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

fn valid(m: &VolumeMesh) {
    let report = m.validate();
    assert!(
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
        "{report}"
    );
}

/// Whether `root` holds nothing: no run, no partial run, no file (it may not exist).
fn empty(root: &Path) -> bool {
    walk(root).is_empty() && std::fs::read_dir(root).map_or(true, |mut d| d.next().is_none())
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.flatten()
        .flat_map(|e| {
            let p = e.path();
            if p.is_dir() { walk(&p) } else { vec![p] }
        })
        .collect()
}

/// Given the spacer at 1 mm; when its outside alone is given a chord of 0.001 mm; then the outside has more boundary
/// triangles than at the default and a smaller worst sag at a centroid, the mesh passes every check,
/// the run's `params.json` records the chord by tag, the same request is the same run (a hit), and the default request
/// is another run whose `params.json` names no chord (so a run made before B2 is still found).
#[test]
fn a_face_given_a_finer_chord_by_tag_is_denser_and_its_run_records_it() {
    let root = scratch("chord_override_by_tag");
    let (base_run, base) =
        mesh_parts_run(&[spacer()], mm(1.0), Order::Linear, &root).expect("the default");
    let fine = Chords {
        default: None,
        by_tag: BTreeMap::from([("spacer:outer".to_string(), chord(0.001))]),
    };
    let (run, m) = mesh_parts_run_chords(&[spacer()], mm(1.0), Order::Linear, &fine, &root)
        .expect("the outside at 0.001 mm");
    valid(&m);
    let (n0, n1) = (
        base.boundary["spacer:outer"].len(),
        m.boundary["spacer:outer"].len(),
    );
    assert!(
        n1 > n0,
        "the outside: {n1} triangles at 0.001 mm, {n0} at the default"
    );
    let (s0, s1) = (
        worst_sag(&base, "spacer:outer", 12.0),
        worst_sag(&m, "spacer:outer", 12.0),
    );
    assert!(
        s1 < s0,
        "the outside's worst sag {s1:e} mm at 0.001 mm, {s0:e} mm at the default"
    );

    let params = std::fs::read_to_string(run.dir.join("params.json")).unwrap();
    assert!(
        params.contains(r#""chord_by_tag":[{"chord_mm":0.001,"tag":"spacer:outer"}]"#),
        "{params}"
    );
    let base_params = std::fs::read_to_string(base_run.dir.join("params.json")).unwrap();
    assert!(!base_params.contains("chord"), "{base_params}");
    assert_ne!(run.id, base_run.id);
    let (again, _) =
        mesh_parts_run_chords(&[spacer()], mm(1.0), Order::Linear, &fine, &root).expect("again");
    assert!(again.hit, "the same chords are the same run");
    assert_eq!(again.id, run.id);
}

/// Given the spacer at 1 mm; when every face is given a chord of 0.002 mm (finer than `MESH_CHORD`, "Allow finer");
/// then both cylinders are denser than at the default with a smaller worst sag, and the run records `chord_mm`.
#[test]
fn a_finer_default_chord_tightens_every_curved_face() {
    let root = scratch("chord_override_default");
    let (_, base) =
        mesh_parts_run(&[spacer()], mm(1.0), Order::Linear, &root).expect("the default");
    let fine = Chords {
        default: Some(chord(0.002)),
        by_tag: BTreeMap::new(),
    };
    let (run, m) = mesh_parts_run_chords(&[spacer()], mm(1.0), Order::Linear, &fine, &root)
        .expect("every face at 0.002 mm");
    valid(&m);
    for (tag, r) in [("spacer:outer", 12.0), ("spacer:inner", 9.0)] {
        let (n0, n1) = (base.boundary[tag].len(), m.boundary[tag].len());
        assert!(
            n1 > n0,
            "{tag}: {n1} triangles at 0.002 mm, {n0} at the default"
        );
        let (s0, s1) = (worst_sag(&base, tag, r), worst_sag(&m, tag, r));
        assert!(
            s1 < s0,
            "{tag}: worst sag {s1:e} mm at 0.002 mm, {s0:e} mm at the default"
        );
    }
    let params = std::fs::read_to_string(run.dir.join("params.json")).unwrap();
    assert!(params.contains(r#""chord_mm":0.002"#), "{params}");
}

/// Given the spacer; when a chord is given for a tag no face of the request has; then the run is `Failed` `chord`
/// naming the tag, and no run holds a mesh: a mistyped tag never silently gets the default.
#[test]
fn a_chord_for_a_tag_no_face_has_is_failed_and_leaves_no_run() {
    let root = scratch("chord_override_unknown_tag");
    let typo = Chords {
        default: None,
        by_tag: BTreeMap::from([("spacer:outter".to_string(), chord(0.005))]),
    };
    let e = mesh_parts_run_chords(&[spacer()], mm(1.0), Order::Linear, &typo, &root)
        .expect_err("an unknown tag is refused");
    assert!(
        matches!(&e, Error::Failed { what: "chord", detail } if detail.contains("spacer:outter")),
        "{e:?}"
    );
    assert!(empty(&root), "a refused request touched the runs root");
}

/// Given the spacer at 1 mm; when a chord is not finite, not above zero, or over the size (where it cannot bind),
/// given for every face or for a tag; then each is `Failed` `chord` before anything is meshed.
#[test]
fn a_chord_not_finite_not_above_zero_or_over_the_size_is_failed() {
    let root = scratch("chord_override_bad_values");
    for bad in [0.0, -0.01, f64::NAN, f64::INFINITY, 1.5] {
        for chords in [
            Chords {
                default: Some(chord(bad)),
                by_tag: BTreeMap::new(),
            },
            Chords {
                default: None,
                by_tag: BTreeMap::from([("spacer:inner".to_string(), chord(bad))]),
            },
        ] {
            let e = mesh_parts_run_chords(&[spacer()], mm(1.0), Order::Linear, &chords, &root)
                .expect_err("refused");
            assert!(
                matches!(&e, Error::Failed { what: "chord", .. }),
                "{bad}: {e:?}"
            );
        }
    }
    assert!(empty(&root), "a refused request touched the runs root");
}

/// Given a spacer and a retainer bonded end to end; when the retainer's outside alone is given 0.002 mm, so the
/// bonded annulus's outer rim is sampled at two chords (the spacer's outside at the default, the retainer's finer);
/// then the two parts mesh into one Tet10 mesh that passes every check: the bonded faces take the smallest chord among
/// themselves and the faces next to them, so both parts sample the rim alike and the overlay bonds them; the bonded ends
/// carry no tag; and the retainer's outside is denser, with a smaller worst sag, than in the pair meshed at the default.
#[test]
fn two_bonded_parts_with_different_chords_mesh_as_one_tet10() {
    let root = scratch("chord_override_bonded");
    let specs = [
        PartSpec::Spacer(ring("spacer", 0.0)),
        PartSpec::Retainer(ring("retainer", 2.5)),
    ];
    let chords = Chords {
        default: None,
        by_tag: BTreeMap::from([("retainer:outer".to_string(), chord(0.002))]),
    };
    let (_, base) =
        mesh_parts_run(&specs, mm(1.0), Order::Quadratic, &root).expect("the default pair");
    let (_, m) = mesh_parts_run_chords(&specs, mm(1.0), Order::Quadratic, &chords, &root)
        .expect("two parts at two chords");
    let tag = "retainer:outer";
    let (n0, n1) = (base.boundary[tag].len(), m.boundary[tag].len());
    assert!(
        n1 > n0,
        "{tag}: {n1} triangles at 0.002 mm, {n0} at the default"
    );
    let (s0, s1) = (worst_sag(&base, tag, 12.0), worst_sag(&m, tag, 12.0));
    assert!(
        s1 < s0,
        "{tag}: worst sag {s1:e} mm at 0.002 mm, {s0:e} mm at the default"
    );
    valid(&m);
    assert_eq!(m.tet_mids.len(), m.tets.len());
    for bonded in ["spacer:end1", "retainer:end0"] {
        assert!(!m.boundary.contains_key(bonded), "{bonded} is not bonded");
    }
}

/// Given the spacer and retainer bonded end to end at 1 mm, the retainer's outside at 0.002 mm and the spacer's bore at
/// a coarse 0.05 mm, far from the rim; when they are meshed Tet10; then every mid node of an edge where the two parts'
/// outsides meet (the bonded annulus's outer rim, a circle of radius 12 mm at z = 2.5 mm) is on that circle: the rim is
/// sampled at the bonded faces' chord, and the bound for its edges is twice the smallest chord of their own faces, not
/// loosened or tightened by the coarse bore (the user's "Per-edge bound", 2026-12-16).
/// oracle: closed-form a circle's point nearest a chord's midpoint is at its radius, in its plane
#[test]
fn the_mid_nodes_of_a_bonded_rim_go_on_its_circle_whatever_the_chords_elsewhere() {
    let root = scratch("chord_override_rim");
    let specs = [
        PartSpec::Spacer(ring("spacer", 0.0)),
        PartSpec::Retainer(ring("retainer", 2.5)),
    ];
    let chords = Chords {
        default: None,
        by_tag: BTreeMap::from([
            ("retainer:outer".to_string(), chord(0.002)),
            ("spacer:inner".to_string(), chord(0.05)),
        ]),
    };
    let (_, m) = mesh_parts_run_chords(&specs, mm(1.0), Order::Quadratic, &chords, &root)
        .expect("two parts at three chords");
    valid(&m);
    let key = |a: usize, b: usize| (a.min(b), a.max(b));
    let mut tags: BTreeMap<(usize, usize), Vec<&str>> = BTreeMap::new();
    for (tag, tris) in &m.boundary {
        for t in tris {
            for [a, b] in [[0, 1], [1, 2], [2, 0]] {
                tags.entry(key(t[a], t[b])).or_default().push(tag);
            }
        }
    }
    let mut rim = 0;
    let on = COINCIDENT.length().value();
    for (t, mids) in m.boundary["retainer:outer"]
        .iter()
        .zip(&m.boundary_mids["retainer:outer"])
    {
        for (e, [a, b]) in [[0, 1], [1, 2], [2, 0]].into_iter().enumerate() {
            if !tags[&key(t[a], t[b])].contains(&"spacer:outer") {
                continue;
            }
            rim += 1;
            let p = m.nodes[mids[e]];
            let (x, y, z) = (p.x.value(), p.y.value(), p.z.value());
            let r = x.hypot(y);
            assert!(
                (r - 12.0).abs() <= on && (z - 2.5).abs() <= on,
                "a rim mid node at radius {r} mm, z {z} mm"
            );
        }
    }
    assert!(rim > 0, "no edge where the two outsides meet");
}

/// Given `two_slab.step` (two solids, so tags `brep:<k>:<i>`) at 5 mm; when a tag of its default mesh is given a chord,
/// and then a tag it does not have; then the first meshes and its run records the tag, and the second is `Failed`
/// `chord` naming it.
#[test]
fn a_step_face_tag_is_resolved_and_an_unknown_one_is_failed() {
    let root = scratch("chord_override_step");
    let step = root.join("two_slab.step");
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step"),
        &step,
    )
    .unwrap();
    let spec = Spec {
        max_edge: mm(5.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let none = Chords::default();
    let (_, base) = mesh_step_chords(&step, &spec, &[], Order::Linear, &none, &root.join("runs"))
        .expect("the default");
    let tag = base.boundary.keys().next().expect("a tag").clone();
    let given = Chords {
        default: None,
        by_tag: BTreeMap::from([(tag.clone(), chord(0.004))]),
    };
    let (run, m) = mesh_step_chords(&step, &spec, &[], Order::Linear, &given, &root.join("runs"))
        .expect("a known tag");
    valid(&m);
    let params = std::fs::read_to_string(run.dir.join("params.json")).unwrap();
    assert!(params.contains(&format!(r#""tag":"{tag}""#)), "{params}");
    let unknown = Chords {
        default: None,
        by_tag: BTreeMap::from([("brep:9:99".to_string(), chord(0.004))]),
    };
    let fresh = root.join("fresh");
    let e = mesh_step_chords(&step, &spec, &[], Order::Linear, &unknown, &fresh)
        .expect_err("an unknown tag");
    assert!(
        walk(&fresh).is_empty(),
        "a refused STEP request left a file under its runs root"
    );
    assert!(
        matches!(&e, Error::Failed { what: "chord", detail } if detail.contains("brep:9:99")),
        "{e:?}"
    );
}
