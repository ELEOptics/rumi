//! Method-of-manufactured-solutions helper (plan #25, O1): Gmsh meshes of the bar, the L2 and
//! H1-seminorm errors of a Tet4 field against an exact one by Gauss quadrature, the observed order, and
//! the nodal error appended to `write_vtk`'s output as `T_err_K`.
//!
//! oracle: closed-form the quadratic T = x² on the unit tet against its linear interpolant T_h = x:
//! ‖T_h − T‖²_L2 = ∫ x²(1−x)⁴/2 dx = 1/210 and |T_h − T|²_H1 = ∫ (1−2x)²(1−x)²/2 dx = 1/15 (hand integrated).
//!
//! Lengths are in mm here (the mesh's unit), so the L2 error is in K·mm^(3/2) and the H1-seminorm error in
//! K·mm^(1/2). The observed order is a ratio and does not see the unit. Tet4 gradients are re-derived here:
//! the kernels in `src/tet4.rs` are crate-private (ADR-0009).
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use rumi_core::{Length, Temperature};
use rumi_mesh::VolumeMesh;

/// A point or vector in mm (or 1/mm for a gradient).
pub type Xyz = [f64; 3];

/// The plan #4 bar, `fixtures/step/bar.step`: a 10 × 10 × 100 mm box at the origin.
pub fn bar_step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step")
}

/// Gmsh Tet4 meshes of `step`, one per size in mm, each in a `rumi-jobs` run under `runs_root`.
/// Panics when Gmsh is not on `PATH`: tests that mesh fail, never skip, without it.
pub fn meshes(step: &Path, sizes_mm: &[f64], runs_root: &Path) -> Vec<VolumeMesh> {
    sizes_mm
        .iter()
        .map(|&s| {
            let (_, mesh) = rumi_mesh_gmsh::mesh_step(step, Length::new(s), runs_root)
                .unwrap_or_else(|e| panic!("mesh {} at {s} mm: {e}", step.display()));
            mesh
        })
        .collect()
}

/// Nodes of the mesh that lie on a boundary triangle.
pub fn boundary_nodes(mesh: &VolumeMesh) -> Vec<usize> {
    let mut nodes: Vec<usize> = mesh
        .boundary
        .values()
        .flatten()
        .flatten()
        .copied()
        .collect();
    nodes.sort_unstable();
    nodes.dedup();
    nodes
}

/// The coordinates of node `n`, in mm.
pub fn xyz(mesh: &VolumeMesh, n: usize) -> Xyz {
    let p = mesh.nodes[n];
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: Xyz, b: Xyz) -> Xyz {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Xyz, b: Xyz) -> Xyz {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Xyz, b: Xyz) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `det = e_1 · (e_2 × e_3)` (six times the signed volume) and the shape-function gradients of a Tet4, with
/// `e_i = x_i − x_0`. With `N_1..N_3` the reference coordinates ξ, `∇N_i` are the rows of the inverse
/// Jacobian: `(e_2 × e_3)/det`, `(e_3 × e_1)/det`, `(e_1 × e_2)/det`, and `∇N_0 = −Σ ∇N_i`.
pub fn det_and_gradients(x: [Xyz; 4]) -> (f64, [Xyz; 4]) {
    let [e1, e2, e3] = [sub(x[1], x[0]), sub(x[2], x[0]), sub(x[3], x[0])];
    let det = dot(e1, cross(e2, e3));
    let g = [cross(e2, e3), cross(e3, e1), cross(e1, e2)].map(|v| v.map(|c| c / det));
    let g0 = [0, 1, 2].map(|c| -(g[0][c] + g[1][c] + g[2][c]));
    (det, [g0, g[0], g[1], g[2]])
}

/// Points ξ in the reference tet {ξ ≥ 0, Σξ ≤ 1} and weights summing to its volume 1/6: the 4-point
/// Gauss–Legendre rule in each direction of the unit cube, collapsed onto the tet by the Duffy map
/// ξ = (u, v(1−u), w(1−u)(1−v)), whose Jacobian is (1−u)²(1−v). Exact for polynomials of degree ≤ 5 in ξ.
fn reference_rule() -> Vec<(Xyz, f64)> {
    // Gauss–Legendre on [−1, 1], 4 points: ±√(3/7 ∓ (2/7)√(6/5)), weights (18 ± √30)/36.
    let (a, b) = (3.0 / 7.0, 2.0 / 7.0 * (6.0_f64 / 5.0).sqrt());
    let (inner, outer) = ((a - b).sqrt(), (a + b).sqrt());
    let (w_inner, w_outer) = (
        (18.0 + 30.0_f64.sqrt()) / 36.0,
        (18.0 - 30.0_f64.sqrt()) / 36.0,
    );
    // Mapped to [0, 1]: s = (1 + t)/2, weight halved.
    let gl: Vec<(f64, f64)> = [
        (-outer, w_outer),
        (-inner, w_inner),
        (inner, w_inner),
        (outer, w_outer),
    ]
    .iter()
    .map(|&(t, w)| ((1.0 + t) / 2.0, w / 2.0))
    .collect();
    let mut rule = Vec::with_capacity(64);
    for &(u, wu) in &gl {
        for &(v, wv) in &gl {
            for &(w, ww) in &gl {
                let xi = [u, v * (1.0 - u), w * (1.0 - u) * (1.0 - v)];
                rule.push((xi, wu * wv * ww * (1.0 - u).powi(2) * (1.0 - v)));
            }
        }
    }
    rule
}

/// The L2 norm and the H1 seminorm of an error field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Errors {
    /// ‖T_h − T‖_L2, in K·mm^(3/2).
    pub l2: f64,
    /// |T_h − T|_H1 = ‖∇(T_h − T)‖_L2, in K·mm^(1/2).
    pub h1: f64,
}

/// A nodal value [`errors`] integrates: a typed temperature, or a bare `f64` (one displacement component).
pub trait NodalValue: Copy {
    /// The value in the field's unit.
    fn value(self) -> f64;
}

impl NodalValue for Temperature {
    fn value(self) -> f64 {
        Temperature::value(self)
    }
}

impl NodalValue for f64 {
    fn value(self) -> f64 {
        self
    }
}

/// The error of the Tet4 field with nodal values `t_h` against `exact` (T in K at a point in mm) and its
/// gradient `grad` (K/mm), integrated tet by tet with [`reference_rule`]. A displacement component goes
/// through as its `f64` values in mm, and the error is then in mm·mm^(3/2) and mm·mm^(1/2).
pub fn errors(
    mesh: &VolumeMesh,
    t_h: &[impl NodalValue],
    exact: impl Fn(Xyz) -> f64,
    grad: impl Fn(Xyz) -> Xyz,
) -> Errors {
    assert_eq!(t_h.len(), mesh.nodes.len(), "one value per node");
    let rule = reference_rule();
    let (mut l2, mut h1) = (0.0, 0.0);
    for tet in &mesh.tets {
        let x = tet.map(|n| xyz(mesh, n));
        let t = tet.map(|n| t_h[n].value());
        let (det, g) = det_and_gradients(x);
        let grad_h: Xyz = [0, 1, 2].map(|c| (0..4).map(|a| t[a] * g[a][c]).sum());
        let e = [sub(x[1], x[0]), sub(x[2], x[0]), sub(x[3], x[0])];
        for &(xi, w) in &rule {
            let p: Xyz = [0, 1, 2].map(|c| x[0][c] + (0..3).map(|i| xi[i] * e[i][c]).sum::<f64>());
            let n = [1.0 - xi[0] - xi[1] - xi[2], xi[0], xi[1], xi[2]];
            let value_h: f64 = (0..4).map(|a| n[a] * t[a]).sum();
            let d = sub(grad_h, grad(p));
            let dv = w * det.abs();
            l2 += (value_h - exact(p)).powi(2) * dv;
            h1 += dot(d, d) * dv;
        }
    }
    Errors {
        l2: l2.sqrt(),
        h1: h1.sqrt(),
    }
}

/// The observed order between a coarse and a fine mesh, with h from the tet count (`h ∝ N^(−1/3)`):
/// `ln(e_coarse / e_fine) / ln(h_coarse / h_fine)`.
pub fn observed_order(e_coarse: f64, tets_coarse: usize, e_fine: f64, tets_fine: usize) -> f64 {
    let h_ratio = (tets_fine as f64 / tets_coarse as f64).cbrt();
    (e_coarse / e_fine).ln() / h_ratio.ln()
}

/// `write_vtk`'s legacy VTK of `mesh` with `T_K = t_h`, and the nodal error `t_err` (K) appended as the
/// point scalar `T_err_K`.
pub fn vtk_with_error(mesh: &VolumeMesh, t_h: &[Temperature], t_err: &[f64]) -> String {
    use std::fmt::Write;
    assert_eq!(t_err.len(), mesh.nodes.len(), "one error per node");
    let mut s = rumi_mesh::write_vtk(mesh, Some(t_h), None);
    s.push_str("SCALARS T_err_K double 1\nLOOKUP_TABLE default\n");
    for e in t_err {
        // Writing to a String cannot fail.
        let _ = writeln!(s, "{e}");
    }
    s
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rumi_core::Point3;

    use super::*;
    use crate::tolerances::QUADRATURE_REL;

    fn one_tet(x: [Xyz; 4]) -> VolumeMesh {
        VolumeMesh {
            nodes: x
                .iter()
                .map(|p| Point3 {
                    x: Length::new(p[0]),
                    y: Length::new(p[1]),
                    z: Length::new(p[2]),
                })
                .collect(),
            tets: vec![[0, 1, 2, 3]],
            boundary: BTreeMap::new(),
            ..Default::default()
        }
    }

    fn nodal(mesh: &VolumeMesh, f: impl Fn(Xyz) -> f64) -> Vec<Temperature> {
        (0..mesh.nodes.len())
            .map(|n| Temperature::new(f(xyz(mesh, n))))
            .collect()
    }

    #[test]
    fn linear_field_has_zero_error() {
        // A skewed tet: Tet4 holds a linear field exactly, so only roundoff is left.
        let mesh = one_tet([
            [1.0, 2.0, -1.0],
            [4.0, 2.5, 0.0],
            [1.5, 6.0, 0.5],
            [2.0, 3.0, 5.0],
        ]);
        let t = |p: Xyz| 300.0 + 2.0 * p[0] - p[1] + 0.5 * p[2];
        let g = |_: Xyz| [2.0, -1.0, 0.5];
        let e = errors(&mesh, &nodal(&mesh, t), t, g);
        // Scale: the norms of the field itself (the error of a zero field).
        let zero = vec![Temperature::new(0.0); 4];
        let norm = errors(&mesh, &zero, t, g);
        assert!(e.l2 <= QUADRATURE_REL * norm.l2, "{e:?} against {norm:?}");
        assert!(e.h1 <= QUADRATURE_REL * norm.h1, "{e:?} against {norm:?}");
    }

    #[test]
    fn quadratic_on_one_tet() {
        let mesh = one_tet([
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ]);
        let t = |p: Xyz| p[0] * p[0];
        let g = |p: Xyz| [2.0 * p[0], 0.0, 0.0];
        let e = errors(&mesh, &nodal(&mesh, t), t, g);
        let (l2, h1) = ((1.0_f64 / 210.0).sqrt(), (1.0_f64 / 15.0).sqrt());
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

    #[test]
    fn order_from_tet_counts() {
        // Eight times the tets halves h; a quarter of the error is then order 2.
        let order = observed_order(4.0, 1000, 1.0, 8000);
        assert!((order - 2.0).abs() <= QUADRATURE_REL, "order {order}");
    }
}
