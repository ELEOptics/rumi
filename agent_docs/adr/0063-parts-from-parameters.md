# ADR-0063: Parts from parameters are solids of revolution built by rumi's kernel, tagged from construction

Status: proposed
Date: 2026-12-07

Roadmap row `own-meshers` (R17; backlog E4-18), spec `agent_docs/specs/E4-18-parts-from-parameters.md`.
Builds on ADR-0060 (Phos passes the part's geometry; later, "part parameters, which rumi's kernel builds as a
tagged B-rep and meshes in-house"), ADR-0032 and ADR-0054 (a given face tag is kept; only an untagged face gets
`brep:<i>`), ADR-0009 (units at boundaries) and ADR-0014 (rumi knows no optics). Numbered 0063 because 0057
to 0059 are taken by plans in flight and 0060 to 0062 by the rows before this one.

## Context

A shipped Phos meshes with rumi's own meshers (roadmap, `### STOP for Phos`), and the in-house path names no
face: `rumi-step` sets no tag, so a mesh of a STEP has `brep:<i>` faces that mean nothing to a load case, and
the `<stem>.faces.json` that names `opt:` faces is read by the Gmsh path only. Phos generates its geometry
first (a mirror blank, lenses, a barrel, spacers, a retainer) and imports CAD after. For generated geometry
the file is a detour: Phos knows the parameters, and a STEP written from them would have to be matched back
to them (row `step-faces` does that for imported CAD).

Three things had to be fixed: where the builders live, how a part is parametrised, and what its faces are
called.

## Decision

**A new crate, `rumi-parts`**, between `rumi-brep` and the meshers. It depends on `rumi-core`, `rumi-nurbs`
and `rumi-brep` only, and builds through `BrepBuilder`: no mesher, no file format, no optics. Each builder
takes a `BrepChecker` and gives it to the builder, so a caller above `rumi-validate` (the in-house mesher)
runs the B-rep checks on every part while `rumi-parts` itself stays a data crate.

**Every part is a solid of revolution** about the `z` axis of its own frame (`rumi_nurbs::Frame`: an origin
and two axes, so a part is placed without a transform step). A part is a closed chain of segments in the
`(r, z)` half-plane: a plane (`z` constant), a cylinder (`r` constant) or a sphere cap (an arc from the axis
to a circle). Surfaces are the analytic kinds of `rumi-nurbs`; a pcurve on a plane is the exact affine image
of its edge, and on a cylinder or sphere the lifted kind, as the STEP reader builds them, so a generated part
and an imported one are the same kind of `Brep` to the mesher and the mass integrals.

- A cylinder of one face has a seam edge (as `rumi-validate`'s `unit_cylinder` fixture). A mirror blank's rim
  is four quarter cylinders with no seam, so the mesh has nodes on `+x`, `+y`, `-x` and `-y` at both ends of
  the rim: the points a kinematic support names (ADR-0019).
- A sphere cap takes its sphere's poles off the part's axis (the sphere's own axis is the part's `x`). The cap
  then has no pole and no seam: one loop, the rim circle, meshed in `(u, v)` like any face. The half-angle the
  rim subtends at the centre of curvature must be under 45 degrees (`CAP_HALF_ANGLE_LIMIT_DEG`); at or over it
  the builder returns `NotImplemented`.
- The seam-free reader is row AI's, not merged. When it lands, the seams of the one-face cylinders are
  rebuilt on it (one `Revolve::cylinder` function); nothing else in the builders changes.

**Parameters are typed** (`Length`, `Angle`, `Frame`; an optical face is `Profile::Flat` or
`Profile::Sphere { radius }`, the radius signed: positive when the centre of curvature is on the `+z` side of
the face's vertex). Parameters are refused, never repaired: a value no part can have is
`PartError::Parameter`, naming the part and the parameter.

| Part | Parameters | Faces |
| -- | -- | -- |
| `MirrorBlank` | radius, thickness on the axis, the optical face's profile and id, pads (centre by distance and azimuth, radius) | `opt:<n>` (vertex at the origin, facing `-z`), `<name>:back`, `<name>:rim0` to `rim3` (rim `k` spans 90 `k` to 90 (`k` + 1) degrees from `x`), `<name>:pad<k>` |
| `Lens` | semi-diameter, centre thickness, front and back profile, each with an optional aperture, the first optical id | `opt:<n>` (front, facing `-z`), `opt:<n + 1>` (back), `<name>:rim`, `<name>:seat0` and `<name>:seat1` (the flat annulus around a front or back face that stops at its aperture) |
| `Barrel` | outer radius, bore steps (radius, length) from `end0` | `<name>:outer`, `<name>:end0`, `<name>:end1`, `<name>:bore<k>`, `<name>:seat<k>` (the shoulder between steps `k` and `k + 1`) |
| `Ring` (a spacer or a retainer) | inner and outer radius, length | `<name>:inner`, `<name>:outer`, `<name>:end0`, `<name>:end1` |

**Tags.** An optical face is `opt:<n>`, `n` given by the caller (`CONVENTIONS.md`, Meshes: phos-core's surface
id; rumi reads nothing into it). Every other face is a datum, `<name>:<face>`: `<name>` is the part's name,
which the caller gives and which is also the part's mesh region, and `<face>` is fixed per part kind by the
table above. A name is not empty, holds no `:` and is not `opt` or `brep`. In an assembly the caller keeps
the names and the optical ids distinct; the surface mesher puts two faces of one tag under one key (ADR-0032).
The scheme is `fixtures/mirror/`'s (`mirror:back`, `mirror:rim0`, `mirror:pad0`), so a request written for
the Gmsh fixture names the same faces on a generated mirror.

## Alternatives

- A module in `rumi-brep`: no new crate, but the kernel crate would hold a catalogue of optomechanical parts,
  and every consumer of `rumi-brep` would build them.
- Write a STEP from the parameters and read it back: the tags would be lost in the file and matched again by
  geometry (row `step-faces`), and a seam-free cylinder would wait for row AI.
- A general profile (`(r, z)` points with arcs) as the public parameter: more shapes, but no fixed face names,
  so a load case could not name a seat before the part exists. The engine (`revolve.rs`) is that profile
  walker; the public types are the five parts.
- A sphere cap with its pole on the axis, a meridian seam and a `Singular` trim, as an imported cap has: the
  surface mesher's chart path, limited to one pole and 45 degrees. Off-axis poles need neither.
- Tags by index (`face:<i>`): shorter, and meaningless to a person reading a request.

## Consequences

- A generated part needs no file and no face map; its tags reach the mesh unchanged
  (`rumi_mesh_inhouse::mesh_parts`), so a request names `opt:0` or `barrel:seat1` on the in-house path.
- `rumi_brep::mass::face_area` is new and public: the area of one face, for the closed-form check of an
  optical face.
- The part kinds and their face names are a contract with Phos once it passes parameters (spec E4-18, the
  `parts` field of spec E8-01): a renamed face is a breaking change.
- Shapes outside the table (a cone, a chamfer, a non-circular rim, a cell with threads, a lens of 45 degrees
  or more) are `NotImplemented` or not expressible: they come as STEP (row `step-faces`) until a part needs
  them.
- Revisit when row AI's seam-free faces merge (the seams go), when AW's hex lenses need a lens cross-section
  (the same parameters feed `rumi-mesh-axi`), or when a part needs a face this table does not have.
