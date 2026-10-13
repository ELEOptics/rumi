# rumi-materials

Cited thermo-mechanical records of non-optical materials (mount metals), each constant over a validity
range, looked up by name and temperature (ADR-0020). A convenience for a caller building the per-region
values a solver takes: no solver API takes a material name, rumi holds no glass record (phos-core passes
glass properties by value), and a name is never a key shared with another repo. Plan #186, O7.

## Key types

- `Material { name, e, nu, rho, alpha, k, cp, valid, citation }`: Young's modulus (`Stress`), Poisson's
  ratio (`Ratio`), density (`Density`), CTE (`Cte`), conductivity (`Conductivity`), specific heat
  (`SpecificHeat`), the `ValidRange { min, max }` (`Temperature`, inclusive) the constant values hold over,
  and a citation naming the document, table or figure, and page of every value.
- `lookup(name, t) -> Result<Material, Error>`: the record named exactly `name` if `t` lies in its range. The match is
  exact and case-sensitive, whitespace included: `"6061-t6"` and `"6061-T6 "` fail like any unknown name (#201).
  An unknown name fails (`Error::Failed`, `material`) naming it and every known name; a `t` outside the
  range fails naming the material, `t` and the range in K.
- Records (a const table, no file loader): `6061-T6` from MIL-HDBK-5J, valid 273.15 K to 333.15 K. E, ν
  and ρ are Table 3.6.2.0(b1), p. 3-264, converted exactly; α, k and cp are read off Figure 3.6.2.0,
  p. 3-273, at 68 °F. Over the range the figure stays within 4.3% of those values. Each record's rustdoc
  and `citation` give the values, pages and conversions.

## Test

`cargo test -p rumi-materials`. `tests/lookup.rs::aluminium_6061_t6_record` (O7) checks 6061-T6 against
MIL-HDBK-5J (Table 3.6.2.0(b1), p. 3-264; Figure 3.6.2.0, p. 3-273). `src/lib.rs::tests`
checks the two errors, that `RECORDS` is well-formed (names unique, each valid range `min <= max`), and
that every record's values are physical (E, ρ, k, cp `> 0`; `0 <= ν < 0.5`; α finite) and its citation
non-empty.
Tolerances: `tests/tolerances.rs`.
