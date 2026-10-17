# Plan [#834]: STEP reader

Status: done 2026-10-17
Branch: `plan/834-step-reader` PR: [#850] Depends on: plan [#774] Roadmap: `agent_docs/roadmap.md`, row P

## Problem

rumi has a B-rep (`rumi-brep`, plan [#774]) but nothing puts a real part into it: every STEP still goes through
Gmsh's OCCT, and the in-house kernel and mesher (v2) cannot start until a STEP file reads into `rumi-brep`
entities that pass the checkers. ADR-0004 (OCCT as oracle) is still `proposed`, there is no oracle process for
`rumi-step`, and the parser question (ruststep ships no AP214 or AP242 module) is open. Plan [#774] left three
hardening gaps the reader relies on ([#799], [#826], [#832]).

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The OCCT oracle runs as a subprocess and summarises a STEP (ADR-0004's verdict); its summaries of the seven fixtures are recorded | given `fixtures/step/bar.step`, when `rumi_mesh_gmsh::step_import` runs it, then the summary has 1 solid with 6 faces, 12 edges, 0 degenerate edges, 0 free curves, and bbox (0,0,0)–(10,10,100) within `rumi_core::tolerance::ORACLE_BBOX`; and re-running it on each fixture reproduces `fixtures/step/<stem>.oracle.json` | `closed-form` `fixtures/step/bar.geo` (a 10 × 10 × 100 mm box at the origin) | `crates/rumi-mesh-gmsh/tests/step_import.rs::bar_summary_matches_its_geometry`, `::recorded_summaries_reproduce` |
| O2 | A face in two shells, a shell in two solids, or a trim whose start vertex disagrees with its edge under `reversed` is rejected; the release-only hook test runs in the gate | given each broken B-rep, when built and validated, then `build()` returns `Mismatch` (ownership) or `Referential` fails naming the trim; `scripts/check.sh` runs `brep_hook` with `--release` | `spec` E1-06 (Referential: "the trim's start vertex is `edge.vertices[0]` when not reversed"; `BrepError::Mismatch` "not in exactly one owner"); [#826] | `builder::tests::face_in_two_shells_is_a_mismatch`, `::shell_in_two_solids_is_a_mismatch`, `brep::topology::tests::trim_start_vertex_under_reversed_fails_referential` |
| O3 | The planar fixtures read into `rumi-brep` | given `bar.step`, `two_slab.step`, `cutters.step`, `overlap3.step`, when `rumi_step::read` reads each, then every solid's `Brep` passes `rumi_validate` (`Check::BREP`, a `Report` naming the fixture), and per solid (matched as the E3-06 spec says) face and edge counts equal the recorded oracle's and the bbox is within the spec's `rumi-core::tolerance` constant | `fixture` `fixtures/step/<stem>.oracle.json`, recorded by `step_import` (OCCT through Gmsh 4.15.2's `occ` kernel, O1), versions in the file | `crates/rumi-step/tests/fixtures.rs::planar_fixtures_match_the_oracle` |
| O4 | The analytic fixtures read: cylinders, spheres, circles, seams, a vertex loop | as O3, on `triplet.step` and `sphere.step`; degenerate edges excluded on both sides and seams counted as spec E3-06 defines (that acceptance definition is approved on the spec's escalation, the user's) | as O3 | `crates/rumi-step/tests/fixtures.rs::analytic_fixtures_match_the_oracle` |
| O5 | The Onshape AP242 export reads: B-spline curves and surfaces, a cone, no pcurves in the file, free sketch curves | as O4, on `Cooke Triplet Barrel Demo.step`; its free curves are reported in the model's free-curve count and excluded from the per-solid equality | as O3; free-curve count `fixture` the file's 40 `GEOMETRIC_CURVE_SET` items | `crates/rumi-step/tests/fixtures.rs::cooke_matches_the_oracle` |
| O6 | An entity outside the coverage table is a typed error naming it, never a partial B-rep | given a minimal STEP with a `TOROIDAL_SURFACE` face, when read, then `Err(Error::Unsupported { entity: "TOROIDAL_SURFACE", id })` and no model | `spec` E3-06 coverage table | `crates/rumi-step/src/geometry.rs::tests::toroidal_surface_is_unsupported` |

## Non-goals

- Area, volume, centroid against the oracle: need E3-05's mass properties ("B-rep queries", next row).
- `heal` and `tessellate` oracle operations: wait for "Surface mesher", their consumer.
- A pythonocc env and a `rumi-geom-occt` crate: Gmsh's `occ` kernel is already pinned and reads these files (proposed; the user's choice at approval, Decisions).
- Torus and other analytic surfaces no fixture uses (revolution, extrusion, offset): typed error (O6); added with the fixture that needs them.
- Face names, colours (E3-09 v2) and STEP writing: no consumer switches to `rumi-brep` in P.
- Reading the file's own `PCURVE`s: every pcurve is computed from its 3D edge (Constraints), one path for OCCT and Onshape files.
- Healing (E3-10), the corpus and the 90% (E1-08, "Volume mesher"), E1-02's full licence audit.
- Switching any consumer from the Gmsh path to `rumi-step`.
- [#800] (`rumi-nurbs` budget test sizes): deferred to a row that changes `rumi-nurbs` evaluation; P adds constructors and inversion beside it, not evaluation.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#799] | absorb | M1, reuse: shell and solid ownership in `build()`, the trim start vertex in `Referential`; its face-to-loop half is already enforced by `build()` (`crates/rumi-brep/src/builder.rs:456`, `loop … is in two faces`) and unreachable otherwise (`Brep` fields are `pub(crate)`), cited when it closes |
| [#826] | absorb | M1, reuse: `cargo test --release` line in `scripts/check.sh` |
| [#832] | absorb | M2, in the E3-06 spec item [#839], which edits E1-06 anyway (Surface row) |
| [#931] | absorb | M4, in [#929], which changes the same assertion: the seamless-face `Unsupported` names the surface's id (review M3 round 2 finding 1) |
| [#800] | related | Non-goals |
| [#87], [#81] | related | `ci.yml` is `workflow_dispatch` only; the oracle runs in the local gate like every Gmsh test |

## Constraints and assumptions

- Subprocess boundary and clean room: OCCT runs only inside Gmsh's Python wheel as a separate process; no OCCT,
  Gmsh or truck-stepio internals are read beyond public docs (ADR-0002). truck and foxtrot stay reading references.
- `rumi-step` is a data crate (README layer diagram), so it never depends on `rumi-validate` outside
  `[dev-dependencies]` (CLAUDE.md Invariants). `read(bytes, tolerance: DistTol, checker: impl BrepChecker + Clone + 'static)` passes the checker to each `BrepBuilder::new` (ADR-0026); the tests pass `BrepChecks` and also call
  `rumi_validate` on each `Brep`, so a failure is a `Report` naming the fixture, in every build profile. Entity
  tolerances come from the importer's tolerance (default `IMPORT_BOOLEAN`, ADR-0027; adjustable, the user 2026-10-14).
- The oracle's values are recorded once per fixture (`<stem>.oracle.json`, with the Gmsh and OCCT versions), so
  `rumi-step`'s tests need no Gmsh; `rumi-mesh-gmsh`'s test re-derives them, so a pin change shows as a diff.
- Analytic surfaces and circles become `rumi-nurbs` rational NURBS (as `tests/oracle.rs::unit_circle_data` builds
  one) unless the E3-06 spec decides otherwise (a CR then re-plans M3). Their angle parametrisation differs from
  the NURBS one, so STEP pcurves (OCCT writes them in angle space) do not carry over; the Cooke has none at all.
  Every pcurve is computed: edge samples inverted onto the surface (Newton, Piegl and Tiller §6.1), fitted as a
  `Curve2D` until `dist(surface(pcurve(t)), edge(e)) <= edge.tolerance` at E1-06's `PcurveOnEdge` samples and
  between them (assumption; the spec confirms it).
- Shell genus is not in STEP: the reader derives it from V − E + F − R per shell, so `EulerPoincare` checks
  consistency, not a declared value; the oracle's counts are the independent check.
- Gmsh's default OCC bbox is loose on B-splines (probe 2026-10-16: Cooke Lens 1 at r 12.43 against its 9.5 rim,
  `roadmap.md` Facts), so the spec picks a bbox both sides compute tightly (e.g. `Geometry.OCCBoundsUseStl` on the
  oracle side, trimmed-face sampling on rumi's) and its tolerance; `step_import` records both bboxes.
- Probe 2026-10-16 (Gmsh 4.15.2 `occ.importShapes`, faces/edges per volume): bar 6/12; sphere 1/3 (a seam and two
  degenerate edges); two_slab 2 × 6/12; cutters 3 × 6/12; triplet 14/21 + 3 × 4/8; Cooke 3/3, 3/3, 3/3, 3/4, 14/21.
- Fixture schemas: six `AUTOMOTIVE_DESIGN` (AP214), the Cooke AP242. The Cooke has no `PCURVE`, 180 complex
  instances, 8 `B_SPLINE_SURFACE_WITH_KNOTS`, one `CONICAL_SURFACE`, and places its solids through
  `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION` and
  `REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION`; two_slab, cutters, overlap3 and triplet use
  `ITEM_DEFINED_TRANSFORMATION`; bar and sphere have no placement. The OCCT files carry `PCURVE`, `SEAM_CURVE`,
  `AXIS2_PLACEMENT_2D`; the sphere is one face on a `VERTEX_LOOP`. These counts seed E1-03's taxonomy.
- `rumi-nurbs` gains public API (constructors, inversion), additive only. phos-core keeps its own NURBS copy
  until its plan switches call sites (roadmap Facts; drift from `e7b5cc4`); nothing it would read changes.

## Decisions

- Relies on: ADR-0002 (clean room), ADR-0003 (ON_Brep model; its "`rumi-step` on `ruststep`" clause is what E1-03
  decides), ADR-0007, ADR-0009, ADR-0010 (`step_import` runs as a `rumi-jobs` run, tool `gmsh-step-import`, so
  a manifest tells it from a `mesh_step` run), ADR-0011, ADR-0012, ADR-0026, ADR-0027.
- ADR-0004: Decision edited (the user approves the edit with this plan) to what M1 tests: Gmsh 4.15.2's `occ`
  kernel, through `step_import` in `rumi-mesh-gmsh`, is the reference for `rumi-step`; no v1 `CadBackend` (v1
  shipped on the Gmsh path without one); `heal` and `tessellate` with their consumers. Accepted at M1's verdict:
  the edit is the user's at approval, so the go is O1 green (milestone acceptance, the director's).
- Writes: ADR-0028 (E1-03, STEP parser: depend on a crate, fork, or own Part 21 reader), `proposed`, decided by the
  user on the E3-06 spec escalation; if it is not `ruststep` it supersedes ADR-0003's clause in part (the user's).
  If it keeps a crate, the pin in `[workspace.dependencies]` (`ruststep = "*"` today, or a new crate) is part of that
  answer. The kill criterion P / R5 is checked there: no path within the plan's items is that escalation's `stop`.
- Oracle process (the user's, at approval): Gmsh's `occ` kernel (proposed) or a pinned pythonocc micromamba env with
  a `rumi-geom-occt` client (+2 items: the env with `agent_docs/oracles/occt.md`'s protocol, and the client crate).
- Core changes approved with this plan: `scripts/check.sh` ([#826]); `agent_docs/specs/E1-06-onbrep-port.md`
  (TrimSense row [#832], Surface row from E3-06); `agent_docs/adr/0004-occt-subprocess-backend-and-oracle.md`
  (Decision, verdict) and `agent_docs/adr/0028-step-parser.md` (new); `agent_docs/oracles/gmsh.md` (the
  `step_import` protocol) and `agent_docs/oracles/occt.md` (points at it); `CLAUDE.md` (the subprocess-boundary line
  names `tools/oracle-occt`, which will not exist) and `README.md` (layer diagram: `rumi-geom-occt`, "on ruststep");
  `Cargo.toml` (`members` += `rumi-step`; the E1-03 pin if any); `rumi-core::tolerance` (`ORACLE_BBOX`, the two
  inversion tolerances, the spec's bbox constant if it differs); `rumi-nurbs`'s public API (additive). A `CLAUDE.md`
  edit is a `merge.sh` security trigger, so the plan PR is the user's to merge.

## Milestones

### M1: hardening and the oracle skeleton ✅ done 2026-10-16 GitHub: `P834 M1: Hardening and the OCCT oracle`

Demo: `cargo test -p rumi-mesh-gmsh --test step_import` green (bar: 1 solid, 6 faces, 12 edges, bbox 10 × 10 × 100;
the seven recorded summaries reproduce); `cargo test -p rumi-brep -p rumi-validate` green with [#799]'s three tests;
`scripts/check.sh` runs the release `brep_hook` test. ADR-0004 accepted with its Verdict. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#799] reuse | `build()` rejects a face in two shells and a shell in two solids (`Mismatch`); `referential` flags a trim whose start vertex is not `edge.vertices[reversed as usize]` | one item because the issue's remaining gaps share one fixture set and the reader relies on both; considered two items by crate (same review, same fixtures, serial anyway) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-validate/src/brep/topology.rs` | O2's three unit tests (oracle: `spec` E1-06) |  |
| [#826] reuse | The full gate runs `cargo test --release -p rumi-validate --test brep_hook` after `cargo test --workspace` | one targeted line because a release build of the whole workspace doubles the gate's compile for one test; considered `cargo test --workspace --release` | `scripts/check.sh` (header comment too) | the gate itself; `scripts/test-scripts.sh` unchanged |  |
| [#836] | `step_import`: `rumi_mesh_gmsh::step_import(step, runs_root) -> Result<(Run, StepSummary), Error>` runs embedded `step_import.py` (`occ.importShapes`; per volume: faces, edges, degenerate edges, default and tessellation bbox; free curves; Gmsh and OCCT versions) in a `rumi-jobs` run (tool `gmsh-step-import`, the pin) and parses `summary.json`; records the seven `fixtures/step/<stem>.oracle.json`; `ORACLE_BBOX` in `rumi-core::tolerance`; protocol section in `gmsh.md`; README key types. O1's first and last item | in `rumi-mesh-gmsh` because it already spawns the pinned Gmsh with its version check and run directory; considered a new `rumi-geom-occt` crate as ADR-0004 named (a second copy of the spawn, pin and run code for the same binary); recorded summaries because `rumi-step`'s tests then need no Gmsh and the values are reviewable in the PR; considered calling `step_import` live from `rumi-step`'s tests (seven Gmsh spawns per `--fast` run) | `crates/rumi-mesh-gmsh/src/step_import.rs`, `crates/rumi-mesh-gmsh/src/step_import.py`, `crates/rumi-mesh-gmsh/src/lib.rs` (`mod`, re-export), `crates/rumi-mesh-gmsh/tests/step_import.rs`, `crates/rumi-mesh-gmsh/README.md`, `fixtures/step/*.oracle.json`, `crates/rumi-core/src/tolerance.rs`, `agent_docs/oracles/gmsh.md` | O1 (oracle: `closed-form` `bar.geo`; `metamorphic` a re-run reproduces the record) |  |
| [#837] | ADR-0004: title and Decision as tested (Decisions), Status accepted, Verdict (what M1 ran, the probe's counts); `agent_docs/oracles/occt.md` points at `gmsh.md`'s `step_import`; `CLAUDE.md`'s subprocess-boundary line and `README.md`'s layer diagram lose `tools/oracle-occt` and `rumi-geom-occt` | forced (`workflow.md`, Plans: a go accepts the ADR with its Decision as built; roadmap row P: the edit is approved with the plan; the owner docs must stay true, `workflow.md` Docs) | `agent_docs/adr/0004-occt-subprocess-backend-and-oracle.md`, `agent_docs/oracles/occt.md`, `CLAUDE.md`, `README.md` | none (ADR, docs) | [#836] |
| [#852] | `fixtures/README.md`'s `step/` table lists the seven `<stem>.oracle.json` records (from CR [#851], stale doc) | one row in the existing table because the README owns each fixture file and `gmsh.md` owns the re-record procedure; considered a regenerate block per record (a second copy of `gmsh.md`) | `fixtures/README.md` | none (doc) | [#836] |
| [#854] | `agent_docs/testing/README.md` and `knowledge/10-solver-options.md` name Gmsh's `occ` kernel as the OCCT oracle, not `tools/oracle-occt` (from CR [#853], stale doc) | edit the stale lines in place because ADR-0004 owns the decision and these docs point at it; considered deleting the pythonocc row (it still records a measured option and its licence) | `agent_docs/testing/README.md`, `agent_docs/knowledge/10-solver-options.md` | none (doc) | [#837] |
| [#860] | Each `step_import` test gets its own runs root, `rumi-step-import-{test}-{stem}` (from CR [#855], review M1 round 1: the two tests raced on one root) | the test name in the root because that is the repo's idiom (`face_map_hardening.rs`); considered a process-wide lock (serialises the spawns and hides the shared state) | `crates/rumi-mesh-gmsh/tests/step_import.rs` | the two existing tests, each on its own root |  |
| [#861] | `step_import` reads `summary.json` through `crate::read_named` (from CR [#857]) | reuse the private helper because it does exactly this; considered keeping the copy (two spellings of one error wrap) | `crates/rumi-mesh-gmsh/src/step_import.rs` | `step_import::tests::missing_summary_error_names_its_path` (the hook needs a test; `read_summary` extracted as its seam) |  |
| [#862] | Roadmap R5's oracle and E3-07 name OCCT through Gmsh's `occ` kernel, not `tools/oracle-occt` or `rumi-geom-occt` (from CR [#856]) | edit the cells in place because ADR-0004 owns the decision; considered leaving it to `/roadmap` (a false oracle until the next pick) | `agent_docs/roadmap.md` | none (doc) |  |
| [#863] | `step_import.py` calls `gmsh.initialize(["gmsh"], readConfigFiles=False)`, so user option files never reach the oracle (backlog, review M1 round 1; `-noenv` dropped: Gmsh 4.15.2 does not know it) | keep the isolation the line meant, spelled so Gmsh reads it; considered dropping the argument (a user option file could change the oracle) | `crates/rumi-mesh-gmsh/src/step_import.py`, `crates/rumi-mesh-gmsh/tests/step_import_isolation.rs` | `step_import_isolation.rs::user_option_files_do_not_change_the_summary` (oracle: `closed-form` `bar.geo`) |  |
| [#864] | A malformed `summary.json` is `Error::Summary`, naming `summary.json` (backlog, review M1 round 1) | a variant because the message must name the file; considered widening `Names`'s Display (still not saying which) | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/src/step_import.rs` | `step_import::tests::malformed_summary_names_summary_json` | [#861] |
| [#865] | `recorded_summaries_reproduce` compares volume tags (backlog, review M1 round 1) | one added assertion because the record carries the tag; considered matching by tag (a renumbering would go unreported) | `crates/rumi-mesh-gmsh/tests/step_import.rs` | the added assertion | [#860] |

### M2: parser decided, planar fixtures read ✅ done 2026-10-16 GitHub: `P834 M2: STEP parser and planar fixtures`

Demo: ADR-0028 decided and the E3-06 spec approved on their escalation; `cargo test -p rumi-step --test fixtures planar` green: bar, two_slab, cutters and overlap3 pass `Check::BREP` and match the recorded oracle; a torus is a
typed error. Proves: O3, O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#838] | E1-03 [ADR] ADR-0028: the seven fixtures' entity taxonomy; `espr` over ruststep's AP214 EXPRESS (does it generate, does it parse the six AP214 files); ruststep 0.4.0 and the 2026 Part 21 crates (`step-p21`, `step-io`, `stepperoni`, `cadmpeg-codec-step`) each run on all seven files (outside the tree, timeboxed); size of an own Part 21 reader plus typed mapping for the subset; options with a recommendation, `proposed`; corrects `06-licenses.md`'s ruststep, foxtrot and truck rows from `10-solver-options.md`; `README.md`'s "on ruststep" if the choice differs; symlink and nav line | forced (CLAUDE.md Workflow: an `[ADR]` item is drafted `proposed` and decided before the code that rests on it; roadmap row P's E1-03 scope) | `agent_docs/adr/0028-step-parser.md`, `agent_docs/knowledge/06-licenses.md`, `README.md`, `dev_docs/adr/0028-step-parser.md` (symlink), `zensical.toml` | none (ADR) |  |
| [#839] | E3-06 [SPEC] \[HUMAN\]: `agent_docs/specs/E3-06-step-reader.md` from `TEMPLATE.md`: entity coverage table (the fixtures' AP214 and AP242 subset, both assembly chains), the `rumi-brep` mapping, units and placements, analytic surfaces as `rumi-nurbs` NURBS or own types, pcurves computed by inversion and their fit, genus derivation, per-solid matching and counting (seams, poles, degenerate edges), free curves, the bbox definition and its tolerance constant, typed errors, never a partial model; edits E1-06's Surface row and TrimSense row ([#832]). Ends in one escalation: approve the spec (with O4 and O5's counting definition) and decide ADR-0028 (with its pin, if any) | forced (ADR-0012; roadmap row P: the user approves it on the issue; the ADR rides the same escalation so the user is asked once, as plan [#774] did) | `agent_docs/specs/E3-06-step-reader.md`, `agent_docs/specs/E1-06-onbrep-port.md` | none (spec) | [#838] |
| [#840] | Analytic constructors in `rumi-nurbs`: rational circle arcs (any sweep up to 2π, Piegl and Tiller A7.1) as `Curve3D` and `Curve2D`; cylinder, cone and sphere patches from a frame, radius (and half-angle) over angle and height ranges (A8.1) | in `rumi-nurbs` because inversion's tests, the reader, the mesher and healing all build them; one item because the surfaces revolve the arc net; considered building nets inside `rumi-step` (a second copy later). It runs during the spec escalation: NURBS analytics are the plan's assumption, and own types would be a CR | `crates/rumi-nurbs/src/analytic.rs`, `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md` | `analytic::tests::arc_points_lie_on_the_circle`, `::sphere_points_lie_on_the_sphere`, `::cone_points_lie_on_the_cone` (oracle: `closed-form`) |  |
| [#841] | Point inversion on a `rumi-nurbs` `Surface`: `Surface::invert(point, guess) -> Result<(Param, Param), Error>`, Newton with Piegl and Tiller §6.1's two stopping tests (point coincidence, zero cosine) as `rumi-core::tolerance` constants, clamped to the domain (wrapped on a closed direction) | in `rumi-nurbs` because the reader's pcurves and E3-05's closest point both need it; considered keeping it in `rumi-step` (E3-05 would move it) | `crates/rumi-nurbs/src/inversion.rs`, `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md`, `crates/rumi-core/src/tolerance.rs` | `inversion::tests::plane_point_inverts_exactly`, `::cylinder_point_inverts_to_its_angle` (oracle: `closed-form` the plane's affine map and the arc's parametrisation; compared within the new constants) | [#840] |
| [#842] | `rumi-step` crate: `part21.rs` turns a file into instances (id, entity name or complex parts, parameters: integers, reals, strings, enums, refs, lists, `$`, `*`), through ADR-0028's choice (own reader, or the crate behind this one module); `members`; README; O3's test and its record reader, `#[ignore = "#846: summary and oracle match"]` | one module owns the parser so ADR-0028's choice changes one file; considered the crate's types throughout (couples every mapping file to a dependency the ADR may drop) | `Cargo.toml`, `Cargo.lock`, `crates/rumi-step/Cargo.toml`, `crates/rumi-step/README.md`, `crates/rumi-step/src/lib.rs`, `crates/rumi-step/src/part21.rs`, `crates/rumi-step/tests/fixtures.rs` | `part21::tests::bar_has_its_instance_count`, `::complex_instance_lists_its_parts` (oracle: `spec` ISO 10303-21 grammar; `fixture` `grep -c '^#'` of `bar.step`) | [#839] |
| [#843] | Planar geometry: `PLANE`, `LINE`, `VECTOR`, `DIRECTION`, `CARTESIAN_POINT`, `AXIS2_PLACEMENT_3D`, length units → `rumi-nurbs` degree-1 surfaces and curves bounded by their vertices; anything outside the spec's coverage table is `Error::Unsupported { entity, id }` (O6) | a `match` on the entity name because the coverage table is per entity and the error must name what fell through; considered decoding through the parser crate's generated types if ADR-0028 picks one (the table, not the schema, bounds what is read) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/lib.rs` (`Error`), `crates/rumi-step/Cargo.toml` (path dependencies `rumi-core`, `rumi-nurbs`; CR [#872]), `Cargo.lock`, `crates/rumi-step/README.md` | O6, `geometry::tests::plane_frame_is_right_handed` (oracle: `spec` E3-06; `CONVENTIONS.md` frames) | [#842] |
| [#844] | Pcurves: sample the edge, invert onto the face's surface, fit a `Curve2D` whose trim map matches E1-06's, refine until the 3D gap is within the edge tolerance at and between E1-06's `PcurveOnEdge` samples; more than 64 spans is a stop and a CR | one routine for every surface because STEP pcurves do not carry over (Constraints); considered mapping each STEP pcurve (the Cooke has none, and angle-space pcurves are wrong on NURBS) | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/lib.rs` (`pub mod pcurve;`, `Error::PcurveFit`; CR [#873]) | `pcurve::tests::edge_on_plane_fits_one_segment`, `::arc_on_cylinder_meets_pcurve_on_edge` (oracle: `property` E1-06 `PcurveOnEdge`) | [#841], [#843] |
| [#845] | Topology: `MANIFOLD_SOLID_BREP` → `CLOSED_SHELL` → `ADVANCED_FACE` (`same_sense`) → `FACE_BOUND` (no fixture has a `FACE_OUTER_BOUND`: the outer loop is chosen by signed area through `rumi-predicates`) → `EDGE_LOOP` → `ORIENTED_EDGE` → `EDGE_CURVE` (`same_sense`) → `VERTEX_POINT`; `ITEM_DEFINED_TRANSFORMATION` placements; genus per shell; one `Brep` per solid; `rumi_step::read(bytes, tolerance: DistTol, checker) -> Result<StepModel, Error>` | one item because the face, loop and edge `same_sense` flags compose into each trim's `reversed` and the shell is only checkable whole; considered faces and loops first with shells in a second item (the first item's `Brep` could not pass `Check::BREP`, so its test would assert less than the mapping does) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/lib.rs`, `crates/rumi-step/src/geometry.rs` (a `pub(crate)` instance accessor), `crates/rumi-step/Cargo.toml` (path dependencies `rumi-brep`, `rumi-predicates`; `rumi-validate` dev only; CR [#874]), `Cargo.lock`, `crates/rumi-step/README.md` | `topology::tests::bar_builds_one_solid` (oracle: `closed-form` `bar.geo`), `::two_slab_places_its_second_solid` (oracle: `fixture` `two_slab.py`'s z ranges) | [#844] |
| [#846] | Summary: per-solid face and edge counts and bbox as the spec defines them, free-curve count, per-solid matching to the record; unskip O3 | separate from topology because the counts and bbox are the spec's comparison rules, not the model; considered methods on `Brep` (E3-05's bbox query belongs to "B-rep queries") | `crates/rumi-step/src/summary.rs`, `crates/rumi-step/tests/fixtures.rs`, `crates/rumi-core/src/tolerance.rs` (the spec's `ORACLE_BBOX_TESS`, 1e-2 mm), `crates/rumi-step/README.md` | O3 unskipped | [#845] |
| [#871] | `CLAUDE.md` Gotchas drops the stale ruststep pin clause and keeps "Verify every crate version and API before use" (from CR [#869], stale doc; the user accepted it on [#870]) | drop the clause and keep the verification rule because it still applies to every dependency; considered deleting the whole bullet (loses a live rule) | `CLAUDE.md` | none (doc) |  |
| [#888] | `read` refuses a `MANIFOLD_SOLID_BREP` no solid was built from, and an ABSR item it doesn't read (`MAPPED_ITEM`), as `Unsupported`; the Cooke is `Unsupported`, not 0 solids (from CR [#876], review M2 round 1) | one check after the SDR loop because it catches every unreachable chain at once; considered refusing non-ABSR representations in the loop (a `SHAPE_REPRESENTATION` also carries free curves, which would break M4) | `crates/rumi-step/src/topology.rs` | `topology::tests::cooke_is_unsupported_not_empty` (oracle: `spec` E3-06 "never a partial model") |  |
| [#889] | A nested assembly is `Unsupported { entity: "NEXT_ASSEMBLY_USAGE_OCCURRENCE", id }` (from CR [#877], review M2 round 1) | refuse in `placements()` from the related product definitions because the spec refuses nesting; considered composing transforms (deferred by the spec, no fixture) | `crates/rumi-step/src/topology.rs` | `topology::tests::nested_assembly_is_unsupported` (oracle: `spec` E3-06 "Units and placements") | [#888] |
| [#890] | `topology.rs` calls `Geometry::reference`, `Geometry::reals` and `cross` (`pub(crate)`) instead of copies (from CR [#878], review M2 round 1) | widen the helpers because both modules read the same instances; considered a shared `instance.rs` (one more file for three functions) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/geometry.rs` | none new (refactor; `cargo test -p rumi-step` green before and after) | [#889] |
| [#891] | `03-kernel-strategy.md`'s ruststep and foxtrot rows and `roadmap.md:8`'s ADR line agree with ADR-0028 (from CR [#880], review M2 round 1, stale doc) | edit in place because ADR-0028 and `06-licenses.md` own the facts; considered leaving the roadmap line to `/roadmap` (CR [#856]'s precedent) | `agent_docs/knowledge/03-kernel-strategy.md`, `agent_docs/roadmap.md` | none (doc) |  |
| [#892] | Part 21 nesting past a named depth bound is `Error::Parse`, not a stack overflow (backlog, review M2 round 1) | a depth counter in `Parser` because one check bounds the existing recursion; considered an iterative parser (a rewrite for one bound) | `crates/rumi-step/src/part21.rs` | `part21::tests::deep_nesting_is_a_parse_error` (oracle: `spec` ISO 10303-21 plus the bound) |  |
| [#893] | E3-06 Test plan tests: the four `same_sense` combinations and a metres variant on a genus-1 two-bound frame, and one minimal-STEP test per error variant produced today (backlog, review M2 round 1) | one frame generator in the test module because every case is a variant of it; considered a fixture file (`fixtures/` holds oracle-recorded parts) | `crates/rumi-step/src/topology.rs` (`mod tests`) | `topology::tests::frame_same_sense_combinations_agree`, `::frame_in_metres_matches_mm`, `::<variant>_is_reported` (oracle: `closed-form` the frame) | [#888], [#889], [#890] |
| [#894] | The unused public `Geometry::vector` is removed (backlog, review M2 round 1) | delete because no consumer exists and `LINE` is bounded by its vertices; considered `pub(crate)` (dead code fails clippy) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/README.md` | none (removal) | [#890] |
| [#895] | `09-research-backlog.md:20` strikes the ruststep AP242 item, citing ADR-0028 (backlog, review M2 round 1, stale doc) | strike in place because the backlog keeps answered items' history; considered deleting it | `agent_docs/knowledge/09-research-backlog.md` | none (doc) |  |
| [#899] | `CLAUDE.md:55`'s Clean room line reads foxtrot (MIT OR Apache-2.0), ruststep (Apache-2.0), as `06-licenses.md` (from CR [#879], review M2 round 1; the user accepted it on [#896]) | edit the two licences in place because `06-licenses.md` owns the facts; considered pointing the line at `06-licenses.md` (a rule rewrite the CR did not ask for) | `CLAUDE.md` | none (doc) |  |
| [#904] | Minimal-STEP tests for `Error::Units` (an unsupported length unit) and `Error::Brep` (refused by `build()`) through `read` (from CR [#900], review M2 round 2) | a fault option on [#893]'s frame generator because every case is a variant of it; considered standalone strings (another copy of the frame) | `crates/rumi-step/src/topology.rs` (`mod tests`) | `topology::tests::units_is_reported`, `::brep_is_reported` (oracle: `spec` E3-06) |  |
| [#905] | `parse`'s and `read`'s rustdoc and the crate README name the `MAX_NESTING` parse error and the new `Unsupported` cases (unreached solid, ABSR `MAPPED_ITEM`, nested NAUO) (from CR [#901], review M2 round 2) | edit the existing cause lists in place because they already enumerate them; considered a separate errors section (duplicates the lists) | `crates/rumi-step/src/part21.rs`, `crates/rumi-step/src/topology.rs` (doc comments), `crates/rumi-step/README.md` | none (docs) |  |
| [#907] | `read` refuses an unreached `BREP_WITH_VOIDS` or `FACETED_BREP` as `Unsupported`, as [#888] does for `MANIFOLD_SOLID_BREP` (from CR [#876], still open in review M2 round 2; the user accepted on [#906]) | widen [#888]'s entity match to the three solid entities because the one check already catches every unreached chain; considered refusing them wherever they appear (a reached one is already refused by the mapping) | `crates/rumi-step/src/topology.rs` | `topology::tests::unreached_brep_with_voids_is_unsupported` (oracle: `spec` E3-06 "never a partial model") |  |
| [#909] | The doc on `Error::Unsupported` names every case `read` returns it for: a coverage-table miss, an unreached solid, an ABSR `MAPPED_ITEM`, a nested `NEXT_ASSEMBLY_USAGE_OCCURRENCE` (from CR [#908], review M2 round 3) | extend the one doc line in place because the variant doc is what phos-core reads; considered pointing it at `read`'s rustdoc (the variant doc would still be false on its own) | `crates/rumi-step/src/lib.rs` (doc comment) | none (doc) |  |
| [#911] | `crates/rumi-step/README.md`'s `read` paragraph is re-wrapped at 120 characters (backlog, review M2 round 3) | re-wrap the one paragraph because only it is over; considered the whole README (a diff past the finding) | `crates/rumi-step/README.md` | none (doc; `awk 'length>120'` prints nothing) |  |

### M3: analytic surfaces ✅ done 2026-10-16 GitHub: `P834 M3: Analytic surfaces`

Demo: `cargo test -p rumi-step --test fixtures analytic` green: the triplet (cylinders, spheres, seams, a genus-1
barrel) and the sphere (a vertex loop) pass `Check::BREP` and match the recorded oracle. Proves: O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#847] | Reader: `CIRCLE`, `CYLINDRICAL_SURFACE`, `SPHERICAL_SURFACE`, `SEAM_CURVE`, `SURFACE_CURVE` (3D curve only), `VERTEX_LOOP` through M2's analytic constructors; seam trims at the u knot-range ends, pole `Singular` trims, a synthesised seam edge on the sphere. O4's first and last item | in the M2 modules because they map per entity; considered a separate `analytic.rs` in `rumi-step` (the same match arms split in two) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/tests/fixtures.rs` | O4 | [#846], [#914] |
| [#914] | `summarize` adds E3-06's bbox step (b): each non-planar face's surface at its knot grid and 16 samples per span in u and v, kept when inside the face's loops (winding over the pcurve polylines through `orient2d`); the whole sphere's box reaches its equator (from CR [#913]: the sphere's only edge is its seam, so box (a) is y 0..0) | the surface samples in `summarize` beside the edge samples because the spec defines one point set; the winding test now because the Cooke's trimmed B-spline caps (O5) need it; considered an unfiltered surface grid (exact for every O4 patch, wrong in M4) | `crates/rumi-step/src/summary.rs`, `crates/rumi-step/README.md` | `summary::tests::whole_sphere_box_reaches_the_equator` (oracle: `closed-form` the sphere) |  |
| [#917] | `crates/rumi-step/README.md`'s opening paragraph and `read` coverage sentence name the analytic entities read after [#847]; cone and B-splines still `Unsupported` (from CR [#916], stale doc) | edit the two passages in place because the README already has the sentences; considered a coverage table in the README (a second copy of the spec's) | `crates/rumi-step/README.md` | none (doc; `awk 'length>120'` prints nothing) | [#847] |
| [#923] | A periodic face with no seam edge (two closed-circle bounds) is `Unsupported` naming the face, not `OuterBound`; the README's coverage sentence says so (from CR [#918], review M3 round 1) | detect it where `periodic_surface` finds no seam because u0 = 0 is assumed there; considered catching `OuterBound` afterwards (renames real bound errors) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::seamless_cylinder_is_unsupported` (oracle: `spec` E3-06 "never a partial model") |  |
| [#924] | An inconsistent seam loop is E3-06's `Error::LoopNotClosed { face, gap }`, not `BadParameter` (backlog, review M3 round 1) | add the variant the approved spec names because the spec is the reader's contract; considered amending the spec (Core, loses the gap) | `crates/rumi-step/src/lib.rs`, `crates/rumi-step/src/topology.rs` | `topology::tests::loop_not_closed_is_reported` (oracle: `spec` E3-06 Errors) | [#923] |
| [#925] | `SPHERICAL_SURFACE` and `CYLINDRICAL_SURFACE` read a positive integer radius, as `CIRCLE` does (backlog, review M3 round 1) | one radius parser shared by `curve` and `quadric` because both read the same form; considered a second `P::Int` arm | `crates/rumi-step/src/geometry.rs` | `geometry::tests::integer_sphere_radius_reads` (oracle: `spec` ISO 10303-21) |  |
| [#926] | A `VERTEX_LOOP` vertex not at a pole is `Unsupported` (backlog, review M3 round 1) | one distance check beside the `lateral` one because the spec says "at a pole"; considered snapping it (a silent repair) | `crates/rumi-step/src/topology.rs` | `topology::tests::vertex_loop_at_the_centre_is_unsupported` (oracle: `spec` E3-06 coverage table) | [#924] |
| [#927] | Nits: a dead `let _ = id;`, `wrap`'s doc, `loop_name` returns the loop, `Quadric::patch`'s Plane arm names its instance (backlog, review M3 round 1) | one item because each is a line or two in files M3 changed; considered one item each | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/geometry.rs` | none new (refactor) | [#925], [#926] |
| [#930] | `Error::LoopNotClosed`'s `gap` doc says it is the full turn at the radius (`r * (hi - lo)`), not a measured distance (backlog, review M3 round 2 finding 2) | a doc-only change because the value is right and only its description misleads; considered reporting the 3D distance (always zero) with a detail (a variant change E3-06's Errors table names, Core) | `crates/rumi-step/src/lib.rs`, `crates/rumi-step/src/topology.rs` (test only) | `topology::tests::loop_not_closed_gap_is_the_full_turn` (oracle: `spec` E3-06 Errors) |  |

### M4: the Onshape export ✅ done 2026-10-17 GitHub: `P834 M4: Onshape AP242 export`

Demo: `cargo test -p rumi-step --test fixtures cooke` green: Barrel, Lens 1–3 and Image Plane pass `Check::BREP`
and match the recorded oracle; 40 free curves reported. Proves: O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#848] | `B_SPLINE_CURVE_WITH_KNOTS`, `B_SPLINE_SURFACE_WITH_KNOTS` (non-rational; the rational complex instances are `Unsupported`, no fixture has one), knot multiplicities expanded, and `CONICAL_SURFACE` → `rumi-nurbs`; O5's test, `#[ignore = "#849: AP242 header and free curves"]` | in `geometry.rs` with the other entities; the cone here because the Cooke is its only fixture; considered a `bspline.rs` (one more file for two match arms and a knot expansion) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/tests/fixtures.rs` | `geometry::tests::bspline_surface_maps_a_cooke_instance` (oracle: `spec` ISO 10303-42 `b_spline_surface_with_knots`; `fixture` a non-rational Cooke `B_SPLINE_SURFACE_WITH_KNOTS` instance) | [#847] |
| [#898] | E3-06 covers the AP242 solid chain SDR → `SHAPE_REPRESENTATION` → `SHAPE_REPRESENTATION_RELATIONSHIP` → ABSR: the ABSR's solids, named from the SDR's product; row 93 keeps plain SRR for free curves (from CR [#881], review M2 round 1; the user accepted it on [#897]) | amend the coverage table and procedure in place because the spec is the reader's contract; considered widening [#849] only (the code would outrun its approved spec) | `agent_docs/specs/E3-06-step-reader.md` | none (spec) |  |
| [#929] | A seamless periodic face (cylinder; cone with [#848]) bounded by two closed circles reads with a synthesised seam `LINE` at the circles' common vertex angle; E3-06's "Poles, seams, the whole sphere" gains the rule, counted once; a seamless face still refused names the surface's id ([#931]) (from CR [#919], review M3 round 1; the user accepted it on [#928]) | in `topology.rs` beside `whole_sphere`'s seam, spec amended in the same item so the code never outruns it; considered a separate spec item as [#898] (one rule, one item, as the CR names) | `agent_docs/specs/E3-06-step-reader.md`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::seamless_cylinder_reads_with_a_synthesised_seam` (oracle: `spec` E3-06 as amended; `fixture` the Cooke record's 3 faces, 3 edges per lens) | [#848], [#898] |
| [#935] | `CONICAL_SURFACE` as a periodic quadric (`Shape::Cone`, its surface through `Geometry::cone`), so the Cooke's seamless cone face #255 reads with [#929]'s synthesised seam (from CR [#934], the [#929] worker) | a `Shape::Cone` in `geometry.rs` beside `Cylinder`, `topology.rs`'s cylinder-only matches widened to it, because the periodic-face path is the same for both; considered a separate cone face path (a second copy of the periodic trims) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::seamless_cone_reads_with_a_synthesised_seam` (oracle: `spec` E3-06 as [#929] amended it; `fixture` the Cooke record's 3 faces, 3 edges per seamless periodic face) | [#929] |
| [#938] | B-spline faces and edges reach `rumi-brep`: `face()` falls back to `Geometry::bspline_surface`, `edge()` to `Geometry::bspline_curve`; the stale `geometry.rs` module doc fixed (from CR [#936], the [#849] worker; the user accepted it on [#937]) | fallbacks in `face()` and `edge()` after the quadric and analytic-curve paths, because `plane_trims`/`pcurve::fit` are already generic over `Surface`; considered a separate B-spline face path (a second copy of the trims) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/README.md` | `topology::tests::bspline_cap_reads` (oracle: `fixture` Cooke face #241, a single-bound bicubic cap) | [#848] |
| [#939] | A `B_SPLINE_SURFACE_WITH_KNOTS` face closed in u, not periodic, with two closed-circle bounds and no seam edge reads with a synthesised seam iso-curve at the u ends; E3-06's "Poles, seams, the whole sphere" gains the rule (from CR [#936]; the user accepted it on [#937]) | in `topology.rs` beside `synthesise_seam`, spec amended in the same item so the code never outruns it; considered refusing the face as `Unsupported` (O5 then cannot pass) | `agent_docs/specs/E3-06-step-reader.md`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs` (CR [#940]: `fit_from`, a uv start hint), `crates/rumi-step/README.md` | `topology::tests::closed_bspline_annulus_reads_with_a_synthesised_seam` (oracle: `spec` E3-06 as amended; `fixture` Cooke face #239 and the recorded counts) | [#935], [#938] |
| [#942] | The Cooke's closed-in-u B-spline annulus reads with its synthesised seam despite inversion noise: a pcurve coordinate inverted just outside the knot range snaps to its end when the surface point moves within the trim tolerance; `closed_seam_trims` compares u ends by surface distance against the import tolerance and clamps `a1`/`a2`; the loop closes when the first rim runs toward high u (from CR [#941], the [#849] worker) | snap in `pcurve.rs::invert_samples`, surface-distance compare in `topology.rs::closed_seam_trims`, because the brep checker never wraps a non-periodic surface and 12-digit file coordinates never invert exactly; considered loosening `KNOT_ROUND_OFF` (a parametric constant would hide a 3D error of unknown size) | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::cooke_ruled_annulus_reads_with_a_synthesised_seam` (oracle: `fixture` Cooke face #239 on surface #231, 12-digit coordinates), `pcurve::tests::fit_snaps_an_end_just_outside_the_knot_range` (oracle: `spec` E3-06, pcurves in the knot range) | [#939] |
| [#945] | E3-06 records the Cooke's Lens 2 as a known healed split (file 3 edges, recorded OCCT oracle 4, the oracle left as recorded; the Cooke comparison tolerates exactly that difference) and gains CR [#943]'s amendments 1–4: import-tolerance seam and `classify` compares, periodic B-spline rims on the fitted-pcurve path, the full-circle rim direction and closed-end fix, `PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE` in the coverage table (from CR [#943], the [#849] worker; the user accepted it on [#944]) | amend the spec in place because it is the reader's contract and [#849] implements from it, as [#898] did; considered re-recording Lens 2 in the oracle (changes a recorded oracle; the user chose (a)) | `agent_docs/specs/E3-06-step-reader.md` | none (spec) |  |
| [#849] | The AP242 SDR → SR → SRR → ABSR chain yields the ABSR's solids (E3-06 as [#898] amends it, CR [#881]); AP242 header accepted (the Cooke's solids are already placed: 0 `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, 0 `ITEM_DEFINED_TRANSFORMATION`); `GEOMETRIC_CURVE_SET` and its `TRIMMED_CURVE`s counted as free curves, never in a solid; unskip O5 | in `topology.rs` and `summary.rs` where solids and counts are made; considered stripping free curves silently as the Gmsh path does (the spec reports them) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/summary.rs`, `crates/rumi-step/tests/fixtures.rs`, `crates/rumi-step/README.md` | O5 unskipped | [#848], [#898], [#929], [#935], [#938], [#939], [#942], [#945] |
| [#948] | An AP242-chain part under a `NEXT_ASSEMBLY_USAGE_OCCURRENCE` keeps its placement: `read` looks `placed` up by the SDR's own representation, then the ABSR id (from CR [#946], review M4 round 1) | lookup before the `for rep in absrs` loop, because the CDSR names the SDR's representation in both chains; considered keying `placements()` by the ABSR too (a second map for one relationship) | `crates/rumi-step/src/topology.rs` | `topology::tests::ap242_chain_part_keeps_its_placement` (oracle: `fixture` two_slab.step, part "metal" rewritten to the AP242 chain) |  |
| [#949] | An ABSR reached by two SDRs is built once (backlog, review M4 round 1 finding 3) | a `HashSet` of built ABSR ids in `read`, because `absrs` is per SDR; considered refusing the second visit (valid STEP, one solid) | `crates/rumi-step/src/topology.rs` | `topology::tests::absr_reached_twice_is_built_once` (oracle: by construction, one ABSR, two SDRs) | [#948] |
| [#950] | A test pins E3-06 amendment 2's analytic path for a `CIRCLE` rim (backlog, review M4 round 1 finding 4) | tests only, because the code is right and only unpinned; considered sampling more fractions in `classify` (a behaviour change) | `crates/rumi-step/src/topology.rs` | `topology::tests::circle_rim_classifies_horizontal` (oracle: `spec` E3-06 amendment 2) | [#949] |
| [#951] | The closed-in-u seam's pcurve hints carry the rim's own v, not 0.0 (backlog, review M4 round 1 finding 5) | the rim's v, already in scope, because `unwrap_near` shifts every closed direction; considered hinting u only (`fit_from` takes a uv point) | `crates/rumi-step/src/topology.rs` | `topology::tests::closed_seam_hint_carries_the_rim_v` (oracle: by construction) | [#950] |
| [#952] | `RawTrim` derives `Clone, Copy`; the `circle` and `rim` copy closures go (backlog, review M4 round 1 finding 7) | derive, because both closures only copy two fields; considered leaving them (a nit in this milestone's code) | `crates/rumi-step/src/topology.rs` | none new (refactor); the seam tests stay green | [#951] |
| [#953] | `topology.rs`'s three inline 3D distances call `geometry::dist`, made `pub(crate)` (backlog, review M4 round 1 finding 8) | reuse the helper, because the formula is written out three times; considered a second helper in `topology.rs` | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs` | `geometry::tests::dist_is_euclidean` (oracle: `closed-form` the 3-4-5 triangle) | [#952] |
| [#957] | E3-06's "Known healed split" says Lens 2 has 2 `EDGE_CURVE`s in the file (circles #99 and #100) and rumi counts 3 edges with its synthesised seam (from CR [#947], review M4 round 1 finding 2; the user accepted it on [#956]) | reword the one sentence in place, because the spec is the reader's contract; considered a separate amendment note (two texts for one fact) | `agent_docs/specs/E3-06-step-reader.md` | none (spec text); `grep -c "EDGE_CURVE('',#12[12]"` on the Cooke file prints 2 (oracle: the fixture file) |  |
| [#960] | An ABSR reached by two SDRs (one direct, one through SR → SRR) is built once with every placement that reaches it, whatever the file order (from CR [#958], review M4 round 2 finding 1) | a first pass collects per ABSR the representations that reach it; the build pass builds each ABSR once from their placements, because the placement belongs to the reaching representations, not the first SDR in file order; considered keying `placements()` by the ABSR (a second map for one relationship, as [#948] ruled out) | `crates/rumi-step/src/topology.rs` | `topology::tests::ap242_and_direct_sdr_keep_the_placement` (oracle: `fixture` two_slab.step rewritten as CR [#958] gives it, its placement from the original file) |  |
| [#961] | The comment beside the Cooke's `healed` allowance says Lens 2 has 2 `EDGE_CURVE`s in the file (rumi counts 3 with its seam) and 4 in the OCCT volume (from CR [#959], review M4 round 2 finding 2) | reword the comment in place, because it is the only explanation beside the assertion; considered pointing at E3-06 only (the numbers would leave the code) | `crates/rumi-step/tests/fixtures.rs` | none (comment); `grep -n "has 2 EDGE_CURVEs"` prints the line (oracle: the fixture file) |  |
| [#962] | `topology.rs`'s last two inline 3D distances (sphere-pole `from`, `classify`'s `d`) call `geometry::dist` (backlog, review M4 round 2 finding 3) | replace both closures, because they write out `dist`; considered leaving them ([#953] meant to remove every copy) | `crates/rumi-step/src/topology.rs` | none new (refactor); the sphere and `classify` tests stay green | [#960] |
| [#963] | `read`'s `sdr_absrs` also returns the SDR's product reference, so the second pass loses its dead `let [part]` re-destructure; the placement comment says every reaching representation's placements and the ABSR's own are merged by NAUO, not "the fallback" (backlog, review M4 round 3 findings 1 and 2) | the closure returns `(rep, product_ref, absrs)`, because it already checks the SDR's shape and reads `part.params`; considered keeping the re-destructure (a branch that never runs) | `crates/rumi-step/src/topology.rs` | none new (refactor); the placement and build-once tests stay green | [#962] |
| [#964] | `pcurve.rs` uses `geometry::dist`; its local `fn dist` and the test-module copy go (backlog, review M4 round 3 finding 3) | `use crate::geometry::dist`, because both copies have its body; considered leaving them ([#953] and [#962] were meant to remove every copy) | `crates/rumi-step/src/pcurve.rs` | none new (refactor); `dist_is_euclidean` and the `pcurve` tests stay green | [#963] |

Size: 19 items in 4 milestones, over the 15-item guideline (`workflow.md`, Plans); roadmap row P says the planner
splits milestones, not the row, and escalates when the plan outgrows the cap (the approval escalation carries it).

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| No parser path fits the plan (kill criterion P / R5) | M2 onward | ADR-0028 measures it first; the spec escalation's options include `stop` with the kill criterion's three asks |
| Pcurve fitting by inversion fails at poles, seams or the cone apex | O4, O5 | the spec defines pole and seam handling; the pcurve item stops at 64 spans with a CR |
| Edge counts differ by convention, not by error (degenerate edges, seams, closed edges) | O3–O5 | the record keeps degenerate edges separate; the spec defines both sides' counting before any test asserts, approved by the user |
| OCCT's bbox is loose on B-splines | O5 | tight bbox on both sides, defined by the spec (Constraints) |
| The sphere's STEP has no edge at all, and ON_Brep needs a seam edge with two trims | O4 | the reader synthesises the seam edge and pole trims; the spec says how they count |
| `rumi-nurbs` public API churn while phos-core holds its own copy | phos-core's switch | additive only (constructors, `invert`); no existing signature changes (roadmap Facts) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-16 headless: scoped row P as written: M1 the [#799] and [#826] leftovers with the `step_import` oracle skeleton and ADR-0004's verdict; M2 ADR-0028 (E1-03) and the E3-06 spec on one escalation, then the planar fixtures; M3 the analytic fixtures; M4 the Cooke (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-16 headless: issue buckets [#799], [#826], [#832] absorb; [#800], [#87], [#81] related (row: Choose, add or reorder rows).
- 2026-10-16 headless: cut to Non-goals: torus and other unused surfaces, reading STEP pcurves, `heal` and `tessellate`, face names (row: Choose, add or reorder rows).
- 2026-10-16 plan critic (fable), applied: [#799]'s face-to-loop half is already enforced by `build()` and unreachable, so O2 has three tests (finding 1); `read` takes the checker and `rumi-validate` is a dev-dependency (2); the pcurve fit is judged by 3D distance against the edge tolerance (3); inversion's two tolerances in `rumi-core::tolerance` (4); both assembly chains named, the Cooke's in M4 (5); `CLAUDE.md` and `README.md` in the ADR items and Core list (6); recorded oracle summaries instead of live Gmsh in `rumi-step`'s tests (7); O4 and O5's counting definition approved on the spec escalation (8); the analytic constructors and inversion run during that escalation (9); Non-goals label (10); `ORACLE_BBOX` instead of `PROBE` (11); the cone to M4 (12); arcs and surfaces one item, 16 items (13); a placement unit test and real alternatives in the topology and geometry cells (14, applied in part: one topology item kept, its reason restated); tool `gmsh-step-import` (15); a `rumi-nurbs` API risk row (16). Rejected: listing the release test in `CLAUDE.md`'s gate stages (6, part): "test" already covers it.
- 2026-10-16 headless: no Approach cell contested: every critic alternative is applied or ruled out by its cell's reason.
- 2026-10-16 [#835] (user): gmsh
- 2026-10-16 headless: published: plan approved on [#835] (`gmsh`: Gmsh's `occ` kernel is the oracle, 16 items); milestones P834 M1–M4, items [#836]–[#849] with [#799] and [#826] reused; [#832] absorbed into [#839] (row: Choose, add or reorder rows).
- 2026-10-16 headless: CR [#851] accepted (stale doc `fixtures/README.md`, reported by the [#836] worker; not Core), fixed by [#852] in M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#853] accepted (stale doc `agent_docs/testing/README.md`, `knowledge/10-solver-options.md`, reported by the [#837] worker; not Core), fixed by [#854] in M1; `adr/0016-solver-sourcing.md:24` (pythonocc as the CAD oracle) is an ADR, reported to the user, not filed (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M1 round 1 (3 blocking): CRs [#855] (step_import tests race on one root), [#856] (roadmap R5 and E3-07 stale oracle), [#857] (`read_named` copy) accepted, fixed by [#860], [#862], [#861] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: backlog [#863], [#864], [#865] into M1; [#858] (ADR-0016, the user's) and [#859] (shared spawn helper, not yet smaller) stay backlog (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: the full gate's no-temp-dir-roots script test refused [#861] and [#864]'s unit-test dirs (the fast gate skips script tests); fixed in place in `c0b1229` rather than reverting both, because [#864] builds on [#861]'s seam (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M1 round 2: 0 blocking, nothing pulled in; backlog [#866] (`mesh.py` reads user option files; re-ids every mesh run) and [#867] (MCP error kind for `Error::Summary`, when `step_import` becomes a tool) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: M1 accepted: O1 and O2 have machine oracles (`closed-form` `bar.geo`, `metamorphic` record reproduction, `spec` E1-06) and are green in the full gate; ADR-0004's go is O1 green, as Decisions set at approval (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-16 [#868] (user): approve
- 2026-10-16 headless: applied [#868]: E3-06 approved with E1-06's amendments; ADR-0028 accepted (option 5, own Part 21 reader, no dependency), superseding in part ADR-0003's "`rumi-step` on `ruststep`"; plan edits 1–4: [#848] non-rational B-splines only (rational complex instances `Unsupported`), its test a Cooke `B_SPLINE_SURFACE_WITH_KNOTS` instance; [#849] loses its placements half and O5 its "assembly placements" (the AP214 chain stays in [#845]); [#845] picks the outer loop by signed area through `rumi-predicates`; [#846] adds `ORACLE_BBOX_TESS` = 1e-2 mm.
- 2026-10-16 headless: [#842]'s instance-count oracle reads `^#<n> *=` lines, not `grep -c '^#'`, the cell's shorthand: the Onshape file's list continuation lines start with `#` (7495 vs 7312 instances; `bar.step` 350 either way) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#869] (stale doc `CLAUDE.md:87`, the ruststep pin gotcha, reported by the [#842] worker) is Core, escalated on [#870]; it parks no item (row: not listed (one level up: user)).
- 2026-10-16 [#870] (user): accept
- 2026-10-16 headless: CR [#869] accepted on [#870]; work item [#871] added to M2 (`CLAUDE.md`, Core, approved by that answer) (row: not listed (one level up: user)).
- 2026-10-16 headless: CR [#872] (the [#843] worker: `rumi-step` has no `rumi-core` or `rumi-nurbs` dependency) accepted, and [#843] re-scoped: its Files gain `crates/rumi-step/Cargo.toml` (two downward path dependencies, no `[workspace.dependencies]` change), `Cargo.lock` and the crate README (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#873] (the [#844] worker: `pcurve.rs` is never compiled without `pub mod pcurve;`, and E3-06's `Error::PcurveFit` has no variant) accepted, and [#844] re-scoped: its Files gain `crates/rumi-step/src/lib.rs` (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#874] (the [#845] worker: `rumi-step` has no `rumi-brep` or `rumi-predicates` dependency, and `Geometry`'s instance map is private) accepted, and [#845] re-scoped: its Files gain `crates/rumi-step/Cargo.toml` (two downward path dependencies, `rumi-validate` dev only, no `[workspace.dependencies]` change), `Cargo.lock`, the crate README and `geometry.rs` (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: [#846]'s `pub mod summary;` in `crates/rumi-step/src/lib.rs` (outside its Files) accepted in verification as forced, with no CR: one line, as CR [#873] decided for [#844] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M2 round 1 (5 blocking): CRs [#876] (partial model), [#877] (nested assembly), [#878] (duplicate helpers), [#880] (stale docs) accepted, fixed by [#888]–[#891]; CR [#879] (`CLAUDE.md:55` licences, Core) and CR [#881] (E3-06 lacks the AP242 SR→SRR→ABSR chain, M4) escalated to the user (row: Split, CR triage, commit order, wave dispatch; Core and approved spec: not listed (one level up: user)).
- 2026-10-16 headless: backlog [#892], [#893], [#894], [#895] into M2; [#882], [#883], [#884], [#885], [#886], [#887] stay backlog (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 [#896] (user): approve
- 2026-10-16 [#897] (user): accept
- 2026-10-16 headless: CR [#879] accepted on [#896] (answer `approve`, outside its Options `accept` and `reject <reason>`; read as `accept`, since as a rejection its reason would be the word "approve"); work item [#899] added to M2 (`CLAUDE.md`, Core, approved by that answer) (row: not listed (one level up: user)).
- 2026-10-16 headless: CR [#881] accepted on [#897]; work item [#898] (E3-06 amendment, approved spec, approved by that answer) added to M4, and [#849] reads the chain, After [#898] (row: not listed (one level up: user)).
- 2026-10-16 headless: [#888]'s `topology::tests::cooke_is_unsupported_not_empty` pins the Cooke as `Unsupported` until the chain lands, so [#849] (M4) changes an existing assertion: that needs an ADR and the user's `tests-changed-approved` label (ADR-0011); noted on [#849] for M4's planning (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: [#890] and [#894] (Test cells "none new", "none (removal)") each gained one inline characterization test because `check-tests-touched.sh` refuses a test-free source change; [#678]'s close-undone precedent not followed because [#890] fixes blocking CR [#878] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M2 round 2 (3 blocking): CRs [#900] (no `Units`/`Brep` variant test) and [#901] (docs miss `MAX_NESTING` and the new `Unsupported` cases) accepted, fixed by [#904], [#905]; finding 1 (an unreached `BREP_WITH_VOIDS` or `FACETED_BREP` is still a partial `Ok`) marks carried CR [#876] open, a dispute escalated to the user; backlog [#902] (`Unsupported` id/entity pairing, for [#849]) and [#903] (`roadmap.md:152`, for `/roadmap`) stay backlog (row: Split, CR triage, commit order, wave dispatch; dispute: user).
- 2026-10-16 [#906] (user): accept
- 2026-10-16 headless: dispute [#906] applied: CR [#876] stays `cr:accepted`, still open after [#888]; work item [#907] added to M2 (widen the check to `BREP_WITH_VOIDS` and `FACETED_BREP`) (row: not listed (one level up: user)).
- 2026-10-16 headless: review M2 round 3 (1 blocking; counts 5, 3, 1+1): CR [#908] (`Error::Unsupported`'s doc omits the new cases) accepted, fixed by [#909] (row: Split, CR triage, commit order, wave dispatch); backlog [#911] (README re-wrap) into M2 (row: milestone acceptance within the plan); backlog [#910] (E3-06 spec's `Unsupported` row, a Core amendment for the user) stays backlog.
- 2026-10-16 headless: [#911] also re-wraps the `summary::summarize` bullet, because its check (`awk 'length>120'` prints nothing) is the oracle and its premise that the rest of the README was wrapped was wrong; wording unchanged (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M2 round 4 (0 blocking; counts 5, 3, 1+1, 0): backlog [#912] (`Error::Unsupported`'s doc omits not-yet-mapped entities and wrong-kind references) stays backlog, not pulled in, because half of it waits on [#910]'s Core decision and the other half goes away with M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: M2 accepted: O3 and O6 have machine oracles (`fixture` record match, `spec` E3-06) and `cargo test -p rumi-step --test fixtures planar` is green in the full gate; ADR-0028 and the E3-06 spec were decided by the user on their escalation (row: milestone acceptance within the plan).
- 2026-10-16 headless: CR [#913] accepted: `summarize` lacks E3-06's bbox step (b), so the sphere's box can't match O4; item [#914] runs before [#847] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#916] (stale doc, the [#847] worker: the crate README says analytic entities come later) accepted; item [#917] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M3 round 1 (1 blocking): finding 1 (a seamless cylinder face, the Cooke's form, is a misleading `OuterBound`) split into CR [#918] (refuse it as `Unsupported`, accepted, item [#923]) and CR [#919] (synthesise its seam, an E3-06 amendment in M4: the user's); backlog [#924], [#925], [#926], [#927] into M3 (row: milestone acceptance within the plan); [#920], [#921], [#922] stay plain issues (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 [#928] (user): accept
- 2026-10-16 headless: CR [#919] accepted on [#928]: work item [#929] (seam synthesis and its E3-06 amendment) added to M4, After [#848], [#898], and [#849] runs After it; [#929] changes [#923]'s `seamless_cylinder_is_unsupported` assertion, which needs an ADR and the user's `tests-changed-approved` label (ADR-0011), noted on [#929] for M4 (row: not listed (one level up: user)).
- 2026-10-16 headless: review M3 round 2 (0 blocking; counts 1, 0+1): backlog [#930] (`LoopNotClosed`'s gap doc) into M3 (row: milestone acceptance within the plan); backlog [#931] (the seamless `Unsupported`'s id) absorbed by [#929], which already changes that assertion; [#932], [#933] stay plain issues (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M3 round 3 (0 blocking, nothing pulled in; counts 1, 0+1, 0); every O4 oracle is a machine one (`fixture`, `spec`), so M3 accepted (row: milestone acceptance within the plan).
- 2026-10-16 headless: CR [#934] (the [#929] worker: `Geometry::quadric` has no cone, so `CONICAL_SURFACE` never reaches `topology.rs` and the Cooke's seamless cone face #255 is `Unsupported`) accepted, within the spec [#929] amended and CR [#919]'s accepted scope; work item [#935] added to M4, [#849] After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: [#929] replaces `seamless_cylinder_is_unsupported` in place; it came from M3 [#923] on this unmerged branch, so `check-immutable.sh` (merge base with main) sees no changed assertion and ADR-0011's label is not needed, contrary to the item's note (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 [#937] (user): accept
- 2026-10-16 headless: CR [#936] accepted on [#937]: work items [#938] (B-spline faces and edges reach `rumi-brep`) and [#939] (closed-in-u B-spline seam, its E3-06 amendment) added to M4; [#849] runs After them (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#940] accepted: [#939] gains `crates/rumi-step/src/pcurve.rs` (`pcurve::fit_from`, a uv start hint, so the closed-in-u seam loop's pcurves join at the corners), no new item (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#941] accepted: work item [#942] (the closed-in-u seam survives the Cooke's inversion noise, `pcurve.rs` and `closed_seam_trims`) added to M4; [#849] runs After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 [#944] (user): accept
- 2026-10-16 headless: CR [#943] accepted on [#944] as option (a): work item [#945] (E3-06: Lens 2's healed split and amendments 1–4) added to M4; [#849] runs After it, and the oracle JSON stays as recorded (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M4 round 1 (2 blocking): CR [#946] (an AP242-chain part loses its assembly placement silently) accepted, fixed by [#948]; CR [#947] (E3-06's "Known healed split" says Lens 2 has 3 `EDGE_CURVE`s, the file has 2) is an approved-spec amendment, escalated to the user (row: Split, CR triage, commit order, wave dispatch; approved spec: not listed (one level up: user)).
- 2026-10-16 headless: backlog [#949], [#950], [#951], [#952], [#953] into M4; [#954] (one seam-edge helper, not strictly smaller) stays backlog (row: milestone acceptance within the plan).
- 2026-10-16 headless: backlog [#955] (the closed-in-u seam's second hint carries the first rim's v, reported by the [#951] worker) stays a plain issue: no fixture is closed in both directions (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-17 [#956] (user): accept
- 2026-10-17 headless: CR [#947] accepted on [#956]; fix item [#957] in M4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-17 headless: review M4 round 2 (2 blocking; counts 2+5, 2+1): CRs [#958] ([#949]'s build-once guard drops [#948]'s placement when two SDRs reach one ABSR) and [#959] (`fixtures.rs:178` still says 3 edges in the file, a comment only) accepted, fixed by [#960], [#961] (row: Split, CR triage, commit order, wave dispatch); backlog [#962] (two inline distances [#953] left) into M4 (row: milestone acceptance within the plan).
- 2026-10-17 headless: review M4 round 3 (0 blocking; counts 2+5, 2+1, 0+2): CRs [#958] and [#959] fixed; backlog [#963] (round 3 findings 1 and 2: `read`'s placement comment and dead re-destructure) and [#964] (finding 3: `pcurve.rs`'s `dist` copies) into M4 (row: milestone acceptance within the plan); M4 is reviewed again after they land.
- 2026-10-17 headless: review M4 round 4: 0 blocking, nothing pulled in (counts 2+5, 2+1, 0+2, 0+0); [#963] and [#964] done (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-17 headless: M4 accepted: O5 has a machine oracle (`fixture` the recorded Cooke oracle and its 40 `GEOMETRIC_CURVE_SET` items) and `cooke_matches_the_oracle` is unignored and green in the full gate (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-17 headless: `CLAUDE.md` commands re-verified: full `scripts/check.sh` green on the clean tree; `rumi tools` lists the tools; `rumi-mcp-mesh`, `-thermal`, `-structural` bins exist; `core.hooksPath` is `.githooks`; cargo-deny 0.20.2, `uvx`, the Gmsh venv and the CalculiX conda `ccx` present.
- 2026-10-17 headless: plan done; roadmap row P marked done, with its Change log line.
- 2026-10-17 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#774]: https://github.com/ELEOptics/rumi/issues/774
[#799]: https://github.com/ELEOptics/rumi/issues/799
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#81]: https://github.com/ELEOptics/rumi/issues/81
[#826]: https://github.com/ELEOptics/rumi/issues/826
[#832]: https://github.com/ELEOptics/rumi/issues/832
[#834]: https://github.com/ELEOptics/rumi/issues/834
[#835]: https://github.com/ELEOptics/rumi/issues/835
[#836]: https://github.com/ELEOptics/rumi/issues/836
[#837]: https://github.com/ELEOptics/rumi/issues/837
[#838]: https://github.com/ELEOptics/rumi/issues/838
[#839]: https://github.com/ELEOptics/rumi/issues/839
[#840]: https://github.com/ELEOptics/rumi/issues/840
[#841]: https://github.com/ELEOptics/rumi/issues/841
[#842]: https://github.com/ELEOptics/rumi/issues/842
[#843]: https://github.com/ELEOptics/rumi/issues/843
[#844]: https://github.com/ELEOptics/rumi/issues/844
[#845]: https://github.com/ELEOptics/rumi/issues/845
[#846]: https://github.com/ELEOptics/rumi/issues/846
[#847]: https://github.com/ELEOptics/rumi/issues/847
[#848]: https://github.com/ELEOptics/rumi/issues/848
[#849]: https://github.com/ELEOptics/rumi/issues/849
[#850]: https://github.com/ELEOptics/rumi/pull/850
[#851]: https://github.com/ELEOptics/rumi/issues/851
[#852]: https://github.com/ELEOptics/rumi/issues/852
[#853]: https://github.com/ELEOptics/rumi/issues/853
[#854]: https://github.com/ELEOptics/rumi/issues/854
[#855]: https://github.com/ELEOptics/rumi/issues/855
[#856]: https://github.com/ELEOptics/rumi/issues/856
[#857]: https://github.com/ELEOptics/rumi/issues/857
[#858]: https://github.com/ELEOptics/rumi/issues/858
[#859]: https://github.com/ELEOptics/rumi/issues/859
[#860]: https://github.com/ELEOptics/rumi/issues/860
[#861]: https://github.com/ELEOptics/rumi/issues/861
[#862]: https://github.com/ELEOptics/rumi/issues/862
[#863]: https://github.com/ELEOptics/rumi/issues/863
[#864]: https://github.com/ELEOptics/rumi/issues/864
[#865]: https://github.com/ELEOptics/rumi/issues/865
[#866]: https://github.com/ELEOptics/rumi/issues/866
[#867]: https://github.com/ELEOptics/rumi/issues/867
[#87]: https://github.com/ELEOptics/rumi/issues/87
[#869]: https://github.com/ELEOptics/rumi/issues/869
[#870]: https://github.com/ELEOptics/rumi/issues/870
[#871]: https://github.com/ELEOptics/rumi/issues/871
[#872]: https://github.com/ELEOptics/rumi/issues/872
[#873]: https://github.com/ELEOptics/rumi/issues/873
[#874]: https://github.com/ELEOptics/rumi/issues/874
[#876]: https://github.com/ELEOptics/rumi/issues/876
[#877]: https://github.com/ELEOptics/rumi/issues/877
[#878]: https://github.com/ELEOptics/rumi/issues/878
[#879]: https://github.com/ELEOptics/rumi/issues/879
[#880]: https://github.com/ELEOptics/rumi/issues/880
[#881]: https://github.com/ELEOptics/rumi/issues/881
[#882]: https://github.com/ELEOptics/rumi/issues/882
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#887]: https://github.com/ELEOptics/rumi/issues/887
[#888]: https://github.com/ELEOptics/rumi/issues/888
[#889]: https://github.com/ELEOptics/rumi/issues/889
[#890]: https://github.com/ELEOptics/rumi/issues/890
[#891]: https://github.com/ELEOptics/rumi/issues/891
[#892]: https://github.com/ELEOptics/rumi/issues/892
[#893]: https://github.com/ELEOptics/rumi/issues/893
[#894]: https://github.com/ELEOptics/rumi/issues/894
[#895]: https://github.com/ELEOptics/rumi/issues/895
[#896]: https://github.com/ELEOptics/rumi/issues/896
[#897]: https://github.com/ELEOptics/rumi/issues/897
[#898]: https://github.com/ELEOptics/rumi/issues/898
[#899]: https://github.com/ELEOptics/rumi/issues/899
[#900]: https://github.com/ELEOptics/rumi/issues/900
[#901]: https://github.com/ELEOptics/rumi/issues/901
[#902]: https://github.com/ELEOptics/rumi/issues/902
[#903]: https://github.com/ELEOptics/rumi/issues/903
[#904]: https://github.com/ELEOptics/rumi/issues/904
[#905]: https://github.com/ELEOptics/rumi/issues/905
[#906]: https://github.com/ELEOptics/rumi/issues/906
[#907]: https://github.com/ELEOptics/rumi/issues/907
[#678]: https://github.com/ELEOptics/rumi/issues/678
[#908]: https://github.com/ELEOptics/rumi/issues/908
[#909]: https://github.com/ELEOptics/rumi/issues/909
[#910]: https://github.com/ELEOptics/rumi/issues/910
[#911]: https://github.com/ELEOptics/rumi/issues/911
[#912]: https://github.com/ELEOptics/rumi/issues/912
[#913]: https://github.com/ELEOptics/rumi/issues/913
[#914]: https://github.com/ELEOptics/rumi/issues/914
[#915]: https://github.com/ELEOptics/rumi/issues/915
[#916]: https://github.com/ELEOptics/rumi/issues/916
[#917]: https://github.com/ELEOptics/rumi/issues/917
[#918]: https://github.com/ELEOptics/rumi/issues/918
[#919]: https://github.com/ELEOptics/rumi/issues/919
[#920]: https://github.com/ELEOptics/rumi/issues/920
[#921]: https://github.com/ELEOptics/rumi/issues/921
[#922]: https://github.com/ELEOptics/rumi/issues/922
[#923]: https://github.com/ELEOptics/rumi/issues/923
[#924]: https://github.com/ELEOptics/rumi/issues/924
[#925]: https://github.com/ELEOptics/rumi/issues/925
[#926]: https://github.com/ELEOptics/rumi/issues/926
[#927]: https://github.com/ELEOptics/rumi/issues/927
[#928]: https://github.com/ELEOptics/rumi/issues/928
[#929]: https://github.com/ELEOptics/rumi/issues/929
[#934]: https://github.com/ELEOptics/rumi/issues/934
[#935]: https://github.com/ELEOptics/rumi/issues/935
[#937]: https://github.com/ELEOptics/rumi/issues/937
[#936]: https://github.com/ELEOptics/rumi/issues/936
[#938]: https://github.com/ELEOptics/rumi/issues/938
[#939]: https://github.com/ELEOptics/rumi/issues/939
[#940]: https://github.com/ELEOptics/rumi/issues/940
[#930]: https://github.com/ELEOptics/rumi/issues/930
[#931]: https://github.com/ELEOptics/rumi/issues/931
[#941]: https://github.com/ELEOptics/rumi/issues/941
[#942]: https://github.com/ELEOptics/rumi/issues/942
[#944]: https://github.com/ELEOptics/rumi/issues/944
[#943]: https://github.com/ELEOptics/rumi/issues/943
[#945]: https://github.com/ELEOptics/rumi/issues/945
[#946]: https://github.com/ELEOptics/rumi/issues/946
[#947]: https://github.com/ELEOptics/rumi/issues/947
[#956]: https://github.com/ELEOptics/rumi/issues/956
[#957]: https://github.com/ELEOptics/rumi/issues/957
[#948]: https://github.com/ELEOptics/rumi/issues/948
[#958]: https://github.com/ELEOptics/rumi/issues/958
[#959]: https://github.com/ELEOptics/rumi/issues/959
[#960]: https://github.com/ELEOptics/rumi/issues/960
[#961]: https://github.com/ELEOptics/rumi/issues/961
[#962]: https://github.com/ELEOptics/rumi/issues/962
[#963]: https://github.com/ELEOptics/rumi/issues/963
[#964]: https://github.com/ELEOptics/rumi/issues/964
[#949]: https://github.com/ELEOptics/rumi/issues/949
[#950]: https://github.com/ELEOptics/rumi/issues/950
[#951]: https://github.com/ELEOptics/rumi/issues/951
[#952]: https://github.com/ELEOptics/rumi/issues/952
[#953]: https://github.com/ELEOptics/rumi/issues/953
[#954]: https://github.com/ELEOptics/rumi/issues/954
[#955]: https://github.com/ELEOptics/rumi/issues/955
