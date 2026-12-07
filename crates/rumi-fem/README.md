# rumi-fem

In-house Tet4 finite elements (ADR-0006), plus Tet10 for elasticity (plan #472, ADR-0024). Steady conduction
and linear elasticity with thermal strain; conduction is Tet4 only: on a Tet10 mesh (`tet_mids` non-empty) it
solves Tet4 on the corner nodes and sets each mid-edge node to the mean of its edge's two corners, and
`reaction` and `convective` stay on corners.

## Key types
- `solve_conduction(mesh, k, source, fixed) -> Result<Conduction, Error>`: assembles `k ∫ ∇N_i·∇N_j` on a
  `rumi_mesh::VolumeMesh` with `k: &[Conductivity]` one per tet (indexed like `mesh.tets`, constant in each
  tet; coordinates converted mm → m, so `k` is in W/(m·K)) and the consistent load
  `∫ N_i q dV` of the per-node `source` (`HeatGeneration`, W/m³, linear per tet), eliminates the fixed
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
- `Conduction`: `temperature` per node; `reaction` per fixed or convective node as `HeatFlow` (W), the heat
  entering the body there from outside (`(K_c T − f_q)_n`, conduction matrix and source load only: positive
  on the hot side, negative on the cold side, summing to minus the heat generated). At a free convective
  node it is its convective heat flow; at a node both fixed and convective, the sum of the two.
  `convective` holds, per `ConvectiveFace` in input order, that face's own flow per node: Σ over its
  triangles of `(f_h − H T)_n`, which sums to h·A·(T∞ − T̄) per triangle (T̄ its mean nodal T). A triangle
  in two faces receives both Robin terms.
- `Error`: `NodeOutOfRange` (a fixed or convective-triangle node not in the mesh), `SourceLength` (a per-node input, `source`, `temperature`, `body_force` or `u`,
  without one value per node, or `k`, `material`, `mesh.regions`, `sigma` or a non-empty `mesh.tet_mids` without one value per tet), `NotBoundaryFace` (a pressure triangle that is not a face of exactly one tet), `Singular` (a mesh part
  with no fixed temperature and no convective face, or displacement components that leave a rigid-body motion free; or a free
  node in no tet).
- `ElasticMaterial { e: Stress, nu: Ratio, alpha: Cte }`: an isotropic thermo-elastic material.
- `Loads { temperature: &[Temperature], t_ref, body_force: &[[BodyForce; 3]] }`: the per-node loads of
  `solve_elastic`, indexed like `mesh.nodes`. `element_stress` takes it too, so the stress pass uses the
  thermal load of the solve (#113).
- `solve_elastic(mesh, material, loads, fixed) -> Result<Vec<[Length; 3]>, Error>`: isotropic `K u = f`
  with `material: &[ElasticMaterial]` one per tet (indexed like `mesh.tets`, constant in each tet) and two
  loads: the thermal strain `alpha (T - t_ref)` and the consistent load `∫ N_i b dV` of the per-node
  `body_force` (N/m³, linear per tet); `fixed` is `(node, Axis, u)` per displacement component (rollers,
  clamps). Returns u per node in mm.
- `element_stress(mesh, material, loads, u) -> Result<Vec<[Stress; 6]>, Error>`: per-tet stress
  `σ = D (B u − α ΔT [1, 1, 1, 0, 0, 0])` in Pa, Voigt `[xx, yy, zz, xy, yz, zx]`, for the `u` (mm, per
  node) `solve_elastic` returns. B and D are the ones its stiffness uses and ΔT is the tet's mean of
  `loads.temperature − loads.t_ref`, so a solved `u` gives the stress of that solve; Tet4 stress is
  constant in each tet; on a Tet10 mesh (`tet_mids` non-empty) it is one stress per tet at its centroid
  (ADR-0024), B through the isoparametric Jacobian, ΔT interpolated from the ten nodes. `loads.body_force`
  does not enter.
- `reactions(mesh, material, loads, u) -> Result<Vec<[Force; 3]>, Error>`: the force the supports apply to
  the body at every node, `K u − f` in N, with the K and f `solve_elastic` assembles (the same element
  matrices): the reaction at a prescribed component, the solve's residual (round-off) at a free one. Summed
  over a face's nodes it is what that face's support carries; over all nodes it balances the body force.
  Refuses as `element_stress` does.
- `ExtraLoads { nodal_force: &[[Force; 3]], tet_body_force: &[[BodyForce; 3]] }` with
  `solve_elastic_with(mesh, material, loads, extra, fixed)` and `reactions_with(mesh, material, loads, extra, u)`
  (row `loads-by-face`): forces given at nodes (N) and a body force uniform in each tet (N/m³, one per tet,
  added to the nodal `Loads::body_force`: `V/4 · b` per corner of a Tet4, the degree-3 rule on a Tet10). Each
  list is empty or complete (`SourceLength` otherwise). `solve_elastic` and `reactions` are these with no
  extra load. `Loads` gained no field, because it is built by struct literal at every call.
- `pressure_load(mesh, faces: &[PressureFace]) -> Result<Vec<[Force; 3]>, Error>` with
  `PressureFace { triangles, p: Stress }`: the consistent nodal forces `−p ∫ N_a n dA` of a pressure pushing
  into the body, to pass as `ExtraLoads::nodal_force`. Each triangle must be a face of exactly one tet
  (`Error::NotBoundaryFace` names it otherwise); the outward side comes from that tet's positive orientation,
  not from the triangle's node order and not from a computed sign. Tet4: `−p A n / 3` per corner. Tet10: the
  isoparametric Tri6 of the owning tet (its mid-edge nodes from `tet_mids`), by a 6-point degree-4 rule
  (Cowper 1973; Dunavant 1985), exact on a straight and on a curved Tri6; a straight one loads its mid-edge
  nodes only (`−p A n / 3` each). A closed surface under one pressure carries no net force or moment.
- `von_mises(s: [Stress; 6]) -> Stress`: the von Mises equivalent stress of a Voigt stress
  `[xx, yy, zz, xy, yz, zx]`, `√(½ ((σxx − σyy)² + (σyy − σzz)² + (σzz − σxx)²) + 3 (τxy² + τyz² + τzx²))`.
- `principal_stresses(s: [Stress; 6]) -> [Stress; 3]`: the principal stresses of a Voigt stress, ascending
  (the eigenvalues of the symmetric 3×3 tensor, from faer's self-adjoint eigensolver, which handles repeated
  roots). A non-finite component, or a solver that does not converge, gives three NaN.
- `nodal_stress(mesh, sigma) -> Result<NodalStress, Error>` (`NodalStress = BTreeMap<String, Vec<(usize,
  [Stress; 6])>>`): per region of
  `mesh.regions`, `(node, σ)` for every node of that region's tets, ascending by node, σ the volume-weighted
  mean of the per-tet `sigma` (`element_stress`'s output) over the node's tets in that region only. Tet4
  stress jumps across a bonded interface, so a node shared by two regions appears once in each with that
  region's mean, never a blend. `regions`, `sigma` or a non-empty `mesh.tet_mids` without one entry per tet is `SourceLength`. The weight
  is a tet's absolute corner volume, so orientation does not change a mean. A tet of zero volume is not an
  error: a node whose tet volumes sum to zero gets non-finite values; callers check for non-finite values, as
  `rumi_structural::run_static_with` does. On a Tet10 mesh a tet's centroid stress goes to all ten of its
  nodes, mid-edge nodes included.
- `stress_at_nodes(mesh, material, loads, u) -> Result<NodalStress, Error>`: per region, `(node, σ)` for every
  node of that region's tets, ascending by node, σ the volume-weighted mean, over the node's tets in that region,
  of each tet's stress evaluated at the node itself: on a Tet10 mesh `σ = D (B(node) u − α ΔT(node))` with B
  through the isoparametric Jacobian at the node's own natural coordinates and ΔT the node's, so a strain that is
  linear in the tet is read where it is asked for (on a face: the stress on the face; `nodal_stress` of the
  centroid stresses reads 0.875 of a pure bending stress at the surface of a one-element-deep beam and 0.56 on
  the two-element-deep window of `rumi-structural/tests/window_pressure.rs`). On a Tet4 mesh it is
  `nodal_stress(mesh, element_stress(..))`, value for value. Inputs are checked as `element_stress` checks
  them; a non-positive Jacobian at a node is `Singular` naming the tet and the node. The structural export's
  `sigma_Pa` and `peak_tensile_Pa` are this (ADR-0062).
- Tet10: `solve_elastic` dispatches on `mesh.tet_mids` being non-empty (one entry for both orders). `tet10` holds
  the ten shape functions (VTK node order), their gradients through the isoparametric Jacobian (so curved
  mid-edge nodes are honoured) and two Keast (1986) rules: degree 2 (4 points, all weights positive) for
  the stiffness, degree 3 (5 points, one negative weight) for the thermal load (B times a quadratic ΔT) and
  the consistent body force (N times a corner-linear b, as Tet4: cubic, so exact). ΔT is interpolated by the
  shape functions from all ten nodes; the body force linearly from the four corners (mid-edge values are not read). A non-positive Jacobian at a quadrature point is `Error::Singular` naming
  the tet.
- Element kernels (`tet4`, `tet10`, `elastic`'s B and D) and matrices are crate-private.

## Test
`cargo test -p rumi-fem`. The tests need `gmsh` on `PATH` (`tools/oracle-gmsh/README.md`); they fail, never
skip, without it. `tests/patch.rs` builds a 2×2×2-cell Kuhn cube, fixes a linear T on both z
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
u = α ΔT̄·x (ΔT̄ the tet's mean) is stress-free. The unit tests in
`tet10` checks the shape functions (partition of unity, nodal delta) and that both rules integrate every
monomial to their degree exactly (a!b!c!/(a+b+c+3)!); `tet10_gravity_column_is_exact` solves a gravity column
(ν = 0) on a Kuhn box promoted to Tet10 and gets u_z = −ρ|g|(Lz z − z²/2)/E to roundoff; a mirrored Tet10 is
`Singular`. The promotion helper `promote_tet10` (beside `one_tet`, test-only) puts mid-edge nodes at chord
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
`FORCE_REL` in `tests/tolerances.rs`.
