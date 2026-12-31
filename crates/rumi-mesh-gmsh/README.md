# rumi-mesh-gmsh

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

STEP to a Tet4 or Tet10 `VolumeMesh` through the pinned Gmsh, run as a subprocess (ADR-0005, protocol
`agent_docs/oracles/gmsh.md`).

## Key types

- `mesh_step(step, mesh_size, runs_root) -> Result<(Run, VolumeMesh), Error>`: makes a `rumi-jobs` run (a repeated call of the same build reuses the complete run, `Run::start` and `run.hit`, and writes nothing; a failed run is never published)
  (tool `gmsh`, version `GMSH_VERSION`) holding `input.step`, `params.json` and `mesh.py`, runs
  `python3 -I mesh.py` there (Gmsh's Python API, a subprocess that ends when this process does, `src/script.rs`), and returns the mesh read from `mesh.msh`
  with the names from `names.json` applied. `mesh.py` fragments the solids, so bonded parts share one
  conformal mesh. A solid named in the STEP gives its tets that region (`glass`); an unnamed one stays
  `gmsh:<volume tag>`. Face tags are `gmsh:<surface id>`, except faces named by an optional face map.
- `mesh_step_spec(step, &MeshSpec, runs_root)`: `mesh_step` with a `MeshSpec { size, order, boolean_tolerance }`
  (`ElementOrder::{Linear, Quadratic}`). `Linear` is `mesh_step`, the same run; `Quadratic` sets `"order": 2` in `params.json` (protocol v7), so
  Gmsh returns Tet10 on the CAD geometry and the mesh has `tet_mids` and `boundary_mids`. Gmsh puts each boundary mid-edge node on the
  geometry whatever that does to the element, which can fold one beside a small curved feature. Such a mesh is repaired once it has
  passed the checks (`src/repair.rs`, ADR-0100): the curved edges there are made straighter, so their mid-edge nodes leave the geometry.
  `mesh.msh` keeps what Gmsh wrote, and the run's `mesh_notes.json` keeps how far the repair went (`repaired_to`).
- `run_warnings(run_dir) -> Result<Vec<String>, Error>`: what a run warns of, from its `mesh_notes.json`: how many nodes the repair moved,
  which faces they left and by about how much; and how the mesh compares with the part (ADR-0101): it lies farther off a round face than
  `MESH_OFF_RADIUS` (1/8) of its radius, or it could not be compared, because `rumi-step` does not read the STEP file or a face of it. Empty
  for a run with no such file. `mesh_step` says it on stderr (`warning: `), on a new and on a reused run. It compares the mesh the run keeps,
  so after a repair (`src/off_part.rs`; the STEP is read on a thread of its own while Gmsh works). A face between two bonded solids
  is not compared. `tests/off_part.rs`.
- `repair_warnings(run_dir)` and `off_part_warnings(run_dir, mesh, between)`: for a mesh made from the run's by replacing some of its solids
  (`hex_solids` of `rumi-cli`). The first is `run_warnings` without the comparison. The second compares that mesh, triangles and quads,
  with the run's own STEP file, but for the faces `between` two solids.
- `mesh_step_set(step, &MeshSpec, &GmshSettings, runs_root)`: `mesh_step_spec` with `GmshSettings { elements_per_turn, min_size, max_nodes }`
  (`Mesh.MeshSizeFromCurvature`, `Mesh.MeshSizeMin`, and the most nodes at element corners, over which it is `Error::Nodes`), each off when `None`; but `min_size` is the mesh's size / 100 when `elements_per_turn` is given alone (CR #3597), and an element without volume is then `Error::NoVolume`, which names `min_size_mm`. One given is in `params.json` and adds its line to `mesh.py`; with none the
  script, the params and the id are `mesh_step_spec`'s. A value out of its range is `Error::Setting`, naming the setting.
- `open_mesh(run_dir) -> Result<VolumeMesh, Error>`: `read_run`, then `rumi-validate`: reads a `mesh_step` run directory's `mesh.msh` and
  applies the region and face names from its `names.json`, and repairs the mesh again, to the same limit, when `mesh_step` did; the result
  equals the mesh `mesh_step` returned for that run. Use it to load a mesh run later (rumi-structural's `run_static`).
  A face-map name it cannot apply is `Error::FaceMap`; `mesh_step` reports that as `Error::GmshFailed`.
  Two solids with different names whose last `/` component is equal, a named solid whose region starts
  with `gmsh:` (kept for unnamed volumes), or a volume tag named twice with different regions, are
  `Error::RegionName`, naming it or them; `mesh_step` passes it through. Solids with the same raw name
  (instances of one part, or distinct parts a flat export names alike) share one region.
- `read_run(run_dir) -> Result<VolumeMesh, Error>`: `open_mesh` without the validation: the same read, `Error::FaceMap`
  and `Error::RegionName` errors, and the named mesh returned whatever `rumi-validate` thinks of it. For a caller that
  validates itself (the `inspect` tool), so the mesh is checked once.
  Both drop every node no tet uses (Gmsh meshes the orphan surfaces `occ.cut` leaves, #2928), the rest keeping their order,
  and every boundary triangle on a dropped node; a boundary tag left with no triangle is removed.
- `Error::Folded(rumi_validate::Folded)`: a Tet10 mesh with an element folded for a displacement (ADR-0099), from `open_mesh` on a run
  from before the repair, or from `mesh_step` if the repair can't clear a mesh (none is known). Its message starts `invalid mesh`, says
  which element and where, and what to do.
- `mesh_warnings(&VolumeMesh) -> Vec<String>`: the milder case on such a run: a Tet10 element folded only where frequencies or the stress
  at the nodes read it. `tests/folded.rs` covers the repair, the refusal and both warnings.
- `Error::InvalidMesh(Report)`: from `open_mesh` only, never `read_run`: the mesh `open_mesh` read is not a `rumi-validate` pass: it fails a check in
  `rumi_validate::Check::ALL` (index, orientation, conformity, watertightness, manifoldness, Euler), or no
  check ran because it has no tets (`invalid mesh: no check ran`); `mesh_step` passes it through. Its message
  names the first 10 violations (check, face tag or element), separated by `; `, then `; and <k> more` if
  there are others, e.g.
  `invalid mesh: orientation: face "gmsh:1" triangle 0 is wound inward`. The `Report` holds every violation.
- Face map `<stem>.faces.json` beside the STEP: a JSON object from a face name to a point `[x, y, z]` (mm)
  on that face, e.g. `{"glass:top": [5, 5, 50]}`. It is copied into the run as `faces.json` (a hashed
  input). After fragmenting, `mesh.py` finds the one surface within `rumi_core::tolerance::PROBE` (1e-3 mm, for a hand-entered point)
  (passed in `params.json`) of each point and that face's boundary tag becomes the name. A map that
  cannot be applied fails with `Error::GmshFailed`: the cases are the
  [face-map errors](../../agent_docs/oracles/gmsh.md#face-map-errors).
- Heal map `<stem>.heal.json` beside the STEP: `{"drop": [<solid>...], "cut": [[<object>, <tool>]...]}`, a
  solid named by its region (the last `/` component of its Gmsh name). It is copied into the run as `heal.json`
  (a hashed input). Before fragmenting, `mesh.py` removes each `drop` solid and every curve left with no
  surface (free curves go on every run, not only with a heal map), and cuts each pair's object by its tool (the tool stays; the result keeps the object's name).
  An unknown or repeated solid, a cut solid that is also dropped or cut by itself, a cut that consumes
  its object, or one that splits it when a later pair uses it again, fails with `Error::GmshFailed`
  (`heal.json: ...`). Without the file there is no drop and no cut. After `generate(3)` every run, with or
  without the file, merges coincident nodes (`removeDuplicateNodes`), which `fragment` and the cut leave as seam
  duplicates. Every run sets `Geometry.ToleranceBoolean` from
  `params.json`'s `boolean_tolerance_mm` (`MeshSpec.boolean_tolerance`; `mesh_step` uses `IMPORT_BOOLEAN`, 1 µm)
  after merging the STEP, before the heal, so `fragment` bonds solids that overlap or miss by less than that.
- `step_import(step, runs_root) -> Result<(Run, StepSummary), Error>`: imports a STEP file with Gmsh's `occ` kernel
  in a `rumi-jobs` run (tool `gmsh-step-import`, `step_import.py`) and returns what OCCT read: per
  `StepVolume` its faces, edges, degenerate edges and two `StepBbox`es (Gmsh's default and the tessellation's) (the tessellation's at `Mesh.StlAngularDeflection` 0.02 rad),
  an optional `StepMass` (`Area`, `Volume`, centroid from OCCT's `getMass` and `getCenterOfMass`, parsed from
  `mass.json` by `StepSummary::with_masses_json`), plus the free-curve count and the Gmsh and OCCT versions (`StepSummary`, parsed from `summary.json` by
  `StepSummary::from_json`). It is the reference `rumi-step` is tested against: `fixtures/step/<stem>.oracle.json`
  records it for each fixture in `fixtures/step/` (listed in `fixtures/README.md`), and `<stem>.mass.json` the masses (`agent_docs/oracles/gmsh.md`, "step_import").
- `record_oracle(step, out_dir) -> Result<Recorded, Error>`: runs `step_import` and writes `<stem>.oracle.json` and
  `<stem>.mass.json` beside the STEP file's name, or `<stem>.occt-refused.json` when OCCT refuses it.
  `cargo run -p rumi-mesh-gmsh --example record_oracle -- <dir>` does it for every `.stp`/`.step` in `<dir>`
  (`fixtures/step/nist/` was recorded so, with the Gmsh venv on `PATH`).
- `GMSH_VERSION`: the pin, `4.15.2`; any other `gmsh` module is refused.
- `Error::GmshUnavailable`: `python3` missing, `gmsh` not importable, or the wrong version; the message
  names `tools/oracle-gmsh/requirements.txt`.

## Test

Set up Gmsh (`tools/oracle-gmsh/README.md`), then `cargo test -p rumi-mesh-gmsh`. Without the venv's
`python3` first on `PATH` the meshing tests fail with that setup hint; they never skip.

`tests/interface_split.rs` (row `interface-layers`, ADR-0067): `rumi_mesh::split_interface` on a scripted two-region
box and on `two_slab.step` (Tet4 and Tet10 at 5 mm): each region with its interface side as a tag passes every
`rumi-validate` check, the nodes added are the nodes the two regions shared, pairs coincide, and merging the copies
back gives the mesh.
