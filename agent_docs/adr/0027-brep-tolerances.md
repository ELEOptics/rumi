# ADR-0027: B-rep tolerances: defaults, floors, propagation and trim parameter tolerance

Status: accepted
Date: 2026-10-15

Plan: #774 (row O, "B-rep core"), milestone M1; roadmap item E3-04. Builds on ADR-0003, ADR-0007 (no check makes an
orientation decision: closure and tolerance are distances against entity tolerances) and ADR-0009 (typed units).
Decided by the user in the E1-06 spec escalation.

## Context

`CONVENTIONS.md` already fixes the frame: B-rep entities carry a local `DistTol` (Jackson 1995), `ParamTol` lives in
the parameter space of one curve or surface, defaults live in `rumi-core::tolerance` with a justification each.
What is left open: the default and the floor of an entity's `DistTol`, how tolerances propagate between a vertex, its
edges and their trims, whether a trim has its own 2D `ParamTol` (as ON_Brep's trim tolerances do), and what
construction does with a value below the floor or one a check later shows too small. The checks of O3 (vertex on edge,
pcurve on edge, loop closure) compare distances against these values, so they must be fixed before the code.

## Options

1. **Defaults and floor only; no propagation.** Each entity takes `BREP_DEFAULT` unless the caller sets one; values
   below `BREP_FLOOR` are rejected at construction. Checks use each entity's own value. Simplest; a vertex
   and an edge can disagree, so a closed loop may fail on tolerances the importer never reconciled.
2. **Propagation up (recommended).** An edge's `DistTol` is at least the largest gap to its end vertices, and a vertex's
   at least the gap to every edge ending there; construction widens (never tightens) an entity to the value the
   geometry needs, within a ceiling, and rejects past it with a typed error. Trims carry a 2D `ParamTol` in their
   surface's parameter space, set from the edge's `DistTol` and the surface's local scale at construction
   and only compared against parameter distances. Matches ON_Brep and Jackson; widening is observable.
3. **Global tolerance only.** One `DistTol` for the whole B-rep. Contradicts `CONVENTIONS.md` ("local"); ruled out
   unless the user reopens that.

## Decision

Option 2, accepted by the user on #787 (2026-10-15) with the E1-06 spec's amendment, which follows the user's
2026-10-14 direction that dirty CAD exports are the norm and the import tolerance is adjustable. Constants in
`rumi-core::tolerance`, each with unit, kind and justification: `BREP_DEFAULT` (DistTol, 1e-6 mm, the decade of
`COINCIDENT`, well above the ~1e-12 mm float noise of a NURBS evaluation) for programmatic geometry only, and
`BREP_FLOOR` (DistTol, 1e-9 mm, below which a check is evaluating noise). The ceiling is not a constant: it is a
builder setting (`BrepBuilder::with_ceiling(DistTol)`), default `IMPORT_BOOLEAN` (1e-3 mm = 1 µm, ADR-0025), because
the import tolerance is user-adjustable. Imported entities take the import tolerance, not `BREP_DEFAULT`: the Cooke
exports carry gaps of 1.2-1.6 µm (`12-cad-healing.md`), so a 1e-6 mm import default would flag every real export.
Construction widens an entity within `[BREP_FLOOR, ceiling]`, never tightens, and rejects outside it with a typed
error. A trim's `ParamTol` (u, v) is derived from its edge's `DistTol` and the surface's local scale (E1-06,
"Tolerances"), not a constant. Work item #780 writes the constants.

## Consequences

- Easier: the O3 checks have a defined meaning (distance against the entity's value); import and healing (E3-10) can
  report which tolerance they widened.
- Harder: constructors can fail or change a value; the plan's work item for the constants (#780) waits for the answer.
- Ruled out by option 2: tightening automatically (it hides a defect the checker should show).
- Revisit if a STEP corpus shows models needing more than the default ceiling, or if `ParamTol` derivation proves
  unstable near a surface's singularities (poles of a cylinder cap or sphere).
