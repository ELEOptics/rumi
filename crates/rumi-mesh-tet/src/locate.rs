//! Point location for the Delaunay core (E4-06, plan #1220): a remembering stochastic walk.
//!
//! The walk starts at a tet (the last one inserted) and, at each finite tet, steps across a facet that
//! has the query point strictly on its far side, trying the three or four facets in a pseudo-random
//! rotation. Every step is an `orient3d` call. It ends in a finite tet that has the point inside or on
//! its boundary, or in the ghost tet across a hull facet that has the point strictly outside it.
//! A `Zero` `orient3d` (the point on a facet's plane) is not a step: the walk stays, and a point on a facet or
//! edge of the tet it ends in lies strictly inside that tet's circumsphere, so `insphere_sos` (ordered by input
//! index) agrees that the tet conflicts and no further tie-break is needed here.

use rumi_core::Point3;
use rumi_predicates::{Orientation, orient3d};

use crate::triangulation::{Tet, TetId};
use crate::{Search, TetError};

/// Counts the steps of one walk against its limit, so that one that goes in circles ends.
pub(crate) struct Steps {
    search: Search,
    limit: u32,
    most: u64,
    made: u64,
}

impl Steps {
    /// At most `limit` steps for each of the `tets` stored.
    pub(crate) fn new(search: Search, limit: u32, tets: usize) -> Self {
        Self {
            search,
            limit,
            most: u64::from(limit).saturating_mul(tets as u64),
            made: 0,
        }
    }

    /// One step more; [`TetError::Circling`] when it is over the limit.
    pub(crate) fn step(&mut self) -> Result<(), TetError> {
        self.made += 1;
        if self.made > self.most {
            return Err(TetError::Circling {
                search: self.search,
                steps: self.made - 1,
                limit: self.limit,
            });
        }
        Ok(())
    }
}

/// The tet found for `p`: a finite tet with `p` inside or on its boundary, or a ghost tet whose facet has
/// `p` strictly outside the hull. Starts from `start`; a ghost start steps to its finite neighbour first.
///
/// `tets` must be a closed triangulation (every `adj` valid) over `points`. [`TetError::Circling`] after `limit` steps for each of them.
pub(crate) fn locate_within(
    points: &[Point3],
    tets: &[Tet],
    start: TetId,
    p: Point3,
    limit: u32,
) -> Result<TetId, TetError> {
    let mut cur = start;
    if tets[cur as usize].is_ghost() {
        cur = tets[cur as usize].adj[3];
    }
    // A fixed-seed xorshift picks the facet to try first, which breaks the walk's cycles.
    let mut rng: u32 = 0x9E37_79B9;
    let mut steps = Steps::new(Search::Find, limit, tets.len());
    'walk: loop {
        steps.step()?;
        let tet = &tets[cur as usize];
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let first = (rng & 3) as usize;
        for k in 0..4 {
            let i = (first + k) % 4;
            let mut v = tet.v.map(|j| points[j as usize]);
            v[i] = p;
            if orient3d(v[0], v[1], v[2], v[3]) == Orientation::Negative {
                let next = tet.adj[i];
                let n = &tets[next as usize];
                if n.is_ghost() {
                    return Ok(next);
                }
                cur = next;
                continue 'walk;
            }
        }
        return Ok(cur);
    }
}

/// [`locate_within`] with the default limit.
#[cfg(test)]
pub(crate) fn locate(points: &[Point3], tets: &[Tet], start: TetId, p: Point3) -> TetId {
    locate_within(points, tets, start, p, crate::DEFAULT_SEARCH_STEPS_PER_TET)
        .expect("a walk that ends")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::triangulation::Triangulation;
    use rumi_core::Length;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A tet with one interior point: a star of four live tets (and the four ghosts).
    fn star() -> Triangulation {
        let mut t = Triangulation::from_first_tet(&[
            p(0., 0., 0.),
            p(8., 0., 0.),
            p(0., 8., 0.),
            p(0., 0., 8.),
        ])
        .unwrap();
        t.insert(p(1., 1., 1.));
        t
    }

    #[test]
    fn each_query_is_located_in_the_tet_that_contains_it() {
        let t = star();
        let apex = 4;
        for (id, tet) in t.tets.iter().enumerate().filter(|(_, x)| !x.is_ghost()) {
            // The centroid of this tet lies in it and in no other.
            let vs = tet.v.map(|i| t.points[i as usize]);
            let q = p(
                vs.iter().map(|v| v.x.value()).sum::<f64>() / 4.,
                vs.iter().map(|v| v.y.value()).sum::<f64>() / 4.,
                vs.iter().map(|v| v.z.value()).sum::<f64>() / 4.,
            );
            assert!(tet.v.contains(&apex));
            for start in 0..t.tets.len() as TetId {
                assert_eq!(locate(&t.points, &t.tets, start, q), id as TetId);
            }
        }
    }

    #[test]
    fn a_point_outside_the_hull_is_located_in_a_ghost_tet_facing_it() {
        let t = star();
        let q = p(-3., 1., 1.);
        for start in 0..t.tets.len() as TetId {
            let g = locate(&t.points, &t.tets, start, q);
            let ghost = &t.tets[g as usize];
            assert!(ghost.is_ghost());
            let [a, b, c] = [0, 1, 2].map(|k| t.points[ghost.v[k] as usize]);
            assert_eq!(orient3d(a, b, c, q), Orientation::Positive);
        }
    }

    /// A store with a fault: every facet of the star's inner tets leads to another of them, never to a ghost, so a walk to a point outside the
    /// hull has no way out.
    fn without_a_way_out() -> Triangulation {
        let mut t = star();
        let inner: Vec<TetId> = (0..t.tets.len() as TetId)
            .filter(|&i| !t.tets[i as usize].is_ghost())
            .collect();
        for (k, &i) in inner.iter().enumerate() {
            t.tets[i as usize].adj = [inner[(k + 1) % inner.len()]; 4];
        }
        t.last = inner[0];
        t
    }

    /// Given a store with a fault that a walk cannot leave; when a point outside the hull is looked for, or put in; then the search ends at its
    /// limit times the tets stored, with an error that has the search, the steps and the limit, and nothing is put in.
    /// oracle: spec E4-06, step 3: a walk of more steps than the caller's limit times the tets stored is `Circling`
    #[test]
    fn a_walk_that_goes_in_circles_ends_at_its_limit() {
        let mut t = without_a_way_out();
        let q = p(-3., -3., -3.);
        for limit in [1, 3, crate::DEFAULT_SEARCH_STEPS_PER_TET] {
            let circling = TetError::Circling {
                search: Search::Find,
                steps: u64::from(limit) * t.tets.len() as u64,
                limit,
            };
            assert_eq!(
                locate_within(&t.points, &t.tets, t.last, q, limit),
                Err(circling.clone())
            );
            assert_eq!(t.place_within(q, limit), Err(circling));
        }
        let before = t.tets.clone();
        let x = t.points.len() as u32;
        t.points.push(q);
        assert!(matches!(
            t.insert_at_within(x, 2),
            Err(TetError::Circling { limit: 2, .. })
        ));
        assert_eq!(t.tets, before);
    }

    /// Given a Delaunay mesh of 200 points; when each point's walk may take one step for each tet, the least a caller can give; then the
    /// mesh is the one made with the default.
    /// oracle: paper Edelsbrunner, "An acyclicity theorem for cell complexes in d dimensions" (1990): a walk in a Delaunay mesh visits no tet twice
    #[test]
    fn one_step_for_each_tet_is_enough_in_a_delaunay_mesh() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f64
        };
        let points: Vec<Point3> = (0..200).map(|_| p(random(), random(), random())).collect();
        let least = crate::delaunay_within(&points, 1).expect("one step a tet");
        let default = crate::delaunay(&points).expect("the default");
        assert_eq!(least.tets, default.tets);
    }
}
