# Plan [#2746]: Boundary recovery 2

Status: done 2026-12-03
Branch: `plan/2746-boundary-recovery-2` PR: [#2754] Depends on: none Roadmap: `agent_docs/roadmap.md`, row Boundary-recovery-2
Course check: none — one milestone; the membership item's stop condition (O1 3 of 3, O3 11 of 11) is the first test of production code against the spike. Switch signals: O1 or O3 below 3 of 3 or 11 of 11 with all three parts in; any other `rumi-mesh-tet` test or `r6.rs` red; O3 passes on main with the fix off (kill clause 2); the fix passes fewer of the 11 rotated-STEP settings than main (the spike)

## Problem

`rumi_mesh_tet::recover` ends in `NoProgress` on Cooke solid 4's cone at 3 of 11 chord settings (0.01, 0.0105,
0.011 mm), so ADR-0052 took solid 4 out of the recovery test. The spike on [#2635] found the cause and a fix: a
rounded Steiner point is not exactly in its patch's plane, so recomputing patches each round splits the patch and its
chords become segments that run away. Carrying patch membership across a split ([#1720]), with two changes that make it
work (a patch's own vertices are on its plane in the cavity step; `represent` winds without a `HashMap`-order witness),
recovers all 11 settings, 30 unseen ones, and the solid 4 test. Rechecked on main 15e27522 (AK merged): same 3 failures,
same surfaces bit for bit.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The three surfaces the spike froze recover | given `fixtures/repro/cooke4-0.01.txt`, `-0.0105.txt`, `-0.011.txt` (main 70517c21's surface mesher, bit for bit, sha1 on [#2635]), when `recover` runs with every `opt:` tag protected, then it returns `Ok`, `validate` passes, `replay_patches` accepts it, and a second call returns the same mesh; seen red on main before the fix | property Cheng, Dey and Shewchuk 2012 ch. 5 with `rumi-validate`'s checkers and plan [#1310]'s O3 replay (`tests/surface/mod.rs`) | `recovery.rs::frozen_cooke_4_surfaces_recover` |
| O2 | Cooke solid 4 is back in the recovery test, nothing else changed | given `cooke_solid_4_recovers_under_the_policy`, when its `#[ignore]` is removed, then it passes with no assertion changed; every other `rumi-mesh-tet` test and `rumi-mesh-inhouse`'s `r6.rs` pass unchanged; `scripts/check-immutable.sh` is clean with no `tests-changed-approved` label | property as O1 (the test's own assertions, ADR-0052) | `recovery.rs::cooke_solid_4_recovers_under_the_policy` |
| O3 | Each of [#2630]'s 11 chord settings recovers on the live surface | given Cooke solid 4 meshed by `rumi-mesh-surf` at 0.005, 0.0075, 0.009, 0.0095, 0.01, 0.0105, 0.011, 0.0125, 0.015, 0.02, 0.03 mm, when `recover` runs, then each passes O1's checks | property as O1 | `recovery.rs::cooke_solid_4_recovers_at_eleven_chords` |
| O4 | Spec E4-07 says what `recover` does | spec E4-07 amended and approved by the user on its issue: patch membership carried across a split (6.0, 6.1d), the plane of a carried patch, a patch's own vertices on its plane (6.2), winding from the outline (6.3), `NoProgress` text, 6.2's termination premise, solid 4's exception gone from the test plan ([#2647]), ADR-0005 accepted ([#2696]) | review the user's approval (ADR-0012) | the spec issue |

## Non-goals

- Fixing tilted geometry in this plan. On 18 rotated copies of the 3 failing surfaces the fix gains 3 and breaks 3 that
  pass today ([#2635]); spec E4-07 puts "making a tilted flat face coplanar" and "a new predicate" out of scope, and no
  fixture is tilted. The spike item measures it; a fix it finds comes in only by a CR the user decides (round 2).
- AK's `mesh_solids` accepting a boundary with Steiner points: unchanged, its own row.
- Performance of steps 6.0 to 6.3 ([#1719], [#2249]), the whole-store scans ([#1340]).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#2635] | absorb | O1 to O3; the unignore |
| [#1720] | absorb | the membership item |
| [#2647] | absorb | the spec item |
| [#2696] | absorb | the spec item: E4-07:41 and E4-06:21 still say ADR-0005 is proposed |
| [#1721] | related | zero-area seed in `patch.rs`; not hit here |
| [#1722] | related | cavity expansion absorbing a recovered facet; not hit here |
| [#1723] | related | planarize moving a node off a flat face; not hit here |
| [#1340], [#1341], [#1719], [#2249] | related | performance and duplication; no outcome needs them |

## Constraints and assumptions

- Clean room (ADR-0002): papers only. Si 2015, Shewchuk, Diazzi et al. 2023 as text; never their code, nor TetGen.
- Tests immutable (ADR-0011): no assertion changes; removing ADR-0052's `#[ignore]` is the way back it names.
- No new tolerance (unit offsets are written by bits, `f64::from_bits`), no change to `rumi-predicates`' public API.
- Exact predicates (ADR-0007), with one stated exception the new ADR names (Decisions).
- Plan [#2664] (AI) changes `rumi-mesh-surf`, so the live surfaces of O2 and O3 may change when it merges. O1's frozen
  fixtures keep the red reproducible whatever AI does; O2 and O3 must pass on whichever main this plan merges onto.
- Test time, measured once in the spike (debug, `cooke_solid_4_recovers_under_the_policy` with the fix: 13.8 s):
  the three new tests add roughly 18 such runs, about 4 minutes of test CPU per gate. Accepted, no `#[ignore]`.

## Decisions

- New ADR (the next free number at the item; 0055 is on AL's branch, so 0056 today), `proposed`: a patch is computed
  once at step 6.0 and each half of a split joins its parent's patch; a carried patch's plane is its step-6.0 seed
  triangle's three input nodes, kept in `Patch`; a patch's own vertices are on that plane in step 6.2 by definition (a
  combinatorial rule), every other side and orientation decision stays an exact predicate. It narrows ADR-0007 for
  that one decision and amends ADR-0040's patch definition; neither is edited. The M1 demo gives the verdict; the status
  flips to accepted in the plan-status commit after the user's go.
- ADR-0052: revisited as it says, by the unignore; not edited.
- Core changes: spec E4-07 (steps 6.0, 6.1d, 6.2 and its termination premise, 6.3, the `NoProgress` text, edge cases,
  test plan, header line 41); spec E4-06 line 21 ([#2696]); the new ADR.

## Milestones

### M1: Cooke solid 4 recovers ✅ done 2026-12-03 GitHub: `P2746 M1: Cooke solid 4 recovers`

Demo: `cargo test -p rumi-mesh-tet` and `cargo test -p rumi-mesh-inhouse --test r6`: the frozen surfaces, the 11
settings and solid 4 pass, none ignored, everything else unchanged; `scripts/check-immutable.sh` clean. Proves: O1, O2, O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2747] | O1 to O3 acceptance tests, ignored; the three fixtures; seen red | forced (roadmap exit: frozen surfaces "bit for bit"); the spike's own `n`/`t`/`s` text format as `.txt` in `fixtures/repro/` because `.txt` passes `check-tests-touched.sh` without an `oracle:` line that would break the sha1, and `fixtures/` is what `check-immutable.sh` guards; considered `crates/rumi-mesh-tet/tests/fixtures/*.surf` (unguarded, and the hook demands a comment line) | `fixtures/repro/cooke4-*.txt`, `fixtures/README.md`, `crates/rumi-mesh-tet/tests/surface/mod.rs` (reader), `crates/rumi-mesh-tet/tests/recovery.rs` | the three new tests, `--include-ignored`, red at 0.01, 0.0105, 0.011; sha1 equal to [#2635]'s |  |
| [#2748] | Spike: tilted input, MSW with and without exact Steiner points | one session, scratch clone, no production code; (a) Cooke solid 4 re-meshed from a copy of the STEP with its top placement rotated, at the 11 settings, main against MSW: the regression check on what this plan ships; (b) the same and [#2635]'s 18 rotated surfaces with Steiner points held exactly as `a + t(b - a)` in `BigRational` (`num-rational`, in the workspace); verdict, table and patch on [#2635]; considered (a) only, dropping (b) (the user chose the exact-point spike, round 1) | none (scratch) | stop before the membership item and ask if MSW passes fewer of the 11 rotated-STEP settings than main |  |
| [#2749] | The ADR | forced (`workflow.md`, Plans: an ADR whose premise the code has not tested stays `proposed`); its Docs rule adds the symlink and the nav line | `agent_docs/adr/<next>-patch-membership-across-splits.md`, `dev_docs/adr/` symlink, `zensical.toml` | review | spike |
| [#2750] | [SPEC] Amend E4-07 (and E4-06:21) | forced (`CLAUDE.md`: a `[SPEC]` change is approved on its issue before code, ADR-0012) | `agent_docs/specs/E4-07-boundary-recovery.md`, `agent_docs/specs/E4-06-delaunay-core.md` | review | the ADR |
| [#2768] | Drop E4-07's stale ADR-0005 verdict line (CR [#2767]) | forced (the user: "Drop it here"); one sentence removed, because ADR-0005 is accepted ([#2696]); considered leaving it for `/roadmap` | `agent_docs/specs/E4-07-boundary-recovery.md` | review: `grep 'verdict on ADR-0005'` prints nothing |  |
| [#2770] | [SPEC] E4-07 step 6.3 names `represent`'s facet choice (CR [#2769]) | forced (the user: "Spec it now"; ADR-0012: approved on its issue); the text follows dfce9639's `pick`; considered leaving it to the M1 review | `agent_docs/specs/E4-07-boundary-recovery.md` | review, the user's approval |  |
| [#2751] | `represent` winds from the outline | each triangle wound from its outline edge's direction in the input, and the seeding witness taken outside the patch, because the witness vertex comes in `HashMap` order and with off-plane members both signs are noisy ([#2635]: MS nondeterministic); considered a `BTreeMap` with the first outside witness (the spike's `R`: still a geometric sign near flat) | `crates/rumi-mesh-tet/src/recover.rs` | unit, red on main every run: a hand-built two-triangle patch with a fold, in a store whose witness sees the two facets from opposite sides, each output triangle runs its outline edge in the input's direction; and a store with a tet of four patch vertices, facet count equal to the patch's triangle count | spec |
| [#2752] | A patch's own vertices are on its plane in the cavity step | `side` returns `Zero` for the patch's vertices, against the carried plane, because with membership carried they are the plane by the ADR; considered snapping them (moves nodes, out of scope in E4-07) | `crates/rumi-mesh-tet/src/cavity.rs` | unit: a patch with one vertex one ulp (`f64::from_bits`) off its plane recovers as one facet | spec |
| [#1720] reuse | Patch membership carried across a split | `Patches::split(a, b, m)` updates the triangles, outline and segments in place (each half joins its parent's patch, as `replay_patches` does), replacing the per-round `patches(work)` of `segment.rs:208` and `recover.rs:131`; forced three files (a `patch.rs`-only half is dead code under clippy `-D warnings`); considered recomputing with a tolerance (ADR-0040 is exact) | `crates/rumi-mesh-tet/src/patch.rs`, `src/segment.rs`, `src/recover.rs` | unit: [#1720]'s plane 3x+5y+7z=105 fan quad stays one patch over 199 splits; stop condition: O1 3 of 3 and O3 11 of 11 with `--include-ignored`, fewer is a CR | the two above |
| [#2772] | Patch keeps its seed's plane across splits (CR [#2771]) | `Patch` carries `plane` (the seed's three input nodes), set in `patches()`, kept by `split`; `cavity.rs` builds `Plane.tri` from it instead of `triangles[0]`; forced by spec E4-07 step 6.0 | `crates/rumi-mesh-tet/src/patch.rs`, `src/cavity.rs`, `src/recover.rs` (test literal) | unit: the plane survives a split of the seed; O1 and O3 still pass with `--include-ignored` | [#1720] |
| [#2753] | Unskip O1 to O3, unignore solid 4; README, quirk, ADR verdict text | forced (`workflow.md`, TDD: the last item unskips them); the ADR's Verdict section gets the measurements, the status waits for the demo | `crates/rumi-mesh-tet/tests/recovery.rs` (with its header and `:176` comments naming ADR-0052), `crates/rumi-mesh-tet/README.md`, `agent_docs/knowledge/11-quirks.md`, the ADR | O1 to O3 green, full gate | all above |
| [#2775] | Stale text from review M1 round 1 (CRs [#2773], [#2774]) | forced: the spec header says the approved amendment is approved; `Plane`'s doc names `Patch.plane` | `agent_docs/specs/E4-07-boundary-recovery.md`, `crates/rumi-mesh-tet/src/cavity.rs` | text only; greps empty, fast gate | [#2753] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The fix regresses real tilted input | a solid that recovers today fails | spike (a): fewer of the 11 rotated-STEP settings than main stops the plan before the membership item |
| Exact points fix the tilted cases | a CR: a predicate change (Core) and spec E4-07's Out of scope | the user decides on the CR; the fix for solid 4 ships either way |
| The carried plane (seed's input nodes) differs from what the spike used (the first triangle after splits) | O1 or O3 below the spike's count | the membership item's stop condition re-runs them before it is done |
| Membership alone breaks 0.005, 0.0125 and 0.03 (spike) | a red gate between commits | order: winding and side first (each a no-op while patches are exactly coplanar), membership last |
| AI changes the live surface before this merges | O2 or O3 red, or O3 green with the fix off | O1 keeps the defect pinned; either goes to the kill row |

## Change log

- 2026-12-02 draft (planner): from spike [#2635] and the row note.
- 2026-12-02 round 1 (user): issue buckets confirmed (absorb [#2635], [#1720], [#2647], [#2696]); tilted geometry: an exact-point spike first; a new ADR, proposed, accepted at the M1 demo; fixtures as plain text (place moved to `fixtures/repro/` by the critique, finding 3).
- 2026-12-02 round 2 (user): the spike gives a verdict, the plan ships the solid 4 fix regardless, a tilted fix joins only by a CR; the spike measures both the rotated surfaces and a rotated STEP.
- 2026-12-02 critique (general-purpose, fable): 1 to 8, 10 to 16 accepted; 9 rejected in part: the exact-point half stays (the user chose it, round 1), the rotated-STEP half gains a stop rule. Finding 5 (the ADR-0007 exception) goes to the approval.
- 2026-12-02 approved (user), the ADR-0007 exception of Decisions included.
- 2026-12-02 spike [#2748] stop (user): go on with MSW. Its stop rule fired: on 6 rotated STEPs at the 11 settings MSW passes 41 of 66, main 42 (rot4 4 to 0, rot6 9 to 5); unrotated solid 4 main 8, MSW 11; exact Steiner points 27 of 66 on tilted input, so no CR for them. Record on [#2635]; the regression kept as backlog [#2766].
- 2026-12-02 spec E4-07 amendment ([#2750], e9767805) approved (user) on its issue.
- 2026-12-02 CR [#2767] (user): Drop it here. E4-07's stale "verdict on ADR-0005 stays with row Volume mesher" goes, as work item [#2768].
- 2026-12-02 CR [#2769] (user): Spec it now. Step 6.3 names `represent`'s nearest-facet choice and its tie-break (dfce9639), as [SPEC] work item [#2770].
- 2026-12-02 course check M1 triggered (user): continue. The reviewer (two passes) recommended continue: the rotated-STEP signal fired at the spike and was answered; O1 and O3 are tested at [#1720]; the two CRs are spec wording.
- 2026-12-02 CR [#2771] (orchestrator): accepted. The cavity plane was `triangles[0]`, which a split of the seed moves onto a rounded Steiner node; spec E4-07 step 6.0 says the seed's input nodes. Work item [#2772], before [#2753].
- 2026-12-02 review M1 round 1: 2 blocking, both stale text. CR [#2773] (user): Accept (spec E4-07 header). CR [#2774] (orchestrator): accepted (`cavity.rs` `Plane` doc). One item [#2775].
- 2026-12-03 review M1 round 2: 0 blocking, all five CRs resolved. M1 demo (user): go; ADR-0056 accepted.
- 2026-12-03 catch-up merge of main (5e2227f8; quirks and `zensical.toml` both-sides appends, roadmap by rule); review M1 round 3: 0 blocking. `CLAUDE.md` commands re-verified (every script and path it names exists). Plan done.

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1340]: https://github.com/ELEOptics/rumi/issues/1340
[#1341]: https://github.com/ELEOptics/rumi/issues/1341
[#1719]: https://github.com/ELEOptics/rumi/issues/1719
[#1720]: https://github.com/ELEOptics/rumi/issues/1720
[#1721]: https://github.com/ELEOptics/rumi/issues/1721
[#1722]: https://github.com/ELEOptics/rumi/issues/1722
[#1723]: https://github.com/ELEOptics/rumi/issues/1723
[#2249]: https://github.com/ELEOptics/rumi/issues/2249
[#2630]: https://github.com/ELEOptics/rumi/issues/2630
[#2635]: https://github.com/ELEOptics/rumi/issues/2635
[#2647]: https://github.com/ELEOptics/rumi/issues/2647
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2696]: https://github.com/ELEOptics/rumi/issues/2696
[#2746]: https://github.com/ELEOptics/rumi/issues/2746
[#2747]: https://github.com/ELEOptics/rumi/issues/2747
[#2748]: https://github.com/ELEOptics/rumi/issues/2748
[#2749]: https://github.com/ELEOptics/rumi/issues/2749
[#2750]: https://github.com/ELEOptics/rumi/issues/2750
[#2751]: https://github.com/ELEOptics/rumi/issues/2751
[#2752]: https://github.com/ELEOptics/rumi/issues/2752
[#2753]: https://github.com/ELEOptics/rumi/issues/2753
[#2754]: https://github.com/ELEOptics/rumi/issues/2754
[#2766]: https://github.com/ELEOptics/rumi/issues/2766
[#2767]: https://github.com/ELEOptics/rumi/issues/2767
[#2768]: https://github.com/ELEOptics/rumi/issues/2768
[#2769]: https://github.com/ELEOptics/rumi/issues/2769
[#2770]: https://github.com/ELEOptics/rumi/issues/2770
[#2771]: https://github.com/ELEOptics/rumi/issues/2771
[#2772]: https://github.com/ELEOptics/rumi/issues/2772
[#2773]: https://github.com/ELEOptics/rumi/issues/2773
[#2774]: https://github.com/ELEOptics/rumi/issues/2774
[#2775]: https://github.com/ELEOptics/rumi/issues/2775
