# ADR-0065: Anisotropic materials in a material frame, and expansion as a curve

Status: accepted (2026-12-08, by the user)
Date: 2026-12-07

Roadmap row `materials-2` (R14; backlog E2-07). Extends ADR-0020 (materials by value, per region) and
builds on ADR-0009 (typed boundaries), ADR-0024 (Tet10) and ADR-0062 (the export's stress). Numbered 0065
because 0063 and 0064 are taken by another branch.

## Context

ADR-0020 gives every solver its material by value, per region, and ends "revisit when a material needs
temperature-dependent properties". Until this row a region's material was isotropic and constant:
`ElasticMaterial { e, nu, alpha }` for the structural run, one `Conductivity` for the thermal run. Three
things the optical bench is built from do not fit. A composite (a carbon-fibre tube, a laminate) is stiff
and nearly non-expanding along its fibres and neither across them. A crystal (silicon, sapphire, calcium
fluoride) has a stiffness with cubic or trigonal symmetry, an expansion and a conductivity that differ
along its axes, and is cut at an angle to them. And a low-expansion material (Zerodur, ULE, Invar) has an
expansion coefficient that changes sign over a few tens of kelvin, so one constant per validity range is
wrong by the amount that matters.

The row's exit holds one thing fixed: isotropic results do not change, to the bit. Every existing run id,
file and test stays as it is.

## Decision

### The general material

A region may be given a **general material** in place of the isotropic one. It is by value and per region,
as ADR-0020 has it, and it is made of:

- **Stiffness**: a 6 × 6 matrix `C` in Pa with `σ = C ε` in Voigt order `[xx, yy, zz, xy, yz, zx]`, the
  order `rumi_fem::element_stress` writes, with **engineering shear strains** (`γ_xy = 2 ε_xy`), so `C_44`
  is the shear modulus `G_xy` itself. It is given in the material frame.
- **Expansion**: a symmetric 3 × 3 tensor `α` in 1/K, in the material frame, with tensor (not engineering)
  shear components: the thermal strain tensor is `ε_th = α ΔT`, and the Voigt vector the solver loads with
  is `[ε_xx, ε_yy, ε_zz, 2 ε_xy, 2 ε_yz, 2 ε_zx]`. Either one constant tensor, or a curve (below).
- **Conductivity** (thermal run): a symmetric 3 × 3 tensor `k` in W/(m·K), in the material frame, heat flux
  `q = −k ∇T`.
- **Material frame**: an orthonormal right-handed triad `x, y, z`, each axis a unit vector written in the
  part's frame (the frame of the mesh's coordinates, `step` in the export). The default is the part's own
  axes. One frame per region.

In the part's frame, with `R = [x y z]` (the axes as columns), a tensor is `R A Rᵀ`. For the stiffness
that is `C' = M C Mᵀ` with `M` the 6 × 6 stress transformation (Bond's matrix) of `R`: for Voigt rows
`I = (i, j)` and columns `J = (a, b)`, `M_IJ = R_ia R_ja` when `a = b` and `R_ia R_jb + R_ib R_ja`
otherwise. With engineering shear strains the strain transforms with `M⁻ᵀ`, which is why the stiffness
takes `M` on both sides and not a strain matrix on one; a 6 × 6 "rotation" that treats the Voigt vectors
as plain vectors is wrong by the factors of two. The solver rotates each region's tensors once and works
in the part's frame, so the stress it returns, `stress.json` and the export's `sigma_Pa` (ADR-0062) stay
in the part's frame. `rumi_fem::MaterialFrame::stress_in_frame` gives a stress in the material frame for
a caller that needs it (a ply's failure criterion).

The types are `rumi_fem::GeneralMaterial { stiffness, expansion, frame }`, `Expansion` (`Constant` or
`Curve`), `ExpansionCurve`, `MaterialFrame`, and `ConductivityTensor { k, frame }`. Nine engineering
constants are a convenience on top, not the contract: `rumi_fem::EngineeringConstants` (E₁, E₂, E₃, ν₁₂,
ν₁₃, ν₂₃, G₁₂, G₂₃, G₃₁, with `ν_ij = −ε_j / ε_i` under a uniaxial stress along `i`) builds the stiffness by
inverting the compliance.

### Expansion as a curve

A curve is a table of temperature against the **instantaneous** coefficient `α(T) = dε_th/dT` (the tangent
coefficient, not a secant or mean coefficient from a reference temperature), strictly increasing in
temperature, with at least two points, linear between points. The thermal strain at temperature `T` is

`ε_th(T) = ∫ α(τ) dτ` from the run's stress-free temperature `t_ref` to `T`,

integrated exactly (the trapezoid rule on each piece of a piecewise linear function is exact). A
temperature outside the table, `t_ref` included, is an error naming the temperature (and the node it is
at), never an extrapolation and never a clamp of a given value. For a general material every component of
the tensor has its own column; an isotropic material with a curve is the general material with an
isotropic stiffness and `α(T)` times the identity.

Where the integral is evaluated:

| Element | Load `∫ Bᵀ C ε_th` | `element_stress` | `stress_at_nodes` |
| -- | -- | -- | -- |
| Tet4 | at the tet's mean nodal temperature (its centroid), one value per tet | the same value | the same value (one stress per tet) |
| Tet10 | at each point of the degree-3 rule, at the temperature interpolated there by the ten shape functions | at the temperature interpolated at the centroid | at the node's own temperature |

This is where the constant-coefficient path evaluates `ΔT`, so a constant table gives the constant
coefficient's result, and a body at a uniform temperature is stress-free whatever the curve. For a
constant coefficient the Tet4 value is exact; with a curve and a temperature gradient it is the one-point
rule, second order in the element size like the element itself. A Tet10's quadratic interpolant can pass
its nodal values between nodes; every nodal temperature is checked against the table, and a quadrature
point's interpolated temperature beyond the table's end is taken at the end.

### What is validated, and with what tolerance

`GeneralMaterial::check` and `ConductivityTensor::check`, which every solve calls and a caller can call
first to refuse a request early:

| Check | Rule | Tolerance |
| -- | -- | -- |
| stiffness, expansion and conductivity are finite | every entry | none |
| stiffness is symmetric | `abs(C_ij − C_ji) ≤ tol · max abs(C)` | `rumi_core::tolerance::MATERIAL_TENSOR` |
| expansion and conductivity are symmetric | the same on the 3 × 3 | `MATERIAL_TENSOR` |
| stiffness and conductivity are positive definite | the Cholesky factorization of the symmetric part has only positive pivots | none (a sign test) |
| frame is orthonormal | `abs(a · b − δ_ab) ≤ tol` for every pair of axes | `MATERIAL_TENSOR` |
| frame is right-handed | `(x × y) · z > 0` | none (a sign test) |
| curve | at least two points, temperatures finite and strictly increasing, every tensor symmetric | `MATERIAL_TENSOR` for the symmetry |

`MATERIAL_TENSOR` is one new constant in `rumi-core::tolerance` (a Core path): 1e-9, relative. It is in
`rumi-core` and not in a crate's `tests/tolerances.rs` because library code compares against it. A tensor
rotated or inverted in `f64` is symmetric, and a triad built from `sin` and `cos` orthonormal, to about
1e-15, so 1e-9 is six decades above round-off; an error `δ` in a frame or in a symmetric pair moves every
strain by about `δ`, so anything accepted is four decades inside the cross-check tolerance (`XCHECK_U_REL`,
1e-5). A matrix typed to fewer than nine digits is refused rather than silently used. The solver uses the
symmetric part `(C + Cᵀ) / 2`.

### How a run takes it

`rumi-fem` gains functions beside the isotropic ones (`solve_elastic_general`, `element_stress_general`,
`stress_at_nodes_general`, `reactions_general`, `solve_conduction_general`); no existing signature or
struct changes. `rumi-structural` and `rumi-thermal` take the general materials as an optional map from
region name to material, through new functions (`StaticOptions` and `SteadyLoads` are built by struct
literal in tests of other crates, so they gain no field). A region is isotropic unless it is in that map;
every region is in exactly one of the two maps. The map is a run input (`general_material`,
`conductivity_tensor`) only when it is not empty, so a run without it keeps its id and its bytes, and with
an empty map the new function is the old one. When a run has a general material, every region is solved
through the general kernels (an isotropic region as an isotropic stiffness), so one run has one code path.

## Alternatives

- **Nine engineering constants only** (E₁, E₂, E₃, ν₁₂, ν₁₃, ν₂₃, G₁₂, G₂₃, G₃₁): what a composite's data
  sheet gives, and what `EngineeringConstants` accepts. But it cannot say a trigonal crystal (sapphire's
  `C₁₄`) or a monoclinic ply stack, the major and minor Poisson's ratios are a known source of error
  (`ν₁₂/E₁ = ν₂₁/E₂`), and a crystal's data are published as `C_ij`. The stiffness is the contract and the
  constants a constructor.
- **A stiffness per element**: it would carry a frame that turns through the part (a wound tube's hoop
  direction, a curved laminate). It breaks ADR-0020's "per region", multiplies a run's inputs by the
  element count, and ties a material to one mesh, so the same request on a refined mesh is a different
  request. A part whose frame turns is split into regions today; a frame given as a field (cylindrical
  about an axis) is the additive step if a wound part needs it. `rumi-fem` itself takes one reference per
  tet, as its isotropic functions take one value per tet, so that step needs no change there.
- **Euler angles for the frame**: three numbers instead of nine, but twelve conventions (which axes, in
  which order, intrinsic or extrinsic, active or passive), and the wrong one fails silently with a
  plausible result. A triad says what it is, is what a CAD system reports for a part's axes, and is
  checked (orthonormal, right-handed).
- **A secant (mean) coefficient table**, as dilatometer reports and CalculiX's `*EXPANSION` have it: the
  strain is then `ᾱ(T) (T − T₀)` for the one reference temperature `T₀` the table was measured from, and a
  run whose stress-free temperature is another needs a correction that is easy to forget. The
  instantaneous coefficient has no reference temperature and its integral is the definition.
- **Changing `ElasticMaterial` or the isotropic kernels to the general form**: one code path, but the
  isotropic thermal load `α ΔT (C₁₁ + C₁₂ + C₁₃)` and `C ε_th` differ in the last bits, so every isotropic
  result, recorded export and run would move. The row's exit forbids it.

## Consequences

- Composites and crystals can be solved at the angle they are cut at, and low-expansion materials with
  their curve. An isotropic run is untouched: same functions, same bits, same run ids
  (`rumi-structural/tests/general_material.rs` and `rumi-thermal/tests/conductivity_tensor.rs` hold an
  empty map to the old run's id and files).
- One new Core constant, `rumi_core::tolerance::MATERIAL_TENSOR`. No new unit: a triad's components are
  `Ratio`, the tensors' entries `Stress`, `Cte` and `Conductivity`.
- `rumi_fem::Error` (non-exhaustive) gains `Material` (a tensor, frame or table that fails a check) and
  `OutsideCurve` (a temperature outside an expansion table).
- The cross-check against CalculiX (`rumi-ccx`) writes `*ELASTIC, TYPE=ORTHO`, `*EXPANSION, TYPE=ORTHO`,
  `*CONDUCTIVITY, TYPE=ORTHO` and `*ORIENTATION` from the user manual's keyword descriptions: an
  orthotropic material in a turned frame. A stiffness that is not orthotropic in its frame goes out as the
  21 constants of `TYPE=ANISO`, whose order the manual gives in full. What the deck cannot hold is refused
  by the deck writer, not by the solver: an expansion table (CalculiX's table is the secant one of the
  alternative above, so the same points are not the same strain between them), and an expansion or a
  conductivity with off-diagonal terms in its frame (the manual does not say whether `TYPE=ANISO`'s `α12`
  is the tensor or the engineering term). The expansion table is therefore checked against closed forms
  only, not against CalculiX.
- `rumi-materials` records stay isotropic and constant; a record with a curve or a tensor is a later row's
  (the type now exists for it to fill).
- Properties other than expansion (stiffness, conductivity) are still constant in temperature. A stiffness
  that changes with temperature makes the problem's matrix depend on the thermal run's field; nothing
  here blocks it, and nothing here does it.
- The MCP requests gain optional fields (spec E8-01, amended as proposed with this row).
- Revisit when a part needs a frame that turns through it (a field of frames), when a material needs a
  stiffness or a conductivity that depends on temperature, or when a cell kind other than tetrahedra is
  solved (hexahedra and wedges take the same `C`, `α` and `M`).
