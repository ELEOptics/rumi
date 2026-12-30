# ADR-0073: Material records the complete `Material` cannot hold: values missing, or an expansion given as a band

Status: accepted (2026-12-09, by the user, two answers of the interview on the PR's open questions: "Absolute bound on
α" for Zerodur and ULE, and "Partial records" for stainless 416, 3M 2216 and the RTV silicones)
Date: 2026-12-09

Branch `engines/lane` of the engines programme (rumi v1.2, roadmap row `materials-2`, R14). Builds on ADR-0020
(materials by value) and ADR-0069 (glass records). Changes no existing test (ADR-0011).

## Context

`rumi-materials` holds a \[`Material`\] only when its sources give every value (E, ν, ρ, α, k, cp) with a relative
bound on each (R14: "every record names its source, its validity range and an uncertainty for each value";
`tests/uncertainty.rs` holds every record's bound above zero and below one). Two kinds of material the lane was asked
for have no such record (`crates/rumi-materials/README.md`, "No record";
`agent_docs/knowledge/07-references.md`):

- **A band about zero.** SCHOTT gives ZERODUR's mean CTE as 0 ± a class bound, Corning ULE 7972's as 0 ± 30 ppb/K. A
  fraction of zero bounds nothing, and α = 0 with a relative bound would claim the coefficient exact.
- **Values no source gives.** No maker's sheet or handbook read gives stainless 416's Poisson's ratio (a martensitic
  grade); the adhesive and elastomer sheets give no E, ν or cp.

## Decision

1. **A new type, `Record`**, beside `Material` (`crates/rumi-materials/src/record.rs`): each value an `Option`, each
   bound an `Option` beside it, a `missing` text saying why each missing value is missing, and the citation. Its
   accessors (`Record::e()` and the rest) return the value or `Error::Failed` (`material`) naming the material, the
   value and the reason: a caller that needs a value the record lacks is refused, naming it.
2. **α's bound is a `CteBound`**: `Relative(Uncertainty)`, as every `Material`'s, or `Absolute { bound: Cte, basis }`,
   the half-width of the source's band.
3. **`Material`, `records()` and `lookup` are unchanged** for the complete records, so no caller and no test changes.
   `lookup` of a partial or band record's name is an error that names it and points at `lookup_record`.
   `all_records()` and `lookup_record` cover every record, each complete `Material` converted (`From<&Material>`).
4. **A partial record holds only values a source gives**, each with the bound its complete twin would have (half the
   last digit, the maker's stated accuracy, the spread between sources), and no value is estimated to fill a gap.

## Consequences

- A caller wanting a complete record for ZERODUR or ULE gets one from `lookup_record`; its `alpha` is the band's centre
  (zero) with an `Absolute` bound.
- Nine records: ZERODUR's five expansion classes and ULE 7972 (complete, α a band), 416 (no ν), 2216 Gray (α and
  k only) and 93-500 (ρ and α only; its range is the sheet's service range, since the sheet gives its CTE for no
  range). Momentive RTV566 has none: its sheet gives no property of the cured rubber. Each value re-read from its
  sheet on 2026-12-09 (`agent_docs/knowledge/07-references.md`).
- ULE's band is a 95% confidence bound, not a hard limit; its `basis` says so.
- New tests only: `crates/rumi-materials/tests/records.rs`.

## Alternatives

- **Make `Material`'s fields optional:** every caller and every existing test changes (ADR-0011); considered and not
  taken, since a second type holds the same answers with none changed.
- **Leave the materials out:** the user chose the records.
