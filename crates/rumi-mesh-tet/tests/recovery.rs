//! Plan #1310 O2: `recover` returns a conforming mesh of the bar's surface with no Steiner point; its
//! boundary is the surface's as patches (ADR-0040: outline, plane, tag and area per face).
//!
//! oracle: property Cheng, Dey and Shewchuk 2012, ch. 5, with `rumi-validate`'s checkers
//! fixture fixtures/step/bar.step
//!
//! Plan #1310 O3: each solid of the triplet and the Cooke recovers under the Steiner policy (Cooke solid 4
//! excepted until #2635, ADR-0052): every `opt:` tag protected; a Steiner point goes on an unprotected edge first,
//! and a protected tag is the last resort (ADR-0038),
//! so each reported point is a node of a boundary triangle of its tag. The replay applies
//! `Recovered`'s pre-flips to the input surface (ADR-0039, only edges inside a protected tag), checking each (surface edge of two triangles of
//! its tag, the quad's other diagonal, the hull's side by `orient3d`), then replays the Steiner points per patch
//! (ADR-0040, spec E4-07 step 6; `surface::replay_patches`) and compares the patches of `r.mesh.boundary` by tag,
//! outline, plane and area; the flip counts per solid and per tag are printed.
//! oracle: property as O2; fixture fixtures/step/triplet.faces.json, fixtures/step/Cooke Triplet Barrel Demo.faces.json
//!
//! Plan #1310 #1709: helper tests of `surface::replay_patches`, the per-patch replay (ADR-0040) that O3 uses since #1710.
//! oracle: closed-form, a 10 mm square in z = 0 with its corners and Steiner points written out by hand

mod surface;

use std::collections::{BTreeMap, BTreeSet};

use rumi_core::tolerance::DistTol;
use rumi_core::units::{Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_surf::{Params, mesh};
use rumi_mesh_tet::{Steiner, recover};
use rumi_validate::Validate;

use surface::{apply_flips, rename_opt, replay_patches};

fn bar() -> SurfaceMesh {
    let (_, mut surfaces) = surface::read("bar");
    assert_eq!(surfaces.len(), 1, "the bar is one solid");
    surfaces.remove(0)
}

#[test]
fn bar_reads_as_one_solid_of_six_tags() {
    let s = bar();
    assert_eq!(s.boundary.len(), 6);
    assert_eq!(s.nodes.len(), 8);
    assert_eq!(s.boundary.values().map(Vec::len).sum::<usize>(), 12);
    let used: BTreeSet<usize> = s.boundary.values().flatten().flatten().copied().collect();
    assert_eq!(used.len(), s.nodes.len(), "every node is in a triangle");
}

#[test]
fn bar_recovers_without_steiner_points() {
    let s = bar();
    let r = recover(&s, &[]).expect("the bar recovers");
    let report = r.mesh.validate();
    assert!(report.is_pass(), "{:?}", report.violations());
    assert!(r.steiner.is_empty(), "{:?}", r.steiner);
    // ADR-0040: a triangle inside a patch is the store's, so each face is compared as a patch (outline, plane, area).
    replay_patches(&s, &s.boundary, &[], &r.mesh.boundary);
}

#[test]
fn the_triplet_probes_rename_six_distinct_keys() {
    let (model, mut surfaces) = surface::read("triplet");
    let renamed = rename_opt("triplet", &model, &mut surfaces);
    assert_eq!(renamed.len(), 6);
    let distinct: BTreeSet<_> = renamed.iter().map(|r| (r.solid, r.from.as_str())).collect();
    assert_eq!(distinct.len(), 6, "{renamed:?}");
}

#[test]
fn the_cooke_probes_rename_four_distinct_keys() {
    let (model, mut surfaces) = surface::read("Cooke Triplet Barrel Demo");
    let renamed = rename_opt("Cooke Triplet Barrel Demo", &model, &mut surfaces);
    assert_eq!(renamed.len(), 4);
    let distinct: BTreeSet<_> = renamed.iter().map(|r| (r.solid, r.from.as_str())).collect();
    assert_eq!(distinct.len(), 4, "{renamed:?}");
}

/// Recovers every solid of `stem` with every `opt:` tag protected and checks it against the policy; prints
/// each solid's Steiner list.
fn recovers_under_the_policy(stem: &str) {
    recovers_solids(stem, |_| true);
}

/// `recovers_under_the_policy` for the solids of `stem` whose index `keep` accepts.
fn recovers_solids(stem: &str, keep: impl Fn(usize) -> bool) {
    let (model, mut surfaces) = surface::read(stem);
    rename_opt(stem, &model, &mut surfaces);
    for (k, s) in surfaces.iter().enumerate().filter(|(k, _)| keep(*k)) {
        let protected: Vec<&str> = s
            .boundary
            .keys()
            .map(String::as_str)
            .filter(|t| t.starts_with("opt:"))
            .collect();
        let r = recover(s, &protected).unwrap_or_else(|e| panic!("{stem} solid {k}: {e}"));
        // The surface as `recover` worked on it: step 1's planarize moved some nodes by at most `PLANAR_SNAP`, and
        // the patches of step 6.0 are those of the planarized nodes.
        let planar = SurfaceMesh {
            nodes: r.mesh.nodes[..s.nodes.len()].to_vec(),
            ..s.clone()
        };
        let (flipped, per_tag) = apply_flips(&planar, &r.flips);
        let edges: BTreeSet<[usize; 2]> = s
            .boundary
            .values()
            .flatten()
            .flat_map(|t| (0..3).map(|j| [t[j].min(t[(j + 1) % 3]), t[j].max(t[(j + 1) % 3])]))
            .collect();
        println!(
            "{stem} solid {k}: {} flips over {} edges, {} Steiner points",
            r.flips.len(),
            edges.len(),
            r.steiner.len()
        );
        for (tag, c) in &per_tag {
            println!("  flips on {tag}: {c}");
        }
        for (i, p) in r.steiner.iter().enumerate() {
            println!("  {i}: {:?} on {}", p.at, p.tag);
        }
        let report = r.mesh.validate();
        assert!(
            report.is_pass(),
            "{stem} solid {k}: {:?}",
            report.violations()
        );
        replay_patches(&planar, &flipped, &r.steiner, &r.mesh.boundary);
        let n = s.nodes.len();
        assert_eq!(
            r.mesh.nodes.len(),
            n + r.steiner.len(),
            "{stem} solid {k}: node count"
        );
        for (i, p) in r.steiner.iter().enumerate() {
            assert_eq!(
                r.mesh.nodes[n + i],
                p.at,
                "{stem} solid {k}: Steiner node {i}"
            );
        }
        // ADR-0038: a protected tag is the last resort, so a Steiner point may sit on an `opt:` tag; it must
        // be a node of a boundary triangle of the tag it reports.
        for (i, p) in r.steiner.iter().enumerate() {
            let node = n + i;
            assert!(
                r.mesh
                    .boundary
                    .get(&p.tag)
                    .is_some_and(|tris| tris.iter().any(|t| t.contains(&node))),
                "{stem} solid {k}: Steiner node {i} is in no triangle of {}",
                p.tag
            );
        }
        let on_opt = r
            .steiner
            .iter()
            .filter(|p| p.tag.starts_with("opt:"))
            .count();
        println!(
            "{stem} solid {k}: {on_opt} Steiner points on opt: tags, {} off",
            r.steiner.len() - on_opt
        );
    }
}

#[test]
fn triplet_solids_recover_under_the_policy() {
    recovers_under_the_policy("triplet");
}

#[test]
fn cooke_solids_recover_under_the_policy() {
    // Solid 4 is `cooke_solid_4_recovers_under_the_policy` (ADR-0052).
    recovers_solids("Cooke Triplet Barrel Demo", |k| k != 4);
}

#[test]
#[ignore = "#2635: recover runs away on this surface once plan #2278 is merged with main"]
fn cooke_solid_4_recovers_under_the_policy() {
    recovers_solids("Cooke Triplet Barrel Demo", |k| k == 4);
}

/// Plan #2746 O1: `recover` on `s` with every `opt:` tag protected returns `Ok`, `validate` passes, the patch
/// replay (`replay_patches`) accepts it, and a second call returns the same mesh.
fn recovers_checked(name: &str, s: &SurfaceMesh) {
    let protected: Vec<&str> = s
        .boundary
        .keys()
        .map(String::as_str)
        .filter(|t| t.starts_with("opt:"))
        .collect();
    let r = recover(s, &protected).unwrap_or_else(|e| panic!("{name}: {e}"));
    let report = r.mesh.validate();
    assert!(report.is_pass(), "{name}: {:?}", report.violations());
    let planar = SurfaceMesh {
        nodes: r.mesh.nodes[..s.nodes.len()].to_vec(),
        ..s.clone()
    };
    let (flipped, _) = apply_flips(&planar, &r.flips);
    replay_patches(&planar, &flipped, &r.steiner, &r.mesh.boundary);
    let again = recover(s, &protected).unwrap_or_else(|e| panic!("{name}, second call: {e}"));
    assert_eq!(r.mesh, again.mesh, "{name}: a second call differs");
    assert_eq!(
        format!("{:?}", (&r.flips, &r.steiner)),
        format!("{:?}", (&again.flips, &again.steiner)),
        "{name}: a second call differs"
    );
    println!("{name}: {} Steiner points", r.steiner.len());
}

#[test]
#[ignore = "#2753: recover ends in NoProgress on these three surfaces until plan #2746's fix (#1720) lands"]
fn frozen_cooke_4_surfaces_recover() {
    for chord in ["0.01", "0.0105", "0.011"] {
        let name = format!("cooke4-{chord}");
        recovers_checked(&name, &surface::read_dump(&name));
    }
}

#[test]
#[ignore = "#2753: recover ends in NoProgress at chord 0.01, 0.0105 and 0.011 until plan #2746's fix (#1720) lands"]
fn cooke_solid_4_recovers_at_eleven_chords() {
    let model = surface::read_model("Cooke Triplet Barrel Demo");
    let brep = &model.solids[4].brep;
    let solid = brep.solid_ids().next().unwrap();
    for chord in [
        0.005, 0.0075, 0.009, 0.0095, 0.01, 0.0105, 0.011, 0.0125, 0.015, 0.02, 0.03,
    ] {
        let params = Params {
            chord: DistTol::new(Length::new(chord)),
            ..Params::default()
        };
        let s = mesh(brep, solid, &params).unwrap_or_else(|e| panic!("chord {chord}: {e}"));
        recovers_checked(&format!("chord {chord}"), &s);
    }
}

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// A 10 mm square of tag `a` in z = 0, corners 0 to 3, split on the diagonal 0-2; node 4 is `extra`, if any (a Steiner point is node 4 when there is none).
fn square(extra: Option<Point3>) -> SurfaceMesh {
    SurfaceMesh {
        nodes: [
            pt(0.0, 0.0, 0.0),
            pt(10.0, 0.0, 0.0),
            pt(10.0, 10.0, 0.0),
            pt(0.0, 10.0, 0.0),
        ]
        .into_iter()
        .chain(extra)
        .collect(),
        boundary: BTreeMap::from([("a".to_string(), vec![[0, 1, 2], [0, 2, 3]])]),
        shells: vec![vec!["a".to_string()]],
        genus: vec![],
    }
}

fn on_a(tris: &[[usize; 3]]) -> BTreeMap<String, Vec<[usize; 3]>> {
    BTreeMap::from([("a".to_string(), tris.to_vec())])
}

fn steiner_at(x: f64, y: f64) -> Steiner {
    Steiner {
        at: pt(x, y, 0.0),
        tag: "a".to_string(),
    }
}

#[test]
fn replay_accepts_a_square_on_its_other_diagonal() {
    let s = square(None);
    replay_patches(&s, &s.boundary, &[], &on_a(&[[0, 1, 3], [1, 2, 3]]));
}

#[test]
fn replay_accepts_a_steiner_point_off_the_midpoint() {
    let s = square(None);
    let mesh = on_a(&[[0, 4, 2], [4, 1, 2], [0, 2, 3]]);
    replay_patches(&s, &s.boundary, &[steiner_at(3.0, 0.0)], &mesh);
}

#[test]
#[should_panic(expected = "Steiner point 0")]
fn replay_rejects_a_point_off_its_segment() {
    let s = square(None);
    let mesh = on_a(&[[0, 4, 2], [4, 1, 2], [0, 2, 3]]);
    replay_patches(&s, &s.boundary, &[steiner_at(3.0, 0.5)], &mesh);
}

#[test]
#[should_panic(expected = "outline")]
fn replay_rejects_a_changed_outline() {
    let s = square(None);
    replay_patches(&s, &s.boundary, &[steiner_at(3.0, 0.0)], &s.boundary);
}

#[test]
#[should_panic(expected = "area")]
fn replay_rejects_a_changed_area() {
    let s = square(Some(pt(5.0, 5.0, 1.0)));
    let mesh = on_a(&[[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]]);
    replay_patches(&s, &s.boundary, &[], &mesh);
}
