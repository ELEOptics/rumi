# rumi-fem

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

In-house Tet4 finite elements (ADR-0006), plus Tet10 for elasticity (plan #472, ADR-0024). Steady conduction
and linear elasticity with thermal strain; conduction is Tet4, Hex8, Wedge6 and Pyramid5 (plan #2980, ADR-0058, ADR-0106; elasticity on hexes, wedges and pyramids: `solve_elastic_with`): on a Tet10 mesh (`tet_mids` non-empty) it
solves Tet4 on the corner nodes and sets each mid-edge node to the mean of its edge's two corners, and
`reaction` and `convective` stay on corners.

Pyramids (ADR-0106): steady conduction takes them (`src/pyramid5.rs`: the Hex8 with its four top nodes at the
apex, their shape functions summed, under the hex's 2×2×2 rule; linear on each triangle, bilinear on the base).
The isotropic elastic solve, its reactions and the stress take them too, by the same element (exact for a
uniform strain). A pyramid's stress is at its centroid, a quarter of the way from the base to the apex. Where a
Tet10 shares an edge with a hex, wedge or pyramid, the elastic solve needs the rows of `shared_edge_rows`
(below). Every
tet-only feature is `Error::NotImplemented` with a text that says pyramids, rather than a result that skipped
those cells.

## Key types
- `solve_conduction(mesh, k, source, fixed) -> Result<Conduction, Error>`: assembles `k ∫ ∇N_i·∇N_j` on a
  `rumi_mesh::VolumeMesh` with `k: &[Conductivity]` one per cell (ADR-0058's order: `mesh.tets`, then `hexes`, then `wedges`, then `pyramids`; constant in each
  cell; coordinates converted mm → m, so `k` is in W/(m·K)) and the consistent load
  `∫ N_i q dV` of the per-node `source` (`HeatGeneration`, W/m³, linear per tet; by the cell's quadrature on a hex, wedge or pyramid), eliminates the fixed
  nodes, and solves the free ones with `faer`'s sparse Cholesky.
- `solve_conduction_with(mesh, k, source, fixed, convection: &[ConvectiveFace])`: the same with convective
  (Robin) faces. Each `ConvectiveFace { triangles, h: HeatTransferCoeff, t_inf }` adds, per triangle of
  area A, the consistent term `h·A/12·(1 + δ_ab)` to K and `h·T∞·A/3` per node to f (Zienkiewicz, Taylor
  and Zhu, 7th ed., ch. 3); consistent, not lumped, so the reactions still sum to −∫q dV. Convection alone
  holds a part (no fixed node needed); a node both fixed and convective keeps its fixed T.
  `solve_conduction` is this with `&[]`.
- `solve_conduction_loaded(mesh, k, source, fixed, convection, flux: &[FluxFace])`: the same with flux
  (Neumann) faces (roadmap row `loads-by-face`). Each `FluxFace { triangles, q: HeatFlux }` puts the heat flow
  `q` per unit area into the body: per triangle of area A, the consistent load `q·A/3` at each corner. A flux
  holds no temperature level, so a part still needs a fixed node or a convective face. `solve_conduction_with`
  is this with `&[]`. `reaction` then also holds every flux node (the heat entering the body there, as
  before), and `Conduction::flux` holds each face's own part per node, so with a fixed node's fixed flow taken
  as `reaction − convective − flux`, fixed flows + convective flows + flux in + heat generated = 0.
- `solve_transient(mesh, &TransientInput, steps) -> Result<Transient, Error>` (spec E5-06): implicit Euler,
  `(C/dt + K + H) T_{n+1} = (C/dt) T_n + f`, from `t0` at every node, with `K`, `H` and `f` assembled by the same
  private function the steady solve calls and `C` lumped (`rho cp V/4` per tet corner, V in m³). The matrix is
  factorized once (`Transient::factorizations` counts the `sp_cholesky` calls) and each step is one
  back-substitution; fixed nodes hold their value from step 1. `Transient::temperature` has one field per entry
  of `steps` (ascending; 0 is the initial field); on Tet10 a mid-edge node is the edge mean. A mesh with hexes or
  wedges is `NotImplemented`. `tests/transient.rs` checks the closed-form lumped cooling, time scaling, the
  factorization count and the bounded field: the lumped field leaves [T0, T1] by up to 2.844e-2 K on the bar's
  Tet4 mesh (within `TRANSIENT_BOUND_T`; the bar's K has a positive off-diagonal).
- `Conduction`: `temperature` per node; `reaction` per fixed or convective node as `HeatFlow` (W), the heat
  entering the body there from outside (`(K_c T − f_q)_n`, conduction matrix and source load only: positive
  on the hot side, negative on the cold side, summing to minus the heat generated). At a free convective
  node it is its convective heat flow; at a node both fixed and convective, the sum of the two.
  `convective` holds, per `ConvectiveFace` in input order, that face's own flow per node: Σ over its
  triangles of `(f_h − H T)_n`, which sums to h·A·(T∞ − T̄) per triangle (T̄ its mean nodal T). A triangle
  in two faces receives both Robin terms.
- `Error`: `NodeOutOfRange` (a fixed or convective-triangle node not in the mesh), `SourceLength` (a per-node input, `source`, `temperature`, `body_force` or `u`,
  without one value per node, or `k` (one per cell), `material`, `mesh.regions` or `sigma` without one value per cell, or a non-empty `mesh.tet_mids` without one per tet), `NotBoundaryFace` (a pressure triangle that is not a face of exactly one tet), `NotImplemented` (a tet-only feature on such a mesh, listed below, or an elastic solve without a row of `shared_edge_rows` it needs), `Material`, `OutsideCurve`, `Modes` and `BaseShake` (below), `MidNodeInCell` (a hex, wedge or pyramid corner that is a `tet_mids` node), `Folded` (a Tet10 whose corners are wound right but whose
  Jacobian is not positive at a point the solve reads: a curved edge folds it, ADR-0099; it names the tet and the point, and its text says to mesh finer), `Singular` (a mesh part
  with no fixed temperature and no convective face, or displacement components that leave a rigid-body motion free; or a free
  node in no cell; or a Tet10 whose corners are inverted; or a hex, wedge or pyramid with a non-positive Jacobian, or under `Hex8::Incompatible` a non-positive-definite `K_αα`).
- `ElasticMaterial { e: Stress, nu: Ratio, alpha: Cte }`: an isotropic thermo-elastic material.
- `Loads { temperature: &[Temperature], t_ref, body_force: &[[BodyForce; 3]] }`: the per-node loads of
  `solve_elastic`, indexed like `mesh.nodes`. `element_stress` takes it too, so the stress pass uses the
  thermal load of the solve (#113).
- `solve_elastic(mesh, material, loads, fixed) -> Result<Vec<[Length; 3]>, Error>`: isotropic `K u = f`
  with `material: &[ElasticMaterial]` one per cell (ADR-0058's order: tets, then hexes, then wedges, then pyramids;
  constant in each cell) and two loads: the thermal strain `alpha (T - t_ref)` and the consistent load
  `∫ N_i b dV` of the per-node `body_force` (N/m³, linear per tet); `fixed` is `(node, Axis, u)` per
  displacement component (rollers, clamps). Returns u per node in mm. It is `solve_elastic_with` with
  `ElasticOptions::default()`.
- Large elastic solves (CR #3664, `src/iterative.rs`): every elastic solve, isotropic or general, with more than
  `ITERATIVE_ABOVE` (300,000) free unknowns runs by conjugate gradients with an incomplete Cholesky
  preconditioner (no fill, on the matrix scaled to a unit diagonal, its diagonal shifted when the factorization
  breaks down), to a relative residual of `ITERATIVE_RESIDUAL`, and by faer's sparse Cholesky when that does not
  converge. At or below the limit it is the sparse Cholesky, bit for bit as before. One thread, fixed order, so a
  run reproduces its bits; above the limit they differ from the direct solve's in the last digits (relative L2
  6.7e-11 on the joined Cooke at 999,120 unknowns). Conjugate gradients would settle on one of the many
  solutions of a model left free to move whose load balances (thermal strain alone, say), so above the limit a
  check refuses it first (CR #3695): `Singular` when a rigid motion of some part (cells joined through shared
  nodes) satisfies the fixed components and the constraint rows and strains no bond. It does not see a mechanism
  inside a part (cells that meet in a node or an edge alone). The constants are in `rumi_core::tolerance`.
- `solve_elastic_with(mesh, material, loads, fixed, &ElasticOptions)`: the same, with the Hex8 formulation
  chosen by `ElasticOptions`'s `hex8: Hex8` (`Hex8::Full`, 2×2×2 Gauss, the default, or `Hex8::Incompatible`, the trilinear element plus nine
  incompatible modes condensed per element, softer in bending; ADR-0059). Hexes and wedges are isoparametric (`hex8`, `wedge6`): ∫BᵀDB by each kernel's rule (under `Hex8::Incompatible` the condensed `K_uu − K_uα K_αα⁻¹ K_αu`), ΔT and
  the body force interpolated from the cell's own nodes and both loads integrated by the same rule.
  `ElasticOptions`'s `integration: Integration` (default `Rumi`) set to `Calculix` integrates as CalculiX does,
  **for the CalculiX comparisons only** (CR #3448; no tool, request or run input exposes it): a Wedge6 by one
  in-plane point times two Gauss points (`C3D6`), a Hex8's thermal strain from the mean of its eight nodal
  temperature changes (`C3D8`), and a Pyramid5's from the mean of the eight nodes `C3D8` lists, the apex four
  times; the Hex8 stiffness and tets do not change. A
  non-positive Jacobian is `Error::Singular` naming the cell's nodes (under `Hex8::Incompatible` also a `K_αα` that is not positive definite); a hex or wedge corner in `tet_mids`
  is `MidNodeInCell`, one outside the mesh `NodeOutOfRange` (a pyramid's alike). `element_stress`,
  `nodal_stress`, `stress_at_nodes` and `reactions` take hexes, wedges and pyramids too.
- `element_stress(mesh, material, loads, u) -> Result<Vec<[Stress; 6]>, Error>`: per-cell stress
  `σ = D (B u − α ΔT [1, 1, 1, 0, 0, 0])` in Pa, Voigt `[xx, yy, zz, xy, yz, zx]`, for the `u` (mm, per
  node) `solve_elastic` returns. B and D are the ones its stiffness uses and ΔT is the tet's mean of
  `loads.temperature − loads.t_ref`, so a solved `u` gives the stress of that solve; Tet4 stress is
  constant in each tet; on a Tet10 mesh (`tet_mids` non-empty) it is one stress per tet at its centroid
  (ADR-0024), B through the isoparametric Jacobian, ΔT interpolated from the ten nodes. `loads.body_force`
  does not enter. `material` is one per cell, and so is the result (ADR-0058's order). A hex's or wedge's stress
  is at its centroid (Hex8 at `ξ = 0`, Wedge6 at `(1/3, 1/3, 0)`), ΔT the mean of its corners'; a pyramid's a
  quarter of the way up, ΔT 3/4 of the base's mean plus 1/4 of the apex's.
- `reactions(mesh, material, loads, u) -> Result<Vec<[Force; 3]>, Error>`: the force the supports apply to
  the body at every node, `K u − f` in N, with the K and f `solve_elastic` assembles (the same element
  matrices): the reaction at a prescribed component, the solve's residual (round-off) at a free one. Summed
  over a face's nodes it is what that face's support carries; over all nodes it balances the body force.
  Hexes, wedges and pyramids are assembled as `solve_elastic` does (`Hex8::Full`, `Integration::Rumi`: a `u` from
  other `ElasticOptions` leaves a residual at its free components). `reactions_bonded` with a bond refuses a
  mesh with hexes or wedges.
- `ExtraLoads { nodal_force: &[[Force; 3]], tet_body_force: &[[BodyForce; 3]] }` with
  `solve_elastic_bonded(mesh, material, loads, extra, bonds, fixed, &ElasticOptions)` and
  `reactions_with(mesh, material, loads, extra, u)` (row `loads-by-face`): forces given at nodes (N) and a body
  force uniform in each tet (N/m³, one per tet, added to the nodal `Loads::body_force`: `V/4 · b` per corner of
  a Tet4, the degree-3 rule on a Tet10). Each list is empty or complete (`SourceLength` otherwise); a
  non-empty `tet_body_force` on a mesh with hexes or wedges is `Error::NotImplemented`, since those cells
  would take none of it. `solve_elastic_bonded` is the one elastic solve that takes every input (the
  extra loads, the bonds below and the Hex8 formulation); `solve_elastic` and `solve_elastic_with` are it
  with no extra load and no bond, `reactions` is `reactions_with` with no extra load. `Loads` and
  `ElasticOptions` gained no field, because both are built by struct literal where a solve is called (main's
  `solve_elastic_with` kept its signature in the merge of plan #2980).
- `shared_edge_rows(mesh) -> Vec<Constraint>` (ADR-0106): one row per displacement component for each Tet10
  mid-edge node on an edge (by node index) of a hex, wedge or pyramid, holding it at the mean of the edge's ends,
  so the two cells move together along the whole edge. Every isotropic elastic solve refuses (`NotImplemented`)
  a mesh that needs a row it was not given, so only `solve_elastic_constrained` solves such a mesh; its slave
  cannot also be fixed. Empty on a Tet4 mesh, a mesh of tets alone and a part tied by its own nodes.
- `solve_elastic_constrained(mesh, material, loads, extra, bonds, fixed, rows: &[Constraint], gap_force: &[Force],
  &ElasticOptions) -> Result<Constrained, Error>` (ADR-0079, plan #3227): `solve_elastic_bonded` plus linear
  constraint rows `u_s = Σ c u_i + c_g g + b`, eliminated in `mpc.rs`'s one reduced scatter, and a force on each
  extra dof `g`; `Constrained { u, gap }` returns the nodal displacements (slaves included) and each `g`.
  `solve_elastic_bonded` is it with no rows and no gap, to the bit (that case keeps the direct scatter, whose order of additions a committed export depends on). A bad row is `Error::Constraint`. The
  reactions of a constrained solve are `reactions_constrained(mesh, material, loads, extra, bonds, rows, u)`
  (`reactions_bonded` plus rows): a slave's `K u − f` moves to its masters and the slave reads zero.
- `tie_rows(mesh, &Tie { slave, master }, Interp::{Tri6, Tri3}, components) -> Result<Vec<Constraint>, Error>`
  (ADR-0079): node-to-face tie rows, `components` per slave node (3 displacement, 1 temperature with `Tri3`), the
  slave's corners (plus mid-edge nodes for `Tri6`) projected onto the master tag's faces, the point in
  face by `rumi_predicates::orient3d`, the face's `N_i` as terms. Each master face uses its own shape functions: a
  Quad4 bilinear (`(ξ, η)` by the closed-form inverse of the planar bilinear map, in or out by `orient3d` on its
  two triangles; ADR-0088), a triangle `Tri3` or `Tri6`; `Interp` only chooses whether the slave's mid-edge nodes
  are tied. A face holds a slave only within `COINCIDENT` of its plane; a slave beside it, in that plane, takes its
  nearest point up to the tie's reach (`TIE_REACH` times the length of the face's nearest edge, `COINCIDENT` at
  least). Refused: a slave off every master face's plane by more than `COINCIDENT` or beside every master face by
  more than the reach, a node on both tags, `components` 0 (all `Error::Constraint`, whose `first` is the index the
  node's first row would have had), a master quad off its plane by more than `COINCIDENT` (`NotImplemented`, row AY).
- `pretension_rows(pairs: &[(copy, original)], normal: [Ratio; 3], gap) -> Vec<Constraint>` (ADR-0079, plan #3304): three
  rows per pair, `u_copy,c = u_orig,c + n_c g`, `g` the extra dof `gap`; a tension `F` through the cut is `gap_force` −F
  (`g` < 0). `cut_normal(mesh, &Interface) -> Result<[Ratio; 3], Error>` is the unit area-weighted normal of a's
  triangles, each oriented out of its owning tet (a to b); `mesh` is the split mesh.
- `solve_conduction_constrained(mesh, k, source, fixed, convection, flux, joints, rows: &[Constraint])`
  (ADR-0079, plan #3227): `solve_conduction_joined` plus temperature rows `T_s = Σ c T_i + b` (`tie_rows` with
  `components` 1), eliminated in `mpc.rs`'s one reduced scatter inside `assemble_system`, so steady, general,
  joined and transient conduction share the hub (the transient solve passes no rows). A slave's heat residual
  `(K T − f_q)_s` moves to its masters that hold a reaction (fixed, convective or flux), and the slave reads no
  reaction, so a tag's reactions sum as the shared-node solve's. A bad row is `Error::Constraint`; a row with a
  gap too (conduction has no extra dofs). With no rows it is `solve_conduction_joined`, to the bit (that case
  keeps the direct scatter).
- `solve_conduction_options(mesh, k, source, fixed, convection, flux, joints, rows, &ConductionOptions)`:
  `solve_conduction_constrained` with `ConductionOptions { integration }` (ADR-0059's options-struct form).
  `Integration::Calculix` integrates the wedges' conductance and source load by `C3D6`'s two points, for the
  CalculiX comparisons only; with the default it is `solve_conduction_constrained`, to the bit.
- `pressure_load(mesh, faces: &[PressureFace]) -> Result<Vec<[Force; 3]>, Error>` with
  `PressureFace { triangles, p: Stress }`: the consistent nodal forces `−p ∫ N_a n dA` of a pressure pushing
  into the body, to pass as `ExtraLoads::nodal_force`. Each triangle must be a face of exactly one tet
  (`Error::NotBoundaryFace` names it otherwise); the outward side comes from that tet's positive orientation,
  not from the triangle's node order and not from a computed sign. Tet4: `−p A n / 3` per corner. Tet10: the
  isoparametric Tri6 of the owning tet (its mid-edge nodes from `tet_mids`), by a 6-point degree-4 rule
  (Cowper 1973; Dunavant 1985), exact on a straight and on a curved Tri6; a straight one loads its mid-edge
  nodes only (`−p A n / 3` each). A closed surface under one pressure carries no net force or moment. A mesh
  with hexes or wedges is `Error::NotImplemented`, before any other check.
- `von_mises(s: [Stress; 6]) -> Stress`: the von Mises equivalent stress of a Voigt stress
  `[xx, yy, zz, xy, yz, zx]`, `√(½ ((σxx − σyy)² + (σyy − σzz)² + (σzz − σxx)²) + 3 (τxy² + τyz² + τzx²))`.
- `principal_stresses(s: [Stress; 6]) -> [Stress; 3]`: the principal stresses of a Voigt stress, ascending
  (the eigenvalues of the symmetric 3×3 tensor, from faer's self-adjoint eigensolver, which handles repeated
  roots). A non-finite component, or a solver that does not converge, gives three NaN.
- `nodal_stress(mesh, sigma) -> Result<NodalStress, Error>` (`NodalStress = BTreeMap<String, Vec<(usize,
  [Stress; 6])>>`): per region of
  `mesh.regions`, `(node, σ)` for every node of that region's cells, ascending by node, σ the volume-weighted
  mean of the per-cell `sigma` (`element_stress`'s output) over the node's cells in that region only. Tet4
  stress jumps across a bonded interface, so a node shared by two regions appears once in each with that
  region's mean, never a blend. `regions` or `sigma` without one entry per cell, or a non-empty `mesh.tet_mids` without one per tet, is
  `SourceLength`. A hex, wedge or pyramid weighs `∫ det J dV` (a non-positive Jacobian is `Singular`). A tet's weight
  is its absolute corner volume, so orientation does not change a mean. A tet of zero volume is not an
  error: a node whose tet volumes sum to zero gets non-finite values; callers check for non-finite values, as
  `rumi_structural::run_static` does. On a Tet10 mesh a tet's centroid stress goes to all ten of its
  nodes, mid-edge nodes included.
  The file it fills, `rumi-structural`'s `stress_nodal.json`, is deprecated in
  favour of the export's per-region stress (`stress_at_nodes`, below; the user, 2026-12-08, ADR-0062); the
  function itself is unchanged.
- `stress_at_nodes(mesh, material, loads, u) -> Result<NodalStress, Error>`: per region, `(node, σ)` for every
  node of that region's cells, ascending by node, σ the volume-weighted mean, over the node's cells in that region,
  of each tet's stress evaluated at the node itself (and each other cell's centroid stress, below): on a
  Tet10 mesh `σ = D (B(node) u − α ΔT(node))` with B
  through the isoparametric Jacobian at the node's own natural coordinates and ΔT the node's, so a strain that is
  linear in the tet is read where it is asked for (on a face: the stress on the face; `nodal_stress` of the
  centroid stresses reads 0.875 of a pure bending stress at the surface of a one-element-deep beam and 0.56 on
  the two-element-deep window of `rumi-structural/tests/window_pressure.rs`). On a Tet4 mesh it is
  `nodal_stress(mesh, element_stress(..))`, value for value. Inputs are checked as `element_stress` checks
  them; a non-positive Jacobian at a node is `Folded` naming the tet and the node. The structural export's
  `sigma_Pa` and `peak_tensile_Pa` are this (ADR-0062). A hex, wedge or pyramid gives each of its nodes its
  centroid stress, weighted by its volume.
- Tet10: `solve_elastic` dispatches on `mesh.tet_mids` being non-empty (one entry for both orders). `tet10` holds
  the ten shape functions (VTK node order), their gradients through the isoparametric Jacobian (so curved
  mid-edge nodes are honoured) and two Keast (1986) rules: degree 2 (4 points, all weights positive) for
  the stiffness, degree 3 (5 points, one negative weight) for the thermal load (B times a quadratic ΔT) and
  the consistent body force (N times a corner-linear b, as Tet4: cubic, so exact). ΔT is interpolated by the
  shape functions from all ten nodes; the body force linearly from the four corners (mid-edge values are not read). A non-positive Jacobian at a quadrature point is `Error::Folded` naming
  the tet, or `Error::Singular` when its corners are inverted too.
- General materials (roadmap row `materials-2`, ADR-0065):
  - `MaterialFrame { x, y, z }`: the material axes as unit vectors in the part's frame (`MaterialFrame::PART`
    is the part's own; `check` refuses one that is not orthonormal within
    `rumi_core::tolerance::MATERIAL_TENSOR` or not right-handed). `stress_in_frame(σ)` reads a part-frame
    Voigt stress along the material axes (`Rᵀ σ R`).
  - `GeneralMaterial { stiffness: [[Stress; 6]; 6], expansion: Expansion, frame }`: `σ = C ε` in the material
    frame, Voigt `[xx, yy, zz, xy, yz, zx]` with engineering shear (so `C[3][3]` is the shear modulus of the
    xy plane); `check` refuses a stiffness that is not finite, not symmetric within `MATERIAL_TENSOR` of its
    largest entry or not positive definite (Cholesky pivots), and a bad expansion or frame, as
    `Error::Material` naming what is wrong. `GeneralMaterial::isotropic(ElasticMaterial)` and
    `isotropic_with(e, nu, Expansion)` build the isotropic stiffness.
  - `EngineeringConstants { e: [E1, E2, E3], nu12, nu13, nu23, g12, g23, g31 }.stiffness()`: the stiffness of
    an orthotropic solid, the inverse of its compliance (`S₁₂ = −ν₁₂/E₁`), the shear moduli on the diagonal in
    the order xy, yz, zx.
  - `Expansion::Constant([[Cte; 3]; 3])` (a symmetric tensor in the material frame; `Expansion::isotropic`,
    `Expansion::principal`) or `Expansion::Curve(ExpansionCurve { points: Vec<(Temperature, [[Cte; 3]; 3])> })`:
    a table of the instantaneous (tangent) coefficient against temperature, two or more points, strictly
    increasing, linear between points. The thermal strain is `∫ α dT` from `t_ref` to T, exact by the
    trapezoid rule (`ExpansionCurve::strain(from, to)`). Nothing is extrapolated: `t_ref` or a nodal
    temperature outside the table is `Error::OutsideCurve { temperature, node, min, max }`.
  - `solve_elastic_general(mesh, material: &[&GeneralMaterial], loads, extra, fixed)`,
    `element_stress_general`, `stress_at_nodes_general` and `reactions_general`: the isotropic functions'
    twins with one material reference per tet (a material used by many tets is prepared once), Tet4 and
    Tet10. The stiffness is turned into the part's frame once per material (`C' = M C Mᵀ`, M the 6 × 6 stress
    transformation of the frame's rotation; Ting, *Anisotropic Elasticity*, §2.5) and the expansion as a
    tensor (`R α Rᵀ`); stress comes back in the part's frame. Where the thermal strain is evaluated: a Tet4 at
    its mean nodal temperature (load, element stress and nodal stress); a Tet10's load at the degree-3 rule's
    points with the interpolated temperature (clamped to the table's ends there, since the interpolant can
    leave the nodal range), its element stress at the centroid, `stress_at_nodes_general` at the node's own
    temperature. The isotropic functions are unchanged to the bit: both go through the same private
    assembly with the same float expressions for an isotropic material.
  - `ConductivityTensor { k: [[Conductivity; 3]; 3], frame }` (`isotropic`, `principal`, `check`) with
    `solve_conduction_general(mesh, k: &[&ConductivityTensor], source, fixed, convection, flux)`:
    `q = −K ∇T` with `K' = R K Rᵀ` per tet; otherwise `solve_conduction_loaded`, which is unchanged to the bit.
- Modes and base shake (roadmap row `modal`, ADR-0066):
  - `inertia_force(mesh, density: &[Density], acceleration: &[[Acceleration; 3]]) -> Result<Vec<[Force; 3]>, Error>`:
    `M a` with the consistent mass `∫ ρ N_a N_b dV` (Tet4 closed form `ρV/20·(1 + δ_ab)`; Tet10 the 14-point
    degree-5 rule, exact on a straight-sided tet). It is how the tests read M (a unit acceleration sums to ρV).
  - `solve_modes(mesh, material, density, held: &[(usize, Axis)], count) -> Result<Modes, Error>`: the lowest
    `count` modes of `K φ = ω² M φ` with the held components removed, by shift-and-invert subspace iteration
    (one sparse Cholesky of `K + μM`, `μ` = `MODAL_SHIFT` of `tr(K)/tr(M)`) and a dense Rayleigh–Ritz step.
    `Modes` holds `frequency` (Hz; a mode under `MODAL_RIGID` is a rigid-body mode at exactly 0),
    `shape` (mass-normalised, per node, a held component 0), `participation` and `effective_mass` per axis
    (with the free-held mass coupling), `total_mass`, `rigid`, `iterations` and each mode's `residual`.
  - `solve_modes_with(.., quadrature: MassQuadrature)`: `MassQuadrature::Exact` is `solve_modes`;
    `StiffnessRule` integrates the mass with one point (Tet4) or the 4-point degree-2 rule (Tet10), as
    CalculiX 2.23 does; it exists for `rumi-ccx`'s cross-check only.
  - `base_shake(&Modes, &BaseShake) -> Result<ShakeResponse, Error>`: the response relative to the base under
    a random base acceleration along `direction` with a one-sided spectral density (`Spectrum::Flat` or
    `Spectrum::Table`, straight on log–log axes) and one damping ratio, by modal superposition with every
    pair's cross term `∫ Re(H_i H_j*) S df` on a grid that resolves each half-power band. `ShakeResponse::rms(shape)`
    gives the RMS of any linear combination of the modes (a node, a face's mean); `input_rms` and `band` too.
    `BaseShake::check` refuses a bad shake before any solve; a rigid mode is refused (`Error::BaseShake`).
- Interface layers (roadmap row `interface-layers`, ADR-0067), on the node-matched pairs of a split interface
  (`rumi_mesh::split_interface`, `rumi_mesh::Interface`). The pairs become interface points (each side's nodes
  and shape values or weights, an area and the unit normal from a to b, its side from a's owning tet as
  `pressure_load` takes it), and the layers are assembled from the points alone, so AU's interpolated pairs
  would add a builder of points only.
  - `Joint { pairs, h: HeatTransferCoeff }` with `solve_conduction_joined(mesh, k, source, fixed, convection,
    flux, joints)` and `solve_conduction_general_joined` (the tensor twin): the heat flow `h (T_a − T_b)` per
    unit area across each pair, the consistent `h ∫ g gᵀ dA` with `g = (−N_a, +N_b)` on the corner Tri3 (on a
    Tet10 mesh too: conduction solves the corners, ADR-0024). `reaction` keeps its meaning (a joint is inside
    the body). With no joints they are `solve_conduction_loaded` and `solve_conduction_general` to the bit.
    `joint_heat_flow(mesh, joint, temperature)` is `∫ h (T_a − T_b) dA` (W, a to b).
  - `Bond { pairs, layer: BondLayer { k_n, k_s, thickness, alpha } }` (`k_n`, `k_s` in `StiffnessPerArea`, Pa/m)
    with `solve_elastic_bonded(mesh, material, loads, extra, bonds, fixed, &ElasticOptions)` and `reactions_bonded`, and the general
    material's `solve_elastic_general_bonded` and `reactions_general_bonded`: the energy
    `½ ∫ [k_n (δ_n − α t ΔT)² + k_s |δ_t|²] dA`, `δ = u_b − u_a`, n from a to b, ΔT the mean of the two sides'
    interpolated temperatures against `t_ref`; Tri3 on a Tet4 mesh, the (curved) Tri6 on a Tet10 mesh, by the
    pressure load's 6-point degree-4 rule. With no bonds they are the solves and reactions without, to the bit.
    `element_stress` and the nodal stresses are the cells' alone.
  - `BondLayer::disc(e, Compressibility, radius, thickness, alpha)`: a bonded disc's `k_n = E_a' / t` and
    `k_s = G / t`, with `apparent_modulus(e, Compressibility, radius, thickness)` Gent and Lindley's
    `E_a = E (1 + 2 S²)`, `S = a / (2 t)`, `1 / E_a' = 1 / E_a + 1 / K` (`Compressibility::Bulk(K)` or
    `Poisson(ν)`): the form Gent and Lindley published (1959, pp. 111–122), read through Koblar et al. (2014,
    eq. (2)); β = 2 (`UNFILLED_BETA`) is unfilled rubber's, and `apparent_modulus_with(beta, ..)` takes a filled rubber's, from its data
    sheet or a test; it over-predicts by 3.7 % to 29 % from S = 1 to 4 against Koblar's FE,
    and its `1 / K` reads 1.5 % stiff on the test disc beside the exact pressure solution's `4 / (3 K)` limit
    (Kelly and Lai 2011). The rustdoc has the citations and numbers.
  - `BondLayer::check()`: `k_n` positive and finite, `k_s` and `thickness` zero or positive and finite, `alpha`
    finite; `Error::Material` naming what failed. Every bonded solve makes it; a caller makes it first to refuse
    a request early.
- Tet-only features on hexes, wedges and pyramids (the merge of plan #2980, ADR-0058): general materials (every
  `_general` function), conductivity tensors (`solve_conduction_general*`), joints (`solve_conduction_joined`
  with a joint, `joint_heat_flow`), bonds (`solve_elastic_bonded` with a bond), the mass matrix and modes
  (`inertia_force*`, `solve_modes*`), pressure faces (`pressure_load`), bonded reactions
  (`reactions_bonded` with a bond), and a non-empty `ExtraLoads::tet_body_force`, are built on tets: on a mesh with hexes or wedges each returns `Error::NotImplemented`
  naming itself, before any other check (`tests/hex_wedge_merge.rs`). What works there by construction: the
  scalar-k conduction with convective and flux triangles, and the isotropic solve with `ExtraLoads::nodal_force`
  under either Hex8 formulation (a body force on hexes and wedges goes through the nodal `Loads::body_force`).
- Element kernels (`tet4`, `tet10`, `hex8`, `wedge6`, `elastic`'s B and D) and matrices are crate-private; the scalar mass
  kernels `scalar_tet4` and `scalar_tet10` are the ones row AS's capacity matrix will take.

## Test
`cargo test -p rumi-fem`. The unit tests in `src/iterative.rs` check the iterative solve on small systems: a
uniform strain on a Kuhn box, Kershaw's 4×4 matrix (its unshifted incomplete factorization breaks down), and the
direct solve's bits when the iterations run out or the system is at the limit; and the refusal of a model left
free to move above the limit (no support, one rotation free, one part of two free, a layer without shear) beside
the acceptance of one held by supports or by constraint rows. The unit tests in `src/pyramid5.rs` join hexes, pyramids and tets in one cube: a
linear T is exact to round-off (also with the interior grid nodes moved), a manufactured T converges at the
linear elements' orders, one pyramid's reactions give its volume as a third of base times height and the flow
into its apex, and a pyramid corner that is a `tet_mids` node is `MidNodeInCell`. Elasticity on pyramids:
`elastic::tests::uniform_strain_is_exact_on_hexes_pyramids_and_tets_joined`, the pyramid tests in `stress::tests`
(ΔT at the centroid, the volume weight) and `rumi-ccx`'s `tests/pyramid_cross_check.rs`. The tests need `gmsh` on `PATH` (`tools/oracle-gmsh/README.md`); they fail, never
skip, without it. The unit tests in `src/hex8.rs` and `src/wedge6.rs` (`hex8::tests`, `wedge6::tests`) check each
kernel's shape functions (partition of unity, nodal delta), that its rule integrates every monomial of its degree
exactly, and that a brick's or prism's Jacobian is its volume. The unit tests in `src/assemble.rs` (`assemble::tests`)
also cover hex and wedge conduction: one hex or one wedge reproduces a linear T, a cell count that does not match
`k` is `SourceLength`, hex reactions sum to minus the source, a mixed tet, hex and wedge series bar gets the
closed-form T, and a hex corner that is a `tet_mids` node is `MidNodeInCell`. `tests/hex_thermal.rs` (O1 of plan #2980)
solves scripted bricks and wedge columns: a linear T to round-off (also with one interior node moved) and the
observed L2 and H1-seminorm orders of a manufactured solution on three halvings; it writes `target/hex/*.vtk`. `tests/hex_elastic.rs` (O2 of plan #2980) is the elastic counterpart on scripted bricks and wedge columns: a
linear u reproduced (also with one interior node moved), free thermal expansion, the observed orders of a
manufactured u, and the recorded cantilever locking ratio (ADR-0059). `tests/hex_bending.rs` (O4 of plan #2980, under `Hex8::Incompatible`) checks the tip of a 10 × 10 × 200 mm cantilever, 2 elements through the thickness, against Euler–Bernoulli, the linear-u patch on a regular and a distorted brick, and a bar with ΔT linear through the thickness bending stress-free to curvature α·dT/dx (demo: `cargo test -p rumi-fem --test hex_bending -- --nocapture`). The `hex8::tests` `incompatible_b_integrates_to_zero_on_a_distorted_brick`, `incompatible_stiffness_is_symmetric_with_six_zero_modes` and `pure_bending_exact_on_one_element` check the mode strain integrates to zero, the condensed stiffness has exactly six rigid-body modes, and one element reproduces pure bending; `elastic::tests::hex_formulation_selector` checks `Hex8::Incompatible` is selectable and differs from `Full` on a slender brick. `tests/patch.rs` builds a 2×2×2-cell Kuhn cube, fixes a linear T on both z
faces, and checks every node's T and the face heat flows against k·A·ΔT/L; with a source, the reactions
sum to −q·V and their z-moment shows the load is consistent, not lumped; with k₁ in the lower layer of cells
and k₂ in the upper, the shared face sits at (k₁T₀ + k₂T₁)/(k₁ + k₂). `tests/mms_thermal.rs` (O1 of
plan #25) meshes `fixtures/step/bar.step` at 5, 2.5 and 1.25 mm and checks the observed L2 and H1-seminorm
orders of a manufactured solution; its helper `tests/common` (Gauss quadrature, observed order, the
`T_err_K` field appended to the VTK) has its own tests. Tolerances and order thresholds: `tests/tolerances.rs`. The unit tests in `src/elastic.rs` are
the elasticity patch tests on the same cube: a linear u is reproduced, uniaxial stress is E·ε in every tet,
a uniform ΔT on rollers gives u = α·ΔT·x, and on two stacked unit cubes with α₁ below and α₂ above
(ν = 0, rollers on the sides and base) u_z = α₁ΔT·z, then α₁ΔT + α₂ΔT·(z − 1). Its stress tests use one
tet: a uniform strain u = ε·x gives Hooke's law σ = λ tr(ε) I + 2 μ ε, and free thermal expansion
u = α ΔT̄·x (ΔT̄ the tet's mean) is stress-free. The hex and wedge tests in `elastic::tests` (`one_hex_uniform_strain`, `one_wedge_uniform_strain`,
`hex_material_count_mismatch_is_source_length`, `mixed_tet_hex_wedge_bar_in_tension`) solve bars of one
cell kind or of mixed kinds in tension against closed forms, and check that a `material` count that is not one
per cell is `SourceLength`. The error branches have their own tests: `hex_node_in_tet_mids_is_an_error`
(`MidNodeInCell`), `hex_node_out_of_range_is_an_error` (`NodeOutOfRange`) and `inverted_wedge_is_singular`
(`Singular`); `hex_element_stiffness_is_symmetric_with_six_rigid_modes` checks a free hex's and a free wedge's
stiffness is symmetric with exactly the six rigid-body modes as null space. `stress::tests::hex_and_wedge_stress_takes_the_corner_mean_dt` and
`nodal_stress_weights_hexes_and_wedges_by_volume` check a hex's and a wedge's stress and weights, and
`tests/hex_wedge_merge.rs` the pulled bar's stress and reactions. The unit tests in
`tet10` checks the shape functions (partition of unity, nodal delta) and that both rules integrate every
monomial to their degree exactly (a!b!c!/(a+b+c+3)!); `tet10_gravity_column_is_exact` solves a gravity column
(ν = 0) on a Kuhn box promoted to Tet10 and gets u_z = −ρ|g|(Lz z − z²/2)/E to roundoff; a mirrored Tet10 is
`Singular`. `tests/folded.rs` folds the unit tet by one edge (det J = 1 − 4 a L₁) and checks which solves refuse it as `Folded`, and
`the_fold_check_reads_every_point_a_solve_reads` checks on 60,000 random curved tets that `rumi_validate::folded` and the kernels here refuse
the same ones: a new rule or point here must go there too. `the_fold_check_and_a_solve_agree_where_det_j_is_zero_but_for_rounding` does so on
4,000 thin tets whose det J at the centroid only rounding gives a sign: the check repeats `jacobian_gradients` step for step. The promotion helper `promote_tet10` (beside `one_tet`, test-only) puts mid-edge nodes at chord
midpoints. The unit tests in
`src/assemble.rs` check on a Tet10 mesh (`tet10_mesh_linear_t_at_every_node`) that a bar between two fixed faces gets
the linear T at every corner and mid-edge node, with reactions on corners only, and check convection: a 1 mm wall, T₀ fixed at x = 0 and h to T∞ at x = 1 mm, gives the
linear T with T(L) = (k T₀/L + h T∞)/(k/L + h) and opposite face heat flows k·A·(T₀ − T(L))/L; with h on
every face and no fixed node, T = T∞ everywhere; on one tet with a fixed node on the convective triangle and
a source, `convective` gives h·A·(T∞ − T̄) for the face and the consistent Robin flow at each node. The unit test in `src/stress.rs`
(`von_mises_and_principal_closed_forms`) checks `von_mises` and `principal_stresses` against closed forms:
uniaxial s gives (0, 0, s) and |s|, pure shear τ on each plane gives (−τ, 0, τ) and √3 τ, hydrostatic p gives
(p, p, p) and 0. Its `nodal_stress` tests: two tets in two regions sharing a face give each shared node
each region's σ (`nodal_stress_never_mixes_regions`); two tets of one region with volumes 1:8 sharing a
node give it (σ₁ + 8 σ₂)/9 (`nodal_stress_weights_by_volume`); a missing region or an extra σ per tet is
`SourceLength` with the tet count (`nodal_stress_wrong_lengths_are_errors`); one tet of zero volume gives
every node non-finite values (`nodal_stress_zero_volume_tet_is_non_finite`); an inverted tet gives the same as
its positively oriented twin (`inverted_tet_equals_its_twin`); a Tet10 mesh gives each of a tet's ten nodes its one
stress (`tet10_mid_nodes_get_stress`); `tet_mids` not parallel to `tets` is `SourceLength`
(`short_tet_mids_is_source_length`). The flux tests in `src/assemble.rs`: a wall with T₀ on one end and a
flux q″ into the other gets T = T₀ + q″x/k and gives −q″A back at the fixed end
(`end_flux_gives_the_linear_profile_and_balances`); one tet with a fixed node, a convective face, a flux face
and a source balances (`fixed_convective_flux_and_source_balance`); a flux alone is `Singular`. The unit tests
in `src/pressure.rs`: the Tri6 rule integrates every monomial to degree 4; a Tri6 bent onto the paraboloid
z = c (x² + y²) carries, node by node, the closed-form load `p ∫ N_a (−2cx, −2cy, 1) dx dy`, whose mid-edge shares
differ (`curved_tri6_loads_each_node_as_the_paraboloid_does`); a flat face carries −pAn, split in
thirds over the corners (Tet4) or over the mid-edge nodes (straight Tet10); a closed box carries no net force
or moment as Tet4, Tet10 and Tet10 with curved faces; a triangle of no tet or of two is `NotBoundaryFace`; a
bar under an end pressure is in uniaxial compression σ = −p with u = (νpx, νpy, −pz)/E and its base carries
pA (`end_pressure_compresses_a_bar_uniaxially`, Tet4 and Tet10); a column with two per-tet body forces is
carried by Σ bᵢVᵢ; a uniform per-tet weight gives the gravity column's u_z on Tet10. Force tolerance:
`FORCE_REL` in `tests/tolerances.rs`. `tests/general_material.rs` (row `materials-2`), on a Kuhn box as Tet4 and
Tet10 (`tests/blocks/mod.rs` builds it): a free orthotropic block expands by `α_i ΔT` along each material
axis, also in a frame turned 30 degrees, with no stress and no reaction; a uniaxial pull strains as the
compliance matrix; a simple shear reads each shear modulus; a 21-constant stiffness turned by a frame obeys
the fourth-order tensor law; an isotropic stiffness given as a general material is the isotropic solve to
round-off; turning the part and the frame together changes nothing. `tests/expansion_curve.rs`: a free
block expands by the area under the table; a constant table is the constant coefficient; under a gradient a
Tet10's load does the closed form's work and a Tet4's one-point rule is within its bound; a temperature
outside the table is an error naming it. `tests/conduction_tensor.rs`: a slab carries `K_zz` whatever the
other two are; a held slab with turned axes carries `n·K·n`, an insulated rod `1/(n·K⁻¹·n)`; the frame
property; an isotropic tensor is the isotropic solve to round-off.
`tests/joint_wall.rs` (row `interface-layers`, R14's wall with a joint resistance): `two_slab.step` split between
`metal` and `glass`, held at 300 K and 400 K at its ends, with a joint of 500 W/(m²·K): every node on the two
lines of slope q/k with q = ΔT / (L₁/k₁ + 1/h + L₂/k₂), the jump q/h at every pair, and the end and joint flows
q A, Tet4 and Tet10 (`TEMPERATURE_K`, `HEAT_FLOW_REL`); with h = 1e8 W/(m²·K) the split wall is the bonded one
within `JOINT_BONDED_K`.
`tests/bond.rs` (row `interface-layers`, R14's bonded layer): two stiff blocks (ν = 0, no expansion) of a split Kuhn
box joined by a bond, Tet4 and Tet10: pulled by σ they open σ / k_n, sheared by τ (pure shear) they slide τ / k_s,
heated by ΔT they separate α t ΔT with no stress and no reaction, every node to round-off; no bond is the elastic
solve to the bit; the Gent and Lindley helper against hand values; and the solid disc of `fixtures/bond/` (Tet10,
ν = 0.499, S = 2) between rigid plates against the formula within `BOND_SOLID_REL` at 0.8 mm (ratio 1.023; the
fixture's README has the refinement).
Row `modal` (ADR-0066): `tests/mass.rs` reads the consistent mass through `inertia_force` (a rigid translation
carries ρV and a rigid rotation the box's moment of inertia, each tet its own density, a curved Tet10 keeps
its mass, M is symmetric and positive definite, bad inputs are refused; `tet10`'s unit test checks the
14-point rule on every monomial to degree 5); `tests/modes.rs` checks a
free bar's six rigid modes and its axial modes against `(n/2L)√(E/ρ)`, a cantilever's bending modes against
Euler–Bernoulli, the effective masses, M- and K-orthogonality, that frequencies fall under refinement, and
that `MassQuadrature::StiffnessRule` keeps ρV and the rigid modes; `tests/base_shake.rs` checks one mode under
a flat spectrum against Miles' equation, two close modes against the Lyapunov solution (the cross term kept,
which the square root of the sum of squares misses by 15% and 29%), a table spectrum's input RMS against its
closed form, and a cantilever tip against Miles times its participation.
