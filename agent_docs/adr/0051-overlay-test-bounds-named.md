# ADR-0051: The overlay tests' inline epsilons become named bounds

Status: accepted (the user, 2026-11-30, on [#2571]). The edit changes existing assertions, so PR [#2492] needs the human's `tests-changed-approved` label (ADR-0011); the label is the user's to add.
Date: 2026-11-30

Plan: [#2470] (volume mesher), milestone M1, work item [#2582] (CR [#2554]). Changes existing assertions in
`crates/rumi-mesh-inhouse/src/interface.rs` and `crates/rumi-core/src/tolerance.rs`.

## Context

`CLAUDE.md` forbids inline epsilons in code and tests: tolerances live in `rumi-core::tolerance`. Four assertions in
`interface.rs`'s tests carry a bare `1e-9` (mm^2), and `close` in `volume_mesher_constants_have_their_unit_and_range`
a bare `1e-12` (rad).

## Decision

| Assertion | Old | New |
| -- | -- | -- |
| `interface.rs` `identical_faces_share_triangles`, shared total | `(total - 100.0).abs() < 1e-9` | `(total - 100.0).abs() < OVERLAY_TEST_AREA_ABS` |
| `nested_annuli_cover_each_face_once`, face a's area | `(face_area(..) - 128.0).abs() < 1e-9` | `... < OVERLAY_TEST_AREA_ABS` |
| same, face b's area | `(face_area(..) - 60.0).abs() < 1e-9` | `... < OVERLAY_TEST_AREA_ABS` |
| same, shared area | `(shared - 48.0).abs() < 1e-9` | `(shared - 48.0).abs() < OVERLAY_TEST_AREA_ABS` |
| `volume_mesher_constants_have_their_unit_and_range`, `close` | `(a - b).abs() < 1e-12` | `(a - b).abs() < CONSTANT_ANGLE_CLOSE.radians()` |

`OVERLAY_TEST_AREA_ABS` is 1e-9 mm^2 and `CONSTANT_ANGLE_CLOSE` is 1e-12 rad, each with a unit, kind and
justification in `tolerance.rs`. `overlay_test_bounds_keep_their_literals` in `tolerance.rs` asserts both equal the old literals.

## Consequences

- No bound changes: nothing is loosened or tightened, which is what the user's accept rests on.
- Considered and rejected: `coincident() * SIDE_MM` as the area bound. It is 12 000 times looser than 1e-9.

[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2492]: https://github.com/ELEOptics/rumi/pull/2492
[#2554]: https://github.com/ELEOptics/rumi/issues/2554
[#2571]: https://github.com/ELEOptics/rumi/issues/2571
[#2582]: https://github.com/ELEOptics/rumi/issues/2582
