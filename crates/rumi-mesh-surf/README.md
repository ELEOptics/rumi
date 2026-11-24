# rumi-mesh-surf

The surface mesher: a watertight triangle surface of a `rumi-brep` solid, made in-house (ADR-0005), edge-first:
every B-rep edge is sampled once and every face is triangulated in its own (u, v) plane with those samples as
fixed boundary nodes. Spec `agent_docs/specs/E4-05-surface-mesher.md`. Plan #1077.

Status: `mesh` meshes a solid whose faces `face::triangulate` handles: trims over shared edge samples, then interior
points inserted until each triangle meets the chord and angle (`refine`, spec E4-05 step 6), within
`max_points_per_face` per face, else `Error::Failed` naming the face. Seams mesh as one edge: a seam's two trims share its nodes.
Singular trims (poles) get one node per pole, and the pole slivers (two corners at that node) are dropped.
A loop across a closed direction's domain end meshes: each trim's uv is shifted by whole periods so consecutive trims join, the CDT keeps that unwrapped uv, and the surface and its normal are evaluated at the wrapped uv (`rumi_brep::query::wrap_period`). A hole loop is shifted by whole periods to the copy nearest the outer ring's unwrapped (u, v) bounding-box centre, so a hole across a closed direction's end is cut out. The CDT runs in uv scaled by the face's mean `|S_u|` and `|S_v|` (`refine::UvScale`, spec step 4), held beside the CDT on every path, sized or not, while the stored uv stays unscaled.
When `Params::sizing` is set, `refine::size` (spec step 5, sized) runs spade's refinement with its angle limit off and `max_allowed_area` 1.5 x (sqrt(3)/4) h^2, in the scaled plane, within the face's `max_points_per_face`; each vertex it adds is lifted to a node (`EdgeCache::add_node`, ids from `node_of.len()`). `face::triangulate` runs `size`, then the step-6 loop, then `size` again until it adds nothing; a face over its budget is `Failed` and names it. `kept` is unchanged and `sizing: None` never calls `size`, so the default path is identical.
A sized face with one pole is triangulated in a projected chart (`chart.rs`, spec step 4), not in (u, v): an orthographic chart in the tangent plane at the pole along the mean outward normal of its boundary nodes' normals, in mm, with no `UvScale`. The pole is one ordinary interior point, the seam is no constraint (a segment occurring twice among the trims is not one) and its nodes are ordinary, and no pole sliver arises. Steps 5 and 6 are the same code on both planes (`refine::run`, over the `refine::Plane` trait: `UvScale` is the uv plane, `chart::ChartPlane` the chart, whose chord read is `closest_point` from the triangle's 3D centroid); a vertex the chart adds is lifted by `closest_point` from the 3D target, then Newton on "the chart point of `S(u, v)` is `(x, y)`" (30 iterations at most), and is `Failed` when it ends more than `COINCIDENT` from its chart point. A chart triangle that does not face along the chart's normal is `Failed`. A face with more than one pole (a whole sphere) and a face with a boundary normal 45 degrees or more from the chart's normal (a hemisphere) are `Error::NotImplemented`. With `sizing: None` a pole face is triangulated in (u, v) as before. Not yet in either plane: the boundary-piece split and the flip pass.
When sized, step 6 has a second bad test, the 3D-angle rule (`refine::refine`, over `Plane::place`): a kept triangle that is not bad by chord or normal and whose smallest angle in 3D, from its three lifted corners, is under `Sizing::min_angle` gets its 3D circumcentre inserted. A uv face inverts it with `Surface::invert` seeded from the triangle's uv centroid (skipped when it does not converge), a chart face projects it into the chart and lifts it as any added vertex. It is inserted only `OnFace` of a triangle still kept: a circumcentre on a constraint edge or a vertex, or off the face, is skipped (the boundary-piece split is a later item). The loop ends when no triangle is bad, when every bad one was skipped, or when a round with no chord-bad triangle leaves the count under the floor no lower; triangles left under `min_angle` are not an error. `sizing: None` has no rule.

## Key types

- `Params { chord: DistTol, angle: AngTol, max_points_per_face: usize, sizing: Option<Sizing> }`: the largest distance from the true
  surface to a triangle, the largest angle between normals at two corners of one triangle, the insertion
  budget of one face, and an optional size. `Params::default()` is `MESH_CHORD` (0.01 mm) and `MESH_ANGLE` (0.3 rad), both in
  `rumi_core::tolerance`, `DEFAULT_FACE_BUDGET` (100 000 points, in this crate) and `sizing: None`.
- `Sizing { max_edge: Length, min_angle: Angle }`: when `Some`, step 2 cuts each edge into the least number of equal
  arc-length pieces (at least `ceil(L / max_edge)`) that also meet the chord and angle, each with a chord of at most
  `max_edge`, instead of bisecting; the count is searched up to 64 times `ceil(L / max_edge)`, and a piece still refused there
  is bisected (so a count that needs more, e.g. a circle at a very large `max_edge`, is a power of two). `EdgeCache` holds
  `max_edge`, so both faces of an edge share the pieces. `max_edge` must be finite and above zero, `min_angle` finite, above
  zero and at most 30 degrees (else `Error::Failed { what: "mesh-surf params" }`). `sizing: None` is the unsized path.
- `mesh(brep, solid, &Params) -> Result<SurfaceMesh, Error>`: the surface of one solid, triangles by face tag
  (`rumi_mesh::SurfaceMesh`). A face's tag is `Face::tag`, else `brep:<face index>` (ADR-0032); a given tag equal
  to a generated one is `Error::Failed`. A chord or angle that is not finite and above zero is `Error::Failed`,
  and a face with an edge or vertex tolerance above the chord is `Error::Failed { what: "mesh-surf gap" }` naming the face, the entity, its tolerance and the chord it needs (mesh wider, or read with `read_healed`),
  and a slit loop or trim is `Error::NotImplemented`. Faces share node ids through one edge cache, with no coordinate merge.
  Debug builds run `Check::SURFACE` on the result and return `Error::Failed` if it fails.

## Test

`cargo test -p rumi-mesh-surf`. The O2 test (`bar_is_watertight_and_exact`) runs by default; `tests/periodic.rs` meshes a pie-slice prism whose side face crosses the domain end. `tests/onshape.rs` (O4, `meshes_match_onshape_tessellation`) meshes the fixtures and compares them with the `fixtures/step/<stem>.tess.json` goldens that `tools/oracle-onshape/tess.py` recorded.
Example: `cargo run -p rumi-mesh-surf --example mesh_fixture -- fixtures/step/bar.step target/bar-surf.vtk`
reads the STEP, meshes and validates each solid, writes every solid's VTK (`rumi_mesh::write_vtk_surface`; one file, or `<out>-<k>.vtk` per solid when there are several; a `Cooke*` stem reads at `IMPORT_COOKE`) and
prints `bar: 1 solid, 6 faces, 8 nodes, 12 triangles, surface checks pass; wrote target/bar-surf.vtk`; a mesh error or failed check exits non-zero.
