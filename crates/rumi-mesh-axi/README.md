# rumi-mesh-axi

Axisymmetric mesher (spec E4-13, roadmap row AW, R9). `mesh_capped_disc(&CappedDisc, &Sizes) -> Result<VolumeMesh, Error>`
maps a `rumi_parts::CappedDisc`'s half-section in `(r, z)` onto structured quads (transfinite interpolation over one
block, or two cut at the smaller seat radius) and revolves them about the part's axis. Quads off the axis become Hex8
cells and quads on the axis become Wedge6 cells, in ADR-0058's layout. No triangulation and no Delaunay step.

- `Sizes { max_edge, sectors }`: `h` in the section and along the rim. `sectors` defaults to `4 ceil(2 pi a / (4 h))`, at least 8, and must be a multiple of 4.
- Tags are the part's (spec E4-18): the two caps (`front_tag`, `back_tag`), `<name>:rim`, `<name>:seat0`, `<name>:seat1`. Hex faces go in `boundary_quads`. The wedges' faces on a cap (its innermost ring) go in `boundary`. All are wound outward.
- Every cell region is the part's `name`. The mesh passes `rumi_validate::validate_cells` (`CellJacobian`, `CellFaces`), or the call is `Error::Failed`.
- Errors: `InvalidInput` for sizes no mesh can have, `Part` for the part's own refusal, `Failed { what: "map" }` for a folded cell.

Test: `cargo test -p rumi-mesh-axi`. `tests/capped_disc.rs` covers a flat disc's counts and its exact inscribed
prism, and the triplet's three lenses against their closed forms within the chord bound.
`tests/band.rs` holds R9's band on one lens against `mesh_parts` + `promote` (Tet10 displacement, Tet4
temperature, ADR-0024): about a minute of CPU, the Tet10 runs most of it.
