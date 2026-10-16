# ADR-0027: B-rep tolerances: defaults, floors, propagation and trim parameter tolerance

Status: proposed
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

Recommended: option 2. Constants in `rumi-core::tolerance`, each with unit, kind and justification:
`BREP_DEFAULT` (DistTol, 1e-6 mm, the same decade as `COINCIDENT`: a CAD export in mm with 16 digits is good to far
better, and it must sit above float noise of a NURBS evaluation, ~1e-12 mm), `BREP_FLOOR` (DistTol, 1e-9 mm, below which a check
is evaluating noise), `BREP_CEILING` (DistTol, 1e-3 mm, `rumi-core::tolerance::IMPORT_BOOLEAN`, the CAD healing import tolerance, ADR-0025;
beyond it the model needs healing, not a wider tolerance), and a trim `ParamTol` derived, not a constant. The numeric values are
proposals: work item #780, which writes the constants, gets them from the user's approved spec and states
the measured basis. Construction widens within `[BREP_FLOOR, BREP_CEILING]`, rejects outside it. The
user decides in the E1-06 spec escalation; this ADR stays `proposed` until then.

## Consequences

- Easier: the O3 checks have a defined meaning (distance against the entity's value); import and healing (E3-10) can
  report which tolerance they widened.
- Harder: constructors can fail or change a value; the plan's work item for the constants (#780) waits for the answer.
- Ruled out by option 2: tightening automatically (it hides a defect the checker should show).
- Revisit if a STEP corpus shows models needing more than `BREP_CEILING`, or if `ParamTol` derivation proves
  unstable near a surface's singularities (poles of a cylinder cap or sphere).
