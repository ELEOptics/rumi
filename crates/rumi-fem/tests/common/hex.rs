//! Scripted Hex8 bricks and Wedge6 columns, and the L2 / H1 errors of a nodal field on hex and wedge cells
//! (plan #2980, O1). Included by a test target as `#[path = "common/hex.rs"] mod hex;` beside `mod common;`,
//! so the tet helper's own oracle header stays true.
//!
//! oracle: closed-form a linear field is reproduced exactly (error 0), and T = x² on the unit cube against
//! the interpolant T_h = x has ‖T_h − T‖²_L2 = ∫ x²(1−x)² dx = 1/30 and |T_h − T|²_H1 = ∫ (1−2x)² dx = 1/3
//! (hand integrated), on one hex and on the two wedges of one split cell alike.
//!
//! The 4-point Gauss–Legendre table is repeated from `common/mod.rs` (its copy is local to the tet rule).
//! Cells are in ADR-0058's order (tets, hexes, wedges); these meshes hold one kind each.
#![allow(dead_code)]

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;

use crate::common::{Errors, NodalValue, Xyz, xyz};

/// Nodes of the grid: `cells` per axis over `size_mm`, x fastest. With `moved`, the interior node (1,1,1)
/// is shifted by that offset (Irons' patch); needs at least two cells per axis.
fn grid_nodes(cells: [usize; 3], size_mm: Xyz, moved: Option<Xyz>) -> Vec<Point3> {
    let mut nodes = Vec::new();
    for k in 0..=cells[2] {
        for j in 0..=cells[1] {
            for i in 0..=cells[0] {
                let mut p = [i, j, k].map(|c| c as f64);
                for a in 0..3 {
                    p[a] *= size_mm[a] / cells[a] as f64;
                }
                if let (Some(d), [1, 1, 1]) = (moved, [i, j, k]) {
                    assert!(
                        cells.iter().all(|&n| n >= 2),
                        "a moved node needs 2 cells per axis"
                    );
                    for a in 0..3 {
                        p[a] += d[a];
                    }
                }
                nodes.push(Point3 {
                    x: Length::new(p[0]),
                    y: Length::new(p[1]),
                    z: Length::new(p[2]),
                });
            }
        }
    }
    nodes
}

pub fn node(cells: [usize; 3], i: usize, j: usize, k: usize) -> usize {
    (k * (cells[1] + 1) + j) * (cells[0] + 1) + i
}

/// The outward Quad4 of face `tag` (`x0`, `x1`, `y0`, `y1`, `z0`, `z1`) of cell (i, j, k): counter-clockwise
/// seen from outside.
fn quad(cells: [usize; 3], tag: &str, i: usize, j: usize, k: usize) -> [usize; 4] {
    let n = |a, b, c| node(cells, a, b, c);
    match tag {
        "x0" => [
            n(i, j, k),
            n(i, j, k + 1),
            n(i, j + 1, k + 1),
            n(i, j + 1, k),
        ],
        "x1" => [
            n(i + 1, j, k),
            n(i + 1, j + 1, k),
            n(i + 1, j + 1, k + 1),
            n(i + 1, j, k + 1),
        ],
        "y0" => [
            n(i, j, k),
            n(i + 1, j, k),
            n(i + 1, j, k + 1),
            n(i, j, k + 1),
        ],
        "y1" => [
            n(i, j + 1, k),
            n(i, j + 1, k + 1),
            n(i + 1, j + 1, k + 1),
            n(i + 1, j + 1, k),
        ],
        "z0" => [
            n(i, j, k),
            n(i, j + 1, k),
            n(i + 1, j + 1, k),
            n(i + 1, j, k),
        ],
        "z1" => [
            n(i, j, k + 1),
            n(i + 1, j, k + 1),
            n(i + 1, j + 1, k + 1),
            n(i, j + 1, k + 1),
        ],
        _ => unreachable!("face tag {tag}"),
    }
}

/// A brick of `cells` Hex8 over `size_mm`, boundary quads tagged `x0`..`z1`, one region `block`.
pub fn brick(cells: [usize; 3], size_mm: Xyz, moved: Option<Xyz>) -> VolumeMesh {
    let mut hexes = Vec::new();
    let mut boundary_quads: BTreeMap<String, Vec<[usize; 4]>> = BTreeMap::new();
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let n = |a, b, c| node(cells, i + a, j + b, k + c);
                hexes.push([
                    n(0, 0, 0),
                    n(1, 0, 0),
                    n(1, 1, 0),
                    n(0, 1, 0),
                    n(0, 0, 1),
                    n(1, 0, 1),
                    n(1, 1, 1),
                    n(0, 1, 1),
                ]);
                let on = [
                    ("x0", i == 0),
                    ("x1", i + 1 == cells[0]),
                    ("y0", j == 0),
                    ("y1", j + 1 == cells[1]),
                    ("z0", k == 0),
                    ("z1", k + 1 == cells[2]),
                ];
                for (tag, here) in on {
                    if here {
                        boundary_quads
                            .entry(tag.into())
                            .or_default()
                            .push(quad(cells, tag, i, j, k));
                    }
                }
            }
        }
    }
    VolumeMesh {
        nodes: grid_nodes(cells, size_mm, moved),
        regions: vec!["block".into(); hexes.len()],
        hexes,
        boundary_quads,
        ..Default::default()
    }
}

/// A column of Wedge6: the brick's cells each split into two wedges along the (i, j)-(i+1, j+1) diagonal of
/// the xy section. The side faces are quads (`x0`, `x1`, `y0`, `y1`) and the end faces triangles (`z0`, `z1`),
/// outward.
pub fn wedge_column(cells: [usize; 3], size_mm: Xyz, moved: Option<Xyz>) -> VolumeMesh {
    let mut wedges = Vec::new();
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    let mut boundary_quads: BTreeMap<String, Vec<[usize; 4]>> = BTreeMap::new();
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let n = |a, b, c| node(cells, i + a, j + b, k + c);
                // Wedge A holds the y0 and x1 sides, wedge B the x0 and y1 sides; both counter-clockwise
                // seen from the top triangle (CONVENTIONS, Meshes).
                let a = [n(0, 0, 0), n(1, 0, 0), n(1, 1, 0)];
                let b = [n(0, 0, 0), n(1, 1, 0), n(0, 1, 0)];
                for tri in [a, b] {
                    let top = tri.map(|v| v + node(cells, 0, 0, 1));
                    wedges.push([tri[0], tri[1], tri[2], top[0], top[1], top[2]]);
                    if k == 0 {
                        boundary
                            .entry("z0".into())
                            .or_default()
                            .push([tri[0], tri[2], tri[1]]);
                    }
                    if k + 1 == cells[2] {
                        boundary.entry("z1".into()).or_default().push(top);
                    }
                }
                let on = [
                    ("y0", j == 0),
                    ("x1", i + 1 == cells[0]),
                    ("x0", i == 0),
                    ("y1", j + 1 == cells[1]),
                ];
                for (tag, here) in on {
                    if here {
                        boundary_quads
                            .entry(tag.into())
                            .or_default()
                            .push(quad(cells, tag, i, j, k));
                    }
                }
            }
        }
    }
    VolumeMesh {
        nodes: grid_nodes(cells, size_mm, moved),
        regions: vec!["block".into(); wedges.len()],
        wedges,
        boundary,
        boundary_quads,
        ..Default::default()
    }
}

/// The nodes on any boundary face, triangle or quad, ascending.
pub fn boundary_nodes(mesh: &VolumeMesh) -> Vec<usize> {
    let mut nodes: Vec<usize> = mesh
        .face_tags()
        .into_iter()
        .flat_map(|t| mesh.face_nodes(t, false))
        .collect();
    nodes.sort_unstable();
    nodes.dedup();
    nodes
}

/// The cantilever of plan #2980, O2: 10 × 10 × 200 mm, mm.
pub const CANTILEVER_SIZE_MM: Xyz = [10.0, 10.0, 200.0];

/// Its cells per axis: 5 mm cubes, 2 through the thickness (x), 40 along z.
pub const CANTILEVER_CELLS: [usize; 3] = [2, 2, 40];

/// The cantilever as a Hex8 brick of 5 mm cubes.
pub fn cantilever_brick() -> VolumeMesh {
    brick(CANTILEVER_CELLS, CANTILEVER_SIZE_MM, None)
}

/// The cantilever as a Wedge6 column: each 5 mm cube split into two wedges.
pub fn cantilever_wedge() -> VolumeMesh {
    wedge_column(CANTILEVER_CELLS, CANTILEVER_SIZE_MM, None)
}

/// The nodes on boundary face `tag` (`z0` the clamped root, `z1` the tip of the cantilever), ascending: by
/// tag, so no coordinate is compared.
pub fn nodes_on(mesh: &VolumeMesh, tag: &str) -> Vec<usize> {
    let mut nodes = mesh.face_nodes(tag, false);
    nodes.sort_unstable();
    nodes.dedup();
    nodes
}

/// The number of cells, in ADR-0058's order.
pub fn cell_count(mesh: &VolumeMesh) -> usize {
    mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len()
}

/// Gauss–Legendre on [−1, 1], 4 points: ±√(3/7 ∓ (2/7)√(6/5)), weights (18 ± √30)/36.
fn gauss4() -> [(f64, f64); 4] {
    let (a, b) = (3.0 / 7.0, 2.0 / 7.0 * (6.0_f64 / 5.0).sqrt());
    let (inner, outer) = ((a - b).sqrt(), (a + b).sqrt());
    let (w_inner, w_outer) = (
        (18.0 + 30.0_f64.sqrt()) / 36.0,
        (18.0 - 30.0_f64.sqrt()) / 36.0,
    );
    [
        (-outer, w_outer),
        (-inner, w_inner),
        (inner, w_inner),
        (outer, w_outer),
    ]
}

/// The reference hex [−1, 1]³ with 4×4×4 points (exact to degree 7 per axis); weights sum to 8.
fn hex_rule() -> Vec<(Xyz, f64)> {
    let g = gauss4();
    let mut rule = Vec::new();
    for &(x, wx) in &g {
        for &(y, wy) in &g {
            for &(z, wz) in &g {
                rule.push(([x, y, z], wx * wy * wz));
            }
        }
    }
    rule
}

/// The reference wedge {ξ, η ≥ 0, ξ + η ≤ 1} × [−1, 1]: the Duffy-collapsed 4×4 triangle rule
/// (ξ, η) = (u, v(1−u)), Jacobian 1−u, times 4 points in ζ; weights sum to 1.
fn wedge_rule() -> Vec<(Xyz, f64)> {
    let g = gauss4();
    let unit = |t: f64, w: f64| ((1.0 + t) / 2.0, w / 2.0);
    let mut rule = Vec::new();
    for &(tu, wu) in &g {
        let (u, wu) = unit(tu, wu);
        for &(tv, wv) in &g {
            let (v, wv) = unit(tv, wv);
            for &(z, wz) in &g {
                rule.push(([u, v * (1.0 - u), z], wu * wv * wz * (1.0 - u)));
            }
        }
    }
    rule
}

/// Hex8 shape functions and their reference gradients at ξ, VTK_HEXAHEDRON order.
fn hex_shape(xi: Xyz) -> (Vec<f64>, Vec<Xyz>) {
    const S: [Xyz; 8] = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    let f = |s: Xyz, c: usize| 1.0 + s[c] * xi[c];
    let n = S
        .iter()
        .map(|&s| f(s, 0) * f(s, 1) * f(s, 2) / 8.0)
        .collect();
    let dn = S
        .iter()
        .map(|&s| {
            [0, 1, 2].map(|c| {
                let o = [(c + 1) % 3, (c + 2) % 3];
                s[c] * f(s, o[0]) * f(s, o[1]) / 8.0
            })
        })
        .collect();
    (n, dn)
}

/// Wedge6 shape functions and their reference gradients at (ξ, η, ζ), VTK_WEDGE order: the linear triangle
/// (1−ξ−η, ξ, η) times the linear line (1 ∓ ζ)/2.
fn wedge_shape(xi: Xyz) -> (Vec<f64>, Vec<Xyz>) {
    let tri = [1.0 - xi[0] - xi[1], xi[0], xi[1]];
    let dtri = [[-1.0, -1.0], [1.0, 0.0], [0.0, 1.0]];
    let (mut n, mut dn) = (Vec::new(), Vec::new());
    for a in 0..6 {
        let sz = if a < 3 { -1.0 } else { 1.0 };
        let line = (1.0 + sz * xi[2]) / 2.0;
        let t = a % 3;
        n.push(tri[t] * line);
        dn.push([dtri[t][0] * line, dtri[t][1] * line, tri[t] * sz / 2.0]);
    }
    (n, dn)
}

fn det3(j: [[f64; 3]; 3]) -> f64 {
    j[0][0] * (j[1][1] * j[2][2] - j[1][2] * j[2][1])
        - j[0][1] * (j[1][0] * j[2][2] - j[1][2] * j[2][0])
        + j[0][2] * (j[1][0] * j[2][1] - j[1][1] * j[2][0])
}

/// The inverse of `j` by cofactors, and its determinant.
fn inv3(j: [[f64; 3]; 3]) -> ([[f64; 3]; 3], f64) {
    let d = det3(j);
    let c = |r: usize, s: usize| {
        let (r1, r2, s1, s2) = ((r + 1) % 3, (r + 2) % 3, (s + 1) % 3, (s + 2) % 3);
        j[r1][s1] * j[r2][s2] - j[r1][s2] * j[r2][s1]
    };
    let inv = [0, 1, 2].map(|r| [0, 1, 2].map(|s| c(s, r) / d));
    (inv, d)
}

/// The Jacobian matrix J[r][c] = ∂x_r/∂ξ_c of the map ξ → x at ξ, from the cell's node coordinates and reference gradients.
fn jacobian(x: &[Xyz], dn: &[Xyz]) -> [[f64; 3]; 3] {
    let mut j = [[0.0; 3]; 3];
    for (xa, g) in x.iter().zip(dn) {
        for r in 0..3 {
            for c in 0..3 {
                j[r][c] += xa[r] * g[c];
            }
        }
    }
    j
}

/// Σ cell volumes of `mesh` (hexes and wedges), in mm³, asserting every quadrature Jacobian is positive.
pub fn volume(mesh: &VolumeMesh) -> f64 {
    let mut v = 0.0;
    for (nodes, shape, rule) in cells(mesh) {
        let x: Vec<Xyz> = nodes.iter().map(|&n| xyz(mesh, n)).collect();
        for &(xi, w) in &rule {
            let (_, dn) = shape(xi);
            let det = det3(jacobian(&x, &dn));
            assert!(det > 0.0, "non-positive Jacobian {det} in cell {nodes:?}");
            v += w * det;
        }
    }
    v
}

type Shape = fn(Xyz) -> (Vec<f64>, Vec<Xyz>);

/// A cell's node list, shape function and rule.
type Cell = (Vec<usize>, Shape, Vec<(Xyz, f64)>);

/// Every hex then every wedge: node list, shape function, rule.
fn cells(mesh: &VolumeMesh) -> Vec<Cell> {
    let (hr, wr) = (hex_rule(), wedge_rule());
    let hex = mesh
        .hexes
        .iter()
        .map(|c| (c.to_vec(), hex_shape as Shape, hr.clone()));
    let wedge = mesh
        .wedges
        .iter()
        .map(|c| (c.to_vec(), wedge_shape as Shape, wr.clone()));
    hex.chain(wedge).collect()
}

/// The L2 norm and H1 seminorm of the error of the nodal field `t_h` against `exact` (a point in mm) and
/// its gradient `grad`, integrated cell by cell over the hexes and wedges. Units as `common::errors`.
pub fn errors(
    mesh: &VolumeMesh,
    t_h: &[impl NodalValue],
    exact: impl Fn(Xyz) -> f64,
    grad: impl Fn(Xyz) -> Xyz,
) -> Errors {
    assert_eq!(t_h.len(), mesh.nodes.len(), "one value per node");
    assert!(
        mesh.tets.is_empty(),
        "hex::errors integrates hexes and wedges only"
    );
    let (mut l2, mut h1) = (0.0, 0.0);
    for (nodes, shape, rule) in cells(mesh) {
        let x: Vec<Xyz> = nodes.iter().map(|&n| xyz(mesh, n)).collect();
        let t: Vec<f64> = nodes.iter().map(|&n| t_h[n].value()).collect();
        for &(xi, w) in &rule {
            let (n, dn) = shape(xi);
            let (inv, det) = inv3(jacobian(&x, &dn));
            let p: Xyz = [0, 1, 2].map(|c| n.iter().zip(&x).map(|(na, xa)| na * xa[c]).sum());
            let value_h: f64 = n.iter().zip(&t).map(|(na, ta)| na * ta).sum();
            // ∇T_h = J⁻ᵀ Σ T_a ∇_ξ N_a.
            let grad_xi: Xyz = [0, 1, 2].map(|c| dn.iter().zip(&t).map(|(g, ta)| ta * g[c]).sum());
            let grad_h: Xyz = [0, 1, 2].map(|r| (0..3).map(|c| inv[c][r] * grad_xi[c]).sum());
            let g = grad(p);
            let dv = w * det.abs();
            l2 += (value_h - exact(p)).powi(2) * dv;
            h1 += (0..3).map(|c| (grad_h[c] - g[c]).powi(2)).sum::<f64>() * dv;
        }
    }
    Errors {
        l2: l2.sqrt(),
        h1: h1.sqrt(),
    }
}

/// The observed order between a mesh and its halving (h halves): `log2(e_coarse / e_fine)`.
pub fn order_per_halving(e_coarse: f64, e_fine: f64) -> f64 {
    (e_coarse / e_fine).log2()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tolerances::QUADRATURE_REL;

    fn both() -> [VolumeMesh; 2] {
        let d = Some([0.2, -0.1, 0.15]);
        [
            brick([2, 2, 2], [4.0, 6.0, 8.0], d),
            wedge_column([2, 2, 2], [4.0, 6.0, 8.0], d),
        ]
    }

    #[test]
    fn moving_an_interior_node_keeps_the_volume() {
        for mesh in both() {
            let v = volume(&mesh);
            assert!((v - 192.0).abs() <= QUADRATURE_REL * 192.0, "volume {v}");
        }
    }

    #[test]
    fn boundary_quads_and_triangles_face_outward() {
        for mesh in both() {
            let c: Xyz = [2.0, 3.0, 4.0];
            let area = |p: &[Xyz]| -> (Xyz, Xyz) {
                // Newell normal and centroid of a planar polygon.
                let mut nrm = [0.0; 3];
                let mut mid = [0.0; 3];
                for a in 0..p.len() {
                    let (u, w) = (p[a], p[(a + 1) % p.len()]);
                    nrm[0] += (u[1] - w[1]) * (u[2] + w[2]);
                    nrm[1] += (u[2] - w[2]) * (u[0] + w[0]);
                    nrm[2] += (u[0] - w[0]) * (u[1] + w[1]);
                    for i in 0..3 {
                        mid[i] += u[i] / p.len() as f64;
                    }
                }
                (nrm, mid)
            };
            let faces: Vec<Vec<usize>> = mesh
                .boundary
                .values()
                .flatten()
                .map(|f| f.to_vec())
                .chain(mesh.boundary_quads.values().flatten().map(|f| f.to_vec()))
                .collect();
            assert!(!faces.is_empty());
            for f in faces {
                let pts: Vec<Xyz> = f.iter().map(|&n| xyz(&mesh, n)).collect();
                let (nrm, mid) = area(&pts);
                let out: f64 = (0..3).map(|i| nrm[i] * (mid[i] - c[i])).sum();
                assert!(out > 0.0, "face {f:?} points inward");
            }
        }
    }

    #[test]
    fn linear_field_has_no_error_and_a_quadratic_the_hand_integral() {
        for mesh in both() {
            let lin = |p: Xyz| 300.0 + 2.0 * p[0] - p[1] + 0.5 * p[2];
            let t: Vec<f64> = (0..mesh.nodes.len()).map(|n| lin(xyz(&mesh, n))).collect();
            let e = errors(&mesh, &t, lin, |_| [2.0, -1.0, 0.5]);
            assert!(
                e.l2 <= QUADRATURE_REL * 1e3 && e.h1 <= QUADRATURE_REL * 1e3,
                "{e:?}"
            );
        }
        // T = x² on the unit cube (one hex, then one split cell) against the linear-in-x interpolant.
        for mesh in [
            brick([1, 1, 1], [1.0; 3], None),
            wedge_column([1, 1, 1], [1.0; 3], None),
        ] {
            let t: Vec<f64> = (0..mesh.nodes.len()).map(|n| xyz(&mesh, n)[0]).collect();
            let e = errors(&mesh, &t, |p| p[0] * p[0], |p| [2.0 * p[0], 0.0, 0.0]);
            let (l2, h1) = ((1.0_f64 / 30.0).sqrt(), (1.0_f64 / 3.0).sqrt());
            assert!(
                (e.l2 - l2).abs() <= QUADRATURE_REL * l2,
                "L2 {} want {l2}",
                e.l2
            );
            assert!(
                (e.h1 - h1).abs() <= QUADRATURE_REL * h1,
                "H1 {} want {h1}",
                e.h1
            );
        }
    }
}
