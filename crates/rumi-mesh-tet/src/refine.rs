//! Delaunay refinement with boundary splits (spec E4-08, plan #1772): `recover`'s conforming mesh of one solid is
//! refined until no tet has a radius-edge ratio above the bound (nor an edge over the size bound), by Shewchuk's
//! algorithm on the store `recover` kept.
//!
//! The queue is the spec's step 2: encroached subsegments, then encroached subfacets, then bad tets. An item is
//! checked when it is taken, so a stale one (a wall already split, a tet already gone, an item no longer
//! encroached or bad) is dropped. A bad tet's circumcentre goes in by the walled insertion; a refused one splits
//! what it encroaches (`subdivide.rs` splits the walls). Encroachment is decided in `f64` (the spec's recorded
//! decision: it only chooses which point goes in); every topological decision is in the insertion and the flood.
//! The restoring step (`restore.rs`) runs first; `NotDelaunay` is what it cannot flip away. The input-derived exception
//! (`input_exception`) is computed from the input alone; the queue and the final check skip its tets.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rumi_core::tolerance::{FACET_SEGMENT_RATIO, FEATURE_ANGLE, PLANAR_SNAP};
use rumi_core::{Length, Point3, Ratio};
use rumi_mesh::VolumeMesh;

use crate::constrained::{Changed, Walled};
use crate::fold::{FastMap, FastSet};
use crate::recover::{REGION, Steiner, carve};
use crate::restore::{flatten, restore};
use crate::subdivide::{Complex, Refused, circumcircle};
use crate::triangulation::{INFINITE, TetId};
use crate::{DEFAULT_SEARCH_STEPS_PER_TET, Recovered, SearchLimits, TetError, within_coincident};

/// The radius-edge bound: a tet whose circumradius over its shortest edge is above it is bad. Above 2, the spec's
/// termination argument (Shewchuk 1998; Cheng, Dey and Shewchuk 2012, ch. 8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiusEdge(Ratio);

/// The spec's default bound, 2.5: strictly above 2 with a margin for the `f64` circumcentre (spec E4-08, Inputs).
pub const DEFAULT_RADIUS_EDGE: RadiusEdge = RadiusEdge(Ratio::new(2.5));

impl RadiusEdge {
    /// The bound `bound`, or `InvalidBound` when it is not finite or not above 2: the termination argument needs a
    /// bound above 2.
    pub fn new(bound: Ratio) -> Result<Self, TetError> {
        let v = bound.value();
        if v.is_finite() && v > 2.0 {
            Ok(RadiusEdge(bound))
        } else {
            Err(TetError::InvalidBound {
                detail: format!("radius-edge bound {v} is not finite and above 2"),
            })
        }
    }

    /// The bound as a ratio.
    pub fn value(self) -> Ratio {
        self.0
    }
}

/// A refined mesh of one solid (spec E4-08, Outputs).
#[derive(Debug, Clone)]
pub struct Refined {
    /// Tet4 in region `"solid"`: the input's nodes at their indices, then every inserted point in insertion order.
    /// Its boundary refines the input's, each triangle under the tag of the patch it refines.
    pub mesh: VolumeMesh,
    /// Every inserted point on the boundary, in insertion order, with its tag (spec E4-08, the Steiner tag rule).
    pub steiner: Vec<Steiner>,
    /// The tets the input-derived exception covers, ascending: those with a vertex at an endpoint of an acute dihedral
    /// segment, at an acute vertex or at a point that split a subsegment of an acute dihedral segment (spec E4-08).
    pub exception: Vec<usize>,
}

type V3 = [f64; 3];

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

fn xyz(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn dist(a: V3, b: V3) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// Whether the vectors `u` and `w` form an angle below 90 degrees (spec E4-08, the exception).
fn acute(u: V3, w: V3) -> bool {
    dot(u, w) > PLANAR_SNAP.length().value() * norm(u).max(norm(w))
}

/// The input-derived exception's seeds (spec E4-08), from `r` alone: the nodes at an endpoint of an acute dihedral
/// segment or at an acute vertex, and the acute dihedral segments (sorted node pairs). A segment is an outline edge of a
/// patch; it is a feature when its faces have different tags or normals more than `FEATURE_ANGLE` apart (or are not two);
/// it is acute dihedral when the vectors in its two faces perpendicular to it form an angle below 90 degrees and the
/// wedge is convex (the vector into one face lies below the other face's plane); a node
/// where two feature segments leave at an angle below 90 degrees is an acute vertex.
fn input_exception(r: &Recovered) -> (FastSet<u32>, FastSet<[u32; 2]>) {
    let p: Vec<V3> = r.mesh.nodes.iter().map(xyz).collect();
    let mut at_edge: BTreeMap<[u32; 2], Vec<(usize, [usize; 3])>> = BTreeMap::new();
    for (i, patch) in r.patches.iter().enumerate() {
        for &t in &patch.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let e = [a.min(b) as u32, a.max(b) as u32];
                at_edge.entry(e).or_default().push((i, t));
            }
        }
    }
    let mut nodes = FastSet::default();
    let mut segs = FastSet::default();
    let mut leaving: BTreeMap<u32, Vec<V3>> = BTreeMap::new();
    for (e, inc) in &at_edge {
        let outline = inc
            .iter()
            .any(|&(i, _)| inc.iter().filter(|&&(j, _)| j == i).count() == 1);
        if !outline {
            continue;
        }
        let [pa, pb] = e.map(|v| p[v as usize]);
        let normal = |t: [usize; 3]| cross(sub(p[t[1]], p[t[0]]), sub(p[t[2]], p[t[0]]));
        let feature = inc.len() != 2 || r.patches[inc[0].0].tag != r.patches[inc[1].0].tag || {
            let (n1, n2) = (normal(inc[0].1), normal(inc[1].1));
            (dot(n1, n2) / (norm(n1) * norm(n2))).clamp(-1., 1.).acos() > FEATURE_ANGLE.radians()
        };
        if !feature {
            continue;
        }
        leaving.entry(e[0]).or_default().push(sub(pb, pa));
        leaving.entry(e[1]).or_default().push(sub(pa, pb));
        if inc.len() == 2 {
            let ax = sub(pb, pa);
            let inward = |t: [usize; 3]| {
                let c = t
                    .iter()
                    .map(|&v| v as u32)
                    .find(|v| !e.contains(v))
                    .expect("a third vertex");
                let d = sub(p[c as usize], pa);
                let k = dot(d, ax) / dot(ax, ax);
                [0, 1, 2].map(|i| d[i] - ax[i] * k)
            };
            // Convex: the vector into one face lies under the other face's plane (a concave rim lies over it).
            let (w, n) = (inward(inc[0].1), normal(inc[1].1));
            let convex = dot(w, n) < -PLANAR_SNAP.length().value() * norm(w) * norm(n);
            if convex && acute(w, inward(inc[1].1)) {
                segs.insert(*e);
                nodes.extend(*e);
            }
        }
    }
    for (v, vs) in leaving {
        if vs
            .iter()
            .enumerate()
            .any(|(i, &u)| vs[i + 1..].iter().any(|&w| acute(u, w)))
        {
            nodes.insert(v);
        }
    }
    (nodes, segs)
}

fn sorted3(mut t: [u32; 3]) -> [u32; 3] {
    t.sort_unstable();
    t
}

fn sorted4(mut t: [u32; 4]) -> [u32; 4] {
    t.sort_unstable();
    t
}

/// The circumcentre of tet `p` and its radius; `None` when it is flat.
fn circumsphere([p0, p1, p2, p3]: [V3; 4]) -> Option<(V3, f64)> {
    let (a, b, c) = (sub(p1, p0), sub(p2, p0), sub(p3, p0));
    let det = dot(a, cross(b, c));
    if det == 0. || !det.is_finite() {
        return None;
    }
    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
    let (la, lb, lc) = (dot(a, a), dot(b, b), dot(c, c));
    let to = [0, 1, 2].map(|d| (la * bc[d] + lb * ca[d] + lc * ab[d]) / (2. * det));
    Some(([0, 1, 2].map(|d| p0[d] + to[d]), dot(to, to).sqrt()))
}

/// Whether the tet of nodes `v` (at `pt`) has a radius-edge ratio above `bound` or an edge over `max_edge`, judged
/// with its nodes in ascending order: on a sliver the `f64` circumsphere depends on the corner it is taken from, and
/// the queue (a tet's sorted key) and `finished` (the store's order) must judge a tet alike.
fn bad_shape(v: [u32; 4], pt: impl Fn(u32) -> V3, bound: f64, max_edge: Option<f64>) -> bool {
    let p = sorted4(v).map(pt);
    let (shortest, longest) = edge_range(p);
    if max_edge.is_some_and(|l| longest > l) {
        return true;
    }
    circumsphere(p).is_some_and(|(_, r)| r > bound * shortest)
}

/// The tet `p`'s shortest and longest edge.
fn edge_range(p: [V3; 4]) -> (f64, f64) {
    let mut range = (f64::INFINITY, 0.0_f64);
    for i in 0..4 {
        for j in i + 1..4 {
            let l = dist(p[i], p[j]);
            range = (range.0.min(l), range.1.max(l));
        }
    }
    range
}

/// The first of the `edges` (node pair and ends) that the segment from `g` to `c` crosses, `None` when it crosses
/// none or meets the first at one of its ends (a node: it is shared with another subsegment, which the segment
/// meets too, and halving either never moves the crossing).
fn first_crossing(g: V3, c: V3, edges: &[([u32; 2], V3, V3)]) -> Option<[u32; 2]> {
    let d = sub(c, g);
    let mut best: Option<(f64, [u32; 2])> = None;
    for &(s, a, b) in edges {
        let e = sub(b, a);
        let de = cross(d, e);
        let n2 = dot(de, de);
        if n2 == 0. {
            continue;
        }
        let w = sub(a, g);
        let t = dot(cross(w, e), de) / n2;
        let u = dot(cross(w, d), de) / n2;
        if (0. ..=1.).contains(&t) && (0. ..=1.).contains(&u) && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, s));
        }
    }
    let (t, s) = best?;
    let at = point([0, 1, 2].map(|k| g[k] + t * d[k]));
    let ends = edges.iter().find(|e| e.0 == s).map(|e| [e.1, e.2])?;
    if ends.iter().any(|&q| within_coincident(&at, &point(q))) {
        return None;
    }
    Some(s)
}

fn point(q: V3) -> Point3 {
    Point3 {
        x: Length::new(q[0]),
        y: Length::new(q[1]),
        z: Length::new(q[2]),
    }
}

/// The edge of a cell of [`Grade`]'s grid, in mean boundary edges: a search structure's size, like `MAX_RING`, not a
/// tolerance. Any positive value gives the same field; it trades cells visited against nodes per cell.
const GRADE_CELL_EDGES: f64 = 4.0;

/// How much nearer than its bound [`Grade::under`] takes a ring of cells to be. 1/1024, in cells of the grid: a search
/// structure's size, like `GRADE_CELL_EDGES`, not a tolerance, and any value well above the rounding gives the same answer.
/// The rounding is that of a coordinate in cells, 2^-53 of it, so 1/1024 is over 1000 times that for a solid up to 2^33 cells
/// from the origin. A larger value reads the next ring for more edges: at 1/1024, for those within a thousandth of a cell's
/// growth of a bound.
const GRADE_RING_MARGIN: f64 = 1.0 / 1024.0;

#[cfg(test)]
thread_local! {
    /// Test only: the size test reads the whole field and comes before the shape test, as before the speed-up.
    static WHOLE_FIELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// ADR-0083's size field over the boundary nodes the driver received: h(c) = min(h, min_i (s_i + slope |c - p_i|)),
/// `s_i` the mean length of `p_i`'s boundary edges. The edges are taken in ascending node order and a node's lengths
/// summed in that order, so `s_i` does not depend on a hash order. A uniform grid holds the nodes; [`Grade::at`] visits
/// it in rings of cells until no node in a farther ring can lower the minimum, so it returns the minimum over every
/// node, the same value as a scan of them all.
struct Grade {
    pts: Vec<V3>,
    s: Vec<f64>,
    s_min: f64,
    slope: f64,
    cell: f64,
    grid: FastMap<[i64; 3], Vec<u32>>,
    /// `GRADE_RING_MARGIN`; a test sets others.
    margin: f64,
}

impl Grade {
    fn new(r: &Recovered, slope: f64) -> Self {
        let at = |v: usize| xyz(&r.store.tri.points[v]);
        let mut edges: BTreeSet<[usize; 2]> = BTreeSet::new();
        for p in &r.patches {
            for t in &p.triangles {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    edges.insert([a.min(b), a.max(b)]);
                }
            }
        }
        let mut sum: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
        for [a, b] in edges {
            let l = dist(at(a), at(b));
            for v in [a, b] {
                let e = sum.entry(v).or_insert((0.0, 0));
                e.0 += l;
                e.1 += 1;
            }
        }
        let (pts, s): (Vec<V3>, Vec<f64>) = sum
            .into_iter()
            .map(|(v, (l, n))| (at(v), l / n as f64))
            .unzip();
        Grade::of(pts, s, slope)
    }

    /// The field over the nodes `pts` with the sizes `s`.
    fn of(pts: Vec<V3>, s: Vec<f64>, slope: f64) -> Self {
        let s_min = s.iter().copied().fold(f64::INFINITY, f64::min);
        let cell = GRADE_CELL_EDGES * s.iter().sum::<f64>() / s.len() as f64;
        let mut grid: FastMap<[i64; 3], Vec<u32>> = FastMap::default();
        for (i, p) in pts.iter().enumerate() {
            grid.entry(p.map(|x| (x / cell).floor() as i64))
                .or_default()
                .push(i as u32);
        }
        Grade {
            pts,
            s,
            s_min,
            slope,
            cell,
            grid,
            margin: GRADE_RING_MARGIN,
        }
    }

    /// The field at `c` under the bound `h`. A node in the ring of cells `k` steps from `c`'s cell is at least `k - 1`
    /// cells from `c`, so once `s_min + slope (k - 1) cell` reaches the minimum so far no farther node can lower it.
    fn at(&self, c: V3, h: f64) -> f64 {
        let home = c.map(|x| (x / self.cell).floor() as i64);
        let mut best = h;
        let mut k: i64 = 0;
        while self.s_min + self.slope * ((k - 1).max(0) as f64) * self.cell < best {
            for dx in -k..=k {
                for dy in -k..=k {
                    for dz in -k..=k {
                        if dx.abs().max(dy.abs()).max(dz.abs()) != k {
                            continue;
                        }
                        let Some(ids) = self.grid.get(&[home[0] + dx, home[1] + dy, home[2] + dz])
                        else {
                            continue;
                        };
                        for &i in ids {
                            best = best.min(self.value(i, c));
                        }
                    }
                }
            }
            k += 1;
        }
        best
    }

    /// The size the node `i` allows at `c`.
    fn value(&self, i: u32, c: V3) -> f64 {
        self.s[i as usize] + self.slope * dist(c, self.pts[i as usize])
    }

    /// Whether `longest` is over the field at `c` under the bound `h`: `longest > self.at(c, h)`, to the last bit, but read only
    /// up to the first node that decides. The rings' bounds are rounded, which takes two cares at an edge that is as long as
    /// a bound. The search goes on until the bound of a ring `GRADE_RING_MARGIN` of a cell nearer has reached `longest`, so it
    /// misses no node that [`Grade::at`] reads. And a node found in a ring whose own bound has reached `longest` is one
    /// that `at` may have stopped short of, so there `at` answers.
    fn under(&self, c: V3, h: f64, longest: f64) -> bool {
        if longest > h {
            return true;
        }
        let home = c.map(|x| (x / self.cell).floor() as i64);
        let bound = |cells: f64| self.s_min + self.slope * cells.max(0.0) * self.cell;
        let mut k: i64 = 0;
        while bound((k - 1) as f64 - self.margin) < longest {
            for dx in -k..=k {
                for dy in -k..=k {
                    for dz in -k..=k {
                        if dx.abs().max(dy.abs()).max(dz.abs()) != k {
                            continue;
                        }
                        let Some(ids) = self.grid.get(&[home[0] + dx, home[1] + dy, home[2] + dz])
                        else {
                            continue;
                        };
                        if ids.iter().any(|&i| self.value(i, c) < longest) {
                            return bound((k - 1) as f64) < longest || longest > self.at(c, h);
                        }
                    }
                }
            }
            k += 1;
        }
        false
    }
}

/// The refinement's state: the store and patches, the queues of spec step 2 and the points reported so far.
struct Driver {
    c: Complex,
    bound: f64,
    max_edge: Option<f64>,
    /// ADR-0083's size field under `max_edge`, for the graded driver.
    grade: Option<Grade>,
    max_nodes: usize,
    /// The most steps of a walled insertion's walk for each tet stored ([`SearchLimits::place_steps_per_tet`]).
    walk_limit: u32,
    steiner: Vec<Steiner>,
    /// The nodes whose tets the input-derived exception covers, and the subsegments of acute dihedral segments.
    exc_nodes: FastSet<u32>,
    exc_segs: FastSet<[u32; 2]>,
    seg_q: Vec<[u32; 2]>,
    seg_in: FastSet<[u32; 2]>,
    facet_q: Vec<[u32; 3]>,
    facet_in: FastSet<[u32; 3]>,
    /// Bad tets by their sorted vertices: an id changes when a cavity is refilled, the vertices never.
    tet_q: Vec<[u32; 4]>,
    /// Which tets are inside the solid, until the next insertion.
    interior: Option<Vec<bool>>,
    /// The frozen driver (spec E4-09, rule v2): no subsegment or subfacet is queued or split, and a tet whose
    /// circumcentre does not go in joins `refused`, the exception's, by its vertices.
    frozen: bool,
    /// Frozen: the tets whose circumcentre did not go in, by sorted vertices. Empty when not frozen.
    refused: FastSet<[u32; 4]>,
    /// Frozen: the refused tets whose circumcentre was within `COINCIDENT` of a node (a subset of `refused`).
    coincident: FastSet<[u32; 4]>,
    /// Frozen: the interior points inserted.
    inserted: usize,
    /// Frozen: every finite tet by its sorted vertices, kept from each insertion's [`Changed`] instead of a scan (the
    /// frozen driver changes the store only by walled insertion). Empty when not frozen.
    index: FastMap<[u32; 4], TetId>,
    /// The last walled insertion's change.
    changed: Changed,
}

impl Driver {
    /// The state before the first item: the walls and subsegments of `recovered`, nothing queued.
    fn new(recovered: &Recovered, bound: f64, max_edge: Option<f64>, max_nodes: usize) -> Self {
        let (exc_nodes, exc_segs) = input_exception(recovered);
        Driver {
            c: Complex::new(recovered),
            exc_nodes,
            exc_segs,
            bound,
            max_edge,
            grade: None,
            max_nodes,
            walk_limit: DEFAULT_SEARCH_STEPS_PER_TET,
            steiner: Vec::new(),
            seg_q: Vec::new(),
            seg_in: FastSet::default(),
            facet_q: Vec::new(),
            facet_in: FastSet::default(),
            tet_q: Vec::new(),
            interior: None,
            frozen: false,
            refused: FastSet::default(),
            coincident: FastSet::default(),
            inserted: 0,
            index: FastMap::default(),
            changed: Changed::default(),
        }
    }

    fn pt(&self, v: u32) -> V3 {
        xyz(&self.c.store.tri.points[v as usize])
    }

    fn push_seg(&mut self, s: [u32; 2]) {
        if self.seg_in.insert(s) {
            self.seg_q.push(s);
        }
    }

    fn push_facet(&mut self, f: [u32; 3]) {
        if self.facet_in.insert(f) {
            self.facet_q.push(f);
        }
    }

    /// Whether the finite tet `v` is bad: a radius-edge ratio above the bound, or an edge over the size bound. A tet of
    /// the exception, or a refused one (frozen), is never bad.
    fn bad(&self, v: [u32; 4]) -> bool {
        if v.iter().any(|x| self.exc_nodes.contains(x)) || self.refused.contains(&sorted4(v)) {
            return false;
        }
        #[cfg(test)]
        let whole = WHOLE_FIELD.with(|w| w.get());
        #[cfg(not(test))]
        let whole = false;
        let max_edge = match (&self.grade, self.max_edge) {
            (Some(g), Some(h)) => {
                let p = sorted4(v).map(|i| self.pt(i));
                let c = [0, 1, 2].map(|k| (p[0][k] + p[1][k] + p[2][k] + p[3][k]) / 4.0);
                if !whole {
                    // The field is at most `h`, so a tet bad under `h` alone is bad under the field.
                    return bad_shape(v, |i| self.pt(i), self.bound, Some(h))
                        || g.under(c, h, edge_range(p).1);
                }
                Some(g.at(c, h))
            }
            (_, m) => m,
        };
        bad_shape(v, |i| self.pt(i), self.bound, max_edge)
    }

    /// Queue what the new node `x` changed: the new tets if bad, and the walls and subsegments they hold, whose
    /// encroachment their new neighbours may have made.
    fn push_around(&mut self, x: u32) {
        let around: Vec<[u32; 4]> = self
            .c
            .store
            .tri
            .tets
            .iter()
            .filter(|t| !t.is_ghost() && t.v.contains(&x))
            .map(|t| t.v)
            .collect();
        for v in around {
            if self.bad(v) {
                self.tet_q.push(sorted4(v));
            }
            if self.frozen {
                continue;
            }
            for i in 0..4 {
                let f = crate::flip::facet(v, i);
                if self.c.walls.contains(&f) {
                    self.push_facet(f);
                }
            }
            for i in 0..4 {
                for j in i + 1..4 {
                    let s = [v[i].min(v[j]), v[i].max(v[j])];
                    if self.c.segs.contains(&s) {
                        self.push_seg(s);
                    }
                }
            }
        }
    }

    /// `NodeCap` when one more point would exceed the cap.
    fn room(&self) -> Result<(), TetError> {
        let nodes = self.c.store.tri.points.len();
        if nodes >= self.max_nodes {
            return Err(TetError::NodeCap {
                nodes: nodes + 1,
                max_nodes: self.max_nodes,
            });
        }
        Ok(())
    }

    /// A boundary point went in: report it and queue its neighbourhood.
    fn committed(&mut self, s: Steiner) {
        self.steiner.push(s);
        self.interior = None;
        // Spec E4-08 step 1: the split keeps each patch Delaunay in its plane, on the valid store it left.
        let x = (self.c.store.tri.points.len() - 1) as u32;
        let ring = {
            let mut ring = HashSet::from([x]);
            for p in &self.c.patches {
                for t in &p.triangles {
                    if t.contains(&(x as usize)) {
                        ring.extend(t.iter().map(|&v| v as u32));
                    }
                }
            }
            ring
        };
        // The in-plane flips keep every outline, but a same-tag diagonal swap that `settle` makes (CR #1950) puts a new
        // diagonal into two patches: the kept sets are rebuilt when anything flipped.
        let before = self.c.patches.clone();
        if flatten(&mut self.c.store, &mut self.c.patches, Some(ring)) > 0 {
            #[cfg(debug_assertions)]
            let kept = self.c.segs.clone();
            self.c.rebuilt_after_flips(&before);
            // No exception subsegment is remapped: a same-tag diagonal swap needs faces within `FEATURE_ANGLE`, and an
            // exception edge's faces meet below 90 degrees, so the swap never removes one.
            #[cfg(debug_assertions)]
            assert!(
                kept.difference(&self.c.segs)
                    .all(|e| !self.exc_segs.contains(e))
            );
        }
        self.push_around(x);
    }

    /// The finite tets that hold all of `vs`.
    fn tets_with<'a>(&'a self, vs: &'a [u32]) -> impl Iterator<Item = [u32; 4]> + 'a {
        self.c
            .store
            .tri
            .tets
            .iter()
            .filter(move |t| !t.is_ghost() && vs.iter().all(|v| t.v.contains(v)))
            .map(|t| t.v)
    }

    /// Whether a vertex of a tet on subsegment `s` lies strictly inside its diametral ball.
    fn seg_encroached(&self, s: [u32; 2]) -> bool {
        let [a, b] = s.map(|v| self.pt(v));
        self.tets_with(&s)
            .flatten()
            .filter(|v| !s.contains(v))
            .any(|v| {
                let p = self.pt(v);
                dot(sub(p, a), sub(p, b)) < 0.
            })
    }

    /// Whether the apex of a tet on subfacet `f` lies strictly inside its equatorial ball. The ghost across a hull
    /// subfacet has no apex.
    fn facet_encroached(&self, f: [u32; 3]) -> bool {
        let Some((centre, r2)) = circumcircle(f.map(|v| self.pt(v))) else {
            return false;
        };
        self.tets_with(&f)
            .flatten()
            .filter(|v| !f.contains(v))
            .any(|v| {
                let d = sub(self.pt(v), centre);
                dot(d, d) < r2
            })
    }

    /// Which finite tets are inside the solid: not reached from a ghost across a facet that is no wall.
    fn interior(&mut self) -> &[bool] {
        if self.interior.is_none() {
            let tri = &self.c.store.tri;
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
                    if !outside[n as usize] && !self.c.walls.contains(&crate::flip::facet(t.v, i)) {
                        outside[n as usize] = true;
                        stack.push(n);
                    }
                }
            }
            self.interior = Some(outside.into_iter().map(|o| !o).collect());
        }
        self.interior.as_deref().expect("just computed")
    }

    /// Split subsegment `s` when it still is one. Whether a point went in.
    fn split_seg(&mut self, s: [u32; 2]) -> Result<bool, TetError> {
        if !self.c.segs.contains(&s) {
            return Ok(false);
        }
        self.room()?;
        match self.c.split_subsegment(s) {
            Ok(st) => {
                self.committed(st);
                if self.exc_segs.remove(&s) {
                    // A split of an acute dihedral segment keeps its ancestry (spec E4-08).
                    let x = (self.c.store.tri.points.len() - 1) as u32;
                    self.exc_nodes.insert(x);
                    self.exc_segs.insert([s[0].min(x), s[0].max(x)]);
                    self.exc_segs.insert([s[1].min(x), s[1].max(x)]);
                }
                Ok(true)
            }
            // The point would be on a node or no wall takes it: nothing more can be done for `s`.
            Err(_) => Ok(false),
        }
    }

    /// The outline subsegment of `f`'s patch that the ray from the centroid of `f` toward its circumcentre crosses
    /// first (spec step 5), `None` when it crosses none.
    fn outline_crossing(&self, f: [u32; 3]) -> Option<[u32; 2]> {
        let patch = self.c.patches.iter().find(|p| {
            p.triangles
                .iter()
                .any(|&t| sorted3(t.map(|i| i as u32)) == f)
        })?;
        let mut uses: BTreeMap<[u32; 2], usize> = BTreeMap::new();
        for t in &patch.triangles {
            let t = t.map(|i| i as u32);
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *uses.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        let [pa, pb, pc] = f.map(|v| self.pt(v));
        let (centre, _) = circumcircle([pa, pb, pc])?;
        let g = [0, 1, 2].map(|d| (pa[d] + pb[d] + pc[d]) / 3.);
        let edges: Vec<([u32; 2], V3, V3)> = uses
            .into_iter()
            .filter(|&(_, n)| n == 1)
            .map(|(s, _)| (s, self.pt(s[0]), self.pt(s[1])))
            .collect();
        first_crossing(g, centre, &edges)
    }

    /// Whether subsegment `s` is too close to `f`'s circumcentre to be split for `f` (spec step 5, the facet-to-subsegment
    /// ratio): the circumcentre is within `FACET_SEGMENT_RATIO` x `f`'s circumradius of `s`.
    fn shielded(&self, f: [u32; 3], s: [u32; 2]) -> bool {
        let Some((c, r2)) = circumcircle(f.map(|v| self.pt(v))) else {
            return false;
        };
        let (a, b) = (self.pt(s[0]), self.pt(s[1]));
        let ab = sub(b, a);
        let len2 = dot(ab, ab);
        let t = if len2 == 0. {
            0.
        } else {
            (dot(sub(c, a), ab) / len2).clamp(0., 1.)
        };
        let near = [0, 1, 2].map(|d| a[d] + t * ab[d]);
        dist(c, near) <= FACET_SEGMENT_RATIO.ratio().value() * r2.sqrt()
    }

    /// The subsegments of `hit` that `f` may split (not `shielded`).
    fn unshielded(&self, f: [u32; 3], hit: Vec<[u32; 2]>) -> Vec<[u32; 2]> {
        hit.into_iter().filter(|&s| !self.shielded(f, s)).collect()
    }

    /// Split subfacet `f` (spec step 5): at its circumcentre, else the subsegments that are in the way. Whether a
    /// point went in. `depth` bounds the walls a blocked split tries (one level).
    fn split_facet(&mut self, f: [u32; 3], depth: usize) -> Result<bool, TetError> {
        if !self.c.walls.contains(&f) {
            return Ok(false);
        }
        self.room()?;
        let mut any = false;
        match self.c.split_subfacet(f) {
            Ok(st) => {
                self.committed(st);
                return Ok(true);
            }
            Err(Refused::Subsegments(hit)) => {
                for s in self.unshielded(f, hit) {
                    any |= self.split_seg(s)?;
                }
            }
            Err(Refused::Elsewhere) => {
                if let Some(s) = self.outline_crossing(f) {
                    // On a planar Delaunay patch the sliver's longest-edge midpoint is believed to lie
                    // inside s's diametral ball, so `split_edge` is refused into s and `split_seg(s)` would do
                    // the same: that mutant is believed equivalent here (CR #1927, quirks 2026-11-10). It
                    // differs only where f's circumcircle is no in-plane emptiness condition (a curved patch).
                    any = self.split_crossed(f, s)?;
                }
            }
            Err(Refused::Blocked(e)) => {
                for s in self.unshielded(f, e.subsegments) {
                    any |= self.split_seg(s)?;
                }
                if !any && depth == 0 {
                    let others = e.subfacets.into_iter().filter(|&g| g != f).collect();
                    any |= self.split_walls(others)?;
                }
            }
            Err(Refused::Circling(e)) => return Err(e),
            Err(Refused::Coincident | Refused::Failed) => {}
        }
        if any {
            self.push_facet(f);
        }
        Ok(any)
    }

    /// `f`'s circumcentre is beyond the outline subsegment `s`, the first its centroid's ray crosses (spec step 5).
    /// When `s` is an edge of `f`, split it. Else `f` is a sliver whose circumcentre is far outside its patch, and halving
    /// a subsegment it does not touch never changes it: split `f`'s longest edge instead, as an edge split (a subsegment
    /// is split as step 4 says, an interior edge at its midpoint with both walls on it). Whether a point went in.
    fn split_crossed(&mut self, f: [u32; 3], s: [u32; 2]) -> Result<bool, TetError> {
        if s.iter().all(|v| f.contains(v)) {
            return self.split_seg(s);
        }
        let e = [[f[0], f[1]], [f[0], f[2]], [f[1], f[2]]]
            .into_iter()
            .max_by(|&a, &b| {
                let len = |[u, v]: [u32; 2]| dist(self.pt(u), self.pt(v));
                len(a).total_cmp(&len(b))
            })
            .expect("three edges");
        if self.c.segs.contains(&e) {
            return self.split_seg(e);
        }
        self.room()?;
        match self.c.split_edge(f, e) {
            Ok(st) => {
                self.committed(st);
                Ok(true)
            }
            Err(Refused::Subsegments(hit)) => {
                let mut any = false;
                for h in self.unshielded(f, hit) {
                    any |= self.split_seg(h)?;
                }
                Ok(any)
            }
            Err(Refused::Circling(e)) => Err(e),
            Err(_) => Ok(false),
        }
    }

    /// Split each of the blocked set `walls` that is still a wall and that a vertex encroaches (one level deeper than the
    /// split that was blocked): a wall that nothing encroaches is no reason to split.
    /// Whether a point went in.
    fn split_walls(&mut self, walls: Vec<[u32; 3]>) -> Result<bool, TetError> {
        let mut any = false;
        for g in walls {
            if self.c.walls.contains(&g) && self.facet_encroached(g) {
                any |= self.split_facet(g, 1)?;
            }
        }
        Ok(any)
    }

    fn take_seg(&mut self, s: [u32; 2]) -> Result<(), TetError> {
        if self.c.segs.contains(&s) && self.seg_encroached(s) {
            self.split_seg(s)?;
        }
        Ok(())
    }

    fn take_facet(&mut self, f: [u32; 3]) -> Result<(), TetError> {
        if self.c.walls.contains(&f) && self.facet_encroached(f) {
            self.split_facet(f, 0)?;
        }
        Ok(())
    }

    /// Frozen: brings the index and the interior flags up to the last insertion ([`Changed`]) and queues its bad new
    /// tets, as [`Driver::push_around`] does from a scan (the same tets, in the same ascending id order). Every new tet is
    /// inside: the cavity floods from an interior tet across non-wall facets only, so it and its star are inside too.
    fn track(&mut self) {
        let Changed { gone, fresh, moved } = std::mem::take(&mut self.changed);
        for v in &gone {
            self.index.remove(&sorted4(*v));
        }
        let interior = self.interior.as_mut().expect("take_tet computed the flags");
        // The moves replayed in order (a tet moved into a slot can move again, once that slot is the last), then each
        // moved tet indexed where it ended.
        for &(from, to) in &moved {
            interior[to as usize] = interior[from as usize];
        }
        let len = self.c.store.tri.tets.len();
        for &(_, to) in &moved {
            if let Some(t) = self.c.store.tri.tets.get(to as usize)
                && !t.is_ghost()
            {
                self.index.insert(sorted4(t.v), to);
            }
        }
        interior.resize(len, false);
        for &id in &fresh {
            interior[id as usize] = true;
            let v = self.c.store.tri.tets[id as usize].v;
            debug_assert!(
                !v.contains(&INFINITE),
                "a walled insertion made a ghost tet"
            );
            self.index.insert(sorted4(v), id);
        }
        for &id in &fresh {
            let v = self.c.store.tri.tets[id as usize].v;
            if self.bad(v) {
                self.tet_q.push(sorted4(v));
            }
        }
        self.changed = Changed { gone, fresh, moved };
    }

    /// Frozen: the index of every finite tet, built once before the queue runs.
    fn build_index(&mut self) {
        self.index = self
            .c
            .store
            .tri
            .tets
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.is_ghost())
            .map(|(id, t)| (sorted4(t.v), id as TetId))
            .collect();
    }

    /// A bad tet (spec step 3): its circumcentre by the walled insertion; a refused one splits what it encroaches,
    /// subsegments first, and the tet goes back on the queue.
    fn take_tet(&mut self, key: [u32; 4]) -> Result<(), TetError> {
        let found = if self.frozen {
            self.index.get(&key).map(|&id| id as usize)
        } else {
            self.c
                .store
                .tri
                .tets
                .iter()
                .position(|t| !t.is_ghost() && sorted4(t.v) == key)
        };
        let Some(id) = found else {
            return Ok(());
        };
        if !self.interior()[id] || !self.bad(key) {
            return Ok(());
        }
        let Some((centre, _)) = circumsphere(key.map(|v| self.pt(v))) else {
            return Ok(());
        };
        self.room()?;
        let at = Point3 {
            x: Length::new(centre[0]),
            y: Length::new(centre[1]),
            z: Length::new(centre[2]),
        };
        match self.c.store.insert_walled_within(
            at,
            id as TetId,
            &self.c.segs,
            &self.c.walls,
            &mut self.changed,
            self.frozen,
            self.walk_limit,
        )? {
            Walled::Inserted(_) if self.frozen => {
                self.inserted += 1;
                self.track();
                if self.index.contains_key(&key) {
                    self.tet_q.push(key);
                }
            }
            Walled::Inserted(x) => {
                self.inserted += 1;
                self.interior = None;
                self.push_around(x);
                if self.c.store.tri.tets.iter().any(|t| sorted4(t.v) == key) {
                    self.tet_q.push(key);
                }
            }
            Walled::Coincident(_) => {
                if self.frozen {
                    self.coincident.insert(key);
                    self.refused.insert(key);
                }
            }
            Walled::Refused(_) if self.frozen => {
                self.refused.insert(key);
            }
            Walled::Refused(e) => {
                let mut any = false;
                for s in e.subsegments {
                    any |= self.split_seg(s)?;
                }
                if !any {
                    for f in e.subfacets {
                        any |= self.split_facet(f, 0)?;
                    }
                }
                if any {
                    self.tet_q.push(key);
                }
            }
        }
        Ok(())
    }

    /// The queue's own correctness is the termination argument, so it must not fail silently: `InvalidSurface` when an
    /// interior tet is still bad (above the radius-edge or the size bound) after the queue is empty.
    fn finished(&mut self) -> Result<(), TetError> {
        #[cfg(debug_assertions)]
        if self.frozen {
            // The kept index and flags equal the ones a scan gives (debug builds).
            let (index, flags) = (self.index.clone(), self.interior.clone());
            self.build_index();
            self.interior = None;
            let scanned = self.interior().to_vec();
            assert!(
                index == self.index,
                "the frozen driver's tet index drifted: {} kept, {} scanned",
                index.len(),
                self.index.len()
            );
            if let Some(flags) = flags {
                assert!(
                    flags == scanned,
                    "the frozen driver's interior flags drifted"
                );
            }
        }
        let inside = self.interior().to_vec();
        let left = self
            .c
            .store
            .tri
            .tets
            .iter()
            .enumerate()
            .find(|&(id, t)| !t.is_ghost() && inside[id] && self.bad(t.v))
            .map(|(_, t)| sorted4(t.v));
        match left {
            Some(v) => Err(TetError::InvalidSurface {
                detail: format!("refinement ended with the bad interior tet {v:?} left"),
            }),
            None => Ok(()),
        }
    }

    /// One item of the queue of spec step 2: `false` when the queue is empty.
    fn step(&mut self) -> Result<bool, TetError> {
        if let Some(s) = self.seg_q.pop() {
            self.seg_in.remove(&s);
            self.take_seg(s)?;
        } else if let Some(f) = self.facet_q.pop() {
            self.facet_in.remove(&f);
            self.take_facet(f)?;
        } else if let Some(t) = self.tet_q.pop() {
            self.take_tet(t)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// The queue of spec step 2 until it is empty.
    fn run(&mut self) -> Result<(), TetError> {
        while self.step()? {}
        Ok(())
    }

    /// Queue every subsegment, subfacet and bad tet of the store.
    fn seed(&mut self) {
        if self.frozen {
            self.build_index();
        } else {
            self.seed_walls();
        }
        let bad: Vec<[u32; 4]> = self
            .c
            .store
            .tri
            .tets
            .iter()
            .filter(|t| !t.is_ghost() && self.bad(t.v))
            .map(|t| sorted4(t.v))
            .collect();
        self.tet_q.extend(bad);
    }

    /// Queue every subsegment and subfacet of the store.
    fn seed_walls(&mut self) {
        let mut segs: Vec<[u32; 2]> = self.c.segs.iter().copied().collect();
        segs.sort_unstable();
        for s in segs {
            self.push_seg(s);
        }
        let mut walls: Vec<[u32; 3]> = self.c.walls.iter().copied().collect();
        walls.sort_unstable();
        for f in walls {
            self.push_facet(f);
        }
    }
}

/// The input after the restoring step (spec E4-08 step 1), checked: the store `refine` and `refine_frozen` start from,
/// and the restoring step's flip count.
fn restored(recovered: &Recovered, max_nodes: usize) -> Result<(Recovered, usize), TetError> {
    let nodes = recovered.mesh.nodes.len();
    if nodes > max_nodes {
        return Err(TetError::NodeCap { nodes, max_nodes });
    }
    let mut input = recovered.clone();
    // The restoring step (spec E4-08 step 1) rewrites the store, `tris` and the patches. When it flipped nothing the
    // input mesh's own count stands: the store has nothing to say about a mesh that disagrees with it.
    let restored = restore(&mut input.store, &mut input.patches);
    let faces = if restored.flips == 0 {
        rumi_validate::constrained_delaunay(&recovered.mesh)
            .violations()
            .len()
    } else {
        restored.faces
    };
    if faces > 0 {
        return Err(TetError::NotDelaunay { faces });
    }
    Ok((input, restored.flips))
}

/// The refined mesh of a finished driver: the carved tets, the nodes and the patches as the boundary.
fn carved(d: &Driver) -> Result<VolumeMesh, TetError> {
    let tets = carve(&d.c.store.tri, &d.c.store.tris)?;
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for p in &d.c.patches {
        boundary
            .entry(p.tag.clone())
            .or_default()
            .extend(p.triangles.iter().copied());
    }
    Ok(VolumeMesh {
        nodes: d.c.store.tri.points.clone(),
        regions: vec![REGION.to_string(); tets.len()],
        tets,
        boundary,
        ..Default::default()
    })
}

/// The debug `rumi-validate` hook, run once per public call on the mesh it returns.
#[cfg(debug_assertions)]
fn debug_check(mesh: &VolumeMesh) {
    use rumi_validate::Validate;
    let report = mesh.validate();
    assert!(report.is_pass(), "refined mesh check: {report}");
    let delaunay = rumi_validate::constrained_delaunay(mesh);
    assert!(delaunay.is_pass(), "refined mesh not Delaunay: {delaunay}");
}

/// What `refine_frozen` returns (spec E4-09): the refined mesh, the boundary the driver received and what it counted.
#[derive(Debug, Clone)]
pub struct Frozen {
    /// The result; its `steiner` is empty and its boundary is `received`'s.
    pub refined: Refined,
    /// Per tag, the triangles of the patches the driver started from (after the restoring step).
    pub received: BTreeMap<String, Vec<[usize; 3]>>,
    /// The restoring step's flips (interior faces, and by the wall swap a wall quad's diagonal).
    pub restore_flips: usize,
    /// The interior points inserted.
    pub inserted: usize,
    /// The refused tets still in the mesh, by sorted vertices; each is in the exception.
    pub refused: Vec<[usize; 4]>,
    /// The refused tets whose circumcentre was within `COINCIDENT` of a node (a subset of `refused`).
    pub coincident: Vec<[usize; 4]>,
}

/// Refine `recovered` with the boundary frozen (spec E4-09, rule v2): no subsegment or subfacet is queued or split,
/// no size bound is applied, a bad tet's circumcentre goes in by the walled insertion, and a tet whose circumcentre
/// does not go in joins the exception. No tet outside the exception has a radius-edge ratio above `bound`; the
/// boundary is the one received.
///
/// `max_nodes` caps the result's node count, the input's included (`NodeCap`, no partial mesh). `NotDelaunay` as for
/// `refine`. `InvalidSurface` when an interior tet outside the exception is still bad once the queue is empty.
pub fn refine_frozen(
    recovered: &Recovered,
    bound: RadiusEdge,
    max_nodes: usize,
) -> Result<Frozen, TetError> {
    refined_from(
        restore_walls(recovered, max_nodes)?,
        bound,
        None,
        None,
        max_nodes,
        SearchLimits::default(),
    )
}

/// [`refine_frozen`] with a size bound: a tet with an edge longer than `max_edge` is bad too, as in [`refine`], and a
/// size-bad tet whose circumcentre does not go in joins the exception as a radius-edge-bad one does. The boundary is
/// still never split, so a tet with a boundary edge longer than `max_edge` ends in the exception. No tet outside the
/// exception has a radius-edge ratio above `bound` or an edge longer than `max_edge`.
///
/// `InvalidBound` when `max_edge` is not finite and positive; otherwise as [`refine_frozen`].
pub fn refine_frozen_sized(
    recovered: &Recovered,
    bound: RadiusEdge,
    max_edge: Length,
    max_nodes: usize,
) -> Result<Frozen, TetError> {
    let l = max_edge.value();
    if !(l.is_finite() && l > 0.0) {
        return Err(TetError::InvalidBound {
            detail: format!("size bound {l} mm is not finite and positive"),
        });
    }
    refined_from(
        restore_walls(recovered, max_nodes)?,
        bound,
        Some(l),
        None,
        max_nodes,
        SearchLimits::default(),
    )
}

/// [`refine_frozen_sized`] with a size field in place of its one bound (ADR-0083, row graded-size): a tet is bad too
/// when its longest edge is over h(c) = min(`max_edge`, min_i (s_i + `slope` |c - p_i|)), c its centroid (its nodes in
/// ascending id order), p_i the boundary nodes of the patches the driver received and s_i the mean length of p_i's
/// boundary edges; so the interior's size grows from the surface's to `max_edge` by at most `slope` per unit of
/// distance. A tet over the field whose circumcentre does not go in joins the exception, as a size-bad one does. No
/// tet outside the exception has a radius-edge ratio above `bound` or an edge over the field at its centroid.
///
/// `InvalidBound` when `max_edge` or `slope` is not finite and positive; otherwise as [`refine_frozen`].
pub fn refine_frozen_graded(
    recovered: &Recovered,
    bound: RadiusEdge,
    max_edge: Length,
    slope: Ratio,
    max_nodes: usize,
) -> Result<Frozen, TetError> {
    let (l, g) = field(max_edge, slope)?;
    refined_from(
        restore_walls(recovered, max_nodes)?,
        bound,
        Some(l),
        Some(g),
        max_nodes,
        SearchLimits::default(),
    )
}

/// [`refine_frozen_graded`] from `restored` on: [`restore_walls`] then this is that call, bit for bit.
///
/// `InvalidBound` when `max_edge` or `slope` is not finite and positive; otherwise as [`refine_frozen`]'s driver.
pub fn refine_restored_graded(
    restored: Restored,
    bound: RadiusEdge,
    max_edge: Length,
    slope: Ratio,
    max_nodes: usize,
) -> Result<Frozen, TetError> {
    let limits = SearchLimits::default();
    refine_restored_graded_within(restored, bound, max_edge, slope, max_nodes, limits)
}

/// [`refine_restored_graded`] with the caller's limits on its searches: `Circling` past [`SearchLimits::place_steps_per_tet`]. With the
/// default limits it is that call.
pub fn refine_restored_graded_within(
    restored: Restored,
    bound: RadiusEdge,
    max_edge: Length,
    slope: Ratio,
    max_nodes: usize,
    limits: SearchLimits,
) -> Result<Frozen, TetError> {
    let (l, g) = field(max_edge, slope)?;
    refined_from(restored, bound, Some(l), Some(g), max_nodes, limits)
}

/// ADR-0083's size bound (mm) and slope; `InvalidBound` when either is not finite and positive.
fn field(max_edge: Length, slope: Ratio) -> Result<(f64, f64), TetError> {
    let (l, g) = (max_edge.value(), slope.value());
    if !(l.is_finite() && l > 0.0) {
        return Err(TetError::InvalidBound {
            detail: format!("size bound {l} mm is not finite and positive"),
        });
    }
    if !(g.is_finite() && g > 0.0) {
        return Err(TetError::InvalidBound {
            detail: format!("grading slope {g} is not finite and positive"),
        });
    }
    Ok((l, g))
}

/// A recovered surface after the restoring step (E4-08 step 1's wall swap) and before the frozen driver's first point
/// (CR #3488). The driver changes no wall, so [`Restored::walls`] is the boundary of the mesh it makes.
#[derive(Debug, Clone)]
pub struct Restored {
    input: Recovered,
    flips: usize,
    walls: BTreeMap<String, Vec<[usize; 3]>>,
}

impl Restored {
    /// The nodes the driver starts from; its mesh keeps them, first and in this order.
    pub fn nodes(&self) -> &[Point3] {
        &self.input.store.tri.points
    }

    /// The boundary triangles by tag.
    pub fn walls(&self) -> &BTreeMap<String, Vec<[usize; 3]>> {
        &self.walls
    }
}

/// The restoring step alone (spec E4-08 step 1), for a caller that reads the walls before it refines
/// ([`refine_restored_graded`]).
///
/// `NodeCap` when `recovered` is over `max_nodes`, `NotDelaunay` as [`refine`].
pub fn restore_walls(recovered: &Recovered, max_nodes: usize) -> Result<Restored, TetError> {
    let (input, flips) = restored(recovered, max_nodes)?;
    let mut walls: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for p in &input.patches {
        walls
            .entry(p.tag.clone())
            .or_default()
            .extend(p.triangles.iter().copied());
    }
    Ok(Restored {
        input,
        flips,
        walls,
    })
}

/// The frozen driver, with the size bound `max_edge` in mm or none, and ADR-0083's field at `slope` under it or none.
fn refined_from(
    restored: Restored,
    bound: RadiusEdge,
    max_edge: Option<f64>,
    slope: Option<f64>,
    max_nodes: usize,
    limits: SearchLimits,
) -> Result<Frozen, TetError> {
    let Restored {
        input,
        flips: restore_flips,
        walls: received,
    } = restored;
    let mut d = Driver::new(&input, bound.value().value(), max_edge, max_nodes);
    d.grade = slope.map(|g| Grade::new(&input, g));
    d.frozen = true;
    d.walk_limit = limits.place_steps_per_tet;
    d.seed();
    d.run()?;
    d.finished()?;
    let mesh = carved(&d)?;
    let key = |t: &[usize; 4]| sorted4(t.map(|v| v as u32));
    let alive = |set: &FastSet<[u32; 4]>| -> Vec<[usize; 4]> {
        mesh.tets
            .iter()
            .map(key)
            .filter(|k| set.contains(k))
            .map(|k| k.map(|v| v as usize))
            .collect()
    };
    let exception: Vec<usize> = mesh
        .tets
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.iter().any(|&v| d.exc_nodes.contains(&(v as u32))) || d.refused.contains(&key(t))
        })
        .map(|(i, _)| i)
        .collect();
    let (refused, coincident) = (alive(&d.refused), alive(&d.coincident));
    #[cfg(debug_assertions)]
    debug_check(&mesh);
    Ok(Frozen {
        refined: Refined {
            steiner: d.steiner.clone(),
            exception,
            mesh,
        },
        received,
        restore_flips,
        inserted: d.inserted,
        refused,
        coincident,
    })
}

/// Refine `recovered` (spec E4-08): no tet outside the exception has a radius-edge ratio above `bound`, nor, with
/// `max_edge`, an edge longer than it; each encroached subsegment and subfacet is split, each boundary point
/// reported with its tag in `Refined::steiner`.
///
/// `max_nodes` caps the result's node count, the input's included: `NodeCap` when the input is over it or the next
/// point would exceed it, with no partial mesh. `NotDelaunay` when the input has interior faces that are not
/// locally Delaunay and the restoring step cannot flip away. `InvalidBound` when `max_edge` is not finite and
/// positive. `InvalidSurface` when an interior tet is still bad once the queue is empty.
pub fn refine(
    recovered: &Recovered,
    bound: RadiusEdge,
    max_edge: Option<Length>,
    max_nodes: usize,
) -> Result<Refined, TetError> {
    if let Some(l) = max_edge.map(Length::value)
        && !(l.is_finite() && l > 0.0)
    {
        return Err(TetError::InvalidBound {
            detail: format!("size bound {l} mm is not finite and positive"),
        });
    }
    let (input, _) = restored(recovered, max_nodes)?;
    // The driver starts from the restored store: its subsegments and shells follow a wall swap.
    let mut d = Driver::new(
        &input,
        bound.value().value(),
        max_edge.map(Length::value),
        max_nodes,
    );
    d.seed();
    d.run()?;
    d.finished()?;
    let mesh = carved(&d)?;
    let exception: Vec<usize> = mesh
        .tets
        .iter()
        .enumerate()
        .filter(|(_, t)| t.iter().any(|&v| d.exc_nodes.contains(&(v as u32))))
        .map(|(i, _)| i)
        .collect();
    #[cfg(debug_assertions)]
    debug_check(&mesh);
    Ok(Refined {
        mesh,
        steiner: d.steiner,
        exception,
    })
}

#[cfg(test)]
mod tests {
    /// Pseudorandom numbers in [0, 1).
    fn random() -> impl FnMut() -> f64 {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Ring margins 16 times larger and smaller than `GRADE_RING_MARGIN`: 1/64 and 1/16384 of a cell.
    fn other_margins() -> [f64; 2] {
        [16.0 * GRADE_RING_MARGIN, GRADE_RING_MARGIN / 16.0]
    }

    /// Given a graded frozen refinement; when it runs with the ring margin at 1/64, 1/1024 and 1/16384 of a cell; then the
    /// three make the same mesh from the same insertions: the margin is how far the size test reads, not what it answers.
    /// oracle: metamorphic each against the size test before the speed-up (`WHOLE_FIELD`), which has no margin
    #[test]
    fn the_ring_margins_size_does_not_change_the_mesh() {
        let surface = crate::restore::tests::grid_box(4, false);
        let recovered = crate::recover(&surface, &[]).expect("recovers");
        let (input, _) = restored(&recovered, 100_000).expect("restores");
        let run = |margin: Option<f64>| {
            WHOLE_FIELD.with(|w| w.set(margin.is_none()));
            let bound = DEFAULT_RADIUS_EDGE.0.value();
            let mut d = Driver::new(&input, bound, Some(1.5), 100_000);
            let mut grade = Grade::new(&input, 0.1);
            grade.margin = margin.unwrap_or(grade.margin);
            d.grade = Some(grade);
            d.frozen = true;
            d.seed();
            d.run().expect("refines");
            WHOLE_FIELD.with(|w| w.set(false));
            let tets: Vec<[u32; 4]> = d.c.store.tri.tets.iter().map(|t| t.v).collect();
            let nodes: Vec<[u64; 3]> =
                d.c.store
                    .tri
                    .points
                    .iter()
                    .map(|p| xyz(p).map(f64::to_bits))
                    .collect();
            (tets, nodes, d.inserted)
        };
        let whole = run(None);
        assert!(whole.2 > 100, "the fixture: {} insertions", whole.2);
        let [large, small] = other_margins();
        for margin in [large, GRADE_RING_MARGIN, small] {
            assert!(run(Some(margin)) == whole, "margin {margin}");
        }
    }

    /// Given size fields over random nodes and over nodes on the corners of the grid's own cells, read at random points and one
    /// bit from cell corners, so that a node's value and the bound of its ring are the same number up to rounding, near the origin
    /// and far from it; when an edge is held against the field, among them edges that equal it and their neighbors; then
    /// the search that stops at the answer says what the whole search says, at 1/64 and 1/16384 of a cell's margin too.
    /// oracle: metamorphic `longest > at(c, h)`, the code before the speed-up
    #[test]
    fn the_size_test_that_stops_early_answers_as_the_field_does() {
        let mut next = random();
        let (mut over, mut within, mut ties) = (0, 0, 0);
        for round in 0..100 {
            let slope = [0.35, 0.1, 1.0][round % 3];
            let offset = [0.0, 1.0, 1234.1][round / 3 % 3] * next();
            let lattice = round % 20 > 0;
            let unit = 0.1 + next();
            // On the lattice every size is `unit`, so the cell's edge is `GRADE_CELL_EDGES` of it.
            let cell = GRADE_CELL_EDGES * unit;
            // On the lattice the nodes and the points share a line of cell corners, each point one bit to a side of its corner: a
            // node `k` rings away is then as near as its ring's bound says, up to rounding.
            let mut spot = |lattice: bool| -> V3 {
                if lattice {
                    let x = offset + cell * (12.0 * next() - 6.0).floor();
                    return [x, offset, offset];
                }
                [0; 3].map(|_| offset + cell * (12.0 * next() - 6.0))
            };
            let pts: Vec<V3> = (0..if lattice { 4 } else { 40 })
                .map(|_| spot(lattice))
                .collect();
            let at: Vec<V3> = (0..60)
                .map(|i| {
                    let [x, y, z] = spot(lattice);
                    [[x.next_down(), x, x.next_up()][i % 3], y, z]
                })
                .collect();
            let sizes = pts.iter().map(|_| {
                if lattice {
                    unit
                } else {
                    unit * (1.0 + 3.0 * next())
                }
            });
            let sizes: Vec<f64> = sizes.collect();
            let g = Grade::of(pts.clone(), sizes.clone(), slope);
            let others = other_margins().map(|margin| Grade {
                margin,
                ..Grade::of(pts.clone(), sizes.clone(), slope)
            });
            for c in at {
                // Bounds of rings too: there the whole search can stop at `h` just short of a nearer node.
                let rings = [1, 2, 3].map(|k| g.s_min + g.slope * f64::from(k) * g.cell);
                for h in [unit / 2.0, 3.0 * unit, 1e3 * unit]
                    .into_iter()
                    .chain(rings)
                {
                    let field = g.at(c, h);
                    let mut edges = vec![0.0, h, g.s_min, field / 2.0, field * 1.5, 1e6];
                    for k in 0..12 {
                        edges.push(g.s_min + g.slope * k as f64 * g.cell);
                    }
                    edges.extend(pts.iter().map(|&p| unit + slope * dist(c, p)));
                    edges.push(field);
                    for e in edges {
                        for e in [e.next_down(), e, e.next_up()] {
                            let want = e > field;
                            assert_eq!(g.under(c, h, e), want, "{e} against {field}, bound {h}");
                            for g in &others {
                                assert_eq!(g.under(c, h, e), want, "{e}, margin {}", g.margin);
                            }
                            over += usize::from(want);
                            within += usize::from(!want);
                            ties += usize::from(e == field);
                        }
                    }
                }
            }
        }
        assert!(
            over > 10_000 && within > 10_000 && ties > 10_000,
            "{over} {within} {ties}"
        );
    }

    /// Given a graded frozen refinement; when it runs with the size test that stops early beside the one that reads the whole
    /// field first; then after every step the queues, their keys in order, the counts and the store's tets are the same.
    /// oracle: metamorphic the size test before the speed-up (`WHOLE_FIELD`). A tet bad by its shape is not held against the
    /// field any more: the answer is an "or" of the two, and neither test changes or counts anything
    #[test]
    fn the_driver_takes_the_same_steps_with_either_size_test() {
        same_steps(&|whole| WHOLE_FIELD.with(|w| w.set(whole)));
    }

    /// Given a graded frozen refinement; when it runs with the fast hasher beside one whose maps hash as std's do; then after
    /// every step the queues, their keys in order, the counts and the store's tets are the same.
    /// oracle: metamorphic std's SipHash (`fold::SIP`), under which every map has another order
    #[test]
    fn the_driver_takes_the_same_steps_with_either_hasher() {
        same_steps(&|std| crate::fold::SIP.with(|s| s.set(std)));
    }

    /// Runs the graded frozen refinement of a box twice, step by step, the second with `switch` on, and asserts after every
    /// step that both are in the same state.
    fn same_steps(switch: &dyn Fn(bool)) {
        let surface = crate::restore::tests::grid_box(4, false);
        let recovered = crate::recover(&surface, &[]).expect("recovers");
        let (input, _) = restored(&recovered, 100_000).expect("restores");
        let bound = DEFAULT_RADIUS_EDGE.0.value();
        let mut drivers = [false, true].map(|on| {
            switch(on);
            let mut d = Driver::new(&input, bound, Some(1.5), 100_000);
            d.grade = Some(Grade::new(&input, 0.1));
            d.frozen = true;
            switch(false);
            d
        });
        let state = |d: &Driver| {
            let tets: Vec<[u32; 4]> = d.c.store.tri.tets.iter().map(|t| t.v).collect();
            let queues = (d.seg_q.clone(), d.facet_q.clone(), d.tet_q.clone());
            let sets = (d.refused.clone(), d.coincident.clone());
            (tets, queues, sets, d.inserted, d.steiner.len())
        };
        let mut run = |f: &dyn Fn(&mut Driver) -> bool| {
            let mut went = [false; 2];
            for (i, d) in drivers.iter_mut().enumerate() {
                switch(i == 1);
                went[i] = f(d);
            }
            switch(false);
            assert_eq!(went[0], went[1]);
            assert_eq!(state(&drivers[0]), state(&drivers[1]));
            went[0]
        };
        run(&|d| {
            d.seed();
            true
        });
        let mut steps = 0;
        while run(&|d| d.step().expect("steps")) {
            steps += 1;
        }
        assert!(steps > 200, "the fixture: {steps} steps");
        for (i, d) in drivers.iter_mut().enumerate() {
            switch(i == 1);
            d.finished().expect("no bad tet is left");
        }
        switch(false);
    }

    // oracle: property a tet is bad or not whatever the order of its nodes: the queue judges a tet by its sorted key and
    // `finished` by the store's order, so the two must agree. The sliver is the one the 60 mm thin tube's frozen
    // refinement ended with (AZ's 200 mm line, row tube-refine): four bore nodes on two lines 6 degrees apart, two of
    // them 5 ulps apart in y, whose floating circumsphere is (2.0, 0.258, 7.62) mm from one corner and (6.65, 0.50, 7.62)
    // mm from another.
    #[test]
    fn a_slivers_badness_does_not_depend_on_its_node_order() {
        let pt = |i: u32| -> V3 {
            let bits: [u64; 3] = match i {
                239 => [0x4000000000000000, 0, 0x401ef7bdef7bdef8],
                6398 => [0x4000000000000000, 0, 0x401e000000000000],
                7307 => [0x3fffd2a2c9aa24d3, 0x3fcae7616f5d5660, 0x401f739ce739ce74],
                _ => [0x3fffd2a2c9aa24d3, 0x3fcae7616f5d5665, 0x401d842108421084],
            };
            bits.map(f64::from_bits)
        };
        let ids = [239, 6398, 7307, 8062];
        let max_edge = Some(2.0 * std::f64::consts::SQRT_2);
        let bound = DEFAULT_RADIUS_EDGE.0.value();
        let want = bad_shape(ids, pt, bound, max_edge);
        for a in 0..4 {
            for b in (0..4).filter(|&b| b != a) {
                for c in (0..4).filter(|&c| c != a && c != b) {
                    let d = 6 - a - b - c;
                    let v = [ids[a], ids[b], ids[c], ids[d]];
                    assert_eq!(bad_shape(v, pt, bound, max_edge), want, "{v:?}");
                }
            }
        }
    }

    use super::*;
    use crate::recover::recover;
    use rumi_mesh::SurfaceMesh;
    use rumi_predicates::{Orientation, orient3d};

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// The regular tetrahedron on four corners of a cube, edge 2 sqrt(2), each face a tag of its own, wound outward.
    fn regular_tet() -> SurfaceMesh {
        let nodes = [(1., 1., 1.), (1., -1., -1.), (-1., 1., -1.), (-1., -1., 1.)];
        let faces = [(0, 1, 2, 3), (0, 1, 3, 2), (0, 2, 3, 1), (1, 2, 3, 0)];
        let boundary = faces
            .iter()
            .map(|&(a, b, c, apex)| {
                let [pa, pb, pc, pd] = [a, b, c, apex].map(|i| nodes[i]);
                let (pa, pb, pc, pd) = (
                    pt(pa.0, pa.1, pa.2),
                    pt(pb.0, pb.1, pb.2),
                    pt(pc.0, pc.1, pc.2),
                    pt(pd.0, pd.1, pd.2),
                );
                // The apex is on the inner side: `Negative` against the outward winding (as `carve` reads it).
                let t = if orient3d(pa, pb, pc, pd) == Orientation::Negative {
                    [a, b, c]
                } else {
                    [a, c, b]
                };
                (format!("f{apex}"), vec![t])
            })
            .collect();
        SurfaceMesh {
            nodes: nodes.iter().map(|&(x, y, z)| pt(x, y, z)).collect(),
            boundary,
            shells: vec![(0..4).map(|i| format!("f{i}")).collect()],
            genus: vec![0],
        }
    }

    /// The prism over the counter-clockwise `ring` (z from 0 to `height`): nodes 0..n the bottom ring, n..2n the top, a face
    /// tag each for the bottom, the top and every side, wound outward. The ring must be convex.
    fn prism_of(ring: &[(f64, f64)], height: f64) -> SurfaceMesh {
        let n = ring.len();
        let mut nodes: Vec<Point3> = ring.iter().map(|&(x, y)| pt(x, y, 0.)).collect();
        nodes.extend(ring.iter().map(|&(x, y)| pt(x, y, height)));
        let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
        boundary.insert(
            "bottom".to_string(),
            (1..n - 1).map(|i| [0, i + 1, i]).collect(),
        );
        boundary.insert(
            "top".to_string(),
            (1..n - 1).map(|i| [n, n + i, n + i + 1]).collect(),
        );
        for i in 0..n {
            let j = (i + 1) % n;
            boundary.insert(format!("side{i}"), vec![[i, j, j + n], [i, j + n, i + n]]);
        }
        let shells = vec![boundary.keys().cloned().collect()];
        SurfaceMesh {
            nodes,
            boundary,
            shells,
            genus: vec![0],
        }
    }

    /// The box `x` by `y` by `z` mm at the origin, a tag to each face: every dihedral is 90 degrees.
    fn box_of(x: f64, y: f64, z: f64) -> SurfaceMesh {
        prism_of(&[(0., 0.), (x, 0.), (x, y), (0., y)], z)
    }

    // oracle: rumi-validate the debug hook accepts the refined box, which `refine` returns checked, and panics with
    // "refined mesh check" once one tet's orientation is inverted
    #[cfg(debug_assertions)]
    #[test]
    fn debug_check_accepts_a_valid_mesh_and_rejects_an_inverted_tet() {
        let r = recover(&box_of(10., 10., 10.), &[]).expect("the box recovers");
        let mesh = refine(&r, DEFAULT_RADIUS_EDGE, None, 10_000)
            .expect("it refines")
            .mesh;
        debug_check(&mesh);
        let mut bad = mesh;
        bad.tets[0].swap(0, 1);
        let caught = std::panic::catch_unwind(|| debug_check(&bad));
        let msg = caught.expect_err("an inverted tet must panic");
        let text = msg
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| msg.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        assert!(text.contains("refined mesh check"), "panic was: {text}");
    }

    // oracle: closed-form every dihedral of a box is 90 degrees, which is not below the spec's 90 degrees, so no segment
    // is acute and the exception is empty (as on the bar)
    #[test]
    fn the_exception_is_empty_on_a_box() {
        let r = recover(&box_of(10., 10., 100.), &[]).expect("the box recovers");
        let refined = refine(&r, DEFAULT_RADIUS_EDGE, None, 10_000).expect("it refines");
        assert!(refined.exception.is_empty());
    }

    // oracle: closed-form the right trapezoid (0, 0), (4, 0), (4, 3), (sqrt(3), 3) has 60 degrees at (0, 0) and 120, 90, 90
    // at the others, so the only acute dihedral segment is the prism edge on (0, 0): nodes 0 and 4. The exception is the
    // tets with a vertex there.
    #[test]
    fn the_exception_holds_the_tets_on_a_sixty_degree_edge() {
        let ring = [(0., 0.), (4., 0.), (4., 3.), (3f64.sqrt(), 3.)];
        let r = recover(&prism_of(&ring, 5.), &[]).expect("the prism recovers");
        let refined = refine(&r, DEFAULT_RADIUS_EDGE, None, 10_000).expect("it refines");
        let on_edge: Vec<usize> = refined
            .mesh
            .tets
            .iter()
            .enumerate()
            .filter(|(_, t)| t.contains(&0) || t.contains(&4))
            .map(|(i, _)| i)
            .collect();
        assert!(!on_edge.is_empty());
        assert_eq!(refined.exception, on_edge);
    }

    // oracle: closed-form the ring (0, 0), (6, 0), (4, 4), (2, 2), (0.279, 4.458) has a reflex vertex P = (2, 2): its edges
    // leave at 45 and 125 degrees, 80 apart, so the solid's angle there is 280 and the in-face vectors form 80 degrees.
    // The wedge is concave, so the prism edge on P (nodes 3 and 8) is not an acute dihedral segment (spec E4-08); the
    // convex 71.6-degree edge on (4, 4) (nodes 2 and 7) still is.
    #[test]
    fn a_concave_wedge_whose_face_vectors_read_acute_is_not_an_exception_segment() {
        let (c, s) = (125f64.to_radians().cos(), 125f64.to_radians().sin());
        let ring = [
            (0., 0.),
            (6., 0.),
            (4., 4.),
            (2., 2.),
            (2. + 3. * c, 2. + 3. * s),
        ];
        let r = recover(&prism_of(&ring, 5.), &[]).expect("the prism recovers");
        let (_, segs) = input_exception(&r);
        assert!(!segs.contains(&[3, 8]), "the concave edge on P: {segs:?}");
        assert!(segs.contains(&[2, 7]), "the convex acute edge: {segs:?}");
    }

    // oracle: closed-form the debug hook asserts constrained_delaunay beside validate; a size bound of 1.5 mm under the box's
    // 2 mm edges forces points, and the refined mesh must still pass both (a debug build panics otherwise)
    #[test]
    fn a_refined_box_passes_the_debug_hook() {
        let r = recover(&box_of(2., 2., 2.), &[]).expect("the box recovers");
        let refined =
            refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(1.5)), 10_000).expect("it refines");
        assert!(!refined.steiner.is_empty());
        assert!(rumi_validate::constrained_delaunay(&refined.mesh).is_pass());
    }

    // oracle: closed-form the cap is checked before a point goes in; the box's 8 nodes at a cap of 8 admit none, and its
    // edges (2 mm and the face diagonals) are over 1 mm
    #[test]
    fn a_box_point_over_the_cap_is_node_cap() {
        let r = recover(&box_of(2., 2., 2.), &[]).expect("the box recovers");
        let e = refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(1.0)), 8).unwrap_err();
        assert_eq!(
            e,
            TetError::NodeCap {
                nodes: 9,
                max_nodes: 8
            }
        );
        let e = refine(&r, DEFAULT_RADIUS_EDGE, None, 7).unwrap_err();
        assert_eq!(
            e,
            TetError::NodeCap {
                nodes: 8,
                max_nodes: 7
            }
        );
    }

    // oracle: closed-form the regular tetrahedron's circumradius over its edge is sqrt(6)/4 = 0.61, under any bound
    // above 2; no face's equatorial ball and no edge's diametral ball holds the opposite vertices
    #[test]
    fn a_regular_tet_needs_no_point() {
        let r = recover(&regular_tet(), &[]).expect("the tetrahedron recovers");
        let refined = refine(&r, DEFAULT_RADIUS_EDGE, None, 4).expect("it refines");
        assert_eq!(refined.mesh.nodes, r.mesh.nodes);
        assert_eq!(refined.mesh.tets.len(), 1);
        assert!(refined.steiner.is_empty());
        assert_eq!(refined.exception, [0]);
    }

    // oracle: closed-form the debug hook asserts constrained_delaunay beside validate; a size bound under the edge
    // 2 sqrt(2) forces points, and the refined mesh must still pass both (a debug build panics otherwise)
    #[test]
    fn a_refined_tet_passes_the_debug_hook() {
        let r = recover(&regular_tet(), &[]).expect("the tetrahedron recovers");
        let refined =
            refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(1.5)), 10_000).expect("it refines");
        assert!(refined.steiner.is_empty());
        assert!(rumi_validate::constrained_delaunay(&refined.mesh).is_pass());
    }

    // oracle: closed-form the cap is checked before a point goes in; 4 nodes at a cap of 4 admit none, and the
    // edge 2 sqrt(2) is over 1 mm
    #[test]
    fn a_point_over_the_cap_is_node_cap() {
        let r = recover(&regular_tet(), &[]).expect("the tetrahedron recovers");
        assert!(refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(1.0)), 4).is_ok());
        let e = refine(&r, DEFAULT_RADIUS_EDGE, None, 3).unwrap_err();
        assert_eq!(
            e,
            TetError::NodeCap {
                nodes: 4,
                max_nodes: 3
            }
        );
    }

    // oracle: closed-form V's bipyramid (rumi-validate/tests/delaunay.rs): the circumsphere of the upper tet
    // contains the lower apex, so the pair's shared face is not locally Delaunay and no wall protects it
    #[test]
    fn a_non_delaunay_pair_is_not_delaunay() {
        let nodes = vec![
            pt(2., 0., 0.),
            pt(-1., 2., 0.),
            pt(-1., -2., 0.),
            pt(0., 0., 1.),
            pt(0., 0., -1.),
        ];
        let tets = vec![[0, 1, 2, 3], [0, 2, 1, 4]];
        for t in &tets {
            let [a, b, c, d] = t.map(|i| nodes[i]);
            assert_eq!(orient3d(a, b, c, d), Orientation::Positive);
        }
        let mut r = recover(&regular_tet(), &[]).expect("the tetrahedron recovers");
        r.mesh = VolumeMesh {
            regions: vec![REGION.to_string(); tets.len()],
            nodes,
            tets,
            ..Default::default()
        };
        let e = refine(&r, DEFAULT_RADIUS_EDGE, None, 100).unwrap_err();
        assert_eq!(e, TetError::NotDelaunay { faces: 1 });
    }

    /// V's bipyramid as a closed surface, one tag per face, wound outward: nodes 0..3 the equator, 3 the top apex, 4 the
    /// bottom apex.
    fn bipyramid() -> SurfaceMesh {
        let nodes = vec![
            pt(2., 0., 0.),
            pt(-1., 2., 0.),
            pt(-1., -2., 0.),
            pt(0., 0., 1.),
            pt(0., 0., -1.),
        ];
        let faces = [
            [0, 1, 3],
            [1, 2, 3],
            [2, 0, 3],
            [1, 0, 4],
            [2, 1, 4],
            [0, 2, 4],
        ];
        SurfaceMesh {
            nodes,
            boundary: faces
                .iter()
                .enumerate()
                .map(|(i, &f)| (format!("f{i}"), vec![f]))
                .collect(),
            shells: vec![(0..6).map(|i| format!("f{i}")).collect()],
            genus: vec![0],
        }
    }

    // oracle: closed-form V's bipyramid (rumi-validate/tests/delaunay.rs): the pair of tets on the equator is not
    // Delaunay (the upper circumsphere holds the lower apex) and the triple around the axis 3-4 is; the 6 faces are
    // walls, so the one flip that restores it is the 2-3 on the equator's face, and the triple refines
    #[test]
    fn a_non_delaunay_pair_is_restored_and_refines() {
        let mut r = recover(&bipyramid(), &[]).expect("the bipyramid recovers");
        assert_eq!(r.mesh.tets.len(), 3, "the Delaunay triple");
        // The pair: the 3-2 flip on the axis.
        let start = r.store.tri.find_edge(3, 4).expect("the axis is an edge");
        assert!(r.store.tri.flip32(start, 3, 4));
        r.mesh.tets = crate::recover::carve(&r.store.tri, &r.store.tris).expect("it carves");
        r.mesh.regions = vec![REGION.to_string(); r.mesh.tets.len()];
        assert_eq!(r.mesh.tets.len(), 2);
        assert_eq!(
            rumi_validate::constrained_delaunay(&r.mesh)
                .violations()
                .len(),
            1
        );
        let mut store = r.store.clone();
        let mut patches = r.patches.clone();
        assert_eq!(
            crate::restore::restore(&mut store, &mut patches),
            crate::restore::Restored { flips: 1, faces: 0 }
        );
        assert_eq!(store.tri.live_count(), 3);
        assert_eq!(patches, r.patches, "no wall changed");
        let refined = refine(&r, DEFAULT_RADIUS_EDGE, None, 100).expect("the triple refines");
        assert!(rumi_validate::constrained_delaunay(&refined.mesh).is_pass());
    }

    // oracle: spec E4-08 Errors: a bound at most 2 or not finite, a non-positive or non-finite size bound
    #[test]
    fn invalid_bounds_are_refused() {
        for v in [2.0, 1.0, f64::NAN, f64::INFINITY] {
            let e = RadiusEdge::new(Ratio::new(v)).unwrap_err();
            assert!(matches!(e, TetError::InvalidBound { .. }), "{v}: {e:?}");
        }
        assert_eq!(
            RadiusEdge::new(Ratio::new(3.0)).map(|b| b.value().value()),
            Ok(3.0)
        );
        let r = recover(&regular_tet(), &[]).expect("the tetrahedron recovers");
        for l in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let e = refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(l)), 100).unwrap_err();
            assert!(matches!(e, TetError::InvalidBound { .. }), "{l}: {e:?}");
        }
    }

    fn driver(r: &crate::Recovered) -> Driver {
        Driver::new(r, DEFAULT_RADIUS_EDGE.value().value(), None, 1000)
    }

    /// A 40 x 40 x 10 mm slab on an octagonal outline (a node every 20 mm). Its top face is given a sliver (14, 20),
    /// (24, 20), (19, 20.2), but `recover` flips it away: the recovered top is Delaunay, with no sliver and no ray that
    /// leaves its patch; the bottom is a fan from its centre. A sliver that survives recovery is `pinned()`.
    fn slab() -> SurfaceMesh {
        slab_of(10.)
    }

    /// `slab`, `height` mm thick.
    fn slab_of(height: f64) -> SurfaceMesh {
        let ring = [
            (0., 0.),
            (20., 0.),
            (40., 0.),
            (40., 20.),
            (40., 40.),
            (20., 40.),
            (0., 40.),
            (0., 20.),
        ];
        // Nodes: the ring at z = 0 (0..8), the ring at z = 10 (8..16), the bottom centre (16), the sliver's corners (17..20).
        let mut nodes: Vec<Point3> = ring.iter().map(|&(x, y)| pt(x, y, 0.)).collect();
        nodes.extend(ring.iter().map(|&(x, y)| pt(x, y, height)));
        nodes.push(pt(20., 20., 0.));
        nodes.extend([(14., 20.), (24., 20.), (19., 20.2)].map(|(x, y)| pt(x, y, height)));
        let b = |i: usize| i + 8;
        let (q1, q2, q3) = (17, 18, 19);
        let top = [
            [b(0), b(1), q1],
            [b(1), q2, q1],
            [b(1), b(2), q2],
            [b(2), b(3), q2],
            [b(3), q3, q2],
            [b(3), b(4), q3],
            [b(4), b(5), q3],
            [b(5), q1, q3],
            [b(5), b(6), q1],
            [b(6), b(7), q1],
            [b(7), b(0), q1],
            [q1, q2, q3],
        ]
        .map(|t| {
            let [a, bb, c] = t.map(|i| xy(&nodes[i]));
            if (bb.0 - a.0) * (c.1 - a.1) - (bb.1 - a.1) * (c.0 - a.0) > 0. {
                t
            } else {
                [t[0], t[2], t[1]]
            }
        });
        let bottom: Vec<[usize; 3]> = (0..8).map(|i| [16, (i + 1) % 8, i]).collect();
        let mut side = Vec::new();
        for i in 0..8 {
            let j = (i + 1) % 8;
            side.push([i, j, j + 8]);
            side.push([i, j + 8, i + 8]);
        }
        SurfaceMesh {
            nodes,
            boundary: [
                ("top".to_string(), top.to_vec()),
                ("bottom".to_string(), bottom),
                ("side".to_string(), side),
            ]
            .into(),
            shells: vec![vec![
                "top".to_string(),
                "bottom".to_string(),
                "side".to_string(),
            ]],
            genus: vec![0],
        }
    }

    fn xy(q: &Point3) -> (f64, f64) {
        (q.x.value(), q.y.value())
    }

    /// The patch triangle of `tag` whose nodes are at these (x, y).
    fn triangle_at(r: &crate::Recovered, tag: &str, at: [(f64, f64); 3]) -> [u32; 3] {
        let patch = r.patches.iter().find(|p| p.tag == tag).expect("a patch");
        patch
            .triangles
            .iter()
            .map(|t| sorted3(t.map(|i| i as u32)))
            .find(|t| {
                at.iter()
                    .all(|&a| t.iter().any(|&v| xy(&r.mesh.nodes[v as usize]) == a))
            })
            .expect("the triangle")
    }

    // oracle: closed-form: the sliver (20, 0), (24, 20), (19, 20.2) has its longest edge (20, 0)-(24, 20), an interior edge
    // of the top face, with midpoint (22, 10, 10). When the ray from its centroid crosses the outline subsegment
    // (40, 20)-(40, 40), which is not an edge of the sliver, the sliver's longest edge is split there (an edge split, in
    // the sliver and its neighbour), not the subsegment it does not touch.
    #[test]
    fn a_sliver_whose_ray_crosses_a_subsegment_that_is_not_its_edge_splits_its_longest_edge() {
        let s = slab();
        let r = recover(&s, &[]).expect("the slab recovers");
        assert!(r.steiner.is_empty(), "the fixture needs no Steiner point");
        let mut d = driver(&r);
        let f = triangle_at(&r, "top", [(20., 0.), (24., 20.), (19., 20.2)]);
        let crossed = [11, 12]; // the outline subsegment (40, 20)-(40, 40) at z = 10
        let segs = d.c.segs.clone();
        assert!(!f.contains(&crossed[0]) || !f.contains(&crossed[1]));
        assert!(d.split_crossed(f, crossed).expect("it splits"));
        assert_eq!(d.steiner.len(), 1);
        assert_eq!(d.steiner[0].at, pt(22., 10., 10.));
        assert_eq!(d.steiner[0].tag, "top");
        assert!(
            segs.iter().all(|s| d.c.segs.contains(s)),
            "a subsegment was split"
        );
    }

    // oracle: property: the kept sets are what a rebuild from the patches and the walls gives. The slab's outline
    // subsegments are split, then the subfacets (circumcentre, then edge splits), and after each split the subsegments
    // `Driver` keeps equal `Complex::subsegments` and its wall set equals every triangle of the store.
    #[test]
    fn the_kept_subsegment_and_wall_sets_equal_a_rebuild_after_boundary_splits() {
        let r = recover(&slab(), &[]).expect("the slab recovers");
        let mut d = driver(&r);
        let rebuilt = |d: &Driver| -> FastSet<[u32; 3]> {
            d.c.store.tris.iter().map(|&t| sorted3(t)).collect()
        };
        let mut segs: Vec<[u32; 2]> = d.c.segs.iter().copied().collect();
        segs.sort_unstable();
        let mut splits = 0;
        for s in segs.into_iter().step_by(3).take(5) {
            splits += usize::from(d.split_seg(s).expect("it splits"));
            assert_eq!(d.c.segs, d.c.subsegments());
            assert_eq!(d.c.walls, rebuilt(&d));
        }
        for _ in 0..6 {
            let mut walls: Vec<[u32; 3]> = d.c.walls.iter().copied().collect();
            walls.sort_unstable();
            let f = walls[walls.len() / 2];
            splits += usize::from(d.split_facet(f, 1).expect("it splits"));
            assert_eq!(d.c.segs, d.c.subsegments());
            assert_eq!(d.c.walls, rebuilt(&d));
        }
        assert!(splits >= 6, "the fixture splits {splits} times");
    }

    fn pinned() -> SurfaceMesh {
        pinned_at(0.3)
    }

    /// `pinned`, with the apex of the sliver at height `h`.
    fn pinned_at(h: f64) -> SurfaceMesh {
        let ring = [(-8., -0.1), (10., 0.), (5., h), (0., 0.)];
        let mut nodes: Vec<Point3> = ring.iter().map(|&(x, y)| pt(x, y, 0.)).collect();
        nodes.extend(ring.iter().map(|&(x, y)| pt(x, y, 10.)));
        let mut side = Vec::new();
        for i in 0..4 {
            let j = (i + 1) % 4;
            side.push([i, j, j + 4]);
            side.push([i, j + 4, i + 4]);
        }
        SurfaceMesh {
            nodes,
            boundary: [
                ("top".to_string(), vec![[7, 5, 6], [7, 4, 5]]),
                ("bottom".to_string(), vec![[0, 3, 1], [1, 3, 2]]),
                ("side".to_string(), side),
            ]
            .into(),
            shells: vec![vec![
                "top".to_string(),
                "bottom".to_string(),
                "side".to_string(),
            ]],
            genus: vec![0],
        }
    }

    // oracle: closed-form: ABC = (0, 0), (10, 0), (5, 0.3) has its longest edge AB, an interior edge of the top face with
    // midpoint M = (5, 0, 10). Its circumcentre (5, -41.5) lies beyond BD = (10, 0)-(-8, -0.1), an outline subsegment
    // that is not an edge of ABC and that the ray from its centroid crosses first. M is inside the diametral ball of BD
    // (centre (1, -0.05), radius 9.0, distance 4.0), so the edge split is refused for that subsegment, which is split at
    // (1, -0.05, 10) instead.
    #[test]
    fn a_recovered_sliver_reaches_the_non_edge_split_through_outline_crossing() {
        let r = recover(&pinned(), &[]).expect("the prism recovers");
        assert!(r.steiner.is_empty(), "the fixture needs no Steiner point");
        let mut d = driver(&r);
        let f = triangle_at(&r, "top", [(0., 0.), (10., 0.), (5., 0.3)]);
        let s = d.outline_crossing(f).expect("the ray leaves the patch");
        assert!(
            !s.iter().all(|v| f.contains(v)),
            "{s:?} is an edge of {f:?}"
        );
        assert!(d.split_facet(f, 0).expect("it splits"));
        assert_eq!(d.steiner.len(), 1);
        assert_eq!(d.steiner[0].at, pt(1., -0.05, 10.));
        assert_eq!(d.steiner[0].tag, "side");
    }

    // oracle: closed-form: ABC = (0, 0), (10, 0), (5, 3) has its circumcentre (5, -8/3) and circumradius 17/3, so the
    // circumcentre is 2.65 mm from the subsegment BD = (10, 0)-(-8, -0.1), under FACET_SEGMENT_RATIO x 17/3 = 4.0:
    // the edge split's refusal into BD does not split BD. With the apex at 0.3 the circumcentre is 41.4 from BD,
    // over the bound (41.5 x ratio = 29.3), and BD splits (the test above).
    #[test]
    fn a_circumcentre_within_the_ratio_of_a_subsegment_does_not_split_it() {
        let r = recover(&pinned_at(3.), &[]).expect("the prism recovers");
        assert!(r.steiner.is_empty(), "the fixture needs no Steiner point");
        let mut d = driver(&r);
        let f = triangle_at(&r, "top", [(0., 0.), (10., 0.), (5., 3.)]);
        let before = d.c.store.tri.points.len();
        assert!(!d.split_facet(f, 0).expect("it is refused"));
        assert_eq!(d.c.store.tri.points.len(), before);
        assert!(d.steiner.is_empty());
    }

    // oracle: closed-form: the slab's recovered faces are Delaunay in the plane, so no vertex is in the equatorial ball of
    // any wall (no tet has an apex inside one); a blocked set of such walls (what the unseen fallback of the on-wall
    // insertion makes of every wall in a cavity) splits none of them.
    #[test]
    fn a_blocked_split_splits_only_the_walls_the_point_encroaches() {
        let s = slab();
        let r = recover(&s, &[]).expect("the slab recovers");
        let mut d = driver(&r);
        let mut walls: Vec<[u32; 3]> = d.c.walls.iter().copied().collect();
        walls.sort_unstable();
        assert!(walls.iter().all(|&f| !d.facet_encroached(f)));
        let before = d.c.store.tri.points.len();
        assert!(!d.split_walls(walls).expect("it splits none"));
        assert_eq!(d.c.store.tri.points.len(), before);
        assert!(d.steiner.is_empty());
    }

    // oracle: closed-form: in a 1 mm slab, the top triangle (20, 0), (24, 20), (19, 20.2) spans about 20 mm, so the bottom
    // vertices lie inside its equatorial ball (radius over 10 mm, 1 mm off its plane); the top triangle (20, 40),
    // (24, 20), (19, 20.2) beside it has none. A blocked set of both splits the first only: one Steiner point, on the
    // top face at z = 1.
    #[test]
    fn a_blocked_split_encroaching_one_of_two_walls_splits_that_one() {
        let r = recover(&slab_of(1.), &[]).expect("the slab recovers");
        let mut d = driver(&r);
        let hit = triangle_at(&r, "top", [(20., 0.), (24., 20.), (19., 20.2)]);
        let spared = triangle_at(&r, "top", [(20., 40.), (24., 20.), (19., 20.2)]);
        assert!(d.c.walls.contains(&hit) && d.facet_encroached(hit));
        assert!(d.c.walls.contains(&spared) && !d.facet_encroached(spared));
        assert!(d.split_walls(vec![hit, spared]).expect("it splits"));
        assert_eq!(d.steiner.len(), 1);
        assert_eq!(d.steiner[0].tag, "top");
        assert_eq!(d.steiner[0].at.z, Length::new(1.));
        assert!(!d.c.walls.contains(&hit));
        assert!(d.c.walls.contains(&spared));
    }

    // oracle: closed-form: the square (0, 0), (4, 0), (4, 4), (0, 4): the segment from (2, 2) to (6, 6) leaves it exactly at
    // the corner (4, 4), where it meets both subsegments that end there (no first crossing, so none); the segment from
    // (2, 1) to (6, 1) crosses the edge x = 4 at (4, 1).
    #[test]
    fn a_ray_through_an_outline_node_crosses_no_subsegment() {
        let corners = [[0., 0., 0.], [4., 0., 0.], [4., 4., 0.], [0., 4., 0.]];
        let edges: Vec<([u32; 2], V3, V3)> = (0..4)
            .map(|i| {
                let j = (i + 1) % 4;
                ([i as u32, j as u32], corners[i], corners[j])
            })
            .collect();
        assert_eq!(first_crossing([2., 2., 0.], [6., 6., 0.], &edges), None);
        assert_eq!(
            first_crossing([2., 1., 0.], [6., 1., 0.], &edges),
            Some([1, 2])
        );
    }

    // oracle: closed-form: the 2 mm box's edges are 2 mm and its faces' diagonals 2 sqrt(2): over a 1 mm size bound its
    // tets are bad (its dihedrals are 90 degrees, so its exception is empty), so a driver that has run nothing is not
    // finished; the regular tetrahedron (all-exception under the spec's rule) is, with a 1 mm bound too; with no size
    // bound (ratio 0.61 under the bound) it is
    #[test]
    fn the_final_check_refuses_a_result_with_a_bad_interior_tet() {
        let b = recover(&box_of(2., 2., 2.), &[]).expect("the box recovers");
        let mut d = Driver::new(&b, DEFAULT_RADIUS_EDGE.value().value(), Some(1.0), 1000);
        assert!(matches!(d.finished(), Err(TetError::InvalidSurface { .. })));
        let r = recover(&regular_tet(), &[]).expect("the tetrahedron recovers");
        let mut d = Driver::new(&r, DEFAULT_RADIUS_EDGE.value().value(), Some(1.0), 1000);
        assert_eq!(d.finished(), Ok(()));
        assert_eq!(driver(&r).finished(), Ok(()));
    }

    // oracle: closed-form: the hex prism's ring (+-10, 0), (+-5, +-8.75) is dyadic, so every midpoint is exact; a debug run
    // of the queue used to panic on `orient3d`'s precondition at 89 nodes (an on-wall split of a rounding-flat sliver
    // built an inverted tet, CR #2009). Now that split is refused and diverted, so it refines to 120 nodes and every
    // finite tet of the store stays positive after each split.
    #[test]
    fn the_exact_hex_prism_refines_past_89_nodes_with_every_tet_positive() {
        let ring = [
            (10.0, 0.0),
            (5.0, 8.75),
            (-5.0, 8.75),
            (-10.0, 0.0),
            (-5.0, -8.75),
            (5.0, -8.75),
        ];
        let r = recover(&prism_of(&ring, 10.), &[]).expect("the hex prism recovers");
        let mut input = r.clone();
        restore(&mut input.store, &mut input.patches);
        let mut d = Driver::new(&input, DEFAULT_RADIUS_EDGE.value().value(), Some(5.), 2000);
        d.seed();
        while d.c.store.tri.points.len() < 120 && d.step().expect("the prism refines") {
            let tri = &d.c.store.tri;
            for t in tri.tets.iter().filter(|t| !t.is_ghost()) {
                let [a, b, c, e] = t.v.map(|i| tri.points[i as usize]);
                assert_eq!(orient3d(a, b, c, e), Orientation::Positive, "{:?}", t.v);
            }
        }
        assert!(d.c.store.tri.points.len() >= 120);
    }

    // oracle: closed-form a patch is a set of distinct triangles, so no two of its triangles share a node triple. On the
    // exact hex prism the first `flatten` after the Steiner node 63 flipped a patch edge whose quad was reflex at 63 and
    // wrote a reversed copy of a triangle beside it (#2141); a flip only of a strictly convex quad cannot.
    #[test]
    fn a_flatten_flip_never_duplicates_a_patch_triangle_on_the_exact_hex_prism() {
        let ring = [
            (10.0, 0.0),
            (5.0, 8.75),
            (-5.0, 8.75),
            (-10.0, 0.0),
            (-5.0, -8.75),
            (5.0, -8.75),
        ];
        let r = recover(&prism_of(&ring, 10.), &[]).expect("the hex prism recovers");
        let mut input = r.clone();
        restore(&mut input.store, &mut input.patches);
        let mut d = Driver::new(&input, DEFAULT_RADIUS_EDGE.value().value(), Some(5.), 2000);
        d.seed();
        while d.c.store.tri.points.len() < 100 && d.step().expect("the prism refines") {
            for p in &d.c.patches {
                let keys: HashSet<[u32; 3]> = p
                    .triangles
                    .iter()
                    .map(|t| sorted3(t.map(|v| v as u32)))
                    .collect();
                assert_eq!(
                    keys.len(),
                    p.triangles.len(),
                    "patch {} has a duplicate triangle",
                    p.tag
                );
            }
        }
    }

    /// A prism over the quadrilateral (0, 0), (10, 0), (9, 4), (1, 3) mm, 1 mm high. Its bottom is two single-triangle
    /// patches of one tag on the diagonal 0-2, with the corner 2 at z = 0.05 so the quad is bent (the bottom hull's
    /// diagonal is 1-3); its top is two triangles on the diagonal 4-6 and its sides are one patch.
    fn bent_prism() -> SurfaceMesh {
        let q = [(0., 0.), (10., 0.), (9., 4.), (1., 3.)];
        let mut nodes: Vec<Point3> = q
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| pt(x, y, if i == 2 { 0.05 } else { 0. }))
            .collect();
        nodes.extend(q.iter().map(|&(x, y)| pt(x, y, 1.)));
        let mut side = Vec::new();
        for i in 0..4 {
            let j = (i + 1) % 4;
            side.push([i, j, j + 4]);
            side.push([i, j + 4, i + 4]);
        }
        SurfaceMesh {
            nodes,
            boundary: [
                ("top".to_string(), vec![[4, 5, 6], [4, 6, 7]]),
                ("bottom".to_string(), vec![[0, 2, 1], [0, 3, 2]]),
                ("side".to_string(), side),
            ]
            .into(),
            shells: vec![vec!["top".into(), "bottom".into(), "side".into()]],
            genus: vec![0],
        }
    }

    // oracle: property: CR #1950's same-tag diagonal swap (restore.rs) changes a patch outline, so a `flatten` that
    // swaps one leaves the kept sets stale unless they are rebuilt. `recover` leaves the bent bottom's two walls on the
    // diagonal 0-2 with one face that is not locally Delaunay; the split of the side edge 0-4 makes `flatten` flip in
    // the top, whose `settle` swaps the bottom's diagonal to 1-3. The subsegments equal a rebuild, the exception's
    // subsegments are among them, and the planes of the two swapped patches are those of their new triangles.
    #[test]
    fn the_kept_sets_equal_a_rebuild_after_a_same_tag_diagonal_swap() {
        let r = recover(&bent_prism(), &[]).expect("the prism recovers");
        let mut d = driver(&r);
        let bottom: Vec<usize> = (0..d.c.patches.len())
            .filter(|&i| d.c.patches[i].tag == "bottom")
            .collect();
        let has = |d: &Driver, e: [u32; 2]| d.c.subsegments().contains(&e);
        assert!(has(&d, [0, 2]) && !has(&d, [1, 3]), "the diagonal 0-2");
        assert!(d.split_seg([0, 4]).expect("it splits"));
        assert!(
            has(&d, [1, 3]) && !has(&d, [0, 2]),
            "the fixture's flatten swaps the bottom's diagonal"
        );
        assert_eq!(d.c.segs, d.c.subsegments());
        assert!(d.exc_segs.is_subset(&d.c.segs));
        for i in bottom {
            assert_eq!(d.c.planes[i], d.c.input_plane(i));
        }
    }

    // oracle: property: a same-tag diagonal swap in `committed` never removes an exception subsegment, so `exc_segs`
    // changes only by the split edge's own remap (spec E4-08), and every subsegment the split and swap removed other
    // than the split edge is outside it.
    #[test]
    fn a_same_tag_diagonal_swap_leaves_the_exception_subsegments_to_the_split_remap() {
        let r = recover(&bent_prism(), &[]).expect("the prism recovers");
        let mut d = driver(&r);
        let exc_before = d.exc_segs.clone();
        let segs_before = d.c.segs.clone();
        assert!(d.split_seg([0, 4]).expect("it splits"));
        assert!(d.c.subsegments().contains(&[1, 3]), "the diagonal swapped");
        let x = (d.c.store.tri.points.len() - 1) as u32;
        let halves = [[0, x], [4, x]];
        let mut expected = exc_before.clone();
        if expected.remove(&[0, 4]) {
            expected.extend(halves);
        }
        assert_eq!(d.exc_segs, expected);
        for e in segs_before.difference(&d.c.segs).filter(|e| **e != [0, 4]) {
            assert!(!d.exc_segs.contains(e));
        }
    }

    // oracle: property: after a split that makes the same-tag diagonal swap, every queue step on the bent prism keeps
    // the kept subsegments equal to a rebuild and the exception subsegments among them (a swap never removes one).
    #[test]
    fn every_step_of_the_bent_prism_keeps_the_exception_inside_the_subsegments() {
        let r = recover(&bent_prism(), &[]).expect("the prism recovers");
        let mut d = driver(&r);
        assert!(d.split_seg([0, 4]).expect("it splits"));
        assert!(d.c.subsegments().contains(&[1, 3]), "the diagonal swapped");
        d.seed();
        let mut steps = 0;
        while d.step().expect("the step succeeds") {
            steps += 1;
            assert_eq!(d.c.segs, d.c.subsegments(), "step {steps}");
            assert!(d.exc_segs.is_subset(&d.c.segs), "step {steps}");
        }
        assert!(steps > 0);
    }

    /// The surface in `fixtures/repro/<name>.txt` (`n`, `t` and `s` lines; `tests/surface/mod.rs`' `read_dump`).
    fn repro_dump(name: &str) -> SurfaceMesh {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/repro")
            .join(format!("{name}.txt"));
        let text = std::fs::read_to_string(&path).unwrap();
        let mut s = SurfaceMesh::default();
        for line in text.lines() {
            let w: Vec<&str> = line.split(' ').collect();
            let bits =
                |i: usize| Length::new(f64::from_bits(u64::from_str_radix(w[i], 16).unwrap()));
            match w[0] {
                "n" => s.nodes.push(Point3 {
                    x: bits(1),
                    y: bits(2),
                    z: bits(3),
                }),
                "t" => s
                    .boundary
                    .entry(w[1].to_string())
                    .or_default()
                    .push([2, 3, 4].map(|i| w[i].parse().unwrap())),
                "s" => {
                    s.genus.push(w[1].parse().unwrap());
                    s.shells
                        .push(w[2..].iter().map(|t| t.to_string()).collect());
                }
                other => panic!("{name}: line kind {other:?}"),
            }
        }
        s
    }

    /// Given triplet-2816 recovered with its split rounds and restored, and the circumcentre of its tet
    /// [1228, 3293, 3580, 4723] (the frozen driver's first point at 5 mm sqrt 2), whose cavity spans the reflex wedge
    /// of walls on the subsegment 6-4721; when it is inserted with `keep_delaunay`, then it is refused with no wall
    /// named and the store is unchanged bit for bit; when it is inserted without, then it goes in and the mesh is not
    /// constrained Delaunay (split point 4722 strictly inside the circumsphere across the new face 6-4721-p).
    /// oracle: fixture fixtures/repro/triplet-2816.txt; property spec E4-09 as amended by CR #3223 (a refused insertion
    /// changes nothing; the refusal keeps the frozen driver's output constrained Delaunay, `rumi_validate`)
    #[test]
    fn an_insertion_that_breaks_a_new_face_is_refused_and_changes_nothing() {
        let surface = repro_dump("triplet-2816");
        // The splits of the rounds before the pinning rule (CR #3419, ADR-0091), which made this tet: 1 in the first and 2 in the second.
        let rounds: [&[[u32; 2]]; 2] = [&[[6, 1001]], &[[6, 1186], [6, 1228]]];
        let r = crate::split::recover_with_splits(&surface, &rounds);
        let (input, _) = restored(&r, usize::MAX).unwrap();
        let c = Complex::new(&input);
        let key = [1228, 3293, 3580, 4723];
        let id = c
            .store
            .tri
            .tets
            .iter()
            .position(|t| !t.is_ghost() && sorted4(t.v) == key)
            .expect("the tet") as TetId;
        let (centre, _) = circumsphere(key.map(|v| xyz(&c.store.tri.points[v as usize]))).unwrap();
        let at = point(centre);

        let mut kept = c.clone();
        let before = format!("{:?}", kept.store);
        let got = kept.store.insert_walled_with(
            at,
            id,
            &kept.segs,
            &kept.walls,
            &mut Changed::default(),
            true,
        );
        assert_eq!(
            got,
            Walled::Refused(crate::constrained::Encroached::default())
        );
        assert!(
            format!("{:?}", kept.store) == before,
            "a refused insertion changed the store"
        );

        let mut plain = c.clone();
        let got = plain.store.insert_walled_with(
            at,
            id,
            &plain.segs,
            &plain.walls,
            &mut Changed::default(),
            false,
        );
        assert!(matches!(got, Walled::Inserted(_)), "{got:?}");
        let mut d = Driver::new(
            &input,
            DEFAULT_RADIUS_EDGE.value().value(),
            None,
            usize::MAX,
        );
        d.c = plain;
        let mesh = carved(&d).unwrap();
        assert!(
            !rumi_validate::constrained_delaunay(&mesh).is_pass(),
            "the plain insertion kept the mesh Delaunay"
        );
    }
}
