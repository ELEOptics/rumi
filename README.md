# stopkit

The geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance)
analysis for optomechanical assemblies, in Rust. It takes a STEP assembly, materials, loads and boundary
conditions; it builds a B-rep, meshes it, solves the thermal and structural response, and returns
temperature and displacement fields on tagged faces and elements. aurora, ELEO's optics engine, depends on
stopkit and builds the optical half on top: surface fits, perturbations, wavefront and pointing
evaluation (ADR-0014). stopkit knows no optics. Agents drive it through MCP servers, one per discipline;
a CLI mirrors every tool.

**Status:** planning; no code yet. The roadmap is `agent_docs/roadmaps/stopkit.md` (issue #1).

Owned by ELEO; private and proprietary (`LICENSE.md`, ADR-0013). Clean-room (ADR-0002): no GPL-family source; OCCT and Gmsh run only as
subprocesses exchanging files.

## Architecture (target)

### Layer diagram

```
 aurora (separate repo, depends on stopkit): RBM/Zernike fits, dn/dT, perturb + evaluate, STOP pipeline,
                                             optics and STOP MCP servers
 ════════════════════════════════════════════════════════════════════════════════
 MCP servers (sk-mcp-geom, -mesh, -thermal, -structural)   sk-cli
 ────────────────────────────────────────────────────────────────────────────────
 sk-thermal     sk-structural            solvers; fields out on tagged faces/elements
 sk-fem         elements, quadrature, assembly, BCs, sparse solve (faer)
 ────────────────────────────────────────────────────────────────────────────────
 sk-mesh-tet    sk-mesh-surf   sk-mesh-axi   sk-mesh-gmsh (subprocess, temporary)
 sk-mesh        Mesh types, Mesher trait, sizing fields, IO (VTK, MSH, OBJ)
 ────────────────────────────────────────────────────────────────────────────────
 sk-brep        ON_Brep port: topology, trims, pcurves, tolerances, queries
 sk-step        STEP AP203/214/242 subset → sk-brep (on `ruststep`)
 sk-geom-occt   OCCT subprocess client (STEP, heal, tessellate)  [oracle + v1 backend]
 sk-nurbs       NURBS curves/surfaces, evaluation, derivatives (moved from aurora_tools)
 ────────────────────────────────────────────────────────────────────────────────
 sk-predicates  exact orient/insphere/incircle (+ interval filter)
 sk-validate    invariant checkers for every structure above
 sk-materials   thermo-mechanical materials DB with citations and validity ranges
 sk-jobs        run dirs, manifests, content-hash cache, provenance DAG
 sk-core        units, frames, tolerances, error types, ids
```

Rules (Core: changing them needs a change request):
- aurora depends on stopkit, never the reverse. No stopkit crate depends on an ELEO crate (ADR-0014).
- Dependencies point downward only. `sk-validate` may depend on any data crate; no data crate depends on `sk-validate` except in `dev-dependencies`.
- Every solver and mesher is reachable through a trait (`Mesher`, `ThermalSolver`, `StructuralSolver`, `CadBackend`). Backends are swappable.
- Subprocess backends (`sk-geom-occt`, `sk-mesh-gmsh`) exchange files only. No linking. This is the license boundary.
- The crates aurora consumes directly (`sk-core` through `sk-step`) stay dependency-light: no solver or MCP dependencies.

### Data flow for one STOP run

```
STEP + materials + loads + BCs
  → sk-step (or sk-geom-occt) → sk-brep model, faces tagged
  → sk-mesh-surf → watertight surface mesh, face tags preserved
  → sk-mesh-tet  → volume mesh, optical faces as tagged face sets (opt:<surface_id>)
  → sk-thermal   → nodal temperatures
  → sk-structural (thermal strain + gravity + mounts) → nodal displacements
  → fields on tagged faces and elements, with frames and provenance (sk-jobs)
═══ aurora ═══
  → per optical face: RBM (6-DOF) + residual → Zernike + grid sag; dn/dT per element
  → apply perturbations → evaluate WFE, focus shift, LOS, MTF, (fiber coupling)
```

### Physics scope by version

| Domain | v1 | v1.1 | Later |
|---|---|---|---|
| Thermal | Steady linear conduction; fixed T, flux, convection film, volumetric source | Transient (implicit Euler) | Radiation, orbit-driven loads |
| Structural | Linear elastic static; thermal strain, gravity, point/pressure; fixed/pinned/prescribed; kinematic mount idealizations | Hex elements; bolt preload idealization | Modal, nonlinear |
| Coupling (aurora) | One-way T→U→optics; RBM + Zernike + grid sag; bulk dn/dT | Per-element dn/dT ray-trace; stress birefringence flag | Two-way iteration; adjoint sensitivities |
| Optics (aurora) | Perturb surfaces, evaluate WFE/spot/focus/LOS | MTF, fiber coupling (FSOC) | Polarization |

## Layout

```
CLAUDE.md                 agent entry point: commands, invariants, core paths
CONVENTIONS.md            frames, units, tolerances, NURBS, mesh ordering, Zernike, naming
Cargo.toml                workspace; crates/<crate>/ added as plans need them
scripts/check.sh          the gate: everything CI runs (--fast: only what changed)
agent_docs/agents/        the agent workflow standard (from itrumper/agents)
agent_docs/roadmaps/      stopkit.md: plans in order, open questions, backlog, risks
agent_docs/plans/         one file per plan
agent_docs/adr/           decisions
agent_docs/specs/         one spec per algorithm work item, approved before code (ADR-0012)
agent_docs/knowledge/     everything learned; read before researching
agent_docs/testing/       test harness, immutability, corpus and fixture policy
agent_docs/oracles/       OCCT oracle protocol; Onshape manual procedure
tools/oracle-occt/        (planned) pythonocc scripts, subprocess only
tools/oracle-gmsh/        (planned) Gmsh CLI wrapper, subprocess only, temporary
fixtures/                 (planned) STEP, meshes, optics files; corpus fetched by checksum
```

## Working on it

Agent work follows `agent_docs/agents/workflow.md`: `/plan` scopes a roadmap row into a plan, `/orchestrate`
runs it one work-item issue and one commit at a time. Once per clone: `git config core.hooksPath .githooks`.
