# CONVENTIONS.md

Changing anything here needs an ADR. Agents: read fully before touching geometry, mesh,
or solver code. Convention drift across sessions is a known failure mode.

## Frames and orientation
- All frames right-handed. `Frame { origin, x, y, z }` with orthonormal axes stored explicitly.
- Global frame: `G`. Optical frame: `O`, optical axis is **+Z**, light travels +Z unless
  phos-core's optical model says otherwise (optics live in phos-core, ADR-0014, ADR-0017). Mechanical parts are placed in `G`; the optics
  model carries the `G→O` transform.
- Face normals point **outward** from the solid. A face with `Reversed` sense flips the
  surface normal; the stored surface normal is never mutated.
- Loop orientation: outer loop counter-clockwise in (u,v) when viewed with the outward
  normal toward the viewer; inner loops clockwise.
  A full-turn face of a periodic analytic surface (a cylinder, cone, sphere or torus that goes all the way round) has no seam
  edge. Its two boundary loops *turn*: each closes a whole period from where it starts. The loop that turns `+1` (increasing `u`
  at the low-`v` side, increasing `v` at the high-`u` side) is the outer loop and the one that turns `-1` the inner loop; on a
  `reversed` face the two swap. A hole is an inner loop that does not turn. (E1-06, E3-05, E3-06, plan #2664.)
- Edge sense: each edge has exactly two coedges (trims) in a closed shell, with opposite
  sense. `rumi-validate` checks this.

## Units (internal storage; conversions only at I/O)
| Quantity | Unit | Type |
|---|---|---|
| Length | mm | `Length` |
| Angle | rad | `Angle` |
| Temperature | K | `Temperature` |
| Temperature change (a difference, not absolute) | K | `TemperatureChange` |
| Time | s | `Time` |
| Force | N | `Force` |
| Mass | kg | `Mass` |
| Acceleration | m/s² | `Acceleration` |
| Frequency | Hz (cycles/s, not rad/s) | `Frequency` |
| Acceleration spectral density | (m/s²)²/Hz | `AccelerationPsd` |
| Stress, modulus, pressure | Pa | `Stress` |
| Stiffness per area (a bond layer's k_n, k_s) | Pa/m | `StiffnessPerArea` |
| Density | kg/m³ | `Density` |
| Conductivity | W/(m·K) | `Conductivity` |
| Heat flow | W | `HeatFlow` |
| Heat flux | W/m² | `HeatFlux` |
| Heat transfer coefficient | W/(m²·K) | `HeatTransferCoeff` |
| Heat generation (volumetric) | W/m³ | `HeatGeneration` |
| Body force (per volume) | N/m³ | `BodyForce` |
| Specific heat | J/(kg·K) | `SpecificHeat` |
| CTE | 1/K | `Cte` |
| Ratio (e.g. Poisson) | 1 | `Ratio` |
| dn/dT | 1/K | `DnDt` |
| Wavelength | µm | `Wavelength` |
Mixed mm/m is deliberate (optics and CAD in mm; materials in SI). Conversions are inside
`rumi-core::units`; never hand-convert in solver code.

## Tolerances
Three kinds, three types: `DistTol` (mm), `AngTol` (rad), `ParamTol` (dimensionless, in
the parameter space of a specific curve or surface). Never compare a `ParamTol` to a
distance. B-rep entities carry a local `DistTol` (Jackson-style). Defaults live in
`rumi-core::tolerance` with a justification per constant.

## NURBS and surfaces
- Parameter domain is the knot range `[u_min, u_max]`. Do not normalize to [0,1]. An analytic surface (`Surface::plane`,
  `cylinder`, `cone`, `sphere`, `torus`; plan #2171) has no knots: its parameters are its own, as ISO 10303-42 gives them
  (the periodic one the angle in radians about the axis; the other a length or, for a sphere or a torus's tube, an
  angle), and its domain is the box it is built over, which `domains()` returns and which is never normalized. It
  answers `spans`, `degrees` and `is_rational` as the patch it replaces over that box.
- Degree, not order, in all APIs.
- Weights positive. Rational flag explicit.
- Derivative order requested explicitly; functions return `[S, S_u, S_v, S_uu, S_uv, S_vv]` in that order.

## Meshes
- Node and element ordering follows VTK cell types: Tet4 = VTK_TETRA (10), Tet10 = VTK_QUADRATIC_TETRA (24), Hex8 = 12, Hex20 = 25, Wedge6 = 13, Pyramid5 = VTK_PYRAMID (14), Tri3 = 5, Tri6 = 22, Quad4 = VTK_QUAD (9).
- Positive orientation: signed volume > 0 for every volume element; surface triangles oriented with outward normal.
- Face tags are strings inherited from `rumi-brep` face tags. Never renumber. Optical surfaces are tagged `opt:<surface_id>` where `surface_id` matches the phos-core surface id. rumi treats tags as opaque strings.
- A surface-mesh face whose `rumi-brep` face has no tag is tagged `brep:<face index>` (`FaceId::index()` in the meshed `Brep`; stable for that `Brep` only, never stored; ADR-0032).
- In a mesh of more than one solid, an untagged face `i` of solid `k` (its index in `StepModel::solids`) is `brep:<k>:<i>`; a wholly bonded face has no tag and the indices keep their gaps (ADR-0054).
- Hex8 and Wedge6 have positive signed volume too: a hex's face 0-1-2-3 is counter-clockwise seen from face 4-5-6-7, a wedge's triangle 0-1-2 counter-clockwise seen from triangle 3-4-5. Quad4 boundary faces are outward (counter-clockwise seen from outside), in `boundary_quads` beside `boundary` (ADR-0058).
- Pyramid5 has positive signed volume too: nodes 0-1-2-3 are the quadrilateral base, counter-clockwise seen from the apex, node 4 (ADR-0106).
- Quality metrics reported: min dihedral angle (deg), max aspect ratio, min scaled Jacobian.

## Zernike
Owned by phos-core (ADR-0014, ADR-0017); kept here so both repos read one convention.
- Noll indexing by default; Fringe selectable. Normalized on the surface's clear aperture
  (from the optics model), not on the mesh extent. Report RMS in waves at the evaluation
  wavelength and in nm.

## Errors
- One `Error` enum per crate, all convertible into `rumi_core::Error`. Every variant carries
  enough to act on: entity id, tolerance involved, suggested fix.

## Naming
- Crates: `rumi-<name>`. Modules: snake_case. Types: CamelCase. No abbreviations in public API except `bbox`, `rbm`, `wfe`.
