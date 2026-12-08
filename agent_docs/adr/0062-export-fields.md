# ADR-0062: The field export carries stress and the fields inside each region, on request

Status: accepted (2026-12-08, by the user)
Date: 2026-12-07

Roadmap row `export-fields` (R13, and R15's peak stress; backlog E7-10). Extends ADR-0018 additively:
`version` stays 1. Builds on ADR-0010 (provenance), ADR-0024 (Tet10), ADR-0060 (Phos and phos-core call rumi
directly; the export carries the fields). Numbered 0062 because 0057 to 0059 are taken by plans in flight and 0061 by the row
`kinematic`.

## Context

ADR-0018's export gives each boundary face's nodes, coordinates and `T_K` or `u_mm`. The optical half needs
more (ADR-0060): the stress at an optical face's nodes and inside the glass (stress birefringence), the
temperature and displacement inside a region (the index inside a lens), a region's cells (to interpolate
inside it), the peak tensile stress per region (R15: glass survives or not), and what each mount carries.
Today those are in `stress.json`, `stress_nodal.json` and `nodal.json`, which are rumi's own files with no
version (ADR-0060). ADR-0018 already says how a field is added: a new key, no version bump, and a reader
ignores a key it does not know. The exit criterion holds two things fixed: `version` stays 1, and no export
test changes. Several of those tests assert that a run's export has no key outside the committed schema of
the version 1 type, and a recorded export is a fixture other repositories read.

## Decision

A run writes the new keys only when its request asks. The request field is `export` (a run input when it is
not `faces`, so a run that asks nothing keeps its id and its bytes):

| `export` | `export.json` |
| -- | -- |
| `faces` (default) | ADR-0018's file, byte for byte |
| `stress` | also each face's `region`; a structural run adds `T_K` and `sigma_Pa` on each face, `peak_tensile_Pa` and `peak_tensile_node` per region, and `reactions` |
| `regions` | also each region's `nodes`, `xyz_mm`, `cells` and its fields at those nodes |

New keys of a face, index for index with its `nodes`:

| Key | Type | Meaning |
| -- | -- | -- |
| `region` | string | the region whose elements the face bounds, a key of `regions`; absent, and `sigma_Pa` with it, when the face's triangles bound elements of more than one region (a tag on a bonded interface) |
| `sigma_Pa` | array of `[xx, yy, zz, xy, yz, zx]` | each node's stress, Pa, in `frame`: the stress of the face's region at the node: each of that region's elements' stress evaluated at the node itself, their volume-weighted mean (`rumi_fem::stress_at_nodes`); structural runs |
| `T_K` | array of numbers | on a structural run's face too: the temperature the run was solved with, so one file holds the state |

New top-level keys, absent when empty:

| Key | Type | Meaning |
| -- | -- | -- |
| `regions` | object | each region name to the object below; every region of the mesh appears, as an empty object when the run has nothing to say of it (a thermal run with `stress`) |
| `reactions` | array of `{"kind": "roller" or "mount", "index", "force_N": [x, y, z]}` | the force each roller and each mount of the request applies to the body, N, in `frame`, rollers first, each list in request order; structural runs, from `stress` up |

Each region, its arrays index for index with its `nodes`:

| Key | Type | Meaning |
| -- | -- | -- |
| `peak_tensile_Pa` | number | the largest principal stress over the region's stress at its nodes (as `sigma_Pa`), Pa; negative when the whole region is in compression; structural runs |
| `peak_tensile_node` | integer | the node it is at |
| `nodes` | array of integers | every node of the region's cells, mid-edge nodes included, ascending |
| `xyz_mm` | array of `[x, y, z]` | each node's coordinates, mm, in `frame` |
| `cells` | object | cell kind to an array of cells, each its node ids in VTK order (`CONVENTIONS.md`): `tet4`, `tet10`. A later cell kind (hexahedra and wedges, [#2980]) is a new key |
| `T_K` | array of numbers | each node's temperature, K |
| `u_mm` | array of `[ux, uy, uz]` | each node's displacement, mm; structural runs |
| `sigma_Pa` | array of `[xx, yy, zz, xy, yz, zx]` | each node's stress in this region, Pa; structural runs. A node on a bonded interface has one value in each region |

Faces still list corner nodes only on a Tet10 mesh, as ADR-0018's writer does; a region lists all its nodes.
The version 1 type (`rumi_mesh::FieldExport`) and its schema are untouched: they are the version 1 reader,
and the tests parse every extended file with them. The extended type is `rumi_mesh::FullExport`, its schema
`crates/rumi-mesh/schema/export-fields.schema.json` (generated and compared as ADR-0018's is), its writer
`rumi_mesh::write_export_fields`. The core functions are `run_static_exporting` and
`run_steady_meshed_exporting` (and their `on_mesh` forms); the existing functions keep their signatures.

## Alternatives

- Write every new key in every run: the simplest contract, but the existing tests that hold a run's keys to
  the version 1 schema would have to change, a region's fields multiply the file (the mirror at 2.5 mm has
  161,205 nodes against 6,014 on its optical face), and the recorded exports would stop matching a fresh run.
- A second file (`export.regions.json`): the version 1 file never changes, but a reader then joins two files
  by node id, and "one contract" (ADR-0060) becomes two.
- `version` 2 with the regions required: every reader of version 1 is broken for no gain, and ADR-0018 keeps
  a version bump for a renamed key or a changed unit.
- Element stress (per cell) instead of nodal stress: it is what the solver computes, but a reader that
  interpolates inside a region needs values at nodes, and `stress.json` already holds the element values.
- A binary format for the region arrays: revisit when a file's size hurts (ADR-0018's Revisit).

## Consequences

- phos-core reads stress on optical faces and the fields inside a lens with `serde_json` and the schema, as
  before; a reader of version 1 reads every file this ADR allows. phos-core's follow-up (read `sigma_Pa`,
  `regions`) is recorded in the engines programme's pull request, not as an issue: the directing session
  owns that queue.
- `export` is a request field of `thermal_steady` and `structural_static` (spec E8-01, amended) and a run
  input, so a `faces` run and a `regions` run of the same loads are two runs.
- The export's stress at a node is each element's stress evaluated at that node, averaged over the region's
  elements there by volume (`rumi_fem::stress_at_nodes`), so on a face it is the stress on the face (a
  Tet10's strain is linear and is taken at the node, not at the centroid): the window of
  `rumi-structural/tests/window_pressure.rs` reads 0.9999 of the plate's face stress at its centre, where
  the mean of centroid stresses (`rumi_fem::nodal_stress`, which `stress_nodal.json` keeps) reads 0.56. On
  a Tet4 mesh the two are the same (one stress per tet).
- `stress_nodal.json` (`structural_static`'s `nodal_stress: true`, `rumi_fem::nodal_stress`) is deprecated in
  favour of the export's per-region stress (`export: regions`) for that reason (the user, 2026-12-08); it is
  still written, value for value, when asked for.
- The peak tensile stress is the peak of that averaged stress, not of the element stress: it can be
  below the largest single-element value near a stress concentration. A margin against an allowable belongs to the
  kinematic level's tables and to the caller (ADR-0061), not to this file.
- A support's force is `K u − f` (`rumi_fem::reactions`) summed over the displacement components it holds;
  a component two supports hold counts for the first (rollers, then mounts). No moment is written: a
  caller takes it from the faces' nodes if it needs one.
- A region's `cells` use global node ids, so two regions of a bonded assembly share their interface nodes by
  id, and a reader rebuilds the whole mesh from the regions.
- Revisit when a cell kind other than tetrahedra is exported ([#2980]), when a file's size hurts, or when a
  consumer needs element (integration-point) stress.

[#2980]: https://github.com/ELEOptics/rumi/issues/2980
