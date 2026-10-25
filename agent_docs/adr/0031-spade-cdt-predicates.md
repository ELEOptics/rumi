# ADR-0031: The per-face CDT uses spade's internal predicates

Status: accepted
Date: 2026-10-24

Plan: #1077 (Surface mesher), milestone M2; spec E4-05. Accepted at M2's demo
(#1135, see Verdict).

## Context

ADR-0007 says every topological decision goes through `rumi-predicates` (orientation, in-circle, intersection side).
The surface mesher triangulates each face in its parameter plane with `spade`'s constrained Delaunay triangulation
(MIT OR Apache-2.0, already `spade = "2"` in `[workspace.dependencies]`). spade decides orientation and in-circle
internally, through the `robust` crate (Shewchuk's adaptive predicates), and offers no hook to replace them.
`rumi-predicates` wraps the same `robust` crate, so the two agree on every input.

## Decision

The CDT's own orientation and in-circle decisions are spade's. Every decision rumi makes itself goes through
`rumi-predicates`: whether a point is inside a trim, whether a node lies on an edge, the orientation of a loop, and
the per-shell signed volume in `rumi-validate`. spade gets only finite `f64` uv points, never a NaN or an infinity
(the mesher refuses those first, `Error::Failed`).

## Alternatives

- Our own CDT on `rumi-predicates`: months of work for the same predicate kernel, and Triangle, the usual reference,
  is off limits (ADR-0016, ADR-0002).
- Wrapping spade's input in exact arithmetic ourselves: spade already is exact for its decisions; the wrapper would
  add nothing.

## Consequences

- No hand-written CDT, and the refinement classification (`refine` with `exclude_outer_faces`) comes with it.
- `lint-predicates.sh` must not flag `rumi-mesh-surf`'s calls into spade; rumi's own comparisons in that crate still
  pass the lint.
- A spade release that changes its predicates is a dependency update, reviewed as one (`Cargo.lock`).
- Revisit if spade's predicates are shown to disagree with `rumi-predicates` on any input, or if a face needs a
  decision spade does not expose.

## Verdict

M2 of plan #1077 tested the decision on the bar (`fixtures/step/bar.step`): every face triangulates through spade's
constrained `refine` in uv with its constraint edges kept, and the solid (6 faces, 8 nodes, 12 triangles) passes
`Check::SURFACE` (`crates/rumi-mesh-surf/tests/fixtures.rs`, `bar_is_watertight_and_exact`). rumi's own decisions in
the crate go through `rumi-predicates`, and `lint-predicates.sh` passes. Go (user, #1135).

Decision as built: unchanged.
