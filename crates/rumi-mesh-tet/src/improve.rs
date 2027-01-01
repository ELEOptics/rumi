//! The improvement pass of the frozen volume mesher (spec E4-09, `improve`, plan #2470, #2476): an interior-only pass
//! over a `refine_frozen` mesh. Ported from plan #2319's spike (`agent_docs/plans/2319-frozen-boundary-spike/`, ours),
//! with every constant named in `rumi-core::tolerance` (#2341) and an undone insertion restoring its ring's tets under
//! their own ids (#2342).
//!
//! Written from the published description of the algorithms, papers only (ADR-0002): optimisation-based smoothing of
//! each free vertex, edge removal for rings of three to seven tets (a dynamic programme over the ring's polygon),
//! 2-3 flips, the merging of an interior node into a neighbor (`merge`), and the insertion of an interior point (on the
//! edge opposite a tet's largest dihedral, where the plane bisecting that dihedral meets it, or at a midpoint) with a
//! local smoothing of the new vertex. The objective is the
//! smallest dihedral angle of a tet. An operation is kept only when the worst tet it touches improves.
//!
//! Nothing here moves a boundary vertex or touches a boundary triangle: an operation acts on a face two tets share
//! (a boundary triangle has one tet), on an edge whose ring of tets is closed (an edge of a boundary triangle has an
//! open ring), or on a vertex no boundary triangle uses. Every orientation decision is `rumi_predicates::orient3d`.
//! The input's exception is ignored: its tets are improved like any other and the output's exception is empty (#2539).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f64::consts::PI;

use rumi_core::tolerance::{
    ACOS_ORDER_SLACK, BISECTOR_DEN_FLOOR, BISECTOR_DIR_FLOOR, IMPROVE_INSERT_BELOW,
    IMPROVE_MAX_RING_REMOVE, IMPROVE_MAX_RING_SPLIT, IMPROVE_MAX_ROUNDS, IMPROVE_MIN_GAIN,
    IMPROVE_PATIENCE, IMPROVE_ROUND_GAIN, IMPROVE_SMOOTH_BELOW, IMPROVE_STALL_GAIN,
    IMPROVE_TOPO_BELOW, SMOOTH_ITERATIONS, SMOOTH_PULLS, SMOOTH_STEPS, SPLIT_WINDOW,
};
use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

use crate::refine::Refined;
use crate::{TetError, within_coincident};

mod merge;

type V3 = [f64; 3];

#[cfg(test)]
thread_local! {
    /// Test only: the tets whose dihedrals were read (`min_dihedral` and `min_dihedral_over` calls).
    static DIHEDRALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Test only: the `acos` calls of the dihedrals read.
    static ACOS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Test only: `smooth` keeps the stored star order and `star_q_in` reads every tet and every star in full, as
    /// before the early stop and the speed-ups.
    static FULL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Cosines closer than this can have their computed `acos` in the wrong order.
const ACOS_SLACK: f64 = ACOS_ORDER_SLACK.ratio().value();
/// A change smaller than this is no improvement (radians).
const EPS: f64 = IMPROVE_MIN_GAIN.radians();
/// Vertices whose star has a dihedral below this are smoothed (radians).
const SMOOTH_BELOW: f64 = IMPROVE_SMOOTH_BELOW.radians();
/// Tets below this get edge removals and flips (radians).
const TOPO_BELOW: f64 = IMPROVE_TOPO_BELOW.radians();
/// Tets below this get an insertion when nothing else helped (radians).
const INSERT_BELOW: f64 = IMPROVE_INSERT_BELOW.radians();
/// A round raised the worst tet if it gained more than this (radians).
const GAIN: f64 = IMPROVE_ROUND_GAIN.radians();
/// A round that grew the bad set ended the pass if it gained less than this (radians).
const STALL_GAIN: f64 = IMPROVE_STALL_GAIN.radians();

/// The operations the pass applied, by kind.
#[derive(Debug, Clone, Default)]
pub struct Ops {
    /// Vertices moved by smoothing (a vertex counts once per sweep).
    pub smooth: usize,
    /// 2-3 flips.
    pub flip23: usize,
    /// Edge removals by ring size `n`, at index `n - 3` (n = 3 is the 3-2 flip), for each ring that `plan_removal` takes.
    pub removal: [usize; IMPROVE_MAX_RING_REMOVE - 2],
    /// Interior nodes taken out by merging them into a neighbor.
    pub merged: usize,
    /// Interior points inserted.
    pub inserted: usize,
    /// Rounds run.
    pub rounds: usize,
    /// Whether an insertion was refused by the node cap.
    pub capped: bool,
}

/// What `improve` returns: the improved mesh (its exception is empty), and the operation counts.
#[derive(Debug, Clone)]
pub struct Improved {
    /// The result; the boundary and its nodes are the input's, `steiner` is empty.
    pub refined: Refined,
    /// What was applied.
    pub ops: Ops,
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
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
fn lerp(a: V3, b: V3, s: f64) -> V3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * s)
}
fn point(q: V3) -> Point3 {
    Point3 {
        x: Length::new(q[0]),
        y: Length::new(q[1]),
        z: Length::new(q[2]),
    }
}

/// The edges of a tet as corner index pairs; edge `e` is opposite edge `5 - e`.
const EDGES: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
/// Per `EDGES`, the other two corners of the tet. A table, not a search, so that the six cosines are computed in one go.
const OPPOSITE: [(usize, usize); 6] = [(2, 3), (1, 3), (1, 2), (0, 3), (0, 2), (0, 1)];

/// The dihedral (radians) whose supplement has the cosine `c`.
fn angle(c: f64) -> f64 {
    #[cfg(test)]
    ACOS.with(|n| n.set(n.get() + 1));
    PI - c.acos()
}

/// The cosines of the supplements of the tet `p`'s six dihedrals, per `EDGES`; `None` for a degenerate tet.
///
/// The faces are oriented by one convention for the whole tet, as `rumi-validate`'s `face_normal`: taken in the order
/// of `OPP`, the faces opposite 0 and 2 wind away from their corner on a positive tet and those opposite 1 and 3 toward
/// it, so those two are negated and all four normals point outward (on a negative tet all four point inward, and the
/// angles are the same). No face is oriented by its own side test: on a
/// nearly flat tet such a test is rounding noise and can turn all four normals one way, so that every dihedral reads
/// 180 degrees and the tet looks perfect (#3318).
fn cosines(p: [V3; 4]) -> Option<[f64; 6]> {
    let mut n = [[0.0; 3]; 4];
    for (k, n) in n.iter_mut().enumerate() {
        *n = normal(&p, k)?;
    }
    Some(cosines_of(&n))
}

/// The unit normal of the tet `p`'s face opposite corner `k`, by the convention of [`cosines`]; `None` if it has no area.
fn normal(p: &[V3; 4], k: usize) -> Option<V3> {
    const OPP: [[usize; 3]; 4] = [[1, 2, 3], [0, 2, 3], [0, 1, 3], [0, 1, 2]];
    let [a, b, c] = OPP[k];
    let mut v = cross(sub(p[b], p[a]), sub(p[c], p[a]));
    if k % 2 == 1 {
        v = [-v[0], -v[1], -v[2]];
    }
    let l = norm(v);
    (l > 0.0).then(|| [v[0] / l, v[1] / l, v[2] / l])
}

/// [`cosines`] from the four unit normals: the dihedral at edge (i, j) lies between the faces opposite the other two corners.
fn cosines_of(n: &[V3; 4]) -> [f64; 6] {
    OPPOSITE.map(|(k, l)| dot(n[k], n[l]).clamp(-1.0, 1.0))
}

/// The six dihedral angles (radians) of the positively oriented tet `p`, per `EDGES`; 0 for a degenerate tet.
fn dihedrals(p: [V3; 4]) -> [f64; 6] {
    cosines(p).map_or([0.0; 6], |c| c.map(angle))
}

/// The smallest dihedral of `p`: 0 for a degenerate tet.
fn min_dihedral(p: [V3; 4]) -> f64 {
    min_dihedral_over(p, f64::NEG_INFINITY)
}

/// [`min_dihedral`] when that is above `floor`; otherwise one of the tet's dihedrals at or under `floor`, which a caller
/// that keeps only a value above `floor` discards as it would the minimum. A degenerate tet is 0, as there.
fn min_dihedral_over(p: [V3; 4], floor: f64) -> f64 {
    #[cfg(test)]
    DIHEDRALS.with(|c| c.set(c.get() + 1));
    cosines(p).map_or(0.0, |c| min_angle(c, floor))
}

/// The smallest of the angles of the cosines `c`, bit for bit, or one at or under `floor`. `acos` decreases, so it is the
/// angle of the smallest cosine, except that a computed `acos` can rise between neighboring `f64`s: a cosine within
/// `ACOS_ORDER_SLACK` of the smallest is read too. A NaN is skipped, as `f64::min` skips it, and with no other it is PI.
fn min_angle(c: [f64; 6], floor: f64) -> f64 {
    let least = c.into_iter().fold(1.0, f64::min);
    let mut m = angle(least);
    if m <= floor {
        return m;
    }
    for c in c {
        if c > least && c <= least + ACOS_SLACK {
            m = m.min(angle(c));
        }
    }
    m
}

/// The 26 unit directions of the smooth search, the coordinate and diagonal ones, in the order of `x`, then `y`, then
/// `z` from -1 to 1. Built once; each is `d / |d|` as the search built it on every call before. They are the neighbors of a cell in
/// a cubic grid: no direction is more than 28 degrees from one of them, so a node can always move nearly the way that helps it.
fn search_dirs() -> &'static [V3; 26] {
    static DIRS: std::sync::OnceLock<[V3; 26]> = std::sync::OnceLock::new();
    DIRS.get_or_init(|| {
        let mut dirs = [[0.0; 3]; 26];
        let mut i = 0;
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if (x, y, z) != (0, 0, 0) {
                        let d = [x as f64, y as f64, z as f64];
                        let l = norm(d);
                        dirs[i] = [d[0] / l, d[1] / l, d[2] / l];
                        i += 1;
                    }
                }
            }
        }
        dirs
    })
}

fn sorted3(a: usize, b: usize, c: usize) -> [usize; 3] {
    let mut k = [a, b, c];
    k.sort_unstable();
    k
}

/// A candidate operation: replace the tets `old` by `new`.
struct Plan {
    old: Vec<usize>,
    new: Vec<[usize; 4]>,
    old_q: f64,
    new_q: f64,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Flip23,
    Removal(usize),
}

struct Mesh {
    p: Vec<V3>,
    pt: Vec<Point3>,
    t: Vec<[usize; 4]>,
    alive: Vec<bool>,
    /// Boundary nodes: never moved.
    locked_v: Vec<bool>,
    /// One past the last boundary node: only nodes from here on are taken out, so the boundary's keep their indices.
    first_free: usize,
    /// The input's nodes that no tet used: the pass leaves them alone, and the mesh it returns has them.
    unused: BTreeSet<usize>,
    star: Vec<Vec<usize>>,
    face: HashMap<[usize; 3], Vec<usize>>,
}

/// A tet of the star that [`Star`] reads: its corners, `v` in place `at`, and the normal of the face opposite `v`, which stays
/// where it is; `None` if that face has no area.
struct StarTet {
    p: [V3; 4],
    pt: [Point3; 4],
    at: usize,
    fixed: Option<V3>,
}

/// A node's star as the smooth search reads it, over and over with only the node moving (row mesher-speed): what does not move
/// is gathered once.
struct Star {
    tets: Vec<StarTet>,
    lost: Lost,
}

/// The largest cosine read so far whose angle was at or under a floor. The search's floor only rises, so an angle that lost
/// stays lost.
struct Lost(f64);

/// The smallest angle of the tets of one star read so far, and the smallest cosine among them.
///
/// Two cosines further apart than `ACOS_ORDER_SLACK` have their computed `acos` in order: that is what the constant says. So a
/// cosine that far under one that lost has lost too, and one that far over the star's smallest so far does not lower the
/// minimum: neither has its angle read. Between closer ones the computed angles decide, as before.
struct Least {
    angle: f64,
    cosine: f64,
}

impl Least {
    fn new() -> Least {
        Least {
            angle: PI,
            cosine: f64::INFINITY,
        }
    }

    /// Take in a tet by its [`cosines`]. `Some` if it puts the star at or under `floor`: a value there.
    fn add(&mut self, cosines: Option<[f64; 6]>, floor: f64, lost: &mut Lost) -> Option<f64> {
        let Some(cosines) = cosines else {
            // A degenerate tet reads 0, as in `min_dihedral_over`.
            self.angle = 0.0;
            return (0.0 <= floor).then_some(0.0);
        };
        let least = cosines.into_iter().fold(1.0, f64::min);
        if lost.0 > least + ACOS_SLACK {
            return Some(floor);
        }
        if least > self.cosine + ACOS_SLACK {
            return None;
        }
        self.cosine = self.cosine.min(least);
        self.angle = self.angle.min(min_angle(cosines, floor));
        if self.angle > floor {
            return None;
        }
        // If a cosine within the slack above `least` lost, not `least` itself, one that far under `least` has lost all the more.
        lost.0 = lost.0.max(least);
        Some(self.angle)
    }
}

impl Star {
    fn new(m: &Mesh, v: usize, ids: &[usize]) -> Star {
        let tets = ids
            .iter()
            .map(|&id| {
                let t = m.t[id];
                let p = t.map(|u| m.p[u]);
                let at = t
                    .iter()
                    .position(|&u| u == v)
                    .expect("a tet of `v`'s star has `v`");
                StarTet {
                    p,
                    pt: t.map(|u| m.pt[u]),
                    at,
                    fixed: normal(&p, at),
                }
            })
            .collect();
        Star {
            tets,
            lost: Lost(f64::NEG_INFINITY),
        }
    }

    /// [`Mesh::star_q_in`] with the node at `pos`: above `floor` the same value bit for bit, and otherwise a value at or under
    /// it. `floor` may not be under an earlier call's.
    fn q(&mut self, pos: V3, floor: f64) -> f64 {
        let pp = point(pos);
        let mut worst = Least::new();
        for t in &mut self.tets {
            t.p[t.at] = pos;
            t.pt[t.at] = pp;
            let [a, b, c, d] = t.pt;
            if orient3d(a, b, c, d) != Orientation::Positive {
                return f64::NEG_INFINITY;
            }
            if let Some(q) = worst.add(t.cosines(), floor, &mut self.lost) {
                return q;
            }
        }
        worst.angle
    }
}

impl StarTet {
    /// [`cosines`] of the tet as it is.
    fn cosines(&self) -> Option<[f64; 6]> {
        #[cfg(test)]
        DIHEDRALS.with(|c| c.set(c.get() + 1));
        let mut n = [self.fixed?; 4];
        for (k, n) in n.iter_mut().enumerate() {
            if k != self.at {
                *n = normal(&self.p, k)?;
            }
        }
        Some(cosines_of(&n))
    }
}

impl Mesh {
    /// The pass's structure over `src`: the boundary's nodes are locked.
    fn new(src: &VolumeMesh) -> Mesh {
        let n = src.nodes.len();
        let mut m = Mesh {
            p: src
                .nodes
                .iter()
                .map(|q| [q.x.value(), q.y.value(), q.z.value()])
                .collect(),
            pt: src.nodes.clone(),
            t: Vec::new(),
            alive: Vec::new(),
            locked_v: vec![false; n],
            first_free: 0,
            unused: BTreeSet::new(),
            star: vec![Vec::new(); n],
            face: HashMap::new(),
        };
        for tri in src.boundary.values().flatten() {
            for &v in tri {
                m.locked_v[v] = true;
                m.first_free = m.first_free.max(v + 1);
            }
        }
        for &t in &src.tets {
            m.add(t);
        }
        m.unused = (0..n).filter(|&v| m.star[v].is_empty()).collect();
        m
    }

    fn q(&self, t: [usize; 4]) -> f64 {
        min_dihedral(t.map(|v| self.p[v]))
    }

    fn positive(&self, t: [usize; 4]) -> bool {
        orient3d(self.pt[t[0]], self.pt[t[1]], self.pt[t[2]], self.pt[t[3]])
            == Orientation::Positive
    }

    fn add(&mut self, t: [usize; 4]) -> usize {
        let id = self.t.len();
        self.t.push(t);
        self.alive.push(false);
        self.revive(id);
        id
    }

    /// Bring the removed tet `id` back under its own id: `alive` set, `star` and `face` re-indexed.
    fn revive(&mut self, id: usize) {
        let t = self.t[id];
        self.alive[id] = true;
        for v in t {
            self.star[v].push(id);
        }
        for k in 0..4 {
            let f: Vec<usize> = (0..4).filter(|&j| j != k).map(|j| t[j]).collect();
            self.face
                .entry(sorted3(f[0], f[1], f[2]))
                .or_default()
                .push(id);
        }
    }

    fn remove(&mut self, id: usize) {
        let t = self.t[id];
        self.alive[id] = false;
        for v in t {
            self.star[v].retain(|&x| x != id);
        }
        for k in 0..4 {
            let f: Vec<usize> = (0..4).filter(|&j| j != k).map(|j| t[j]).collect();
            let key = sorted3(f[0], f[1], f[2]);
            if let Some(list) = self.face.get_mut(&key) {
                list.retain(|&x| x != id);
                if list.is_empty() {
                    self.face.remove(&key);
                }
            }
        }
    }

    /// The smallest dihedral over the star of `v`.
    fn star_q(&self, v: usize) -> f64 {
        self.star[v]
            .iter()
            .map(|&id| self.q(self.t[id]))
            .fold(PI, f64::min)
    }

    /// The smallest dihedral over the star of `v` with `v` at `pos`; `-inf` if any tet of the star is not positively
    /// oriented there (exact). Once the smallest so far is at or under `floor` the rest of the star is not read and that
    /// value is returned: a caller that keeps only a value above `floor` decides as it would on the whole star.
    #[cfg(test)]
    fn star_q_at(&self, v: usize, pos: V3, floor: f64) -> f64 {
        self.star_q_in(v, &self.star[v], pos, floor)
    }

    /// [`Self::star_q_at`] over the tets `ids` of `v`'s star, read in that order. A value above `floor` is the star's
    /// smallest dihedral whatever the order (`f64::min` is exact), and a value at or under it, or `-inf`, is one the
    /// caller discards whatever tet gave it, so the order changes only how much of the star is read. A tet is read
    /// only up to its first dihedral at or under `floor` ([`min_dihedral_over`]).
    ///
    /// The search reads a [`Star`] instead (row mesher-speed); this is what that is tested against.
    #[cfg(test)]
    fn star_q_in(&self, v: usize, ids: &[usize], pos: V3, floor: f64) -> f64 {
        let full = FULL.with(|f| f.get());
        let pp = point(pos);
        let mut m = PI;
        for &id in ids {
            let t = self.t[id];
            let tp = t.map(|u| if u == v { pp } else { self.pt[u] });
            if orient3d(tp[0], tp[1], tp[2], tp[3]) != Orientation::Positive {
                return f64::NEG_INFINITY;
            }
            let at = t.map(|u| if u == v { pos } else { self.p[u] });
            if full {
                m = m.min(min_dihedral(at));
                continue;
            }
            m = m.min(min_dihedral_over(at, floor));
            if m <= floor {
                return m;
            }
        }
        m
    }

    /// Optimise the position of the free vertex `v` for the worst dihedral of its star: a pattern search over the
    /// coordinate and diagonal directions and the neighbours' centroid, at shrinking steps, never to a position within
    /// `COINCIDENT` of a neighbour. Whether it moved.
    fn smooth(&mut self, v: usize) -> bool {
        if self.locked_v[v] || self.star[v].is_empty() {
            return false;
        }
        let mut link: BTreeSet<usize> = BTreeSet::new();
        for &id in &self.star[v] {
            link.extend(self.t[id].iter().copied().filter(|&u| u != v));
        }
        let scale = link
            .iter()
            .map(|&u| norm(sub(self.p[u], self.p[v])))
            .fold(f64::INFINITY, f64::min);
        let mut centroid = [0.0; 3];
        for &u in &link {
            for (c, x) in centroid.iter_mut().zip(self.p[u]) {
                *c += x / link.len() as f64;
            }
        }
        let dirs = search_dirs();
        // The star worst first, at `v`'s position on entry (ties by tet id): a candidate the search rejects is most often
        // rejected by the tet that is worst now, so it is read first (the stored order under the test switch `FULL`).
        #[cfg(test)]
        let full = FULL.with(|f| f.get());
        #[cfg(not(test))]
        let full = false;
        let mut ids = self.star[v].clone();
        if !full {
            let mut keyed: Vec<(f64, usize)> =
                ids.iter().map(|&id| (self.q(self.t[id]), id)).collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            ids = keyed.into_iter().map(|(_, id)| id).collect();
        }
        let mut star = Star::new(self, v, &ids);
        let mut read = |_m: &Mesh, pos: V3, floor: f64| {
            #[cfg(test)]
            if full {
                return _m.star_q_in(v, &ids, pos, floor);
            }
            star.q(pos, floor)
        };
        // The angles of a tet say nothing of its size, so a better position may be on another node (#3457).
        let apart = |m: &Mesh, c: V3| {
            let at = point(c);
            link.iter().all(|&u| !within_coincident(&at, &m.pt[u]))
        };
        let mut cur = read(self, self.p[v], f64::NEG_INFINITY);
        let mut moved = false;
        for _ in 0..SMOOTH_ITERATIONS {
            let at = self.p[v];
            let mut best = (cur, at);
            for step in SMOOTH_STEPS {
                for d in dirs {
                    let c = [0, 1, 2].map(|i| at[i] + d[i] * step * scale);
                    let q = read(self, c, best.0 + EPS);
                    if q > best.0 + EPS && apart(self, c) {
                        best = (q, c);
                    }
                }
            }
            for s in SMOOTH_PULLS {
                let c = lerp(at, centroid, s);
                let q = read(self, c, best.0 + EPS);
                if q > best.0 + EPS && apart(self, c) {
                    best = (q, c);
                }
            }
            if best.0 > cur + EPS {
                cur = best.0;
                self.p[v] = best.1;
                self.pt[v] = point(best.1);
                moved = true;
            } else {
                break;
            }
        }
        moved
    }

    fn smooth_sweep(&mut self) -> usize {
        let mut n = 0;
        for v in 0..self.p.len() {
            if !self.locked_v[v] && self.star_q(v) < SMOOTH_BELOW && self.smooth(v) {
                n += 1;
            }
        }
        n
    }

    /// The smallest dihedral over the live tets.
    fn worst(&self) -> f64 {
        (0..self.t.len())
            .filter(|&id| self.alive[id])
            .map(|id| self.q(self.t[id]))
            .fold(PI, f64::min)
    }

    /// The live tets that have both `a` and `b`.
    fn ring_tets(&self, a: usize, b: usize) -> Vec<usize> {
        self.star[a]
            .iter()
            .copied()
            .filter(|&id| self.t[id].contains(&b))
            .collect()
    }

    /// The ring of `a`-`b` as the vertices around it, ordered so that `orient3d(a, b, r[i], r[i + 1])` is positive for
    /// every `i` (cyclically); `None` when the ring is open (the edge is on the boundary) or it has more than `max`
    /// tets.
    fn ring(&self, a: usize, b: usize, max: usize) -> Option<(Vec<usize>, Vec<usize>)> {
        let ids = self.ring_tets(a, b);
        let n = ids.len();
        if n < 3 || n > max {
            return None;
        }
        let mut nbr: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &id in &ids {
            let o: Vec<usize> = self.t[id]
                .iter()
                .copied()
                .filter(|&v| v != a && v != b)
                .collect();
            nbr.entry(o[0]).or_default().push(o[1]);
            nbr.entry(o[1]).or_default().push(o[0]);
        }
        if nbr.len() != n || nbr.values().any(|v| v.len() != 2) {
            return None;
        }
        let start = *nbr.keys().min().expect("a ring vertex");
        let mut r = vec![start];
        let mut prev = usize::MAX;
        let mut cur = start;
        while r.len() < n {
            let next = *nbr[&cur].iter().find(|&&x| x != prev)?;
            if next == start {
                return None;
            }
            r.push(next);
            prev = cur;
            cur = next;
        }
        let pos = |i: usize| self.pt[r[i % n]];
        let fwd = orient3d(self.pt[a], self.pt[b], pos(0), pos(1));
        if fwd == Orientation::Zero {
            return None;
        }
        if fwd == Orientation::Negative {
            r.reverse();
        }
        let pos = |i: usize| self.pt[r[i % n]];
        if (0..n)
            .any(|i| orient3d(self.pt[a], self.pt[b], pos(i), pos(i + 1)) != Orientation::Positive)
        {
            return None;
        }
        Some((r, ids))
    }

    /// Remove the edge `a`-`b` (a ring of 3 to 7 tets) by the best triangulation of its ring polygon, if it beats the
    /// ring's worst tet.
    fn plan_removal(&self, a: usize, b: usize) -> Option<Plan> {
        let (r, ids) = self.ring(a, b, IMPROVE_MAX_RING_REMOVE)?;
        let n = r.len();
        let old_q = ids.iter().map(|&id| self.q(self.t[id])).fold(PI, f64::min);
        // The two tets a triangle (i, j, k), i < j < k, makes with the edge's ends, and the worse of their qualities.
        let tri = |i: usize, j: usize, k: usize| -> Option<([usize; 4], [usize; 4], f64)> {
            let (ri, rj, rk) = (r[i], r[j], r[k]);
            let ta = [a, ri, rj, rk];
            let tb = [b, rj, ri, rk];
            if !self.positive(ta) || !self.positive(tb) {
                return None;
            }
            Some((ta, tb, self.q(ta).min(self.q(tb))))
        };
        // best[i][j]: the best worst quality of a triangulation of the sub-polygon i..=j; choice[i][j] its apex.
        let mut best = vec![vec![f64::NEG_INFINITY; n]; n];
        let mut choice = vec![vec![usize::MAX; n]; n];
        for i in 0..n - 1 {
            best[i][i + 1] = f64::INFINITY;
        }
        for len in 2..n {
            for i in 0..n - len {
                let j = i + len;
                for k in i + 1..j {
                    let Some((_, _, q)) = tri(i, k, j) else {
                        continue;
                    };
                    let v = best[i][k].min(best[k][j]).min(q);
                    if v > best[i][j] {
                        best[i][j] = v;
                        choice[i][j] = k;
                    }
                }
            }
        }
        let new_q = best[0][n - 1];
        if new_q <= old_q + EPS || new_q.is_nan() || new_q == f64::INFINITY {
            return None;
        }
        let mut new = Vec::new();
        let mut stack = vec![(0, n - 1)];
        while let Some((i, j)) = stack.pop() {
            if j == i + 1 {
                continue;
            }
            let k = choice[i][j];
            let (ta, tb, _) = tri(i, k, j)?;
            new.push(ta);
            new.push(tb);
            stack.push((i, k));
            stack.push((k, j));
        }
        Some(Plan {
            old: ids,
            new,
            old_q,
            new_q,
            kind: Kind::Removal(n),
        })
    }

    /// The 2-3 flip of the face `f`, if two tets share it and the flip beats the pair's worst tet.
    fn plan_flip23(&self, f: [usize; 3]) -> Option<Plan> {
        let ids = self.face.get(&f)?;
        if ids.len() != 2 {
            return None;
        }
        let apex = |id: usize| self.t[id].iter().copied().find(|v| !f.contains(v));
        let (p, q) = (apex(ids[0])?, apex(ids[1])?);
        let [x, y, z] = f;
        let o = |a, b, c, d: usize| orient3d(self.pt[a], self.pt[b], self.pt[c], self.pt[d]);
        let os = [o(p, q, x, y), o(p, q, y, z), o(p, q, z, x)];
        let new = if os.iter().all(|&s| s == Orientation::Positive) {
            vec![[p, q, x, y], [p, q, y, z], [p, q, z, x]]
        } else if os.iter().all(|&s| s == Orientation::Negative) {
            vec![[q, p, x, y], [q, p, y, z], [q, p, z, x]]
        } else {
            return None;
        };
        let old_q = ids.iter().map(|&id| self.q(self.t[id])).fold(PI, f64::min);
        let new_q = new.iter().map(|&t| self.q(t)).fold(PI, f64::min);
        if new_q <= old_q + EPS || new_q.is_nan() {
            return None;
        }
        Some(Plan {
            old: ids.clone(),
            new,
            old_q,
            new_q,
            kind: Kind::Flip23,
        })
    }

    fn apply(&mut self, plan: Plan, ops: &mut Ops) {
        for id in plan.old {
            self.remove(id);
        }
        for t in plan.new {
            self.add(t);
        }
        match plan.kind {
            Kind::Flip23 => ops.flip23 += 1,
            Kind::Removal(n) => ops.removal[n - 3] += 1,
        }
    }

    /// Edge removals and 2-3 flips on the tets below `TOPO_BELOW`, worst first; each tet takes the best of its
    /// candidates. The count applied.
    fn topo_pass(&mut self, ops: &mut Ops) -> usize {
        let mut bad: Vec<(f64, usize)> = (0..self.t.len())
            .filter(|&id| self.alive[id])
            .map(|id| (self.q(self.t[id]), id))
            .filter(|&(q, _)| q < TOPO_BELOW)
            .collect();
        bad.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut n = 0;
        for (_, id) in bad {
            if !self.alive[id] {
                continue;
            }
            let t = self.t[id];
            let mut best: Option<Plan> = None;
            let mut consider = |p: Option<Plan>| {
                if let Some(p) = p
                    && best.as_ref().is_none_or(|b| p.new_q > b.new_q)
                {
                    best = Some(p);
                }
            };
            for (i, j) in EDGES {
                consider(self.plan_removal(t[i], t[j]));
            }
            for k in 0..4 {
                let f: Vec<usize> = (0..4).filter(|&j| j != k).map(|j| t[j]).collect();
                consider(self.plan_flip23(sorted3(f[0], f[1], f[2])));
            }
            if let Some(p) = best {
                debug_assert!(p.new_q > p.old_q);
                self.apply(p, ops);
                n += 1;
            }
        }
        n
    }

    /// Split the edge `c`-`d` at `m` (an interior edge, closed ring of at most `IMPROVE_MAX_RING_SPLIT` tets), smooth
    /// the new vertex, and keep it when the worst tet of the ring improves; otherwise undo it exactly.
    fn try_split(&mut self, c: usize, d: usize, m: V3) -> bool {
        let Some((_, ids)) = self.ring(c, d, IMPROVE_MAX_RING_SPLIT) else {
            return false;
        };
        let old: Vec<[usize; 4]> = ids.iter().map(|&id| self.t[id]).collect();
        let tets_before = self.t.len();
        let old_q = old.iter().map(|&t| self.q(t)).fold(PI, f64::min);
        let v = self.p.len();
        self.p.push(m);
        self.pt.push(point(m));
        self.star.push(Vec::new());
        self.locked_v.push(false);
        let mut new = Vec::new();
        for t in &old {
            new.push(t.map(|u| if u == c { v } else { u }));
            new.push(t.map(|u| if u == d { v } else { u }));
        }
        let valid = new.iter().all(|&t| self.positive(t));
        let mut kept = false;
        if valid {
            for &id in &ids {
                self.remove(id);
            }
            let added: Vec<usize> = new.iter().map(|&t| self.add(t)).collect();
            // On the edge the node keeps every angle of the ring but those at the far edges, which it cuts in two, so a split is
            // kept only when the smoothing has moved the node, and then it is on no other (`smooth`).
            self.smooth(v);
            if self.star_q(v) > old_q + EPS {
                kept = true;
            } else {
                // Undo exactly: the new tets go, their ids are released, and the ring's tets come back under theirs.
                for id in added {
                    self.remove(id);
                }
                self.t.truncate(tets_before);
                self.alive.truncate(tets_before);
                for &id in &ids {
                    self.revive(id);
                }
            }
        }
        if !kept {
            self.p.pop();
            self.pt.pop();
            self.star.pop();
            self.locked_v.pop();
        }
        kept
    }

    /// The point where the plane bisecting the dihedral at the edge `a`-`b` of the tet meets the opposite edge `c`-`d`
    /// (`None` when it does not meet it well inside).
    fn bisector_point(&self, a: usize, b: usize, c: usize, d: usize) -> Option<V3> {
        let (pa, pb, pc, pd) = (self.p[a], self.p[b], self.p[c], self.p[d]);
        let ab = sub(pb, pa);
        let l2 = dot(ab, ab);
        let perp = |x: V3| {
            let w = sub(x, pa);
            let s = dot(w, ab) / l2;
            let u = [0, 1, 2].map(|i| w[i] - ab[i] * s);
            let n = norm(u);
            [u[0] / n, u[1] / n, u[2] / n]
        };
        let (u, w) = (perp(pc), perp(pd));
        let dir = [0, 1, 2].map(|i| u[i] + w[i]);
        if norm(dir) < BISECTOR_DIR_FLOOR.ratio().value() {
            return None;
        }
        let nrm = cross(ab, dir);
        let den = dot(nrm, sub(pd, pc));
        if den.abs() < BISECTOR_DEN_FLOOR {
            return None;
        }
        let s = dot(nrm, sub(pa, pc)) / den;
        (s > SPLIT_WINDOW.0.param().value() && s < SPLIT_WINDOW.1.param().value())
            .then(|| lerp(pc, pd, s))
    }

    /// Insert one interior point for the tet `id`: on the edge opposite its largest dihedral where the bisecting plane
    /// meets it, else at the midpoint of one of its edges; the first that improves the ring's worst tet stays.
    fn try_insert(&mut self, id: usize) -> bool {
        let t = self.t[id];
        let dih = dihedrals(t.map(|v| self.p[v]));
        let top = (0..6)
            .max_by(|&a, &b| dih[a].total_cmp(&dih[b]))
            .expect("an edge");
        let mut tries: Vec<(usize, usize, V3)> = Vec::new();
        {
            let (a, b) = EDGES[top];
            let (c, d) = EDGES[5 - top];
            if let Some(m) = self.bisector_point(t[a], t[b], t[c], t[d]) {
                tries.push((t[c], t[d], m));
            }
        }
        let mut order: Vec<usize> = (0..6).collect();
        order.sort_by(|&a, &b| dih[a].total_cmp(&dih[b]));
        for e in order {
            let (i, j) = EDGES[e];
            tries.push((t[i], t[j], lerp(self.p[t[i]], self.p[t[j]], 0.5)));
        }
        tries.into_iter().any(|(c, d, m)| self.try_split(c, d, m))
    }

    fn insert_pass(&mut self, ops: &mut Ops, max_nodes: usize) -> usize {
        let mut bad: Vec<(f64, usize)> = (0..self.t.len())
            .filter(|&id| self.alive[id])
            .map(|id| (self.q(self.t[id]), id))
            .filter(|&(q, _)| q < INSERT_BELOW)
            .collect();
        bad.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut n = 0;
        for (_, id) in bad {
            if !self.alive[id] {
                continue;
            }
            // The nodes in use: one taken out leaves its slot behind until the pass ends.
            if self.p.len() - ops.merged >= max_nodes {
                ops.capped = true;
                break;
            }
            if self.try_insert(id) {
                ops.inserted += 1;
                n += 1;
            }
        }
        n
    }

    /// The mesh as the pass returns it: the live tets in id order, and the nodes without those merging took out, in order.
    fn compact(self) -> (Vec<Point3>, Vec<[usize; 4]>) {
        let mut nodes = Vec::with_capacity(self.pt.len());
        let mut to = vec![usize::MAX; self.pt.len()];
        for (v, &at) in self.pt.iter().enumerate() {
            if !self.star[v].is_empty() || self.unused.contains(&v) {
                to[v] = nodes.len();
                nodes.push(at);
            }
        }
        let tets = (0..self.t.len())
            .filter(|&id| self.alive[id])
            .map(|id| self.t[id].map(|v| to[v]))
            .collect();
        (nodes, tets)
    }
}

/// The stall end test (spec E4-09, CR #3299): whether a round that left `bad_now` tets under `IMPROVE_INSERT_BELOW`, against
/// `bad_prev` before it, and a worst tet of `now` (radians), against the best worst `worst_before` before it, ends the
/// pass: it grew the bad set and gained less than `IMPROVE_STALL_GAIN`.
fn stalled(bad_prev: usize, bad_now: usize, worst_before: f64, now: f64) -> bool {
    bad_now > bad_prev && now - worst_before < STALL_GAIN
}

/// Improve the interior of `refined` without touching its boundary (spec E4-09): rounds of smoothing, edge removal and
/// 2-3 flips on the tets under `IMPROVE_TOPO_BELOW`, then merging and insertion on those under `IMPROVE_INSERT_BELOW`, until a
/// round changes nothing, `IMPROVE_PATIENCE` rounds in a row have not raised the worst tet by
/// `IMPROVE_ROUND_GAIN`, a round has left more tets under `IMPROVE_INSERT_BELOW` than there were before it (before
/// round 0: the refined mesh) while raising the worst tet by less than `IMPROVE_STALL_GAIN` (CR #3299), or
/// `IMPROVE_MAX_ROUNDS` rounds have run. An insertion never takes the node count past
/// `max_nodes` (`Ops::capped`).
///
/// Every boundary node is bit for bit the input's and so is the boundary; `refined.exception` is ignored and the
/// result's is empty. Interior nodes are added, moved or taken out; the nodes kept stay in order, so an interior node's
/// index may change and a boundary node's does not.
///
/// # Errors
///
/// `NodeCap` when the input already has more than `max_nodes` nodes.
pub fn improve(refined: &Refined, max_nodes: usize) -> Result<Improved, TetError> {
    let src = &refined.mesh;
    if src.nodes.len() > max_nodes {
        return Err(TetError::NodeCap {
            nodes: src.nodes.len(),
            max_nodes,
        });
    }
    let mut m = Mesh::new(src);
    let mut ops = Ops::default();
    let mut worst = m.worst();
    let mut stale = 0;
    // The tets under the insertion bar: before round 0, then after each round the other end tests let through.
    let count_bad = |m: &Mesh| {
        (0..m.t.len())
            .filter(|&id| m.alive[id] && m.q(m.t[id]) < INSERT_BELOW)
            .count()
    };
    let mut bad_prev = count_bad(&m);
    for round in 0..IMPROVE_MAX_ROUNDS {
        ops.rounds = round + 1;
        // A sweep before the flips, which then start from better stars, and one after, for the stars they changed.
        let s = m.smooth_sweep();
        ops.smooth += s;
        let tp = m.topo_pass(&mut ops);
        let s2 = m.smooth_sweep();
        ops.smooth += s2;
        let merged = m.merge_pass(&mut ops);
        let ins = m.insert_pass(&mut ops, max_nodes);
        let now = m.worst();
        let worst_before = worst;
        stale = if now > worst + GAIN { 0 } else { stale + 1 };
        worst = worst.max(now);
        if s + tp + s2 + merged + ins == 0 || stale >= IMPROVE_PATIENCE {
            break;
        }
        let bad_now = count_bad(&m);
        if stalled(bad_prev, bad_now, worst_before, now) {
            break;
        }
        bad_prev = bad_now;
    }
    let (nodes, tets) = m.compact();
    let mesh = VolumeMesh {
        nodes,
        regions: vec![src.regions.first().cloned().unwrap_or_default(); tets.len()],
        tets,
        boundary: src.boundary.clone(),
        ..Default::default()
    };
    #[cfg(debug_assertions)]
    {
        use rumi_validate::Validate;
        let report = mesh.validate();
        assert!(report.is_pass(), "improved tet mesh check: {report}");
    }
    Ok(Improved {
        refined: Refined {
            mesh,
            steiner: Vec::new(),
            exception: Vec::new(),
        },
        ops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::COINCIDENT;

    /// Given the edge removals' counts; then there is one for each ring size that the pass removes, so a larger `IMPROVE_MAX_RING_REMOVE`
    /// can't count past the end.
    /// oracle: closed-form rings of 3 to `IMPROVE_MAX_RING_REMOVE` (#3505)
    #[test]
    fn every_ring_that_is_removed_has_a_count() {
        assert_eq!(
            Ops::default().removal.len(),
            (3..=IMPROVE_MAX_RING_REMOVE).count()
        );
    }

    // oracle: spec E4-09's end tests as amended by CR #3299 (2026-12-15): a round ends the pass when it grew the
    // count of tets under the insertion bar and gained less than `IMPROVE_STALL_GAIN` (1 degree) on the worst.
    #[test]
    fn a_round_that_grows_the_bad_set_and_gains_under_a_degree_ends_the_pass() {
        let deg = PI / 180.0;
        let w = 5.0 * deg;
        // grew the bad set, gained half a degree, none, or lost ground: ends
        assert!(stalled(100, 101, w, w + 0.5 * deg));
        assert!(stalled(100, 200, w, w));
        assert!(stalled(100, 200, w, w - deg));
        // grew it, but gained two degrees: goes on
        assert!(!stalled(100, 200, w, w + 2.0 * deg));
        // the same count or fewer, whatever the gain: goes on
        assert!(!stalled(100, 100, w, w));
        assert!(!stalled(100, 50, w, w));
    }

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        point([x, y, z])
    }

    /// nist ftc_09's tet 42889 as the in-house mesher made it at 3.79 mm (#3318): four corners of a 0.28 x 0.57 mm
    /// rectangle, coplanar to an ulp but positive by `orient3d`. Its diagonals are 0-1 and 2-3.
    const FLAT: [V3; 4] = [
        [85.51180425914444, 1.2801600000000017, -107.70646197316678],
        [85.47532384288341, 0.7112000000000012, -107.42647764684034],
        [85.47532384288341, 1.2801599999999986, -107.42647764684035],
        [85.51180425914444, 0.7112000000000012, -107.70646197316677],
    ];

    #[test]
    fn a_flat_tet_has_dihedrals_near_0_and_180() {
        // oracle: closed form. For four coplanar corners of a convex quadrilateral, the two triangles on a side lie
        // on the same side of it (dihedral 0) and the two on a diagonal on opposite sides (180 degrees); `FLAT` is
        // coplanar to rounding, so its four sides are under 10 degrees and its two diagonals over 170. `improve`
        // must see its minimum as under R6's bar, or it never works on it (#3318).
        let p = |i: usize| point(FLAT[i]);
        assert_eq!(
            orient3d(p(0), p(1), p(2), p(3)),
            Orientation::Positive,
            "the fixture is positive"
        );
        let d = dihedrals(FLAT).map(f64::to_degrees);
        let small = d.iter().filter(|&&a| a < 10.0).count();
        let large = d.iter().filter(|&&a| a > 170.0).count();
        assert_eq!((small, large), (4, 2), "{d:?}");
        assert!(
            min_dihedral(FLAT) < rumi_core::tolerance::R6_MIN_DIHEDRAL.radians(),
            "{d:?}"
        );
    }

    /// An octahedron whose middle is `FLAT`: an apex 0.3 mm off the rectangle over each pair of its faces that share a
    /// diagonal, one tet from each face to its apex, and the eight outer triangles as the boundary (tag `"wall"`), wound
    /// outward. Nodes 0-3 are `FLAT`'s, 4 and 5 the apexes; tet 0 is the flat one.
    fn flat_octahedron() -> Refined {
        let unit = |v: V3| {
            let l = norm(v);
            [v[0] / l, v[1] / l, v[2] / l]
        };
        // The faces of a positive tet, each wound away from the corner it is opposite (the order `rumi-validate`'s
        // `face_normal` documents).
        let out: [[usize; 3]; 4] = [[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]];
        let centre = [0, 1, 2].map(|i| FLAT.iter().map(|q| q[i]).sum::<f64>() / 4.0);
        let normal = |f: [usize; 3]| {
            unit(cross(
                sub(FLAT[f[1]], FLAT[f[0]]),
                sub(FLAT[f[2]], FLAT[f[0]]),
            ))
        };
        // Faces opposite 2 and 3 share diagonal 0-1; faces opposite 0 and 1 share 2-3.
        let apex = |k: usize| {
            let n = normal(out[k]);
            [0, 1, 2].map(|i| centre[i] + 0.3 * n[i])
        };
        let mut nodes: Vec<V3> = FLAT.to_vec();
        nodes.push(apex(3));
        nodes.push(apex(0));
        let apex_of = |k: usize| if k >= 2 { 4 } else { 5 };
        let mut tets = vec![[0, 1, 2, 3]];
        let mut wall = Vec::new();
        let positive = |t: [usize; 4]| {
            let q = |i: usize| point(nodes[t[i]]);
            orient3d(q(0), q(1), q(2), q(3)) == Orientation::Positive
        };
        let diagonal = |u: usize, v: usize| matches!([u.min(v), u.max(v)], [0, 1] | [2, 3]);
        for (k, f) in out.iter().enumerate() {
            let a = apex_of(k);
            let mut t = [f[0], f[1], f[2], a];
            if !positive(t) {
                t.swap(0, 1);
            }
            tets.push(t);
            // The new tet's own outward faces (as `out` winds a positive tet's) through the apex, but for the one on
            // the diagonal, which the pair's other tet shares.
            for g in out {
                let tri = g.map(|i| t[i]);
                let (others, has_apex): (Vec<usize>, bool) = (
                    tri.iter().copied().filter(|&v| v != a).collect(),
                    tri.contains(&a),
                );
                if has_apex && !diagonal(others[0], others[1]) {
                    wall.push(tri);
                }
            }
        }
        let mesh = VolumeMesh {
            nodes: nodes.into_iter().map(point).collect(),
            regions: vec!["solid".to_string(); tets.len()],
            tets,
            boundary: BTreeMap::from([("wall".to_string(), wall)]),
            ..Default::default()
        };
        Refined {
            mesh,
            steiner: Vec::new(),
            exception: Vec::new(),
        }
    }

    #[test]
    fn improve_removes_a_flat_tet() {
        // oracle: property spec E4-09 (`improve` works on the worst tets until R6's bar or no operation gains). The
        // octahedron around `FLAT` has every node on the boundary and two interior edges, the diagonals; removing
        // either (a 3-2 flip) leaves four tets of a half rectangle and an apex, so a pass that sees the flat tet's
        // dihedral near 0 removes it and the worst angle rises above the bar. One that reads it as fine leaves it.
        let r = flat_octahedron();
        let m = Mesh::new(&r.mesh);
        assert!(
            (0..m.t.len()).all(|id| m.positive(m.t[id])),
            "the fixture is positive: {:?}",
            m.t
        );
        {
            use rumi_validate::Validate;
            let report = r.mesh.validate();
            assert!(report.is_pass(), "the fixture is a valid mesh: {report}");
        }
        let i = improve(&r, 1_000).expect("improves");
        let tets = &i.refined.mesh.tets;
        let flat = |t: &[usize; 4]| {
            let mut s = *t;
            s.sort_unstable();
            s == [0, 1, 2, 3]
        };
        assert!(
            !tets.iter().any(flat),
            "the flat tet is still there: {tets:?}, {:?}",
            i.ops
        );
        use rumi_validate::Validate;
        let worst = i
            .refined
            .mesh
            .validate()
            .min_dihedral()
            .expect("tets")
            .radians();
        assert!(
            worst > rumi_core::tolerance::R6_MIN_DIHEDRAL.radians(),
            "worst {} deg, {:?}",
            worst.to_degrees(),
            i.ops
        );
    }

    /// The pass's structure over a bipyramid: the edge `0`-`1` along z, closed by a ring of three tets around it.
    fn bipyramid() -> Mesh {
        let h = 3f64.sqrt() / 2.0;
        let nodes = vec![
            p(0., 0., -1.),
            p(0., 0., 1.),
            p(1., 0., 0.),
            p(-0.5, h, 0.),
            p(-0.5, -h, 0.),
        ];
        let tets = vec![[0, 1, 2, 3], [0, 1, 3, 4], [0, 1, 4, 2]];
        let mesh = VolumeMesh {
            regions: vec!["solid".to_string(); 3],
            nodes,
            tets,
            ..Default::default()
        };
        Mesh::new(&mesh)
    }

    /// The structure's tets with their `alive`, and each star and each face's tet list, sorted.
    #[allow(clippy::type_complexity)]
    pub(super) fn snapshot(
        m: &Mesh,
    ) -> (
        Vec<[usize; 4]>,
        Vec<bool>,
        Vec<Vec<usize>>,
        Vec<([usize; 3], Vec<usize>)>,
    ) {
        let sorted = |v: &Vec<usize>| {
            let mut v = v.clone();
            v.sort_unstable();
            v
        };
        let mut faces: Vec<_> = m.face.iter().map(|(k, v)| (*k, sorted(v))).collect();
        faces.sort();
        (
            m.t.clone(),
            m.alive.clone(),
            m.star.iter().map(sorted).collect(),
            faces,
        )
    }

    #[test]
    fn an_undone_split_keeps_its_ring() {
        // oracle: property spec E4-09 (`improve`, step 5: an undone try restores the ring's tets under their old ids,
        // `alive`, `star` and `face` as before, the node dropped)
        let mut m = bipyramid();
        assert!(
            (0..3).all(|id| m.positive(m.t[id])),
            "the fixture is positive"
        );
        let before = snapshot(&m);
        let nodes = m.p.len();
        // The midpoint of the edge cuts the ring's tets into flatter ones: valid, but worse, so it is undone.
        let kept = m.try_split(0, 1, [0., 0., 0.]);
        assert!(
            !kept,
            "the split must be refused for this test to mean anything"
        );
        assert_eq!(m.p.len(), nodes, "the node stayed");
        assert_eq!(snapshot(&m), before, "the ring's tet ids changed");
    }

    #[test]
    fn a_candidate_under_the_floor_stops_reading_the_star() {
        // oracle: property the smooth search keeps a candidate only when its star's worst dihedral is above the floor
        // (the best so far plus `IMPROVE_MIN_GAIN`), so once one tet of the star is at or under the floor the rest
        // cannot change the decision; node 0's star in the bipyramid is its three tets
        let m = bipyramid();
        assert_eq!(m.star[0].len(), 3, "the fixture");
        let at = m.p[0];
        DIHEDRALS.with(|c| c.set(0));
        let q = m.star_q_at(0, at, PI);
        assert!(q <= PI);
        assert_eq!(DIHEDRALS.with(|c| c.get()), 1, "tets read past the first");
        DIHEDRALS.with(|c| c.set(0));
        let full = m.star_q_at(0, at, f64::NEG_INFINITY);
        assert_eq!(
            DIHEDRALS.with(|c| c.get()),
            3,
            "a floor of -inf reads the star"
        );
        assert!(full <= PI);
    }

    #[test]
    fn the_in_tet_stop_is_the_minimum_above_the_floor() {
        // oracle: property `min_dihedral_over` folds the same angles in the same order as `min_dihedral`, so above the
        // floor it is that minimum bit for bit, and at or under it the value it returns is at or under the floor too; a
        // regular, a skewed and a nearly flat tet (dihedrals near 0 and 180 degrees), at floors from -inf to past the
        // largest dihedral
        let tets: [[V3; 4]; 3] = [
            [
                [0., 0., 0.],
                [1., 0., 0.],
                [0.5, 0.8660254, 0.],
                [0.5, 0.2886751, 0.8164966],
            ],
            [[0., 0., 0.], [3., 0., 0.], [0.2, 1., 0.], [0.4, 0.3, 0.05]],
            [[0., 0., 0.], [2., 0., 0.], [0., 2., 0.], [1., 1., 1e-9]],
        ];
        for p in tets {
            let min = min_dihedral(p);
            for floor in [f64::NEG_INFINITY, 0.0, min / 2.0, min, min * 2.0, 3.0, PI] {
                let got = min_dihedral_over(p, floor);
                if min > floor {
                    assert_eq!(got.to_bits(), min.to_bits(), "above the floor {floor}");
                } else {
                    assert!(got <= floor, "{got} is over the floor {floor}");
                }
            }
        }
    }

    /// Given a skewed tet, whose six dihedrals are well apart; when its smallest dihedral is read, in full or above a floor
    /// that it passes; then one `acos` is taken.
    /// oracle: closed-form `acos` decreases, so the smallest dihedral is the one of the smallest cosine
    #[test]
    fn a_tets_smallest_dihedral_takes_one_acos() {
        let p: [V3; 4] = [[0., 0., 0.], [3., 0., 0.], [0.2, 1., 0.], [0.4, 0.3, 0.5]];
        let mut d = dihedrals(p);
        d.sort_by(f64::total_cmp);
        assert!(
            d.windows(2).all(|w| w[1] - w[0] > 1e-3),
            "the fixture: {d:?}"
        );
        let acos = |read: &dyn Fn() -> f64| {
            ACOS.with(|n| n.set(0));
            assert_eq!(read().to_bits(), d[0].to_bits());
            ACOS.with(|n| n.get())
        };
        assert_eq!(acos(&|| min_dihedral(p)), 1, "in full");
        assert_eq!(acos(&|| min_dihedral_over(p, 0.0)), 1, "above a floor");
    }

    /// Given random, flat, near-flat, degenerate and grid tets, and cosines that are neighbors, equal, NaN, or a pair between
    /// which this host's `acos` rises; when the smallest dihedral is read with one `acos`; then it is that of all six.
    /// oracle: metamorphic the fold over all six angles, the code before the speed-up, bit for bit
    #[test]
    fn one_acos_gives_the_minimum_of_all_six() {
        let six = |c: [f64; 6]| c.map(angle).into_iter().fold(PI, f64::min);
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        let mut tets: Vec<[V3; 4]> = (0..20_000)
            .map(|_| [0; 4].map(|_| [next(), next(), next()]))
            .collect();
        let (o, x, y, z) = ([0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]);
        tets.extend([
            [o; 4],
            [o, x, y, [1., 1., 0.]],
            [o, x, y, z],
            [o, x, y, [0.5, 0.5, 1e-9]],
        ]);
        for t in tets {
            let all = dihedrals(t).into_iter().fold(PI, f64::min);
            assert_eq!(min_dihedral(t).to_bits(), all.to_bits(), "{t:?}");
        }
        // The first four are cosines whose upper neighbor has the larger `acos` on Apple's libm.
        let around = [
            -0.7423329028841847,
            -0.6975146982096314,
            -0.6910966808370127,
            -0.7448012647197371,
            0.0,
            0.5,
            -0.5,
            1.0,
            -1.0,
        ];
        for a in around {
            for b in [a, f64::next_up(a).min(1.0), f64::next_down(a).max(-1.0)] {
                for other in [1.0, f64::NAN, a] {
                    let c = [b, other, a, 1.0, b, other];
                    let got = min_angle(c, f64::NEG_INFINITY);
                    assert_eq!(got.to_bits(), six(c).to_bits(), "{c:?}");
                }
            }
        }
        assert_eq!(min_angle([f64::NAN; 6], f64::NEG_INFINITY), PI);
    }

    #[test]
    fn opposite_names_the_other_two_corners_of_each_edge() {
        // oracle: closed form an edge's two corners and its opposite edge's two are the tet's four
        for (e, o) in EDGES.into_iter().zip(OPPOSITE) {
            let mut all = [e.0, e.1, o.0, o.1];
            all.sort_unstable();
            assert_eq!(all, [0, 1, 2, 3], "{e:?} and {o:?}");
        }
    }

    /// Every order of `0..n`.
    fn orders(n: usize) -> Vec<Vec<usize>> {
        if n == 0 {
            return vec![vec![]];
        }
        let mut out = Vec::new();
        for rest in orders(n - 1) {
            for at in 0..=rest.len() {
                let mut o = rest.clone();
                o.insert(at, n - 1);
                out.push(o);
            }
        }
        out
    }

    #[test]
    fn a_star_with_a_nan_reading_tet_decides_as_the_full_read_in_any_order() {
        // oracle: metamorphic the star read in full in stored order (the code before the speed-up, `FULL`) against the
        // read with both early stops, in every order of the star: above the floor the same value bit for bit, at or
        // under it a value at or under it too. Node 0's star is five tets around the axis from node 0 to node 1 over
        // an uneven ring (nodes 2 to 6), so its tets read different values; ring nodes 2 and 3 are pushed to 1e200 in
        // the float positions only (the exact ones keep every tet positive), so two face normals of tet 0 overflow to
        // NaN and some of its dihedrals read NaN: `f64::min` drops a NaN and `NaN <= floor` is false, so a NaN is never
        // returned and never stops a read
        let ring = [
            (0.0f64, 1.0, 0.0),
            (70.0, 1.4, 0.1),
            (150.0, 0.8, -0.2),
            (220.0, 1.2, 0.05),
            (290.0, 0.9, 0.0),
        ];
        let mut nodes = vec![p(0., 0., -1.), p(0., 0., 1.)];
        for (deg, r, z) in ring {
            let a = deg.to_radians();
            nodes.push(p(r * a.cos(), r * a.sin(), z));
        }
        let tets: Vec<[usize; 4]> = (0..5).map(|i| [0, 1, 2 + i, 2 + (i + 1) % 5]).collect();
        let mut m = Mesh::new(&VolumeMesh {
            regions: vec!["solid".to_string(); 5],
            nodes,
            tets,
            ..Default::default()
        });
        assert!(
            m.t.iter().all(|t| {
                orient3d(m.pt[t[0]], m.pt[t[1]], m.pt[t[2]], m.pt[t[3]]) == Orientation::Positive
            }),
            "the fixture: every tet positive"
        );
        m.p[2] = [1e200, 0., 0.];
        m.p[3] = [0., 1e200, 0.];
        let tet0 = m.t[0].map(|u| m.p[u]);
        assert!(
            dihedrals(tet0).iter().any(|d| d.is_nan()),
            "the fixture: tet 0 reads NaN"
        );
        assert!(!min_dihedral(tet0).is_nan(), "a tet's q is never NaN");
        let star = m.star[0].clone();
        assert_eq!(star.len(), 5, "the fixture");
        let mut checked = 0;
        for pos in [m.p[0], [0.1, 0.05, -0.9], [-0.2, 0.1, -0.5]] {
            let qs: Vec<f64> = star
                .iter()
                .map(|&id| min_dihedral(m.t[id].map(|u| if u == 0 { pos } else { m.p[u] })))
                .collect();
            let mut distinct = qs.clone();
            distinct.sort_by(f64::total_cmp);
            distinct.dedup();
            assert!(
                distinct.len() >= 3,
                "the fixture: the star's tets read alike {qs:?}"
            );
            FULL.with(|f| f.set(true));
            let full = m.star_q_in(0, &star, pos, f64::NEG_INFINITY);
            FULL.with(|f| f.set(false));
            assert!(full > 0.0, "the fixture: the star is positive at {pos:?}");
            let mut floors = vec![f64::NEG_INFINITY, 0.0, PI];
            for q in &qs {
                floors.extend([q * 0.5, *q, q.next_down(), q.next_up(), q * 1.5]);
            }
            for floor in floors {
                for order in orders(5) {
                    let ids: Vec<usize> = order.iter().map(|&k| star[k]).collect();
                    let got = m.star_q_in(0, &ids, pos, floor);
                    assert!(!got.is_nan());
                    if full > floor {
                        assert_eq!(
                            got.to_bits(),
                            full.to_bits(),
                            "kept at {pos:?}, floor {floor}, {order:?}"
                        );
                    } else {
                        assert!(
                            got <= floor,
                            "{got} kept at {pos:?}, floor {floor}, {order:?}"
                        );
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 0);
    }

    /// Given stars whose tets have cosines a few bits, about `ACOS_ORDER_SLACK` or far apart, around values where this host's
    /// computed `acos` rises, some NaN or of a degenerate tet; when they are read one after another under a rising floor, itself
    /// often the angle of such a cosine or its neighbor; then each reads as the fold over all its angles does: the same value
    /// bit for bit above the floor, and a value at or under it otherwise.
    /// oracle: metamorphic the fold over all six angles of every tet, the code before the speed-ups
    #[test]
    fn near_ties_are_decided_by_the_computed_angles() {
        // Cosines whose upper neighbor has the larger `acos` on Apple's libm, as in `one_acos_gives_the_minimum_of_all_six`.
        let around: [f64; 6] = [
            -0.7423329028841847,
            -0.6975146982096314,
            -0.6910966808370127,
            -0.7448012647197371,
            -0.999999,
            0.25,
        ];
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut pick = move |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % n
        };
        // One star after another, each of one near cosine, at a floor that is the angle of one of the two: where the computed
        // `acos` rises, the smaller cosine passes the floor that the larger one lost at.
        let mut passed = 0;
        for &base in &around[..5] {
            for a in [base, base.next_up(), base.next_down()] {
                for b in [base, base.next_up(), base.next_down()] {
                    for floor in [angle(a), angle(b)] {
                        let mut lost = Lost(f64::NEG_INFINITY);
                        for c in [a, b] {
                            let mut worst = Least::new();
                            let tet = Some([1.0, c, 0.5, 1.0, f64::NAN, 0.5]);
                            let got = worst.add(tet, floor, &mut lost).unwrap_or(worst.angle);
                            if angle(c) > floor {
                                assert_eq!(got.to_bits(), angle(c).to_bits(), "{a} then {b}");
                                passed += 1;
                            } else {
                                assert!(got <= floor, "{a} then {b}");
                            }
                        }
                    }
                }
            }
        }
        assert!(passed > 0);
        let (mut above, mut under, mut skipped) = (0, 0, 0);
        for round in 0..40_000 {
            let base = around[round % around.len()];
            let mut near = || -> f64 {
                let mut c = base;
                let up = pick(2) == 0;
                for _ in 0..pick(4) {
                    c = if up { c.next_up() } else { c.next_down() };
                }
                match pick(8) {
                    0 => c + ACOS_SLACK,
                    1 => c - ACOS_SLACK,
                    2 => c + 0.1,
                    3 => f64::NAN,
                    _ => c,
                }
            };
            let mut lost = Lost(f64::NEG_INFINITY);
            let mut floor = f64::NEG_INFINITY;
            for _ in 0..6 {
                let star: Vec<Option<[f64; 6]>> = (0..4)
                    .map(|i| (round % 97 > 0 || i != 2).then(|| [0; 6].map(|_| near())))
                    .collect();
                let want = star
                    .iter()
                    .flat_map(|t| t.map_or([0.0; 6], |c| c.map(angle)))
                    .fold(PI, f64::min);
                ACOS.with(|n| n.set(0));
                let mut worst = Least::new();
                let got = star
                    .iter()
                    .find_map(|&t| worst.add(t, floor, &mut lost))
                    .unwrap_or(worst.angle);
                skipped += usize::from(ACOS.with(|n| n.get()) == 0);
                if want > floor {
                    assert_eq!(got.to_bits(), want.to_bits(), "{star:?} over {floor}");
                    above += 1;
                } else {
                    assert!(got <= floor, "{got} for {want}: {star:?} under {floor}");
                    under += 1;
                }
                let next = angle(near());
                floor = floor.max([next, next.next_down(), next.next_up()][round % 3]);
            }
        }
        assert!(
            above > 10_000 && under > 10_000 && skipped > 1_000,
            "{above} {under} {skipped}"
        );
    }

    /// Given the stars of the interior nodes of a refined jittered box, in the search's worst-first order; when each is read
    /// at trial positions near and far, under the search's rising floor; then the gathered star reads as the mesh does.
    /// oracle: metamorphic the star read in full in stored order (`FULL`), the code before the speed-ups
    #[test]
    fn a_gathered_star_reads_as_the_mesh_does() {
        let surface = crate::restore::tests::grid_box(4, false);
        let recovered = crate::recover(&surface, &[]).expect("recovers");
        let refined = crate::refine::refine_frozen_sized(
            &recovered,
            crate::DEFAULT_RADIUS_EDGE,
            Length::new(1.5),
            100_000,
        )
        .expect("refines")
        .refined;
        let m = Mesh::new(&refined.mesh);
        let (mut kept, mut lost, mut inverted) = (0, 0, 0);
        for v in (0..m.p.len()).filter(|&v| !m.locked_v[v] && !m.star[v].is_empty()) {
            let mut star = Star::new(&m, v, &m.star[v]);
            let mut best = f64::NEG_INFINITY;
            for step in [0.0, 1e-9, 0.02, 0.1, 0.3, 1.0] {
                for d in search_dirs() {
                    let pos = [0, 1, 2].map(|i| m.p[v][i] + d[i] * step);
                    FULL.with(|f| f.set(true));
                    let want = m.star_q_in(v, &m.star[v], pos, f64::NEG_INFINITY);
                    FULL.with(|f| f.set(false));
                    let got = star.q(pos, best + EPS);
                    if want > best + EPS {
                        assert_eq!(got.to_bits(), want.to_bits(), "node {v} at {pos:?}");
                        best = want;
                        kept += 1;
                    } else {
                        assert!(got <= best + EPS, "node {v} at {pos:?}: {got} for {want}");
                        lost += 1;
                        inverted += usize::from(want == f64::NEG_INFINITY);
                    }
                }
            }
        }
        assert!(
            kept > 100 && lost - inverted > 1_000 && inverted > 100,
            "{kept} {lost} {inverted}"
        );
    }

    #[test]
    fn the_search_directions_are_the_unit_coordinate_and_diagonal_ones() {
        // oracle: closed form the 26 directions are (x, y, z) / |(x, y, z)| for x, y, z in -1..=1, not all 0, in that
        // order, each built as the search built it inline before the table
        let dirs = search_dirs();
        let mut i = 0;
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if (x, y, z) == (0, 0, 0) {
                        continue;
                    }
                    let d = [x as f64, y as f64, z as f64];
                    let l = norm(d);
                    assert_eq!(dirs[i], [d[0] / l, d[1] / l, d[2] / l]);
                    i += 1;
                }
            }
        }
        assert_eq!(i, 26);
        // Independent facts: 6 axis directions with one component of magnitude 1, 12 edge diagonals with two of
        // magnitude 1/sqrt(2), 8 corner diagonals with three of magnitude 1/sqrt(3); the first is (-1, -1, -1) / sqrt(3).
        let nonzero = |d: &V3| d.iter().filter(|c| **c != 0.0).count();
        let count = |k: usize| dirs.iter().filter(|d| nonzero(d) == k).count();
        assert_eq!([count(1), count(2), count(3)], [6, 12, 8]);
        for d in dirs {
            let want = 1.0 / (nonzero(d) as f64).sqrt();
            for c in d.iter().filter(|c| **c != 0.0) {
                assert_eq!(c.abs(), want, "{d:?}");
            }
        }
        assert!(
            dirs[0].iter().all(|c| *c < 0.0) && nonzero(&dirs[0]) == 3,
            "{:?}",
            dirs[0]
        );
    }

    /// The improved mesh's node bits, tets and operation counts.
    fn improved_bits(r: &Refined) -> (Vec<[u64; 3]>, Vec<[usize; 4]>, String) {
        let i = improve(r, 100_000).expect("improves");
        let m = &i.refined.mesh;
        (
            m.nodes
                .iter()
                .map(|q| {
                    [
                        q.x.value().to_bits(),
                        q.y.value().to_bits(),
                        q.z.value().to_bits(),
                    ]
                })
                .collect(),
            m.tets.clone(),
            format!("{:?}", i.ops),
        )
    }

    #[test]
    fn improve_with_the_floor_does_what_it_does_without() {
        // oracle: metamorphic `improve` with the smooth search's early stop and with every star read in full (the code
        // before the speed-up) give one mesh, bit for bit, and the same operation counts; a refined jittered box, whose
        // sliver tets make the smooth, topology and insertion passes all run
        let surface = crate::restore::tests::grid_box(4, false);
        let recovered = crate::recover(&surface, &[]).expect("recovers");
        let frozen = crate::refine::refine_frozen_sized(
            &recovered,
            crate::DEFAULT_RADIUS_EDGE,
            Length::new(1.5),
            100_000,
        )
        .expect("refines");
        let fast = improved_bits(&frozen.refined);
        FULL.with(|f| f.set(true));
        let slow = improved_bits(&frozen.refined);
        FULL.with(|f| f.set(false));
        assert!(
            fast.2.contains("inserted") && !fast.2.contains("inserted: 0"),
            "no insertion ran: {}",
            fast.2
        );
        assert_eq!(fast, slow);
    }

    /// A refined jittered box, in mm.
    fn jittered() -> VolumeMesh {
        let surface = crate::restore::tests::grid_box(4, false);
        let recovered = crate::recover(&surface, &[]).expect("recovers");
        let size = Length::new(1.5);
        crate::refine::refine_frozen_sized(&recovered, crate::DEFAULT_RADIUS_EDGE, size, 100_000)
            .expect("refines")
            .refined
            .mesh
    }

    /// `mesh` with every coordinate times `by`.
    fn scaled(mesh: &VolumeMesh, by: f64) -> VolumeMesh {
        let mut mesh = mesh.clone();
        for q in &mut mesh.nodes {
            *q = point([q.x.value() * by, q.y.value() * by, q.z.value() * by]);
        }
        mesh
    }

    /// The least distance from `at` to one of `others`, in mm.
    fn nearest<'a>(at: V3, others: impl Iterator<Item = &'a V3>) -> f64 {
        others
            .map(|&q| norm(sub(at, q)))
            .fold(f64::INFINITY, f64::min)
    }

    /// Given the refined jittered box shrunk until its two nearest nodes are 1.5 times the coincidence tolerance apart; when it is
    /// improved; then the pass still adds nodes, no two nodes are within the tolerance and the mesh passes every check.
    /// oracle: property `rumi-validate`'s conformity check, which refuses a mesh with two nodes within `COINCIDENT`; the
    /// pass reads angles only, and those of a shrunk mesh are the same, so nothing else stops it
    #[test]
    fn improve_never_puts_a_node_on_another() {
        use rumi_validate::Validate;
        let tol = COINCIDENT.length().value();
        let least = |mesh: &VolumeMesh| {
            let p = Mesh::new(mesh).p;
            (1..p.len())
                .map(|i| nearest(p[i], p[..i].iter()))
                .fold(f64::INFINITY, f64::min)
        };
        let whole = jittered();
        let mesh = scaled(&whole, 1.5 * tol / least(&whole));
        let report = mesh.validate();
        assert!(report.is_pass(), "the fixture is a valid mesh: {report}");
        let refined = Refined {
            mesh,
            steiner: Vec::new(),
            exception: Vec::new(),
        };
        let i = improve(&refined, 100_000).expect("improves");
        assert!(i.ops.inserted > 0, "no insertion ran: {:?}", i.ops);
        let d = least(&i.refined.mesh);
        assert!(d > tol, "two nodes are {d:e} mm apart, {:?}", i.ops);
        let report = i.refined.mesh.validate();
        assert!(report.is_pass(), "{report}");
    }

    #[test]
    fn add_indexes_a_tet_as_revive_does() {
        // oracle: `revive`'s indexing of a removed tet, which `add` must repeat for a new one
        let mut m = bipyramid();
        let id = m.add([1, 2, 3, 4]);
        assert!(m.alive[id], "the new tet is alive");
        for v in [1, 2, 3, 4] {
            assert!(m.star[v].contains(&id), "node {v}'s star lacks the tet");
        }
        assert!(m.star[0].iter().all(|&x| x != id), "node 0 is not a vertex");
        let added = snapshot(&m);
        m.remove(id);
        m.revive(id);
        assert_eq!(snapshot(&m), added, "add and revive index differently");
        let faces = [[1, 2, 3], [1, 2, 4], [1, 3, 4], [2, 3, 4]];
        for f in faces {
            assert!(m.face[&f].contains(&id), "face {f:?} lacks the tet");
        }
    }
}
