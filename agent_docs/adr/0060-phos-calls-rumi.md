# ADR-0060: Phos and phos-core call rumi directly; Phos runs the STOP chain

Status: accepted (2026-12-08, by the user, with the revision that phos-core calls rumi directly too)
Date: 2026-12-07; revised 2026-12-08

Roadmap row `mirror-under-load` (R12), from the user's interview of 2026-12-07 (`roadmap-history.md`, Row notes,
`### STOP for Phos`). Supersedes ADR-0014 in part: "the STOP pipeline" is no longer phos-core's. Meets ADR-0017's
Revisit ("if phos takes over any of phos-core's role toward rumi"). Builds on ADR-0010 (provenance), ADR-0018
(the field export) and ADR-0020 (materials by value). Numbered 0060 because 0057 to 0059 are taken by plans in
flight ([#2664], [#2980]).

## Context

ADR-0014 made phos-core the consumer of rumi: phos-core was to call rumi's tools, read the fields and run the
STOP pipeline. Phos (the desktop application, ADR-0017) now has to run STOP end to end for its user: it holds
the project (the prescription, the mounts, the load cases), shows progress, and keeps each run's record. If
phos-core called rumi, the optical engine would link a mesher and two solvers, and Phos would reach rumi only
through it. The user decided on 2026-12-07 that Phos runs the chain. The first run, a flat mirror under its
own weight and a gradient, needs the boundary fixed before Phos builds its worker on it.

## Decision

Phos and phos-core both call rumi directly: each may link rumi's crates and call their functions (or run the
`rumi` binary), with the request types of spec E8-01, at a pinned git revision. Phos runs the STOP chain for its
user: it calls rumi's tools in order, keeps the job and its record, and gives phos-core the runs it needs.
phos-core calls rumi itself where its own work needs it (for example re-running a load case inside an optical
evaluation, or reading a run's export by its id); it does not have to go through Phos. rumi links no ELEO crate
and knows no optics (ADR-0014, unchanged). Whoever calls, the fields cross by the export (ADR-0018, `version`
1): it is the one versioned contract for results; the request types and the crates' public functions are the
contract for calls (a breaking change to either is a Core change with a follow-up in the repository that uses
it).

The user's interview of 2026-12-07 first had phos-core read only the export, linking no rumi crate; on
2026-12-08 the user decided that phos and phos-core both call rumi directly ("that's what should be happening").

```mermaid
flowchart LR
  P[Phos: project, load case, job] -- requests --> R[rumi: mesh, thermal, structural, modal]
  R -- "run ids, export.json" --> P
  C[phos-core: fit, figure, wavefront] -- requests --> R
  R -- "run ids, export.json" --> C
  P -- "run ids, prescription" --> C
  C -- optical results --> P
```

What a caller (Phos, or phos-core) passes, one request per tool, in the order mesh, thermal, structural (the request types of
`agent_docs/specs/E8-01-mcp-tools.md`; the same JSON through the `rumi` command line, the MCP servers, or the
crates' functions, which each caller pins by git revision):

| Phos passes | As | Today | Later rows |
| -- | -- | -- | -- |
| the part's geometry | a STEP file, with a face map naming its optical faces `opt:<n>` (phos-core's interface index, ADR-0023) and the faces a load or a mount names | `fixtures/mirror/mirror.step` and `mirror.faces.json`, meshed by Gmsh, a development tool | part parameters, which rumi's kernel builds as a tagged B-rep and meshes in-house (`own-meshers`); an imported STEP's faces matched by value (`step-faces`) |
| the mesh | size, element order, mesher | Tet10 on the Gmsh path | in-house Tet10 (`own-meshers`) |
| materials | constants by value per region (ADR-0020); Phos owns which material a part is | isotropic E, ν, α, k | tensors and curves (`materials-2`) |
| the load case | temperatures, a body force, mounts by face name or point (ADR-0019) | fixed temperatures on plane faces, one body force, `Mount::Face` and `Mount::Point` | loads on any named face, gravity per region (`loads-by-face`) |
| where runs live | a runs root | a directory Phos owns | the same |

What a caller gets back:

- a run id per tool call, the hash of the request and its upstream runs (ADR-0010): the same request gives the
  same id and, within one build of rumi, is reused, never rewritten (a run another build wrote is computed
  again), so a job Phos repeats or resumes costs nothing twice;
- each run's directory under the runs root, of which `export.json` is the contract. Its `faces` hold, per
  boundary face tag, the nodes, their coordinates and `T_K` or `u_mm`, in the frame of the geometry Phos
  passed. Every other file of a run (`nodal.json`, `fields.json`, `stress.json`, `result.vtk`) is rumi's own
  and may change without a version; a field Phos or phos-core needs from them is added to the export
  (`export-fields`);
- on failure, an error kind and a detail (`docs/agent-guide.md`, Errors), and no partial run: a failed or
  killed call leaves nothing under a run id, so Phos's worker may stop a job at any time.

rumi's side of a job is a synchronous function call that reads its request and its upstream runs and writes
one run directory. How each caller hosts it (linking the crates, or the `rumi` binary) is that repository's
decision, in its own ADR; rumi keeps both ways working, and a breaking change to either is a Core change with
a follow-up in each repository that uses it. Two callers may share a runs root: a run id is the hash of its
inputs, so the same request from Phos and from phos-core names one run, computed once.

## Alternatives

- Only Phos calls rumi and phos-core reads the export alone (this ADR as first proposed on 2026-12-07): it keeps
  the meshers and solvers out of phos-core's build, but phos-core could not run or re-run a load case inside its
  own evaluation and every such need would go through Phos. Rejected by the user on 2026-12-08.
- Only phos-core calls rumi (ADR-0014 as written): Phos's job, progress and run record would wrap a call two
  layers down.
- rumi calls phos-core, or returns optical quantities (Zernike terms, a line of sight): rumi would know
  optics and the two engines would depend on each other, the reason for ADR-0014.
- Phos reads rumi's internal files (`nodal.json`, `stress.json`) directly: every such file becomes a second
  contract with no version.

## Consequences

- What of ADR-0014 is superseded: who runs the STOP pipeline (Phos, not phos-core), and so who calls rumi's
  tools and reads its runs. What holds: the dependency runs one way and rumi links no ELEO crate; rumi knows
  no optics and its output ends at fields; phos-core owns everything optical (fits of optical surfaces, dn/dT,
  perturbations, evaluation). ADR-0014's Status line says so.
- phos-core may link rumi's crates (the tools' crates and, as ADR-0014 already allows, the geometry crates
  `rumi-core` through `rumi-step`; the roadmap's OQ-1), and pays for the meshers and solvers in its build when it
  does. The dependency still runs one way: rumi links neither.
- rumi has two direct callers: Phos and phos-core both call its tools or link its crates and read its exports.
  A breaking change to a request type, a public function either uses, or the export needs a follow-up in each
  repository that uses it; the export's form is the directing session's to change (roadmap, Decision rights),
  and an additive key needs no version.
- rumi's fixtures become shared: `fixtures/mirror/` holds the geometry, the requests and a recorded export of
  the first run, which phos-core's reader and Phos's chain test read at a pinned revision.
- The roadmap's OQ-9 (fold rumi into phos-core) kill criterion is read on breaking changes to the export only.
- Gmsh stays a development tool and an oracle: a shipped Phos meshes with rumi's own meshers
  (`own-meshers`, `step-faces`), and this ADR's "today" column is not what ships.
- Revisit when Phos or phos-core needs rumi on another machine (a remote worker: the runs root and the STEP path are then
  not shared files), or when a third consumer reads the export.

[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2980]: https://github.com/ELEOptics/rumi/issues/2980
