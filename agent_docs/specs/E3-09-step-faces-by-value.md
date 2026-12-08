# E3-09 v2, geometric half (roadmap row `step-faces`, R17): a STEP's faces matched to surfaces given by value

- Status: approved by the user 2026-12-08 (proposed 2026-12-07 with roadmap row `step-faces`), with the `faces`
  amendment of spec E8-01. Sibling of spec E4-18 (row `own-meshers`), whose Out of scope names this row.
- Amended 2026-12-08 with branch `engines/bonded-parts`, decided by the user (bonded generated parts and Tet10 across
  parts, decisions interview on PR #3039): the reason a Tet10 of more than one solid is refused ("Tet10").
- Source: analytic geometry only (a plane, a sphere, a cylinder and a cone of revolution as a point set; the
  distance from a point to a line); ADR-0032, ADR-0054, ADR-0063, ADR-0064; `agent_docs/oracles/gmsh.md` (the
  `<stem>.faces.json` point map this request reuses as its point form). No code was read.
- Crate: `rumi-brep` (two additive queries), `rumi-mesh-inhouse` (the matcher and the tagged mesh), `rumi-mcp`
  (the request field). Public entry points:
  - `rumi_brep::query::face_bbox(&Brep, FaceId) -> Result<(Point3, Point3), Error>`;
  - `rumi_brep::Brep::set_face_tags(&mut self, &[(FaceId, String)])`;
  - `rumi_mesh_inhouse::faces::{GivenSurface, FaceQuery, MatchedFace}` and
    `rumi_mesh_inhouse::faces::match_faces(&[(&Brep, &str)], &[FaceQuery]) -> Result<Vec<MatchedFace>, Error>`;
  - `rumi_mesh_inhouse::mesh_solids_with_faces(&StepModel, &Spec, &[FaceQuery]) -> Result<VolumeMesh, Error>`,
    `rumi_mesh_inhouse::mesh_step_with_faces(&Path, &Spec, &[FaceQuery], &Path) -> Result<(Run, VolumeMesh), Error>`;
  - the `faces` field of the `mesh` tool (spec E8-01).

## Purpose

On the Gmsh path a face is named by `<stem>.faces.json`, a point on it. On the in-house path that file is refused
and a STEP's faces are `brep:<i>` or `brep:<k>:<i>` (ADR-0032, ADR-0054), so an imported part loses its `opt:` and
datum tags and nothing downstream can find them. STEP face names are empty in the exports at hand, so this spec
names a face by geometry: the caller gives a tag and the surface the face lies on, by value, and the in-house mesh
carries the tag. rumi reads nothing into the tag or the surface (ADR-0014): a sphere is a centre and a radius,
whatever the caller uses it for.

## Inputs and preconditions

- A model read by `rumi_step::read` (one or several solids). Every coordinate is in the STEP's own frame after the
  reader's conversion: `rumi-step` converts the file's length unit (a metre, millimetre, centimetre or kilometre
  `SI_UNIT`, or a `CONVERSION_BASED_UNIT` such as the inch) to mm and applies each solid's assembly placement, so
  a surface is given in mm in the frame of the root assembly, whatever unit the file was written in.
- `FaceQuery { tag: String, surface: Option<GivenSurface>, at: Option<Point3>, solid: Option<String> }`, at least
  one of `surface` and `at`:
  - `GivenSurface::Plane { point: Point3, normal: Vector3 }`: the plane through `point` normal to `normal` (its
    sign is not read: a plane is a point set).
  - `GivenSurface::Sphere { centre: Point3, radius: Length }`.
  - `GivenSurface::Cylinder { axis_point: Point3, axis: Vector3, radius: Length }`: the axis is the line through
    `axis_point` along `axis` (sign not read).
  - `GivenSurface::Cone { apex: Point3, axis: Vector3, half_angle: Angle }`: the half-cone (one nappe) from `apex`
    along `axis`, its radius `t tan(half_angle)` at distance `t` along the axis; `half_angle` in `(0, pi / 2)`.
  - `at`: a point on the face, the Gmsh path's form (`<stem>.faces.json`), within `PROBE` (1e-3 mm) of the face.
    Alone it names the face; with a surface it picks among several faces on that surface.
  - `solid`: the product name of a solid of the model (its in-house region); the face is looked for in that solid
    only. It ties a surface to a solid when two solids have faces on one surface: a lens's flat and the barrel
    shoulder it sits on (coplanar), or a face and its seat on one sphere.
- A tag is not empty, does not start with `brep:` (the generated tags, ADR-0032, ADR-0054) or `gmsh:` (refused
  as a face name under `mesher: inhouse`), and is given once. Lengths are finite, radii above zero, directions
  finite and not zero.
- Tolerances by name: `PROBE` (1e-3 mm, a typed point or value; below half the 0.0022 mm gap between the Cooke's
  Lens 3 and its barrel, so it cannot reach two faces across a gap). No new constant in `rumi-core::tolerance`:
  the direction tolerance is derived from `PROBE` per face (Algorithm 2).
- What a face lying on a conic of revolution that is not a sphere, or on an even polynomial surface of
  revolution, gets today: a STEP carries such a face as a B-spline surface, and a B-spline face is never matched
  by a `GivenSurface` (step 2); it is named by `at` alone, as on the Gmsh path. A later row adds a
  `GivenSurface::Revolution { vertex, axis, curvature, conic_constant, coefficients }` (a sag of revolution)
  matched by sampling the face against the sag within `PROBE`; the same sampling would match a B-spline face
  that is a sphere (the Cooke's lens faces) by its centre and radius.

## Outputs and postconditions

- `match_faces`: one `MatchedFace { tag, solid: usize, face: FaceId }` per query, in query order: `solid` the
  index in the slice (`StepModel::solids`' order), `face` the matched face. Each face is matched at most once.
- `mesh_solids_with_faces`: `mesh_solids` on a copy of the model whose matched faces carry the given tags
  (`Brep::set_face_tags`); the boundary tag of a matched face is its given tag instead of `brep:<i>` (one
  solid) or `brep:<k>:<i>` (several), ADR-0032's rule for a face with a tag of its own. Every other face keeps
  its generated tag, indices and gaps unchanged. With no query it is `mesh_solids`, the same mesh.
- `mesh_step_with_faces`: `mesh_step` with the queries. The run holds `surfaces.json` (every query, sorted by
  tag, every field written: `{"tag", "solid", "at_mm", "surface"}` with `null` for an absent one) beside
  `input.step` and `params.json`, only when there is a query: a run with none has `mesh_step`'s files and id.
- Errors, as `rumi_core::Error`:
  - `Failed { what: "faces" }`: a query no geometry check is needed to refuse (an empty, generated or repeated
    tag, a radius or half angle out of range, a zero or non-finite direction or point, neither `surface` nor
    `at`). Refused before the STEP is read in `mesh_step_with_faces`.
  - `Failed { what: "face match" }`: a `solid` naming no solid; a query matching no face (the detail lists the
    faces of the same surface kind, with their solid, index and geometry, the nearest first); a query matching
    several (the detail lists each, with a point on it, so the caller can add `at` or `solid`); one face matched
    by two queries (both tags named); a matched face bonded to another solid over its whole area, so that its tag
    would have no triangle (ADR-0054).
  - The reader's and the mesher's errors as `mesh_step`'s.

## Algorithm

1. Candidates. For each query, the faces of the named solid, or of every solid.
2. Surface. A face matches a `GivenSurface` only when its surface is the same analytic kind
   (`rumi_nurbs::Surface::analytic`: `Plane`, `Sphere`, `Cylinder`, `Cone`); a B-spline face, a torus or another
   kind never does. Geometry is compared, never parameters (a STEP's sphere may have any axis placement, a
   cylinder its origin anywhere on its axis, a plane any point). Let `c` be the centre of the face's box
   (`query::face_bbox`) and `L` its diagonal; the direction tolerance is `theta = PROBE / L` rad, so two directions
   within it stay within `PROBE` of each other over the face.
   - Plane `(o, z)`: the angle between `z` and `normal` as lines at most `theta`, and the point of the face's
     plane nearest `c` within `PROBE` of the given plane.
   - Sphere `(o, r)`: `|o - centre| <= PROBE` and `|r - radius| <= PROBE`.
   - Cylinder `(o, z, r)`: the axes within `theta` as lines, the point of the face's axis nearest `c` within
     `PROBE` of the given axis line, `|r - radius| <= PROBE`.
   - Cone `(o, z, r, a)`, radius `r + v tan a` at height `v` along `z`: the axes within `theta` as lines, the
     point of the face's axis nearest `c` within `PROBE` of the given axis line, the face's opening rate along the
     given axis, `atan(tan a * sign(z . axis))`, within `theta` of `half_angle`, and the two radii at the height
     of `c` within `PROBE` (the given cone's radius is `t tan(half_angle)` at signed distance `t` from the apex,
     so a face on the other nappe, whose radius there is positive, does not match).
3. Point. With `at`, a candidate is kept only when `query::closest_point` of the face is within `PROBE` of `at`.
   A point on an edge is within `PROBE` of both faces of the edge: two matches, an error, as Gmsh's map.
4. Decide. Zero candidates or more than one is the `face match` error naming them; never the first of several.
5. Collisions. A face matched by two queries is the `face match` error naming both tags.
6. Tag and mesh. The matched faces of a copy of each solid get the tags (`Brep::set_face_tags`, which runs the
   stored checker in a debug build, as every mutator); the copy is meshed by `mesh_solids`' pipeline. A given
   tag missing from the mesh's boundary (the face is bonded over its whole area) is the `face match` error.

Degenerate cases: a face with no box (no edge and no curved face) cannot occur in a closed solid; `L` is the box
of the face's edges and curved surface samples, never zero for a face of positive area. Two faces on one surface
in one solid (two flats of one plane, the two caps of one sphere) are two candidates: the caller adds `at`.

## Tet10 (ADR-0064)

`promote` finds each boundary tag's faces among `Part`s. A STEP's faces are found the same way once every face of
the copy is tagged: a given tag, or the generated tag written onto the face (`brep:<i>`, `brep:<k>:<i>`).
`rumi_mesh_inhouse::promote_solids(&VolumeMesh, &StepModel, &[FaceQuery])` does that and runs `promote`'s rules,
for one solid only: more than one is `not_implemented`, as `promote` is for more than one part, because it is not
offered yet (ADR-0064, "One part only"); the rule that puts a mid-edge node where two solids meet on a curved edge is
built, and immutable tests hold the refusal until the user lifts it. The `mesh` tool takes `order: quadratic` with
`mesher: inhouse` and a `step_path` of one solid (ADR-0068).

## Conventions touched

`CONVENTIONS.md`, Meshes: mesh face tags are `rumi-brep` face tags, never renumbered (a given tag replaces only
the generated one of its face); `opt:<n>` is the caller's id, opaque. Units mm and rad; right-handed frames. No
new convention.

## Complexity and performance budget

`match_faces` is O(queries x faces) surface comparisons plus one `face_bbox` per face of a candidate kind and
one `closest_point` per surviving candidate with `at`; milliseconds on the triplet, against seconds of meshing.

## Test plan

- Unit (`rumi-mesh-inhouse`, `tests/faces.rs`): parts built by `rumi-parts` from parameters, matched back from
  the same parameters (each face of a capped disc, a barrel and a ring by plane, sphere or cylinder, and the capped
  disc's two sphere caps); a placed (tilted) part; a cone of `fixtures/step/apex.step` by apex, axis and half angle;
  the refusals: no match (with `at` off every face of the surface, the detail lists the faces on it), two matches
  (two faces of one plane, two coincident faces of two solids), one face given by two tags, one tag given twice, a
  generated tag, a bad value, an unknown solid; a kernel failure on a face (a loopless plane face whose box cannot
  be bounded) keeps its own kind, the tag, solid and face in its detail. `rumi-brep`: `face_bbox` of a box's faces
  and a cylinder wall against closed form; `set_face_tags` changes only the tags and panics on an index past the
  faces.
- Reference (`rumi-mesh-inhouse`, `tests/step_faces.rs`), every fixture with a face map that `rumi-step` reads:
  the triplet's six optical faces by their spheres (`fixtures/step/triplet.py`), the sphere, the slabs, the mirror
  and the disc by their planes, spheres and cylinders (with the map's point beside the surface where it holds
  several faces); each also by its map point alone, both naming the same face. The matched face is the face OCCT
  names through Gmsh for the same tag (`<stem>.faces.json`, `rumi_mesh_gmsh::mesh_step`): every Gmsh node of the
  tag lies on the matched face within `PROBE`; its node box is within `PROBE + e^2 / (8 min(R, r_edge))` of the
  face's box, `e` Gmsh's longest edge on the face, `R` the face's radius and `r_edge` its smallest edge radius (a
  box extreme falls between nodes by that sagitta); its triangle area is within `AREA_CHORD_FACTOR (PROBE +
  sagitta) (P + A / R)` of the face's exact area (`mass::face_area`), which is itself checked against the closed
  form. The triplet's barrel cylinder and end plane and a lens seat (with `solid`) by value against their closed-form
  areas. The Cooke by its map points only: its four mapped optical faces are B-spline, so no surface by value
  names them.
- Tagged mesh (`rumi-mesh-inhouse`, `tests/tagged_step.rs`): the slabs' mesh with two faces named is the unnamed
  mesh with those two tags renamed, every `Check::ALL` passing; the run ids (no query is `mesh_step`'s run, the
  order of the queries is not part of the run, `surfaces.json` only with a query, a bad query refused before the
  file); the triplet's six optical faces named by their spheres reach the 1 mm mesh with their caps' areas within
  the chord bound; lens 1 alone promoted by `promote_solids` encloses a volume nearer the closed form than its Tet4
  mesh; `a_wholly_bonded_face_cannot_carry_a_tag` (the slabs' shared face named: `face match`);
  `a_tet10_of_two_solids_is_not_implemented`; `a_step_in_inches_matches_in_mm` (the triplet with its length unit
  declared as the inch, matched at 25.4 times the mm values, and the mm values matching nothing).
- MCP (`rumi-mcp`): `tests/step_faces.rs`: a `mesh` request with `faces` names the run `mesh_step_with_faces`
  names for the same typed queries, one without the field (or with an empty list) names `mesh_step`'s; bad values,
  `faces` with `mesher: gmsh` or with `parts` are `invalid_request` before the STEP is looked up (never
  `step_not_found`), on `mesh` and nested in `thermal_steady`; a plane no face lies on, a plane two faces lie on, an
  unknown `solid` and a wholly bonded face are `unknown_face`. `tests/r17_step.rs`: the triplet with `opt:0` to
  `opt:5` named by value through `thermal_steady` and `structural_static` in-house beside Gmsh at 1.5 mm; every
  export's six tags and finite fields asserted; `RUMI_STEP_SIZES=1` adds the 1 mm pass by hand and prints R9's band
  per face, not asserted.
- Property: the tagged in-house mesh (Tet4) passes every `Check::ALL`; its boundary tags are the given tags and
  the generated tags of the other faces; a mesh with no query equals `mesh_solids`'.
- Metamorphic: a run with no query has `mesh_step`'s run id; a request through `rumi-mcp` names the run the core
  call names.
- Checkers run: `Check::BREP` on the tagged copy (debug), `Check::ALL` on every mesh.
- Corpus impact: none.

## Out of scope

- STEP face names and colours (E3-09 v2's named-face half, a `[HUMAN]` export first).
- Matching a B-spline face by value (a sag of revolution, a sphere fitted to a B-spline face): a later row.
- A torus by value; an extent (a box) as a disambiguator: a point does the same.
- The `faces` field on the Gmsh path: it has `<stem>.faces.json`; `faces` with `mesher: gmsh` is
  `invalid_request`. With `parts` it is `invalid_request` too: a part's faces are tagged from construction.
- The whole Cooke in-house ([#2964]); its full-turn faces wait for the seam-free reader (row AI).

[#2964]: https://github.com/ELEOptics/rumi/issues/2964
