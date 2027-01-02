//! In-house Tet4 finite elements (ADR-0006): steady conduction (fixed temperatures, convective and flux
//! faces; on tets, Hex8, Wedge6 and Pyramid5 cells, ADR-0058, ADR-0106) and linear thermo-elasticity on a `VolumeMesh` (tets,
//! Hex8, Wedge6 and Pyramid5 cells; thermal strain, body forces per node and per tet, nodal forces, a
//! pressure on boundary triangles), with the stress in each cell (element, nodal and at nodes) and the
//! reactions. On a mesh with hexes, wedges or pyramids, every tet-only feature is `Error::NotImplemented`:
//! general materials, conductivity tensors, joints and bonds (bonded reactions included), the mass matrix and
//! modes, pressure faces, transient conduction and the per-tet body force. `solve_elastic` also
//! solves a Tet10 mesh (`VolumeMesh::tet_mids` non-empty, ADR-0024).
//!
//! Element kernels and matrices are crate-private; the public entry takes and returns typed quantities.
//! Node coordinates are in mm and conductivity in W/(m·K); the kernels work in m (`CONVENTIONS.md`, Units).

use std::collections::BTreeMap;

use rumi_core::{HeatFlow, HeatFlux, HeatTransferCoeff, Temperature};

/// Refuses `$mesh` with a cell that is not a tet for `$feature`, built on tets alone ([`refuse_non_tets`]).
macro_rules! tets_only {
    ($mesh:expr, $feature:literal) => {
        crate::refuse_non_tets(
            $mesh,
            concat!($feature, " on a mesh with hexes or wedges"),
            concat!($feature, " on a mesh with pyramids"),
        )
    };
}

mod assemble;
mod elastic;
mod general;
mod hex8;
mod iterative;
mod mass;
mod material;
mod modal;
mod mpc;
mod pressure;
mod pretension;
mod pyramid5;
mod shake;
mod shared_edges;
mod stress;
mod tet10;
mod tet4;
mod tie;
mod transient;
mod wedge6;

// Interface layers (row `interface-layers`, ADR-0067).
mod interface;
pub use assemble::{
    ConductionOptions, solve_conduction_constrained, solve_conduction_general_joined,
    solve_conduction_joined, solve_conduction_options,
};
pub use elastic::{
    Constrained, reactions_bonded, reactions_constrained, solve_elastic_bonded,
    solve_elastic_constrained,
};
pub use general::{reactions_general_bonded, solve_elastic_general_bonded};
pub use interface::{
    Bond, BondLayer, Compressibility, Joint, UNFILLED_BETA, apparent_modulus,
    apparent_modulus_with, joint_heat_flow,
};

#[cfg(test)]
#[path = "../tests/tolerances.rs"]
mod tolerances;

pub use assemble::{
    face_area, solve_conduction, solve_conduction_general, solve_conduction_loaded,
    solve_conduction_with,
};
pub use elastic::{
    ElasticMaterial, ElasticOptions, ExtraLoads, Hex8, Loads, reactions, reactions_with,
    solve_elastic, solve_elastic_with, stress_at_nodes,
};
pub use general::{
    element_stress_general, reactions_general, solve_elastic_general, stress_at_nodes_general,
};
pub use mass::{MassQuadrature, inertia_force, inertia_force_with};
pub use material::{
    ConductivityTensor, EngineeringConstants, Expansion, ExpansionCurve, GeneralMaterial,
    MaterialFrame,
};
pub use modal::{Modes, solve_modes, solve_modes_with};
pub use mpc::Constraint;
pub use pressure::{PressureFace, pressure_load};
pub use pretension::{cut_normal, pretension_rows};
pub use shake::{BaseShake, ShakeResponse, Spectrum, base_shake};
pub use shared_edges::shared_edge_rows;
pub use stress::{NodalStress, element_stress, nodal_stress, principal_stresses, von_mises};
pub use tie::{Interp, Tie, tie_rows};
pub use transient::{Transient, TransientInput, solve_transient};

/// Which quadrature the hexes and wedges are integrated with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Integration {
    /// rumi's own rules: what every entry point without options uses.
    #[default]
    Rumi,
    /// As CalculiX 2.23 integrates `C3D8` and `C3D6`, **for the CalculiX comparisons only** (CR #3448): a
    /// Wedge6, in conduction and elasticity, by one in-plane point (the triangle's centroid) times two Gauss
    /// points through the thickness, and a Hex8's thermal strain from the mean of its eight nodal
    /// temperature changes. A Pyramid5's thermal strain, likewise, from the mean of the eight nodes `C3D8` lists,
    /// the apex four times. The Hex8 stiffness rule does not change, nor do tets.
    Calculix,
}

/// A steady conduction solution.
#[derive(Debug, Clone, PartialEq)]
pub struct Conduction {
    /// Temperature at every mesh node, indexed like `VolumeMesh::nodes`.
    pub temperature: Vec<Temperature>,
    /// Heat flow into the body at each fixed node and each convective node (meaning and sign convention:
    /// [`solve_conduction`], [`solve_conduction_with`]).
    pub reaction: BTreeMap<usize, HeatFlow>,
    /// Each [`ConvectiveFace`]'s heat flow into the body per node, in the order of `convection`
    /// ([`solve_conduction_with`]): at node `n`, the sum over the face's triangles of `(f_h − H T)_n`.
    pub convective: Vec<BTreeMap<usize, HeatFlow>>,
    /// Each [`FluxFace`]'s heat flow into the body per node, in the order of `flux`
    /// ([`solve_conduction_loaded`]): at node `n`, the sum over the face's triangles of `q·A/3`. Empty
    /// when the solve had no flux face.
    pub flux: Vec<BTreeMap<usize, HeatFlow>>,
}

/// A convective boundary: heat flow `h (T∞ − T)` into the body through `triangles` (see
/// [`solve_conduction_with`]). A triangle listed in two faces, or twice in one, receives both Robin terms,
/// summed; nothing checks for it.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvectiveFace {
    /// The face's boundary triangles, as mesh node indices (`VolumeMesh::boundary`'s Tri3). Orientation is
    /// not used.
    pub triangles: Vec<[usize; 3]>,
    /// Heat transfer coefficient.
    pub h: HeatTransferCoeff,
    /// Ambient temperature T∞.
    pub t_inf: Temperature,
}

/// A flux boundary: the heat flow `q` per unit area enters the body through `triangles` (see
/// [`solve_conduction_loaded`]); a negative `q` takes heat out.
#[derive(Debug, Clone, PartialEq)]
pub struct FluxFace {
    /// The face's boundary triangles, as mesh corner node indices (`VolumeMesh::boundary`'s Tri3).
    /// Orientation is not used.
    pub triangles: Vec<[usize; 3]>,
    /// Heat flux into the body.
    pub q: HeatFlux,
}

/// Why a solve failed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// A fixed node or a convective triangle's node is not a mesh node.
    NodeOutOfRange {
        /// The offending index.
        node: usize,
        /// How many nodes the mesh has.
        nodes: usize,
    },
    /// A per-node input (heat source, temperature, body force, displacement) does not have one value per mesh node, or
    /// a per-cell input (conductivity, elastic material, region, stress) does not have one value per cell, in
    /// ADR-0058's order: tets, then hexes, then wedges, then pyramids (ADR-0106; then `nodes` is the cell
    /// count).
    SourceLength {
        /// How many values were given.
        len: usize,
        /// How many nodes the mesh has.
        nodes: usize,
    },
    /// A pressure triangle is not a boundary face of the mesh: no tet has it as a face, or two tets
    /// share it (an interior face has no outward side). [`pressure_load`].
    NotBoundaryFace {
        /// The triangle, as given.
        triangle: [usize; 3],
        /// How many tets have it as a face: 0 or 2.
        tets: usize,
    },
    /// A general material, a conductivity tensor, a material frame or an expansion table fails a check
    /// of ADR-0065 (not finite, not symmetric, not positive definite, not orthonormal, not right-handed,
    /// a table not increasing in temperature), [`GeneralMaterial::check`]; or a density is not positive
    /// and finite ([`inertia_force`], ADR-0066).
    Material {
        /// What failed, with the values.
        detail: String,
    },
    /// A temperature lies outside an expansion table ([`ExpansionCurve`]): the table gives no
    /// coefficient there and nothing is extrapolated.
    OutsideCurve {
        /// The temperature.
        temperature: Temperature,
        /// The mesh node it is at; `None` for the stress-free temperature.
        node: Option<usize>,
        /// The table's first temperature.
        min: Temperature,
        /// The table's last temperature.
        max: Temperature,
    },
    /// A modal solve ([`solve_modes`]) was asked for no mode or for more modes than the model has free
    /// displacement components, or its iteration did not converge (ADR-0066).
    Modes {
        /// What was wrong, with the numbers.
        detail: String,
    },
    /// A base-shake response ([`base_shake`]) was asked of a body with a rigid-body mode or of no mode,
    /// with a damping ratio outside (0, 1), a zero direction or a spectrum that is not positive and
    /// increasing; or [`ShakeResponse::rms`] was given a combination of the wrong length (ADR-0066).
    BaseShake {
        /// What was wrong, with the numbers.
        detail: String,
    },
    /// A hex, wedge or pyramid has a Tet10 mid-edge node (`VolumeMesh::tet_mids`) as a corner (ADR-0058).
    MidNodeInCell {
        /// The mid-edge node.
        node: usize,
    },
    /// The operation is not built for this input yet (a typed refusal, never a placeholder result).
    NotImplemented {
        /// What is missing and, when one is planned, the row it comes in (row AY for a warped master
        /// quad in a tie); a feature built on tets alone names itself and "a mesh with hexes or wedges".
        what: &'static str,
    },
    /// A constraint row (ADR-0079, [`Constraint`]) is refused: its slave is fixed, is the slave of two rows,
    /// or is another row's master, a dof or gap index is not in the model, or (conduction on a Tet10 mesh,
    /// which solves the corners only) it names a mid-edge node as slave or master, or it takes its own
    /// slave as a master.
    ///
    /// `second` is `Some` only for the two-row clashes: a slave of two rows, and a master that is another
    /// row's slave. Every other cause is one row and leaves it `None`.
    Constraint {
        /// The (first) row, by index.
        first: usize,
        /// The other row involved, when there is one.
        second: Option<usize>,
        /// What is wrong, with the dofs.
        detail: String,
    },
    /// A Tet10 element is folded (ADR-0099): its corners are wound right, but a curved edge turns part of it
    /// inside out, so its Jacobian determinant is not positive at a point the solve reads. An element whose
    /// corners are themselves inverted or flat is [`Error::Singular`].
    Folded {
        /// The element, by index in `VolumeMesh::tets`.
        tet: usize,
        /// Where the determinant was read: a quadrature point, the centroid, or a node, by its mesh index.
        at: String,
    },
    /// The free system is not symmetric positive definite: a connected part of the mesh is not held (no
    /// fixed temperature and no convective face, or displacement components that leave a rigid-body
    /// motion free), a free node is in no cell, or a cell is degenerate.
    Singular {
        /// What the sparse Cholesky reported, or which motion the supports leave free.
        detail: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NodeOutOfRange { node, nodes } => {
                write!(
                    f,
                    "fixed or convective node {node} is not in the mesh ({nodes} nodes)"
                )
            }
            Error::SourceLength { len, nodes } => {
                write!(
                    f,
                    "{len} values for a per-node input on a mesh of {nodes} nodes (or a per-cell \
                     input on a mesh of {nodes} cells)"
                )
            }
            Error::NotBoundaryFace { triangle, tets } => write!(
                f,
                "triangle {triangle:?} is a face of {tets} tets, not of exactly one: a pressure acts \
                 on boundary triangles (`VolumeMesh::boundary`)"
            ),
            Error::Material { detail } => write!(f, "not a material: {detail}"),
            Error::Modes { detail } => write!(f, "modes: {detail}"),
            Error::BaseShake { detail } => write!(f, "base shake: {detail}"),
            Error::OutsideCurve {
                temperature,
                node,
                min,
                max,
            } => {
                let at = match node {
                    Some(node) => {
                        format!("the temperature {} K of node {node}", temperature.value())
                    }
                    None => format!("the stress-free temperature {} K", temperature.value()),
                };
                write!(
                    f,
                    "{at} is outside the expansion table ({} K to {} K); extend the table: nothing is \
                     extrapolated",
                    min.value(),
                    max.value()
                )
            }
            Error::MidNodeInCell { node } => write!(
                f,
                "node {node} is a Tet10 mid-edge node (tet_mids) and a hex, wedge or pyramid uses it as a corner"
            ),
            Error::NotImplemented { what } => write!(f, "not implemented: {what}"),
            Error::Constraint {
                first,
                second: Some(second),
                detail,
            } => write!(f, "constraint rows {first} and {second}: {detail}"),
            Error::Constraint {
                first,
                second: None,
                detail,
            } => write!(f, "constraint row {first}: {detail}"),
            Error::Folded { tet, at } => write!(
                f,
                "tet {tet} is folded: a curved edge turns part of the quadratic element inside out (its Jacobian \
                 is not positive at {at}); mesh finer, or move its mid-edge nodes towards the midpoints of their edges"
            ),
            Error::Singular { detail } => write!(
                f,
                "system is singular ({detail}); fix a temperature or add a convective face \
                 (conduction) or fix enough displacement components to remove every rigid-body motion \
                 (elasticity) on every connected part, and check no free node is outside every tet"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// The refusal of a feature built on tets alone (general materials, conductivity tensors, joints and
/// bonds (bonded reactions included), the mass matrix and modes, pressure faces, transient conduction,
/// the per-tet body force) on a mesh with other cells (ADR-0058, ADR-0106): [`Error::NotImplemented`] with
/// `pyramids` on a mesh with pyramids, else `hexes_or_wedges`, since a result that skipped those cells would
/// be a fake number.
pub(crate) fn refuse_non_tets(
    mesh: &rumi_mesh::VolumeMesh,
    hexes_or_wedges: &'static str,
    pyramids: &'static str,
) -> Result<(), Error> {
    no_pyramids(mesh, pyramids)?;
    if mesh.is_all_tets() {
        Ok(())
    } else {
        Err(Error::NotImplemented {
            what: hexes_or_wedges,
        })
    }
}

/// [`Error::NotImplemented`] naming `what` on a mesh with pyramids (ADR-0106), for a tet-only feature
/// ([`refuse_non_tets`]).
pub(crate) fn no_pyramids(mesh: &rumi_mesh::VolumeMesh, what: &'static str) -> Result<(), Error> {
    if mesh.pyramids.is_empty() {
        Ok(())
    } else {
        Err(Error::NotImplemented { what })
    }
}

/// The unit tet `(0,0,0), (1,0,0), (0,1,0), (0,0,1)` mm: the smallest mesh for input-length checks.
#[cfg(test)]
pub(crate) fn one_tet() -> rumi_mesh::VolumeMesh {
    use rumi_core::{Length, Point3};
    let p = |x: f64, y: f64, z: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    rumi_mesh::VolumeMesh {
        nodes: vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
        ],
        tets: vec![[0, 1, 2, 3]],
        ..Default::default()
    }
}

/// `mesh` with each tet's six mid-edge nodes at the chord midpoints, shared between tets: `tet_mids` in
/// VTK edge order (0-1, 1-2, 2-0, 0-3, 1-3, 2-3), the new nodes appended after the corners. Boundary
/// triangles are left as they are (no `boundary_mids`).
#[cfg(test)]
pub(crate) fn promote_tet10(mut mesh: rumi_mesh::VolumeMesh) -> rumi_mesh::VolumeMesh {
    use rumi_core::{Length, Point3};
    let mut mids = BTreeMap::new();
    let mut tet_mids = Vec::new();
    for t in &mesh.tets {
        let ids = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]].map(|[a, b]| {
            let key = (t[a].min(t[b]), t[a].max(t[b]));
            *mids.entry(key).or_insert_with(|| {
                let (p, q) = (mesh.nodes[key.0], mesh.nodes[key.1]);
                let mid = |u: Length, v: Length| Length::new(0.5 * (u.value() + v.value()));
                mesh.nodes.push(Point3 {
                    x: mid(p.x, q.x),
                    y: mid(p.y, q.y),
                    z: mid(p.z, q.z),
                });
                mesh.nodes.len() - 1
            })
        });
        tet_mids.push(ids);
    }
    mesh.tet_mids = tet_mids;
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Conductivity, HeatGeneration};

    /// Oracle: `spec` #137, a convective face holds a part (`convection_alone_holds_a_part`), so the
    /// singular message names it as a remedy.
    #[test]
    fn singular_message_names_convection() {
        let mesh = one_tet();
        let err = solve_conduction_with(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::default(); 4],
            &BTreeMap::new(),
            &[],
        )
        .expect_err("no fixed node and no convective face");
        assert!(matches!(err, Error::Singular { .. }), "{err:?}");
        assert!(err.to_string().contains("convective face"), "{err}");
    }
}
