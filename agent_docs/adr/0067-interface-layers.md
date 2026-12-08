# ADR-0067: Interface layers on node-matched face pairs: a joint's conductance and a bond's stiffness

Status: accepted (2026-12-08, by the user)
Date: 2026-12-07

Roadmap row `interface-layers` (R14; backlog E6-10). Builds on ADR-0006 (in-house FEM), ADR-0009 (typed
boundaries), ADR-0019 (mounts by elimination), ADR-0024 (Tet10), ADR-0054 (assembly face tags) and ADR-0062
(the field export). Numbered 0067 because 0060 to 0066 are taken.

## Context

A lens is held in its cell by an adhesive or an elastomer, and heat crosses a bolted or clamped joint through a
contact conductance. Today a bonded assembly's mesh is conformal across an interface: the two regions share the
interface's nodes (`rumi-mesh-gmsh` fragments the solids; `rumi-mesh-inhouse` merges the overlay's shared
triangles), so neither a temperature nor a displacement can jump across it. The row asks for a layer between two
faces with a thermal conductance, and with a normal and a shear stiffness and its own expansion, "on the tie's
machinery". The tie (roadmap row AU: multi-point constraints and the tie of two non-matching tagged faces) is not
merged and not started, so that machinery does not exist.

Neither mesher gives the interface a face tag: Gmsh's reader drops a surface that `$Entities` lists as bounding
two volumes (`rumi_mesh::read_msh`), and the in-house assembly drops the overlay's shared triangles from
`boundary` (a wholly bonded face has no tag, ADR-0054). Both name each region: the part's name (`names.json` on
the Gmsh path, the STEP product or the part's name in-house).

## Decision

### Node-matched face pairs

A layer lies on a list of **node-matched face pairs**: each pair is a triangle of side a and a triangle of side
b, node for node at the same place, and the layer couples the two. The pairs have two sources:

- **(a) now**: a conformal interface of a bonded mesh, **split**. `rumi_mesh::split_interface(mesh, a, b)` gives
  region b its own copy of every node of the interface (a Tet10's mid-edge nodes included), appended after the
  existing nodes in ascending order of the node they copy, and re-points b's tets (and the boundary triangles
  that b's tets own) at the copies. Every other node id, every tet's order, every region and every tag stays as
  it was. It returns the pairs: a's triangle wound counter-clockwise seen from b (its right-hand normal points
  from a to b), b's triangle the same corners in the same order, and on a Tet10 mesh each side's three mid-edge
  nodes (edges 0-1, 1-2, 2-0 of the triangle as given).
- **(b) later, when AU lands**: the tie's mapping between two non-matching tagged faces. A pair then carries,
  at each point of a's triangle, the b nodes and the interpolation weights of the point it projects to, in
  place of the identity.

The kernels are written for (b): `rumi-fem` turns the pairs into **interface points**, each with a's nodes and
their shape-function values, b's nodes and their weights, an area weight and the unit normal, and assembles the
layer from those points alone. Source (a) builds b's side with the same shape functions as a's; source (b) adds
a builder that projects, and nothing downstream changes.

The interface's normal is taken from the owning tet's orientation (a's triangle is a face of exactly one tet of
the split mesh, a's; its outward side is from the tet's positive orientation, as `rumi_fem::pressure_load`
does), never from a triangle's node order.

The split refuses (`rumi_mesh::Error::Interface`) a region name the mesh does not have, a and b equal, two
regions that share no triangle, and an interface node that a tet of a third region also uses (three regions
meeting on the interface's rim: copying the node for b alone would open a crack between b and the third
region, and copying it for both is a decision about the third region this ADR does not make), and two
regions that also touch outside their shared triangles (along an edge or at a point: a node they would still
share after the copy would pin the layer there, so the split looks for one and refuses).

### The layer's parameters and energy

A layer is of zero thickness in the mesh; its parameters are per unit area.

- **Joint** (thermal): a conductance `h` in W/(m²·K) (`rumi_core::HeatTransferCoeff`). It adds the energy
  `½ ∫ h (T_b − T_a)² dA`: the heat flow per unit area from a to b is `h (T_a − T_b)`.
- **Bond** (mechanical): a normal stiffness `k_n` and a shear stiffness `k_s` per unit area, in Pa/m (the new
  `rumi_core::StiffnessPerArea`), a thickness `t` (`Length`) and its own expansion `α` (`Cte`). With
  `δ = u_b − u_a`, `δ_n = δ · n` and `δ_t = δ − δ_n n` (n the interface's unit normal from a to b), it adds the
  energy `½ ∫ [k_n (δ_n − α t ΔT)² + k_s |δ_t|²] dA`. ΔT is the mean of the two sides' temperatures at the point
  against the stress-free temperature, `(T_a + T_b) / 2 − t_ref`, so the layer's free growth across its thickness
  is `α t ΔT`; in-plane it grows freely (see below). The traction it carries is `k_n (δ_n − α t ΔT)` along n and
  `k_s δ_t` across it.
- A helper gives a bonded disc's stiffnesses from its material: `k_n = E_a' / t` with Gent and Lindley's
  apparent modulus `E_a = E (1 + 2 S²)`, `S = a / (2 t)` the shape factor, and `1 / E_a' = 1 / E_a + 1 / K`; and
  `k_s = G / t`. The caller may instead give `k_n` and `k_s` directly (a measured joint, a strip).

Both terms are consistent surface integrals, as the convective film and the pressure load are. A joint on a
Tet10 mesh couples the corner triangles (Tri3): conduction solves Tet4 on the corners there and a mid-edge node
takes its edge's mean (ADR-0024), so a Tri6 joint would couple nodes that have no equation. A bond on a Tet10
mesh couples the Tri6 of both sides, integrated by the 6-point degree-4 rule `pressure_load` uses (exact on a
straight Tri6, whose `N_a N_b` is of degree 4). A Tet4 bond couples the Tri3.

### Naming a layer in a request

A layer is named by **the two regions it lies between**, `[a, b]`, in that order: n points from a to b, and
b's side gets the new node ids. There is no interface face tag to name instead (Context). When AU lands, a
layer may also be named by two tagged faces; that is AU's request form, added beside this one.

### Runs and files

- `rumi_thermal`: optional `joints` (each the two regions and `h`), a run input only when given. The run
  splits the mesh, in the order the joints are listed, and solves on the split mesh. `nodal.json`, `result.vtk`
  and `export.json` are written on the split mesh: every node id of the original mesh keeps its meaning (on side
  a of each interface, everywhere off it) and the copies are appended, so `nodal.json` has more entries, an
  exported face tag on b's side names b's copies, and an exported region's `nodes` and `cells` use them (the two
  regions of a joint then share no node id). The run writes `interfaces.json`, the joints' region pairs in
  split order, only when it has joints.
- `rumi_structural`: optional `bonds` (each the two regions, `k_n`, `k_s`, `t`, `α`), a run input only when
  given. A structural run on a thermal run with joints reads the thermal run's `interfaces.json`: each joint's
  `[a, b]` must be a bond's `[a, b]` (a temperature jump across an interface the structural run would hold
  bonded has no single temperature for the shared node; such a run is refused naming the joint). The mesh is
  split first by the thermal run's joints in their order, giving the mesh the thermal run solved on node for
  node, then by the remaining bonds in request order; a copy that the thermal run did not make takes the
  temperature of the node it copies. The files are written on that split mesh, as for the thermal run.
- `rumi-mcp`: `joints` on `thermal_steady` and `bonds` on `structural_static`, additive, absent by default
  (spec E8-01, amended with this row).

## What a zero-thickness layer leaves out

- Its **in-plane stiffness**: the bond carries shear across its thickness (`k_s`) but adds nothing to the
  stiffness of the parts along the interface. A layer much softer than the parts makes this negligible; a thick,
  stiff layer (a metal shim) is better meshed as a solid.
- Its **Poisson bulging**, except through the apparent modulus: `k_n` from the helper stands for a whole disc's
  constrained compression; it is a single number per unit area, so a layer's stiffness near its free edge is
  the disc's mean, not the edge's (lower) value.
- Its **mass** and its **heat capacity** (a modal or transient run sees no layer mass) and its **in-plane
  conduction** (a joint conducts only across).
- Its **in-plane expansion**: the layer grows `α t ΔT` across its thickness and is free in-plane, so its in-plane
  thermal mismatch with the parts loads nothing.

## Alternatives

- **Mesh the layer as a solid** (a third region): exact within elasticity and needs no new kernel, but a layer
  25 µm to 1 mm thick between parts meshed at millimetres forces tiny, flat or numerous tets; a conductance
  measured as a number per area has no thickness to mesh. It stays the reference that validates the helper's
  `k_n` (the bonded disc test meshes the disc as a solid and compares its apparent modulus with Gent and
  Lindley's formula, which the helper computes); no test runs a bond against the solid.
- **A penalty tie**: no new unknowns and K stays SPD, but its stiffness is a tolerance with no physical value
  (ADR-0019 rejected it for mounts). The bond is a penalty whose stiffness is physical; with `k_n`, `k_s` large
  it is the penalty tie, which is how the joint test recovers the bonded wall.
- **Wait for AU**: the row would wait on a row not started, and source (a) covers every bonded mesh both meshers
  make today.
- **Split by face tag**: neither mesher tags an interface (Context).

## Consequences

- No new unknowns: the layer adds symmetric positive semi-definite terms to K (and the expansion load to f), so
  faer's sparse Cholesky still applies. A layer between two parts held only through it still holds them
  (`k_n`, `k_s` > 0; `h` > 0), and a part held only through a layer with `k_s` = 0 can slide (Singular).
- Existing solves, run ids and files do not change: the layer enters through new functions
  (`solve_conduction_joined`, `solve_elastic_bonded`, `reactions_bonded`) and new optional run inputs; with no
  layer nothing is split and no float operation changes.
- `rumi_core` gains `StiffnessPerArea` (Pa/m).
- **The rule followed: debug builds run the `rumi-validate` checkers after the split** (`CLAUDE.md`; the user,
  2026-12-08, approved `rumi-validate` as a dependency of `rumi-thermal` and `rumi-structural`, pointing
  downward). After `split_interfaces` each run checks every region of the split mesh, with its side of each
  interface as a face (`rumi_validate::validate_regions`), and a region that fails is `Error::Failed`
  (`split mesh`) naming it; a release build checks nothing there. What this replaced, as first written: an
  exception to the rule: nothing outside the tests validates the split mesh. `split_interface` lives in `rumi-mesh`, a data
  crate that may depend on `rumi-validate` only for its tests, and its callers `rumi-thermal` and
  `rumi-structural` do not depend on `rumi-validate`; adding that edge would point downward but changes their
  `Cargo.toml`, so it is left to the human. The whole split mesh would fail the checkers anyway (coincident
  nodes by design); the check that applies is per region, which `rumi-mesh-gmsh/tests/interface_split.rs` runs
  on the scripted box and the two-slab Gmsh fixture (Tet4 and Tet10), and the split refuses what would break it
  (a third region on the rim, regions touching elsewhere). Revisit when a run crate depends on `rumi-validate`:
  run the per-region check after `split_interfaces` in debug builds there (done, 2026-12-08, as above).
- Covered now: a layer on any conformal interface between two regions whose rim no third region touches and
  which touch nowhere else, Tet4 and Tet10, flat or curved. Not covered: an interface between non-matching
  meshes (AU); an interface whose rim touches a third region; two regions that also touch along an edge or at a
  point; a layer named by face tag; a layer that is not of uniform `h` or uniform stiffness
  over its pair of regions; nonlinear behaviour (opening, sliding, a conductance depending on pressure).
- When AU lands: AU adds a source of pairs (projected weights) and a request form naming two tagged faces; the
  interface-point assembly, the energies, the helper, the run inputs and the files are reused. Redone: the
  split's refusal of a third region may be replaced by AU's tie of the third region; `interfaces.json` gains the
  tie's face names.
- When AS (transient thermal) lands: the joint enters its conductance matrix unchanged; the layer has no heat
  capacity.
- Revisit when a layer needs a contact law, a conductance per area that varies over the interface, or a mass.
