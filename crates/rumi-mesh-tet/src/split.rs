//! The split rounds of spec E4-08 step 1 (CR #3223): where the restoring step leaves interior faces that are not
//! locally Delaunay, every such face is pinned by walls, and some subsegment at one of the face pair's five nodes is
//! encroached. [`recover_split`] splits those subsegments at E4-07 step 6.1's point and recovers the split surface again,
//! round after round, until the restoring step leaves no face or the cap is reached. Encroachment is decided in `f64`,
//! as refinement decides it (spec E4-08, "The `f64` decision": it only chooses which point goes in).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rumi_mesh::SurfaceMesh;

use crate::recover::{Carried, Store, edge_tags, split_triangle};
use crate::segment::split_point;
use crate::{Recovered, Steiner, TetError, recover, restore};

/// `recover`, then, while the restoring step (spec E4-08 step 1) would leave interior faces that are not locally
/// Delaunay, a split round: each subsegment at a node of such a face pair that a vertex of the tets around either of its
/// ends strictly encroaches (inside its diametral ball) is split at E4-07 step 6.1's point (type-0 rule), and the
/// recovered surface with the splits is recovered again. At most `max_rounds` rounds; with none it is `recover`.
///
/// The result is the last round's [`Recovered`], except that `steiner` reports every point past the input's nodes, in
/// node order: each round's recovery points and split points (a split point takes the least tag of the subsegment's
/// triangles, as 6.1's does). `flips` are the last round's, on its surface.
///
/// # Errors
///
/// As [`recover`] for any round. `NotDelaunayAfterSplits { faces, rounds }` when faces are still left after a round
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
    loop {
        let mut r = recover(&work, protected)?;
        added.extend(r.steiner.iter().cloned());
        let (carried, segs) = stuck(&r);
        let faces = carried.faces;
        let next = if faces == 0 || round == max_rounds {
            None
        } else {
            split(&r, surface, &segs, &mut added)
        };
        match next {
            Some(w) => {
                work = w;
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
                // `stuck` restored this exact store on a copy; the restoring step is deterministic.
                r.restored = Some(carried);
                return Ok(r);
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The restoring steps run on this thread (a test counts them).
    pub(crate) static RESTORES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The restoring step (spec E4-08 step 1); every call of it goes through here so that a test can count them.
pub(crate) fn restoring(
    store: &mut Store,
    patches: &mut [crate::RecoveredPatch],
) -> restore::Restored {
    #[cfg(test)]
    RESTORES.with(|c| c.set(c.get() + 1));
    restore::restore(store, patches)
}

/// The restoring step on a copy of `r`'s store and patches (the copy, with its counts, is the first result: its `faces`
/// are those the step leaves) and the encroached subsegments at the nodes of those faces, sorted.
pub(crate) fn stuck(r: &Recovered) -> (Carried, BTreeSet<[u32; 2]>) {
    let (mut store, mut patches) = (r.store.clone(), r.patches.clone());
    let done = restoring(&mut store, &mut patches);
    let faces = done.faces;
    let segs = if faces == 0 {
        BTreeSet::new()
    } else {
        encroached(&store, &patches)
    };
    let carried = Carried {
        store,
        patches,
        flips: done.flips,
        faces,
    };
    (carried, segs)
}

/// The encroached subsegments at the nodes of the faces a restored `store` still has not locally Delaunay.
fn encroached(store: &Store, patches: &[crate::RecoveredPatch]) -> BTreeSet<[u32; 2]> {
    let tri = &store.tri;
    // The subsegments: per patch, the edges one of its triangles uses.
    let mut segs: HashSet<[u32; 2]> = HashSet::new();
    for p in patches {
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
    let bad = restore::violations(store);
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
    near.into_iter()
        .filter(|e| {
            e.iter()
                .filter_map(|v| around.get(v))
                .flatten()
                .any(|&q| !e.contains(&q) && encroaches(*e, q))
        })
        .collect()
}

/// The surface of `r` (its nodes, its patches per tag, `input`'s shells and genus) with each of `segs` split at E4-07
/// step 6.1's point, the points appended to `added`; `None` when no subsegment can be split (no point off its ends).
fn split(
    r: &Recovered,
    input: &SurfaceMesh,
    segs: &BTreeSet<[u32; 2]>,
    added: &mut Vec<Steiner>,
) -> Option<SurfaceMesh> {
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
        added.push(Steiner { at, tag });
        any = true;
    }
    any.then_some(next)
}
