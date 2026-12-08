# ADR-0069: Mechanical and thermal records of glasses in rumi-materials

Status: accepted (2026-12-08: the user chose records for four families, optical glasses among them, in the decisions interview on PR #3039)
Date: 2026-12-08

Supersedes ADR-0020 in part: its "rumi holds no glass record". Builds on ADR-0014 (rumi knows no optics)
and ADR-0020 (materials by value). Numbered 0069 as the lane assigned it.

## Context

ADR-0020 made every solver take its material by value, per region, and put cited records of mount metals in
`rumi-materials` as a convenience. It kept glass out: phos-core owns glass records (with their optical
properties) and passes a glass's mechanical and thermal values to rumi by value. On 2026-12-08 the user
asked for records in four families, optical glasses (N-BK7, fused silica) and mirror substrates among them,
with each value cited from a maker's data sheet. A lens or a mirror blank needs E, ν, ρ, α, k and cp in a
thermal-structural run whether or not a caller has phos-core, and those six values are mechanical and
thermal data, not optics.

## Decision

`rumi-materials` may hold a glass as a material record: the same `Material` as any other record (E, ν, ρ, α,
k, cp, a validity range, an uncertainty per value, a citation), and nothing else. A glass record holds no
refractive index, no dn/dT, no stress-optic coefficient and no other optical property; no public name gains
an optics word (a catalogue name such as `N-BK7` is data). A caller still passes every material to a solver
by value, per region: no solver API takes a material name, and a record name is never a key shared with
another repo. The rest of ADR-0020 stands.

## Alternatives

- **Glass properties only by value from phos-core** (ADR-0020 as written): no second home for a glass's
  values. Not kept because a caller of rumi without phos-core (a mount study, an agent through the MCP
  tools, a test) then has no cited glass values at all, and the user asked for them in rumi. A glass's
  record in rumi and phos-core's glass data are not linked by name, so a mismatch between them can only
  differ in values, never pick the wrong record silently.
- **Glass records with their optical properties**: one record per glass for everything. Not kept: it breaks
  ADR-0014, and phos-core already owns those values.

## Consequences

- `crates/rumi-materials/src/glasses.rs` holds `N-BK7` (SCHOTT) and `Corning 7980` (Corning HPFS); mirror
  substrates and mount metals sit beside them.
- phos-core may keep passing its own glass values by value; nothing in rumi reads them, and nothing in
  phos-core needs to change.
- A glass whose values differ between a rumi record and phos-core's catalogue is a difference of sources,
  each cited; which one a caller uses is the caller's choice.
- Revisit if phos-core asks rumi to be the single home of a glass's mechanical values, or if a record type
  for curves or zero-centred bounds (low-expansion glass ceramics) is added.
