//! The consistent mass matrix `M_ab = ∫ ρ N_a N_b dV` on Tet4 and Tet10 (ADR-0066), one density per tet.
//! The three displacement components do not couple, so an element's mass is one scalar matrix used for
//! each component. SI inside: m, kg.
//!
//! The scalar kernels ([`scalar_tet4`], [`scalar_tet10`]) are `∫ N_a N_b dV` with no density: the
//! capacity matrix of transient conduction (roadmap row AS) is the same kernel times `ρ c_p`.

use rumi_core::{Acceleration, Density, Force};
use rumi_mesh::VolumeMesh;

use crate::Error;
use crate::elastic::nodes_m;
use crate::tet4::{self, Xyz};
use crate::tet10;

/// `∫ N_a N_b dV` of a Tet4 with corners `x` (m), in m³: `V / 20 · (1 + δ_ab)`, exact (Zienkiewicz,
/// Taylor and Zhu, *The Finite Element Method: Its Basis and Fundamentals*, 7th ed., the integral of
/// barycentric monomials `∫ L_a L_b dV = V · 1! 1! 3! / 5!`, twice that for `a = b`).
pub(crate) fn scalar_tet4(x: [Xyz; 4]) -> [[f64; 4]; 4] {
    let (v, _) = tet4::volume_and_gradients(x);
    std::array::from_fn(|a| std::array::from_fn(|b| v / 20.0 * if a == b { 2.0 } else { 1.0 }))
}

/// `∫ N_a N_b dV` of a Tet10 with nodes `x` (m, VTK order), in m³, by the degree-5 rule
/// ([`tet10::DEGREE_5`]): exact on a straight-sided tet, where the integrand has degree 4. On a curved
/// tet the Jacobian determinant is a cubic and the rule is exact for its constant and linear parts; the
/// sum of all entries, `∫ det J`, is exact there too. `None` when the Jacobian is not positive at a
/// quadrature point.
pub(crate) fn scalar_tet10(x: &[Xyz; 10]) -> Option<[[f64; 10]; 10]> {
    scalar_tet10_by(x, &tet10::DEGREE_5)
}

/// [`scalar_tet10`] by any rule.
fn scalar_tet10_by(x: &[Xyz; 10], rule: &tet10::Rule) -> Option<[[f64; 10]; 10]> {
    let mut m = [[0.0; 10]; 10];
    for (&l, &w) in rule.points.iter().zip(rule.weights) {
        let (det, _) = tet10::jacobian_gradients(x, l)?;
        let n = tet10::shape(l);
        for (a, row) in m.iter_mut().enumerate() {
            for (b, entry) in row.iter_mut().enumerate() {
                *entry += w * det * n[a] * n[b];
            }
        }
    }
    Some(m)
}

/// How the element mass `∫ ρ N_a N_b dV` is integrated (ADR-0066).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MassQuadrature {
    /// Exactly on a straight-sided tet: Tet4 in closed form, Tet10 by a degree-5 rule. The consistent
    /// mass, whose frequencies converge from above; what every run uses.
    #[default]
    Exact,
    /// By the rule the element's stiffness uses, which is not exact for `N_a N_b`: one point at the
    /// centroid for a Tet4 (`V / 16` in every entry), Keast's four-point degree-2 rule for a Tet10. It
    /// keeps the total mass and the rigid-body modes, and changes the frequencies at the order of the
    /// mesh's error. It exists for comparing with codes that integrate the mass so: CalculiX 2.23's
    /// `C3D4` and `C3D10`, whose printed total effective mass it reproduces to the print's seven digits
    /// (`rumi-ccx/tests/modal.rs`).
    StiffnessRule,
}

/// One tet's nodes and its scalar mass kernel `∫ N_a N_b dV` (m³, row-major, square of side the node
/// count): [`element_kernel`].
pub(crate) type ElementKernel = (Vec<usize>, Vec<f64>);

/// Tet `e`'s nodes (its corners, then its mid-edge nodes on a Tet10 mesh) and its scalar mass kernel,
/// for `xyz` the node coordinates in m ([`nodes_m`]). A Tet10 with a non-positive Jacobian at a
/// quadrature point is [`Error::Folded`] naming the tet ([`Error::Singular`] when its corners are inverted).
pub(crate) fn element_kernel(
    mesh: &VolumeMesh,
    xyz: &[Xyz],
    e: usize,
    quadrature: MassQuadrature,
) -> Result<ElementKernel, Error> {
    let t = &mesh.tets[e];
    if mesh.tet_mids.is_empty() {
        let m = match quadrature {
            MassQuadrature::Exact => scalar_tet4(t.map(|i| xyz[i])),
            MassQuadrature::StiffnessRule => {
                let (v, _) = tet4::volume_and_gradients(t.map(|i| xyz[i]));
                [[v / 16.0; 4]; 4]
            }
        };
        return Ok((t.to_vec(), m.iter().flatten().copied().collect()));
    }
    let nodes: Vec<usize> = t.iter().chain(&mesh.tet_mids[e]).copied().collect();
    let x: [Xyz; 10] = std::array::from_fn(|i| xyz[nodes[i]]);
    let m = match quadrature {
        MassQuadrature::Exact => scalar_tet10(&x),
        MassQuadrature::StiffnessRule => scalar_tet10_by(&x, &tet10::DEGREE_2),
    }
    .ok_or_else(|| tet10::not_positive(mesh, e, "a quadrature point"))?;
    Ok((nodes, m.iter().flatten().copied().collect()))
}

/// Checks the mesh and the densities a mass matrix is built from: one density per tet
/// ([`Error::SourceLength`] otherwise, `nodes` the tet count), each positive and finite
/// ([`Error::Material`] naming the tet), `tet_mids` empty or one per tet, and every mid-edge node a mesh
/// node.
pub(crate) fn check(mesh: &VolumeMesh, density: &[Density]) -> Result<(), Error> {
    let tets = mesh.tets.len();
    if density.len() != tets {
        return Err(Error::SourceLength {
            len: density.len(),
            nodes: tets,
        });
    }
    if let Some((e, rho)) = density
        .iter()
        .enumerate()
        .find(|(_, rho)| !(rho.value().is_finite() && rho.value() > 0.0))
    {
        return Err(Error::Material {
            detail: format!(
                "the density of tet {e} is {} kg/m³; a density is positive and finite",
                rho.value()
            ),
        });
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != tets {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: tets,
        });
    }
    let n = mesh.nodes.len();
    let ids = mesh
        .tets
        .iter()
        .flatten()
        .chain(mesh.tet_mids.iter().flatten());
    if let Some(&node) = ids.clone().find(|&&i| i >= n) {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    Ok(())
}

/// `M v` for a nodal field `v` (three components per node), with `M` the consistent mass of `mesh` and
/// `density` (kg/m³ per tet): element by element, no matrix stored. The inputs are [`check`]ed by the
/// caller.
pub(crate) fn apply(
    mesh: &VolumeMesh,
    xyz: &[Xyz],
    density: &[Density],
    v: &[[f64; 3]],
    quadrature: MassQuadrature,
) -> Result<Vec<[f64; 3]>, Error> {
    let mut out = vec![[0.0; 3]; mesh.nodes.len()];
    for (e, rho) in density.iter().enumerate() {
        let (nodes, kernel) = element_kernel(mesh, xyz, e, quadrature)?;
        let k = nodes.len();
        for (a, &na) in nodes.iter().enumerate() {
            for (b, &nb) in nodes.iter().enumerate() {
                let m = rho.value() * kernel[a * k + b];
                for c in 0..3 {
                    out[na][c] += m * v[nb][c];
                }
            }
        }
    }
    Ok(out)
}

/// The consistent nodal forces `M a` of the nodal acceleration field `acceleration` (m/s², `[x, y, z]`
/// per node, indexed like `mesh.nodes`): the force each node needs for the body to move with that
/// field, in N. `M_ab = ∫ ρ N_a N_b dV` per component with `density[t]` in tet `t` (ADR-0066): Tet4 in
/// closed form, Tet10 by a degree-5 rule, exact on a straight-sided tet.
///
/// This is the mass matrix's typed face. A unit acceleration along an axis gives forces that sum to
/// the body's mass; `a = α × r` gives the torque `I α`; `aᵀ (M b)` is the mass inner product.
///
/// A `density` that is not one per tet (then `nodes` is the tet count) or an `acceleration` that is not
/// one per node is [`Error::SourceLength`]; a density that is not positive and finite is
/// [`Error::Material`] naming its tet; a Tet10 with a non-positive Jacobian at a quadrature point is
/// [`Error::Folded`] ([`Error::Singular`] when its corners are inverted). The mass matrix is built on tets: a mesh with hexes or wedges is
/// [`Error::NotImplemented`], before any other check.
pub fn inertia_force(
    mesh: &VolumeMesh,
    density: &[Density],
    acceleration: &[[Acceleration; 3]],
) -> Result<Vec<[Force; 3]>, Error> {
    inertia_force_with(mesh, density, acceleration, MassQuadrature::Exact)
}

/// [`inertia_force`] with the element mass integrated by `quadrature`: [`MassQuadrature::Exact`] is
/// [`inertia_force`], bit for bit; [`MassQuadrature::StiffnessRule`] is CalculiX 2.23's mass, for
/// comparing with what it prints (its total effective mass).
pub fn inertia_force_with(
    mesh: &VolumeMesh,
    density: &[Density],
    acceleration: &[[Acceleration; 3]],
    quadrature: MassQuadrature,
) -> Result<Vec<[Force; 3]>, Error> {
    crate::tets_only(mesh, "a mass matrix on a mesh with hexes or wedges")?;
    check(mesh, density)?;
    if acceleration.len() != mesh.nodes.len() {
        return Err(Error::SourceLength {
            len: acceleration.len(),
            nodes: mesh.nodes.len(),
        });
    }
    let a: Vec<[f64; 3]> = acceleration
        .iter()
        .map(|n| n.map(Acceleration::value))
        .collect();
    let f = apply(mesh, &nodes_m(mesh), density, &a, quadrature)?;
    Ok(f.into_iter().map(|n| n.map(Force::new)).collect())
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form `∫ L_a L_b dV = V / 20 · (1 + δ_ab)` on a tet, and for the quadratic shape
    //! functions of a straight-sided tet the integrals of barycentric monomials
    //! `∫ L₁ᵃ L₂ᵇ L₃ᶜ L₄ᵈ dV = 6 V · a! b! c! d! / (a + b + c + d + 3)!`, which give
    //! `∫ N_a N_b dV / V` = 1/70 for one corner with itself, 1/420 for two corners, −1/105 for a
    //! corner and a mid-edge node on one of its edges, −1/70 for a corner and a mid-edge node of the
    //! opposite edges, 8/105 for a mid-edge node with itself, 4/105 for two mid-edge nodes whose
    //! edges share a corner and 2/105 for two on opposite edges.

    use super::*;
    use crate::tolerances::QUADRATURE_REL;

    const SKEWED: [Xyz; 4] = [
        [0.1, 0.2, 0.0],
        [1.3, 0.1, 0.2],
        [0.4, 1.1, 0.3],
        [0.2, 0.5, 0.9],
    ];

    /// The corner pair of each mid-edge node, in node order 4..9.
    const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];

    fn straight10(x: [Xyz; 4]) -> [Xyz; 10] {
        std::array::from_fn(|i| match i {
            0..=3 => x[i],
            _ => {
                let [a, b] = EDGES[i - 4];
                std::array::from_fn(|c| 0.5 * (x[a][c] + x[b][c]))
            }
        })
    }

    #[test]
    fn tet4_kernel_is_the_closed_form() {
        let (v, _) = tet4::volume_and_gradients(SKEWED);
        let m = scalar_tet4(SKEWED);
        let total: f64 = m.iter().flatten().sum();
        assert!(
            (total - v).abs() <= QUADRATURE_REL * v,
            "Σ M = {total}, V = {v}"
        );
        for (a, row) in m.iter().enumerate() {
            for (b, entry) in row.iter().enumerate() {
                let want = v / 20.0 * if a == b { 2.0 } else { 1.0 };
                assert!(
                    (entry - want).abs() <= QUADRATURE_REL * v,
                    "M[{a}][{b}] = {entry}, want {want}"
                );
            }
        }
    }

    #[test]
    fn straight_tet10_kernel_is_the_closed_form() {
        let (v, _) = tet4::volume_and_gradients(SKEWED);
        let m = scalar_tet10(&straight10(SKEWED)).expect("a positive tet");
        // The corners a node touches: itself for a corner, its edge's two for a mid-edge node.
        let corners = |i: usize| -> Vec<usize> {
            match i {
                0..=3 => vec![i],
                _ => EDGES[i - 4].to_vec(),
            }
        };
        for (a, row) in m.iter().enumerate() {
            for (b, entry) in row.iter().enumerate() {
                let (ca, cb) = (corners(a), corners(b));
                let shared = ca.iter().filter(|c| cb.contains(c)).count();
                let want = match (ca.len(), cb.len(), shared) {
                    (1, 1, 1) => 1.0 / 70.0,
                    (1, 1, _) => 1.0 / 420.0,
                    (1, 2, 1) | (2, 1, 1) => -1.0 / 105.0,
                    (1, 2, _) | (2, 1, _) => -1.0 / 70.0,
                    (2, 2, 2) => 8.0 / 105.0,
                    (2, 2, 1) => 4.0 / 105.0,
                    _ => 2.0 / 105.0,
                } * v;
                assert!(
                    (entry - want).abs() <= QUADRATURE_REL * v,
                    "M[{a}][{b}] = {entry}, want {want}"
                );
            }
        }
        let total: f64 = m.iter().flatten().sum();
        assert!(
            (total - v).abs() <= QUADRATURE_REL * v,
            "Σ M = {total}, V = {v}"
        );
    }

    /// A mirrored Tet10 has a negative Jacobian: no kernel.
    #[test]
    fn mirrored_tet10_has_no_kernel() {
        let mut x = SKEWED;
        x.swap(0, 1);
        assert!(scalar_tet10(&straight10(x)).is_none());
    }
}
