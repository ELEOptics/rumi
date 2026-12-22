# ADR-0084: in R11's order, a timeout ranks above a refusal

Status: accepted (2026-12-17, by the user, relayed by the director, on CR [#3343]: "Approve, but I also want to change my
ranking so that a refusal is worse than a timeout. Our priority is high quality meshes."; the `tests-changed-approved`
label for the two assertions below is the user's to put on the PR)
Date: 2026-12-17

## Context

`rumi-mesh-score` (roadmap R11, row AZ) ranks each model's outcome, best first:

- before this ADR: pass, under-bar, checks, refused, over-budget, crashed;
- the committed tier fails when a model's outcome is later in that order than its baseline entry.

That order counted a timeout as worse than a refusal.

**CR [#3343] shows the cost of that order.** Its fix lets nist stc_08 ap242-e3 mesh on the full stack, where it was
refused before:

- the refined mesh is under the user's 15% bar (12.11% of tets under 25 degrees);
- `improve` then runs past the fetched tier's 120 CPU s budget;
- so stc_08 goes from `refused:mesh-tet` to `over-budget`, which the old order ranked lower, although the part now
  meshes.

The user's priority is high-quality meshes. A mesher that refuses has given up on the part; one that runs out of
time is on its way to a mesh, and the time is a separate row (`improve-time`).

## Decision

1. **R11's order** becomes: pass, under-bar, checks, **over-budget, refused**, crashed. `Outcome`'s variants are
   declared in that order, and `Outcome::rank` gives over-budget 3 and refused 4.
2. **Consequences for the regression check:**
   - a model whose baseline entry is `refused` and now runs over budget is no longer a regression;
   - a model whose entry is `over-budget` and is now refused is a regression.
3. **Two assertions change** (ADR-0011):
   - `crates/rumi-mesh-score/tests/regression.rs`, `only_a_later_outcome_regresses`:
     - before: a model refused in the baseline and now over budget is the one regression;
     - after: a model over budget in the baseline and now refused is the one regression, and a model refused in the
       baseline and now over budget is not.
     - Red shown under the old order: the check found `["hang"]`, not `["slow"]`.
   - `crates/rumi-mesh-score/tests/stall.rs`, `a_stalled_improve_ends_inside_the_committed_budget`:
     - before: `entry.outcome.rank() <= Outcome::Refused(String::new()).rank()` ("refused or better");
     - after: `!matches!(entry.outcome, Outcome::OverBudget | Outcome::Crashed(_))`.
     - It accepts the same outcomes as before. Under the new order, the old expression would also have accepted
       `over-budget`, which is the very outcome the test exists to rule out.
   - The oracle line of `regression.rs` states the new order.
4. **The committed baseline** (`fixtures/step/nist/inhouse.baseline.json`) is unchanged. Its entries are outcomes, not
   ranks. Two of them are `over-budget`, ctc_01 rd and ftc_10 rb:
   - ctc_01 rd is over budget today;
   - ftc_10 rb is refused today (`refused:mesh-surf face`, in about 2 s). The old order counted that as a gain; the new
     order counts it as a regression, so the committed tier is red on it from this ADR on.
   - The user chose to keep ftc_10 rb's entry until the model meshes, or at least runs over budget (2026-12-17, relayed by
     the director: "Leave the tier red"). The entry is not lowered to the refusal.

## Alternatives

- **Keep the order and record stc_08's drop:** it ranks a part that meshes below one that refuses, against the user's
  priority.
- **Rank a timeout equal to a refusal:** it hides both directions of change. The user asked for a refusal to be worse.

## Consequences

- On the fetched tier, a model that moves from refused to over-budget is a gain in rank. The first is stc_08 ap242-e3,
  with CR [#3343].
- The committed tier is red on ftc_10 rb until that model meshes or runs over budget (item 4).
- ADR-0076 and ADR-0082 quote the old order as it stood when they were decided. They are records and are not edited.

[#3343]: https://github.com/ELEOptics/rumi/issues/3343
