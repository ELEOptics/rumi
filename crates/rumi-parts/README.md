# rumi-parts

Optomechanical parts built from parameters as tagged `rumi_brep::Brep` solids (roadmap row `own-meshers`, R17;
spec E4-18, ADR-0063): a mirror blank, a lens, a barrel, a spacer and a retainer. No file is read and no face
map is needed: every face has its tag from construction, and the tags reach the mesh unchanged
(`rumi_mesh_inhouse::mesh_parts`). rumi reads no optics into a part (ADR-0014): an optical face is a tag.

Depends on `rumi-core`, `rumi-nurbs` and `rumi-brep` only. A builder takes a `rumi_brep::BrepChecker` and
passes it to `BrepBuilder`, so a caller above `rumi-validate` checks every part (`BrepChecks`), and this crate
uses `rumi-validate` in its tests only.

## Key types

- `PartSpec::{MirrorBlank, Lens, Barrel, Spacer(Ring), Retainer(Ring)}`, `PartSpec::build(checker) -> Result<Part, PartError>`;
  each parameter struct has the same `build`.
- `Part { name, brep }`: one solid, every face tagged. `solid()`, `face_ids()`, `tags()`, `face(tag)`.
- `Frame` (`rumi_nurbs::Frame`, re-exported) places a part: it is a solid of revolution about the frame's
  `z`, from the frame's origin towards `+z`. `axis_frame()` is the global frame.
- `Profile::{Flat, Sphere { radius }}`: an optical face. The radius is signed: positive when the centre of
  curvature is on the `+z` side of the face's vertex.
- `PartError::{Parameter { part, detail }, NotImplemented { what }, Build { part, detail }}`; `From<PartError>
  for rumi_core::Error` (`Failed { what: "parts" }` or `NotImplemented`). Parameters are refused, never repaired.

| Part | Parameters | Face tags |
| -- | -- | -- |
| `MirrorBlank` | `radius`, `thickness` (on the axis), `optical`, `optical_id`, `pads: Vec<Pad { radial, azimuth, radius }>` | `opt:<n>` (vertex at the origin, facing `-z`), `<name>:back`, `<name>:rim0` to `rim3` (four quarter cylinders, rim `k` from 90 `k` degrees), `<name>:pad<k>` (discs on the back) |
| `Lens` | `semi_diameter`, `centre_thickness`, `front` and `back: LensFace { profile, aperture }`, `first_optical_id` | `opt:<n>` (front), `opt:<n + 1>` (back), `<name>:rim`, `<name>:seat0`, `<name>:seat1` (the flat annulus around a face that stops at its aperture) |
| `Barrel` | `outer_radius`, `bore: Vec<BoreStep { radius, length }>` from `end0` | `<name>:outer`, `<name>:end0`, `<name>:end1`, `<name>:bore<k>`, `<name>:seat<k>` (the shoulder between steps `k` and `k + 1`) |
| `Ring` | `inner_radius`, `outer_radius`, `length` | `<name>:inner`, `<name>:outer`, `<name>:end0`, `<name>:end1` |

A name is the part's mesh region and the prefix of its datum tags: not empty, no `:`, not `opt` or `brep`.

## How it is built

`src/revolve.rs` walks a profile in the `(r, z)` half-plane: `circle` (a rational arc edge, `n` to a turn),
`plane`, `cylinder` and `cap` (a sphere cap), then `finish`. Planes carry the exact affine image of each edge
as its pcurve; cylinders and spheres carry lifted pcurves, as the STEP reader builds them.

- A cylinder of one face has a seam edge, as `rumi-validate`'s `unit_cylinder`. When the seam-free reader (row
  AI) lands, `Revolve::cylinder` is rebuilt on it and nothing else changes. A mirror's rim is four quarter
  cylinders with no seam.
- A sphere cap's sphere has its poles off the part's axis (the sphere's own axis is the part's `x`), so the cap
  has no pole and no seam. The half-angle its rim subtends at the centre of curvature must be under
  `CAP_HALF_ANGLE_LIMIT_DEG` (45 degrees), else `NotImplemented`.

## Test

`cargo test -p rumi-parts`: volumes and face areas against closed forms (`rumi_brep::mass::properties`,
`mass::face_area`) to `MASS_REL` (`tests/tolerances.rs`), every part through `BrepChecks`, every face tagged
once, bad parameters refused. `-- --nocapture` prints the measured numbers.
