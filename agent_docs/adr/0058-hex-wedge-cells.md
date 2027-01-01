# ADR-0058: Hex8 and Wedge6 cells live in VolumeMesh as arrays beside `tets`

Status: accepted 2026-12-06 (decided by the user at plan #2980's M1 demo, [#3013])
Date: 2026-12-06

*Amended by ADR-0109: the error for quad faces in `rumi-ccx` no longer names row AX.*

Plan: [#2980] (Hex8 and Wedge6 elements), milestone M1, work item [#2981]. Follows ADR-0024's pattern; does not supersede it.

## Context

`VolumeMesh` holds Tet4 and Tet10 cells and tagged boundary triangles. R9 (hex lenses in a tet barrel) needs hexahedra
and wedges, and rows AW (the axisymmetric lens mesher), AU (ties) and AX (the triplet's hex lenses) build on whatever
layout this ADR picks. A hex has quadrilateral boundary faces, which `boundary` (triangles only) cannot hold. ADR-0024
put the quadratic tet's extra nodes in arrays beside the corner arrays so that every tet consumer ran unchanged, and
rejected an `Elements` enum that every consumer would match on.

## Decision

`VolumeMesh` gains three public fields, all empty on a tet mesh:

- `hexes: Vec<[usize; 8]>`, nodes in VTK_HEXAHEDRON (12) order.
- `wedges: Vec<[usize; 6]>`, nodes in VTK_WEDGE (13) order.
- `boundary_quads: BTreeMap<String, Vec<[usize; 4]>>`, Quad4 faces in VTK_QUAD (9) order by face tag, beside `boundary`.
  A wedge's two triangular faces stay in `boundary`; its three quad faces go in `boundary_quads`.

One cell order: tets, then hexes, then wedges. `regions` and every per-cell solver input (conductivity, material,
source) are indexed by that order; hex `i` is cell `tets.len() + i`, never `k[i]`. `regions` is not split per kind
(three parallel per-cell inputs at every solver entry were rejected).

A face tag may appear in `boundary`, in `boundary_quads`, or in both. `face_nodes(tag, with_mids)` returns the distinct
nodes over both maps, and a new `face_tags()` lists the union of both maps' tags; consumers that selected faces by
`boundary`'s keys use these instead.

A hex or wedge node that is also a Tet10 mid-edge node (`tet_mids`) is a typed error: a hex or wedge is linear, and a
shared mid-edge node would be a hanging node no element constrains.

Orientation (`CONVENTIONS.md`, Meshes): a Hex8 or Wedge6 cell has positive signed volume (positive Jacobian at every
Gauss point). For a hex, face 0-1-2-3 is counter-clockwise seen from face 4-5-6-7. For a wedge, triangle 0-1-2 is
counter-clockwise seen from triangle 3-4-5. The rule is the signed volume, not a node table: VTK_WEDGE's and
CalculiX's `C3D6` windings may differ from it, so #2983 checks the order the legacy VTK format expects and swaps
nodes 1/2 and 4/5 in the writer if it is opposite, and M3 settles `C3D6`'s order against the pinned `ccx`.

### Consumers

| Consumer | Hexes and wedges |
| -- | -- |
| `rumi-mesh` `face_nodes`, `face_tags`, `per_region` | handled (cell order above) |
| `rumi-mesh` `vtk.rs` `write_vtk` | handled (types 12, 13 after the tets); `read_vtk` and `read_msh` keep refusing them, typed |
| `rumi-mesh` `export.rs` | unchanged: nodal fields and face fields by tag; face areas of quad faces are AX's |
| `rumi-fem` conduction and elastic assembly | handled (M1, M2) |
| `rumi-fem` `element_stress`, `nodal_stress` | typed `NotImplemented` naming AX (M2) |
| `rumi-fem` convection (Robin) on quad faces | typed refusal until AX; faces stay triangles |
| `rumi-ccx` `write_model` | `C3D8`, `C3D6` cards (M3); `write_step`'s `*FILM` on quad faces refused until AX |
| `rumi-validate` `mesh.rs` | its Index check fails loudly on the new arrays; hex checkers are row AW |
| `rumi-mcp` `tools.rs`, `rumi-thermal`, `rumi-structural` | `rumi-structural` selects on `face_tags` (M1); `rumi-thermal::fixed_nodes` refuses quad faces (M1); tools meet no hex until AW |

## Alternatives considered

- An `Elements` enum (ADR-0024's rejected option): every consumer would match on it, and every tet path would change.
- Separate `hex_regions` and `wedge_regions`: three parallel per-cell inputs at every solver entry.
- Each boundary quad stored as two Tri3 in `boundary`: no new map and selections unchanged, but it loses the bilinear
  face integrals AX's Robin faces need, the quad key CalculiX's face numbers need, and quad faces in VTK.
- #94 (`regions` as indices into a region table): re-weighed here. No consumer outside rumi reads `VolumeMesh`
  (checked 2026-12-06), but it changes every literal for no outcome of this row. It stays open.

## Consequences

- Every Tet4 and Tet10 path runs unchanged (ADR-0011: no tet test changes); only two `VolumeMesh` literals list every
  field (`rumi-ccx` `inp.rs`, `lib.rs`) and get `..Default::default()`.
- Until AW, nothing produces a hex mesh, and untouched consumers fail loudly, not silently.
- `CONVENTIONS.md`, Meshes, gains `Quad4 = VTK_QUAD (9)` and the wedge orientation.
- Revisit when `rumi-validate` gains hex checkers (AW), or when a consumer needs a cell kind lookup by cell index.

## Verdict

Go (the user, 2026-12-06, on [#3013], at the M1 demo of plan [#2980]). The Decision stands as built: `hexes`, `wedges`
and `boundary_quads` beside `tets` and `boundary`, one cell order (tets, hexes, wedges) for `regions` and every per-cell
input, and `face_tags()` over both face maps. Measured at M1 ([#2990]):

- Linear-T patch error: brick (Hex8) 1.1e-13 K regular, 5.7e-14 K with an interior node moved; wedge column (Wedge6) 0
  in both.
- Observed orders per halving: brick L2 1.942, 1.985, 1.996 and H1 1.028, 1.009, 1.002; wedge column L2 1.860, 1.957,
  1.989 and H1 0.991, 1.001, 1.000.
- No tet test changed.
- The open VTK check is settled: VTK_WEDGE takes rumi's wedge winding as written, so `write_vtk` swaps no nodes (probe on
  CR [#3003], recorded in `agent_docs/knowledge/11-quirks.md`). `C3D6`'s order is still M3's to settle.

[#2980]: https://github.com/ELEOptics/rumi/issues/2980
[#2981]: https://github.com/ELEOptics/rumi/issues/2981
[#2990]: https://github.com/ELEOptics/rumi/issues/2990
[#3003]: https://github.com/ELEOptics/rumi/issues/3003
[#3013]: https://github.com/ELEOptics/rumi/issues/3013
