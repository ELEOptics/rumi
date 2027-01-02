# ADR-0037: The import ceiling is the wider of the caller's tolerance and the file's declared uncertainty

Status: accepted
Date: 2026-11-03

Plan: #1569 (Reader coverage 2), milestone M1; spec E3-06 as amended (#1573). The user chose the option on #1570
(`uncertainty`); the gaps below are measured, so it is accepted with the spec.

## Context

Eight of the 33 NIST files first refuse as `PcurveFit`: their edge curves lie off their face's surface by 1.1e-3 to
1.9e-2 mm, above the 1e-3 mm edge tolerance (`IMPORT_BOOLEAN`) and within the uncertainty the file declares in its
`UNCERTAINTY_MEASURE_WITH_UNIT` (0.0508 mm for CTC 1 rd). No fit converges, because the edge is not on the surface.
Spec E3-06 never used the declared value ("a CAD kernel's confusion value is not the part's accuracy"), and ADR-0027
makes the ceiling a `BrepBuilder` setting that widens an edge's tolerance to the distance it measures, within it.

## Decision

`rumi_step::read` and `read_healed` build with the ceiling `max(tolerance, u)`, `u` the declared uncertainty of the
solid's own representation context, converted to mm by that context's length unit. A pcurve fit is measured against
the projections of the edge's points onto the surface; an edge farther from its surface than the edge tolerance and
within the ceiling is widened to that distance by `build()`'s existing edge-to-face widening, and one beyond the
ceiling is `PcurveFit`. The signatures are unchanged and the value stays unreported. No new tolerance constant.

## Consequences

- Eight files read that refused; a file declaring a coarse value (0.1 mm) reads with edges that wide, visible on the
  `Brep`'s edge tolerances. The declared value is the file's own claim, not a measurement.
- Files that declare 1e-7 mm (Onshape, the Cooke) read exactly as before; a context with no uncertainty leaves the
  ceiling the caller's.
- `read`'s result changes for files declaring an uncertainty coarser than the caller's tolerance; phos-core calls it
  with `IMPORT_BOOLEAN` on Onshape exports, which declare 1e-7 mm: no change there.
- Revisit if a consumer needs the value (then it is reported), or if a dirty file reads that healing should refuse.
