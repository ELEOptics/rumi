# ADR-0046: Cooke recover counts re-pinned after main's AG merge

Status: proposed
Date: 2026-11-19

Plan: #1772 (Delaunay refinement), milestone M2, work item #2305; CR #2300, accepted by the user on #2303.
Changes existing assertions and expected values in `crates/rumi-mesh-tet/tests/refinement.rs`, so the PR needs the
human's `tests-changed-approved` label (ADR-0011).

## Context

Main's plan #2171 (AG) changed the Cooke surface meshes. The plan branch merged `origin/main`, and `recover`'s node
counts on the Cooke solids moved with its input. `cooke_lens_1_is_restored` went red at the merge
(`solid order; left: 804, right: 795`). Only the upstream fixture mesh changed. The refinement did not: `refine` on
Cooke Lens 1 still ends in `NodeCap` after the restoring step, the behaviour CR #1950 asked for.

## Decision

Re-pin the measured values (release build, plan branch at the merge commit 6d41af0):

| Assertion | Old | New |
|---|---|---|
| `cooke_lens_1_is_restored`, `solid order` (Lens 1 nodes) | 795 | 804 |
| `cooke_lens_1_is_restored`, `the faces recover leaves` | 9 | 12 |
| `COOKE` node column, `cooke_lens1` | 795 | 804 |
| `COOKE`, `cooke_lens3` | 582 | 598 |
| `COOKE`, `cooke_image_plane` | 256 | 256 (unchanged) |
| `COOKE`, `cooke_lens2` | 372 | 385 |
| `COOKE`, `cooke_barrel` | 2073 | 2030 |

The oracle comment above `cooke_lens_1_is_restored` said the faces were each "on a near-planar wall quad across two
single-triangle patches of one tag". Measured on the 12 faces: all three corners are boundary nodes, one edge is a
`brep:0` surface edge, one an `opt:0` surface edge, the third interior; the faces are chords across the rim where the
two patches meet, and are not near-planar with their neighbours. The comment is corrected to that.

## Consequences

The counts again pin the fixture the test was written against. Considered and rejected: deriving the counts from
`recover` at run time, which drops that check. The `COOKE` table feeds `fixture_solids_refine`, ignored for #2233, so
its new values are not exercised until #2233.
