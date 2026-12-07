# rumi-materials

Cited thermo-mechanical records of non-optical materials (mount metals), each constant over a validity
range, looked up by name and temperature (ADR-0020). A convenience for a caller building the per-region
values a solver takes: no solver API takes a material name, rumi holds no glass record (phos-core passes
glass properties by value), and a name is never a key shared with another repo. Plan #186, O7.

## Key types

- `Material { name, e, nu, rho, alpha, k, cp, valid, uncertainty, citation }`: Young's modulus (`Stress`), Poisson's
  ratio (`Ratio`), density (`Density`), CTE (`Cte`), conductivity (`Conductivity`), specific heat
  (`SpecificHeat`), the `ValidRange { min, max }` (`Temperature`, inclusive) the constant values hold over,
  and a citation naming the document, table or figure, and page of every value.
- `Uncertainties { e, nu, rho, alpha, k, cp }`, each an `Uncertainty { rel, basis }`: a relative bound (a
  `Ratio`, not a standard deviation) on how far the record's constant may lie from its source's value
  anywhere in `valid`, and what it is made of (the source's rounding, a reading off a figure, a curve's
  drift over the range). Scatter between lots is in it only when the source gives it and `basis` says so.
- `records() -> &'static [Material]`: every record (roadmap R14: each names its source, range and uncertainty).
- `lookup(name, t) -> Result<Material, Error>`: the record named exactly `name` if `t` lies in its range. The match is
  exact and case-sensitive, whitespace included: `"6061-t6"` and `"6061-T6 "` fail like any unknown name (#201).
  An unknown name fails (`Error::Failed`, `material`) naming it and every known name; a `t` outside the
  range fails naming the material, `t` and the range in K.
- Records (a const table, no file loader): `6061-T6` from MIL-HDBK-5J, valid 273.15 K to 333.15 K. E, ν
  and ρ are Table 3.6.2.0(b1), p. 3-264, converted exactly; α, k and cp are read off Figure 3.6.2.0,
  p. 3-273, at 68 °F. Over the range the figure stays within 4.3% of those values. Each record's rustdoc
  and `citation` give the values, pages and conversions. Its bounds: E 0.5%, ν 1.5%, ρ 0.5% (half the last
  tabulated digit; the handbook gives typical values and no scatter); α 2.5%, k 5.8%, cp 6.7% (one minor
  division of the figure plus the curve's drift over the range).

## Test

`cargo test -p rumi-materials`. `tests/lookup.rs::aluminium_6061_t6_record` (O7) checks 6061-T6 against
MIL-HDBK-5J (Table 3.6.2.0(b1), p. 3-264; Figure 3.6.2.0, p. 3-273). `src/lib.rs::tests`
checks the two errors, that `RECORDS` is well-formed (names unique, each valid range `min <= max`), and
that every record's values are physical (E, ρ, k, cp `> 0`; `0 <= ν < 0.5`; α finite) and its citation
non-empty.
`tests/uncertainty.rs` (R14, row `materials-2`) checks that every record names its source, range and an
uncertainty for each value, and the 6061-T6 bounds against the handbook's digits and grid.
Tolerances: `tests/tolerances.rs`.
