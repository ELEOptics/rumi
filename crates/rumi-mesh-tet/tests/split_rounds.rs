//! Row restore-flatten (CR #3223; spec E4-08 step 1, the split rounds): where the restoring step leaves interior faces
//! that are not locally Delaunay, `recover_split` splits the subsegments that pin a stuck face (CR #3419; with none,
//! the encroached ones at its nodes) at E4-07 step 6.1's point, and recovers again, at most `max_rounds` times; every point it adds, its own
//! and recovery's, is reported in `steiner`.
//!
//! oracle: property Cheng, Dey and Shewchuk 2012, ch. 4 (the Delaunay lemma): `refine_frozen` refuses with `NotDelaunay`
//! when the restoring step leaves a face, so a cap at the input's node count ends in `NodeCap` (or a mesh) exactly when
//! it left none, as in `refinement.rs`' `cooke_lens_1_is_restored`; fixture fixtures/repro/triplet-2816.txt (sha1 in
//! `fixtures/README.md`), whose `recover` leaves 4 such faces

mod surface;

use rumi_core::units::Point3;
use rumi_mesh::SurfaceMesh;
use rumi_mesh_tet::{
    DEFAULT_RADIUS_EDGE, Recovered, TetError, recover, recover_split, refine_frozen,
};

/// What the restoring step leaves: `None` when no face is left (the cap at the input's node count stops the
/// refinement, or nothing needed a point), `Some(faces)` when `refine_frozen` refuses with `NotDelaunay`.
fn left(r: &Recovered) -> Option<usize> {
    match refine_frozen(r, DEFAULT_RADIUS_EDGE, r.mesh.nodes.len()) {
        Ok(_) | Err(TetError::NodeCap { .. }) => None,
        Err(TetError::NotDelaunay { faces }) => Some(faces),
        Err(e) => panic!("refine_frozen: {e}"),
    }
}

fn bits(p: &Point3) -> [u64; 3] {
    [p.x.value(), p.y.value(), p.z.value()].map(f64::to_bits)
}

/// The input's nodes are where `recover` alone puts them (it may snap a node by up to `PLANAR_SNAP`, E4-07 step 1),
/// and the points past them are exactly the reported ones, in order, each a node of a boundary triangle of its tag.
fn reported(surface: &SurfaceMesh, plain: &Recovered, r: &Recovered) {
    let n0 = surface.nodes.len();
    let first = |r: &Recovered| r.mesh.nodes[..n0].iter().map(bits).collect::<Vec<_>>();
    assert_eq!(
        first(r),
        first(plain),
        "the input's nodes are not where recover puts them"
    );
    assert_eq!(
        r.mesh.nodes.len(),
        n0 + r.steiner.len(),
        "a point not reported"
    );
    for (i, s) in r.steiner.iter().enumerate() {
        assert_eq!(
            bits(&r.mesh.nodes[n0 + i]),
            bits(&s.at),
            "point {i} is not its node"
        );
        let tris = r
            .mesh
            .boundary
            .get(&s.tag)
            .unwrap_or_else(|| panic!("point {i}: no tag {}", s.tag));
        assert!(
            tris.iter().any(|t| t.contains(&(n0 + i))),
            "point {i} is on no triangle of its tag {}",
            s.tag
        );
    }
}

#[test]
fn triplet_2816_restores_after_split_rounds() {
    // oracle: property as the file's for `left`; measurement the point count, 2, is the pinning rule's (CR #3419,
    // ADR-0091): 1 split in each of 2 rounds, no recovery point; splitting every encroached subsegment took 3
    let surface = surface::read_dump("triplet-2816");
    let plain = recover(&surface, &[]).expect("recovers");
    assert_eq!(left(&plain), Some(4), "the fixture: recover leaves 4 faces");
    let r = recover_split(&surface, &[], 6).expect("recovers with split rounds");
    assert_eq!(left(&r), None, "the restoring step still leaves faces");
    reported(&surface, &plain, &r);
    assert_eq!(r.steiner.len(), 2, "points added");
}

/// Given the surface of NIST ftc_09 ap242-e1, whose curved faces are one-triangle patches, so that every mesh edge of theirs is a
/// subsegment; when its split rounds run; then only the pieces that pin a face are split, and no face is left.
/// oracle: property as the file's for `left`; measurement the point count, 17 where splitting every encroached subsegment at
/// a remaining face's nodes adds 55, is the scratch prototype's (2026-12-22)
#[test]
fn a_round_splits_the_pinning_subsegments_only() {
    let surface = surface::read_dump("ftc09-e1-acirc-16.9");
    let plain = recover(&surface, &[]).expect("recovers");
    assert!(left(&plain).is_some(), "the fixture: recover leaves faces");
    let r = recover_split(&surface, &[], 6).expect("recovers with split rounds");
    assert_eq!(left(&r), None, "the restoring step still leaves faces");
    reported(&surface, &plain, &r);
    assert_eq!(r.steiner.len(), 17, "points added");
}

#[test]
fn with_no_round_it_is_recover() {
    // oracle: metamorphic `recover_split` with no round allowed returns `recover`'s mesh, bit for bit
    let surface = surface::read_dump("triplet-2816");
    let plain = recover(&surface, &[]).expect("recovers");
    let r = recover_split(&surface, &[], 0).expect("recovers");
    assert_eq!(r.mesh, plain.mesh);
    assert_eq!(r.steiner, plain.steiner);
}

#[test]
fn the_round_cap_refuses_with_its_count() {
    // oracle: property spec E4-08 step 1 (CR #3223): faces still left after the last allowed round are refused with
    // the count of faces and of rounds; measurement the counts (2 rounds, 1 face after the first) are the scratch
    // prototype's on #3223
    let surface = surface::read_dump("triplet-2816");
    let e = recover_split(&surface, &[], 1).unwrap_err();
    assert_eq!(
        e,
        TetError::NotDelaunayAfterSplits {
            faces: 1,
            rounds: 1
        }
    );
    assert_eq!(
        e.to_string(),
        "1 interior faces are not locally Delaunay after 1 subsegment-split rounds"
    );
}

/// The surface dump in the harness format at `path` (`N` lines of three hex bit patterns, `T <tag> <a> <b> <c>`,
/// `S <tags>...`, `G <genus>`), as `scratch_restore` wrote it from the in-house mesher's input.
fn read_harness_dump(path: &str) -> SurfaceMesh {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut s = SurfaceMesh::default();
    for line in text.lines() {
        let w: Vec<&str> = line.split(' ').collect();
        let bits = |i: usize| {
            rumi_core::Length::new(f64::from_bits(u64::from_str_radix(w[i], 16).unwrap()))
        };
        match w[0] {
            "N" => s.nodes.push(Point3 {
                x: bits(1),
                y: bits(2),
                z: bits(3),
            }),
            "T" => s
                .boundary
                .entry(w[1].to_string())
                .or_default()
                .push([2, 3, 4].map(|i| w[i].parse().unwrap())),
            "S" => s
                .shells
                .push(w[1..].iter().map(|t| t.to_string()).collect()),
            "G" => s.genus.push(w[1].parse().unwrap()),
            other => panic!("{path}: unknown line kind {other:?}"),
        }
    }
    s
}

/// By hand, in release: nist ftc_08 ap242-e2's surface, a fetched-tier part (ADR-0034) whose dump is 20 MB and not
/// committed: `RUMI_FTC08_E2_SURF=<dump> cargo test --release -p rumi-mesh-tet --test split_rounds -- --ignored`.
#[test]
#[ignore = "#3223: by hand in release, on a fetched part's surface dump (RUMI_FTC08_E2_SURF)"]
fn ftc_08_e2_restores_after_split_rounds() {
    // oracle: property as the file's; on lane-10, recover leaves 1 face with 1 recovery point; the prototype measured 2 splits in
    // 1 round and no new recovery point (CR #3223), so 3 points in all (round 0's point stays a node of round 1's surface)
    let path = std::env::var("RUMI_FTC08_E2_SURF").expect("RUMI_FTC08_E2_SURF");
    let surface = read_harness_dump(&path);
    let plain = recover(&surface, &[]).expect("recovers");
    assert_eq!(left(&plain), Some(1), "lane-10: recover leaves 1 face");
    let r = recover_split(&surface, &[], 6).expect("recovers with split rounds");
    assert_eq!(left(&r), None, "the restoring step still leaves faces");
    reported(&surface, &plain, &r);
    assert_eq!(r.steiner.len(), 3, "points added");
}
