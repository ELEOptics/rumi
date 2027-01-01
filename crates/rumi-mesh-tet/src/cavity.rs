//! Spec E4-07 step 6.2 (ADR-0040): recover one patch's facet with no Steiner point.
//!
//! The tets the patch crosses are the cavity. A store edge in the plane that bounds the cavity (a *rim* edge) and is
//! no edge of a missing triangle is the store's own diagonal inside the missing region: the tets around it join
//! the cavity (rule 1, CR #3210). The cut, the face the halves share, is the missing triangles' regions, split at
//! rim edges, whose outline is all rim; a missing region the cavity does not reach stays the store's own in-plane
//! triangles (rule 2). The cavity is split by the patch plane into two half-cavities, each retetrahedralized by the
//! Delaunay tetrahedralization of its vertices (`insphere_sos`, so ties follow node ids). A half-cavity boundary
//! triangle the Delaunay misses expands the cavity by the tet across it; the gift-wrapping fallback (Diazzi et al.
//! 2023 sections 3.5 and 4.4) runs when the halves disagree on the patch, an expansion is not possible, or the
//! `8 * k + 32` round bound is reached. A convex half gift-wrap cannot fill is coned (rule 3); a closed half that
//! nothing fills takes the tets around its reflex edges, and the fallback repeats (rule 4).
//!
//! The cut's triangles are the patch's own, so both halves agree on the triangulation inside the cut by
//! construction and the recovered facet there is the input's (spec 6.3 allows the algorithm's choice; this keeps
//! the input's). Precondition: every outline edge of the patch is an edge of the store (step 6.1).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rumi_core::Point3;
use rumi_predicates::{Orientation, insphere_sos, orient3d};

use crate::TetError;
use crate::flip::facet;
use crate::patch::Patch;
use crate::recover::{Stars, flip_bound};
use crate::triangulation::{Tet, TetId, Triangulation};

type Tri = [u32; 3];

/// How a patch was recovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Path {
    /// No tet crossed the patch.
    Represented,
    /// Both half-cavities took their Delaunay tetrahedralization.
    Delaunay,
    /// At least one half-cavity was gift-wrapped.
    GiftWrap,
}

/// One half-cavity: its boundary triangles wound outward, and their vertices.
struct Half {
    boundary: Vec<Tri>,
    verts: BTreeSet<u32>,
}

fn sorted(mut f: Tri) -> Tri {
    f.sort_unstable();
    f
}

fn same_cycle(a: Tri, b: Tri) -> bool {
    a == b || a == [b[1], b[2], b[0]] || a == [b[2], b[0], b[1]]
}

fn reversed(f: Tri) -> Tri {
    [f[0], f[2], f[1]]
}

/// The facet of the positive finite tet `v` opposite slot `i`, wound outward (`v[i]` on its negative side).
fn outward(v: [u32; 4], i: usize) -> Tri {
    let r: Vec<u32> = (0..4).filter(|&j| j != i).map(|j| v[j]).collect();
    if (3 - i).is_multiple_of(2) {
        [r[0], r[2], r[1]]
    } else {
        [r[0], r[1], r[2]]
    }
}

/// Recover the facet of `patch` in `tri` with no Steiner point (spec E4-07 step 6.2), reading the store from `stars`
/// (its tets per vertex as it stands); `true` when the store changed. `limit` is [`crate::SearchLimits::find_steps_per_tet`].
pub(crate) fn recover_facet(
    tri: &mut Triangulation,
    patch: &Patch,
    stars: &Stars,
    limit: u32,
) -> Result<bool, TetError> {
    recover_with(tri, patch, stars, limit).map(|p| p != Path::Represented)
}

#[cfg(test)]
fn recover(tri: &mut Triangulation, patch: &Patch) -> Result<Path, TetError> {
    let stars = Stars::of(tri);
    recover_with(tri, patch, &stars, crate::DEFAULT_SEARCH_STEPS_PER_TET)
}

fn recover_with(
    tri: &mut Triangulation,
    patch: &Patch,
    stars: &Stars,
    limit: u32,
) -> Result<Path, TetError> {
    let plane = Plane {
        tri: patch.plane.map(|n| n as u32),
        own: patch
            .triangles
            .iter()
            .flatten()
            .map(|&n| n as u32)
            .collect(),
    };
    let plane = &plane;
    let unrecoverable = || TetError::UnrecoverableFacet {
        nodes: patch
            .triangles
            .iter()
            .map(|&t| sorted(t.map(|n| n as u32)))
            .min()
            .expect("a patch has a triangle")
            .map(|n| n as usize),
        tag: patch.tag.clone(),
    };
    let mut cavity = Cavity::new(crossed_from(tri, patch, plane, stars));
    if cavity.tets.is_empty() {
        return Ok(Path::Represented);
    }
    let missing: Vec<Tri> = patch
        .triangles
        .iter()
        .map(|&t| t.map(|n| n as u32))
        .filter(|&t| !stars.has_facet(tri, t))
        .collect();
    let bound = flip_bound(cavity.tets.len());
    let mut cut = settle(tri, &mut cavity, plane, &missing, stars);
    for _ in 0..=bound {
        let (upper, lower, outside) =
            halves(tri, &cavity.tets, plane, &cut).ok_or_else(unrecoverable)?;
        let fills = [
            delaunay_fill(&tri.points, &upper, limit)?,
            delaunay_fill(&tri.points, &lower, limit)?,
        ];
        if let [Ok(u), Ok(l)] = &fills {
            let news: Vec<[u32; 4]> = u.iter().chain(l).copied().collect();
            if assemble(tri, &cavity.tets, &news) {
                return Ok(Path::Delaunay);
            }
            break;
        }
        // A missing triangle of the cavity's own boundary expands the cavity by the tet across it; a missing
        // cut triangle (the halves disagree on the patch) or an impossible expansion goes to the fallback.
        let missed: Vec<Tri> = fills
            .iter()
            .filter_map(|f| f.as_ref().err())
            .flatten()
            .copied()
            .collect();
        let across: Option<Vec<TetId>> = missed
            .iter()
            .map(|k| {
                outside
                    .get(k)
                    .copied()
                    .filter(|&n| expandable(tri, n, plane))
            })
            .collect();
        match across {
            Some(add) if !add.is_empty() => {
                for n in add {
                    cavity.add(n);
                }
                cut = settle(tri, &mut cavity, plane, &missing, stars);
            }
            _ => break,
        }
    }
    // The fallback: each half gift-wrapped, or coned when convex (rule 3); a closed half neither fills takes the
    // tets around its reflex edges (rule 4), rules 1 and 2 run again, and the fallback repeats, under the bound.
    for _ in 0..=bound {
        let (upper, lower, _) = halves(tri, &cavity.tets, plane, &cut).ok_or_else(unrecoverable)?;
        let fills = [fill(&tri.points, &upper), fill(&tri.points, &lower)];
        if let [Some(u), Some(l)] = &fills {
            let news: Vec<[u32; 4]> = u.iter().chain(l).copied().collect();
            return if assemble(tri, &cavity.tets, &news) {
                Ok(Path::GiftWrap)
            } else {
                Err(unrecoverable())
            };
        }
        let mut reflex = Vec::new();
        for (h, f) in [&upper, &lower].into_iter().zip(&fills) {
            if f.is_none() {
                reflex.extend(reflex_growth(&tri.points, h).ok_or_else(unrecoverable)?);
            }
        }
        let before = cavity.tets.len();
        for [a, b] in reflex {
            for &n in stars.star(a) {
                if tri.tets[n as usize].v.contains(&b) && expandable(tri, n, plane) {
                    cavity.add(n);
                }
            }
        }
        if cavity.tets.len() == before {
            return Err(unrecoverable());
        }
        cut = settle(tri, &mut cavity, plane, &missing, stars);
    }
    Err(unrecoverable())
}

/// The cavity's tets, in the order they joined, and their set.
struct Cavity {
    tets: Vec<TetId>,
    set: HashSet<TetId>,
}

impl Cavity {
    fn new(tets: Vec<TetId>) -> Self {
        let set = tets.iter().copied().collect();
        Cavity { tets, set }
    }

    fn add(&mut self, n: TetId) {
        if self.set.insert(n) {
            self.tets.push(n);
        }
    }
}

fn key2(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// The cavity's rim: the edges in the plane that its outside facets above the plane use an odd number of times.
fn rim(tri: &Triangulation, cavity: &Cavity, plane: &Plane) -> HashSet<[u32; 2]> {
    let mut uses: HashMap<[u32; 2], usize> = HashMap::new();
    for &id in &cavity.tets {
        let t = tri.tets[id as usize];
        for i in 0..4 {
            if cavity.set.contains(&t.adj[i]) {
                continue;
            }
            let f = outward(t.v, i);
            let signs = f.map(|v| side(tri, plane, v));
            if !signs.contains(&Orientation::Positive) {
                continue;
            }
            for j in 0..3 {
                let k = (j + 1) % 3;
                if signs[j] == Orientation::Zero && signs[k] == Orientation::Zero {
                    *uses.entry(key2(f[j], f[k])).or_default() += 1;
                }
            }
        }
    }
    uses.into_iter()
        .filter(|&(_, n)| n % 2 == 1)
        .map(|(e, _)| e)
        .collect()
}

/// Rules 1 and 2 (CR #3210): while a rim edge is no edge of a missing triangle, every finite tet around it joins the
/// cavity; then the cut, the missing triangles' regions (split at rim edges) whose outline is all rim.
fn settle(
    tri: &Triangulation,
    cavity: &mut Cavity,
    plane: &Plane,
    missing: &[Tri],
    stars: &Stars,
) -> Vec<Tri> {
    let edges: HashSet<[u32; 2]> = missing
        .iter()
        .flat_map(|f| (0..3).map(move |j| key2(f[j], f[(j + 1) % 3])))
        .collect();
    let rim = loop {
        let rim = rim(tri, cavity, plane);
        let mut across: Vec<[u32; 2]> = rim
            .iter()
            .filter(|e| !edges.contains(*e))
            .copied()
            .collect();
        across.sort_unstable();
        let before = cavity.tets.len();
        for [a, b] in across {
            for &n in stars.star(a) {
                let t = tri.tets[n as usize];
                if !t.is_ghost() && t.v.contains(&b) {
                    cavity.add(n);
                }
            }
        }
        if cavity.tets.len() == before {
            break rim;
        }
    };
    // Regions of the missing triangles across their shared edges that are not rim, by union-find.
    let mut parent: Vec<usize> = (0..missing.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut by_edge: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    for (i, f) in missing.iter().enumerate() {
        for j in 0..3 {
            by_edge
                .entry(key2(f[j], f[(j + 1) % 3]))
                .or_default()
                .push(i);
        }
    }
    for (e, ts) in &by_edge {
        if !rim.contains(e) {
            for w in ts.windows(2) {
                let (a, b) = (root(&mut parent, w[0]), root(&mut parent, w[1]));
                parent[a] = b;
            }
        }
    }
    // A region with an outline edge (one of its triangles on it) that is not rim is not in the cut.
    let mut out: HashSet<usize> = HashSet::new();
    for (e, ts) in &by_edge {
        if rim.contains(e) {
            continue;
        }
        let mut per: HashMap<usize, usize> = HashMap::new();
        for &t in ts {
            *per.entry(root(&mut parent, t)).or_default() += 1;
        }
        out.extend(per.into_iter().filter(|&(_, n)| n == 1).map(|(r, _)| r));
    }
    (0..missing.len())
        .filter(|&i| !out.contains(&root(&mut parent, i)))
        .map(|i| missing[i])
        .collect()
}

/// Whether every edge of the half's boundary is in exactly two of its triangles.
fn closed(half: &Half) -> bool {
    let mut uses: HashMap<[u32; 2], usize> = HashMap::new();
    for f in &half.boundary {
        for j in 0..3 {
            *uses.entry(key2(f[j], f[(j + 1) % 3])).or_default() += 1;
        }
    }
    uses.values().all(|&n| n == 2)
}

/// The boundary edges of a closed half where it folds inward: the far vertex of one triangle on the edge is on the
/// positive (outer) side of the other. Sorted.
fn reflex_edges(points: &[Point3], half: &Half) -> Vec<[u32; 2]> {
    let p = |n: u32| points[n as usize];
    let mut by: BTreeMap<[u32; 2], Vec<Tri>> = BTreeMap::new();
    for &f in &half.boundary {
        for j in 0..3 {
            by.entry(key2(f[j], f[(j + 1) % 3])).or_default().push(f);
        }
    }
    by.into_iter()
        .filter(|(e, fs)| {
            let [f, g] = fs[..] else {
                return false;
            };
            let d = g
                .into_iter()
                .find(|v| !e.contains(v))
                .expect("a triangle has a third vertex");
            orient3d(p(f[0]), p(f[1]), p(f[2]), p(d)) == Orientation::Positive
        })
        .map(|(e, _)| e)
        .collect()
}

/// Rule 4 (CR #3210): the edges a half nothing fills grows the cavity around, its reflex edges; `None` for a half
/// that is not closed, which is refused rather than grown (an open half grows without end, as on ctc_03 rc).
fn reflex_growth(points: &[Point3], half: &Half) -> Option<Vec<[u32; 2]>> {
    closed(half).then(|| reflex_edges(points, half))
}

/// Rule 3 (CR #3210): a convex half (no vertex strictly outside a boundary triangle's plane) coned from its least
/// vertex off the plane of every boundary triangle not incident to it; `None` for a half that is not convex or has
/// no such vertex.
fn cone(points: &[Point3], half: &Half) -> Option<Vec<[u32; 4]>> {
    let p = |n: u32| points[n as usize];
    let o = |f: Tri, d: u32| orient3d(p(f[0]), p(f[1]), p(f[2]), p(d));
    let convex = half.boundary.iter().all(|&f| {
        half.verts
            .iter()
            .all(|&d| f.contains(&d) || o(f, d) != Orientation::Positive)
    });
    if !convex {
        return None;
    }
    let v = *half.verts.iter().find(|&&v| {
        half.boundary
            .iter()
            .all(|&f| f.contains(&v) || o(f, v) == Orientation::Negative)
    })?;
    Some(
        half.boundary
            .iter()
            .filter(|f| !f.contains(&v))
            .map(|&f| [f[0], f[2], f[1], v])
            .collect(),
    )
}

/// The patch plane: its seed triangle's three input nodes (`Patch.plane`, spec E4-07 step 6.0), and the
/// patch's own vertices, which are on it by definition (ADR-0056), however far `orient3d` puts them.
struct Plane {
    tri: Tri,
    own: BTreeSet<u32>,
}

fn side(tri: &Triangulation, plane: &Plane, n: u32) -> Orientation {
    if plane.own.contains(&n) {
        return Orientation::Zero;
    }
    let [a, b, c] = plane.tri.map(|i| tri.points[i as usize]);
    orient3d(a, b, c, tri.points[n as usize])
}

/// Whether the finite tet `id` has vertices strictly on both sides of the patch plane and its crossing edge pierces
/// the patch. Every outline edge is a store edge, so no section of a tet straddles the outline: one crossing point
/// (never on a store edge) decides the whole section. `sides` caches each vertex's side.
fn crosses(
    tri: &Triangulation,
    patch: &Patch,
    plane: &Plane,
    sides: &mut HashMap<u32, Orientation>,
    id: TetId,
) -> bool {
    let p = |n: u32| tri.points[n as usize];
    let t = tri.tets[id as usize];
    if t.is_ghost() {
        return false;
    }
    let signs =
        t.v.map(|n| *sides.entry(n).or_insert_with(|| side(tri, plane, n)));
    let (Some(u), Some(w)) = (
        signs.iter().position(|&s| s == Orientation::Positive),
        signs.iter().position(|&s| s == Orientation::Negative),
    ) else {
        return false;
    };
    let (pu, pw) = (p(t.v[u]), p(t.v[w]));
    patch.triangles.iter().any(|tr| {
        let [a, b, c] = tr.map(|n| p(n as u32));
        let o = [
            orient3d(pu, pw, a, b),
            orient3d(pu, pw, b, c),
            orient3d(pu, pw, c, a),
        ];
        !(o.contains(&Orientation::Positive) && o.contains(&Orientation::Negative))
    })
}

/// The finite tets that cross the patch (`crosses`), in id order, found from the stars of the patch's own vertices
/// across facets to crossing neighbours. A region of crossing tets is bounded in the plane by store edges between
/// the patch's own vertices (its outline is store edges, and no other node is in the plane inside it), and each
/// such edge is in a crossing tet of the region, so every region is reached.
fn crossed_from(tri: &Triangulation, patch: &Patch, plane: &Plane, stars: &Stars) -> Vec<TetId> {
    let mut sides: HashMap<u32, Orientation> = HashMap::new();
    let mut seen: HashSet<TetId> = HashSet::new();
    let mut out: Vec<TetId> = Vec::new();
    let mut queue: Vec<TetId> = Vec::new();
    for &v in &plane.own {
        for &id in stars.star(v) {
            if seen.insert(id) && crosses(tri, patch, plane, &mut sides, id) {
                out.push(id);
                queue.push(id);
            }
        }
    }
    while let Some(id) = queue.pop() {
        for n in tri.tets[id as usize].adj {
            if seen.insert(n) && crosses(tri, patch, plane, &mut sides, n) {
                out.push(n);
                queue.push(n);
            }
        }
    }
    out.sort_unstable();
    out
}

/// Every finite tet that crosses the patch, by a scan of the store: the oracle for `crossed_from`.
#[cfg(test)]
fn crossed(tri: &Triangulation, patch: &Patch, plane: &Plane) -> Vec<TetId> {
    let mut sides: HashMap<u32, Orientation> = HashMap::new();
    (0..tri.tets.len() as TetId)
        .filter(|&id| crosses(tri, patch, plane, &mut sides, id))
        .collect()
}

/// Whether the tet `n` may join the cavity: finite, on one side of the plane, with no facet in the plane.
fn expandable(tri: &Triangulation, n: TetId, plane: &Plane) -> bool {
    let t = tri.tets[n as usize];
    if t.is_ghost() {
        return false;
    }
    let signs = t.v.map(|v| side(tri, plane, v));
    let has = |s| signs.contains(&s);
    let zeros = signs.iter().filter(|&&s| s == Orientation::Zero).count();
    !(has(Orientation::Positive) && has(Orientation::Negative)) && zeros < 3
}

/// The two half-cavities and, per cavity boundary triangle (sorted), the tet across it. `None` if a boundary
/// triangle is in the plane or crosses it.
fn halves(
    tri: &Triangulation,
    cavity: &[TetId],
    plane: &Plane,
    cut: &[Tri],
) -> Option<(Half, Half, HashMap<Tri, TetId>)> {
    let inside: HashSet<TetId> = cavity.iter().copied().collect();
    let mut upper = Half {
        boundary: cut.iter().map(|&f| reversed(f)).collect(),
        verts: BTreeSet::new(),
    };
    let mut lower = Half {
        boundary: cut.to_vec(),
        verts: BTreeSet::new(),
    };
    let mut outside = HashMap::new();
    for &id in cavity {
        let t = tri.tets[id as usize];
        for i in 0..4 {
            let n = t.adj[i];
            if inside.contains(&n) {
                continue;
            }
            let f = outward(t.v, i);
            let signs = f.map(|v| side(tri, plane, v));
            let up = signs.contains(&Orientation::Positive);
            let down = signs.contains(&Orientation::Negative);
            match (up, down) {
                (true, false) => upper.boundary.push(f),
                (false, true) => lower.boundary.push(f),
                _ => return None,
            }
            outside.insert(sorted(f), n);
        }
    }
    for h in [&mut upper, &mut lower] {
        h.verts = h.boundary.iter().flatten().copied().collect();
    }
    Some((upper, lower, outside))
}

/// The tets of a half-cavity ([`delaunay_fill`]). `Err` holds the boundary triangles (sorted) the Delaunay lacks; empty when the flood leaks.
type Filled = Result<Vec<[u32; 4]>, Vec<Tri>>;

/// The Delaunay tetrahedralization of the half-cavity's vertices, cut down to the half-cavity by flooding from
/// the cut. [`TetError::Circling`] when one of its walks takes more than `limit` steps for each tet stored.
fn delaunay_fill(points: &[Point3], half: &Half, limit: u32) -> Result<Filled, TetError> {
    let seed = half.boundary.iter().find_map(|&f| {
        half.verts
            .iter()
            .find(|&&d| {
                let [a, b, c] = f.map(|n| points[n as usize]);
                orient3d(a, b, c, points[d as usize]) != Orientation::Zero
            })
            .map(|&d| [f[0] as usize, f[1] as usize, f[2] as usize, d as usize])
    });
    let Some(seed) = seed else {
        return Ok(Err(Vec::new()));
    };
    let Some(mut d) = Triangulation::from_seed(points, seed) else {
        return Ok(Err(Vec::new()));
    };
    for &v in &half.verts {
        if !seed.contains(&(v as usize)) {
            d.insert_at_within(v, limit)?;
        }
    }
    let facets: HashSet<Tri> = d
        .tets
        .iter()
        .filter(|t| !t.is_ghost())
        .flat_map(|t| (0..4).map(|i| facet(t.v, i)))
        .collect();
    let keys: HashSet<Tri> = half.boundary.iter().map(|&f| sorted(f)).collect();
    let missing: Vec<Tri> = keys
        .iter()
        .filter(|k| !facets.contains(*k))
        .copied()
        .collect();
    if !missing.is_empty() {
        return Ok(Err(missing));
    }
    // Flood from a tet on the inside of one boundary triangle, across the facets that are not boundary.
    let start = half.boundary.iter().find_map(|&f| {
        d.tets.iter().position(|t| {
            !t.is_ghost()
                && (0..4).any(|i| {
                    let o = outward(t.v, i);
                    same_cycle(o, f)
                })
        })
    });
    let Some(start) = start else {
        return Ok(Err(Vec::new()));
    };
    let mut seen = HashSet::from([start as TetId]);
    let mut queue = vec![start as TetId];
    let mut k = 0;
    while k < queue.len() {
        let t: Tet = d.tets[queue[k] as usize];
        k += 1;
        for i in 0..4 {
            if keys.contains(&facet(t.v, i)) {
                continue;
            }
            let n = t.adj[i];
            if d.tets[n as usize].is_ghost() {
                return Ok(Err(Vec::new()));
            }
            if seen.insert(n) {
                queue.push(n);
            }
        }
    }
    Ok(Ok(queue.iter().map(|&t| d.tets[t as usize].v).collect()))
}

/// The vertex of `verts` behind the outward triangle `f` whose circumsphere through `f` holds no other vertex
/// strictly inside, under `insphere_sos`.
fn apex(points: &[Point3], verts: &BTreeSet<u32>, f: Tri) -> Option<u32> {
    let p = |n: u32| points[n as usize];
    let [a, b, c] = f;
    let mut best: Option<u32> = None;
    for &d in verts {
        if f.contains(&d) || orient3d(p(a), p(b), p(c), p(d)) != Orientation::Negative {
            continue;
        }
        best = Some(match best {
            None => d,
            Some(e) => {
                // The tet (a, c, b, e) is positive.
                let inside = insphere_sos(
                    [p(a), p(c), p(b), p(e), p(d)],
                    [a as usize, c as usize, b as usize, e as usize, d as usize],
                );
                if inside == Orientation::Positive {
                    d
                } else {
                    e
                }
            }
        });
    }
    best
}

/// The fallback's fill of a half (step 5's rules): gift-wrapped, else coned when convex (rule 3), else, for a half of
/// several closed pieces that meet only at vertices, each piece coned alone (#3342: two convex pieces pinched at a
/// vertex have no reflex edge, yet their union is not convex). `None` when none fills it.
fn fill(points: &[Point3], half: &Half) -> Option<Vec<[u32; 4]>> {
    gift_wrap(points, half)
        .or_else(|| cone(points, half))
        .or_else(|| cone_pieces(points, half))
}

/// The pieces of a half: its boundary triangles grouped by shared edges (a piece meets another at vertices only), each
/// with its vertices, in the order of their first triangle.
fn pieces(half: &Half) -> Vec<Half> {
    let n = half.boundary.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut first_of: BTreeMap<[u32; 2], usize> = BTreeMap::new();
    for (i, f) in half.boundary.iter().enumerate() {
        for j in 0..3 {
            let e = key2(f[j], f[(j + 1) % 3]);
            match first_of.get(&e) {
                Some(&o) => {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, o));
                    parent[a] = b;
                }
                None => {
                    first_of.insert(e, i);
                }
            }
        }
    }
    let mut order: Vec<usize> = Vec::new();
    let mut of_root: BTreeMap<usize, Half> = BTreeMap::new();
    for (i, &f) in half.boundary.iter().enumerate() {
        let r = root(&mut parent, i);
        let piece = of_root.entry(r).or_insert_with(|| {
            order.push(r);
            Half {
                boundary: Vec::new(),
                verts: BTreeSet::new(),
            }
        });
        piece.boundary.push(f);
        piece.verts.extend(f);
    }
    order
        .into_iter()
        .filter_map(|r| of_root.remove(&r))
        .collect()
}

/// A half of two or more closed pieces, each coned alone (rule 3 per piece, #3342); `None` for a half of one piece, or
/// when a piece is not closed or does not cone.
fn cone_pieces(points: &[Point3], half: &Half) -> Option<Vec<[u32; 4]>> {
    let pieces = pieces(half);
    if pieces.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    for piece in &pieces {
        if !closed(piece) {
            return None;
        }
        out.extend(cone(points, piece)?);
    }
    Some(out)
}

/// Gift-wrap the half-cavity: from each front triangle, in sorted order, the apex of an empty circumsphere.
/// `None` if a triangle has no apex, a facet is used a third time or against its orientation, or the cap is hit.
fn gift_wrap(points: &[Point3], half: &Half) -> Option<Vec<[u32; 4]>> {
    let mut front: BTreeMap<Tri, Tri> = half.boundary.iter().map(|&f| (sorted(f), f)).collect();
    let mut closed: HashSet<Tri> = HashSet::new();
    let mut tets = Vec::new();
    // Only a guard against a wrap that never closes. One that does normally makes a few tets for each boundary triangle.
    let cap = 32 * half.boundary.len() + 64;
    while let Some((k, f)) = front.pop_first() {
        if tets.len() >= cap {
            return None;
        }
        let d = apex(points, &half.verts, f)?;
        let t = [f[0], f[2], f[1], d];
        tets.push(t);
        closed.insert(k);
        for i in 0..4 {
            let o = outward(t, i);
            let key = sorted(o);
            if key == k {
                continue;
            }
            match front.get(&key) {
                Some(&q) if same_cycle(q, o) => {
                    front.remove(&key);
                    closed.insert(key);
                }
                Some(_) => return None,
                None if closed.contains(&key) => return None,
                None => {
                    front.insert(key, reversed(o));
                }
            }
        }
    }
    Some(tets)
}

/// Replace the cavity by `news` if they close up against the cavity's outside; `false`, store untouched, if
/// not. Slots of the cavity are reused and the dead ones compacted away, as `flip`'s cluster writes do.
fn assemble(tri: &mut Triangulation, cavity: &[TetId], news: &[[u32; 4]]) -> bool {
    let inside: HashSet<TetId> = cavity.iter().copied().collect();
    let mut outside: HashMap<Tri, (TetId, usize)> = HashMap::new();
    for &t in cavity {
        let tet = tri.tets[t as usize];
        for i in 0..4 {
            let n = tet.adj[i];
            if !inside.contains(&n) {
                let j = (0..4)
                    .find(|&j| tri.tets[n as usize].adj[j] == t)
                    .expect("adjacency is symmetric");
                outside.insert(facet(tet.v, i), (n, j));
            }
        }
    }
    let mut seen: HashMap<Tri, usize> = HashMap::new();
    for &v in news {
        if tri.orientation(v) != Orientation::Positive {
            return false;
        }
        for i in 0..4 {
            *seen.entry(facet(v, i)).or_default() += 1;
        }
    }
    let closes = seen.iter().all(|(k, &n)| match n {
        2 => !outside.contains_key(k),
        1 => outside.contains_key(k),
        _ => false,
    }) && outside.keys().all(|k| seen.get(k) == Some(&1));
    if !closes {
        return false;
    }
    let mut slots = cavity.to_vec();
    slots.sort_unstable();
    let mut ids = Vec::with_capacity(news.len());
    for (m, &v) in news.iter().enumerate() {
        let tet = Tet {
            v,
            adj: [TetId::MAX; 4],
        };
        let id = if m < slots.len() {
            slots[m]
        } else {
            tri.tets.push(tet);
            (tri.tets.len() - 1) as TetId
        };
        tri.tets[id as usize] = tet;
        ids.push(id);
    }
    let mut open: HashMap<Tri, (TetId, usize)> = HashMap::new();
    for &id in &ids {
        for i in 0..4 {
            let k = facet(tri.tets[id as usize].v, i);
            if let Some(&(n, j)) = outside.get(&k) {
                tri.tets[id as usize].adj[i] = n;
                tri.tets[n as usize].adj[j] = id;
            } else if let Some((other, j)) = open.remove(&k) {
                tri.tets[id as usize].adj[i] = other;
                tri.tets[other as usize].adj[j] = id;
            } else {
                open.insert(k, (id, i));
            }
        }
    }
    let mut keep = ids
        .iter()
        .copied()
        .find(|&id| !tri.tets[id as usize].is_ghost());
    for &f in slots.iter().skip(news.len()).rev() {
        let last = (tri.tets.len() - 1) as TetId;
        if f != last {
            let moved = tri.tets[last as usize];
            tri.tets[f as usize] = moved;
            for n in moved.adj {
                tri.tets[n as usize].replace_adj(last, f);
            }
            if keep == Some(last) {
                keep = Some(f);
            }
        }
        tri.tets.pop();
    }
    if let Some(k) = keep {
        tri.last = k;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Length;

    /// The upper half of NIST ftc_08 ap242-e2's brep:224 cavity under B1's chord (#3342; the top, z = 40.4, of a
    /// 2.54 mm rib between the walls x = 143.4846 and x = 146.0246), after two rounds of rule 4: closed, 10 vertices
    /// (node ids in the comments), 14 boundary triangles wound outward. It is two closed convex pieces that meet at the
    /// one vertex 3907 (local 3), so no edge is reflex though the whole is not convex.
    fn ftc08_brep224_half() -> (Vec<Point3>, Half) {
        let bits: [[u64; 3]; 10] = [
            [0x406240c985f06f69, 0x40336a65c0bcdfd6, 0x40429e9733d7aa78], // 71
            [0x4061ef81d7dbf488, 0x40336a65c0bcdfd6, 0x40429e9733d7aa78], // 374
            [0x406240c985f06f69, 0x40302031eb507d81, 0x404433333333332b], // 494
            [0x4061ef81d7dbf488, 0x40302031eb507d81, 0x404433333333332b], // 3907
            [0x406240c985f06f69, 0x4023732c22abc936, 0x404433333333332b], // 4042
            [0x406240c985f06f69, 0x403686cdc54b1685, 0x404433333333332b], // 4043
            [0x4061ef81d7dbf488, 0x402724231174d7d5, 0x40429e9733d7aa78], // 4525
            [0x4061ef81d7dbf488, 0x403686cdc54b1685, 0x404433333333332b], // 4528
            [0x4061ef81d7dbf488, 0x4023732c22abc936, 0x404433333333332b], // 4529
            [0x406240c985f06f69, 0x4033b4541fdeca42, 0x404433333333332b], // 113098
        ];
        let points = bits
            .iter()
            .map(|b| Point3 {
                x: Length::new(f64::from_bits(b[0])),
                y: Length::new(f64::from_bits(b[1])),
                z: Length::new(f64::from_bits(b[2])),
            })
            .collect();
        let boundary: Vec<Tri> = vec![
            [2, 8, 4],
            [8, 2, 3],
            [5, 3, 9],
            [3, 5, 7],
            [2, 4, 6],
            [6, 4, 8],
            [6, 3, 2],
            [6, 8, 3],
            [1, 3, 7],
            [5, 9, 0],
            [7, 5, 0],
            [1, 7, 0],
            [9, 3, 0],
            [1, 0, 3],
        ];
        let verts = boundary.iter().flatten().copied().collect();
        (points, Half { boundary, verts })
    }

    /// Given [`ftc08_brep224_half`]; when the fallback fills it; then it is filled, and the fill is a tetrahedralization
    /// of it with no point added: every tet positive (exact `orient3d`), every boundary triangle a face of exactly one
    /// tet, wound as it is, and every other face of two tets, in opposite directions.
    /// oracle: measurement ftc_08 ap242-e2's B1 surface dump (#3342), the half logged where recover refused it; an
    /// exhaustive search in exact rationals finds a 5-tet fill of it with its volume exact
    #[test]
    fn a_half_of_two_convex_pieces_meeting_at_a_vertex_is_filled() {
        let (points, half) = ftc08_brep224_half();
        let tets = fill(&points, &half).expect("the pinched half is filled");
        let p = |n: u32| points[n as usize];
        let mut faces: BTreeMap<Tri, usize> = BTreeMap::new();
        for t in &tets {
            assert_eq!(
                orient3d(p(t[0]), p(t[1]), p(t[2]), p(t[3])),
                Orientation::Positive,
                "tet {t:?}"
            );
            // The faces wound outward of the tet [a, b, c, d] (positive): the one opposite each vertex.
            for f in [
                [t[0], t[2], t[1]],
                [t[0], t[1], t[3]],
                [t[1], t[2], t[3]],
                [t[0], t[3], t[2]],
            ] {
                *faces.entry(rotated(f)).or_default() += 1;
            }
        }
        for f in &half.boundary {
            assert_eq!(
                faces.remove(&rotated(*f)),
                Some(1),
                "boundary triangle {f:?}"
            );
        }
        for (f, n) in &faces {
            assert_eq!(*n, 1, "face {f:?}");
            let back = rotated([f[0], f[2], f[1]]);
            assert_eq!(
                faces.get(&back),
                Some(&1),
                "face {f:?} has no tet on its other side"
            );
        }
    }

    /// `f` rotated to start at its least node, its winding kept.
    fn rotated(f: Tri) -> Tri {
        let i = (0..3).min_by_key(|&i| f[i]).unwrap_or(0);
        [f[i], f[(i + 1) % 3], f[(i + 2) % 3]]
    }

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// The store of a quad `0..4` (z = 0) with apexes `4` above and `5` below, and the patch of its two
    /// triangles along the diagonal `0`-`2`.
    fn bipyramid(
        quad: [(f64, f64); 4],
        above: Point3,
        below: Point3,
        diagonal: [[usize; 3]; 2],
    ) -> (Triangulation, Patch) {
        let mut pts: Vec<Point3> = quad.iter().map(|&(x, y)| p(x, y, 0.)).collect();
        pts.push(above);
        pts.push(below);
        let mut t = Triangulation::from_seed(&pts, [0, 1, 2, 4]).expect("not flat");
        t.insert_at(3);
        t.insert_at(5);
        let patch = Patch {
            tag: "quad".into(),
            triangles: diagonal.to_vec(),
            plane: diagonal[0],
            outline: vec![[0, 1], [0, 3], [1, 2], [2, 3]],
        };
        (t, patch)
    }

    fn has_facet(t: &Triangulation, f: Tri) -> bool {
        t.tets
            .iter()
            .any(|tet| !tet.is_ghost() && (0..4).any(|i| facet(tet.v, i) == sorted(f)))
    }

    fn assert_valid(t: &Triangulation) {
        assert!(t.is_closed());
        for tet in t.tets.iter().filter(|x| !x.is_ghost()) {
            assert_eq!(t.orientation(tet.v), Orientation::Positive, "{tet:?}");
        }
    }

    // oracle: spec E4-07 step 6.2, "a square patch recovered as one facet with no point": a tilted quad whose
    // 2D Delaunay diagonal is 0-2, with an apex edge crossing it, so the store lacks the quad's facets.
    #[test]
    fn a_square_patch_missed_by_the_store_is_recovered_with_no_point() {
        let (mut t, patch) = bipyramid(
            [(0., 0.), (2., 0.), (2., 2.), (0., 2.5)],
            p(1., 1., 0.5),
            p(1., 1., -0.5),
            [[0, 1, 2], [0, 2, 3]],
        );
        assert!(
            t.find_edge(4, 5).is_some(),
            "setup: the apex edge crosses the quad"
        );
        assert!(
            !has_facet(&t, [0, 1, 2]) && !has_facet(&t, [0, 2, 3]),
            "setup: the store misses the facet"
        );
        let (points, tets) = (t.points.len(), t.live_count());
        assert_eq!(recover(&mut t, &patch), Ok(Path::Delaunay));
        assert_eq!(t.points.len(), points, "no Steiner point");
        assert!(has_facet(&t, [0, 1, 2]) && has_facet(&t, [0, 2, 3]));
        assert_eq!(t.live_count(), tets, "the quad's four tets become four");
        assert_valid(&t);
    }

    // oracle: spec E4-07 step 6.2 and ADR-0056: a patch's own vertices are on its plane by definition, so a
    // vertex one ulp off the plane of the first triangle still recovers as one facet.
    #[test]
    fn a_vertex_one_ulp_off_the_plane_is_still_on_it() {
        let ulp = f64::from_bits(0.0f64.to_bits() + 1);
        let mut pts: Vec<Point3> = [(0., 0., 0.), (2., 0., 0.), (2., 2., 0.), (0., 2.5, ulp)]
            .iter()
            .map(|&(x, y, z)| p(x, y, z))
            .collect();
        pts.push(p(1., 1., 0.5));
        pts.push(p(1., 1., -0.5));
        let mut t = Triangulation::from_seed(&pts, [0, 1, 2, 4]).expect("not flat");
        t.insert_at(3);
        t.insert_at(5);
        let patch = Patch {
            tag: "quad".into(),
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            plane: [0, 1, 2],
            outline: vec![[0, 1], [0, 3], [1, 2], [2, 3]],
        };
        assert!(
            t.find_edge(4, 5).is_some(),
            "setup: the apex edge crosses the quad"
        );
        assert_eq!(recover(&mut t, &patch), Ok(Path::Delaunay));
        assert!(has_facet(&t, [0, 1, 2]) && has_facet(&t, [0, 2, 3]));
        assert_valid(&t);
    }

    // oracle: metamorphic `crossed` takes each vertex's side once (own-meshers): it equals the tets found by taking
    // the side of every tet corner anew, on the crossed quad, the one-ulp quad (a patch vertex off the seed plane)
    // and the cocircular square.
    #[test]
    fn crossed_with_each_vertex_side_once_is_crossed_per_corner() {
        let per_corner = |t: &Triangulation, patch: &Patch, plane: &Plane| -> Vec<TetId> {
            let p = |n: u32| t.points[n as usize];
            let mut out = Vec::new();
            for (id, tet) in t.tets.iter().enumerate().filter(|(_, x)| !x.is_ghost()) {
                let signs = tet.v.map(|n| side(t, plane, n));
                let (Some(u), Some(w)) = (
                    signs.iter().position(|&s| s == Orientation::Positive),
                    signs.iter().position(|&s| s == Orientation::Negative),
                ) else {
                    continue;
                };
                let (pu, pw) = (p(tet.v[u]), p(tet.v[w]));
                if patch.triangles.iter().any(|tr| {
                    let [a, b, c] = tr.map(|n| p(n as u32));
                    let o = [
                        orient3d(pu, pw, a, b),
                        orient3d(pu, pw, b, c),
                        orient3d(pu, pw, c, a),
                    ];
                    !(o.contains(&Orientation::Positive) && o.contains(&Orientation::Negative))
                }) {
                    out.push(id as TetId);
                }
            }
            out
        };
        let ulp = f64::from_bits(0.0f64.to_bits() + 1);
        let cases = [
            bipyramid(
                [(0., 0.), (2., 0.), (2., 2.), (0., 2.5)],
                p(1., 1., 0.5),
                p(1., 1., -0.5),
                [[0, 1, 2], [0, 2, 3]],
            ),
            {
                let (mut t, patch) = bipyramid(
                    [(0., 0.), (2., 0.), (2., 2.), (0., 2.5)],
                    p(1., 1., 0.5),
                    p(1., 1., -0.5),
                    [[0, 1, 2], [0, 2, 3]],
                );
                t.points[3].z = Length::new(ulp);
                (t, patch)
            },
            bipyramid(
                [(0., 0.), (2., 0.), (2., 2.), (0., 2.)],
                p(1., 1., 0.5),
                p(1., 1., -0.5),
                [[0, 1, 3], [1, 2, 3]],
            ),
        ];
        for (t, patch) in &cases {
            let plane = Plane {
                tri: patch.plane.map(|n| n as u32),
                own: patch
                    .triangles
                    .iter()
                    .flatten()
                    .map(|&n| n as u32)
                    .collect(),
            };
            let got = crossed(t, patch, &plane);
            assert!(!got.is_empty(), "setup: the apex edge crosses the patch");
            assert_eq!(got, per_corner(t, patch, &plane));
        }
    }

    // oracle: property a patch of one triangle that is a facet of the store, with its own nodes as the plane, has no
    // crossed tet (`recover` skips such a patch, row tube-refine): every finite facet of the crossed quad's store, before
    // and after its recovery, and of the cocircular square's.
    #[test]
    fn a_patch_of_one_stored_facet_crosses_no_tet() {
        let quad = || {
            bipyramid(
                [(0., 0.), (2., 0.), (2., 2.), (0., 2.5)],
                p(1., 1., 0.5),
                p(1., 1., -0.5),
                [[0, 1, 2], [0, 2, 3]],
            )
        };
        let (before, _) = quad();
        let (mut after, patch) = quad();
        assert_eq!(recover(&mut after, &patch), Ok(Path::Delaunay));
        let (square, _) = bipyramid(
            [(0., 0.), (2., 0.), (2., 2.), (0., 2.)],
            p(1., 1., 0.5),
            p(1., 1., -0.5),
            [[0, 1, 3], [1, 2, 3]],
        );
        let mut seen = 0;
        for t in [&before, &after, &square] {
            for tet in t.tets.iter().filter(|x| !x.is_ghost()) {
                for i in 0..4 {
                    let f = outward(tet.v, i);
                    let one = Patch {
                        tag: "one".into(),
                        triangles: vec![f.map(|n| n as usize)],
                        plane: f.map(|n| n as usize),
                        outline: vec![],
                    };
                    let plane = Plane {
                        tri: f,
                        own: f.into_iter().collect(),
                    };
                    assert!(crossed(t, &one, &plane).is_empty(), "{f:?}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 0);
    }

    // oracle: spec E4-07 step 6.2 step 5, "a constructed cavity whose half-cavities overlap": a cocircular
    // square, so each half's Delaunay breaks the tie of its diagonal by node id; the halves disagree.
    #[test]
    fn halves_that_disagree_on_the_patch_are_gift_wrapped() {
        let (mut t, patch) = bipyramid(
            [(0., 0.), (2., 0.), (2., 2.), (0., 2.)],
            p(1., 1., 0.5),
            p(1., 1., -0.5),
            [[0, 1, 3], [1, 2, 3]],
        );
        assert!(
            t.find_edge(4, 5).is_some(),
            "setup: the apex edge crosses the square"
        );
        assert_eq!(recover(&mut t, &patch), Ok(Path::GiftWrap));
        assert!(has_facet(&t, [0, 1, 3]) && has_facet(&t, [1, 2, 3]));
        assert_valid(&t);
    }

    fn pb(x: u64, y: u64, z: u64) -> Point3 {
        Point3 {
            x: Length::new(f64::from_bits(x)),
            y: Length::new(f64::from_bits(y)),
            z: Length::new(f64::from_bits(z)),
        }
    }

    fn quad_patch(tag: &str, triangles: Vec<[usize; 3]>) -> Patch {
        let mut uses: BTreeMap<[usize; 2], usize> = BTreeMap::new();
        for t in &triangles {
            for j in 0..3 {
                let (a, b) = (t[j], t[(j + 1) % 3]);
                *uses.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        Patch {
            tag: tag.into(),
            plane: triangles[0],
            outline: uses
                .into_iter()
                .filter(|&(_, n)| n == 1)
                .map(|(e, _)| e)
                .collect(),
            triangles,
        }
    }

    // oracle: spec E4-07 step 6.2 rule 1 (CR #3210): the kite 0-1-2-3 on z = 0, whose 2D Delaunay diagonal 1-3 the
    // store keeps, and the patch split along 0-2. The apex edge 4-5 crosses only the store's triangle 0-1-3, so the
    // crossed tets alone have the rim 0-1, 1-3, 3-0, and 1-3 is no edge of a missing triangle: the tets around it
    // (those on the in-plane facet 1-2-3) join the cavity, and the patch's diagonal replaces the store's.
    #[test]
    fn a_store_diagonal_across_the_missing_region_brings_its_tets_into_the_cavity() {
        let pts = vec![
            p(0., 0., 0.),
            p(2., -1., 0.),
            p(4., 0., 0.),
            p(2., 1., 0.),
            p(4. / 3., 0., 0.5),
            p(4. / 3., 0., -0.5),
        ];
        let mut t = Triangulation::from_seed(&pts, [0, 1, 2, 4]).expect("not flat");
        t.insert_at(3);
        t.insert_at(5);
        assert!(
            has_facet(&t, [1, 2, 3]) && t.find_edge(4, 5).is_some(),
            "setup: the store's diagonal 1-3, one of its triangles crossed by 4-5"
        );
        let patch = quad_patch("kite", vec![[0, 1, 2], [0, 2, 3]]);
        let points = t.points.len();
        assert!(recover(&mut t, &patch).is_ok());
        assert_eq!(t.points.len(), points, "no Steiner point");
        assert!(has_facet(&t, [0, 1, 2]) && has_facet(&t, [0, 2, 3]));
        assert!(t.find_edge(1, 3).is_none(), "the store's diagonal is gone");
        assert_valid(&t);
    }

    // oracle: spec E4-07 step 6.2 rule 2 (CR #3210): the patch is two quads on z = 0. The square 0-1-2-3 is crossed
    // by the apex edge 4-5; the quad 1-6-7-2 is crossed by nothing and the store keeps its own diagonal 2-6, the patch
    // having 1-7. The cut is the crossed square alone; the other quad stays the store's in-plane triangles (step 6.3
    // reports them).
    #[test]
    fn a_missing_region_the_cavity_never_reaches_stays_the_stores_own() {
        let pts = vec![
            p(0., 0., 0.),
            p(2., 0., 0.),
            p(2., 2., 0.),
            p(0., 2.5, 0.),
            p(1., 1., 0.5),
            p(1., 1., -0.5),
            p(4., 0., 0.),
            p(4.2, 2.6, 0.),
        ];
        let mut t = Triangulation::from_seed(&pts, [0, 1, 2, 4]).expect("not flat");
        for v in [3, 5, 6, 7] {
            t.insert_at(v);
        }
        assert!(
            has_facet(&t, [1, 2, 6]) && has_facet(&t, [2, 6, 7]) && t.find_edge(4, 5).is_some(),
            "setup: the store's diagonal 2-6 in the second quad, the first crossed by 4-5"
        );
        let patch = quad_patch(
            "two-quads",
            vec![[0, 1, 2], [0, 2, 3], [1, 6, 7], [1, 7, 2]],
        );
        assert!(recover(&mut t, &patch).is_ok());
        assert!(has_facet(&t, [0, 1, 2]) && has_facet(&t, [0, 2, 3]));
        assert!(
            has_facet(&t, [1, 2, 6]) && has_facet(&t, [2, 6, 7]),
            "the second quad is the store's"
        );
        assert_valid(&t);
    }

    // oracle: spec E4-07 step 6.2 rule 3 (CR #3210), from NIST stc_10 ap242-e2's patch `brep:237` (its six cavity
    // tets, node ids in their order): the upper half is convex with two planar quad faces, and the insphere apex
    // takes the other diagonal of one, so gift-wrap leaves a face nothing closes; the half is coned instead.
    #[test]
    fn a_convex_half_gift_wrap_cannot_close_is_coned() {
        // 0 122, 1 379, 2 381, 3 384, 4 9212, 5 106416, 6 404102
        let pts = vec![
            pb(0x4061b00000000000, 0x4031dcb972e5af9c, 0x403c8b64aee11e6b),
            pb(0x4061700000000000, 0x4031dcb972e5af9c, 0x403c8b64aee11e6b),
            pb(0x4061700000000000, 0x4030ddda34d05172, 0x403e902c684a91ef),
            pb(0x4061700000000000, 0x4030ddda34d05172, 0x403f8a53c29343c1),
            pb(0x4061700000000000, 0x4031dcb972e5af9c, 0x404049cb3d5ab362),
            pb(0x4061b00000000000, 0x40330f7dc5305342, 0x403e7e794eb88eee),
            pb(0x4061b00000000000, 0x4031dcb972e5af9c, 0x403e8824311d4994),
        ];
        let tets = vec![
            [2, 5, 1, 4],
            [3, 5, 2, 4],
            [2, 0, 1, 5],
            [5, 6, 4, 3],
            [3, 6, 2, 5],
            [6, 0, 2, 5],
        ];
        let mut t = Triangulation::from_tets(&pts, &tets);
        let patch = quad_patch("brep:237", vec![[0, 6, 4], [1, 0, 4]]);
        assert!(recover(&mut t, &patch).is_ok());
        assert!(has_facet(&t, [0, 6, 4]) && has_facet(&t, [1, 0, 4]));
        assert_valid(&t);
    }

    // oracle: spec E4-07 step 6.2 rules 1, 4 and 3 (CR #3210), from NIST ftc_08 ap242-e2's patch `brep:224` (the
    // store's tets there, node ids in their order): the store's diagonal 4-6 crosses the patch's quad (rule 1), and
    // the upper half then has the reflex edge 1-6 and no tetrahedralization at all (an exact search over every tet
    // set on its six vertices finds none); the tet around 1-6 joins the cavity (rule 4) and the half is coned.
    #[test]
    fn a_half_with_no_tetrahedralization_takes_the_tets_around_its_reflex_edge() {
        // 0 71, 1 374, 2 5006, 3 5161, 4 5635, 5 113962, 6 179931
        let pts = vec![
            pb(0x406240c985f06f69, 0x40336a65c0bcdfd6, 0x40429e9733d7aa78),
            pb(0x4061ef81d7dbf488, 0x40336a65c0bcdfd6, 0x40429e9733d7aa78),
            pb(0x4061ef81d7dbf488, 0x40302031eb507d81, 0x404433333333332b),
            pb(0x406240c985f06f69, 0x403686cdc54b1685, 0x404433333333332b),
            pb(0x4061ef81d7dbf488, 0x403686cdc54b1685, 0x404433333333332b),
            pb(0x406240c985f06f69, 0x40325c76f1946572, 0x404583b1ea32eefd),
            pb(0x406240c985f06f69, 0x4032d706c0b0397d, 0x404433333333332b),
        ];
        let tets = vec![
            [1, 4, 2, 5],
            [1, 4, 5, 6],
            [1, 5, 2, 6],
            [4, 3, 5, 6],
            [4, 3, 6, 0],
            [1, 4, 6, 0],
            [1, 6, 2, 0],
        ];
        let mut t = Triangulation::from_tets(&pts, &tets);
        let patch = quad_patch("brep:224", vec![[3, 6, 2], [2, 4, 3]]);
        assert!(recover(&mut t, &patch).is_ok());
        assert!(has_facet(&t, [3, 6, 2]) && has_facet(&t, [2, 4, 3]));
        assert_valid(&t);
    }

    /// The outside facets of `tets`, wound outward, and their vertices.
    fn hull(tets: &[[u32; 4]]) -> Half {
        let mut uses: HashMap<Tri, usize> = HashMap::new();
        for &v in tets {
            for i in 0..4 {
                *uses.entry(facet(v, i)).or_default() += 1;
            }
        }
        let uses = &uses;
        let boundary: Vec<Tri> = tets
            .iter()
            .flat_map(|&v| {
                (0..4)
                    .filter(move |&i| uses[&facet(v, i)] == 1)
                    .map(move |i| outward(v, i))
            })
            .collect();
        Half {
            verts: boundary.iter().flatten().copied().collect(),
            boundary,
        }
    }

    // oracle: closed form, spec E4-07 step 6.2 rules 3 and 4 (CR #3210): a tet dented from below (the three tets
    // around the edge 3-4, vertex 4 inside the hull of 0, 1, 2, 3) is closed, its reflex edges are the three at the
    // dent's apex 4, and it is no convex half to cone; without one of its triangles it is not closed.
    #[test]
    fn a_dented_tet_has_three_reflex_edges_and_no_cone() {
        let pts = vec![
            p(0., 0., 0.),
            p(4., 0., 0.),
            p(0., 4., 0.),
            p(1., 1., 3.),
            p(1., 1., 1.),
        ];
        let t = Triangulation::from_tets(&pts, &[[0, 1, 3, 4], [1, 2, 3, 4], [2, 0, 3, 4]]);
        let tets: Vec<[u32; 4]> = t
            .tets
            .iter()
            .filter(|x| !x.is_ghost())
            .map(|x| x.v)
            .collect();
        let mut half = hull(&tets);
        assert!(closed(&half));
        assert_eq!(reflex_edges(&t.points, &half), vec![[0, 4], [1, 4], [2, 4]]);
        assert_eq!(cone(&t.points, &half), None);
        half.boundary.pop();
        assert!(!closed(&half));
    }

    // oracle: spec E4-07 step 6.2 rule 4 and its closed-half guard (CR #3210, decided by the user 2026-12-13): the
    // closed dented tet grows the cavity around its three reflex edges at the apex 4; the same half without one of its
    // triangles is open and is refused, not grown.
    #[test]
    fn a_closed_half_grows_around_its_reflex_edges_and_an_open_half_is_refused() {
        let pts = vec![
            p(0., 0., 0.),
            p(4., 0., 0.),
            p(0., 4., 0.),
            p(1., 1., 3.),
            p(1., 1., 1.),
        ];
        let t = Triangulation::from_tets(&pts, &[[0, 1, 3, 4], [1, 2, 3, 4], [2, 0, 3, 4]]);
        let tets: Vec<[u32; 4]> = t
            .tets
            .iter()
            .filter(|x| !x.is_ghost())
            .map(|x| x.v)
            .collect();
        let mut half = hull(&tets);
        assert_eq!(
            reflex_growth(&t.points, &half),
            Some(vec![[0, 4], [1, 4], [2, 4]])
        );
        half.boundary.pop();
        assert_eq!(
            reflex_growth(&t.points, &half),
            None,
            "an open half is refused, not grown"
        );
    }

    // oracle: the scan itself (CR #3210's local scans): `crossed_from`, flooding from the stars of the patch's own
    // vertices, finds what `crossed` finds by scanning every tet, on each store of these tests (before recovery).
    #[test]
    fn crossed_from_finds_what_the_scan_of_every_tet_finds() {
        let plane = |patch: &Patch| Plane {
            tri: patch.plane.map(|n| n as u32),
            own: patch
                .triangles
                .iter()
                .flatten()
                .map(|&n| n as u32)
                .collect(),
        };
        let mut cases: Vec<(Triangulation, Patch)> = vec![bipyramid(
            [(0., 0.), (2., 0.), (2., 2.), (0., 2.5)],
            p(1., 1., 0.5),
            p(1., 1., -0.5),
            [[0, 1, 2], [0, 2, 3]],
        )];
        let kite = [
            p(0., 0., 0.),
            p(2., -1., 0.),
            p(4., 0., 0.),
            p(2., 1., 0.),
            p(4. / 3., 0., 0.5),
            p(4. / 3., 0., -0.5),
        ];
        let mut t = Triangulation::from_seed(&kite, [0, 1, 2, 4]).expect("not flat");
        t.insert_at(3);
        t.insert_at(5);
        cases.push((t, quad_patch("kite", vec![[0, 1, 2], [0, 2, 3]])));
        let two = [
            p(0., 0., 0.),
            p(2., 0., 0.),
            p(2., 2., 0.),
            p(0., 2.5, 0.),
            p(1., 1., 0.5),
            p(1., 1., -0.5),
            p(4., 0., 0.),
            p(4.2, 2.6, 0.),
        ];
        let mut t = Triangulation::from_seed(&two, [0, 1, 2, 4]).expect("not flat");
        for v in [3, 5, 6, 7] {
            t.insert_at(v);
        }
        cases.push((
            t,
            quad_patch(
                "two-quads",
                vec![[0, 1, 2], [0, 2, 3], [1, 6, 7], [1, 7, 2]],
            ),
        ));
        for (t, patch) in &cases {
            let plane = plane(patch);
            let got = crossed_from(t, patch, &plane, &Stars::of(t));
            assert!(!got.is_empty(), "setup: {} crosses the store", patch.tag);
            assert_eq!(got, crossed(t, patch, &plane), "{}", patch.tag);
        }
    }
}
