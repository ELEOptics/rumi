# Plan #1208: B-rep healing

Status: done 2026-10-29
Branch: `plan/1208-brep-healing` PR: opened after the approval commit (plan issue #1208) Depends on: plan #1077 Roadmap: `agent_docs/roadmap.md`, row U

## Problem

rumi meshes every fixture in-house (plan #1077), but only exports that are already within the import tolerance:
`build()` widens an entity to the gap it finds up to the ceiling and refuses past it (ADR-0027,
`ToleranceAboveCeiling`), so a real export with a larger gap stops at the reader, and the Cooke reads only because T
raised its ceiling to `IMPORT_COOKE`. E3-10 is the healing step row U exists for: sew within a heal tolerance and
report what changed, so a gapped export reaches `rumi-mesh-surf`. Plan #1077 also left a verified bug in the query
that O3's node-on-face check relies on: `closest_point` misses the nearest point of a Cooke edge by up to 47 µm, and an
edge candidate's `distance` is to the edge point, not to the surface (#1154).

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `closest_point` finds the nearest point of every Cooke edge and returns a point on the surface | given the Cooke read at `IMPORT_COOKE` with `BrepChecks`; when `closest_point(face, C(t))` runs for every face, every edge on its loops and nine parameters `t` per edge, at `i/8` of the domain for `i` in 0..8 with the end replaced by 999/1000 (#1154's point), within spec E3-05's 30 s debug budget; then the returned `point` is `S(uv)` within `BREP_DEFAULT`, `distance` is `\|point - C(t)\|`, and `distance` is at most the trim's own surface point's gap `\|S(P(t')) - C(t)\|` plus `BREP_DEFAULT` | `property` the trim's pcurve point is a point of the face, so the nearest point is no farther (#1154's 47 µm against #1153's measured 1.253 µm); `closed-form` the surface evaluated at the returned uv | `crates/rumi-step/tests/queries.rs::closest_point_on_every_cooke_edge_is_on_its_face` |
| O2 | The E3-10 spec is approved, with the decision whether healing moves geometry | given `agent_docs/specs/E3-10-brep-healing.md`; when the user answers its escalation; then the spec's Status is `approved` and it names what healing may move | `user` the spec's issue (ADR-0012) | the spec issue's `decision:` comment |
| O3 | A scripted fixture with a gap past the import ceiling exists, `rumi-step` refuses it today, and OCCT reads it | given `fixtures/step/gap.step` (a 10 mm cube whose edges are `B_SPLINE_CURVE_WITH_KNOTS`, one `VERTEX_POINT` moved 10 µm off its three edges' ends by `gap.py`); when `rumi_step::read` runs at `IMPORT_BOOLEAN` and at `IMPORT_COOKE`; then each is `BrepError::ToleranceAboveCeiling` on an edge or vertex of that corner; and `gap.oracle.json` records one volume, 6 faces and 12 edges, and `gap.mass.json`'s volume is the cube's 1000 mm³ within `MASS_OCCT_REL` | `fixture` `gap.py`'s cube and shift; `reference` OCCT through `step_import` (`gap.oracle.json`, `gap.mass.json`); `closed-form` the cube volume | `crates/rumi-step/tests/gap.rs::gap_fixture_is_refused_and_occt_reads_it` |
| O4 | The gap fixture heals and reports what changed; healing moves no surface or curve | given `gap.step` and the Cooke; when `rumi_step::read_healed` runs with the heal tolerance, at `IMPORT_BOOLEAN` for the gap fixture and at `IMPORT_COOKE` for the Cooke, the ceiling `read` uses for it (#1155; CR #1343); then each returns `Ok` and passes `BrepChecks`; the gap fixture's report has one `Moved` entry, the vertex `gap.py` moved, by the shift within `BREP_DEFAULT`, and that vertex's tolerance stays at `IMPORT_BOOLEAN` (so the test cannot pass by widening, which is `read` at a higher ceiling); the Cooke's report has no `Moved` entry past its vertices' own gaps and no edge or vertex tolerance above `IMPORT_COOKE`; and every surface, B-spline 3D curve and its pcurve equals the unhealed read's (`read` at a ceiling past the gap), a healed `LINE` and its pcurve within its `Moved` distance, surfaces compared at the same parameters over their common domain | `fixture` `gap.py`'s shift; `measurement` #1155 (`IMPORT_COOKE`); `metamorphic` healed against unhealed geometry | `crates/rumi-step/tests/heal.rs::gap_fixture_heals_and_reports`, `::cooke_heals_without_moving_a_surface` |
| O5 | The healed gap fixture meshes watertight with OCCT's mass properties | given `gap.step` read healed; when `rumi_mesh_surf::mesh` runs with `Params::default()`; then the mesh passes `Check::SURFACE` and its area and volume match `gap.mass.json` within `MESH_OCCT_REL` (spec E4-05's bound for a planar solid) | `reference` OCCT (`gap.mass.json`, ADR-0004); `property` the surface checks | `crates/rumi-mesh-surf/tests/heal.rs::healed_gap_fixture_meshes_watertight` |
| O6 | The healed Cooke still passes plan #1077's O3 and O4 | given the Cooke read healed at `IMPORT_COOKE` (CR #1343); when it is meshed as O3 and O4 mesh it; then O3's assertions hold with each node's on-face bound the largest tolerance of its face's edges after healing (`IMPORT_COOKE`, as O3 uses), and O4's (against the Onshape tessellation) hold as written | as O3 and O4: `reference` OCCT (`Cooke Triplet Barrel Demo.mass.json`), `fixture` Onshape (`.tess.json`) | `crates/rumi-mesh-surf/tests/fixtures.rs::healed_cooke_meshes_watertight_within_chord`, `crates/rumi-mesh-surf/tests/onshape.rs::healed_cooke_matches_onshape_tessellation` |

## Non-goals

- Sewing faces across free edges (an unsewn shell: two edges where one belongs): no fixture has one; the Cooke's and
  `gap.step`'s shells share their edges. Next plan, with E1-08's corpus ("Volume mesher").
- Re-fitting a 3D curve or pcurve onto its face: unless the user's answer on the spec asks for it (then a CR adds its
  items), the Cooke's 1.253 µm edge gap is widened and reported, so no optical face or its trim moves.
- A `rumi` tool, MCP tool or `rumi-jobs` run for healing, and a `--heal` flag on `mesh_fixture`: no outcome needs
  one; healing is a library step before meshing, as `read` is.
- Retiring `IMPORT_COOKE` from O3 and O4: it changes existing tests (ADR-0011); O6 adds the healed Cooke beside them.
- #1158's six `rumi-brep` test fixtures, which row U names as fixtures with a gap: #1156 moved their 3D curves onto their faces, so nothing is left to heal.
- Healing on the Gmsh path (`heal.json`, ADR-0025; Cooke Lens 2, #696): v1's, unchanged.
- The E3-05 leftovers no rewritten line reaches: #1003 (its fix edits an existing test fixture, whose label is the
  user's), #1007 (no fixture has a degenerate curve end; `edge_tangent` is not rewritten).
- The conditional absorbs whose files or specs this plan does not list: #1102 (`rumi-validate`'s `tolerance.rs`),
  #1122, #1178 and #1196 (spec E4-05), #1127 and #1187 (`face.rs`).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #1154 | absorb (reuse) | M1: the `closest_point` fix |
| #1005 | absorb | M1, #1154's item: the `grid` and `dist` closures and edge knot list it rewrites become one helper each |
| #989 | absorb | M1, #1154's item: the knot list, the same helper as #1005's |
| #1012 | absorb | M1, #1154's item: `failed()` inlined at its call sites |
| #1013 | absorb | M1, #1154's item: `face_normal`'s dead `\|\| l == 0.0`, a one-term delete in the same file and commit |
| #1004 | absorb | M1, #1154's item: spec E3-05 (Core, listed) reads one way for `point_on_face` on an inversion failure, the Outputs' (the code's) |
| #1003 | related | its Deferred row stays: the fix edits an existing test fixture |
| #1007 | related | its Deferred row stays: `edge_tangent` is not rewritten |
| #1102, #1122, #1127, #1178, #1187, #1196 | related | their Deferred rows stay: files and specs this plan does not list |
| #696 | related | the Gmsh path's healing, v1 |
| #1182 | related | O6 adds a test beside `triplet_and_cooke_solids_mesh` in the same file |

## Constraints and assumptions

- `BREP_DEFAULT` is 1e-6 mm (1 nm) and `IMPORT_BOOLEAN` 1e-3 mm (1 µm) (`crates/rumi-core/src/tolerance.rs`); row U's
  "past `BREP_DEFAULT` 1 µm" means `IMPORT_BOOLEAN`.
- The Cooke's solid 3, face 0, edge 0 lies up to 1.253 µm off its face (#1153), so no point of that edge is within
  `BREP_DEFAULT` of the face. Row U's exit "a distance within `BREP_DEFAULT`" cannot hold as written; O1 states what it
  means: no farther than the face's own trim point, and the returned point on the surface within `BREP_DEFAULT`.
- `closest_point`'s callers: `rumi-mesh-surf`'s `face.rs` (reads `uv` only), O3's node-on-face check
  (`crates/rumi-mesh-surf/tests/fixtures.rs:127`, `distance` against the import tolerance, 2 µm for the Cooke: a
  surface distance of 1.253 µm still passes), and `rumi-step`'s query tests. phos-core and phos do not call
  `rumi-brep` (checked in the local clones, 2026-10-27).
- `rumi-step`'s and `rumi-mesh-surf`'s fixture tests list their stems, so `gap.step` joins no existing test.
- `Brep::move_vertex` keeps tolerances (`crates/rumi-brep/src/lib.rs:298`) and ADR-0027 rules out tightening, so
  healing acts on the builder before `build()`, and `build()` widens only what healing left.
- `rumi-step` builds a `LINE` edge through its two vertex points (`crates/rumi-step/src/geometry.rs:207`), so a
  vertex moved on a Gmsh box drags its three edges off their planes: an edge-to-face gap, not a vertex gap. A
  `B_SPLINE_CURVE_WITH_KNOTS` edge is read from its own control points (`geometry.rs:238`), so `gap.py` writes a cube
  with B-spline edges, the shape of `topology.rs`'s `bspline_cap_step` test fixture, and a moved `VERTEX_POINT` is a
  true vertex gap that only the vertex has to move to close. OCCT reads a 10 µm vertex gap: if `step_import`
  refuses `gap.step`, the kill criterion's fixture clause fires.
- `BrepBuilder`'s fields are private to `builder.rs` (`builder.rs:101`), so healing is a `BrepBuilder` method there,
  beside `widenings`, which it reuses; its report reuses `Widened` and adds `Moved`.
- Size: P, Q and T each ran about four times their planned items (row U), so this plan's 9 items are its shape, not
  its cost: expect CRs in M1 (the miss's cause) and M3 (the mesher on a healed vertex).

## Decisions

- ADR-0027: widen, never tighten; the ceiling is a builder setting. Healing runs before `build()`, so nothing is
  tightened after `build()` widens it.
- ADR-0012: E3-10 is `[SPEC]`; the user approves it on its issue, with the one decision row U bundles there: whether
  healing moves geometry (a vertex; a re-fitted curve or pcurve) or only tolerances and the report. The spec
  recommends vertices only: a vertex moves to its edges' ends within the heal tolerance, no surface, curve or pcurve
  moves, so no optical face does; what is left is widened and reported. The items below follow that; a
  tolerances-only answer is the kill criterion's report-only healing: O4's `Moved` entry becomes a `Widened` one and #1214's body widens, with no CR; a
  re-fitted-curve answer is a CR.
- ADR-0026: debug builds run the checker after `build()`; healing before `build()` needs no new mutator.
- ADR-0011: no existing test changes; O6 adds tests beside O3 and O4.
- ADR-0002: clean room: no OCCT `ShapeFix` or Gmsh source; manuals and papers only.
- No new ADR: the approved spec records the healing decision, as ADR-0012 provides.
- Core changes, approved with this plan: spec E3-05 (`closest_point` Outputs: the point and distance are the
  surface's at `uv`; Algorithm 1's "Degenerate" sentence to the Outputs' rule, #1004); the new spec E3-10; one heal
  tolerance constant in `rumi-core::tolerance`; `rumi-brep`'s public API (`closest_point`'s edge-candidate `point` and
  `distance`; `BrepBuilder::heal` and its `Moved` report entry) and `rumi-step`'s (`read_healed`, additive). No phos-core or phos follow-up: neither
  calls them.

## Milestones

### M1: The spec, and closest_point on every Cooke edge ✅ done 2026-10-28 GitHub: `P1208 M1: The spec, and closest_point on every Cooke edge`

Demo: the spec's approval on its issue; `cargo test -p rumi-step --test queries closest_point_on_every_cooke_edge --
--nocapture`: the base's failure (solid 3, face 0, edge 0 at 47 µm) quoted, then green with the worst distance per
edge printed. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #1209 | E3-10 spec `agent_docs/specs/E3-10-brep-healing.md` from `TEMPLATE.md`: input the `BrepBuilder` `rumi-step` fills; the heal tolerance (a `rumi-core::tolerance` constant: value and justification, above `gap.py`'s 10 µm); what healing may move (the decision; vertices only recommended, tolerances only as the fallback); `BrepBuilder::heal(&mut self, heal: DistTol)` and its report (`Moved`: vertex, before, after, distance; `Widened` as `build()` reports it); a moved vertex keeps the import tolerance; `rumi_step::read_healed(bytes, import, heal, checker)`'s signature and how it differs from `read` at a ceiling of `heal`; free-edge sewing out of scope. The user approves it on the issue with the decision | forced (ADR-0012: `[SPEC]` before code; row U bundles the geometry decision into this escalation). First in M1 because a blocked plan runs nothing, so the user's answer overlaps nothing later; considered it first in M2, which idles the plan after M1 | `agent_docs/specs/E3-10-brep-healing.md` | none (a spec; ADR-0012) | none |
| #1210 | O1 acceptance test, skipped | forced (`workflow.md`, TDD: the first item writes them skipped); in `rumi-step`'s tests because they read the Cooke with `BrepChecks` there (#1003: `rumi-brep`'s unit tests cannot) | `crates/rumi-step/tests/queries.rs` | `queries.rs::closest_point_on_every_cooke_edge_is_on_its_face` (fails at the base: 4.7e-2 mm) | none |
| #1154 reuse | The edge candidate finds the edge's nearest point (the cause of the miss, in `nearest_on_edge`'s sample or the candidate ranking, named in the commit) and returns `point = S(uv)` and `distance = \|S(uv) - P\|`; the rewritten lines take one `grid`, `dist` and knot-list helper (#1005, #989), `failed()` inlined (#1012), `face_normal`'s dead term dropped (#1013); spec E3-05's `closest_point` Outputs say so, and Algorithm 1's "Degenerate" sentence reads as its Outputs (#1004); unskip O1 | the surface point because O3's node-on-face check measures `distance` and must see an edge off its face (#1154); considered keeping the edge point and adding a `gap` field, a second public field each caller must know to read. The spec follows the code on #1004 because the code's rule is the one O3 and the mesher run on; considered the Algorithm's `Failed`, a behaviour change no outcome needs. Watch: an existing test that asserts the edge point's semantics stops the item with a CR (ADR-0011) | `crates/rumi-brep/src/query.rs`, `agent_docs/specs/E3-05-brep-queries.md` | `query.rs` unit `closest_point_on_an_edge_off_its_face_measures_to_the_surface` (a plane and a B-spline edge 1e-3 mm above it: `distance` 1e-3 mm, `point` on the plane; `oracle: closed-form`); O1 | #1210 |
| #1238 | Finish #1005 and #989 in `query.rs`: delete `face_points`' shadowed `grid` closure; `edge_knots` takes `(spans, a, z)` and `Region::new` calls it (review M1 round 1, finding 1) | `edge_knots` over spans because the pcurve list is the same list over a `Curve2D`'s spans; considered a second helper per curve type, the duplicate #989 names | `crates/rumi-brep/src/query.rs` | none (a refactor; O1 and the `rumi-brep` units stay green) | #1154 |
| #1239 | Spec E3-05 Algorithm 3 step 2 states the multi-start Newton once (review M1 round 1, finding 5) | forced (the step's first clause contradicts its second; within the E3-05 change the Decisions approve) | `agent_docs/specs/E3-05-brep-queries.md` | none (a doc) | #1154 |
| #1243 | Spec E3-05 Algorithm 3 step 2 names Newton's stops as `nearest_on_edge` has them: the `INVERT_POINT` step, a non-positive `g'`, 30 steps; no `INVERT_COSINE` (review M1 round 2, finding 1) | the doc follows the code because the stops it has are the ones O1 runs on; considered adding the cosine stop to the code, a behaviour change no outcome needs | `agent_docs/specs/E3-05-brep-queries.md` | none (a doc) | #1239 |
| #1248 | Spec E3-05 gives one account of the edge Newton's stops: line 45 ties `INVERT_COSINE` to `Surface::invert` and `face_normal`, not the edge Newton (CR #1246); step 2 adds the failed-derivative exit (#1247) (review M1 round 3) | the doc follows the code, as #1243; one item because both edits describe the same loop in the same spec | `agent_docs/specs/E3-05-brep-queries.md` | none (a doc) | #1243 |

### M2: A gap rumi-step refuses ✅ done 2026-10-29 GitHub: `P1208 M2: A gap rumi-step refuses`

Demo: `cargo test -p rumi-step --test gap -- --nocapture` prints the refusal (`ToleranceAboveCeiling` on an edge or
vertex at the moved corner) and OCCT's counts and volume for `gap.step`. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #1211 | O3 acceptance test, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/gap.rs` | `gap.rs::gap_fixture_is_refused_and_occt_reads_it` | none |
| #1212 | `fixtures/step/gap.py` writes `gap.step`: the Part 21 text of a 10 mm cube with planar faces and `B_SPLINE_CURVE_WITH_KNOTS` edges (the shape of `topology.rs`'s `bspline_cap_step`), one `VERTEX_POINT`'s point moved 10 µm, `FILE_NAME` pinned; `gap.oracle.json` and `gap.mass.json` recorded by `step_import` (`agent_docs/oracles/gmsh.md`, "step_import", the Gmsh venv's `bin` on `PATH`); `fixtures/README.md`: the `gap` rows, its regeneration command and SHA-256, and "seven" stems made eight for `.oracle.json` and `.mass.json` (no `.props.json`: `gap` has no Onshape part, so it is outside `mass_properties_match_onshape`); unskip O3 | B-spline edges because `rumi-step` reads a `LINE` through its vertices (`geometry.rs:207`), so a moved vertex on a Gmsh box is an edge-to-face gap that moving the vertex back cannot close without moving three curves; considered `cutters.py`'s Gmsh box with a text edit, which gives that gap | `fixtures/step/gap.py`, `fixtures/README.md` (and the data files) | O3 | #1211 |
| #1298 | `agent_docs/oracles/gmsh.md:70` points to `fixtures/step/` and names no fixture count, as the user decided on #1283 (stale doc noticed by #1212's worker; CR #1281 rejected as drafted) | forced (the user's #1283 answer states the edit); considered CR #1281's "Each `<stem>.oracle.json`" without the directory, which the user rejected | `agent_docs/oracles/gmsh.md` | none (a doc) | #1212 |
| #1282 | `step_import.rs` re-runs `step_import` on `gap.step` against `gap.oracle.json` and `gap.mass.json` in a new test, so `gmsh.md:70`'s "each ... re-run" holds for `gap` (CR #1299, review M2 round 1, finding 1) | a new test because ADR-0011 counts editing `STEMS` as editing an existing test's input; considered adding `"gap"` to `STEMS`, the smaller diff, which changes an existing test | `crates/rumi-mesh-gmsh/tests/step_import.rs` (added lines only) | `step_import.rs::gap_recorded_summary_and_mass_reproduce` (`oracle: metamorphic`) | none |
| #1303 | `crates/rumi-mesh-gmsh/README.md:54` points to `fixtures/step/` with no count, as #1298 did for `gmsh.md`; `fixtures/README.md:23`'s `.props.json` row reads "the `.oracle.json` stems except `gap`, which has no Onshape part" (CR #1300, CR #1301, review M2 round 1, findings 2 and 3) | no count, following the user's #1283 answer; one item because both edits fix the same stale count of seven | `crates/rumi-mesh-gmsh/README.md`, `fixtures/README.md` | none (a doc) | none |
| #1304 | `gap.py`'s template names `gap` and the pinned date, and its two unguarded `str.replace` lines go; `gap.step` regenerates byte-identical (CR #1302, review M2 round 1, finding 4) | forced (the replaces' output is fixed and they fail silently); considered a count guard on each replace, which keeps two steps that do nothing | `fixtures/step/gap.py` | none (output unchanged: `cmp` and the README's SHA-256 quoted) | none |
| #1305 | A new `gap.rs` test asserts the refusal's `needed` is at least `gap.py`'s 10 µm move less `IMPORT_BOOLEAN`, so a refusal from another defect fails it (review M2 round 1, finding 5, backlog pulled in) | a new test because ADR-0011 forbids editing the existing assertion; considered asserting the refused `id`, an internal numbering the fixture does not pin | `crates/rumi-step/tests/gap.rs` (added lines only) | `gap.rs::gap_refusal_needs_the_moved_distance` (`oracle: fixture`) | none |
| #1307 | `gap.py`'s `MOVED_MM` line names `crates/rumi-step/tests/gap.rs`'s `MOVED_MM` as the hand copy to keep in step; `gap.step` regenerates byte-identical (review M2 round 2, finding 2, backlog pulled in) | a comment in `gap.py` because deriving the move in `gap.rs` from `gap.step` edits the assertion #1305 added (ADR-0011), and the fixture script is where a change to the move starts; considered parsing `gap.step` in the test | `fixtures/step/gap.py` | none (a comment: `cmp` and the README's SHA-256 quoted) | none |
| #1309 | `agent_docs/oracles/gmsh.md:75-76` names `tests/step_import.rs`, not `recorded_masses_reproduce`, as re-running each fixture's `mass.json` (CR #1306, review M2 round 2, finding 1; the user accepted it on #1308) | the file, not the test, because it stays true for `gap` and follows the user's #1283 answer (point to the place, no count); considered naming both tests, which a third test would make stale | `agent_docs/oracles/gmsh.md` | none (a doc) | none |

### M3: Heal, report, mesh ✅ done 2026-10-29 GitHub: `P1208 M3: Heal, report, mesh`

Demo: `cargo test -p rumi-step --test heal -- --nocapture` prints each report (the gap fixture's `Moved` vertex, the
Cooke's empty reports at `IMPORT_COOKE`, CR #1343, #1348); `cargo test -p rumi-mesh-surf --test heal -- --nocapture` prints the healed gap fixture's
mesh counts and its area and volume against OCCT's; O6's two tests green. Proves: O4, O5, O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #1213 | The heal tolerance constant the approved spec names, with unit, kind and justification | forced (CLAUDE.md: tolerances live in `rumi-core::tolerance`; listed Core) | `crates/rumi-core/src/tolerance.rs` | `tolerance.rs` unit: the ordering the spec states (above `gap.py`'s 10 µm and `IMPORT_COOKE`) (`oracle: spec` E3-10) | #1209 |
| #1214 | `BrepBuilder::heal` as the approved spec says (recommended: each vertex within the heal tolerance of its edges' ends moved to them, keeping its tolerance, every move reported as `Moved`; `build()` then widens what is left), `Moved` re-exported from `lib.rs`; the `rumi-brep` README lists it | in `builder.rs` beside `widenings` because the builder's fields are private there and heal reuses its gap measurement, and before `build()` because ADR-0027 forbids tightening what `build()` widened; considered a `heal.rs` over a built `Brep` through `move_vertex`, which leaves the widened tolerances standing and needs accessors | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/README.md` | `builder.rs` unit: a B-spline-edged cube, one vertex 1e-2 mm off: `heal` moves it by 1e-2 mm and `build()` succeeds at a 1e-3 mm ceiling with that vertex's tolerance unchanged; a vertex past the heal tolerance is not moved and `build()` refuses it (`oracle: closed-form`) | #1213 |
| #1327 (closed: superseded by CR #1328) | `BrepBuilder::heal` moves a vertex to its edge ends that agree with each other within its tolerance, not the centroid of all its ends, so a `LINE` end `rumi-step` built through the vertex point is the outlier; spec E3-10 line 61 and Algorithm step 4 say so (CR #1325, accepted by the user on #1326) | the agreeing ends because each `gap.step` corner has two B-spline ends and one line end through the moved vertex, whose centroid leaves the line end 6.7e-3 mm off, above the import tolerance; considered `rumi-step` building a `LINE` without the vertex point (a larger change to `read`) and an all-B-spline `gap.step` (changes M2's fixture and O3's evidence), CR #1325's alternatives | `agent_docs/specs/E3-10-brep-healing.md`, `crates/rumi-brep/src/builder.rs` | new `builder.rs` unit: two agreeing curve ends and one line end 1e-2 mm off, one `Moved` of 1e-2 mm (`oracle: closed-form`) | #1214 |
| #1332 | Spec E3-10's "`read_healed` against `read`" section states `read_healed`'s pre-pass: each vertex's healed point from its curve-defined edge ends, each `LINE` built through the healed points, then `heal` (the centroid rule, unchanged) and `build()`; a move off the line's planar faces is refused as `read` refuses it (CR #1328, accepted by the user on #1329, replacing CR #1325's rule and #1327) | the pre-pass because a `LINE` is built through its vertex points (`geometry.rs:207`) and the spec forbids `heal` to move a curve, so only building it through the healed point closes a line corner; considered `heal` moving a degree-1 curve's end (breaks "no 3D curve changes") and an all-B-spline `gap.step` (changes M2's fixture), CR #1328's alternatives | `agent_docs/specs/E3-10-brep-healing.md` | none (a doc) | #1214 |
| #1215 | `rumi_step::read_healed` (computes each healed vertex point from its curve-defined edge ends and builds each `LINE` through it, CR #1328; then runs `BrepBuilder::heal` before `build()`, returns the model and each solid's report), re-exported from `lib.rs`; then O4, O5 and O6's acceptance tests, skipped | the API first in the item because the skipped tests must compile against it, and `rumi_step::Error` has no `NotImplemented` to stub with; considered a stub item first, which adds an error variant to a public enum only to remove its use | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/lib.rs`; tests `crates/rumi-step/tests/heal.rs` (new), `crates/rumi-mesh-surf/tests/heal.rs` (new), new tests in `crates/rumi-mesh-surf/tests/fixtures.rs` and `onshape.rs` (no existing line changed) | `topology.rs` unit: `bspline_cap_step` with a vertex moved 1e-2 mm is refused by `read` and healed by `read_healed` (`oracle: closed-form`); O4, O5, O6, skipped | #1212, #1214, #1332 |
| #1216 | Unskip O4, O5 and O6, and whatever the mesher needs on a healed model through a CR; the `rumi-step` README lists `read_healed` | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/README.md` and the four test files; in the three Cooke tests #1215 added, the ceiling `IMPORT_COOKE` and O4 and O6's clauses as CR #1343 rewrote them (tests this plan added, not yet green) | O4, O5, O6 | #1215 |
| #1350 | The heal tests print what the Demo says: each `read_healed` report in `rumi-step`'s heal tests, and the healed gap fixture's mesh counts, area and volume against OCCT's; `healed_cooke_meshes_watertight_within_chord`'s doc comment says its bound is `IMPORT_COOKE` (CR #1348, CR #1349, review M3 round 1) | `eprintln!` because `--nocapture` shows it and the assertions stay as written; considered a `rumi` tool printing the report, which the plan's Non-goals rule out | `crates/rumi-step/tests/heal.rs`, `crates/rumi-mesh-surf/tests/heal.rs`, `crates/rumi-mesh-surf/tests/fixtures.rs` (doc comment) | none new: O4 and O5 with `--nocapture` print it | #1216 |
| #1351 | `read` stops computing the widening report it discards (review M3 round 1, finding 3) | `report.widened` only when `heal.is_some()` because the `None` path drops the report and `build()` widens again; considered caching `widenings` in the builder, a larger change | `crates/rumi-step/src/topology.rs` | `topology.rs` unit `read_skips_the_widening_report_but_builds_what_read_healed_reports`, added for the pre-commit hook (it passes without the change, #1357); `rumi-step/tests/heal.rs` stays green | #1216 |
| #1352 | `gap_fixture_heals_and_reports` checks that the moved vertex is `gap.py`'s (review M3 round 1, finding 6) | a new assertion on `moved.before` because a count and distance pass for any vertex; considered checking `after`, which every corner shares | `crates/rumi-step/tests/heal.rs` | new assertion: `moved.before` within `BREP_DEFAULT` of `gap.py`'s shifted corner (`oracle: fixture`) | #1350 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The miss in #1154 is not the edge search but the trim mapping on a fitted pcurve | M1 grows | the item names the cause in its commit; a second cause is a CR in M1 |
| The user answers "tolerances only" or "re-fit curves" on the spec | M3's items change | tolerances only: O4 reads `Widened`, #1214's body widens, no CR; re-fit: a CR adds its items |
| OCCT refuses `gap.step`, or no single-vertex edit makes `rumi-step` refuse it | no gap fixture | kill criterion U / R5: escalate (report-only healing, wait for E1-08, or continue) |
| The mesher fails on a healed vertex, or the healed Cooke fails O3 | M3 stalls | a CR in M3; after one CR limiting the sew to tolerances, kill criterion U / R5 |
| O1's sampling over the Cooke's edges is slow in debug | gate time | the item picks the parameters per edge to keep spec E3-05's 30 s budget (`rumi-brep` builds at opt-level 2 in dev, `Cargo.toml`) |
| Overrun (P, Q, T ran about 4x) | duration | milestones split, not the row; past the cap, escalate as plans #60 and #133 did |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-27 headless: row U planned from its roadmap row, exit and kill criteria, ADR-0012 and ADR-0027; plan approved (row: Choose, add or reorder rows).
- 2026-10-27 headless: O1 states the exit's "within `BREP_DEFAULT`" as the face's own trim point bound and the returned point on the surface within `BREP_DEFAULT`, since edge 0 lies 1.253 µm off its face (#1153) and `BREP_DEFAULT` is 1 nm, not the row's 1 µm (row: Choose, add or reorder rows).
- 2026-10-27 headless: #1004 resolved as spec E3-05 following the code (the Outputs' rule), no behaviour change (row: Choose, add or reorder rows).
- 2026-10-27 headless: the conditional absorbs stay related: the plan lists neither `rumi-validate`'s `tolerance.rs`, spec E4-05 nor `face.rs` (row: Choose, add or reorder rows).
- 2026-10-27 plan critic (fable), applied: the gap fixture has B-spline edges, since `rumi-step` builds a `LINE` through its vertices (finding 1); O4 asserts a `Moved` entry and the healed vertex's tolerance at the import tolerance, so widening alone cannot pass it (finding 2); healing is `BrepBuilder::heal` in `builder.rs`, whose fields are private (finding 3); O6 states its on-face bound (finding 4); the spec is M1's first item (finding 5); every test file is listed, and the API lands before its skipped tests instead of a stub, since `rumi_step::Error` has no `NotImplemented` (finding 6); README counts and the recording command (finding 7); the refusal names an edge or vertex (finding 8); #1158 in Non-goals (finding 9); nine fixed parameters per edge in O1 (finding 10). Rejected: none (row: Choose, add or reorder rows).
- 2026-10-28 #1218 (user): vertices
- 2026-10-28 headless: spec E3-10 set approved as #1218's `vertices` answer says (O2) (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-28 headless: backlog #1238 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: backlog #1239 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 review M1 round 1: 0 blocking; #1240, #1241 and #1242 stay plain issues (#1240 and #1241 change an existing test, ADR-0011; #1242 is a CR on the approved spec E3-10, which the user decides, needed before #1214).
- 2026-10-28 headless: backlog #1243 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 review M1 round 2: 0 blocking; #1244 stays a plain issue (optional, no smaller diff).
- 2026-10-28 headless: CR #1246 (review M1 round 3, blocking: spec E3-05:45 ties `INVERT_COSINE` to the edge Newton) accepted, within the E3-05 change the Decisions approve; work item #1248, which also takes backlog #1247 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: review M1 round 4: 0 blocking, nothing pulled in; rounds 1/2/3/4 counted 2/1/1/0 (blocking plus pulled in); CR #1246 resolved (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: M1 ticked; its acceptance waits on the user's demo go, since O2's oracle is `user` (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-29 #1249 (user): go
- 2026-10-29 headless: M1 accepted on #1249's `go` (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-29 #1283 (user): reject make the documentation point to the fixtures directory without naming an explicit number of fixtures
- 2026-10-29 headless: CR #1281 rejected on #1283's answer; its reason (point to the fixtures directory, no fixture count) becomes M2 work item #1298 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M2 round 1: 4 blocking, filed as CR #1299 (`gmsh.md:70`'s re-run claim is false for `gap`; work item #1282, which already tracked it, gets a new test), CR #1300 and CR #1301 (stale counts of seven; work item #1303), CR #1302 (`gap.py`'s unguarded replaces; work item #1304). All accepted: they keep every invariant and touch no Core file (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog #1305 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M2 round 2: 1 blocking, filed as CR #1306 (`gmsh.md:75-76` says `recorded_masses_reproduce` re-runs each fixture, but it skips `gap`); `gmsh.md` is an oracle protocol (Core), so the user decides, as on #1283; round counts 5/2 (blocking plus pulled in) (row: Security triggers, ..., changing an oracle or acceptance test, ... (user)).
- 2026-10-29 headless: backlog #1307 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 #1308 (user): accept
- 2026-10-29 headless: CR #1306 accepted on #1308's `accept`; work item #1309 in M2 (row: Security triggers, ..., changing an oracle or acceptance test, ... (user)).
- 2026-10-29 headless: review M2 round 3: 0 blocking, nothing pulled in; rounds 1/2/3 counted 5/2/0 (blocking plus pulled in); CRs #1299, #1300, #1301, #1302 and #1306 resolved (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: M2 accepted, since every oracle of O3 is a machine oracle (`fixture`, `reference`, `closed-form`) (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-29 #1326 (user): accept
- 2026-10-29 headless: CR #1325 accepted on #1326's `accept`; work item #1327 in M3, before #1215 (row: Security triggers, ..., changing an oracle or acceptance test, ... (user)).
- 2026-10-29 #1329 (user): accept
- 2026-10-29 headless: CR #1328 accepted on #1329's `accept`; spec item #1332 in M3, #1215 takes the `topology.rs` pre-pass and runs after #1332; #1327 closed without code, superseded with CR #1325's rule (row: Security triggers, ..., changing an oracle or acceptance test, ... (user)).
- 2026-10-29 #1344 (user): accept
- 2026-10-29 headless: CR #1343 accepted on #1344's `accept`: plan O4 and O6 read the Cooke healed at `IMPORT_COOKE`, O4's "equals" clause allows a healed `LINE` its `Moved` distance; the spec stays as approved. No new work item: the fix is this plan's own text and the three skipped Cooke tests in #1216's Files, which #1216 now edits; #1216 unblocked (row: Security triggers, ..., changing an oracle or acceptance test, ... (user)).
- 2026-10-29 headless: review M3 round 1: 2 blocking, filed as CR #1348 (the Demo promises output the heal tests do not print, and the Cooke's `Widened` edges CR #1343 removed) and CR #1349 (`fixtures.rs`'s stale 1.253 µm doc comment). Both accepted: they keep every invariant, touch no Core file and change no assertion. Work item #1350; the Demo now names the Cooke's empty reports (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog #1351 into M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog #1352 into M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M3 round 1 backlog left as plain issues: #1353 (the pre-pass misses `CIRCLE` arcs and seams; unclear fix), #1354 (the centroid rule duplicated; adds a public function), #1355 (spec E3-10's Test plan; Core) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: #1351's Test cell names the unit test the pre-commit hook needed (`check-tests-touched.sh` refuses a source change without a test); worker note filed as #1356 (`HealReport::widened` may be always empty on the STEP path) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M3 round 2: 0 blocking, nothing pulled in; rounds 1/2 counted 4/0 (blocking plus pulled in); CRs #1325, #1328, #1343, #1348 and #1349 resolved; finding 1 (the #1351 unit test pins nothing) left as backlog #1357 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: M3 accepted, since every oracle of O4, O5 and O6 is a machine oracle (`fixture`, `measurement`, `metamorphic`, `reference`, `property`) (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-29 headless: caught up with `origin/main` (`catchup.sh`: `roadmap`, resolved by rule, merge e2a2724, no review); `scripts/check.sh` green on the merge.
- 2026-10-29 headless: `CLAUDE.md` commands re-verified: `scripts/check.sh` and `--fast` green, `rumi tools` lists the tools, the scripts, `tools/oracle-gmsh/README.md`, `tools/oracle-onshape/mass.py`, `docs/agent-guide.md` and the three `rumi-mcp-*` binaries exist.
- 2026-10-29 headless: plan done; roadmap row U done 2026-10-29 with a Change log line (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-29 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
