//! Boundary recovery: a conforming tetrahedral mesh of one solid's surface (spec E4-07, plan #1310).
//!
//! The entry point and its types; the skeleton returns `NotImplemented` until the algorithm lands.

use std::collections::HashSet;

use rumi_core::Point3;
use rumi_mesh::{SurfaceMesh, VolumeMesh};
use rumi_predicates::{Orientation, orient3d};

use crate::TetError;
use crate::triangulation::{INFINITE, TetId, Triangulation};

/// The flip bound per missing edge (spec E4-07 step 4): `FLIPS_PER_TET * k + FLIPS_BASE`, `k` the tets the
/// segment crosses at the start. Reaching it leaves the edge missing, so a flip cycle ends and never hangs.
const FLIPS_PER_TET: usize = 8;
const FLIPS_BASE: usize = 32;

/// A Steiner point added to make the surface conform.
#[derive(Debug, Clone, PartialEq)]
pub struct Steiner {
    /// Where the point is.
    pub at: Point3,
    /// The face tag of the edge it splits.
    pub tag: String,
}

/// The conforming mesh of a solid and the Steiner points it needed.
#[derive(Debug, Clone)]
pub struct Recovered {
    /// Nodes: the surface's, then the Steiner points in insertion order.
    pub mesh: VolumeMesh,
    /// Every Steiner point in insertion order.
    pub steiner: Vec<Steiner>,
}

/// The conforming tetrahedral mesh of the solid bounded by `surface`, with no Steiner point on a face
/// whose tag is in `protected`. Tags are opaque strings.
///
/// Not implemented yet: always `TetError::NotImplemented`.
pub fn recover(surface: &SurfaceMesh, protected: &[&str]) -> Result<Recovered, TetError> {
    let _ = (surface, protected);
    Err(TetError::NotImplemented)
}

/// The distinct edges of the surface's triangles as sorted node-index pairs, in ascending order.
#[allow(dead_code)] // called by the carve item (#1317)
pub(crate) fn surface_edges(surface: &SurfaceMesh) -> Vec<[u32; 2]> {
    let mut edges: Vec<[u32; 2]> = surface
        .boundary
        .values()
        .flatten()
        .flat_map(|t| {
            [(0, 1), (1, 2), (2, 0)].map(|(i, j)| {
                let (a, b) = (t[i] as u32, t[j] as u32);
                [a.min(b), a.max(b)]
            })
        })
        .collect();
    edges.sort_unstable();
    edges.dedup();
    edges
}

/// Whether `x` and `y` are strictly opposite orientations.
fn opposite(x: Orientation, y: Orientation) -> bool {
    matches!(
        (x, y),
        (Orientation::Positive, Orientation::Negative)
            | (Orientation::Negative, Orientation::Positive)
    )
}

impl Triangulation {
    fn side(&self, v: [u32; 4]) -> Orientation {
        let [a, b, c, d] = v.map(|i| self.points[i as usize]);
        orient3d(a, b, c, d)
    }

    /// What the segment `a`-`b` crosses in the finite tets: facets it passes through (`(tet, slot)`) and
    /// edges it meets, found by `orient3d` signs. An edge is met properly (the segment is not an end of
    /// it and is not through a vertex of it).
    fn crossings(&self, a: u32, b: u32) -> (Vec<(TetId, usize)>, Vec<[u32; 2]>) {
        let (mut facets, mut edges) = (Vec::new(), Vec::new());
        for (id, tet) in self.tets.iter().enumerate() {
            if tet.is_ghost() {
                continue;
            }
            for i in 0..4 {
                let [p, q, r] = {
                    let mut f = [0; 3];
                    let mut n = 0;
                    for (s, &x) in tet.v.iter().enumerate() {
                        if s != i {
                            f[n] = x;
                            n += 1;
                        }
                    }
                    f
                };
                let w = tet.v[i];
                let (sa, sb) = (self.side([p, q, r, a]), self.side([p, q, r, b]));
                if sa == Orientation::Zero && sb == Orientation::Zero {
                    // Segment in the facet's plane: an edge of the facet it crosses, sides taken against `w`.
                    for (x, y) in [(p, q), (q, r), (r, p)] {
                        let across_edge =
                            opposite(self.side([x, y, a, w]), self.side([x, y, b, w]));
                        let across_seg = opposite(self.side([a, b, x, w]), self.side([a, b, y, w]));
                        if across_edge && across_seg {
                            edges.push([x.min(y), x.max(y)]);
                        }
                    }
                } else if opposite(sa, sb) {
                    let ss = [
                        self.side([a, b, p, q]),
                        self.side([a, b, q, r]),
                        self.side([a, b, r, p]),
                    ];
                    let (pos, neg, zero) = (
                        ss.iter().filter(|&&s| s == Orientation::Positive).count(),
                        ss.iter().filter(|&&s| s == Orientation::Negative).count(),
                        ss.iter().filter(|&&s| s == Orientation::Zero).count(),
                    );
                    if pos == 3 || neg == 3 {
                        facets.push((id as TetId, i));
                    } else if zero == 1 && (pos == 2 || neg == 2) {
                        let k = ss.iter().position(|&s| s == Orientation::Zero).unwrap();
                        let (x, y) = [(p, q), (q, r), (r, p)][k];
                        edges.push([x.min(y), x.max(y)]);
                    }
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        (facets, edges)
    }

    /// One flip that removes something the segment `a`-`b` crosses; `false` if none applies.
    /// An edge in `marked` (already recovered) is never flipped away.
    fn flip_one_crossing(&mut self, a: u32, b: u32, marked: &HashSet<[u32; 2]>) -> bool {
        let (facets, edges) = self.crossings(a, b);
        for [d, e] in edges {
            if d == INFINITE || e == INFINITE || marked.contains(&[d, e]) {
                continue;
            }
            let Some(start) = self.find_edge(d, e) else {
                continue;
            };
            let Some((ring, verts)) = self.edge_ring(start, d, e) else {
                continue;
            };
            match ring.len() {
                3 if self.flip32(start, d, e) => return true,
                4 => {
                    for k in 0..2 {
                        let diag = [verts[k], verts[k + 2]];
                        if self.flip44(start, d, e, diag) {
                            return true;
                        }
                    }
                }
                _ => {}
            }
        }
        facets.into_iter().any(|(t, i)| self.flip23(t, i))
    }

    /// The number of distinct finite tets the segment `a`-`b` passes through: those across a crossed
    /// facet or around a crossed edge.
    fn crossed_tets(&self, a: u32, b: u32) -> usize {
        let (facets, edges) = self.crossings(a, b);
        let mut tets: HashSet<TetId> = HashSet::new();
        for (t, i) in facets {
            tets.insert(t);
            tets.insert(self.tets[t as usize].adj[i]);
        }
        for [d, e] in edges {
            if let Some((ring, _)) = self.find_edge(d, e).and_then(|s| self.edge_ring(s, d, e)) {
                tets.extend(ring);
            }
        }
        tets.retain(|&t| !self.tets[t as usize].is_ghost());
        tets.len()
    }

    /// Recover the edge `a`-`b` by flips that spare the `marked` edges; `true` if it is in the
    /// triangulation after.
    fn recover_edge(&mut self, a: u32, b: u32, marked: &HashSet<[u32; 2]>) -> bool {
        if self.find_edge(a, b).is_some() {
            return true;
        }
        let bound = FLIPS_PER_TET * self.crossed_tets(a, b) + FLIPS_BASE;
        for _ in 0..bound {
            if self.find_edge(a, b).is_some() {
                return true;
            }
            if !self.flip_one_crossing(a, b, marked) {
                return false;
            }
        }
        self.find_edge(a, b).is_some()
    }
}

/// Recover each of `edges` (sorted node-index pairs) in `tri` by flips, in order; the edges flips cannot
/// recover, in input order. Every edge present or recovered is marked and no later flip removes it. No
/// Steiner point is added.
#[allow(dead_code)] // called by the carve item (#1317)
pub(crate) fn recover_edges(tri: &mut Triangulation, edges: &[[u32; 2]]) -> Vec<[u32; 2]> {
    let mut marked = HashSet::new();
    let mut missing = Vec::new();
    for &[a, b] in edges {
        if tri.recover_edge(a, b, &marked) {
            marked.insert([a.min(b), a.max(b)]);
        } else {
            missing.push([a, b]);
        }
    }
    missing
}

impl Triangulation {
    /// Whether some tet holds all three of `tri`, so they are a facet of the store.
    fn has_facet(&self, tri: [u32; 3]) -> bool {
        self.tets
            .iter()
            .any(|t| tri.iter().all(|x| t.v.contains(x)))
    }

    /// The edges of finite tets that cross the interior of triangle `abc` properly: the endpoints are
    /// strictly on opposite sides of its plane and the segment is strictly inside each of its edges.
    fn triangle_crossings(&self, [a, b, c]: [u32; 3]) -> Vec<[u32; 2]> {
        let mut out = Vec::new();
        for tet in self.tets.iter().filter(|t| !t.is_ghost()) {
            for i in 0..4 {
                for j in i + 1..4 {
                    let (d, e) = (tet.v[i].min(tet.v[j]), tet.v[i].max(tet.v[j]));
                    if [a, b, c].contains(&d) || [a, b, c].contains(&e) {
                        continue;
                    }
                    if !opposite(self.side([a, b, c, d]), self.side([a, b, c, e])) {
                        continue;
                    }
                    let s = [
                        self.side([d, e, a, b]),
                        self.side([d, e, b, c]),
                        self.side([d, e, c, a]),
                    ];
                    if s[0] != Orientation::Zero && s[1] == s[0] && s[2] == s[0] {
                        out.push([d, e]);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// One 3-2 or 4-4 flip that removes an edge crossing `tri`; `false` if none applies.
    fn flip_one_triangle_crossing(&mut self, tri: [u32; 3], marked: &HashSet<[u32; 2]>) -> bool {
        for [d, e] in self.triangle_crossings(tri) {
            if marked.contains(&[d, e]) {
                continue;
            }
            let Some(start) = self.find_edge(d, e) else {
                continue;
            };
            let Some((ring, verts)) = self.edge_ring(start, d, e) else {
                continue;
            };
            match ring.len() {
                3 if self.flip32(start, d, e) => return true,
                4 => {
                    for k in 0..2 {
                        if self.flip44(start, d, e, [verts[k], verts[k + 2]]) {
                            return true;
                        }
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Recover the triangle `tri` by flips that spare the `marked` edges; `true` if it is a facet after.
    fn recover_facet(&mut self, tri: [u32; 3], marked: &HashSet<[u32; 2]>) -> bool {
        if self.has_facet(tri) {
            return true;
        }
        let mut tets: HashSet<TetId> = HashSet::new();
        for [d, e] in self.triangle_crossings(tri) {
            if let Some((ring, _)) = self.find_edge(d, e).and_then(|s| self.edge_ring(s, d, e)) {
                tets.extend(ring);
            }
        }
        tets.retain(|&t| !self.tets[t as usize].is_ghost());
        let bound = FLIPS_PER_TET * tets.len() + FLIPS_BASE;
        for _ in 0..bound {
            if self.has_facet(tri) {
                return true;
            }
            if !self.flip_one_triangle_crossing(tri, marked) {
                return false;
            }
        }
        self.has_facet(tri)
    }
}

/// Recover each of `triangles` (node-index triples) in `tri` by flips, in order, once every one of `edges`
/// (the surface's edges, all present) is in `tri`; the triangles flips cannot recover, in input order. Edges
/// are never flipped away. No Steiner point is added.
#[allow(dead_code)] // called by the carve item (#1317)
pub(crate) fn recover_facets(
    tri: &mut Triangulation,
    triangles: &[[u32; 3]],
    edges: &[[u32; 2]],
) -> Vec<[u32; 3]> {
    let marked: HashSet<[u32; 2]> = edges.iter().map(|&[a, b]| [a.min(b), a.max(b)]).collect();
    triangles
        .iter()
        .copied()
        .filter(|&t| !tri.recover_facet(t, &marked))
        .collect()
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

    fn box_surface() -> SurfaceMesh {
        let mut nodes = Vec::new();
        for x in [0., 1.] {
            for y in [0., 1.] {
                for z in [0., 1.] {
                    nodes.push(p(x, y, z));
                }
            }
        }
        // Node index = 4x + 2y + z. Two outward triangles per face.
        let faces = [
            ("-x", [[0, 1, 3], [0, 3, 2]]),
            ("+x", [[4, 6, 7], [4, 7, 5]]),
            ("-y", [[0, 4, 5], [0, 5, 1]]),
            ("+y", [[2, 3, 7], [2, 7, 6]]),
            ("-z", [[0, 2, 6], [0, 6, 4]]),
            ("+z", [[1, 5, 7], [1, 7, 3]]),
        ];
        let boundary = faces
            .iter()
            .map(|(t, tris)| (t.to_string(), tris.to_vec()))
            .collect();
        SurfaceMesh {
            nodes,
            boundary,
            shells: vec![faces.iter().map(|(t, _)| t.to_string()).collect()],
            genus: vec![0],
        }
    }

    #[test]
    fn a_boxs_surface_is_not_implemented() {
        let surface = box_surface();
        assert_eq!(surface.nodes.len(), 8);
        assert_eq!(surface.boundary.values().map(Vec::len).sum::<usize>(), 12);
        assert_eq!(
            recover(&surface, &[]).unwrap_err(),
            TetError::NotImplemented
        );
    }

    // oracle: closed-form. A bipyramid with far apexes has the triangle between them, so the apex edge is
    // missing and one 2-3 flip adds it; a cube's 12 edges and 6 face diagonals are the 18 of a 12-triangle
    // surface (Euler: E = 3F / 2).
    #[test]
    fn a_bipyramids_missing_apex_edge_is_recovered_by_one_23_flip() {
        let pts = vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., 2.),
            p(0., 0., -2.),
        ];
        let mut tri = crate::delaunay(&pts).unwrap();
        assert_eq!(tri.live_count(), 2);
        assert!(tri.find_edge(3, 4).is_none());
        assert!(recover_edges(&mut tri, &[[3, 4]]).is_empty());
        assert_eq!(tri.live_count(), 3);
        assert!(tri.is_closed());
        assert!(tri.find_edge(3, 4).is_some());
    }

    #[test]
    fn a_boxs_18_surface_edges_are_all_present_after_recovery() {
        let mut surface = box_surface();
        // Take the "-z" face's other diagonal when the Delaunay store holds this one (a hull edge, so
        // the recovery is a hull 4-4 flip): the surface then has an edge the store lacks.
        let tri = crate::delaunay(&surface.nodes).unwrap();
        let tris = surface.boundary.get_mut("-z").unwrap();
        let [t0, t1] = [tris[0], tris[1]];
        let shared: Vec<usize> = t0.iter().copied().filter(|x| t1.contains(x)).collect();
        let o0 = t0.iter().copied().find(|x| !shared.contains(x)).unwrap();
        let o1 = t1.iter().copied().find(|x| !shared.contains(x)).unwrap();
        if tri.find_edge(shared[0] as u32, shared[1] as u32).is_some() {
            *tris = vec![[o0, shared[0], o1], [o1, shared[1], o0]];
        }
        let edges = surface_edges(&surface);
        assert_eq!(edges.len(), 18);
        let mut tri = tri;
        let absent = edges
            .iter()
            .filter(|&&[a, b]| tri.find_edge(a, b).is_none())
            .count();
        assert!(absent > 0, "a diagonal is missing before recovery");
        assert!(recover_edges(&mut tri, &edges).is_empty());
        assert!(tri.is_closed());
        for [a, b] in edges {
            assert!(tri.find_edge(a, b).is_some(), "edge {a}-{b}");
        }
    }

    // oracle: closed-form. The bipyramid's apex edge 3-4 is the z axis; the segment 0-5 from (1,0,0) to
    // (-1,0,0) meets it at the origin, so recovering 0-5 would have to flip 3-4 away. 3-4 is recovered
    // first (sorted order), so it is marked and 0-5 is reported missing, never flipped in.
    #[test]
    fn a_recovered_edge_is_not_flipped_away_by_a_later_edge() {
        let pts = vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., 2.),
            p(0., 0., -2.),
            p(-1., 0., 0.),
        ];
        let mut tri = crate::delaunay(&pts).unwrap();
        assert!(tri.find_edge(3, 4).is_none() && tri.find_edge(0, 5).is_none());
        let missing = recover_edges(&mut tri, &[[3, 4], [0, 5]]);
        assert_eq!(missing, vec![[0, 5]]);
        assert!(tri.find_edge(3, 4).is_some());
        assert!(tri.is_closed());
    }

    // oracle: closed-form. After the apex edge 3-4 is recovered the equator triangle 0-1-2 is no longer a
    // facet: edge 3-4 crosses it with three tets around it, so one 3-2 flip makes 0-1-2 a facet again.
    #[test]
    fn a_triangle_crossed_by_one_tet_edge_is_recovered_by_a_32_flip() {
        let pts = vec![
            p(1., 0., 0.),
            p(-0.5, 0.75_f64.sqrt(), 0.),
            p(-0.5, -(0.75_f64.sqrt()), 0.),
            p(0., 0., 2.),
            p(0., 0., -2.),
        ];
        let mut tri = crate::delaunay(&pts).unwrap();
        assert!(recover_edges(&mut tri, &[[3, 4]]).is_empty());
        assert_eq!(tri.live_count(), 3);
        assert!(!tri.has_facet([0, 1, 2]));
        let edges = [[0, 1], [0, 2], [1, 2]];
        assert!(recover_facets(&mut tri, &[[0, 1, 2]], &edges).is_empty());
        assert_eq!(tri.live_count(), 2);
        assert!(tri.is_closed());
        assert!(tri.has_facet([0, 1, 2]));
        assert!(tri.find_edge(3, 4).is_none());
    }
}
