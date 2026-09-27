# rumi-fem

In-house Tet4 finite elements (ADR-0006). Walking-skeleton subset of plan #4: steady conduction and linear
elasticity with thermal strain; Tet10 later.

## Key types
- `solve_conduction(mesh, k, fixed) -> Result<Conduction, Error>`: assembles `k ∫ ∇N_i·∇N_j` on a
  `rumi_mesh::VolumeMesh` (coordinates converted mm → m, so `k` is in W/(m·K)), eliminates the fixed
  nodes, and solves the free ones with `faer`'s sparse Cholesky.
- `Conduction`: `temperature` per node; `reaction` per fixed node as `HeatFlow` (W), the heat entering the
  body there (`(K T)_n`: positive on the hot side, negative on the cold side, summing to zero).
- `Error`: `NodeOutOfRange`, `Singular` (a mesh part with no fixed temperature, or displacement
  components that leave a rigid-body motion free; or a free node in no tet).
- `solve_elastic(mesh, e, nu, alpha, temperature, t_ref, fixed) -> Result<Vec<[Length; 3]>, Error>`:
  isotropic `K u = f_th` with the thermal strain `alpha (T - t_ref)` as the only load; `fixed` is
  `(node, Axis, u)` per displacement component (rollers, clamps). Returns u per node in mm.
- Element kernels (`tet4`, `elastic`'s B and D) and matrices are crate-private.

## Test
`cargo test -p rumi-fem`. `tests/patch.rs` builds a 2×2×2-cell Kuhn cube, fixes a linear T on both z
faces, and checks every node's T and the face heat flows against k·A·ΔT/L. The unit tests in `src/elastic.rs` are
the elasticity patch tests on the same cube: a linear u is reproduced, uniaxial stress is E·ε in every tet,
and a uniform ΔT on rollers gives u = α·ΔT·x.
