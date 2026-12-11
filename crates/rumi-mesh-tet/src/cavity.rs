//! Spec E4-07 step 6.2 (ADR-0040): recover one patch's facet with no Steiner point.
//!
//! The tets the patch crosses are the cavity. It is split by the patch plane into two half-cavities, each
//! retetrahedralized by the Delaunay tetrahedralization of its vertices (`insphere_sos`, so ties follow node
//! ids). A half-cavity boundary triangle the Delaunay misses expands the cavity by the tet across it; the
//! gift-wrapping fallback (Diazzi et al. 2023 sections 3.5 and 4.4) runs when the halves disagree on the
//! patch, an expansion is not possible, or the `8 * k + 32` round bound is reached.
//!
//! The patch's own triangles are the cut between the halves, so both halves agree on the triangulation inside
//! the patch by construction and the recovered facet is the input's (spec 6.3 allows the algorithm's choice;
//! this keeps the input's). Precondition: every outline edge of the patch is an edge of the store (step 6.1).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rumi_core::Point3;
use rumi_predicates::{Orientation, insphere_sos, orient3d};

use crate::TetError;
use crate::flip::facet;
use crate::patch::Patch;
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

/// Recover the facet of `patch` in `tri` with no Steiner point (spec E4-07 step 6.2).
pub(crate) fn recover_facet(tri: &mut Triangulation, patch: &Patch) -> Result<(), TetError> {
    recover(tri, patch).map(|_| ())
}

fn recover(tri: &mut Triangulation, patch: &Patch) -> Result<Path, TetError> {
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
    let mut cavity = crossed(tri, patch, plane);
    if cavity.is_empty() {
        return Ok(Path::Represented);
    }
    let stored: HashSet<Tri> = tri
        .tets
        .iter()
        .filter(|t| !t.is_ghost())
        .flat_map(|t| (0..4).map(|i| facet(t.v, i)))
        .collect();
    let cut: Vec<Tri> = patch
        .triangles
        .iter()
        .map(|&t| t.map(|n| n as u32))
        .filter(|&t| !stored.contains(&sorted(t)))
        .collect();
    let bound = 8 * cavity.len() + 32;
    for _ in 0..=bound {
        let (upper, lower, outside) =
            halves(tri, &cavity, plane, &cut).ok_or_else(unrecoverable)?;
        let fills = [&upper, &lower].map(|h| delaunay_fill(&tri.points, h));
        if let [Ok(u), Ok(l)] = &fills {
            let news: Vec<[u32; 4]> = u.iter().chain(l).copied().collect();
            if assemble(tri, &cavity, &news) {
                return Ok(Path::Delaunay);
            }
            break;
        }
        // A missing triangle of the cavity's own boundary expands the cavity by the tet across it; a missing
        // cut triangle (the halves disagree on the patch) or an impossible expansion goes to the fallback.
        let missing: Vec<Tri> = fills
            .iter()
            .filter_map(|f| f.as_ref().err())
            .flatten()
            .copied()
            .collect();
        let across: Option<Vec<TetId>> = missing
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
                    if !cavity.contains(&n) {
                        cavity.push(n);
                    }
                }
            }
            _ => break,
        }
    }
    let (upper, lower, _) = halves(tri, &cavity, plane, &cut).ok_or_else(unrecoverable)?;
    let (Some(u), Some(l)) = (
        gift_wrap(&tri.points, &upper),
        gift_wrap(&tri.points, &lower),
    ) else {
        return Err(unrecoverable());
    };
    let news: Vec<[u32; 4]> = u.into_iter().chain(l).collect();
    if assemble(tri, &cavity, &news) {
        Ok(Path::GiftWrap)
    } else {
        Err(unrecoverable())
    }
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

/// The finite tets with vertices strictly on both sides of the patch plane whose crossing edge pierces the
/// patch. Every outline edge is a store edge, so no section of a tet straddles the outline: one crossing point
/// (never on a store edge) decides the whole section.
fn crossed(tri: &Triangulation, patch: &Patch, plane: &Plane) -> Vec<TetId> {
    let p = |n: u32| tri.points[n as usize];
    // Each vertex's side once: a vertex is in about twenty tets, and `side` depends on the vertex alone.
    let mut sides: Vec<Option<Orientation>> = vec![None; tri.points.len()];
    let mut out = Vec::new();
    for (id, t) in tri.tets.iter().enumerate() {
        if t.is_ghost() {
            continue;
        }
        let signs =
            t.v.map(|n| *sides[n as usize].get_or_insert_with(|| side(tri, plane, n)));
        let (Some(u), Some(w)) = (
            signs.iter().position(|&s| s == Orientation::Positive),
            signs.iter().position(|&s| s == Orientation::Negative),
        ) else {
            continue;
        };
        let (pu, pw) = (p(t.v[u]), p(t.v[w]));
        let inside = patch.triangles.iter().any(|tr| {
            let [a, b, c] = tr.map(|n| p(n as u32));
            let o = [
                orient3d(pu, pw, a, b),
                orient3d(pu, pw, b, c),
                orient3d(pu, pw, c, a),
            ];
            !(o.contains(&Orientation::Positive) && o.contains(&Orientation::Negative))
        });
        if inside {
            out.push(id as TetId);
        }
    }
    out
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

/// The Delaunay tetrahedralization of the half-cavity's vertices, cut down to the half-cavity by flooding from
/// the cut. `Err` holds the boundary triangles (sorted) the Delaunay lacks; empty when the flood leaks.
fn delaunay_fill(points: &[Point3], half: &Half) -> Result<Vec<[u32; 4]>, Vec<Tri>> {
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
        return Err(Vec::new());
    };
    let Some(mut d) = Triangulation::from_seed(points, seed) else {
        return Err(Vec::new());
    };
    for &v in &half.verts {
        if !seed.contains(&(v as usize)) {
            d.insert_at(v);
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
        return Err(missing);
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
        return Err(Vec::new());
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
                return Err(Vec::new());
            }
            if seen.insert(n) {
                queue.push(n);
            }
        }
    }
    Ok(queue.iter().map(|&t| d.tets[t as usize].v).collect())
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

/// Gift-wrap the half-cavity: from each front triangle, in sorted order, the apex of an empty circumsphere.
/// `None` if a triangle has no apex, a facet is used a third time or against its orientation, or the cap is hit.
fn gift_wrap(points: &[Point3], half: &Half) -> Option<Vec<[u32; 4]>> {
    let mut front: BTreeMap<Tri, Tri> = half.boundary.iter().map(|&f| (sorted(f), f)).collect();
    let mut closed: HashSet<Tri> = HashSet::new();
    let mut tets = Vec::new();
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
                for j in 0..4 {
                    if tri.tets[n as usize].adj[j] == last {
                        tri.tets[n as usize].adj[j] = f;
                    }
                }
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
}
