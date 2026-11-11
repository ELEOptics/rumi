//! The Delaunay-restoring step (spec E4-08 step 1, plan #1772): before refinement, the interior faces of the kept
//! store that are not locally Delaunay are flipped away (2-3, or 3-2 on a degree-3 edge) under a cap on the flips.
//!
//! A flip never removes a wall, with two exceptions that both take a 3-2 flip on an edge whose ring is two interior
//! tets and one exterior sliver, so that the two ring faces on the sliver are the two wall triangles of a quad
//! (CR #1943, CR #1950):
//!
//! - the two triangles are in one patch: the flip puts the quad's other diagonal in that patch (a diagonal flip in the
//!   patch's plane, so its outline, plane and tag are the same);
//! - the two triangles are two single-triangle patches of one tag and the angle between their normals is within
//!   `MESH_ANGLE` (the surface mesher's own bound on the angle between neighbouring triangles of one smooth face): the
//!   patches swap to the two single-triangle patches of the other diagonal, with the tag and the outward winding kept.
//!   The surface moves by the quad's sag, as an ADR-0039 pre-flip does.

use std::collections::HashSet;

use rumi_core::tolerance::MESH_ANGLE;
use rumi_predicates::{Orientation, insphere, orient3d};

use crate::flip::facet;
use crate::recover::{RecoveredPatch, Store};
use crate::triangulation::{TetId, Triangulation};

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
fn violations(store: &Store) -> Vec<(TetId, usize)> {
    let tri = &store.tri;
    let walls: HashSet<[u32; 3]> = store.tris.iter().map(|&t| key(t)).collect();
    let inside = interior(tri, &walls);
    let mut out = Vec::new();
    for (id, t) in tri.tets.iter().enumerate() {
        if t.is_ghost() || !inside[id] {
            continue;
        }
        for i in 0..4 {
            let n = t.adj[i];
            let far = &tri.tets[n as usize];
            if (n as usize) < id || far.is_ghost() || !inside[n as usize] {
                continue;
            }
            let f = facet(t.v, i);
            if walls.contains(&f) {
                continue;
            }
            let Some(apex) = far.v.into_iter().find(|v| !f.contains(v)) else {
                continue;
            };
            let [a, b, c, d] = t.v.map(|v| tri.points[v as usize]);
            if insphere(a, b, c, d, tri.points[apex as usize]) == Orientation::Positive {
                out.push((id as TetId, i));
            }
        }
    }
    out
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
    if ip != iq {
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
fn flip_face(store: &mut Store, patches: &mut [RecoveredPatch], t: TetId, i: usize) -> bool {
    if store.tri.flip23(t, i) {
        return true;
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
            (false, false) => store.tri.flip32(t, d, e),
            (true, true) => swap_diagonal(store, patches, t, [d, e], [a, b, c]),
            _ => false,
        };
        if done {
            return true;
        }
    }
    false
}

/// Flip the interior faces of `store` that are not locally Delaunay, repeatedly, under a cap of `8 * tets + 32` flips
/// (E4-07's step 4 constants). The patches and `store.tris` follow a wall swap. Returns the flips made and the faces
/// that remain.
pub(crate) fn restore(store: &mut Store, patches: &mut [RecoveredPatch]) -> Restored {
    let cap = 8 * store.tri.live_count() + 32;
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
