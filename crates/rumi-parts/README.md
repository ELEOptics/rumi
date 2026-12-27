# rumi-parts

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Parts built from parameters as tagged `rumi_brep::Brep` solids of revolution (roadmap row `own-meshers`, R17;
spec E4-18, ADR-0063): a disc, a capped disc, a barrel, a spacer and a retainer. No file is read and no face
map is needed: every face has its tag from construction, and the tags reach the mesh unchanged
(`rumi_mesh_inhouse::mesh_parts`). rumi reads no optics into a part (ADR-0014): the parts are named by their
geometry, a face Phos calls optical is a tag the caller gives (`front_tag`, `back_tag`, such as `opt:0`), and the
crate formats no `opt:` tag and reserves no `opt` name (`tests/boundary.rs`).

Depends on `rumi-core`, `rumi-nurbs` and `rumi-brep` only. A builder takes a `rumi_brep::BrepChecker` and
passes it to `BrepBuilder`, so a caller above `rumi-validate` checks every part (`BrepChecks`), and this crate
uses `rumi-validate` in its tests only.

## Key types

- `PartSpec::{Disc, CappedDisc, Barrel, Spacer(Ring), Retainer(Ring)}`, `PartSpec::build(checker) -> Result<Part, PartError>`;
  each parameter struct has the same `build`.
- `Part { name, brep }`: one solid, every face tagged. `solid()`, `face_ids()`, `tags()`, `face(tag)`.
- `Frame` (`rumi_nurbs::Frame`, re-exported) places a part: it is a solid of revolution about the frame's
  `z`, from the frame's origin towards `+z`. `x_axis` and `z_axis` must be unit and orthogonal within
  `MATERIAL_TENSOR` (1e-9 on each dot product); otherwise `PartError::Parameter`, never normalised. `axis_frame()` is the global frame.
- `Profile::{Flat, Sphere { radius }}`: a disc's front or a cap face. The radius is signed: positive when the centre of
  curvature is on the `+z` side of the face's vertex.
- `PartError::{Parameter { part, detail }, NotImplemented { what }, Build { part, detail }}`; `From<PartError> for rumi_core::Error` (`Parameter` is `Failed { what: "parts" }`, `Build` is `Failed { what: "part build" }`:
  the builder refused valid parameters, not the caller's fault; `NotImplemented` stays itself). Parameters are refused, never repaired.

| Part | Parameters | Face tags |
| -- | -- | -- |
| `Disc` | `radius`, `thickness` (on the axis), `front: Profile`, `front_tag: Option<String>`, `pads: Vec<Pad { radial, azimuth, radius }>` | `front_tag`, default `<name>:front` (vertex at the origin, facing `-z`), `<name>:back`, `<name>:rim0` to `rim3` (four quarter cylinders, rim `k` from 90 `k` degrees), `<name>:pad<k>` (discs on the back) |
| `CappedDisc` | `radius`, `thickness` (on the axis), `front` and `back: CapFace { profile, cap_radius }`, `front_tag`, `back_tag: Option<String>` | `front_tag`, default `<name>:front`; `back_tag`, default `<name>:back`; `<name>:rim`, `<name>:seat0`, `<name>:seat1` (the flat annulus around a cap that stops at its cap radius) |
| `Barrel` | `outer_radius`, `bore: Vec<BoreStep { radius, length }>` from `end0` | `<name>:outer`, `<name>:end0`, `<name>:end1`, `<name>:bore<k>`, `<name>:seat<k>` (the shoulder between steps `k` and `k + 1`) |
| `Ring` | `inner_radius`, `outer_radius`, `length` | `<name>:inner`, `<name>:outer`, `<name>:end0`, `<name>:end1` |

A name is the part's mesh region and the prefix of its datum tags: not empty, no `:`, not `brep`. A given tag is
not empty and does not start with `brep:`; a tag given to two faces of one part is `PartError::Parameter`.
`Disc::front_face_tag`, `CappedDisc::{front_face_tag, back_face_tag}` give the tag a face gets.

## How it is built

`src/revolve.rs` walks a profile in the `(r, z)` half-plane: `circle` (a rational arc edge, `n` to a turn),
`plane`, `cylinder` and `cap` (a sphere cap), then `finish`. Planes carry the exact affine image of each edge
as its pcurve; cylinders and spheres carry lifted pcurves, as the STEP reader builds them.

- A cylinder of one face (a ring's or a barrel's wall or bore, a capped disc's rim) is a full-turn face with no
  seam edge, as the STEP reader gives it (row AI, plan #2664): its surface spans the whole turn and its two
  loops are its rims, each one closed edge; the lower rim is the outer loop, turning `+1` in angle (`-1` on a
  bore, a reversed face), and the upper the inner, turning the other way. A ring, a barrel or a capped disc has one
  vertex and one edge per circle of its profile and no generator line (`Revolve::full_turn_cylinder`). A disc's rim is four quarter
  cylinders with no seam, their four generator lines at `+x`, `+y`, `-x` and `-y`.
- A sphere cap's sphere has its poles off the part's axis (the sphere's own axis is the part's `x`), so the cap
  has no pole and no seam. The half-angle its rim subtends at the centre of curvature must be under
  45 degrees (a private constant; the `NotImplemented` text states it), else `NotImplemented`.

## Test

`cargo test -p rumi-parts`: volumes and face areas against closed forms (`rumi_brep::mass::properties`,
`mass::face_area`) to `MASS_REL` (`tests/tolerances.rs`), every part through `BrepChecks`, every face tagged
once, bad parameters and repeated tags refused; `tests/seam_free.rs`: no seam edge on a one-face cylinder (its
loops' turns, one edge per circle), the ring's and barrel's volume, area, walls and centroid, the disc's quarter
faces and the caps unchanged; `tests/boundary.rs`: no public name is an optics word.
`-- --nocapture` prints the measured numbers.
