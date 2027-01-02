//! Flips on the tet store (spec E4-07 step 3, plan #1310): 2-3, 3-2 and 4-4.
//!
//! Each flip replaces the tets around a facet or an edge by another tetrahedralization of the same
//! polyhedron. It is applied only when every new finite tet is `Positive` by `orient3d` and every new ghost
//! facet `(a, b, c, INF)` has its live vertex (the apex of the tet across it) on its `Negative` side; a flip
//! that fails either leaves the store untouched and returns `false`. Adjacency stays two-sided, so the ghost
//! shell stays closed.
//!
//! 2-3 and 3-2 are for finite tets only: with the infinite vertex in the ring the flip adds or removes
//! volume. 4-4 keeps the volume when the link quadrilateral is planar, so it also covers a hull flip, where
//! the infinite vertex is a ring vertex: two ghost tets swap a coplanar hull quadrilateral's diagonal.

use std::collections::{HashMap, HashSet};

use rumi_core::Point3;
use rumi_predicates::{Orientation, orient3d};

use crate::TetError;
use crate::triangulation::{INFINITE, TetId, Triangulation};

/// The longest ring of tets around an edge searched for: more than any flip needs.
const MAX_RING: usize = 64;

/// The longest ring edge removal takes (spec E4-07 step 3): a longer one is refused.
const MAX_REMOVAL_RING: usize = 8;

/// A facet key: its three vertex ids, sorted.
fn key(mut f: [u32; 3]) -> [u32; 3] {
    f.sort_unstable();
    f
}

/// The facet of `v` opposite slot `i`, as a sorted key.
pub(crate) fn facet(v: [u32; 4], i: usize) -> [u32; 3] {
    let mut f = [0; 3];
    let mut n = 0;
    for (s, &x) in v.iter().enumerate() {
        if s != i {
            f[n] = x;
            n += 1;
        }
    }
    key(f)
}

impl Triangulation {
    /// Orientation of the vertex list `v`, all finite.
    pub(crate) fn orientation(&self, v: [u32; 4]) -> Orientation {
        let [a, b, c, d] = v.map(|i| self.points[i as usize]);
        orient3d(a, b, c, d)
    }

    /// The tets around the edge `d`-`e`, walked from `start` (a tet holding both), and the vertex of each
    /// tet's side of the ring: `verts[k]` and `verts[k + 1]` are the two other vertices of `ring[k]`.
    /// `None` if `start` lacks the edge or the ring is longer than [`MAX_RING`].
    pub(crate) fn edge_ring(&self, start: TetId, d: u32, e: u32) -> Option<(Vec<TetId>, Vec<u32>)> {
        let others = |t: TetId| -> Option<[u32; 2]> {
            let v = self.tets[t as usize].v;
            if !v.contains(&d) || !v.contains(&e) {
                return None;
            }
            let mut o = v.into_iter().filter(|&x| x != d && x != e);
            Some([o.next()?, o.next()?])
        };
        let [mut x, _] = others(start)?;
        let (mut ring, mut verts) = (Vec::new(), Vec::new());
        let mut t = start;
        loop {
            let [o1, o2] = others(t)?;
            let y = if o1 == x { o2 } else { o1 };
            ring.push(t);
            verts.push(x);
            let slot = self.tets[t as usize].v.iter().position(|&v| v == x)?;
            t = self.tets[t as usize].adj[slot];
            x = y;
            if t == start {
                return (ring.len() >= 3).then_some((ring, verts));
            }
            if ring.len() >= MAX_RING {
                return None;
            }
        }
    }

    /// Some tet holding the edge `d`-`e`, by a scan (for callers with no tet at hand).
    pub(crate) fn find_edge(&self, d: u32, e: u32) -> Option<TetId> {
        let has = |t: &crate::triangulation::Tet| t.v.contains(&d) && t.v.contains(&e);
        self.tets.iter().position(has).map(|t| t as TetId)
    }

    /// 2-3: the two finite tets sharing the facet opposite slot `i` of `t` become three tets around the
    /// segment between their apexes. Refused (`false`) unless that segment crosses the facet's interior.
    pub(crate) fn flip23(&mut self, t: TetId, i: usize) -> bool {
        let tet = self.tets[t as usize];
        let u = tet.adj[i];
        let other = self.tets[u as usize];
        if tet.is_ghost() || other.is_ghost() {
            return false;
        }
        let k = facet(tet.v, i);
        let Some(j) = (0..4).find(|&j| other.adj[j] == t && facet(other.v, j) == k) else {
            return false;
        };
        let (d, e) = (tet.v[i], other.v[j]);
        let [a, b, c] = k;
        let cand = [[d, e, a, b], [d, e, b, c], [d, e, c, a]];
        let Some(sign) = self.common_sign(&cand) else {
            return false;
        };
        let news: Vec<[u32; 4]> = cand.iter().map(|&v| wound(v, sign)).collect();
        self.replace(&[t, u], &news)
    }

    /// 3-2: the three finite tets around the edge `d`-`e` (`start` holds it) become two tets sharing the
    /// triangle of their other vertices. Refused unless `d` and `e` are on opposite sides of that triangle.
    pub(crate) fn flip32(&mut self, start: TetId, d: u32, e: u32) -> bool {
        if d == INFINITE || e == INFINITE {
            return false;
        }
        let Some((ring, verts)) = self.edge_ring(start, d, e) else {
            return false;
        };
        if ring.len() != 3 || verts.contains(&INFINITE) {
            return false;
        }
        let (a, b, c) = (verts[0], verts[1], verts[2]);
        let (sd, se) = (
            self.orientation([a, b, c, d]),
            self.orientation([a, b, c, e]),
        );
        if sd == Orientation::Zero || se == Orientation::Zero || sd == se {
            return false;
        }
        let news = [wound([a, b, c, d], sd), wound([a, b, c, e], se)];
        self.replace(&ring, &news)
    }

    /// 4-4: the four tets around the edge `d`-`e` (`start` holds it) become four tets around `diag`, the
    /// other diagonal of the ring's quadrilateral. Needs `diag` to join two opposite ring vertices, neither
    /// infinite, and the quadrilateral to be planar: the four ring vertices, or, when the infinite vertex
    /// is in the ring (a hull flip, two ghost tets), `d`, `e` and `diag`. Refused unless every new finite
    /// tet is positive.
    pub(crate) fn flip44(&mut self, start: TetId, d: u32, e: u32, diag: [u32; 2]) -> bool {
        if d == INFINITE || e == INFINITE || diag.contains(&INFINITE) {
            return false;
        }
        let Some((ring, verts)) = self.edge_ring(start, d, e) else {
            return false;
        };
        if ring.len() != 4 {
            return false;
        }
        let Some(k) = (0..2).find(|&k| {
            let (p, q) = (verts[k], verts[k + 2]);
            (p, q) == (diag[0], diag[1]) || (p, q) == (diag[1], diag[0])
        }) else {
            return false;
        };
        let (p, s, q, u) = (verts[k], verts[k + 1], verts[k + 2], verts[(k + 3) % 4]);
        let planar = if s == INFINITE || u == INFINITE {
            self.orientation([d, e, p, q])
        } else {
            self.orientation([p, s, q, u])
        };
        if planar != Orientation::Zero {
            return false;
        }
        let cand = [[p, q, d, s], [p, q, s, e], [p, q, e, u], [p, q, u, d]];
        let finite: Vec<[u32; 4]> = cand
            .iter()
            .copied()
            .filter(|v| !v.contains(&INFINITE))
            .collect();
        let Some(sign) = self.common_sign(&finite) else {
            return false;
        };
        let news: Vec<[u32; 4]> = cand
            .iter()
            .map(|&v| {
                if v.contains(&INFINITE) {
                    v
                } else {
                    wound(v, sign)
                }
            })
            .collect();
        self.replace(&ring, &news)
    }

    /// Edge removal (spec E4-07 step 3, Shewchuk 2002): the `n` tets around the edge `d`-`e` (`start`
    /// holds it) become `2n - 4` tets, `d` and `e` each joined to the triangles of one triangulation of the
    /// ring's link polygon. A hull edge's ring holds ghost tets and its link the infinite vertex: the new
    /// tets of a triangle holding it are ghosts, so the hull stays closed. The link is rotated to start at its least node id and
    /// wound as `orient3d` of `d, e, v0, v1` says; triangulations are tried by base edge `(v0, v(n-1))` and
    /// apex ascending, left sub-polygon first, and the first whose tets are all `Positive` is applied.
    /// Every new finite tet must be `Positive` and every new ghost facet `Negative` against its live vertex
    /// (so a convex hull edge, whose removal would fold the hull, is refused). Refused (`false`, store
    /// untouched) when the ring has fewer than 3 or more than 8 tets, no triangulation is valid, or `d`-`e`
    /// is in `marked` (a recovered edge, as a sorted pair).
    pub(crate) fn remove_edge(
        &mut self,
        start: TetId,
        d: u32,
        e: u32,
        marked: &HashSet<[u32; 2]>,
    ) -> bool {
        if d == INFINITE || e == INFINITE || marked.contains(&[d.min(e), d.max(e)]) {
            return false;
        }
        let Some((ring, mut link)) = self.edge_ring(start, d, e) else {
            return false;
        };
        let n = link.len();
        if n > MAX_REMOVAL_RING {
            return false;
        }
        // Wind the link by a finite consecutive pair (at most one node is the infinite vertex).
        let Some(k0) = (0..n).find(|&k| link[k] != INFINITE && link[(k + 1) % n] != INFINITE)
        else {
            return false;
        };
        match self.orientation([d, e, link[k0], link[(k0 + 1) % n]]) {
            Orientation::Zero => return false,
            Orientation::Negative => link.reverse(),
            Orientation::Positive => {}
        }
        let least = (0..n).min_by_key(|&k| link[k]).unwrap_or(0);
        link.rotate_left(least);
        for tris in triangulations(0, n - 1) {
            let mut news = Vec::with_capacity(2 * n - 4);
            for [i, j, k] in tris {
                let (a, b, c) = (link[i], link[j], link[k]);
                news.push([d, a, b, c]);
                news.push([e, a, c, b]);
            }
            if self.replace(&ring, &news) {
                return true;
            }
        }
        false
    }

    /// CR #3343 (spec E4-08 step 1, the carved wall flip): the flat wall pair's diagonal flip `d`-`e` to `b`-`c` made as
    /// if the store were carved. The ring of `d`-`e` is split by its wall apexes `b` and `c` into two arcs. The arc whose tets are all
    /// `inside` must be exactly two tets (apex `s`); they become the two tets of `s` on the new walls. The other arc's
    /// tets (outside the solid, all finite) are removed and the hole they leave is closed by ghosts: one on each new wall
    /// and one on each outer face of the removed tets. Refused (store untouched) otherwise.
    pub(crate) fn flip_carved(
        &mut self,
        d: u32,
        e: u32,
        [b, c]: [u32; 2],
        inside: &dyn Fn(TetId) -> bool,
    ) -> bool {
        let Some(start) = self.find_edge(d, e) else {
            return false;
        };
        let Some((ring, verts)) = self.edge_ring(start, d, e) else {
            return false;
        };
        if verts.contains(&INFINITE) || ring.iter().any(|&t| self.tets[t as usize].is_ghost()) {
            return false;
        }
        let n = ring.len();
        let ins: Vec<usize> = (0..n).filter(|&k| inside(ring[k])).collect();
        if ins.len() != 2 {
            return false;
        }
        // The two inside tets are consecutive, sharing the apex verts[k + 1], between b and c.
        let (k0, k1) = (ins[0], ins[1]);
        let (k0, k1) = if (k0 + 1) % n == k1 {
            (k0, k1)
        } else if (k1 + 1) % n == k0 {
            (k1, k0)
        } else {
            return false;
        };
        let s = verts[(k0 + 1) % n];
        let ends = [verts[k0], verts[(k1 + 1) % n]];
        if !(ends == [b, c] || ends == [c, b]) {
            return false;
        }
        let pos = |mut v: [u32; 4]| -> Option<[u32; 4]> {
            match self.orientation(v) {
                Orientation::Positive => Some(v),
                Orientation::Negative => {
                    v.swap(0, 1);
                    Some(v)
                }
                Orientation::Zero => None,
            }
        };
        let (Some(t1), Some(t2)) = (pos([b, c, s, d]), pos([b, c, s, e])) else {
            return false;
        };
        let mut news = vec![t1, t2, [b, c, d, INFINITE], [b, c, e, INFINITE]];
        for k in 0..n {
            if k == k0 || k == k1 {
                continue;
            }
            let (x, y) = (verts[k], verts[(k + 1) % n]);
            news.push([d, x, y, INFINITE]);
            news.push([e, x, y, INFINITE]);
        }
        self.replace_hull(&ring, &news, false)
    }

    /// The orientation all of `tets` (finite vertex lists) share, if it is one and not `Zero`.
    fn common_sign(&self, tets: &[[u32; 4]]) -> Option<Orientation> {
        let first = self.orientation(*tets.first()?);
        (first != Orientation::Zero && tets.iter().all(|&v| self.orientation(v) == first))
            .then_some(first)
    }

    /// Replace the tets `old` by `news` (vertex lists; a list with [`INFINITE`] is a ghost, its other
    /// three vertices in any order, wound here). `false`, with the store untouched, if a finite tet is not
    /// `Positive`, a ghost facet's live vertex is on its plane, or the new tets do not close up against
    /// the old cluster's outside.
    fn replace(&mut self, old: &[TetId], news: &[[u32; 4]]) -> bool {
        self.replace_hull(old, news, true)
    }

    /// [`Self::replace`]; with `convex_hull` false the hull may stop being convex (the carved wall flip, CR #3343, whose
    /// ghosts close a hole inside the hull), so `hull_stays_convex` is not asked.
    fn replace_hull(&mut self, old: &[TetId], news: &[[u32; 4]], convex_hull: bool) -> bool {
        // The cluster's outside: sorted facet -> (outside tet, its slot back).
        let mut outside: HashMap<[u32; 3], (TetId, usize)> = HashMap::new();
        for &t in old {
            let tet = self.tets[t as usize];
            for i in 0..4 {
                let n = tet.adj[i];
                if !old.contains(&n) {
                    let j = (0..4)
                        .find(|&j| self.tets[n as usize].adj[j] == t)
                        .expect("adjacency is symmetric");
                    outside.insert(facet(tet.v, i), (n, j));
                }
            }
        }
        // Wind the ghosts: the live vertex across the facet is the apex of the tet beyond it.
        let mut wound_news = news.to_vec();
        for (m, &v) in news.iter().enumerate() {
            if !v.contains(&INFINITE) {
                if self.orientation(v) != Orientation::Positive {
                    return false;
                }
                continue;
            }
            let f: Vec<u32> = v.into_iter().filter(|&x| x != INFINITE).collect();
            let k = key([f[0], f[1], f[2]]);
            let live = news
                .iter()
                .filter(|w| !w.contains(&INFINITE) && k.iter().all(|x| w.contains(x)))
                .find_map(|w| w.iter().copied().find(|x| !k.contains(x)))
                .or_else(|| {
                    let &(n, j) = outside.get(&k)?;
                    let n = &self.tets[n as usize];
                    (!n.is_ghost()).then(|| n.v[j])
                });
            let Some(live) = live else {
                return false;
            };
            wound_news[m] = match self.orientation([f[0], f[1], f[2], live]) {
                Orientation::Negative => [f[0], f[1], f[2], INFINITE],
                Orientation::Positive => [f[0], f[2], f[1], INFINITE],
                Orientation::Zero => return false,
            };
        }
        // Every new facet pairs with another new tet or with the outside, and uses the outside once.
        let mut seen: HashMap<[u32; 3], usize> = HashMap::new();
        for v in &wound_news {
            for i in 0..4 {
                *seen.entry(facet(*v, i)).or_default() += 1;
            }
        }
        let closes = seen.iter().all(|(k, &n)| match n {
            2 => !outside.contains_key(k),
            1 => outside.contains_key(k),
            _ => false,
        }) && outside.keys().all(|k| seen.get(k) == Some(&1));
        if !closes || (convex_hull && !self.hull_stays_convex(&wound_news, &outside)) {
            return false;
        }
        self.write_cluster(old, &wound_news, &outside);
        true
    }

    /// Every new ghost facet `(a, b, c)` has, across each of its edges, the third vertex of the neighbouring
    /// hull facet (a new ghost, or an outside ghost recorded in `outside`) not strictly on its outer side:
    /// the hull is locally convex there. A fold would add or remove volume at the hull.
    fn hull_stays_convex(
        &self,
        news: &[[u32; 4]],
        outside: &HashMap<[u32; 3], (TetId, usize)>,
    ) -> bool {
        let ghosts: Vec<[u32; 3]> = news
            .iter()
            .filter(|v| v[3] == INFINITE)
            .map(|v| [v[0], v[1], v[2]])
            .collect();
        for &[a, b, c] in &ghosts {
            for (x, y) in [(a, b), (b, c), (c, a)] {
                let across = ghosts
                    .iter()
                    .find(|g| g.contains(&x) && g.contains(&y) && **g != [a, b, c])
                    .and_then(|g| g.iter().copied().find(|&w| w != x && w != y))
                    .or_else(|| {
                        let &(n, j) = outside.get(&key([x, y, INFINITE]))?;
                        Some(self.tets[n as usize].v[j])
                    });
                let Some(w) = across else {
                    continue;
                };
                if w != INFINITE && self.orientation([a, b, c, w]) == Orientation::Positive {
                    return false;
                }
            }
        }
        true
    }

    /// Write `news` into the slots of `old` (pushing or freeing the difference) and link them.
    fn write_cluster(
        &mut self,
        old: &[TetId],
        news: &[[u32; 4]],
        outside: &HashMap<[u32; 3], (TetId, usize)>,
    ) {
        let mut slots = old.to_vec();
        slots.sort_unstable();
        let mut ids = Vec::with_capacity(news.len());
        for (m, &v) in news.iter().enumerate() {
            let id = if m < slots.len() {
                slots[m]
            } else {
                self.tets.push(crate::triangulation::Tet {
                    v,
                    adj: [TetId::MAX; 4],
                });
                (self.tets.len() - 1) as TetId
            };
            self.tets[id as usize] = crate::triangulation::Tet {
                v,
                adj: [TetId::MAX; 4],
            };
            ids.push(id);
        }
        // Link: new to new by matching keys, new to the outside by the recorded facets.
        let mut open: HashMap<[u32; 3], (TetId, usize)> = HashMap::new();
        for &id in &ids {
            for i in 0..4 {
                let k = facet(self.tets[id as usize].v, i);
                if let Some(&(n, j)) = outside.get(&k) {
                    self.tets[id as usize].adj[i] = n;
                    self.tets[n as usize].adj[j] = id;
                    if let Some(c) = self.changes.as_mut() {
                        c.touched.push(n);
                    }
                } else if let Some((other, j)) = open.remove(&k) {
                    self.tets[id as usize].adj[i] = other;
                    self.tets[other as usize].adj[j] = id;
                } else {
                    open.insert(k, (id, i));
                }
            }
        }
        if let Some(c) = self.changes.as_mut() {
            c.touched.extend_from_slice(&ids);
        }
        // Keep `last` on a finite tet of the cluster; follow it through the compaction below.
        let mut keep = ids
            .iter()
            .copied()
            .find(|&id| !self.tets[id as usize].is_ghost());
        // Slots beyond the new tets are dead: fill each from the end of the list.
        for &f in slots.iter().skip(news.len()).rev() {
            let last = (self.tets.len() - 1) as TetId;
            if let Some(c) = self.changes.as_mut() {
                c.touched.extend([f, last]);
            }
            if f != last {
                let moved = self.tets[last as usize];
                self.tets[f as usize] = moved;
                for n in moved.adj {
                    self.tets[n as usize].replace_adj(last, f);
                }
                if let Some(c) = self.changes.as_mut() {
                    c.moved.push((last, f));
                    c.touched.extend(moved.adj);
                }
                if keep == Some(last) {
                    keep = Some(f);
                }
            }
            self.tets.pop();
        }
        if let Some(k) = keep {
            self.last = k;
        }
    }
}

/// Where a point sits in the store, in the tet `locate` ends in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// Strictly inside the tet.
    Inside,
    /// In the interior of this (sorted) facet.
    Facet([u32; 3]),
    /// In the interior of this (sorted) edge.
    Edge([u32; 2]),
    /// On a vertex.
    Node,
    /// Strictly outside the hull: the tet is the ghost whose facet `p` sees.
    Outside,
}

impl Triangulation {
    /// The finite tet holding `p` (inside or on its boundary) and where in it `p` is, by `orient3d`
    /// against each facet. A point outside the hull is in the ghost tet that [`crate::locate::locate`] ends
    /// in, at [`Place::Outside`].
    #[cfg(test)]
    pub(crate) fn place(&self, p: Point3) -> (TetId, Place) {
        self.place_within(p, crate::DEFAULT_SEARCH_STEPS_PER_TET)
            .expect("a walk that ends")
    }

    /// [`Self::place`] in at most `limit` steps for each tet stored ([`TetError::Circling`]).
    pub(crate) fn place_within(&self, p: Point3, limit: u32) -> Result<(TetId, Place), TetError> {
        let t = crate::locate::locate_within(&self.points, &self.tets, self.last, p, limit)?;
        let tet = self.tets[t as usize];
        if tet.is_ghost() {
            return Ok((t, Place::Outside));
        }
        let zero: Vec<usize> = (0..4)
            .filter(|&i| {
                let mut v = tet.v.map(|j| self.points[j as usize]);
                v[i] = p;
                orient3d(v[0], v[1], v[2], v[3]) == Orientation::Zero
            })
            .collect();
        let at = match zero.as_slice() {
            [] => Place::Inside,
            [i] => Place::Facet(facet(tet.v, *i)),
            _ => {
                let mut rest: Vec<u32> = (0..4)
                    .filter(|i| !zero.contains(i))
                    .map(|i| tet.v[i])
                    .collect();
                rest.sort_unstable();
                match rest.as_slice() {
                    [d, e] => Place::Edge([*d, *e]),
                    _ => Place::Node,
                }
            }
        };
        Ok((t, at))
    }

    /// A located split (spec E4-07 step 6c): the point `p`, at `at` in tet `t`, becomes the next node and
    /// the tets around the place are cut to it, keeping every other facet: 1-4 inside a tet, 2-6 on a
    /// facet, n-2n on an edge. Outside the hull, a hull split: every hull facet `p` sees (`orient3d`
    /// `Positive`, found from the ghost `t` across ghosts) becomes a finite tet with `p`, and new ghosts close
    /// the hull; no finite tet is removed. `false`, with the store untouched, on a node, or if a new tet
    /// would not be `Positive` or the ring is too long.
    pub(crate) fn split(&mut self, t: TetId, at: Place, p: Point3) -> bool {
        let x = self.points.len() as u32;
        let with = |v: [u32; 4], from: u32| v.map(|y| if y == from { x } else { y });
        let (old, news): (Vec<TetId>, Vec<[u32; 4]>) = match at {
            Place::Node => return false,
            Place::Outside => {
                let mut seen = vec![t];
                let mut news = Vec::new();
                let mut k = 0;
                while k < seen.len() {
                    let g = self.tets[seen[k] as usize];
                    k += 1;
                    let [a, b, c] = [0, 1, 2].map(|s| g.v[s]);
                    news.push([a, b, c, x]);
                    for i in 0..3 {
                        let n = g.adj[i];
                        if seen.contains(&n) {
                            continue;
                        }
                        let nv = self.tets[n as usize].v;
                        let [d, e, f] = [0, 1, 2].map(|s| self.points[nv[s] as usize]);
                        if orient3d(d, e, f, p) == Orientation::Positive {
                            seen.push(n);
                        } else {
                            let (u, w) = ((i + 1) % 3, (i + 2) % 3);
                            let [u, w] = [g.v[u], g.v[w]];
                            news.push([u, w, x, INFINITE]);
                        }
                    }
                }
                (seen, news)
            }
            Place::Inside => {
                let v = self.tets[t as usize].v;
                (vec![t], v.iter().map(|&y| with(v, y)).collect())
            }
            Place::Facet(k) => {
                let u = self.tets[t as usize]
                    .adj
                    .into_iter()
                    .find(|&n| (0..4).any(|j| facet(self.tets[n as usize].v, j) == k));
                let Some(u) = u else {
                    return false;
                };
                let mut news = Vec::new();
                for w in [t, u] {
                    let v = self.tets[w as usize].v;
                    news.extend(k.iter().map(|&y| with(v, y)));
                }
                (vec![t, u], news)
            }
            Place::Edge([d, e]) => {
                let Some((ring, _)) = self.edge_ring(t, d, e) else {
                    return false;
                };
                let mut news = Vec::new();
                for &w in &ring {
                    let v = self.tets[w as usize].v;
                    news.push(with(v, d));
                    news.push(with(v, e));
                }
                (ring, news)
            }
        };
        self.points.push(p);
        if self.replace(&old, &news) {
            true
        } else {
            self.points.pop();
            false
        }
    }
}

impl Triangulation {
    /// A star split (spec E4-07 step 6.1): the point `p` becomes the next node, and the tets around it are replaced by the
    /// tets of `p` and their outer facets. They are `start` and every tet across an outer facet that `p` does
    /// not see from inside (`Positive`), ghosts included. `false`, with the store untouched, when `p` is within `COINCIDENT` of a
    /// node of them, when a facet of `walls`, an edge of `kept` or a node would go, or when the hull would not stay convex.
    pub(crate) fn star_split(
        &mut self,
        start: Vec<TetId>,
        p: Point3,
        walls: &HashSet<[u32; 3]>,
        kept: &HashSet<[u32; 2]>,
    ) -> bool {
        let x = self.points.len() as u32;
        self.points.push(p);
        if let Some((old, news)) = self.star(start, x, walls, kept)
            && self.replace(&old, &news)
        {
            return true;
        }
        self.points.pop();
        false
    }

    /// The tets that [`Self::star_split`] replaces and the new ones, with `x` the point's node.
    fn star(
        &self,
        start: Vec<TetId>,
        x: u32,
        walls: &HashSet<[u32; 3]>,
        kept: &HashSet<[u32; 2]>,
    ) -> Option<(Vec<TetId>, Vec<[u32; 4]>)> {
        let mut old = start;
        let news = 'grow: loop {
            let mut news: Vec<[u32; 4]> = Vec::new();
            for k in 0..old.len() {
                let tet = self.tets[old[k] as usize];
                for i in 0..4 {
                    let mut v = tet.v;
                    v[i] = x;
                    let inner = old.contains(&tet.adj[i]);
                    // A ghost's other three facets are at infinity: `replace` checks the hull.
                    let sees = || tet.is_ghost() || self.orientation(v) == Orientation::Positive;
                    if !inner && sees() {
                        news.push(v);
                        continue;
                    }
                    if walls.contains(&facet(tet.v, i)) {
                        return None;
                    }
                    if !inner {
                        old.push(tet.adj[i]);
                        continue 'grow;
                    }
                }
            }
            break news;
        };
        let pairs = |v: [u32; 4]| {
            (0..4).flat_map(move |i| (i + 1..4).map(move |j| [v[i].min(v[j]), v[i].max(v[j])]))
        };
        let left: HashSet<[u32; 2]> = news.iter().flat_map(|&v| pairs(v)).collect();
        let nodes: HashSet<u32> = news.iter().flatten().copied().collect();
        let at = |w: u32| &self.points[w as usize];
        let fits = old.iter().all(|&t| {
            let v = self.tets[t as usize].v;
            v.iter()
                .filter(|&&w| w != INFINITE)
                .all(|&w| nodes.contains(&w) && !crate::within_coincident(at(w), at(x)))
                && pairs(v).all(|e| !kept.contains(&e) || left.contains(&e))
        });
        fits.then_some((old, news))
    }
}

/// Every triangulation of the polygon `lo ..= hi` (indices, base edge `lo`-`hi`) as triangles `[i, j, k]`
/// with `i < j < k`: apex ascending, then the left sub-polygon's choices, then the right's.
fn triangulations(lo: usize, hi: usize) -> Vec<Vec<[usize; 3]>> {
    if hi - lo < 2 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for k in lo + 1..hi {
        for left in triangulations(lo, k) {
            for right in triangulations(k, hi) {
                let mut t = left.clone();
                t.push([lo, k, hi]);
                t.extend(right);
                out.push(t);
            }
        }
    }
    out
}

/// `v` as a positive tet: unchanged if `sign` is `Positive`, two vertices swapped if `Negative`.
fn wound(v: [u32; 4], sign: Orientation) -> [u32; 4] {
    if sign == Orientation::Positive {
        v
    } else {
        [v[0], v[1], v[3], v[2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delaunay;
    use rumi_core::{Length, Point3};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// The store is closed, every finite tet `Positive`, every ghost facet `Negative` against its live vertex.
    fn assert_valid(t: &Triangulation) {
        assert!(t.is_closed());
        for (id, tet) in t.tets.iter().enumerate() {
            if tet.is_ghost() {
                let n = &t.tets[tet.adj[3] as usize];
                let j = (0..4).find(|&j| n.adj[j] as usize == id).unwrap();
                let [a, b, c] = [0, 1, 2].map(|s| t.points[tet.v[s] as usize]);
                let x = t.points[n.v[j] as usize];
                assert_eq!(orient3d(a, b, c, x), Orientation::Negative);
            } else {
                assert_eq!(t.orientation(tet.v), Orientation::Positive);
            }
        }
    }

    fn has_edge(t: &Triangulation, d: u32, e: u32) -> bool {
        t.find_edge(d, e).is_some()
    }

    /// A triangle of circumradius 1 in z = 0 with apexes on its axis at +-h; ids 3 and 4 are the apexes.
    fn bipyramid(h: f64) -> Vec<Point3> {
        vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., h),
            p(0., 0., -h),
        ]
    }

    #[test]
    fn a_23_gives_three_tets_around_the_apex_edge_and_a_32_undoes_it() {
        // Tall: the apexes are far apart and the two tets share the triangle.
        let mut t = delaunay(&bipyramid(2.)).unwrap();
        assert_eq!(t.live_count(), 2);
        let (id, i) = (0..t.tets.len())
            .filter(|&id| !t.tets[id].is_ghost())
            .flat_map(|id| (0..4).map(move |i| (id, i)))
            .find(|&(id, i)| !t.tets[t.tets[id].adj[i] as usize].is_ghost())
            .unwrap();
        assert!(t.flip23(id as TetId, i));
        assert_eq!((t.live_count(), t.ghost_count()), (3, 6));
        assert_valid(&t);
        let start = t.find_edge(3, 4).unwrap();
        assert_eq!(t.edge_ring(start, 3, 4).unwrap().0.len(), 3);
        // Undo it.
        assert!(t.flip32(start, 3, 4));
        assert_eq!((t.live_count(), t.ghost_count()), (2, 6));
        assert!(!has_edge(&t, 3, 4) || t.edge_ring(t.find_edge(3, 4).unwrap(), 3, 4).is_none());
        assert_valid(&t);
    }

    #[test]
    fn a_32_on_an_edge_the_store_does_not_have_is_refused() {
        // Apexes 3 and 4 share no edge in a two-tet store, so `edge_ring` has no ring to return.
        let mut t = delaunay(&bipyramid(2.)).unwrap();
        let before = t.tets.clone();
        assert!(!t.flip32(0, 3, 4));
        assert_eq!(t.tets, before);
    }

    #[test]
    fn a_23_whose_apex_segment_misses_the_shared_triangle_is_refused() {
        // Apexes at (3, 0, +-1). Node 0 = (1, 0, 0) lies inside tet {1, 2, 3, 4}, so the Delaunay
        // store is four tets around node 0, not two sharing the triangle of circumradius 1. The
        // `.find` takes the first shared facet (012, 014 or 024), but the union of any two tets
        // in that star is non-convex, so a 2-3 on any facet they share is refused.
        let mut pts = bipyramid(1.);
        pts[3] = p(3., 0., 1.);
        pts[4] = p(3., 0., -1.);
        let mut t = delaunay(&pts).unwrap();
        let (id, i) = (0..t.tets.len())
            .filter(|&id| !t.tets[id].is_ghost())
            .flat_map(|id| (0..4).map(move |i| (id, i)))
            .find(|&(id, i)| {
                let u = &t.tets[t.tets[id].adj[i] as usize];
                !u.is_ghost() && u.v.contains(&3) != t.tets[id].v.contains(&3)
            })
            .expect("two finite tets share a facet");
        let before = t.tets.clone();
        assert!(!t.flip23(id as TetId, i));
        assert_eq!(t.tets, before);
    }

    #[test]
    fn a_44_on_an_octahedron_swaps_its_diagonal() {
        let pts = [
            p(1., 0., 0.),
            p(-1., 0., 0.),
            p(0., 1., 0.),
            p(0., -1., 0.),
            p(0., 0., 1.),
            p(0., 0., -1.),
        ];
        let mut t = delaunay(&pts).unwrap();
        assert_eq!(t.live_count(), 4);
        // Four tets share one axis.
        let (d, e) = [(0, 1), (2, 3), (4, 5)]
            .into_iter()
            .find(|&(d, e)| {
                t.find_edge(d, e)
                    .and_then(|s| t.edge_ring(s, d, e))
                    .is_some_and(|(r, _)| r.len() == 4)
            })
            .unwrap();
        let start = t.find_edge(d, e).unwrap();
        let (_, verts) = t.edge_ring(start, d, e).unwrap();
        let diag = [verts[0], verts[2]];
        assert!(t.flip44(start, d, e, diag));
        assert_eq!(t.live_count(), 4);
        assert!(!has_edge(&t, d, e));
        assert!(has_edge(&t, diag[0], diag[1]));
        assert_valid(&t);
        // And back.
        let start = t.find_edge(diag[0], diag[1]).unwrap();
        assert!(t.flip44(start, diag[0], diag[1], [d, e]));
        assert!(has_edge(&t, d, e) && !has_edge(&t, diag[0], diag[1]));
        assert_valid(&t);
    }

    #[test]
    fn a_44_with_two_ghost_tets_swaps_a_hull_faces_diagonal() {
        let mut pts = Vec::new();
        for x in [0., 10.] {
            for y in [0., 10.] {
                for z in [0., 10.] {
                    pts.push(p(x, y, z));
                }
            }
        }
        let mut t = delaunay(&pts).unwrap();
        assert_valid(&t);
        // A hull edge whose ring holds the infinite vertex and four tets, on one face.
        let mut swapped = None;
        for d in 0..8u32 {
            for e in d + 1..8 {
                let Some(s) = t.find_edge(d, e) else { continue };
                let Some((ring, verts)) = t.edge_ring(s, d, e) else {
                    continue;
                };
                if ring.len() != 4 || !verts.contains(&INFINITE) {
                    continue;
                }
                let k = verts.iter().position(|&v| v == INFINITE).unwrap();
                let diag = [verts[(k + 1) % 4], verts[(k + 3) % 4]];
                assert_eq!(
                    ring.iter()
                        .filter(|&&r| t.tets[r as usize].is_ghost())
                        .count(),
                    2
                );
                // A cube edge (not a face diagonal) has non-coplanar ghosts: refused, store untouched.
                if t.flip44(s, d, e, diag) {
                    swapped = Some((d, e, diag));
                    break;
                }
                assert_valid(&t);
            }
            if swapped.is_some() {
                break;
            }
        }
        let (d, e, diag) = swapped.expect("the cube has a hull diagonal with a four-tet ring");
        assert!(!has_edge(&t, d, e) && has_edge(&t, diag[0], diag[1]));
        assert_valid(&t);
    }

    // oracle: closed-form. The tet (0,0,0),(8,0,0),(0,8,0),(0,0,8) has the four facets x=0, y=0, z=0 and
    // x+y+z=8. (3,3,3) is beyond only the last; (-1,-1,5) is beyond x=0 and y=0 only. A hull split adds one finite
    // tet per visible facet, keeps the old tet, and closes the hull with ghosts: 4-v+(horizon edges) of them,
    // 3 for one visible facet, 4 for two sharing an edge.
    #[test]
    fn a_hull_split_adds_a_tet_per_visible_facet_and_keeps_the_store_valid() {
        for (q, visible, ghosts) in [(p(3., 3., 3.), 1, 6), (p(-1., -1., 5.), 2, 6)] {
            let mut t = Triangulation::from_first_tet(&[
                p(0., 0., 0.),
                p(8., 0., 0.),
                p(0., 8., 0.),
                p(0., 0., 8.),
            ])
            .unwrap();
            let (g, at) = t.place(q);
            assert_eq!(at, Place::Outside);
            assert!(t.tets[g as usize].is_ghost());
            assert!(t.split(g, at, q));
            assert_eq!((t.live_count(), t.ghost_count()), (1 + visible, ghosts));
            assert_valid(&t);
        }
    }

    /// A regular `n`-gon of circumradius 1 in z = 0 (ids 0..n) with apexes d = n, e = n + 1 at z = -+0.6.
    fn n_bipyramid(n: usize) -> Triangulation {
        let mut pts: Vec<Point3> = (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / n as f64;
                p(a.cos(), a.sin(), 0.)
            })
            .collect();
        pts.push(p(0., 0., -0.6));
        pts.push(p(0., 0., 0.6));
        delaunay(&pts).unwrap()
    }

    // oracle: closed-form (a convex link with the apexes on opposite sides takes any triangulation; n
    // tets around the axis become 2n - 4)
    #[test]
    fn edge_removal_turns_a_ring_of_n_into_2n_minus_4_positive_tets() {
        for n in [5usize, 6] {
            let mut t = n_bipyramid(n);
            let (d, e) = (n as u32, n as u32 + 1);
            let start = t.find_edge(d, e).unwrap();
            assert_eq!(t.edge_ring(start, d, e).unwrap().0.len(), n);
            assert!(t.remove_edge(start, d, e, &HashSet::new()));
            assert_eq!(t.live_count(), 2 * n - 4);
            assert!(!has_edge(&t, d, e));
            assert_valid(&t);
        }
    }

    // oracle: closed-form node 0 inside tet {1, 2, 3, 4}: edge 0-1 has a ring of 3 whose link triangle
    // 2-3-4 does not separate 0 from 1, so no triangulation is valid.
    #[test]
    fn edge_removal_with_no_valid_triangulation_is_refused() {
        let mut pts = bipyramid(1.);
        pts[3] = p(3., 0., 1.);
        pts[4] = p(3., 0., -1.);
        let mut t = delaunay(&pts).unwrap();
        let start = t.find_edge(0, 1).unwrap();
        assert_eq!(t.edge_ring(start, 0, 1).unwrap().0.len(), 3);
        let before = t.tets.clone();
        assert!(!t.remove_edge(start, 0, 1, &HashSet::new()));
        assert_eq!(t.tets, before);
    }

    #[test]
    fn edge_removal_of_a_recovered_edge_is_refused() {
        let mut t = n_bipyramid(5);
        let start = t.find_edge(5, 6).unwrap();
        let before = t.tets.clone();
        assert!(!t.remove_edge(start, 5, 6, &HashSet::from([[5, 6]])));
        assert!(!t.remove_edge(start, 6, 5, &HashSet::from([[5, 6]])));
        assert_eq!(t.tets, before);
    }

    // oracle: closed-form a hull edge's ring holds a ghost
    #[test]
    fn edge_removal_of_a_hull_edge_is_refused() {
        let mut t = delaunay(&bipyramid(2.)).unwrap();
        let start = t.find_edge(0, 1).unwrap();
        let before = t.tets.clone();
        assert!(!t.remove_edge(start, 0, 1, &HashSet::new()));
        assert_eq!(t.tets, before);
    }

    /// d = 0, e = 1 on the y axis, a = 2, f = 3 on the x axis, and b = 4, c = 5 above: the hull edge `d`-`e`
    /// has the ring `a, b, c, f` plus the infinite vertex. `fz` lifts `f` off the plane z = 0 of `d`, `e`, `a`.
    fn hull_edge_store(fz: f64) -> Triangulation {
        delaunay(&[
            p(0., -0.8, 0.),
            p(0., 0.8, 0.),
            p(-1., 0., 0.),
            p(1., 0., fz),
            p(-0.3, 0., 1.),
            p(0.3, 0., 1.),
        ])
        .unwrap()
    }

    // oracle: closed-form (the hull faces d-e-a and d-e-f are one plane, so the hull edge d-e is a flat
    // diagonal; its ring of 5 tets, two ghosts, becomes 2n - 4 = 6, the hull face's diagonal now a-f)
    #[test]
    fn edge_removal_of_a_flat_hull_edge_turns_a_ring_of_5_into_6_tets() {
        let mut t = hull_edge_store(0.);
        let start = t.find_edge(0, 1).unwrap();
        let (ring, verts) = t.edge_ring(start, 0, 1).unwrap();
        assert_eq!(ring.len(), 5);
        assert!(verts.contains(&INFINITE));
        assert_eq!(
            ring.iter()
                .filter(|&&r| t.tets[r as usize].is_ghost())
                .count(),
            2
        );
        let before = t.tets.len();
        assert!(t.remove_edge(start, 0, 1, &HashSet::new()));
        assert_eq!(t.tets.len(), before + 1);
        assert!(!has_edge(&t, 0, 1));
        assert_valid(&t);
    }

    // oracle: closed-form (f off the plane of d, e, a makes d-e a convex hull edge; every triangulation of
    // the link would fold the hull)
    #[test]
    fn edge_removal_of_a_convex_hull_edge_is_refused_and_leaves_the_store() {
        let mut t = hull_edge_store(0.4);
        let start = t.find_edge(0, 1).unwrap();
        let (ring, verts) = t.edge_ring(start, 0, 1).unwrap();
        assert!(verts.contains(&INFINITE) && ring.len() <= MAX_REMOVAL_RING);
        let before = t.tets.clone();
        assert!(!t.remove_edge(start, 0, 1, &HashSet::new()));
        assert_eq!(t.tets, before);
    }

    // oracle: closed-form the facet opposite slot i is the other three vertices, sorted
    #[test]
    fn facet_is_sorted_vertices_without_slot() {
        let v = [9, 2, 7, 4];
        assert_eq!(super::facet(v, 0), [2, 4, 7]);
        assert_eq!(super::facet(v, 1), [4, 7, 9]);
        assert_eq!(super::facet(v, 2), [2, 4, 9]);
        assert_eq!(super::facet(v, 3), [2, 7, 9]);
    }
}
