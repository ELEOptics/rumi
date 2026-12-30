//! Node-to-face tie rows (ADR-0079): each node of the slave face tag held to the master tag's faces.

use rumi_core::tolerance::{COINCIDENT, TIE_REACH};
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

/// Whether the slave's mid-edge nodes are tied. Each master face interpolates by its own shape functions:
/// a Quad4 bilinearly, a triangle by `Tri3` or, where the tag has mid-edge nodes and this is `Tri6`, `Tri6`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interp {
    /// The slave's corner and mid-edge nodes are tied; a master triangle interpolates by its 6-node
    /// quadratic shape functions.
    Tri6,
    /// The slave's corner nodes are tied; a master triangle interpolates linearly.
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

/// Where a slave node sits on one planar master quad `[x0, x1, x2, x3]` (counter-clockwise): its bilinear
/// weights `N_i(ξ, η)`, and its distance off the quad's plane.
struct QuadHit {
    n: [f64; 4],
    off_plane: f64,
    /// Whether it lies inside the quad's prism (on an edge counts as inside): the exact test on either of the
    /// quad's two triangles.
    inside: bool,
    /// The weights at `(ξ, η)` clamped to the quad, for the nearest-point fallback.
    clamped: [f64; 4],
}

fn bilinear(xi: f64, eta: f64) -> [f64; 4] {
    [
        0.25 * (1.0 - xi) * (1.0 - eta),
        0.25 * (1.0 + xi) * (1.0 - eta),
        0.25 * (1.0 + xi) * (1.0 + eta),
        0.25 * (1.0 - xi) * (1.0 + eta),
    ]
}

/// The distance of a quad's corners off their mean plane (mm): the twist `|(x0 - x1 + x2 - x3) . n| / 4`.
fn quad_twist(c: [V3; 4]) -> f64 {
    let n = cross(sub(c[2], c[0]), sub(c[3], c[1]));
    let len = dot(n, n).sqrt();
    if len == 0.0 {
        return 0.0;
    }
    let w: V3 = std::array::from_fn(|k| c[0][k] - c[1][k] + c[2][k] - c[3][k]);
    dot(w, n).abs() / len / 4.0
}

/// `(ξ, η)` of the point `q` by the closed-form inverse of the planar bilinear map
/// `x = a + b ξ + c η + d ξ η`: eliminating `ξ` leaves one quadratic in `η`; of its roots the one whose
/// larger coordinate is smaller (the nearer to the quad) is taken.
fn quad_xi_eta(c: [V3; 4], q: V3) -> Option<(f64, f64)> {
    let n = cross(sub(c[2], c[0]), sub(c[3], c[1]));
    let len = dot(n, n).sqrt();
    if len == 0.0 {
        return None;
    }
    let nh = n.map(|v| v / len);
    let comb =
        |s: [f64; 4]| -> V3 { std::array::from_fn(|k| (0..4).map(|i| s[i] * c[i][k]).sum()) };
    let a = comb([0.25; 4]);
    let b = comb([-0.25, 0.25, 0.25, -0.25]);
    let cc = comb([-0.25, -0.25, 0.25, 0.25]);
    let d = comb([0.25, -0.25, 0.25, -0.25]);
    let r = sub(q, a);
    let x = |u: V3, v: V3| dot(cross(u, v), nh);
    let (qa, qb, qc) = (x(cc, d), x(cc, b) - x(r, d), -x(r, b));
    // Roots of qa η² + qb η + qc by the cancellation-free pair (q/qa, qc/q): a vanishing `qa` or `q` makes
    // one root non-finite, which is dropped, so no degenerate-case test (and no epsilon) is needed.
    let disc = qb * qb - 4.0 * qa * qc;
    let etas: Vec<f64> = if disc >= 0.0 {
        let q = -(qb + disc.sqrt().copysign(qb)) / 2.0;
        [q / qa, qc / q]
            .into_iter()
            .filter(|e| e.is_finite())
            .collect()
    } else {
        Vec::new()
    };
    etas.into_iter()
        .filter_map(|eta| {
            let e: V3 = std::array::from_fn(|k| b[k] + d[k] * eta);
            let ee = dot(e, e);
            if ee == 0.0 {
                return None;
            }
            let rc: V3 = std::array::from_fn(|k| r[k] - cc[k] * eta);
            Some((dot(rc, e) / ee, eta))
        })
        .min_by(|p, q| {
            let m = |t: &(f64, f64)| t.0.abs().max(t.1.abs());
            m(p).total_cmp(&m(q))
        })
}

/// The length of the edge of the face with corners `c` nearest `q` (mm).
fn nearest_edge(c: &[V3], q: V3) -> f64 {
    (0..c.len())
        .map(|i| {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            let e = sub(b, a);
            let len2 = dot(e, e);
            let t = if len2 == 0.0 {
                0.0
            } else {
                (dot(sub(q, a), e) / len2).clamp(0.0, 1.0)
            };
            let p: V3 = std::array::from_fn(|k| a[k] + t * e[k]);
            (dot(sub(q, p), sub(q, p)), len2.sqrt())
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map_or(0.0, |x| x.1)
}

fn locate_quad(c: [V3; 4], q: V3) -> Option<QuadHit> {
    let n = cross(sub(c[2], c[0]), sub(c[3], c[1]));
    let len = dot(n, n).sqrt();
    if len == 0.0 {
        return None;
    }
    let centre: V3 = std::array::from_fn(|k| c.iter().map(|v| v[k]).sum::<f64>() / 4.0);
    let off_plane = dot(sub(q, centre), n) / len;
    let (xi, eta) = quad_xi_eta(c, q)?;
    let inside = [[0, 1, 2], [0, 2, 3]]
        .iter()
        .any(|t| locate(t.map(|i| c[i]), q).is_some_and(|h| h.inside));
    Some(QuadHit {
        n: bilinear(xi, eta),
        off_plane,
        inside,
        clamped: bilinear(xi.clamp(-1.0, 1.0), eta.clamp(-1.0, 1.0)),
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
/// A face holds a node only when the node is within `COINCIDENT` of its plane: no gap normal to the master is tied,
/// inside the face or beside it (ADR-0079). A node the exact test finds in no face takes the nearest point of the
/// nearest such face (clamped) when it is off it, in the plane, by at most `TIE_REACH` times the length of that
/// face's nearest edge (`COINCIDENT` at least). Otherwise it is [`Error::Constraint`] naming the node, the tie and
/// the in-plane distance and reach applied, or that no face's plane holds the node (the message says "triangle",
/// "quad" or "face" by the master tag's face kinds).
///
/// A master quad interpolates bilinearly (Quad4, ADR-0088): `(ξ, η)` by the closed-form inverse of the planar
/// bilinear map, in or out by `orient3d` on the quad's two triangles. A tag may hold triangles and quads.
///
/// Refused: a master quad off its plane by more than `COINCIDENT` ([`Error::NotImplemented`], row AY), a node
/// on both tags, a tag the mesh does not have, and for Tri6 a master with triangles but no mid-edge nodes.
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
    let tris: &[[usize; 3]] = mesh.boundary.get(&tie.master).map_or(&[], Vec::as_slice);
    let quads: &[[usize; 4]] = mesh
        .boundary_quads
        .get(&tie.master)
        .map_or(&[], Vec::as_slice);
    if tris.is_empty() && quads.is_empty() {
        return Err(refuse(
            0,
            format!("master face tag {:?} has no faces", tie.master),
        ));
    }
    let coincident = COINCIDENT.length().value();
    if quads
        .iter()
        .any(|q| quad_twist(q.map(|n| xyz(mesh, n))) > coincident)
    {
        return Err(Error::NotImplemented {
            what: "a tie to a master quad off its plane by more than COINCIDENT (row AY)",
        });
    }
    // the master's face kind, named in the refusal: a triangle-only tag keeps "triangle"
    let kind = match (tris.is_empty(), quads.is_empty()) {
        (_, true) => "triangle",
        (true, _) => "quad",
        _ => "face",
    };
    let mids = mesh.boundary_mids.get(&tie.master);
    if interp == Interp::Tri6 && !tris.is_empty() && mids.is_none_or(|m| m.len() != tris.len()) {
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
    let mut rows = Vec::with_capacity(components * slaves.len());
    for &node in &slaves {
        if master_nodes.binary_search(&node).is_ok() {
            return Err(refuse(rows.len(), format!("node {node} is on both tags")));
        }
        let q = xyz(mesh, node);
        let corners = |t: usize| tris[t].map(|n| xyz(mesh, n));
        let qcorners = |f: usize| quads[f].map(|n| xyz(mesh, n));
        // a face is a triangle (`Ok`) or a quad (`Err`), with its weights
        type Found = (Result<usize, usize>, Vec<f64>);
        let mut found: Option<Found> = None;
        // the exact test first, then the nearest face, of those whose plane holds the node, and its reach
        let mut nearest: Option<(f64, f64, Found)> = None;
        let mut consider = |face: Result<usize, usize>,
                            off_plane: f64,
                            inside: bool,
                            l: Vec<f64>,
                            clamped: Vec<f64>,
                            c: &[V3]| {
            if off_plane.abs() > coincident {
                return false;
            }
            if inside {
                found = Some((face, l));
                return true;
            }
            let sum: f64 = clamped.iter().sum();
            let w: Vec<f64> = clamped.iter().map(|v| v / sum).collect();
            let at: V3 = std::array::from_fn(|k| (0..c.len()).map(|i| w[i] * c[i][k]).sum());
            let d = dot(sub(at, q), sub(at, q)).sqrt();
            if nearest.as_ref().is_none_or(|(best, ..)| d < *best) {
                let limit = coincident.max(TIE_REACH.param().value() * nearest_edge(c, q));
                nearest = Some((d, limit, (face, w)));
            }
            false
        };
        let mut hit = false;
        for t in 0..tris.len() {
            let Some(h) = locate(corners(t), q) else {
                continue;
            };
            let clamped = h.l.map(|v| v.max(0.0)).to_vec();
            if consider(
                Ok(t),
                h.off_plane,
                h.inside,
                h.l.to_vec(),
                clamped,
                &corners(t),
            ) {
                hit = true;
                break;
            }
        }
        if !hit {
            for f in 0..quads.len() {
                let Some(h) = locate_quad(qcorners(f), q) else {
                    continue;
                };
                if consider(
                    Err(f),
                    h.off_plane,
                    h.inside,
                    h.n.to_vec(),
                    h.clamped.to_vec(),
                    &qcorners(f),
                ) {
                    break;
                }
            }
        }
        let placed = found.map_or_else(
            || match nearest {
                Some((d, limit, f)) if d <= limit => Ok(f),
                Some((d, limit, _)) => Err(format!(
                    "the nearest face is {d} mm in-plane, the reach is {limit} mm"
                )),
                None => Err("no face's plane holds it".to_string()),
            },
            Ok,
        );
        let (face, w) = placed.map_err(|why| {
            refuse(
                rows.len(),
                format!(
                    "slave node {node} is off every master {kind} by more than COINCIDENT ({coincident} mm): {why}"
                ),
            )
        })?;
        let (nodes, w) = match face {
            Ok(t) if interp == Interp::Tri6 && mids.is_some() => {
                let mut nodes = tris[t].to_vec();
                nodes.extend(mids.expect("checked")[t]);
                (nodes, shape6([w[0], w[1], w[2]]).to_vec())
            }
            Ok(t) => (tris[t].to_vec(), w),
            Err(f) => (quads[f].to_vec(), w),
        };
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

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Master tag `m`: the bottom face of a Hex8 brick (nodes 0..7), a trapezoid `[0, 4] x [0, 2]` with its
    /// top edge cut to 3 long, one Quad4; slave tag `s`: one Tri6 (nodes 8..13) whose nodes sit at the
    /// given `(ξ, η)` of the quad's bilinear map.
    fn hex_mesh(at: [(f64, f64); 6]) -> VolumeMesh {
        let corners = [(0.0, 0.0), (4.0, 0.0), (3.0, 2.0), (0.0, 2.0)];
        let mut nodes: Vec<Point3> = corners.iter().map(|&(x, y)| p3(x, y, 0.0)).collect();
        nodes.extend(corners.iter().map(|&(x, y)| p3(x, y, 1.0)));
        for (xi, eta) in at {
            let n = bilinear_for_test(xi, eta);
            let x: f64 = (0..4).map(|i| n[i] * corners[i].0).sum();
            let y: f64 = (0..4).map(|i| n[i] * corners[i].1).sum();
            nodes.push(p3(x, y, 0.0));
        }
        let mut mesh = VolumeMesh {
            nodes,
            ..VolumeMesh::default()
        };
        mesh.boundary_quads.insert("m".into(), vec![[0, 1, 2, 3]]);
        mesh.boundary.insert("s".into(), vec![[8, 9, 10]]);
        mesh.boundary_mids.insert("s".into(), vec![[11, 12, 13]]);
        mesh
    }

    /// `N_i(ξ, η) = (1 ± ξ)(1 ± η) / 4`, written out for the test's oracle.
    fn bilinear_for_test(xi: f64, eta: f64) -> [f64; 4] {
        [
            (1.0 - xi) * (1.0 - eta) / 4.0,
            (1.0 + xi) * (1.0 - eta) / 4.0,
            (1.0 + xi) * (1.0 + eta) / 4.0,
            (1.0 - xi) * (1.0 + eta) / 4.0,
        ]
    }

    #[test]
    fn a_tet10_slave_on_a_hex_face_holds_a_bilinear_field() {
        // oracle: closed form: a Quad4 master's value at x(ξ, η) is Σ N_i(ξ, η) g_i (bilinear in ξ, η)
        let at = [
            (-0.5, -0.5),
            (0.3, 0.7),
            (0.6, -0.2),
            (-0.1, 0.1),
            (0.45, 0.25),
            (0.0, 0.9),
        ];
        let mesh = hex_mesh(at);
        let g = [1.0, 4.0, -2.0, 3.0];
        let rows = tie_rows(&mesh, &tie(), Interp::Tri6, 1).unwrap();
        assert_eq!(rows.len(), 6);
        let tol = MPC_ROUND_OFF_REL.ratio().value();
        for row in &rows {
            let (node, _) = row.slave;
            let (xi, eta) = at[node - 8];
            let want: f64 = (0..4).map(|i| bilinear_for_test(xi, eta)[i] * g[i]).sum();
            let got: f64 = row.terms.iter().map(|&((m, _), w)| w * g[m]).sum();
            assert!(row.terms.iter().all(|&((m, _), _)| m < 4));
            assert!(
                (got - want).abs() <= tol * want.abs().max(1.0),
                "node {node}: {got} vs {want}"
            );
        }
    }

    #[test]
    fn a_node_outside_every_quad_is_refused() {
        let mut mesh = hex_mesh([(0.0, 0.0); 6]);
        mesh.nodes[9] = p3(3.5, 1.9, 0.0);
        let e = tie_rows(&mesh, &tie(), Interp::Tri6, 1)
            .unwrap_err()
            .to_string();
        assert!(e.contains("node 9") && e.contains("s→m"), "{e}");
    }

    #[test]
    fn a_master_tag_with_quads_is_not_implemented() {
        // a quad master is tied now (ADR-0088); one off its plane by more than COINCIDENT is refused
        let mut mesh = hex_mesh([(0.0, 0.0); 6]);
        mesh.nodes[2].z = Length::new(0.01);
        let e = tie_rows(&mesh, &tie(), Interp::Tri6, 1).unwrap_err();
        assert_eq!(
            e.to_string(),
            "not implemented: a tie to a master quad off its plane by more than COINCIDENT (row AY)"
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

    /// A quad annulus master `[8, 10]` in 16 sectors (nodes `0..32`: inner ring, outer ring); slave nodes
    /// (tag `s`, three to a triangle) at the sectors' mid-angles on the circle of radius `r`.
    fn annulus(r: f64) -> VolumeMesh {
        let s = 16;
        let at = |rad: f64, a: f64| p(rad * a.cos(), rad * a.sin());
        let step = std::f64::consts::TAU / s as f64;
        let mut nodes: Vec<Point3> = (0..s).map(|k| at(8.0, k as f64 * step)).collect();
        nodes.extend((0..s).map(|k| at(10.0, k as f64 * step)));
        nodes.extend((0..3).map(|k| at(r, (k as f64 + 0.5) * step)));
        let mut mesh = VolumeMesh {
            nodes,
            ..VolumeMesh::default()
        };
        let quads = (0..s)
            .map(|k| [k, s + k, s + (k + 1) % s, (k + 1) % s])
            .collect();
        mesh.boundary_quads.insert("m".into(), quads);
        mesh.boundary.insert("s".into(), vec![[32, 33, 34]]);
        mesh
    }

    #[test]
    fn a_slave_on_the_circle_outside_the_chords_is_tied() {
        // the chord of a sector sits 10 (1 - cos(pi/16)) = 0.19 mm inside the circle, 0.049 of its length
        let mesh = annulus(10.0);
        let rows = tie_rows(&mesh, &tie(), Interp::Tri3, 1).unwrap();
        assert_eq!(rows.len(), 3);
        let tol = MPC_ROUND_OFF_REL.ratio().value();
        for (k, row) in rows.iter().enumerate() {
            let mut t = row.terms.clone();
            t.sort_by_key(|&((m, _), _)| m);
            let want = [16 + k, 16 + (k + 1) % 16];
            let mut want = want.to_vec();
            want.sort_unstable();
            let got: Vec<usize> = t
                .iter()
                .filter(|x| x.1 > MPC_ROUND_OFF_REL.ratio().value())
                .map(|&((m, _), _)| m)
                .collect();
            assert_eq!(got, want, "{k}");
            for (_, w) in &t {
                assert!((w - 0.5).abs() < tol || w.abs() < tol, "{t:?}");
            }
        }
    }

    #[test]
    fn a_slave_past_the_reach_is_refused() {
        // r = 11 is 1.19 mm off the chord, 0.30 of its length, past TIE_REACH
        let e = tie_rows(&annulus(11.0), &tie(), Interp::Tri3, 1)
            .unwrap_err()
            .to_string();
        assert!(e.contains("node 32") && e.contains("s→m"), "{e}");
    }

    /// Master tag `m`: the square [0, 2]² as two Tri3 or one Quad4; slave tag `s`: three nodes in its plane,
    /// the first at `(x, y, z)`.
    fn square(quad: bool, x: f64, y: f64, z: f64) -> VolumeMesh {
        let mut mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0),
                p(2.0, 0.0),
                p(2.0, 2.0),
                p(0.0, 2.0),
                p3(x, y, z),
                p(0.5, 1.5),
                p(1.5, 0.5),
            ],
            ..VolumeMesh::default()
        };
        if quad {
            mesh.boundary_quads.insert("m".into(), vec![[0, 1, 2, 3]]);
        } else {
            mesh.boundary.insert("m".into(), vec![[0, 1, 2], [0, 2, 3]]);
        }
        mesh.boundary.insert("s".into(), vec![[4, 5, 6]]);
        mesh
    }

    #[test]
    fn a_gap_normal_to_the_master_is_refused_inside_and_beside_the_face() {
        // oracle: spec ADR-0079 (no gapped interface); ADR-0088 (the reach is the in-plane chord sagitta)
        for (quad, kind) in [(false, "triangle"), (true, "quad")] {
            for (x, y) in [(1.3, 0.4), (2.1, 1.0)] {
                for z in [0.001, 0.01, 0.19, -0.01] {
                    let case = format!("{kind} at ({x}, {y}, {z})");
                    let e = tie_rows(&square(quad, x, y, z), &tie(), Interp::Tri3, 1)
                        .expect_err(&case)
                        .to_string();
                    let want = format!("node 4 is off every master {kind} by more than COINCIDENT");
                    assert!(e.contains(&want), "{case}: {e}");
                    assert!(e.contains("no face's plane holds it"), "{case}: {e}");
                }
                // in the plane, inside or beside within the reach (0.1 of the 2 mm edge), it is tied
                let rows = tie_rows(&square(quad, x, y, 0.0), &tie(), Interp::Tri3, 1).unwrap();
                assert_eq!(rows.len(), 3);
            }
        }
    }

    #[test]
    fn a_refusal_past_the_reach_names_the_in_plane_distance_and_the_reach() {
        // oracle: closed form: (2.5, 1) is 0.5 mm from the square, TIE_REACH x 2 mm = 0.2 mm
        for quad in [false, true] {
            let e = tie_rows(&square(quad, 2.5, 1.0, 0.0), &tie(), Interp::Tri3, 1)
                .unwrap_err()
                .to_string();
            assert!(e.contains("by more than COINCIDENT"), "{e}");
            assert!(e.contains("mm in-plane, the reach is 0.2"), "{e}");
        }
    }
}
