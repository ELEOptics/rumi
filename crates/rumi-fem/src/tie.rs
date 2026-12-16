//! Node-to-face tie rows (ADR-0079): each node of the slave face tag held to the master tag's faces.

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

use crate::pressure::shape6;
use crate::{Constraint, Error};

/// A tie of two boundary face tags of one mesh, by name: the slave's nodes are held to the master's faces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tie {
    /// The face tag whose nodes are eliminated.
    pub slave: String,
    /// The face tag whose faces carry the interpolation.
    pub master: String,
}

/// The master face's shape functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interp {
    /// The 6-node quadratic triangle; the slave's corner and mid-edge nodes are tied.
    Tri6,
    /// The 3-node triangle; the slave's corner nodes are tied.
    Tri3,
}

type V3 = [f64; 3];

fn xyz(mesh: &VolumeMesh, n: usize) -> V3 {
    let p = &mesh.nodes[n];
    [p.x.value(), p.y.value(), p.z.value()]
}

fn point(v: V3) -> Point3 {
    Point3 {
        x: Length::new(v[0]),
        y: Length::new(v[1]),
        z: Length::new(v[2]),
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Where a slave node sits on one master triangle `[a, b, c]` (mm): its area coordinates, and its distance
/// off the triangle's plane.
struct Hit {
    l: [f64; 3],
    off_plane: f64,
    /// Whether `orient3d` puts it inside the triangle's prism (on an edge counts as inside).
    inside: bool,
}

fn locate(tri: [V3; 3], q: V3) -> Option<Hit> {
    let [a, b, c] = tri;
    let n = cross(sub(b, a), sub(c, a));
    let area2 = dot(n, n).sqrt();
    if area2 == 0.0 {
        return None;
    }
    let off_plane = dot(sub(q, a), n) / area2;
    // area coordinates of the projection: l_a = ((b - q) x (c - q)) . n / |n|^2, and cyclically
    let l = [
        dot(cross(sub(b, q), sub(c, q)), n) / (area2 * area2),
        dot(cross(sub(c, q), sub(a, q)), n) / (area2 * area2),
        dot(cross(sub(a, q), sub(b, q)), n) / (area2 * area2),
    ];
    // The apex is off the face by the triangle's longest edge; a side plane (edge, apex) is then a plane
    // through the edge standing on the face, and `orient3d` says on which side of it `q` lies.
    let reach = [sub(b, a), sub(c, b), sub(a, c)]
        .iter()
        .map(|e| dot(*e, *e).sqrt())
        .fold(0.0, f64::max);
    let apex = point([
        (a[0] + b[0] + c[0]) / 3.0 + n[0] / area2 * reach,
        (a[1] + b[1] + c[1]) / 3.0 + n[1] / area2 * reach,
        (a[2] + b[2] + c[2]) / 3.0 + n[2] / area2 * reach,
    ]);
    let q = point(q);
    let inside = [(a, b, c), (b, c, a), (c, a, b)]
        .iter()
        .all(|&(e0, e1, other)| {
            let (e0, e1) = (point(e0), point(e1));
            let own = orient3d(e0, e1, apex, point(other));
            let side = orient3d(e0, e1, apex, q);
            side == own || side == Orientation::Zero
        });
    Some(Hit {
        l,
        off_plane,
        inside,
    })
}

/// The rows tying the nodes of `tie.slave` (corners, and the mid-edge nodes for [`Interp::Tri6`]) to the
/// faces of `tie.master`: `components` rows per slave node, one per dof component (3 for a displacement,
/// 1 for a temperature, which passes [`Interp::Tri3`]; 0 is refused), `u_s = Σ N_i(ξ) u_i`
/// at the master triangle the node lies on (ADR-0079). Slave nodes are not moved; a node on a master
/// vertex (or, for Tri6, mid-edge node) gets that one node with weight 1. A node on a shared edge goes to
/// the first of its triangles.
///
/// The point-in-triangle decision is `rumi_predicates::orient3d` against an apex off the face (ADR-0007).
/// A node farther than `COINCIDENT` off every master triangle's plane, or outside every triangle by more
/// than `COINCIDENT` when the exact test finds none, is [`Error::Constraint`] naming the node and the tie.
///
/// Refused: a master tag with quads ([`Error::NotImplemented`], row AX), a node on both tags, a tag the
/// mesh does not have, and for Tri6 a master without mid-edge nodes.
pub fn tie_rows(
    mesh: &VolumeMesh,
    tie: &Tie,
    interp: Interp,
    components: usize,
) -> Result<Vec<Constraint>, Error> {
    let arrow = format!("{}→{}", tie.slave, tie.master);
    let refuse = |first: usize, detail: String| Error::Constraint {
        first,
        second: None,
        detail: format!("tie {arrow}: {detail}"),
    };
    if components == 0 {
        return Err(refuse(0, "components is 0".into()));
    }
    if mesh
        .boundary_quads
        .get(&tie.master)
        .is_some_and(|q| !q.is_empty())
    {
        return Err(Error::NotImplemented {
            what: "a tie to a master face tag with quads (row AX)",
        });
    }
    let tris = mesh.boundary.get(&tie.master).filter(|t| !t.is_empty());
    let Some(tris) = tris else {
        return Err(refuse(
            0,
            format!("master face tag {:?} has no triangles", tie.master),
        ));
    };
    let mids = mesh.boundary_mids.get(&tie.master);
    if interp == Interp::Tri6 && mids.is_none_or(|m| m.len() != tris.len()) {
        return Err(refuse(
            0,
            format!(
                "master face tag {:?} has no mid-edge nodes for Tri6",
                tie.master
            ),
        ));
    }
    let slaves = mesh.face_nodes(&tie.slave, interp == Interp::Tri6);
    if slaves.is_empty() {
        return Err(refuse(
            0,
            format!("slave face tag {:?} has no nodes", tie.slave),
        ));
    }
    let master_nodes = mesh.face_nodes(&tie.master, true);
    let coincident = COINCIDENT.length().value();
    let mut rows = Vec::with_capacity(components * slaves.len());
    for &node in &slaves {
        if master_nodes.binary_search(&node).is_ok() {
            return Err(refuse(rows.len(), format!("node {node} is on both tags")));
        }
        let q = xyz(mesh, node);
        let corners = |t: usize| tris[t].map(|n| xyz(mesh, n));
        let mut found: Option<(usize, [f64; 3])> = None;
        // the exact test first, then the nearest triangle within COINCIDENT of the node
        let mut nearest: Option<(f64, usize, [f64; 3])> = None;
        for t in 0..tris.len() {
            let Some(hit) = locate(corners(t), q) else {
                continue;
            };
            if hit.off_plane.abs() > coincident {
                continue;
            }
            if hit.inside {
                found = Some((t, hit.l));
                break;
            }
            let l = hit.l.map(|v| v.max(0.0));
            let sum: f64 = l.iter().sum();
            let l = l.map(|v| v / sum);
            let c = corners(t);
            let at: V3 = std::array::from_fn(|k| (0..3).map(|i| l[i] * c[i][k]).sum());
            let d = dot(sub(at, q), sub(at, q)).sqrt();
            if nearest.is_none_or(|(best, ..)| d < best) {
                nearest = Some((d, t, l));
            }
        }
        if found.is_none() {
            found = nearest
                .filter(|&(d, ..)| d <= coincident)
                .map(|(_, t, l)| (t, l));
        }
        let Some((t, l)) = found else {
            return Err(refuse(
                rows.len(),
                format!(
                    "slave node {node} is off every master triangle by more than COINCIDENT ({coincident} mm)"
                ),
            ));
        };
        let mut nodes = tris[t].to_vec();
        let mut w: Vec<f64> = l.to_vec();
        if interp == Interp::Tri6 {
            nodes.extend(mids.expect("checked")[t]);
            w = shape6(l).to_vec();
        }
        let same = nodes.iter().position(|&m| {
            let d = sub(xyz(mesh, m), q);
            dot(d, d).sqrt() <= coincident
        });
        let terms: Vec<(usize, f64)> = match same {
            Some(i) => vec![(nodes[i], 1.0)],
            None => nodes.into_iter().zip(w).collect(),
        };
        for c in 0..components {
            rows.push(Constraint {
                slave: (node, c),
                terms: terms.iter().map(|&(m, w)| ((m, c), w)).collect(),
                gap: None,
                b: 0.0,
            });
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use rumi_core::Length;
    use rumi_core::Point3;
    use rumi_core::tolerance::MPC_ROUND_OFF_REL;

    use super::*;

    fn p(x: f64, y: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        }
    }

    /// Master tag `m`: the square [0, 2]² as two Tri6 (nodes 0..8); slave tag `s`: one Tri6 (nodes 9..14).
    fn mesh() -> VolumeMesh {
        let mut mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0),
                p(2.0, 0.0),
                p(2.0, 2.0),
                p(0.0, 2.0),
                p(1.0, 0.0),
                p(2.0, 1.0),
                p(1.0, 1.0),
                p(1.0, 2.0),
                p(0.0, 1.0),
                // slave corners: interior of the lower triangle, interior of the upper, off every vertex
                p(1.5, 0.25),
                p(0.5, 1.75),
                p(1.2, 0.3),
                // slave mid-edge nodes: on the shared diagonal, interior of upper, interior of lower
                p(1.0, 1.0),
                p(0.3, 0.9),
                p(1.7, 0.5),
            ],
            ..VolumeMesh::default()
        };
        mesh.boundary.insert("m".into(), vec![[0, 1, 2], [0, 2, 3]]);
        mesh.boundary_mids
            .insert("m".into(), vec![[4, 5, 6], [6, 7, 8]]);
        mesh.boundary.insert("s".into(), vec![[9, 10, 11]]);
        mesh.boundary_mids.insert("s".into(), vec![[12, 13, 14]]);
        mesh
    }

    fn tie() -> Tie {
        Tie {
            slave: "s".into(),
            master: "m".into(),
        }
    }

    /// Component `c` of the linear field `1 + c + (2 + c) x + 3 y - 4 z` at a point.
    fn field(c: usize, q: Point3) -> f64 {
        let c = c as f64;
        1.0 + c + (2.0 + c) * q.x.value() + 3.0 * q.y.value() - 4.0 * q.z.value()
    }

    fn assert_linear_fields(mesh: &VolumeMesh, rows: &[Constraint], slaves: &[usize]) {
        assert_eq!(rows.len(), 3 * slaves.len());
        let tol = MPC_ROUND_OFF_REL.ratio().value();
        for row in rows {
            let (node, c) = row.slave;
            assert!(slaves.contains(&node), "unexpected slave node {node}");
            let sum: f64 = row.terms.iter().map(|t| t.1).sum();
            assert!(
                (sum - 1.0).abs() <= tol,
                "weights of node {node} sum to {sum}"
            );
            let got: f64 = row
                .terms
                .iter()
                .map(|&((m, mc), w)| {
                    assert_eq!(mc, c, "a row's masters carry its own component");
                    w * field(c, mesh.nodes[m])
                })
                .sum();
            let want = field(c, mesh.nodes[node]);
            assert!(
                (got - want).abs() <= tol * want.abs().max(1.0),
                "node {node} component {c}: {got} vs {want}"
            );
            assert_eq!((row.gap, row.b), (None, 0.0));
        }
    }

    #[test]
    fn tri6_rows_reproduce_every_linear_field() {
        // oracle: closed form: a Tri6 interpolates a linear field exactly (Zienkiewicz-Taylor-Zhu, ch. 6)
        let mesh = mesh();
        let rows = tie_rows(&mesh, &tie(), Interp::Tri6, 3).unwrap();
        assert_linear_fields(&mesh, &rows, &[9, 10, 11, 12, 13, 14]);
    }

    #[test]
    fn tri3_rows_reproduce_every_linear_field_and_skip_mid_nodes() {
        // oracle: closed form: a Tri3 interpolates a linear field exactly
        let mesh = mesh();
        let rows = tie_rows(&mesh, &tie(), Interp::Tri3, 3).unwrap();
        assert_linear_fields(&mesh, &rows, &[9, 10, 11]);
        assert!(rows.iter().all(|r| r.terms.len() == 3));
    }

    #[test]
    fn a_slave_on_a_master_vertex_gets_one_term_of_weight_one() {
        // oracle: closed form: N_i at node j is the Kronecker delta
        let mut mesh = mesh();
        mesh.nodes[11] = p(2.0, 2.0);
        for interp in [Interp::Tri6, Interp::Tri3] {
            let rows = tie_rows(&mesh, &tie(), interp, 3).unwrap();
            let row = rows.iter().find(|r| r.slave == (11, 1)).unwrap();
            assert_eq!(row.terms, vec![((2, 1), 1.0)]);
        }
    }

    #[test]
    fn a_slave_off_every_master_triangle_is_refused_naming_node_and_tie() {
        let mut mesh = mesh();
        mesh.nodes[10].z = Length::new(0.5);
        let e = tie_rows(&mesh, &tie(), Interp::Tri3, 3)
            .unwrap_err()
            .to_string();
        assert!(e.contains("node 10") && e.contains("s→m"), "{e}");
        mesh.nodes[10] = p(3.0, 1.0);
        let e = tie_rows(&mesh, &tie(), Interp::Tri3, 3)
            .unwrap_err()
            .to_string();
        assert!(e.contains("node 10") && e.contains("s→m"), "{e}");
    }

    #[test]
    fn a_master_tag_with_quads_is_not_implemented() {
        let mut mesh = mesh();
        mesh.boundary_quads.insert("m".into(), vec![[0, 1, 2, 3]]);
        let e = tie_rows(&mesh, &tie(), Interp::Tri6, 3).unwrap_err();
        assert_eq!(
            e.to_string(),
            "not implemented: a tie to a master face tag with quads (row AX)"
        );
    }

    #[test]
    fn a_node_on_both_tags_is_refused() {
        let mut mesh = mesh();
        mesh.boundary.insert("s".into(), vec![[9, 10, 2]]);
        let e = tie_rows(&mesh, &tie(), Interp::Tri3, 3)
            .unwrap_err()
            .to_string();
        assert!(e.contains("node 2") && e.contains("s→m"), "{e}");
    }

    #[test]
    fn one_component_gives_component_zero_of_the_three_component_rows() {
        let mesh = mesh();
        let all = tie_rows(&mesh, &tie(), Interp::Tri3, 3).unwrap();
        let one = tie_rows(&mesh, &tie(), Interp::Tri3, 1).unwrap();
        let zero: Vec<_> = all.into_iter().filter(|r| r.slave.1 == 0).collect();
        assert_eq!(one.len(), 3);
        assert_eq!(one, zero);
        let e = tie_rows(&mesh, &tie(), Interp::Tri3, 0)
            .unwrap_err()
            .to_string();
        assert!(e.contains("components is 0"), "{e}");
    }
}
