//! Boundary splits of refinement (spec E4-08 steps 4 and 5, plan #1772): a subsegment split (Shewchuk's midpoint, or a
//! concentric shell about an acute vertex) and a subfacet split (its circumcentre), each on the store `recover` kept.
//!
//! The new point lies on the wall it splits, so it goes in by the walled insertion's on-wall mode
//! (`Store::insert_on_walls_with`): the split walls pass, the cavity floods across them by `insphere_sos` on both sides (a
//! ghost tet joins it on a hull wall) and no other wall is crossed. The cavity's star makes every face around the new
//! node Delaunay, in the patch's plane too (the flood makes it the in-plane Delaunay triangulation when nothing
//! encroaches a subfacet), so no flip follows.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rumi_core::tolerance::{FEATURE_ANGLE, PLANAR_SNAP};
use rumi_core::{Length, Point3};
use rumi_predicates::{Orientation, orient3d};

use crate::constrained::{Encroached, Walled};
use crate::flip::Place;
use crate::fold::FastSet;
use crate::recover::{RecoveredPatch, Steiner, Store};
use crate::triangulation::TetId;
use crate::{Recovered, TetError, within_coincident};

/// Why a boundary split did nothing (the store is unchanged).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The point is within `COINCIDENT` of an existing node.
    Coincident,
    /// A subfacet's circumcentre is strictly inside the diametral ball of these subsegments (sorted node pairs): split
    /// them instead.
    Subsegments(Vec<[u32; 2]>),
    /// A subfacet's circumcentre is not in its patch (it is outside it or on a subsegment): the caller picks the
    /// outline subsegment to split, or another subfacet.
    Elsewhere,
    /// The point encroaches these walls (it is on or past a subfacet, or in a ball): split them first.
    Blocked(Encroached),
    /// The store could not take the point.
    Failed,
    /// The search for the point's tet went in circles ([`TetError::Circling`]).
    Circling(TetError),
}

/// The store `recover` kept with the patches that represent the surface in it: what the splits change together.
#[derive(Debug, Clone)]
pub(crate) struct Complex {
    pub(crate) store: Store,
    pub(crate) patches: Vec<RecoveredPatch>,
    /// For each acute vertex of the input, the length of its shortest input subsegment: the unit `u(v)` of its shells.
    pub(crate) shells: BTreeMap<u32, f64>,
    /// For each patch (same index), the plane of the input wall it came from: a point on it and the unit normal, fixed
    /// when the complex is made, and taken again for a patch whose outline a same-tag diagonal swap changed. A split
    /// point is projected onto it, so rounding does not compound from generation to generation as it does in the plane
    /// of the wall's own nodes.
    pub(crate) planes: Vec<Option<(V3, V3)>>,
    /// The subsegments, as [`Complex::subsegments`] finds them: kept across the splits, rebuilt after in-plane flips.
    pub(crate) segs: FastSet<[u32; 2]>,
    /// The walls (sorted node ids): `store.tris` as a set, kept across the splits.
    pub(crate) walls: FastSet<[u32; 3]>,
}

pub(crate) type V3 = [f64; 3];

fn xyz(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The circumcentre of triangle `a, b, c` in its plane and its squared radius; `None` when it is degenerate.
pub(crate) fn circumcircle([a, b, c]: [V3; 3]) -> Option<(V3, f64)> {
    let (u, v) = (sub(b, a), sub(c, a));
    let w = cross(u, v);
    let w2 = dot(w, w);
    if w2 == 0. {
        return None;
    }
    let (vw, wu) = (cross(v, w), cross(w, u));
    let to = [0, 1, 2].map(|d| (dot(u, u) * vw[d] + dot(v, v) * wu[d]) / (2. * w2));
    Some(([0, 1, 2].map(|d| a[d] + to[d]), dot(to, to)))
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

fn key2(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

fn key3(mut t: [u32; 3]) -> [u32; 3] {
    t.sort_unstable();
    t
}

fn to_u32(t: [usize; 3]) -> [u32; 3] {
    t.map(|i| i as u32)
}

fn to_usize(t: [u32; 3]) -> [usize; 3] {
    t.map(|i| i as usize)
}

impl Complex {
    /// The store and patches of `r`, with the shell unit of each acute vertex of its subsegments.
    pub(crate) fn new(r: &Recovered) -> Self {
        let mut c = Complex {
            store: r.store.clone(),
            patches: r.patches.clone(),
            shells: BTreeMap::new(),
            planes: Vec::new(),
            segs: FastSet::default(),
            walls: r.store.tris.iter().map(|&t| key3(t)).collect(),
        };
        c.segs = c.subsegments();
        c.planes = (0..c.patches.len()).map(|i| c.input_plane(i)).collect();
        c.shells = c.acute_vertices();
        c
    }

    /// The plane of patch `i` as it stands: through its triangle of the largest area (the best conditioned), `None` for
    /// a patch with no triangle of area.
    pub(crate) fn input_plane(&self, i: usize) -> Option<(V3, V3)> {
        self.patches[i]
            .triangles
            .iter()
            .map(|&t| {
                let [a, b, c] = t.map(|v| self.pt(v as u32));
                (a, cross(sub(b, a), sub(c, a)))
            })
            .map(|(a, n)| (a, n, norm(n)))
            .filter(|&(_, _, len)| len > 0.)
            .max_by(|x, y| x.2.total_cmp(&y.2))
            .map(|(a, n, len)| (a, n.map(|x| x / len)))
    }

    /// `c` moved along the normal onto the input plane of patch `patch`; `c` itself without one.
    fn onto_input_plane(&self, patch: Option<usize>, c: V3) -> V3 {
        match patch.and_then(|i| self.planes[i]) {
            Some((a, n)) => {
                let off = dot(sub(c, a), n);
                [0, 1, 2].map(|d| c[d] - off * n[d])
            }
            None => c,
        }
    }

    fn pt(&self, v: u32) -> V3 {
        xyz(&self.store.tri.points[v as usize])
    }

    /// The edges used by exactly one triangle of `patch`, sorted node pairs.
    fn outline(patch: &RecoveredPatch) -> BTreeSet<[u32; 2]> {
        let mut uses: BTreeMap<[u32; 2], usize> = BTreeMap::new();
        for t in &patch.triangles {
            let t = to_u32(*t);
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *uses.entry(key2(a, b)).or_default() += 1;
            }
        }
        uses.into_iter()
            .filter(|&(_, n)| n == 1)
            .map(|(e, _)| e)
            .collect()
    }

    /// The subsegments: edges used by exactly one triangle of their patch, sorted node pairs.
    pub(crate) fn subsegments(&self) -> FastSet<[u32; 2]> {
        self.patches.iter().flat_map(Self::outline).collect()
    }

    /// Bring the kept sets up to date after in-plane flips and wall swaps changed the patches (`before` being the
    /// patches as they stood): the walls and subsegments are rebuilt, and the plane of a patch whose outline moved (a
    /// same-tag diagonal swap puts a new diagonal into two patches) is taken again.
    pub(crate) fn rebuilt_after_flips(&mut self, before: &[RecoveredPatch]) {
        self.walls = self.store.tris.iter().map(|&t| key3(t)).collect();
        self.segs = self.subsegments();
        for (i, old) in before.iter().enumerate() {
            if Self::outline(old) != Self::outline(&self.patches[i]) {
                self.planes[i] = self.input_plane(i);
            }
        }
    }

    /// The patches with a triangle on the edge `s`, with that triangle.
    fn incident(&self, s: [u32; 2]) -> Vec<(usize, [u32; 3])> {
        let mut out = Vec::new();
        for (i, p) in self.patches.iter().enumerate() {
            for t in &p.triangles {
                let t = to_u32(*t);
                if t.contains(&s[0]) && t.contains(&s[1]) {
                    out.push((i, t));
                }
            }
        }
        out
    }

    /// [`Self::incident`] of every edge at once, each list in `incident`'s order (the patches', then the triangles'):
    /// for a caller that reads many edges of one state, where a scan of every triangle per edge is quadratic. Read it
    /// by key only: its own order is the hasher's.
    fn by_edge(&self) -> HashMap<[u32; 2], Vec<(usize, [u32; 3])>> {
        let mut index: HashMap<[u32; 2], Vec<(usize, [u32; 3])>> = HashMap::new();
        for (i, p) in self.patches.iter().enumerate() {
            for t in &p.triangles {
                let t = to_u32(*t);
                for k in 0..3 {
                    index
                        .entry(key2(t[k], t[(k + 1) % 3]))
                        .or_default()
                        .push((i, t));
                }
            }
        }
        index
    }

    fn normal(&self, t: [u32; 3]) -> V3 {
        let [a, b, c] = t.map(|v| self.pt(v));
        cross(sub(b, a), sub(c, a))
    }

    /// Spec E4-08 step 4: the acute vertices, each with the length of its shortest subsegment. A *feature* subsegment has
    /// two faces of different tags, or whose outward normals differ by more than `FEATURE_ANGLE`; an acute vertex is a node
    /// where two feature subsegments leave at an angle below 90 degrees (`dot > PLANAR_SNAP * max(|u|, |w|)`).
    fn acute_vertices(&self) -> BTreeMap<u32, f64> {
        let mut segs: Vec<[u32; 2]> = self.subsegments().into_iter().collect();
        segs.sort_unstable();
        let mut shortest: BTreeMap<u32, f64> = BTreeMap::new();
        let mut leaving: BTreeMap<u32, Vec<V3>> = BTreeMap::new();
        let by_edge = self.by_edge();
        for s in segs {
            let [pa, pb] = s.map(|v| self.pt(v));
            let len = norm(sub(pb, pa));
            for v in s {
                let e = shortest.entry(v).or_insert(len);
                *e = e.min(len);
            }
            let inc = by_edge.get(&s).map_or(&[][..], Vec::as_slice);
            let feature =
                inc.len() != 2 || self.patches[inc[0].0].tag != self.patches[inc[1].0].tag || {
                    let (n1, n2) = (self.normal(inc[0].1), self.normal(inc[1].1));
                    let cos = dot(n1, n2) / (norm(n1) * norm(n2));
                    cos.clamp(-1., 1.).acos() > FEATURE_ANGLE.radians()
                };
            if feature {
                leaving.entry(s[0]).or_default().push(sub(pb, pa));
                leaving.entry(s[1]).or_default().push(sub(pa, pb));
            }
        }
        let snap = PLANAR_SNAP.length().value();
        leaving
            .into_iter()
            .filter(|(_, vs)| {
                vs.iter().enumerate().any(|(i, &u)| {
                    vs[i + 1..]
                        .iter()
                        .any(|&w| dot(u, w) > snap * norm(u).max(norm(w)))
                })
            })
            .map(|(v, _)| (v, shortest[&v]))
            .collect()
    }

    /// The new point of subsegment `[a, b]`: its midpoint, or, when exactly one end `v` is acute, the point at
    /// `2^k * u(v)` from `v` with `k` making that nearest half the length in ratio.
    fn subsegment_point(&self, [a, b]: [u32; 2]) -> Point3 {
        let (pa, pb) = (self.pt(a), self.pt(b));
        let len = norm(sub(pb, pa));
        let (from, to, dist) = match (self.shells.get(&a), self.shells.get(&b)) {
            (Some(&u), None) => (pa, pb, u * ((len / (2. * u)).log2().round()).exp2()),
            (None, Some(&u)) => (pb, pa, u * ((len / (2. * u)).log2().round()).exp2()),
            _ => (pa, pb, len / 2.),
        };
        let at = [0, 1, 2].map(|d| from[d] + (to[d] - from[d]) * (dist / len));
        Point3 {
            x: Length::new(at[0]),
            y: Length::new(at[1]),
            z: Length::new(at[2]),
        }
    }

    /// Split the subsegment `s` (sorted node ids): the point goes on it (spec step 4), every wall on it is cut in two.
    /// `Refused::Coincident` when the point is within `COINCIDENT` of an end, `Failed` when `s` is no subsegment or the
    /// store cannot take the point; the store is unchanged then.
    pub(crate) fn split_subsegment(&mut self, s: [u32; 2]) -> Result<Steiner, Refused> {
        let inc = self.incident(s);
        if inc.is_empty() || !self.segs.contains(&s) {
            return Err(Refused::Failed);
        }
        let at = self.subsegment_point(s);
        if s.iter()
            .any(|&v| within_coincident(&at, &self.store.tri.points[v as usize]))
        {
            return Err(Refused::Coincident);
        }
        let tag = inc
            .iter()
            .map(|&(i, _)| self.patches[i].tag.as_str())
            .min()
            .expect("a subsegment has a patch")
            .to_string();
        let open: Vec<[u32; 3]> = self
            .store
            .tris
            .iter()
            .copied()
            .filter(|t| t.contains(&s[0]) && t.contains(&s[1]))
            .collect();
        let seed = self.tet_with(|v| v.contains(&s[0]) && v.contains(&s[1]))?;
        let x = self.insert(at, seed, &open)?;
        // The two halves of `s` are the subsegments now; no other split moves an outline.
        self.segs.remove(&s);
        self.segs.insert(key2(s[0], x));
        self.segs.insert(key2(s[1], x));
        Ok(Steiner { at, tag })
    }

    /// A finite tet whose vertices satisfy `has`.
    fn tet_with(&self, has: impl Fn(&[u32; 4]) -> bool) -> Result<TetId, Refused> {
        self.store
            .tri
            .tets
            .iter()
            .position(|t| !t.is_ghost() && has(&t.v))
            .map(|t| t as TetId)
            .ok_or(Refused::Failed)
    }

    /// The on-wall insertion of `at` over the walls `open`, then the patches follow the walls. A wall of an open wall's
    /// patch that `at` is on or past (it lies in that wall's plane, inside its circle) opens too and the insertion is
    /// retried: the patch is re-triangulated in its plane as Bowyer-Watson does in two dimensions. Any other wall that
    /// blocks is `Blocked`.
    fn insert(&mut self, at: Point3, seed: TetId, open: &[[u32; 3]]) -> Result<u32, Refused> {
        let mut open: Vec<[u32; 3]> = open.to_vec();
        let (fan, owner) = loop {
            let owner: Vec<(usize, [u32; 3])> =
                open.iter()
                    .filter_map(|&w| {
                        let i = self.patches.iter().position(|p| {
                            p.triangles.iter().any(|&t| key3(to_u32(t)) == key3(w))
                        })?;
                        Some((i, key3(w)))
                    })
                    .collect();
            match self
                .store
                .insert_on_walls_with(at, seed, &open, &self.walls)
            {
                Ok(fan) => break (fan, owner),
                Err(Walled::Coincident(_)) => return Err(Refused::Coincident),
                Err(Walled::Refused(e)) => {
                    let more: Vec<[u32; 3]> =
                        e.subfacets
                            .iter()
                            .copied()
                            .filter(|f| !open.iter().any(|&w| key3(w) == *f))
                            .filter(|f| {
                                let own = self.patches.iter().position(|p| {
                                    p.triangles.iter().any(|&t| key3(to_u32(t)) == *f)
                                });
                                own.is_some_and(|i| owner.iter().any(|&(j, _)| i == j))
                            })
                            .filter_map(|f| self.store.tris.iter().copied().find(|&t| key3(t) == f))
                            .collect();
                    if more.is_empty() || e.subfacets.len() != more.len() {
                        return Err(Refused::Blocked(e));
                    }
                    open.extend(more);
                }
                Err(Walled::Inserted(_)) => return Err(Refused::Failed),
            }
        };
        // The kept wall set follows the store: the open walls leave it, the fan joins.
        for &w in &open {
            self.walls.remove(&key3(w));
        }
        self.walls
            .extend(fan.replaced.iter().map(|&(_, t)| key3(t)));
        // Each open wall leaves its patch; each new wall joins the patch of the open wall it replaced.
        for &(i, w) in &owner {
            self.patches[i].triangles.retain(|&t| key3(to_u32(t)) != w);
        }
        for (w, t) in &fan.replaced {
            if let Some(&(i, _)) = owner.iter().find(|(_, k)| k == w) {
                self.patches[i].triangles.push(to_usize(*t));
            }
        }
        Ok(fan.node)
    }

    /// The circumcentre of triangle `t` in its plane, `None` when it is degenerate.
    fn circumcentre(&self, t: [u32; 3]) -> Option<V3> {
        circumcircle(t.map(|v| self.pt(v))).map(|(centre, _)| centre)
    }

    /// The hypotenuse of the subfacet `f` when it is right at a corner by the exception's own angle test
    /// (`|dot(u, w)| <= PLANAR_SNAP * max(|u|, |w|)` for the two edges at the corner): the edge opposite the corner.
    fn hypotenuse(&self, f: [u32; 3]) -> Option<[u32; 2]> {
        let snap = PLANAR_SNAP.length().value();
        (0..3).find_map(|k| {
            let [o, a, b] = [f[k], f[(k + 1) % 3], f[(k + 2) % 3]];
            let (u, w) = (sub(self.pt(a), self.pt(o)), sub(self.pt(b), self.pt(o)));
            (dot(u, w).abs() <= snap * norm(u).max(norm(w))).then(|| key2(a, b))
        })
    }

    /// Split the subfacet `f` (sorted node ids) at its circumcentre `c` (spec step 5). `Refused::Subsegments` when `c` is
    /// strictly inside the diametral ball of subsegments: split those instead. `Elsewhere` when `c` is not in the
    /// subfacet's patch, or is on a subsegment. A `c` in the patch but not in `f` splits the patch triangle or edge that
    /// holds it. `Coincident` when `c` is within `COINCIDENT` of a node of the store. `c` is on the
    /// subfacet's plane to `f64` rounding: when `orient3d` does not say so but `c` is strictly inside `f`, the facet is
    /// split all the same (the flood decides by `insphere_sos`, so no exact placement is needed). `Blocked` when a wall of
    /// another patch is on or past the point.
    ///
    /// A subfacet that is right at a corner has its circumcentre on its hypotenuse, an edge of the patch that `f64`
    /// rounding puts on neither side of: the facet is split at the hypotenuse's midpoint as an edge split (see
    /// [`Complex::split_edge`]) when that edge is no subsegment. On a subsegment it goes the circumcentre's way
    /// (`Elsewhere`, and the caller splits the subsegment).
    pub(crate) fn split_subfacet(&mut self, f: [u32; 3]) -> Result<Steiner, Refused> {
        match self.hypotenuse(f) {
            Some(h) if !self.segs.contains(&h) => self.split_at(f, Some(h)),
            _ => self.split_at(f, None),
        }
    }

    /// Split the subfacet `f` (sorted node ids) at the midpoint of its edge `e`, an edge split: both walls on `e` are
    /// open by construction, the point is a node of both and of each of their patches, and the cavity is seeded with
    /// every tet around `e`, as the split of a subsegment is (step 4). `e` is no subsegment. The refusals are
    /// [`Complex::split_subfacet`]'s, with the midpoint for the circumcentre.
    pub(crate) fn split_edge(&mut self, f: [u32; 3], e: [u32; 2]) -> Result<Steiner, Refused> {
        if !(f.contains(&e[0]) && f.contains(&e[1])) || self.segs.contains(&e) {
            return Err(Refused::Failed);
        }
        self.split_at(f, Some(e))
    }

    /// The split of `f` at its circumcentre, or, with `edge`, at the midpoint of that edge of `f`.
    fn split_at(&mut self, f: [u32; 3], edge: Option<[u32; 2]>) -> Result<Steiner, Refused> {
        let walled = self
            .store
            .tris
            .iter()
            .copied()
            .find(|&t| key3(t) == f)
            .ok_or(Refused::Failed)?;
        let c = match edge {
            Some([a, b]) => {
                let (pa, pb) = (self.pt(a), self.pt(b));
                [0, 1, 2].map(|d| (pa[d] + pb[d]) / 2.)
            }
            None => self.circumcentre(f).ok_or(Refused::Failed)?,
        };
        let patch = self
            .patches
            .iter()
            .position(|p| p.triangles.iter().any(|&t| key3(to_u32(t)) == f));
        let c = self.onto_input_plane(patch, c);
        let at = Point3 {
            x: Length::new(c[0]),
            y: Length::new(c[1]),
            z: Length::new(c[2]),
        };
        if self
            .store
            .tri
            .points
            .iter()
            .any(|p| within_coincident(&at, p))
        {
            return Err(Refused::Coincident);
        }
        let mut hit: Vec<[u32; 2]> = self
            .segs
            .iter()
            .copied()
            .filter(|&s| {
                let [pa, pb] = s.map(|v| self.pt(v));
                dot(sub(c, pa), sub(c, pb)) < 0.
            })
            .collect();
        hit.sort_unstable();
        if !hit.is_empty() {
            return Err(Refused::Subsegments(hit));
        }
        let tag = self.patches[patch.ok_or(Refused::Failed)?].tag.clone();
        let subs = &self.segs;
        let open: Vec<[u32; 3]> = if let Some(e) = edge {
            self.store
                .tris
                .iter()
                .copied()
                .filter(|t| t.contains(&e[0]) && t.contains(&e[1]))
                .collect()
        } else {
            // The walk starts at a tet that holds `at`, found by a scan: the store is valid but not Delaunay (walls are never
            // flipped by a 3D flip), and a walk from the last insertion can cycle on such a store.
            let tri = &self.store.tri;
            let holds = |t: &crate::triangulation::Tet| {
                !t.is_ghost()
                    && (0..4).all(|i| {
                        let mut v = t.v.map(|j| tri.points[j as usize]);
                        v[i] = at;
                        orient3d(v[0], v[1], v[2], v[3]) != Orientation::Negative
                    })
            };
            if let Some(t) = tri.tets.iter().position(holds) {
                self.store.tri.last = t as TetId;
            }
            let (_, place) = (self.store.tri)
                .place_within(at, crate::DEFAULT_SEARCH_STEPS_PER_TET)
                .map_err(Refused::Circling)?;
            match place {
                Place::Edge(e) if f.contains(&e[0]) && f.contains(&e[1]) && !subs.contains(&e) => {
                    self.store
                        .tris
                        .iter()
                        .copied()
                        .filter(|t| t.contains(&e[0]) && t.contains(&e[1]))
                        .collect()
                }
                Place::Edge(e) if !subs.contains(&e) && self.in_patch(f, e) => self
                    .store
                    .tris
                    .iter()
                    .copied()
                    .filter(|t| t.contains(&e[0]) && t.contains(&e[1]))
                    .collect(),
                _ if self.strictly_inside(f, c) => vec![walled],
                _ => match self.holder(f, c) {
                    Some(g) => vec![g],
                    None => return Err(Refused::Elsewhere),
                },
            }
        };
        let seed = self.tet_with(|v| open.iter().any(|w| w.iter().all(|y| v.contains(y))))?;
        self.insert(at, seed, &open)?;
        Ok(Steiner { at, tag })
    }

    /// Whether every wall on the edge `e` is a triangle of the patch that holds `f`: `e` is inside the patch, not on its
    /// outline.
    fn in_patch(&self, f: [u32; 3], e: [u32; 2]) -> bool {
        let Some(patch) = self
            .patches
            .iter()
            .find(|p| p.triangles.iter().any(|&t| key3(to_u32(t)) == f))
        else {
            return false;
        };
        let on_e = |t: &[u32; 3]| t.contains(&e[0]) && t.contains(&e[1]);
        let mut walls = self.store.tris.iter().filter(|t| on_e(t)).peekable();
        walls.peek().is_some()
            && walls.all(|t| patch.triangles.iter().any(|&w| key3(to_u32(w)) == key3(*t)))
    }

    /// The triangle of the patch that holds `f` that strictly contains `c`, other than `f`.
    fn holder(&self, f: [u32; 3], c: V3) -> Option<[u32; 3]> {
        let patch = self
            .patches
            .iter()
            .find(|p| p.triangles.iter().any(|&t| key3(to_u32(t)) == f))?;
        patch
            .triangles
            .iter()
            .map(|&t| key3(to_u32(t)))
            .find(|&g| g != f && self.strictly_inside(g, c))
            .and_then(|g| self.store.tris.iter().copied().find(|&t| key3(t) == g))
    }

    /// Whether `c` is strictly inside triangle `f` (in `f64`, by its own plane).
    fn strictly_inside(&self, f: [u32; 3], c: V3) -> bool {
        let [a, b, d] = f.map(|v| self.pt(v));
        let n = cross(sub(b, a), sub(d, a));
        [(a, b), (b, d), (d, a)]
            .iter()
            .all(|&(p, q)| dot(cross(sub(q, p), sub(c, p)), n) > 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flip::facet;
    use rumi_core::tolerance::COINCIDENT;
    use rumi_mesh::SurfaceMesh;
    use rumi_predicates::{Orientation, insphere};
    use std::collections::HashSet;

    /// Given a recovered box; when its patches' triangles are indexed by edge; then every edge of every triangle has
    /// exactly what `incident`'s scan finds for it, in the same order, and an edge of no triangle has nothing.
    /// oracle: metamorphic the index against the scan it stands in for, on a 30 x 20 x 10 mm box of 12 triangles
    #[test]
    fn the_edge_index_reads_what_the_scan_reads() {
        let (x, y, z) = (30., 20., 10.);
        let nodes = [
            [0., 0., 0.],
            [x, 0., 0.],
            [x, y, 0.],
            [0., y, 0.],
            [0., 0., z],
            [x, 0., z],
            [x, y, z],
            [0., y, z],
        ];
        let s = solid(
            &nodes,
            &[
                ("a", &[0, 1, 2, 3]),
                ("b", &[4, 5, 6, 7]),
                ("c", &[0, 1, 5, 4]),
                ("d", &[1, 2, 6, 5]),
                ("e", &[2, 3, 7, 6]),
                ("f", &[3, 0, 4, 7]),
            ],
        );
        let c = Complex::new(&crate::recover(&s, &[]).expect("recovers"));
        let index = c.by_edge();
        assert_eq!(index.len(), 18, "a closed surface of 12 triangles");
        for a in 0..8 {
            for b in a + 1..8 {
                let read = index.get(&[a, b]).cloned().unwrap_or_default();
                assert_eq!(read, c.incident([a, b]), "edge {a}-{b}");
            }
        }
    }

    // oracle: closed-form: the circumcircle of a right triangle is centred on its hypotenuse's midpoint, radius half it
    #[test]
    fn the_circumcircle_of_a_right_triangle_is_its_hypotenuses() {
        let (centre, r2) =
            circumcircle([[0., 0., 1.], [4., 0., 1.], [0., 3., 1.]]).expect("not degenerate");
        assert_eq!(centre, [2., 1.5, 1.]);
        assert_eq!(r2, 6.25);
        assert!(circumcircle([[0., 0., 0.], [1., 1., 1.], [2., 2., 2.]]).is_none());
    }

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn xyz(q: Point3) -> [f64; 3] {
        [q.x.value(), q.y.value(), q.z.value()]
    }

    /// A convex solid: `faces` are tagged convex polygons (cyclic node lists), fanned into triangles and wound outward
    /// about the centroid of the nodes.
    fn solid(nodes: &[[f64; 3]], faces: &[(&str, &[usize])]) -> SurfaceMesh {
        let n = nodes.len() as f64;
        let mid = [0, 1, 2].map(|d| nodes.iter().map(|q| q[d]).sum::<f64>() / n);
        let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
        for (tag, poly) in faces {
            for k in 1..poly.len() - 1 {
                let t = [poly[0], poly[k], poly[k + 1]];
                let [a, b, c] = t.map(|i| nodes[i]);
                let u = [0, 1, 2].map(|d| b[d] - a[d]);
                let v = [0, 1, 2].map(|d| c[d] - a[d]);
                let w = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let out: f64 = (0..3).map(|d| w[d] * (a[d] - mid[d])).sum();
                let t = if out > 0. { t } else { [t[0], t[2], t[1]] };
                boundary.entry(tag.to_string()).or_default().push(t);
            }
        }
        SurfaceMesh {
            nodes: nodes.iter().map(|q| pt(q[0], q[1], q[2])).collect(),
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    /// The bar: a 10 x 10 x 100 mm box, each of its six faces one quad (two triangles).
    fn bar() -> SurfaceMesh {
        let mut nodes = Vec::new();
        for z in [0., 100.] {
            for (x, y) in [(0., 0.), (10., 0.), (0., 10.), (10., 10.)] {
                nodes.push([x, y, z]);
            }
        }
        solid(
            &nodes,
            &[
                ("z0", &[0, 1, 3, 2]),
                ("z1", &[4, 5, 7, 6]),
                ("x0", &[0, 2, 6, 4]),
                ("y0", &[0, 1, 5, 4]),
                ("x1", &[1, 3, 7, 5]),
                ("y1", &[2, 3, 7, 6]),
            ],
        )
    }

    /// A right isoceles prism: legs 100 mm, 10 mm deep; 45 degrees at nodes 1, 2, 4 and 5.
    fn prism() -> SurfaceMesh {
        let nodes = [
            [0., 0., 0.],
            [100., 0., 0.],
            [0., 100., 0.],
            [0., 0., 10.],
            [100., 0., 10.],
            [0., 100., 10.],
        ];
        solid(
            &nodes,
            &[
                ("end0", &[0, 2, 1]),
                ("end1", &[3, 4, 5]),
                ("bottom", &[0, 1, 4, 3]),
                ("left", &[0, 2, 5, 3]),
                ("hyp", &[1, 2, 5, 4]),
            ],
        )
    }

    fn complex(s: &SurfaceMesh) -> Complex {
        let r = crate::recover(s, &[]).expect("the solid recovers");
        assert!(r.steiner.is_empty(), "the fixture needs no Steiner point");
        Complex::new(&r)
    }

    // oracle: closed-form the z1 face of the bar is the plane z = 100 and its two walls share the diagonal from (0, 0, 100)
    // to (10, 10, 100), whose midpoint is (5, 5, 100). A node of the store is there (the hex prisms reach such a state
    // at a midpoint, #1967), not a node of the wall: the edge split is refused as `Coincident`, inserting nothing
    #[test]
    fn a_split_at_a_node_that_is_not_the_walls_is_refused() {
        let mut c = complex(&bar());
        let f = *c
            .store
            .tris
            .iter()
            .find(|t| t.iter().all(|&v| c.pt(v)[2] == 100.))
            .expect("a wall of z1");
        let e = [[f[0], f[1]], [f[0], f[2]], [f[1], f[2]]]
            .into_iter()
            .find(|e| !c.subsegments().contains(e))
            .expect("the diagonal");
        let [a, b] = e.map(|v| c.pt(v));
        let m = [0, 1, 2].map(|d| (a[d] + b[d]) / 2.);
        c.store.tri.points.push(pt(m[0], m[1], m[2]));
        let nodes = c.store.tri.points.len();
        let r = c.split_edge(f, e);
        assert!(matches!(r, Err(Refused::Coincident)), "{r:?}");
        assert_eq!(c.store.tri.points.len(), nodes);
    }

    // oracle: closed-form the z1 face of the bar is the plane z = 100; a split point is on it to rounding even when a node
    // of the wall is 1e-10 mm off it (plane drift, CR #1964), because the point is projected onto the input wall's plane
    // and not taken from the drifted nodes
    #[test]
    fn a_split_point_is_on_the_input_plane_when_the_wall_has_drifted() {
        let mut c = complex(&bar());
        // Node 4 is a corner of z1: move it 1e-10 mm off the plane, as a generation of rounding would a Steiner node.
        let p = c.store.tri.points[4];
        c.store.tri.points[4] = Point3 {
            z: Length::new(p.z.value() + 1e-10),
            ..p
        };
        let walls: Vec<[u32; 3]> = c
            .patches
            .iter()
            .find(|p| p.tag == "z1")
            .expect("the z1 patch")
            .triangles
            .iter()
            .map(|&t| key3(to_u32(t)))
            .collect();
        // One of the two walls has the drifted corner on its hypotenuse, whose midpoint is the split point.
        for f in walls {
            let at = c.clone().split_subfacet(f).expect("the split").at;
            // The plane is z = 100 and its normal (0, 0, 1) exactly, so the projection lands on it exactly.
            assert_eq!(at.z.value(), 100., "wall {f:?}");
        }
    }

    // oracle: property: a split of a subfacet of patch `i` lands on that patch's input plane `planes[i]` (to rounding) and
    // carries that patch's tag, for every patch of the bar; a refused split (a long side) is skipped
    #[test]
    fn a_subfacet_split_lands_on_its_patchs_plane_and_takes_its_tag() {
        let c = complex(&bar());
        let mut split = 0;
        for (i, patch) in c.patches.iter().enumerate() {
            let (a, n) = c.planes[i].expect("a plane for a flat patch");
            for &t in &patch.triangles {
                let Ok(s) = c.clone().split_subfacet(key3(to_u32(t))) else {
                    continue;
                };
                let at = [s.at.x.value(), s.at.y.value(), s.at.z.value()];
                let off = dot(sub(at, a), n);
                assert!(
                    off.abs() <= COINCIDENT.length().value(),
                    "{} off {off}",
                    patch.tag
                );
                assert_eq!(s.tag, patch.tag);
                split += 1;
            }
        }
        assert!(split >= 2, "{split} splits");
    }

    fn area(c: &Complex, t: [usize; 3]) -> f64 {
        let [a, b, d] = t.map(|i| xyz(c.store.tri.points[i]));
        let u = [0, 1, 2].map(|k| b[k] - a[k]);
        let v = [0, 1, 2].map(|k| d[k] - a[k]);
        let w = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        0.5 * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt()
    }

    fn sorted(t: [usize; 3]) -> [u32; 3] {
        let mut k = t.map(|i| i as u32);
        k.sort_unstable();
        k
    }

    /// Every wall is a face of the store, the walls are exactly the patches' triangles, the store is closed, and no face
    /// is non-Delaunay that was not before the split.
    fn check(c: &Complex, before: &HashSet<[u32; 3]>) {
        let tri = &c.store.tri;
        assert!(tri.is_closed());
        let walls: HashSet<[u32; 3]> = c.store.tris.iter().map(|&t| key3(t)).collect();
        let patch_tris: HashSet<[u32; 3]> = c
            .patches
            .iter()
            .flat_map(|p| p.triangles.iter().map(|&t| sorted(t)))
            .collect();
        assert_eq!(walls, patch_tris);
        let faces: HashSet<[u32; 3]> = tri
            .tets
            .iter()
            .flat_map(|t| (0..4).map(move |i| facet(t.v, i)))
            .collect();
        assert!(walls.iter().all(|w| faces.contains(w)), "a wall is no face");
        let after = bad_faces(c);
        assert!(
            after.is_subset(before),
            "new non-Delaunay faces {after:?} vs {before:?}"
        );
    }

    /// The faces between two finite tets, no wall, whose other tet's apex is strictly inside the circumsphere: what
    /// `recover` leaves (it is conforming, not constrained Delaunay; the restoring step of #1787 fixes it).
    fn bad_faces(c: &Complex) -> HashSet<[u32; 3]> {
        let tri = &c.store.tri;
        let walls: HashSet<[u32; 3]> = c.store.tris.iter().map(|&t| key3(t)).collect();
        let mut bad = HashSet::new();
        for t in tri.tets.iter().filter(|t| !t.is_ghost()) {
            for i in 0..4 {
                let n = tri.tets[t.adj[i] as usize];
                if n.is_ghost() || walls.contains(&facet(t.v, i)) {
                    continue;
                }
                let e = *n.v.iter().find(|v| !t.v.contains(v)).expect("an apex");
                let [a, b, d, f] = t.v.map(|v| tri.points[v as usize]);
                if insphere(a, b, d, f, tri.points[e as usize]) == Orientation::Positive {
                    bad.insert(facet(t.v, i));
                }
            }
        }
        bad
    }

    // oracle: closed-form: the end face z0 of the bar is 10 x 10 mm, two right triangles whose circumcentres are the midpoint
    // (5, 5, 0) of their common hypotenuse; its distance to each outline subsegment equals the ball's radius, so none is
    // encroached strictly. The patch keeps 100 mm2, as four triangles.
    #[test]
    fn a_subfacet_split_at_its_circumcentre_keeps_the_patch_and_its_area() {
        let mut c = complex(&bar());
        let before = bad_faces(&c);
        let others: usize = c
            .patches
            .iter()
            .filter(|p| p.tag != "z0")
            .map(|p| p.triangles.len())
            .sum();
        let f = sorted(
            c.patches
                .iter()
                .find(|p| p.tag == "z0")
                .expect("the end patch")
                .triangles[0],
        );
        let s = c.split_subfacet(f).expect("the circumcentre splits it");
        assert_eq!(s.tag, "z0");
        assert!(within_coincident(&s.at, &pt(5., 5., 0.)));
        let z0: Vec<[usize; 3]> = c
            .patches
            .iter()
            .filter(|p| p.tag == "z0")
            .flat_map(|p| p.triangles.clone())
            .collect();
        assert_eq!(z0.len(), 4);
        let sum: f64 = z0.iter().map(|&t| area(&c, t)).sum();
        let tol = COINCIDENT.length().value();
        assert!((sum - 100.).abs() <= tol * tol, "area {sum}");
        let after: usize = c
            .patches
            .iter()
            .filter(|p| p.tag != "z0")
            .map(|p| p.triangles.len())
            .sum();
        assert_eq!(after, others);
        check(&c, &before);
    }

    // oracle: closed-form: a 10 x 100 mm side triangle of the bar has its circumcentre at the midpoint (5, 50) of its
    // hypotenuse, 5 mm from the 100 mm edge it leans on, whose diametral ball has radius 50: the subfacet is refused naming
    // subsegments, and splitting them and retrying ends in a split that keeps the 1000 mm2 of the patch and the tag.
    #[test]
    fn a_long_side_triangle_is_refused_until_its_subsegments_are_split() {
        let mut c = complex(&bar());
        let before = bad_faces(&c);
        let refused = c.split_subfacet(sorted(
            c.patches
                .iter()
                .find(|p| p.tag == "y0")
                .expect("a side patch")
                .triangles[0],
        ));
        let Err(Refused::Subsegments(hit)) = refused else {
            panic!("expected subsegments, got {refused:?}");
        };
        assert!(!hit.is_empty());
        let mut split = false;
        for _ in 0..60 {
            let f = sorted(
                c.patches
                    .iter()
                    .find(|p| p.tag == "y0")
                    .expect("patch")
                    .triangles[0],
            );
            let r = c.split_subfacet(f);
            match r {
                Ok(s) => {
                    assert_eq!(s.tag, "y0");
                    split = true;
                    break;
                }
                Err(Refused::Subsegments(hit)) => {
                    for s in hit {
                        c.split_subsegment(s).expect("a subsegment split");
                        check(&c, &before);
                    }
                }
                Err(e) => panic!("{e:?}"),
            }
        }
        assert!(split, "no subfacet split in 60 rounds");
        let sum: f64 = c
            .patches
            .iter()
            .filter(|p| p.tag == "y0")
            .flat_map(|p| p.triangles.clone())
            .map(|t| area(&c, t))
            .sum();
        let tol = COINCIDENT.length().value();
        assert!((sum - 1000.).abs() <= tol * tol, "area {sum}");
        check(&c, &before);
    }

    // oracle: closed-form: node 1 of the prism is a 45 degree vertex whose shortest subsegment is the 10 mm depth, so u = 10;
    // subsegment 0-1 is 100 mm, half is 50 and 2^2 * 10 = 40 is the nearest power-of-two multiple in ratio (80 / 50 > 50 / 40);
    // node 0 is a right angle, so the shell is about node 1 alone and the point is at x = 100 - 40.
    #[test]
    fn a_subsegment_split_near_a_45_degree_vertex_lands_on_a_shell() {
        let mut c = complex(&prism());
        let before = bad_faces(&c);
        let s = c.split_subsegment([0, 1]).expect("the shell point");
        assert!(within_coincident(&s.at, &pt(60., 0., 0.)));
        check(&c, &before);
    }

    // oracle: spec E4-08 step 4 and the Steiner tag rule: the subsegment 0-1 is the edge of the "bottom" and "end0" patches;
    // the point is a node of both and is reported under the smaller tag.
    #[test]
    fn a_subsegment_split_is_a_node_of_both_patches_under_the_smaller_tag() {
        let mut c = complex(&prism());
        let nodes = c.store.tri.points.len();
        let s = c.split_subsegment([0, 1]).expect("the shell point");
        assert_eq!(s.tag, "bottom");
        for tag in ["bottom", "end0"] {
            let p = c.patches.iter().find(|p| p.tag == tag).expect("a patch");
            assert!(p.triangles.iter().any(|t| t.contains(&nodes)), "{tag}");
        }
        let other = c.patches.iter().find(|p| p.tag == "hyp").expect("a patch");
        assert!(other.triangles.iter().all(|t| !t.contains(&nodes)));
    }

    // oracle: closed-form: nodes 1 and 2 of the prism are both 45 degree vertices, so the hypotenuse takes the midpoint.
    #[test]
    fn a_subsegment_between_two_acute_vertices_is_split_at_its_midpoint() {
        let mut c = complex(&prism());
        let before = bad_faces(&c);
        let s = c.split_subsegment([1, 2]).expect("the midpoint");
        assert!(within_coincident(&s.at, &pt(50., 50., 0.)));
        check(&c, &before);
    }

    /// A 12.5 x 10 mm rectangle turned about z by (0.6, 0.8), 30 mm high: its coordinates are not dyadic, so a
    /// circumcentre computed in `f64` is not on the midpoint of its hypotenuse. Each side face is three rows of
    /// rectangles (a node on every vertical edge at z = 10 and 20), each cut from its lower left corner.
    fn turned_prism() -> SurfaceMesh {
        let (u, v) = ([0.6, 0.8], [-0.8, 0.6]);
        let p0 = [1.1, 2.3];
        let quad = [
            p0,
            [p0[0] + 12.5 * u[0], p0[1] + 12.5 * u[1]],
            [
                p0[0] + 12.5 * u[0] + 10. * v[0],
                p0[1] + 12.5 * u[1] + 10. * v[1],
            ],
            [p0[0] + 10. * v[0], p0[1] + 10. * v[1]],
        ];
        // Nodes: the ring at z = 0 is 0..4, then z = 10, 20 and 30.
        let mut nodes: Vec<[f64; 3]> = Vec::new();
        for z in [0., 10., 20., 30.] {
            nodes.extend(quad.iter().map(|q| [q[0], q[1], z]));
        }
        let cells: Vec<[usize; 4]> = (0..4)
            .flat_map(|i| {
                let j = (i + 1) % 4;
                (0..3).map(move |r| [i + 4 * r, j + 4 * r, j + 4 * r + 4, i + 4 * r + 4])
            })
            .collect();
        let tags: Vec<String> = (0..4)
            .flat_map(|i| (0..3).map(move |_| format!("s{i}")))
            .collect();
        let mut faces: Vec<(&str, &[usize])> =
            vec![("bottom", &[0, 1, 2, 3]), ("top", &[12, 13, 14, 15])];
        faces.extend(tags.iter().zip(&cells).map(|(t, q)| (t.as_str(), &q[..])));
        solid(&nodes, &faces)
    }

    // oracle: closed-form: the middle row of side face s0 is the rectangle from node 4 to node 9 (z = 10 to 20, 12.5 mm
    // wide); its lower triangle (nodes 4, 5, 9) is right at node 5, so its hypotenuse is the cell's diagonal 4-9. Its legs
    // are the 12.5 mm interior edge and a 10 mm vertical subsegment whose ball (radius 5) is 6.25 mm from the diagonal's
    // midpoint, and the edges at z = 0 and 30 are 15 mm away, so nothing is encroached. The coordinates are not dyadic: the
    // circumcentre computed in f64 is near the midpoint, not on it. The split is an edge split at the midpoint of the
    // two nodes in f64: a node of both triangles on that diagonal, which become four.
    #[test]
    fn a_right_subfacet_splits_at_its_hypotenuses_midpoint_as_an_edge_split() {
        let mut c = complex(&turned_prism());
        let before = bad_faces(&c);
        let nodes = c.store.tri.points.len();
        let tris = |c: &Complex| -> Vec<[usize; 3]> {
            c.patches
                .iter()
                .filter(|p| p.tag == "s0")
                .flat_map(|p| p.triangles.clone())
                .collect()
        };
        let f = tris(&c)
            .into_iter()
            .map(sorted)
            .find(|&t| t == [4, 5, 9])
            .expect("the middle row's lower triangle");
        let rows = tris(&c).len();
        let mid = [0, 1, 2].map(|k| (c.pt(4)[k] + c.pt(9)[k]) / 2.);
        let s = c
            .split_subfacet(f)
            .expect("the hypotenuse's midpoint splits it");
        assert_eq!(s.tag, "s0");
        assert_eq!(xyz(s.at), mid, "the midpoint of the diagonal, exactly");
        let after = tris(&c);
        assert_eq!(after.len(), rows + 2);
        assert_eq!(after.iter().filter(|t| t.contains(&nodes)).count(), 4);
        check(&c, &before);
    }

    // oracle: closed-form: the twelve points (5, 0), (4, 3), (3, 4), (0, 5), ... are on the circle of radius 5 about the
    // origin, every coordinate exact in f64, so the circumcentre of any bottom triangle of three of them is exactly
    // (0, 0). Its chords are at most 3.2 mm, so the origin is outside every diametral ball (radius 1.6). The origin is
    // inside the bottom face but outside a triangle of three neighbouring points, in another triangle or on an edge of
    // one: the split lands there, in the patch, not `Elsewhere`.
    #[test]
    fn a_circumcentre_elsewhere_in_the_patch_splits_the_patch_there() {
        let ring = [
            (5., 0.),
            (4., 3.),
            (3., 4.),
            (0., 5.),
            (-3., 4.),
            (-4., 3.),
            (-5., 0.),
            (-4., -3.),
            (-3., -4.),
            (0., -5.),
            (3., -4.),
            (4., -3.),
        ];
        let mut nodes: Vec<[f64; 3]> = ring.iter().map(|&(x, y)| [x, y, 0.]).collect();
        nodes.extend(ring.iter().map(|&(x, y)| [x, y, 5.]));
        let cells: Vec<[usize; 4]> = (0..12)
            .map(|i| [i, (i + 1) % 12, (i + 1) % 12 + 12, i + 12])
            .collect();
        let tags: Vec<String> = (0..12).map(|i| format!("s{i}")).collect();
        let mut faces: Vec<(&str, &[usize])> = vec![
            ("bottom", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
            ("top", &[12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23]),
        ];
        faces.extend(tags.iter().zip(&cells).map(|(t, q)| (t.as_str(), &q[..])));
        let mut c = complex(&solid(&nodes, &faces));
        let before = bad_faces(&c);
        // A bottom triangle with the circumcentre outside it, the origin: not a corner, not on an edge of its own.
        let origin = [0., 0., 0.];
        let f = c
            .store
            .tris
            .iter()
            .copied()
            .map(key3)
            .find(|&t| {
                t.iter().all(|&v| c.pt(v)[2] == 0.)
                    && c.circumcentre(t) == Some(origin)
                    && !c.strictly_inside(t, origin)
                    && c.hypotenuse(t).is_none()
            })
            .expect("a bottom triangle whose circumcentre is outside it");
        let bottom = |c: &Complex| {
            c.patches
                .iter()
                .find(|p| p.tag == "bottom")
                .unwrap()
                .triangles
                .len()
        };
        let tris = bottom(&c);
        let s = c
            .split_subfacet(f)
            .expect("it splits where the circumcentre is");
        assert_eq!(s.tag, "bottom");
        assert_eq!(xyz(s.at), origin);
        assert!(bottom(&c) > tris);
        assert!(
            !c.store.tris.iter().any(|&t| key3(t) == f),
            "f is no wall now"
        );
        check(&c, &before);
    }
}
