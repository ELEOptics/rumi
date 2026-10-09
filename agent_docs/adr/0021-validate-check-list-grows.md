# ADR-0021: The M1 mesh.rs tests' check lists grow with M2

Status: accepted
Date: 2026-10-08

## Context

`outward_corner_tet_passes` and `inward_triangle_and_inverted_tet_fail_orientation` in
`crates/rumi-validate/src/mesh.rs` assert `report.ran()` equals the M1 check list
`[Index, Orientation]`. Plan #252 M2 wires more checks into `validate`: conformity and watertightness
(#258), then manifoldness and Euler (#259). Those two assertions then fail though the behaviour they test is
unchanged. ADR-0011 requires an ADR for changing an existing assertion (CR #289, decided `update` on #290).
In the inverted-tet test, tet 1's four faces are untagged, so watertightness would add four violations
and break the `sites` assertion.

## Decision

Both tests assert `report.ran()` equals the full check list in check order:
`[Index, Orientation, Conformity, Watertightness]` after #258, then `Manifoldness` and `Euler` appended
by #259. `inward_triangle_and_inverted_tet_fail_orientation` tags tet 1's four faces, wound outward, in its
setup, so its expected `sites` stay the same two orientation violations. Every orientation and site
expectation keeps its value; only the check list grows. The edits land with #258 and #259, and PR #266
carries the user's `tests-changed-approved` label.

## Consequences

- `validate` keeps reporting every check through one entry point.
- Each later check added to `validate` edits these two assertions again, under the same rule.
- Rejected: `separate` (a second entry point, so `validate` no longer reports every check) and `contains`
  (a weaker assertion that is still an assertion change).
- Revisit if the check list grows often enough that pinning it in tests becomes noise.
