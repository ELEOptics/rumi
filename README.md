# rumi

rumi works out how a part or an assembly warms up, bends and shifts when you heat it, load it or bolt it down. You
give it the geometry (dimensions or a STEP file), the materials, the loads and the supports. It builds the mesh,
solves for the temperature, then for the displacement and stress, and writes the result at every node of every named
face. The STEP reader, the mesher and the solvers are its own, written in Rust. For STEP files that its mesher can't
handle yet, it can run [Gmsh](https://gmsh.info) instead.

It was built for optical instruments, where a few hundred nanometers matter. It is the thermal and structural half of a
STOP analysis (structural, thermal and optical performance), but nothing in it is specific to optics. The name stands
for Rust Unified Multi-physics Implementation.

<img src="docs/images/lens-barrel.svg" width="660" alt="Three lenses in a barrel, cut open and colored by temperature. The first lens is the hottest, 18 K above the barrel at its center.">

*Three glass lenses in an aluminum barrel absorb 1 W of sunlight. rumi built this assembly from its dimensions, meshed
it, solved it and drew it: `cargo run -p rumi-fea --example lens_barrel`.*

## Try it

You need [Rust](https://rustup.rs). Nothing else has to be installed.

```bash
git clone https://github.com/ELEOptics/rumi.git
```

```bash
cd rumi && cargo run -p rumi-fea --example heated_mirror
```

This makes the back of a glass mirror 1 K warmer than the front, computes how far the mirror bows, and compares every
point of the front face with the exact answer:

```text
mesh         18659 nodes, 11166 tetrahedra
center bow   260.0002 nm computed
             260.0000 nm exact
worst error  0.0002 nm over the 665 nodes of the front face
```

[Getting started](docs/getting-started.md) explains that example, repeats it from the command line with two JSON files,
and goes on to your own STEP files and to driving rumi from an AI agent.

## Is it correct?

[How rumi is checked](docs/verification.md) lists what each result is compared with, how closely it has to agree, and
the test that does it, so you can judge for yourself. In short, rumi is compared with:

- **textbook solutions**: beams, plates, walls, spheres and columns, for temperature, displacement, stress and natural
  frequency;
- **the convergence rate that theory predicts**: refining the mesh has to shrink the error as fast as it should;
- **CalculiX**, an established finite element program: on the same mesh, displacements agree to 1 part in 100,000 and
  temperatures to 0.001 K;
- **OpenCASCADE** (OCCT), an established CAD library: parts read from STEP files agree on their faces and edges, volume,
  area and center of mass.

Every test file names the source of its expected answers. Nothing has been compared with a laboratory measurement yet.

## Is it complete?

No. [What works and what doesn't](docs/status.md) goes into detail.

| | Works today | Missing or limited |
| -- | -- | -- |
| Geometry | Discs, lenses, barrels and spacers from dimensions; solids and simple assemblies from STEP | Nested assemblies; some STEP surface types |
| Meshing | rumi's own tetrahedral mesher, for parts from dimensions and simpler STEP files; or Gmsh, run as a separate program | rumi's own mesher reaches its quality target on 11 of 33 public NIST test parts |
| Thermal | Steady conduction with convection, heat loads and thin joints; transient conduction with fewer kinds of load | Radiation; conductivity that changes with temperature |
| Structural | Linear static: thermal expansion, gravity, pressure, mounts, adhesive layers, bolt preload. Natural frequencies and random vibration | Contact, plasticity, large displacements, shells and beams |

rumi is [on crates.io](https://crates.io/crates/rumi-fea). The API still changes, so expect a new version to break
your code until 1.0.

## Contributing

There is plenty to do, and we would like your help. [CONTRIBUTING.md](CONTRIBUTING.md) has the setup, the few rules
that matter, and places to start: a solution to compare rumi with, a mesher to make sturdier, an element or a load to
add, or an example of your own.

## Written with AI

AI agents running Anthropic's Claude wrote nearly all of this code, working from goals and decisions made by people at
ELE Optics. The `Co-Authored-By` line of a commit names the model. That should change how you read the code: don't
assume that a person has checked every line. It is also why so much of the repository is tests against answers that
don't come from rumi, and why nobody, agent or person, may loosen one of those tests without a decision on record.

We will keep working this way, and contributions written with AI are as welcome as any others
([what we ask of them](CONTRIBUTING.md#using-ai)).

The agents are barred from reading GPL-licensed code, such as Gmsh's and CalculiX's. That covers what they were given,
not what a model may have seen in training. If something here looks copied, please open an issue.

## Architecture

### Layer diagram

A Rust project needs only [`rumi-fea`](crates/rumi-fea/README.md). The rest is split into small crates so that a
change is quick to check and a lower layer can't use a higher one. Each layer uses only the layers below it.

```text
 rumi-fea             the crate for Rust projects: re-exports the ones below
 rumi-cli             the `rumi` command, and servers for AI agents: rumi-mcp-mesh, -thermal, -structural
 ────────────────────────────────────────────────────────────────────────────────────────────────────────
 rumi-thermal         temperature: steady and transient conduction
 rumi-structural      displacement and stress from temperature and loads; vibration
 rumi-fem             elements, assembly, constraints, sparse solves (faer, and CG for large elastic systems)
 ────────────────────────────────────────────────────────────────────────────────────────────────────────
 rumi-mesh-inhouse    STEP or dimensions to tetrahedra, with rumi-mesh-surf (surface) and rumi-mesh-tet (volume);
                      lens shapes to hexahedra and wedges
 rumi-mesh-gmsh       the same through Gmsh, in a separate process; the default for STEP files
 rumi-mesh            the mesh types, and the VTK and JSON files that results are written to
 ────────────────────────────────────────────────────────────────────────────────────────────────────────
 rumi-parts           discs, lenses, barrels and spacers from dimensions, with named faces
 rumi-step            STEP files (AP203, AP214, AP242) to solids
 rumi-brep            solids as faces, edges and trimming curves, with tolerances and queries
 rumi-nurbs           NURBS curves and surfaces
 ────────────────────────────────────────────────────────────────────────────────────────────────────────
 rumi-core            units, tolerances, errors
 rumi-predicates      exact geometric decisions
 rumi-materials       material properties, each with its source and valid temperatures
 rumi-jobs            run directories, provenance, reuse of a same-build run

 Beside the layers
 rumi-validate        checks meshes and solids for broken topology and bad elements
 rumi-kinematic       rigid parts on their seats, and closed-form mount margins
 rumi-ccx             runs CalculiX for the cross-check tests; no solver uses it
 rumi-mesh-score      scores the in-house mesher on a set of STEP files
```

### Data flow

```text
STEP file or dimensions, materials, loads, supports
  → solid with named faces       rumi-step or rumi-parts, as a rumi-brep solid
  → volume mesh, faces named     rumi-mesh-inhouse or rumi-mesh-gmsh
  → temperature                  rumi-thermal
  → displacement and stress      rumi-structural
  → runs/<id>/                   export.json (the fields on each face), result.vtk, manifest.json (provenance)
```

### Rules

Changing one of these takes a decision on record ([how](CONTRIBUTING.md#rules)).

- Dependencies point downward only. No data crate depends on `rumi-validate`, except in its tests.
- The crates from `rumi-core` up to `rumi-step` stay light: they depend on no solver and no server.
- Every mesher returns a `rumi-mesh` `VolumeMesh` and a run id, and the solvers depend on those, never on which mesher
  made them. `MeshRequest.mesher` picks the mesher. A trait is added when a caller needs one.
- Units are types: a length can't be passed where a temperature belongs. A part without a material is an error, never a
  default.
- OCCT, Gmsh and CalculiX run only as separate programs that exchange files with rumi. They are never linked, and their
  source is never read or copied.
- rumi knows no optics. ELE Optics' optics engine, phos-core, and its user interface, phos, build on rumi in
  repositories of their own; rumi depends on neither.

## Layout

| Path | What is there |
| -- | -- |
| `crates/` | the code; each crate has a `README.md` with its purpose, main types and tests |
| `dev_docs/releasing.md` | how a release gets to crates.io |
| `docs/` | for users: [getting started](docs/getting-started.md), [status](docs/status.md), [verification](docs/verification.md), and [`docs/agent-guide.md`](docs/agent-guide.md), the reference for every request field and error |
| `CONVENTIONS.md` | axes, units, tolerances, node order, naming |
| `fixtures/` | STEP files and recorded reference answers for the tests, each with its source |
| `tools/` | wrappers that run Gmsh, CalculiX and Onshape as separate programs |
| `scripts/check.sh` | every check a change has to pass |
| `AGENTS.md` (the same file as `CLAUDE.md`), `agent_docs/` | what the AI agents work from: decisions, specifications, plans, the roadmap and notes. They are written for agents, so expect jargon. For people, the decisions in `agent_docs/adr/` are the most useful part |

## License

[Apache-2.0](LICENSE), copyright 2026 ELE Optics, Inc.

The solid model follows the design of [openNURBS](https://github.com/mcneel/opennurbs), and rumi stands on the Rust
libraries [faer](https://crates.io/crates/faer) (sparse solves), [robust](https://crates.io/crates/robust) (exact
predicates) and [spade](https://crates.io/crates/spade) (2D triangulation). The NIST test parts in `fixtures/` are the
work of the US National Institute of Standards and Technology.
