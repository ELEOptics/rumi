//! The walled insertion of refinement (spec E4-08 step 3, plan #1772): Bowyer-Watson on the store `recover`
//! kept, where the input's triangles are walls that neither the walk nor the flood crosses.
//!
//! `Triangulation::insert` floods through every face (E4-06); here a wall bounds the cavity, and a point that
//! encroaches a wall, or that the walk or a cavity facet finds on or past one, is not inserted: the walls it
//! encroaches are returned for the caller to split. Encroachment is decided in `f64` (the spec's recorded
//! decision: a misjudged ball costs a point or a split, never validity); the walk and the flood go through
//! `rumi-predicates`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::BuildHasher;

use rumi_core::Point3;
use rumi_predicates::{Orientation, insphere, insphere_sos, orient3d};

use crate::flip::facet;
use crate::fold::{FastMap, FastSet};
use crate::locate::Steps;
use crate::recover::Store;
use crate::subdivide::circumcircle;
use crate::triangulation::{INFINITE, Tet, TetId, Triangulation};
use crate::{Search, TetError, within_coincident};

/// The walls a refused point encroaches or lies on or past: sorted node-id keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Encroached {
    /// Subsegments (edges of a patch outline), lower node id first.
    pub(crate) subsegments: Vec<[u32; 2]>,
    /// Subfacets (triangles of a patch), sorted node ids.
    pub(crate) subfacets: Vec<[u32; 3]>,
}

/// What [`Store::insert_walled`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Walled {
    /// The point went in as this node id.
    Inserted(u32),
    /// Nothing changed: these walls are encroached. Empty when the walk left the hull without meeting a wall.
    Refused(Encroached),
    /// Nothing changed: the point is within `COINCIDENT` of this existing node.
    Coincident(u32),
}

/// The tets a walled insertion replaced and made ([`Store::insert_walled_with`]), so a caller can keep an index of the
/// tets without scanning them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Changed {
    /// The vertex lists of the cavity's tets, all gone.
    pub(crate) gone: Vec<[u32; 4]>,
    /// The new tets' ids, ascending: every tet that holds the new node.
    pub(crate) fresh: Vec<TetId>,
    /// Old tets that changed id, `(from, to)`, in the order moved: a cavity slot the new tets did not need is filled
    /// from the end of the list, and a tet moved into one may move again once that slot is the last.
    pub(crate) moved: Vec<(TetId, TetId)>,
}

/// What [`Store::insert_on_walls`] did when the point went in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fan {
    /// The new node's id.
    pub(crate) node: u32,
    /// Each new wall of the fan of the point, with the open wall (sorted key) it replaced, which it lies in.
    pub(crate) replaced: Vec<([u32; 3], [u32; 3])>,
}

impl Store {
    /// Insert `p` into the domain tet containing it, walking from the finite tet `from`. `segments` are the
    /// subsegments (sorted node-id pairs), which the store does not know: a patch's outline is not in its triangles.
    ///
    /// The walk steps across non-wall facets only and stops at the first wall `p` lies beyond: that subfacet (and the
    /// subsegments of its outline that `p` encroaches) is refused. Else the cavity floods from the tet holding `p` by
    /// `insphere_sos` across non-wall facets. The point is refused, with the walls of the cavity whose ball holds it,
    /// when any does, and with the cavity's walls that `p` does not see strictly (`orient3d` not `Positive`
    /// against the outward facet) when any does: `p` is then on or past that wall. A refusal changes nothing.
    // The kept store's tris are the walls; their set is rebuilt per call, which #1784's splits keep valid.
    #[cfg(test)]
    pub(crate) fn insert_walled(
        &mut self,
        p: Point3,
        from: TetId,
        segments: &HashSet<[u32; 2]>,
    ) -> Walled {
        let walls: HashSet<[u32; 3]> = self.tris.iter().map(|&t| sorted(t)).collect();
        self.insert_walled_with(p, from, segments, &walls, &mut Changed::default(), false)
    }

    /// [`Store::insert_walled_within`] with the default limit.
    #[cfg(test)]
    pub(crate) fn insert_walled_with(
        &mut self,
        p: Point3,
        from: TetId,
        segments: &HashSet<[u32; 2], impl BuildHasher>,
        walls: &HashSet<[u32; 3], impl BuildHasher>,
        changed: &mut Changed,
        keep_delaunay: bool,
    ) -> Walled {
        let limit = crate::DEFAULT_SEARCH_STEPS_PER_TET;
        self.insert_walled_within(p, from, segments, walls, changed, keep_delaunay, limit)
            .expect("a walk that ends")
    }

    /// [`Store::insert_walled`] with `walls`, every triangle of `self.tris` as a set (sorted node ids), given instead of
    /// rebuilt. When the point goes in, `changed` says which tets the insertion replaced and made ([`Changed`]); else it
    /// is left empty.
    ///
    /// With `keep_delaunay` (the frozen driver, spec E4-09 as amended by CR #3223), the point is also refused, with no
    /// wall named, when a new face would not be locally Delaunay: `p` and an edge that two boundary facets of the cavity
    /// share, with the far node of one facet strictly inside the circumsphere (`insphere`) of `p`'s new tet on the
    /// other. That happens only across a reflex wedge of walls, where Bowyer-Watson's lemma does not hold; elsewhere
    /// the new faces are locally Delaunay and the test never refuses.
    ///
    /// The walk takes at most `limit` steps for each tet stored: past them it is [`TetError::Circling`], with nothing changed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_walled_within(
        &mut self,
        p: Point3,
        from: TetId,
        segments: &HashSet<[u32; 2], impl BuildHasher>,
        walls: &HashSet<[u32; 3], impl BuildHasher>,
        changed: &mut Changed,
        keep_delaunay: bool,
        limit: u32,
    ) -> Result<Walled, TetError> {
        changed.gone.clear();
        changed.fresh.clear();
        changed.moved.clear();
        let tri = &mut self.tri;
        let x = tri.points.len() as u32;
        let seed = match walk(tri, walls, from, p, limit)? {
            Walk::Found(t) => t,
            Walk::Wall(f) => {
                let mut e = Encroached::default();
                e.subfacets.push(f);
                outline(tri, p, &[f], segments, &mut e);
                return Ok(Walled::Refused(e));
            }
            Walk::Outside => return Ok(Walled::Refused(Encroached::default())),
        };
        if let Some(&v) = tri.tets[seed as usize]
            .v
            .iter()
            .find(|&&v| within_coincident(&tri.points[v as usize], &p))
        {
            return Ok(Walled::Coincident(v));
        }
        // The cavity: the seed, and every tet across a non-wall facet whose circumsphere holds `p`.
        let mut in_cavity: FastSet<TetId> = FastSet::default();
        in_cavity.insert(seed);
        let mut cavity = vec![seed];
        let mut k = 0;
        while k < cavity.len() {
            let t = tri.tets[cavity[k] as usize];
            k += 1;
            for i in 0..4 {
                let n = t.adj[i];
                if in_cavity.contains(&n)
                    || tri.tets[n as usize].is_ghost()
                    || walls.contains(&facet(t.v, i))
                    || !conflicts(tri, n, p, x)
                {
                    continue;
                }
                in_cavity.insert(n);
                cavity.push(n);
            }
        }
        // The boundary: (cavity tet, slot, outside tet, outside tet's slot back).
        let mut boundary = Vec::new();
        for &t in &cavity {
            for i in 0..4 {
                let n = tri.tets[t as usize].adj[i];
                if !in_cavity.contains(&n) {
                    let j = (0..4)
                        .find(|&j| tri.tets[n as usize].adj[j] == t)
                        .expect("adjacency is symmetric");
                    boundary.push((t, i, n, j));
                }
            }
        }
        // The cavity's walls, the ball test, and the visibility of every boundary facet from `p`.
        let mut cavity_walls = BTreeSet::new();
        let mut unseen = BTreeSet::new();
        let mut unseen_open = false;
        for &(t, i, _, _) in &boundary {
            let tet = tri.tets[t as usize];
            let key = facet(tet.v, i);
            let mut q = tet.v.map(|j| tri.points[j as usize]);
            q[i] = p;
            let sees = orient3d(q[0], q[1], q[2], q[3]) == Orientation::Positive;
            if walls.contains(&key) {
                cavity_walls.insert(key);
                if !sees {
                    unseen.insert(key);
                }
            } else if !sees {
                unseen_open = true;
            }
        }
        let mut e = Encroached::default();
        let cavity_walls: Vec<[u32; 3]> = cavity_walls.into_iter().collect();
        for &f in &cavity_walls {
            if in_subfacet_ball(tri, f, p) {
                e.subfacets.push(f);
            }
        }
        outline(tri, p, &cavity_walls, segments, &mut e);
        // A non-wall facet `p` does not see means the walls truncated the cavity into a shape `p` cannot star: every wall
        // of the cavity is then a candidate, and the caller splits one.
        if unseen_open && unseen.is_empty() {
            unseen.extend(cavity_walls.iter().copied());
        }
        e.subfacets.extend(unseen);
        e.subfacets.sort_unstable();
        e.subfacets.dedup();
        if !e.subfacets.is_empty() || !e.subsegments.is_empty() {
            return Ok(Walled::Refused(e));
        }
        if keep_delaunay && breaks_a_new_face(tri, p, &boundary) {
            return Ok(Walled::Refused(Encroached::default()));
        }
        if let Some(v) = cavity
            .iter()
            .flat_map(|&t| tri.tets[t as usize].v)
            .find(|&v| v != INFINITE && within_coincident(&tri.points[v as usize], &p))
        {
            return Ok(Walled::Coincident(v));
        }
        tri.points.push(p);
        changed
            .gone
            .extend(cavity.iter().map(|&t| tri.tets[t as usize].v));
        retriangulate(tri, x, &cavity, &boundary, changed);
        Ok(Walled::Inserted(x))
    }
    /// Insert `p`, a point on the walls `open` (spec E4-08 steps 4 and 5): the walls it splits. Those walls pass: the
    /// cavity floods by `insphere_sos` across them on both sides, and, since every wall of a solid on the convex hull
    /// has a ghost tet beyond it, a ghost tet joins the cavity as `Triangulation::insert` says (`p` strictly outside its
    /// facet, or on its plane and the finite tet across conflicts) when its facet is no other wall. No other wall is
    /// crossed, but on a non-convex solid the flood can reach both tets of one by another path: that swallowed wall is
    /// refused as unseen. `seed` is a finite tet with `p` in its closure, or any tet of the cavity. The refusal is
    /// `insert_walled`'s for the walls `p` does not see strictly (it is on or past them) from any boundary facet, a seed
    /// tet's too (ADR-0044): the retriangulation would build a flat or inverted tet there, so that wall is split instead,
    /// with no ball test: a split
    /// point may encroach walls, which the queue then splits. The cavity starts with every tet around the split element
    /// (both tets across each open wall, ghosts included, and every tet around an edge two open walls share): `p` is on
    /// it only up to rounding. The fan must be a surface (each edge from `p` in exactly two faces, no face holding both ends
    /// of an edge two open walls share): else the open walls are not star-shaped from `p`, and the refusal names them.
    /// A refusal changes nothing. The open walls leave `tris` and the fan of `p` over the same plane joins it: each new
    /// triangle `(x, a, b)` whose `a` and `b` are both nodes of one open wall, wound as
    /// that wall.
    // The kept store's tris are the walls; a caller with a kept set uses `insert_on_walls_with`.
    #[cfg(test)]
    pub(crate) fn insert_on_walls(
        &mut self,
        p: Point3,
        seed: TetId,
        open: &[[u32; 3]],
    ) -> Result<Fan, Walled> {
        let walls: HashSet<[u32; 3]> = self.tris.iter().map(|&t| sorted(t)).collect();
        self.insert_on_walls_with(p, seed, open, &walls)
    }

    /// [`Store::insert_on_walls`] with `walls`, every triangle of `self.tris` (sorted node ids), given instead of rebuilt:
    /// the caller keeps the set and, when this returns `Ok`, replaces `open` by the sorted keys of the fan.
    pub(crate) fn insert_on_walls_with(
        &mut self,
        p: Point3,
        seed: TetId,
        open: &[[u32; 3]],
        walls: &HashSet<[u32; 3], impl BuildHasher>,
    ) -> Result<Fan, Walled> {
        let open: HashSet<[u32; 3]> = open.iter().map(|&t| sorted(t)).collect();
        // A wall is a triangle of the kept set that is not open.
        let is_wall = |f: &[u32; 3]| walls.contains(f) && !open.contains(f);
        let tri = &mut self.tri;
        let x = tri.points.len() as u32;
        // A ghost tet joins when p is strictly outside its facet, or on its plane and the finite tet across conflicts; a
        // ghost over another wall never joins.
        let joins = |tri: &Triangulation, n: TetId| -> bool {
            let tet = &tri.tets[n as usize];
            if !tet.is_ghost() {
                return conflicts(tri, n, p, x);
            }
            let f = [tet.v[0], tet.v[1], tet.v[2]];
            if is_wall(&sorted(f)) {
                return false;
            }
            let [a, b, c] = f.map(|v| tri.points[v as usize]);
            match orient3d(a, b, c, p) {
                Orientation::Positive => true,
                Orientation::Negative => false,
                Orientation::Zero => conflicts(tri, tet.adj[3], p, x),
            }
        };
        // The cavity starts with every tet around the split element, by construction, not by `insphere_sos`: both tets
        // across each open wall (ghosts included), and, when the open walls (two or more) share one edge, every tet around
        // that edge, the edge the point splits. The point is on it only up to rounding, and a ring tet it misses would keep
        // the edge. (A set grown by the caller's retry has no common edge, and the flood decides.)
        let shared: Vec<u32> = open.iter().skip(1).fold(
            open.iter().next().map_or(Vec::new(), |w| w.to_vec()),
            |acc, w| acc.into_iter().filter(|v| w.contains(v)).collect(),
        );
        let edge = (open.len() > 1 && shared.len() == 2).then_some(shared);
        let mut cavity = vec![seed];
        let found = tets_around(tri, seed, &open, edge.as_deref());
        match found {
            Some(ids) => cavity.extend(ids.into_iter().filter(|&id| id != seed)),
            None => {
                // An open wall the star of the open nodes does not reach from `seed`: scan every tet.
                for (id, t) in tri.tets.iter().enumerate() {
                    let across = (0..4).any(|i| open.contains(&facet(t.v, i)));
                    let around = edge
                        .as_ref()
                        .is_some_and(|e| e.iter().all(|v| t.v.contains(v)));
                    if (across || around) && id as TetId != seed {
                        cavity.push(id as TetId);
                    }
                }
            }
        }
        let mut in_cavity: HashSet<TetId> = cavity.iter().copied().collect();
        let mut k = 0;
        while k < cavity.len() {
            let t = tri.tets[cavity[k] as usize];
            k += 1;
            for i in 0..4 {
                let n = t.adj[i];
                if in_cavity.contains(&n) || is_wall(&facet(t.v, i)) || !joins(tri, n) {
                    continue;
                }
                in_cavity.insert(n);
                cavity.push(n);
            }
        }
        let mut boundary = Vec::new();
        for &t in &cavity {
            for i in 0..4 {
                let n = tri.tets[t as usize].adj[i];
                if !in_cavity.contains(&n) {
                    let j = (0..4)
                        .find(|&j| tri.tets[n as usize].adj[j] == t)
                        .expect("adjacency is symmetric");
                    boundary.push((t, i, n, j));
                }
            }
        }
        let mut cavity_walls = BTreeSet::new();
        let mut unseen = BTreeSet::new();
        let mut unseen_open = false;
        // A wall with both its tets in the cavity was swallowed: the flood reached its far side around a non-convex
        // solid. It is not on the boundary, so no visibility test sees it; it is unseen, and the caller opens it or
        // refuses.
        for &t in &cavity {
            for i in 0..4 {
                let key = facet(tri.tets[t as usize].v, i);
                if is_wall(&key) && in_cavity.contains(&tri.tets[t as usize].adj[i]) {
                    cavity_walls.insert(key);
                    unseen.insert(key);
                }
            }
        }
        for &(t, i, _, _) in &boundary {
            let tet = tri.tets[t as usize];
            if tet.is_ghost() {
                // A ghost's finite facet on the boundary is a hull facet `p` is not strictly beyond: flat.
                if i == 3 {
                    let key = facet(tet.v, 3);
                    if is_wall(&key) {
                        cavity_walls.insert(key);
                        unseen.insert(key);
                    } else {
                        unseen_open = true;
                    }
                }
                continue;
            }
            let key = facet(tet.v, i);
            // Every boundary facet is tested, a seed tet's too (ADR-0044): the star of `p` over a facet it does not see
            // strictly is a flat or inverted tet, and that is refused. Only the open walls pass by construction.
            let mut q = tet.v.map(|j| tri.points[j as usize]);
            q[i] = p;
            let sees = orient3d(q[0], q[1], q[2], q[3]) == Orientation::Positive;
            if is_wall(&key) {
                cavity_walls.insert(key);
                if !sees {
                    unseen.insert(key);
                }
            } else if !sees {
                unseen_open = true;
            }
        }
        // No ball test: a split point may encroach other walls (the queue splits them next, spec step 2); only a wall
        // the point is on or past blocks the insertion, since it would make a flat or inverted tet.
        let mut e = Encroached::default();
        if unseen_open && unseen.is_empty() {
            unseen.extend(cavity_walls.iter().copied());
        }
        e.subfacets.extend(unseen);
        e.subfacets.sort_unstable();
        if !e.subfacets.is_empty() || unseen_open {
            return Err(Walled::Refused(e));
        }
        if let Some(v) = cavity
            .iter()
            .flat_map(|&t| tri.tets[t as usize].v)
            .find(|&v| v != INFINITE && within_coincident(&tri.points[v as usize], &p))
        {
            return Err(Walled::Coincident(v));
        }
        let backup = tri.clone();
        tri.points.push(p);
        retriangulate(tri, x, &cavity, &boundary, &mut Changed::default());
        // The fan: the new faces `(x, a, b)` in the plane of an open wall, over nodes of the open walls.
        let old: Vec<[u32; 3]> = self
            .tris
            .iter()
            .copied()
            .filter(|t| open.contains(&sorted(*t)))
            .collect();
        let nodes: HashSet<u32> = old.iter().flatten().copied().collect();
        let pts = &self.tri.points;
        let normal = |t: [u32; 3]| {
            let [a, b, c] = t.map(|v| xyz(pts[v as usize]));
            cross(sub(b, a), sub(c, a))
        };
        let mut fan: Vec<([u32; 3], [u32; 3])> = Vec::new();
        let mut seen = HashSet::new();
        let mut ambiguous = false;
        for tet in self
            .tri
            .tets
            .iter()
            .filter(|t| !t.is_ghost() && t.v.contains(&x))
        {
            for i in 0..4 {
                if tet.v[i] == x {
                    continue;
                }
                let f = facet(tet.v, i);
                if !f.contains(&x) || !seen.insert(f) {
                    continue;
                }
                let [a, b] = [0, 1, 2]
                    .map(|k| f[k])
                    .into_iter()
                    .filter(|&v| v != x)
                    .collect::<Vec<_>>()[..]
                else {
                    continue;
                };
                if !nodes.contains(&a) || !nodes.contains(&b) {
                    continue;
                }
                // By membership, not by `orient3d`: the point is on the open wall by construction, and a point that
                // is off its plane by rounding makes near-flat tets whose faces `orient3d` would not call coplanar.
                let mut owners = old.iter().filter(|w| w.contains(&a) && w.contains(&b));
                let Some(&w) = owners.next() else {
                    continue;
                };
                // An edge of two open walls that stays an edge: the tets around it are not all in the cavity.
                ambiguous |= owners.next().is_some();
                let t = if dot(normal([x, a, b]), normal(w)) > 0. {
                    [x, a, b]
                } else {
                    [x, b, a]
                };
                fan.push((sorted(w), t));
            }
        }
        // The fan replaces the open walls in the wall surface, so it has to be a surface itself: each edge from the point
        // in two faces. Else the open walls are not star-shaped from the point, or an edge of two of them is left in
        // the triangulation: refuse, naming the open walls, and restore the triangulation.
        let faces: Vec<[u32; 3]> = fan.iter().map(|&(_, t)| t).collect();
        // The `ambiguous` arm is defence in depth. No input found sets it with a surface fan (when the shared edge
        // survives, the other wall's own edges put a spoke in 3 or more fan faces), so the mutant that drops it,
        // `if !fan_is_surface(..)`, is believed equivalent (CR #1926; search in `11-quirks.md`).
        if ambiguous || !fan_is_surface(x, &faces) {
            self.tri = backup;
            let mut e = Encroached::default();
            e.subfacets.extend(open.iter().copied());
            e.subfacets.sort_unstable();
            return Err(Walled::Refused(e));
        }
        self.tris.retain(|t| !open.contains(&sorted(*t)));
        self.tris.extend(fan.iter().map(|&(_, t)| t));
        Ok(Fan {
            node: x,
            replaced: fan,
        })
    }
}

/// The tets, in id order, that have a facet in `open` or hold both ends of `edge`: found in the star of the nodes of `open`,
/// from `seed`, through adjacency. `None` when some open wall has no tet in that star (the scan of every tet then
/// decides): the star is connected around each node, so what it holds is every such tet when it holds every open wall.
fn tets_around(
    tri: &Triangulation,
    seed: TetId,
    open: &HashSet<[u32; 3]>,
    edge: Option<&[u32]>,
) -> Option<Vec<TetId>> {
    let nodes: HashSet<u32> = open.iter().flatten().copied().collect();
    let touches = |t: TetId| tri.tets[t as usize].v.iter().any(|v| nodes.contains(v));
    let mut star: HashSet<TetId> = HashSet::new();
    let mut stack = Vec::new();
    if touches(seed) {
        star.insert(seed);
        stack.push(seed);
    }
    while let Some(t) = stack.pop() {
        for n in tri.tets[t as usize].adj {
            if touches(n) && star.insert(n) {
                stack.push(n);
            }
        }
    }
    let mut reached: HashSet<[u32; 3]> = HashSet::new();
    let mut out = Vec::new();
    for &id in &star {
        let t = &tri.tets[id as usize];
        let mut across = false;
        for i in 0..4 {
            let f = facet(t.v, i);
            if open.contains(&f) {
                across = true;
                reached.insert(f);
            }
        }
        if across || edge.is_some_and(|e| e.iter().all(|v| t.v.contains(v))) {
            out.push(id);
        }
    }
    if reached.len() != open.len() {
        return None;
    }
    out.sort_unstable();
    Some(out)
}

/// Whether the `faces` around the new node `x` make a surface: every node they share with `x` is in exactly two of them.
fn fan_is_surface(x: u32, faces: &[[u32; 3]]) -> bool {
    let mut spokes: HashMap<u32, usize> = HashMap::new();
    for f in faces {
        for &v in f.iter().filter(|&&v| v != x) {
            *spokes.entry(v).or_default() += 1;
        }
    }
    spokes.values().all(|&n| n == 2)
}

/// How the walk ended.
enum Walk {
    /// A finite tet with `p` inside or on its boundary.
    Found(TetId),
    /// The first wall `p` lies strictly beyond, a sorted key.
    Wall([u32; 3]),
    /// A ghost tet: `p` is outside the hull and no wall was met.
    Outside,
}

/// The remembering stochastic walk of `locate`, refusing to cross a wall.
/// [`TetError::Circling`] after `limit` steps for each tet stored.
fn walk(
    tri: &Triangulation,
    walls: &HashSet<[u32; 3], impl BuildHasher>,
    from: TetId,
    p: Point3,
    limit: u32,
) -> Result<Walk, TetError> {
    let mut cur = from;
    if tri.tets[cur as usize].is_ghost() {
        cur = tri.tets[cur as usize].adj[3];
    }
    let mut rng: u32 = 0x9E37_79B9;
    let mut steps = Steps::new(Search::Place, limit, tri.tets.len());
    'walk: loop {
        steps.step()?;
        let tet = &tri.tets[cur as usize];
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let first = (rng & 3) as usize;
        for k in 0..4 {
            let i = (first + k) % 4;
            let mut v = tet.v.map(|j| tri.points[j as usize]);
            v[i] = p;
            if orient3d(v[0], v[1], v[2], v[3]) == Orientation::Negative {
                let key = facet(tet.v, i);
                if walls.contains(&key) {
                    return Ok(Walk::Wall(key));
                }
                let next = tet.adj[i];
                if tri.tets[next as usize].is_ghost() {
                    return Ok(Walk::Outside);
                }
                cur = next;
                continue 'walk;
            }
        }
        return Ok(Walk::Found(cur));
    }
}

fn sorted(mut t: [u32; 3]) -> [u32; 3] {
    t.sort_unstable();
    t
}

/// Whether a new face of the insertion of `p` (`p` and an edge two boundary facets of the cavity share) would not be
/// locally Delaunay: the far node of one facet strictly inside the circumsphere of the new tet on the other (CR #3223).
/// `boundary` is the cavity's (cavity tet, slot, outside tet, slot back); a facet `p` does not see strictly is skipped
/// (the caller refuses those).
fn breaks_a_new_face(
    tri: &Triangulation,
    p: Point3,
    boundary: &[(TetId, usize, TetId, usize)],
) -> bool {
    let mut by_edge: FastMap<[u32; 2], Vec<([Point3; 4], u32)>> = FastMap::default();
    for &(t, i, _, _) in boundary {
        let tet = tri.tets[t as usize];
        let mut q = tet.v.map(|j| tri.points[j as usize]);
        q[i] = p;
        if orient3d(q[0], q[1], q[2], q[3]) != Orientation::Positive {
            continue;
        }
        let f: Vec<u32> = (0..4).filter(|&k| k != i).map(|k| tet.v[k]).collect();
        for a in 0..3 {
            let (u, w) = (f[a], f[(a + 1) % 3]);
            by_edge
                .entry([u.min(w), u.max(w)])
                .or_default()
                .push((q, f[(a + 2) % 3]));
        }
    }
    by_edge.values().filter(|l| l.len() == 2).any(|l| {
        [(0, 1), (1, 0)].iter().any(|&(x, y)| {
            let (q, b) = (l[x].0, l[y].1);
            b != INFINITE
                && insphere(q[0], q[1], q[2], q[3], tri.points[b as usize]) == Orientation::Positive
        })
    })
}

/// Whether the finite tet or ghost `t` conflicts with `p`, the new vertex `x`: `insphere_sos` `Positive` (ids are the
/// vertex ids, so ties break as `Triangulation::insert` breaks them). Called on finite tets only.
fn conflicts(tri: &Triangulation, t: TetId, p: Point3, x: u32) -> bool {
    let tet = &tri.tets[t as usize];
    let q = tet.v.map(|i| tri.points[i as usize]);
    let ids = tet.v.map(|i| i as usize);
    insphere_sos(
        [q[0], q[1], q[2], q[3], p],
        [ids[0], ids[1], ids[2], ids[3], x as usize],
    ) == Orientation::Positive
}

fn xyz(q: Point3) -> [f64; 3] {
    [q.x.value(), q.y.value(), q.z.value()]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Whether `p` is strictly inside the equatorial ball of subfacet `f`: the ball centred on its circumcentre with its
/// circumcircle on the boundary. In `f64`. A degenerate triangle has no ball.
fn in_subfacet_ball(tri: &Triangulation, f: [u32; 3], p: Point3) -> bool {
    let abc = f.map(|v| xyz(tri.points[v as usize]));
    let Some((centre, r2)) = circumcircle(abc) else {
        return false;
    };
    let off = sub(xyz(p), centre);
    dot(off, off) < r2
}

/// Whether `p` is strictly inside the diametral ball of subsegment `s`. In `f64`.
fn in_subsegment_ball(tri: &Triangulation, s: [u32; 2], p: Point3) -> bool {
    let [a, b] = s.map(|v| xyz(tri.points[v as usize]));
    let (c, q) = (sub(xyz(p), a), sub(b, a));
    // |p - mid|^2 < |ab|^2 / 4  <=>  (p - a) . (p - b) < 0
    dot(c, sub(xyz(p), b)) < 0. && dot(q, q) > 0.
}

/// Add to `e` the subsegments among the edges of `facets` whose diametral ball holds `p`.
fn outline(
    tri: &Triangulation,
    p: Point3,
    facets: &[[u32; 3]],
    segments: &HashSet<[u32; 2], impl BuildHasher>,
    e: &mut Encroached,
) {
    for f in facets {
        for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[0], f[2])] {
            let s = [a.min(b), a.max(b)];
            if segments.contains(&s) && in_subsegment_ball(tri, s, p) && !e.subsegments.contains(&s)
            {
                e.subsegments.push(s);
            }
        }
    }
    e.subsegments.sort_unstable();
}

/// Replace `cavity` by the star of vertex `x` over `boundary` (the cavity's boundary facets), as `insert_at` does.
/// Every finite new tet must be positive (debug builds assert it): `x` is seen from every boundary facet, which both
/// insertions test (an on-wall split's rounding-flat sliver is refused, ADR-0044).
fn retriangulate(
    tri: &mut Triangulation,
    x: u32,
    cavity: &[TetId],
    boundary: &[(TetId, usize, TetId, usize)],
    changed: &mut Changed,
) {
    let mut slots = cavity.to_vec();
    slots.sort_unstable();
    // Read every vertex list first: a reused slot overwrites a cavity tet a later facet still needs.
    let verts: Vec<[u32; 4]> = boundary
        .iter()
        .map(|&(t, i, _, _)| {
            let mut v = tri.tets[t as usize].v;
            v[i] = x;
            v
        })
        .collect();
    let mut fresh = Vec::with_capacity(boundary.len());
    for (m, &(_, i, n, j)) in boundary.iter().enumerate() {
        let v = verts[m];
        let id = if m < slots.len() {
            slots[m]
        } else {
            tri.tets.push(Tet { v, adj: [0; 4] });
            (tri.tets.len() - 1) as TetId
        };
        let mut adj = [TetId::MAX; 4];
        adj[i] = n;
        tri.tets[id as usize] = Tet { v, adj };
        tri.tets[n as usize].adj[j] = id;
        debug_assert!(
            v.contains(&INFINITE) || {
                let [a, b, c, d] = v.map(|i| tri.points[i as usize]);
                orient3d(a, b, c, d) == Orientation::Positive
            },
            "walled insertion {x} made a non-positive finite tet {v:?}"
        );
        fresh.push(id);
    }
    tri.last = *fresh
        .iter()
        .rev()
        .find(|&&id| !tri.tets[id as usize].is_ghost())
        .expect("a new point makes a finite tet");
    // Link the new tets to each other across the facets that hold `x`.
    let mut open: FastMap<[u32; 3], (TetId, usize)> = FastMap::default();
    for &id in &fresh {
        for i in 0..4 {
            if tri.tets[id as usize].v[i] == x {
                continue;
            }
            let key = facet(tri.tets[id as usize].v, i);
            if let Some((other, j)) = open.remove(&key) {
                tri.tets[id as usize].adj[i] = other;
                tri.tets[other as usize].adj[j] = id;
            } else {
                open.insert(key, (id, i));
            }
        }
    }
    // Cavity slots beyond the new tets are dead: fill each from the end of the list.
    for &f in slots.iter().skip(boundary.len()).rev() {
        let last = (tri.tets.len() - 1) as TetId;
        if f != last {
            let moved = tri.tets[last as usize];
            tri.tets[f as usize] = moved;
            changed.moved.push((last, f));
            for n in moved.adj {
                tri.tets[n as usize].replace_adj(last, f);
            }
        }
        tri.tets.pop();
    }
    changed.fresh = fresh;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flip::facet;
    use crate::locate::locate;
    use crate::recover::recover;
    use rumi_core::Length;
    use rumi_mesh::{SurfaceMesh, VolumeMesh};
    use rumi_validate::Validate;

    const N: usize = 3;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// The boundary of the cube `[0, N]^3`, each face a grid of unit squares cut in two outward triangles, one
    /// tag per face. Small faces keep the equatorial balls of the walls away from the cube's middle.
    fn grid_box() -> SurfaceMesh {
        let mut ids: HashMap<[usize; 3], usize> = HashMap::new();
        let mut nodes = Vec::new();
        let mut node = |c: [usize; 3]| {
            *ids.entry(c).or_insert_with(|| {
                nodes.push(p(c[0] as f64, c[1] as f64, c[2] as f64));
                nodes.len() - 1
            })
        };
        let mut boundary = std::collections::BTreeMap::new();
        for axis in 0..3 {
            for side in [0, N] {
                let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                let at = |i: usize, j: usize| {
                    let mut x = [0; 3];
                    x[axis] = side;
                    x[b] = i;
                    x[c] = j;
                    x
                };
                let mut tris = Vec::new();
                for i in 0..N {
                    for j in 0..N {
                        let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                        for t in [[0, 1, 2], [0, 2, 3]] {
                            let v = t.map(|k| q[k]);
                            let u = [0, 1, 2].map(|d| v[1][d] as f64 - v[0][d] as f64);
                            let w = [0, 1, 2].map(|d| v[2][d] as f64 - v[0][d] as f64);
                            let nz = u[b] * w[c] - u[c] * w[b];
                            let outward = (nz > 0.) == (side == N);
                            let v = if outward { v } else { [v[0], v[2], v[1]] };
                            tris.push(v.map(&mut node));
                        }
                    }
                }
                boundary.insert(format!("a{axis}s{side}"), tris);
            }
        }
        let shells = vec![boundary.keys().cloned().collect()];
        SurfaceMesh {
            nodes,
            boundary,
            shells,
            genus: vec![0],
        }
    }

    /// The subsegments: edges used by exactly one triangle of their patch.
    fn subsegments(r: &crate::Recovered) -> HashSet<[u32; 2]> {
        let mut all = HashSet::new();
        for patch in &r.patches {
            let mut uses: HashMap<[u32; 2], usize> = HashMap::new();
            for t in &patch.triangles {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *uses.entry([a.min(b) as u32, a.max(b) as u32]).or_default() += 1;
                }
            }
            all.extend(uses.into_iter().filter(|&(_, n)| n == 1).map(|(e, _)| e));
        }
        all
    }

    /// The store carved as a mesh: the finite tets not reached from a ghost across a non-wall facet.
    fn carved(r: &crate::Recovered, s: &Store) -> VolumeMesh {
        let walls: HashSet<[u32; 3]> = s
            .tris
            .iter()
            .map(|t| {
                let mut k = *t;
                k.sort_unstable();
                k
            })
            .collect();
        let tets = &s.tri.tets;
        let mut outside = vec![false; tets.len()];
        let mut stack: Vec<usize> = (0..tets.len()).filter(|&i| tets[i].is_ghost()).collect();
        stack.iter().for_each(|&i| outside[i] = true);
        while let Some(i) = stack.pop() {
            for k in 0..4 {
                let n = tets[i].adj[k] as usize;
                if !outside[n] && !walls.contains(&facet(tets[i].v, k)) {
                    outside[n] = true;
                    stack.push(n);
                }
            }
        }
        let kept: Vec<[usize; 4]> = (0..tets.len())
            .filter(|&i| !outside[i])
            .map(|i| tets[i].v.map(|v| v as usize))
            .collect();
        VolumeMesh {
            nodes: s.tri.points.clone(),
            regions: vec!["delaunay".to_string(); kept.len()],
            tets: kept,
            boundary: r.mesh.boundary.clone(),
            ..Default::default()
        }
    }

    fn start(s: &Store) -> TetId {
        locate(&s.tri.points, &s.tri.tets, s.tri.last, p(1.5, 1.5, 1.5))
    }

    fn coords(s: &Store, v: u32) -> [f64; 3] {
        let q = s.tri.points[v as usize];
        [q.x.value(), q.y.value(), q.z.value()]
    }

    // oracle: property: a walled insertion keeps the store closed and the carved mesh valid.
    #[test]
    fn an_interior_point_goes_in_and_the_carved_mesh_passes_check_all() {
        let r = recover(&grid_box(), &[]).expect("the grid box recovers");
        let mut s = r.store.clone();
        let (nodes, segs) = (s.tri.points.len(), subsegments(&r));
        let from = start(&s);
        let w = s.insert_walled(p(1.37, 1.52, 1.61), from, &segs);
        assert_eq!(w, Walled::Inserted(nodes as u32));
        assert_eq!(s.tri.points.len(), nodes + 1);
        assert!(s.tri.is_closed());
        let mesh = carved(&r, &s);
        assert!(mesh.tets.iter().any(|t| t.contains(&nodes)));
        let report = mesh.validate();
        assert!(report.is_pass(), "{report}");
    }

    // oracle: closed-form: the triangle of the floor holding (1.4, 1.6) has its circumcentre on the floor and radius
    // sqrt(2)/2 (a right isoceles triangle with legs 1); (1.4, 1.6, 0.05) is inside that ball.
    #[test]
    fn a_point_in_a_subfacets_equatorial_ball_is_refused_with_that_subfacet() {
        let r = recover(&grid_box(), &[]).expect("the grid box recovers");
        let mut s = r.store.clone();
        let segs = subsegments(&r);
        let floor: Vec<[u32; 3]> = s
            .tris
            .iter()
            .filter(|t| t.iter().all(|&v| coords(&s, v)[2] == 0.))
            .map(|t| {
                let mut k = *t;
                k.sort_unstable();
                k
            })
            .collect();
        // The floor triangle whose xy footprint holds (1.4, 1.6): its three nodes lie on the unit square [1,2]x[1,2]
        // and the point is on the side of the diagonal the third node picks.
        let under: Vec<[u32; 3]> = floor
            .iter()
            .copied()
            .filter(|t| {
                t.iter().all(|&v| {
                    let c = coords(&s, v);
                    (1. ..=2.).contains(&c[0]) && (1. ..=2.).contains(&c[1])
                })
            })
            .collect();
        assert!(!under.is_empty(), "floor triangles {floor:?}");
        let before = s.tri.clone();
        let from = start(&s);
        let Walled::Refused(e) = s.insert_walled(p(1.4, 1.6, 0.05), from, &segs) else {
            panic!("expected a refusal");
        };
        assert!(
            e.subfacets.iter().any(|f| under.contains(f)),
            "{e:?} vs {under:?}"
        );
        assert_eq!(s.tri.tets, before.tets);
        assert_eq!(s.tri.points, before.points);
    }

    // oracle: property: a refused point changes nothing, and what the walk hit is a floor wall (the point is below z = 0).
    #[test]
    fn a_point_past_a_wall_leaves_the_exterior_untouched() {
        let r = recover(&grid_box(), &[]).expect("the grid box recovers");
        let mut s = r.store.clone();
        let segs = subsegments(&r);
        let before = s.tri.clone();
        let from = start(&s);
        let Walled::Refused(e) = s.insert_walled(p(1.5, 1.5, -1.), from, &segs) else {
            panic!("expected a refusal");
        };
        assert!(!e.subfacets.is_empty());
        assert!(
            e.subfacets
                .iter()
                .all(|f| f.iter().all(|&v| coords(&s, v)[2] == 0.)),
            "{e:?}"
        );
        assert_eq!(s.tri.tets, before.tets);
        assert_eq!(s.tri.points, before.points);
    }

    // oracle: property: a point on the diagonal of two coplanar floor walls goes in through them (ghosts beyond the hull wall
    // join the cavity), the two walls become the fan of the point (four triangles), every fan wall is a face of the store,
    // the store is closed and the carved mesh passes `check_all`; the other walls are untouched.
    #[test]
    fn a_point_on_a_hull_wall_goes_in_through_the_open_walls_and_the_fan_replaces_them() {
        let r = recover(&grid_box(), &[]).expect("the grid box recovers");
        let mut s = r.store.clone();
        let nodes = s.tri.points.len() as u32;
        // The floor triangle whose xy footprint is the unit square [1,2]^2 and its diagonal's midpoint (1.5, 1.5, 0).
        let floor: Vec<[u32; 3]> = s
            .tris
            .iter()
            .copied()
            .filter(|t| {
                t.iter().all(|&v| {
                    let c = coords(&s, v);
                    c[2] == 0. && (1. ..=2.).contains(&c[0]) && (1. ..=2.).contains(&c[1])
                })
            })
            .collect();
        assert_eq!(floor.len(), 2, "{floor:?}");
        let before = s.tris.len();
        let seed = s
            .tri
            .tets
            .iter()
            .position(|t| !t.is_ghost() && (0..4).any(|i| facet(t.v, i) == sorted(floor[0])))
            .expect("a tet on the wall") as TetId;
        let fan = s
            .insert_on_walls(p(1.5, 1.5, 0.), seed, &floor)
            .expect("the point goes in");
        assert_eq!(fan.node, nodes);
        assert_eq!(fan.replaced.len(), 4);
        assert_eq!(s.tris.len(), before + 2);
        assert!(s.tri.is_closed());
        let faces: HashSet<[u32; 3]> = s
            .tri
            .tets
            .iter()
            .flat_map(|t| (0..4).map(move |i| facet(t.v, i)))
            .collect();
        assert!(
            s.tris.iter().all(|t| faces.contains(&sorted(*t))),
            "a wall is no face"
        );
        let mut mesh = carved(&r, &s);
        // The boundary follows the walls: the floor's two triangles leave their tag, the fan joins it.
        let gone: Vec<[u32; 3]> = floor.iter().map(|&t| sorted(t)).collect();
        for tris in mesh.boundary.values_mut() {
            if tris
                .iter()
                .any(|t| gone.contains(&sorted(t.map(|v| v as u32))))
            {
                tris.retain(|t| !gone.contains(&sorted(t.map(|v| v as u32))));
                tris.extend(fan.replaced.iter().map(|&(_, t)| t.map(|v| v as usize)));
            }
        }
        let report = mesh.validate();
        assert!(report.is_pass(), "{report}");
    }
    // oracle: closed-form: a fan whose spokes are each in two faces is a surface; one with a spoke in four faces
    // (four fan faces on one edge, a set of open walls that is not star-shaped from the point) is not.
    #[test]
    fn a_fan_is_a_surface_when_every_spoke_is_in_two_faces() {
        let x = 9;
        let star = [[x, 0, 1], [x, 1, 2], [x, 2, 0]];
        assert!(fan_is_surface(x, &star));
        let four = [[x, 0, 1], [x, 0, 2], [x, 0, 3], [x, 0, 4]];
        assert!(!fan_is_surface(x, &four));
        assert!(!fan_is_surface(x, &star[..2]));
    }

    /// The floor-and-wall triangle of the grid box with these corner coordinates (any winding).
    fn wall_at(s: &Store, corners: [[f64; 3]; 3]) -> [u32; 3] {
        *s.tris
            .iter()
            .find(|t| {
                let mut c = t.map(|v| coords(s, v));
                let mut w = corners;
                c.sort_by(|a, b| a.partial_cmp(b).unwrap());
                w.sort_by(|a, b| a.partial_cmp(b).unwrap());
                c == w
            })
            .expect("a wall with those corners")
    }

    /// `open` is refused by the fan check on a clone of `store` (the grid box, recovered), naming exactly `open`, and
    /// nothing changed: not the triangulation (points, tets), not the walls.
    fn assert_fan_refused(store: &Store, open: &[[u32; 3]], at: Point3) {
        let mut s = store.clone();
        let seed = s
            .tri
            .tets
            .iter()
            .position(|t| {
                !t.is_ghost() && (0..4).any(|i| open.iter().any(|w| facet(t.v, i) == sorted(*w)))
            })
            .expect("a tet on an open wall") as TetId;
        let (points, tets, tris) = (s.tri.points.clone(), s.tri.tets.clone(), s.tris.clone());
        let Err(Walled::Refused(e)) = s.insert_on_walls(at, seed, open) else {
            panic!("expected a refusal");
        };
        let mut want: Vec<[u32; 3]> = open.iter().map(|&t| sorted(t)).collect();
        want.sort_unstable();
        assert_eq!(e.subfacets, want);
        assert!(e.subsegments.is_empty());
        assert_eq!(s.tri.points, points);
        assert_eq!(s.tri.tets, tets);
        assert_eq!(s.tris, tris);
    }

    // oracle: property: two open walls on different planes, with the point inside the cube on neither, are not
    // star-shaped from it (the fan has a spoke in four faces); the refusal names them and rolls the triangulation back.
    #[test]
    fn open_walls_that_are_not_star_shaped_from_the_point_are_refused_and_the_store_is_unchanged() {
        let r = recover(&grid_box(), &[]).expect("the grid box recovers");
        let s = r.store;
        let open = [
            wall_at(&s, [[0., 0., 0.], [0., 1., 1.], [0., 1., 0.]]),
            wall_at(&s, [[0., 0., 0.], [1., 1., 0.], [1., 0., 0.]]),
        ];
        assert_fan_refused(&s, &open, p(0.5, 0.5, 0.5));
    }

    // oracle: property: a point on two coplanar open walls with a third open wall on another plane touching them
    // at a vertex makes a fan with a spoke in four faces (non-manifold); the refusal names the three walls and rolls back.
    #[test]
    fn a_non_manifold_fan_is_refused_and_the_store_is_unchanged() {
        let r = recover(&grid_box(), &[]).expect("the grid box recovers");
        let s = r.store;
        let open = [
            wall_at(&s, [[0., 0., 0.], [0., 1., 1.], [0., 1., 0.]]),
            wall_at(&s, [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.]]),
            wall_at(&s, [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.]]),
        ];
        assert_fan_refused(&s, &open, p(0., 1. / 3., 2. / 3.));
    }
    // oracle: property: a split point that is on the floor wall only to rounding, on a sliver (a tet 1e-13 high) whose side
    // facet's exact `orient3d` sign is negative, would build an inverted tet; ADR-0044 changes this test (it asserted the
    // split was accepted). It is refused naming the side wall, which the caller splits instead, and nothing changes.
    #[test]
    fn an_on_wall_split_on_a_sliver_is_refused_and_diverted_to_the_wall_it_is_past() {
        // The sliver a, b, c, apex; its side facet (a, b, apex) is a second wall, which the flood never crosses.
        let corners = [
            p(0., 0., 0.),
            p(10., 0., 0.),
            p(0., 10., 0.),
            p(2., 2., 1e-13),
        ];
        let tri = Triangulation::from_first_tet(&corners).expect("a tet");
        // The floor, wound outward (down): the facet opposite the apex of the tet that has it.
        let (seed, floor) = tri
            .tets
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.is_ghost())
            .find_map(|(id, t)| {
                (0..4)
                    .map(|i| facet(t.v, i))
                    .find(|f| *f == [0, 1, 2])
                    .map(|f| (id as TetId, f))
            })
            .expect("a tet on the floor");
        let side = sorted([0, 1, 3]);
        let mut s = Store {
            swapped: Default::default(),
            tri,
            tris: vec![floor, side],
        };
        // On the floor up to rounding, and past the side wall (a, b, apex) by far less than any tolerance: exact
        // `orient3d` calls that wall not seen.
        let at = p(5., 1e-14, 1e-20);
        let [a, b, d] = [0, 1, 3].map(|v| s.tri.points[v]);
        assert_ne!(orient3d(a, b, d, at), orient3d(a, b, d, p(3., 3., 0.)));
        let (points, tets, tris) = (s.tri.points.clone(), s.tri.tets.clone(), s.tris.clone());
        let Err(Walled::Refused(e)) = s.insert_on_walls(at, seed, &[floor]) else {
            panic!("expected a refusal");
        };
        assert_eq!(e.subfacets, vec![side]);
        assert_eq!((s.tri.points, s.tri.tets, s.tris), (points, tets, tris));
    }

    /// Given a store with a fault, where the facets of its inner tets lead round in a circle; when a point is to be added inside; then the
    /// search ends at its limit times the tets stored, with an error that has the search, the steps and the limit, and the store is as it was.
    /// oracle: spec E4-06, step 3: a walk of more steps than the caller's limit times the tets stored is `Circling`
    #[test]
    fn a_walled_walk_that_goes_in_circles_ends_at_its_limit() {
        let corners = [p(0., 0., 0.), p(8., 0., 0.), p(0., 8., 0.), p(0., 0., 8.)];
        let mut tri = Triangulation::from_first_tet(&corners).expect("a tet");
        tri.insert(p(1., 1., 1.));
        let inner: Vec<TetId> = (0..tri.tets.len() as TetId)
            .filter(|&i| !tri.tets[i as usize].is_ghost())
            .collect();
        for (k, &i) in inner.iter().enumerate() {
            tri.tets[i as usize].adj = [inner[(k + 1) % inner.len()]; 4];
        }
        let mut s = Store {
            tri,
            tris: Vec::new(),
            swapped: Default::default(),
        };
        let before = (s.tri.points.clone(), s.tri.tets.clone());
        for limit in [1, 4] {
            let got = s.insert_walled_within(
                p(-3., -3., -3.),
                inner[0],
                &HashSet::<[u32; 2]>::new(),
                &HashSet::<[u32; 3]>::new(),
                &mut Changed::default(),
                true,
                limit,
            );
            let circling = TetError::Circling {
                search: Search::Place,
                steps: u64::from(limit) * before.1.len() as u64,
                limit,
            };
            assert_eq!(got, Err(circling));
            assert_eq!((s.tri.points.clone(), s.tri.tets.clone()), before);
        }
    }
}
