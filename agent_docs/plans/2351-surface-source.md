# Plan #2351: In-house surface source

Status: approved 2026-11-22
Branch: `plan/2351-surface-source` PR: #2363 Depends on: none (shares spec E4-05 with plan #2278, AH; rebase if AH merges first) Roadmap: `agent_docs/roadmap.md`, row Surface-source
Course check: M1 — item 1 runs lens1 and cooke1 in M1, so M1 is the earliest test of the riskiest assumption (spade's limit in scaled uv, or one step-6 rule, holds a 3D floor on polar spheres and B-splines). Switch signal: at M1's end, any input has a triangle under the floor that touches a constraint edge after bisection to `h` (neither spade under `keep_constraint_edges` nor step 6 splits a boundary, so only edge grading, which no item builds, could fix it), or `recover` adds a Steiner point on any input.

## Problem

The frozen-boundary spike (plan #2319) answered go: a volume step that never touches the boundary ends valid on all four inputs, but only on Gmsh's surfaces (smallest angle 33.6° and up). `rumi-mesh-surf`'s surfaces (0.0° to 4.2°) defeat it. The user chose the in-house source (`inhouse`, 2026-11-21): `rumi-mesh-surf` must mesh bottom-up, with edges cut to a caller's maximum length and faces held to a 3D angle floor, so `Volume-mesher` can read the surface with the boundary frozen.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The hex prism meshes bottom-up at 5 mm with no skinny triangle, and `recover` keeps its surface | given `hex_prism.step`, when `rumi_mesh_surf::mesh` runs with `sizing: Some(Sizing { max_edge: 5 mm, min_angle: 20° })`, then every triangle's 3D radius-edge ratio is at most 2.5, every boundary edge piece is at most `h`, the mesh is watertight, its node count is at most 1.25 × 230 (Gmsh's surface nodes; it cannot bind at 5 mm, where Gmsh meshes at about h/2 (#2373), recorded anyway), and `recover` returns no Steiner point | `property` spec E4-05 as amended (radius-edge = 1/(2 sin θmin); 2.5 is the frozen exception's floor, doc 14); `user` the 1.25× bar on `fixture` doc 14's Gmsh 4.15.2 counts | `crates/rumi-mesh-tet/tests/surface_source.rs::hex_prism_surface_is_sized_and_recovers` |
| O2 | The three curved inputs meet the same bar at 1 mm | as O1 for `triplet_barrel`, triplet lens 1 and Cooke Lens 1 at 1 mm (node bars 1.25 × 5688, 1443 and 836) | as O1 | `surface_source.rs::curved_inputs_are_sized_and_recover` |
| O3 | The spike's frozen driver ends on rumi's surface as it did on Gmsh's | given a `git archive` copy of M2's head with plan #2319's `frozen.patch`, when the frozen driver runs on the four sized surfaces, then each ends under 4 × Gmsh's solid nodes, with no refused tet, `rumi-validate` green and every tet outside the exception at 15° or more; the exception is recorded by count, and the surface table is appended to doc 14 | `fixture` doc 14's Gmsh 4.15.2 solid counts; `measurement` this run | record: the plan folder's `frozen.cmd` output, doc 14 |

## Non-goals

- Sizing on the default path. `sizing: None` keeps today's edges and spade's zero-vertex classification; only step 4's scaling reaches the default path (user, round 1).
- A wall-time bar. Wall time is recorded in the frozen run, not gated (user, round 1).
- Edge grading as a size field (an edge cut shorter than `h` near a small feature). The split of an encroached boundary piece by step 6 (#2377, the user 2026-11-23) is in scope.
- The production frozen volume step, the improvement pass, the sliver pass and the size penalty: `Volume-mesher`.
- `size_mm` wiring through `MeshRequest`: `Volume-mesher`'s `mesher` field.
- Interface conformity across solids: `Volume-mesher`'s first check.
- A size field or grading. There is one `h` per call.
- Gmsh's 2D mesher as the source: the kill row's option.
- #1878's split overlap and #2222's hang: the frozen design runs no split code.
- AI's seam-free cut in `face.rs`: AI's, one row at a time.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #1178 | absorb (reuse) | step 4 uv scaling on every path (M1, user) |
| #1127, #1187 | absorb | folded into #1178's item: the scaling reads the outer ring's uv box (#1187) beside the borrowed samples (#1127) (user) |
| #1177 | absorb | folded into the edge-bisection item (`edges.rs`) (user) |
| #1133 | related | stays deferred under its condition (roadmap review finding 4) |
| #2233 | related | its O3 is `Volume-mesher`'s |
| #2064 | related | AI's (`boss.step`) |
| #2278 | related | AH; shares spec E4-05 |

## Constraints and assumptions

- Sizing sits behind `Params.sizing: Option<Sizing>`, where `Sizing { max_edge: Length, min_angle: Angle }`. Both fields are required, with no default and no `rumi-core::tolerance` constant (AB's `RadiusEdge` precedent; roadmap row; user, round 1).
- Step 4's scaling applies on every path, as approved spec E4-05 already says (user, round 1):
  - Item 1 (b) lists each expected value it moves, by crate.
  - A moved value under `crates/rumi-mesh-tet` is recorded old and new in ADR-0048. The user accepts that ADR and applies `tests-changed-approved` to the draft PR before the scaling item runs (ADR-0011, `scripts/check-immutable.sh`).
  - A moved value under `crates/rumi-mesh-surf` is the kill row's clause ("a committed `rumi-mesh-surf` assertion needs a change"). It is escalated, never entered in the ADR.
  - A test that fails beyond a moved count stops the item and escalates (user, round 2).
- Node bar: the sized surface has at most 1.25 × Gmsh's surface nodes per input (user, 2026-11-22, on #2373's reading: the design measured 1.19× at worst; was 1.5× from round 2). The rest over Gmsh is the 0.01 mm chord, which Gmsh's barrel misses, and spade's angle limit, both counted in #2373.
- The spec amendment stays in its own sections (the `Params` header, steps 2, 4, 5 and 6, Out of scope, Test plan), so AH's step-3 bullets rebase cleanly.
- No item changes `rumi-mesh-tet/src`, so plan #2319's `frozen.patch` applies at M2's head (checked at 4381cba).
- The Exit's "this row's base" for the frozen run means M2's head. The plan folder's `run.sh` takes `BASE` as an argument.
- Assumption (item 1 tests it): spade's limit in scaled uv meets the 3D floor on planes and cylinders. It may miss at a sphere pole or on a B-spline.

## Decisions

- Relies on ADR-0005 (`proposed`; this plan does not give its verdict), ADR-0011, ADR-0012 and ADR-0031 (spade owns the CDT's predicates).
- Writes ADR-0048, accepted before the scaling item: step 4's scaling on every path and the rumi-mesh-tet values it moves. It takes the number after AH's ADR-0047 and is renumbered if another ADR lands first. If item 1 (b) finds no moved value, it is dropped by CR.
- Core changes: spec E4-05 amended (item 2, approved by the user on its issue, ADR-0012) and ADR-0048. No `rumi-core` change.

## Milestones

### M1: Sized surface, hex prism; the curved inputs measured ✅ done 2026-11-24 GitHub: `P2351 M1: Sized surface`

Demo: `cargo test -p rumi-mesh-tet --test surface_source hex_prism` is green, item 1's tables are on the plan issue, and ADR-0048 is accepted. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2352 | Spike, in two parts, both read on the plan issue. (a) On all four inputs, with edges bisected to `h`, step 4's scaling and spade's limit (vertices lifted, budget from `max_points_per_face`), and where spade misses, the step-6 circumcentre candidate: per input, the smallest 3D angle and worst radius-edge, the number of under-floor triangles touching a constraint edge, and nodes against 1.5 × Gmsh's surface nodes. These numbers are also the surface table's spade-only column. (b) The default path with step 4's scaling only: `cargo test -p rumi-mesh-surf -p rumi-mesh-tet` on the scratch copy, listing each moved assertion (crate, old, new) and each one that fails beyond a count | scratch patches run by a copy of plan #2319's `run.sh` with `BASE` as an argument, because the Exit orders the run before the spec and production code would encode a guess; considered editing #2319's `run.sh` in place (rejected: a done plan's folder is its record) | `agent_docs/plans/2351-surface-source/` (`run.sh`, `angle.patch`, `angle.cmd`, `scale.patch`, `scale.cmd`) | none (spike: issue comment) | |
| #2371 | Spike: root-cause triplet lens 1's polar faces (#2352: 5.9× the node bar, worst radius-edge 1573.7, `recover` failed). Per face, with spade's limit off and on (the cause), then under two fixes: a projected chart in the pole's tangent plane, and the pole's uv segment collapsed to one point. Each with hex, barrel and cooke1 rerun, and the area factor the node bar needs once the pole is fixed | scratch patches on #2352's `angle.patch` through `run.sh`, because the spec's step 4 and its area depend on which fix holds; considered approving #2353 with the pole exemption and leaving it to M2 (rejected by the user: it leaves a known failing input with no item that fixes it) | `agent_docs/plans/2351-surface-source/` (`pole.deps`, `pole.patch`, `pole.cmd`) | none (spike: issue comment) | #2352 |
| #2373 | Spike: (a) trace the one Steiner point `recover` adds on lens1 under #2371's fix A, with a candidate fix rerun to 0; (b) rumi's sized surface beside Gmsh's at the same size on barrel, cooke1 and hex (piece and interior edge lengths, areas, angles, nodes per face), then equal pieces of ceil(L/h) in step 2 and spade's area set as a target from the distribution, each alone and together at ×1: either a variant near Gmsh's count with radius-edge ≤ 2.5 and `recover` clean, or exactly what forces the extra nodes, counted | scratch patches on #2371's base through `run.sh`, because the user asked for the node count closer to Gmsh's or an exact reason, and for the Steiner point traced, before the spec; considered 3× spade's area (rejected by the user: it hides the cause and leaves interior edges at about 1.7h) | `agent_docs/plans/2351-surface-source/` (`nodes.deps`, `nodes.patch`, `nodes.cmd`) | none (spike: issue comment) | #2371 |
| #2376 | Spike: #2373's chosen design (chart, flip, equal pieces, step-5/6 loop, area ×1.5, spade's limit off) with step 6's 3D-angle rule as the reworked spec states it, at floors 11.54° (radius-edge 2.5), 20° and 30° on all four inputs: nodes against 1.25× Gmsh, worst radius-edge, under-floor counts, skipped circumcentres, barrel's two triangles over 2.5, chord, `recover` | scratch patch on #2373's base through `run.sh`, because the limit-off design was chosen without a measured step-6 rule and 30° puts 521 of barrel's triangles under the floor; considered approving the spec with the floor at 11.5° untested (rejected by the user) | `agent_docs/plans/2351-surface-source/` (`step6.deps`, `step6.patch`, `step6.cmd`) | none (spike: issue comment) | #2373 |
| #2377 | Spike: split an encroached boundary piece (Ruppert's segment split, in 3D) at its arc-length midpoint, shared by both faces of its edge, in place of an off-face or encroaching circumcentre, on #2376's limit-off design at floors 11.54°, 20° and 30°: nodes against 1.25× Gmsh, worst radius-edge, splits, rounds across faces, barrel's two triangles, chord, `recover`, watertightness, termination risk | scratch patch on #2376's base through `run.sh`, because the user chose spade's limit off with boundary pieces split over the measured limit-on design, and no split was ever run; considered spade's limit back on (rejected by the user) | `agent_docs/plans/2351-surface-source/` (`split.deps`, `split.patch`, `split.cmd`) | none (spike: issue comment) | #2376 |
| #2380 | Spike: trace barrel's 4 triangles over the 0.01 mm chord at the 20° floor on #2377's split design (face, nodes, sag under both reads, the step that creates each, bisecting the `flip` and `loop` flags), then fix and rerun the four inputs at 20° until no triangle exceeds 0.01 mm under the read the spec names, with the bar still met | scratch patch on #2377's base through `run.sh`, because the user chose to trace and fix the chord miss before the spec; considered stating the miss as a known limit (rejected by the user) | `agent_docs/plans/2351-surface-source/` (`chord.deps`, `chord.patch`, `chord.cmd`) | none (spike: issue comment) | #2377 |
| #2353 | [SPEC] Amend E4-05: `Params.sizing` (`max_edge`, `min_angle`, the `Length`/`Angle` checks); step 2 bisects to `h`; step 4 on every path, held beside the CDT; step 5 spade's limit, `max_allowed_area` and a vertex budget from `max_points_per_face`, run before and after step 6 when sized, with added vertices lifted and an incomplete refinement `Failed`; a step-6 3D-angle rule if item 1 needs it; what `chord` and `angle` still bound; Out of scope and Test plan updated | forced (ADR-0012; roadmap row: spec before code) | `agent_docs/specs/E4-05-surface-mesher.md` | none (spec) | #2352, #2371, #2373, #2376, #2377, #2380 |
| #2354 | ADR-0048: step 4's scaling on every path and the rumi-mesh-tet values it moves (item 1 (b)'s list, old and new). Stop: the user accepts it and applies `tests-changed-approved` to the draft PR | forced (ADR-0011; `check-immutable.sh` fails a removed assertion until the label is on; ADR-0046 is the shape) | `agent_docs/adr/0048-step-4-scaling-test-changes.md`, `dev_docs/adr/` symlink, `zensical.toml` nav | none (ADR) | #2352 |
| #2355 | `hex_prism.step` fixture from `surf.py`'s `build_hex` | a Gmsh `occ` script like `boss.py`, because the prism has no STEP and fixtures are scripted that way; considered a code-built `Brep` (rejected: `refinement.rs:271` is a `SurfaceMesh` and the tests read STEP). Runs `rumi-step/tests/analytic.rs`, which globs it | `fixtures/step/hex_prism.py`, `.step`, `.oracle.json`, `.mass.json`, `fixtures/README.md` (the `pole_row` precedent, f372e02: five files) | `rumi-step --test analytic` green with it | |
| #1178 reuse | Step 4 uv scaling on every path, with #1127 and #1187, and the values ADR-0048 lists re-stated | one `to_cdt`/`to_uv` scale beside `Cdt` (`refine.rs:16`), per face from a 3×3 grid of `\|S_u\|` and `\|S_v\|` over the outer ring's box (#1187 folds that box over the ring), because `refine.rs` reads CDT positions as uv in four places; considered converting at each call site (rejected: four places to keep in step). Over two files: the re-stated values. Stop: a test fails beyond a moved count (user) | `crates/rumi-mesh-surf/src/face.rs`, `crates/rumi-mesh-surf/src/refine.rs`, the test files ADR-0048 lists (`crates/rumi-mesh-tet/tests/refinement.rs` at least) | `refine.rs::scaled_cdt_on_a_stretched_cylinder` | #2353, #2354 |
| #2400 | `rumi_core::units::Angle` (rad), as `CONVENTIONS.md` lists, for `Sizing.min_angle` (CR #2399) | one more `quantity!` line, because every unit is made that way; considered `AngTol` (rejected by the user: a setting in a tolerance type, and a spec change) | `crates/rumi-core/src/lib.rs` (Core, CR #2399) | `units::tests::angle_is_stored_in_rad` | #2353 |
| #2356 | `Params.sizing` and equal edge pieces at most `h`, with #1177: the least `n >= ceil(L / h)` equal arc-length pieces that also meet `chord` and `angle` (spec as amended) | the count chosen once per edge in `EdgeCache`, with `h` held there, because both faces share the pieces and equal pieces replace the bisection #2373 measured; considered bisecting to `h` (rejected: #2373, power-of-two pieces cost nodes) | `crates/rumi-mesh-surf/src/lib.rs`, `crates/rumi-mesh-surf/src/edges.rs` (+ README), `refine.rs` and `face.rs` test `Params` literals (`sizing: None`, CR #2399) | `edges.rs::every_piece_is_at_most_h` | #2353, #2400 |
| #2357 | O1, O2 acceptance tests, skipped (O2's debug time recorded on the issue) | forced (`workflow.md`, TDD); after the sizing item because an ignored test still compiles. Meshes inline with a sized `Params`, leaving `surface::read` alone | `crates/rumi-mesh-tet/tests/surface_source.rs` | both, `#[ignore = "#<i>: ..."]` | #2355, #2356 |
| #2358 | spade's maximum area when sized with its angle limit off, added vertices lifted to nodes, and the step-5/6 loop until spade adds nothing | a separate `size` fn with `AngleLimit::from_rad(0.0)` and `max_allowed_area` 1.5 × (√3/4) h², called before and after step 6, lifting indices from `node_of.len()` through `EdgeCache::add_node`, with `kept` unchanged, because the default path then stays identical by construction (#2373, #2376: the limit off, area ×1.5); considered spade's limit on (rejected by the user, #2377) | `crates/rumi-mesh-surf/src/refine.rs`, `crates/rumi-mesh-surf/src/face.rs` (+ README) | `refine.rs::spade_vertices_lie_on_the_face` | #1178, #2356 |
| #2385 | Projected chart for a face with one pole: an orthographic chart in the tangent plane along the mean outward normal of the boundary vertices' normals, the seam no constraint, the pole one interior vertex, lift by `closest_point` then Newton; the 45° bound and two poles `NotImplemented` | a `chart.rs` module that `face.rs` picks for a face with one pole, because one uv scale fails at a pole (#2371); considered collapsing the pole's uv segment (rejected: #2371 chose the chart) | `crates/rumi-mesh-surf/src/chart.rs` (new), `face.rs`, `refine.rs`, `lib.rs` (+ README) | `chart.rs::sphere_cap_pole_is_one_interior_node` | #1178, #2358 |
| #2360 | Step-6 3D-angle rule: a triangle under `min_angle` in 3D is bad, and its 3D circumcentre is inserted through `Surface::invert` seeded from the uv centroid, or the chart's lift | in the existing loop, because the circumcentre is what removes a small angle (Ruppert) and #2376 measured it; considered the centroid (rejected: skinny children) | `crates/rumi-mesh-surf/src/refine.rs`, `chart.rs` (its `Plane` impl) (+ README) | `refine.rs::bad_by_angle_inserts_the_circumcentre` | #2358, #2385 |
| #2386 | Step 6 splits an encroached boundary piece at its arc-length midpoint, shared by both faces, with `MESH_MIN_PIECE` and `SPLIT_ROUND_CAP` (cap `Failed`) | asks collected per round and applied together through `EdgeCache`, both faces retriangulated, because #2377 measured it meeting the bar at 20° with 0 Steiner points; considered spade's limit on (rejected by the user) | `crates/rumi-mesh-surf/src/refine.rs`, `edges.rs`, `lib.rs` (+ README), `crates/rumi-core/src/tolerance.rs` (`MESH_MIN_PIECE`, Core, named by the approved spec) | `refine.rs::encroached_piece_splits_in_both_faces` | #2360 |
| #2387 | Chord-gated intrinsic flip pass after step 6: an edge whose opposite 3D angles sum over 180° in a convex quad is flipped only when both new triangles are within `chord` by `closest_point`; 200 passes `Failed` | a pass over interior edges after the loop, because #2371 needed it on lens1 and #2380 traced barrel's chord misses to ungated flips; considered dropping the pass (rejected: lens1 and cooke1 use it) | `crates/rumi-mesh-surf/src/refine.rs`, `face.rs` and `chart.rs` (one `flip_pass` call each, CR #2410) (+ README) | `refine.rs::flip_past_the_chord_is_refused` | #2386 |
| #2359 | Unskip O1 | forced (`workflow.md`, TDD) | `surface_source.rs` | O1 | #2352 to #2358, #2360, #2371, #2373, #2376, #2377, #2380, #2385, #2386, #2387 |
| #2422 | Review M1 r1 (CR #2414, CR #2419, finding 7): `UvScale` holds the face's periods; the plane is passed `&mut`; an asking face returns at once | in place, because the periods are per face and the default path paid 3.8x for re-reading them; considered a cache in `surface_periods` (rumi-brep, outside) | `refine.rs`, `face.rs`, `chart.rs` | `refine.rs::uv_scale_reads_periods_once`, `face.rs::an_asking_face_returns_no_triangles` | #2359 |
| #2423 | Review M1 r1 (CR #2415, CR #2416): M1's test tolerances from `rumi-core::tolerance`; a closed-form circumcentre test | forced (CLAUDE.md, tolerances in one place) | `refine.rs`, `edges.rs`, `chart.rs` (tests) | `refine.rs::circumcentre_of_a_closed_form_triangle` | #2422 |
| #2424 | Review M1 r1 (CR #2417, CR #2418): `surface_source.rs`'s 2.5 comments and O2's ignore reason | forced (ADR-0011, a true ignore reason) | `surface_source.rs` | the gate | #2359 |
| #2433 | Review M1 r2 (CR #2430, findings 3, 5, 6): `MESH_CHORD` in `a_delaunay_edge_is_not_flipped`; an asking chart face returns no triangles; an obtuse closed-form circumcentre; two comments | forced (CLAUDE.md, tolerances in one place; the review's pulled-in hardening) | `refine.rs`, `chart.rs` (tests, one comment), `surface_source.rs` (one comment) | `chart.rs::an_asking_chart_face_returns_no_triangles` | #2423, #2424 |

### M2: Curved inputs ✅ done 2026-11-24 GitHub: `P2351 M2: Curved inputs`

Demo: `cargo test --release -p rumi-mesh-tet --test surface_source` is green on all four inputs. Proves: O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2439 | Spike: dev-profile opt-levels against O2's 38 min debug time and the gate's (CR #2438): today's three crates at 2; plus every dependency; plus the measured hot crates; the whole workspace, `debug-assertions` and `overflow-checks` on in each; O2, the fixtures suite, full `check.sh`, cold build, all green | scratch patches on a `git archive` copy, because the user chose an optimised profile, measured first; considered running O2 in release only (rejected by the user) | `agent_docs/plans/2351-surface-source/` (`profile.cmd`, the variants) | none (spike: issue comment) | #2359 |
| #2440 | The dev profile the user picks from #2439's reading, in the root `Cargo.toml`, with its measured reason | forced (CR #2438, the user) | `Cargo.toml` (the profile section, Core, CR #2438) | `scripts/check.sh` green | #2439 |
| #2361 | Unskip O2 | forced (`workflow.md`, TDD) | `surface_source.rs` | O2 | #2359, #2440 |

### M3: Frozen record GitHub: `P2351 M3: Frozen record`

Demo: `agent_docs/plans/2351-surface-source/run.sh <M2 head> frozen hex barrel lens1 cooke1` prints four `meets go` lines, and doc 14 gains the surface table. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2362 | Frozen run on rumi's sized surfaces, with the table appended to doc 14 | `frozen.deps` naming `../2319-frozen-boundary-spike/frozen.patch`, plus `ss_probe.rs`, a copy of `fb_probe.rs` with only the surface source replaced (`rumi_mesh_surf::mesh` sized) and Gmsh's solid counts (280, 8672, 1963, 1332) hard-coded from doc 14, because the archive carries this plan's code; considered dumping rumi's surface to MSH for `fb_probe.rs` (rejected: no MSH writer exists, and `read_msh` returns a volume mesh). `frozen.cmd` drops #2319's `--test refinement` pre-run, whose counts move | `agent_docs/plans/2351-surface-source/` (`frozen.cmd`, `frozen.deps`, `ss_probe.rs`), `agent_docs/knowledge/14-refinement-planar-walls-study.md` | O3 (record) | #2361 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| spade's limit misses the floor at sphere poles or on B-splines | a step-6 rule is needed | item 1 (a) reads it before the spec |
| `keep_constraint_edges` leaves skinny triangles next to boundary segments, and spade reports complete | O1 or O2 fails | edges bisected to `h`; item 1 counts these triangles; the course check's switch signal |
| spade panics on a failed circumcentre insert, or does not terminate above 30° | crash or hang | floor at or under 30°; vertex budget from `max_points_per_face`; item 1 exercises all four inputs |
| scaling moves a rumi-mesh-surf assertion | kill row fires | item 1 (b) reports by crate before any code |
| AH amends E4-05 meanwhile | rebase conflict | own sections only |

## Change log

- 2026-11-22 draft (interactive on Isaacs-MacBook-Pro; the row is already pinned here, so no pin commit).
- 2026-11-22 round 1 (user): absorb #1127, #1187 and #1177 too; step 4 scaling on every path (ADR and label); the angle floor a caller argument; a node-count bar.
- 2026-11-22 round 2 (user): node bar 1.5 × Gmsh's surface nodes; scaling in M1 with ADR-0048; a test broken beyond a count stops and asks.
- 2026-11-22 critique (Fable): applied the scale beside `Cdt` in `refine.rs`; ADR-0048 accepted and labelled before the scaling item; acceptance tests after the sizing item; a separate `size` fn; moved rumi-mesh-surf values escalated as the kill clause; `BASE` as an argument; Gmsh's solid counts hard-coded in the probe; the spec covers `chord`/`angle`, the vertex budget and the interleave; course check moved to M1 with a count signal, and item 1 tries the step-6 candidate; the fixture's five files from `build_hex`; oracle kinds `user` + `fixture`. Rejected: centroid insertion for the step-6 rule (it leaves skinny children).
- 2026-11-22 approved (user); published: plan issue #2351, items #2352 to #2362, #1178 reused.
- 2026-11-22 (user): #2353's first draft (256fcfa) not approved: lens1's polar faces (5.9× the node bar, #2352) had no item that root-causes them, and the 3× area and pole exemption only worked around them. Added #2371 (pole spike, M1) ahead of #2353; #2353 is reworked from its reading.
- 2026-11-22 (user, on #2371's reading): trace lens1's one Steiner point under the pole chart before the spec; spade's area at 3× not accepted: bring the node count closer to Gmsh's, or explain exactly why more nodes are needed. Added #2373 (M1) ahead of #2353.
- 2026-11-22 (user, on #2373's reading): node bar 1.25 × Gmsh's surface nodes (was 1.5×); spade's angle limit measured off on the chosen design (equal pieces, step-5/6 loop, flip pass, area ×1.5) before the spec decides it.
- 2026-11-23 (user, on the limit-off reading, #2351 comment 7092409316): spade's angle limit off; step 6's 3D-angle rule repairs the triangles under the floor (barrel's 2 over 2.5 with the limit off sit next to boundary pieces: a CR if step 6 cannot reach them). #2353 is reworked on #2371's chart, #2373's flip pass, equal pieces, the step-5/6 loop and spade's area at a fixed ×1.5.
- 2026-11-23 (user): the limit-off design has no measured step-6 rule (the orchestrator's question had called the under-floor triangles a few; barrel has 521 under 30°): added #2376 (M1) ahead of #2353; the spec rework is committed as a draft and finished from its reading.
- 2026-11-23 (user, on #2376's reading: the step-6 rule leaves barrel over 2.5 at every floor, all at boundary pieces): spade's limit stays off and encroached boundary pieces are split, shared by both faces; added #2377 (M1) ahead of #2353; the Non-goal on edge grading narrowed to a size field. M1 is now 13 items against 9 planned (the kill row's clause is 4 times).
- 2026-11-23 (user, on #2377's reading: 11.54° and 20° meet the bar with 0 Steiner points, 30° does not): the floor is 20° (O1 and O2 `min_angle: 20°`); barrel's 4 triangles over the 0.01 mm chord are traced and fixed first, added #2380 (M1) ahead of #2353. M1 is now 14 items against 9 planned.
- 2026-11-23 (user, #2353): the amendment approved (5c8a9b6) and ADR-0048 accepted (`tests-changed-approved` on #2363). M1's code items reshaped to it: #2356 equal pieces, #2358 spade's area with the limit off and the step-5/6 loop, #2360 (the step-6 rule) moved from M2 to M1, and #2385 (chart), #2386 (boundary split) and #2387 (chord-gated flip) added; M2 keeps O2's unskip. M1 is now 17 items against 9 planned.
- 2026-11-23 CR #2399 (user): accepted, option 1: `Angle` is added to `rumi-core::units` by #2400, which #2356 runs after. CR #2397 (orchestrator): the README's step-4 sentence folds into #2356. M1 is now 18 items against 9 planned.
- 2026-11-23 orchestrator: #2385's Files add `refine.rs`. Its first pass ran a second step-5/6 loop in `chart.rs`, which #2360, #2386 and #2387 (Files `refine.rs`) would not reach, so the lens caps would miss the step-6 rule, the split and the flip. `refine`'s loop now takes the plane (scaled uv or the chart) and its lift. Item count unchanged.
- 2026-11-23 orchestrator: #2360's Files add `chart.rs` (its `Plane` impl only), because placing a 3D circumcentre on a chart face is the chart's projection and lift, behind `Plane` since #2385. Item count unchanged.
- 2026-11-23 (user, on #2386): ADR-0049 accepted (case (1b) of #2360's `bad_by_angle_inserts_the_circumcentre` asserts the split, not the insert); the encroachment sphere test stays f64, a refinement choice, not a topological decision (ADR-0007). Item count unchanged.
- 2026-11-24 CR #2410 (orchestrator): accepted. #2387's Files add `face.rs` and `chart.rs`, one `refine::flip_pass` call each, because spade 2.15.1 has no public edge flip and both callers re-read the triangles with `refine::kept`, so a flip inside `refine::run` never reaches the mesh. Item count unchanged.
- 2026-11-24 CR #2411 (user): accepted. Spec E4-05's flip pass adds the new-diagonal guard, the pass on CDT triangles with pole slivers excluded, and sized only (from #2387).
- 2026-11-24 review M1 round 1: 6 blocking (CR #2414 to CR #2419, accepted by the orchestrator) and 3 backlog: finding 7 pulled into M1, #2420 and #2421 plain issues. Fixed by #2422, #2423 and #2424. M1 is now 21 items against 9 planned.
- 2026-11-24 review M1 round 2: the six round-1 CRs resolved; 1 blocking (CR #2430, accepted by the orchestrator) and 5 backlog: findings 3, 5 and 6 pulled into M1 with CR #2430 as #2433, #2431 and #2432 plain issues. M1 is now 22 items against 9 planned.
- 2026-11-24 review M1 round 3 (code-reviewer): 0 blocking, nothing pulled in (CR #2430 resolved); M1 ticked. Backlog from M1's reviews: #2420, #2421, #2431, #2432.
- 2026-11-24 course check M1 planned (user): continue. M1 accepted as built (demo on #2363). The course reviewer: the switch signal's first leg fired mid-M1 on barrel (#2376) and was answered by the boundary split (#2377, #2386); #2361 is the direct read on the curved inputs, and a failure there at a boundary triangle or a Steiner point goes to the user before items are added.
- 2026-11-24 CR #2438 (user): O2 passes unskipped but takes 2283 s (38 min) in debug against 220 to 324 s in release; the user chose an optimised dev profile, measured first: added #2439 (spike) and #2440 (the profile, Core) ahead of #2361. M2 is now 3 items against 1 planned.
- 2026-11-24 #2439 (user): profile (d), `[profile.dev] opt-level = 2` for the whole workspace (O2 1950 → 310 s, fixtures 1718 → 805 s; table on #2351); #2440 applies it.
- 2026-11-24 review M2 round 1 (code-reviewer): 0 blocking, 2 backlog: finding 1 a plain issue (#2443); finding 2, #2439's full-`check.sh` leg was measured only for (d), by #2440 (19 min, green), since `check-immutable` needs a merge base the archive copies lack. M2 ticked.
- 2026-11-24 M2 demo (user): go. M2 accepted (demo on #2363).
