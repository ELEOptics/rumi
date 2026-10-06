# rumi-fem

In-house Tet4 finite elements (ADR-0006). Walking-skeleton subset of plan #4: steady conduction and linear
elasticity with thermal strain; Tet10 later.

## Key types
- `solve_conduction(mesh, k, source, fixed) -> Result<Conduction, Error>`: assembles `k ∫ ∇N_i·∇N_j` on a
  `rumi_mesh::VolumeMesh` with `k: &[Conductivity]` one per tet (indexed like `mesh.tets`, constant in each
  tet; coordinates converted mm → m, so `k` is in W/(m·K)) and the consistent load
  `∫ N_i q dV` of the per-node `source` (`HeatGeneration`, W/m³, linear per tet), eliminates the fixed
  nodes, and solves the free ones with `faer`'s sparse Cholesky.
- `Conduction`: `temperature` per node; `reaction` per fixed node as `HeatFlow` (W), the heat entering the
  body there (`(K T − f)_n`: positive on the hot side, negative on the cold side, summing to minus the heat
  generated).
- `Error`: `NodeOutOfRange`, `SourceLength` (a per-node input, `source`, `temperature` or `body_force`,
  without one value per node, or `k` or `material` without one value per tet), `Singular` (a mesh part
  with no fixed temperature, or displacement components that leave a rigid-body motion free; or a free
  node in no tet).
- `ElasticMaterial { e: Stress, nu: Ratio, alpha: Cte }`: an isotropic thermo-elastic material.
- `Loads { temperature: &[Temperature], t_ref, body_force: &[[BodyForce; 3]] }`: the per-node loads of
  `solve_elastic`, indexed like `mesh.nodes`.
- `solve_elastic(mesh, material, loads, fixed) -> Result<Vec<[Length; 3]>, Error>`: isotropic `K u = f`
  with `material: &[ElasticMaterial]` one per tet (indexed like `mesh.tets`, constant in each tet) and two
  loads: the thermal strain `alpha (T - t_ref)` and the consistent load `∫ N_i b dV` of the per-node
  `body_force` (N/m³, linear per tet); `fixed` is `(node, Axis, u)` per displacement component (rollers,
  clamps). Returns u per node in mm.
- Element kernels (`tet4`, `elastic`'s B and D) and matrices are crate-private.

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
(ν = 0, rollers on the sides and base) u_z = α₁ΔT·z, then α₁ΔT + α₂ΔT·(z − 1).
