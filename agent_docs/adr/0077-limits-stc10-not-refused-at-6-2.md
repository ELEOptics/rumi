# ADR-0077: `limits.rs` expects stc_10 ap242-e2 not to be refused at E4-07 step 6.2

Status: accepted (2026-12-13, by the user, on CR [#3210] (b): "Not refused at 6.2 (Recommended)"; this ADR records that
decision, CR [#3221])
Date: 2026-12-13

Branch `engines/lane-9` of the engines programme (rumi v1.1), row `facet-recovery`. ADR-0011 says an assertion of a test
on `main` changes only with an ADR and the user's label. This is that ADR, for one assertion of
`crates/rumi-mesh-score/tests/limits.rs`. The `tests-changed-approved` label goes on PR [#3211].

## Context

`limits.rs` (CR [#3185]) runs NIST ctc_04 ap203 and stc_10 ap242-e2 by hand at a twentieth of their diagonals, with a
3,600 s CPU cap each. It asserted that each is refused by the tet stage: ap203 with `NoProgress` on `brep:380` (E4-07's
named limit), and stc_10 in step 6.2, "patch with least triangle ... (tag brep:231) cannot be recovered as one facet".

CR [#3210] amended E4-07 step 6.2. Its cavity takes the tets around a store diagonal inside the missing region, and its
cut is the part of the patch the cavity crosses. A convex half is coned, and a closed half grows around its reflex edges.
With it, stc_10 passes step 6.2. What follows is E4-08's restore, which takes longer than the cap. In a scratch build,
stc_10 was refused there after 9,128 s, with "14 interior faces are not locally Delaunay". That is row
`restore-flatten`'s ground.

The assertion was changed on lane-9 while `limits.rs` was new on the unmerged PR [#3161]. The user's merge of the engines
stack (rumi#3219) then put the test on `main`, so lane-9's change now needs this ADR.

## Decision

`limits.rs` expects stc_10 ap242-e2 not to be a refusal whose detail ends with "cannot be recovered as one facet".

- The 3,600 s cap stays.
- ap203's expectation is unchanged.
- The test keeps its name.

Within the cap, stc_10 now ends over budget (4,868 s wall, lane-9, `limits.rs` by hand in 5,224 s). The assertion does
not name that end, because the next row may move it.

## Alternatives

- **The user's other option on CR [#3210]:** assert E4-08's refusal with a cap of 4 h. Not chosen: it pins a refusal that
  row `restore-flatten` is there to remove, and it makes a hand run of more than two hours.
- **Revert to the old assertion:** the test is `#[ignore]`d, so the gate would pass. Not chosen: the test would then assert
  a refusal that no longer happens.

## Consequences

- Row `restore-flatten` can change stc_10's end within the cap without touching this test, unless stc_10 comes to be
  refused at step 6.2 again.
- The hand run takes about 65 CPU minutes, not 15, because stc_10 now runs to its cap.

[#3161]: https://github.com/ELEOptics/rumi/issues/3161
[#3185]: https://github.com/ELEOptics/rumi/issues/3185
[#3210]: https://github.com/ELEOptics/rumi/issues/3210
[#3211]: https://github.com/ELEOptics/rumi/pull/3211
[#3221]: https://github.com/ELEOptics/rumi/issues/3221
