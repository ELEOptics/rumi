# ADR-0064: An in-house Tet10 mesh puts boundary mid-edge nodes on the part's own geometry, and refuses a fold

Status: accepted (2026-12-08, by the user); "One part only, as offered" and the Scope's refusals superseded by
ADR-0070 (2026-12-08: Tet10 of several parts and solids)
Date: 2026-12-07

Roadmap row `own-meshers` (R17; backlog E4-10), spec `agent_docs/specs/E4-18-parts-from-parameters.md`.
Builds on ADR-0024 (`tet_mids` and `boundary_mids`, VTK order), ADR-0063 (parts from parameters) and ADR-0020
(R9's band is read on Tet10 fields).

## Context

The in-house mesher made Tet4 only, so a request with `mesher: inhouse` and `order: quadratic` was refused, and
R17 compares in-house runs with Gmsh's Tet10. A Tet10 needs one node on each edge. Inside the part the
midpoint is the only sensible place. On a curved boundary the midpoint of a chord is inside (or outside) the
part by the chord's sag, so a mesh of straight Tet10 keeps the volume and surface error of its Tet4 mesh, and
a field read on an optical face is read on facets.

Three things had to be decided: where a boundary mid-edge node goes, what happens to an element the moved node
turns inside out, and how a run stores the nodes.

## Decision

`rumi_mesh_inhouse::promote(&VolumeMesh, &[Part])` makes the Tet10 mesh of a Tet4 mesh of parts built from
parameters. The corner nodes, tets, regions and boundary are unchanged; mid-edge nodes follow the corner nodes
in the order the tets first use their edges; each edge has one, shared by every tet and boundary triangle of
the edge.

**Where a mid-edge node goes**, by the tags of the boundary triangles on its edge:

| Edge | Mid-edge node |
| -- | -- |
| not on the boundary | the midpoint |
| between two faces (two tags or more) | the point nearest the midpoint on a curved B-rep edge both end nodes lie on (within `COINCIDENT`): of one part, an edge two of the faces share; across two bonded parts, an edge of any of the faces ("One part only, as offered" below); the midpoint when there is none (a straight edge) |
| inside one face (one tag) | the midpoint on a plane; on a curved face the face's nearest point (`rumi_brep::query::closest_point`) |

An edge with one tag is never matched to a B-rep edge by its end nodes alone. A chord across the corner of a
planar face joins two nodes of the face's circle; put on the circle, its mid node lands on the node between
them (measured on a spacer at 1 mm: `conformity: node 1369 coincides with node 1`).

**A fold is refused.** After the nodes are placed, every tet with a moved mid-edge node has its Jacobian
determinant read at the nine points `rumi-fem` integrates a Tet10 at (Keast's 4-point and 5-point rules).
A determinant that is zero, negative or not a number is `Error::Failed { what: "tet10" }` naming the tet and
the point. Nothing is straightened: a boundary node quietly left off the surface would put R17's field on a
facet at one place and on the surface everywhere else, and the caller could not tell which. The answer to the
refusal is a finer mesh.

**A run** keeps the Tet10 in the files a Tet4 run has: `mesh.vtk` holds every node and the corner tets, and
`tags.json` gains `tet_mids` and `boundary_mids`, written only when the mesh has them, so a Tet4 run's files
and id are what they were.

**Scope.** `promote` takes the parts (`rumi_parts::Part`), so the faces are found by tag. A STEP meshed
in-house has `brep:<i>` tags and no `Part`; `rumi_mesh_inhouse::promote_solids` (row `step-faces`, spec E3-09 v2)
promotes a Tet4 mesh of one STEP solid by tagging every face of a copy with its mesh tag (a tag given by value,
or the generated `brep:<i>`) and running the same rules; more than one solid was `NotImplemented`, as for parts.
Over MCP, `order: quadratic` with `mesher: inhouse` was refused for a `step_path` (`not_implemented`, held by
an existing test) and worked for `parts` of one part (spec E4-18). Superseded (2026-12-08): ADR-0068 took a
`step_path` of one solid, and ADR-0070 several parts and solids.

**One part only, as offered.** `promote`, `promote_solids` and `mesh_parts_run` with `Order::Quadratic` refuse more
than one part or solid as `Error::NotImplemented` (`not_implemented` over MCP). An edge between faces of two parts (a
capped disc's rim circle on a barrel's seat) carries tags of both. The rule first matched only a curve that two tags
of one part share, so such a mid-edge node was the straight midpoint on a curved B-rep edge, which the Jacobian check
does not see.

The rule across parts is built (row `own-meshers`, follow-up of 2026-12-08): in the two-tag branch of
`Geometry::mid`, when the tags span two parts, every curved edge of every tag's faces, in every part, that both end
nodes lie on within `COINCIDENT` is a candidate, the nearest to the midpoint taking the node, unless it is farther
from the midpoint than `MESH_CHORD` (review of ADR-0070, 2026-12-08: the surface mesher holds every boundary chord
within it, so a straight edge whose ends lie on one part's arc, a D-cut's chord on a mount, keeps its midpoint;
`across_parts_a_mid_node_moves_no_farther_than_the_chord_tolerance`; the cutoff is `MID_NODE_SAG`, twice
`MESH_CHORD`, since 2026-12-09, ADR-0070's amendment; on a sized mesh twice its chord since 2026-12-16, B1 of #3325,
(the user's "Approve all four", 2026-12-16)). When every tag is of
one part the candidates stay the edges two of the tags' faces share, so one part's Tet10 is unchanged: a straight
edge between two faces whose ends are both on a third edge's arc (a D-cut's chord) keeps its midpoint
(`a_straight_edge_between_two_faces_of_one_part_keeps_its_midpoint`, `src/tet10.rs`). `tet10::promote_bonded` (crate-private) promotes a bonded
mesh of several parts with it; its test (`src/tet10.rs`,
`bonded_parts_promote_with_their_mid_edge_nodes_on_both_parts_faces`) promotes the triplet's lens 1 on its barrel's
seat and a retainer on a spacer, both bonded at 1 mm, and finds every boundary mid-edge node on the closed form of its
tags' faces within `ON_SURFACE_MM` (a node where the parts meet on both parts' faces), every mid-edge node equidistant
from its corners within `MID_EQUIDISTANT_MM`, except a node on a curve (an edge of two or more tags), within
`MID_ON_CURVE_EQUIDISTANT_MM` (the flat distance minimum `nearest_on_curve` settles on), and `det J` positive at the
nine points. The Tet4 bond it starts from was
the first obstacle: a retainer on a spacer failed the overlay at 1 mm (an overlaid triangle of 1.17 degrees on
`spacer:end1`/`retainer:end0`, measured 2026-12-07), because each solid's surface mesher samples a shared circle
its own way; the overlay now gives both faces the union of the two samplings first (`interface::overlay`, step 2).

**Lifted** by ADR-0070 (the user, 2026-12-08): the guards went and the tests below changed. The public calls had
refused because three immutable tests held the refusal (a fourth came with ADR-0068):
`crates/rumi-mesh-inhouse/tests/tet10.rs` `a_quadratic_mesh_of_two_parts_is_not_implemented`,
`crates/rumi-mcp/tests/parts.rs` `a_quadratic_mesh_of_two_parts_is_not_implemented` (both a spacer with a retainer on
its end) and, for STEP solids, `crates/rumi-mesh-inhouse/tests/tagged_step.rs` `a_tet10_of_two_solids_is_not_implemented`.
Offering it was the user's decision: the guard in `tet10::promote_breps` and in `mesh_parts_run` was to be dropped
and those tests changed (this ADR and the human's `tests-changed-approved` label). Superseded by ADR-0070
(2026-12-08), which did so: the guards, `MORE_THAN_ONE` and `promote_breps` are gone.

## Alternatives

- Straight mid-edge nodes everywhere: no fold is possible, and the Tet10 mesh has the Tet4 mesh's geometry
  error (measured on a lens of radius 2 mm at 0.5 mm: volume off by 1.9e-2 against 3.9e-5 with the nodes on
  the faces).
- Straighten an element that folds and report it: the mesh always comes back, but a caller that does not read
  the report has a mixed boundary. Refusing costs a retry at a finer size.
- Move interior mid-edge nodes too, to smooth the Jacobian near a curved face: fewer refusals on thin parts;
  needs a smoothing rule and a proof it keeps the elements valid. Not needed by the parts measured.
- Take the nearest point of the face's surface for every boundary edge, B-rep edges included: one rule, but a
  node on the edge between a cylinder and a plane must be on both, and the face's nearest point is found by a
  local search that can stop off the edge.

## Consequences

- An in-house Tet10 mesh of a part is as near its closed-form volume as its mid-edge nodes allow (fourth order
  in the edge, against second for Tet4).
- A solver that reads `tet_mids` reads curved elements; `rumi-fem`'s Tet10 is isoparametric and refuses a
  determinant that is not positive, which `promote` has already checked at the same points.
- A part too thin for its size is refused rather than meshed badly. No part measured (lens, spacer, mirror
  blank) was refused.
- Tet10 for an imported STEP is the library call `promote_solids` (row `step-faces`) and, over MCP, `mesh` with
  `order: quadratic` (ADR-0068 for one solid, ADR-0070 for several).
- Revisit when a part is refused at a size the caller needs (interior smoothing), when the seam-free reader
  (row AI) changes which edges a cylinder has, or when a bonded edge's mid-edge node is found off one of its parts'
  faces (ADR-0070 offers Tet10 of several parts).
