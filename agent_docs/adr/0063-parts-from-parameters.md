# ADR-0063: Parts from parameters are solids of revolution built by rumi's kernel, tagged from construction

Status: accepted (2026-12-08, by the user)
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
and `rumi-brep` only, and builds through `BrepBuilder`: no mesher, no file format, no optics (no public name
is an optics word: `rumi-parts/tests/boundary.rs`, as `rumi-kinematic`'s). Each builder
takes a `BrepChecker` and gives it to the builder, so a caller above `rumi-validate` (the in-house mesher)
runs the B-rep checks on every part while `rumi-parts` itself stays a data crate.

**Every part is a solid of revolution** about the `z` axis of its own frame (`rumi_nurbs::Frame`: an origin
and two axes, so a part is placed without a transform step). A part is a closed chain of segments in the
`(r, z)` half-plane: a plane (`z` constant), a cylinder (`r` constant) or a sphere cap (an arc from the axis
to a circle). Surfaces are the analytic kinds of `rumi-nurbs`; a pcurve on a plane is the exact affine image
of its edge, and on a cylinder or sphere the lifted kind, as the STEP reader builds them, so a generated part
and an imported one are the same kind of `Brep` to the mesher and the mass integrals.

- A cylinder of one face has a seam edge (as `rumi-validate`'s `unit_cylinder` fixture; seam-free since the
  amendment in Consequences). A disc's rim
  is four quarter cylinders with no seam, so the mesh has nodes on `+x`, `+y`, `-x` and `-y` at both ends of
  the rim: the points a kinematic support names (ADR-0019).
- A sphere cap takes its sphere's poles off the part's axis (the sphere's own axis is the part's `x`). The cap
  then has no pole and no seam: one loop, the rim circle, meshed in `(u, v)` like any face. The half-angle the
  rim subtends at the centre of curvature must be under 45 degrees (a private constant of `rumi-parts`, stated in the error); at or over it
  the builder returns `NotImplemented`.
- The seam-free reader is row AI's, not merged. When it lands, the seams of the one-face cylinders are
  rebuilt on it (one `Revolve::cylinder` function); nothing else in the builders changes. (Done: row AI
  merged and the cylinders were rebuilt; see the 2026-12-08 amendment in Consequences.)

**Parameters are typed** (`Length`, `Angle`, `Frame`; a disc's front and a cap face are `Profile::Flat` or
`Profile::Sphere { radius }`, the radius signed: positive when the centre of curvature is on the `+z` side of
the face's vertex). Parameters are refused, never repaired: a value no part can have is
`PartError::Parameter`, naming the part and the parameter. A frame whose axes are not unit and orthogonal within `MATERIAL_TENSOR`
(1e-9 on each dot product, the bound a material frame's triad meets) is refused, not normalised: a caller's
frame off by more than round-off is a frame the caller did not mean.

| Part | Parameters | Faces |
| -- | -- | -- |
| `Disc` | radius, thickness on the axis, the front face's profile and optional tag, pads (centre by distance and azimuth, radius) | `front_tag` (default `<name>:front`; vertex at the origin, facing `-z`), `<name>:back`, `<name>:rim0` to `rim3` (rim `k` spans 90 `k` to 90 (`k` + 1) degrees from `x`), `<name>:pad<k>` |
| `CappedDisc` | radius, thickness on the axis, front and back cap (`CapFace`: profile and an optional cap radius), optional front and back tags | `front_tag` (default `<name>:front`; facing `-z`), `back_tag` (default `<name>:back`), `<name>:rim`, `<name>:seat0` and `<name>:seat1` (the flat annulus around a cap that stops at its cap radius) |
| `Barrel` | outer radius, bore steps (radius, length) from `end0` | `<name>:outer`, `<name>:end0`, `<name>:end1`, `<name>:bore<k>`, `<name>:seat<k>` (the shoulder between steps `k` and `k + 1`) |
| `Ring` (a spacer or a retainer) | inner and outer radius, length | `<name>:inner`, `<name>:outer`, `<name>:end0`, `<name>:end1` |

**Tags.** Every face is a datum, `<name>:<face>`: `<name>` is the part's name, which the caller gives and
which is also the part's mesh region, and `<face>` is fixed per part kind by the table above. A disc's front and
a capped disc's two caps take the tag the caller gives (`front_tag`, `back_tag`), an opaque string; absent, they
are `<name>:front` and `<name>:back`. phos-core passes `opt:<n>` there (`CONVENTIONS.md`, Meshes: its surface
id); the crate formats no `opt:` prefix and reserves no `opt` name. A name is not empty, holds no `:` and is
not `brep`; a given tag is not empty and does not start with `brep:` (an untagged face's form). A tag given to
two faces of one part is `PartError::Parameter`. In an assembly a tag two parts give is refused
(`rumi_mesh_inhouse::mesh_parts` and `mesh_parts_run`: `Failed` `parts`, `invalid_request` over MCP), because
the surface mesher would put the two faces under one key (ADR-0032) and a load on it would load both; two
parts of one name are `NotImplemented`, as two STEP solids of one product are. The scheme is
`fixtures/mirror/`'s (`mirror:back`, `mirror:rim0`, `mirror:pad0`), so a request written for the Gmsh fixture
names the same faces on a generated disc named `mirror` with `front_tag` `opt:0`.

The parts are named by their geometry, not by an optical element (rumi knows no optics, ADR-0014): the row
first named them `MirrorBlank` and `Lens`, with a numeric `optical_id` the crate formatted as `opt:<n>`; review
renamed them before merge.

## Alternatives

- A module in `rumi-brep`: no new crate, but the kernel crate would hold a catalogue of parts,
  and every consumer of `rumi-brep` would build them.
- Write a STEP from the parameters and read it back: the tags would be lost in the file and matched again by
  geometry (row `step-faces`), and a seam-free cylinder would wait for row AI.
- A general profile (`(r, z)` points with arcs) as the public parameter: more shapes, but no fixed face names,
  so a load case could not name a seat before the part exists. The engine (`revolve.rs`) is that profile
  walker; the public types are the five parts.
- A sphere cap with its pole on the axis, a meridian seam and a `Singular` trim, as an imported cap has: the
  surface mesher's chart path, limited to one pole and 45 degrees. Off-axis poles need neither.
- Tags by index (`face:<i>`): shorter, and meaningless to a person reading a request.
- Parts named as optical elements (`MirrorBlank`, `Lens`) with a numeric id the crate formats as `opt:<n>`: what
  Phos calls them, but rumi would read optics into a part and own phos-core's tag form. The caller gives the tag.

## Consequences

- A generated part needs no file and no face map; its tags reach the mesh unchanged
  (`rumi_mesh_inhouse::mesh_parts`), so a request names the caller's `opt:0` or `barrel:seat1` on the in-house
  path.
- `rumi_brep::mass::face_area` is new and public: the area of one face, for the closed-form check of a
  cap face.
- The part kinds and their face names are a contract with Phos once it passes parameters (spec E4-18, the
  `parts` field of spec E8-01): a renamed face is a breaking change.
- Shapes outside the table (a cone, a chamfer, a non-circular rim, a cell with threads, a cap of 45 degrees
  or more) are `NotImplemented` or not expressible: they come as STEP (row `step-faces`) until a part needs
  them.
- Amended 2026-12-08 with branch `engines/seam-free-parts`: the step row AI unblocked, as this spec said. A
  one-face cylinder (a ring's and a barrel's walls and bores, a capped disc's rim) is built seam-free on row AI's
  B-rep (plan [#2664]): a full-turn face over the angle's whole period whose two loops are its rims, each one
  closed edge, the lower rim the outer loop (turning `+1`, `-1` on a reversed bore) and no seam edge or
  generator line, as the STEP reader gives the same solid; only `Revolve::cylinder` changed. A disc's quarter
  faces keep their four generator lines (the support nodes at `+x`, `+y`, `-x` and `-y`). A sphere cap keeps
  this ADR's poles off the part's axis rather than row AI's rim loop and one-trim `Singular` pole loop: its
  surface does not close on itself, its one rim loop does not turn, and row AI's checker accepts it
  (`rumi-parts/tests/seam_free.rs`).
- Revisit when row AI's seam-free faces merge (the seams go: done, above), when AW's hex meshes need a capped disc's cross-section
  (the same parameters feed `rumi-mesh-axi`), or when a part needs a face this table does not have.

[#2664]: https://github.com/ELEOptics/rumi/issues/2664
