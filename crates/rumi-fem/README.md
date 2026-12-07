# rumi-fem

In-house Tet4 finite elements (ADR-0006), plus Tet10 for elasticity (plan #472, ADR-0024). Steady conduction
and linear elasticity with thermal strain; conduction is Tet4, Hex8 and Wedge6 (plan #2980, ADR-0058; elasticity on hexes and wedges: `solve_elastic_with`): on a Tet10 mesh (`tet_mids` non-empty) it
solves Tet4 on the corner nodes and sets each mid-edge node to the mean of its edge's two corners, and
`reaction` and `convective` stay on corners.

## Key types
- `solve_conduction(mesh, k, source, fixed) -> Result<Conduction, Error>`: assembles `k ∫ ∇N_i·∇N_j` on a
  `rumi_mesh::VolumeMesh` with `k: &[Conductivity]` one per cell (ADR-0058's order: `mesh.tets`, then `hexes`, then `wedges`; constant in each
  cell; coordinates converted mm → m, so `k` is in W/(m·K)) and the consistent load
  `∫ N_i q dV` of the per-node `source` (`HeatGeneration`, W/m³, linear per tet; by the cell's quadrature on a hex or wedge), eliminates the fixed
  nodes, and solves the free ones with `faer`'s sparse Cholesky.
- `solve_conduction_with(mesh, k, source, fixed, convection: &[ConvectiveFace])`: the same with convective
  (Robin) faces. Each `ConvectiveFace { triangles, h: HeatTransferCoeff, t_inf }` adds, per triangle of
  area A, the consistent term `h·A/12·(1 + δ_ab)` to K and `h·T∞·A/3` per node to f (Zienkiewicz, Taylor
  and Zhu, 7th ed., ch. 3); consistent, not lumped, so the reactions still sum to −∫q dV. Convection alone
  holds a part (no fixed node needed); a node both fixed and convective keeps its fixed T.
  `solve_conduction` is this with `&[]`.
- `Conduction`: `temperature` per node; `reaction` per fixed or convective node as `HeatFlow` (W), the heat
  entering the body there from outside (`(K_c T − f_q)_n`, conduction matrix and source load only: positive
  on the hot side, negative on the cold side, summing to minus the heat generated). At a free convective
  node it is its convective heat flow; at a node both fixed and convective, the sum of the two.
  `convective` holds, per `ConvectiveFace` in input order, that face's own flow per node: Σ over its
  triangles of `(f_h − H T)_n`, which sums to h·A·(T∞ − T̄) per triangle (T̄ its mean nodal T). A triangle
  in two faces receives both Robin terms.
- `Error`: `NodeOutOfRange` (a fixed or convective-triangle node not in the mesh), `SourceLength` (a per-node input, `source`, `temperature`, `body_force` or `u`,
  without one value per node, or `k` (one per cell), `material` (one per cell for `solve_elastic`, one per tet for `element_stress`), `mesh.regions`, `sigma` or a non-empty `mesh.tet_mids` without one value per tet), `NotImplemented` (`element_stress` or `nodal_stress` on a mesh with hexes or wedges), `MidNodeInCell` (a hex or wedge corner that is a `tet_mids` node), `Singular` (a mesh part
  with no fixed temperature and no convective face, or displacement components that leave a rigid-body motion free; or a free
  node in no cell; or a hex or wedge with a non-positive Jacobian, or under `Hex8::Incompatible` a non-positive-definite `K_αα`).
- `ElasticMaterial { e: Stress, nu: Ratio, alpha: Cte }`: an isotropic thermo-elastic material.
- `Loads { temperature: &[Temperature], t_ref, body_force: &[[BodyForce; 3]] }`: the per-node loads of
  `solve_elastic`, indexed like `mesh.nodes`. `element_stress` takes it too, so the stress pass uses the
  thermal load of the solve (#113).
- `solve_elastic(mesh, material, loads, fixed) -> Result<Vec<[Length; 3]>, Error>`: isotropic `K u = f`
  with `material: &[ElasticMaterial]` one per cell (ADR-0058's order: tets, then hexes, then wedges;
  constant in each cell) and two loads: the thermal strain `alpha (T - t_ref)` and the consistent load
  `∫ N_i b dV` of the per-node `body_force` (N/m³, linear per tet); `fixed` is `(node, Axis, u)` per
  displacement component (rollers, clamps). Returns u per node in mm. It is `solve_elastic_with` with
  `ElasticOptions::default()`.
- `solve_elastic_with(mesh, material, loads, fixed, &ElasticOptions)`: the same, with the Hex8 formulation
  chosen by `ElasticOptions { hex8: Hex8 }` (`Hex8::Full`, 2×2×2 Gauss, the default, or `Hex8::Incompatible`, the trilinear element plus nine
  incompatible modes condensed per element, softer in bending; ADR-0059). Hexes and wedges are isoparametric (`hex8`, `wedge6`): ∫BᵀDB by each kernel's rule (under `Hex8::Incompatible` the condensed `K_uu − K_uα K_αα⁻¹ K_αu`), ΔT and
  the body force interpolated from the cell's own nodes and both loads integrated by the same rule. A
  non-positive Jacobian is `Error::Singular` naming the cell's nodes (under `Hex8::Incompatible` also a `K_αα` that is not positive definite); a hex or wedge corner in `tet_mids`
  is `MidNodeInCell`, one outside the mesh `NodeOutOfRange`. `element_stress` and `nodal_stress` do not
  yet handle hexes or wedges: both return `Error::NotImplemented` (row AX) on such a mesh.
- `element_stress(mesh, material, loads, u) -> Result<Vec<[Stress; 6]>, Error>`: per-tet stress
  `σ = D (B u − α ΔT [1, 1, 1, 0, 0, 0])` in Pa, Voigt `[xx, yy, zz, xy, yz, zx]`, for the `u` (mm, per
  node) `solve_elastic` returns. B and D are the ones its stiffness uses and ΔT is the tet's mean of
  `loads.temperature − loads.t_ref`, so a solved `u` gives the stress of that solve; Tet4 stress is
  constant in each tet; on a Tet10 mesh (`tet_mids` non-empty) it is one stress per tet at its centroid
  (ADR-0024), B through the isoparametric Jacobian, ΔT interpolated from the ten nodes. `loads.body_force`
  does not enter. `material` is one per tet here. A mesh with hexes or wedges returns `Error::NotImplemented`
  (row AX), before any other check.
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
  nodes, mid-edge nodes included. A mesh with hexes or wedges returns `Error::NotImplemented` (row AX),
  before any length check.
- Tet10: `solve_elastic` dispatches on `mesh.tet_mids` being non-empty (one entry for both orders). `tet10` holds
  the ten shape functions (VTK node order), their gradients through the isoparametric Jacobian (so curved
  mid-edge nodes are honoured) and two Keast (1986) rules: degree 2 (4 points, all weights positive) for
  the stiffness, degree 3 (5 points, one negative weight) for the thermal load (B times a quadratic ΔT) and
  the consistent body force (N times a corner-linear b, as Tet4: cubic, so exact). ΔT is interpolated by the
  shape functions from all ten nodes; the body force linearly from the four corners (mid-edge values are not read). A non-positive Jacobian at a quadrature point is `Error::Singular` naming
  the tet.
- Element kernels (`tet4`, `tet10`, `hex8`, `wedge6`, `elastic`'s B and D) and matrices are crate-private.

## Test
`cargo test -p rumi-fem`. The tests need `gmsh` on `PATH` (`tools/oracle-gmsh/README.md`); they fail, never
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
stiffness is symmetric with exactly the six rigid-body modes as null space. `stress::tests::hex_mesh_stress_is_not_implemented` checks that `element_stress` and
`nodal_stress` return `NotImplemented` on a mesh with a hex or a wedge. The unit tests in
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
(`short_tet_mids_is_source_length`).
