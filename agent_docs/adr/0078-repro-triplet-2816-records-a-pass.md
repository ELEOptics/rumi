# ADR-0078: the repro triplet-2816 records that it meshes after E4-08 step 1's split rounds

Status: accepted (2026-12-14, by the user: "Record it as a pass (Recommended)", relayed by the director; row
`restore-flatten`, CR [#3223]; the `tests-changed-approved` label goes on lane-10's PR)
Date: 2026-12-14

Branch `engines/lane-10` of the engines programme (rumi v1.1), row `restore-flatten`. ADR-0011 says an expected value
of a test on `main` changes only with an ADR and the user's label. This is that ADR, for one record that
`crates/rumi-mesh-score/tests/repro.rs` reads: `fixtures/repro/triplet-2816.repro.json`.

## Context

`repro.rs` (row AZ, R11) meshes each committed repro's surface dump alone at its source's size, in a child process with
300 CPU s, and asserts the outcome kind and the detail's words that its record names. triplet-2816 (#2816) is the
barrel of `step/triplet.step` cut to one solid. Its record says `refused:mesh-tet`, "interior faces are not locally
Delaunay": E4-08 step 1's restoring step left 4 faces.

CR [#3223] (the user's "(A') split and recover (Recommended)" and "Amend E4-09 with (A') (Recommended)", 2026-12-14)
added split rounds to that step. The in-house mesher now recovers with `recover_split`, and its boundary check accepts
the reported split points on unbonded faces. Measured on lane-10 (release, Apple M-series, 2026-12-14):

| model | before (as recorded on #2816, `fixtures/README.md`) | after (lane-10: `recover_split` wired, and the frozen driver's new-face test) |
| -- | -- | -- |
| `repro/triplet-2816.txt` at 5 mm | refused:mesh-tet, 4 faces | pass, 12.2 s, 7,192 nodes, 26,296 tets, min dihedral 0.395 rad (22.7 deg), max aspect 31.6 |
| `step/triplet.step` at 5 mm (the source) | refused:mesh-tet | pass, 21.0 s, 10,757 nodes, 42,498 tets, min dihedral 0.373 rad (21.4 deg), max aspect 21.7 |

`recover_split` takes 3 points in 2 rounds on the dump (`crates/rumi-mesh-tet/tests/split_rounds.rs`). The frozen driver's new-face test (CR [#3223], the
user's "Add the refusal (Recommended)", 2026-12-14) refuses 72 points on the dump and 62 on the whole triplet; without
it both pass in release, but the refined mesh is not constrained Delaunay (spec E4-09's debug check panics in the dev
profile), so the numbers above are the ones with it. Without it they were 23.5 deg and 19.1 (the dump), 22.7 deg and
21.7 (the triplet).

## Decision

`triplet-2816.repro.json` records `"kind": "pass"` and `"detail": ""` (the empty words that every detail holds). The
STEP file, the dump, their sha1 in `fixtures/README.md` and `repro.rs` are unchanged. The README's row gains a line: the
repro meshes from row `restore-flatten` (CR [#3223], this ADR).

So the repro stays a regression guard: if a later change makes the restoring step leave faces on it again, `repro.rs`
fails.

## Alternatives

- **Retire the repro (delete its three files and README row).** Not chosen. `records()` asserts at least one record, and
  this is the only one, so `repro.rs` would fail. It would also lose the only small committed case of the split rounds
  at the mesher's level.
- **Shrink a new repro from what still fails and swap it in.** Not chosen now. No committed or fetched part is known to
  fail at the restoring step after (A'). The over-budget parts (stc_08) fail later, in `improve`, and are row
  `graded-size`'s ground. A repro of that kind can be added when that row starts, beside this one.
- **Record `over-budget`, or a refusal later in the pipeline.** Not true: it passes.

## Consequences

- `repro.rs`'s name and doc, "each committed repro fails as its source did", now holds only if the source also passes
  (it does: the whole triplet at 5 mm passes too, above). R11's "fails" then reads as "ends as its source does".
- R11's committed repros check the outcome, which is now a pass. The quality numbers above are not asserted. R6's bar is
  the score's own check (`pass`, not `under-bar`).

[#3223]: https://github.com/ELEOptics/rumi/issues/3223
