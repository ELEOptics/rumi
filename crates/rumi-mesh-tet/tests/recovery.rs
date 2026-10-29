//! Plan #1310 O2: `recover` returns a conforming mesh of the bar's surface with no Steiner point; its
//! boundary equals the surface's per tag.
//!
//! oracle: property Cheng, Dey and Shewchuk 2012, ch. 5, with `rumi-validate`'s checkers
//! fixture fixtures/step/bar.step

mod surface;

use std::collections::{BTreeMap, BTreeSet};

use rumi_mesh::SurfaceMesh;
use rumi_mesh_tet::recover;
use rumi_validate::Validate;

/// The triangles of each tag as sets of sorted node triples.
fn tag_sets(boundary: &BTreeMap<String, Vec<[usize; 3]>>) -> BTreeMap<&str, BTreeSet<[usize; 3]>> {
    boundary
        .iter()
        .map(|(tag, tris)| {
            let set = tris
                .iter()
                .map(|t| {
                    let mut t = *t;
                    t.sort_unstable();
                    t
                })
                .collect();
            (tag.as_str(), set)
        })
        .collect()
}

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
#[ignore = "#1317: recover is not implemented until the carve lands"]
fn bar_recovers_without_steiner_points() {
    let s = bar();
    let r = recover(&s, &[]).expect("the bar recovers");
    let report = r.mesh.validate();
    assert!(report.is_pass(), "{:?}", report.violations());
    assert!(r.steiner.is_empty(), "{:?}", r.steiner);
    assert_eq!(tag_sets(&r.mesh.boundary), tag_sets(&s.boundary));
}
