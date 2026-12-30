//! The topology checks on a conforming `VolumeMesh`: manifoldness and Euler, over every cell.

use std::collections::{BTreeMap, BTreeSet};

use rumi_mesh::VolumeMesh;

use crate::mesh::{Cell, FaceMap, cells, key_nodes, noun};
use crate::{Check, Report, Site, Violation};

/// Union-find with path halving.
struct Dsu(Vec<usize>);

impl Dsu {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a] = b;
    }
}

/// The cells around each vertex, and around each edge, are connected through shared faces that contain it.
/// A cell's corner (or edge) is one slot; two cells sharing a face join the slots of that face's nodes (and
/// edges); a vertex or edge whose slots fall into more than one set is a pinch. Needs a conforming mesh.
pub(crate) fn manifoldness(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Manifoldness);
    let cells = cells(mesh);
    // Each cell's first vertex slot and first edge slot.
    let mut first = Vec::with_capacity(cells.len());
    let (mut n_vertex, mut n_edge) = (0, 0);
    for cell in &cells {
        first.push((n_vertex, n_edge));
        n_vertex += cell.nodes.len();
        n_edge += cell.edges.len();
    }
    let ends = |c: usize, [i, j]: [usize; 2]| {
        let nodes = cells[c].nodes;
        [nodes[i].min(nodes[j]), nodes[i].max(nodes[j])]
    };
    let mut vertices = Dsu::new(n_vertex);
    let mut edges = Dsu::new(n_edge);
    for (key, owners) in faces {
        let &[c1, c2] = owners.as_slice() else {
            continue;
        };
        let face = key_nodes(key);
        for &n in face {
            let corner =
                |c: usize| first[c].0 + cells[c].nodes.iter().position(|&m| m == n).unwrap_or(0);
            vertices.union(corner(c1), corner(c2));
        }
        // A cell's edges with both ends on a face are that face's edges.
        for (k, &edge) in cells[c1].edges.iter().enumerate() {
            let at = ends(c1, edge);
            if !at.iter().all(|n| face.contains(n)) {
                continue;
            }
            if let Some(l) = cells[c2].edges.iter().position(|&e| ends(c2, e) == at) {
                edges.union(first[c1].1 + k, first[c2].1 + l);
            }
        }
    }
    let mut at_vertex: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut at_edge: BTreeMap<[usize; 2], BTreeSet<usize>> = BTreeMap::new();
    for (c, cell) in cells.iter().enumerate() {
        for (k, &n) in cell.nodes.iter().enumerate() {
            at_vertex
                .entry(n)
                .or_default()
                .insert(vertices.find(first[c].0 + k));
        }
        for (k, &edge) in cell.edges.iter().enumerate() {
            at_edge
                .entry(ends(c, edge))
                .or_default()
                .insert(edges.find(first[c].1 + k));
        }
    }
    let noun = noun(mesh);
    for (n, sets) in at_vertex {
        if sets.len() > 1 {
            report.violations.push(Violation {
                check: Check::Manifoldness,
                site: Site::Node(n),
                why: format!("has {} separate groups of {noun}s around it", sets.len()),
            });
        }
    }
    for ([a, b], sets) in at_edge {
        if sets.len() > 1 {
            report.violations.push(Violation {
                check: Check::Manifoldness,
                site: Site::Edge(a, b),
                why: format!("has {} separate groups of {noun}s around it", sets.len()),
            });
        }
    }
}

/// 2·(V − E + F − C) of the cells equals V − E + F of the skin (the faces in exactly one cell), in integers.
/// V, E, F count the vertices, edges and faces the cells use.
pub(crate) fn euler(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Euler);
    let cells = cells(mesh);
    let edges_of = |cell: &Cell| -> Vec<[usize; 2]> {
        cell.edges
            .iter()
            .map(|&[i, j]| {
                let (a, b) = (cell.nodes[i], cell.nodes[j]);
                [a.min(b), a.max(b)]
            })
            .collect()
    };
    let nodes: BTreeSet<usize> = cells.iter().flat_map(|c| c.nodes).copied().collect();
    let edges: BTreeSet<[usize; 2]> = cells.iter().flat_map(edges_of).collect();
    let skin: Vec<(&[usize], usize)> = faces
        .iter()
        .filter(|(_, owners)| owners.len() == 1)
        .map(|(key, owners)| (key_nodes(key), owners[0]))
        .collect();
    let skin_nodes: BTreeSet<usize> = skin.iter().flat_map(|(f, _)| f.iter().copied()).collect();
    let skin_edges: BTreeSet<[usize; 2]> = skin
        .iter()
        .flat_map(|&(face, owner)| {
            edges_of(&cells[owner])
                .into_iter()
                .filter(move |e| e.iter().all(|n| face.contains(n)))
        })
        .collect();
    let chi = |v: usize, e: usize, f: usize, c: usize| v as i64 - e as i64 + f as i64 - c as i64;
    let volume = chi(nodes.len(), edges.len(), faces.len(), cells.len());
    let surface = chi(skin_nodes.len(), skin_edges.len(), skin.len(), 0);
    if 2 * volume != surface {
        report.violations.push(Violation {
            check: Check::Euler,
            site: Site::Mesh,
            why: format!(
                "has 2*chi of the {}s {} but chi of the skin {surface}",
                noun(mesh),
                2 * volume
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rumi_core::{Length, Point3};
    use rumi_mesh::VolumeMesh;

    use crate::{Check, Site, Validate};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Two tets on the face 0 1 2: the corner tet above it (apex 3) and its mirror below (apex 4). V = 5,
    /// E = 9, F = 7, T = 2, so V - E + F - T = 1 and the skin (6 triangles, 5 nodes, 9 edges) has chi 2.
    fn two_tets() -> VolumeMesh {
        VolumeMesh {
            nodes: vec![
                p(0., 0., 0.),
                p(1., 0., 0.),
                p(0., 1., 0.),
                p(0., 0., 1.),
                p(0., 0., -1.),
            ],
            tets: vec![[0, 1, 2, 3], [0, 2, 1, 4]],
            regions: vec!["r".to_string(); 2],
            boundary: BTreeMap::from([(
                "gmsh:1".to_string(),
                vec![
                    [0, 1, 3],
                    [0, 3, 2],
                    [1, 2, 3],
                    [0, 2, 4],
                    [0, 4, 1],
                    [1, 4, 2],
                ],
            )]),
            ..Default::default()
        }
    }

    #[test]
    fn two_tets_sharing_a_face_are_manifold_with_euler_1() {
        // oracle: property Euler-Poincare for a 3-ball: V - E + F - T = 1 (hand count above), and the skin
        // is a sphere, chi = 2.
        let report = two_tets().validate();
        assert_eq!(
            report.ran(),
            [
                Check::Index,
                Check::Orientation,
                Check::Conformity,
                Check::Watertightness,
                Check::Manifoldness,
                Check::Euler
            ]
        );
        assert!(report.is_pass(), "{report}");
    }

    #[test]
    fn tets_pinched_at_a_vertex_fail_manifoldness_and_euler() {
        // oracle: property a vertex whose tets form two groups is not a manifold point; two corner tets
        // sharing only node 0 have 2*chi of the tets 2 and chi of the skin 3 (V = 7, E = 12, F = 8).
        let mut mesh = two_tets();
        mesh.nodes = vec![
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(-1., 0., 0.),
            p(0., -1., 0.),
            p(0., 0., -1.),
        ];
        mesh.tets = vec![[0, 1, 2, 3], [0, 5, 4, 6]];
        mesh.boundary = BTreeMap::from([(
            "gmsh:1".to_string(),
            vec![
                [0, 2, 1],
                [0, 1, 3],
                [0, 3, 2],
                [1, 2, 3],
                [0, 4, 5],
                [0, 6, 4],
                [0, 5, 6],
                [4, 6, 5],
            ],
        )]);
        let report = mesh.validate();
        let at: Vec<_> = report
            .violations()
            .iter()
            .filter(|v| matches!(v.check, Check::Manifoldness | Check::Euler))
            .map(|v| (v.check, v.site.clone()))
            .collect();
        assert_eq!(
            at,
            [
                (Check::Manifoldness, Site::Node(0)),
                (Check::Euler, Site::Mesh)
            ],
            "{report}"
        );
    }
}
