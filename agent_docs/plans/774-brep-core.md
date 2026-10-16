# Plan [#774]: B-rep core

Status: done 2026-10-16
Branch: `plan/774-brep-core` PR: [#786](https://github.com/ELEOptics/rumi/pull/786) Depends on: plan [#729] Roadmap: `agent_docs/roadmap.md`, row O

## Problem

v2 brings the kernel in-house. Plan [#729] put NURBS curves and surfaces in `rumi-nurbs`; nothing in rumi yet holds a
B-rep (vertices, edges, trims, loops, faces, shells) that the STEP reader, the surface mesher and healing can share.
ADR-0003 chose to port the ON_Brep data model, and it stays `proposed` until a walking skeleton tests that premise.
Row O writes the port spec (E1-06) for the user's approval, builds the entities in `rumi-brep` (E3-02, E3-03), decides
the tolerance model (E3-04) and lands the debug-build checker hook F left for the first mutating consumer (E2-05). It
first takes what plan [#729] left in `rumi-nurbs`, so that lands before the spec escalation blocks the plan.

## Ground truth (2026-10-15)

- No `crates/rumi-brep`. `README.md:43` already lists it in the layer diagram ("ON_Brep port: topology, trims,
  pcurves, tolerances, queries"), above `rumi-nurbs`, below `rumi-mesh`. `03-kernel-strategy.md` scopes `rumi-brep` v1:
  vertices, edges, trims, loops, faces, shells, solids; 2D/3D curves; surfaces via `rumi-nurbs` plus analytic ones;
  local tolerances; queries; minimal healing. Out: booleans, fillets, offsets, surface-surface intersection.
- `rumi-nurbs` (`crates/rumi-nurbs/src/lib.rs:146-171`): `Curve2D`, `Curve3D` and `Surface` store `Vec<Param>`,
  `Vec<Point2|Point3>`, `Option<Vec<Ratio>>`, and every `evaluate`/`derivatives`/`partials` copies them into fresh
  `Vec<f64>` nets (`:232-241`, `:314-323`, `:403-422`) and finds the span twice: `basis::derivatives` finds its own
  (`basis.rs:97`) and is called from `curve.rs:24` and `surface.rs:31-32` ([#755], [#769]). `Curve2D` and `Curve3D`
  repeat `new`, `degree`, `domain`, `is_rational`, `derivative_rows` ([#756]). Spec E1-05's budget
  (`agent_docs/specs/E1-05-nurbs-move.md:137-138`): O(p²) per curve point, O(pq + p² + q²) per surface point, "no
  allocation beyond small `Vec`s (basis columns)". `basis.rs`'s own tests call `basis::derivatives` at `:363`, `:418`,
  `:616`, `:667` (plain `let` lines, not assertions).
- `basis::derivative` (`basis.rs:252-262`, `expect(dead_code)`, no caller) returns zeros at `u == U[m]` for the last
  basis function while `basis::value` returns 1 there since [#757] ([#759]).
- Stale text: truck's `uuder`/`vvder` "wrong on rational surfaces of degree 3" at `crates/rumi-core/src/tolerance.rs:114`,
  `E1-05-nurbs-move.md:124,177`, `crates/rumi-nurbs/tests/oracle.rs:28`, while `11-quirks.md` ([#766]) and the roadmap
  say degree 3 rational or not ([#772]); E1-05's New tests (`:173`) omits [#771]'s test ([#773]);
  `11-quirks.md:112` says `rumi-mcp` takes `rmcp` client features as dev-dependencies, but `crates/rumi-mcp/Cargo.toml`
  still has no `[dev-dependencies]` ([#604]).
- `rumi-validate` (`crates/rumi-validate/src/lib.rs`): `trait Validate { fn validate(&self) -> Report }`, implemented
  for `VolumeMesh` only. `Check` is `#[non_exhaustive]`; `Check::ALL` is the six mesh checks, and
  `rumi-mesh-gmsh/tests/{validated_meshes,triplet,cooke}.rs` assert every `Check::ALL` check ran on a mesh report:
  a B-rep check added to `Check::ALL` breaks those assertions (an ADR-0011 change; ADR-0021 pins the mesh list).
  `Site` is not `#[non_exhaustive]`; no crate outside `rumi-validate` matches on it, and phos-core and phos name no
  `rumi-validate` dependency (grep of their `Cargo.toml`s, 2026-10-15).
- `rumi-validate/Cargo.toml` depends on `rumi-core`, `rumi-mesh`, `rumi-predicates`. `README.md` Rules (Core):
  "`rumi-validate` may depend on any data crate; no data crate depends on `rumi-validate` except in
  `dev-dependencies`". CLAUDE.md Invariants: "Debug builds run the `rumi-validate` checkers after every mutating
  operation". For a data crate that mutates (`rumi-brep`) the two rules collide: `rumi-brep` cannot call
  `rumi-validate` without a dependency cycle or a rule change. F (plan [#252]) left this hook to the first mutating
  consumer. This is a decision with real alternatives, and it may change a Core rule: the user's.
- `CONVENTIONS.md:39-43` (Core) already settles the tolerance kind: "B-rep entities carry a local `DistTol`
  (Jackson-style). Defaults live in `rumi-core::tolerance`"; `ParamTol` is the parameter-space kind. `tolerance.rs`
  has `DistTol`, `TempTol`, `ParamTol`, `RelTol` and only round-off `ParamTol`s (`KNOT_ROUND_OFF`, `BASIS_ZERO`); no
  B-rep constant.
- openNURBS (MIT) is readable source (ADR-0002; `06-licenses.md:9` "Read, port"; ADR-0013: a ported file keeps its
  notice); truck and foxtrot are reading references (ADR-0003); OCCT source never. `ELEOptics/ro-nurbs` wraps
  openNURBS (a possible `reference` oracle; a new dependency, the user's).
- No STEP reaches `rumi-brep` before row "STEP reader and OCCT oracle", so the fixtures are built in code.
- A new crate and a new path dependency change `Cargo.toml` `members` and `Cargo.lock`: `check.sh --fast` runs the full
  gate, and both are `merge.sh` security triggers, so the user merges this plan's PR.
- New ADRs get a `dev_docs/adr/` symlink and a `zensical.toml` nav line (plan [#472]'s [#475]); the site build checks them.
- Tests: `cargo test -p <crate>`; per item `scripts/check.sh --fast`.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).
O2 and O3's B-rep checker oracles are proposed here and approved by the user with the E1-06 spec (roadmap R5, Oracle column).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `rumi-nurbs` evaluates within spec E1-05's budget: no per-call copy of the net | given a curve and a surface built twice, with 8 and with 1024 control points per direction (same degree); when each is evaluated (point, and derivatives to order 2) under a counting global allocator; then the allocations and bytes per call are the same for both sizes, and `crates/rumi-nurbs/tests/oracle.rs` (plan [#729]'s acceptance tests) stays green | `spec` E1-05 Complexity and performance budget; `metamorphic` allocation independent of the net size | `crates/rumi-nurbs/tests/budget.rs::curve_evaluation_allocates_independent_of_n`, `::surface_evaluation_allocates_independent_of_net` |
| O2 | A box and a seamed cylinder exist as `rumi-brep` entities and pass the topology and loop-closure checks; broken ones fail them | given a unit box (8 vertices, 12 edges, 6 planar faces as degree-1 `rumi-nurbs` surfaces, 6 outer loops, 24 trims, 1 shell) and a cylinder (one rational `rumi-nurbs` cylindrical face with a seam edge used twice in its loop, two planar caps: V 2, E 3, F 3, L 3) built through `rumi-brep`'s API; when `rumi-validate` runs; then the Euler–Poincaré check passes on both (V − E + F − (L − F) = 2(S − G): 8 − 12 + 6 − 0 = 2, 2 − 3 + 3 − 0 = 2) and every loop closes in 3D and in its surface's parameter space within its tolerances; the box with one face (and its loop and trims) removed fails Euler–Poincaré, and a box with one trim's pcurve end moved fails loop closure, each naming its check | proposed: `property` the Euler–Poincaré formula for manifold solids (Mäntylä, *An Introduction to Solid Modeling*, 1988, ch. 2) and loop closure within the entity tolerances (openNURBS `ON_Brep` loop and trim invariants as the spec cites them), on programmatic fixtures | `crates/rumi-validate/tests/brep.rs::box_and_cylinder_pass_topology_and_closure`, `::box_missing_a_face_fails_topology`, `::open_loop_fails_closure` |
| O3 | The box and the cylinder pass the sense and tolerance checks, and each broken fixture fails the check it breaks | given O2's box and cylinder; when `rumi-validate` runs; then every edge is used by two trims of opposite sense (the seam twice in one loop), every vertex is within the tolerance of every edge ending at it, and every trim's pcurve mapped through its surface lies within its edge's tolerance of the edge curve at the spec's sample parameters, through the spec's trim-to-edge parameter map; a flipped trim sense and a vertex moved outside its edge's tolerance each fail naming that check | proposed: `property` opposite senses on shared edges, vertex-on-edge and pcurve-on-edge within the entity tolerance (openNURBS `ON_Brep` invariants as the spec cites them), on programmatic fixtures | `crates/rumi-validate/tests/brep.rs::box_and_cylinder_pass_senses_and_tolerances`, `::flipped_trim_sense_fails`, `::vertex_outside_tolerance_fails` |
| O4 | Debug builds run the `rumi-validate` checkers after every mutating `rumi-brep` operation | given a debug build and the mechanism ADR-0026 picks; when a mutating operation leaves a B-rep that fails a check (a vertex moved 10 x `BREP_DEFAULT` off its edges, [#817]); then the operation fails or panics naming the check, and the same operation on a valid B-rep does not | `spec` CLAUDE.md Invariants (debug builds run the checkers after every mutating operation), ADR-0026 | `crates/rumi-validate/tests/brep_hook.rs::debug_build_checks_after_mutation` (`#[cfg(debug_assertions)]`; its name kept whatever mechanism ADR-0026 picks) |

ADR-0003's verdict is given at M1's demo, by the user (its premise and kill criterion O / R5: the box and the cylinder
are representable in the E1-06 entity set as ported, a `rumi-nurbs` surface carries a pcurve over its knot range, and
Euler–Poincaré and loop closure pass on both). The E1-06 spec's approval is the gate before the `rumi-brep` code
(ADR-0012), not an outcome.

## Non-goals

- Analytic surfaces (plane, cylinder, cone, sphere, torus as their own types; `03-kernel-strategy.md`): planes as
  degree-1 and cylinders as rational `rumi-nurbs` surfaces cover the fixtures; next plan that needs them (the STEP reader).
- A loop-orientation checker (outer loop counter-clockwise in parameter space): the spec states the rule and the
  fixtures follow it, but a curved loop's winding is a sampled area sum, not one `rumi-predicates` decision; row
  "Surface mesher", which meshes in parameter space and needs it.
- Queries (bbox, closest point, normals, mass properties; E3-05): row "STEP reader and OCCT oracle".
- STEP import, the OCCT oracle (E3-06–E3-08, E3-11), healing (E3-10): later rows.
- Booleans, fillets, offsets, surface-surface intersection: out of scope (ADR-0003).
- Any consumer switching to `rumi-brep`: the Gmsh path stays v1's (row O).
- openNURBS through `ELEOptics/ro-nurbs` as an oracle: offered in the spec escalation only if the user wants the dependency.
- `basis::derivative` orders 1..n at `U[m]` beyond what [#759]'s left limit gives: the left limit is the fix.
- [#740] (E8-01's kind table): no item edits E8-01 or `tools.rs`.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#755] | absorb | M1, in [#756]'s item: curves store their `f64` net once and pass the span |
| [#756] | absorb | M1, reuse: one private `Raw<const D>` behind `Curve2D` and `Curve3D` |
| [#769] | absorb | M1, reuse: surfaces store their net once |
| [#759] | absorb | M1, reuse: left limit at the last knot |
| [#772] | absorb | M1, reuse: the four stale clauses, with [#773] and [#604] |
| [#773] | absorb | M1, in [#772]'s item |
| [#604] | absorb | M1, in [#772]'s item: the plan's first appended `11-quirks.md` line |
| [#740] | related | E8-01's kind table; no item edits E8-01 |
| [#94] | related | `VolumeMesh` regions; no item touches `rumi-mesh` |
| [#652] | related | `CLAUDE.md` over 80 lines; edited only if the user picks an ADR-0026 option that rewords the invariant |

No other open issue names B-rep, `rumi-brep`, ON_Brep, E1-06 or E3-02–E3-04 (scan of all open issues, 2026-10-15).

## Constraints and assumptions

- Assumption: the spec's entity set is ON_Brep's (vertex, edge, trim, loop, face, plus shell and solid as
  `03-kernel-strategy.md` scopes), stored in arenas with typed ids, every surface a `rumi-nurbs::Surface`, every edge
  curve a `Curve3D`, every pcurve a `Curve2D` over its surface's knot range. A spec that names a different set or
  layout revises M1's and M2's items by a CR the orchestrator decides (scope inside the approved spec).
- Port of the model, not of code, by default: the spec says which (a file ported from openNURBS keeps its MIT notice,
  ADR-0013), and the crate item follows it.
- B-rep checks never enter `Check::ALL` (Ground truth: three test files pin it): the spec names their enum or
  constant and how `Site` names a B-rep entity. The topology item declares every B-rep `Check` variant the spec names,
  so later tests compile before their checks run.
- Construction: the spec says which operations mutate and which checks hold after each (a half-built box fails
  Euler–Poincaré, so the checks run at a point the spec names, e.g. a builder's `build()`, and after each later
  mutating operation). In this plan the only mutating operations are construction and the fixtures' deliberate breaks.
- Fixtures are test code: `crates/rumi-validate/tests/fixtures/mod.rs`, built through `rumi-brep`'s public builder (the
  cylinder's surface as `rumi-nurbs`'s `cylinder_is_exact` builds it). If the spec needs them inside `rumi-brep`, the
  fixtures item moves them to `crates/rumi-brep/src/fixtures.rs` by an orchestrator CR.
- Public signatures take `rumi-core` and `rumi-nurbs` types (ADR-0009); `rumi-brep`'s errors convert to
  `rumi_core::Error::Failed { what: "brep", .. }`: no new core variant.
- `rumi-nurbs`'s public API stays as plan [#729] left it (the [#755]/[#769] change is private), so phos-core's
  coming switch is not affected (roadmap, Facts: API churn).
- No new dependency: fixtures are built in code, the counting allocator from `std`.
- Clean room: openNURBS headers and docs (MIT), truck and foxtrot (Apache-2.0), Mäntylä, Jackson 1995; never OCCT source.

## Decisions

- Relies on ADR-0002 (clean room), ADR-0003 (port ON_Brep; `proposed`, verdict at M1's demo by the user), ADR-0007
  (no check here makes an orientation decision: senses are stored flags, closure and tolerance are distances against
  entity tolerances), ADR-0009, ADR-0011, ADR-0012, ADR-0013, ADR-0021.
- Writes (as one work item, drafted `proposed`; accepted on the user's `decision:` in the spec escalation, so no later verdict):
  - ADR-0026: how the debug-build checker hook reaches `rumi-validate` from a data crate (options: a checker trait
    `rumi-brep` defines and `rumi-validate` implements, passed or installed by the caller; the B-rep checks living in
    `rumi-brep` with `rumi-validate` wrapping them; inverting the dependency for `rumi-brep`, a README Rules change).
  - ADR-0027 (E3-04): within `CONVENTIONS.md`'s local `DistTol` per entity, the options left: defaults and floors in
    `rumi-core::tolerance`, propagation (an edge's tolerance at least its vertices'? a trim's 2D `ParamTol`, as ON_Brep's
    trim tolerances), and whether construction tightens, widens or rejects.
- Core changes, approved with the plan (shapes approved with the spec and ADRs):
  - `agent_docs/specs/E1-05-nurbs-move.md` (approved spec): [#772]'s two clauses and [#773]'s bullet.
  - `crates/rumi-core/src/tolerance.rs`: [#772]'s clause; ADR-0027's constants (unit, kind, justification each).
  - `Cargo.toml` `members` (`crates/rumi-brep`) and `Cargo.lock`. No `[workspace.dependencies]` change.
  - `agent_docs/adr/0026-brep-debug-checks.md`, `agent_docs/adr/0027-brep-tolerances.md` (new); ADR-0003's verdict
    rewrite at M1's go.
  - `agent_docs/specs/E1-06-onbrep-port.md`: new; Core once approved.
  - Conditional on the user's ADR-0026 answer: `README.md` Rules (the `rumi-validate` dependency line) and
    `CLAUDE.md` Invariants (the debug-build line), in the hook item. Not changed unless the option needs it.
- The PR touches `Cargo.toml` and `Cargo.lock` (and maybe `CLAUDE.md`), `merge.sh` security triggers: the user merges it.
- Headless decisions under "Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan"
  (director) are logged in the Change log. M1's go is the user's (ADR-0003's verdict; the kill criterion's options are the user's).

## Milestones

### M1: `rumi-nurbs` leftovers, the port spec, and a box and a cylinder as B-reps ✅ done 2026-10-16 GitHub: `P774 M1: NURBS budget and B-rep skeleton`

Demo: `cargo test -p rumi-nurbs` green with `tests/budget.rs`; the approved E1-06 spec, ADR-0026 and ADR-0027 on their
escalation; `cargo test -p rumi-validate --test brep` green: box and cylinder pass Euler–Poincaré and loop closure, the
box missing a face and the open loop fail. ADR-0003 verdict (the user). Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#756] reuse | Curves: one private `Raw<const D>` (degree, `f64` knots, `[f64; D]` points, optional `f64` weights) built once in `new`; `Curve2D`/`Curve3D` wrap it and convert points at the boundary; `basis::derivatives` takes the span its caller found, threaded through `curve.rs`, `surface.rs` and `basis.rs`'s own tests (absorbs [#755]). Writes O1's two tests, the surface one `#[ignore = "#769: ..."]`; the counting allocator's thread-local counter uses `const { Cell::new(0) }` init (lazy TLS init allocates inside the allocator) | [#756]'s sketch because it removes one of two 75-line copies and gives the stored net [#755] needs in one change, as the issues ask; considered a public `Curve<const D>` with type aliases (fewer wrappers, but changes the public API phos-core's switch reads; Constraints) | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/src/curve.rs`, `crates/rumi-nurbs/src/basis.rs`, `crates/rumi-nurbs/src/surface.rs` (span call only), `crates/rumi-nurbs/tests/budget.rs` | `curve_evaluation_allocates_independent_of_n` (oracle: `spec` E1-05 budget; `metamorphic` n = 8 vs 1024); `cargo test -p rumi-nurbs` otherwise unchanged |  |
| [#769] reuse | Surfaces store their `f64` knots, net and weights once in `new`; `surface::partials` reads them; unskip O1's surface test | as [#756], because the same copy is the same fix; considered indexing only the (p+1)(q+1) points of the span from the typed net (still converts per call) | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/src/surface.rs`, `crates/rumi-nurbs/tests/budget.rs` | `surface_evaluation_allocates_independent_of_net` unskipped | [#756] |
| [#759] reuse | `basis::derivative` at `u == U[m]` returns the left limit for the last basis function (its derivatives on the last non-empty span), so order 0 equals `value` | the left limit because A2.3 (`basis::derivatives`) already evaluates the last span at `U[m]` and the curve is clamped there; considered deleting the dead `derivative` (its moved tests are immutable, ADR-0011) and zeros documented as A2.5's convention (keeps `value` and `derivative` inconsistent) | `crates/rumi-nurbs/src/basis.rs` | `derivative_at_last_knot_is_the_left_limit` (oracle: `closed-form` Bernstein derivatives at u = 1, Piegl and Tiller eq. 1.9 and §2.3, on a single-span clamped knot vector) | [#769] |
| [#772] reuse | The four stale truck clauses become "wrong at degree 3 in the differentiated direction, rational or not (`11-quirks.md`, [#766])"; E1-05's New tests gains [#771]'s `fd_second_partial_matches_on_a_narrow_rational_span` ([#773]); one appended `11-quirks.md` line corrects `:112` (`rumi-mcp` has no `[dev-dependencies]`, [#604]) | forced (the clauses contradict `11-quirks.md` and the roadmap; the spec is Core, listed in Decisions; `11-quirks.md` is append-only) | `crates/rumi-core/src/tolerance.rs` (comment), `agent_docs/specs/E1-05-nurbs-move.md`, `crates/rumi-nurbs/tests/oracle.rs` (comment), `agent_docs/knowledge/11-quirks.md` | none (comments and docs) |  |
| [#775] | ADR-0026 (debug-build hook across the data-crate rule) and ADR-0027 (E3-04: defaults, floors, propagation and the trim `ParamTol` within `CONVENTIONS.md`'s local `DistTol`), both `proposed`, each with options, trade-offs and a recommendation; symlinks and nav lines | ADRs because each constrains every later mutating crate and has a real alternative (CLAUDE.md Workflow: `[ADR]` drafted `proposed` and decided before the code); one item because both feed the one escalation and edit the same nav block; considered folding ADR-0026 into a README Rules CR (it constrains every later mutating crate, not one rule line) | `agent_docs/adr/0026-brep-debug-checks.md`, `agent_docs/adr/0027-brep-tolerances.md`, `dev_docs/adr/` (two symlinks), `zensical.toml` | none (ADRs; the site build checks the links) |  |
| [#776] | E1-06 [SPEC] \[HUMAN\]: `agent_docs/specs/E1-06-onbrep-port.md` from `agent_docs/specs/TEMPLATE.md`: entity set and fields (Vertex, Edge, Trim, Loop, Face, Shell, Solid; Curve2D/3D and Surface from `rumi-nurbs`), arena storage and typed ids, loop kinds, trim sense and the trim-to-edge parameter map (ON_Brep's trim and edge domains and reversal), orientation rules (`CONVENTIONS.md`), model port or code port (ADR-0013 notice), which operations mutate and when the checks run, the B-rep `Check` variants outside `Check::ALL` and the `Site` shape, each checker with its tolerances and sample parameters and its oracle, the box and cylinder fixtures, out of scope; read from openNURBS's public headers and docs, truck and foxtrot. Ends in one escalation: approve the spec, O2 and O3's oracles, ADR-0026's option and ADR-0027 | forced (ADR-0012: a `[SPEC]` item writes the spec and the human approves it; roadmap row O bundles the oracle decision; the two ADRs ride the same escalation so the user is asked once) | `agent_docs/specs/E1-06-onbrep-port.md` | none (spec, ADR-0012) | [#759], [#772], [#775] |
| [#777] | `rumi-brep` crate: the spec's entities in arenas with typed ids (`lib.rs`) and a builder whose `build()` returns the B-rep or an error naming the dangling reference (`builder.rs`), errors converting to `rumi_core::Error::Failed`; `members`; README (purpose, key types, how to test) | entities and builder first because the fixtures and every check compile against them; two files because the arenas and the builder's reference checks are separate behaviours of one API; considered one `lib.rs` (one large first diff) | `Cargo.toml`, `Cargo.lock`, `crates/rumi-brep/Cargo.toml`, `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/README.md` | `builder::tests::one_face_one_loop_builds`, `::trim_on_a_missing_edge_is_an_error` (oracle: `spec` E1-06 preconditions) | [#776] |
| [#778] | The box and cylinder fixtures in test code through the public builder; `rumi-validate` dev-depends on `rumi-brep` (the checker item makes it a normal dependency); O2's three tests, `#[ignore = "#781: ..."]` | test code because no production caller needs a box, and the acceptance tests live in `rumi-validate/tests` (Risks: a dev-dependency cycle duplicates types in `src/` tests); considered `crates/rumi-brep/src/fixtures.rs` (production code with no caller); the skipped tests here because ignored tests must compile against the fixtures (plan [#729]'s [#733]) | `crates/rumi-validate/Cargo.toml`, `Cargo.lock`, `crates/rumi-validate/tests/fixtures/mod.rs`, `crates/rumi-validate/tests/brep.rs` | `box_counts`, `cylinder_counts` (oracle: `closed-form` a cube's 8/12/6 and the seamed cylinder's 2/3/3); O2's tests ignored | [#777] |
| [#779] | `Validate` for the B-rep: the referential checks the spec puts first and Euler–Poincaré in `brep/topology.rs`; every B-rep `Check` variant the spec names (the M2 ones declared, not yet run) and its `Site` variants; `rumi-validate` depends on `rumi-brep`; README key types | a separate module and check list because `Check::ALL` is pinned to the mesh checks by three test files (ADR-0021); considered adding the variants to `Check::ALL` (an ADR-0011 change to those tests for no gain) | `crates/rumi-validate/src/lib.rs`, `crates/rumi-validate/src/brep/mod.rs`, `crates/rumi-validate/src/brep/topology.rs`, `crates/rumi-validate/Cargo.toml`, `Cargo.lock`, `crates/rumi-validate/README.md` | `brep::topology::tests::euler_counts_a_tetrahedron_shell`, `::missing_face_breaks_euler` (oracle: `property` Euler–Poincaré, Mäntylä ch. 2) | [#778] |
| [#780] | ADR-0027's constants in `rumi-core::tolerance` (default and floor entity `DistTol`s, the trim `ParamTol`, the pcurve sample count if the spec makes it a constant), each with unit, kind and justification | forced (CLAUDE.md Invariants: tolerances live in `rumi-core::tolerance`; `CONVENTIONS.md:42-43`; ADR-0027 as accepted names them) | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-core/README.md` | `brep_tolerance_floor_is_below_default` (oracle: `spec` ADR-0027) | [#776] |
| [#789] | `BrepBuilder` applies ADR-0027 as E1-06 "Tolerances" states: `BREP_DEFAULT` for `add_*` without a tolerance and an explicit tolerance for the importer, `ToleranceBelowFloor`, widening to the vertex-to-edge-end gap within the ceiling (`ToleranceAboveCeiling`, `widened()`), trim `ParamTol` = edge tolerance over the maximum `\|S_u\|`, `\|S_v\|` on a 5 x 5 grid; replaces [#777]'s `COINCIDENT` and `KNOT_ROUND_OFF` placeholders | in the builder because E1-06's `build()` steps (3) and (4) do it and [#781]'s closure compares against these values; considered folding it into [#780] (`rumi-core` only; `rumi-brep` is outside its Files) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/src/lib.rs` (if a field changes), `crates/rumi-brep/README.md` | `builder::tests::vertex_gap_widens_edge_tolerance`, `::gap_above_ceiling_is_an_error`, `::tolerance_below_floor_is_an_error`, `::trim_param_tol_is_edge_tol_over_surface_scale` (oracle: `spec` E1-06 Tolerances; `closed-form` a plane scaled 2 in u) | [#777], [#780], [#791] |
| [#791] | CR \[#790\]: `DistTol::new(Length)` and `ParamTol::new(Param)`, `pub const fn`, documented for runtime values (a user setting, a measured gap, a derived value); fixed epsilons stay named constants | constructors because [#789]'s widened tolerances, derived trim `ParamTol` and the importer's user-adjustable tolerance are runtime values the private fields cannot hold; considered derive-only helpers (`at_least`, `from_dist`: cannot carry the importer's tolerance) | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-core/README.md` | `tolerance::tests::dist_and_param_tol_round_trip` (oracle: `closed-form` round trip) |  |
| [#781] | Loop closure in `brep/trims.rs`: consecutive trims meet in parameter space within the trim `ParamTol` and in 3D within the edge tolerances, the last back to the first; unskip O2 | one module for the trim checks because closure and senses share the loop walk; considered closure in 3D only (misses a pcurve gap that the surface mesher would meet, and the kill criterion names pcurves) | `crates/rumi-validate/src/brep/trims.rs`, `crates/rumi-validate/src/brep/mod.rs`, `crates/rumi-validate/README.md`, `crates/rumi-validate/tests/brep.rs`, `crates/rumi-validate/tests/fixtures/mod.rs` (the cylinder caps' trim kind only), `crates/rumi-validate/src/brep/topology.rs` (the two `ran()` assertions, CR [#792]) | O2's three tests unskipped | [#779], [#780], [#789] |
| [#782] | ADR-0003 verdict, on the user's go at M1's demo: Status accepted, Decision rewritten to what was built (and that the NURBS half landed in plan [#729]), a Verdict section with what the skeleton showed | forced (`workflow.md`, Plans: a go accepts the ADR with its Decision as built and a Verdict; plan [#659] did it as work items) | `agent_docs/adr/0003-brep-kernel-port-onbrep.md` | none (ADR) | [#781], the M1 demo go |
| [#795] | CR [#793] (review M1 round 1, finding 1): the `rumi-validate` rustdoc says LoopClosure runs; `impl Validate for Brep` documents referential, then Euler–Poincaré and loop closure | forced (the doc contradicts the code and the README) | `crates/rumi-validate/src/lib.rs` (doc comments) | none (rustdoc, `-D warnings`) |  |
| [#796] | CR [#794] (review M1 round 1, finding 2): Referential's back-reference checks in one pass over the trims and one over the edges, compared with each stored list | sets per id because E1-06's budget is O(trims) and M2's hook runs it after every mutation; considered a `HashMap` (a `Vec` indexed by id is smaller) | `crates/rumi-validate/src/brep/topology.rs` | `brep::topology::tests::referential_flags_an_edge_missing_a_trim` (oracle: `spec` E1-06 Referential) |  |
| [#797] | Backlog (review M1 round 1, findings 3 and 7): `surface_scale` once per surface, not per trim; `build()` stops cloning the `trims` and `edges` arenas | one item because both are `build()` passes in one file; considered two items (same file, serial anyway) | `crates/rumi-brep/src/builder.rs` | `builder::tests::trims_on_one_surface_share_its_param_tol` (oracle: `spec` E1-06 Tolerances) |  |
| [#798] | Backlog (review M1 round 1, finding 6): `within` scales `KNOT_ROUND_OFF` by the curve's knot scale, as E1-05 and `basis::span_index` do | relative because E1-05 defines it so; considered a fixed larger absolute slack (wrong at both small and large scales) | `crates/rumi-brep/src/builder.rs` | `builder::tests::domain_round_off_on_a_long_curve_builds` (oracle: `spec` E1-05 `KNOT_ROUND_OFF`) | [#797] |

### M2: senses, tolerances and the debug hook ✅ done 2026-10-16 GitHub: `P774 M2: Senses, tolerances and the debug hook`

Demo: `cargo test -p rumi-validate --test brep` all green: box and cylinder pass every B-rep check, the flipped sense
and the vertex outside tolerance fail theirs; `cargo test -p rumi-validate --test brep_hook` shows a debug build
stopping a mutation that moves a vertex out of tolerance ([#817]). Proves: O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#783] | Senses in `brep/trims.rs`: each edge used by exactly two trims of opposite sense (a seam: twice in one loop); O3's three tests, `#[ignore = "#784: ..."]` | beside closure because both walk the loops; the skipped tests here because this is M2's first item (`workflow.md`, TDD) | `crates/rumi-validate/src/brep/trims.rs`, `crates/rumi-validate/README.md`, `crates/rumi-validate/tests/brep.rs`, `crates/rumi-validate/tests/fixtures/mod.rs` (`Defect::FlippedTrim`, `Defect::VertexMoved`, CR [#802]), `crates/rumi-validate/src/brep/topology.rs` (the two `ran()` assertions and `missing_face_breaks_euler`'s count, CR [#802]) | `brep::trims::tests::same_sense_twice_fails` (oracle: `property` the spec's sense invariant); O3's tests ignored | M1 |
| [#804] | CR [#803]: `Brep::move_vertex` sets a vertex's point and keeps every tolerance (no widening, no hook yet); `Defect::VertexMoved` builds the box, then moves vertex 7 by 10 x `BREP_DEFAULT` | E1-06's deliberate-break fixtures build, then mutate, because `build()` widens a pre-build gap (Tolerances, Propagation) and `VertexOnEdge` would pass; considered `with_ceiling` below the gap (`build()` fails with `ToleranceAboveCeiling`, no `Brep` to check) | `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/README.md`, `crates/rumi-validate/tests/fixtures/mod.rs` (`Defect::VertexMoved` only) | `tests::move_vertex_keeps_tolerances` (oracle: `spec` E1-06 Tolerances) | [#783] |
| [#784] | Tolerance checks in `brep/tolerance.rs`: each vertex within the tolerance of every edge ending at it; each trim's pcurve through its surface within its edge's tolerance of the edge curve at the spec's sample parameters through the spec's trim-to-edge map; unskip O3 | sampled because the spec's out-of-scope list excludes curve-curve distance minimisation; considered Newton closest-point (E3-05's query, a later row) | `crates/rumi-validate/src/brep/tolerance.rs`, `crates/rumi-validate/src/brep/mod.rs`, `crates/rumi-validate/README.md`, `crates/rumi-validate/tests/brep.rs` (with the `ran()` and `open_loop_fails_closure` expectations, CR [#805]), `crates/rumi-validate/src/brep/topology.rs` (the two `ran()` assertions, CR [#805]; the `tetrahedron()` fixture's surfaces and pcurves, CR [#806]), `crates/rumi-validate/src/lib.rs` (doc comments, CR [#805]) | `brep::tolerance::tests::pcurve_off_its_edge_fails`; O3's tests unskipped | [#783], [#804] |
| [#808] | CR [#807]: `BrepChecker`, `CheckFailure` and `NoChecker` in `rumi-brep`; `BrepBuilder::new(checker)` takes the checker in every profile and `build()` stores it on the `Brep` (`Arc<dyn BrepChecker>`, outside `PartialEq` and `Debug`); every caller passes `NoChecker`; nothing calls it yet | ADR-0026's Decision names `BrepBuilder::new(checker: impl BrepChecker)`, and `move_vertex` on a built `Brep` can reach the checker only if the `Brep` stores it; a separate item because the signature change touches every builder caller, files outside [#785]; considered a checker parameter on `move_vertex` (deviates from the accepted ADR, and leaves `BrepBuilder::new()` without one) | `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/README.md`, `crates/rumi-validate/tests/fixtures/mod.rs`, `crates/rumi-validate/src/brep/topology.rs`, `crates/rumi-validate/src/brep/tolerance.rs` (the `BrepBuilder::new` calls only) | `builder::tests::build_stores_the_checker` (oracle: `spec` ADR-0026 Decision) | [#784] |
| [#785] | The debug-build hook, the mechanism ADR-0026 (accepted on the spec escalation) picks: every mutating `rumi-brep` operation the spec names runs the checks in debug builds, release builds do not; O4's test, written red and turned green (the item is O4's first and last); `rumi-brep`'s README; the doc lines the answer changes (`README.md` Rules, `CLAUDE.md` Invariants) only if the option needs them; the dev-dependency type-duplication quirk, if met, in `11-quirks.md` | forced (CLAUDE.md Invariants; ADR-0026 as accepted on the escalation) | `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/README.md`, `crates/rumi-validate/src/brep/mod.rs`, `crates/rumi-validate/tests/brep_hook.rs`, `crates/rumi-validate/src/lib.rs` (the `BrepChecks` re-export, CR [#809]), `crates/rumi-validate/tests/fixtures/mod.rs` (`unit_box_with(defect, checker)`, CR [#809]), and per the answer `crates/rumi-brep/Cargo.toml`, `Cargo.lock`, `README.md`, `CLAUDE.md`, `agent_docs/knowledge/11-quirks.md` | `debug_build_checks_after_mutation` (oracle: `spec` CLAUDE.md Invariants, ADR-0026) | [#784], [#808] |
| [#820] | CR [#810] (review M2 round 1, finding 1): `build()` ends with the debug-only `debug_check("build")` that `move_vertex` runs; the `BrepChecks`, `rumi-brep` README and module docs name construction too | E1-06 "Operations that mutate" lists `build()` first and Algorithm step 5 says "in debug, run `checker.check`"; considered checking only in the mutators (contradicts the approved spec) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/README.md`, `crates/rumi-validate/src/brep/mod.rs` (doc), `crates/rumi-validate/tests/brep_hook.rs` | `brep_hook::debug_build_checks_after_build` (oracle: `spec` E1-06 Operations that mutate) | [#785] |
| [#818] | Backlog (review M2 round 1, finding 9): `CheckFailure` displays `brep check <check> failed at <site>: <detail>`, and the hook prefixes the operation | the spec's text, because it is approved; considered amending the spec's example (a Core edit for a message) | `crates/rumi-brep/src/lib.rs`, `crates/rumi-validate/tests/brep_hook.rs` | `brep_hook::panic_message_follows_the_spec` (oracle: `spec` E1-06) | [#820] |
| [#819] | Backlog (review M2 round 1, finding 10): a `#[cfg(not(debug_assertions))]` test that the out-of-tolerance `move_vertex` does not panic in release | a test, because only the release half of #785's Behaviour was unenforced; considered a doc note (enforces nothing) | `crates/rumi-validate/tests/brep_hook.rs` | `brep_hook::release_build_skips_the_checker` (`--release`; oracle: `spec` ADR-0026) | [#818] |
| [#821] | CRs [#811], [#813], [#814], [#815] (review M2 round 1, findings 2, 4, 5, 6): `BrepBuilder` drops `Default`; one `debug_check` with `cfg!`; `Brep::checker()` deleted; one `Counting(Arc<AtomicUsize>)` test type | one item because all four trim the same three files of #808 and #785; considered four items (serial in the same files anyway) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/README.md` | `builder::tests::build_stores_the_checker` and the hook tests still green, debug and release (oracle: `spec` ADR-0026 Decision) | [#819] |
| [#822] | CR [#812] (review M2 round 1, finding 3): `rumi-validate`'s README Key types names `BrepChecks`; `:40` ends in ";" | forced (CLAUDE.md Workflow: a crate's README names its key types) | `crates/rumi-validate/README.md` | none (README) | [#785] |
| [#816] | Backlog (review M2 round 1, finding 7): `trim_sense` flags a trim with no edge whose vertices differ | in `trim_sense`, because E1-06's TrimSense row states the singular clause; considered Referential (it checks references, not this invariant) | `crates/rumi-validate/src/brep/trims.rs` | `brep::trims::tests::singular_trim_with_two_vertices_fails` (oracle: `spec` E1-06 TrimSense) | [#785] |
| [#829] | CRs [#823], [#824] (review M2 round 2, findings 1 and 2): `trim_sense`'s singular clause is the vertices only; the README, the `TrimSense` doc and `trim_sense`'s doc name it | the vertices only because Referential fails an edged `Singular` trim and `validate` then skips `trim_sense`; considered keeping both halves (one unreachable branch) | `crates/rumi-validate/src/brep/trims.rs`, `crates/rumi-validate/README.md`, `crates/rumi-validate/src/lib.rs` (doc) | `brep::trims::tests::edged_singular_trim_fails_referential` (oracle: `spec` E1-06 Referential) | [#816] |
| [#830] | CR [#825] (review M2 round 2, finding 3): `move_vertex_runs_the_checker_only_in_debug` moves to `builder::tests` beside the one `Counting` | beside `Counting` because both entry points are public; considered a shared test-support module (a new file for one type) | `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/src/builder.rs` | `builder::tests::move_vertex_runs_the_checker_only_in_debug` (oracle: `spec` ADR-0026) | [#816] |
| [#828] | Backlog (review M2 round 2, finding 6): `Brep`'s public `Default` becomes a `pub(crate)` `Brep::empty()`, so `build()` is the only public way to a `Brep` | `pub(crate)` because the README says built only through `BrepBuilder` and CR [#811] removed the same silent `NoChecker` from the builder; considered rewording the README (keeps the silent default) | `crates/rumi-brep/src/lib.rs`, `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/README.md` | `builder::tests::build_stores_the_checker` keeps its meaning (oracle: `spec` ADR-0026 Decision) | [#830] |
| [#827] | Backlog (review M2 round 2, finding 5): one `panic_text` helper in `brep_hook.rs` replaces three downcast copies | a helper because the three copies are identical; considered merging the two move tests (the plan names both) | `crates/rumi-validate/tests/brep_hook.rs` | the `brep_hook` tests unchanged and green, debug and `--release` (oracle: `spec` E1-06) | [#818] |
| [#831] | Backlog (review M2 round 3, findings 1 and 3): delete `empty_is_the_brep_of_an_empty_build` (it repeats `build_stores_the_checker`'s equality); the `Brep` doctest becomes `compile_fail,E0599` | one item because both are one-line `rumi-brep` test edits; considered two items (serial, same crate) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/src/lib.rs` | `build_stores_the_checker` and the doctest green, debug and `--release` (oracle: `spec` ADR-0026 Decision) | [#827] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| ON_Brep's model needs an entity or field the spec cannot port, or a `rumi-nurbs` surface cannot carry the seam pcurve over its knot range | ADR-0003's premise fails | kill criterion O / R5 at M1's demo, where the cylinder and loop closure are tested: port truck's topology, reduce the entity set, or continue (the user) |
| The user picks an ADR-0026 option that changes `README.md` Rules or `CLAUDE.md` | Core edits; `CLAUDE.md` is a `merge.sh` trigger | listed conditionally in Decisions; the user merges anyway (`Cargo.toml`) |
| A dev-dependency cycle (`rumi-brep` dev-depends on `rumi-validate`) gives two copies of `rumi-brep`'s types in its unit tests | type mismatch in `src/` tests | the B-rep acceptance tests and fixtures live in `crates/rumi-validate/tests/`; `rumi-brep`'s own tests use no checker |
| The spec escalation waits on the user | the director skips the repo | the `rumi-nurbs` items and the ADRs land first (row O) |
| The counting allocator sees other threads' allocations, or allocates in its own TLS init | O1 flaky or recursive | a thread-local counter with `const` init, read around the evaluation calls only |
| O4's test under `cargo test --release` | fails in release | `#[cfg(debug_assertions)]` on the test; `check.sh` builds debug |
| The PR touches `Cargo.toml` and `Cargo.lock` | `merge.sh` refuses | expected: the user merges |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-15 headless: scoped row O as written: M1 the `rumi-nurbs` leftovers first, the E1-06 spec with ADR-0026 and ADR-0027, and the box-and-cylinder skeleton with Euler–Poincaré and loop closure, so ADR-0003's verdict at M1 covers kill criterion O / R5; M2 senses, tolerance checks and the hook (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-15 headless: O2 and O3's oracles proposed here and left to the user at the spec escalation, as roadmap R5's Oracle column says; ADR-0026's option (it may change a Core rule) and ADR-0027 ride the same escalation and are accepted on its answer (row: Choose, add or reorder rows).
- 2026-10-15 headless: issue buckets [#755], [#756], [#769], [#759], [#772], [#773], [#604] absorb; [#740], [#94], [#652] related (row: Choose, add or reorder rows).
- 2026-10-15 headless: analytic surfaces and a loop-orientation checker cut to Non-goals (row: Choose, add or reorder rows).
- 2026-10-15 plan critic (fable), applied: `surface.rs` joins [#756]'s Files so the span change compiles (finding 1); the dependency moves into the fixtures item and every B-rep `Check` variant is declared in the topology item, so skipped tests compile, and the hook item is O4's first and last (2); the cylinder and loop closure move into M1 so ADR-0003's verdict covers the kill criterion (3); ADR-0026 and ADR-0027 are accepted on the escalation, no M2 verdict (4); an ADR-0003 verdict item, M1's go the user's (5); `Cargo.lock` listed (6); READMEs in the items that change behaviour (7); fixtures in `crates/rumi-validate/tests/fixtures/mod.rs` (8); the trim-to-edge map, model or code port, the trim `ParamTol` in the spec and ADR-0027 (9, 10, 14); loop orientation a Non-goal (11); ADR-0027 framed within `CONVENTIONS.md` (12); O1's wording (13); release, TLS init and line refs (15–17); `brep/{mod,topology,trims,tolerance}.rs` and `builder.rs` (18); Approach alternatives for [#756] and [#759].
- 2026-10-15 headless: plan approved, 15 items in 2 milestones (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan). No Approach cell contested: every critic alternative is applied or ruled out by its cell's reason.
- 2026-10-15 [#787] (user): approve
- 2026-10-15 [#776] done on [#787]'s approve: E1-06 approved; ADR-0026 (option 1, the checker taken in every build, called only in debug) and ADR-0027 (option 2, the ceiling a builder setting defaulting to `IMPORT_BOOLEAN`) accepted with the spec's amendments.
- 2026-10-15 headless: [#789] added to M1 after [#777] and [#780]: no item applied the builder's ADR-0027 tolerances (default, floor, ceiling, propagation, trim `ParamTol`), and [#777] left placeholders; [#781] now runs after it (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-15 headless: CR [#790] accepted, fixed by [#791] before [#789]: `DistTol` and `ParamTol` get public constructors for runtime values; it touches no invariant, because fixed epsilons stay named constants (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-15 headless: [#781]'s Files gain `crates/rumi-validate/tests/fixtures/mod.rs`. [#778]'s `unit_cylinder` stores its cap trims as `Boundary`, but the cap edges are shared with the side loop, so the trims are `Mated`, and [#779]'s Referential fails the cylinder. The fix is `kind: None`, the one change in that file (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-15 headless: CR [#792] accepted, fixed in [#781]. [#779]'s `topology.rs` unit tests assert `ran() == [Referential, EulerPoincare]`, and that list gains `LoopClosure`. No invariant is touched: the assertions exist only on this branch, and ADR-0011's gate, `check-immutable.sh`, measures against `main`. The change also adds a check to the list and weakens none (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-15 headless: review M1 round 1, 2 blocking. CRs [#793] and [#794] are accepted, with fixes [#795] and [#796]; neither touches an invariant (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-15 headless: backlog [#797] and [#798] into M1 (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan). [#799] and [#800] stay plain issues.
- 2026-10-16 [#801] (user): go
- 2026-10-16 headless: M1 accepted and ticked (row: milestone acceptance within the plan). Review M1 round 2 found 0 blocking and pulled nothing in. The user's go on [#801] accepted the demo and ADR-0003, and [#782] recorded the verdict; after round 2 only plan and ADR text changed. The full `scripts/check.sh` is green on d1a8f76, and the PR has no CI checks.
- 2026-10-16 headless: CR [#802] accepted, fixed in [#783], as CR [#792] was in [#781]. [#783]'s Files gain `crates/rumi-validate/tests/fixtures/mod.rs`, for E1-06's flipped-trim and moved-vertex boxes that only the fixture builder can make, and `topology.rs`'s two `ran()` assertions; `validate()` runs `TrimSense` now, and the three `ran()` assertions gain it. No invariant is touched: those files exist only on this branch, and `check-immutable.sh` measures against `main` (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#802] extended on verifying [#783]. `TrimSense` flags an edge with fewer than two trims, as E1-06 says (exactly two in a closed shell; the box without a face fails `TrimSense` for four edges), because `Shell` has no open flag. The worker had skipped such edges; `missing_face_breaks_euler`'s count assertion, which exists only on this branch, gains the tetrahedron's boundary edges (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#803] accepted, fixed by [#804] before [#784]. `build()` widens the moved-vertex box's gap (1e-5 mm, under the 1e-3 mm ceiling), so `VertexOnEdge` could never fail it. E1-06 makes deliberate-break fixtures by building and then mutating, but no item created `move_vertex`. Nothing in the spec or an ADR changes (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#805] accepted, fixed in [#784], as CRs [#792] and [#802] were. Once `VertexOnEdge` and `PcurveOnEdge` run, `ran()` is `Check::BREP`, and O3 asserts exactly that. [#784]'s Files gain `topology.rs` (its two `ran()` assertions) and `lib.rs` (the stale "run by a later item" doc comments). Its existing `tests/brep.rs` expectations change too: the three-check `ran()` list, and `open_loop_fails_closure`'s failed list, which gains `PcurveOnEdge` because the open-loop pcurve also leaves its edge. No invariant is touched: those tests exist only on this branch, and `check-immutable.sh` measures against `main` (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#806] accepted, fixed in [#784]. `topology.rs`'s `tetrahedron()` fixture puts all four faces on one z=0 patch, so its pcurves are off three faces' edges, and `PcurveOnEdge` rightly fails `euler_counts_a_tetrahedron_shell` and `missing_face_breaks_euler`. [#784] gives each face its own planar patch through its vertices. The two tests' assertions stay as they are. No invariant is touched: the fixture exists only on this branch (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#807] accepted, fixed by [#808] before [#785]. ADR-0026's Decision has `BrepBuilder::new(checker)` take the checker in every build profile. `move_vertex` can call it only if the built `Brep` stores it. The signature change reaches `builder.rs` and every builder caller, none of which is in [#785]'s Files. [#808] adds the trait and threads `NoChecker` through every caller, with no behaviour change. [#785] then adds the calls within its Files. The ADR and spec stay as accepted (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: CR [#809] accepted, fixed in [#785], as CRs [#792], [#802] and [#805] were. `rumi-validate`'s `brep` module is private, so O4's integration test can reach `BrepChecks` only through a re-export in `lib.rs`. `unit_box` hard-codes `NoChecker`, and a `unit_box_with(defect, checker)` that `unit_box` calls keeps `tests/brep.rs` untouched. Neither file is Core. `move_vertex` is the only mutator, and [#785] adds none (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M2 round 1, 6 blocking. CRs [#810], [#811], [#812], [#813], [#814] and [#815] are accepted, with fixes [#820], [#821] and [#822]; none touches an invariant, and [#810] applies E1-06 as approved (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: backlog [#816], [#818] and [#819] into M2; [#817] applied here to O4's Given and the M2 Demo, which named a flipped sense that no mutator makes (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-16 headless: on verifying [#820], `build_stores_the_checker`'s count after `build()` becomes `usize::from(cfg!(debug_assertions))`, because the debug build now calls the checker once, as CR [#810] requires. No invariant is touched: the test exists only on this branch (`rumi-brep` is not on `main`), and `check-immutable.sh` measures against `main` (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: review M2 round 2, 3 blocking; the 12 carried CRs are resolved. CRs [#823], [#824] and [#825] are accepted, with fixes [#829] and [#830]; none touches an invariant (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-16 headless: backlog [#827] and [#828] into M2 (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan). [#826] (a release run of `brep_hook` in `scripts/check.sh`) stays a plain issue: `scripts/` is Core, so it needs the user's CR.
- 2026-10-16 headless: review M2 round 3, 0 blocking; all 15 carried CRs are resolved. Backlog [#831] (findings 1 and 3) goes into M2, so M2 is not ticked yet. [#832] (E1-06's TrimSense row) stays a plain issue, because the approved spec is Core (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-16 headless: M2 accepted and ticked (row: milestone acceptance within the plan). Review M2 round 4 found 0 blocking and pulled nothing in; the per-round counts (blocking + pulled in) were 6+3, 3+2, 0+1 and 0+0. Every M2 acceptance test has a machine oracle: O3 `property`, approved with E1-06 on [#787], and O4 `spec`. The full `scripts/check.sh` is green on 347a225, and the PR has no CI checks.
- 2026-10-16 headless: `CLAUDE.md` commands re-verified on the merged head: `scripts/check.sh` and `--fast` green; hooks path `.githooks`; `rumi tools` lists the tools; `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` build; `cargo-deny` 0.20.2; `uv` installed; Gmsh 4.15.2 in the venv (with the `PATH` export); `ccx` in `tools/oracle-calculix/.conda`.
- 2026-10-16 headless: catch-up with `main` was clean (`workflow.md` only), gated green and pushed. Plan done; roadmap row O marked done.
- 2026-10-16 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#252]: https://github.com/ELEOptics/rumi/issues/252
[#472]: https://github.com/ELEOptics/rumi/issues/472
[#475]: https://github.com/ELEOptics/rumi/issues/475
[#604]: https://github.com/ELEOptics/rumi/issues/604
[#652]: https://github.com/ELEOptics/rumi/issues/652
[#659]: https://github.com/ELEOptics/rumi/issues/659
[#729]: https://github.com/ELEOptics/rumi/issues/729
[#733]: https://github.com/ELEOptics/rumi/issues/733
[#740]: https://github.com/ELEOptics/rumi/issues/740
[#755]: https://github.com/ELEOptics/rumi/issues/755
[#756]: https://github.com/ELEOptics/rumi/issues/756
[#757]: https://github.com/ELEOptics/rumi/issues/757
[#759]: https://github.com/ELEOptics/rumi/issues/759
[#766]: https://github.com/ELEOptics/rumi/issues/766
[#769]: https://github.com/ELEOptics/rumi/issues/769
[#771]: https://github.com/ELEOptics/rumi/issues/771
[#772]: https://github.com/ELEOptics/rumi/issues/772
[#773]: https://github.com/ELEOptics/rumi/issues/773
[#774]: https://github.com/ELEOptics/rumi/issues/774
[#775]: https://github.com/ELEOptics/rumi/issues/775
[#776]: https://github.com/ELEOptics/rumi/issues/776
[#777]: https://github.com/ELEOptics/rumi/issues/777
[#778]: https://github.com/ELEOptics/rumi/issues/778
[#779]: https://github.com/ELEOptics/rumi/issues/779
[#780]: https://github.com/ELEOptics/rumi/issues/780
[#781]: https://github.com/ELEOptics/rumi/issues/781
[#782]: https://github.com/ELEOptics/rumi/issues/782
[#783]: https://github.com/ELEOptics/rumi/issues/783
[#784]: https://github.com/ELEOptics/rumi/issues/784
[#785]: https://github.com/ELEOptics/rumi/issues/785
[#787]: https://github.com/ELEOptics/rumi/issues/787
[#789]: https://github.com/ELEOptics/rumi/issues/789
[#790]: https://github.com/ELEOptics/rumi/issues/790
[#791]: https://github.com/ELEOptics/rumi/issues/791
[#792]: https://github.com/ELEOptics/rumi/issues/792
[#793]: https://github.com/ELEOptics/rumi/issues/793
[#794]: https://github.com/ELEOptics/rumi/issues/794
[#795]: https://github.com/ELEOptics/rumi/issues/795
[#796]: https://github.com/ELEOptics/rumi/issues/796
[#797]: https://github.com/ELEOptics/rumi/issues/797
[#798]: https://github.com/ELEOptics/rumi/issues/798
[#799]: https://github.com/ELEOptics/rumi/issues/799
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#801]: https://github.com/ELEOptics/rumi/issues/801
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#802]: https://github.com/ELEOptics/rumi/issues/802
[#804]: https://github.com/ELEOptics/rumi/issues/804
[#805]: https://github.com/ELEOptics/rumi/issues/805
[#806]: https://github.com/ELEOptics/rumi/issues/806
[#807]: https://github.com/ELEOptics/rumi/issues/807
[#808]: https://github.com/ELEOptics/rumi/issues/808
[#809]: https://github.com/ELEOptics/rumi/issues/809
[#810]: https://github.com/ELEOptics/rumi/issues/810
[#811]: https://github.com/ELEOptics/rumi/issues/811
[#812]: https://github.com/ELEOptics/rumi/issues/812
[#813]: https://github.com/ELEOptics/rumi/issues/813
[#814]: https://github.com/ELEOptics/rumi/issues/814
[#815]: https://github.com/ELEOptics/rumi/issues/815
[#816]: https://github.com/ELEOptics/rumi/issues/816
[#817]: https://github.com/ELEOptics/rumi/issues/817
[#818]: https://github.com/ELEOptics/rumi/issues/818
[#819]: https://github.com/ELEOptics/rumi/issues/819
[#820]: https://github.com/ELEOptics/rumi/issues/820
[#821]: https://github.com/ELEOptics/rumi/issues/821
[#822]: https://github.com/ELEOptics/rumi/issues/822
[#823]: https://github.com/ELEOptics/rumi/issues/823
[#824]: https://github.com/ELEOptics/rumi/issues/824
[#825]: https://github.com/ELEOptics/rumi/issues/825
[#826]: https://github.com/ELEOptics/rumi/issues/826
[#827]: https://github.com/ELEOptics/rumi/issues/827
[#828]: https://github.com/ELEOptics/rumi/issues/828
[#829]: https://github.com/ELEOptics/rumi/issues/829
[#830]: https://github.com/ELEOptics/rumi/issues/830
[#831]: https://github.com/ELEOptics/rumi/issues/831
[#832]: https://github.com/ELEOptics/rumi/issues/832
