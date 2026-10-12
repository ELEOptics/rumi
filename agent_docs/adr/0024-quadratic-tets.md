# ADR-0024: Quadratic tets live in VolumeMesh as mid-edge arrays beside the corner arrays

Status: proposed
Date: 2026-10-12

Plan: #472 (Bending accuracy), milestone M1, outcomes O1 to O3. Builds on ADR-0006 (in-house Tet4 and Tet10),
ADR-0018 (`export.json` unchanged), ADR-0019 (mounts eliminate components at nodes) and ADR-0021 (the check list
is pinned in tests). Verdict at the M1 demo.

## Context

Tet4 locks in bending (#35), and ADR-0006 promised Tet10, which does not exist. `VolumeMesh` holds `tets:
Vec<[usize; 4]>` and `boundary` triangles; the checkers, conduction, export, VTK writer and every structural entry
read those. A Tet10 needs six more nodes per tet and three per boundary triangle. Where they go decides how many
consumers change, and the v2 mesher's promotion (E4-10) must fill the same place.

## Decision

`VolumeMesh` gains two fields, empty for a Tet4 mesh:

- `tet_mids: Vec<[usize; 6]>`, parallel to `tets`: the mid-edge node of each tet, in VTK_QUADRATIC_TETRA edge
  order (edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3 of the corners).
- `boundary_mids: BTreeMap<String, Vec<[usize; 3]>>`, parallel to `boundary` per tag: the mid-edge nodes of each
  boundary triangle (edges 0-1, 1-2, 2-0).

`tets` and `boundary` keep the four and three corners, so every Tet4 consumer runs unchanged on them. A mesh is
Tet10 when `tet_mids` is non-empty; one entry point serves both orders. Mid-edge indices are mesh indices into
`nodes`.

- **Conduction** on a Tet10 mesh solves Tet4 on the corner nodes and gives each mid-edge node the mean of its
  edge's two corner temperatures. Reactions stay on corners. Quadratic conduction would need Tri6 convection
  integrals that no outcome asks for.
- **Stress** on a Tet10 mesh is one tensor per tet, at its centroid, so `stress.json` keeps its shape (one entry
  per tet in tet id order) and nodal averaging works per tet. Gauss-point and recovered (SPR) stress are not
  produced.
- **Selections** (rollers, face mounts) take a tag's nodes from `VolumeMesh::face_nodes(tag, with_mids)`, so
  they hold mid-edge nodes on a Tet10 mesh.
- **Checks**: the existing `Index` check also covers `tet_mids` and `boundary_mids` (in range; each array
  parallel to its corner array). No new `Check` is added (ADR-0021).
- **Export**: `export.json` keeps listing a face's corner nodes (ADR-0018 unchanged).
- **Re-weighs #94** (`regions` as indices): no consumer outside rumi reads `VolumeMesh` (phos-core and phos read
  `export.json`, checked 2026-10-12), so `regions` stays `Vec<String>`. Re-weigh when a consumer reads
  `VolumeMesh` (E8-02).

Considered: an `Elements` enum (`Tet4(Vec<[usize; 4]>) | Tet10(Vec<[usize; 10]>)`), which makes the checkers,
conduction, export and VTK match on it; and a separate `Tet10Mesh` wrapper type, which doubles every solver entry
point.

## Consequences

- Every Tet4 consumer keeps working on `tets` and `boundary`; the v2 mesher fills the same fields.
- Every `VolumeMesh` struct literal gains `..Default::default()` in the item that adds the fields.
- Two parallel arrays can disagree in length; the `Index` check catches it.
- A thermal run on a Tet10 mesh has Tet4's accuracy; a quadratic temperature is not represented.
- Revisit if a consumer needs quadratic cells (VTK, `export.json`), a quadratic T, or stress at Gauss points.
