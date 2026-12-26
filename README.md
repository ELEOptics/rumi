# rumi

**R**ust **U**nified **M**ulti-physics **I**mplementation. The geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance)
analysis for optomechanical assemblies, in Rust. It takes a STEP assembly, materials, loads and boundary
conditions; it builds a B-rep, meshes it, solves the thermal and structural response, and returns
temperature and displacement fields on tagged faces and elements. phos-core (`ELEOptics/phos-core`, formerly
aurora), ELEO's optics engine, builds the optical half from those fields: surface fits,
perturbations, wavefront and pointing evaluation (ADR-0014). phos wraps phos-core and rumi in a GUI (ADR-0017) and runs the STOP chain: it calls rumi and gives phos-core the runs; phos-core calls rumi directly too where its own work needs it (ADR-0060). rumi knows no optics. Agents drive it through MCP servers, one per discipline;
a CLI mirrors every tool.

**Status:** walking skeleton done (plan #4); solver verification in progress (plan #25). The roadmap is
`agent_docs/roadmap.md`.

Owned by ELEO; private and proprietary (`LICENSE.md`, ADR-0013). Clean-room (ADR-0002): no GPL-family source; OCCT, Gmsh and CalculiX run only as
subprocesses exchanging files.

## Architecture (target)

### Layer diagram

```
 phos (GUI, depends on phos-core and rumi): the STOP pipeline; calls rumi, passes runs to phos-core (ADR-0060)
 phos-core (separate repo, calls rumi and reads its export.json): RBM/Zernike fits, dn/dT, perturb + evaluate,
                                            optics MCP servers
 ════════════════════════════════════════════════════════════════════════════════
 MCP servers (rumi-mcp-geom, -mesh, -thermal, -structural)   rumi-cli
 ────────────────────────────────────────────────────────────────────────────────
 rumi-thermal     rumi-structural            solvers; fields out on tagged faces/elements
 rumi-fem         elements, quadrature, assembly, BCs, sparse solve (faer)
 ────────────────────────────────────────────────────────────────────────────────
 rumi-mesh-tet    rumi-mesh-surf   rumi-mesh-axi   rumi-mesh-gmsh (subprocess, default and fallback)   rumi-mesh-inhouse (STEP or parts to tets, `mesher: inhouse`)
 rumi-ccx         CalculiX client (subprocess oracle for the FEM cross-check; no solver depends on it)
 rumi-mesh        Mesh types, Mesher trait, sizing fields, IO (VTK, MSH, OBJ), JSON export (ADR-0018)
 ────────────────────────────────────────────────────────────────────────────────
 rumi-parts       parts from parameters (disc, capped disc, barrel, ring) as tagged B-reps (ADR-0063)
 rumi-brep        ON_Brep port: topology, trims, pcurves, tolerances, queries
 rumi-step        STEP AP203/214/242 subset → rumi-brep (own Part 21 reader, ADR-0028)
 rumi-nurbs       NURBS curves/surfaces, evaluation, derivatives (moved from phos_tools)
 ────────────────────────────────────────────────────────────────────────────────
 rumi-predicates  exact orient/insphere/incircle (+ interval filter)
 rumi-validate    invariant checkers for every structure above
 rumi-materials   cited records of mount metals, glasses and mirror substrates (mechanical and thermal only), by name within a validity range (ADR-0020, ADR-0069)
 rumi-kinematic   rigid parts on seats: motion under temperature and gravity, closed-form mount margins (ADR-0061)
 rumi-jobs        run dirs, manifests, reuse of a same-build run, provenance DAG
 rumi-core        units, frames, tolerances, error types, ids
```

Rules (Core: changing them needs a change request):
- phos-core and phos depend on rumi, never the reverse. No rumi crate depends on an ELEO crate (ADR-0014, ADR-0017).
- Dependencies point downward only. `rumi-validate` may depend on any data crate; no data crate depends on `rumi-validate` except in `dev-dependencies`.
- Backends are swappable at the mesh: every mesher returns a `rumi-mesh` `VolumeMesh` and a run id, and a solver depends on those, never on which mesher made them. `MeshRequest.mesher` picks the mesher (ADR-0005). A trait is added when a caller needs one.
- Subprocess backends (`rumi-mesh-gmsh`, `rumi-ccx`) exchange files only. No linking. This is the license boundary.
- The crates phos-core consumes directly (`rumi-core` through `rumi-step`) stay dependency-light: no solver or MCP dependencies.

### Data flow for one STOP run

```
STEP + materials + loads + BCs
  → rumi-step → rumi-brep model, faces tagged
  → rumi-mesh-surf → watertight surface mesh, face tags preserved
  → rumi-mesh-tet  → volume mesh, optical faces as tagged face sets (opt:<surface_id>)
    (the in-house path, `rumi-mesh-inhouse`, calls these two crates and adds the assembly overlay; its untagged faces
    are `brep:<i>`, or `brep:<k>:<i>` in an assembly, and it names no `opt:` tag; Gmsh is the default and the fallback)
  → rumi-thermal   → nodal temperatures
  → rumi-structural (thermal strain + gravity + mounts) → nodal displacements, per-cell stresses (stress.json)
                     and, on request (nodal_stress: true), per-region nodal stresses (stress_nodal.json;
                     deprecated: the export's regions, ADR-0062, carry the stress at the nodes)
  → fields on tagged faces and elements, with frames and provenance (rumi-jobs):
    each thermal and structural run dir holds export.json (ADR-0018), the file phos-core reads
═══ phos-core ═══
  → per optical face: RBM (6-DOF) + residual → Zernike + grid sag; dn/dT per element
  → apply perturbations → evaluate WFE, focus shift, LOS, MTF, (fiber coupling)
```

Materials are given per region, keyed by the part's STEP name (a part with no name is `gmsh:<volume tag>`);
a region with no material is an error, never a default:

```rust
let k = BTreeMap::from([
    ("metal".to_string(), Conductivity::new(200.0)),
    ("glass".to_string(), Conductivity::new(1.0)),
]);
let thermal = rumi_thermal::run_steady_from_step(&step, Length::new(5.0), &fixed, &k, q, &runs_root)?;
let aluminium = ElasticMaterial { e: Stress::new(70e9), nu: Ratio::new(0.33), alpha: Cte::new(23e-6) };
let silica = ElasticMaterial { e: Stress::new(73e9), nu: Ratio::new(0.17), alpha: Cte::new(0.5e-6) };
let materials = BTreeMap::from([("metal".to_string(), aluminium), ("glass".to_string(), silica)]);
let run = let input = rumi_structural::StaticInput {
    t_ref, materials: &materials, body_force, rollers: &rollers, mounts: &[], nodal_stress: false,
};
let run = rumi_structural::run_static(&thermal, &input, &rumi_structural::StaticOptions::default(), &runs_root)?;
```

### Physics scope by version

| Domain | v1 | v1.1 | Later |
|---|---|---|---|
| Thermal | Steady linear conduction; fixed T, flux, convection film, volumetric source | Transient (implicit Euler) | Radiation, orbit-driven loads |
| Structural | Linear elastic static; thermal strain, gravity, point/pressure; fixed/pinned/prescribed; kinematic mount idealizations; modal (natural frequencies, mode shapes) and random base-shake response (ADR-0066) | Hex elements; bolt preload idealization | Nonlinear |
| Coupling (phos-core) | One-way T→U→optics; RBM + Zernike + grid sag; bulk dn/dT | Per-element dn/dT ray-trace; stress birefringence flag | Two-way iteration; adjoint sensitivities |
| Optics (phos-core) | Perturb surfaces, evaluate WFE/spot/focus/LOS | MTF, fiber coupling (FSOC) | Polarization |

## Layout

```
CLAUDE.md                 agent entry point: commands, invariants, core paths
CONVENTIONS.md            frames, units, tolerances, NURBS, mesh ordering, Zernike, naming
Cargo.toml                workspace; crates/<crate>/ added as plans need them
scripts/check.sh          the gate: everything CI runs (--fast: only what changed)
agent_docs/agents/        the agent workflow standard (from itrumper/agents)
agent_docs/roadmap.md     plans in order, outcomes, kill criteria, open questions, backlog, risks
agent_docs/plans/         one file per plan
agent_docs/adr/           decisions
agent_docs/specs/         one spec per algorithm work item, approved before code (ADR-0012)
agent_docs/knowledge/     everything learned; read before researching
agent_docs/testing/       test harness, immutability, corpus and fixture policy
agent_docs/oracles/       oracle protocols (Gmsh, CalculiX); Onshape manual procedure
crates/rumi-mcp/          tool table and the per-discipline stdio MCP servers (ADR-0008)
crates/rumi-cli/          the `rumi` command line over the same tool table
docs/agent-guide.md       how to run mesh, thermal and structural with `rumi` or the MCP servers
tools/oracle-gmsh/        Gmsh CLI wrapper, subprocess only
tools/oracle-calculix/    CalculiX runner for the cross-check tests, subprocess only
fixtures/                 (planned) STEP, meshes, optics files; corpus fetched by checksum
```

## Working on it

Agent work follows `agent_docs/agents/workflow.md`: `/plan` scopes a roadmap row into a plan, `/orchestrate`
runs it one work-item issue and one commit at a time. Once per clone: `scripts/setup.sh` (git hooks and the gate's tools).
