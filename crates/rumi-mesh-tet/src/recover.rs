//! Boundary recovery: a conforming tetrahedral mesh of one solid's surface (spec E4-07, plan #1310).
//!
//! The Delaunay store of the surface's nodes, the patches of the working surface and their segments
//! (ADR-0040), segment recovery by flips and Steiner points on segments (Si's split point), facet recovery per
//! patch (flips for a patch of one triangle, else the cavity of the tets it crosses), then the carve: a flood
//! from the ghost shell. A surface that cannot be recovered gets a typed error.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rumi_core::tolerance::PLANAR_SNAP;
use rumi_core::{Length, Point3};
use rumi_mesh::{SurfaceMesh, VolumeMesh};
use rumi_predicates::{Orientation, orient3d};

use crate::TetError;
use crate::cavity::recover_facet;
use crate::flip::facet;
use crate::patch::{Patch, Patches};
use crate::segment::recover_segments_within;
use crate::triangulation::{INFINITE, TetId, Triangulation};

/// The flip bound per missing edge (spec E4-07 step 4): `FLIPS_PER_TET * k + FLIPS_BASE`, `k` the tets the
/// segment crosses at the start. Reaching it leaves the edge missing, so a flip cycle ends and never hangs.
const FLIPS_PER_TET: usize = 8;
const FLIPS_BASE: usize = 32;

/// The most flips or rounds for `tets` tets, here, in a cavity's growth (step 6.2) and in the restoring step (E4-08 step 1).
pub(crate) const fn flip_bound(tets: usize) -> usize {
    FLIPS_PER_TET * tets + FLIPS_BASE
}

/// A Steiner point added to make the surface conform.
#[derive(Debug, Clone, PartialEq)]
pub struct Steiner {
    /// Where the point is.
    pub at: Point3,
    /// The face tag of the edge it splits.
    pub tag: String,
}

/// One pre-flip of step 1 (spec E4-07, ADR-0039): the surface edge `old` shared by two triangles of one tag
/// became the quad's other diagonal `new`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flip {
    /// The removed edge, as a sorted pair of surface node indices.
    pub old: [usize; 2],
    /// The added edge, as a sorted pair of surface node indices.
    pub new: [usize; 2],
    /// The tag of the two triangles.
    pub tag: String,
}

/// One patch of the surface (spec E4-07 step 6.0, ADR-0040) and the triangles that now represent it in the mesh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredPatch {
    /// The face tag of the patch.
    pub tag: String,
    /// The node triples of the patch's facet in the mesh, wound outward as the surface's triangles were.
    pub triangles: Vec<[usize; 3]>,
}

/// The conforming mesh of a solid, the pre-flips it made, the Steiner points it needed and its patches.
#[derive(Debug, Clone)]
pub struct Recovered {
    /// Nodes: the surface's, then the Steiner points in insertion order. Its boundary is the surface after
    /// `flips`, then the splits of `steiner` (ADR-0039), each patch replaced by its triangles (ADR-0040).
    pub mesh: VolumeMesh,
    /// Every pre-flip in the order made; applying them in order to the input surface gives the surface the
    /// Steiner points then split. Empty when nothing flips. The geometry moves by the quad's sag.
    pub flips: Vec<Flip>,
    /// Every Steiner point in insertion order.
    pub steiner: Vec<Steiner>,
    /// Per patch of spec E4-07 step 6.0, in its order and after the splits, the tag and the triangles that now
    /// represent it (step 6.3). Their union is `mesh.boundary`.
    pub patches: Vec<RecoveredPatch>,
    /// The store before the carve (ghost shell and exterior tets) and the working surface's triangles; `carve`
    /// of it gives `mesh.tets`.
    pub(crate) store: Store,
    /// Step 6.0's patches as carried (ADR-0056): `patches` with each patch's plane and outline, for a later recovery of
    /// this one's surface to carry on rather than recompute (E4-08 step 1's split rounds).
    pub(crate) carried: Patches,
}

/// The pre-carve triangulation and the working surface's triangles of a [`Recovered`].
#[derive(Debug, Clone)]
pub(crate) struct Store {
    pub(crate) tri: Triangulation,
    pub(crate) tris: Vec<[u32; 3]>,
    /// The two walls of each quad of two patches the restoring step holds on its other diagonal, each (sorted node ids) by the other
    /// (spec E4-08 step 1).
    pub(crate) swapped: BTreeMap<[u32; 3], [u32; 3]>,
}

/// The region of every tet (spec E4-07).
pub(crate) const REGION: &str = "solid";

/// The conforming tetrahedral mesh of the solid bounded by `surface`, with a Steiner point on a face
/// whose tag is in `protected` only as the last resort. Tags are opaque strings.
///
/// The surface's nodes keep their indices, every tet is in region `"solid"` and the boundary is the
/// surface's triangles under their tags after the pre-flips of `flips` (spec E4-07 step 1, ADR-0039: a surface
/// edge shared by two triangles of one tag that is reflex seen from outside becomes the quad's other
/// diagonal, only for a tag in `protected`), a triangle a Steiner point split replaced by its halves, each
/// patch (spec step 6.0, ADR-0040) replaced by the triangles that represent it (step 6.3, `patches`): a patch
/// the store covers by another triangulation of its polygon is reported by that one, with the same outline,
/// plane, tag and area. Only a segment (a patch outline or an edge between two patches) is recovered as an
/// edge: by flips and, when they cannot, by a Steiner point at Si's split point on an unprotected segment first
/// and, when none is left, on a protected one as the last resort (ADR-0038); a patch is then recovered as one
/// facet with no point. `UnrecoverableEdge` only past the point cap, `UnrecoverableFacet` when the cavity of a
/// patch cannot be filled.
pub fn recover(surface: &SurfaceMesh, protected: &[&str]) -> Result<Recovered, TetError> {
    recover_carried_within(
        surface,
        protected,
        None,
        crate::DEFAULT_SEARCH_STEPS_PER_TET,
        &mut None,
    )
}

/// [`recover`], with step 6.0's patches `carried` from an earlier recovery whose surface `surface` is, split (ADR-0056:
/// a patch is computed once; a rounded Steiner point off its plane does not split it). `None` computes them.
/// `limit` is [`crate::SearchLimits::find_steps_per_tet`], for every search made here. `refused` gets the plane of the patch
/// that an `UnrecoverableFacet` is about.
pub(crate) fn recover_carried_within(
    surface: &SurfaceMesh,
    protected: &[&str],
    carried: Option<Patches>,
    limit: u32,
    refused: &mut Option<[usize; 3]>,
) -> Result<Recovered, TetError> {
    let invalid = |detail: String| TetError::InvalidSurface { detail };
    if surface.shells.len() != 1 {
        return Err(invalid(format!(
            "{} shells, not one closed shell",
            surface.shells.len()
        )));
    }
    let mut tris: Vec<[u32; 3]> = Vec::new();
    for t in surface.boundary.values().flatten() {
        tris.push(t.map(|i| i as u32));
    }
    let mut uses: BTreeMap<[u32; 2], usize> = BTreeMap::new();
    for t in &tris {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            *uses.entry([t[i].min(t[j]), t[i].max(t[j])]).or_default() += 1;
        }
    }
    if let Some((e, n)) = uses.iter().find(|(_, n)| **n != 2) {
        return Err(invalid(format!("edge {e:?} is in {n} triangles, not 2")));
    }
    let mut work = surface.clone();
    planarize(&mut work);
    let flips = preflip(&mut work, protected);
    let mut tri = crate::delaunay_within(&work.nodes, limit)?;
    let mut steiner: Vec<Steiner> = Vec::new();
    let mut st = EdgeState::default();
    // Steps 4 to 6.1: every segment of step 6.0 an edge of the store, by flips and then segment points.
    let found = recover_segments_within(
        &mut tri,
        &mut work,
        protected,
        &mut steiner,
        &mut st,
        carried,
        limit,
    )?;
    // Step 5: a patch of one triangle by flips, the segments kept; step 6.2: every patch not yet a union of
    // faces of the store, as one facet, with no point.
    let segments: Vec<[u32; 2]> = found.segments.iter().map(|e| e.map(|i| i as u32)).collect();
    let singles: Vec<[u32; 3]> = found
        .patches
        .iter()
        .filter(|p| p.triangles.len() == 1)
        .map(|p| p.triangles[0].map(|i| i as u32))
        .collect();
    recover_facets(&mut tri, &singles, &segments);
    let mut found = found;
    recover_patches_within(
        &mut tri,
        &mut work,
        &mut found,
        protected,
        &mut steiner,
        limit,
    )
    .inspect_err(|e| {
        if let TetError::UnrecoverableFacet { nodes, .. } = e {
            let is = |p: &&Patch| p.triangles.iter().any(|&t| sorted3(t) == *nodes);
            *refused = found.patches.iter().find(is).map(|p| p.plane);
        }
    })?;
    let tris: Vec<[u32; 3]> = work
        .boundary
        .values()
        .flatten()
        .map(|t| t.map(|i| i as u32))
        .collect();
    let tets = carve(&tri, &tris)?;
    let mesh = VolumeMesh {
        nodes: tri.points.clone(),
        regions: vec![REGION.to_string(); tets.len()],
        tets,
        boundary: work.boundary,
        ..Default::default()
    };
    #[cfg(debug_assertions)]
    {
        use rumi_validate::Validate;
        let report = mesh.validate();
        assert!(report.is_pass(), "recovered mesh check: {report}");
    }
    // Step 6.3: each patch is output as it now stands (the input triangles, or the store's from `represent`).
    let carried = found.clone();
    let patches = found
        .patches
        .into_iter()
        .map(|p| RecoveredPatch {
            tag: p.tag,
            triangles: p.triangles,
        })
        .collect();
    Ok(Recovered {
        mesh,
        flips,
        steiner,
        patches,
        store: Store {
            tri,
            tris,
            swapped: BTreeMap::new(),
        },
        carried,
    })
}

/// [`recover_carried_within`] with the default limit.
#[cfg(test)]
pub(crate) fn recover_carried(
    surface: &SurfaceMesh,
    protected: &[&str],
    carried: Option<Patches>,
) -> Result<Recovered, TetError> {
    recover_carried_within(
        surface,
        protected,
        carried,
        crate::DEFAULT_SEARCH_STEPS_PER_TET,
        &mut None,
    )
}

/// [`recover_patches_within`] with the default limit.
#[cfg(test)]
fn recover_patches(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    found: &mut Patches,
    protected: &[&str],
    steiner: &mut Vec<Steiner>,
) -> Result<(), TetError> {
    let limit = crate::DEFAULT_SEARCH_STEPS_PER_TET;
    recover_patches_within(tri, work, found, protected, steiner, limit)
}

/// Steps 6.2 and 6.3 until every patch is covered by facets of the store. A refill (6.2) can take out facets, or a segment, of
/// a patch already handled (issue #3424), so after a pass over the patches they are all checked, and the pass is made again while
/// fewer patches are broken than after the one before; a broken patch whose outline lost an edge gets its segments back (step 6.1)
/// first.
///
/// # Errors
/// `UnrecoverableFacet` naming a patch whose cavity cannot be filled, or the first one still broken when a pass mends none; as
/// [`recover_segments_within`].
fn recover_patches_within(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    found: &mut Patches,
    protected: &[&str],
    steiner: &mut Vec<Steiner>,
    limit: u32,
) -> Result<(), TetError> {
    let mut before = usize::MAX;
    loop {
        patch_pass_within(tri, work, found, limit)?;
        let stars = Stars::of(tri);
        let node = |i: usize| i as u32;
        let broken: Vec<&Patch> = found
            .patches
            .iter()
            .filter(|p| {
                let has = |t: &[usize; 3]| stars.has_facet(tri, t.map(node));
                !p.triangles.iter().all(has)
            })
            .collect();
        let Some(first) = broken.first() else {
            return Ok(());
        };
        if broken.len() >= before {
            let nodes = first.triangles.iter().map(|&t| sorted3(t)).min();
            return Err(TetError::UnrecoverableFacet {
                nodes: nodes.expect("a patch has a triangle"),
                tag: first.tag.clone(),
            });
        }
        before = broken.len();
        let whole = |e: &[usize; 2]| stars.has_edge(tri, node(e[0]), node(e[1]));
        if !broken.iter().all(|p| p.outline.iter().all(whole)) {
            let mut st = EdgeState::default();
            let carried = Some(found.clone());
            *found =
                recover_segments_within(tri, work, protected, steiner, &mut st, carried, limit)?;
        }
    }
}

/// Whether `triangles` cover `patch` once: each edge of its outline in one of them, every other edge in two.
fn is_sheet(patch: &Patch, triangles: &[[usize; 3]]) -> bool {
    let mut uses: BTreeMap<[usize; 2], usize> = BTreeMap::new();
    for t in triangles {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            *uses.entry([t[i].min(t[j]), t[i].max(t[j])]).or_default() += 1;
        }
    }
    let outline: BTreeSet<[usize; 2]> = patch.outline.iter().copied().collect();
    outline.iter().all(|e| uses.contains_key(e))
        && uses
            .iter()
            .all(|(e, &n)| n == if outline.contains(e) { 1 } else { 2 })
}

/// [`patch_pass_within`] with the default limit.
#[cfg(test)]
fn patch_pass(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    found: &mut Patches,
) -> Result<(), TetError> {
    patch_pass_within(tri, work, found, crate::DEFAULT_SEARCH_STEPS_PER_TET)
}

/// One pass of steps 6.2 and 6.3 over the patches, in order. A patch the store does not stand for as one sheet keeps its
/// triangles, which the store then lacks.
///
/// # Errors
/// `UnrecoverableFacet` naming a patch whose cavity cannot be filled; `Circling` past `limit`.
fn patch_pass_within(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    found: &mut Patches,
    limit: u32,
) -> Result<(), TetError> {
    // The store's tets per vertex, read by every patch below and rebuilt only after a patch changed the store.
    let mut stars: Option<Stars> = None;
    for patch in &mut found.patches {
        // A patch of one triangle that is a facet of the store, its own nodes the plane, crosses no tet (the plane is
        // exactly the facet's, and no edge of a triangulation crosses a facet), so `recover_facet` changes nothing and
        // `represent_near` returns it: skipped, asked of the stars rather than of every tet.
        if let [t] = patch.triangles[..]
            && sorted3(t) == sorted3(patch.plane)
            && stars
                .get_or_insert_with(|| Stars::of(tri))
                .has_facet(tri, t.map(|n| n as u32))
        {
            continue;
        }
        if stars.is_none() {
            stars = Some(Stars::of(tri));
        }
        let changed = recover_facet(tri, patch, stars.as_ref().expect("built above"), limit)?;
        if changed {
            stars = None;
        }
        // Step 6.3: a patch the store represents by other triangles than the input's is reported by those.
        let now = represent_near(tri, patch, stars.get_or_insert_with(|| Stars::of(tri)));
        if now != patch.triangles && is_sheet(patch, &now) {
            let tris = work.boundary.get_mut(&patch.tag).expect("a patch's tag");
            tris.retain(|t| !patch.triangles.contains(t));
            tris.extend(now.iter().copied());
            patch.triangles = now;
        }
    }
    Ok(())
}

/// Spec E4-07 step 1: per tag in string order and per axis, when the tag's nodes spread over at most
/// `PLANAR_SNAP` on that axis and are not all equal, set them to the majority value (ties to the least). A node
/// already snapped on that axis by an earlier tag keeps its value. Indices are kept.
fn planarize(surface: &mut SurfaceMesh) {
    let get = |p: &Point3, axis: usize| [p.x, p.y, p.z][axis].value();
    let mut snapped = vec![[false; 3]; surface.nodes.len()];
    for tris in surface.boundary.values() {
        let nodes: BTreeSet<usize> = tris.iter().flatten().copied().collect();
        for axis in [0, 1, 2] {
            let vals: Vec<f64> = nodes
                .iter()
                .map(|&n| get(&surface.nodes[n], axis))
                .collect();
            let lo = vals.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if hi == lo || hi - lo > PLANAR_SNAP.length().value() {
                continue;
            }
            // Majority by exact value; the sorted order makes a tie fall to the least.
            let mut sorted = vals.clone();
            sorted.sort_by(f64::total_cmp);
            let (mut best, mut best_n) = (sorted[0], 0);
            let mut i = 0;
            while i < sorted.len() {
                let n = sorted[i..].iter().take_while(|&&v| v == sorted[i]).count();
                if n > best_n {
                    (best, best_n) = (sorted[i], n);
                }
                i += n;
            }
            for &n in &nodes {
                if snapped[n][axis] {
                    continue;
                }
                snapped[n][axis] = true;
                let q = &mut surface.nodes[n];
                match axis {
                    0 => q.x = Length::new(best),
                    1 => q.y = Length::new(best),
                    _ => q.z = Length::new(best),
                }
            }
        }
    }
}

/// Spec E4-07 step 1, the pre-flip (ADR-0039): an edge `ab` shared by two triangles `abc`, `bad` of one tag
/// flips to `cd` (triangles `adc`, `bcd`) when `d` is on the outer side of `abc` (the edge is reflex seen from
/// outside, so the hull's diagonal is `cd`), `cd` is not already an edge and both new triangles keep the
/// outward winding. Passes over the edges in sorted order repeat until one flips none, at most `4 * triangles`.
/// A coplanar quad is not flipped. Only edges whose two triangles carry one tag named in `protected` are
/// considered (ADR-0039 as amended): every other edge is left to the later steps. Only triangles change, never nodes.
fn preflip(work: &mut SurfaceMesh, protected: &[&str]) -> Vec<Flip> {
    // The triangles flat, in tag order: (tag index, nodes). A flip replaces both in place.
    let tags: Vec<String> = work.boundary.keys().cloned().collect();
    let mut tris: Vec<(usize, [usize; 3])> = Vec::new();
    for (k, ts) in work.boundary.values().enumerate() {
        tris.extend(ts.iter().map(|&t| (k, t)));
    }
    let key = |a: usize, b: usize| [a.min(b), a.max(b)];
    let mut edges: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
    for (i, (_, t)) in tris.iter().enumerate() {
        for j in 0..3 {
            edges.entry(key(t[j], t[(j + 1) % 3])).or_default().push(i);
        }
    }
    let outer = |a: usize, b: usize, c: usize, d: usize, nodes: &[Point3]| {
        orient3d(nodes[a], nodes[b], nodes[c], nodes[d])
    };
    let mut flips = Vec::new();
    for _ in 0..4 * tris.len() {
        let mut flipped = false;
        let keys: Vec<[usize; 2]> = edges.keys().copied().collect();
        for [lo, hi] in keys {
            let Some(users) = edges.get(&[lo, hi]) else {
                continue;
            };
            let [i, j] = users[..] else { continue };
            if tris[i].0 != tris[j].0 || !protected.contains(&tags[tris[i].0].as_str()) {
                continue;
            }
            // The triangle rotated to start with its edge `lo`-`hi` as wound: (from, to, apex).
            let rot = |t: [usize; 3]| {
                let k = (0..3)
                    .find(|&k| key(t[k], t[(k + 1) % 3]) == [lo, hi])
                    .expect("the triangle holds the edge");
                (t[k], t[(k + 1) % 3], t[(k + 2) % 3])
            };
            let (a, b, c) = rot(tris[i].1);
            let (b2, a2, d) = rot(tris[j].1);
            if (a, b) != (a2, b2) || c == d || edges.contains_key(&key(c, d)) {
                continue;
            }
            let n = &work.nodes;
            // `d` on the outer side of `abc` is `Positive` (a normal-side point is positive for `orient3d`).
            // The new triangles `adc` and `bcd` keep outward winding when the fourth node is on their inner side.
            if outer(a, b, c, d, n) != Orientation::Positive
                || outer(a, d, c, b, n) != Orientation::Negative
                || outer(b, c, d, a, n) != Orientation::Negative
            {
                continue;
            }
            let tag = tris[i].0;
            tris[i].1 = [a, d, c];
            tris[j].1 = [b, c, d];
            edges.remove(&[lo, hi]);
            for (x, y, z) in [(a, d, c), (b, c, d)] {
                for (p, q) in [(x, y), (y, z), (z, x)] {
                    let users = edges.entry(key(p, q)).or_default();
                    users.retain(|&u| u != i && u != j);
                }
            }
            for (idx, t) in [(i, tris[i].1), (j, tris[j].1)] {
                for e in 0..3 {
                    let users = edges.entry(key(t[e], t[(e + 1) % 3])).or_default();
                    if !users.contains(&idx) {
                        users.push(idx);
                    }
                }
            }
            flips.push(Flip {
                old: [lo, hi],
                new: key(c, d),
                tag: tags[tag].clone(),
            });
            flipped = true;
        }
        if !flipped {
            break;
        }
    }
    if flips.is_empty() {
        return flips;
    }
    for ts in work.boundary.values_mut() {
        ts.clear();
    }
    for (k, t) in tris {
        work.boundary.get_mut(&tags[k]).unwrap().push(t);
    }
    flips
}

/// Spec E4-07 step 6.3: the triangles that represent `patch` in `tri`, wound as its input triangles were: the
/// input's when each is a facet of the store, else the store's own facets among the patch's vertices inside its
/// outline (a patch the store covers with another triangulation of the same polygon, which no tet crosses).
///
/// Nothing here depends on a hash order or on the sign of a point against an off-plane patch vertex (ADR-0056):
/// the seed side of an outline edge is told by a witness vertex that is not a patch vertex, the least id among
/// the tets of the facet, and each triangle is wound from the outline edge direction of the input.
fn represent_near(tri: &Triangulation, patch: &Patch, stars: &Stars) -> Vec<[usize; 3]> {
    // The tets that can hold a facet on three of the patch's vertices are in those vertices' stars.
    let mut near: Vec<TetId> = patch
        .triangles
        .iter()
        .flatten()
        .flat_map(|&v| stars.star(v as u32).iter().copied())
        .collect();
    near.sort_unstable();
    near.dedup();
    represent_over(tri, patch, &near)
}

/// `represent` over every tet of the store: the oracle for `represent_near`.
#[cfg(test)]
fn represent(tri: &Triangulation, patch: &Patch) -> Vec<[usize; 3]> {
    let all: Vec<TetId> = (0..tri.tets.len() as TetId).collect();
    represent_over(tri, patch, &all)
}

/// `represent` reading the tets `ids` (ascending), which hold every facet on three of the patch's vertices.
fn represent_over(tri: &Triangulation, patch: &Patch, ids: &[TetId]) -> Vec<[usize; 3]> {
    let sorted = |mut f: [u32; 3]| {
        f.sort_unstable();
        f
    };
    let input: Vec<[u32; 3]> = patch
        .triangles
        .iter()
        .map(|t| t.map(|i| i as u32))
        .collect();
    let verts: BTreeSet<u32> = input.iter().flatten().copied().collect();
    // Each facet of a finite tet whose three vertices are the patch's, with the vertices opposite it: the only
    // facets read below (a tet with fewer than three patch vertices has none, so it is skipped unmapped).
    let mut stored: BTreeMap<[u32; 3], BTreeSet<u32>> = BTreeMap::new();
    for t in ids
        .iter()
        .map(|&id| &tri.tets[id as usize])
        .filter(|t| !t.is_ghost())
    {
        if t.v.iter().filter(|v| verts.contains(v)).count() < 3 {
            continue;
        }
        for i in 0..4 {
            let f = facet(t.v, i);
            if f.iter().all(|v| verts.contains(v)) {
                stored.entry(f).or_default().insert(t.v[i]);
            }
        }
    }
    if input.iter().all(|&t| stored.contains_key(&sorted(t))) {
        return patch.triangles.clone();
    }
    let plane: BTreeMap<[u32; 3], &BTreeSet<u32>> = stored.iter().map(|(&f, w)| (f, w)).collect();
    let key = |a: u32, b: u32| [a.min(b), a.max(b)];
    let outline: BTreeSet<[u32; 2]> = patch
        .outline
        .iter()
        .map(|e| key(e[0] as u32, e[1] as u32))
        .collect();
    let mut by_edge: BTreeMap<[u32; 2], Vec<[u32; 3]>> = BTreeMap::new();
    for &f in plane.keys() {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            by_edge.entry(key(f[i], f[j])).or_default().push(f);
        }
    }
    // `f` wound so that it runs `a` to `b`.
    let wound = |f: [u32; 3], a: u32, b: u32| -> [u32; 3] {
        let i = f.iter().position(|&v| v == a).expect("a is in f");
        if f[(i + 1) % 3] == b {
            [f[i], f[(i + 1) % 3], f[(i + 2) % 3]]
        } else {
            [f[i], f[(i + 2) % 3], f[(i + 1) % 3]]
        }
    };
    // The witness of `f`: the least vertex off the patch among its tets (the least one when there is none).
    let witness = |f: &[u32; 3]| -> u32 {
        plane[f]
            .iter()
            .copied()
            .find(|v| !verts.contains(v))
            .or_else(|| plane[f].iter().next().copied())
            .expect("a facet has a tet")
    };
    let third = |f: [u32; 3], a: u32, b: u32| -> u32 {
        f.into_iter()
            .find(|&v| v != a && v != b)
            .expect("a third vertex")
    };
    // Of the plane facets on the edge `a`-`b` that lie on the side of `x` (`same`) or the other side, the one
    // whose third vertex is angularly nearest to `x` (`same`) or to the far side of the edge, around the axis
    // `a`-`b` by `orient3d`; a tie goes to the least facet. A far-side facet already in `seen` gives `None`. With a fold, several facets of tets of patch
    // vertices lie on one side of the edge; the nearest is the patch's.
    let pick = |seen: &BTreeMap<[u32; 3], [u32; 3]>,
                a: u32,
                b: u32,
                x: u32,
                same: bool|
     -> Option<[u32; 3]> {
        let mut best: Option<([u32; 3], u32)> = None;
        for &f in by_edge.get(&key(a, b))? {
            let d = third(f, a, b);
            // The facet whose third vertex is `x` is the input's own triangle (seeds) or the one flooded from.
            if d == x && !same {
                continue;
            }
            let w = witness(&f);
            let alike = d == x || tri.orientation([a, b, w, x]) == tri.orientation([a, b, w, d]);
            if alike != same {
                continue;
            }
            // The far side of an edge is covered once: a facet there already taken ends the flood on it.
            if !same && seen.contains_key(&f) {
                return None;
            }
            let nearer = |d1: u32, d2: u32| {
                if d1 == x || d2 == x {
                    return d1 == x;
                }
                // Around the axis, from `x`: positive and negative sweeps are told by orient3d.
                let (s1, s2) = (
                    tri.orientation([a, b, x, d1]),
                    tri.orientation([a, b, x, d2]),
                );
                let order = tri.orientation([a, b, d1, d2]);
                if s1 != s2 {
                    return d1 < d2;
                }
                // Same sweep from `x`: `same` wants the least angle, the far side the greatest below a half turn.
                let positive = s1 == Orientation::Positive;
                (order == Orientation::Positive) == (positive == same)
            };
            if best.is_none_or(|(_, bd)| nearer(d, bd)) {
                best = Some((f, d));
            }
        }
        best.map(|(f, _)| f)
    };
    // Seeds: across each outline edge, the plane facet on the same side as the input triangle that uses it.
    let mut seen: BTreeMap<[u32; 3], [u32; 3]> = BTreeMap::new();
    let mut stack: Vec<[u32; 3]> = Vec::new();
    for t in &input {
        for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            let (a, b, c) = (t[i], t[j], t[k]);
            if !outline.contains(&key(a, b)) {
                continue;
            }
            if let Some(f) = pick(&seen, a, b, c, true)
                && let std::collections::btree_map::Entry::Vacant(e) = seen.entry(f)
            {
                e.insert(wound(f, a, b));
                stack.push(f);
            }
        }
    }
    while let Some(f) = stack.pop() {
        let at = seen[&f];
        for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            let (a, b) = (at[i], at[j]);
            if outline.contains(&key(a, b)) {
                continue;
            }
            // A neighbour runs the shared edge the other way.
            if let Some(n) = pick(&seen, a, b, at[k], false)
                && let std::collections::btree_map::Entry::Vacant(e) = seen.entry(n)
            {
                e.insert(wound(n, b, a));
                stack.push(n);
            }
        }
    }
    // A flat tet of four of the patch's vertices can be reached through both its pairs of facets, which would make the patch two
    // sheets there. It counts as outside the solid: the pair that has it on the inner side (`Negative`) is left out.
    for t in ids.iter().map(|&id| tri.tets[id as usize].v) {
        let own: Vec<[u32; 3]> = (0..4)
            .filter_map(|i| seen.get(&facet(t, i)).copied())
            .collect();
        if own.len() < 4 {
            continue;
        }
        for (i, [a, b, c]) in own.into_iter().enumerate() {
            if tri.orientation([a, b, c, t[i]]) == Orientation::Negative {
                seen.remove(&facet(t, i));
            }
        }
    }
    let mut out: Vec<[usize; 3]> = seen.into_values().map(|f| f.map(|i| i as usize)).collect();
    out.sort_unstable();
    out
}

/// Whether none of the tags on the edge `a`-`b` is protected.
pub(crate) fn unprotected(surface: &SurfaceMesh, protected: &[&str], a: u32, b: u32) -> bool {
    !edge_tags(surface, a, b)
        .iter()
        .any(|t| protected.contains(t))
}

/// The rounded midpoint of `p` and `q`.
pub(crate) fn midpoint(p: Point3, q: Point3) -> Point3 {
    let m = |u: rumi_core::Length, v: rumi_core::Length| {
        rumi_core::Length::new((u.value() + v.value()) / 2.)
    };
    Point3 {
        x: m(p.x, q.x),
        y: m(p.y, q.y),
        z: m(p.z, q.z),
    }
}

/// `t` with its edge `a`-`b` split at the new node `m`: the two halves, same winding; `t` itself if it
/// lacks the edge.
pub(crate) fn split_triangle(t: [usize; 3], a: usize, b: usize, m: usize) -> Vec<[usize; 3]> {
    if t.contains(&a) && t.contains(&b) {
        vec![
            t.map(|x| if x == b { m } else { x }),
            t.map(|x| if x == a { m } else { x }),
        ]
    } else {
        vec![t]
    }
}

/// The tags of the triangles that hold the edge `a`-`b`, ascending.
pub(crate) fn edge_tags(surface: &SurfaceMesh, a: u32, b: u32) -> BTreeSet<&str> {
    let has = |t: &[usize; 3]| t.contains(&(a as usize)) && t.contains(&(b as usize));
    surface
        .boundary
        .iter()
        .filter(|(_, tris)| tris.iter().any(has))
        .map(|(tag, _)| tag.as_str())
        .collect()
}

/// The point-cap error for the missing edge `a`-`b`, called with every tag protected: `UnrecoverableEdge` on its
/// least protected tag (`NotImplemented` only if none of its tags is in `protected`).
pub(crate) fn missing_edge(surface: &SurfaceMesh, protected: &[&str], a: u32, b: u32) -> TetError {
    let (a, b) = (a.min(b), a.max(b));
    match edge_tags(surface, a, b)
        .into_iter()
        .find(|t| protected.contains(t))
    {
        Some(tag) => TetError::UnrecoverableEdge {
            a: a as usize,
            b: b as usize,
            tag: tag.to_string(),
        },
        None => TetError::NotImplemented,
    }
}

/// The point-cap error for the missing triangle `t`, called with every tag protected: `UnrecoverableFacet`,
/// tagged by the triangle's own tag (`NotImplemented` if an edge has no protected tag). Only a unit reads it now:
/// step 6.2 names the facet it cannot recover itself (ADR-0040).
#[cfg(test)]
fn missing_facet(surface: &SurfaceMesh, protected: &[&str], t: [u32; 3]) -> TetError {
    let mut nodes = t.map(|i| i as usize);
    nodes.sort_unstable();
    let all_protected = [(0, 1), (1, 2), (2, 0)].iter().all(|&(i, j)| {
        edge_tags(surface, t[i], t[j])
            .iter()
            .any(|tag| protected.contains(tag))
    });
    let own = surface
        .boundary
        .iter()
        .find(|(_, tris)| {
            tris.iter().any(|x| {
                let mut x = *x;
                x.sort_unstable();
                x == nodes
            })
        })
        .map(|(tag, _)| tag.clone());
    match own {
        Some(tag) if all_protected => TetError::UnrecoverableFacet { nodes, tag },
        _ => TetError::NotImplemented,
    }
}

/// The finite tets not reached by a flood from the ghost tets across every facet that is not one of
/// `tris`, as node-index quadruples. Each surface triangle must separate one kept tet from one dropped
/// tet, the kept one on its inner side (`Negative` against the outward winding); else `InvalidSurface`.
pub(crate) fn carve(tri: &Triangulation, tris: &[[u32; 3]]) -> Result<Vec<[usize; 4]>, TetError> {
    let invalid = |detail: String| TetError::InvalidSurface { detail };
    let surface: HashSet<[u32; 3]> = tris
        .iter()
        .map(|t| {
            let mut k = *t;
            k.sort_unstable();
            k
        })
        .collect();
    let mut outside = vec![false; tri.tets.len()];
    let mut stack: Vec<TetId> = Vec::new();
    for (id, t) in tri.tets.iter().enumerate() {
        if t.is_ghost() {
            outside[id] = true;
            stack.push(id as TetId);
        }
    }
    while let Some(id) = stack.pop() {
        let t = &tri.tets[id as usize];
        for i in 0..4 {
            let n = t.adj[i];
            if !outside[n as usize] && !surface.contains(&facet(t.v, i)) {
                outside[n as usize] = true;
                stack.push(n);
            }
        }
    }
    let mut sides: HashMap<[u32; 3], Vec<(TetId, usize)>> = HashMap::new();
    for (id, t) in tri.tets.iter().enumerate() {
        for i in 0..4 {
            let k = facet(t.v, i);
            if surface.contains(&k) {
                sides.entry(k).or_default().push((id as TetId, i));
            }
        }
    }
    for t in tris {
        let mut k = *t;
        k.sort_unstable();
        let s = sides.get(&k).map(Vec::as_slice).unwrap_or_default();
        let kept: Vec<_> = s.iter().filter(|(id, _)| !outside[*id as usize]).collect();
        let [(id, slot)] = kept.as_slice() else {
            return Err(invalid(format!(
                "triangle {t:?} does not separate inside from outside"
            )));
        };
        if s.len() != 2
            || tri.orientation([t[0], t[1], t[2], tri.tets[*id as usize].v[*slot]])
                != Orientation::Negative
        {
            return Err(invalid(format!(
                "triangle {t:?} is not wound outward around the volume"
            )));
        }
    }
    Ok(tri
        .tets
        .iter()
        .zip(&outside)
        .filter(|(_, o)| !**o)
        .map(|(t, _)| t.v.map(|i| i as usize))
        .collect())
}

/// The distinct edges of the surface's triangles as sorted node-index pairs, in ascending order.
pub(crate) fn surface_edges(surface: &SurfaceMesh) -> Vec<[u32; 2]> {
    let mut edges: Vec<[u32; 2]> = surface
        .boundary
        .values()
        .flatten()
        .flat_map(|t| {
            [(0, 1), (1, 2), (2, 0)].map(|(i, j)| {
                let (a, b) = (t[i] as u32, t[j] as u32);
                [a.min(b), a.max(b)]
            })
        })
        .collect();
    edges.sort_unstable();
    edges.dedup();
    edges
}

/// Whether `x` and `y` are strictly opposite orientations.
fn opposite(x: Orientation, y: Orientation) -> bool {
    matches!(
        (x, y),
        (Orientation::Positive, Orientation::Negative)
            | (Orientation::Negative, Orientation::Positive)
    )
}

impl Triangulation {
    /// What the segment `a`-`b` crosses in the finite tets: facets it passes through (`(tet, slot)`) and
    /// edges it meets, found by `orient3d` signs. An edge is met properly (the segment is not an end of
    /// it and is not through a vertex of it).
    pub(crate) fn crossings(&self, a: u32, b: u32) -> (Vec<(TetId, usize)>, Vec<[u32; 2]>) {
        let (mut facets, mut edges) = (Vec::new(), Vec::new());
        // The tets the segment passes through form a chain from the star of `a`: start there and go on
        // across the facets of every tet that has a crossing, rather than testing every tet of the store.
        let mut seen: HashSet<TetId> = HashSet::new();
        let mut work: Vec<TetId> = Vec::new();
        for (id, tet) in self.tets.iter().enumerate() {
            if tet.v.contains(&a) && !tet.is_ghost() {
                seen.insert(id as TetId);
                work.push(id as TetId);
            }
        }
        while let Some(id) = work.pop() {
            if self.scan_tet(id, a, b, &mut facets, &mut edges) {
                for n in self.tets[id as usize].adj {
                    if !self.tets[n as usize].is_ghost() && seen.insert(n) {
                        work.push(n);
                    }
                }
            }
        }
        facets.sort_unstable();
        edges.sort_unstable();
        edges.dedup();
        (facets, edges)
    }

    /// Record what the segment `a`-`b` crosses in finite tet `id`; whether it crosses anything.
    fn scan_tet(
        &self,
        id: TetId,
        a: u32,
        b: u32,
        facets: &mut Vec<(TetId, usize)>,
        edges: &mut Vec<[u32; 2]>,
    ) -> bool {
        let tet = &self.tets[id as usize];
        let (n_facets, n_edges) = (facets.len(), edges.len());
        {
            for i in 0..4 {
                let [p, q, r] = facet(tet.v, i);
                let w = tet.v[i];
                let (sa, sb) = (
                    self.orientation([p, q, r, a]),
                    self.orientation([p, q, r, b]),
                );
                if sa == Orientation::Zero && sb == Orientation::Zero {
                    // Segment in the facet's plane: an edge of the facet it crosses, sides taken against `w`.
                    for (x, y) in [(p, q), (q, r), (r, p)] {
                        let across_edge = opposite(
                            self.orientation([x, y, a, w]),
                            self.orientation([x, y, b, w]),
                        );
                        let across_seg = opposite(
                            self.orientation([a, b, x, w]),
                            self.orientation([a, b, y, w]),
                        );
                        if across_edge && across_seg {
                            edges.push([x.min(y), x.max(y)]);
                        }
                    }
                } else if opposite(sa, sb) {
                    let ss = [
                        self.orientation([a, b, p, q]),
                        self.orientation([a, b, q, r]),
                        self.orientation([a, b, r, p]),
                    ];
                    let (pos, neg, zero) = (
                        ss.iter().filter(|&&s| s == Orientation::Positive).count(),
                        ss.iter().filter(|&&s| s == Orientation::Negative).count(),
                        ss.iter().filter(|&&s| s == Orientation::Zero).count(),
                    );
                    if pos == 3 || neg == 3 {
                        facets.push((id, i));
                    } else if zero == 1 && (pos == 2 || neg == 2) {
                        let k = ss.iter().position(|&s| s == Orientation::Zero).unwrap();
                        let (x, y) = [(p, q), (q, r), (r, p)][k];
                        edges.push([x.min(y), x.max(y)]);
                    }
                }
            }
        }
        facets.len() > n_facets || edges.len() > n_edges
    }

    /// Remove the crossing tet edge `d`-`e` (`start` holds it, `n` tets around it with link `verts`): edge
    /// removal first (3-2 is its `n = 3` case), then 4-4 for a ring of 4 that removal refused (a planar
    /// link, a hull edge); `false` if neither applies (spec E4-07 step 4).
    fn remove_crossing_edge(
        &mut self,
        start: TetId,
        d: u32,
        e: u32,
        n: usize,
        verts: &[u32],
        marked: &HashSet<[u32; 2]>,
    ) -> bool {
        if self.remove_edge(start, d, e, marked) {
            return true;
        }
        match n {
            3 => self.flip32(start, d, e),
            4 => (0..2).any(|k| self.flip44(start, d, e, [verts[k], verts[k + 2]])),
            _ => false,
        }
    }

    /// One flip that removes something the segment `a`-`b` crosses; `false` if none applies.
    /// An edge in `marked` (already recovered) is never flipped away.
    fn flip_one_crossing(&mut self, a: u32, b: u32, marked: &HashSet<[u32; 2]>) -> bool {
        let (facets, edges) = self.crossings(a, b);
        for [d, e] in edges {
            if d == INFINITE || e == INFINITE || marked.contains(&[d, e]) {
                continue;
            }
            let Some(start) = self.find_edge(d, e) else {
                continue;
            };
            let Some((ring, verts)) = self.edge_ring(start, d, e) else {
                continue;
            };
            if self.remove_crossing_edge(start, d, e, ring.len(), &verts, marked) {
                return true;
            }
        }
        facets.into_iter().any(|(t, i)| self.flip23(t, i))
    }

    /// The distinct finite tets the segment `a`-`b` passes through: those across a crossed
    /// facet or around a crossed edge.
    fn crossed_set(&self, a: u32, b: u32) -> HashSet<TetId> {
        let (facets, edges) = self.crossings(a, b);
        let mut tets: HashSet<TetId> = HashSet::new();
        for (t, i) in facets {
            tets.insert(t);
            tets.insert(self.tets[t as usize].adj[i]);
        }
        for [d, e] in edges {
            if let Some((ring, _)) = self.find_edge(d, e).and_then(|s| self.edge_ring(s, d, e)) {
                tets.extend(ring);
            }
        }
        tets.retain(|&t| !self.tets[t as usize].is_ghost());
        tets
    }

    /// The number of distinct finite tets the segment `a`-`b` passes through.
    fn crossed_tets(&self, a: u32, b: u32) -> usize {
        self.crossed_set(a, b).len()
    }

    /// The tets the segment `a`-`b` passes through, as sorted vertex quadruples (stable across the id
    /// reuse of flips), sorted.
    fn crossed_keys(&self, a: u32, b: u32) -> Vec<[u32; 4]> {
        let mut keys: Vec<[u32; 4]> = self
            .crossed_set(a, b)
            .into_iter()
            .map(|t| {
                let mut v = self.tets[t as usize].v;
                v.sort_unstable();
                v
            })
            .collect();
        keys.sort_unstable();
        keys
    }

    /// Recover the edge `a`-`b` by flips that spare the `marked` edges; `true` if it is in the
    /// triangulation after.
    fn recover_edge(
        &mut self,
        a: u32,
        b: u32,
        marked: &HashSet<[u32; 2]>,
        version: &mut u64,
    ) -> bool {
        if self.find_edge(a, b).is_some() {
            return true;
        }
        let bound = flip_bound(self.crossed_tets(a, b));
        for _ in 0..bound {
            if self.find_edge(a, b).is_some() {
                return true;
            }
            if !self.flip_one_crossing(a, b, marked) {
                return false;
            }
            *version += 1;
        }
        self.find_edge(a, b).is_some()
    }
}

/// Recover each of `edges` (sorted node-index pairs) in `tri` by flips, in order, retrying the missing ones
/// while a pass recovers any; the edges flips cannot recover, in input order. Every edge present or recovered is marked and no later flip removes it. No
/// Steiner point is added.
#[cfg(test)]
pub(crate) fn recover_edges(tri: &mut Triangulation, edges: &[[u32; 2]]) -> Vec<[u32; 2]> {
    recover_edges_marked(tri, edges, &mut EdgeState::default())
}

/// What `recover` keeps between its rounds of edge recovery: a Steiner split keeps every recovered edge
/// but the one it splits, so a recovered edge stays marked and is not recovered again; and an edge flips
/// failed on is retried only once a tet it crosses is gone, because the same tets give the same flips.
#[derive(Default, Clone)]
pub(crate) struct EdgeState {
    /// Edges recovered or present: never flipped away.
    pub(crate) marked: HashSet<[u32; 2]>,
    /// Counts the changes to the store made through this state.
    version: u64,
    /// Per failed edge: the tets (vertex quadruples) it crossed when it failed.
    pub(crate) stuck: HashMap<[u32; 2], Vec<[u32; 4]>>,
    /// The finite tets as vertex quadruples at `live_version`.
    live: HashSet<[u32; 4]>,
    live_version: Option<u64>,
}

impl EdgeState {
    /// Whether every tet `edge` crossed when flips failed on it is still in the store.
    fn unchanged(&mut self, tri: &Triangulation, edge: [u32; 2]) -> bool {
        let Some(sig) = self.stuck.get(&edge) else {
            return false;
        };
        if self.live_version != Some(self.version) {
            self.live = tri
                .tets
                .iter()
                .filter(|t| !t.is_ghost())
                .map(|t| {
                    let mut v = t.v;
                    v.sort_unstable();
                    v
                })
                .collect();
            self.live_version = Some(self.version);
        }
        sig.iter().all(|k| self.live.contains(k))
    }

    /// A Steiner split changed the store.
    pub(crate) fn split(&mut self) {
        self.version += 1;
    }
}

/// [`recover_edges`] with the state kept by the caller across calls.
pub(crate) fn recover_edges_marked(
    tri: &mut Triangulation,
    edges: &[[u32; 2]],
    st: &mut EdgeState,
) -> Vec<[u32; 2]> {
    let mut missing: Vec<[u32; 2]> = edges.to_vec();
    let mut stars: Option<Stars> = None;
    // A flip that recovers one edge can unblock an earlier one (a 4-4 shortens another edge's ring), so the
    // missing edges are retried in order until a pass recovers none.
    loop {
        let before = missing.len();
        missing.retain(|&[a, b]| {
            let e = [a.min(b), a.max(b)];
            if st.unchanged(tri, e) {
                return true;
            }
            // An edge already present is what `recover_edge` would find first, without a flip; the stars answer
            // that without scanning the store, and are rebuilt only after `recover_edge` may have flipped.
            let ok = if stars
                .get_or_insert_with(|| Stars::of(tri))
                .has_edge(tri, a, b)
            {
                true
            } else {
                stars = None;
                tri.recover_edge(a, b, &st.marked, &mut st.version)
            };
            if ok {
                st.marked.insert(e);
                st.stuck.remove(&e);
            } else {
                let keys = tri.crossed_keys(a, b);
                if !keys.is_empty() {
                    st.stuck.insert(e, keys);
                }
            }
            !ok
        });
        if missing.is_empty() || missing.len() == before {
            return missing;
        }
    }
}

/// `t` sorted.
fn sorted3(mut t: [usize; 3]) -> [usize; 3] {
    t.sort_unstable();
    t
}

/// Every tet slot of the store around each vertex, as it stood when built: whether an edge is in the store by
/// looking at one vertex's tets, where [`Triangulation::find_edge`] scans them all. Ghost tets are in it
/// (`find_edge` counts them); the infinite vertex has no star.
pub(crate) struct Stars {
    /// Per vertex `v`, its tets are `tets[start[v]..start[v + 1]]`.
    start: Vec<usize>,
    tets: Vec<TetId>,
}

impl Stars {
    /// The tets (ghosts included) holding `v` as built.
    pub(crate) fn star(&self, v: u32) -> &[TetId] {
        match self.start.get(v as usize..v as usize + 2) {
            Some(r) => &self.tets[r[0]..r[1]],
            None => &[],
        }
    }

    pub(crate) fn of(tri: &Triangulation) -> Self {
        let n = tri.points.len();
        let mut start = vec![0_usize; n + 1];
        for t in &tri.tets {
            for &v in &t.v {
                if v != INFINITE {
                    start[v as usize + 1] += 1;
                }
            }
        }
        for v in 0..n {
            start[v + 1] += start[v];
        }
        let mut next = start.clone();
        let mut tets = vec![0; start[n]];
        for (id, t) in tri.tets.iter().enumerate() {
            for &v in &t.v {
                if v != INFINITE {
                    tets[next[v as usize]] = id as TetId;
                    next[v as usize] += 1;
                }
            }
        }
        Stars { start, tets }
    }

    /// Whether some tet of the store as built holds all three of `t`: `has_facet(t)`.
    pub(crate) fn has_facet(&self, tri: &Triangulation, t: [u32; 3]) -> bool {
        let Some(range) = self.start.get(t[0] as usize..t[0] as usize + 2) else {
            return tri.has_facet(t);
        };
        self.tets[range[0]..range[1]]
            .iter()
            .any(|&id| t.iter().all(|x| tri.tets[id as usize].v.contains(x)))
    }

    /// Whether some tet of the store as built holds both `a` and `b`: `find_edge(a, b).is_some()`.
    fn has_edge(&self, tri: &Triangulation, a: u32, b: u32) -> bool {
        let Some(range) = self.start.get(a as usize..a as usize + 2) else {
            return tri.find_edge(a, b).is_some();
        };
        self.tets[range[0]..range[1]]
            .iter()
            .any(|&t| tri.tets[t as usize].v.contains(&b))
    }
}

impl Triangulation {
    /// Whether some tet holds all three of `tri`, so they are a facet of the store.
    fn has_facet(&self, tri: [u32; 3]) -> bool {
        self.tets
            .iter()
            .any(|t| tri.iter().all(|x| t.v.contains(x)))
    }

    /// The edges of finite tets that cross the interior of triangle `abc` properly: the endpoints are
    /// strictly on opposite sides of its plane and the segment is strictly inside each of its edges.
    fn triangle_crossings(&self, [a, b, c]: [u32; 3]) -> Vec<[u32; 2]> {
        let mut out = Vec::new();
        for tet in self.tets.iter().filter(|t| !t.is_ghost()) {
            for i in 0..4 {
                for j in i + 1..4 {
                    let (d, e) = (tet.v[i].min(tet.v[j]), tet.v[i].max(tet.v[j]));
                    if [a, b, c].contains(&d) || [a, b, c].contains(&e) {
                        continue;
                    }
                    if !opposite(
                        self.orientation([a, b, c, d]),
                        self.orientation([a, b, c, e]),
                    ) {
                        continue;
                    }
                    let s = [
                        self.orientation([d, e, a, b]),
                        self.orientation([d, e, b, c]),
                        self.orientation([d, e, c, a]),
                    ];
                    if s[0] != Orientation::Zero && s[1] == s[0] && s[2] == s[0] {
                        out.push([d, e]);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// One 3-2 or 4-4 flip that removes an edge crossing `tri`; `false` if none applies.
    fn flip_one_triangle_crossing(&mut self, tri: [u32; 3], marked: &HashSet<[u32; 2]>) -> bool {
        for [d, e] in self.triangle_crossings(tri) {
            if marked.contains(&[d, e]) {
                continue;
            }
            let Some(start) = self.find_edge(d, e) else {
                continue;
            };
            let Some((ring, verts)) = self.edge_ring(start, d, e) else {
                continue;
            };
            if self.remove_crossing_edge(start, d, e, ring.len(), &verts, marked) {
                return true;
            }
        }
        false
    }

    /// Recover the triangle `tri` by flips that spare the `marked` edges; `true` if it is a facet after.
    fn recover_facet(&mut self, tri: [u32; 3], marked: &HashSet<[u32; 2]>) -> bool {
        if self.has_facet(tri) {
            return true;
        }
        let mut tets: HashSet<TetId> = HashSet::new();
        for [d, e] in self.triangle_crossings(tri) {
            if let Some((ring, _)) = self.find_edge(d, e).and_then(|s| self.edge_ring(s, d, e)) {
                tets.extend(ring);
            }
        }
        tets.retain(|&t| !self.tets[t as usize].is_ghost());
        let bound = flip_bound(tets.len());
        for _ in 0..bound {
            if self.has_facet(tri) {
                return true;
            }
            if !self.flip_one_triangle_crossing(tri, marked) {
                return false;
            }
        }
        self.has_facet(tri)
    }
}

/// Recover each of `triangles` (node-index triples) in `tri` by flips, in order, once every one of `edges`
/// (the surface's edges, all present) is in `tri`; the triangles flips cannot recover, in input order. Edges
/// are never flipped away. No Steiner point is added.
pub(crate) fn recover_facets(
    tri: &mut Triangulation,
    triangles: &[[u32; 3]],
    edges: &[[u32; 2]],
) -> Vec<[u32; 3]> {
    let marked: HashSet<[u32; 2]> = edges.iter().map(|&[a, b]| [a.min(b), a.max(b)]).collect();
    let mut missing: Vec<[u32; 3]> = triangles.to_vec();
    let mut stars: Option<Stars> = None;
    // Retried like the edges: a recovered facet can unblock an earlier one.
    loop {
        let before = missing.len();
        missing.retain(|&t| {
            // A facet already present is what `recover_facet` would find first, without a flip (as for edges).
            if stars
                .get_or_insert_with(|| Stars::of(tri))
                .has_facet(tri, t)
            {
                return false;
            }
            stars = None;
            !tri.recover_facet(t, &marked)
        });
        if missing.is_empty() || missing.len() == before {
            return missing;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Cooke solid 2's shape (study `13-boundary-recovery-study.md`, `disc-fan-N`): an `n`-gon of radius 18.1727 mm
    /// and thickness 0.1 mm, rim nodes `0..n` at z = 0 and `n..2n` at z = 0.1; the top cap a fan from node `n`, the
    /// bottom cap a fan from node `n / 2`.
    fn disc_fan(n: usize) -> SurfaceMesh {
        let mut nodes = Vec::new();
        for z in [0., 0.1] {
            for k in 0..n {
                let a = std::f64::consts::TAU * k as f64 / n as f64;
                nodes.push(p(18.1727 * a.cos(), 18.1727 * a.sin(), z));
            }
        }
        let apex = n / 2;
        let bottom = (0..n)
            .filter(|&k| k != apex && (k + 1) % n != apex)
            .map(|k| [apex, (k + 1) % n, k])
            .collect();
        let top = (1..n - 1).map(|k| [n, n + k, n + k + 1]).collect();
        let mut side = Vec::new();
        for k in 0..n {
            let k1 = (k + 1) % n;
            side.push([k, k1, n + k1]);
            side.push([k, n + k1, n + k]);
        }
        let boundary: BTreeMap<String, Vec<[usize; 3]>> = [
            ("bottom".to_string(), bottom),
            ("side".to_string(), side),
            ("top".to_string(), top),
        ]
        .into();
        SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    /// A store of `pts` (the patch vertices `0..n`, then witnesses) and the patch of `triangles` over them with
    /// its outline `0 -> 1 -> .. -> n - 1 -> 0`.
    fn patch_in_store(
        pts: &[Point3],
        n: usize,
        triangles: &[[usize; 3]],
    ) -> (Triangulation, Patch) {
        let tri = crate::delaunay(pts).expect("a store");
        let outline = (0..n)
            .map(|k| [k.min((k + 1) % n), k.max((k + 1) % n)])
            .collect();
        let patch = Patch {
            tag: "t".into(),
            triangles: triangles.to_vec(),
            plane: triangles[0],
            outline,
        };
        (tri, patch)
    }

    /// Whether `tri` has a finite tet of four vertices of `0..n`.
    fn has_tet_within(tri: &Triangulation, n: u32) -> bool {
        tri.tets
            .iter()
            .any(|t| !t.is_ghost() && t.v.iter().all(|&v| v < n))
    }

    // oracle: the input's own winding (spec E4-07 step 6.3, ADR-0056). A patch with a fold, in a store whose two
    // witnesses (the points above and below) see its facets from opposite sides: each output triangle runs its
    // outline edge as the input triangle that owned the edge ran it.
    #[test]
    fn a_folded_patchs_triangles_run_their_outline_edges_as_the_input_does() {
        // A valley along b-d with walls a and c, and one witness w: the store has the quad's diagonal b-d, the
        // input the diagonal a-c, and w sees the two stored triangles from opposite sides of their windings, so
        // the sign against w winds one of them backwards.
        let pts = [
            p(-1., 0., 1.),
            p(0., -1., 0.),
            p(1., 0., 1.),
            p(0., 1., 0.),
            p(0., 0.25, 1.25),
        ];
        let (tri, patch) = patch_in_store(&pts, 4, &[[0, 1, 2], [0, 2, 3]]);
        assert!(
            tri.has_facet([0, 1, 3]) && tri.has_facet([1, 2, 3]),
            "the store has diagonal b-d"
        );
        assert!(!tri.has_facet([0, 1, 2]), "and no input triangle");
        let got = represent(&tri, &patch);
        assert_eq!(got.len(), patch.triangles.len());
        let directed = |t: &[usize; 3]| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]];
        let mut input: BTreeMap<[usize; 2], [usize; 2]> = BTreeMap::new();
        for t in &patch.triangles {
            for e in directed(t) {
                input.insert([e[0].min(e[1]), e[0].max(e[1])], e);
            }
        }
        for t in &got {
            for e in directed(t) {
                let k = [e[0].min(e[1]), e[0].max(e[1])];
                if patch.outline.contains(&k) {
                    assert_eq!(input[&k], e, "{t:?} runs outline edge {k:?} backwards");
                }
            }
        }
    }

    /// The refill of nist ftc_07 ap242-e2 that destroys a finished patch (issue #3424, farm job rumi-6253b01-1224-152548),
    /// coordinates to the bit: the nine tets it takes out, the patch it is for (`b`) and the finished one beside it (`a`).
    fn a_refill_beside_a_finished_patch() -> (Triangulation, SurfaceMesh, Patches) {
        let bits = [
            [
                0x40619492cc6b919c_u64,
                0xc059a921f4f0bdfb,
                0x405237682d034a35,
            ],
            [0x4061948c29d1fef4, 0xc059a92d6a995c68, 0x405237752891d284],
            [0x4061948fcff0949e, 0xc059a9293f844840, 0x4052376df7567e08],
            [0x40619492c289da3c, 0xc059a9209fda5949, 0x405237684934e7df],
            [0x40619492c298116e, 0xc059a92051212162, 0x405237684b0dac49],
            [0x4061948b1586f155, 0xc059a9227cbdc894, 0x40523777976a75c6],
            [0x4061948d758ba283, 0xc059a92117746cc3, 0x40523772e037e34d],
        ];
        let nodes: Vec<Point3> = bits
            .iter()
            .map(|b| {
                let [x, y, z] = b.map(f64::from_bits);
                p(x, y, z)
            })
            .collect();
        let tets = [
            [3, 5, 2, 0],
            [3, 6, 4, 2],
            [2, 6, 4, 1],
            [1, 0, 3, 2],
            [1, 3, 4, 2],
            [2, 6, 1, 5],
            [3, 6, 2, 5],
            [3, 5, 0, 4],
            [3, 6, 5, 4],
        ];
        let tri = Triangulation::from_tets(&nodes, &tets);
        let boundary = BTreeMap::from([
            ("a".to_string(), vec![[0, 5, 3], [5, 6, 3]]),
            ("b".to_string(), vec![[1, 5, 0]]),
        ]);
        let work = SurfaceMesh {
            nodes,
            boundary,
            ..Default::default()
        };
        let found = crate::patch::patches(&work);
        (tri, work, found)
    }

    // oracle: spec E4-07 step 6.3, every patch is covered by facets of the store. The refill for `b` takes both
    // triangles of the finished `a` out of the store (issue #3424), so `a` is recovered again.
    #[test]
    fn a_patch_a_later_refill_destroys_is_recovered_again() {
        let (mut tri, mut work, mut found) = a_refill_beside_a_finished_patch();
        for (tag, tris) in &work.boundary {
            let all = tris.iter().all(|t| tri.has_facet(t.map(|i| i as u32)));
            assert_eq!(all, tag == "a", "{tag} before");
        }
        recover_patches(&mut tri, &mut work, &mut found, &[], &mut Vec::new())
            .expect("both patches are recovered");
        for (tag, tris) in &work.boundary {
            for t in tris {
                assert!(tri.has_facet(t.map(|i| i as u32)), "{tag} {t:?}");
            }
        }
    }

    /// Three patches of one triangle each, `[0, 1, 2]`, `[1, 2, 3]` and `[2, 3, 4]`, in the store of `tets`.
    fn three_patches(
        nodes: Vec<Point3>,
        tets: &[[u32; 4]],
    ) -> (Triangulation, SurfaceMesh, Patches) {
        let tri = Triangulation::from_tets(&nodes, tets);
        let one = |tag: &str, t| (tag.to_string(), vec![t]);
        let boundary = BTreeMap::from([
            one("a", [0, 1, 2]),
            one("b", [1, 2, 3]),
            one("c", [2, 3, 4]),
        ]);
        let work = SurfaceMesh {
            nodes,
            boundary,
            ..Default::default()
        };
        let found = crate::patch::patches(&work);
        (tri, work, found)
    }

    // oracle: spec E4-07 step 6.1, every segment is an edge of the store. A refill of the first pass takes one out (the case of
    // issue #3424 on ctc_05 rd), so the segments are recovered again and every patch ends covered.
    #[test]
    fn a_segment_a_refill_takes_out_is_recovered_again() {
        let nodes = vec![
            p(0.49, 0.538, 0.252),
            p(0.985, 0.627, 0.975),
            p(0.617, 0.105, 0.987),
            p(0.317, 0.658, 0.532),
            p(0.303, 0.846, 0.233),
            p(0.435, 0.938, 0.116),
            p(0.74, 0.037, 0.861),
        ];
        let tets = [
            [5, 3, 1, 4],
            [4, 6, 3, 0],
            [5, 6, 0, 1],
            [2, 5, 3, 1],
            [0, 6, 3, 2],
            [2, 4, 3, 5],
            [2, 4, 5, 6],
            [4, 6, 0, 5],
            [2, 5, 1, 6],
            [2, 4, 6, 3],
        ];
        let (mut tri, mut work, mut found) = three_patches(nodes, &tets);
        let whole = |tri: &Triangulation, found: &Patches| {
            let stars = Stars::of(tri);
            found
                .segments
                .iter()
                .all(|e| stars.has_edge(tri, e[0] as u32, e[1] as u32))
        };
        assert!(whole(&tri, &found), "every segment is there before");
        let mut once = (tri.clone(), work.clone(), found.clone());
        patch_pass(&mut once.0, &mut once.1, &mut once.2).expect("one pass");
        assert!(!whole(&once.0, &once.2), "one pass loses a segment");
        recover_patches(&mut tri, &mut work, &mut found, &[], &mut Vec::new()).expect("all three");
        assert!(whole(&tri, &found));
        for t in work.boundary.values().flatten() {
            assert!(tri.has_facet(t.map(|i| i as u32)), "{t:?}");
        }
    }

    // oracle: spec E4-07 step 6.3, the triangles that stand for a patch cover it. This bent patch is read from the store as two
    // triangles around a hole, which must end in an error naming the patch, not in a surface with the hole.
    #[test]
    fn a_patch_read_with_a_hole_is_refused_by_name() {
        let pts = [
            p(1.275809, -0.292145, -0.004959),
            p(0.482380, 0.449951, -0.002408),
            p(-0.124214, 1.007591, 0.003796),
            p(-1.285388, -0.132961, 0.001653),
            p(-0.174892, -0.637799, -0.004407),
            p(-0.459250, 0.004679, 0.356227),
            p(-0.139723, -0.280482, -1.174953),
        ];
        let (mut tri, patch) = patch_in_store(&pts, 5, &[[0, 1, 2], [0, 2, 3], [0, 3, 4]]);
        assert!(
            !is_sheet(&patch, &represent(&tri, &patch)),
            "read with a hole"
        );
        let mut work = SurfaceMesh {
            nodes: pts.to_vec(),
            boundary: BTreeMap::from([("t".to_string(), patch.triangles.clone())]),
            ..Default::default()
        };
        let mut found = Patches {
            segments: patch.outline.clone(),
            patches: vec![patch],
        };
        match recover_patches(&mut tri, &mut work, &mut found, &[], &mut Vec::new()) {
            Err(TetError::UnrecoverableFacet { tag, .. }) => assert_eq!(tag, "t"),
            other => panic!("{other:?}"),
        }
    }

    // oracle: closed form. The edge 3-4 of `c` and the triangle of `a` cross, so no mesh holds both as facets: the call ends, and
    // the error names a patch the store does not cover, not a triangle elsewhere.
    #[test]
    fn a_patch_no_pass_mends_is_refused_by_name() {
        let nodes = vec![
            p(0.017, 0.609, 0.044),
            p(0.82, 0.606, 0.028),
            p(0.779, 0.898, 0.003),
            p(0.457, 0.591, 0.048),
            p(0.38, 0.82, 0.013),
            p(0.24, 0.92, 0.015),
            p(0.425, 0.239, 0.021),
        ];
        let tets = [
            [1, 0, 3, 4],
            [1, 0, 4, 6],
            [4, 1, 2, 3],
            [2, 0, 4, 3],
            [2, 0, 5, 4],
            [4, 2, 1, 6],
            [0, 5, 4, 6],
            [1, 0, 6, 3],
            [2, 0, 3, 5],
        ];
        let (mut tri, mut work, mut found) = three_patches(nodes, &tets);
        match recover_patches(&mut tri, &mut work, &mut found, &[], &mut Vec::new()) {
            Err(TetError::UnrecoverableFacet { nodes, tag }) => {
                assert_eq!((nodes, tag.as_str()), ([2, 3, 4], "c"));
            }
            other => panic!("{other:?}"),
        }
    }

    // oracle: spec E4-07 step 6.3, the patch is one sheet: each outline edge in one triangle, every other edge in two. The store
    // has a flat tet of the patch's nodes 1, 2, 3, 4, and both its pairs of facets are reached from the outline.
    #[test]
    fn a_flat_tet_of_patch_vertices_is_read_on_one_side_only() {
        let pts = [
            p(-0.189298, 1.239705, -0.000458),
            p(-0.814742, -0.035609, -0.001166),
            p(-0.004238, -0.737204, -0.004612),
            p(0.587095, -0.590640, 0.004172),
            p(0.786735, 0.764949, -0.000559),
            p(0.229552, 0.189375, 1.229352),
            p(-0.122736, -0.142900, -1.036022),
        ];
        let (tri, patch) = patch_in_store(&pts, 5, &[[0, 1, 2], [0, 2, 3], [0, 3, 4]]);
        assert!(has_tet_within(&tri, 5), "the store has the flat tet");
        let got = represent(&tri, &patch);
        assert!(is_sheet(&patch, &got), "{got:?}");
        assert_eq!(got.len(), patch.triangles.len());
    }

    // oracle: ADR-0056. A store with a tet of four patch vertices has facets in the patch's plane that no input
    // triangle owns (the tet's other faces); the output is the patch's triangles only, so as many as the input.
    #[test]
    fn a_tet_of_four_patch_vertices_adds_no_facet_to_the_patch() {
        let pent = [
            p(0., 0., 0.),
            p(2., 0., 0.3),
            p(3., 1.5, 0.),
            p(1., 3., 0.3),
            p(-1., 1.5, 0.),
            p(-0.5, 1., -1.2),
        ];
        let (tri, patch) = patch_in_store(&pent, 5, &[[0, 1, 2], [0, 2, 3], [0, 3, 4]]);
        assert!(has_tet_within(&tri, 5), "a tet of four patch vertices");
        assert!((0..3).any(|k| !tri.has_facet(patch.triangles[k].map(|i| i as u32))));
        let got = represent(&tri, &patch);
        assert_eq!(got.len(), patch.triangles.len(), "{got:?}");
    }

    // oracle: the scan itself (CR #3210's local scans): `represent_near`, reading only the stars of the patch's
    // vertices, returns what `represent` returns over every tet, on the folded patch, the patch with a tet of four
    // patch vertices, and a patch the store already holds.
    #[test]
    fn represent_near_reads_what_the_scan_of_every_tet_reads() {
        let fold = [
            p(-1., 0., 1.),
            p(0., -1., 0.),
            p(1., 0., 1.),
            p(0., 1., 0.),
            p(0., 0.25, 1.25),
        ];
        let pent = [
            p(0., 0., 0.),
            p(2., 0., 0.3),
            p(3., 1.5, 0.),
            p(1., 3., 0.3),
            p(-1., 1.5, 0.),
            p(-0.5, 1., -1.2),
        ];
        let cases = [
            patch_in_store(&fold, 4, &[[0, 1, 2], [0, 2, 3]]),
            patch_in_store(&fold, 4, &[[0, 1, 3], [1, 2, 3]]),
            patch_in_store(&pent, 5, &[[0, 1, 2], [0, 2, 3], [0, 3, 4]]),
        ];
        for (tri, patch) in &cases {
            assert_eq!(
                represent_near(tri, patch, &Stars::of(tri)),
                represent(tri, patch),
                "{:?}",
                patch.triangles
            );
        }
    }

    // oracle: study section 2.3 and 5 (disc-fan-N16 fails today at the point cap after 19.84 s). A fan-triangulated
    // cocircular 16-gon slab: each cap is one patch and its fan chords are no segment, so no Steiner point lands on
    // the rim (the nodes at z = 0 and 0.1 are the rim; a rim point keeps one of those two z values exactly).
    #[test]
    fn a_fan_triangulated_16_gon_slab_recovers_with_no_rim_steiner_point() {
        let r = recover(&disc_fan(16), &[]).expect("the slab recovers");
        for st in &r.steiner {
            let z = st.at.z.value();
            assert!(z != 0. && z != 0.1, "a rim point {:?}", st.at);
        }
        assert!(rumi_validate::Validate::validate(&r.mesh).is_pass());
    }

    fn box_surface() -> SurfaceMesh {
        let mut nodes = Vec::new();
        for x in [0., 1.] {
            for y in [0., 1.] {
                for z in [0., 1.] {
                    nodes.push(p(x, y, z));
                }
            }
        }
        // Node index = 4x + 2y + z. Two outward triangles per face.
        let faces = [
            ("-x", [[0, 1, 3], [0, 3, 2]]),
            ("+x", [[4, 6, 7], [4, 7, 5]]),
            ("-y", [[0, 4, 5], [0, 5, 1]]),
            ("+y", [[2, 3, 7], [2, 7, 6]]),
            ("-z", [[0, 2, 6], [0, 6, 4]]),
            ("+z", [[1, 5, 7], [1, 7, 3]]),
        ];
        let boundary = faces
            .iter()
            .map(|(t, tris)| (t.to_string(), tris.to_vec()))
            .collect();
        SurfaceMesh {
            nodes,
            boundary,
            shells: vec![faces.iter().map(|(t, _)| t.to_string()).collect()],
            genus: vec![0],
        }
    }

    // oracle: #1782: the kept pre-carve store carved again is the mesh's tets.
    #[test]
    fn the_kept_store_carved_again_equals_the_meshs_tets() {
        let r = recover(&box_surface(), &[]).expect("the box recovers");
        let again = carve(&r.store.tri, &r.store.tris).expect("the kept store carves");
        assert!(!again.is_empty());
        assert_eq!(again, r.mesh.tets);
    }

    // oracle: spec E4-07 Errors, "not one closed shell". Two disjoint boxes are two shells; the carve would mesh them.
    #[test]
    fn a_surface_of_two_shells_is_invalid() {
        let one = box_surface();
        let n = one.nodes.len();
        let mut two = one.clone();
        two.nodes.extend(
            one.nodes
                .iter()
                .map(|q| p(q.x.value() + 5., q.y.value(), q.z.value())),
        );
        let mut second = Vec::new();
        for (tag, tris) in &one.boundary {
            let moved = format!("{tag}'");
            two.boundary.insert(
                moved.clone(),
                tris.iter().map(|t| t.map(|i| i + n)).collect(),
            );
            second.push(moved);
        }
        two.shells.push(second);
        two.genus.push(0);
        assert!(matches!(
            recover(&two, &[]),
            Err(TetError::InvalidSurface { .. })
        ));
    }

    // oracle: closed form, the sorted pairs. Dropping the "-x" face (nodes 0,1,2,3) leaves edges [0,1], [0,2], [1,3]
    // and [2,3] in one triangle each (the diagonal [0,3] in none, but it is no edge of any triangle left); the least
    // is [0, 1].
    #[test]
    fn a_surface_with_several_bad_edges_names_the_least() {
        let mut open = box_surface();
        open.boundary.remove("-x");
        open.shells = vec![open.boundary.keys().cloned().collect()];
        for _ in 0..8 {
            match recover(&open, &[]) {
                Err(TetError::InvalidSurface { detail }) => {
                    assert!(detail.contains("edge [0, 1] is in 1 triangles"), "{detail}")
                }
                other => panic!("expected InvalidSurface, got {other:?}"),
            }
        }
    }

    // oracle: spec E4-07 Errors and degenerate table, `NoProgress`. A node c at the midpoint of the box edge
    // between nodes 0 = (0,0,0) and 1 = (0,0,1) lies on that edge, so the edge [0, 1] is missing and its midpoint
    // split lands exactly on c: no progress. The least tag of the edge [0, 1] is "-x" ("-x" < "-y" < "-z").
    #[test]
    fn a_node_at_an_edge_midpoint_gives_no_progress_naming_the_edge() {
        let mut s = box_surface();
        s.nodes.push(p(0., 0., 0.5));
        match recover(&s, &[]) {
            Err(TetError::NoProgress { a, b, tag }) => {
                assert_eq!((a, b, tag.as_str()), (0, 1, "-x"))
            }
            other => panic!("expected NoProgress, got {:?}", other.map(|r| r.steiner)),
        }
    }

    // oracle: spec E4-07 step 6c. A node on the box edge 0-1, 3e-7 mm past its midpoint, is within COINCIDENT (1e-6) of
    // the midpoint but not on it: the split makes no progress, as for an exact hit.
    #[test]
    fn a_node_within_coincident_of_a_midpoint_gives_no_progress() {
        let mut s = box_surface();
        s.nodes.push(p(0., 0., 0.5000003));
        match recover(&s, &[]) {
            Err(TetError::NoProgress { a, b, tag }) => {
                assert_eq!((a, b, tag.as_str()), (0, 1, "-x"))
            }
            other => panic!("expected NoProgress, got {:?}", other.map(|r| r.steiner)),
        }
    }

    // oracle: closed-form. A unit cube has volume 1, whatever tets fill it: the six-fold tet volumes are integer
    // determinants of 0/1 coordinates, so their sum is exactly 6.
    #[test]
    fn a_box_recovers_with_its_corners_as_the_only_nodes() {
        let surface = box_surface();
        let r = recover(&surface, &[]).unwrap();
        assert!(r.steiner.is_empty());
        assert_eq!(r.mesh.nodes, surface.nodes);
        assert_eq!(r.mesh.boundary, surface.boundary);
        assert!(r.mesh.regions.iter().all(|x| x == "solid"));
        let sixfold: f64 = r
            .mesh
            .tets
            .iter()
            .map(|t| {
                let q = t.map(|i| r.mesh.nodes[i]);
                let d = |a: Point3, b: Point3| {
                    [
                        b.x.value() - a.x.value(),
                        b.y.value() - a.y.value(),
                        b.z.value() - a.z.value(),
                    ]
                };
                let (u, v, w) = (d(q[0], q[1]), d(q[0], q[2]), d(q[0], q[3]));
                u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
                    + u[2] * (v[0] * w[1] - v[1] * w[0])
            })
            .sum();
        assert_eq!(sixfold, 6.0);
    }

    /// A convex polytope: a unit square base and a top whose node 6 is raised, so the top's two triangles are
    /// the hull's only when their diagonal is 2-6. `diagonal` is the one the surface uses: `[2, 4]` is the hull's
    /// opposite (reflex seen from outside). Nodes: base 0 to 3 at z 0, top 4 to 7 at z 1 (6 raised).
    fn warped_cap(diagonal: [usize; 2]) -> SurfaceMesh {
        let nodes = vec![
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(1., 1., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(1., 0., 1.),
            p(1., 1., 1.25),
            p(0., 1., 1.),
        ];
        // Top, outward (+z): 4 5 6 7 counter-clockwise from above. Diagonal 4-6 or 5-7.
        let top = if diagonal == [4, 6] {
            vec![[4, 5, 6], [4, 6, 7]]
        } else {
            vec![[4, 5, 7], [5, 6, 7]]
        };
        let boundary = BTreeMap::from([
            ("base".to_string(), vec![[0, 2, 1], [0, 3, 2]]),
            ("top".to_string(), top),
            ("-y".to_string(), vec![[0, 1, 5], [0, 5, 4]]),
            ("+x".to_string(), vec![[1, 2, 6], [1, 6, 5]]),
            ("+y".to_string(), vec![[2, 3, 7], [2, 7, 6]]),
            ("-x".to_string(), vec![[3, 0, 7], [0, 4, 7]]),
        ]);
        SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    // oracle: spec E4-07 step 1 and ADR-0039. The top's diagonal 5-7 is reflex seen from outside (node 6 is raised
    // above the plane of 4, 5, 7), so the hull has 4-6 and the Delaunay mesh lacks 5-7 with nothing to flip: before
    // the pre-flip a Steiner point went on the protected tag. After it, one flip, no Steiner point, and the
    // boundary is the surface with that diagonal swapped.
    #[test]
    fn a_reflex_cap_diagonal_is_flipped_to_the_hulls_with_no_steiner_point() {
        let surface = warped_cap([5, 7]);
        let r = recover(&surface, &["top"]).unwrap();
        assert!(r.steiner.is_empty(), "{:?} {:?}", r.steiner, r.flips);
        let flip = Flip {
            old: [5, 7],
            new: [4, 6],
            tag: "top".to_string(),
        };
        assert_eq!(r.flips, vec![flip]);
        // The hull's own diagonal is left alone.
        let own = recover(&warped_cap([4, 6]), &["top"]).unwrap();
        assert!(own.flips.is_empty() && own.steiner.is_empty());
        let mut want = surface.boundary.clone();
        want.insert("top".to_string(), vec![[4, 5, 6], [4, 6, 7]]);
        let sets =
            |b: &BTreeMap<String, Vec<[usize; 3]>>| -> BTreeMap<String, BTreeSet<[usize; 3]>> {
                b.iter()
                    .map(|(k, v)| {
                        let canon = |t: &[usize; 3]| {
                            let i = (0..3).min_by_key(|&i| t[i]).unwrap();
                            [t[i], t[(i + 1) % 3], t[(i + 2) % 3]]
                        };
                        (k.clone(), v.iter().map(canon).collect())
                    })
                    .collect()
            };
        // ADR-0040: a triangle inside a patch is the store's, not the input's, so the coplanar side quads are compared
        // by node set and triangle count; the flipped cap "top" is two patches of one triangle and is exact.
        let (got, want) = (sets(&r.mesh.boundary), sets(&want));
        assert_eq!(got["top"], want["top"]);
        let nodes =
            |b: &BTreeSet<[usize; 3]>| -> BTreeSet<usize> { b.iter().flatten().copied().collect() };
        assert_eq!(
            got.keys().collect::<Vec<_>>(),
            want.keys().collect::<Vec<_>>()
        );
        for (tag, w) in &want {
            assert_eq!(
                (got[tag].len(), nodes(&got[tag])),
                (w.len(), nodes(w)),
                "{tag}"
            );
        }
        use rumi_validate::Validate;
        assert!(r.mesh.validate().is_pass());
    }

    // oracle: spec E4-07 step 1 as amended by ADR-0039 (#1539). The same reflex diagonal 5-7 under a tag not in
    // `protected` is left to the later steps: no pre-flip is reported.
    #[test]
    fn a_reflex_edge_inside_an_unprotected_tag_is_not_pre_flipped() {
        let r = recover(&warped_cap([5, 7]), &["-x"]).unwrap();
        assert!(r.flips.is_empty(), "{:?}", r.flips);
    }

    // oracle: spec E4-07 Errors: a missing item on a protected tag is typed, its tag the least protected one.
    #[test]
    fn a_missing_item_on_a_protected_tag_is_typed_else_not_implemented() {
        let s = box_surface();
        // Edge 0-3 is the diagonal of "-x" (tags: "-x" only).
        assert_eq!(
            missing_edge(&s, &["-x"], 3, 0),
            TetError::UnrecoverableEdge {
                a: 0,
                b: 3,
                tag: "-x".into()
            }
        );
        assert_eq!(missing_edge(&s, &["+x"], 0, 3), TetError::NotImplemented);
        // Edge 0-2 is "-x" and "-z": the least protected tag of the two is "-x".
        assert_eq!(
            missing_edge(&s, &["-z", "-x"], 0, 2),
            TetError::UnrecoverableEdge {
                a: 0,
                b: 2,
                tag: "-x".into()
            }
        );
        // Triangle [0,1,3] of "-x": its edges 0-1 (-x,-y), 1-3 (-x,+z), 0-3 (-x).
        assert_eq!(
            missing_facet(&s, &["-x"], [0, 1, 3]),
            TetError::UnrecoverableFacet {
                nodes: [0, 1, 3],
                tag: "-x".into()
            }
        );
        assert_eq!(
            missing_facet(&s, &["-y"], [0, 1, 3]),
            TetError::NotImplemented
        );
    }

    // oracle: closed-form. A bipyramid with far apexes has the triangle between them, so the apex edge is
    // missing and one 2-3 flip adds it; a cube's 12 edges and 6 face diagonals are the 18 of a 12-triangle
    // surface (Euler: E = 3F / 2).
    #[test]
    fn a_bipyramids_missing_apex_edge_is_recovered_by_one_23_flip() {
        let pts = vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., 2.),
            p(0., 0., -2.),
        ];
        let mut tri = crate::delaunay(&pts).unwrap();
        assert_eq!(tri.live_count(), 2);
        assert!(tri.find_edge(3, 4).is_none());
        assert!(recover_edges(&mut tri, &[[3, 4]]).is_empty());
        assert_eq!(tri.live_count(), 3);
        assert!(tri.is_closed());
        assert!(tri.find_edge(3, 4).is_some());
    }

    #[test]
    fn a_boxs_18_surface_edges_are_all_present_after_recovery() {
        let mut surface = box_surface();
        // Take the "-z" face's other diagonal when the Delaunay store holds this one (a hull edge, so
        // the recovery is a hull 4-4 flip): the surface then has an edge the store lacks.
        let tri = crate::delaunay(&surface.nodes).unwrap();
        let tris = surface.boundary.get_mut("-z").unwrap();
        let [t0, t1] = [tris[0], tris[1]];
        let shared: Vec<usize> = t0.iter().copied().filter(|x| t1.contains(x)).collect();
        let o0 = t0.iter().copied().find(|x| !shared.contains(x)).unwrap();
        let o1 = t1.iter().copied().find(|x| !shared.contains(x)).unwrap();
        if tri.find_edge(shared[0] as u32, shared[1] as u32).is_some() {
            *tris = vec![[o0, shared[0], o1], [o1, shared[1], o0]];
        }
        let edges = surface_edges(&surface);
        assert_eq!(edges.len(), 18);
        let mut tri = tri;
        let absent = edges
            .iter()
            .filter(|&&[a, b]| tri.find_edge(a, b).is_none())
            .count();
        assert!(absent > 0, "a diagonal is missing before recovery");
        assert!(recover_edges(&mut tri, &edges).is_empty());
        assert!(tri.is_closed());
        for [a, b] in edges {
            assert!(tri.find_edge(a, b).is_some(), "edge {a}-{b}");
        }
    }

    // oracle: closed-form. The bipyramid's apex edge 3-4 is the z axis; the segment 0-5 from (1,0,0) to
    // (-1,0,0) meets it at the origin, so recovering 0-5 would have to flip 3-4 away. 3-4 is recovered
    // first (sorted order), so it is marked and 0-5 is reported missing, never flipped in.
    #[test]
    fn a_recovered_edge_is_not_flipped_away_by_a_later_edge() {
        let pts = vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., 2.),
            p(0., 0., -2.),
            p(-1., 0., 0.),
        ];
        let mut tri = crate::delaunay(&pts).unwrap();
        assert!(tri.find_edge(3, 4).is_none() && tri.find_edge(0, 5).is_none());
        let missing = recover_edges(&mut tri, &[[3, 4], [0, 5]]);
        assert_eq!(missing, vec![[0, 5]]);
        assert!(tri.find_edge(3, 4).is_some());
        assert!(tri.is_closed());
    }

    // oracle: closed-form. After the apex edge 3-4 is recovered the equator triangle 0-1-2 is no longer a
    // facet: edge 3-4 crosses it with three tets around it, so one 3-2 flip makes 0-1-2 a facet again.
    #[test]
    fn a_triangle_crossed_by_one_tet_edge_is_recovered_by_a_32_flip() {
        let pts = vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., 2.),
            p(0., 0., -2.),
        ];
        let mut tri = crate::delaunay(&pts).unwrap();
        assert!(recover_edges(&mut tri, &[[3, 4]]).is_empty());
        assert_eq!(tri.live_count(), 3);
        assert!(!tri.has_facet([0, 1, 2]));
        let edges = [[0, 1], [0, 2], [1, 2]];
        assert!(recover_facets(&mut tri, &[[0, 1, 2]], &edges).is_empty());
        assert_eq!(tri.live_count(), 2);
        assert!(tri.is_closed());
        assert!(tri.has_facet([0, 1, 2]));
        assert!(tri.find_edge(3, 4).is_none());
    }

    /// Schönhardt's twisted prism: a regular triangle at z = 0 and its copy at z = 1 twisted by 30 degrees, each
    /// side quad `i` split along the diagonal from bottom node `i` to top node `i + 1`, which is the reflex one.
    /// Bottom nodes 0..3, top nodes 3..6. Each side triangle has its own tag (`s<i>a`, `s<i>b`), so no edge has
    /// two triangles of one tag and ADR-0039's same-tag pre-flip leaves the prism alone: it stays step 6's oracle.
    fn schoenhardt() -> SurfaceMesh {
        let ang = |k: usize, twist: f64| (k as f64 * 120. + twist).to_radians();
        let mut nodes = Vec::new();
        for (z, twist) in [(0., 0.), (1., 30.)] {
            for k in 0..3 {
                nodes.push(p(ang(k, twist).cos(), ang(k, twist).sin(), z));
            }
        }
        let mut boundary = BTreeMap::new();
        boundary.insert("bot".to_string(), vec![[0, 2, 1]]);
        boundary.insert("top".to_string(), vec![[3, 4, 5]]);
        for i in 0..3 {
            let j = (i + 1) % 3;
            boundary.insert(format!("s{i}a"), vec![[i, j, 3 + j]]);
            boundary.insert(format!("s{i}b"), vec![[i, 3 + j, 3 + i]]);
        }
        SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    // oracle: closed form. The prism needs a Steiner point (above); only quad 2's two tags are unprotected, so the point
    // splits the diagonal of quad 2, the edge from node 2 to node 3 that Delaunay lacks, at its midpoint, and one point is
    // enough. The mesh then has the 7th node there and a boundary of 8 + 2 triangles (the edge's two triangles, s2a and s2b, split in two).
    // The point's tag is the least tag of the triangles incident to the split edge (spec E4-07 step 6), s2a.
    #[test]
    fn an_edge_no_flip_recovers_gets_one_steiner_point_at_its_midpoint() {
        let s = schoenhardt();
        let r = recover(&s, &["bot", "top", "s0a", "s0b", "s1a", "s1b"])
            .expect("one Steiner point is enough");
        assert_eq!(r.steiner.len(), 1, "{:?}", r.steiner);
        let (a, b) = (s.nodes[2], s.nodes[3]);
        // Si's split point (spec E4-07 step 6.1, ADR-0040) on this diagonal is its midpoint to rounding.
        let mid = |u: Length, v: Length| Length::new((u.value() + v.value()) / 2.);
        let want = Point3 {
            x: mid(a.x, b.x),
            y: mid(a.y, b.y),
            z: mid(a.z, b.z),
        };
        assert_eq!(r.steiner[0].tag, "s2a");
        assert!(
            crate::within_coincident(&r.steiner[0].at, &want),
            "{:?}",
            r.steiner[0]
        );
        assert_eq!(r.mesh.nodes.len(), 7);
        assert_eq!(r.mesh.nodes[6], r.steiner[0].at);
        assert_eq!(
            r.mesh.boundary["s2a"].len() + r.mesh.boundary["s2b"].len(),
            4
        );
    }

    // oracle: closed form. Schönhardt's polyhedron has no tetrahedralization without a Steiner point (Cheng, Dey
    // and Shewchuk 2012, ch. 5), so with every tag protected the last resort (ADR-0038) puts exactly one point at
    // the chord midpoint of a quad diagonal Delaunay lacks, under that quad's tag, and the mesh passes the checks.
    #[test]
    fn schoenhardts_prism_with_every_tag_protected_gets_one_steiner_point_as_the_last_resort() {
        let s = schoenhardt();
        let all: Vec<&str> = s.boundary.keys().map(String::as_str).collect();
        let r = recover(&s, &all).expect("a protected tag is the last resort, not a ban");
        assert_eq!(r.steiner.len(), 1, "{:?} {:?}", r.steiner, r.flips);
        let mid = |u: Length, v: Length| Length::new((u.value() + v.value()) / 2.);
        // Si's split point (spec E4-07 step 6.1, ADR-0040) is the diagonal's midpoint to rounding.
        let on_a_diagonal = (0..3).any(|i| {
            let (a, b) = (s.nodes[i], s.nodes[3 + (i + 1) % 3]);
            let want = Point3 {
                x: mid(a.x, b.x),
                y: mid(a.y, b.y),
                z: mid(a.z, b.z),
            };
            r.steiner[0].tag == format!("s{i}a")
                && crate::within_coincident(&r.steiner[0].at, &want)
        });
        assert!(on_a_diagonal, "{:?}", r.steiner[0]);
        assert_eq!(r.mesh.nodes.len(), 7);
        use rumi_validate::Validate;
        assert!(r.mesh.validate().is_pass());
    }

    // oracle: property. A parallelepiped whose faces are exactly coplanar (every coordinate a multiple of 2^-52 in
    // [1, 2), checked by `orient3d`) has, on the hull, quad faces whose surface diagonal the Delaunay hull does not
    // use, so the diagonal is recovered by a Steiner point at its midpoint. The midpoint of 1-7 rounds to a
    // point an ulp outside the +z face; it is inserted as is, by a hull split, and the mesh checker holds.
    #[test]
    fn a_coplanar_parallelepipeds_face_diagonals_need_no_steiner_point() {
        let o = [1.1646044061867815, 1.057652327043019, 1.296886309341072];
        let e = [
            [
                0.07717866846399457,
                0.02449063652809036,
                0.011598595204214357,
            ],
            [
                0.0038774283677149857,
                0.05715187854436432,
                0.021646045061864738,
            ],
            [
                0.005034824895525203,
                0.013105490683527954,
                0.06474160577518262,
            ],
        ];
        let mut nodes = Vec::new();
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    let v = [0, 1, 2].map(|c| {
                        o[c] + x as f64 * e[0][c] + y as f64 * e[1][c] + z as f64 * e[2][c]
                    });
                    nodes.push(p(v[0], v[1], v[2]));
                }
            }
        }
        let mut s = box_surface();
        s.nodes = nodes;
        let r = recover(&s, &[]).unwrap();
        // ADR-0040: a face diagonal inside a patch is no segment, so the faces need no Steiner point.
        assert!(r.steiner.is_empty(), "{:?}", r.steiner);
        use rumi_validate::Validate;
        assert!(r.mesh.validate().is_pass());
    }

    // oracle: spec E4-07 step 1 and the ulp-flat table row (triplet solid 0, z = -1.914: z values a few ulps apart).
    // The bottom face's four nodes carry three z values within 1e-15 mm; planarize puts them on the majority.
    #[test]
    fn an_ulp_flat_axis_face_is_planarized() {
        let z0 = -1.914_f64;
        let up = f64::from_bits(z0.to_bits() - 1); // next toward +0 for a negative value
        let up2 = f64::from_bits(z0.to_bits() - 2);
        let mut s = box_surface();
        for (n, z) in [(0, z0), (2, z0), (6, up), (4, up2)] {
            s.nodes[n].z = Length::new(z);
        }
        for n in [1, 3, 5, 7] {
            s.nodes[n].z = Length::new(1.0);
        }
        let r = recover(&s, &[]).unwrap();
        for n in [0, 2, 4, 6] {
            assert_eq!(r.mesh.nodes[n].z.value(), z0, "node {n}");
        }
        assert!(r.steiner.is_empty());
    }

    /// A 4 x 4 box whose bottom has a 2 x 2 lobe hanging below it, so the bottom face "A" (an annulus at
    /// z = 0, exactly planar) has nodes below its plane and its in-plane tet edges are interior to the hull.
    /// The corners are off the grid, so no four are cospherical. Seed 147 of a search over random dyadic
    /// jitters, with the annulus's 8 triangles as drawn (outer corners 0-3, top 4-7, lobe top 8-11, lobe
    /// bottom 12-15; "A" is wound outward, -z).
    fn lobed_box() -> SurfaceMesh {
        let nodes = [
            (0.375, 0.375, 0.0),
            (4.125, 0.75, 0.0),
            (4.0625, 4.0, 0.0),
            (0.75, 4.25, 0.0),
            (0.0, 0.0625, 1.0),
            (4.0625, 0.0625, 1.0),
            (4.0625, 4.0, 1.0),
            (0.4375, 4.1875, 1.0),
            (1.5625, 1.0625, 0.0),
            (3.625, 1.25, 0.0),
            (3.3125, 3.125, 0.0),
            (1.5, 3.1875, 0.0),
            (1.5, 1.375, -1.0),
            (3.6875, 1.375, -1.0),
            (3.5, 3.4375, -1.0),
            (1.5625, 3.625, -1.0),
        ]
        .map(|(x, y, z)| p(x, y, z));
        let a = vec![
            [0, 8, 1],
            [1, 8, 9],
            [1, 9, 2],
            [2, 9, 10],
            [2, 10, 3],
            [3, 10, 11],
            [3, 11, 0],
            [0, 11, 8],
        ];
        let (mut outer, mut lobe) = (vec![], vec![]);
        for i in 0..4 {
            let j = (i + 1) % 4;
            outer.push([i, j, j + 4]);
            outer.push([i, j + 4, i + 4]);
            lobe.push([8 + i, 12 + j, 8 + j]);
            lobe.push([8 + i, 12 + i, 12 + j]);
        }
        let boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::from([
            ("A".to_string(), a),
            ("top".to_string(), vec![[4, 5, 6], [4, 6, 7]]),
            ("bot".to_string(), vec![[12, 14, 13], [12, 15, 14]]),
            ("outer".to_string(), outer),
            ("lobe".to_string(), lobe),
        ]);
        SurfaceMesh {
            nodes: nodes.to_vec(),
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    // oracle: property + closed-form. Spec E4-07 step 4 and the degenerate table (CR #1413): the face "A" is
    // exactly planar, so its edges that the Delaunay mesh lacks cross in-plane tet edges, one of them with a ring
    // of 5 and the other of 3; flips do not remove the ring of 5, so before edge removal this surface ended
    // in `NoProgress` after Steiner bisection. With it, no Steiner point is needed, every surface edge is an
    // edge of the mesh, and the tets fill the surface: their six-fold volumes sum to the divergence theorem's
    // six-fold volume of the surface (both sums of dyadic products, so exact).
    #[test]
    fn a_planar_faces_edge_crossing_a_ring_of_5_is_recovered_without_a_steiner_point() {
        let surface = lobed_box();
        let r = recover(&surface, &[]).unwrap();
        assert!(r.steiner.is_empty());
        assert_eq!(r.mesh.nodes, surface.nodes);
        let have: BTreeSet<[usize; 2]> = r
            .mesh
            .tets
            .iter()
            .flat_map(|t| {
                (0..4).flat_map(move |i| (i + 1..4).map(move |j| [t[i].min(t[j]), t[i].max(t[j])]))
            })
            .collect();
        // The segments of the surface after the pre-flips (ADR-0039, ADR-0040: an edge inside a patch is no
        // segment, and the store's own diagonal may stand in for it).
        let after = SurfaceMesh {
            boundary: r.mesh.boundary.clone(),
            ..surface.clone()
        };
        for [a, b] in crate::patch::patches(&after).segments {
            assert!(have.contains(&[a, b]), "edge {a}-{b}");
        }
        let det = |q: [Point3; 4]| {
            let d = |a: Point3, b: Point3| {
                [
                    b.x.value() - a.x.value(),
                    b.y.value() - a.y.value(),
                    b.z.value() - a.z.value(),
                ]
            };
            let (u, v, w) = (d(q[0], q[1]), d(q[0], q[2]), d(q[0], q[3]));
            u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
                + u[2] * (v[0] * w[1] - v[1] * w[0])
        };
        let tets: f64 = r
            .mesh
            .tets
            .iter()
            .map(|t| det(t.map(|i| r.mesh.nodes[i])))
            .sum();
        // Six times the volume of the surface: the sum over its triangles of det(origin, a, b, c).
        let origin = surface.nodes[0];
        // The surface after the pre-flips is the result's boundary (no Steiner point).
        let closed: f64 = r
            .mesh
            .boundary
            .values()
            .flatten()
            .map(|t| {
                det([
                    origin,
                    r.mesh.nodes[t[0]],
                    r.mesh.nodes[t[1]],
                    r.mesh.nodes[t[2]],
                ])
            })
            .sum();
        assert_eq!(tets, closed);
    }

    /// A convex solid of six nodes: the exactly planar bottom quad `a, d, f, e` at z = 0 (outward -z), cut
    /// by its diagonal `a`-`f` where the Delaunay mesh has `d`-`e`, and `b`, `c` above. `d`-`e` is then an
    /// in-plane hull edge with a ring of 5 (two ghost tets, three finite), crossed by the missing `a`-`f`.
    /// Nodes: d 0, e 1, a 2, f 3, b 4, c 5. Every triangle is wound away from the centroid.
    fn hull_ring_5_solid() -> SurfaceMesh {
        let nodes = vec![
            p(0., -0.8, 0.),
            p(0., 0.8, 0.),
            p(-1., 0., 0.),
            p(1., 0., 0.),
            p(-0.3, 0., 1.),
            p(0.3, 0., 1.),
        ];
        let (d, e, a, f, b, c) = (0, 1, 2, 3, 4, 5);
        let faces = [
            ("bot", [a, d, f]),
            ("bot", [a, f, e]),
            ("side", [a, d, b]),
            ("side", [a, b, e]),
            ("side", [d, f, c]),
            ("side", [d, c, b]),
            ("side", [f, e, c]),
            ("side", [e, b, c]),
        ];
        let centroid = [0., 0., 0.4];
        let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
        for (tag, t) in faces {
            let q = t.map(|i| &nodes[i]);
            let u = [
                q[1].x.value() - q[0].x.value(),
                q[1].y.value() - q[0].y.value(),
                q[1].z.value() - q[0].z.value(),
            ];
            let v = [
                q[2].x.value() - q[0].x.value(),
                q[2].y.value() - q[0].y.value(),
                q[2].z.value() - q[0].z.value(),
            ];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let out = n[0] * (q[0].x.value() - centroid[0])
                + n[1] * (q[0].y.value() - centroid[1])
                + n[2] * (q[0].z.value() - centroid[2]);
            let t = if out > 0. { t } else { [t[0], t[2], t[1]] };
            boundary.entry(tag.to_string()).or_default().push(t);
        }
        SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    // oracle: closed-form + property. Spec E4-07 step 4 (CR #1419): the bottom face is exactly planar and on
    // the hull, its missing edge a-f crosses the in-plane hull tet edge d-e, whose ring is 5 (two ghost
    // tets); flips and 4-4 do not apply, so before edge removal on hull edges this took Steiner points.
    // With it, no Steiner point is needed and every surface edge is a mesh edge.
    #[test]
    fn a_planar_hull_faces_edge_crossing_a_hull_ring_of_5_is_recovered_without_a_steiner_point() {
        let surface = hull_ring_5_solid();
        let r = recover(&surface, &[]).unwrap();
        assert!(r.steiner.is_empty());
        assert_eq!(r.mesh.nodes, surface.nodes);
        let have: BTreeSet<[usize; 2]> = r
            .mesh
            .tets
            .iter()
            .flat_map(|t| {
                (0..4).flat_map(move |i| (i + 1..4).map(move |j| [t[i].min(t[j]), t[i].max(t[j])]))
            })
            .collect();
        for [a, b] in crate::patch::patches(&surface).segments {
            assert!(have.contains(&[a, b]), "segment {a}-{b}");
        }
        // ADR-0040: the bottom quad is one patch; the store's diagonal stands in for the input's, and every edge of
        // the patch's triangles is an edge of the mesh.
        let bot = r.patches.iter().find(|q| q.tag == "bot").unwrap();
        assert_eq!(bot.triangles.len(), 2);
        for t in &bot.triangles {
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                assert!(have.contains(&[t[i].min(t[j]), t[i].max(t[j])]), "{t:?}");
            }
        }
    }
}
