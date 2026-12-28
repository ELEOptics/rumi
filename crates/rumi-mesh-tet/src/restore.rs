//! The Delaunay-restoring step (spec E4-08 step 1, plan #1772): before refinement, the interior faces of the kept
//! store that are not locally Delaunay are flipped away (2-3, or 3-2 on a degree-3 edge) under a cap on the flips.
//!
//! Before them, `flatten` keeps each patch constrained Delaunay in its plane (CR #1964 defect 3): an in-plane diagonal
//! flip of a convex quad of two triangles of one patch, made by 2-3 flips of the ring and a 4-4 flip or an edge removal.
//!
//! A flip of the 3D faces never removes a wall, with two exceptions that both take a 3-2 flip on an edge whose ring is two interior
//! tets and one exterior sliver, so that the two ring faces on the sliver are the two wall triangles of a quad
//! (CR #1943, CR #1950):
//!
//! - the two triangles are in one patch: the flip puts the quad's other diagonal in that patch (a diagonal flip in the
//!   patch's plane, so its outline, plane and tag are the same);
//! - the two triangles are two single-triangle patches of one tag and the angle between their normals is within
//!   `MESH_ANGLE` (the surface mesher's own bound on the angle between neighbouring triangles of one smooth face): the
//!   patches swap to the two single-triangle patches of the other diagonal, with the tag and the outward winding kept.
//!   The surface moves by the quad's sag, as an ADR-0039 pre-flip does.

use std::collections::{HashMap, HashSet};

use rumi_core::tolerance::MESH_ANGLE;
use rumi_predicates::{Orientation, insphere, orient3d};

use crate::flip::facet;
use crate::recover::{RecoveredPatch, Store};
use crate::triangulation::{INFINITE, TetId, Triangulation};

/// What the restoring step did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Restored {
    /// The flips made (a wall swap counts as one).
    pub flips: usize,
    /// The interior faces still not locally Delaunay.
    pub faces: usize,
}

fn key(mut f: [u32; 3]) -> [u32; 3] {
    f.sort_unstable();
    f
}

/// Which finite tets are inside the solid: not reached from a ghost across a facet that is no wall.
fn interior(tri: &Triangulation, walls: &HashSet<[u32; 3]>) -> Vec<bool> {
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
            if !outside[n as usize] && !walls.contains(&facet(t.v, i)) {
                outside[n as usize] = true;
                stack.push(n);
            }
        }
    }
    outside.into_iter().map(|o| !o).collect()
}

/// The interior faces that are not locally Delaunay: a tet and the slot of the face. A face shared by two interior
/// tets that is no wall fails when the far tet's apex is strictly inside the near tet's circumsphere
/// (`rumi_validate::constrained_delaunay`'s test).
pub(crate) fn violations(store: &Store) -> Vec<(TetId, usize)> {
    Faces::scan(store).list()
}

/// Whether the face of slot `i` of tet `id` is one [`violations`] reports: `id` is the lesser of its two tets, both are
/// finite and inside, the face is no wall, and the far apex is strictly inside the near tet's circumsphere.
fn fails(
    tri: &Triangulation,
    walls: &HashSet<[u32; 3]>,
    inside: &[bool],
    id: TetId,
    i: usize,
) -> bool {
    let t = &tri.tets[id as usize];
    let n = t.adj[i];
    let far = &tri.tets[n as usize];
    if t.is_ghost() || !inside[id as usize] || n < id || far.is_ghost() || !inside[n as usize] {
        return false;
    }
    let f = facet(t.v, i);
    if walls.contains(&f) {
        return false;
    }
    let Some(apex) = far.v.into_iter().find(|v| !f.contains(v)) else {
        return false;
    };
    let [a, b, c, d] = t.v.map(|v| tri.points[v as usize]);
    insphere(a, b, c, d, tri.points[apex as usize]) == Orientation::Positive
}

/// The faces [`violations`] reports, kept up to date across flips from the store's log of the tets they wrote (row
/// restore-flatten): a flip of faces changes only the faces of the tets it wrote, and keeps every tet it wrote inside
/// (it flips only between inside tets); a flip that moves a wall is followed by a new scan.
struct Faces {
    walls: HashSet<[u32; 3]>,
    inside: Vec<bool>,
    bad: std::collections::BTreeSet<(TetId, usize)>,
}

impl Faces {
    /// Every tet scanned, in id order.
    fn scan(store: &Store) -> Self {
        let tri = &store.tri;
        let walls: HashSet<[u32; 3]> = store.tris.iter().map(|&t| key(t)).collect();
        let inside = interior(tri, &walls);
        let mut bad = std::collections::BTreeSet::new();
        for id in 0..tri.tets.len() as TetId {
            for i in 0..4 {
                if fails(tri, &walls, &inside, id, i) {
                    bad.insert((id, i));
                }
            }
        }
        Faces { walls, inside, bad }
    }

    /// The failing faces in id and slot order, as a scan finds them.
    fn list(&self) -> Vec<(TetId, usize)> {
        self.bad.iter().copied().collect()
    }

    /// After flips of faces only (no wall moved), from the store's log of the slots they wrote.
    fn update(&mut self, tri: &Triangulation, log: &crate::triangulation::Changes) {
        let len = tri.tets.len();
        if self.inside.len() < len {
            self.inside.resize(len, true);
        }
        // A new slot holds a tet of an inside cluster; a compaction carries the moved tet's side.
        for &(from, to) in &log.moved {
            self.inside[to as usize] = self.inside[from as usize];
        }
        self.inside.truncate(len);
        let touched: HashSet<TetId> = log.touched.iter().copied().collect();
        self.bad.retain(|(t, _)| !touched.contains(t));
        for &t in &touched {
            // Every neighbour of a slot a flip wrote is logged too, so a face whose tets or sides changed has a logged
            // lesser tet, recomputed here; an unlogged tet's faces with unlogged neighbours are as they were.
            if (t as usize) >= len {
                continue;
            }
            for i in 0..4 {
                if fails(tri, &self.walls, &self.inside, t, i) {
                    self.bad.insert((t, i));
                }
            }
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The position of `t` (sorted) among a patch's triangles.
fn position(p: &RecoveredPatch, t: [u32; 3]) -> Option<usize> {
    p.triangles
        .iter()
        .position(|&x| key(x.map(|i| i as u32)) == t)
}

/// Rotate `t` so that `from` is its first node and `to` its second, `None` when `t` does not run `from` to `to`.
fn starting_with(t: [u32; 3], from: u32, to: u32) -> Option<[u32; 3]> {
    (0..3).find_map(|k| {
        let r = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
        (r[0] == from && r[1] == to).then_some(r)
    })
}

/// 3-2 flip on the edge `d`-`e` (ring `a`, `b`, `c`, the face `d`-`e`-`a` being the failing one) when both ring faces
/// `d`-`e`-`b` and `d`-`e`-`c` are walls; `true` when it was allowed, made, and the patches and `tris` rewritten.
fn swap_diagonal(
    store: &mut Store,
    patches: &mut [RecoveredPatch],
    start: TetId,
    [d, e]: [u32; 2],
    [a, b, c]: [u32; 3],
) -> bool {
    // The wall triangles, as wound: `p` runs d to e, `q` runs e to d.
    let find = |x: u32| {
        let k = key([d, e, x]);
        store.tris.iter().copied().find(|&t| key(t) == k)
    };
    let (Some(tb), Some(tc)) = (find(b), find(c)) else {
        return false;
    };
    let ((p, pb), (q, qc)) = if let Some(p) = starting_with(tb, d, e) {
        match starting_with(tc, e, d) {
            Some(q) => ((p, b), (q, c)),
            None => return false,
        }
    } else if let (Some(p), Some(q)) = (starting_with(tc, d, e), starting_with(tb, e, d)) {
        ((p, c), (q, b))
    } else {
        return false;
    };
    // The quad d, qc, e, pb has the diagonal d-e; the other diagonal gives (pb, d, qc) and (qc, e, pb).
    let (n1, n2) = ([pb, d, qc], [qc, e, pb]);
    // Each new wall has the ring vertex `a` on its inner side (as `carve` reads the winding).
    let pts = &store.tri.points;
    let inner = |t: [u32; 3]| {
        orient3d(
            pts[t[0] as usize],
            pts[t[1] as usize],
            pts[t[2] as usize],
            pts[a as usize],
        ) == Orientation::Negative
    };
    if !inner(n1) || !inner(n2) {
        return false;
    }
    let (kp, kq) = (key(p), key(q));
    let in_patch = |k: [u32; 3]| {
        patches
            .iter()
            .enumerate()
            .find_map(|(i, pa)| position(pa, k).map(|j| (i, j)))
    };
    let (Some((ip, jp)), Some((iq, jq))) = (in_patch(kp), in_patch(kq)) else {
        return false;
    };
    let undone = store.swapped.get(&kp) == Some(&kq);
    if ip != iq {
        // A swapped wall goes back with its partner or not at all: swapped on with a third, the walls would no longer be the surface's
        // but for whole quads (spec E4-08 step 1), nor within the angle of them.
        if !undone && (store.swapped.contains_key(&kp) || store.swapped.contains_key(&kq)) {
            return false;
        }
        let single = |i: usize| patches[i].triangles.len() == 1;
        if !single(ip) || !single(iq) || patches[ip].tag != patches[iq].tag {
            return false;
        }
        // Near-planar: the angle between the outward normals is within `MESH_ANGLE`.
        let at = |v: u32| {
            let q = &pts[v as usize];
            [q.x.value(), q.y.value(), q.z.value()]
        };
        let normal = |t: [u32; 3]| cross(sub(at(t[1]), at(t[0])), sub(at(t[2]), at(t[0])));
        let (np, nq) = (normal(p), normal(q));
        let cos = dot(np, nq) / (dot(np, np) * dot(nq, nq)).sqrt();
        if cos.is_nan() || cos < MESH_ANGLE.radians().cos() {
            return false;
        }
    }
    if !store.tri.flip32(start, d, e) {
        return false;
    }
    let to = |t: [u32; 3]| t.map(|v| v as usize);
    store.tris.retain(|&t| key(t) != kp && key(t) != kq);
    store.tris.extend([n1, n2]);
    if ip != iq {
        if undone {
            store.swapped.remove(&kp);
            store.swapped.remove(&kq);
        } else {
            let (k1, k2) = (key(n1), key(n2));
            store.swapped.extend([(k1, k2), (k2, k1)]);
        }
    }
    if ip == iq {
        let tris = &mut patches[ip].triangles;
        tris[jp] = to(n1);
        tris[jq] = to(n2);
    } else {
        patches[ip].triangles[jp] = to(n1);
        patches[iq].triangles[jq] = to(n2);
    }
    true
}

/// One flip of the failing face of slot `i` of tet `t`: 2-3, else a 3-2 on an edge of the face whose ring is three
/// tets and whose other two ring faces are either no walls or the two walls of a quad [`swap_diagonal`] takes.
#[cfg(test)]
fn flip_face(store: &mut Store, patches: &mut [RecoveredPatch], t: TetId, i: usize) -> bool {
    flip_face_moving(store, patches, t, i).is_some()
}

/// [`flip_face`], saying whether the flip moved a wall (`Some(true)`, a [`swap_diagonal`]) or only faces.
fn flip_face_moving(
    store: &mut Store,
    patches: &mut [RecoveredPatch],
    t: TetId,
    i: usize,
) -> Option<bool> {
    if store.tri.flip23(t, i) {
        return Some(false);
    }
    let f = facet(store.tri.tets[t as usize].v, i);
    for (d, e, a) in [(f[0], f[1], f[2]), (f[0], f[2], f[1]), (f[1], f[2], f[0])] {
        let Some((ring, verts)) = store.tri.edge_ring(t, d, e) else {
            continue;
        };
        if ring.len() != 3 || verts.contains(&crate::triangulation::INFINITE) {
            continue;
        }
        let others: Vec<u32> = verts.iter().copied().filter(|&v| v != a).collect();
        let [b, c] = others[..] else {
            continue;
        };
        let wall = |x: u32| store.tris.iter().any(|&w| key(w) == key([d, e, x]));
        let done = match (wall(b), wall(c)) {
            (false, false) => store.tri.flip32(t, d, e).then_some(false),
            (true, true) => swap_diagonal(store, patches, t, [d, e], [a, b, c]).then_some(true),
            _ => None,
        };
        if done.is_some() {
            return done;
        }
    }
    None
}

/// The interior edges of the patches: an edge used by exactly two triangles of the store's walls, both in one patch
/// (an outline edge has one triangle in its patch, a crease has triangles of two patches). For each, the edge `d`-`e`
/// and the positions `(patch, triangle)` of its two triangles.
type Interior = ([u32; 2], [(usize, usize); 2]);

fn interior_edges(patches: &[RecoveredPatch]) -> Vec<Interior> {
    let mut users: HashMap<[u32; 2], Vec<(usize, usize)>> = HashMap::new();
    for (i, pa) in patches.iter().enumerate() {
        for (j, t) in pa.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k] as u32, t[(k + 1) % 3] as u32);
                users.entry([a.min(b), a.max(b)]).or_default().push((i, j));
            }
        }
    }
    let mut out: Vec<Interior> = users
        .into_iter()
        .filter_map(|(e, u)| match u[..] {
            [x, y] if x.0 == y.0 => Some((e, [x, y])),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out
}

/// Flip the in-plane diagonal of the quad of two triangles of one patch when the far triangle's apex is strictly inside
/// the near one's circumcircle (the quad being convex, so the new diagonal is inside it). `true` when it was made and
/// the store, `tris` and the patch rewritten.
fn flatten_edge(
    store: &mut Store,
    patches: &mut [RecoveredPatch],
    [d, e]: [u32; 2],
    at: [(usize, usize); 2],
    faces_now: &mut Option<usize>,
) -> bool {
    let apex = |(i, j): (usize, usize)| {
        patches[i].triangles[j]
            .map(|v| v as u32)
            .into_iter()
            .find(|&v| v != d && v != e)
    };
    let (Some(b), Some(c)) = (apex(at[0]), apex(at[1])) else {
        return false;
    };
    // The test: `b` strictly inside the circle of d, e, c. Any node off the plane gives the sphere through the circle
    // that `insphere` needs; the plane cuts every such sphere in the same circle.
    let pts = &store.tri.points;
    let p = |v: u32| pts[v as usize];
    let Some(off) =
        (0..pts.len() as u32).find(|&v| orient3d(p(d), p(e), p(c), p(v)) != Orientation::Zero)
    else {
        return false;
    };
    let tet = if orient3d(p(d), p(e), p(c), p(off)) == Orientation::Positive {
        [d, e, c, off]
    } else {
        [e, d, c, off]
    };
    if insphere(p(tet[0]), p(tet[1]), p(tet[2]), p(tet[3]), p(b)) != Orientation::Positive {
        return false;
    }
    // The flip is only of a strictly convex quad (d, b, e, c): a reflex or degenerate one would write a triangle over its
    // neighbour (#2141). Decided by `orient3d` against the node farthest off the plane of d, b, c (the farthest only so
    // the choice is well away from the plane; any off-plane node gives the same signs for a planar quad). Asked after
    // `insphere` because it reads every node and both must hold, so the order decides nothing (row restore-flatten:
    // asked first, it was over 99.9% of the restoring step on NIST stc_08 and ftc_08 ap242-e2).
    if !quad_is_strictly_convex(&store.tri.points, [d, e, b, c]) {
        return false;
    }
    // The flip is kept when the interior faces are as Delaunay after it as before: the 3D flips that its 2-3 flips call for
    // are made now, and a flip they cannot undo (a locate would cycle on a store that is not Delaunay) is taken back.
    // The count of failing faces is kept across the edges of one `flatten` (row restore-flatten): it changes only when a
    // flip is kept, to what `settle` counted then.
    #[cfg(test)]
    if SCAN.with(std::cell::Cell::get) {
        *faces_now = None;
    }
    let faces = *faces_now.get_or_insert_with(|| violations(store).len());
    let (before, saved) = (store.clone(), patches.to_vec());
    let cap = 8 * store.tri.live_count() + 32;
    if flip_diagonal(store, patches, [d, e], at) {
        let after = settle(store, patches, cap).faces;
        if after <= faces {
            *faces_now = Some(after);
            return true;
        }
    }
    *store = before;
    patches.clone_from_slice(&saved);
    false
}

/// Whether the planar quad (d, b, e, c) is strictly convex: `d` and `e` strictly on opposite sides of line `b`-`c`, and `b`
/// and `c` strictly on opposite sides of line `d`-`e`, each side read by exact `orient3d` against the node farthest off the
/// plane of `d`, `b`, `c` (ADR-0007). `false` when `d`, `b`, `c` are collinear or no node is off their plane.
fn quad_is_strictly_convex(pts: &[rumi_core::Point3], [d, e, b, c]: [u32; 4]) -> bool {
    #[cfg(test)]
    CONVEX_CALLS.with(|n| n.set(n.get() + 1));
    let p = |v: u32| pts[v as usize];
    let xyz = |v: u32| {
        let q = p(v);
        [q.x.value(), q.y.value(), q.z.value()]
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let n = {
        let (u, w) = (sub(xyz(b), xyz(d)), sub(xyz(c), xyz(d)));
        [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ]
    };
    // Only the choice of node reads floats; every decision below is exact.
    let off = (0..pts.len() as u32)
        .filter(|&v| orient3d(p(d), p(b), p(c), p(v)) != Orientation::Zero)
        .max_by(|&x, &y| {
            let h = |v: u32| {
                let r = sub(xyz(v), xyz(d));
                (n[0] * r[0] + n[1] * r[1] + n[2] * r[2]).abs()
            };
            h(x).total_cmp(&h(y))
        });
    let Some(off) = off else {
        return false;
    };
    let opposite = |line: [u32; 2], x: u32, y: u32| {
        let (sx, sy) = (
            orient3d(p(line[0]), p(line[1]), p(x), p(off)),
            orient3d(p(line[0]), p(line[1]), p(y), p(off)),
        );
        sx != Orientation::Zero && sy != Orientation::Zero && sx != sy
    };
    opposite([b, c], d, e) && opposite([d, e], b, c)
}

#[cfg(test)]
thread_local! {
    /// The calls of `quad_is_strictly_convex` on this thread: each reads every node.
    static CONVEX_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Replace the edge `d`-`e` by `b`-`c` in the tets around it, `b` and `c` being the apexes of the two wall triangles on
/// `d`-`e`: the 2-3 flips of the ring's faces (never the two wall faces) shorten the ring to 4 tets, then the 4-4 flip
/// (a planar quad, as on a hull wall) or the edge's removal takes it. `false` when a step is refused; the caller restores
/// the store, which may be half-flipped.
fn swap_edge(tri: &mut Triangulation, [d, e]: [u32; 2], [b, c]: [u32; 2]) -> bool {
    loop {
        let Some(start) = tri.find_edge(d, e) else {
            return false;
        };
        let Some((ring, verts)) = tri.edge_ring(start, d, e) else {
            return false;
        };
        let n = ring.len();
        if n == 4 {
            return tri.flip44(start, d, e, [b, c])
                || tri.remove_edge(start, d, e, &HashSet::new());
        }
        // The face `d`-`e`-`verts[k]` is between `ring[k - 1]` and `ring[k]`: the slot opposite `verts[k + 1]` of `ring[k]`.
        let shortened = (0..n).any(|k| {
            let x = verts[k];
            if [b, c, INFINITE].contains(&x) {
                return false;
            }
            let slot = tri.tets[ring[k] as usize]
                .v
                .iter()
                .position(|&v| v == verts[(k + 1) % n]);
            slot.is_some_and(|i| tri.flip23(ring[k], i))
        });
        if !shortened {
            return false;
        }
    }
}

/// The in-plane diagonal flip of the two triangles of one patch on the interior edge `d`-`e` (at the positions `at`), made
/// as a flip of the store that keeps the two new triangles as walls; `false`, the store untouched, when none does.
fn flip_diagonal(
    store: &mut Store,
    patches: &mut [RecoveredPatch],
    [d, e]: [u32; 2],
    at: [(usize, usize); 2],
) -> bool {
    let apex = |(i, j): (usize, usize)| {
        patches[i].triangles[j]
            .map(|v| v as u32)
            .into_iter()
            .find(|&v| v != d && v != e)
    };
    let (Some(b), Some(c)) = (apex(at[0]), apex(at[1])) else {
        return false;
    };
    // The wall triangles as wound: `tp` runs d to e, `tq` runs e to d.
    let find = |x: u32| {
        let k = key([d, e, x]);
        store.tris.iter().copied().find(|&t| key(t) == k)
    };
    let (Some(tb), Some(tc)) = (find(b), find(c)) else {
        return false;
    };
    let ((tp, pb), (tq, qc)) = if let Some(tp) = starting_with(tb, d, e) {
        match starting_with(tc, e, d) {
            Some(tq) => ((tp, b), (tq, c)),
            None => return false,
        }
    } else if let (Some(tp), Some(tq)) = (starting_with(tc, d, e), starting_with(tb, e, d)) {
        ((tp, c), (tq, b))
    } else {
        return false;
    };
    let (n1, n2) = ([pb, d, qc], [qc, e, pb]);
    // The flip, kept only when both new walls are faces of the store.
    let backup = store.tri.clone();
    let mut flipped = swap_edge(&mut store.tri, [d, e], [b, c]);
    if !flipped {
        // CR #3343: the flip as if the store were carved, the ring's outside tets removed (spec E4-08 step 1).
        store.tri = backup.clone();
        let walls: HashSet<[u32; 3]> = store.tris.iter().map(|&t| key(t)).collect();
        let inside = interior(&store.tri, &walls);
        flipped = store.tri.flip_carved(d, e, [b, c], &|t| inside[t as usize]);
    }
    let has = |tri: &Triangulation, f: [u32; 3]| {
        let k = key(f);
        tri.tets.iter().any(|t| (0..4).any(|i| facet(t.v, i) == k))
    };
    if !flipped || !has(&store.tri, n1) || !has(&store.tri, n2) {
        store.tri = backup;
        return false;
    }
    let (kp, kq) = (key(tp), key(tq));
    store.tris.retain(|&t| key(t) != kp && key(t) != kq);
    store.tris.extend([n1, n2]);
    let to = |t: [u32; 3]| t.map(|v| v as usize);
    let (first, second) = (at[0], at[1]);
    patches[first.0].triangles[first.1] = to(n1);
    patches[second.0].triangles[second.1] = to(n2);
    true
}

/// Keep each patch constrained Delaunay in its plane (spec E4-08 step 1, CR #1964 defect 3): while two triangles of one
/// patch on an interior edge form a convex quad whose far apex is strictly inside the near triangle's circumcircle, flip
/// the quad's diagonal (a flip of the store that keeps the two new triangles as walls). Never an outline edge or a crease
/// (those are no interior edge of a patch), so a patch's outline, plane and tag stay. Under the cap `8 * tets + 32` of
/// [`restore`]. With `dirty` (the nodes a change touched), only an edge with an apex among them is tried, and a flip adds
/// its quad's four nodes (Lawson's flips: a flip changes only the edges around its quad). Returns the flips made.
pub(crate) fn flatten(
    store: &mut Store,
    patches: &mut [RecoveredPatch],
    mut dirty: Option<HashSet<u32>>,
) -> usize {
    let cap = 8 * store.tri.live_count() + 32;
    let mut flips = 0;
    let mut faces_now = None;
    while flips < cap {
        let apexes = |[d, e]: [u32; 2], at: [(usize, usize); 2], patches: &[RecoveredPatch]| {
            at.map(|(i, j)| {
                patches[i].triangles[j]
                    .map(|v| v as u32)
                    .into_iter()
                    .find(|&v| v != d && v != e)
            })
        };
        let mut flipped = None;
        for (e, at) in interior_edges(patches) {
            let [b, c] = apexes(e, at, patches);
            if dirty.as_ref().is_some_and(|s| {
                !b.is_some_and(|v| s.contains(&v)) && !c.is_some_and(|v| s.contains(&v))
            }) {
                continue;
            }
            if flatten_edge(store, patches, e, at, &mut faces_now) {
                flipped = Some([e[0], e[1], b.unwrap_or(e[0]), c.unwrap_or(e[1])]);
                break;
            }
        }
        let Some(quad) = flipped else {
            break;
        };
        if let Some(s) = dirty.as_mut() {
            s.extend(quad);
        }
        flips += 1;
    }
    flips
}

/// Flip the interior faces of `store` that are not locally Delaunay, repeatedly, until none is, none can be flipped or
/// `flips` reaches `cap`. The patches and `store.tris` follow a wall swap. Returns the flips made and the faces that
/// remain.
fn settle(store: &mut Store, patches: &mut [RecoveredPatch], cap: usize) -> Restored {
    #[cfg(test)]
    if SCAN.with(std::cell::Cell::get) {
        return settle_scan(store, patches, cap);
    }
    // The failing faces kept up to date from the store's log of each flip's writes (row restore-flatten): a new scan
    // per flip read every tet (827 scans on NIST ftc_08 rc).
    let mut faces = Faces::scan(store);
    let mut flips = 0;
    loop {
        let bad = faces.list();
        if bad.is_empty() || flips >= cap {
            return Restored {
                flips,
                faces: bad.len(),
            };
        }
        store.tri.changes = Some(crate::triangulation::Changes::default());
        let moved = bad
            .iter()
            .find_map(|&(t, i)| flip_face_moving(store, patches, t, i));
        let log = store.tri.changes.take().expect("set above");
        match moved {
            None => {
                return Restored {
                    flips,
                    faces: bad.len(),
                };
            }
            Some(true) => faces = Faces::scan(store),
            Some(false) => faces.update(&store.tri, &log),
        }
        flips += 1;
    }
}

#[cfg(test)]
thread_local! {
    /// Set: [`settle`] scans every tet after each flip, the oracle of its kept faces.
    static SCAN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// [`settle`] with a scan of every tet after each flip: the oracle for its kept faces.
#[cfg(test)]
fn settle_scan(store: &mut Store, patches: &mut [RecoveredPatch], cap: usize) -> Restored {
    let mut flips = 0;
    loop {
        let bad = violations(store);
        if bad.is_empty() || flips >= cap {
            return Restored {
                flips,
                faces: bad.len(),
            };
        }
        // One flip, then a new scan: a flip moves tet ids.
        if !bad.iter().any(|&(t, i)| flip_face(store, patches, t, i)) {
            return Restored {
                flips,
                faces: bad.len(),
            };
        }
        flips += 1;
    }
}

/// The restoring step (spec E4-08 step 1): the in-plane flips of [`flatten`], then the interior faces that are not locally
/// Delaunay flipped, repeatedly, under a cap of `8 * tets + 32` flips each (E4-07's step 4 constants). The patches and
/// `store.tris` follow a wall swap. Returns the flips made and the faces that remain.
pub(crate) fn restore(store: &mut Store, patches: &mut [RecoveredPatch]) -> Restored {
    let cap = 8 * store.tri.live_count() + 32;
    let walls = flatten(store, patches, None);
    let mut r = settle(store, patches, cap);
    r.flips += walls;
    r
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeMap, HashMap};

    use rumi_core::{Length, Point3};
    use rumi_mesh::SurfaceMesh;

    use super::*;
    use crate::recover::recover;

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// The edges used once by the triangles of a patch, sorted.
    fn outline(p: &RecoveredPatch) -> Vec<[usize; 2]> {
        let mut uses: HashMap<[usize; 2], usize> = HashMap::new();
        for t in &p.triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *uses.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        let mut out: Vec<_> = uses
            .into_iter()
            .filter_map(|(e, n)| (n == 1).then_some(e))
            .collect();
        out.sort_unstable();
        out
    }

    /// Whether every interior edge of `p` is locally Delaunay in the plane z = 5: the far apex is not strictly inside
    /// the near triangle's circumcircle (nodes dyadic, so the `f64` determinant is exact here).
    fn delaunay_in_plane(nodes: &[Point3], p: &RecoveredPatch) -> bool {
        // A fixed off-plane node (the fixture's node 0, a bottom corner) is the sphere's fourth point; the plane cuts every
        // sphere through a circle in that circle. Independent of `flatten_edge`, which scans for its own.
        let off = nodes[0];
        for (i, t) in p.triangles.iter().enumerate() {
            for u in &p.triangles[i + 1..] {
                let shared: Vec<usize> = t.iter().copied().filter(|v| u.contains(v)).collect();
                if shared.len() != 2 {
                    continue;
                }
                let far = u.iter().copied().find(|v| !t.contains(v)).expect("an apex");
                let (a, b, c) = (nodes[t[0]], nodes[t[1]], nodes[t[2]]);
                let (a, b) = match orient3d(a, b, c, off) {
                    Orientation::Positive => (a, b),
                    _ => (b, a),
                };
                if insphere(a, b, c, off, nodes[far]) == Orientation::Positive {
                    return false;
                }
            }
        }
        true
    }

    /// A 10 x 4 x 5 mm box whose top is a fan of four triangles around the interior node 8 at `c` (the nodes 0..4 are
    /// the bottom corners counter-clockwise, 4..8 the top's), its bottom two triangles. Faces are tagged `top`, `bottom`
    /// and `side`.
    fn fan_box(c: (f64, f64)) -> SurfaceMesh {
        let outline = [(0., 0.), (10., 0.), (10., 4.), (0., 4.)];
        let n = outline.len();
        let mut nodes: Vec<Point3> = outline.iter().map(|&(x, y)| pt(x, y, 0.)).collect();
        nodes.extend(outline.iter().map(|&(x, y)| pt(x, y, 5.)));
        nodes.push(pt(c.0, c.1, 5.));
        let ct = 2 * n;
        let top: Vec<[usize; 3]> = (0..n).map(|i| [i + n, (i + 1) % n + n, ct]).collect();
        let bottom: Vec<[usize; 3]> = vec![[0, 2, 1], [0, 3, 2]];
        let mut side = Vec::new();
        for i in 0..n {
            let j = (i + 1) % n;
            side.push([i, j, j + n]);
            side.push([i, j + n, i + n]);
        }
        SurfaceMesh {
            nodes,
            boundary: BTreeMap::from([
                ("top".to_string(), top),
                ("bottom".to_string(), bottom),
                ("side".to_string(), side),
            ]),
            shells: vec![vec!["top".into(), "bottom".into(), "side".into()]],
            genus: vec![0],
        }
    }

    // oracle: closed-form the top fan around (8, 2) of the 10 x 4 mm rectangle: the circle through (0, 0), (10, 0) and
    // (8, 2) has centre (5, -3) and radius^2 = 34, and (0, 4) is at distance^2 = 74 from it, so the edge (0, 0)-(8, 2) is
    // Delaunay; the circle through (0, 0), (10, 0) and (0, 4) has centre (5, 2) and radius^2 = 29 and holds (8, 2) (9), so
    // its flip, the edge (10, 0)-(0, 4), is not. `recover` leaves the Delaunay fan; the test flips the edge, then the
    // restoring step must put a Delaunay triangulation back: the top patch is Delaunay in its plane with the same
    // outline, tag and triangle count
    #[test]
    fn a_wall_that_is_not_delaunay_in_its_plane_is_flipped() {
        let r = recover(&fan_box((8., 2.)), &[]).expect("the box recovers");
        let top = r.patches.iter().position(|p| p.tag == "top").expect("top");
        assert!(delaunay_in_plane(&r.mesh.nodes, &r.patches[top]));
        let mut store = r.store.clone();
        let mut patches = r.patches.clone();
        let (edge, at) = interior_edges(&patches)
            .into_iter()
            .find(|&(e, at)| e == [4, 8] && at[0].0 == top)
            .expect("the top has the interior edge 4-8");
        assert!(flip_diagonal(&mut store, &mut patches, edge, at));
        assert!(!delaunay_in_plane(&store.tri.points, &patches[top]));
        let restored = restore(&mut store, &mut patches);
        assert_eq!(restored.faces, 0);
        let (old, new) = (&r.patches[top], &patches[top]);
        assert!(delaunay_in_plane(&store.tri.points, new), "{new:?}");
        assert_eq!(new.tag, old.tag);
        assert_eq!(new.triangles.len(), old.triangles.len());
        assert_eq!(outline(new), outline(old));
    }

    // oracle: the cost (row restore-flatten): `quad_is_strictly_convex` reads every node of the store (the node farthest
    // off the quad's plane), so it is asked only of a quad whose far apex `insphere` puts strictly inside the near
    // triangle's circle, the one test that can lead to a flip. On the fan box `recover` leaves every patch Delaunay in its
    // plane (the closed form of the test above), so `flatten` asks it of no quad and flips nothing.
    #[test]
    fn flatten_asks_convexity_only_of_a_quad_insphere_would_flip() {
        let r = recover(&fan_box((8., 2.)), &[]).expect("the box recovers");
        let (mut store, mut patches) = (r.store.clone(), r.patches.clone());
        assert!(
            !interior_edges(&patches).is_empty(),
            "setup: the patches have interior edges"
        );
        CONVEX_CALLS.with(|n| n.set(0));
        assert_eq!(flatten(&mut store, &mut patches, None), 0);
        assert_eq!(CONVEX_CALLS.with(|n| n.get()), 0);
    }

    /// A 10 x 8 x 6 mm box, each face a grid of `n` x `n` cells, its inner grid nodes jittered in the face's plane by a
    /// fixed sequence of dyadic steps (so no four in-plane nodes are cocircular and the face stays exactly planar), cut
    /// into triangles along alternating diagonals. Each face is one tag. With `dent`, the top's inner nodes go 1.5 mm down
    /// as well (no longer planar, so a patch per triangle there), so the hull holds finite tets outside the solid.
    pub(crate) fn grid_box(n: usize, dent: bool) -> SurfaceMesh {
        let size = [10., 8., 6.];
        let mut nodes: Vec<Point3> = Vec::new();
        let mut index: HashMap<[i64; 3], usize> = HashMap::new();
        let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
        let mut seed = 12345u64;
        let mut jitter = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 40) % 64) as f64 / 256.0 - 0.125
        };
        for axis in 0..3 {
            for side in [0, n] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut id = |i: usize, j: usize, jitter: &mut dyn FnMut() -> f64| {
                    let mut c = [0i64; 3];
                    c[axis] = side as i64;
                    c[u] = i as i64;
                    c[v] = j as i64;
                    *index.entry(c).or_insert_with(|| {
                        let inner = i > 0 && i < n && j > 0 && j < n;
                        let mut x = [0.0; 3];
                        for k in 0..3 {
                            x[k] = c[k] as f64 * size[k] / n as f64;
                        }
                        if inner {
                            x[u] += jitter();
                            x[v] += jitter();
                            if dent && axis == 2 && side == n {
                                x[2] -= 1.5;
                            }
                        }
                        nodes.push(pt(x[0], x[1], x[2]));
                        nodes.len() - 1
                    })
                };
                let mut tris = Vec::new();
                for i in 0..n {
                    for j in 0..n {
                        let q = [
                            id(i, j, &mut jitter),
                            id(i + 1, j, &mut jitter),
                            id(i + 1, j + 1, &mut jitter),
                            id(i, j + 1, &mut jitter),
                        ];
                        let (a, b) = if (i + j) % 2 == 0 {
                            ([q[0], q[1], q[2]], [q[0], q[2], q[3]])
                        } else {
                            ([q[0], q[1], q[3]], [q[1], q[2], q[3]])
                        };
                        // Outward: +axis at the far side, -axis at the near one.
                        let wind = |t: [usize; 3]| if side == 0 { [t[0], t[2], t[1]] } else { t };
                        tris.push(wind(a));
                        tris.push(wind(b));
                    }
                }
                boundary.insert(format!("f{axis}{}", side.min(1)), tris);
            }
        }
        let tags: Vec<String> = boundary.keys().cloned().collect();
        SurfaceMesh {
            nodes,
            boundary,
            shells: vec![tags],
            genus: vec![0],
        }
    }

    /// Swap the ids of tets `a` and `b`, relinking every neighbour (a renumbering: the same store).
    fn swap_ids(tri: &mut Triangulation, a: TetId, b: TetId) {
        if a == b {
            return;
        }
        let map = |x: TetId| {
            if x == a {
                b
            } else if x == b {
                a
            } else {
                x
            }
        };
        let (ta, tb) = (tri.tets[a as usize], tri.tets[b as usize]);
        tri.tets[a as usize] = tb;
        tri.tets[b as usize] = ta;
        for k in 0..tri.tets.len() {
            let adj = tri.tets[k].adj.map(map);
            tri.tets[k].adj = adj;
        }
        tri.last = map(tri.last);
    }

    // oracle: the scan itself (row restore-flatten's local reads): the restoring step with its failing faces kept from
    // each flip's log, and with `flatten`'s count kept across edges, does what it does with a scan of every tet after each
    // flip and for each edge: the same flips, the same faces left, the same store, walls and patches. On a grid box whose
    // recovered store is made non-Delaunay by valid 2-3 flips of inside faces and in-plane diagonal flips of its walls,
    // for several flip sequences, with a finite outside tet (under the dented top) renumbered last so that a flip freeing
    // a slot moves it there.
    #[test]
    fn the_restoring_step_with_kept_faces_does_what_it_does_with_scans() {
        let r = recover(&grid_box(4, true), &[]).expect("the dented grid box recovers");
        for round in 0..6u64 {
            let (mut store, mut patches) = (r.store.clone(), r.patches.clone());
            let mut seed = 7 + round;
            let mut next = |m: usize| {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((seed >> 33) as usize) % m
            };
            // In-plane diagonals of the walls: what `flatten` takes back.
            for _ in 0..3 {
                let edges = interior_edges(&patches);
                let (e, at) = edges[next(edges.len())];
                flip_diagonal(&mut store, &mut patches, e, at);
            }
            // 2-3 flips of inside faces that are no walls: what `settle` takes back.
            let walls: HashSet<[u32; 3]> = store.tris.iter().map(|&t| key(t)).collect();
            let mut made = 0;
            for _ in 0..4000 {
                if made == 25 {
                    break;
                }
                let inside = interior(&store.tri, &walls);
                let t = next(store.tri.tets.len()) as TetId;
                let i = next(4);
                let tet = store.tri.tets[t as usize];
                let n = tet.adj[i] as usize;
                if tet.is_ghost()
                    || !inside[t as usize]
                    || !inside[n]
                    || store.tri.tets[n].is_ghost()
                {
                    continue;
                }
                if walls.contains(&facet(tet.v, i)) {
                    continue;
                }
                if store.tri.flip23(t, i) {
                    made += 1;
                }
            }
            // An outside tet last, so a flip that frees a slot moves it (the moved tet's side must follow it).
            let inside = interior(&store.tri, &walls);
            let out = (0..store.tri.tets.len())
                .rev()
                .find(|&k| !inside[k] && !store.tri.tets[k].is_ghost())
                .expect("setup: an outside finite tet");
            let last = (store.tri.tets.len() - 1) as TetId;
            swap_ids(&mut store.tri, out as TetId, last);
            let before = violations(&store).len();
            assert!(before > 0, "setup: round {round} has failing faces");
            let (mut s2, mut p2) = (store.clone(), patches.clone());
            SCAN.with(|c| c.set(true));
            let want = restore(&mut store, &mut patches);
            SCAN.with(|c| c.set(false));
            let got = restore(&mut s2, &mut p2);
            assert_eq!(got, want, "round {round}: {before} faces before");
            assert!(got.flips > 0, "round {round}: the restoring step flipped");
            assert_eq!(s2.tri.tets, store.tri.tets, "round {round}");
            assert_eq!(s2.tris, store.tris, "round {round}");
            assert_eq!(p2, patches, "round {round}");
        }
    }

    // oracle: the scan itself: after a 3-2 flip whose freed slot takes the last tet, a finite tet outside the solid
    // (under the dented top), the kept faces and sides equal a new scan's; a 2-3 flip of an inside face makes the degree-3
    // edge the 3-2 flip takes back.
    #[test]
    fn kept_faces_follow_a_flip_that_moves_an_outside_tet() {
        let r = recover(&grid_box(4, true), &[]).expect("the dented grid box recovers");
        let mut store = r.store.clone();
        let walls: HashSet<[u32; 3]> = store.tris.iter().map(|&t| key(t)).collect();
        let inside = interior(&store.tri, &walls);
        let (t, i) = (0..store.tri.tets.len() as TetId)
            .flat_map(|t| (0..4).map(move |i| (t, i)))
            .find(|&(t, i)| {
                let tet = store.tri.tets[t as usize];
                let n = tet.adj[i] as usize;
                inside[t as usize] && inside[n] && !walls.contains(&facet(tet.v, i)) && {
                    let mut probe = store.tri.clone();
                    probe.flip23(t, i)
                }
            })
            .expect("setup: an inside face a 2-3 flip takes");
        let tet = store.tri.tets[t as usize];
        let far = store.tri.tets[tet.adj[i] as usize];
        let (d, e) = (
            tet.v[i],
            far.v
                .into_iter()
                .find(|v| !tet.v.contains(v))
                .expect("an apex"),
        );
        assert!(store.tri.flip23(t, i));
        let inside = interior(&store.tri, &walls);
        let out = (0..store.tri.tets.len())
            .find(|&k| !inside[k] && !store.tri.tets[k].is_ghost())
            .expect("setup: a finite tet outside the solid");
        let last = (store.tri.tets.len() - 1) as TetId;
        swap_ids(&mut store.tri, out as TetId, last);
        let mut faces = Faces::scan(&store);
        let start = store.tri.find_edge(d, e).expect("the 2-3 flip's edge");
        store.tri.changes = Some(crate::triangulation::Changes::default());
        assert!(
            store.tri.flip32(start, d, e),
            "the 3-2 flip takes the edge back"
        );
        let log = store.tri.changes.take().expect("set above");
        assert!(
            log.moved.iter().any(|&(from, _)| from == last),
            "setup: the outside tet moved: {:?}",
            log.moved
        );
        faces.update(&store.tri, &log);
        let scan = Faces::scan(&store);
        assert_eq!(faces.inside, scan.inside);
        assert_eq!(faces.list(), scan.list());
    }

    /// The store of #3343's stuck wall pair, made small: a solid of two tets on the flat wall pair d-e-q, d-p-e (the plane
    /// z = 0, the solid above it, apex s), whose diagonal d-e is not Delaunay in its plane; below it three outside tets
    /// around d-e through x1 and x2, which no 2-3 flip reduces (x1 lies far past e, x2 far past d), each outer face capped
    /// by one more outside tet. Nodes: d 0, e 1, p 2, q 3, s 4, x1 5, x2 6, the caps' apexes from 7. The walls are the
    /// solid's six faces, wound outward; the patch `flat` is the wall pair.
    fn stuck_pair() -> (Store, Vec<RecoveredPatch>) {
        let mut points = vec![
            pt(0., 0., 0.),
            pt(4., 0., 0.),
            pt(2., 1., 0.),
            pt(2., -0.5, 0.),
            pt(2., 0., 2.),
            pt(20., -1., -1.),
            pt(-16., 1., -1.),
        ];
        let (d, e, p, q, s, x1, x2) = (0, 1, 2, 3, 4, 5, 6);
        let mut tets: Vec<[u32; 4]> = vec![
            [s, d, e, p],
            [s, d, e, q],
            [d, e, q, x1],
            [d, e, x1, x2],
            [d, e, x2, p],
        ];
        let xyz = |p: Point3| [p.x.value(), p.y.value(), p.z.value()];
        for &(f, far) in &[
            ([d, q, x1], e),
            ([e, q, x1], d),
            ([d, x1, x2], e),
            ([e, x1, x2], d),
            ([d, x2, p], e),
            ([e, x2, p], d),
        ] {
            let [a, b, c] = f.map(|v| xyz(points[v as usize]));
            let o = xyz(points[far as usize]);
            let m = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.);
            let n = cross(sub(b, a), sub(c, a));
            let side = if dot(n, sub(o, m)) > 0. { -1. } else { 1. };
            let len = dot(n, n).sqrt();
            let apex = [0, 1, 2].map(|k| m[k] + side * 3. * n[k] / len);
            tets.push([f[0], f[1], f[2], points.len() as u32]);
            points.push(pt(apex[0], apex[1], apex[2]));
        }
        let tri = Triangulation::from_tets(&points, &tets);
        let tris: Vec<[u32; 3]> = vec![
            [d, e, q],
            [d, p, e],
            [s, d, p],
            [s, p, e],
            [s, q, e],
            [s, d, q],
        ];
        let flat = RecoveredPatch {
            tag: "flat".into(),
            triangles: vec![[0, 1, 3], [0, 2, 1]],
        };
        let rest: Vec<RecoveredPatch> = tris[2..]
            .iter()
            .map(|t| RecoveredPatch {
                tag: "slant".into(),
                triangles: vec![t.map(|v| v as usize)],
            })
            .collect();
        (
            Store {
                tri,
                tris,
                swapped: Default::default(),
            },
            std::iter::once(flat).chain(rest).collect(),
        )
    }

    // oracle: closed-form the circle through d (0, 0), e (4, 0) and p (2, 1) in z = 0 has centre (2, -1.5) and radius^2
    // 6.25, and q (2, -0.5) is at distance^2 1 from it, so the diagonal d-e is not Delaunay and its flip is p-q; the ring of
    // d-e is five tets, three of them outside the solid, and the 2-3 flips of its two outside faces are refused (x1 and
    // x2 lie far past the edge's ends, so neither segment q-x2 nor x1-p crosses the face between them), so no 4-4 flip
    // can be reached (#3343, as on nist stc_08 ap242-e3 under B1); the user's "Approve" for CR #3343 (2026-12-17): the
    // flip is made as if the store were carved
    #[test]
    fn a_flat_wall_pair_whose_ring_cannot_be_reduced_is_flipped_as_if_carved() {
        let (store, patches) = stuck_pair();
        let mut probe = store.tri.clone();
        assert!(
            !swap_edge(&mut probe, [0, 1], [2, 3]),
            "setup: the flips of flip.rs cannot take d-e"
        );
        let (mut store, mut patches) = (store, patches);
        assert!(flip_diagonal(
            &mut store,
            &mut patches,
            [0, 1],
            [(0, 0), (0, 1)]
        ));
        let mut flat = patches[0].triangles.clone();
        flat.sort_unstable();
        assert_eq!(flat, vec![[2, 1, 3], [3, 0, 2]]);
        let walls: HashSet<[u32; 3]> = store.tris.iter().map(|&t| key(t)).collect();
        let inside = interior(&store.tri, &walls);
        let mut solid: Vec<[u32; 4]> = (0..store.tri.tets.len())
            .filter(|&t| inside[t] && !store.tri.tets[t].is_ghost())
            .map(|t| {
                let mut v = store.tri.tets[t].v;
                v.sort_unstable();
                v
            })
            .collect();
        solid.sort_unstable();
        assert_eq!(solid, vec![[0, 2, 3, 4], [1, 2, 3, 4]]);
        assert!(violations(&store).is_empty());
    }
}
