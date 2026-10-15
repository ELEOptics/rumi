# ADR-0025: CAD healing on the Gmsh path is an import boolean tolerance on every run, with a per-STEP heal map as the override

Status: accepted
Date: 2026-10-13
Revised: 2026-10-14 (CR #686, accepted on #687)

Plan: #659 (row M, "CAD healing"), milestone M1. Builds on ADR-0022 (healing starts from the barrel cut), ADR-0002
(clean room), ADR-0019 (no MPCs, so no tied contact) and ADR-0023 (`opt:` face numbering). Accepted at the M1 re-demo of plan #659
(#722, 2026-10-15).

## Context

ADR-0022 left healing to a later row and recorded the one method the probes support: cut the barrel by each lens
(`occ.cut`, `removeTool=False`), then `fragment` with `Geometry.OCCBooleanGlue` 0. It passes for Lens 1 and Lens 3
of the Cooke export once Lens 2, `Image Plane` and the free curves are removed (`agent_docs/knowledge/12-cad-healing.md`,
`probe4.py`, "Lens 1 and Lens 3 only"). Which bodies to drop and which body yields to which is a judgement no probe
supports automating: the probes cover one file. A cut whose tool leaves the model before `fragment` leaves orphan
surfaces that no tried API removes (`11-quirks.md`, 2026-10-11 entries); a tool that enters the `fragment` has its
faces consumed. The healing needs an input form, and `mesh_step`'s public API is consumed by phos-core.

## Context addendum (CR #686)

The user rejected a heal that exists only when a sidecar is written (#685: "healing must handle defects expected in
most imports"). `12-cad-healing.md` ("Defect table", "Lens 2 root cause") measures what a boolean tolerance does:
at `Geometry.ToleranceBoolean` 1e-3 mm. Two setups give the numbers. "Lens 1 and Lens 3 bond to the barrel with no
cut" comes from a drop-only map at 1e-3 (`lens1_and_lens3_bond_without_a_cut`). The 4 regions and the shared triangles
244 / 210 / 196 (the exported Lens 2 meshes as its own region; no coincident nodes) come from `exp_full.py`, which
removes the Image Plane, cuts the barrel by all three lenses and fragments with the barrel as the object
(`agent_docs/plans/659-cad-healing/lens2-root-cause/exp_full.py:18-25`). The cost, measured: 7 near
flat tets (minSICN < 0.01: 5 in the barrel, 2 in Lens 2), and the 24 split interface faces of Lens 1 and Lens 3 merge
into 2 each. Lens 2's contact with the barrel is a 0.09 um rim-in-bore gap that no `cut` removes; the tolerance closes it.

## Decision

Healing has two parts.

1. **An import boolean tolerance on every run.** `mesh.py` sets `Geometry.ToleranceBoolean` before the heal and the
   `fragment`. The default is `rumi-core::tolerance::IMPORT_BOOLEAN` (1e-3 mm, 1 um, the scale of the measured
   defects) and it is adjustable per request: `MeshSpec.boolean_tolerance` and the mesh request's
   `boolean_tolerance_mm` (positive; `<= 0` is `invalid_request` before any run). It is written to `params.json` as
   `boolean_tolerance_mm`, so it is part of the run id. Free curves (curves with no adjacent surface) are removed on
   every run, with or without a heal map.
2. **An explicit per-STEP heal map as the per-file override**, a sidecar `<stem>.heal.json` beside the STEP, as
   `<stem>.faces.json` already is. It is copied into the run as a hashed input `heal.json` and read by `mesh.py`. It
   holds `drop`, a list of solid names, and `cut`, a list of `[object, tool]` name pairs. `mesh.py` applies it before
   `fragment`: first every `drop` solid, then each `cut` (the object cut by the tool, `removeTool=False`, the result
   keeping the object's name). A `cut` tool may not be dropped, so every tool enters the `fragment` and no orphan face
   can arise; an unknown or repeated name, or a dropped tool, fails with a `heal.json:` prefix naming it. A file that
   the tolerance does not heal (a rim that must yield, an `Image Plane` to drop) gets its map; a file the tolerance
   heals needs none.

After `generate(3)` of every run, with a heal map or without, `mesh.py` calls `removeDuplicateNodes()`: the `cut` and
`fragment` leave coincident nodes on the seam (247 of 8495 with the cut off, CR #686), which `rumi-validate`
`conformity` rejects (`11-quirks.md`, 2026-10-14). The face
identity the healed model needs is the existing point face map, located after the boolean.

## Verdict

M1 of plan #659 tested the decision on the exported Cooke STEP. With its `heal.json` (Lens 1 and Lens 3 cut out of
the barrel wall they cross by about 1 µm; Lens 2 and the Image Plane dropped), the 1 µm import tolerance and the node
merge, `mesh_step` gives the regions Barrel, Lens 1 and Lens 3 with every `rumi-validate` check run and no violation;
Lens 1 and Lens 3 share 244 and 196 triangles with the barrel (`crates/rumi-mesh-gmsh/tests/cooke.rs`,
`cooke_heals_lens1_and_lens3`). Each optical face's meshed area falls within its bound of the CAD area (opt:0 297.38
against 297.97 mm², bound 1.46; `cooke_optical_faces_keep_their_areas`). Without a sidecar the export passes every
check (`cooke_without_heal_json_passes_every_check`). Go (user, #722).

Decision as built: unchanged. Lens 2 stays dropped in the Cooke's map (follow-on #696).

## Consequences

- No public Rust function changes: `mesh_step` and `Error` stay. `MeshSpec` gains `boolean_tolerance`. No phos-core or
  phos code builds a `MeshSpec` (neither repo references `rumi` in its `.rs` or `Cargo.toml`), so no follow-up is needed
  in either. The mesh request gains an optional key.
- In this plan the Cooke keeps Lens 2 dropped (CR #695; `12-cad-healing.md`, "Why Lens 2 stays dropped at the import
  tolerance"; follow-on #696).
- Every gmsh run's `params.json` gains `boolean_tolerance_mm` and `mesh.py` changes, so every gmsh run id changes once
  (protocol v7).
- Healing is by default: a typical dirty export meshes with no sidecar, because the node merge runs on every run
  (`cooke_without_heal_json_passes_every_check`). The tolerance is global, so it can merge
  features finer than it (the 24 interface faces of Lens 1 and Lens 3 became 2); the request lowers it, or the map
  overrides the file. Near-flat tets can appear (7 in the Cooke at 1e-3); `rumi-validate` reports them.
- The user states which bodies yield in a map, so the map never trims an optical face on a guess. A new export that
  needs it has its map written by hand.
- Revisit when a second real export shows a rule for choosing the yielding body (automatic overlap detection), when a
  second export shows 1e-3 mm is the wrong default.

## Alternatives

- Opt-in tolerance only (the heal map alone, or a tolerance only when asked): rejected by the user on #687; not
  healing by default.
- A tolerance in `heal.json`: per file, not per request, which the user asked for.
- A `MeshSpec` field for the heal map: a public API phos-core consumes, and every request DTO grows.
- A key in `faces.json`: every top-level key there is a face name (`agent_docs/oracles/gmsh.md`).
- Automatic overlap detection: no probe says which body yields.
- A post-cut orphan check instead of refusing a dropped tool: no map this ADR allows can reach it.
