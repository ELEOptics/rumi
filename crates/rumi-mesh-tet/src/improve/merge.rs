//! Merging: the improvement pass's step that takes nodes out (spec E4-09, `improve`, step 4; CR #3486, ADR-0095).
//!
//! The refinement can leave nodes crowded together at a sound wall. Moving and adding nodes cannot thin such a clump, so an
//! interior node is merged into a neighbor: the tets that hold both go, and the neighbor takes its place in the others. The
//! kind of operation is Klingner and Shewchuk's and Freitag and Ollivier-Gooch's (papers only, ADR-0002).
//!
//! Why the mesh stays valid: the tets around an interior node tile a ball. The tets made join the neighbor, which is on that
//! ball's surface, to the surface triangles that do not hold it, so when all of them are positive (`orient3d`) they tile the
//! same ball, and nothing outside it changes.

use std::f64::consts::PI;

use rumi_core::Point3;
use rumi_core::tolerance::{
    IMPROVE_MERGE_AROUND_MAX, IMPROVE_MERGE_AROUND_TRIES, IMPROVE_MERGE_TRIES,
    IMPROVE_MERGE_TRY_BELOW,
};

use super::{EPS, INSERT_BELOW, Mesh, Ops, V3, min_dihedral_over};

/// Tets below this get the merges that need smoothing, and the nodes around them tried (radians).
const TRY_BELOW: f64 = IMPROVE_MERGE_TRY_BELOW.radians();

/// What a trial must raise to be kept.
#[derive(Clone, Copy, PartialEq)]
enum Raise {
    /// The worst dihedral of the merged node's own star; its surroundings must not fall.
    Star,
    /// The worst dihedral of the star and its surroundings together.
    Surroundings,
}

impl Mesh {
    /// Merges on the tets below `INSERT_BELOW`, worst first. The count applied.
    pub(super) fn merge_pass(&mut self, ops: &mut Ops) -> usize {
        let mut bad: Vec<(f64, usize)> = (0..self.t.len())
            .filter(|&id| self.alive[id])
            .map(|id| (self.q(self.t[id]), id))
            .filter(|&(q, _)| q < INSERT_BELOW)
            .collect();
        bad.sort_by(|a, b| a.0.total_cmp(&b.0));
        let few = bad.iter().filter(|b| b.0 < TRY_BELOW).count() < IMPROVE_MERGE_AROUND_MAX;
        let mut n = 0;
        for (_, id) in bad {
            if !self.alive[id] {
                continue;
            }
            let t = self.t[id];
            let low = self.q(t) < TRY_BELOW;
            if t.into_iter().any(|v| self.try_merge(v, low))
                || low && few && self.around(t).into_iter().any(|v| self.try_merge_around(v))
            {
                n += 1;
            }
        }
        ops.merged += n;
        n
    }

    /// The nodes of the stars of `t`'s interior corners, in order.
    fn around(&self, t: [usize; 4]) -> Vec<usize> {
        let mut near: Vec<usize> = t
            .into_iter()
            .filter(|&v| !self.locked_v[v])
            .flat_map(|v| self.star[v].iter().flat_map(|&id| self.t[id]))
            .collect();
        near.sort_unstable();
        near.dedup();
        near
    }

    /// Whether `v` may be taken out: an interior node in use, past the last boundary node, so that every boundary node keeps
    /// its index.
    fn removable(&self, v: usize) -> bool {
        v >= self.first_free && !self.locked_v[v] && !self.star[v].is_empty()
    }

    /// The nodes `v` shares a tet with, in order.
    fn link(&self, v: usize) -> Vec<usize> {
        let mut link: Vec<usize> = self.star[v]
            .iter()
            .flat_map(|&id| self.t[id])
            .filter(|&u| u != v)
            .collect();
        link.sort_unstable();
        link.dedup();
        link
    }

    /// Merge `v` into the neighbor that gives the best worst dihedral, if that beats `v`'s star. Else, with `trial`, keep the
    /// first of the `IMPROVE_MERGE_TRIES` best merges that beats it once the interior nodes around are smoothed.
    fn try_merge(&mut self, v: usize, trial: bool) -> bool {
        if !self.removable(v) {
            return false;
        }
        let link = self.link(v);
        let mut best = (self.star_q(v) + EPS, None);
        for &u in &link {
            let q = self.merged_q(v, u, best.0);
            if q > best.0 {
                best = (q, Some(u));
            }
        }
        if let Some(u) = best.1 {
            self.merge(v, u);
            return true;
        }
        trial && self.try_best(v, &link, IMPROVE_MERGE_TRIES, Raise::Star)
    }

    /// Merge `v`, a node around a bad tet, if one of its `IMPROVE_MERGE_AROUND_TRIES` best merges raises the worst dihedral of
    /// `v`'s surroundings once the interior nodes there are smoothed.
    fn try_merge_around(&mut self, v: usize) -> bool {
        if !self.removable(v) {
            return false;
        }
        let link = self.link(v);
        self.try_best(v, &link, IMPROVE_MERGE_AROUND_TRIES, Raise::Surroundings)
    }

    /// Try the `tries` best merges of `v` into a node of `link`, best first; the first that a trial keeps stays.
    fn try_best(&mut self, v: usize, link: &[usize], tries: usize, raise: Raise) -> bool {
        let mut into: Vec<(f64, usize)> = link
            .iter()
            .map(|&u| (self.merged_q(v, u, f64::NEG_INFINITY), u))
            .filter(|m| m.0 > 0.0)
            .collect();
        into.sort_by(|a, b| b.0.total_cmp(&a.0));
        into.into_iter()
            .take(tries)
            .any(|(_, u)| self.trial(v, u, link, raise))
    }

    /// Merge `v` into `u` and smooth each interior node of `link`, `v`'s neighbors, once; undone exactly unless it raises what
    /// `raise` asks for.
    fn trial(&mut self, v: usize, u: usize, link: &[usize], raise: Raise) -> bool {
        let free: Vec<usize> = link
            .iter()
            .copied()
            .filter(|&w| !self.locked_v[w])
            .collect();
        let stars = |m: &Mesh| free.iter().map(|&w| m.star_q(w)).fold(PI, f64::min);
        let star_before = self.star_q(v);
        let before = stars(self).min(star_before);
        let at: Vec<(V3, Point3)> = free.iter().map(|&w| (self.p[w], self.pt[w])).collect();
        let tets_before = self.t.len();
        let (old, new) = self.merge(v, u);
        for &w in &free {
            self.smooth(w);
        }
        let made = new.iter().map(|&id| self.q(self.t[id])).fold(PI, f64::min);
        let after = stars(self).min(made);
        let kept = match raise {
            Raise::Star => made > star_before + EPS && after >= before,
            Raise::Surroundings => after > before + EPS,
        };
        if !kept {
            // As `try_split`: the new tets go, their ids are released, and the star's tets come back under theirs. The `star` and
            // `face` lists come back as sets, not in their old order, so a later tie between equal choices can fall another way
            // than if the trial had not been made; it falls the same way on every run.
            for (&w, (p, pt)) in free.iter().zip(at) {
                self.p[w] = p;
                self.pt[w] = pt;
            }
            for id in new {
                self.remove(id);
            }
            self.t.truncate(tets_before);
            self.alive.truncate(tets_before);
            for id in old {
                self.revive(id);
            }
        }
        kept
    }

    /// The tets of `v`'s star without `u`, with `u` in `v`'s place: those a merge of `v` into `u` makes.
    fn merged(&self, v: usize, u: usize) -> impl Iterator<Item = [usize; 4]> + '_ {
        self.star[v]
            .iter()
            .map(|&id| self.t[id])
            .filter(move |t| !t.contains(&u))
            .map(move |t| t.map(|x| if x == v { u } else { x }))
    }

    /// The smallest dihedral of the tets that merging `v` into `u` makes; `-inf` if one of them is not positive (exact). Once it
    /// is at or under `floor` the rest is not read, as in [`Mesh::star_q_in`].
    fn merged_q(&self, v: usize, u: usize, floor: f64) -> f64 {
        let mut m = PI;
        for t in self.merged(v, u) {
            if !self.positive(t) {
                return f64::NEG_INFINITY;
            }
            m = m.min(min_dihedral_over(t.map(|x| self.p[x]), floor));
            if m <= floor {
                return m;
            }
        }
        m
    }

    /// Replace `v`'s star by the tets that merging it into `u` makes: the ids gone and the ids made.
    fn merge(&mut self, v: usize, u: usize) -> (Vec<usize>, Vec<usize>) {
        let new: Vec<[usize; 4]> = self.merged(v, u).collect();
        let old = self.star[v].clone();
        for &id in &old {
            self.remove(id);
        }
        let new = new.into_iter().map(|t| self.add(t)).collect();
        (old, new)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rumi_core::Point3;
    use rumi_core::tolerance::{IMPROVE_MIN_GAIN, MASS_OCCT_REL};
    use rumi_mesh::VolumeMesh;
    use rumi_predicates::{Orientation, orient3d};
    use rumi_validate::Validate;

    use super::super::tests::snapshot;
    use super::super::{Mesh, Ops, V3, cross, dot, improve, point, sub};
    use crate::refine::Refined;

    /// The nodes of the ball that lie on its surface.
    const WALL: usize = 12;
    /// How near the middle a crowding node sits, in mm; the ball's edges are 2 mm.
    const NEAR: f64 = 0.01;

    /// A sound ball: the regular icosahedron of edge 2 mm as 20 tets around its middle, node 12, its 20 triangles the
    /// boundary (tag `"wall"`). Then each of `crowd`, a node inside, splits the tet that holds it into four.
    fn ball(crowd: &[V3]) -> Refined {
        let g = (1.0 + 5f64.sqrt()) / 2.0;
        let mut nodes: Vec<V3> = Vec::new();
        for a in [-1.0, 1.0] {
            for b in [-g, g] {
                nodes.extend([[0.0, a, b], [a, b, 0.0], [b, 0.0, a]]);
            }
        }
        let near = |a: V3, b: V3| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() < 5.0;
        nodes.push([0.0; 3]);
        let sign = |nodes: &[V3], t: [usize; 4]| {
            let q = |i: usize| point(nodes[t[i]]);
            orient3d(q(0), q(1), q(2), q(3))
        };
        let (mut tets, mut wall) = (Vec::new(), Vec::new());
        for a in 0..WALL {
            for b in a + 1..WALL {
                for c in b + 1..WALL {
                    let n = &nodes;
                    if !(near(n[a], n[b]) && near(n[b], n[c]) && near(n[a], n[c])) {
                        continue;
                    }
                    // The faces of a positive tet (0, 1, 2, 3) as `improve`'s other fixtures wind them outward.
                    let t = match sign(n, [WALL, a, b, c]) {
                        Orientation::Positive => [WALL, a, b, c],
                        _ => [WALL, a, c, b],
                    };
                    tets.push(t);
                    wall.push([t[1], t[2], t[3]]);
                }
            }
        }
        for &x in crowd {
            let v = nodes.len();
            nodes.push(x);
            let split = |t: [usize; 4]| {
                [0, 1, 2, 3].map(|k| {
                    let mut s = t;
                    s[k] = v;
                    s
                })
            };
            let inside = |t: &[usize; 4]| {
                split(*t)
                    .iter()
                    .all(|&s| sign(&nodes, s) == Orientation::Positive)
            };
            let at = tets.iter().position(inside).expect("a tet holds the node");
            let t = tets.swap_remove(at);
            tets.extend(split(t));
        }
        let mesh = VolumeMesh {
            nodes: nodes.into_iter().map(point).collect(),
            regions: vec!["solid".to_string(); tets.len()],
            tets,
            boundary: BTreeMap::from([("wall".to_string(), wall)]),
            ..Default::default()
        };
        let report = mesh.validate();
        assert!(report.is_pass(), "the fixture is a valid mesh: {report}");
        Refined {
            mesh,
            steiner: Vec::new(),
            exception: Vec::new(),
        }
    }

    /// Crowding nodes about the middle, no two of them or the middle in line.
    fn crowd(n: usize) -> Vec<V3> {
        [
            [1.0, 0.3, 0.2],
            [-0.4, 1.0, 0.1],
            [0.2, -0.5, 1.0],
            [-0.8, -0.6, -0.3],
            [0.5, 0.7, -0.9],
            [-0.3, 0.2, 0.8],
        ][..n]
            .iter()
            .map(|d| d.map(|x| x * NEAR))
            .collect()
    }

    fn volume(m: &VolumeMesh) -> f64 {
        m.tets
            .iter()
            .map(|t| {
                let [a, b, c, d] = t.map(|v| {
                    let q = m.nodes[v];
                    [q.x.value(), q.y.value(), q.z.value()]
                });
                let (u, v, w) = (sub(b, a), sub(c, a), sub(d, a));
                dot(u, cross(v, w)).abs() / 6.0
            })
            .sum()
    }

    fn worst(m: &VolumeMesh) -> f64 {
        m.validate().min_dihedral().expect("tets").radians()
    }

    /// A tet of edge angle `ANGLE` (degrees) at its edge 0-1 with one node, 4, inside, which splits it into four.
    const ANGLE: f64 = 40.0;
    fn split_tet() -> Refined {
        let (s, c) = (ANGLE.to_radians() / 2.0).sin_cos();
        let mut nodes = vec![[0., 0., 0.], [1., 0., 0.], [0.5, c, -s], [0.5, c, s]];
        nodes.push([0, 1, 2].map(|i| (0..4).map(|v| nodes[v][i]).sum::<f64>() / 4.0));
        let whole = [0, 1, 2, 3];
        let mesh = VolumeMesh {
            nodes: nodes.into_iter().map(point).collect(),
            regions: vec!["solid".to_string(); 4],
            tets: whole
                .map(|k| whole.map(|v| if v == k { 4 } else { v }))
                .to_vec(),
            boundary: BTreeMap::from([(
                "wall".to_string(),
                vec![[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]],
            )]),
            ..Default::default()
        };
        let report = mesh.validate();
        assert!(report.is_pass(), "the fixture is a valid mesh: {report}");
        Refined {
            mesh,
            steiner: Vec::new(),
            exception: Vec::new(),
        }
    }

    /// Given a tet with a 40 degree edge that a node inside splits into four; when it is improved; then the node is gone,
    /// the one tet is back with its boundary bit for bit, and the worst angle is the tet's own.
    /// oracle: closed-form the two boundary triangles at the 40 degree edge have no node to share but the tet's own, so
    /// while any node is inside at least two tets divide the 40 degrees and one has 20 or less: moving and adding nodes
    /// cannot pass 20, and the tet alone has 40 there and more at its other edges
    #[test]
    fn improve_takes_out_a_node_that_splits_a_narrow_edge() {
        let r = split_tet();
        let half = (ANGLE / 2.0).to_radians();
        assert!(worst(&r.mesh) <= half, "the fixture");
        let i = improve(&r, 100).expect("improves");
        let m = &i.refined.mesh;
        let got = worst(m);
        assert!(got > half, "worst {} deg, {:?}", got.to_degrees(), i.ops);
        assert!(
            (got - ANGLE.to_radians()).abs() < IMPROVE_MIN_GAIN.radians(),
            "worst {} deg",
            got.to_degrees()
        );
        assert_eq!((m.nodes.len(), m.tets.len(), i.ops.merged), (4, 1, 1));
        assert_eq!(m.nodes[..], r.mesh.nodes[..4], "the boundary's nodes");
        assert_eq!(m.boundary, r.mesh.boundary);
        assert!(m.validate().is_pass(), "{}", m.validate());
    }

    /// Given balls crowded with one to six nodes at the middle; when a merge is tried for every node, plain, with the trial and
    /// around a tet, starting with each; then each merge kept leaves a positive tiling of the same ball, takes out that one
    /// node and never lowers the worst angle, and each one not kept leaves nodes, tets, ids, stars and faces as they were.
    /// oracle: property spec E4-09 (`improve`, step 4); the volume of a ball that positive tets tile is their volumes' sum
    #[test]
    fn a_merge_keeps_the_ball_and_an_undone_one_changes_nothing() {
        // kept and not kept, by kind of try
        let mut seen = [[0; 2]; 3];
        for (n, first) in (1..=6).flat_map(|n| [(n, 0), (n, 1), (n, 2)]) {
            let r = ball(&crowd(n));
            let full = volume(&r.mesh);
            let mut m = Mesh::new(&r.mesh);
            for kind in [first, 0, 1, 2] {
                for v in 0..m.p.len() {
                    let before = (snapshot(&m), m.p.clone(), m.pt.clone(), m.worst());
                    let live = (0..m.p.len()).filter(|&v| !m.star[v].is_empty()).count();
                    let kept = match kind {
                        0 => m.try_merge(v, false),
                        1 => m.try_merge(v, true),
                        _ => m.try_merge_around(v),
                    };
                    seen[kind][usize::from(kept)] += 1;
                    if !kept {
                        assert!(
                            (snapshot(&m), m.p.clone(), m.pt.clone(), m.worst()) == before,
                            "an undone merge of {v} (kind {kind}, {n} crowding) left a trace"
                        );
                        continue;
                    }
                    assert!(v >= WALL && m.star[v].is_empty(), "node {v} was taken out");
                    let now = (0..m.p.len()).filter(|&v| !m.star[v].is_empty()).count();
                    assert_eq!(now, live - 1, "one node goes");
                    assert!(m.worst() >= before.3, "the worst angle fell");
                    let mesh = VolumeMesh {
                        nodes: m.pt.clone(),
                        tets: (0..m.t.len())
                            .filter(|&i| m.alive[i])
                            .map(|i| m.t[i])
                            .collect(),
                        ..Default::default()
                    };
                    assert!(mesh.tets.iter().all(|&t| m.positive(t)));
                    assert!((volume(&mesh) - full).abs() < MASS_OCCT_REL.ratio().value() * full);
                }
            }
        }
        assert!(
            seen.iter().flatten().all(|&n| n > 0),
            "every kind of try is seen kept and not kept: {seen:?}"
        );
    }

    /// Given a ball with three crowding nodes, the first merged away; when the pass's mesh is compacted; then the nodes left keep
    /// their order, the boundary's nodes their indices, and every tet its corners.
    /// oracle: property spec E4-09 (Outputs, `Improved`)
    #[test]
    fn the_nodes_kept_stay_in_order() {
        let r = ball(&crowd(3));
        let mut m = Mesh::new(&r.mesh);
        let gone = WALL + 1;
        let into = WALL;
        m.merge(gone, into);
        let corners = |nodes: &[Point3], tets: &[[usize; 4]]| {
            tets.iter().map(|t| t.map(|v| nodes[v])).collect::<Vec<_>>()
        };
        let live: Vec<_> = (0..m.t.len())
            .filter(|&i| m.alive[i])
            .map(|i| m.t[i])
            .collect();
        let want = corners(&m.pt, &live);
        let (nodes, tets) = m.compact();
        let mut kept = r.mesh.nodes.clone();
        kept.remove(gone);
        assert_eq!(nodes, kept);
        assert_eq!(corners(&nodes, &tets), want);
    }

    /// Given a mesh at its node cap with a tet under 25 degrees; when points are inserted, first with no node taken out and then
    /// with one; then the cap stops the first and not the second.
    /// oracle: property spec E4-09 (step 5: insertion while the node count is under `max_nodes`), a node taken out not counted
    #[test]
    fn a_node_taken_out_leaves_room_under_the_cap() {
        let r = ball(&crowd(1));
        let cap = r.mesh.nodes.len();
        for (merged, capped) in [(0, true), (1, false)] {
            let mut ops = Ops {
                merged,
                ..Ops::default()
            };
            let mut m = Mesh::new(&r.mesh);
            m.insert_pass(&mut ops, cap);
            assert_eq!(
                (ops.inserted == 0, ops.capped),
                (capped, true),
                "{merged} taken out"
            );
        }
    }
}
