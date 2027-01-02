# E4-18 (roadmap row `own-meshers`, R17): Parts from parameters, meshed in-house, Tet4 and Tet10

- Status: approved by the user 2026-12-08 (proposed 2026-12-07 with roadmap row `own-meshers`), with ADR-0063 and
  ADR-0064 and the `parts` amendment of spec E8-01. Covers backlog E4-18 and E4-10.
- Amended 2026-12-08 with branch `engines/bonded-parts`, decided by the user (bonded generated parts and Tet10 across
  parts, decisions interview on PR #3039): step 8's rule for an edge
  with two or more tags (the parts it spans decide which curved edges are candidates, ADR-0064); `promote` of more
  than one part (ADR-0070, accepted by the user).
- Amended 2026-12-08 with branch `engines/seam-free-parts`: the step row AI unblocked, as this spec said (step 4:
  a one-face cylinder is built seam-free on row AI's B-rep, plan #2664; steps 2 and 4 reworded, nothing else).
- Amended 2026-12-16 by B2 of [#3325] ([#3363]): `mesh_parts_run_chords`, a part's face tags as the keys of the
  caller's chords (Inputs); the user's "Approve as written" for the spec text and "Approve all three" for departures 1 to 3, 2026-12-16, relayed by the director on #3363.
- Source: Piegl and Tiller, The NURBS Book, 2nd ed., section 7.3 (a circle as a rational quadratic curve);
  Zienkiewicz, Taylor and Zhu, The Finite Element Method: Its Basis and Fundamentals, 7th ed., ch. 6 (the
  quadratic tetrahedron and its Jacobian); Keast 1986, rules 2 and 3 (the points `rumi-fem` integrates a Tet10
  at); ADR-0024, ADR-0060, ADR-0063, ADR-0064. No code was read.
- Crate: `rumi-parts`, `rumi-brep`, `rumi-mesh-inhouse`, `rumi-mcp`. Public entry points:
  `rumi_parts::PartSpec::build(checker) -> Result<Part, PartError>` (and `Disc`, `CappedDisc`, `Barrel`,
  `Ring::build`); `rumi_brep::mass::face_area(&Brep, FaceId) -> Result<Area, Error>`;
  `rumi_mesh_inhouse::mesh_parts(&[Part], Length) -> Result<VolumeMesh, Error>`,
  `rumi_mesh_inhouse::promote(&VolumeMesh, &[Part]) -> Result<VolumeMesh, Error>`,
  `rumi_mesh_inhouse::mesh_parts_run(&[PartSpec], Length, Order, &Path) -> Result<(Run, VolumeMesh), Error>`;
  the `parts` field of the `mesh` tool (spec E8-01).

## Purpose
Phos generates its geometry before it imports any (to rumi: discs, capped discs, a barrel, spacers, a retainer)
and must mesh it without Gmsh (R17). This spec fixes how a part is given by parameters, what its faces are
called, how the in-house mesher meshes it as Tet4 and Tet10 with the tags kept, and how a request asks for
it. rumi reads no optics into a part (ADR-0014): the parts are named by their geometry, and a face Phos
calls optical is a tag the caller gives (`opt:<n>`), which the crate never formats.

## Inputs and preconditions
- Every part is a solid of revolution about the `z` axis of its `Frame` (`rumi_nurbs::Frame`: `origin`,
  `x_axis`, `z_axis`, unit and orthogonal), from the origin towards `+z`. Lengths are `Length` (mm), angles
  `Angle` (rad). A radius of curvature is signed: positive when the centre of curvature is on the `+z` side
  of the face's vertex.
- `name`: the part's mesh region and the prefix of its datum tags. Not empty, no `:`, not `brep`.
- A given tag (`front_tag`, `back_tag`): an opaque string, not empty, not starting with `brep:`; absent, the
  face is `<name>:front` or `<name>:back`. No two faces of a part have one tag.
- `Disc { name, frame, radius, thickness, front: Profile, front_tag: Option<String>, pads: Vec<Pad { radial,
  azimuth, radius }> }`: the front face has its vertex at the origin and faces `-z`; `thickness` is on the
  axis; a pad is a disc on the back face, inside the rim and clear of the other pads.
- `CappedDisc { name, frame, radius, thickness, front, back: CapFace { profile, cap_radius }, front_tag,
  back_tag: Option<String> }`: the front vertex is at the origin, the back vertex at `thickness`. A cap with a
  `cap_radius` under the radius is curved out to the cap radius and a flat annulus (a seat) from there to the
  rim.
- `Barrel { name, frame, outer_radius, bore: Vec<BoreStep { radius, length }> }`: the bore's steps from
  `end0` at the origin, at least one, each radius under the outer radius, neighbours of different radius.
- `Ring { name, frame, inner_radius, outer_radius, length }`: a spacer or a retainer.
- `Profile::Flat` or `Profile::Sphere { radius }`. A sphere must reach the face's edge, and the half-angle the
  edge subtends at the centre of curvature must be under 45 degrees (a private constant of `rumi-parts`; the
  `NotImplemented` text states the value).
- `mesh_parts`: parts built by this crate; `max_edge > 0`. `promote`: a Tet4 mesh from `mesh_parts` and the
  same parts, any number of them (ADR-0070; ADR-0064 offered one only).
- `mesh_parts_run_chords(&[PartSpec], Length, Order, &Chords, &Path)` (B2 of [#3325], E4-09's "The caller's chords"):
  a part's face tags are the keys of `Chords::by_tag`. An unknown tag, or a chord E4-09 refuses, is
  `Failed { what: "chord" }` before the runs root is touched.
- Tolerances by name: `MESH_CHORD` (the surface mesher's chord), `COINCIDENT` (an end node is on a B-rep
  edge), `R6_MIN_DIHEDRAL`, `MATERIAL_TENSOR` (a frame's axes are unit and orthogonal when each dot product is
  within it of 1 or 0, as a material frame's; the frame is used as given, never normalised). No new constant in `rumi-core::tolerance`.

## Outputs and postconditions
- `Part { name, brep }`: one closed solid, outward normals, every face tagged, tags unique within the part;
  passes every `rumi-validate` B-rep checker when built with `BrepChecks`.

  | Part | Face tags |
  | -- | -- |
  | `Disc` | `front_tag` (default `<name>:front`), `<name>:back`, `<name>:rim0` to `rim3` (rim `k` spans 90 `k` to 90 (`k` + 1) degrees from `x_axis`; no seam), `<name>:pad<k>` in the order given |
  | `CappedDisc` | `front_tag` (default `<name>:front`), `back_tag` (default `<name>:back`), `<name>:rim`, `<name>:seat0` (front), `<name>:seat1` (back); a face without a seat has none |
  | `Barrel` | `<name>:outer`, `<name>:end0`, `<name>:end1`, `<name>:bore<k>`, `<name>:seat<k>` (the shoulder between steps `k` and `k + 1`) |
  | `Ring` | `<name>:inner`, `<name>:outer`, `<name>:end0`, `<name>:end1` |

- `mesh_parts`: a Tet4 `VolumeMesh` passing every `Check::ALL`; each part's region is its name; the boundary
  tags are the parts' face tags, unchanged. Several parts bond where planar faces coincide, as several STEP
  solids do (spec E4-09).
- `promote`: the Tet10 mesh: the Tet4 mesh's nodes, tets, regions and boundary, then one mid-edge node per
  edge, `tet_mids` and `boundary_mids` in VTK order (ADR-0024). Every boundary mid-edge node of a curved face
  is on the face's surface and of a curved edge on its curve; every tet has a positive Jacobian determinant
  at the nine points of Keast's rules 2 and 3.
- `mesh_parts_run`: a `rumi-jobs` run of tool `inhouse` holding `parts.json` (every parameter of every part,
  defaults included, in the `parts` field's names), `params.json` (`max_edge_mm`, `min_angle_deg`, `order`),
  `tags.json` and `mesh.vtk`. A Tet10 run's `tags.json` also holds `tet_mids` and `boundary_mids`; a Tet4
  run's has neither. The same parameters give the same run id; a run of a STEP is unchanged.
- Errors. `PartError::Parameter { part, detail }`: a parameter no part can have (a length that is not
  positive and finite, a frame that is not orthonormal, a bad name, a bad or repeated tag, a sphere that does
  not reach its edge, a pad off the back face or over another, a capped disc thinner than its sags). `PartError::NotImplemented`: a sphere
  cap of 45 degrees or more. `PartError::Build`: the builder refused (a bug: report it). As
  `rumi_core::Error`: `Parameter` is `Failed { what: "parts" }` (`invalid_request` over MCP), `Build` is
  `Failed { what: "part build" }` (`invalid_mesh`, the kind of a mesher's own failure: the request is not at
  fault), `NotImplemented` stays itself. `mesh_parts`: spec E4-09's errors.
  `promote`: `Failed { what: "tet10" }` for a mesh that already has mid-edge nodes, a boundary tag no part
  has, or a tet whose Jacobian determinant is not positive at a quadrature point (the detail names the tet;
  mesh finer). Nothing is repaired or straightened. `mesh_parts` and `mesh_parts_run`: a face tag two parts
  give is `Failed { what: "parts" }` (`invalid_request` over MCP), naming the tag and both parts.
  `mesh_parts_run` refuses parameters and tags before the runs root is touched; a failed build leaves no run.

## Algorithm
1. Profile. Each part is a closed chain in the `(r, z)` half-plane: planes (`z` constant), cylinders (`r`
   constant) and sphere caps. Each corner of the chain is a circle about the axis.
2. Circles. A circle is `n` edges, each a rational quadratic arc of four quarter spans at most (Piegl and
   Tiller, 7.3). `n` is 1 for a full-turn cylinder and 4 for a disc's rim.
3. Planes. The surface is `Surface::plane`; an edge's pcurve is the exact affine image of its arc.
4. Cylinders. `Surface::cylinder` about the part's axis. One face is a full-turn face with no seam edge, as
   the STEP reader gives it (row AI, plan #2664; `CONVENTIONS.md`, Frames and orientation): its surface spans
   the angle's whole period and its two loops are its rims, each one closed edge, the lower rim the outer loop
   (turning `+1` in angle on an outward face, `-1` on a bore, which is reversed) and the upper rim the inner loop
   turning the other way. A quarter has four edges and no seam. Pcurves are lifted (`Curve2D::new_lifted`), as
   the STEP reader's. (Built with a seam edge and four trims, as `rumi-validate`'s `unit_cylinder`, until
   2026-12-08: the amendment above.)
5. Sphere caps. `Surface::sphere` with its own axis along the part's `x`, so that the poles are off the cap:
   one loop, the rim circle, as a lifted pcurve; no pole, no seam. At 45 degrees or more: `NotImplemented`.
6. Solid. One shell of genus 0 (a disc, a capped disc) or 1 (a barrel, a ring), one solid, through
   `BrepBuilder` with the caller's checker.
7. Tet4. `mesh_parts` runs spec E4-09's pipeline on the parts' B-reps by name; the tags pass through.
8. Tet10 (ADR-0064). For each edge of the Tet4 mesh, by the tags of the boundary triangles on it: none, the
   midpoint; two or more, the point nearest the midpoint on a curved B-rep edge that both end nodes lie on
   within `COINCIDENT` (16 samples a span, then Newton on `(C(t) - P) . C'(t) = 0`; the parameter wraps on a
   closed curve), the nearest such edge when several are, or the midpoint when none is. The candidates: when
   every tag names a face of one part, an edge two of the tags' faces share (a straight edge between two faces,
   such as a D-cut's chord, keeps its midpoint even when both its ends are on a third edge's arc); when the
   tags span two bonded parts, an edge of any tag's face in either part (the curve two parts meet along, a
   capped disc's rim circle on a barrel's seat, is an edge of one part's faces and need not be of the other's),
   whose nearest point is within twice the chord the surface was meshed at of the midpoint (`MID_NODE_SAG`, twice
   `MESH_CHORD`, at the default chord, ADR-0070; twice max(`MESH_CHORD`, `MESH_CHORD_PER_SIZE` x size) on a sized
   mesh, B1 of #3325, (the user's "Approve all four", 2026-12-16)) (a D-cut's chord on a mount keeps its midpoint);
   one, the midpoint on a plane
   and `rumi_brep::query::closest_point` on a curved face. Degenerate case: an edge with one tag whose ends
   are both on a circle of the face (a chord across a planar face's corner) is inside the face and keeps its
   midpoint.
9. Fold check. Every tet with a moved mid-edge node: `det J` at the nine quadrature points; not positive is
   the `tet10` error.

## Conventions touched
`CONVENTIONS.md`, Meshes: VTK node order (Tet10 as `VTK_QUADRATIC_TETRA`); mesh face tags are `rumi-brep`
face tags, never renumbered; `opt:<n>` is phos-core's surface id, given by the caller as `front_tag` or
`back_tag`. Frames right-handed, outward normals, mm
and rad. New convention, in ADR-0063: a datum face of a generated part is `<name>:<face>`.

## Complexity and performance budget
Building a part is O(faces). Meshing is spec E4-09's. `promote` is O(edges) curve or surface inversions on
the boundary and O(tets) determinants. Measured on a loaded machine (2026-12-07): the fixture mirror's disc with pads
at 10 mm, 3333 nodes and 10,502 tets; at 5 mm, 6830 nodes and 26,813 tets.

## Test plan
- Unit: `rumi-parts` `tests/closed_form.rs` (each part's volume and face areas against closed forms to
  `MASS_REL`; a placed part; bad parameters; default and repeated tags); `tests/boundary.rs` (no public name
  is an optics word, no `opt:` formatted); `rumi-mcp` `tests/parts.rs` (no request field or kind is one); `rumi-brep` `face_areas_match_closed_form`; `rumi-mesh-inhouse`
  `src/tet10.rs` (`det J` of a straight and a folded tet; the nearest point of a closed circle).
- Property: every face of every part has one tag, tags unique (`every_face_of_every_part_has_one_tag`); the
  mesh checkers and R6's 15 degrees on the fixture mirror's disc and the triplet barrel (`tests/parts.rs`); on Tet10,
  the checkers, one mid-edge node per edge in VTK order, each equidistant from its edge's corners and on its
  face (`tests/tet10.rs`).
- Closed form: each boundary tag's triangle area against its face's area within the chord bound
  (`AREA_CHORD_FACTOR`); the Tet10 volume of a small capped disc nearer its closed form than Tet4 at two sizes and
  converging faster; the linear patch test on a Tet10 spacer (`rumi-mcp` `tests/parts.rs`).
- Metamorphic: a run written and read back is the mesh; a second call is a hit; R17's band on the fixture mirror's
  `opt:0` (a disc with `front_tag` `opt:0`) against Gmsh Tet10.
- Oracle: none external; Gmsh only as the comparison run of the R17 test.
- Checkers run: `Check::BREP` on every part, `Check::ALL` on every mesh.
- Corpus impact: none (the corpus is STEP).

## Out of scope
- A STEP's faces matched to surfaces given by value, and Tet10 for a STEP in-house (row `step-faces`, spec
  `E3-09-step-faces-by-value.md`).
- Seam-free cylinders (row AI); hex meshes from the same parameters (row AW); the corpus scoreboard (row AZ);
  the whole Cooke assembly in-house (#2964).
- Cones, chamfers, threads, non-circular rims, aspheres, sphere caps of 45 degrees or more.
- Interior smoothing of mid-edge nodes: a part too thin for its size is refused.

[#3325]: https://github.com/ELEOptics/rumi/issues/3325
[#3363]: https://github.com/ELEOptics/rumi/pull/3363
