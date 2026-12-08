# ADR-0020: Materials by value

Status: accepted; superseded in part by ADR-0069 (rumi may hold a glass's mechanical and thermal properties as a material record)
Date: 2026-10-06

Plan: [#186], milestone M4, outcome O7. Answers the roadmap's OQ-10. Accepted with the user's answer
`byvalue` on [#187]. Builds on ADR-0009 (typed boundaries) and ADR-0014 (phos-core builds STOP on rumi and
owns everything optical).

## Context

rumi's solvers need thermo-mechanical properties (E, ν, ρ, α, k, cp) per region; phos-core holds glass
records with optical properties (n, dn/dT) and, for some glasses, mechanical ones too (its `Mechanical`, read
from the AGF `ED` and `MD` lines). OQ-10's adopted default keyed both repos by the same material name, flagged
for review before E2-03: a name is a brittle cross-repo interface (catalog spellings such as N-BK7 / NBK7,
vendor equivalents, renames, catalog versions, temperature ranges), and every one of those mismatches fails
silently. E2-03 as written also asked that every phos-core catalog glass resolve in rumi, which the catalogs
cannot meet: few glasses carry E, ν, k and cp (Schott's `MD` lines only). The barrel, spacers and ring of the
lens assembly (OQ-8) need a cited home for their metal's properties now.

## Decision

Every solver API takes material properties by value, per region, as `rumi_thermal::run_steady_*` (a
conductivity per region) and `rumi_structural::run_static` (an `ElasticMaterial` per region) already do. No
solver API takes a material name. phos-core owns glass records and passes their properties by value to rumi;
rumi holds no glass record. `rumi-materials` holds cited records of non-optical materials (metals and other
mount materials), each with a validity range and a citation, looked up by name and temperature as a
convenience for a caller building those values. A name is never a key shared with another repo: an unknown
name, or a temperature outside the record's range, is an error naming the material.

## Alternatives

- The adopted default, one shared name key across rumi and phos-core: the silent failures above.
- A stable id (catalog, name, catalog version) with an explicit mapping table: exact, but it needs a table for
  every phos-core catalog glass, which phos-core already keys itself, and a paired change in both repos for
  each catalog update.
- phos-core supplying the full record: this decision, restricted to glass. Metals have no phos-core record,
  so rumi keeps those.

## Consequences

- No cross-repo material key, so no catalog spelling, vendor or version mismatch can pick the wrong record.
  A glass without mechanical data is phos-core's to report, before rumi is called.
- E2-03 shrinks: no glass records in rumi and no "every catalog glass resolves" test; the roadmap's
  "E / R3" kill criterion goes with it. Row E's exit reads "6061-T6 looks up its cited record (O7)".
- Callers of a solver build the per-region map themselves; `rumi_mesh::per_region` (plan [#186], O7) is to
  check that every region of the mesh has a value and name every one missing.
- No file loader for now: the seed set is a cited const table in `rumi-materials`, grown when an assembly
  needs a material.
- Revisit when a material needs temperature-dependent properties (one constant record per validity range
  today), or when phos-core asks rumi to hold glass records.

[#186]: https://github.com/ELEOptics/rumi/issues/186
[#187]: https://github.com/ELEOptics/rumi/issues/187
