//! The split rounds of spec E4-08 step 1 (CR #3223): where the restoring step leaves interior faces that are not
//! locally Delaunay, every such face is pinned by walls, and some subsegment at one of the face pair's five nodes is
//! encroached. [`recover_split`] splits those subsegments at E4-07 step 6.1's point and recovers the split surface again,
//! round after round, until the restoring step leaves no face or the cap is reached. Encroachment is decided in `f64`,
//! as refinement decides it (spec E4-08, "The `f64` decision": it only chooses which point goes in).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rumi_core::Point3;
use rumi_core::tolerance::FACET_SPLIT_ROUNDS;
use rumi_mesh::SurfaceMesh;

use crate::patch::{Patches, patches};
use crate::recover::recover_carried;
use crate::recover::{edge_tags, split_triangle};
use crate::segment::split_point;
use crate::{Recovered, Steiner, TetError, restore};

/// `recover`, then, while the restoring step (spec E4-08 step 1) would leave interior faces that are not locally
/// Delaunay, a split round: each subsegment at a node of such a face pair that a vertex of the tets around either of its
/// ends strictly encroaches (inside its diametral ball) is split at E4-07 step 6.1's point (type-0 rule), and the
/// recovered surface with the splits is recovered again. At most `max_rounds` rounds; with none it is `recover`.
///
/// A patch that recovery refuses (`UnrecoverableFacet`, E4-07 step 6.2 (5), CR #3294) takes a facet round first: the
/// outline subsegments of that patch that a node of the surface strictly encroaches are split at 6.1's point (type-0
/// rule), the carried patches split with them (ADR-0056), and the split surface is recovered again; at most
/// `FACET_SPLIT_ROUNDS` facet rounds, which do not count against `max_rounds`.
///
/// The result is the last round's [`Recovered`], except that `steiner` reports every point past the input's nodes, in
/// node order: each round's recovery points and split points (a split point takes the least tag of the subsegment's
/// triangles, as 6.1's does). `flips` are the last round's, on its surface.
///
/// # Errors
///
/// As [`recover`](crate::recover()) for any round: `UnrecoverableFacet` when the refused patch has no encroached outline subsegment, or
/// after `FACET_SPLIT_ROUNDS` facet rounds. `NotDelaunayAfterSplits { faces, rounds }` when faces are still left after a round
/// and either `max_rounds` rounds have run or no subsegment can be split. With no round made, faces left are not an
/// error here: `refine` refuses them (`NotDelaunay`).
pub fn recover_split(
    surface: &SurfaceMesh,
    protected: &[&str],
    max_rounds: usize,
) -> Result<Recovered, TetError> {
    let mut work = surface.clone();
    // The points of `work` past the input's nodes, in node order.
    let mut added: Vec<Steiner> = Vec::new();
    let mut round = 0;
    // Step 6.0's patches, carried from round to round as within one (ADR-0056).
    let mut carried: Option<Patches> = None;
    let mut facet_rounds = 0;
    loop {
        // The patches this recovery starts from, kept for a facet round (E4-07 step 6.2 (5)); with none carried they are
        // computed from `work` again, as recovery computes them.
        let kept = carried.clone();
        let mut r = match recover_carried(&work, protected, carried.take()) {
            Err(TetError::UnrecoverableFacet { nodes, tag })
                if facet_rounds < FACET_SPLIT_ROUNDS =>
            {
                let start = kept.unwrap_or_else(|| patches(&work));
                match facet_split(&mut work, start, &nodes, &tag, &mut added) {
                    Some(p) => {
                        carried = Some(p);
                        facet_rounds += 1;
                        continue;
                    }
                    None => return Err(TetError::UnrecoverableFacet { nodes, tag }),
                }
            }
            r => r?,
        };
        added.extend(r.steiner.iter().cloned());
        let (faces, segs) = stuck(&r);
        let next = if faces == 0 || round == max_rounds {
            None
        } else {
            split(&r, surface, &segs, &mut added)
        };
        match next {
            Some((w, p)) => {
                work = w;
                carried = Some(p);
                round += 1;
            }
            None if faces > 0 && round > 0 => {
                return Err(TetError::NotDelaunayAfterSplits {
                    faces,
                    rounds: round,
                });
            }
            None => {
                r.steiner = added;
                return Ok(r);
            }
        }
    }
}

/// E4-07 step 6.2 (5) (CR #3294): the outline subsegments of `outline` that a node of `nodes` strictly encroaches
/// (inside the diametral ball: (p - a) . (p - b) < 0, decided in `f64` as E4-08's "The `f64` decision"), in outline
/// order.
fn encroached_outline(nodes: &[Point3], outline: &[[usize; 2]]) -> Vec<[usize; 2]> {
    let xyz = |q: &Point3| [q.x.value(), q.y.value(), q.z.value()];
    outline
        .iter()
        .copied()
        .filter(|&[a, b]| {
            let (pa, pb) = (xyz(&nodes[a]), xyz(&nodes[b]));
            nodes.iter().enumerate().any(|(i, q)| {
                let pq = xyz(q);
                i != a
                    && i != b
                    && (0..3)
                        .map(|k| (pq[k] - pa[k]) * (pq[k] - pb[k]))
                        .sum::<f64>()
                        < 0.0
            })
        })
        .collect()
}

/// A facet round on `work` (E4-07 step 6.2 (5)): the patch of `start` with tag `tag` holding the triangle `nodes`
/// (sorted) has each outline subsegment a node encroaches split at 6.1's point, `work` and `start` split with it and
/// the points appended to `added`. `None` when the patch is not found or no subsegment is encroached or can be split.
fn facet_split(
    work: &mut SurfaceMesh,
    mut start: Patches,
    nodes: &[usize; 3],
    tag: &str,
    added: &mut Vec<Steiner>,
) -> Option<Patches> {
    let sorted = |t: [usize; 3]| {
        let mut k = t;
        k.sort_unstable();
        k
    };
    let outline = start
        .patches
        .iter()
        .find(|p| p.tag == tag && p.triangles.iter().any(|&t| sorted(t) == *nodes))?
        .outline
        .clone();
    let mut any = false;
    for [a, b] in encroached_outline(&work.nodes, &outline) {
        let Some(at) = split_point(&work.nodes, [a, b], None) else {
            continue;
        };
        let t = edge_tags(work, a as u32, b as u32)
            .into_iter()
            .next()
            .unwrap_or_default()
            .to_string();
        let m = work.nodes.len();
        work.nodes.push(at);
        for tris in work.boundary.values_mut() {
            *tris = tris
                .iter()
                .flat_map(|&t| split_triangle(t, a, b, m))
                .collect();
        }
        start.split(a, b, m);
        added.push(Steiner { at, tag: t });
        any = true;
    }
    any.then_some(start)
}

/// The faces the restoring step leaves on `r` (on a copy) and the encroached subsegments at their nodes, sorted.
fn stuck(r: &Recovered) -> (usize, BTreeSet<[u32; 2]>) {
    let (mut store, mut patches) = (r.store.clone(), r.patches.clone());
    let faces = restore::restore(&mut store, &mut patches).faces;
    if faces == 0 {
        return (0, BTreeSet::new());
    }
    let tri = &store.tri;
    // The subsegments: per patch, the edges one of its triangles uses.
    let mut segs: HashSet<[u32; 2]> = HashSet::new();
    for p in &patches {
        let mut uses: HashMap<[u32; 2], usize> = HashMap::new();
        for t in &p.triangles {
            for k in 0..3 {
                let (a, b) = (t[k] as u32, t[(k + 1) % 3] as u32);
                *uses.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        segs.extend(uses.into_iter().filter(|&(_, n)| n == 1).map(|(e, _)| e));
    }
    // The five nodes of each stuck face pair.
    let bad = restore::violations(&store);
    let mut five: HashSet<u32> = HashSet::new();
    for &(t, i) in &bad {
        let tv = tri.tets[t as usize].v;
        five.extend(tv);
        five.extend(tri.tets[tri.tets[t as usize].adj[i] as usize].v);
    }
    let near: Vec<[u32; 2]> = segs
        .into_iter()
        .filter(|e| five.contains(&e[0]) || five.contains(&e[1]))
        .collect();
    // The vertices of the tets around each end of those subsegments.
    let ends: HashSet<u32> = near.iter().flatten().copied().collect();
    let mut around: HashMap<u32, Vec<u32>> = HashMap::new();
    for t in tri.tets.iter().filter(|t| !t.is_ghost()) {
        for &v in &t.v {
            if ends.contains(&v) {
                around.entry(v).or_default().extend(t.v);
            }
        }
    }
    let xyz = |v: u32| {
        let q = tri.points[v as usize];
        [q.x.value(), q.y.value(), q.z.value()]
    };
    let encroaches = |[a, b]: [u32; 2], p: u32| {
        let (pa, pb, pp) = (xyz(a), xyz(b), xyz(p));
        (0..3)
            .map(|k| (pp[k] - pa[k]) * (pp[k] - pb[k]))
            .sum::<f64>()
            < 0.0
    };
    let out = near
        .into_iter()
        .filter(|e| {
            e.iter()
                .filter_map(|v| around.get(v))
                .flatten()
                .any(|&q| !e.contains(&q) && encroaches(*e, q))
        })
        .collect();
    (faces, out)
}

/// The surface of `r` (its nodes, its patches per tag, `input`'s shells and genus) with each of `segs` split at E4-07
/// step 6.1's point, the points appended to `added`, and `r`'s carried patches split the same way (ADR-0056); `None`
/// when no subsegment can be split (no point off its ends).
fn split(
    r: &Recovered,
    input: &SurfaceMesh,
    segs: &BTreeSet<[u32; 2]>,
    added: &mut Vec<Steiner>,
) -> Option<(SurfaceMesh, Patches)> {
    let mut carried = r.carried.clone();
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for p in &r.patches {
        boundary
            .entry(p.tag.clone())
            .or_default()
            .extend(p.triangles.iter().copied());
    }
    let mut next = SurfaceMesh {
        nodes: r.mesh.nodes.clone(),
        boundary,
        shells: input.shells.clone(),
        genus: input.genus.clone(),
    };
    let mut any = false;
    for &[a, b] in segs {
        let Some(at) = split_point(&next.nodes, [a as usize, b as usize], None) else {
            continue;
        };
        let tag = edge_tags(&next, a, b)
            .into_iter()
            .next()
            .unwrap_or_default()
            .to_string();
        let m = next.nodes.len();
        next.nodes.push(at);
        for tris in next.boundary.values_mut() {
            *tris = tris
                .iter()
                .flat_map(|&t| split_triangle(t, a as usize, b as usize, m))
                .collect();
        }
        carried.split(a as usize, b as usize, m);
        added.push(Steiner { at, tag });
        any = true;
    }
    any.then_some((next, carried))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Length, Point3};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Given a tetrahedron's surface, each face its own tag and so its own patch; when a split round splits its edge
    /// 0-1; then the patches carried to the next round are the four faces, the two that held 0-1 each in two halves, and
    /// the segments are the six edges with 0-1 replaced by its halves: the edge from the point to the far vertex of each
    /// split face is inside that face's patch, not a segment.
    /// oracle: closed-form ADR-0056, decision 1: each half of a split triangle joins its parent's patch, whose outline is
    /// updated in place
    #[test]
    fn a_split_round_carries_each_half_in_its_parents_patch() {
        let surface = SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
            ],
            boundary: [
                ("a", [0, 2, 1]),
                ("b", [0, 1, 3]),
                ("c", [0, 3, 2]),
                ("d", [1, 2, 3]),
            ]
            .into_iter()
            .map(|(t, f)| (t.to_string(), vec![f]))
            .collect(),
            shells: vec![["a", "b", "c", "d"].map(String::from).to_vec()],
            genus: vec![0],
        };
        let r = crate::recover(&surface, &[]).expect("a tetrahedron recovers");
        assert_eq!(r.mesh.nodes.len(), 4, "no recovery point");
        let segs: BTreeSet<[u32; 2]> = [[0, 1]].into_iter().collect();
        let (next, carried) =
            split(&r, &surface, &segs, &mut Vec::new()).expect("0-1 is split at its midpoint");
        assert_eq!(next.nodes.len(), 5);
        assert_eq!(carried.patches.len(), 4, "one patch per face");
        for patch in &carried.patches {
            assert_eq!(
                patch.triangles, next.boundary[&patch.tag],
                "patch {}: its triangles are the face's",
                patch.tag
            );
        }
        let halves: Vec<usize> = carried
            .patches
            .iter()
            .map(|patch| patch.triangles.len())
            .collect();
        assert_eq!(halves, [2, 2, 1, 1], "faces a and b in halves");
        assert_eq!(
            carried.segments,
            [[0, 2], [0, 3], [0, 4], [1, 2], [1, 3], [1, 4], [2, 3]],
            "segments"
        );
    }

    /// Given a patch outline of three subsegments and five nodes: one strictly inside the diametral ball of 0-1, one on
    /// that ball's sphere and the others outside every ball; when the outline's encroached subsegments are taken (E4-07
    /// step 6.2 (5), CR #3294); then only 0-1 is, since a node on the sphere does not strictly encroach.
    /// oracle: closed-form a point p is strictly inside the diametral ball of a-b exactly when (p - a) . (p - b) < 0:
    /// node 2 gives -0.75, node 3 gives 0, and every other pair is positive or zero
    #[test]
    fn a_refused_patchs_split_subsegments_are_those_a_node_strictly_encroaches() {
        let nodes = [
            p(0.0, 0.0, 0.0),
            p(2.0, 0.0, 0.0),
            p(1.0, 0.5, 0.0),
            p(1.0, 1.0, 0.0),
            p(0.0, -5.0, 0.0),
        ];
        let outline = [[0, 1], [1, 4], [4, 0]];
        assert_eq!(encroached_outline(&nodes, &outline), vec![[0, 1]]);
    }

    /// Given a tetrahedron's surface, each face its own patch, whose base face `a` (0, 2, 1) has its vertex 2 inside the
    /// diametral ball of 0-1 and no other outline subsegment encroached; when `a` takes a facet round (E4-07 step 6.2
    /// (5), CR #3294); then 0-1 alone is split, on the segment, the point reported with the least tag of its faces, and
    /// the carried patches of `a` and `b` each hold two halves; and a tag with no patch takes no round.
    /// oracle: closed-form (p - a) . (p - b) for each node and outline subsegment: node 2 on 0-1 gives -0.75, node 3 on
    /// 0-1 gives 0.09, every other pair is positive; ADR-0056, decision 1: each half joins its parent's patch
    #[test]
    fn a_facet_round_splits_only_the_encroached_subsegment_and_carries_the_halves() {
        let mut work = SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(2.0, 0.0, 0.0),
                p(1.0, 0.5, 0.0),
                p(1.0, 0.3, 1.0),
            ],
            boundary: [
                ("a", [0, 2, 1]),
                ("b", [0, 1, 3]),
                ("c", [0, 3, 2]),
                ("d", [1, 2, 3]),
            ]
            .into_iter()
            .map(|(t, f)| (t.to_string(), vec![f]))
            .collect(),
            shells: vec![["a", "b", "c", "d"].map(String::from).to_vec()],
            genus: vec![0],
        };
        let mut added = Vec::new();
        let start = patches(&work);
        let carried = facet_split(&mut work, start, &[0, 1, 2], "a", &mut added)
            .expect("0-1 is encroached by node 2");
        assert_eq!(work.nodes.len(), 5);
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].tag, "a");
        let m = &work.nodes[4];
        assert_eq!((m.y.value(), m.z.value()), (0.0, 0.0), "on the segment 0-1");
        assert!(m.x.value() > 0.0 && m.x.value() < 2.0, "inside 0-1: {m:?}");
        let halves: Vec<(&str, usize)> = carried
            .patches
            .iter()
            .map(|patch| (patch.tag.as_str(), patch.triangles.len()))
            .collect();
        assert_eq!(halves, [("a", 2), ("b", 2), ("c", 1), ("d", 1)]);
        for patch in &carried.patches {
            assert_eq!(
                patch.triangles, work.boundary[&patch.tag],
                "patch {}",
                patch.tag
            );
        }
        let start = patches(&work);
        assert!(
            facet_split(&mut work, start, &[0, 1, 2], "z", &mut added).is_none(),
            "no patch z"
        );
    }

    /// The tetrahedron of the test above, its faces tagged by `tags`.
    fn tetrahedron(tags: [&str; 4]) -> SurfaceMesh {
        let faces = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
        let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
        for (t, f) in tags.into_iter().zip(faces) {
            boundary.entry(t.to_string()).or_default().push(f);
        }
        let shell: Vec<String> = boundary.keys().cloned().collect();
        SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(2.0, 0.0, 0.0),
                p(1.0, 0.5, 0.0),
                p(1.0, 0.3, 1.0),
            ],
            boundary,
            shells: vec![shell],
            genus: vec![0],
        }
    }

    /// Given the tetrahedron above, and a refused triangle [0, 1, 4] of patch `a` whose node 4 is a point the recovery
    /// added, which the facet round's surface does not have (NIST stc_10 ap242-e2's brep:52 under the thin-wall cap
    /// prototype: [167, 168, 191079], the surface holding 191,079 nodes); when `a` takes a facet round (E4-07 step 6.2
    /// (5)); then the patch is found by the triangle's nodes the surface has, 0 and 1, and the round is the one the
    /// triangle [0, 1, 2] takes: 0-1 split. And when two patches of the refused triangle's tag hold those nodes, which
    /// one was refused is not known, so no round is taken.
    /// oracle: closed-form only patch `a` of tag `a` holds both 0 and 1; with faces 0-2-1 and 0-3-2 both tagged `a`, two
    /// patches of `a` (two planes) hold both 0 and 2
    #[test]
    fn a_refused_triangle_holding_a_point_the_recovery_added_finds_its_patch_by_the_nodes_the_surface_has()
     {
        let mut work = tetrahedron(["a", "b", "c", "d"]);
        let mut added = Vec::new();
        let start = patches(&work);
        let carried = facet_split(&mut work, start, &[0, 1, 4], "a", &mut added)
            .expect("patch a holds 0 and 1, and 0-1 is encroached by node 2");
        let mut by_input = tetrahedron(["a", "b", "c", "d"]);
        let mut added_by_input = Vec::new();
        let start = patches(&by_input);
        let expected = facet_split(&mut by_input, start, &[0, 1, 2], "a", &mut added_by_input)
            .expect("0-1 is encroached by node 2");
        assert_eq!(work.nodes, by_input.nodes);
        assert_eq!(work.boundary, by_input.boundary);
        let triangles = |p: &Patches| {
            p.patches
                .iter()
                .map(|x| x.triangles.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(triangles(&carried), triangles(&expected));

        let mut two = tetrahedron(["a", "b", "a", "d"]);
        let start = patches(&two);
        assert_eq!(
            start.patches.iter().filter(|x| x.tag == "a").count(),
            2,
            "faces 0-2-1 and 0-3-2 are two planes"
        );
        assert!(
            facet_split(&mut two, start, &[0, 2, 4], "a", &mut Vec::new()).is_none(),
            "both patches of a hold 0 and 2"
        );
    }
}
