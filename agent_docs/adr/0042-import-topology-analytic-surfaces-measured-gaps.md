# ADR-0042: The import takes topology from the file, keeps analytic surfaces in their own parameters, and measures gaps instead of refusing on them

Status: proposed
Date: 2026-11-11

No plan yet: drafted at the user's request after a review of the roadmap's reader rows (Y, Z, AA, AC) on 2026-11-11.
Would supersede in part ADR-0003 (every trim a fitted pcurve over a NURBS patch), ADR-0027 (the builder's ceiling as
`read`'s refusal), and ADR-0037 and ADR-0041 (`read`'s declared ceiling). A spike ADR: it is accepted or dropped on
the spike's numbers, and nothing in it is built before then.

## Context

Four rows have extended the reader case by case: 1 of 32 NIST models matched after X, 15 after Z, 24 after AA, and
AC's bound is 26 under ADR-0041, against R5's 29 (the roadmap, rows X to AC and Facts). Each row ran about four times
its planned items (Facts: 66 against 16).

The refusals are of two kinds, and neither says the part is wrong.

- **Parameter-space cases.** The fillet torus, the apex cone, the seamless cylinder and torus, the sphere pole patch
  (case A) and the cylinder fillet split at `u = 0` (case B) are all seams, poles and period wraps. They exist
  because spec E3-06 ("Pcurves") reads no STEP pcurve and turns every analytic surface into a rational NURBS patch,
  whose knot parameter is not the angle. The reader then recognises circles and seams from four samples compared with
  the import tolerance (`classify` in `crates/rumi-step/src/topology.rs`), fits every other trim by Newton inversion
  and cubic interpolation (`crates/rumi-step/src/pcurve.rs`), and synthesises seam and `Singular` trims.
- **Gap gates.** `PcurveFit`, `LoopNotClosed` and `ToleranceAboveCeiling` refuse a file whose edges lie 1e-3 to
  5e-2 mm off their surfaces. Six of the eight refusals at AA's end are these, and `read_healed` matches all six.
  ADR-0041's spike measured that a looser ceiling changes nothing on a file that already reads.

The user's first answer on [#1770] was `unbounded`, provided `tests/gap.rs` and the corpus test did not break;
ADR-0041's `healed-apart` was the way to keep them. ADR-0041 records two objections to no ceiling: those two
immutable tests, and the refusal being the reader's only alarm for a wrong mapping (a pcurve a period off, the
wrong surface).

Constants are being added per file: `IMPORT_COOKE` is read by one fixture, and row AC asks for a band-split constant
for one NIST face ([#1947], [#1949]).

Measured for this ADR, 2026-11-11, at `bfcd262`: a census by entity reference (each `ADVANCED_FACE`'s surface, each
`EDGE_CURVE`'s curve) of the 8 committed NIST files and the Cooke. The fetched tier was not on the machine.

| Files | Faces | On a plane, cylinder, cone, sphere or torus | B-spline | Edges | `LINE` or `CIRCLE` | `ELLIPSE` | B-spline |
| -- | -- | -- | -- | -- | -- | -- | -- |
| 8 NIST (`fixtures/step/nist`) | 1278 | 1248 (97.7%) | 30 | 3066 | 2919 (95.2%) | 84 | 63 |
| The Cooke | 26 | 18 | 8 | 22 | 16 | 0 | 6 |

Of the 1248 analytic NIST faces, 758 are on a periodic surface (567 cylinder, 78 torus, 76 cone, 37 sphere).

## Decision

Three parts. Each can be taken alone (Options).

1. **Analytic surfaces stay analytic.** A surface is a plane, cylinder, cone, sphere or torus in its own parameters
   (angle in radians, unbounded in a periodic direction; the other parameter a length or an angle), or a NURBS.
   Inversion on the five is closed-form. Poles are known rows (a sphere's `v = ±π/2`, a cone's apex), not found by
   sampling.
2. **A trim on an analytic surface carries no fitted curve.** Its `(u, v)` at an edge parameter is the closed-form
   inversion of the edge's point, plus a whole number of periods fixed once per trim by continuity around its loop.
   A loop on a periodic surface closes when its periods sum to zero or to one turn: an integer test, not a distance.
   Trims on a NURBS surface keep inversion and fit.
3. **Gaps are measured, not gated.** `read` takes vertex and edge identity from the file (shared `VERTEX_POINT` and
   `EDGE_CURVE` instances) and does not refuse on the size of a geometric gap. Every entity's edge-to-surface,
   vertex-to-edge and loop-closure distance goes into the report ADR-0041 built, and the tolerance argument becomes
   the threshold above which an entity is flagged. The consumer decides: `rumi-mesh-surf` refuses a face whose gap
   exceeds the chord the caller chose for the analysis, and names the entity. `read_healed` stays for what needs a
   distance, sewing edges the file does not share (spec E3-10), and the builder's ceiling stays for programmatic
   callers.

The alarm for a wrong mapping moves from `read`'s refusal to three places: part 2's integer test, the mesher's
chord gate, and the corpus comparison with OCCT. Two limits, from the roadmap review of 2026-11-11: a loop closed
in 3D unwraps to a whole number of turns by construction, so the integer test catches a wrong turn count and
nothing else; and a pcurve one period off, ADR-0041's example, lies on the same 3D points, so no gap flags it. Under
part 2 that defect cannot arise, because the period is recomputed and no file carries a pcurve.

This does not remove tolerances. Round-off floors, oracle comparisons and the caller's mesh chord stay. It removes
the import constants fitted to fixtures.

Which case rules it reaches: the analytic ones (torus fillet, apex cone, seamless cylinder and torus, cases A and
B) through parts 1 and 2, and cases C and E through part 3. Cases D, F and G are B-spline faces, which this ADR
does not change, so row AC's work stands either way.

## The spike

Timeboxed, in a scratch copy outside the tree as ADR-0041's was, no production code. Three questions:

1. Part 3: with the gap refusals turned into report entries, how many of the 32 fetched files match, and what is
   each file's largest gap over the mesher's default chord?
2. Parts 1 and 2: on the committed tier and the Cooke, does every loop on an analytic face close by the integer
   test? How many faces still need a synthesised seam, a pole trim or a fit? Does `triplet`'s mass residual against
   OCCT fall once its circle trims are no longer cubic fits (ADR-0029)?
3. Can `rumi-mesh-surf` cut a full-turn face on its sampled boundary, so the B-rep carries no seam edge, and do
   face and edge counts still match OCCT's?

Kill criteria: drop parts 1 and 2 if fewer than half of the analytic case rules above become unnecessary, or if a
mass residual gets worse. Drop part 3 if a defect seeded on purpose that a STEP file can carry (a face on a
neighbouring surface, a flipped edge or bound orientation) passes both question 2's checks and the mesher's gate.

Roadmap row AD runs questions 1 and 2. Question 3 and `triplet`'s mass residual need prototype edits to production
types and wait for a follow-up row. In row AD the external check on question 2 is the area of each solid whose faces
are all analytic, computed from the unwrapped loops and compared with the area OCCT recorded.

## Options

| Choice (type this) | Option | Trade-off |
| -- | -- | -- |
| `spike` (proposed) | Run the three questions, then decide each part on its numbers | One timeboxed row before any code; no test or API changes yet |
| `gaps-only` | Part 3 alone | The smallest change and the six gated files; changes existing refusal tests; the parameter-space cases stay |
| `analytic-only` | Parts 1 and 2 alone | Removes the largest class of cases; the largest API change; ADR-0041 stands |
| `keep` | ADR-0041 stands | No change; R5's bar is decided at AC's end (`count-healed`, `lower` or `wait`) |

## Consequences

- Easier: an analytic face needs no fit, so no fit error (the cubic circle pcurve on `triplet` is about 5e-4 mm off
  its circle) and no convergence refusal; a dirty file reads with its gaps listed; one number chosen by the caller
  replaces `IMPORT_BOOLEAN`, `IMPORT_COOKE` and the declared ceiling on the read path.
- Harder: `rumi_nurbs::Surface` and `rumi-brep`'s trims are public API that phos-core consumes, so a follow-up there
  (roadmap Risks, API churn); `mass.rs`, `query.rs`, `rumi-validate`'s `PcurveOnEdge` and `rumi-mesh-surf`'s
  `face.rs` all read a trim's `Curve2D`; `CONVENTIONS.md` ("the surface parameter domain is the knot range") gains an
  analytic clause; specs E1-06, E3-06 and E4-05 are amended. All Core.
- Existing tests change: `tests/gap.rs` asserts `read` refuses `gap.step`, and
  `off_surface_edges_widen_within_the_uncertainty` asserts a `PcurveFit` refusal. Part 3 needs this ADR and the
  user's `tests-changed-approved` (ADR-0011).
- A gate at the mesher's default chord would refuse files that read and match today: at AA's end three of the 24
  matched files carry a widened gap above `MESH_CHORD` (0.01 mm): CTC 2 rc 3.86e-2 mm, FTC 7 ap242-e2 3.46e-2 and
  CTC 5 rd 1.82e-2 (roadmap Facts). The spike counts them, and part 3's verdict decides whether the gate refuses or
  reports.
- Parts 1 and 2 leave the Cooke's 8 B-spline faces alone, its optical faces among them; they change its 18 analytic
  faces.
- The scoreboard's rate changes meaning under part 3 (the healed column merges into the read), so R5's bar is asked
  of the user again.
- Much of rows Y to AA's code in `topology.rs` is replaced, not extended.
- Not measured: everything in Decision beyond the census above and the cited numbers. That half or more of the
  analytic case rules fall away is a hypothesis, the spike's question 2.
- Not decided here, each its own ADR: tying non-matching meshes across an assembly's interfaces (ADR-0019's "no
  multi-point constraints"), lens solids built from a prescription instead of read from STEP (ADR-0014), and
  meshing from a tessellation.
- Revisit if the spike's numbers contradict the Decision, or if a corpus of other CAD systems' exports shows mostly
  B-spline faces.

[#1770]: https://github.com/ELEOptics/rumi/issues/1770
[#1947]: https://github.com/ELEOptics/rumi/issues/1947
[#1949]: https://github.com/ELEOptics/rumi/issues/1949
