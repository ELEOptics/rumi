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
use rumi_predicates::{Orientation, orient3d};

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
}

impl Triangulation {
    /// The triangulation of the first four points: one live tet and four ghost tets.
    ///
    /// `None` if there are not exactly four points, or they are coplanar (`orient3d` `Zero`).
    pub(crate) fn from_first_tet(points: &[Point3]) -> Option<Self> {
        let [a, b, c, d] = <[Point3; 4]>::try_from(points).ok()?;
        let v = match orient3d(a, b, c, d) {
            Orientation::Positive => [0, 1, 2, 3],
            Orientation::Negative => [0, 1, 3, 2],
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
        };
        t.link_by_facets();
        Some(t)
    }

    /// Set every `adj` by matching sorted facet keys.
    fn link_by_facets(&mut self) {
        let mut open: HashMap<[u32; 3], (TetId, usize)> = HashMap::new();
        for id in 0..self.tets.len() {
            for i in 0..4 {
                let key = self.tets[id].facet_key(i);
                if let Some((other, j)) = open.remove(&key) {
                    self.tets[id].adj[i] = other;
                    self.tets[other as usize].adj[j] = id as TetId;
                } else {
                    open.insert(key, (id as TetId, i));
                }
            }
        }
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

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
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

    #[test]
    fn coplanar_has_no_first_tet() {
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(1., 1., 0.)];
        assert!(Triangulation::from_first_tet(&pts).is_none());
    }
}
