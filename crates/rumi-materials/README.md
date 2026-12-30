# rumi-materials

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Cited thermo-mechanical records of materials (mount metals, glasses and mirror substrates), each constant
over a validity range, looked up by name and temperature (ADR-0020). A convenience for a caller building the
per-region values a solver takes: no solver API takes a material name, and a name is never a key shared
with another repo. Plan #186, O7. Glass records (user's follow-up of 2026-12-08) hold mechanical and thermal
properties only, never a refractive index, dn/dT or stress-optic coefficient: ADR-0069 supersedes
ADR-0020's "rumi holds no glass record" in part, and a caller still passes every material by value.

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
  and `citation` give the values, pages and conversions. Its bounds: E 0.5%, ν 1.5%, ρ 0.78% (half the last
  tabulated digit, the handbook giving typical values and no scatter, plus 3·α·40 K of drift, ADR-0072); α 2.5%, k 5.8%, cp 6.7% (one minor
  division of the figure plus the curve's drift over the range).
- Records from makers' data sheets (`src/glasses.rs`, `src/mirror_substrates.rs`, `src/mount_metals.rs`; each value with its sheet, edition and URL in the
  record's rustdoc and `citation`). A sheet gives each value once, at one temperature or as a mean over one
  range. The record's range is the range its CTE is the mean over (as the sheet states it); its bound is
  half the last digit, plus the maker's stated accuracy where there is one, plus the spread between two
  editions or sources where there are two, plus a curve's drift over the range where the source gives one.
  A value the sheet gives at one temperature may move across the range by more than its bound when the
  sheet does not say how far; the `basis` says so wherever that is the case.
  - `N-BK7` (SCHOTT data sheet of 01-Dec-2023, TIE-31 of October 2018), 243.15 K to 343.15 K
    (α(−30/+70 °C)): E 82 GPa (bound 2.6%: TIE-31's ±2% plus the digit), ν 0.206, ρ 2510 kg/m³,
    α 7.1e-6 /K, k 1.114 W/(m·K) (10.3%: TIE-31's ±5% at 90 °C plus the 5.3% its Fig. 6 curve rises
    from 243.15 K to the curve's end at 317 K; the change above 317 K is not drawn), cp 858 J/(kg·K).
  - `Corning 7980` (Corning HPFS sheets of February 2014 and 30 September 2003), 278.15 K to 308.15 K
    (mean CTE 5–35 °C): E 73 GPa (1.1%), ν 0.16 (3.1%), ρ 2200 kg/m³, α 0.52e-6 /K (1.0%), k 1.38 W/(m·K)
    (6.2%: 2014 says 1.38, 2003 says 1.30), cp 770 J/(kg·K).
  - `Boostec SiC` (Mersen Boostec® SiC brochure, p. 8, and its expansion and conductivity sheets of
    December 2019), 283.15 K to 303.15 K: E 420 GPa, ν 0.16, ρ 3150 kg/m³, α 2.2e-6 /K (8.0%: the CTE is
    instantaneous and rises 0.5% per kelvin), k 180 W/(m·K) (5.2%), cp 680 J/(kg·K) (3.2%); the curves are
    read off the sheets' vector paths. Over a wider range SiC wants ADR-0065's `Expansion::Curve`, which a
    record cannot hold.
  - `I-220-H` (Materion DS-HPP-611 of 4.9.2024; ν from Materion TB-HPP-319), 298.15 K to 373.15 K (mean
    expansion 25–100 °C): E 290 GPa, ν 0.02 (25%, half its last digit; TB-HPP-319 reports 0.01 to 0.085,
    which the bound does not hold), ρ 1850 kg/m³, α 11.3e-6 /K, k 216 W/(m·K), cp 1950 J/(kg·K) (1.2%: the
    sheet's SI and US columns disagree).
  - `Ti-6Al-4V annealed` (TIMET TMC-0150 Table 2; ATI's Grade 5 sheet of 1/31/2012 for ρ), 273.15 K to
    373.15 K (mean CTE 0–100 °C): E 114.5 GPa, the middle of TIMET's 107–122 GPa "dependent on texture and
    heat treatment" (7.0%), ν 0.31, ρ 4420 kg/m³ (0.55%: ATI's 0.160 lb/in³ is 4.43; it prints 4.47 beside it), α 9.0e-6 /K, k 6.6 W/(m·K) (17%:
    k rises to 10.6 at 315 °C, about 1.1 W/(m·K) by 100 °C on a straight line), cp 580 J/(kg·K) (4.1%).
  - `Invar 36` (Special Metals NILO alloy 36 SMC-031 and Aperam Invar 2012; ν from Ledbetter and Reed,
    J. Phys. Chem. Ref. Data 2, 531, 1973), 293.15 K to 373.15 K (mean CTE 20–100 °C): E 140 GPa (3.6%),
    ν 0.28 (20%: the annealed Fe-36Ni measurements the compilation gathers run from 0.24 to 0.33),
    ρ 8110 kg/m³, α 1.5e-6 /K (3.3%), k 10.0 W/(m·K) (5.5%), cp 510 J/(kg·K) (1.0%, Aperam only). Beyond
    this range Invar wants ADR-0065's `Expansion::Curve` (its mean CTE is 1.3 below 20 °C and 2.0 to 150 °C).
  - `304 annealed` (Cleveland-Cliffs 304/304L product data, May 2021; Atlas Steels' handbook 2021 and DEW 1.4301 as
    second sources; ν from Euro Inox and SCI's *Design Manual for Structural Stainless Steel*, 3rd edition,
    2006), 273.15 K to 373.15 K (CTE and cp over 0–100 °C): E 193 GPa (3.9%: EN 10088-1 says 200), ν 0.3
    (25%: SCI's design value; Cleveland-Cliffs' own E and G imply 0.237 to 0.250), ρ 8030 kg/m³ (2.1%), α 16.9e-6 /K (2.1%), k 16.2 W/(m·K) at 100 °C
    (9.6%: DEW gives 15 at 20 °C), cp 500 J/(kg·K) (1.0%).
- Records a complete `Material` cannot hold (ADR-0073; `Record`, `all_records`, `lookup_record`; `lookup` of their
  names is an error pointing at `lookup_record`). A `Record` holds each value its source gives, `None` for the rest
  with `missing` saying why; asking it for a missing value (`Record::nu()` and the rest) is `Error::Failed`
  (`material`) naming the material, the value and the reason. Every complete `Material` is a `Record` too.
  - `ZERODUR class 2`, `class 1`, `class 0`, `class 0 Special`, `class 0 Extreme` (SCHOTT, 08/2024), 273.15 K to
    323.15 K: α 0 with an absolute bound of the class's band (0.100 to 0.007 ×10⁻⁶ /K, the mean over 0–50 °C);
    E 90.3 GPa, ν 0.24, ρ 2530 kg/m³, k 1.46 W/(m·K), cp 800 J/(kg·K), each to half its last digit.
  - `ULE 7972` (Corning, 16 August 2006), 278.15 K to 308.15 K: α 0 ± 30 ×10⁻⁹ /K over 5–35 °C (a 95% confidence
    band); E 67.6 GPa, ν 0.17, ρ 2210 kg/m³, k 1.31 W/(m·K), cp 767 J/(kg·K).
  - `416` (Ulbrich rev. 6.1.2015, Swiss Steel 2021), 273.15 K to 373.15 K: every value but ν, which no sheet or
    handbook read gives for a martensitic grade.
  - `2216 Gray` (3M, August 2005), 273.15 K to 313.15 K: α 102 ×10⁻⁶ /K and k 0.39 W/(m·K) only; the sheet's shear
    modulus gives neither E nor ν, and its weights per gallon are of the uncured parts.
  - `93-500` (Dow, 2017), 228.15 K to 473.15 K (the sheet's service range; it gives the CTE for no range): ρ 1030
    kg/m³ and α 300 ×10⁻⁶ /K only.
  - No record: Momentive RTV566, whose sheet (HCD-10320, 2015) gives no property of the cured rubber a record
    holds. An adhesive's or elastomer's modulus and expansion change with its cure and through its glass
    transition: a later record of one holds values for one stated cure schedule, and says so.

## Test

`cargo test -p rumi-materials`. `tests/lookup.rs::aluminium_6061_t6_record` (O7) checks 6061-T6 against
MIL-HDBK-5J (Table 3.6.2.0(b1), p. 3-264; Figure 3.6.2.0, p. 3-273). `src/lib.rs::tests`
checks the two errors, that `RECORDS` is well-formed (names unique, each valid range `min <= max`), and
that every record's values are physical (E, ρ, k, cp `> 0`; `0 <= ν < 0.5`; α finite) and its citation
non-empty.
`tests/uncertainty.rs` (R14, row `materials-2`) checks that every record names its source, range and an
uncertainty for each value, and the 6061-T6 bounds against the handbook's digits and grid.
`tests/records.rs` (ADR-0073) checks the records `Material` cannot hold against their sheets, that each holds a
bound for each value and names why each missing one is missing, and that every `Material` is a `Record` unchanged.
`tests/glasses.rs` checks N-BK7 and Corning 7980 against their sheets and that their values lie in the
ranges SCHOTT TIE-31 gives for optical glass.
`tests/mirror_substrates.rs` checks Boostec SiC and I-220-H against their sheets and that their values
lie where light, stiff substrates lie (cp against the Dulong–Petit limit).
`tests/mount_metals.rs` checks Ti-6Al-4V annealed, Invar 36 and 304 annealed against their sources and that
they lie where structural alloys lie.
`tests/record_bounds.rs` checks every bound of those seven records against its sources' digits, as
`tests/uncertainty.rs` checks 6061-T6's.
Tolerances: `tests/tolerances.rs`.
