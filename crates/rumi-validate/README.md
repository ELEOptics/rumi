# rumi-validate

Invariant checkers (E2-05, E4-02). May depend on any data crate; no data crate depends on it except in
`dev-dependencies` (`README.md`, Rules).

## Key types
- `trait Validate { fn validate(&self) -> Report; }`: runs every check a structure has. Implemented for
  `rumi_mesh::VolumeMesh` (`src/mesh.rs`): the index check (every tet and triangle index within `nodes`,
  `regions` parallel to `tets`; a failure stops the other checks), then orientation (every tet
  `rumi_predicates::orient3d` `Positive`; every boundary triangle owned by exactly one tet wound outward, i.e.
  that tet's fourth node `Negative` against it). A mesh with no tets runs no check. A tagged triangle with no
  owning tet, or two, is left to watertightness (M2 of plan #252).
- `Report`: the checks that ran (`ran()`, in order) and their violations (`violations()`). `is_pass()` is
  true only when at least one check ran and none found a violation: a report from no check is not a pass
  (No fake numbers). Displays as `no check ran`, `ran index, orientation; no violation`, or each violation.
- `Check`: one invariant check (`Index`, `Orientation`), displayed lower-case (`orientation`).
- `Violation { check, site, why }`, `Site` (`Node`, `Tet`, `Face { tag, triangle }`): displayed as
  `orientation: face "gmsh:1" triangle 0 is wound inward`.

## Test
`cargo test -p rumi-validate`. The fixture-mesh acceptance tests are in
`crates/rumi-mesh-gmsh/tests/validated_meshes.rs` (they mesh with Gmsh).
