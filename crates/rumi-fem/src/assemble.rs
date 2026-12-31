//! Global conduction assembly, Dirichlet by elimination, sparse Cholesky solve and reactions.

use std::collections::BTreeMap;

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{Area, Conductivity, HeatFlow, HeatGeneration, Temperature};
use rumi_mesh::VolumeMesh;

use crate::interface::{Joint, joint_matrices};
use crate::mpc::{Constraint, Element, Reduction};
use crate::{
    Conduction, ConductivityTensor, ConvectiveFace, Error, FluxFace, Integration, hex8, pyramid5,
    tet4, wedge6,
};

/// Solves steady conduction `K T = f` on `mesh` with the conductivity `k` (one value per cell in ADR-0058's
/// order, tets then hexes then wedges then pyramids (ADR-0106), constant in each cell), the heat source `source`
/// (one value per node, interpolated in each cell with its shape functions) and the nodal temperatures in `fixed`
/// (node index → T). Every face not fixed is insulated: this is [`solve_conduction_with`] with no
/// convective face.
///
/// `f` is the consistent load `f_i = ∫ N_i q dV`: for a tet of volume V, `f_a = V/20 · (q_a + Σ_b q_b)`;
/// for a hex, wedge or pyramid, by the element's quadrature rule.
///
/// `reaction[n]` for each fixed node `n` is `(K T - f)_n`: the heat flow that enters the body at `n` to
/// hold its temperature. It is positive where heat flows in (the hot side) and negative where it leaves,
/// and the reactions sum to minus the heat generated, `-∫ q dV`. Summing them over a face gives the heat
/// flow through that face.
///
/// Every connected part of the mesh needs a fixed node and every free node must belong to a cell;
/// otherwise the system is singular and this returns [`Error::Singular`]. A `source` that is not one value
/// per node, or a `k` that is not one value per cell, returns [`Error::SourceLength`] (for `k`, `nodes` is
/// the cell count). A hex, wedge or pyramid corner that is a `tet_mids` node returns [`Error::MidNodeInCell`].
pub fn solve_conduction(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
) -> Result<Conduction, Error> {
    solve_conduction_with(mesh, k, source, fixed, &[])
}

/// [`solve_conduction`] with convective faces: through each [`ConvectiveFace`] the heat flow
/// `h (T∞ − T)` per unit area enters the body (a Robin condition).
///
/// Each face triangle of area A (in m²) adds the consistent Galerkin term `H_ab = h·A/12·(1 + δ_ab)` to K
/// and `h·T∞·A/3` to each of its three nodes in f (Zienkiewicz, Taylor and Zhu, *The Finite Element
/// Method: Its Basis and Fundamentals*, 7th ed., ch. 3). Consistent, not lumped, so that the energy
/// balance below holds to round-off.
///
/// `reaction[n]` holds every fixed node and every node of a convective triangle. Its value is the heat flow
/// entering the body at `n` from outside, `(K_c T − f_q)_n` with `K_c` the conduction matrix and `f_q`
/// the source load alone: at a fixed node the flow that holds its temperature (sign convention:
/// [`solve_conduction`]); at a free convective node its convective heat flow `(f_h − H T)_n`, positive
/// where the ambient heats the body; at a node both fixed and convective, the sum of the two. A node both
/// fixed and convective keeps its fixed temperature. The reactions sum to `-∫ q dV`.
///
/// `convective[i]` holds the `i`-th face's own part: at each node of its triangles, the sum over them of
/// `(f_h − H T)_n`, the heat its convection brings into the body there (positive where the ambient heats
/// the body). At a node both fixed and convective, `reaction` minus the convective parts is the fixed flow.
///
/// Hexes, wedges and pyramids (Hex8, Wedge6, Pyramid5) take no mid-edge nodes and no convective quads: a convective face is
/// still a list of triangles.
///
/// On a Tet10 mesh (`mesh.tet_mids` non-empty) this solves Tet4 on the corner nodes, then sets each mid-edge
/// node to the mean of its edge's corners (a fixed mid-edge node's value is replaced by it); `reaction` and
/// `convective` are on corners only (ADR-0024).
///
/// Convection with `h > 0` holds a part on its own, so a part with a convective face needs no fixed node.
/// A triangle node that is not a mesh node returns [`Error::NodeOutOfRange`]; the other errors are
/// [`solve_conduction`]'s, and a non-empty `tet_mids` that is not one entry per tet returns
/// [`Error::SourceLength`] (as `solve_elastic` does).
pub fn solve_conduction_with(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
) -> Result<Conduction, Error> {
    solve_conduction_loaded(mesh, k, source, fixed, convection, &[])
}

/// [`solve_conduction_with`] with flux faces: through each [`FluxFace`] the heat flow `q` per unit area
/// enters the body (a Neumann condition; a negative `q` takes heat out). `solve_conduction_with` is this
/// with no flux face.
///
/// Each face triangle of area A (in m²) adds the consistent load `q·A/3` to each of its three nodes in f
/// (`∫ N_a q dA` for a linear N_a and a uniform q; Zienkiewicz, Taylor and Zhu, 7th ed., ch. 3). A flux
/// alone holds no temperature level: a part needs a fixed node or a convective face as before
/// ([`Error::Singular`] otherwise).
///
/// How the flux is accounted: `reaction[n]` keeps its meaning, the heat flow entering the body at `n`
/// from outside, `(K_c T − f_q)_n`, and now also holds every node of a flux triangle. At a free flux node
/// it is the flux load there (plus the node's convective flow, if any); at a fixed node it is the flow
/// that holds its temperature plus the node's convective and flux flows. `flux[i]` holds the `i`-th
/// face's own part, `q·A/3` per triangle at each of its nodes, as `convective[i]` does for a convective
/// face. So the reactions still sum to `-∫ q dV`, and with the fixed flow of a fixed node taken as
/// `reaction − convective − flux` there, the steady balance reads: fixed flows + convective flows + flux
/// in + heat generated = 0.
///
/// A flux triangle is a corner triangle (`VolumeMesh::boundary`'s Tri3), on a Tet10 mesh too, where
/// conduction solves on the corners (ADR-0024); orientation is not used. A triangle listed in two faces,
/// or twice in one, loads twice. A triangle node that is not a mesh node returns
/// [`Error::NodeOutOfRange`]; the other errors are [`solve_conduction_with`]'s.
pub fn solve_conduction_loaded(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
    flux: &[FluxFace],
) -> Result<Conduction, Error> {
    solve_conduction_joined(mesh, k, source, fixed, convection, flux, &[])
}

/// [`solve_conduction_loaded`] for a conductivity tensor per tet (ADR-0065): `k[t]` is tet `t`'s
/// [`ConductivityTensor`], one reference per tet (indexed like `mesh.tets`; tets of one region share
/// one). The heat flux is `q = −K ∇T` with `K` the tensor turned into the part's frame, `R k Rᵀ`, and the
/// element matrix `V ∇N_a · K ∇N_b`. Sources, fixed nodes, convective and flux faces, the Tet10 rule
/// (corners solved, mid-edge nodes the mean of their edge) and every field of the [`Conduction`]
/// returned are [`solve_conduction_loaded`]'s. A face that is neither fixed, convective nor a flux face
/// is insulated: no heat crosses it, which in an anisotropic solid does not mean no temperature
/// gradient along its normal.
///
/// Every distinct tensor is checked once ([`ConductivityTensor::check`]: [`Error::Material`]); the
/// other errors are [`solve_conduction_loaded`]'s. An isotropic conductivity given here
/// ([`ConductivityTensor::isotropic`]) gives [`solve_conduction_loaded`]'s result to round-off, not to
/// the bit.
pub fn solve_conduction_general(
    mesh: &VolumeMesh,
    k: &[&ConductivityTensor],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
    flux: &[FluxFace],
) -> Result<Conduction, Error> {
    solve_conduction_general_joined(mesh, k, source, fixed, convection, flux, &[])
}

/// [`solve_conduction_loaded`] with joints (roadmap row `interface-layers`, ADR-0067): across each
/// [`Joint`]'s pairs of a split interface the heat flow per unit area `h (T_a − T_b)` passes from side a
/// to side b, the energy `½ ∫ h (T_b − T_a)² dA`. Each pair adds the consistent term `h ∫ g gᵀ dA` on its
/// six corners, `g = (−N_a, +N_b)` (on a Tri3, `h A / 12 (1 + δ)` on each side and its negative between
/// them, as the convective film's), by the 6-point rule of `pressure_load`, exact here. On a Tet10 mesh a
/// joint couples the corner triangles: conduction solves the corners and a mid-edge node takes its edge's
/// mean (ADR-0024), so the mid-edge nodes of the pairs are not read.
///
/// A joint is inside the body: `reaction` keeps its meaning (the heat entering from outside), so at a
/// fixed, convective or flux node on a joint it includes the joint's part of `K T` there and the
/// reactions still sum to `-∫ q dV`. [`crate::joint_heat_flow`] gives a joint's own flow.
///
/// With no joints this is [`solve_conduction_loaded`], to the bit. A pair whose side-a triangle is not a
/// face of exactly one tet is [`Error::NotBoundaryFace`]; a node outside the mesh,
/// [`Error::NodeOutOfRange`]; the other errors are [`solve_conduction_loaded`]'s.
///
/// Joints are built on tets: a joint on a mesh with hexes, wedges or pyramids is [`Error::NotImplemented`], before
/// any other check; with no joints such a mesh is solved as [`solve_conduction_loaded`] solves it.
pub fn solve_conduction_joined(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
    flux: &[FluxFace],
    joints: &[Joint<'_>],
) -> Result<Conduction, Error> {
    solve_conduction_constrained(mesh, k, source, fixed, convection, flux, joints, &[])
}

/// [`solve_conduction_joined`] with linear constraint rows `rows` ([`Constraint`], ADR-0079): each row
/// `T_s = Σ c T_i + b` makes node `s` (component 0) a slave, eliminated from the system by `mpc.rs`'s one
/// reduced scatter, so the sparse Cholesky is unchanged. A row has no gap (`gap` is [`Error::Constraint`]
/// like any dof the model does not have: conduction has no extra dofs).
///
/// A slave's heat residual `(K T − f_q)_s` moves to its masters, `reaction[m] += c · r_s`, for each master
/// `m` that already holds a reaction (fixed, convective or flux); the slave's own entry is dropped. So a
/// prescribed master's reaction carries the tied face's flow, and over a tag the reactions are the
/// shared-node solve's. A master that holds no reaction receives none: the heat stays inside the body.
/// `convective` and `flux` are the faces' own parts as before, slave nodes included.
///
/// A slave of two rows, or a row's master that is another row's slave, is [`Error::Constraint`] naming
/// both rows (`second` is `Some`). A slave that is fixed, a row naming a node outside the mesh or a
/// component other than 0, a row with a gap, a row naming a Tet10 mid-edge node (slave or master), and a
/// row that takes its own slave as a master are each [`Error::Constraint`] naming that one row (`second`
/// is `None`). The other errors are [`solve_conduction_joined`]'s.
/// With no rows it is [`solve_conduction_joined`], to the bit.
/// It is [`solve_conduction_options`] with the default [`ConductionOptions`].
#[allow(clippy::too_many_arguments)]
pub fn solve_conduction_constrained(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
    flux: &[FluxFace],
    joints: &[Joint<'_>],
    rows: &[Constraint],
) -> Result<Conduction, Error> {
    solve_conduction_options(
        mesh,
        k,
        source,
        fixed,
        convection,
        flux,
        joints,
        rows,
        &ConductionOptions::default(),
    )
}

/// Options of [`solve_conduction_options`] (ADR-0059's options-struct form); `Default` is what every other
/// conduction entry point uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ConductionOptions {
    /// The wedges' quadrature. A hex's and a pyramid's is the same under both.
    pub integration: Integration,
}

/// [`solve_conduction_constrained`] under `options`: the one conduction solve that takes every input. With
/// the default options it is [`solve_conduction_constrained`], to the bit; its errors are the same.
#[allow(clippy::too_many_arguments)]
pub fn solve_conduction_options(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
    flux: &[FluxFace],
    joints: &[Joint<'_>],
    rows: &[Constraint],
    options: &ConductionOptions,
) -> Result<Conduction, Error> {
    if !joints.is_empty() {
        tets_only!(mesh, "a joint")?;
    }
    let boundary = Boundary {
        fixed,
        convection,
        flux,
        joints,
        rows,
    };
    // The hexes', wedges' and pyramids' scalar k, after the tets' in ADR-0058's order; the count is checked in
    // `solve_elements`.
    let cell_k = k.get(mesh.tets.len()..).unwrap_or_default();
    solve_elements(
        mesh,
        k.len(),
        source,
        &boundary,
        |e, x| tet4::conduction(x, k[e].value()),
        cell_k,
        options.integration,
    )
}

/// [`solve_conduction_general`] with joints, as [`solve_conduction_joined`] adds them; with no joints it
/// is [`solve_conduction_general`], to the bit.
///
/// A conductivity tensor is built on tets: a mesh with hexes, wedges or pyramids is [`Error::NotImplemented`],
/// before any other check ([`solve_conduction_loaded`] solves one with a scalar k per cell).
pub fn solve_conduction_general_joined(
    mesh: &VolumeMesh,
    k: &[&ConductivityTensor],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
    flux: &[FluxFace],
    joints: &[Joint<'_>],
) -> Result<Conduction, Error> {
    tets_only!(mesh, "a conductivity tensor")?;
    // Each distinct tensor (by address) checked and turned into the part's frame once.
    let mut turned: BTreeMap<*const ConductivityTensor, [[f64; 3]; 3]> = BTreeMap::new();
    for &tensor in k {
        if let std::collections::btree_map::Entry::Vacant(slot) =
            turned.entry(std::ptr::from_ref(tensor))
        {
            tensor.check()?;
            slot.insert(tensor.in_part());
        }
    }
    let boundary = Boundary {
        fixed,
        convection,
        flux,
        joints,
        rows: &[],
    };
    solve_elements(
        mesh,
        k.len(),
        source,
        &boundary,
        |e, x| tet4::conduction_tensor(x, &turned[&std::ptr::from_ref(k[e])]),
        &[],
        Integration::default(),
    )
}

/// What holds and loads the boundary of a conduction solve: [`solve_conduction_loaded`]'s `fixed`,
/// `convection` and `flux`.
pub(crate) struct Boundary<'a> {
    pub(crate) fixed: &'a BTreeMap<usize, Temperature>,
    pub(crate) convection: &'a [ConvectiveFace],
    pub(crate) flux: &'a [FluxFace],
    /// Joints between the sides of split interfaces (ADR-0067); empty for a solve without joints.
    pub(crate) joints: &'a [Joint<'a>],
    /// Linear constraint rows on temperatures (ADR-0079); empty for a solve without any.
    pub(crate) rows: &'a [Constraint],
}

/// Entry `(a, b)` of a triangle's consistent Robin matrix `h·A/12·(1 + δ_ab)`, given `ha = h·A`.
fn robin_ab(ha: f64, a: usize, b: usize) -> f64 {
    ha / 12.0 * if a == b { 2.0 } else { 1.0 }
}

/// The assembled conduction system of [`solve_elements`], shared with the transient solve.
pub(crate) struct System {
    pub(crate) n: usize,
    pub(crate) is_mid: Vec<bool>,
    /// Node → equation number; `None` for a fixed node or a Tet10 mid-edge node.
    pub(crate) eq: Vec<Option<usize>>,
    pub(crate) n_free: usize,
    /// Lower triangle of `K + H` (and joints) over the free nodes.
    pub(crate) triplets: Vec<Triplet<usize, usize, f64>>,
    /// `f` over the free nodes, less the fixed columns of `K + H`.
    pub(crate) rhs: Mat<f64>,
    /// The elimination of the constraint rows (ADR-0079); `None` for a solve without rows, which keeps
    /// its direct scatter.
    reduction: Option<Reduction>,
    elements: Vec<(Vec<usize>, Vec<f64>)>,
    joined: Vec<(Vec<usize>, Vec<f64>)>,
    robin: Vec<(usize, [usize; 3], f64)>,
    flux_in: Vec<BTreeMap<usize, f64>>,
    load: Vec<f64>,
}

/// Checks the inputs and assembles `K`, `H`, the joints and `f` with the fixed nodes eliminated: the part of
/// [`solve_elements`] before the solve, which the transient solve calls too.
pub(crate) fn assemble_system(
    mesh: &VolumeMesh,
    conductivities: usize,
    source: &[HeatGeneration],
    boundary: &Boundary<'_>,
    element: impl Fn(usize, [tet4::Xyz; 4]) -> (f64, [[f64; 4]; 4]),
    cell_k: &[Conductivity],
) -> Result<System, Error> {
    assemble_system_with(
        mesh,
        conductivities,
        source,
        boundary,
        element,
        cell_k,
        Integration::default(),
    )
}

/// [`assemble_system`] with the wedges integrated by `integration`'s rule.
fn assemble_system_with(
    mesh: &VolumeMesh,
    conductivities: usize,
    source: &[HeatGeneration],
    boundary: &Boundary<'_>,
    element: impl Fn(usize, [tet4::Xyz; 4]) -> (f64, [[f64; 4]; 4]),
    cell_k: &[Conductivity],
    integration: Integration,
) -> Result<System, Error> {
    let &Boundary {
        fixed,
        convection,
        flux,
        joints,
        rows,
    } = boundary;
    let n = mesh.nodes.len();
    if source.len() != n {
        return Err(Error::SourceLength {
            len: source.len(),
            nodes: n,
        });
    }
    let cells = mesh.cell_count();
    if conductivities != cells {
        return Err(Error::SourceLength {
            len: conductivities,
            nodes: cells,
        });
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: mesh.tets.len(),
        });
    }
    if let Some((&node, _)) = fixed.range(n..).next() {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    if let Some(&node) = convection
        .iter()
        .flat_map(|c| c.triangles.iter().flatten())
        .chain(flux.iter().flat_map(|f| f.triangles.iter().flatten()))
        .find(|&&node| node >= n)
    {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    // A Tet10 mesh is solved as Tet4 on its corners (ADR-0024): a mid-edge node has no equation and
    // takes its edge's mean afterwards.
    let mut is_mid = vec![false; n];
    for &m in mesh.tet_mids.iter().flatten() {
        if m >= n {
            return Err(Error::NodeOutOfRange { node: m, nodes: n });
        }
        is_mid[m] = true;
    }
    if let Some(&node) = mesh
        .hexes
        .iter()
        .flatten()
        .chain(mesh.wedges.iter().flatten())
        .chain(mesh.pyramids.iter().flatten())
        .find(|&&node| node < n && is_mid[node])
    {
        return Err(Error::MidNodeInCell { node });
    }
    // Conduction rows are Tri3 on corners: a row naming a mid-edge node is refused, not folded in as 0 K.
    for (r, row) in rows.iter().enumerate() {
        let named = std::iter::once(row.slave.0).chain(row.terms.iter().map(|t| t.0.0));
        if let Some(node) = named.into_iter().find(|&node| node < n && is_mid[node]) {
            return Err(Error::Constraint {
                first: r,
                second: None,
                detail: format!("mid-edge node {node}: conduction rows are Tri3 on corners"),
            });
        }
    }
    // The rows' elimination, over the nodes' temperatures (one dof each): a mid-edge node has no
    // equation, so it reads as held. A bad row is refused here, before any index is used.
    let reduction = if rows.is_empty() {
        None
    } else {
        let held: Vec<Option<f64>> = (0..n)
            .map(|node| {
                fixed
                    .get(&node)
                    .map(|t| t.value())
                    .or(is_mid[node].then_some(0.0))
            })
            .collect();
        Some(Reduction::new(1, 0, &held, rows)?)
    };
    let slave: std::collections::BTreeSet<usize> = rows.iter().map(|r| r.slave.0).collect();
    // Free node → equation number.
    let mut eq = vec![None; n];
    let mut n_free = 0;
    for (node, e) in eq.iter_mut().enumerate() {
        if !fixed.contains_key(&node) && !is_mid[node] && !slave.contains(&node) {
            *e = Some(n_free);
            n_free += 1;
        }
    }

    let xyz: Vec<tet4::Xyz> = mesh
        .nodes
        .iter()
        .map(|p| [p.x.m(), p.y.m(), p.z.m()])
        .collect();
    let mut load = vec![0.0; n];
    // Every cell as its nodes and its row-major element matrix, in the cells' order. The source
    // load goes straight into `load`.
    let mut elements: Vec<(Vec<usize>, Vec<f64>)> = Vec::with_capacity(cells);
    for (e, t) in mesh.tets.iter().enumerate() {
        let (v, ke) = element(e, t.map(|i| xyz[i]));
        let q = t.map(|i| source[i].value());
        let sum: f64 = q.iter().sum();
        for (a, &node) in t.iter().enumerate() {
            load[node] += v / 20.0 * (q[a] + sum);
        }
        elements.push((t.to_vec(), ke.concat()));
    }
    let mut ks = cell_k.iter();
    for h in &mesh.hexes {
        let k = ks.next().expect("one k per cell").value();
        let ke = quadrature_cell(
            h,
            &xyz,
            k,
            source,
            &mut load,
            &hex8::GAUSS_2X2X2.points,
            &hex8::GAUSS_2X2X2.weights,
            hex8::shape,
            hex8::shape_ref_gradients,
        )?;
        elements.push((h.to_vec(), ke));
    }
    let (points, weights) = wedge6::rule(integration);
    for w in &mesh.wedges {
        let k = ks.next().expect("one k per cell").value();
        let ke = quadrature_cell(
            w,
            &xyz,
            k,
            source,
            &mut load,
            points,
            weights,
            wedge6::shape,
            wedge6::shape_ref_gradients,
        )?;
        elements.push((w.to_vec(), ke));
    }
    for p in &mesh.pyramids {
        let k = ks.next().expect("one k per cell").value();
        let ke = quadrature_cell(
            p,
            &xyz,
            k,
            source,
            &mut load,
            &hex8::GAUSS_2X2X2.points,
            &hex8::GAUSS_2X2X2.weights,
            pyramid5::shape,
            pyramid5::shape_ref_gradients,
        )?;
        elements.push((p.to_vec(), ke));
    }
    // The convective load f_h, apart from the source load so the reactions can leave it out.
    let mut load_h = vec![0.0; n];
    // Per triangle: its face's index, its nodes and h·A. Its Robin matrix is `h·A/12·(1 + δ_ab)`.
    let robin: Vec<(usize, [usize; 3], f64)> = convection
        .iter()
        .enumerate()
        .flat_map(|(i, c)| c.triangles.iter().map(move |&t| (i, c, t)))
        .map(|(i, c, t)| {
            let ha = c.h.value() * triangle_area(t.map(|i| xyz[i]));
            for &node in &t {
                load_h[node] += ha * c.t_inf.value() / 3.0;
            }
            (i, t, ha)
        })
        .collect();
    // The flux load f_s, per face (what `Conduction::flux` returns) and summed.
    let mut load_s = vec![0.0; n];
    let flux_in: Vec<BTreeMap<usize, f64>> = flux
        .iter()
        .map(|f| {
            let mut per_node = BTreeMap::new();
            for t in &f.triangles {
                let third = f.q.value() * triangle_area(t.map(|i| xyz[i])) / 3.0;
                for &node in t {
                    load_s[node] += third;
                    *per_node.entry(node).or_default() += third;
                }
            }
            per_node
        })
        .collect();

    // Each joint pair's conductance matrix on a's and b's corners (ADR-0067); none without joints.
    let joined = joint_matrices(mesh, &xyz, joints)?;

    if let Some(red) = &reduction {
        // The reduced scatter takes every element, film and joint as (nodes, matrix, no element load);
        // the source, film and flux loads go in as one nodal load.
        let all = |nodes: &[usize], ke: Vec<f64>| (nodes.to_vec(), ke, vec![0.0; nodes.len()]);
        let mut parts: Vec<Element> = elements
            .iter()
            .chain(&joined)
            .map(|(nodes, ke)| all(nodes, ke.clone()))
            .collect();
        parts.extend(robin.iter().map(|&(_, t, ha)| {
            let ke = (0..9).map(|i| robin_ab(ha, i / 3, i % 3)).collect();
            all(&t, ke)
        }));
        let total: Vec<f64> = (0..n).map(|i| load[i] + load_h[i] + load_s[i]).collect();
        let s = red.scatter(&parts, &total);
        debug_assert_eq!(red.n_free(), n_free);
        return Ok(System {
            n,
            is_mid,
            eq,
            n_free,
            triplets: s.triplets,
            rhs: Mat::from_fn(n_free, 1, |i, _| s.rhs[i]),
            reduction,
            elements,
            joined,
            robin,
            flux_in,
            load,
        });
    }
    let mut triplets = Vec::new();
    let mut rhs = Mat::<f64>::zeros(n_free, 1);
    for (node, e) in eq.iter().enumerate() {
        if let &Some(i) = e {
            rhs[(i, 0)] = load[node] + load_h[node] + load_s[node];
        }
    }
    // The one scatter: the lower triangle of `ke(a, b)` over `nodes` into the triplets, the fixed
    // columns into the right-hand side.
    let mut scatter = |nodes: &[usize], ke: &dyn Fn(usize, usize) -> f64| {
        for (a, &na) in nodes.iter().enumerate() {
            let Some(i) = eq[na] else { continue };
            for (b, &nb) in nodes.iter().enumerate() {
                match (eq[nb], fixed.get(&nb)) {
                    // Lower triangle only: that is the side the Cholesky reads.
                    (Some(j), _) if j <= i => triplets.push(Triplet::new(i, j, ke(a, b))),
                    (Some(_), _) => {}
                    (None, Some(tb)) => rhs[(i, 0)] -= ke(a, b) * tb.value(),
                    (None, None) => unreachable!("a node is free or fixed"),
                }
            }
        }
    };
    for (nodes, ke) in &elements {
        let m = nodes.len();
        scatter(nodes, &|a, b| ke[a * m + b]);
    }
    for &(_, t, ha) in &robin {
        scatter(&t, &|a, b| robin_ab(ha, a, b));
    }
    for (nodes, ke) in &joined {
        let m = nodes.len();
        scatter(nodes, &|a, b| ke[a * m + b]);
    }

    Ok(System {
        n,
        is_mid,
        eq,
        n_free,
        triplets,
        rhs,
        reduction,
        elements,
        joined,
        robin,
        flux_in,
        load,
    })
}

/// Assembles and solves steady conduction from each tet's volume and element matrix, which
/// `element(e, x)` gives for tet `e` with corner coordinates `x` in m, and from each other cell's
/// scalar conductivity in `cell_k` (hexes, wedges, then pyramids; ADR-0058, ADR-0106): the part of
/// [`solve_conduction_loaded`] that does not know the tets' conductivity, shared with the tensor's solve
/// (ADR-0065), which refuses other cells before it gets here. `conductivities` is how many the caller
/// was given; one per cell is checked here, in the order [`solve_conduction_loaded`] always checked its
/// inputs.
fn solve_elements(
    mesh: &VolumeMesh,
    conductivities: usize,
    source: &[HeatGeneration],
    boundary: &Boundary<'_>,
    element: impl Fn(usize, [tet4::Xyz; 4]) -> (f64, [[f64; 4]; 4]),
    cell_k: &[Conductivity],
    integration: Integration,
) -> Result<Conduction, Error> {
    let System {
        n,
        is_mid,
        eq,
        n_free,
        triplets,
        mut rhs,
        reduction,
        elements,
        joined,
        robin,
        flux_in,
        load,
    } = assemble_system_with(
        mesh,
        conductivities,
        source,
        boundary,
        element,
        cell_k,
        integration,
    )?;
    let fixed = boundary.fixed;
    let convection = boundary.convection;
    // A slave's `(K T − f_q)` is kept apart to move to its masters.
    let slaves = boundary.rows.iter().map(|r| r.slave.0);
    let mut temperature: Vec<Temperature> = (0..n)
        .map(|node| fixed.get(&node).copied().unwrap_or_default())
        .collect();
    if n_free > 0 {
        let k_ff = SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &triplets)
            .map_err(|e| Error::Singular {
                detail: format!("{e:?}"),
            })?;
        let llt = k_ff.sp_cholesky(Side::Lower).map_err(|e| Error::Singular {
            detail: format!("{e:?}"),
        })?;
        llt.solve_in_place(rhs.as_mut());
        match &reduction {
            // Every node, the slaves too, from the free solution.
            Some(red) => {
                let x: Vec<f64> = (0..n_free).map(|i| rhs[(i, 0)]).collect();
                for (t, v) in temperature.iter_mut().zip(red.expand(&x)) {
                    *t = Temperature::new(v);
                }
            }
            None => {
                for (node, e) in eq.iter().enumerate() {
                    if let &Some(i) = e {
                        temperature[node] = Temperature::new(rhs[(i, 0)]);
                    }
                }
            }
        }
    }

    for (t, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for (&m, [a, b]) in mids
            .iter()
            .zip([[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]])
        {
            temperature[m] =
                Temperature::new(0.5 * (temperature[t[a]].value() + temperature[t[b]].value()));
        }
    }

    let mut reaction: BTreeMap<usize, f64> = fixed
        .keys()
        .copied()
        .filter(|&node| !is_mid[node])
        .chain(robin.iter().flat_map(|&(_, t, _)| t))
        .chain(flux_in.iter().flat_map(|per_node| per_node.keys().copied()))
        .chain(slaves)
        .map(|node| (node, -load[node]))
        .collect();
    for (nodes, ke) in &elements {
        let m = nodes.len();
        for (a, na) in nodes.iter().enumerate() {
            if let Some(r) = reaction.get_mut(na) {
                *r += (0..m)
                    .map(|b| ke[a * m + b] * temperature[nodes[b]].value())
                    .sum::<f64>();
            }
        }
    }
    // A joint is inside the body: its flow at a fixed, convective or flux node is part of what the
    // outside supplies there, as the conduction matrix's is.
    for (nodes, ke) in &joined {
        let m = nodes.len();
        for (a, na) in nodes.iter().enumerate() {
            if let Some(r) = reaction.get_mut(na) {
                *r += (0..m)
                    .map(|b| ke[a * m + b] * temperature[nodes[b]].value())
                    .sum::<f64>();
            }
        }
    }
    // A slave's residual is its masters' heat: T_s = Σ c T_i makes `K T − f` on the free solution
    // `Tᵀ (K T − f)`, the slave's share `c r_s` added to each master that holds a reaction and the slave
    // left with none (ADR-0079).
    for row in boundary.rows {
        let moved = reaction.remove(&row.slave.0).unwrap_or_default();
        for &((master, _), c) in &row.terms {
            if let Some(r) = reaction.get_mut(&master) {
                *r += c * moved;
            }
        }
    }
    let mut convective = vec![BTreeMap::<usize, f64>::new(); convection.len()];
    for &(i, t, ha) in &robin {
        let t_inf = convection[i].t_inf.value();
        for (a, &na) in t.iter().enumerate() {
            let h_t: f64 = (0..3)
                .map(|b| robin_ab(ha, a, b) * temperature[t[b]].value())
                .sum();
            *convective[i].entry(na).or_default() += ha * t_inf / 3.0 - h_t;
        }
    }
    Ok(Conduction {
        temperature,
        reaction: reaction
            .into_iter()
            .map(|(node, r)| (node, HeatFlow::new(r)))
            .collect(),
        convective: convective
            .into_iter()
            .map(|face| {
                face.into_iter()
                    .map(|(node, q)| (node, HeatFlow::new(q)))
                    .collect()
            })
            .collect(),
        flux: flux_in
            .into_iter()
            .map(|face| {
                face.into_iter()
                    .map(|(node, q)| (node, HeatFlow::new(q)))
                    .collect()
            })
            .collect(),
    })
}

/// A hex, wedge or pyramid by quadrature: returns its row-major `k ∫ ∇Nᵀ ∇N dV` (`N × N`, k in W/(m·K), coordinates in
/// m) and adds the consistent source load `∫ N_i q dV` to `load`. `points` and `weights` are the element's
/// rule on its reference cell (weights summing to the reference volume), `shape` and `dshape` its shape
/// functions and their reference gradients. A cell whose Jacobian is not positive at a point is
/// [`Error::Singular`].
#[allow(clippy::too_many_arguments)]
fn quadrature_cell<const N: usize>(
    nodes: &[usize; N],
    xyz: &[tet4::Xyz],
    k: f64,
    source: &[HeatGeneration],
    load: &mut [f64],
    points: &[[f64; 3]],
    weights: &[f64],
    shape: fn([f64; 3]) -> [f64; N],
    dshape: fn([f64; 3]) -> [[f64; 3]; N],
) -> Result<Vec<f64>, Error> {
    let x = nodes.map(|i| xyz[i]);
    let q = nodes.map(|i| source[i].value());
    let mut ke = vec![0.0; N * N];
    for (&r, &w) in points.iter().zip(weights) {
        let (det, g) = hex8::jacobian_gradients(&x, &dshape(r)).ok_or_else(|| Error::Singular {
            detail: format!("cell {nodes:?} has a non-positive Jacobian"),
        })?;
        let n = shape(r);
        let q_r: f64 = n.iter().zip(&q).map(|(n, q)| n * q).sum();
        for a in 0..N {
            load[nodes[a]] += w * det * n[a] * q_r;
            for b in 0..N {
                ke[a * N + b] +=
                    w * det * k * g[a].iter().zip(&g[b]).map(|(u, v)| u * v).sum::<f64>();
            }
        }
    }
    Ok(ke)
}

/// The area of `triangles`, corner node indices of `mesh`: the sum of each triangle's area, as the conduction
/// assembly takes a face's area for convection and flux.
pub fn face_area(mesh: &VolumeMesh, triangles: &[[usize; 3]]) -> Area {
    let xyz = |n: usize| {
        let p = mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    Area::new(triangles.iter().map(|t| triangle_area(t.map(xyz))).sum())
}

/// Area of the triangle `x` (m² for `x` in m, mm² for `x` in mm).
fn triangle_area(x: [tet4::Xyz; 3]) -> f64 {
    let [u, v] = [1, 2].map(|i| [0, 1, 2].map(|c| x[i][c] - x[0][c]));
    let w = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    0.5 * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{HeatFlux, HeatTransferCoeff, Length, Point3};
    use rumi_predicates::{Orientation, orient3d};

    /// Given one cube of side 2 mm; when the area of its x = 0 end, as two triangles of nodes `(0, j, k)`, is taken;
    /// then it is 4 mm², and that of no triangles is zero.
    /// oracle: closed-form a square of side 2 mm has area 4 mm²
    #[test]
    fn face_area_is_the_sum_of_its_triangles() {
        let mesh = stacked_cubes(1, 2.0);
        // Node (i, j, k) is (2 k + j) 2 + i.
        let end = [[0, 2, 6], [0, 6, 4]];
        assert_eq!(face_area(&mesh, &end).value(), 4.0);
        assert_eq!(face_area(&mesh, &[]).value(), 0.0);
    }

    /// `nx` cubes of side `side` mm stacked along x from the origin, each split into the 6 Kuhn tets along its (0,0,0)-(1,1,1)
    /// diagonal and made positive. Node `(i, j, k)` is `(k · 2 + j) (nx + 1) + i`.
    fn stacked_cubes(nx: usize, side: f64) -> VolumeMesh {
        let node = |i: usize, j: usize, k: usize| (k * 2 + j) * (nx + 1) + i;
        let mut nodes = Vec::new();
        for k in 0..=1 {
            for j in 0..=1 {
                for i in 0..=nx {
                    nodes.push(Point3 {
                        x: Length::new(i as f64 * side),
                        y: Length::new(j as f64 * side),
                        z: Length::new(k as f64 * side),
                    });
                }
            }
        }
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut tets = Vec::new();
        for i in 0..nx {
            for perm in perms {
                let mut c = [i, 0, 0];
                let mut tet = [node(i, 0, 0); 4];
                for (step, &a) in perm.iter().enumerate() {
                    c[a] += 1;
                    tet[step + 1] = node(c[0], c[1], c[2]);
                }
                let o =
                    |t: [usize; 4]| orient3d(nodes[t[0]], nodes[t[1]], nodes[t[2]], nodes[t[3]]);
                if o(tet) == Orientation::Negative {
                    tet.swap(2, 3);
                }
                assert_eq!(o(tet), Orientation::Positive);
                tets.push(tet);
            }
        }
        VolumeMesh {
            nodes,
            tets,
            ..Default::default()
        }
    }

    /// The tet faces that belong to one tet only: the mesh's boundary triangles.
    fn boundary_triangles(mesh: &VolumeMesh) -> Vec<[usize; 3]> {
        let mut count: BTreeMap<[usize; 3], usize> = BTreeMap::new();
        for t in &mesh.tets {
            for skip in 0..4 {
                let mut f = [0; 3];
                let mut m = 0;
                for (a, &n) in t.iter().enumerate() {
                    if a != skip {
                        f[m] = n;
                        m += 1;
                    }
                }
                f.sort_unstable();
                *count.entry(f).or_default() += 1;
            }
        }
        count
            .into_iter()
            .filter(|&(_, c)| c == 1)
            .map(|(f, _)| f)
            .collect()
    }

    #[test]
    fn convective_wall_matches_closed_form() {
        // Plane wall of length L = 1 mm along x: T0 fixed on x = 0, h to T∞ on x = L, insulated
        // elsewhere. T is linear with T(L) = (k T0/L + h T∞)/(k/L + h) (Incropera, ch. 3). Tet4 holds a
        // linear field and the consistent Robin term integrates h T v exactly, so only round-off remains.
        let side_mm = 0.5;
        let mesh = stacked_cubes(2, side_mm);
        let (k, h, t0, t_inf) = (1.0, 1000.0, 400.0, 300.0);
        let l_mm = 1.0;
        let l_m = Length::new(l_mm).m();
        let t_l = (k * t0 / l_m + h * t_inf) / (k / l_m + h);
        // The node coordinates are multiples of 0.5 mm, exact in binary, so x compares exactly.
        let on = |n: usize, x: f64| mesh.nodes[n].x.value() == x;
        let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter(|&n| on(n, 0.0))
            .map(|n| (n, Temperature::new(t0)))
            .collect();
        let face = ConvectiveFace {
            triangles: boundary_triangles(&mesh)
                .into_iter()
                .filter(|f| f.iter().all(|&n| on(n, l_mm)))
                .collect(),
            h: HeatTransferCoeff::new(h),
            t_inf: Temperature::new(t_inf),
        };
        assert_eq!(face.triangles.len(), 2);
        let sol = solve_conduction_with(
            &mesh,
            &vec![Conductivity::new(k); mesh.tets.len()],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
            std::slice::from_ref(&face),
        )
        .expect("solve");
        for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
            let want = t0 + (t_l - t0) * p.x.value() / l_mm;
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
        // Q = k A (T0 − T(L)) / L enters at x = 0 and leaves by convection at x = L.
        let area_m2 = Length::new(side_mm).m().powi(2);
        let want_q = k * area_m2 * (t0 - t_l) / l_m;
        let q = |x: f64| -> f64 {
            sol.reaction
                .iter()
                .filter(|&(&n, _)| on(n, x))
                .map(|(_, r)| r.value())
                .sum()
        };
        let rel = crate::tolerances::HEAT_FLOW_REL;
        assert!(
            (q(0.0) - want_q).abs() <= rel * want_q,
            "Q in = {} W, want {want_q} W",
            q(0.0)
        );
        assert!(
            (q(l_mm) + want_q).abs() <= rel * want_q,
            "Q conv = {} W, want {} W",
            q(l_mm),
            -want_q
        );
    }

    #[test]
    fn convective_flow_is_the_robin_flux() {
        // #175's set-up: node 0 fixed at 400 K and on the convective triangle [0, 1, 2], with a source.
        // T is linear on the triangle, so the consistent Robin terms integrate h (T∞ − T) exactly: the
        // face's flow is h·A·(T∞ − T̄), T̄ the mean of its three nodal temperatures, and its flow at node a
        // is h·A·(T∞/3 − (2 T_a + Σ_{b≠a} T_b)/12). Neither holds the fixed node's flow.
        let mesh = crate::one_tet();
        let (h, t_inf) = (1000.0, 300.0);
        let tri = [0, 1, 2];
        let face = ConvectiveFace {
            triangles: vec![tri],
            h: HeatTransferCoeff::new(h),
            t_inf: Temperature::new(t_inf),
        };
        let sol = solve_conduction_with(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::new(1e8); 4],
            &BTreeMap::from([(0, Temperature::new(400.0))]),
            std::slice::from_ref(&face),
        )
        .expect("solve");
        assert_eq!(sol.convective.len(), 1);
        let t = tri.map(|n| sol.temperature[n].value());
        let ha = h * Length::new(1.0).m().powi(2) / 2.0;
        let rel = crate::tolerances::HEAT_FLOW_REL;
        for (a, n) in tri.into_iter().enumerate() {
            let want = ha * (t_inf / 3.0 - (t[0] + t[1] + t[2] + t[a]) / 12.0);
            let got = sol.convective[0].get(&n).map(|q| q.value());
            assert!(
                got.is_some_and(|got| (got - want).abs() <= rel * want.abs()),
                "node {n}: flow {got:?} W, want {want} W"
            );
        }
        let want = ha * (t_inf - (t[0] + t[1] + t[2]) / 3.0);
        let got: f64 = sol.convective[0].values().map(|q| q.value()).sum();
        assert!(
            (got - want).abs() <= rel * want.abs(),
            "face flow {got} W, want {want} W"
        );
    }

    #[test]
    fn tet10_mesh_linear_t_at_every_node() {
        // oracle: closed-form. A bar of length L with T0 fixed at x = 0 and T1 at x = L, insulated
        // elsewhere, has T = T0 + (T1 - T0) x / L. Tet4 on the corners holds it exactly and a mid-edge
        // node takes its edge's mean, which a linear T makes the value at the node itself.
        let (side_mm, t0, t1) = (0.5, 400.0, 300.0);
        let l_mm = 1.0;
        let mesh = crate::promote_tet10(stacked_cubes(2, side_mm));
        let corners = 12;
        assert!(mesh.nodes.len() > corners);
        let on = |n: usize, x: f64| mesh.nodes[n].x.value() == x;
        let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter_map(|n| {
                if on(n, 0.0) {
                    Some((n, Temperature::new(t0)))
                } else if on(n, l_mm) {
                    Some((n, Temperature::new(t1)))
                } else {
                    None
                }
            })
            .collect();
        let sol = solve_conduction(
            &mesh,
            &vec![Conductivity::new(1.0); mesh.tets.len()],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
        )
        .expect("solve");
        for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
            let want = t0 + (t1 - t0) * p.x.value() / l_mm;
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
        assert!(
            sol.reaction.keys().all(|&n| n < corners),
            "reactions stay on corners: {:?}",
            sol.reaction.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn convection_alone_holds_a_part() {
        let mesh = stacked_cubes(2, 0.5);
        let t_inf = 293.15;
        let face = ConvectiveFace {
            triangles: boundary_triangles(&mesh),
            h: HeatTransferCoeff::new(10.0),
            t_inf: Temperature::new(t_inf),
        };
        let sol = solve_conduction_with(
            &mesh,
            &vec![Conductivity::new(1.0); mesh.tets.len()],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &BTreeMap::new(),
            &[face],
        )
        .expect("solve");
        for (n, t) in sol.temperature.iter().enumerate() {
            assert!(
                (t.value() - t_inf).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {t_inf} K",
                t.value()
            );
        }
    }

    #[test]
    fn end_flux_gives_the_linear_profile_and_balances() {
        // oracle: closed-form a wall of length L with T0 fixed on x = 0 and the flux q'' into x = L,
        // insulated elsewhere: T = T0 + q'' x / k (Incropera and DeWitt, the plane wall). Linear, so Tet4
        // holds it to round-off; all the heat leaves at x = 0, Q = −q'' A.
        let side_mm = 0.5;
        let mesh = stacked_cubes(2, side_mm);
        let (k, q_flux, t0) = (2.0, 4.0e4, 300.0);
        let l_mm = 1.0;
        let on = |n: usize, x: f64| mesh.nodes[n].x.value() == x;
        let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter(|&n| on(n, 0.0))
            .map(|n| (n, Temperature::new(t0)))
            .collect();
        let face = FluxFace {
            triangles: boundary_triangles(&mesh)
                .into_iter()
                .filter(|f| f.iter().all(|&n| on(n, l_mm)))
                .collect(),
            q: HeatFlux::new(q_flux),
        };
        assert_eq!(face.triangles.len(), 2);
        let sol = solve_conduction_loaded(
            &mesh,
            &vec![Conductivity::new(k); mesh.tets.len()],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
            &[],
            std::slice::from_ref(&face),
        )
        .expect("solve");
        for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
            let want = t0 + q_flux * p.x.m() / k;
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
        let want_q = q_flux * Length::new(side_mm).m().powi(2);
        let rel = crate::tolerances::HEAT_FLOW_REL;
        let at = |x: f64| -> f64 {
            sol.reaction
                .iter()
                .filter(|&(&n, _)| on(n, x))
                .map(|(_, r)| r.value())
                .sum()
        };
        assert!(
            (at(0.0) + want_q).abs() <= rel * want_q,
            "Q at x = 0: {} W, want {} W",
            at(0.0),
            -want_q
        );
        // The flux nodes are in `reaction` with the heat the flux puts in, and `flux` holds the same.
        assert!(
            (at(l_mm) - want_q).abs() <= rel * want_q,
            "Q at x = L: {} W",
            at(l_mm)
        );
        assert_eq!(sol.flux.len(), 1);
        let put_in: f64 = sol.flux[0].values().map(|q| q.value()).sum();
        assert!(
            (put_in - want_q).abs() <= rel * want_q,
            "flux in {put_in} W"
        );
        let total: f64 = sol.reaction.values().map(|r| r.value()).sum();
        assert!(total.abs() <= rel * want_q, "reactions sum to {total} W");
    }

    #[test]
    fn fixed_convective_flux_and_source_balance() {
        // oracle: property the steady energy balance. With the fixed flow of a fixed node taken as its
        // reaction less the convective and flux flows there: fixed flows + convective flows + flux in +
        // heat generated = 0, and the reactions alone sum to minus the heat generated. Node 0 is fixed and
        // lies on both the convective triangle [0, 1, 2] and the flux triangle [0, 1, 3]; the source is
        // uniform, so the heat generated is q V with V = 1/6 mm³.
        let mesh = crate::one_tet();
        let (q_gen, q_flux) = (1.0e8, -3.0e4);
        let convective = ConvectiveFace {
            triangles: vec![[0, 1, 2]],
            h: HeatTransferCoeff::new(1000.0),
            t_inf: Temperature::new(300.0),
        };
        let flux = FluxFace {
            triangles: vec![[0, 1, 3]],
            q: HeatFlux::new(q_flux),
        };
        let sol = solve_conduction_loaded(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::new(q_gen); 4],
            &BTreeMap::from([(0, Temperature::new(400.0))]),
            std::slice::from_ref(&convective),
            std::slice::from_ref(&flux),
        )
        .expect("solve");
        let generated = q_gen * Length::new(1.0).m().powi(3) / 6.0;
        let area = Length::new(1.0).m().powi(2) / 2.0;
        let rel = crate::tolerances::HEAT_FLOW_REL;
        let flux_in: f64 = sol.flux[0].values().map(|q| q.value()).sum();
        assert!(
            (flux_in - q_flux * area).abs() <= rel * (q_flux * area).abs(),
            "flux in {flux_in} W, want {} W",
            q_flux * area
        );
        for n in [0, 1, 3] {
            let got = sol.flux[0][&n].value();
            let want = q_flux * area / 3.0;
            assert!((got - want).abs() <= rel * want.abs(), "node {n}: {got} W");
        }
        let reactions: f64 = sol.reaction.values().map(|r| r.value()).sum();
        assert!(
            (reactions + generated).abs() <= rel * generated,
            "reactions sum to {reactions} W, want {} W",
            -generated
        );
        let convective_in: f64 = sol.convective[0].values().map(|q| q.value()).sum();
        let fixed_flow =
            sol.reaction[&0].value() - sol.convective[0][&0].value() - sol.flux[0][&0].value();
        let balance = fixed_flow + convective_in + flux_in + generated;
        assert!(
            balance.abs() <= rel * generated,
            "fixed {fixed_flow} + convective {convective_in} + flux {flux_in} + generated \
             {generated} = {balance} W"
        );
        // A free node of the flux triangle that is not convective: its reaction is its flux load.
        let (got, want) = (sol.reaction[&3].value(), q_flux * area / 3.0);
        assert!(
            (got - want).abs() <= rel * want.abs(),
            "node 3: reaction {got} W, its flux load {want} W"
        );
    }

    #[test]
    fn flux_alone_holds_no_level() {
        // oracle: property a Neumann condition fixes the temperature up to a constant, so a part with a
        // flux and neither a fixed node nor a convective face is singular.
        let mesh = crate::one_tet();
        let flux = FluxFace {
            triangles: vec![[0, 1, 2]],
            q: HeatFlux::new(1.0),
        };
        let r = solve_conduction_loaded(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::default(); 4],
            &BTreeMap::new(),
            &[],
            &[flux],
        );
        assert!(matches!(r, Err(Error::Singular { .. })), "{r:?}");
    }

    #[test]
    fn flux_triangle_off_the_mesh_is_an_error() {
        let mesh = crate::one_tet();
        let flux = FluxFace {
            triangles: vec![[0, 1, 4]],
            q: HeatFlux::new(1.0),
        };
        let r = solve_conduction_loaded(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::default(); 4],
            &BTreeMap::from([(0, Temperature::new(300.0))]),
            &[],
            &[flux],
        );
        assert_eq!(r, Err(Error::NodeOutOfRange { node: 4, nodes: 4 }));
    }

    #[test]
    fn wrong_length_conductivity_is_an_error() {
        let mesh = crate::one_tet();
        let source = vec![HeatGeneration::new(0.0); 4];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::SourceLength { len: 2, nodes: 1 })
        );
    }

    #[test]
    fn wrong_length_source_is_an_error() {
        let mesh = crate::one_tet();
        let source = vec![HeatGeneration::new(0.0); 3];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0)], &source, &fixed),
            Err(Error::SourceLength { len: 3, nodes: 4 })
        );
    }

    #[test]
    fn tet10_mids_length_mismatch_is_an_error() {
        // oracle: spec ADR-0024, tet_mids parallel to tets (as solve_elastic checks)
        let mut mesh = crate::promote_tet10(crate::one_tet());
        mesh.tets.push(mesh.tets[0]);
        assert_eq!(mesh.tet_mids.len(), 1);
        let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction_with(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed, &[]),
            Err(Error::SourceLength { len: 1, nodes: 2 })
        );
    }

    /// Unit-side (1 mm) bricks stacked along z (`layers` of them) as hexes, or as `2 · layers` wedges (each
    /// unit square split along its diagonal). Layer `l`'s four corners are nodes `4 l .. 4 l + 4`.
    fn column(layers: usize, wedges: bool) -> VolumeMesh {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let nodes = (0..=layers)
            .flat_map(|l| corners.map(|(x, y)| p(x, y, l as f64)))
            .collect();
        let mut mesh = VolumeMesh {
            nodes,
            ..Default::default()
        };
        for l in 0..layers {
            let (b, t) = (4 * l, 4 * (l + 1));
            if wedges {
                mesh.wedges.push([b, b + 1, b + 2, t, t + 1, t + 2]);
                mesh.wedges.push([b, b + 2, b + 3, t, t + 2, t + 3]);
            } else {
                mesh.hexes
                    .push([b, b + 1, b + 2, b + 3, t, t + 1, t + 2, t + 3]);
            }
        }
        mesh
    }

    /// Oracle: closed form. A bar with T0 on its bottom and T1 on its top, insulated elsewhere, has T
    /// linear in z; the trilinear and linear-wedge fields hold it exactly.
    fn linear_t(mesh: &VolumeMesh, layers: usize) {
        let (t0, t1) = (400.0, 300.0);
        let top = 4 * layers;
        let fixed: BTreeMap<usize, Temperature> = (0..4)
            .map(|n| (n, Temperature::new(t0)))
            .chain((top..top + 4).map(|n| (n, Temperature::new(t1))))
            .collect();
        let cells = mesh.hexes.len() + mesh.wedges.len();
        let sol = solve_conduction(
            mesh,
            &vec![Conductivity::new(1.0); cells],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
        )
        .expect("solve");
        for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
            let want = t0 + (t1 - t0) * p.z.value() / layers as f64;
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
    }

    /// Behaviour (CR #3448): on a column of a hex or a wedge with a source that varies with x, the default
    /// [`ConductionOptions`] give `solve_conduction_constrained`'s and `solve_conduction`'s result to the
    /// bit; `Integration::Calculix` changes the wedge's and leaves the hex's to the bit.
    /// oracle: reference the existing entry points
    #[test]
    fn default_conduction_options_are_today_to_the_bit() {
        for wedges in [false, true] {
            let mesh = column(1, wedges);
            let k = vec![
                Conductivity::new(2.0);
                mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len()
            ];
            let source: Vec<HeatGeneration> = mesh
                .nodes
                .iter()
                .map(|p| HeatGeneration::new(1e6 * (1.0 + p.x.value())))
                .collect();
            let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
            let solve = |o: &ConductionOptions| {
                solve_conduction_options(&mesh, &k, &source, &fixed, &[], &[], &[], &[], o)
                    .expect("options")
            };
            let mut options = ConductionOptions::default();
            let off = solve(&options);
            let constrained =
                solve_conduction_constrained(&mesh, &k, &source, &fixed, &[], &[], &[], &[])
                    .expect("constrained");
            assert_eq!(off, constrained);
            let plain = solve_conduction(&mesh, &k, &source, &fixed).expect("plain");
            assert_eq!(off, plain);
            options.integration = Integration::Calculix;
            assert_eq!(solve(&options) != off, wedges, "wedges {wedges}");
        }
    }

    #[test]
    fn one_hex_linear_t() {
        linear_t(&column(2, false), 2);
    }

    #[test]
    fn one_wedge_linear_t() {
        linear_t(&column(2, true), 2);
    }

    #[test]
    fn cell_count_mismatch_is_source_length() {
        // oracle: spec ADR-0058, `k` one value per cell (tets, hexes, wedges).
        let mesh = column(1, false);
        let source = vec![HeatGeneration::default(); 8];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::SourceLength { len: 2, nodes: 1 })
        );
    }

    #[test]
    fn hex_reactions_sum_to_minus_source() {
        // oracle: closed form, the reactions sum to -∫ q dV; a 1 mm cube is 1e-9 m³.
        let mesh = column(1, false);
        let q = 1e6;
        let fixed: BTreeMap<usize, Temperature> =
            (0..4).map(|n| (n, Temperature::new(300.0))).collect();
        let sol = solve_conduction(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::new(q); 8],
            &fixed,
        )
        .expect("solve");
        let sum: f64 = sol.reaction.values().map(|r| r.value()).sum();
        let want = -q * 1e-9;
        assert!(
            (sum - want).abs() <= crate::tolerances::HEAT_FLOW_REL * want.abs(),
            "Σ reaction = {sum} W, want {want} W"
        );
    }

    #[test]
    fn mixed_tet_hex_wedge_series_bar() {
        // oracle: closed form. A bar of 1 mm² section, T0 = 400 K at x = 0 and T1 = 300 K at its far end,
        // insulated elsewhere: heat Q = (T0 - T1) / Σ R with R = L / (k A) and T piecewise linear.
        // Series: a tet segment (k = 2) then two wedges (k = 0.5), each 1 mm, the tets' end face split along
        // the same diagonal as the wedges' end triangles so the interface nodes take equal shares. A hex
        // cannot meet a triangle-faced cell in a straight series bar (its face shares are 1/4, theirs are
        // 1/3 and 1/6), so the hex (k = 5) is a separate 1 mm bar in the same mesh, at y = 2 mm.
        let mut mesh = stacked_cubes(2, 1.0);
        mesh.tets.truncate(6);
        // stacked_cubes indexes node (i, j, k) as (k · 2 + j) · 3 + i, with (j, k) the section in (y, z).
        let n = |i: usize, j: usize, k: usize| (k * 2 + j) * 3 + i;
        let ring = |i: usize| [n(i, 0, 0), n(i, 1, 0), n(i, 1, 1), n(i, 0, 1)];
        let (a, b) = (ring(1), ring(2));
        mesh.wedges.push([a[0], a[1], a[2], b[0], b[1], b[2]]);
        mesh.wedges.push([a[0], a[2], a[3], b[0], b[2], b[3]]);
        let hex_base = mesh.nodes.len();
        for (x, y, z) in [
            (0.0, 2.0, 0.0),
            (1.0, 2.0, 0.0),
            (1.0, 3.0, 0.0),
            (0.0, 3.0, 0.0),
            (0.0, 2.0, 1.0),
            (1.0, 2.0, 1.0),
            (1.0, 3.0, 1.0),
            (0.0, 3.0, 1.0),
        ] {
            mesh.nodes.push(Point3 {
                x: Length::new(x),
                y: Length::new(y),
                z: Length::new(z),
            });
        }
        // Bottom face (z = 0) runs (0,0), (1,0), (1,1), (0,1) in (x, y), counter-clockwise from above.
        mesh.hexes.push(std::array::from_fn(|i| hex_base + i));
        let ks = [2.0, 5.0, 0.5];
        let k: Vec<Conductivity> = [ks[0]; 6]
            .into_iter()
            .chain([ks[1]])
            .chain([ks[2]; 2])
            .map(Conductivity::new)
            .collect();
        let (t0, t1) = (400.0, 300.0);
        let (x_of, in_hex) = (|n: usize| mesh.nodes[n].x.value(), |n: usize| n >= hex_base);
        let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter_map(|n| match (in_hex(n), x_of(n)) {
                (_, 0.0) => Some((n, Temperature::new(t0))),
                (false, 2.0) => Some((n, Temperature::new(t1))),
                (true, 1.0) => Some((n, Temperature::new(t1))),
                _ => None,
            })
            .collect();
        let sol = solve_conduction(
            &mesh,
            &k,
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
        )
        .expect("solve");
        let (l_m, a_m2) = (1e-3, 1e-6);
        let r_series = [ks[0], ks[2]].map(|k| l_m / (k * a_m2));
        let q_series = (t0 - t1) / r_series.iter().sum::<f64>();
        let q_hex = ks[1] * a_m2 * (t0 - t1) / l_m;
        for (n, t) in sol.temperature.iter().enumerate() {
            let x = x_of(n);
            let want = if in_hex(n) {
                t0 - (t0 - t1) * x
            } else if x <= 1.0 {
                t0 - q_series * r_series[0] * x
            } else {
                t0 - q_series * (r_series[0] + r_series[1] * (x - 1.0))
            };
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
        let q_in = |hex: bool| -> f64 {
            sol.reaction
                .iter()
                .filter(|&(&n, _)| x_of(n) == 0.0 && in_hex(n) == hex)
                .map(|(_, r)| r.value())
                .sum()
        };
        for (got, want) in [(q_in(false), q_series), (q_in(true), q_hex)] {
            assert!(
                (got - want).abs() <= crate::tolerances::HEAT_FLOW_REL * want,
                "Q in = {got} W, want {want} W"
            );
        }
    }

    #[test]
    fn hex_node_in_tet_mids_is_an_error() {
        let mut mesh = crate::promote_tet10(crate::one_tet());
        // Node 4 is the first tet's first mid-edge node.
        mesh.hexes.push([0, 1, 2, 3, 4, 5, 6, 7]);
        let source = vec![HeatGeneration::default(); mesh.nodes.len()];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::MidNodeInCell { node: 4 })
        );
    }

    #[test]
    fn a_mid_edge_row_is_refused() {
        let mesh = crate::promote_tet10(crate::one_tet());
        let source = vec![HeatGeneration::default(); mesh.nodes.len()];
        let fixed = BTreeMap::from([(1, Temperature::new(300.0))]);
        let row = |slave: usize, master: usize| Constraint {
            slave: (slave, 0),
            terms: vec![((master, 0), 1.0)],
            gap: None,
            b: 0.0,
        };
        // Node 4 is the first tet's first mid-edge node: once as the master, once as the slave.
        for (rows, first) in [(vec![row(0, 4)], 0), (vec![row(2, 1), row(4, 3)], 1)] {
            let got = solve_conduction_constrained(
                &mesh,
                &[Conductivity::new(1.0)],
                &source,
                &fixed,
                &[],
                &[],
                &[],
                &rows,
            );
            match got {
                Err(Error::Constraint {
                    first: f, detail, ..
                }) => {
                    assert_eq!(f, first);
                    assert!(detail.contains("mid-edge node"), "{detail}");
                }
                other => panic!("want a mid-edge refusal, got {other:?}"),
            }
        }
    }

    /// The two-cube bar of the constraint tests, merged: x = 0 fixed at 400 K and node 1 (the middle
    /// plane's corner) at 360 K, a convective end at x = 1 mm and a source that varies with x.
    fn tied_case() -> (
        VolumeMesh,
        BTreeMap<usize, Temperature>,
        ConvectiveFace,
        Vec<HeatGeneration>,
    ) {
        let mesh = stacked_cubes(2, 0.5);
        let on = |n: usize, x: f64| mesh.nodes[n].x.value() == x;
        let mut fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter(|&n| on(n, 0.0))
            .map(|n| (n, Temperature::new(400.0)))
            .collect();
        fixed.insert(1, Temperature::new(360.0));
        let face = ConvectiveFace {
            triangles: boundary_triangles(&mesh)
                .into_iter()
                .filter(|f| f.iter().all(|&n| on(n, 1.0)))
                .collect(),
            h: HeatTransferCoeff::new(1000.0),
            t_inf: Temperature::new(300.0),
        };
        let source = mesh
            .nodes
            .iter()
            .map(|p| HeatGeneration::new(1e6 * (1.0 + p.x.value())))
            .collect();
        (mesh, fixed, face, source)
    }

    /// Given a merged bar with a fixed node, a convective end and a source; when it is solved through
    /// `solve_conduction_constrained` with no rows; then the temperatures and reactions are those
    /// `solve_conduction_with` gave before it existed, to the bit.
    /// oracle: reference the bits `solve_conduction_with` gave at e21aea72, before this entry existed
    #[test]
    fn no_rows_is_today_to_the_bit() {
        let (mesh, fixed, face, source) = tied_case();
        let k = vec![Conductivity::new(2.0); mesh.tets.len()];
        let faces = std::slice::from_ref(&face);
        let want = solve_conduction_with(&mesh, &k, &source, &fixed, faces).expect("with");
        let got = solve_conduction_constrained(&mesh, &k, &source, &fixed, faces, &[], &[], &[])
            .expect("constrained");
        assert_eq!(got, want);
        let bits: Vec<f64> = got
            .temperature
            .iter()
            .map(|t| t.value())
            .chain(got.reaction.values().map(|r| r.value()))
            .collect();
        assert_eq!(bits, GOLDEN_NO_ROWS);
    }

    /// Given the merged bar, and the same bar split at its middle plane (the plane's four corners copied
    /// for the second cube's tets, each copy the slave of its original in one row, node 1 held at 360 K);
    /// when both are solved; then every temperature, the copies' too, and every reaction (the held master's
    /// carrying the tied plane's flow, the slaves' none) agree within `MPC_ROUND_OFF_REL`.
    /// oracle: reference the shared-node solve of the same bar
    #[test]
    fn split_tets_tied_equal_shared() {
        let (merged, fixed, face, source) = tied_case();
        let mut split = merged.clone();
        let plane = [1usize, 4, 7, 10];
        let copy = |n: usize| plane.iter().position(|&p| p == n).map(|i| 12 + i);
        for _ in 0..4 {
            let p = split.nodes[plane[split.nodes.len() - 12]];
            split.nodes.push(p);
        }
        for t in &mut split.tets[6..] {
            for n in t.iter_mut() {
                *n = copy(*n).unwrap_or(*n);
            }
        }
        let mut source16 = source.clone();
        source16.extend(plane.map(|n| source[n]));
        let rows: Vec<Constraint> = plane
            .iter()
            .enumerate()
            .map(|(i, &n)| Constraint {
                slave: (12 + i, 0),
                terms: vec![((n, 0), 1.0)],
                gap: None,
                b: 0.0,
            })
            .collect();
        let faces = std::slice::from_ref(&face);
        let k = |m: &VolumeMesh| vec![Conductivity::new(2.0); m.tets.len()];
        let want =
            solve_conduction_with(&merged, &k(&merged), &source, &fixed, faces).expect("merged");
        let got = solve_conduction_constrained(
            &split,
            &k(&split),
            &source16,
            &fixed,
            faces,
            &[],
            &[],
            &rows,
        )
        .expect("split");
        let rel = rumi_core::tolerance::MPC_ROUND_OFF_REL.ratio().value();
        let tscale = want
            .temperature
            .iter()
            .map(|t| t.value().abs())
            .fold(0.0, f64::max);
        for (n, w) in want.temperature.iter().enumerate() {
            assert!(
                (got.temperature[n].value() - w.value()).abs() <= rel * tscale,
                "node {n}"
            );
            if let Some(i) = plane.iter().position(|&p| p == n) {
                let d = (got.temperature[12 + i].value() - w.value()).abs();
                assert!(d <= rel * tscale, "slave of {n}: {d}");
            }
        }
        assert_eq!(
            got.reaction.keys().collect::<Vec<_>>(),
            want.reaction.keys().collect::<Vec<_>>(),
            "slaves hold no reaction"
        );
        let qscale = want
            .reaction
            .values()
            .map(|q| q.value().abs())
            .fold(0.0, f64::max);
        assert!(qscale > 0.0);
        for (n, w) in &want.reaction {
            let d = (got.reaction[n].value() - w.value()).abs();
            assert!(d <= rel * qscale, "reaction at {n}: {d} of {qscale}");
        }
        // The held master carries the plane's flow: without moving it would miss by a large part.
        let r1 = want.reaction[&1].value();
        assert!(r1.abs() > 1e-3 * qscale);
    }

    const GOLDEN_NO_ROWS: [f64; 21] = [
        400.0,
        360.0,
        350.7738203188521,
        400.0,
        369.16842380611456,
        354.77695371024913,
        400.0,
        369.1684238061146,
        354.7769537102491,
        400.0,
        372.7943122462225,
        356.29441481276854,
        0.013295833333333323,
        -0.0194940722457319,
        -0.004429562690848337,
        0.00512661686564757,
        -0.0022564806515845332,
        0.005126616865647563,
        -0.002256480651584561,
        0.009057104251259163,
        -0.004544575076138347,
    ];
}
