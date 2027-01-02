# E1-06 ([#776]): ON_Brep port: the B-rep model, its checks and their tolerances

- Status: approved 2026-10-15 (#787); amended by E3-06 ([#839]): the Surface row, and the TrimSense and Referential rows ([#832]),
  approved with that spec; amended by plan [#2051] ([#2054]): a caller-recorded edge widening, `BrepBuilder::widen_edge`
  (ADR-0045), approved by the user on [#2054] (ADR-0012)
- Amended: plan [#2278] ([#2280]): the `Curve2D` row, the lifted kind (spike [#2279]); the user approves it on [#2280] (ADR-0012)
- Amended: plan [#2171] ([#2173]): the Surface row, the analytic kinds inside `Surface` in their own parameters (spike [#2172], [#2189]); the user approves it on [#2173] (ADR-0012)
- Amended: plan [#2664] ([#2667]): turning loops (a full-turn analytic face has no seam trim), which turning loop is `Outer`, `LoopClosure` and `widen_loop_closure` at a turning loop's closing joint, the seam-free cylinder fixture; the user approves it on [#2667] (`keep-splits`, the user on [#2796], 2026-12-03) (ADR-0012)
- Amended: plan [#3559] ([#3653]): a lifted sample at a pole keeps its own `v` (the Pcurve row); the user approved it on [#3633] (`accept` of CR [#3632]; ADR-0012)
- Source: openNURBS `opennurbs_brep.h` (MIT; public data members and enums of `ON_BrepVertex`, `ON_BrepEdge`,
  `ON_BrepTrim`, `ON_BrepLoop`, `ON_BrepFace`, read 2020s `8.x` branch, 2026-10-15); Mäntylä, *An Introduction to Solid
  Modeling* (1988) ch. 2 (Euler–Poincaré); Jackson, *Local tolerances* (1995) via `CONVENTIONS.md`; truck-topology and
  foxtrot as reading references (ADR-0003). Never OCCT source (ADR-0002).
- Crate: `rumi-brep` (entities, builder, mutators, the `BrepChecker` hook trait); `rumi-validate` (the checkers, `brep`
  module). Public entry points are in "Outputs".

## Purpose

Give the STEP reader, the surface mesher and healing one shared B-rep: vertices, edges, trims (ON_Brep's coedges),
loops, faces, shells and solids over `rumi-nurbs` curves and surfaces, with a local `DistTol` per entity, and the
`rumi-validate` checks that say whether one is well-formed. This is a port of ON_Brep's data model, not of its code
(see "Port"). It is the premise ADR-0003 tests: the box and a seamed cylinder are representable in this entity set,
a `rumi-nurbs` surface carries a pcurve over its knot range, and Euler–Poincaré and loop closure pass on both.

## Inputs and preconditions

- Geometry: `rumi_nurbs::{Curve3D, Curve2D, Surface}` (ADR-0009 types: `Point3`, `Param`, `Length`). Units mm, rad.
- Tolerances (by name from `rumi-core::tolerance`, values per ADR-0027 as the user accepts it): `BREP_FLOOR`,
  `BREP_DEFAULT`, `IMPORT_BOOLEAN` (the 1 um import default, the builder's ceiling unless the caller raises it),
  `KNOT_ROUND_OFF`.
- A `Brep` is built only through `BrepBuilder`; nothing else constructs one. Every input id must name an entity
  already added (else `build()` errors, "Outputs").

## Entity set and fields

Storage: one `Vec` arena per entity kind inside `Brep`, no deletion in place, typed ids `VertexId(u32)`, `EdgeId`,
`TrimId`, `LoopId`, `FaceId`, `ShellId`, `SolidId`, `Curve3DId`, `Curve2DId`, `SurfaceId` (index newtypes, `Copy`,
`Ord`, no arithmetic). Geometry lives in three arenas (`curves3d`, `curves2d`, `surfaces`) and is referenced by id, as
ON_Brep's `m_c3i`, `m_c2i`, `m_si`, so a surface shared by two faces is stored once. Field names follow ON_Brep.

| Entity | Fields | ON_Brep counterpart |
| -- | -- | -- |
| Vertex | `point: Point3`, `tolerance: DistTol`, `edges: Vec<EdgeId>` (derived at `build()`) | `ON_BrepVertex` (`m_ei`, `m_tolerance`) |
| Edge | `curve: Curve3DId`, `domain: (Param, Param)` (sub-interval of the curve's domain, `domain.0 < domain.1`), `vertices: [VertexId; 2]`, `trims: Vec<TrimId>` (derived), `tolerance: DistTol` | `ON_BrepEdge` (`m_c3i`, `m_vi`, `m_ti`, proxy domain) |
| Trim | `edge: Option<EdgeId>` (`None` only for `Singular`), `vertices: [VertexId; 2]` (in loop travel direction), `reversed: bool` (the 3D edge runs opposite to the trim; `m_bRev3d`), `kind: TrimKind`, `loop_: LoopId`, `curve: Curve2DId`, `domain: (Param, Param)` (sub-interval of the pcurve's domain), `tolerance: [ParamTol; 2]` (u, v) | `ON_BrepTrim` (`m_ei`, `m_vi`, `m_bRev3d`, `m_type`, `m_li`, `m_c2i`, `m_tolerance[2]`) |
| Loop | `trims: Vec<TrimId>` (in travel order, cyclic), `kind: LoopKind`, `face: FaceId` | `ON_BrepLoop` (`m_ti`, `m_type`, `m_fi`) |
| Face | `surface: SurfaceId`, `reversed: bool` (`m_bRev`: the face normal is the surface normal negated), `loops: Vec<LoopId>` (outer first), `tag: Option<String>` (opaque, `CONVENTIONS.md` Meshes) | `ON_BrepFace` (`m_si`, `m_bRev`, `m_li`) |
| Surface | `rumi_nurbs::Surface` in the `surfaces` arena. A surface is a NURBS patch (plane: degree 1; cylinder, cone, sphere, torus: rational quadratic in the revolved direction, `rumi_nurbs::{cylinder_patch, cone_patch, sphere_patch, torus_patch}`) or, amended by plan [#2171] ([#2173]), an analytic kind inside the same `Surface` type: plane, cylinder, cone, sphere or torus, built by `Surface::{plane, cylinder, cone, sphere, torus}` from a `Frame` and its radii, so the B-rep gains no surface type and `add_surface` keeps its signature. An analytic kind is parametrised as ISO 10303-42 does, in its own parameters: the periodic parameter is the angle in radians about the axis (the torus's tube angle too), the other a length (plane, cylinder, cone) or the latitude (sphere). It is stored over a box, the face's parameter range as today's patch, and is not extended past it. `domains()` returns the box; `spans()`, `degrees()` and `is_rational()` answer as the patch it replaces over that box (plane `(1, 1)`, not rational; the others degree 2 in each revolved direction, rational, with the quarter-turn breaks), so every consumer that reads a surface through them runs unchanged. `evaluate` and `partials` are closed form and accept a parameter inside the box only; one outside is `OutOfDomain`, as for a patch. `poles()` returns the known rows inside the box, with no sampling: the sphere's `v = -pi/2` and `v = +pi/2`, an apex cone's (radius 0) row `v = 0`, the frame's origin (a cone with a radius whose box reaches its apex is `Error::Analytic`: the reader reframes it at its apex first); a plane, cylinder and torus have none. `invert` is closed form (projection, `atan2` about the axis, latitude or height, the foot on the generator line for a cone, `atan2(z, rho - R)` for the torus's tube angle); it returns the periodic parameter in the box whatever turn the guess is on, and a point at a pole inverts to the pole's row with the guess's `u`, `Ok`, never `Error::Inversion`. `Surface::analytic()` names the kind and its frame, `None` for a patch. A pcurve is a `Curve2D` over the surface's box. A segment pcurve that is exact on a patch only because the edge's rational arc shares the patch's knots (a circle rim, a seam) is a straight line in the angle parameter and drifts off its edge between knots on an analytic kind; on a periodic analytic kind the reader gives it the lifted `Curve2D` kind (the row below, E3-06 "Pcurves"), on a plane the edge's exact image, and `PcurveOnEdge` keeps comparing at the same fraction of trim and edge. In M1 of plan [#2171] the plane, cylinder and sphere are built and the reader builds the plane and cylinder; the cone and torus follow in M2, and a STEP sphere face stays on `sphere_patch` until plan [#2278]'s M2 ([#2189]), which builds `Surface::sphere` for it. A STEP `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE` or `TOROIDAL_SURFACE` face is one analytic surface over the face's parameter range (E3-06). | none: ON_Brep's `ON_Surface` is virtual, with `ON_NurbsSurface`, `ON_PlaneSurface`, `ON_RevSurface`; this port keeps one `Surface` type holding the NURBS patch and these five kinds |
| Pcurve | `rumi_nurbs::Curve2D` in the `curves2d` arena. Amended by plan [#2278] ([#2280]): a `Curve2D` is a B-spline over a surface's parameters, or the **lifted** kind. A lifted `Curve2D` holds the 3D edge's `Curve3D` and the sub-domain of it the trim covers, the sense (`reversed`), the surface's `Analytic` kind (its frame and radii, never a box), a whole-period count per closed direction, and the unwrap anchors (the `(u, v)` at `s = k / N` for `k = 0..N`, `N >= 32`, fixed at construction). It exists on a cylinder, cone, sphere or torus; a plane's pcurve is a B-spline (the edge's exact affine image), and a `Singular` trim is a degree-1 B-spline. Its parameter is the `PcurveOnEdge` map: `s` is linear in the edge's parameter over the trim's `domain`, so the pcurve-to-edge distance at any `s` is the edge's own distance to its surface. `evaluate(s)` is the closed-form inversion of `edge(t(s))` onto the `Analytic` kind (projection and `atan2` about the axis, height or latitude, the foot on the generator for a cone, `atan2(z, rho - R)` for the torus's tube angle), the periodic coordinates unwrapped against the nearest anchor and shifted by the period count, so it is continuous across the angle's cut and is the same function at every call. A sample at a pole keeps its own `v` and takes the angle of the trim's own interior. `derivatives` are the chain rule through the edge's derivatives and the inversion's Jacobian (order 2 by difference). `domain()` is the trim's `(0, 1)`. `degree()` is 1 and `spans()` is the edge's knot spans inside the sub-domain (spike [#2279]: degree 1 over the edge's spans keeps every NIST solid's `bspline_class`, `sphere.step`'s mass residual at 8.6e-16 and every mass residual within round-off of its base; any degree above 1 turns `sphere.step` B-spline class, and one span under-integrates in `mass`'s Gauss rule, which cuts on `spans()`); `is_rational()` is false. These answers are a statement to the consumers that read a pcurve through them (`mass`, `query`, `rumi-validate`, `rumi-mesh-surf`), which run unchanged; `evaluate` is not a polynomial and a consumer must not assume one. `lifted()` returns the parts, `None` for a B-spline, and `PartialEq` compares them. A pcurve outside the analytic box of its surface is not an error of the pcurve: the face's box is set from the lifted loops once they are built, and a surface refuses a parameter outside its box as before | `ON_NurbsCurve` as the 2D curve of `ON_BrepTrim` (`m_c2i`); the lifted kind has no ON_Brep counterpart |
| Shell | `faces: Vec<FaceId>`, `genus: u32` (declared, default 0; checked by Euler–Poincaré) | none: ON_Brep has regions with face sides |
| Solid | `shells: Vec<ShellId>` (first is outer, the rest voids) | none (`03-kernel-strategy.md` scopes solids) |

`TrimKind`: `Boundary` (edge used by this trim only), `Mated` (edge shared with another trim), `Seam` (edge shared with
another trim of the same loop), `Singular` (no edge; collapsed to a point, e.g. a pole), `Slit`. ON_Brep's
`crvonsrf`/`ptonsrf` and `unknown` are not ported. `LoopKind`: `Outer`, `Inner`, `Slit`. Trim and loop kinds are stored,
as in ON_Brep, and `build()` derives `Mated`/`Seam`/`Boundary` when the caller passes `Auto`; the referential check
rejects a stored kind that disagrees with the edge's trim count.

**Turning loops** (plan [#2664]). A loop *turns* in a closed direction when its pcurves, followed from the first trim's
start round to the last trim's end and the closing joint, travel a whole number of periods there: `rumi_brep::query::turns(&Brep,
LoopId) -> Result<[i32; 2], Error>` is that number per direction `(u, v)`, minus the sum over every joint of the loop of the gap divided by the period and rounded
(each trim's travel and each joint's gap cancel round the loop, so the whole periods are the ones the joints hold; the only
`Failed` is the surface's, a pcurve it cannot evaluate). A loop that turns in no direction is an ordinary closed loop. A *full-turn* face of a
periodic analytic surface (a cylinder, cone, sphere or torus that goes all the way round) has **no seam trim and no seam
edge**: its boundary is turning loops, and `TrimKind::Seam` stays for a face that has a seam (a B-spline face's, a
builder-made one). Its loops are

- a rim: a loop of edges that turns by one period (`+1` or `-1`) in one closed direction and by none in the other; or
- a pole loop: one `Singular` trim, with no edge, that turns by one period along a pole row (a sphere's pole, a cone's
  apex): the whole sphere's two loops, a cap's or an apex's second loop.

**Which loop is `Outer`.** A face with turning loops has exactly two, which turn in one closed direction by one period each, in opposite senses
(the pairing rule, E3-06). The one that turns by `+1` is `Outer` and the one that turns by `-1` is `Inner` on a face that is not
`reversed`; on a `reversed` face the roles swap (`CONVENTIONS.md` Orientation: the outer loop runs clockwise there). `loops` lists the
`Outer` loop first, then the `Inner` one, then the face's hole loops (loops that turn in no direction, `Inner`). The pairing
rule is the reader's (E3-06, "Seam-free analytic faces"); the checker holds what follows from it: `EulerPoincare` counts the
face's `Inner` rim as one `R`, and `LoopClosure` accepts a period only at a loop's closing joint, only when the loop turns by it.

Differences from ON_Brep, each deliberate: typed ids not `int`; `Option<EdgeId>` not `-1`; no `m_status`, `m_user`,
`m_pbox`, `m_pline` (caches and user data; queries are a later row, E3-05); `tolerance` is a `DistTol`/`ParamTol` and
is never `ON_UNSET_VALUE` (it is set at construction, "Tolerances"); the trim has its own `domain` instead of a
curve proxy; shells and solids added.

## Trim sense and the trim-to-edge parameter map

A trim's travel direction is the loop's. `vertices[0]` is where the trim starts. `reversed == false` means the 3D edge
curve, over `edge.domain`, runs the same way as the pcurve, over `trim.domain`; `true` means opposite. For a trim
parameter `t in [a, b] = trim.domain` and `[c, d] = edge.domain`, with `s = (t - a) / (b - a)`:

```
edge parameter = c + s (d - c)   if not reversed
               = d - s (d - c)   if reversed
```

A linear map (ON_Brep requires the two curves to describe the same locus, not the same parameterisation, so a
sample at equal arc-length fractions is only guaranteed for curves with proportional speed; the checker samples the
map and tests the distance, "Checkers"). The trim's start vertex is `edge.vertices[0]` when not reversed, else
`edge.vertices[1]`; its end vertex the other. A closed edge has `vertices[0] == vertices[1]`.

Sense invariant (`CONVENTIONS.md` Orientation): in a closed shell every non-singular edge has exactly two trims, with
opposite `reversed` flags. A seam edge has both trims in one loop of one face; a mated edge has them in two faces.

## Orientation rules

From `CONVENTIONS.md`, stated here for the fixtures, not all checked: the face normal is `S_u x S_v`, negated when
`face.reversed`, and points out of the solid. The outer loop runs counter-clockwise in (u, v) seen with the outward
normal toward the viewer, inner loops clockwise. The loop-orientation (winding) check is not in this item (plan [#774]
Non-goals); the fixtures follow the rule and the spec records it for the surface mesher.

## Outputs and postconditions

`rumi-brep` (errors convert to `rumi_core::Error::Failed { what: "brep", .. }`; no new core variant):

```
BrepBuilder::new(checker: impl BrepChecker) -> BrepBuilder
BrepBuilder::{add_curve3d, add_curve2d, add_surface, add_vertex, add_edge, add_loop, add_trim, add_face, add_shell, add_solid}
BrepBuilder::build(self) -> Result<Brep, BrepError>
Brep::{vertices, edges, trims, loops, faces, shells, solids}(&self) -> &[..]   // arenas, by id: Brep::vertex(id)
Brep::{remove_face, flip_trim, move_vertex, set_trim_curve}(&mut self, ..)     // the mutators, below
trait BrepChecker { fn check(&self, brep: &Brep) -> Result<(), CheckFailure>; }
struct CheckFailure { check: CheckName, site: SiteRef, detail: String }       // names the check, as O4 needs
```

`build()` returns `BrepError::{DanglingReference { entity, id }, DomainEmpty, ToleranceBelowFloor { entity, value }, ToleranceAboveCeiling { entity, value, needed }, Mismatch { .. }}` for: an id not in its arena, an empty or reversed
domain, a tolerance outside `[BREP_FLOOR, ceiling]`. The referential checks ("Checkers", `Referential`) are also in
`rumi-validate` so a built B-rep can be re-checked.

`rumi-validate`: `impl Validate for Brep` (the `rumi-validate` `Validate` trait, `Report`), and `BrepChecks`, the
`BrepChecker` implementation that runs `Check::BREP`.

## Tolerances

Within `CONVENTIONS.md`: each of Vertex, Edge, Trim carries a local tolerance. The accepted shape is ADR-0027 option 2;
this spec fixes how it is applied. Constants: `BREP_FLOOR` (1e-9 mm), `BREP_DEFAULT` (1e-6 mm, `COINCIDENT`), and the
ceiling, which is a builder setting (`BrepBuilder::with_ceiling(DistTol)`), default `IMPORT_BOOLEAN` (1e-3 mm = 1 um).
`BREP_CEILING` is not a fixed constant because the import tolerance is user-adjustable (user, 2026-10-14: CAD exports
usually carry micrometre-scale defects; the 1 um default is adjustable at import). Entity sources:

- Programmatic geometry (these fixtures, a future modeller): `add_*` without a tolerance takes `BREP_DEFAULT`.
- Imported geometry: the importer passes its import tolerance (default `IMPORT_BOOLEAN`) as the entity tolerance and
  as the ceiling. `BREP_DEFAULT` is not an import default: the Cooke exports carry gaps of 1.2-1.6 um
  (`12-cad-healing.md`), 1000 times `BREP_DEFAULT`; defaulting import to 1e-6 mm would flag every real export.
- Propagation (widen, never tighten): at `build()`, an edge's tolerance becomes at least the larger distance from each
  end vertex to the edge curve's end point (accounting for `reversed`); a vertex's at least its distance to every end
  point of every edge ending there, and each edge to its largest sampled distance to the surface of each face using it
  (its edge-to-face gap), never tightening. An edge that widens for its face gap also widens to its largest
  pcurve-to-edge gap at the `PcurveOnEdge` samples (`rumi_brep::pcurve_edge_sample_gap`, the one expression the
  checker uses, so the two round alike); an edge within its tolerance is left as is. A needed value above the ceiling is `ToleranceAboveCeiling` (the model needs
  healing, E3-10). Widened entities are listed in a `BrepBuilder::widened()` report so import can log them.
  A caller may also record an edge widening: `BrepBuilder::widen_edge(edge, to)` raises the edge's tolerance (never
  tightens it). `build()` keeps it, as it keeps a geometric widening: above the floor and under the builder's ceiling,
  else `ToleranceAboveCeiling`; the edge's trims' `ParamTol` derive from it as from any edge tolerance; and
  `widened()` lists it beside the geometric ones. The reader uses it for a fitted loop that does not close (E3-06,
  ADR-0045).
- Trim `ParamTol` (u, v): `edge.tolerance / g_u` and `/ g_v` where `g_u`, `g_v` are the maximum of `|S_u|`, `|S_v|`
  over a 5 x 5 grid of the surface's domain, not below `KNOT_ROUND_OFF`. The maximum gives the smaller (stricter) value
  and is finite at a pole. A singular trim uses the vertex tolerance. A `ParamTol` is compared only against parameter
  distances; the distance tolerances only against 3D distances.
  After that, `build()` raises a trim's `ParamTol` to its loop-closure gap (`widen_loop_closure`): the
  parameter gap between its pcurve end and the next trim's start, where the two surface points are within the sum
  of the two edges' tolerances. A gap whose surface points are farther apart stays for the checker to refuse, and
  so does a gap of half a period or more in a closed direction (a whole period maps to the same 3D point).
  *Turning loops (plan [#2664]).* At the closing joint of a loop that turns, the gap is measured modulo the period it turns by:
  the joint's gap less the loop's whole turns, which is the remainder a rim of several arcs may leave (a single-edge rim closes
  by its period exactly and needs no widening). Every other joint is measured as before.

## Operations that mutate, and when the checks run

Mutating operations: `BrepBuilder::build()` (the construction), and on a built `Brep`: `remove_face`, `flip_trim`
(toggles `reversed`), `move_vertex`, `set_trim_curve`. Nothing mid-build checks (a half-built box fails
Euler–Poincaré). The hook per ADR-0026 as accepted (recommended option 1): `BrepBuilder::new(checker: impl BrepChecker)` takes a checker
in every build (one API in both profiles); `build()` and each mutator call
`checker.check(&brep)` over all `Check::BREP` after the change, only under `cfg(debug_assertions)`, and panic with `CheckFailure`'s message
(`brep check <check> failed at <site>: <detail>`) when it fails. Release builds keep the argument and never call it. The deliberate-break
fixtures install `NoChecker` (a visible no-op) and then call `rumi_validate::validate_brep`, so they do not panic.

## Checkers

All in `rumi-validate::brep`, run in this order. None makes an orientation decision (ADR-0007): senses are stored flags,
the rest are distances against entity tolerances. B-rep checks are `Check` variants outside `Check::ALL` (three mesh test
files pin `ALL` to the six mesh checks, ADR-0021); `Check::BREP: [Check; 6]` lists them, each with a `Display` name.

| Check | Holds when | Tolerance | Oracle |
| -- | -- | -- | -- |
| `Referential` | every id resolves; a loop's trims are in one face and each trim's `loop_` names it; an edge's `trims` and a vertex's `edges` match the trims' and edges' fields; stored kinds agree with trim counts; a `Singular` trim has no edge and a non-`Singular` trim has one | none | `spec` this table |
| `EulerPoincare` | per shell: `V - E + F - R = 2 (1 - genus)`, V, E, F distinct vertices, edges, faces reached from the shell's faces, `R` the inner loops (`L - F`), integer arithmetic | none (integers) | `property` Mäntylä ch. 2 on programmatic fixtures |
| `LoopClosure` | for consecutive trims `i`, `i+1` (cyclic, the last back to the first): the end vertex of `i` is the start vertex of `i+1`; the parameter-space gap between the pcurve end of `i` and start of `i+1` has `abs(du) <= tol_u` and `abs(dv) <= tol_v` (the larger of the two trims' `ParamTol`); and the 3D gap from the edge curve's end (accounting for `reversed`) to the vertex point is `<= max(vertex.tolerance, edge.tolerance)`. *Turning loops (plan [#2664]):* at the **closing joint only** (the last trim back to the first, where `lift_loop` always puts the step) the gap in a closed direction may be the loop's own whole period, `abs(du) = P` within the trims' `ParamTol`, when the loop turns by `+-1` there and the gap's sign is the turn's; at any other joint a period is a failure (a pcurve on the wrong branch), and a loop that turns by two or more periods, or in both directions, fails | trim `ParamTol` (u, v); vertex and edge `DistTol` | `property` loop closure within the entity tolerances (ON_Brep loop and trim invariants) |
| `TrimSense` | every non-singular edge has exactly two trims in a closed shell, with opposite `reversed`; a `Seam` has both in one loop; a `Singular` trim has equal vertices (an edged `Singular` trim fails `Referential` first, and `validate` then skips `TrimSense`: [#832]) | none (flags) | `property` opposite senses on shared edges (`CONVENTIONS.md` Orientation) |
| `VertexOnEdge` | each edge's end point (at `domain` ends) is within `max(vertex.tolerance, edge.tolerance)` of the vertex it names | vertex and edge `DistTol` | `property` vertex-on-edge within tolerance |
| `PcurveOnEdge` | for each non-singular trim, at the sample parameters `s_k = k / N`, `k = 0..=N`, `N = 8` (`rumi_brep::PCURVE_EDGE_SAMPLES`, shared by the builder and the checker; not a tolerance): `dist(surface(pcurve(t_k)), edge_curve(e_k)) <= edge.tolerance`, with `t_k`, `e_k` from the map above; the pcurve's `uv` is evaluated wrapped into the surface domain by whole periods in each closed direction (`u mod P`, `rumi_brep::query::surface_periods` and `wrap_period`), never in an open one | edge `DistTol` | `property` pcurve mapped through its surface lies on the edge within tolerance |

`N = PCURVE_EDGE_SAMPLES` catches a moved
pcurve end and a reversed map; it does not prove the pcurve lies on the edge between samples (no curve-curve distance
minimisation: out of scope). Failures name the check and a `Site`.

`Site` gains B-rep variants carrying `usize` indices (not ids, so `Site` keeps its plain data): `BrepVertex(usize)`,
`BrepEdge(usize)`, `BrepTrim(usize)`, `BrepLoop(usize)`, `BrepFace(usize)`, `BrepShell(usize)`, `Brep` (whole).
`Site` is not `#[non_exhaustive]`; adding variants breaks an exhaustive `match` outside the crate. Grep of rumi, phos-core
and phos (2026-10-15): none matches on it, and the change adds `#[non_exhaustive]` to `Site` in the same item ([#779]).

## Algorithm

`build()`: (1) resolve ids, reject dangling; (2) derive `Vertex.edges`, `Edge.trims`, trim `Auto` kinds; (3) widen
tolerances (propagation above); (4) derive trim `ParamTol`, then widen it to the loop-closure gap; (5) in debug, run `checker.check`. Degenerate cases: a
closed edge (`vertices[0] == vertices[1]`: the cylinder's circles) is legal; a singular trim is legal with no edge
(pole); a zero-length domain is `DomainEmpty`; a trim on a non-existent edge is `DanglingReference`.

## Port

A model port. Entities, fields, kinds and the `reversed` convention follow ON_Brep's public data members; the
code is written new in Rust. No openNURBS file is copied, so no ADR-0013 notice. If a later item ports a function
body, it keeps openNURBS's MIT header (ADR-0013) and the spec is amended.

## Conventions touched

`CONVENTIONS.md`: Frames and orientation (outward normals, `Reversed` face sense, loop orientation, two trims per edge
with opposite sense); Tolerances (local `DistTol`, `ParamTol` in one curve's or surface's space, defaults in
`rumi-core::tolerance`); NURBS (parameter domain is the knot range, degree not order, explicit rational); Meshes
(face tags are `rumi-brep` face tags, never renumbered: `Face.tag`); Errors (one enum per crate, convertible).
No new convention.

## Complexity and performance budget

`build()` is O(entities); propagation visits each edge and vertex once; `ParamTol` evaluates 25 surface points per
face. Each checker is O(trims) except `PcurveOnEdge`, O(9 x trims) curve and surface evaluations. The box and cylinder
fixtures build and validate in well under 10 ms in debug; no corpus budget in this item (no corpus reaches `rumi-brep`
yet).

## Test plan

- Unit (`rumi-brep`, no checker, plan [#777]): `one_face_one_loop_builds`, `trim_on_a_missing_edge_is_an_error`.
- Unit (`rumi-validate`): `euler_counts_a_tetrahedron_shell`, `missing_face_breaks_euler`, `same_sense_twice_fails`,
  `pcurve_off_its_edge_fails`.
- Property: Euler–Poincaré, opposite senses, closure and tolerance on the fixtures below (Mäntylä; ON_Brep invariants).
- Metamorphic: moving a vertex by less than its tolerance keeps `VertexOnEdge` passing; by more fails it.
- Oracle: none external. openNURBS through `ELEOptics/ro-nurbs` as a `reference` oracle is not used (a new dependency,
  the user's decision, "Escalation").
- Checkers run: all of `Check::BREP` on the box and the cylinder, in `crates/rumi-validate/tests/brep.rs`; the hook in
  `tests/brep_hook.rs` (debug only).
- Corpus impact: none.

Fixtures (test code, `crates/rumi-validate/tests/fixtures/mod.rs`, through the public builder):

- Unit box: 8 vertices, 12 edges (straight `Curve3D`, degree 1), 6 faces (degree-1 bilinear `Surface`, outward
  normals via `reversed` where the parameterisation points inward), 6 outer loops of 4 trims each (24 trims; each
  pcurve a degree-1 `Curve2D` on its face's unit square), 1 shell, 1 solid. V - E + F - R = 8 - 12 + 6 - 0 = 2.
- Seamed cylinder (radius 1, height 1, axis +Z): side face is one rational `Surface` built as `rumi-nurbs`'s
  `cylinder_is_exact` does, u in the knot range of the full circle, v along Z; its one outer loop has 4 trims: bottom
  circle, seam (u = end), top circle reversed, seam (u = start) reversed. The two seam trims share one edge with opposite
  `reversed` flags, kind `Seam`. Two planar caps (degree-1 surfaces; bottom `reversed`), one trim each: the rational
  quadratic circle as a `Curve2D`. Edges: bottom circle, top circle (closed, one vertex each), seam. V 2, E 3, F 3, L 3,
  6 trims. 2 - 3 + 3 - 0 = 2.
- Seam-free cylinder (plan [#2664]; radius 1, height 1, axis +Z): the same side surface and caps as the seamed one, but the side face's
  two loops are the two rims alone: the bottom circle, one trim turning `+1` in `u` (`Outer`), and the top circle reversed, one trim
  turning `-1` (`Inner`); no seam trim, no seam edge. Edges: the two circles. V 2, E 2, F 3, L 4, 4 trims. 2 - 2 + 3 - 1 = 2
  (`R` = 1, the side face's `Inner` loop). `turns` is `[1, 0]` and `[-1, 0]`. `LoopClosure` accepts each rim's period at its closing joint.
- Broken fixtures: box without one face, its loop and trims (fails `EulerPoincare`, and `TrimSense` for the four
  edges left with one trim); box with one trim's pcurve end moved (fails `LoopClosure`); box with one trim's
  `reversed` flipped (fails `TrimSense`); box with a vertex moved by 10 x its edges' tolerance (fails `VertexOnEdge`).

Kill criterion O / R5 (ADR-0003): the stop condition does not trigger. Both fixtures are representable in this entity set
as written: the seam is one edge used by two trims of one loop, the circles are closed edges on one vertex, and the
cylinder's seam pcurves are straight `Curve2D`s at the two ends of the surface's u knot range. The check is at the M1
demo with the code.

## Out of scope

A separate analytic surface type in `rumi-brep` (the analytic kinds live inside `rumi_nurbs::Surface`, "Entity set and fields", Surface); a surface unbounded in its periodic direction as the stored domain (rows AH and AI); a loop-orientation (winding) checker; queries (bbox, closest point, normals, mass
properties; E3-05); STEP import and the OCCT oracle; healing (E3-10); booleans, fillets, offsets, surface-surface
intersection; `ON_Brep` caches, user data, `crvonsrf`/`ptonsrf` trims, regions and face sides; any consumer switching
to `rumi-brep`; curve-curve distance minimisation.

## Escalation (answers the user gives on the issue)

1. Approve this spec (Status draft to approved).
2. O2 and O3's oracles: `property` (Euler–Poincaré; closure, sense, vertex-on-edge, pcurve-on-edge against entity
   tolerances) on programmatic fixtures, no external reference.
3. ADR-0026's option (1 trait, 2 wrap, 3 invert).
4. ADR-0027 as amended: defaults, floor, ceiling as a builder setting.

[#774]: https://github.com/ELEOptics/rumi/issues/774
[#776]: https://github.com/ELEOptics/rumi/issues/776
[#777]: https://github.com/ELEOptics/rumi/issues/777
[#779]: https://github.com/ELEOptics/rumi/issues/779
[#832]: https://github.com/ELEOptics/rumi/issues/832
[#839]: https://github.com/ELEOptics/rumi/issues/839
[#2051]: https://github.com/ELEOptics/rumi/issues/2051
[#2054]: https://github.com/ELEOptics/rumi/issues/2054
[#2171]: https://github.com/ELEOptics/rumi/issues/2171
[#2172]: https://github.com/ELEOptics/rumi/issues/2172
[#2173]: https://github.com/ELEOptics/rumi/issues/2173
[#2189]: https://github.com/ELEOptics/rumi/issues/2189
[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2279]: https://github.com/ELEOptics/rumi/issues/2279
[#2280]: https://github.com/ELEOptics/rumi/issues/2280
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2667]: https://github.com/ELEOptics/rumi/issues/2667
[#2796]: https://github.com/ELEOptics/rumi/issues/2796 [#2796]: https://github.com/ELEOptics/rumi/issues/2796
[#3559]: https://github.com/ELEOptics/rumi/issues/3559
[#3632]: https://github.com/ELEOptics/rumi/issues/3632
[#3633]: https://github.com/ELEOptics/rumi/issues/3633
[#3653]: https://github.com/ELEOptics/rumi/issues/3653
