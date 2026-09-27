# rumi-fem

In-house Tet4 finite elements (ADR-0006). Walking-skeleton subset of plan #4: steady conduction; elasticity
is #15, Tet10 later.

## Key types
- `solve_conduction(mesh, k, fixed) -> Result<Conduction, Error>`: assembles `k ∫ ∇N_i·∇N_j` on a
  `rumi_mesh::VolumeMesh` (coordinates converted mm → m, so `k` is in W/(m·K)), eliminates the fixed
  nodes, and solves the free ones with `faer`'s sparse Cholesky.
- `Conduction`: `temperature` per node; `reaction` per fixed node as `HeatFlow` (W), the heat entering the
  body there (`(K T)_n`: positive on the hot side, negative on the cold side, summing to zero).
- `Error`: `NodeOutOfRange`, `Singular` (a mesh part with no fixed node, or a free node in no tet).
- Element kernels (`tet4`) and matrices are crate-private.

## Test
`cargo test -p rumi-fem`. `tests/patch.rs` builds a 2×2×2-cell Kuhn cube, fixes a linear T on both z
faces, and checks every node's T and the face heat flows against k·A·ΔT/L.
