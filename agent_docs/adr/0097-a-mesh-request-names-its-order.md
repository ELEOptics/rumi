# ADR-0097: a mesh request names its element order

Status: accepted (2026-12-26, the user's answer to "What should a mesh request that leaves out `order` do?": "Refuse it"; the
`tests-changed-approved` label is for the one test below)
Date: 2026-12-26

## Context

`order` says whether a mesh has linear (Tet4) or quadratic (Tet10) tetrahedra, and a request that omits it gets `linear`. Linear
tetrahedra are too stiff in bending, so a displacement, a stress or a frequency solved on them can be far off, and nothing in the result
says so. rumi is about to become a public repository. Changing the default before that affects no outside user; changing it later would
change what their requests mean.

### What `quadratic` costs, and what it brings

Each request ran in both orders at its own element size. Every pair reads `linear` → `quadratic`. Processor time covers the mesh, the
thermal and the structural step, Gmsh included, and is the least of three runs; memory is the largest peak of any one step. Release build
of `5042194b`, Apple M2 Max with 64 GB, while other work kept the machine busy.

| Request | Tetrahedra | Processor time | Memory | Worst error |
| -- | -- | -- | -- | -- |
| Bar with uniform heating, `docs/agent-guide.md` (Gmsh, 5 mm) | 434 | 0.27 → 0.31 s | 50 → 51 MB | none in either |
| Stress in `fixtures/disc` (Gmsh, 5 mm) | 4,265 | 0.43 → 0.90 s | 58 → 252 MB | 3.5 % → 0.2 % |
| `fixtures/mirror` under gravity (Gmsh, 10 mm) | 6,809 | 0.51 → 1.19 s | 64 → 412 MB | 54 % → 0.5 % |
| Heated mirror from parameters (in-house, 10 mm) | 11,444 | 1.10 → 1.99 s | 96 → 461 MB | 64 % → under 0.001 % |
| Three lenses bonded in a barrel (in-house, 2 mm) | 22,627 | 1.63 → 10.0 s | 166 MB → 1.8 GB | 17 % → 2.3 % |

The errors are against closed forms. The barrel has none, so its row compares the lens centers' displacement under a uniform 10 K with
`quadratic` at 1.4 mm.

- **For the same accuracy `quadratic` is far cheaper.** On the heated mirror, `quadratic` at 20 mm takes 0.5 s and is 0.002 nm off a
  displacement of 260 nm. `linear` at 2.5 mm takes 26 s and 2.8 GB, and is still 20 nm off.
- **A temperature gains nothing from it.** Conduction is solved on the corner nodes in both orders (ADR-0024). It costs little there: 0.98
  → 1.08 s for the heated mirror's mesh and thermal steps.

### Where `quadratic` is refused today

A quadratic mesh puts a node in the middle of each edge, on the true surface. Near a small curved feature that can fold an element, and
the solvers refuse a mesh with a folded element.

- **Gmsh, the default mesher, does not check for it.** Of 122 meshes of 42 parts in `fixtures/`, 25 (11 parts, six of them NIST test
  parts) can't be solved for a displacement in `quadratic`, and 38 (15 parts) can't give the stress export, counted at the points where the
  solvers evaluate an element. The refusal comes at the last step, after the mesh and the thermal run, and its advice ("fix a temperature or
  add a convective face") does not help. Six of the 38 were run through the tools from start to end: `linear` solves all six.
- **The in-house mesher does check.** It refuses 7 of 87 meshes (3 parts of 35) at the mesh step, and says to mesh finer. In `linear` it
  makes all seven.

## Decision

**`order` has no default.** `mesh`, and the `mesh` object of `thermal_steady` and `thermal_transient`, refuse a request without it as
`invalid_request`. The message names both values and says when each is right: `linear` for a temperature, `quadratic` for a displacement, a
stress or a frequency. The tools' JSON Schemas list `order` as required, so an MCP client sees it before its first call. A request that names
its order gives the same run, under the same id, as before. Spec E8-01 and the user guides say so.

### Existing tests this ADR changes (ADR-0011)

One test holds the default, and is replaced:

| Test | File | Now | Becomes |
| -- | -- | -- | -- |
| `omitted_order_is_linear` | `crates/rumi-mcp/tests/tools.rs` | a `mesh` request without `order` and one with `linear` give the same run id | `an_omitted_order_is_an_invalid_request`: the request without `order` is `invalid_request`, the message names `linear` and `quadratic`, and no run is written |

Another 57 requests in the MCP and command-line tests omit `order`. They name `linear` instead, and what they expect stays as it is. That
includes the tests of other refusals, which would still pass without the field, but for the wrong reason. `scripts/check-immutable.sh` flags
none of the 57.

## Consequences

- Nobody gets the stiff elements without having asked for them.
- Every request that omits `order` fails until the field is added. In this repository those are the test requests above; the requests in
  `docs/` and in the fixtures already name it.
- phos always sends `order`, and phos-core sends no mesh request, so neither changes. phos has the same trap one level up: its own
  `quadratic` switch is off until the user turns it on. That is a follow-up in phos.
- Someone who names `linear` for a displacement gets no warning. The note described below can be added later without breaking a request.
- Revisit when a folded Gmsh element is found at the mesh step and repaired. `quadratic` can then become the default, and because every
  working request names its order by then, that breaks none of them.

## Considered

- **`quadratic` as the default.** The shortest request would then give the right answer in bending, at the best cost for its accuracy. Not
  yet, for two reasons. The refusals above would become what a user of the default mesher meets on many real parts. And a request that
  omits `order` today would silently give another mesh, another run id and other numbers; at least five tests would fail, the one above
  among them.

  The refusals can probably be repaired, but not with one line. Gmsh documents a setting for it, `Mesh.HighOrderOptimize`. It cleared all
  eight folding parts it was tried on, and raised their meshing time from under 0.5 s to between 0.2 and 16 s. Repairing only the meshes that
  have a fold worked on three parts of four, and Gmsh aborted on the fourth. Either way the Gmsh driver changes
  (`agent_docs/oracles/gmsh.md`), and with it the id of every Gmsh mesh run. Whether the repaired nodes stay on the true surface has not been
  checked.
- **`linear` kept as the default, with a note in the result when a displacement is solved on a linear mesh.** It breaks no request and
  changes no test. But the first answer is still wrong, and the note is easy to miss: the command line prints only a run id, so the note
  would go to stderr. It would also appear where linear elements are exact, as in a body that expands freely, which teaches people to ignore
  it.
- **A default that depends on the analysis.** The mesh is made before rumi knows whether a displacement will follow.
