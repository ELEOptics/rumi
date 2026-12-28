# ADR-0090: the committed tier gives each model 120 CPU seconds

Status: superseded by ADR-0098 (`cpu_s` is 300). Accepted before that (2026-12-23, by the user, relayed by the director, on CR [#3414]:
"Accept, raise it to 120 s"; the `tests-changed-approved` label is for the one value below)
Date: 2026-12-23

ADR-0011 says an expected value of a test on `main` changes only with an ADR and the label. This is that ADR, for `cpu_s` in
`fixtures/step/nist/inhouse.baseline.json`.

## Context

`crates/rumi-mesh-score/tests/committed.rs` scores the eight committed NIST models in the gate, each in its own process under the
baseline's CPU budget, 90 s. Three must finish inside it: ctc_03 rc, ftc_09 rd and ftc_11 rb.

The thin-wall cap (CR [#3414]) makes ctc_03 rc slower. A CPU second does less on a busy host, so the room left depends on the load:

| ctc_03 rc | `main` | with the cap | room at 90 s | room at 120 s |
| -- | -- | -- | -- | -- |
| alone, load about 9 | 39 CPU s | 43 CPU s | 2.1 times | 2.8 times |
| alone, load 12 to 16 | 54 CPU s | 66 CPU s | 1.4 times | 1.8 times |
| in the tier's test, load 4 to 7 | not run | 50 and 58 s | 1.6 to 1.8 times | 2.1 to 2.4 times |
| three parts at a time, load about 24 | 67 CPU s | 78 CPU s | 1.15 times | 1.5 times |

The test passed at 90 s with the cap, twice in a row on a quiet host (farm job rumi-5e7265f-1222-211908). The farm's hosts are shared,
so the gate also runs on busy ones.

## Decision

1. **`cpu_s` goes from 90 to 120.** Nothing else in the baseline changes: no outcome, no size.
2. **The scorer's own default stays 90 s** (`Options::default`). It is used only when neither a baseline nor `--cpu-s` is given.
3. **Row `graded-surface`'s kill criterion** ("puts a tier model over its CPU budget") was read at 90 s, where it was measured.

## Alternatives

- **Keep 90 s**, as the lane proposed: the test passes, but with 1.15 times the room on the busiest host measured.

## Consequences

- **A slowdown is caught later.** A model that must finish can take a third longer than before without failing the gate.
- **The models that run out the budget cost a third more.** ctc_01 rd, ftc_07 rd and ftc_10 rb did at 90 s. Alone they take at least 180, 375 and 562 CPU s
  with the cap, so they still do at 120 s, and the test, 191 to 194 s before, takes up to about a minute longer (three models run at a time).
- **`stall.rs` no longer proves the stall rule (CR [#3299]), because of the cap, not this budget.** It scores ftc_09 at 16.909 mm, which with the cap
  passes with the rule (55 s) or without it (49 s), inside 90 s either way. `crates/rumi-mesh-inhouse/tests/stall_rule.rs` proves the rule
  instead, by the round `improve` ends at. `stall.rs` still checks that ftc_09 ends inside the budget.

[#3299]: https://github.com/ELEOptics/rumi/issues/3299
[#3414]: https://github.com/ELEOptics/rumi/issues/3414
