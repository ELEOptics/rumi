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
- `lookup(name, t) -> Result<Material, Error>`: not implemented yet, always `Error::NotImplemented`; the
  records and their errors arrive with #201.

## Test
`cargo test -p rumi-materials`. `tests/lookup.rs::aluminium_6061_t6_record` (O7) checks 6061-T6 against
MIL-HDBK-5J (Table 3.6.2.0(b1), p. 3-264; Figure 3.6.2.0, p. 3-273); it is ignored until #202. Tolerances:
`tests/tolerances.rs`.
