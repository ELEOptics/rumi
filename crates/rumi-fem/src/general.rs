//! Linear elasticity with a general material (ADR-0065): a 6 × 6 stiffness and an expansion tensor in a
//! material frame, the expansion a constant or a curve over temperature. Beside `elastic`, which stays
//! what it is for the isotropic material: this module shares its assembly and solve
//! (`elastic::solve_system`, `elastic::residual`) and its element integrals (`elastic::element_loaded`,
//! `elastic::element10_loaded`), and differs in the stiffness matrix and in the thermal stress `D ε_th`.
//!
//! Voigt order `[xx, yy, zz, xy, yz, zx]`, engineering shear strains. SI inside: m, Pa, N.

use std::collections::BTreeMap;

use rumi_core::{Force, Length, Stress};
use rumi_mesh::{Axis, VolumeMesh};

use crate::Error;
use crate::elastic::{self, ElementSystem, ExtraLoads, Loads, b, nodes_m};
use crate::interface::{Bond, bond_systems};
use crate::material::{GeneralMaterial, Prepared};
use crate::tet4::{self, Xyz};
use crate::tet10;

/// Each distinct material of `material` (by address) turned into the part's frame once, and each tet's
/// index into that list. `material` not one per tet is [`Error::SourceLength`]; a material that fails
/// its check is [`Error::Material`]; a stress-free temperature outside a table is [`Error::OutsideCurve`].
fn prepare(
    mesh: &VolumeMesh,
    material: &[&GeneralMaterial],
    loads: &Loads<'_>,
) -> Result<(Vec<Prepared>, Vec<usize>), Error> {
    if material.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: material.len(),
            nodes: mesh.tets.len(),
        });
    }
    let mut prepared = Vec::new();
    let mut seen: BTreeMap<*const GeneralMaterial, usize> = BTreeMap::new();
    let mut of_tet = Vec::with_capacity(material.len());
    for &m in material {
        let index = match seen.get(&std::ptr::from_ref(m)) {
            Some(&index) => index,
            None => {
                prepared.push(Prepared::new(m, loads.t_ref)?);
                seen.insert(std::ptr::from_ref(m), prepared.len() - 1);
                prepared.len() - 1
            }
        };
        of_tet.push(index);
    }
    Ok((prepared, of_tet))
}

/// `D v`.
fn times(d: &[[f64; 6]; 6], v: [f64; 6]) -> [f64; 6] {
    d.map(|row| (0..6).map(|k| row[k] * v[k]).sum())
}

/// Tet `e`'s nodes: its corners, then its mid-edge nodes on a Tet10 mesh.
fn tet_nodes(mesh: &VolumeMesh, e: usize) -> Vec<usize> {
    let mids = mesh.tet_mids.get(e).map_or(&[][..], |m| &m[..]);
    mesh.tets[e].iter().chain(mids).copied().collect()
}

/// Checks that every node of tet `e` has a temperature its material's expansion table covers.
fn covered(nodes: &[usize], material: &Prepared, loads: &Loads<'_>) -> Result<Vec<f64>, Error> {
    nodes
        .iter()
        .map(|&i| {
            material.covers(loads.temperature[i], i)?;
            Ok(loads.temperature[i].value())
        })
        .collect()
}

/// Tet `e`'s nodes, stiffness and load for the general material `m`, as `elastic::element_system` gives
/// them for the isotropic one. The thermal strain is taken at the tet's mean nodal temperature (Tet4) or
/// at each quadrature point's interpolated temperature (Tet10), ADR-0065.
fn element_system(
    mesh: &VolumeMesh,
    xyz: &[Xyz],
    e: usize,
    m: &Prepared,
    loads: &Loads<'_>,
    tet_body: [f64; 3],
) -> Result<ElementSystem, Error> {
    let nodes = tet_nodes(mesh, e);
    let temperature = covered(&nodes, m, loads)?;
    let t_ref = loads.t_ref.value();
    let corner_body = |i: usize| -> [f64; 3] {
        std::array::from_fn(|c| loads.body_force[i][c].value() + tet_body[c])
    };
    if mesh.tet_mids.is_empty() {
        let t = mesh.tets[e];
        let sigma_th = times(&m.d, m.thermal_strain(&[0.25; 4], &temperature, t_ref));
        let (ke, fe) =
            elastic::element_loaded(t.map(|i| xyz[i]), &m.d, sigma_th, t.map(corner_body));
        return Ok((nodes, ke.iter().flatten().copied().collect(), fe.to_vec()));
    }
    let (ke, fe) = elastic::element10_loaded(
        &std::array::from_fn(|i| xyz[nodes[i]]),
        &m.d,
        |n| times(&m.d, m.thermal_strain(n, &temperature, t_ref)),
        &std::array::from_fn(|i| corner_body(nodes[i])),
    )
    .ok_or_else(|| Error::Singular {
        detail: format!("tet {e} has a non-positive Jacobian at a quadrature point"),
    })?;
    Ok((nodes, ke, fe))
}

/// [`crate::solve_elastic_bonded`] with no bond, for general materials (ADR-0065): `material[t]` is tet `t`'s
/// [`GeneralMaterial`], one reference per tet (indexed like `mesh.tets`; tets of one region share one
/// material). Solves `K u = f` with `K = ∫ Bᵀ C' B` for each material's stiffness turned into the part's
/// frame, `C' = M C Mᵀ`, and the loads of `loads` and `extra` as [`crate::solve_elastic_bonded`] takes
/// them, the thermal load being `∫ Bᵀ C' ε_th` with `ε_th` the material's expansion tensor times
/// `T − t_ref`, or, for an expansion curve, the integral of its coefficient from `t_ref` to `T`. Returns
/// u per node, in mm.
///
/// Where `ε_th` is evaluated: on a Tet4 mesh at the tet's mean nodal temperature; on a Tet10 mesh at
/// each point of the degree-3 rule, at the temperature the ten shape functions interpolate there (taken
/// at the table's end if the interpolant passes it between nodes whose own temperatures the table
/// covers).
///
/// Every distinct material is checked once ([`GeneralMaterial::check`]: [`Error::Material`]). With an
/// expansion curve, `t_ref` or a nodal temperature of one of its tets outside the table is
/// [`Error::OutsideCurve`] naming the temperature and the node. The other errors are
/// [`crate::solve_elastic_bonded`]'s. An isotropic stiffness given here ([`GeneralMaterial::isotropic`])
/// gives [`crate::solve_elastic_bonded`]'s displacement to round-off, not to the bit.
///
/// General materials are built on tets: a mesh with hexes or wedges is [`Error::NotImplemented`], before
/// any other check, here and in every other `_general` function.
pub fn solve_elastic_general(
    mesh: &VolumeMesh,
    material: &[&GeneralMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
    solve_elastic_general_bonded(mesh, material, loads, extra, &[], fixed)
}

/// [`crate::reactions_with`] for general materials: the force the supports apply to the body at every
/// node, `K u − f` in N, with the K and f [`solve_elastic_general`] assembles for the same `material`,
/// `loads` and `extra`. Errors as [`solve_elastic_general`] and [`crate::reactions_with`].
pub fn reactions_general(
    mesh: &VolumeMesh,
    material: &[&GeneralMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    u: &[[Length; 3]],
) -> Result<Vec<[Force; 3]>, Error> {
    reactions_general_bonded(mesh, material, loads, extra, &[], u)
}

/// [`solve_elastic_general`] with bonds, as [`crate::solve_elastic_bonded`] adds them (ADR-0067); with
/// no bonds it is [`solve_elastic_general`], to the bit.
pub fn solve_elastic_general_bonded(
    mesh: &VolumeMesh,
    material: &[&GeneralMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    bonds: &[Bond<'_>],
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
    crate::tets_only(mesh, "a general material on a mesh with hexes or wedges")?;
    let (prepared, of_tet) = prepare(mesh, material, loads)?;
    elastic::solve_system(
        mesh,
        loads,
        extra,
        fixed,
        &[],
        &[],
        |xyz| bond_systems(mesh, xyz, bonds, loads.temperature, loads.t_ref),
        |xyz, e| element_system(mesh, xyz, e, &prepared[of_tet[e]], loads, extra.body(e)),
    )
    .map(|c| c.u)
}

/// [`reactions_general`] for a `u` that [`solve_elastic_general_bonded`] solved with `bonds`; with no
/// bonds it is [`reactions_general`], to the bit.
pub fn reactions_general_bonded(
    mesh: &VolumeMesh,
    material: &[&GeneralMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    bonds: &[Bond<'_>],
    u: &[[Length; 3]],
) -> Result<Vec<[Force; 3]>, Error> {
    crate::tets_only(mesh, "a general material on a mesh with hexes or wedges")?;
    extra.check(mesh)?;
    let (prepared, of_tet) = prepare(mesh, material, loads)?;
    elastic::residual(
        mesh,
        material.len(),
        loads,
        extra,
        u,
        |xyz| bond_systems(mesh, xyz, bonds, loads.temperature, loads.t_ref),
        |xyz, e| element_system(mesh, xyz, e, &prepared[of_tet[e]], loads, extra.body(e)),
        &[],
    )
}

/// The stress `C' (B u − ε_th)` of material `m` for the gradients `g` of `nodes`' shape functions at a
/// point and the thermal strain `eps_th` there, in Pa.
fn stress(
    m: &Prepared,
    g: &[Xyz],
    nodes: &[usize],
    u: &[[Length; 3]],
    eps_th: [f64; 6],
) -> [f64; 6] {
    let mut strain = eps_th.map(|e| -e);
    for (&ga, &i) in g.iter().zip(nodes) {
        let ba = b(ga);
        for (s, row) in strain.iter_mut().zip(&ba) {
            *s += (0..3).map(|c| row[c] * u[i][c].m()).sum::<f64>();
        }
    }
    times(&m.d, strain)
}

/// [`crate::element_stress`] for general materials: per-tet stress `σ = C' (B u − ε_th)` in Pa, Voigt
/// `[xx, yy, zz, xy, yz, zx]`, **in the part's frame** ([`crate::MaterialFrame::stress_in_frame`] reads
/// it along a material's axes), for the `u` (mm) [`solve_elastic_general`] returns. Constant in a Tet4,
/// with `ε_th` at the tet's mean nodal temperature, the thermal strain that solve loaded with; on a
/// Tet10 mesh the stress at the tet's centroid, `ε_th` at the temperature interpolated there. Errors as
/// [`solve_elastic_general`] and [`crate::element_stress`].
pub fn element_stress_general(
    mesh: &VolumeMesh,
    material: &[&GeneralMaterial],
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<Vec<[Stress; 6]>, Error> {
    crate::tets_only(mesh, "a general material on a mesh with hexes or wedges")?;
    let quadratic = elastic::stress_inputs(mesh, material.len(), loads, u)?;
    let (prepared, of_tet) = prepare(mesh, material, loads)?;
    let xyz = nodes_m(mesh);
    let t_ref = loads.t_ref.value();
    (0..mesh.tets.len())
        .map(|e| {
            let m = &prepared[of_tet[e]];
            let nodes = tet_nodes(mesh, e);
            let temperature = covered(&nodes, m, loads)?;
            let (g, eps_th): (Vec<Xyz>, [f64; 6]) = if quadratic {
                let x: [Xyz; 10] = std::array::from_fn(|i| xyz[nodes[i]]);
                let l = [0.25; 4];
                let (_, g) = tet10::jacobian_gradients(&x, l).ok_or_else(|| Error::Singular {
                    detail: format!("tet {e} has a non-positive Jacobian at its centroid"),
                })?;
                let eps_th = m.thermal_strain(&tet10::shape(l), &temperature, t_ref);
                (g.to_vec(), eps_th)
            } else {
                let (_, g) = tet4::volume_and_gradients(mesh.tets[e].map(|i| xyz[i]));
                (
                    g.to_vec(),
                    m.thermal_strain(&[0.25; 4], &temperature, t_ref),
                )
            };
            Ok(stress(m, &g, &nodes, u, eps_th).map(Stress::new))
        })
        .collect()
}

/// [`crate::stress_at_nodes`] for general materials: per region, `(node, σ)` for every node of that
/// region's tets, ascending by node, σ (part's frame) the volume-weighted mean, over the node's tets in
/// that region, of each tet's stress at the node itself. On a Tet10 mesh that is `C' (B(node) u − ε_th)`
/// with `ε_th` at the node's own temperature (the curve's integral from `t_ref` to it); on a Tet4 mesh
/// it is [`crate::nodal_stress`] of [`element_stress_general`]. Errors as [`element_stress_general`]
/// and [`crate::stress_at_nodes`].
pub fn stress_at_nodes_general(
    mesh: &VolumeMesh,
    material: &[&GeneralMaterial],
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<crate::NodalStress, Error> {
    crate::tets_only(mesh, "a general material on a mesh with hexes or wedges")?;
    if !elastic::stress_inputs(mesh, material.len(), loads, u)? {
        return crate::nodal_stress(mesh, &element_stress_general(mesh, material, loads, u)?);
    }
    if mesh.regions.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.regions.len(),
            nodes: mesh.tets.len(),
        });
    }
    let (prepared, of_tet) = prepare(mesh, material, loads)?;
    let xyz = nodes_m(mesh);
    let t_ref = loads.t_ref.value();
    // region -> node -> (Σ V σ, Σ V)
    let mut sums: BTreeMap<&str, BTreeMap<usize, ([f64; 6], f64)>> = BTreeMap::new();
    for (e, region) in mesh.regions.iter().enumerate() {
        let m = &prepared[of_tet[e]];
        let nodes = tet_nodes(mesh, e);
        let temperature = covered(&nodes, m, loads)?;
        let x: [Xyz; 10] = std::array::from_fn(|i| xyz[nodes[i]]);
        let volume = tet4::volume_and_gradients(mesh.tets[e].map(|i| xyz[i]))
            .0
            .abs();
        let at = sums.entry(region.as_str()).or_default();
        for (local, &node) in nodes.iter().enumerate() {
            let (_, g) =
                tet10::jacobian_gradients(&x, tet10::node_point(local)).ok_or_else(|| {
                    Error::Singular {
                        detail: format!("tet {e} has a non-positive Jacobian at its node {node}"),
                    }
                })?;
            // The node's own temperature: the shape functions at a node are 1 there and 0 elsewhere.
            let eps_th = m.thermal_strain(&[1.0], &temperature[local..=local], t_ref);
            let sigma = stress(m, &g, &nodes, u, eps_th);
            let (acc, weight) = at.entry(node).or_insert(([0.0; 6], 0.0));
            for (a, s) in acc.iter_mut().zip(sigma) {
                *a += volume * s;
            }
            *weight += volume;
        }
    }
    Ok(sums
        .into_iter()
        .map(|(region, nodes)| {
            let mean = nodes
                .into_iter()
                .map(|(node, (acc, weight))| (node, acc.map(|a| Stress::new(a / weight))))
                .collect();
            (region.to_string(), mean)
        })
        .collect())
}
