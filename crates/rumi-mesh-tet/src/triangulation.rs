//! The tet store of the Delaunay core (E4-06, plan #1220): tets with facet adjacency, an infinite vertex,
//! and the ghost tets that close the hull.
//!
//! A finite tet `[a, b, c, d]` is positively oriented (`orient3d(a, b, c, d)` `Positive`). A ghost tet is
//! `[a, b, c, INFINITE]` with `(a, b, c)` wound outward (the spec's step 2): `orient3d(a, b, c, x)` is `Negative`
//! for the live vertex `x` behind it and `Positive` for a point outside the hull. Every tet has four
//! vertex slots and four neighbour slots. `adj[i]` is the tet across the facet opposite slot `i`. Every
//! facet has two sides: the ghost shell makes the hull's outer side a tet like any other.

use std::collections::HashMap;

use rumi_core::Point3;
use rumi_predicates::{Orientation, insphere_sos, orient3d};

use crate::TetError;
use crate::locate::locate_within;

/// The vertex id of the point at infinity.
pub(crate) const INFINITE: u32 = u32::MAX;

/// A tet id; an index into [`Triangulation::tets`].
pub(crate) type TetId = u32;

/// One tet, finite or ghost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tet {
    /// Vertex ids; [`INFINITE`] in at most one slot.
    pub(crate) v: [u32; 4],
    /// `adj[i]` is the tet sharing the facet opposite `v[i]`.
    pub(crate) adj: [TetId; 4],
}

impl Tet {
    /// Whether this tet has the infinite vertex.
    pub(crate) fn is_ghost(&self) -> bool {
        self.v.contains(&INFINITE)
    }

    /// Repoints every neighbour slot equal to `old` at `new`: the tet that was `old` now lives at `new`.
    pub(crate) fn replace_adj(&mut self, old: TetId, new: TetId) {
        for a in &mut self.adj {
            if *a == old {
                *a = new;
            }
        }
    }

    /// The facet opposite slot `i`, as a sorted key.
    fn facet_key(&self, i: usize) -> [u32; 3] {
        let mut k = [0; 3];
        let mut n = 0;
        for (j, &v) in self.v.iter().enumerate() {
            if j != i {
                k[n] = v;
                n += 1;
            }
        }
        k.sort_unstable();
        k
    }
}

/// The tets over a point list, with the ghost shell around them.
#[derive(Debug, Clone)]
pub(crate) struct Triangulation {
    pub(crate) points: Vec<Point3>,
    pub(crate) tets: Vec<Tet>,
    /// The last finite tet of the latest insertion (spec E4-06 step 6): where the next point's walk starts.
    pub(crate) last: TetId,
    /// Per tet slot: the insertion number that last put it in a cavity. Grown with `tets`, never cleared.
    stamp: Vec<u32>,
    /// The latest insertion's number; 0 is no insertion, so a fresh stamp never matches.
    insertions: u32,
    /// When set, every flip's writes are logged here (row restore-flatten: the restoring step reads the tets a flip
    /// changed instead of scanning every tet).
    pub(crate) changes: Option<Changes>,
}

/// The tet slots the flips wrote since the log was set: a slot whose vertices or neighbours were written (a new tet, an
/// outside neighbour relinked, a slot a compaction filled, a neighbour of a moved tet) or that a compaction freed, and
/// each compaction move `(from, to)` in order.
#[derive(Debug, Clone, Default)]
pub(crate) struct Changes {
    pub(crate) touched: Vec<TetId>,
    pub(crate) moved: Vec<(TetId, TetId)>,
}

#[cfg(test)]
fn other3(v: [u32; 4], i: usize) -> [u32; 3] {
    let r: Vec<u32> = (0..4).filter(|&j| j != i).map(|j| v[j]).collect();
    [r[0], r[1], r[2]]
}

impl Triangulation {
    /// A store over `points` from finite tets (each made `Positive`), closed by a ghost on every facet used once.
    #[cfg(test)]
    pub(crate) fn from_tets(points: &[Point3], finite: &[[u32; 4]]) -> Self {
        let mut tets: Vec<Tet> = Vec::new();
        for &v in finite {
            let v = match orient3d(
                points[v[0] as usize],
                points[v[1] as usize],
                points[v[2] as usize],
                points[v[3] as usize],
            ) {
                Orientation::Negative => [v[0], v[2], v[1], v[3]],
                _ => v,
            };
            tets.push(Tet {
                v,
                adj: [TetId::MAX; 4],
            });
        }
        let key = |mut f: [u32; 3]| {
            f.sort_unstable();
            f
        };
        let mut uses: HashMap<[u32; 3], usize> = HashMap::new();
        for t in &tets {
            for i in 0..4 {
                *uses.entry(key(other3(t.v, i))).or_default() += 1;
            }
        }
        let mut ghosts = Vec::new();
        for t in &tets {
            for i in 0..4 {
                if uses[&key(other3(t.v, i))] == 1 {
                    // Wound outward: v[i] on the negative side.
                    let r = other3(t.v, i);
                    let p = |n: u32| points[n as usize];
                    let f = if orient3d(p(r[0]), p(r[1]), p(r[2]), p(t.v[i]))
                        == Orientation::Negative
                    {
                        r
                    } else {
                        [r[0], r[2], r[1]]
                    };
                    ghosts.push(Tet {
                        v: [f[0], f[1], f[2], INFINITE],
                        adj: [TetId::MAX; 4],
                    });
                }
            }
        }
        tets.extend(ghosts);
        let mut open: HashMap<[u32; 3], (usize, usize)> = HashMap::new();
        for id in 0..tets.len() {
            for i in 0..4 {
                let k = key(other3(tets[id].v, i));
                if let Some((o, j)) = open.remove(&k) {
                    tets[id].adj[i] = o as TetId;
                    tets[o].adj[j] = id as TetId;
                } else {
                    open.insert(k, (id, i));
                }
            }
        }
        assert!(open.is_empty(), "the tets close up");
        let n = tets.len();
        Triangulation {
            points: points.to_vec(),
            tets,
            last: 0,
            stamp: vec![0; n],
            insertions: 0,
            changes: None,
        }
    }

    /// The triangulation of the first four points: one live tet and four ghost tets.
    ///
    /// `None` if there are not exactly four points, or they are coplanar (`orient3d` `Zero`).
    pub(crate) fn from_first_tet(points: &[Point3]) -> Option<Self> {
        if points.len() != 4 {
            return None;
        }
        Self::from_seed(points, [0, 1, 2, 3])
    }

    /// The triangulation whose first tet is `seed`, four indices into `points`. The store holds all of
    /// `points` from the start, so vertex id `i` is `points[i]`; the other points are inserted with
    /// [`Self::insert_at`]. `None` if the seed is coplanar (`orient3d` `Zero`).
    pub(crate) fn from_seed(points: &[Point3], seed: [usize; 4]) -> Option<Self> {
        let s = seed.map(|i| i as u32);
        let [a, b, c, d] = seed.map(|i| points[i]);
        let v = match orient3d(a, b, c, d) {
            Orientation::Positive => [s[0], s[1], s[2], s[3]],
            Orientation::Negative => [s[0], s[1], s[3], s[2]],
            Orientation::Zero => return None,
        };
        let none = TetId::MAX;
        let mut tets = vec![Tet { v, adj: [none; 4] }];
        for i in 0..4 {
            // The facet opposite slot i, wound outward (the live vertex v[i] on its negative side), INF last.
            let rest: Vec<u32> = (0..4).filter(|&j| j != i).map(|j| v[j]).collect();
            // (rest, v[i]) is an even permutation of v exactly when 3 - i is even, i.e. v[i] is then positive.
            let g = if (3 - i) % 2 == 0 {
                [rest[0], rest[2], rest[1], INFINITE]
            } else {
                [rest[0], rest[1], rest[2], INFINITE]
            };
            tets.push(Tet {
                v: g,
                adj: [none; 4],
            });
        }
        let mut t = Self {
            points: points.to_vec(),
            tets,
            last: 0,
            stamp: Vec::new(),
            insertions: 0,
            changes: None,
        };
        let ids: Vec<TetId> = (0..t.tets.len() as TetId).collect();
        t.link(&ids, None);
        Some(t)
    }

    /// Set `adj` between the tets `ids` by matching sorted facet keys. A facet opposite the vertex
    /// `skip` is left alone: for `insert` it is the facet already joined to the outside.
    fn link(&mut self, ids: &[TetId], skip: Option<u32>) {
        let mut open: HashMap<[u32; 3], (TetId, usize)> = HashMap::new();
        for &id in ids {
            for i in 0..4 {
                if Some(self.tets[id as usize].v[i]) == skip {
                    continue;
                }
                let key = self.tets[id as usize].facet_key(i);
                if let Some((other, j)) = open.remove(&key) {
                    self.tets[id as usize].adj[i] = other;
                    self.tets[other as usize].adj[j] = id;
                } else {
                    open.insert(key, (id, i));
                }
            }
        }
    }

    /// Insert `p` by Bowyer-Watson: the cavity is every tet that conflicts with `p` (a finite tet whose
    /// circumsphere holds `p`, a ghost tet whose facet has `p` strictly outside), and each boundary facet
    /// of the cavity is joined to `p` in a new tet. The ghost shell stays closed. The walk from `last`
    /// finds the first conflicting tet. A `Zero` predicate is resolved by `insphere_sos`, ordered by input index.
    #[cfg(test)]
    pub(crate) fn insert(&mut self, p: Point3) {
        let x = self.points.len() as u32;
        self.points.push(p);
        self.insert_at(x);
    }

    /// [`Self::insert_at_within`] with the default limit.
    #[cfg(test)]
    pub(crate) fn insert_at(&mut self, x: u32) {
        self.insert_at_within(x, crate::DEFAULT_SEARCH_STEPS_PER_TET)
            .expect("a walk that ends");
    }

    /// Insert the point already stored as vertex `x`, by Bowyer-Watson: the cavity is every tet that conflicts with it (a finite tet
    /// whose circumsphere holds it, a ghost tet whose facet has it strictly outside), and each boundary facet of the cavity is
    /// joined to it in a new tet. The ghost shell stays closed. The walk from `last` finds the first conflicting tet, in at most `limit` steps for each
    /// tet stored ([`TetError::Circling`], with nothing inserted). A `Zero` predicate is resolved by `insphere_sos`, ordered by input index.
    pub(crate) fn insert_at_within(&mut self, x: u32, limit: u32) -> Result<(), TetError> {
        let p = self.points[x as usize];
        // The tet the walk returns holds `p` (or is the ghost facing it), so it conflicts.
        let seed = locate_within(&self.points, &self.tets, self.last, p, limit)?;
        debug_assert!(
            self.conflicts(seed, p, x),
            "walk seed {seed} does not conflict with point {x}: a Zero predicate is resolved by insphere_sos"
        );
        // Flood the cavity through adjacency.
        self.insertions += 1;
        let now = self.insertions;
        if self.stamp.len() < self.tets.len() {
            self.stamp.resize(self.tets.len(), 0);
        }
        let mut cavity = vec![seed];
        self.stamp[seed as usize] = now;
        let mut k = 0;
        while k < cavity.len() {
            let t = self.tets[cavity[k] as usize];
            k += 1;
            for n in t.adj {
                if self.stamp[n as usize] != now && self.conflicts(n, p, x) {
                    self.stamp[n as usize] = now;
                    cavity.push(n);
                }
            }
        }
        // The boundary: (cavity tet, slot, outside tet, outside tet's slot back).
        let mut boundary = Vec::new();
        for &t in &cavity {
            for i in 0..4 {
                let n = self.tets[t as usize].adj[i];
                if self.stamp[n as usize] != now {
                    let j = (0..4)
                        .find(|&j| self.tets[n as usize].adj[j] == t)
                        .expect("adjacency is symmetric");
                    boundary.push((t, i, n, j));
                }
            }
        }
        // Slots: reuse the cavity's, push the rest.
        let mut slots = cavity.clone();
        slots.sort_unstable();
        // Read every vertex list first: a reused slot overwrites a cavity tet a later facet still needs.
        let verts: Vec<[u32; 4]> = boundary
            .iter()
            .map(|&(t, i, _, _)| {
                let mut v = self.tets[t as usize].v;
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
                self.tets.push(Tet { v, adj: [0; 4] });
                (self.tets.len() - 1) as TetId
            };
            let mut adj = [TetId::MAX; 4];
            adj[i] = n;
            self.tets[id as usize] = Tet { v, adj };
            self.tets[n as usize].adj[j] = id;
            debug_assert!(
                v.contains(&INFINITE) || {
                    let [a, b, c, d] = v.map(|i| self.points[i as usize]);
                    orient3d(a, b, c, d) == Orientation::Positive
                },
                "insertion {x} made a non-positive finite tet {v:?}"
            );
            fresh.push(id);
        }
        // Fresh ids lie below every dead slot, so the compaction below never moves this one.
        self.last = *fresh
            .iter()
            .rev()
            .find(|&&id| !self.tets[id as usize].is_ghost())
            .expect("a new point makes a finite tet");
        // Link the new tets to each other across the facets that hold `x`.
        self.link(&fresh, Some(x));
        // Cavity slots beyond the new tets are dead: fill each from the end of the list.
        for &f in slots.iter().skip(boundary.len()).rev() {
            let last = (self.tets.len() - 1) as TetId;
            if f != last {
                let moved = self.tets[last as usize];
                self.tets[f as usize] = moved;
                for n in moved.adj {
                    self.tets[n as usize].replace_adj(last, f);
                }
            }
            self.tets.pop();
        }
        Ok(())
    }

    /// Whether tet `t` is in conflict with the new point `p`, the vertex with input index `x`.
    ///
    /// A finite tet conflicts when `insphere_sos` (ids = input indices) is `Positive`. A ghost tet conflicts
    /// when `p` is strictly outside its facet; when `p` is on the facet's plane (`Zero`) it conflicts iff the
    /// finite tet across the facet does (the spec's rule).
    fn conflicts(&self, t: TetId, p: Point3, x: u32) -> bool {
        let tet = &self.tets[t as usize];
        if tet.is_ghost() {
            let [a, b, c] = [0, 1, 2].map(|k| self.points[tet.v[k] as usize]);
            return match orient3d(a, b, c, p) {
                Orientation::Positive => true,
                Orientation::Negative => false,
                Orientation::Zero => self.conflicts(tet.adj[3], p, x),
            };
        }
        let pts = tet.v.map(|i| self.points[i as usize]);
        let ids = tet.v.map(|i| i as usize);
        insphere_sos(
            [pts[0], pts[1], pts[2], pts[3], p],
            [ids[0], ids[1], ids[2], ids[3], x as usize],
        ) == Orientation::Positive
    }

    /// Number of finite tets.
    pub(crate) fn live_count(&self) -> usize {
        self.tets.iter().filter(|t| !t.is_ghost()).count()
    }

    /// Number of ghost tets.
    pub(crate) fn ghost_count(&self) -> usize {
        self.tets.iter().filter(|t| t.is_ghost()).count()
    }

    /// Whether every facet has two sides (each `adj` is a tet that points back and shares the facet) and
    /// every ghost has `INFINITE` in slot 3.
    pub(crate) fn is_closed(&self) -> bool {
        self.tets.iter().enumerate().all(|(id, t)| {
            (!t.is_ghost() || t.v[3] == INFINITE)
                && (0..4).all(|i| {
                    let Some(n) = self.tets.get(t.adj[i] as usize) else {
                        return false;
                    };
                    let key = t.facet_key(i);
                    (0..4).any(|j| n.adj[j] as usize == id && n.facet_key(j) == key)
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Length;
    use rumi_predicates::insphere;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    // oracle: spec the doc comment of `Tet::replace_adj` (every slot equal to `old`, and only those)
    #[test]
    fn replace_adj_repoints_every_matching_slot_and_no_other() {
        let mut t = Tet {
            v: [0, 1, 2, 3],
            adj: [5, 7, 5, 9],
        };
        t.replace_adj(5, 2);
        assert_eq!(t.adj, [2, 7, 2, 9]);
        t.replace_adj(4, 8);
        assert_eq!(t.adj, [2, 7, 2, 9]);
        assert_eq!(t.v, [0, 1, 2, 3]);
    }

    #[test]
    fn link_leaves_the_skipped_facets_alone() {
        let none = TetId::MAX;
        let tet = |v| Tet { v, adj: [none; 4] };
        let make = || Triangulation {
            points: Vec::new(),
            tets: vec![tet([0, 1, 2, 3]), tet([4, 1, 2, 3])],
            last: 0,
            stamp: Vec::new(),
            insertions: 0,
            changes: None,
        };
        // They share the facet {1,2,3}, opposite slot 0 in both: no skip pairs it both ways.
        let mut t = make();
        t.link(&[0, 1], None);
        assert_eq!(
            (t.tets[0].adj, t.tets[1].adj),
            ([1, none, none, none], [0, none, none, none])
        );
        // Skipping vertex 1 skips the facet opposite slot 1 in each tet; the shared facet {1,2,3} is
        // opposite slot 0 in both, so it is not skipped and still pairs.
        let mut t = make();
        t.link(&[0, 1], Some(1));
        assert_eq!(t.tets[0].adj, [1, none, none, none]);
        assert_eq!(t.tets[0].adj[1], none);
        // Skipping vertex 0 skips tet 0's slot 0, the shared facet: it stays unpaired both ways.
        let mut t = make();
        t.link(&[0, 1], Some(0));
        assert_eq!((t.tets[0].adj, t.tets[1].adj), ([none; 4], [none; 4]));
    }

    #[test]
    fn skipping_slot_1_still_pairs_both_sides() {
        let none = TetId::MAX;
        let tet = |v| Tet { v, adj: [none; 4] };
        let mut t = Triangulation {
            points: Vec::new(),
            tets: vec![tet([0, 1, 2, 3]), tet([4, 1, 2, 3])],
            last: 0,
            stamp: Vec::new(),
            insertions: 0,
            changes: None,
        };
        t.link(&[0, 1], Some(1));
        assert_eq!(t.tets[0].adj, [1, none, none, none]);
        assert_eq!(t.tets[1].adj, [0, none, none, none]);
    }

    #[test]
    fn four_points_give_one_live_and_four_ghost_tets() {
        let t = Triangulation::from_first_tet(&[
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
        ])
        .unwrap();
        assert_eq!((t.live_count(), t.ghost_count()), (1, 4));
        assert!(t.is_closed());
        for g in t.tets.iter().filter(|g| g.is_ghost()) {
            assert_eq!(g.v[3], INFINITE);
            let [a, b, c] = [0, 1, 2].map(|k| t.points[g.v[k] as usize]);
            let live = &t.tets[g.adj[3] as usize];
            let x = live.v.iter().find(|v| !g.v.contains(v)).unwrap();
            assert_eq!(
                orient3d(a, b, c, t.points[*x as usize]),
                Orientation::Negative
            );
        }
    }

    #[test]
    fn negative_input_is_stored_positive() {
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., -1.)];
        let t = Triangulation::from_first_tet(&pts).unwrap();
        let [a, b, c, d] = t.tets[0].v.map(|i| pts[i as usize]);
        assert_eq!(orient3d(a, b, c, d), Orientation::Positive);
        assert!(t.is_closed());
    }

    /// Triangle of circumradius 1 in z = 0 with apexes on its axis at +-h.
    fn bipyramid(h: f64) -> Vec<Point3> {
        vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., h),
            p(0., 0., -h),
        ]
    }

    fn built(pts: &[Point3]) -> Triangulation {
        let mut t = Triangulation::from_first_tet(&pts[..4]).unwrap();
        for &q in &pts[4..] {
            t.insert(q);
        }
        t
    }

    /// No point lies strictly inside the circumsphere of a live tet.
    fn assert_empty_spheres(t: &Triangulation) {
        for tet in t.tets.iter().filter(|x| !x.is_ghost()) {
            let [a, b, c, d] = tet.v.map(|i| t.points[i as usize]);
            assert_eq!(orient3d(a, b, c, d), Orientation::Positive);
            for (i, &q) in t.points.iter().enumerate() {
                if !tet.v.contains(&(i as u32)) {
                    assert_ne!(insphere(a, b, c, d, q), Orientation::Positive);
                }
            }
        }
    }

    #[test]
    fn every_new_finite_tet_is_positive() {
        // Fixed-seed LCG: a few hundred points in general position, checked after every insertion.
        let mut state: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut pts = vec![p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)];
        let mut t = Triangulation::from_first_tet(&pts).unwrap();
        for _ in 0..300 {
            let q = p(next(), next(), next());
            pts.push(q);
            t.insert(q);
            for tet in t.tets.iter().filter(|x| !x.is_ghost()) {
                let [a, b, c, d] = tet.v.map(|i| t.points[i as usize]);
                assert_eq!(orient3d(a, b, c, d), Orientation::Positive);
            }
        }
    }

    #[test]
    fn five_points_give_two_or_three_tets_by_the_closed_form() {
        // The sphere of (a, b, c, +h) holds the other apex exactly when h < 1: then the axis edge is Delaunay.
        let flat = built(&bipyramid(0.5));
        assert_eq!(flat.live_count(), 3);
        let tall = built(&bipyramid(2.0));
        assert_eq!(tall.live_count(), 2);
        for t in [&flat, &tall] {
            assert!(t.is_closed());
            assert_eq!(t.tets.len(), t.live_count() + t.ghost_count());
            assert_empty_spheres(t);
        }
    }

    /// A point equal to a vertex is a `Zero` predicate: the walk's seed does not conflict (M3, #1274).
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "walk seed")]
    fn a_non_conflicting_walk_seed_panics_in_debug() {
        let mut t = built(&[p(0., 0., 0.), p(4., 0., 0.), p(0., 4., 0.), p(0., 0., 4.)]);
        t.insert(p(4., 0., 0.));
    }

    #[test]
    fn an_interior_point_splits_one_tet_into_four() {
        let t = built(&[
            p(0., 0., 0.),
            p(4., 0., 0.),
            p(0., 4., 0.),
            p(0., 0., 4.),
            p(1., 1., 1.),
        ]);
        assert_eq!((t.live_count(), t.ghost_count()), (4, 4));
        assert!(t.is_closed());
        assert_empty_spheres(&t);
    }

    #[test]
    fn a_point_outside_the_hull_grows_it_with_the_shell_closed() {
        let t = built(&[
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(2., 2., 2.),
            p(-1., -1., 3.),
            p(3., -1., -1.),
        ]);
        assert!(t.is_closed());
        assert_empty_spheres(&t);
        for i in 0..t.points.len() as u32 {
            assert!(
                t.tets.iter().any(|x| x.v.contains(&i)),
                "point {i} is not a vertex"
            );
        }
        // Euler on the closed shell: live + ghost tets are all paired; every ghost sits on a hull facet.
        for g in t.tets.iter().filter(|g| g.is_ghost()) {
            assert_eq!(g.v[3], INFINITE);
            assert!(
                !t.tets[g.adj[3] as usize].is_ghost() || t.tets[g.adj[3] as usize].v[3] == INFINITE
            );
        }
    }

    #[test]
    fn growing_the_hull_keeps_the_shell_euler() {
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)];
        let mut t = Triangulation::from_first_tet(&pts).unwrap();
        // The first three points grow the hull; the last is interior.
        for q in [
            p(2., 2., 2.),
            p(-1., -1., 3.),
            p(3., -1., -1.),
            p(0.5, 0.5, 0.5),
        ] {
            t.insert(q);
            // The ghosts triangulate a sphere: F = 2V - 4 over the hull's V vertices.
            let mut hull: Vec<u32> = t
                .tets
                .iter()
                .filter(|g| g.is_ghost())
                .flat_map(|g| g.v[..3].to_vec())
                .collect();
            hull.sort_unstable();
            hull.dedup();
            assert_eq!(t.ghost_count(), 2 * hull.len() - 4);
            for g in t.tets.iter().filter(|g| g.is_ghost()) {
                assert!(!t.tets[g.adj[3] as usize].is_ghost());
            }
        }
    }

    #[test]
    fn growing_the_hull_in_general_position_keeps_the_shell_euler() {
        // oracle: property a general-position sibling of the committed test; no predicate of an insertion is Zero
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)];
        let mut t = Triangulation::from_first_tet(&pts).unwrap();
        for q in [
            p(2.1, 1.9, 2.3),
            p(-1.2, -0.9, 3.1),
            p(3.3, -1.1, -0.8),
            p(0.31, 0.27, 0.22),
        ] {
            // The walk and the flood read only these predicates against `q`.
            for tet in &t.tets {
                let [a, b, c, d] = tet.v.map(|i| t.points.get(i as usize).copied());
                let (a, b, c) = (a.unwrap(), b.unwrap(), c.unwrap());
                if tet.is_ghost() {
                    assert_ne!(orient3d(a, b, c, q), Orientation::Zero, "{tet:?}");
                } else {
                    let d = d.unwrap();
                    assert_ne!(insphere(a, b, c, d, q), Orientation::Zero, "{tet:?}");
                    for (f, o) in [
                        (0, [b, c, d]),
                        (1, [a, c, d]),
                        (2, [a, b, d]),
                        (3, [a, b, c]),
                    ] {
                        assert_ne!(
                            orient3d(o[0], o[1], o[2], q),
                            Orientation::Zero,
                            "{tet:?} facet {f}"
                        );
                    }
                }
            }
            t.insert(q);
            let mut hull: Vec<u32> = t
                .tets
                .iter()
                .filter(|g| g.is_ghost())
                .flat_map(|g| g.v[..3].to_vec())
                .collect();
            hull.sort_unstable();
            hull.dedup();
            assert_eq!(t.ghost_count(), 2 * hull.len() - 4);
            for g in t.tets.iter().filter(|g| g.is_ghost()) {
                assert!(!t.tets[g.adj[3] as usize].is_ghost());
            }
            assert!(t.is_closed());
        }
    }

    #[test]
    fn last_is_a_live_tet_of_the_latest_point() {
        use proptest::prelude::RngExt;
        use proptest::test_runner::{RngAlgorithm, TestRng};
        let mut rng = TestRng::from_seed(RngAlgorithm::ChaCha, &[7; 32]);
        let mut c = || Length::new(rng.random_range(0.0..100.0));
        let pts: Vec<Point3> = (0..300)
            .map(|_| Point3 {
                x: c(),
                y: c(),
                z: c(),
            })
            .collect();
        let mut t = Triangulation::from_first_tet(&pts[..4]).unwrap();
        for (k, &q) in pts.iter().enumerate().skip(4) {
            t.insert(q);
            let tet = t.tets[t.last as usize];
            assert!(!tet.is_ghost(), "last is a ghost after point {k}");
            assert!(tet.v.contains(&(k as u32)), "last lacks point {k}");
        }
    }

    #[test]
    fn last_is_the_last_fresh_finite_tet() {
        // oracle: spec E4-06 step 6 ("the last new finite tet is the next walk start")
        use proptest::prelude::RngExt;
        use proptest::test_runner::{RngAlgorithm, TestRng};
        let mut rng = TestRng::from_seed(RngAlgorithm::ChaCha, &[11; 32]);
        let mut c = || Length::new(rng.random_range(0.0..100.0));
        let pts: Vec<Point3> = (0..300)
            .map(|_| Point3 {
                x: c(),
                y: c(),
                z: c(),
            })
            .collect();
        let mut t = Triangulation::from_first_tet(&pts[..4]).unwrap();
        for (k, &q) in pts.iter().enumerate().skip(4) {
            t.insert(q);
            // Every tet this insertion created holds the new point, and no older tet does.
            let want = t
                .tets
                .iter()
                .rposition(|g| !g.is_ghost() && g.v.contains(&(k as u32)))
                .unwrap();
            assert_eq!(t.last as usize, want, "after point {k}");
        }
    }

    #[test]
    fn the_cavity_stamp_removes_exactly_the_conflicting_tets() {
        // oracle: property brute-force scan of `conflicts` over every tet before each insert
        use proptest::prelude::RngExt;
        use proptest::test_runner::{RngAlgorithm, TestRng};
        let mut rng = TestRng::from_seed(RngAlgorithm::ChaCha, &[11; 32]);
        let mut c = || Length::new(rng.random_range(0.0..100.0));
        let pts: Vec<Point3> = (0..120)
            .map(|_| Point3 {
                x: c(),
                y: c(),
                z: c(),
            })
            .collect();
        let mut t = Triangulation::from_first_tet(&pts[..4]).unwrap();
        for (k, &q) in pts.iter().enumerate().skip(4) {
            let before = t.tets.len();
            let conflicting = (0..before as TetId)
                .filter(|&id| t.conflicts(id, q, k as u32))
                .count();
            t.insert(q);
            assert_eq!(t.insertions as usize, k - 3);
            assert!(t.stamp.len() >= before);
            // Every tet without the new point survived; the cavity is gone.
            let kept = t.tets.iter().filter(|x| !x.v.contains(&(k as u32))).count();
            assert_eq!(kept, before - conflicting, "cavity differs at point {k}");
            assert!(t.is_closed());
        }
    }

    #[test]
    fn coplanar_has_no_first_tet() {
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(1., 1., 0.)];
        assert!(Triangulation::from_first_tet(&pts).is_none());
    }
}
