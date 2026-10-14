# ADR-0025: CAD healing on the Gmsh path is an explicit per-STEP heal map

Status: proposed
Date: 2026-10-13

Plan: #659 (row M, "CAD healing"), milestone M1. Builds on ADR-0022 (healing starts from the barrel cut), ADR-0002
(clean room), ADR-0019 (no MPCs, so no tied contact) and ADR-0023 (`opt:` face numbering).

## Context

ADR-0022 left healing to a later row and recorded the one method the probes support: cut the barrel by each lens
(`occ.cut`, `removeTool=False`), then `fragment` with `Geometry.OCCBooleanGlue` 0. It passes for Lens 1 and Lens 3
of the Cooke export once Lens 2, `Image Plane` and the free curves are removed (`agent_docs/knowledge/12-cad-healing.md`,
`probe4.py`, "Lens 1 and Lens 3 only"). Which bodies to drop and which body yields to which is a judgement no probe
supports automating: the probes cover one file. A cut whose tool leaves the model before `fragment` leaves orphan
surfaces that no tried API removes (`11-quirks.md`, 2026-10-11 entries); a tool that enters the `fragment` has its
faces consumed. The healing needs an input form, and `mesh_step`'s public API is consumed by phos-core.

## Decision

Healing is an explicit heal map, a sidecar `<stem>.heal.json` beside the STEP, as `<stem>.faces.json` already is. It
is copied into the run as a hashed input `heal.json` and read by `mesh.py`. It holds `drop`, a list of solid names,
and `cut`, a list of `[object, tool]` name pairs. `mesh.py` applies it before `fragment`: first every `drop` solid
(and every curve with no adjacent surface), then each `cut` (the object cut by the tool, `removeTool=False`, the result
keeping the object's name). A `cut` tool may not be dropped, so every tool enters the `fragment` and no orphan face can
arise; an unknown or repeated name, or a dropped tool, fails with a `heal.json:` prefix naming it. After `generate(3)` of a run with a heal map, `mesh.py` calls `removeDuplicateNodes()`: the `cut` and `fragment` leave
coincident nodes on the seam, which `rumi-validate` `conformity` rejects (`11-quirks.md`, 2026-10-14). Without the file the
run is unchanged. The face identity the healed model needs is the existing point face map, located after the boolean.

## Consequences

- No public Rust API changes: `mesh_step`, `MeshSpec` and `Error` stay, and every caller (`rumi mesh`, the MCP `mesh`
  tool) gets the sidecar with no DTO change.
- The user states which bodies yield, so the heal never trims an optical face on a guess. A new export needs its map
  written by hand.
- `mesh.py` is a hashed input, so adding the sidecar changes every gmsh run id once (protocol v6).
- Lens 2 stays unhealed: the map can express its drop, not a trim of its optical face or its contact (ADR-0022).
- Revisit when a second real export shows a rule for choosing the yielding body (automatic overlap detection), or when
  the M1 demo fails.

## Alternatives

- A `MeshSpec` field: a public API phos-core consumes, and every request DTO grows.
- A key in `faces.json`: every top-level key there is a face name (`agent_docs/oracles/gmsh.md`).
- Automatic overlap detection: no probe says which body yields.
- A post-cut orphan check instead of refusing a dropped tool: no map this ADR allows can reach it.
