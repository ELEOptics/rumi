# Plan [#729]: NURBS core

Status: done 2026-10-15
Branch: `plan/729-nurbs-core` PR: [#737](https://github.com/ELEOptics/rumi/pull/737) Depends on: plan [#659] Roadmap: `agent_docs/roadmap.md`, row N

## Problem

v1 is complete on the Gmsh path; v2 brings the kernel in-house, and its B-rep (row "B-rep core") carries
NURBS curves and surfaces on every face and edge, and 2D NURBS pcurves on every trim (ADR-0003). That NURBS code
exists today only in phos-core (`phos_tools::geometry::{nurbs,b_spline}`), and rumi may not depend on an ELEO crate
(ADR-0014), so it moves into rumi's `rumi-nurbs` (OQ-1, answered 2026-09-26). Row N writes the move spec (E1-05)
for the user's approval and moves rumi's half (E3-01); phos-core's half (re-export, call sites) is a phos-core
plan. It also takes the two verified bugs plan [#659] left, first, so they land before the spec escalation blocks the plan.

## Ground truth (2026-10-15)

- No `crates/rumi-nurbs` yet. `README.md:38` already lists it in the layer diagram ("NURBS curves/surfaces,
  evaluation, derivatives (moved from phos_tools)"), above `rumi-core`, beside `rumi-brep`.
- phos-core at `e7b5cc4` (2026-10-06), `tools/src/geometry/`: `b_spline.rs` (basis functions and derivatives,
  The NURBS Book A2.2–A2.3; `KNOT_TOLERANCE: f64 = 1e-12` at `:36`, a parameter-space band), `b_spline/curve.rs`
  and `b_spline/surface.rs` (357 and 538 lines), `nurbs/curve.rs` (786 lines: `Curve2D` `:33` and `Curve3D` `:147`,
  `evaluate(at: f64)` and `derivatives(at: f64, order)`, A4.2) and `nurbs/surface.rs` (861 lines: free functions
  `surface_point` and `surface_derivative` over `&[Vec<Vector3>]`, `out[k][l]`, A4.4; no surface type).
  `nurbs.rs` (`SurfacePoint`, `tri_intercept`, serde derives) and `nurbs/surface.rs`'s `project_pt` and
  `bounding_volume_hierarchy` (`:359-470`) use `bvh`, `sample` and `interpolation::delaunay`: they stay.
- The moved set's `use` closure is `crate::error` and `crate::geometry::b_spline` only (`b_spline.rs:10`,
  `b_spline/*.rs:8`, `nurbs/curve.rs:23-24`, `nurbs/surface.rs:26-30`; plan critic, 2026-10-15): kill
  criterion N / R5 does not fire on the code as read; the spec item confirms it at the SHA it surveys.
- External crates in the moved evaluation path: `rayon` (`b_spline/curve.rs:24,48`, `b_spline/surface.rs:41-46, 102-120`: a parallel sum over at most degree+1 terms), `itertools` (`b_spline.rs:93`, one `.join` in error text),
  `num_integer::binomial` (`nurbs/curve.rs:28`, `nurbs/surface.rs:34`, A4.2/A4.4's coefficients), `approx`
  (`relative_eq!` at `b_spline.rs:67,120,315-415`, `nurbs/curve.rs:500-502`: inline epsilons, which rumi's
  invariants forbid), `nalgebra` (phos-core pins 0.32; rumi 0.33, `Cargo.toml` `[workspace.dependencies]`).
- rumi's `[workspace.dependencies]` has `nalgebra` 0.33, `spade` 2 and `proptest` 1; no `rayon`, `itertools`,
  `num-integer`, `approx`, `rand` or `truck-geometry`. Adding one is the user's (Decision rights); the section is Core.
- `truck-geometry` 0.5.0, Apache-2.0 (`cargo info`, 2026-10-15; `06-licenses.md:10`: "Read, port, depend").
  Its `NurbsCurve` has `subs`, `der`, `der2` (`src/nurbs/nurbscurve.rs:532-540`) and `NurbsSurface` has `subs`,
  `uder`, `vder`, `uuder`, `uvder`, `vvder` (`src/nurbs/nurbssurface.rs:228-261`). Its control points are
  homogeneous (`NurbsCurve<V>(BSplineCurve<V>)`, `V = Vector4` for 3D), so the oracle test converts. It pulls
  `truck-base`, `truck-geotrait`, `thiserror` 1 and `serde` (not yet fetched: `cargo deny` needs a `cargo fetch` first).
- `rumi-core` (`crates/rumi-core/src/lib.rs`): scalar `quantity!` types (`Length`, `Ratio`, ...) and
  `Point3 { x, y, z: Length }` (`:154`); no parameter, weight, 2D point or vector type. `Error` (`:6-20`,
  `#[non_exhaustive]`) has `NotImplemented` and `Failed { what, detail }`. `tolerance.rs` has `DistTol`, `TempTol`,
  `RelTol`; `CONVENTIONS.md:41-42` names a `ParamTol` kind (dimensionless, "never compare a `ParamTol` to a
  distance") that does not exist yet. `CONVENTIONS.md:46-50`: knot-range domain, degree not order, positive
  weights, explicit rational flag, partials as `[S, S_u, S_v, S_uu, S_uv, S_vv]`. All Core.
- phos-core's tests mostly have oracles: The NURBS Book Ex. 2.3/2.4 (basis, `b_spline.rs` tests `:65,:83`),
  Ex. 3.4, Fig. 3.14, Eq. 3.9, Ex. 4.1–4.3, and geomdl / NURBS-Python (MIT) values rounded to 3 decimals; they
  compare with `approx::assert_relative_eq!`, some with inline `epsilon = 1e-3`/`1e-4`.
- phos-core is edition 2021, rumi 2024; rumi's gate runs `clippy --all-targets -D warnings` and rustdoc
  `-D warnings` (`scripts/check.sh:41-44`). The moved files carry commented-out code and `log::debug!` lines.
- ELEO's own code moves with no relicensing and no added notice (ADR-0013, Consequences).
- A change to `Cargo.toml` makes `check.sh --fast` run the full gate (`check.sh:27-28`), with `cargo deny`.
  `Cargo.toml` and `Cargo.lock` are `merge.sh` security triggers (`workflow.md`, Flow step 4), so this plan's PR is
  merged by the user, not the director.
- Evaluation does not mutate a structure, so the debug-build `rumi-validate` auto-run (CLAUDE.md, Invariants)
  has nothing to hook in this plan.
- [#719]: `scripts/check-tests-touched.sh:42-47,76-77` reads the module docstring's line range separately on
  each side, so moving the closing `"""` exempts a code line. The docstring end is "the first line that ends in
  `"""`" (`:11,:46`). The rumi copy's docstring exemption is a local edit (`~/code/cure/workflow/repo/scripts/ check-tests-touched.sh` has none), so the fix stays local. Its cases live in
  `scripts/tests/check-tests-touched-exempt.test.sh`, which has an `expect fail` form (`:74`).
- [#728]: `crates/rumi-mesh-gmsh/src/lib.rs:83-85`: `Names`, `FaceMap` and `RegionName` all print
  `gmsh names.json:`; `gmsh_error_kind` (`crates/rumi-mcp/src/tools.rs:280`) maps `Names` to `io`, `gmsh_kind`
  (`:293`) falls through to `gmsh_failed`. No file in `~/code/ELEOptics/phos-core` or `~/code/ELEOptics/phos`
  contains `gmsh names.json` (grep, 2026-10-15); no rumi test, spec E8-01 or `docs/agent-guide.md` quotes it.
  `flattened_gmsh_output_error_is_io` (`tools.rs:625`) is the pattern.
- Tests: `cargo test -p <crate>`; `scripts/tests/*.test.sh` through `scripts/test-scripts.sh`; per item
  `scripts/check.sh --fast`.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).
O3 and O4's oracles are proposed here and approved by the user with the E1-05 spec (roadmap R5, Oracle column).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The pre-commit TDD check no longer exempts code moved into a Python docstring | given a staged `.py` change that moves the module docstring's closing `"""` below `import os` ([#719]'s repro); when `check-tests-touched.sh` runs; then it exits non-zero | `spec` `workflow.md`, TDD (a code change needs a test) | `scripts/tests/check-tests-touched-exempt.test.sh` (the moved-delimiter case) |
| O2 | A `Names` error has one kind from every tool | given `rumi_mesh_gmsh::Error::Names`; when `gmsh_error_kind` maps it and `gmsh_kind` maps its Display text; then both give `io` | `spec` E8-01:91, each core error maps to exactly one kind | `crates/rumi-mcp/src/tools.rs::tests::flattened_names_error_is_io` |
| O3 | `rumi-nurbs` evaluates 2D and 3D rational curves: point, first and second derivative | given proptest-generated rational curves in 2D and 3D (degrees 1–3, clamped non-decreasing knots, weights in a positive range the spec names) and the unit circle as a rational quadratic; when each is evaluated at parameters across its knot range; then point, first and second derivative match truck-geometry's `NurbsCurve` (`subs`, `der`, `der2`) within the spec's `rumi-core::tolerance` constant, and every circle point lies at radius 1 within it | proposed: `reference` truck-geometry 0.5 `NurbsCurve` (Apache-2.0, dev-dependency); `closed-form` the circle as a rational quadratic (Piegl and Tiller, The NURBS Book, 2nd ed., §7.3) | `crates/rumi-nurbs/tests/oracle.rs::curves_match_truck`, `::circle_is_exact` |
| O4 | `rumi-nurbs` evaluates rational surfaces: point and partials to second order, as `[S, S_u, S_v, S_uu, S_uv, S_vv]` | given proptest-generated rational surfaces and a cylinder patch (the rational circle times a line); when evaluated across the knot ranges; then the six values match truck-geometry's `NurbsSurface` (`subs`, `uder`, `vder`, `uuder`, `uvder`, `vvder`) within the same constant, and every cylinder point lies at its radius | proposed: `reference` truck-geometry 0.5 `NurbsSurface` (S_uu, S_vv: a central difference of its `uder`, `vder`, CR [#760]); `closed-form` the cylinder patch | `crates/rumi-nurbs/tests/oracle.rs::surfaces_match_truck`, `::cylinder_is_exact` |

The E1-05 spec's approval is the gate between M1 and M2's code (ADR-0012), not a separate outcome: its oracle is
the user, on the issue.

## Non-goals

- phos-core's half of E3-01 (re-export, switch its call sites, diff `geometry/{nurbs,b_spline}` from the
  surveyed SHA): a phos-core plan the user runs [HUMAN]. This plan leaves phos-core unchanged.
- Knot insertion, degree elevation, splitting (OQ-1 default; trim splitting needs it at E3-10, "STEP reader").
- `nurbs.rs` (`SurfacePoint`, `tri_intercept`), `project_pt`, `bounding_volume_hierarchy`, sampling and anything
  on `spade`, `bvh` or `delaunay`: they stay in phos-core.
- Parallel evaluation (`rayon`): one point sums at most degree+1 terms; a caller parallelises over points.
- `rumi-brep` and ADR-0003's verdict: row "B-rep core".
- A debug-build `rumi-validate` hook: nothing here mutates.
- [#287] (workflow.md does not mention the exemptions): a doc owned by cure, not this fix.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#719] | absorb | M1, reuse: delimiter lines excluded from the docstring exemption |
| [#728] | absorb | M1, reuse: `Names` gets its own Display prefix, mapped to `io` |
| [#287] | related | the exemptions' docs live in cure's `workflow.md`; no item edits it |
| [#94] | related | `VolumeMesh` regions; no item touches `rumi-mesh` |

No other open issue names NURBS, `rumi-nurbs`, E1-05 or E3-01 (scan of all open issues, 2026-10-15).

## Constraints and assumptions

- Assumption: the spec moves the basis, B-spline and NURBS curve and surface evaluation (OQ-1's default) and the
  items below follow its file list. A spec that moves a different set or layout revises M2 and M3's items by a
  CR the orchestrator decides (scope inside the approved spec).
- Public signatures take and return `rumi-core` types (ADR-0009), never nalgebra types, so phos-core's nalgebra
  0.32 is not tied to rumi's 0.33.
- The moved code drops `rayon` (`into_iter`), `itertools` (`Vec<String>::join`) and `approx` (named
  `rumi-core::tolerance` constants), and computes the binomial coefficients itself (k ≤ degree); the spec proposes
  this, so the escalation asks for one new dependency: truck-geometry as a dev-dependency. The generators are
  `proptest`'s (already a workspace dependency), not `rand`.
- Each moved test keeps its oracle (the spec lists kind and source per test) and compares with a named constant;
  the geomdl 3-decimal tests get their own justified constant or are dropped, as the spec says.
- `rumi-nurbs`'s error enum converts to `rumi_core::Error::Failed { what: "nurbs", .. }`: no new core variant.
- The moved code passes rustdoc and clippy `-D warnings` on edition 2024 and drops commented-out code and `log` calls.
- phos-core is read, never edited, by this plan.

## Decisions

- ADR-0003 (NURBS in `rumi-nurbs`), ADR-0009 (typed boundaries), ADR-0012 (spec before code), ADR-0013 (ELEO
  code moves freely), ADR-0014 (rumi depends on no ELEO crate). No new ADR: the move and its home are decided,
  and `ParamTol` is already `CONVENTIONS.md`'s; the spec records the scope. ADR-0003 stays `proposed` (its premise,
  the ON_Brep port, is "B-rep core"'s M1).
- Core changes, approved with the plan (their exact shapes approved with the spec):
  - `scripts/check-tests-touched.sh` and its test ([#719]).
  - `crates/rumi-core/src/lib.rs` units: a parameter type, a weight (or `Ratio`), `Point2` and the derivative
    vector types the spec names (ADR-0009: no bare `f64` in `rumi-nurbs`'s public signatures).
  - `crates/rumi-core/src/tolerance.rs`: the `ParamTol` kind (`CONVENTIONS.md:41`) and the constants the spec
    names by role (knot-range round-off, the basis zero test, the oracle comparison), each with unit, kind and justification.
  - `Cargo.toml` (`members` and `[workspace.dependencies]`: `truck-geometry` pinned with a `verified <date>`
    comment, as a dev-dependency of `rumi-nurbs`) and `Cargo.lock`.
  - `agent_docs/specs/E1-05-nurbs-move.md`: new; Core once approved.
- The PR touches `Cargo.toml` and `Cargo.lock`, `merge.sh` security triggers: the user merges it.
- Headless decisions under "Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan"
  (director) are logged in the Change log.

## Milestones

### M1: the gate and `Names` fixes ✅ done 2026-10-15 GitHub: `P729 M1: Gate and Names kind`

Demo: `scripts/tests/check-tests-touched-exempt.test.sh` passes, its moved-`"""` case expecting `fail`;
`cargo test -p rumi-mcp flattened_names_error_is_io` green. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#719] reuse | The docstring exemption covers only lines strictly between its delimiters on each side, and the opening line only when unchanged; the script header says so, and that an edit to text on a closing `..."""` line now counts as code (a false fail, recorded as an `expect fail` case). Writes O1's case red, then green (the item is O1's first and last) | [#719]'s fix, because it closes the hole on both blobs with no new parse; considered also exempting a changed end line that still ends in `"""` (removes the false fail, but adds a third condition to a fail-open check; a closing line with text is rare in this repo's `.py` files) | `scripts/check-tests-touched.sh`, `scripts/tests/check-tests-touched-exempt.test.sh` | the moved-closing-`"""` case and the text-on-closing-line case, both `expect fail` |  |
| [#728] reuse | `Names` prints `gmsh names.json read: {e}` and `gmsh_kind`'s `io` branch matches that prefix before the fallthrough. Writes O2's test red, then green | [#728]'s fix: a unique prefix, because `FaceMap` and `RegionName` share the old one and are `gmsh_failed`; considered matching `Names` before the shared prefix (no unique text to match). No consumer quotes the old text (Ground truth) | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mcp/src/tools.rs` | `flattened_names_error_is_io` |  |
| [#738] | A test pins `FaceMap` and `RegionName` as `gmsh_failed` from both `gmsh_error_kind` and `gmsh_kind`, as `flattened_names_error_is_io`'s doc comment claims (review M1 round 1, finding 1) | a new test, not a widened one, because existing assertions are immutable (ADR-0011); considered dropping the doc clause (leaves [#728]'s split half-pinned) | `crates/rumi-mcp/src/tools.rs` | `flattened_face_map_and_region_name_errors_are_gmsh_failed` (oracle: `spec` E8-01:91) | [#728] |
| [#739] | `check-tests-touched.sh:62`'s inline comment says only the lines strictly inside the module docstring are exempt, matching the header (review M1 round 1, finding 2) | forced (the comment contradicts the code since [#719]) | `scripts/check-tests-touched.sh` | none (comment-only `.sh`, outside `SRC_RE`) | [#719] |

### M2: the move spec, and NURBS curves in rumi ✅ done 2026-10-15 GitHub: `P729 M2: NURBS curves`

Demo: the approved spec on its issue; `cargo test -p rumi-nurbs` runs `curves_match_truck` (2D and 3D) and
`circle_is_exact` green, the surface tests ignored citing M3's item. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#730] | E1-05 [SPEC] \[HUMAN\]: survey phos-core at its current SHA and write the move spec from `agent_docs/specs/TEMPLATE.md`: what moves (files, types, functions, their `use` closure), what stays (Non-goals), the public API in `rumi-core` types (the units it adds), the surface type and its constructor, the tolerance constants by role with justifications, which phos-core tests move with their oracle and constant, the dropped dependencies, how phos-core re-exports, the surveyed SHA; check truck-geometry with `cargo fetch` and `cargo deny check licenses` in a scratch crate. Ends in one escalation: approve the spec, the O3 and O4 oracles and truck-geometry as a dev-dependency. Stop: the `use` closure reaches outside `geometry/{nurbs,b_spline}`, `bvh`, `error`, `sample`, or an optical type (kill criterion N / R5) | forced (ADR-0012: an `[SPEC]` item writes the spec and the human approves it; roadmap row N bundles the oracle and dependency decisions into that one escalation) | `agent_docs/specs/E1-05-nurbs-move.md` | none (spec, ADR-0012) | [#719], [#728] |
| [#731] | `rumi-core` units the spec names: a parameter type, `Point2` and the derivative vector types, with constructors and accessors as the `quantity!` types have | one item in `rumi-core` before the crate, because every `rumi-nurbs` signature uses them (ADR-0009); considered `[Length; 2]` arrays in `rumi-nurbs` (a second vocabulary `rumi-brep` would have to adopt) | `crates/rumi-core/src/lib.rs` | `parameter_round_trips`, `point2_holds_mm` (oracle: `spec` E1-05 public API) | [#730] |
| [#732] | `ParamTol` and the spec's NURBS constants in `rumi-core::tolerance` | forced (CLAUDE.md, Invariants: tolerances live in `rumi-core::tolerance`, each with unit, kind and justification; `CONVENTIONS.md:41` names `ParamTol`; the moved code's `KNOT_TOLERANCE` and `relative_eq!` calls need them) | `crates/rumi-core/src/tolerance.rs` | `param_tol_is_dimensionless` (oracle: `spec` `CONVENTIONS.md` Tolerances) | [#730] |
| [#733] | `rumi-nurbs` crate: the spec's curve (2D, 3D) and surface types and constructors (knot, weight and control-point checks per `CONVENTIONS.md:46-50`, an error enum converting to `rumi_core::Error::Failed`), evaluation returning `Error::NotImplemented`; `members` and truck-geometry as a dev-dependency; README (purpose, key types, how to test, the surveyed SHA); O3 and O4 acceptance tests, skipped. `Cargo.toml` runs the full gate under `--fast`, `cargo deny` included | constructors first because they are the API the tests compile against and carry the input checks, and the skipped tests ride here because ignored tests must compile against it (`workflow.md`, TDD: the first code item writes them skipped); considered a separate tests item (one more `After` edge, nothing gained); no runtime dependency beyond `rumi-core` and `thiserror` (Constraints); `NotImplemented` per No fake numbers | `Cargo.toml`, `Cargo.lock`, `crates/rumi-nurbs/Cargo.toml`, `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md`, `crates/rumi-nurbs/tests/oracle.rs` | `curve_rejects_a_decreasing_knot_vector`, `curve_rejects_a_nonpositive_weight` (oracle: `spec` E1-05 preconditions, `CONVENTIONS.md` NURBS); `curves_match_truck`, `circle_is_exact`, `surfaces_match_truck`, `cylinder_is_exact` as `#[ignore = "#735: not evaluated yet"]` on the curve tests, `#736` on the surface tests | [#731], [#732] |
| [#734] | B-spline basis functions and their derivatives, moved from `geometry/b_spline.rs` with its Ex. 2.3/2.4 tests; `approx` and inline epsilons replaced by the spec's constants | moved, not rewritten, because it is ELEO's tested code (ADR-0013) and the spec fixes the set; considered porting truck's basis (a second implementation to keep in step with phos-core's) | `crates/rumi-nurbs/src/basis.rs`, `crates/rumi-nurbs/src/lib.rs` | `basis_fn_gen_ex2_3`, `basis_derivative_gen_ex2_4` moved, plus `basis_is_a_partition_of_unity` (oracle: `paper` Piegl and Tiller Ex. 2.3, 2.4; `property` partition of unity) | [#733] |
| [#735] | Curves: `Curve2D` and `Curve3D` point, first and second derivative (A3.2, A4.2), moved from `b_spline/curve.rs` and `nurbs/curve.rs` with their tests, replacing the crate item's stubs; README key types; unskip O3. Knowledge: truck's homogeneous control points in `11-quirks.md` | as the basis item; one file because the NURBS curve is the B-spline curve in homogeneous coordinates; considered two modules (phos-core's split; the spec may keep it, then this item lists both) | `crates/rumi-nurbs/src/curve.rs`, `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/tests/oracle.rs`, `crates/rumi-nurbs/README.md`, `agent_docs/knowledge/11-quirks.md` | `curves_match_truck`, `circle_is_exact` unskipped | [#734] |
| [#743] | `crates/rumi-core/README.md` Key types name `Param`, `Point2`, `Vector2`, `Vector3` and `ParamTol` with its constants (CR [#742], stale doc from [#731]) | forced (each crate README lists its key types, CLAUDE.md Workflow); one item after both units and tolerance, because both change the same two README lines; considered one item per change (two edits of one paragraph) | `crates/rumi-core/README.md` | none (doc only) | [#731], [#732] |
| [#746] | `agent_docs/specs/E1-05-nurbs-move.md:121`'s `KNOT_ROUND_OFF` row completed with the justification [#732] wrote in `tolerance.rs`, its `\|` escaped (CR [#744], stale doc from [#732]) | forced (the approved spec's row ends mid-cell; the user accepted the fix on [#745]); considered leaving it to the next spec edit (the table misrenders until then) | `agent_docs/specs/E1-05-nurbs-move.md` | none (doc only) | [#732] |
| [#751] | `Curve2D::derivatives` and `Curve3D::derivatives` return `NotImplemented` for order above 2, `usize::MAX` included; doc comments and README say order \<= 2 (CR [#748], review M2 round 1, finding 1) | forced (approved spec E1-05:68 and user decision 5); the private `curve::derivatives` stays uncapped because the moved order-3 tests call it; considered capping inside `curve::derivatives` (breaks the moved tests) | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md` | `derivative_order_above_two_is_not_implemented`, `derivative_order_usize_max_is_not_implemented` (oracle: `spec` E1-05:68) | [#735] |
| [#752] | `Error::OutOfDomain`'s `param`, `first`, `last` are `Param`, Display unchanged (CR [#750], review M2 round 1, finding 3) | forced (CLAUDE.md Invariants, ADR-0009: no bare `f64` in a public signature); considered a `Range<Param>` field (changes the variant's shape more than needed) | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/src/basis.rs` | `out_of_domain_carries_params` (oracle: `spec` ADR-0009) | [#751] |
| [#753] | The eight `b_spline.rs` tests the spec's Test plan moves, verbatim with `close`/named constants, and `value`/`derivative` (A2.4, A2.5) under `expect(dead_code)` (CR [#749], review M2 round 1, finding 2) | the spec's moved set kept whole, because it is approved and [#735] already set the `expect(dead_code)` precedent; considered a CR amending the spec to drop them (a user decision for less coverage) | `crates/rumi-nurbs/src/basis.rs` | the eight moved tests (oracle per spec E1-05 Test plan) | [#752] |
| [#754] | `tests/oracle.rs`'s module doc says only the surface tests are ignored until [#736] (review M2 round 1, finding 6) | forced (the doc contradicts the attributes since [#735]) | `crates/rumi-nurbs/tests/oracle.rs` (doc comment only) | none (doc only) | [#735] |
| [#757] | `basis::value` (A2.4) returns 1 for the last basis function only at the last knot, not at any `u` (review M2 round 2, finding 1) | forced (A2.4's special case is `u == U[m]`; local support, Ex. 2.3); A2.4 is outside the spec's moved-unchanged list (E1-05:89); considered leaving it until `value` has a caller (a known wrong value in moved code) | `crates/rumi-nurbs/src/basis.rs` | `last_basis_fn_is_zero_outside_its_support` (oracle: `paper` A2.4, Ex. 2.3) | [#753] |
| [#758] | `basis::derivative` (A2.5) with order above the degree zero-fills the higher orders instead of panicking (review M2 round 2, finding 2) | clamp to `derivative_order.min(degree)` because `basis::derivatives` and `curve.rs:73` already do; considered returning an error (a signature change for dead code) | `crates/rumi-nurbs/src/basis.rs` | `derivative_above_degree_is_zero` (oracle: `paper` A2.5 precondition `n <= p`) | [#757] |

### M3: NURBS surfaces ✅ done 2026-10-15 GitHub: `P729 M3: NURBS surfaces`

Demo: `cargo test -p rumi-nurbs` all green, no ignored test; the README's key types list curves and surfaces. Proves: O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#762] | `surfaces_match_truck` compares S_uu and S_vv against a central difference of truck's `uder` and `vder`, with the step and bound as named `rumi-core::tolerance` constants; S, S_u, S_v, S_uv stay direct; the E1-05 Tolerances table and O4 oracle say so; truck's quirk in `11-quirks.md` (CR [#760], user on [#761]) | the CR's option 1, accepted by the user, because truck stays the independent reference and the cubic cases stay covered; considered limiting the strategy to degree 2 (loses the cubics) and a closed-form surface only (drops truck for those partials) | `crates/rumi-nurbs/tests/oracle.rs`, `crates/rumi-core/src/tolerance.rs`, `agent_docs/specs/E1-05-nurbs-move.md`, `agent_docs/knowledge/11-quirks.md` | `truck_second_partials_by_difference_match_closed_form` (oracle: `closed-form` z = -3.3164·u³, CR [#760]) | [#735] |
| [#736] | Surface evaluation: point and partials to second order as `[S, S_u, S_v, S_uu, S_uv, S_vv]` (A4.4), moved from `b_spline/surface.rs` and `nurbs/surface.rs` (`surface_point`, `surface_derivative`) onto the crate item's surface type, replacing its stubs; README key types; unskip O4 | evaluation only, because the crate item already owns the surface type and its checks, so this item reshapes phos-core's `out[k][l]` into the `CONVENTIONS.md:50` order and moves code; considered defining the type here (two behaviours in one item) | `crates/rumi-nurbs/src/surface.rs`, `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/tests/oracle.rs`, `crates/rumi-nurbs/README.md` | `surfaces_match_truck`, `cylinder_is_exact` unskipped | [#735], [#762] |
| [#765] | The seven surface tests the E1-05 Test plan moves (`derivative_eval`, `surface_ex3_4`, `surface_ex3_4_complex`, `surface_eval`, `surface_eval_ex4_3`, `python_surface_ders`, `convex_unit_hemisphere_ders`) in `surface.rs`'s test module, with the spec's constants (CR [#764]) | move the tests as [#753] did for `basis.rs`, because the approved spec lists them and they cover the non-rational path; considered a CR to drop them (the spec's Not moved list keeps them) | `crates/rumi-nurbs/src/surface.rs` | the seven tests | [#736] |
| [#766] | `11-quirks.md` gets an appended, dated correction: truck's `uuder`/`vvder` bug also hits non-rational degree-3 `BSplineSurface` (review M3 finding 3) | append only, because the file is append-only; considered rewording `tolerance.rs`, the spec and `oracle.rs` now (the spec is Core; they get reworded when next edited) | `agent_docs/knowledge/11-quirks.md` | none (doc) | [#762] |
| [#767] | Tests pin `Surface`'s order cap (3, `usize::MAX`), out-of-domain error and prefix lengths 1/3/6 (review M3 finding 6) | tests only, because the behaviour exists and the curve siblings are pinned the same way; considered leaving it unpinned | `crates/rumi-nurbs/src/lib.rs` | `surface_partials_order_above_two_is_not_implemented`, `surface_refuses_a_parameter_outside_the_domain`, `surface_partials_prefix_lengths` | [#765] |
| [#768] | One `binomial`: `curve.rs`'s becomes `pub(crate)` and `surface.rs` calls it (review M3 finding 5) | reuse the exact `usize` one, because it removes a function; considered keeping both | `crates/rumi-nurbs/src/surface.rs`, `crates/rumi-nurbs/src/curve.rs` | existing `cargo test -p rumi-nurbs` stays green | [#767] |
| [#771] | `NURBS_FD_STEP` is 1e-6, and its justification and the E1-05 row give the measured f''' bound (about 2.5e7) and the error terms at that step. A test pins CR [#763]'s shrunk case (CR [#763], user on [#770]) | 1e-6, because the reviewer ran 200,000 cases at that step without a failure and the oracle stays a plain central difference; considered a Richardson difference (more oracle code to trust) and widening `NURBS_FD_ORACLE` (weakens O4) | `crates/rumi-core/src/tolerance.rs`, `agent_docs/specs/E1-05-nurbs-move.md`, `crates/rumi-nurbs/tests/oracle.rs` | `fd_second_partial_matches_on_a_narrow_rational_span` (oracle: `reference` truck-geometry 0.5 `vvder` at degree 2, CR [#763]) | [#762] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The spec's survey finds the `use` closure wider than the code read here, or an optical type | the move grows or breaks ADR-0014 | the spec item stops on it (kill criterion N / R5) and the escalation offers the smaller set or truck |
| truck-geometry's tree fails `cargo deny check licenses` | O3/O4's reference oracle fails | the spec item fetches and checks it before proposing it |
| phos-core edits its copy before its own plan switches | two copies drift | the spec records the SHA; the phos-core plan diffs from it (roadmap row N) |
| nalgebra 0.32 (phos-core) vs 0.33 (rumi) | re-export breaks if nalgebra types are public | rumi-core types at the boundary (ADR-0009) |
| The spec escalation waits on the user | the director skips the repo | M1 lands first (roadmap row N) |
| The PR touches `Cargo.toml` and `Cargo.lock` | `merge.sh` refuses (security trigger) | expected: the user merges (Decisions) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-15 headless: scoped row N as written: M1 the two bugs, M2 the spec and curves, M3 surfaces (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-15 headless: O3 and O4's oracles proposed here and left to the user at the spec escalation, as roadmap R5's Oracle column says (row: Choose, add or reorder rows).
- 2026-10-15 headless: issue buckets [#719], [#728] absorb; [#287], [#94] related (row: Choose, add or reorder rows).
- 2026-10-15 plan critic (fable), applied: Files gain `lib.rs`, `Cargo.lock`, the README (findings 1, 12); `ParamTol` and the constants by role, `approx` dropped (2, 5); `rayon` and `itertools` dropped, one new dependency (3, 17); the rumi-core units made definite, their own item (4); [#719]'s false fail recorded (6); full gate and `cargo fetch` noted (7); 2D and 3D curves (8); the surface type in the crate item (9, 19); the use closure in Ground truth (10); the user merges (11); clippy, rustdoc and the quirk entry (13); proptest generators (14); `Failed`, no new variant (15); truck's API verified (16); acceptance tests folded into the crate item (18, 21).
- 2026-10-15 headless: [#719] keeps the simpler fix with its false fail recorded rather than a third exemption condition (critic finding 6's second option; row: Choose, add or reorder rows).
- 2026-10-15 headless: backlog [#738], [#739] into M1 (review M1 round 1, findings 1 and 2; row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-15 headless: review M1 round 2: 0 blocking, 1 backlog, nothing pulled in. The backlog item is filed as [#740] and left for the user, because it changes E8-01, an approved spec, which is Core. M1 is ticked. The full `scripts/check.sh` is green on 36e1fc4 (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan).
- 2026-10-15 headless: M1 accepted. Every acceptance test has a machine oracle (O1 and O2 are `spec`), and M1 exercised no `proposed` ADR (row: milestone acceptance within the plan).
- 2026-10-15 [#741] (user): approve. The E1-05 spec goes `draft` to `approved`; O3/O4 oracles (truck-geometry 0.5 reference, closed-form circle and cylinder) and `truck-geometry = "0.5.0"` as a `rumi-nurbs` dev-dependency accepted as written.
- 2026-10-15 headless: CR [#742] (stale `crates/rumi-core/README.md:10`, reported by the [#731] worker) accepted, not Core; becomes [#743] in M2 (row: milestone acceptance within the plan).
- 2026-10-15 [#745] (user): accept. CR [#744] (the E1-05 spec's truncated `KNOT_ROUND_OFF` row, reported by the [#732] worker) accepted; becomes [#746] in M2.
- 2026-10-15 headless: review M2 round 1: 3 blocking, filed as CRs [#748], [#749], [#750] and accepted (spec- and invariant-conforming), becoming [#751], [#753], [#752]; backlog finding 6 pulled in as [#754]; findings 4, 5 left as [#755], [#756] (row: milestone acceptance within the plan).
- 2026-10-15 headless: review M2 round 2: 0 blocking, all five carried CRs resolved; backlog findings 1 and 2 pulled in as [#757], [#758] (small, named, in `basis.rs`, which M2 changed), so M2 is not ticked until a later round says 0 blocking with nothing pulled in (row: milestone acceptance within the plan).
- 2026-10-15 headless: review M2 round 3: 0 blocking, all five carried CRs resolved, 1 backlog, nothing pulled in. The backlog finding is filed as [#759] and not pulled in, because the fix it names makes only the order-0 entry of `basis::derivative` at the last knot consistent; orders 1..n need a left-limit design the finding does not give. M2 is ticked. The full `scripts/check.sh` is green on cfa45ca (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan).
- 2026-10-15 headless: M2 accepted. Every acceptance test has a machine oracle: the spec is approved on [#741], and O3 is `reference` truck-geometry and `closed-form` circle (row: milestone acceptance within the plan).
- 2026-10-15 [#761] (user): accept. CR [#760] (O4's truck-geometry 0.5 oracle is wrong for S_uu and S_vv on rational degree-3 surfaces) accepted.
- 2026-10-15 headless: CR [#760] labelled `cr:accepted`; its fix is [#762] in M3, before [#736]. The PR needs the user's `tests-changed-approved` label for `surfaces_match_truck`'s changed comparison (ADR-0011).
- 2026-10-15 headless: review M3 round 1: 2 blocking. Finding 1 is filed as CR [#763] (`NURBS_FD_STEP` makes O4 flaky). It changes an acceptance test's tolerance and an approved spec row, so it goes to the user (row: changing an oracle or acceptance test). Finding 2 is CR [#764] (the surface tests the spec moves are missing): accepted, because it adds what the approved spec requires, and it becomes [#765] (row: Split, CR triage). Backlog findings 3, 6 and 5 are pulled in as [#766], [#767] and [#768]; finding 4 is left as [#769] (row: milestone acceptance within the plan).
- 2026-10-15 [#770] (user): accept. CR [#763] (`NURBS_FD_STEP` = 1e-5 makes O4's `surfaces_match_truck` flaky) accepted.
- 2026-10-15 headless: CR [#763] labelled `cr:accepted`. Its fix is [#771] in M3. It changes O4's step constant, which the PR's `tests-changed-approved` label already has to cover (ADR-0011).
- 2026-10-15 headless: review M3 round 2: 0 blocking, all three carried CRs ([#760], [#763], [#764]) resolved, 2 backlog, nothing pulled in. The findings are filed as [#772] (truck's quirk text still says rational degree 3 only, in `tolerance.rs`, the E1-05 spec and `oracle.rs`) and [#773] (the E1-05 New tests list omits [#771]'s test) and left for the user, because both change E1-05, an approved spec, which is Core. M3 is ticked. There are no CI checks (row: milestone acceptance within the plan).
- 2026-10-15 headless: M3 accepted. Every acceptance test has a machine oracle: O4 is `reference` truck-geometry 0.5 (S_uu, S_vv by a central difference, CR [#760]) and `closed-form` the cylinder patch, approved on [#741] (row: milestone acceptance within the plan).
- 2026-10-15 headless: `CLAUDE.md` commands re-verified on MacMini2: `core.hooksPath` is `.githooks`; `cargo-deny` 0.20.2 and `uv` 0.12.23 present; the Gmsh venv imports `gmsh` 4.15.2; `tools/oracle-calculix/.conda/bin/ccx` present; `rumi tools` lists `mesh`, `inspect` and the rest with their schemas; the `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` binaries and `docs/agent-guide.md` exist; `scripts/check.sh --fast` exists; the full `scripts/check.sh` runs through `scripts/push.sh` on this commit.
- 2026-10-15 headless: plan done: M1, M2 and M3 accepted headless (machine oracles; the spec approved on [#741]); every work item `done`; Status done, roadmap row N done. Backlog left open: [#740], [#755], [#756], [#759], [#769], [#772], [#773].
- 2026-10-15 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts). `merge.sh` is expected to refuse: the PR touches `Cargo.toml` and `Cargo.lock` (Decisions), so the user merges.

[#287]: https://github.com/ELEOptics/rumi/issues/287
[#659]: https://github.com/ELEOptics/rumi/issues/659
[#719]: https://github.com/ELEOptics/rumi/issues/719
[#728]: https://github.com/ELEOptics/rumi/issues/728
[#729]: https://github.com/ELEOptics/rumi/issues/729
[#730]: https://github.com/ELEOptics/rumi/issues/730
[#731]: https://github.com/ELEOptics/rumi/issues/731
[#732]: https://github.com/ELEOptics/rumi/issues/732
[#733]: https://github.com/ELEOptics/rumi/issues/733
[#734]: https://github.com/ELEOptics/rumi/issues/734
[#735]: https://github.com/ELEOptics/rumi/issues/735
[#736]: https://github.com/ELEOptics/rumi/issues/736
[#738]: https://github.com/ELEOptics/rumi/issues/738
[#739]: https://github.com/ELEOptics/rumi/issues/739
[#740]: https://github.com/ELEOptics/rumi/issues/740
[#741]: https://github.com/ELEOptics/rumi/issues/741
[#742]: https://github.com/ELEOptics/rumi/issues/742
[#743]: https://github.com/ELEOptics/rumi/issues/743
[#744]: https://github.com/ELEOptics/rumi/issues/744
[#745]: https://github.com/ELEOptics/rumi/issues/745
[#746]: https://github.com/ELEOptics/rumi/issues/746
[#748]: https://github.com/ELEOptics/rumi/issues/748
[#749]: https://github.com/ELEOptics/rumi/issues/749
[#750]: https://github.com/ELEOptics/rumi/issues/750
[#751]: https://github.com/ELEOptics/rumi/issues/751
[#752]: https://github.com/ELEOptics/rumi/issues/752
[#753]: https://github.com/ELEOptics/rumi/issues/753
[#754]: https://github.com/ELEOptics/rumi/issues/754
[#755]: https://github.com/ELEOptics/rumi/issues/755
[#756]: https://github.com/ELEOptics/rumi/issues/756
[#757]: https://github.com/ELEOptics/rumi/issues/757
[#758]: https://github.com/ELEOptics/rumi/issues/758
[#759]: https://github.com/ELEOptics/rumi/issues/759
[#760]: https://github.com/ELEOptics/rumi/issues/760
[#761]: https://github.com/ELEOptics/rumi/issues/761
[#762]: https://github.com/ELEOptics/rumi/issues/762
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#763]: https://github.com/ELEOptics/rumi/issues/763
[#764]: https://github.com/ELEOptics/rumi/issues/764
[#765]: https://github.com/ELEOptics/rumi/issues/765
[#766]: https://github.com/ELEOptics/rumi/issues/766
[#767]: https://github.com/ELEOptics/rumi/issues/767
[#768]: https://github.com/ELEOptics/rumi/issues/768
[#769]: https://github.com/ELEOptics/rumi/issues/769
[#770]: https://github.com/ELEOptics/rumi/issues/770
[#771]: https://github.com/ELEOptics/rumi/issues/771
[#772]: https://github.com/ELEOptics/rumi/issues/772
[#773]: https://github.com/ELEOptics/rumi/issues/773
