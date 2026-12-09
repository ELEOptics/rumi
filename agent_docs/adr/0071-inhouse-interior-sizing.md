# ADR-0071: The in-house mesher sizes the interior: the frozen driver takes a size bound of sqrt 2 h

Status: accepted (2026-12-09, by the user: "Size the interior", asked whether the in-house mesher should size the
interior or the documentation should say `size_mm` sizes the surface only; the bound of sqrt 2 times `h`, proposed here
on the record below, confirmed by the user the same day against a bound of `h`; decision 5, the mesher revision in the
run id, the user's answer the same day)
Date: 2026-12-09

Branch `engines/lane` of the engines programme (rumi v1.2, roadmap row `own-meshers`). Amends spec E4-09 (the frozen
volume mesher, rule v2) and builds on ADR-0012 (specs), ADR-0007 (exact predicates) and ADR-0011 (tests are immutable:
this ADR changes no existing test).

## Context

The heat-load test (`crates/rumi-mcp/tests/heat_load.rs`, 2026-12-09) meshes the 1 x 1 x 2 mm slab of
`fixtures/heat_load` in-house at `size_mm` 0.1 and found interior edges of 0.67 mm: 6.7 times `h`, with a median of 1.45
times. `size_mm` is documented as "Element size at most". The in-house mesher sized only the surface: spec E4-09's frozen
driver applies no size bound (rule v2), and `improve` inserts points for the dihedral, not for size.

Rule v2 was the user's, at plan [#2319]'s course check M1 (2026-11-21): rule v1, a strict size bound on interior edges,
filled 18.3% of Cooke lens 1's tets with size-only refusals, because the frozen boundary's own edges reach 1.51 mm at a
1 mm target and a tet on such an edge fails the bound for a reason no interior point can remove. The direction was
"shape and fit first, size a soft target", with no slack factor or penalty weight fitted to one input. Two things changed
since: the improvement pass (E4-09 part 2, [#2336]) lifts every tet, the exception's included (CR [#2535]), so a tet refused
for size is improved like any other and the exception is bookkeeping, not a hole in R6; and R6 is now held over the whole
mesh (`crates/rumi-mesh-inhouse/tests/r6.rs`).

Measured 2026-12-09 on a MacBook Pro (release, `examples/solids.rs` with `--sized` and `--band`, Gmsh 4.15.2 for the
reference; interior = an edge of no boundary triangle, in units of `h`; "at size" = within `h / sqrt 2` to `sqrt 2 h`, doc
14's size share; every wall time with decision 3 in place):

| Solid, `h` | Rule | Nodes | Interior edges: median, p95, max | Surface max | At size | Min dihedral | Wall |
| -- | -- | -- | -- | -- | -- | -- | -- |
| slab, 0.1 mm | v2 (no bound) | 1694 | 1.45, 3.12, 6.72 | 1.75 | 0.54 | 23.5° | 22.3 s |
| slab, 0.1 mm | bound `h` | 9634 | 0.71, 1.04, 1.89 | 1.75 | 0.50 | 26.8° | 56.2 s |
| slab, 0.1 mm | bound `sqrt 2 h` | 4101 | 1.00, 1.40, 2.12 | 1.75 | 0.90 | 25.9° | 7.7 s |
| slab, 0.1 mm | Gmsh | 2229 | 1.38, 1.77, 2.00 | 1.27 | 0.67 |  |  |
| Cooke lens 1, 1 mm | v2 | 1806 | 0.96, 1.77, 3.27 | 1.66 | 0.66 | 25.0° | 38.9 s |
| Cooke lens 1, 1 mm | bound `h` | 2779 | 0.74, 1.10, 1.99 | 1.66 | 0.58 | 27.1° | 20.6 s |
| Cooke lens 1, 1 mm | bound `sqrt 2 h` | 1517 | 1.01, 1.41, 1.94 | 1.66 | 0.91 | 29.9° | 6.7 s |
| hex prism, 5 mm | v2 | 68 | 1.40, 2.19, 2.21 | 1.23 | 0.71 | 28.2° | 0.0 s |
| hex prism, 5 mm | bound `sqrt 2 h` | 76 | 1.06, 1.46, 1.78 | 1.23 | 0.87 | 29.4° | 0.0 s |
| bar, 5 mm | v2 | 179 | 1.57, 2.10, 2.31 | 1.41 | 0.63 | 25.1° | 0.0 s |
| bar, 5 mm | bound `sqrt 2 h` | 213 | 1.18, 1.57, 2.01 | 1.41 | 0.87 | 29.1° | 0.1 s |
| two slabs, 5 mm (metal) | v2 | 63 | 1.58, 2.00, 2.13 | 1.41 | 0.66 | 30.5° | 0.0 s |
| two slabs, 5 mm (metal) | bound `sqrt 2 h` | 73 | 1.13, 1.61, 1.84 | 1.41 | 0.87 | 30.4° | 0.1 s |

Gmsh's share at size on the same inputs: slab 0.67, hex prism 0.28, bar 0.72, two slabs 0.85 (both solids together).
A bound of `h` overshoots (the median interior edge 0.71 to 0.74 `h`, 4.3 times Gmsh's nodes on the slab, fewer edges at
size than with no bound); `sqrt 2 h` puts the median at `h` and 87% to 91% of edges at size, the most of the three. The
interior edges past `sqrt 2 h` are in the exception: tets on surface edges up to 1.75 `h`, which the frozen driver never
splits, and what `improve`'s flips and smoothing make afterwards.

The first sized run of the slab took 442 s: the frozen driver found each queued tet by a linear scan of every tet,
rescanned for the tets around each new node and rebuilt the interior flags after each insertion, which is quadratic once
thousands of points go in (rule v2 inserted 0 to 149).

## Decision

1. **`rumi-mesh-tet` gains `refine_frozen_sized(recovered, bound, max_edge, max_nodes)`**: the frozen driver with E4-08's
   size rule, a tet with an edge longer than `max_edge` is bad too. A size-bad tet whose circumcentre does not go in joins
   the exception as a radius-edge-bad one does, so a tet on a surface edge longer than `max_edge` ends there; the boundary
   is still never split. `InvalidBound` for a `max_edge` that is not finite and positive. `refine_frozen` is unchanged
   (the same body with no bound) and its tests are untouched.
2. **`mesh_solids`, `mesh_solids_with_faces`, `mesh_parts` and the runs on them pass `sqrt 2 h`**
   (`INTERIOR_SIZE_BAND`, `crates/rumi-mesh-inhouse/src/lib.rs`): the top of the band in which the project already
   counts an edge at size (doc 14's size share). It is the soft target of the user's direction: not `h`, which pushes
   the whole interior under the target, and no constant fitted to one input, the band being the measure the earlier
   records were judged by.
3. **The frozen driver keeps its tets' index and interior flags from each insertion** (`constrained::Changed`: the
   cavity's tets, the new ones in ascending id order, the tets moved into freed slots), instead of scanning. It queues
   the same tets in the same order, so the meshes do not change: the unsized runs above give the node and tet counts
   they gave before the change, and a debug-build check compares the kept index and flags with a scan at the end of
   every run. `refine` (the splitting driver) is unchanged. The sized slab's refinement fell from 442 s to 0.9 s.
4. **`size_mm` is the target edge length, not a bound on every edge**, documented as such for both meshers (`rumi-mcp`
   request schema, `docs/agent-guide.md`): Gmsh's `Mesh.MeshSizeMax`; in-house, curves cut into pieces of at most
   `size_mm`, surface triangles refined to an area of 1.5 equilateral triangles on it, and the interior refined until no
   tet outside the driver's exception has an edge over `sqrt 2 size_mm`. The driver's bound does not survive into the
   delivered mesh: its exception (tets on longer surface edges, at acute input features, or whose circumcentre was
   refused) keeps longer edges, and `improve`, which runs after it and is unchanged, can lengthen edges by its flips,
   insertions and smoothing (3567 of the slab's 20986 final tets have an interior edge over sqrt 2 `h` and no surface
   edge over it, the worst 2.12 `h`; review round 1). What is promised of the output is the band's share, held by the
   test against Gmsh's.

5. **An in-house run's tool version is the crate's version and the mesher's revision** (`0.1.0+mesher.1`,
   `TOOL_VERSION` in `crates/rumi-mesh-inhouse/src/lib.rs`), as a Gmsh run's is Gmsh's version. A run id hashes the
   tool's version (ADR-0010), and the crate's version alone did not change when the mesher did, so a runs folder holding
   an in-house run of the same request reused its old mesh after this change, as after every earlier change to the
   mesher. The revision is raised with any change that can give a request another mesh. Every in-house run id, and the
   id of every run downstream of one, changes once with this ADR (the user, 2026-12-09, against documenting the reuse).

New tests, no changed one: `crates/rumi-mesh-tet/tests/frozen_sized.rs` (the driver's postconditions on the hex prism
and the slab, a bound no edge reaches giving `refine_frozen`'s mesh bit for bit, `InvalidBound`) and
`crates/rumi-mesh-inhouse/tests/interior_size.rs` (the slab at 0.1 mm: every check, R6, the median interior edge in the
band, more edges at size than Gmsh's) and `crates/rumi-mesh-inhouse/tests/revision.rs` (an in-house run's version is
the crate's and more, and its id is not its inputs' id under the crate's version alone).

## Consequences

- In-house meshes get denser where the surface was coarser than the interior needed: 2.4 times the nodes on the slab,
  1.1 to 1.3 times on the prism, bar and two slabs, 0.84 times on Cooke lens 1, whose improvement pass had been adding
  more points for the dihedral than sizing adds. Results on in-house meshes move with the mesh; the existing tests'
  tolerances are what decide whether they still hold.
- `improve` has less to do on a sized interior: the wall times above fell on lens 1 (38.9 s to 6.7 s) and the slab
  (22.3 s to 7.7 s).
- The driver's exception grows with size-only refusals at the surface (840 of 22087 tets on the slab). It promises less
  than before only on paper: `improve` ignores it, and R6 holds over the whole mesh.
- The node cap is unchanged (100 nodes per surface node). The interior's node count grows as the volume over `h^3` and
  the surface's as its area over `h^2`, so a thick solid meshed fine can now reach the cap where it did not: `NodeCap`,
  reported as `invalid_mesh`; a larger `size_mm` or `mesher: gmsh` is the way round, which the guide's `invalid_mesh`
  row now says (it said only "try a smaller `size_mm`").
- Not measured: the triplet's barrel and lenses 2 and 3, the Cooke barrel, any `h` but those above, the debug profile.

## Alternatives

- **Document `size_mm` as sizing the surface only** (the other answer offered): the user chose to size the interior.
- **A bound of `h`**: measured above; it overshoots Gmsh's density on the slab by 4.3 times and puts fewer edges at size
  than no bound.
- **A circumradius bound**: a second quantity to explain beside the edge length the band and the guide use, for no
  measured gain.
- **Size as a penalty in `improve`'s objective** (the user's "continuous penalty" of 2026-11-21): a weight between
  dihedral and length, the constant fitted to inputs the same direction ruled out; the driver's bound keeps `improve`
  as specified.
- **Split the surface too**: the frozen boundary is E4-09's premise (the boundary returned is the boundary received,
  which the overlay and the named faces rely on); surface edges over `h` are the surface mesher's, a separate change.

[#2319]: https://github.com/ELEOptics/rumi/issues/2319
[#2336]: https://github.com/ELEOptics/rumi/issues/2336
[#2535]: https://github.com/ELEOptics/rumi/issues/2535
