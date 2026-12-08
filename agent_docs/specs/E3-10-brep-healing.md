# E3-10 ([#1209]): B-rep healing

- Status: approved 2026-10-28 ([#1218]): `vertices`
- Amended: plan [#2664] ([#2786]): `heal` moves a vertex to the midpoint of its farthest pair of edge ends.
- Amended: plan [#2051] ([#2054]): `read` and `read_healed` differ by sewing and vertex moves only, not by a ceiling (ADR-0045); the user approves it on [#2054] (ADR-0012)
- Amended: plan [#1752] ([#1871]): `read_healed` builds with no edge ceiling (ADR-0041); the user approved it on [#1868] (`accept` of CR [#1867]; ADR-0012)
- Source: ADR-0027 (widen, never tighten; the ceiling is a builder setting); spec E3-06 (the STEP reader and its
  `BrepBuilder`); `agent_docs/knowledge/12-cad-healing.md` (measured gaps of the exported Cooke); plan [#1208]. The
  rule is rumi's own: a vertex goes to where its edges end. No OCCT `ShapeFix`, Gmsh or CalculiX source is read
  (ADR-0002).
- Crate: `rumi-brep` (`BrepBuilder::heal`, `Moved`, `HealReport`), `rumi-step` (`read_healed`), `rumi-core`
  (`tolerance::IMPORT_HEAL`). Public entry points:
  - `BrepBuilder::heal(&mut self, heal: DistTol) -> Result<HealReport, BrepError>`
  - `Moved { vertex: u32, before: Point3, after: Point3, distance: Length }`
  - `HealReport { moved: Vec<Moved> }`
  - `rumi_step::read_healed(bytes: &[u8], import: DistTol, heal: DistTol, checker: impl BrepChecker + Clone + 'static) -> Result<HealedModel, Error>`
  - `HealedModel { model: StepModel, reports: Vec<HealReport> }` (one report per solid of `model.solids`, same
    order; each report also carries the `Widened` list `build()` returned, see Outputs)

## Purpose

`build()` widens a vertex or edge to the gap it finds, up to the builder's ceiling, and refuses past it
(`ToleranceAboveCeiling`, ADR-0027). A programmatic caller's ceiling still stops a gap past it; `read` has none (ADR-0045). Healing is
the step before `build()` that closes a gap within a larger heal tolerance by moving the least geometry that
closes it, and reports every change, so a gapped export reaches `rumi-mesh-surf` without silently moving an
optical face. Free-edge sewing (two edges where one belongs) is out of scope.

## Decision: what healing may move

rumi delivers fields on tagged faces (ADR-0014), so a moved optical face changes the fields it delivers. The
options:

| Choice | What moves | Trade-off |
| -- | -- | -- |
| `vertices` (recommended) | A vertex that lies within `heal` of its edges' ends moves to them. No surface, 3D curve or pcurve moves, so no optical face does. A gap healing cannot close by a vertex (an edge off its face) is widened by `build()` and reported, within the ceiling. | Closes a vertex gap exactly; leaves an edge-to-face gap as a tolerance. Moves a point by at most `heal`. |
| `tolerances` | Nothing. A gap is a `Widened` entry only. | No geometry moves; a gap past the ceiling is still refused, so it is `read` at a higher ceiling with a report. |
| `refit` | Vertices as above, plus a 3D curve or pcurve re-fitted onto its face. | Closes edge-to-face gaps; moves a trim of an optical face, and needs a fitting algorithm and its own spec. A CR adds its items. |

Recommended: `vertices`. This spec is written for it; `tolerances` empties `Moved` (the vertex gap is a `Widened`
entry up to a ceiling of `heal`) and `refit` is a new spec section.

## Inputs and preconditions

- A `BrepBuilder` filled by `rumi-step`: vertices with the import tolerance, edges with their 3D curves and
  domains, trims with pcurves, faces and surfaces. `heal` runs before `build()`; ids resolve as `build()` requires
  (a dangling id is the same `BrepError` as in `build()`).
- `heal: DistTol` is the largest vertex move, at least `BREP_FLOOR` (a smaller value is a `BrepError`, as a given
  tolerance is in builder.rs). `rumi_core::tolerance::IMPORT_HEAL` (below) is the library's default.
- Tolerances used, by name: `IMPORT_BOOLEAN` (the import tolerance `gap.py`'s fixtures and `read` use), `IMPORT_HEAL`
  (new), `BREP_DEFAULT` (equality of a moved vertex in tests), `BREP_FLOOR`.

### The heal tolerance constant

`rumi-core::tolerance::IMPORT_HEAL`: distance, **2e-2 mm** (20 um), a ceiling on how far healing moves a vertex.
Justification: above `gap.py`'s 10 um vertex gap (so the fixture heals with margin) and above `IMPORT_COOKE` (2e-3 mm,
which covers the Cooke's measured 1.253 um edge gap), and half of `FACET_SAG` (0.04 mm), so a healed vertex never moves a
facet's chord by more than the sag the mesher already allows. It is a ceiling on a move, not a target: a vertex within the import tolerance of its edges
is not moved (`build()` covers it by widening). The test pins the ordering `IMPORT_COOKE < IMPORT_HEAL < FACET_SAG`.

## Outputs and postconditions

- `heal` moves each vertex whose edges' end points (the end of each incident edge's curve at the end the vertex
  names, evaluated at the edge's domain) all lie within `heal` of each other but not all within the vertex's
  tolerance of the vertex's point: the vertex goes to the midpoint of the farthest pair of those end points (the
  point that minimises the larger distance to the two ends that set the gap; amended by plan #2664, CR #2780: one
  outlier end no longer blocks the move). A vertex whose end points are more than `heal` apart, or whose ends lie
  more than `heal` from the vertex's point, is not moved; `build()` then widens it or refuses it
  (`ToleranceAboveCeiling`) as before.
- A moved vertex **keeps its tolerance** (the import tolerance): healing is a move, not a widening. `build()` then
  widens only what the move left (an edge-to-face gap, a residual end gap).
- No surface, 3D curve, pcurve, trim or edge domain changes. Healing never tightens a tolerance (ADR-0027).
- `HealReport.moved` has one `Moved` per moved vertex, in vertex order: `vertex` its index, `before` and `after` its
  points, `distance` = `|after - before|`, at most `heal`.
- `Widened` is `build()`'s (builder.rs: entity `"vertex"` or `"edge"`, index, `from`, `to`); `build()` still
  returns it as it does now. `read_healed` returns the model and, per solid, the `HealReport` and the `Widened`
  list: `HealReport` carries both (`widened: Vec<Widened>` set by `read_healed` from `build()`).
- Errors: `BrepError` as `build()` for a dangling id; no new variant for "not moved".

### `read_healed` against `read`

`read_healed(bytes, import, heal, checker)` builds each solid with no edge ceiling (spec E3-06's Inputs), not ceiling
`import` (ADR-0041), then calls `heal(heal)` and `build()`. A widening any distance past the declared value reads and
is listed in `widened`; its loop-closure limit is unbounded too (ADR-0037 defines that limit as the ceiling). It
differs from `read(bytes, heal, ..)` in these ways only (ADR-0045: `read` has no ceiling either): a vertex gap is
closed by a move, so the vertex keeps `import` where `read` widens it to the gap; and the report lists what moved.
Neither refuses a widening, and neither joins edges the file does not share; sewing and vertex moves are what healing
adds.

**Pre-pass (CR #1328).** A `LINE` edge is built through its vertices' points (`rumi-step` `geometry.rs`, `line`), so
`heal`, which never moves a 3D curve, cannot close a gap at a line's end. Before it builds the `LINE` edges,
`read_healed` therefore computes each vertex's healed point from its curve-defined (B-spline) edge ends, by the
centroid of those ends (the pre-pass's own rule, unchanged by plan #2664), and builds each `LINE` through the healed points. It then calls `BrepBuilder::heal` and
`build()`. `heal` itself moves a vertex to the midpoint of its farthest pair (Outputs, Algorithm step 4; plan #2664); no 3D curve is moved by `heal`.
Limit: a moved `LINE` must stay on its planar faces, so the pre-pass closes a move along the line, and any other
move is refused as `read` refuses it.

## Algorithm

1. For each vertex, collect the incident edges' end points at that vertex (an edge whose two vertices are the same
   vertex contributes both ends).
2. If the vertex has no edge, or every end point is within the vertex's tolerance of its point, skip.
3. If any two end points are farther apart than `heal`, skip (degenerate: no single point closes them).
4. Else set the vertex's point to the midpoint of the farthest pair of end points. If any end point is farther than `heal` from the
   old point, skip (the move would exceed `heal`). Record `Moved`.
5. `build()` widens what remains (ADR-0027). Edge ends are evaluated through the edge's curve, never moved.

Degenerate cases: a vertex shared by a degenerate (zero-length) edge: its end points coincide, so it is skipped by
step 2 or moves to that point; a periodic or closed edge contributes both its ends to the same vertex; a vertex
with a single incident edge moves to that edge's end exactly.

## Conventions touched

Units: mm. A moved vertex keeps the edge-end-to-vertex convention of spec E3-06: a vertex point is within its
tolerance of each of its edges' ends. Face normals, orientation and tags are untouched.

## Complexity and performance budget

O(vertices + edges): one curve evaluation per edge end. Negligible next to `build()`'s own checks.

## Test plan

- Unit (`builder.rs`): a B-spline-edged cube, one vertex 1e-2 mm off: `heal` moves it by 1e-2 mm within
  `BREP_DEFAULT`, and `build()` succeeds at a 1e-3 mm ceiling with that vertex's tolerance unchanged; a vertex past
  the heal tolerance is not moved and `build()` refuses it. (`oracle: closed-form`)
- Unit (`tolerance.rs`): `IMPORT_COOKE < IMPORT_HEAL < FACET_SAG`. (`oracle: spec`)
- Unit (`topology.rs`): `bspline_cap_step` with a vertex moved 1e-2 mm is refused by `read` and healed by
  `read_healed`. (`oracle: closed-form`)
- Acceptance (plan [#1208] O4, O5, O6): `gap.step` heals with one `Moved` of 10 um and the vertex tolerance at
  `IMPORT_BOOLEAN`; the Cooke heals with no `Moved` past its vertices' own gaps and a `Widened` edge of at least
  1.253e-3 mm; every surface, curve and pcurve equals the unhealed read's; both mesh watertight against OCCT.
- Checkers run: `BrepChecks` on every healed model.
- Corpus impact: none; `read` is unchanged.

## Out of scope

- Sewing free edges (an unsewn shell): next plan, with E1-08's corpus.
- Re-fitting a 3D curve or pcurve onto its face (`refit`), unless the user's answer asks for it.
- An edge-to-face gap larger than the ceiling: refused as before.
- A `rumi` tool, MCP tool or `rumi-jobs` run for healing; the Gmsh path's healing (ADR-0025).
- The constant's code and `heal`'s code: their own items ([#1213], [#1214]).

[#1208]: https://github.com/ELEOptics/rumi/issues/1208
[#1209]: https://github.com/ELEOptics/rumi/issues/1209
[#1213]: https://github.com/ELEOptics/rumi/issues/1213
[#1214]: https://github.com/ELEOptics/rumi/issues/1214
[#1218]: https://github.com/ELEOptics/rumi/issues/1218
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1867]: https://github.com/ELEOptics/rumi/issues/1867
[#1868]: https://github.com/ELEOptics/rumi/issues/1868
[#1871]: https://github.com/ELEOptics/rumi/issues/1871
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2786]: https://github.com/ELEOptics/rumi/issues/2786
[#2051]: https://github.com/ELEOptics/rumi/issues/2051
[#2054]: https://github.com/ELEOptics/rumi/issues/2054
