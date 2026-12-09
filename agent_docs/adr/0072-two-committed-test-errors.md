# ADR-0072: Two errors in committed tests are corrected: 6061-T6's density bound and N-BK7's conductivity temperature

Status: accepted (2026-12-09, by the user: "Fix both", asked whether to fix the two errors the reviews carried, under an
ADR and the `tests-changed-approved` label)
Date: 2026-12-09

Branch `engines/lane` of the engines programme (rumi v1.2). Under ADR-0011 (tests are immutable) a committed test
changes only with an ADR and the user's label; this is that ADR for two changes.

## Context

The reviews of this pull request carried two errors that sit in committed tests:

1. **6061-T6's density bound leaves out its thermal drift.** `crates/rumi-materials/tests/uncertainty.rs` (test
   `aluminium_6061_t6_bounds_come_from_the_handbook`) held the record's density bound to half the last digit of
   MIL-HDBK-5J's 0.098 lb/in³ alone. The value is at 68 °F (20 °C), and the record is valid from 0 °C to 60 °C, so over
   the range the density moves by up to 3·α·40 K = 3 × (12.6e-6 × 1.8) /K × 40 K = 0.27 %, about half the reading bound
   (0.51 %). Every other record's density bound carries that drift (`glasses.rs`, `mirror_substrates.rs`,
   `mount_metals.rs`: "plus 3 alpha ... K for the volume change").
2. **N-BK7's conductivity is at 90 °C, not 20 °C.** A doc comment in `crates/rumi-structural/tests/triplet_run.rs`
   said "lambda (20 C) = 1.114 W/(m K)". SCHOTT TIE-31 (§8) gives N-BK7's λ at 90 °C; the N-BK7 record in
   `crates/rumi-materials/src/glasses.rs` already says so. The test's numbers are unchanged; only the comment was wrong.

## Decision

1. The test's expected density bound becomes `0.0005 / 0.098 + 3 (12.6e-6 x 1.8) 40`, and the 6061-T6 record's bound
   and its basis text take the same term (`crates/rumi-materials/src/lib.rs`). The test was changed first and failed
   against the record, then the record was changed.
2. The comment says "lambda (90 C, SCHOTT TIE-31 section 8)".

No assertion is removed: the density assertion stays, with a larger expected value; the other change is a comment.

## Consequences

- The 6061-T6 record's density bound is 0.78 % (was 0.51 %). Nothing outside `rumi-materials` reads the bounds.
- `tests-changed-approved` is on PR [#3039], applied by the user.

## Alternatives

- **Leave both on the backlog:** the user chose to fix them.
- **Fix the comment only:** offered; not chosen.

[#3039]: https://github.com/ELEOptics/rumi/issues/3039
