//! Plan #1310 O2: `recover` returns a conforming mesh of the bar's surface with no Steiner point; its
//! boundary equals the surface's per tag.
//!
//! oracle: property Cheng, Dey and Shewchuk 2012, ch. 5, with `rumi-validate`'s checkers
//! fixture fixtures/step/bar.step
//!
//! Plan #1310 O3: each solid of the triplet and the Cooke recovers under the Steiner policy: every `opt:` tag
//! protected; a Steiner point goes on an unprotected edge first, and a protected tag is the last resort
//! (ADR-0033), so each reported point is a node of a boundary triangle of its tag. The replay applies
//! `Recovered`'s pre-flips to the input surface (ADR-0034, only edges inside a protected tag), checking each (surface edge of two triangles of
//! its tag, the quad's other diagonal, the hull's side by `orient3d`), then refines by the Steiner points and
//! compares with `r.mesh.boundary` per tag; the flip counts per solid and per tag are printed.
//! oracle: property as O2; fixture fixtures/step/triplet.faces.json, fixtures/step/Cooke Triplet Barrel Demo.faces.json

mod surface;

use std::collections::BTreeSet;

use rumi_mesh::SurfaceMesh;
use rumi_mesh_tet::recover;
use rumi_validate::Validate;

use surface::{apply_flips, refine, rename_opt, tag_sets};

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
    assert_eq!(tag_sets(&r.mesh.boundary), tag_sets(&s.boundary));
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
    let (model, mut surfaces) = surface::read(stem);
    rename_opt(stem, &model, &mut surfaces);
    for (k, s) in surfaces.iter().enumerate() {
        let protected: Vec<&str> = s
            .boundary
            .keys()
            .map(String::as_str)
            .filter(|t| t.starts_with("opt:"))
            .collect();
        let r = recover(s, &protected).unwrap_or_else(|e| panic!("{stem} solid {k}: {e}"));
        let (flipped, per_tag) = apply_flips(s, &r.flips);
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
        let refined = refine(s, flipped, &r.steiner);
        assert_eq!(
            tag_sets(&r.mesh.boundary),
            tag_sets(&refined),
            "{stem} solid {k}: boundary is not the input flipped by the reported flips, then refined by the Steiner points"
        );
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
        // ADR-0033: a protected tag is the last resort, so a Steiner point may sit on an `opt:` tag; it must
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
#[ignore = "#1320: recover has no Steiner points until #1319"]
fn triplet_solids_recover_under_the_policy() {
    recovers_under_the_policy("triplet");
}

#[test]
#[ignore = "#1321: recover has no Steiner points until #1319"]
fn cooke_solids_recover_under_the_policy() {
    recovers_under_the_policy("Cooke Triplet Barrel Demo");
}
