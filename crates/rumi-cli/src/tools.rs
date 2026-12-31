//! The `mesh`, `inspect`, `thermal_steady`, `thermal_transient`, `structural_static` and `modal` tools: request DTOs that convert to the core types (no core type gains a
//! derive, ADR-0009), the calls, and the core-error to error-kind map (spec E8-01).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rmcp::schemars::{self, JsonSchema};
use rumi_core::StiffnessPerArea;
use rumi_core::{
    Acceleration, AccelerationPsd, BodyForce, Conductivity, Cte, Density, Force, Frequency,
    HeatFlow, HeatFlux, HeatGeneration, HeatTransferCoeff, Length, Point3, Ratio, SpecificHeat,
    Stress, Temperature, Time,
};
use rumi_jobs::Run;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_mesh_inhouse::faces::{FaceQuery, GivenSurface};
use rumi_structural::{
    BaseShake, ElasticMaterial, EngineeringConstants, Expansion, ExpansionCurve, ExportDetail,
    GeneralMaterial, Gravity, MaterialFrame, ModalInput, Mount, Pressure, RunId, Spectrum,
    StaticInput, StaticOptions,
};
use rumi_thermal::{Axis, ConductivityTensor, Convection, FacePlane};
use rumi_validate::{Check, WORST, inspect as inspect_mesh};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Value, json};

use crate::{ToolError, ToolOutput, hex_lenses};

/// An error of kind `kind`.
pub(crate) fn err(kind: &'static str, detail: impl Into<String>) -> ToolError {
    ToolError {
        kind,
        detail: detail.into(),
    }
}

/// Parses `request` into a DTO; any failure is `invalid_request`.
pub(crate) fn parse<T: for<'de> Deserialize<'de>>(request: &str) -> Result<T, ToolError> {
    serde_json::from_str(request).map_err(|e| err("invalid_request", e.to_string()))
}

/// The element order of a mesh. It has no default (ADR-0097).
#[derive(Debug, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
enum OrderDto {
    /// Tet4.
    Linear,
    /// Tet10.
    Quadratic,
}

impl<'de> Deserialize<'de> for OrderDto {
    /// Read through an `Option`, which serde gives a missing field as `None`, so that the error for a missing `order`
    /// can say which one to pick.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Option::<String>::deserialize(deserializer)?.as_deref() {
            Some("linear") => Ok(OrderDto::Linear),
            Some("quadratic") => Ok(OrderDto::Quadratic),
            Some(other) => Err(D::Error::unknown_variant(other, &["linear", "quadratic"])),
            None => Err(D::Error::custom(
                "missing field `order` (`quadratic` for a displacement, a stress or a frequency; `linear` is enough \
                 for a temperature, but too stiff in bending)",
            )),
        }
    }
}

/// The volume mesher.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
enum MesherDto {
    /// Gmsh, as a subprocess.
    #[default]
    Gmsh,
    /// The in-house mesher (`rumi-mesh-inhouse`).
    Inhouse,
}

/// A coordinate axis.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
enum AxisDto {
    /// x.
    X,
    /// y.
    Y,
    /// z.
    Z,
}

impl From<AxisDto> for Axis {
    fn from(a: AxisDto) -> Axis {
        match a {
            AxisDto::X => Axis::X,
            AxisDto::Y => Axis::Y,
            AxisDto::Z => Axis::Z,
        }
    }
}

/// How much a run's `export.json` carries (ADR-0062).
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
enum ExportDto {
    /// ADR-0018's version 1: each face's nodes, coordinates and `T_K` or `u_mm`.
    #[default]
    Faces,
    /// Also each face's `region`; a structural run adds `T_K` and `sigma_Pa` at each face's nodes, each region's `peak_tensile_Pa` and `peak_tensile_node`, and `reactions`, the force in N each roller and mount applies to the body.
    Stress,
    /// Also each region's `nodes`, `xyz_mm`, `cells` and its fields at those nodes.
    Regions,
}

impl From<ExportDto> for ExportDetail {
    fn from(e: ExportDto) -> ExportDetail {
        match e {
            ExportDto::Faces => ExportDetail::Faces,
            ExportDto::Stress => ExportDetail::Stress,
            ExportDto::Regions => ExportDetail::Regions,
        }
    }
}

/// Where a part sits (spec E4-18): it is a solid of revolution about `axis`, from `origin_mm` towards `axis`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct FrameDto {
    /// The part's origin, in mm (default the global origin).
    #[serde(default)]
    origin_mm: [f64; 3],
    /// The part's axis, a unit vector (default `+z`); with `x_axis`, unit and orthogonal within 1e-9 (`rumi-core::tolerance::MATERIAL_TENSOR`), else `invalid_request`: never normalised.
    #[serde(default = "axis_z")]
    axis: [f64; 3],
    /// The direction angles are measured from, a unit vector normal to `axis` (default `+x`).
    #[serde(default = "axis_x")]
    x_axis: [f64; 3],
}

fn axis_z() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

fn axis_x() -> [f64; 3] {
    [1.0, 0.0, 0.0]
}

impl Default for FrameDto {
    fn default() -> Self {
        Self {
            origin_mm: [0.0; 3],
            axis: axis_z(),
            x_axis: axis_x(),
        }
    }
}

impl FrameDto {
    fn frame(&self) -> rumi_parts::Frame {
        let v = |a: [f64; 3]| rumi_core::units::Vector3 {
            x: Length::new(a[0]),
            y: Length::new(a[1]),
            z: Length::new(a[2]),
        };
        rumi_parts::Frame {
            origin: Point3 {
                x: Length::new(self.origin_mm[0]),
                y: Length::new(self.origin_mm[1]),
                z: Length::new(self.origin_mm[2]),
            },
            x_axis: v(self.x_axis),
            z_axis: v(self.axis),
        }
    }
}

/// A flat disc on a disc's back face (a mount pad).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct PadDto {
    /// Distance of the pad's centre from the axis, in mm.
    radial_mm: f64,
    /// Angle of the pad's centre from the frame's `x_axis` about `axis`, in rad.
    azimuth_rad: f64,
    /// The pad's radius, in mm.
    radius_mm: f64,
}

/// One cap face of a capped disc.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct CapFaceDto {
    /// Radius of curvature, in mm, positive when the centre of curvature is on the `+axis` side of the face's vertex; absent or null, flat.
    #[serde(default)]
    curvature_radius_mm: Option<f64>,
    /// Radius from the axis at which the curved face stops and a flat seat goes on to the rim, in mm; absent or null, the face reaches the rim.
    #[serde(default)]
    cap_radius_mm: Option<f64>,
}

impl CapFaceDto {
    fn face(&self) -> rumi_parts::CapFace {
        rumi_parts::CapFace {
            profile: profile(self.curvature_radius_mm),
            cap_radius: self.cap_radius_mm.map(Length::new),
        }
    }
}

fn profile(curvature_radius_mm: Option<f64>) -> rumi_parts::Profile {
    match curvature_radius_mm {
        None => rumi_parts::Profile::Flat,
        Some(r) => rumi_parts::Profile::Sphere {
            radius: Length::new(r),
        },
    }
}

/// One step of a barrel's bore.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct BoreStepDto {
    /// The bore's radius over this step, in mm.
    radius_mm: f64,
    /// The step's length along the axis, in mm.
    length_mm: f64,
}

/// A part built from parameters (spec E4-18, ADR-0063): `name` is its region and the prefix of its datum faces.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
enum PartDto {
    /// A disc whose front face, flat or spherical, has its vertex at the origin facing `-axis`, with a flat back and optional pads. Faces `front_tag`, `<name>:back`, `<name>:rim0` to `rim3`, `<name>:pad<k>`.
    Disc {
        /// The part's name.
        name: String,
        /// Where the part sits (default the global frame).
        #[serde(default)]
        frame: FrameDto,
        /// The disc's radius, in mm.
        radius_mm: f64,
        /// Thickness on the axis, in mm.
        thickness_mm: f64,
        /// The front face's radius of curvature, in mm (signed as a cap face's); absent or null, flat.
        #[serde(default)]
        front_curvature_radius_mm: Option<f64>,
        /// The front face's tag, an opaque string (absent: `<name>:front`); it must not repeat another face's tag.
        #[serde(default)]
        front_tag: Option<String>,
        /// Mount pads on the back face (default none).
        #[serde(default)]
        pads: Vec<PadDto>,
    },
    /// A disc with a cap on each side: the front cap's vertex at the origin facing `-axis`, the back cap's at `thickness_mm`, a cylindrical rim. Faces `front_tag`, `back_tag`, `<name>:rim`, `<name>:seat0`, `<name>:seat1`.
    CappedDisc {
        /// The part's name.
        name: String,
        /// Where the part sits (default the global frame).
        #[serde(default)]
        frame: FrameDto,
        /// The rim's radius, in mm.
        radius_mm: f64,
        /// Thickness on the axis, between the two vertices, in mm.
        thickness_mm: f64,
        /// The front cap (default flat to the rim).
        #[serde(default)]
        front: CapFaceDto,
        /// The back cap (default flat to the rim).
        #[serde(default)]
        back: CapFaceDto,
        /// The front cap's tag, an opaque string (absent: `<name>:front`); it must not repeat another face's tag.
        #[serde(default)]
        front_tag: Option<String>,
        /// The back cap's tag, an opaque string (absent: `<name>:back`); it must not repeat another face's tag.
        #[serde(default)]
        back_tag: Option<String>,
    },
    /// A tube with a stepped bore. Faces `<name>:outer`, `<name>:end0`, `<name>:end1`, `<name>:bore<k>`, `<name>:seat<k>` (the shoulder between steps `k` and `k + 1`).
    Barrel {
        /// The part's name.
        name: String,
        /// Where the part sits (default the global frame).
        #[serde(default)]
        frame: FrameDto,
        /// The outer radius, in mm.
        outer_radius_mm: f64,
        /// The bore's steps from `end0`, at least one.
        bore: Vec<BoreStepDto>,
    },
    /// A ring. Faces `<name>:inner`, `<name>:outer`, `<name>:end0`, `<name>:end1`.
    Spacer {
        /// The part's name.
        name: String,
        /// Where the part sits (default the global frame).
        #[serde(default)]
        frame: FrameDto,
        /// The inner radius, in mm.
        inner_radius_mm: f64,
        /// The outer radius, in mm.
        outer_radius_mm: f64,
        /// The length along the axis, in mm.
        length_mm: f64,
    },
    /// A ring, as `spacer`.
    Retainer {
        /// The part's name.
        name: String,
        /// Where the part sits (default the global frame).
        #[serde(default)]
        frame: FrameDto,
        /// The inner radius, in mm.
        inner_radius_mm: f64,
        /// The outer radius, in mm.
        outer_radius_mm: f64,
        /// The length along the axis, in mm.
        length_mm: f64,
    },
    /// A solid of the STEP by its name, in `hex_solids` only: no part, so not in the schema of `parts`
    /// ([`HexSolidSchema`] shows it for `hex_solids`).
    #[schemars(skip)]
    StepSolid {
        /// The solid's region name.
        name: String,
    },
}

/// One entry of `hex_solids`, for its schema only: it is read as a [`PartDto`].
#[allow(dead_code)]
#[derive(JsonSchema)]
#[serde(untagged)]
#[schemars(crate = "rmcp::schemars")]
enum HexSolidSchema {
    /// A `capped_disc` part, which replaces the solid of its name and is tied to the barrel.
    Part(PartDto),
    /// A solid of the STEP, which shares nodes with the part around it.
    Named(StepSolidSchema),
}

/// `{"kind": "step_solid", "name": "<solid>"}`, for its schema only.
#[allow(dead_code)]
#[derive(JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
enum StepSolidSchema {
    /// The solid's shape is read from the STEP, so it has no dimensions.
    StepSolid {
        /// The solid's region name: the last component of its STEP product name.
        name: String,
    },
}

/// What `hex_solids` asks for.
enum Lenses {
    /// `capped_disc` parts, tied; none without the field.
    Tied(Vec<rumi_parts::CappedDisc>),
    /// Solids of the STEP by name, joined through pyramids.
    Joined(Vec<String>),
}

impl PartDto {
    /// The name of a `step_solid` entry, `None` for a part.
    fn step_solid(&self) -> Option<&str> {
        match self {
            PartDto::StepSolid { name } => Some(name),
            _ => None,
        }
    }

    /// The part; `None` for a `step_solid`, which is none.
    fn spec(&self) -> Option<rumi_parts::PartSpec> {
        use rumi_parts::{Barrel, BoreStep, CappedDisc, Disc, Pad, PartSpec, Ring};
        let ring = |name: &String, frame: &FrameDto, inner: f64, outer: f64, length: f64| Ring {
            name: name.clone(),
            frame: frame.frame(),
            inner_radius: Length::new(inner),
            outer_radius: Length::new(outer),
            length: Length::new(length),
        };
        Some(match self {
            PartDto::Disc {
                name,
                frame,
                radius_mm,
                thickness_mm,
                front_curvature_radius_mm,
                front_tag,
                pads,
            } => PartSpec::Disc(Disc {
                name: name.clone(),
                frame: frame.frame(),
                radius: Length::new(*radius_mm),
                thickness: Length::new(*thickness_mm),
                front: profile(*front_curvature_radius_mm),
                front_tag: front_tag.clone(),
                pads: pads
                    .iter()
                    .map(|p| Pad {
                        radial: Length::new(p.radial_mm),
                        azimuth: rumi_core::units::Angle::new(p.azimuth_rad),
                        radius: Length::new(p.radius_mm),
                    })
                    .collect(),
            }),
            PartDto::CappedDisc {
                name,
                frame,
                radius_mm,
                thickness_mm,
                front,
                back,
                front_tag,
                back_tag,
            } => PartSpec::CappedDisc(CappedDisc {
                name: name.clone(),
                frame: frame.frame(),
                radius: Length::new(*radius_mm),
                thickness: Length::new(*thickness_mm),
                front: front.face(),
                back: back.face(),
                front_tag: front_tag.clone(),
                back_tag: back_tag.clone(),
            }),
            PartDto::Barrel {
                name,
                frame,
                outer_radius_mm,
                bore,
            } => PartSpec::Barrel(Barrel {
                name: name.clone(),
                frame: frame.frame(),
                outer_radius: Length::new(*outer_radius_mm),
                bore: bore
                    .iter()
                    .map(|s| BoreStep {
                        radius: Length::new(s.radius_mm),
                        length: Length::new(s.length_mm),
                    })
                    .collect(),
            }),
            PartDto::Spacer {
                name,
                frame,
                inner_radius_mm,
                outer_radius_mm,
                length_mm,
            } => PartSpec::Spacer(ring(
                name,
                frame,
                *inner_radius_mm,
                *outer_radius_mm,
                *length_mm,
            )),
            PartDto::Retainer {
                name,
                frame,
                inner_radius_mm,
                outer_radius_mm,
                length_mm,
            } => PartSpec::Retainer(ring(
                name,
                frame,
                *inner_radius_mm,
                *outer_radius_mm,
                *length_mm,
            )),
            PartDto::StepSolid { .. } => return None,
        })
    }
}

/// A surface given by value, in the STEP's frame in mm (spec E3-09 v2, row `step-faces`).
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
enum SurfaceDto {
    /// The plane through `point_mm` normal to `normal` (its sign is not read).
    Plane {
        /// A point of the plane, in mm.
        point_mm: [f64; 3],
        /// A normal direction (any length but zero).
        normal: [f64; 3],
    },
    /// The sphere of `radius_mm` about `centre_mm`.
    Sphere {
        /// The centre, in mm.
        centre_mm: [f64; 3],
        /// The radius, in mm (> 0).
        radius_mm: f64,
    },
    /// The cylinder of `radius_mm` about the line through `axis_point_mm` along `axis`.
    Cylinder {
        /// A point of the axis, in mm.
        axis_point_mm: [f64; 3],
        /// The axis direction (any length but zero; its sign is not read).
        axis: [f64; 3],
        /// The radius, in mm (> 0).
        radius_mm: f64,
    },
    /// The half-cone from `apex_mm` along `axis`, radius `t tan(half_angle_rad)` at distance `t` along it.
    Cone {
        /// The apex, in mm.
        apex_mm: [f64; 3],
        /// From the apex into the half-cone (any length but zero).
        axis: [f64; 3],
        /// Between the axis and a generator, in rad, in (0, pi/2).
        half_angle_rad: f64,
    },
}

fn point_mm(a: [f64; 3]) -> Point3 {
    Point3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    }
}

fn direction(a: [f64; 3]) -> rumi_core::units::Vector3 {
    rumi_core::units::Vector3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    }
}

impl SurfaceDto {
    fn surface(self) -> GivenSurface {
        match self {
            SurfaceDto::Plane {
                point_mm: p,
                normal,
            } => GivenSurface::Plane {
                point: point_mm(p),
                normal: direction(normal),
            },
            SurfaceDto::Sphere {
                centre_mm,
                radius_mm,
            } => GivenSurface::Sphere {
                centre: point_mm(centre_mm),
                radius: Length::new(radius_mm),
            },
            SurfaceDto::Cylinder {
                axis_point_mm,
                axis,
                radius_mm,
            } => GivenSurface::Cylinder {
                axis_point: point_mm(axis_point_mm),
                axis: direction(axis),
                radius: Length::new(radius_mm),
            },
            SurfaceDto::Cone {
                apex_mm,
                axis,
                half_angle_rad,
            } => GivenSurface::Cone {
                apex: point_mm(apex_mm),
                axis: direction(axis),
                half_angle: rumi_core::units::Angle::new(half_angle_rad),
            },
        }
    }
}

/// One mesh tag's chord (B2 of #3325).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct ChordByTagDto {
    /// A face's mesh tag: a part's `<name>:<face>` or cap tag, a STEP face's `brep:<i>` (`brep:<k>:<i>` of several solids), or a `faces` entry's tag.
    tag: String,
    /// The chord of that tag's faces, in mm (> 0, finite, at most `size_mm`).
    chord_mm: f64,
}

/// A face of a STEP named by geometry (spec E3-09 v2, row `step-faces`): its tag replaces `brep:<i>`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct FaceDto {
    /// The face's tag in the mesh (not empty, not `brep:...` or `gmsh:...`, each tag once), e.g. `opt:0`.
    tag: String,
    /// The surface the face lies on; a face matches when its own surface is this one within 1e-3 mm.
    #[serde(default)]
    surface: Option<SurfaceDto>,
    /// A point on the face, in mm (within 1e-3 mm of it): alone it names the face, as `<stem>.faces.json` does; with `surface` it picks among several faces on it.
    #[serde(default)]
    at_mm: Option<[f64; 3]>,
    /// The product name (the in-house region) of the solid the face belongs to, for coincident faces of two solids.
    #[serde(default)]
    solid: Option<String>,
}

impl FaceDto {
    fn query(&self) -> FaceQuery {
        FaceQuery {
            tag: self.tag.clone(),
            surface: self.surface.map(SurfaceDto::surface),
            at: self.at_mm.map(point_mm),
            solid: self.solid.clone(),
        }
    }
}

/// What a `mesh` request meshes: a STEP file, or parts built from parameters.
pub(crate) enum MeshSource<'a> {
    /// `step_path`, an existing file.
    Step(&'a Path),
    /// `parts`, converted.
    Parts(Vec<rumi_parts::PartSpec>),
}

impl<'a> MeshSource<'a> {
    /// The STEP file. `parts` is `invalid_request`: only `mesher: inhouse` takes them (`MeshRequest::spec`
    /// has refused the request before this is reached).
    fn path(&self) -> Result<&'a Path, ToolError> {
        match self {
            MeshSource::Step(path) => Ok(path),
            MeshSource::Parts(_) => Err(err("invalid_request", PARTS_NEED_INHOUSE)),
        }
    }
}

const PARTS_NEED_INHOUSE: &str =
    "parts: mesher gmsh reads a STEP; parts are built and meshed by mesher inhouse";

/// `mesh` request (also nested in `thermal_steady`).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct MeshRequest {
    /// STEP file, read relative to the working directory; give this or `parts`, not both. With `mesher` `gmsh`, a `<stem>.faces.json` beside it names faces and a `<stem>.heal.json` drops or cuts solids; `inhouse` reads neither and refuses a STEP that has one (mesh a copy without it).
    #[serde(default)]
    step_path: Option<PathBuf>,
    /// Parts built from parameters instead of a STEP (`mesher: inhouse` only; spec E4-18): each part's `name` is its region and the prefix of its faces `<name>:<face>`; a disc's front and a capped disc's caps take the caller's `front_tag` and `back_tag`. Give this or `step_path`, not both.
    #[serde(default)]
    parts: Option<Vec<PartDto>>,
    /// The target edge length, in mm (> 0), not a bound on every edge: Gmsh's `Mesh.MeshSizeMax`; in-house, curves cut
    /// into pieces of at most it, surface triangles refined to 1.5 equilateral triangles' area on it, and the interior
    /// refined towards an edge of at most sqrt 2 times it before the improvement pass, which can lengthen some edges;
    /// most edges end within it over sqrt 2 to sqrt 2 times it (ADR-0071).
    size_mm: f64,
    /// `quadratic` (Tet10) for a displacement, a stress or a frequency; `linear` (Tet4) is enough for a temperature, but too stiff in bending. No default (ADR-0097). Both meshers take both, for one or several parts or solids.
    order: OrderDto,
    /// `gmsh` only. Tolerance of the boolean fragment that bonds the import's solids, in mm (> 0, finite); absent, `rumi-core::tolerance::IMPORT_BOOLEAN` (1 um). Raise it for a dirty export whose parts do not quite touch.
    #[serde(default)]
    boolean_tolerance_mm: Option<f64>,
    /// `gmsh` (default) or `inhouse`.
    #[serde(default)]
    mesher: MesherDto,
    /// `inhouse` with a `step_path` only (spec E3-09 v2): faces of the STEP named by geometry, each `{"tag", "surface", "at_mm", "solid"}` with a `surface` (`kind` `plane`, `sphere`, `cylinder` or `cone`), a point `at_mm` on the face, or both, in the STEP's frame in mm. The face's mesh tag is `tag` instead of `brep:<i>`. Default none.
    #[serde(default)]
    faces: Vec<FaceDto>,
    /// `inhouse` only (B2 of #3325): the chord of every face, in mm (> 0, finite, at most `size_mm`; finer than 0.01 mm is allowed): the largest distance from the true surface to a boundary triangle at its centroid and from a curve to its pieces, in the surface mesh. Absent, max(0.01 mm, 0.001 times `size_mm`). The volume mesh holds it too: a wall quad left on its other diagonal past it is split and meshed again (#3364), except on a bonded face.
    #[serde(default)]
    chord_mm: Option<f64>,
    /// `inhouse` only (B2 of #3325): `[{"tag", "chord_mm"}]`, the chord of the faces of a mesh tag, each tag once and known to the request (a tag no face has is refused); a curve takes the finer chord of its two faces, and two faces that bond take the smallest chord among themselves and the faces sharing an edge with them. Default none.
    #[serde(default)]
    chord_by_tag: Vec<ChordByTagDto>,
    /// `gmsh` with a `step_path` and `order: quadratic` only: solids of the STEP meshed as hexahedra and wedges, all of one kind. `{"kind": "step_solid", "name"}` entries name solids whose shape is read from the STEP; each shares nodes with the part around it through a layer of pyramids, with no tie (ADR-0106). `capped_disc` parts replace the solid of their `name` in the Gmsh mesh and are tied to the face it leaves in the region `barrel` (ADR-0088). `mesh` and `thermal_steady` take it; `thermal_transient` refuses it `not_implemented`.
    #[serde(default)]
    #[schemars(with = "Option<Vec<HexSolidSchema>>")]
    hex_solids: Option<Vec<PartDto>>,
    /// `mesh` only. The result warns when an element (with `hex_solids`, a tet) has a dihedral angle under this, in degrees (0 to 70; 0 turns the warning off). Absent, 15, where results near the element start to suffer. It changes the warning, not the mesh, and is not part of the run id.
    #[serde(default)]
    warn_angle_deg: Option<f64>,
    /// `inhouse` with a `step_path` only: how far a point of an edge may lie off its surface, or off a pole or seam of it, and still count as on it, in mm (from 1e-9 to the smallest of `chord_mm`, which is 0.01 when not given and `size_mm` is at most 10, and `chord_by_tag`). Absent, 0.001, which is always allowed. Raising it can help when a STEP file is refused while it is read. Too high a value takes a small feature for a point, and the file is refused or meshed differently. It doesn't close gaps, and it doesn't join two solids.
    #[serde(default)]
    import_tolerance_mm: Option<f64>,
    /// `inhouse` only: the smallest angle the surface triangles aim for, in degrees (above 0, at most 30). Absent, 20. Up to about 25 a larger one usually gives better-shaped triangles and more of them; above that a face can get a few much worse ones, or be refused. Where a triangle cannot reach it, the mesh is made and the result warns, but not at 20, given or not. Where two parts bond, a triangle under 20 degrees, or under this angle if that is smaller, is refused.
    #[serde(default)]
    min_angle_deg: Option<f64>,
    /// `inhouse` only: the largest angle between the surface's normals at two corners of one triangle, in rad (above 0, at most 1.5). Absent, 0.3. It adds triangles where the radius is under about 12 x chord / angle² (1.3 mm at 0.3 rad and a chord of 0.01 mm, 12 mm at 0.1 rad); on larger radii the chord decides. A smaller one follows a small fillet more closely, and refines the larger radii under that limit too.
    #[serde(default)]
    surface_angle_rad: Option<f64>,
    /// `inhouse` only: how fast the elements may grow away from the surface and from a thin wall, in mm per mm (above 0, finite). Absent, 0.35. A smaller one gives more nodes inside; a larger one fewer, and flatter elements under a fine surface.
    #[serde(default)]
    growth: Option<f64>,
    /// `inhouse` only: `false`, or `{"size_per_thickness", "thinnest_per_size"}`. A wall thinner than `size_mm` over `size_per_thickness` gets elements of `size_per_thickness` times its thickness, unless it is thinner than `thinnest_per_size` times `size_mm`. Absent, 3 and 1/30; `false` meshes every wall at `size_mm`, which is faster and leaves flat elements in a thin wall. Very fine values can take minutes. If the mesh fails with thin walls treated, it is made again at `size_mm` and the `mesh` tool's result warns.
    #[serde(default)]
    thin_walls: Option<ThinWallsDto>,
    /// `gmsh` only: how many elements Gmsh aims for around a full circle (a whole number, at least 3), so a face is finer than `size_mm` where its radius is under about `size_mm` x this number / 6.3. Absent, Gmsh does not look at curvature. A large one is not refused, and costs time and memory: on a ball the number of elements grows with its cube, to 2 million at 300. Give `min_size_mm` with it: a tiny fillet asks for tiny elements.
    #[serde(default, deserialize_with = "elements_per_turn")]
    elements_per_turn: Option<u32>,
    /// `gmsh` only: the smallest element size Gmsh may aim for, in mm (above 0, at most `size_mm`); some elements can still be smaller, for example at a short edge of the part. Absent, none.
    #[serde(default)]
    min_size_mm: Option<f64>,
}

/// `elements_per_turn` of a [`MeshRequest`]. A number that is no `u32` is refused by the field's name, which serde's own text leaves out.
fn elements_per_turn<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<u32>, D::Error> {
    let Some(given) = Option::<serde_json::Number>::deserialize(from)? else {
        return Ok(None);
    };
    match given.as_u64().map(u32::try_from) {
        Some(Ok(n)) => Ok(Some(n)),
        _ => Err(D::Error::custom(format!(
            "elements_per_turn: {given} must be a whole number from 3 to {}",
            u32::MAX
        ))),
    }
}

/// `thin_walls` of a [`MeshRequest`].
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(
    untagged,
    expecting = "thin_walls: want false, or an object of size_per_thickness and thinnest_per_size, each a number, and no other key"
)]
#[schemars(crate = "rmcp::schemars")]
enum ThinWallsDto {
    /// `false`: no wall is treated as thin.
    Off(bool),
    /// Which walls are thin, and their size.
    On(ThinWallSizesDto),
}

/// The walls that count as thin, and their size.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct ThinWallSizesDto {
    /// The size of an element on a thin wall over the wall's thickness (above 0, finite; absent, 3).
    #[serde(default)]
    size_per_thickness: Option<f64>,
    /// The thinnest wall treated, over `size_mm` (0 to 1 over `size_per_thickness`; absent, 1/30, so give it with a `size_per_thickness` over 30): a thinner one would take too many elements.
    #[serde(default)]
    thinnest_per_size: Option<f64>,
}

impl MeshRequest {
    /// What `hex_solids` asks for: its solids all by name, each once, or all `capped_disc` parts.
    fn lenses(&self) -> Result<Lenses, ToolError> {
        let entries = self.hex_solids.as_deref().unwrap_or_default();
        let bad = |detail: String| Err(err("invalid_request", detail));
        let names: Vec<&str> = entries.iter().filter_map(PartDto::step_solid).collect();
        if !names.is_empty() {
            if names.len() != entries.len() {
                return bad(
                    "hex_solids: one list holds one kind, step_solid or capped_disc".into(),
                );
            }
            if let Some((_, name)) =
                (names.iter().enumerate()).find(|&(i, name)| names[..i].contains(name))
            {
                return bad(format!("hex_solids: {name} is named twice"));
            }
            return Ok(Lenses::Joined(
                names.into_iter().map(String::from).collect(),
            ));
        }
        (entries.iter().enumerate())
            .map(|(i, part)| match part.spec() {
                Some(rumi_parts::PartSpec::CappedDisc(disc)) => Ok(disc),
                _ => Err(err(
                    "invalid_request",
                    format!("hex_solids[{i}]: kind capped_disc only"),
                )),
            })
            .collect::<Result<_, _>>()
            .map(Lenses::Tied)
    }

    /// `hex_solids` checked: `mesher: gmsh`, `order: quadratic`, at least one entry, of one kind. That
    /// there is a `step_path` follows from `gmsh`, which refuses `parts`.
    fn check_hex_solids(&self) -> Result<(), ToolError> {
        let Some(parts) = &self.hex_solids else {
            return Ok(());
        };
        let refused = if self.mesher != MesherDto::Gmsh {
            "mesher gmsh only"
        } else if !matches!(self.order, OrderDto::Quadratic) {
            "order quadratic only"
        } else if parts.is_empty() {
            "at least one part"
        } else {
            return self.lenses().map(drop);
        };
        Err(err("invalid_request", format!("hex_solids: {refused}")))
    }

    /// `not_implemented` for `tool` when the mesh has `hex_solids`, which it would otherwise drop.
    fn refuse_hex_solids_in(&self, tool: &str) -> Result<(), ToolError> {
        if self.hex_solids.is_none() {
            return Ok(());
        }
        Err(err(
            "not_implemented",
            format!("{tool}: a mesh with hex_solids, which {tool} does not take yet"),
        ))
    }

    /// The settings of one mesher, each checked: `invalid_request` for one of the other mesher or out of its range, by its name.
    fn check_settings(&self) -> Result<(), ToolError> {
        let bad = |detail: String| Err(err("invalid_request", detail));
        let given = |fields: &[(&'static str, bool)]| {
            let names: Vec<&str> = (fields.iter().filter(|(_, g)| *g).map(|(n, _)| *n)).collect();
            (!names.is_empty()).then(|| names.join(", "))
        };
        let inhouse = given(&[
            ("min_angle_deg", self.min_angle_deg.is_some()),
            ("surface_angle_rad", self.surface_angle_rad.is_some()),
            ("growth", self.growth.is_some()),
            ("thin_walls", self.thin_walls.is_some()),
        ]);
        let gmsh = given(&[
            ("elements_per_turn", self.elements_per_turn.is_some()),
            ("min_size_mm", self.min_size_mm.is_some()),
        ]);
        match self.mesher {
            MesherDto::Gmsh => {
                if self.import_tolerance_mm.is_some() {
                    return bad(
                        "import_tolerance_mm: mesher inhouse only. boolean_tolerance_mm, for gmsh, is something else: it bonds solids that do not quite touch"
                            .into(),
                    );
                }
                if let Some(names) = inhouse {
                    return bad(format!("{names}: mesher inhouse only"));
                }
            }
            MesherDto::Inhouse => {
                if let Some(names) = gmsh {
                    return bad(format!("{names}: mesher gmsh only"));
                }
            }
        }
        if let Some(a) = self.warn_angle_deg
            && !(0.0..=MAX_WARN_ANGLE_DEG).contains(&a)
        {
            return bad(format!(
                "warn_angle_deg: {a} must be from 0 to {MAX_WARN_ANGLE_DEG}"
            ));
        }
        if let Some(mm) = self.import_tolerance_mm {
            if self.step_path.is_none() {
                return bad(
                    "import_tolerance_mm: with a step_path only; parts are not read".into(),
                );
            }
            let default = rumi_core::tolerance::IMPORT_BOOLEAN.length().value();
            let least = rumi_core::tolerance::BREP_FLOOR.length().value();
            let most = self.import_limit().value();
            // As the text writes it: 0.001 times a size can be a little off the decimal the caller reads and sends back.
            let rounded = |x: f64| format!("{x:.11e}").parse().unwrap_or(x);
            let told = rounded(most);
            if !(least..=most.max(told)).contains(&mm) {
                let every =
                    rumi_mesh_inhouse::Chords::default().smallest(Length::new(self.size_mm));
                let every = rounded(every.length().value());
                return bad(format!(
                    "import_tolerance_mm: {mm} must be from {least:e} to {told} mm, the smallest of chord_mm ({every} when not given) \
                     and chord_by_tag; {default} is always allowed"
                ));
            }
        }
        self.settings()?;
        self.gmsh_settings()
            .check(Length::new(self.size_mm))
            .or_else(|e| bad(e.to_string()))
    }

    /// The largest `import_tolerance_mm`: the smallest chord of the request, or the field's default where that is larger, since the
    /// default given and left out are one run.
    fn import_limit(&self) -> Length {
        let chord = self.chords().smallest(Length::new(self.size_mm)).length();
        let default = rumi_core::tolerance::IMPORT_BOOLEAN.length();
        Length::new(chord.value().max(default.value()))
    }

    /// The request's settings as the in-house mesher's, in range.
    fn settings(&self) -> Result<rumi_mesh_inhouse::Settings, ToolError> {
        use rumi_mesh_inhouse::{Degrees, ThinWallSetting, ThinWalls};
        let bad = |detail: String| err("invalid_request", detail);
        let surface_angle = (self.surface_angle_rad)
            .map(|a| {
                rumi_core::tolerance::AngTol::new(a).map_err(|_| {
                    bad(format!(
                        "surface_angle_rad: {a} must be above 0 and at most {}",
                        rumi_mesh_inhouse::MAX_SURFACE_ANGLE
                    ))
                })
            })
            .transpose()?;
        let thin_walls = match self.thin_walls {
            None => ThinWallSetting::Default,
            Some(ThinWallsDto::Off(false)) => ThinWallSetting::Off,
            Some(ThinWallsDto::Off(true)) => {
                return Err(bad(
                    "thin_walls: false, or {\"size_per_thickness\", \"thinnest_per_size\"}; they are treated when it is left out"
                        .into(),
                ));
            }
            Some(ThinWallsDto::On(given)) => {
                let default = ThinWalls::default();
                ThinWallSetting::On(ThinWalls {
                    size_per_thickness: (given.size_per_thickness)
                        .map_or(default.size_per_thickness, Ratio::new),
                    thinnest_per_size: (given.thinnest_per_size)
                        .map_or(default.thinnest_per_size, Ratio::new),
                })
            }
        };
        let settings = rumi_mesh_inhouse::Settings {
            min_angle: self.min_angle_deg.map(Degrees::new),
            surface_angle,
            growth: self.growth.map(Ratio::new),
            thin_walls,
        };
        settings.check().map_err(|e| match e {
            rumi_core::Error::Failed { detail, .. } => bad(detail),
            e => core_error(&e),
        })?;
        Ok(settings)
    }

    /// The request's settings as Gmsh's.
    fn gmsh_settings(&self) -> rumi_mesh_gmsh::GmshSettings {
        rumi_mesh_gmsh::GmshSettings {
            elements_per_turn: self.elements_per_turn,
            min_size: self.min_size_mm.map(Length::new),
        }
    }

    /// The angle under which `mesh` warns, in degrees; `None` when the warning is off.
    fn warn_angle(&self) -> Option<WarnAngle> {
        match self.warn_angle_deg {
            None => Some(WarnAngle::Default),
            Some(0.0) => None,
            Some(a) => Some(WarnAngle::Given(a)),
        }
    }

    /// `spec` for a tool that makes a mesh on its way: it doesn't check the mesh's angles, so `warn_angle_deg` is refused.
    fn spec_without_warn_angle(&self) -> Result<MeshSpec, ToolError> {
        if self.warn_angle_deg.is_some() {
            return Err(err(
                "invalid_request",
                "mesh.warn_angle_deg: this tool does not check the mesh's angles; ask the mesh tool, whose run this one then reuses",
            ));
        }
        self.spec()
    }

    /// The Gmsh mesh of `step`, made or reused.
    fn gmsh_mesh(
        &self,
        step: &Path,
        spec: &MeshSpec,
        runs_root: &Path,
    ) -> Result<(Run, rumi_mesh::VolumeMesh), ToolError> {
        rumi_mesh_gmsh::mesh_step_set(step, spec, &self.gmsh_settings(), runs_root)
            .map_err(|e| err(gmsh_error_kind(&e), e.to_string()))
    }

    /// The joined mesh of `step` with each solid of `names` as hexahedra and wedges, made or reused.
    fn joined_mesh(
        &self,
        step: &Path,
        names: &[String],
        spec: &MeshSpec,
        runs_root: &Path,
    ) -> Result<(Run, rumi_mesh::VolumeMesh), ToolError> {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        hex_lenses::joined_mesh(step, &names, spec, &self.gmsh_settings(), runs_root).map_err(|e| {
            match e {
                hex_lenses::JoinError::Gmsh(e) => err(gmsh_error_kind(&e), e.to_string()),
                hex_lenses::JoinError::Core(e) => hex_lenses_error(&e),
            }
        })
    }

    /// `chord_mm` and `chord_by_tag` checked (B2 of #3325): `mesher: inhouse` only, each chord finite, above zero and at
    /// most `size_mm`, each tag once. A tag no face has is the mesher's refusal (`Failed` `chord`).
    fn check_chords(&self) -> Result<(), ToolError> {
        if self.chord_mm.is_none() && self.chord_by_tag.is_empty() {
            return Ok(());
        }
        if self.mesher != MesherDto::Inhouse {
            return Err(err(
                "invalid_request",
                "chord_mm, chord_by_tag: mesher inhouse only; mesher gmsh keeps its own facet sag",
            ));
        }
        let bad = |field: String, c: f64| {
            (!(c.is_finite() && c > 0.0 && c <= self.size_mm)).then(|| {
                err(
                    "invalid_request",
                    format!(
                        "{field}: {c} mm must be finite, above zero and at most size_mm ({} mm)",
                        self.size_mm
                    ),
                )
            })
        };
        if let Some(e) = self.chord_mm.and_then(|c| bad("chord_mm".into(), c)) {
            return Err(e);
        }
        let mut seen = std::collections::BTreeSet::new();
        for (i, c) in self.chord_by_tag.iter().enumerate() {
            if let Some(e) = bad(format!("chord_by_tag[{i}] {}", c.tag), c.chord_mm) {
                return Err(e);
            }
            if !seen.insert(c.tag.as_str()) {
                return Err(err(
                    "invalid_request",
                    format!("chord_by_tag[{i}]: tag {:?} is given twice", c.tag),
                ));
            }
        }
        Ok(())
    }

    /// The request's chords as the in-house mesher's.
    fn chords(&self) -> rumi_mesh_inhouse::Chords {
        let mm = |c: f64| rumi_core::tolerance::DistTol::new(Length::new(c));
        rumi_mesh_inhouse::Chords {
            default: self.chord_mm.map(mm),
            by_tag: self
                .chord_by_tag
                .iter()
                .map(|c| (c.tag.clone(), mm(c.chord_mm)))
                .collect(),
        }
    }

    fn spec(&self) -> Result<MeshSpec, ToolError> {
        if self.size_mm <= 0.0 {
            return Err(err("invalid_request", "size_mm must be > 0"));
        }
        match (&self.step_path, &self.parts) {
            (Some(_), Some(_)) => {
                return Err(err(
                    "invalid_request",
                    "step_path and parts: give one, not both",
                ));
            }
            (None, None) => {
                return Err(err("invalid_request", "give step_path or parts"));
            }
            (None, Some(parts)) if parts.is_empty() => {
                return Err(err("invalid_request", "parts: at least one part"));
            }
            (None, Some(_)) if self.mesher != MesherDto::Inhouse => {
                return Err(err("invalid_request", PARTS_NEED_INHOUSE));
            }
            _ => {}
        }
        if let Some(i) = (self.parts.iter().flatten()).position(|part| part.step_solid().is_some())
        {
            return Err(err(
                "invalid_request",
                format!("parts[{i}]: kind step_solid is for hex_solids only"),
            ));
        }
        if !self.faces.is_empty() {
            if self.mesher != MesherDto::Inhouse {
                return Err(err(
                    "invalid_request",
                    "faces: mesher inhouse only; mesher gmsh names faces by <stem>.faces.json beside the STEP",
                ));
            }
            if self.parts.is_some() {
                return Err(err(
                    "invalid_request",
                    "faces: a STEP's faces; parts are tagged from construction (front_tag, back_tag, <name>:<face>)",
                ));
            }
            rumi_mesh_inhouse::faces::check_queries(&self.face_queries())
                .map_err(|e| err("invalid_request", format!("faces: {e}")))?;
        }
        self.check_chords()?;
        self.check_hex_solids()?;
        self.check_settings()?;
        // Tet10 of a STEP, of one or several solids, is the run's (ADR-0068, ADR-0070).
        if self.mesher == MesherDto::Inhouse && self.boolean_tolerance_mm.is_some() {
            return Err(err(
                "invalid_request",
                "boolean_tolerance_mm: Gmsh's fragment tolerance; mesher inhouse takes none",
            ));
        }
        // The in-house run's own field; `check_settings` has refused a bad one and one for the other mesher.
        let boolean_tolerance = match self.boolean_tolerance_mm {
            None if self.import_tolerance_mm.is_some() => {
                // `check_settings` takes the limit as its text rounds it, which can be a little over the chord itself.
                let given = self.import_tolerance_mm.unwrap_or_default();
                Length::new(given.min(self.import_limit().value()))
            }
            None => rumi_core::tolerance::IMPORT_BOOLEAN.length(),
            // Hardening for a `MeshRequest` built in Rust: the JSON parse already rejects out-of-range numbers.
            Some(mm) if mm.is_finite() && mm > 0.0 => Length::new(mm),
            Some(_) => {
                return Err(err(
                    "invalid_request",
                    "boolean_tolerance_mm must be finite and > 0",
                ));
            }
        };
        Ok(MeshSpec {
            size: Length::new(self.size_mm),
            order: match self.order {
                OrderDto::Linear => ElementOrder::Linear,
                OrderDto::Quadratic => ElementOrder::Quadratic,
            },
            boolean_tolerance,
        })
    }

    /// The `faces` entries as the in-house mesher's queries.
    fn face_queries(&self) -> Vec<FaceQuery> {
        self.faces.iter().map(FaceDto::query).collect()
    }

    /// What to mesh: the STEP file, which must exist (`step_not_found`), or the parts.
    fn step(&self) -> Result<MeshSource<'_>, ToolError> {
        let Some(step_path) = &self.step_path else {
            let parts = self.parts.as_deref().unwrap_or_default();
            // `spec` has refused a `step_solid`, the one entry that is no part.
            return Ok(MeshSource::Parts(
                parts.iter().filter_map(PartDto::spec).collect(),
            ));
        };
        let not_found = |e: String| err("step_not_found", format!("{}: {e}", step_path.display()));
        let meta = std::fs::metadata(step_path).map_err(|e| not_found(e.to_string()))?;
        if !meta.is_file() {
            return Err(not_found("not a file".to_string()));
        }
        std::fs::File::open(step_path).map_err(|e| not_found(e.to_string()))?;
        Ok(MeshSource::Step(step_path))
    }
}

/// `inspect` request.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct InspectRequest {
    /// 64-hex id of a `mesh` run (mesher gmsh or inhouse) under the runs root; a run with `hex_solids`, or one that holds pyramids, is `not_implemented`.
    mesh_run_id: String,
    /// How many worst elements the report lists (default 10).
    #[serde(default = "default_worst")]
    worst: usize,
}

fn default_worst() -> usize {
    WORST
}

/// A boundary plane held at a temperature.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct FixedDto {
    /// Axis normal to the plane.
    axis: AxisDto,
    /// The plane's coordinate along `axis`, in mm.
    at_mm: f64,
    /// The temperature, in K.
    t_k: f64,
}

/// Convection on a named face.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct ConvectionDto {
    /// With `gmsh`: a face name from the face map, or `gmsh:<id>`. With `inhouse`: `brep:<i>`, `brep:<k>:<i>` or a face's own tag; `gmsh:<id>` is refused.
    face: String,
    /// Heat transfer coefficient, in W/(m²·K).
    h_w_per_m2_k: f64,
    /// Ambient temperature, in K.
    ambient_k: f64,
}

/// A named face held at a temperature.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct FixedFaceDto {
    /// A boundary face, named as `convection`'s `face` is; of any shape.
    face: String,
    /// The temperature, in K.
    t_k: f64,
}

/// A heat flux on a named face.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct FluxDto {
    /// A boundary face, named as `convection`'s `face` is.
    face: String,
    /// Heat flux into the body, in W/m²; negative takes heat out.
    q_w_per_m2: f64,
}

/// A power on a named face.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct PowerDto {
    /// A boundary face, named as `convection`'s `face` is.
    face: String,
    /// Heat flow into the body through the whole face, in W, spread uniformly over its area.
    p_w: f64,
}

/// A heat source given as a field on a regular grid in the geometry's frame.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct HeatSourceDto {
    /// The grid's first point `[x, y, z]`, in mm.
    origin_mm: [f64; 3],
    /// The distance between grid points along x, y and z, in mm; each > 0.
    spacing_mm: [f64; 3],
    /// How many grid points along x, y and z; each 2 or more.
    counts: [usize; 3],
    /// The source at each grid point, in W/m³, x fastest, then y, then z: `counts[0] * counts[1] * counts[2]` values. It is interpolated trilinearly at the mesh nodes and added to `heat_generation_w_per_m3`; the grid must cover every mesh node.
    q_w_per_m3: Vec<f64>,
}

/// The material frame a request gives, or the part's own when it gives none.
fn frame_of(frame: Option<[[f64; 3]; 3]>) -> MaterialFrame {
    frame.map_or(MaterialFrame::PART, |[x, y, z]| MaterialFrame {
        x: x.map(Ratio::new),
        y: y.map(Ratio::new),
        z: z.map(Ratio::new),
    })
}

/// A conductivity tensor in a material frame (ADR-0065).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct ConductivityTensorDto {
    /// The conductivity along the material axes, 3 × 3 in W/(m·K), symmetric and positive definite: heat flux `q = -K grad T`.
    k_w_per_m_k: [[f64; 3]; 3],
    /// The material axes `[x, y, z]`, each a unit vector in the geometry's frame, orthonormal and right-handed (default: the geometry's own axes).
    #[serde(default)]
    frame: Option<[[f64; 3]; 3]>,
}

impl ConductivityTensorDto {
    /// The core tensor, checked: a tensor that is not one is `invalid_request` naming `region`.
    fn tensor(&self, region: &str) -> Result<ConductivityTensor, ToolError> {
        let tensor = ConductivityTensor {
            k: self.k_w_per_m_k.map(|row| row.map(Conductivity::new)),
            frame: frame_of(self.frame),
        };
        tensor.check().map_err(|e| {
            err(
                "invalid_request",
                format!("conductivity_tensors {region}: {e}"),
            )
        })?;
        Ok(tensor)
    }
}

/// `thermal_steady` request.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct ThermalRequest {
    /// The mesh to solve on.
    mesh: MeshRequest,
    /// Every boundary face in each plane is held at its temperature.
    fixed: Vec<FixedDto>,
    /// Named faces held at a temperature, of any shape (default none).
    #[serde(default)]
    fixed_faces: Vec<FixedFaceDto>,
    /// Convective faces (default none).
    #[serde(default)]
    convection: Vec<ConvectionDto>,
    /// Heat fluxes on named faces (default none).
    #[serde(default)]
    flux: Vec<FluxDto>,
    /// Powers on named faces (default none).
    #[serde(default)]
    power: Vec<PowerDto>,
    /// Region name to conductivity in W/(m·K), one entry per region that is not in `conductivity_tensors`.
    conductivity_w_per_m_k: BTreeMap<String, f64>,
    /// Region name to a conductivity tensor in a material frame, for the regions that are not isotropic (default none). A region is in this or in `conductivity_w_per_m_k`, not both.
    #[serde(default)]
    conductivity_tensors: BTreeMap<String, ConductivityTensorDto>,
    /// Uniform heat generation in W/m³ (default 0).
    #[serde(default)]
    heat_generation_w_per_m3: f64,
    /// A heat source given as a field, added to `heat_generation_w_per_m3` (default none).
    #[serde(default)]
    heat_source: Option<HeatSourceDto>,
    /// How much `export.json` carries: `faces` (default), `stress` or `regions` (ADR-0062).
    #[serde(default)]
    export: ExportDto,
    /// Thin conducting joints between two regions (default none; ADR-0067). The run splits each interface, so the temperature jumps across it.
    #[serde(default)]
    joints: Vec<JointDto>,
}

/// `thermal_transient` request: the steady fields that spec E5-06 item 4 takes, and the time stepping.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct ThermalTransientRequest {
    /// The mesh to solve on.
    mesh: MeshRequest,
    /// Every boundary face in each plane is held at its temperature from the first step on.
    fixed: Vec<FixedDto>,
    /// Convective faces (default none).
    #[serde(default)]
    convection: Vec<ConvectionDto>,
    /// Region name to conductivity in W/(m·K), one entry per region.
    conductivity_w_per_m_k: BTreeMap<String, f64>,
    /// Uniform heat generation in W/m³ (default 0).
    #[serde(default)]
    heat_generation_w_per_m3: f64,
    /// The uniform initial temperature, in K.
    t0_k: f64,
    /// The step, in s.
    dt_s: f64,
    /// The output times in s: strictly ascending, each a multiple of `dt_s`, no two on one step, the last at most 1e8 steps of `dt_s`.
    output_times_s: Vec<f64>,
    /// Region name to density in kg/m³, one entry per region.
    density_kg_per_m3: BTreeMap<String, f64>,
    /// Region name to specific heat in J/(kg·K), one entry per region.
    specific_heat_j_per_kg_k: BTreeMap<String, f64>,
}

/// A roller: the `fix` component of u is zero on the faces in the plane `axis = at_mm`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct RollerDto {
    /// Axis normal to the plane.
    axis: AxisDto,
    /// The plane's coordinate along `axis`, in mm.
    at_mm: f64,
    /// The displacement component held at zero.
    fix: AxisDto,
}

/// A mount (ADR-0019): displacement components in mm, `null` leaves a component free.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(crate = "rmcp::schemars")]
enum MountDto {
    /// Every node of a face.
    Face(FaceMountDto),
    /// The mesh node at a point.
    Point(PointMountDto),
}

/// A mount on a face.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct FaceMountDto {
    /// With `gmsh`: a face name from the face map, or `gmsh:<id>`. With `inhouse`: `brep:<i>`, `brep:<k>:<i>` or a face's own tag; a `gmsh:<id>` mount on an in-house mesh is `unknown_face`.
    face: String,
    /// `[x, y, z]` displacement in mm, each a number or `null`.
    u_mm: [Option<f64>; 3],
}

/// A mount at a point.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct PointMountDto {
    /// `[x, y, z]` of a mesh node, in mm.
    at_mm: [f64; 3],
    /// How far from `at_mm` the node held may be, in mm (above 0, at most the size of the mesh's largest element): the nearest node within it is held, the lowest-numbered of equals, and the result names it and its distance. Absent, a node must be there (within 1e-6 mm).
    #[serde(default)]
    within_mm: Option<f64>,
    /// `[x, y, z]` displacement in mm, each a number or `null`.
    u_mm: [Option<f64>; 3],
}

/// An isotropic thermo-elastic material.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct MaterialDto {
    /// Young's modulus, in Pa.
    e_pa: f64,
    /// Poisson's ratio.
    nu: f64,
    /// Coefficient of thermal expansion, in 1/K.
    alpha_per_k: f64,
}

/// The nine engineering constants of an orthotropic solid along its material axes 1, 2, 3.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct EngineeringDto {
    /// Young's moduli `[E1, E2, E3]`, in Pa.
    e_pa: [f64; 3],
    /// Poisson's ratio ν12: the strain along 2 over minus the strain along 1 under a pull along 1.
    nu12: f64,
    /// Poisson's ratio ν13.
    nu13: f64,
    /// Poisson's ratio ν23.
    nu23: f64,
    /// Shear modulus of the 1-2 plane, in Pa.
    g12_pa: f64,
    /// Shear modulus of the 2-3 plane, in Pa.
    g23_pa: f64,
    /// Shear modulus of the 3-1 plane, in Pa.
    g31_pa: f64,
}

/// One point of an expansion table.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct ExpansionPointDto {
    /// The temperature, in K.
    t_k: f64,
    /// The instantaneous (tangent) expansion at `t_k` along the material axes, 3 × 3 in 1/K, symmetric.
    alpha_per_k: [[f64; 3]; 3],
}

/// A general thermo-elastic material in a material frame (ADR-0065).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct GeneralMaterialDto {
    /// The stiffness along the material axes, 6 × 6 in Pa, symmetric and positive definite: stress = stiffness × strain in the order xx, yy, zz, xy, yz, zx with engineering shear strain, so entry [3][3] is the shear modulus of the xy plane. Give this or `engineering`.
    #[serde(default)]
    stiffness_pa: Option<[[f64; 6]; 6]>,
    /// The nine engineering constants of an orthotropic solid, in place of `stiffness_pa`.
    #[serde(default)]
    engineering: Option<EngineeringDto>,
    /// The expansion along the material axes, 3 × 3 in 1/K, symmetric, the same at every temperature. Give this or `expansion_table`.
    #[serde(default)]
    expansion_per_k: Option<[[f64; 3]; 3]>,
    /// The expansion as a table against temperature, in place of `expansion_per_k`: two or more points, temperatures strictly increasing, linear between points. The thermal strain is the integral of the expansion from `t_ref_k` to the temperature; `t_ref_k` and every nodal temperature must lie inside the table.
    #[serde(default)]
    expansion_table: Option<Vec<ExpansionPointDto>>,
    /// The material axes `[x, y, z]`, each a unit vector in the geometry's frame, orthonormal and right-handed (default: the geometry's own axes).
    #[serde(default)]
    frame: Option<[[f64; 3]; 3]>,
}

impl GeneralMaterialDto {
    /// The core material, checked: a material that is not one, or a table that does not hold `t_ref`,
    /// is `invalid_request` naming `region`.
    fn material(&self, region: &str, t_ref: Temperature) -> Result<GeneralMaterial, ToolError> {
        let bad = |detail: String| {
            err(
                "invalid_request",
                format!("general_materials {region}: {detail}"),
            )
        };
        let stiffness = match (&self.stiffness_pa, &self.engineering) {
            (Some(c), None) => c.map(|row| row.map(Stress::new)),
            (None, Some(e)) => EngineeringConstants {
                e: e.e_pa.map(Stress::new),
                nu12: Ratio::new(e.nu12),
                nu13: Ratio::new(e.nu13),
                nu23: Ratio::new(e.nu23),
                g12: Stress::new(e.g12_pa),
                g23: Stress::new(e.g23_pa),
                g31: Stress::new(e.g31_pa),
            }
            .stiffness()
            .map_err(|e| bad(e.to_string()))?,
            _ => {
                return Err(bad(
                    "give exactly one of stiffness_pa and engineering".to_string()
                ));
            }
        };
        let expansion = match (&self.expansion_per_k, &self.expansion_table) {
            (Some(a), None) => Expansion::Constant(a.map(|row| row.map(Cte::new))),
            (None, Some(table)) => Expansion::Curve(ExpansionCurve {
                points: table
                    .iter()
                    .map(|p| {
                        (
                            Temperature::new(p.t_k),
                            p.alpha_per_k.map(|row| row.map(Cte::new)),
                        )
                    })
                    .collect(),
            }),
            _ => {
                return Err(bad(
                    "give exactly one of expansion_per_k and expansion_table".to_string(),
                ));
            }
        };
        let material = GeneralMaterial {
            stiffness,
            expansion,
            frame: frame_of(self.frame),
        };
        material.check().map_err(|e| bad(e.to_string()))?;
        if let Expansion::Curve(curve) = &material.expansion {
            curve.strain(t_ref, t_ref).map_err(|e| bad(e.to_string()))?;
        }
        Ok(material)
    }
}

/// A pressure on a named face.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct PressureDto {
    /// A boundary face, named as a face mount's `face` is.
    face: String,
    /// The pressure, in Pa, positive pushing into the body.
    p_pa: f64,
}

/// Gravity with a density per region.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct GravityDto {
    /// The acceleration `[x, y, z]`, in m/s², in the mesh's frame.
    g_m_per_s2: [f64; 3],
    /// Region name to density in kg/m³, one entry per region.
    density_kg_per_m3: BTreeMap<String, f64>,
}

/// `structural_static` request.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct StructuralRequest {
    /// 64-hex id of a thermal run whose mesh run is a Gmsh, an in-house (`mesher` `gmsh` or `inhouse`) or a `hex-lenses` run (`mesh.hex_solids`). Mount faces and region keys are the mesh run's: a Gmsh run's `gmsh:<id>` or face-map names, an in-house run's `brep:<i>`, `brep:<k>:<i>` or a face's own tag and STEP product names (the `mesh` result's `regions`).
    thermal_run_id: String,
    /// The stress-free temperature, in K.
    t_ref_k: f64,
    /// Region name to isotropic material, one entry per region that is not in `general_materials`.
    materials: BTreeMap<String, MaterialDto>,
    /// Region name to a general material (a stiffness, an expansion and a material frame), for the regions that are not isotropic or whose expansion is a table (default none). A region is in this or in `materials`, not both. The export's `sigma_Pa` stays in the geometry's frame.
    #[serde(default)]
    general_materials: BTreeMap<String, GeneralMaterialDto>,
    /// Body force `[x, y, z]` in N/m³ (default zeros).
    #[serde(default)]
    body_force_n_per_m3: [f64; 3],
    /// Rollers.
    rollers: Vec<RollerDto>,
    /// Mounts (default none).
    #[serde(default)]
    mounts: Vec<MountDto>,
    /// Pressures on named faces (default none).
    #[serde(default)]
    pressure: Vec<PressureDto>,
    /// Gravity with a density per region, added to `body_force_n_per_m3` (default none).
    #[serde(default)]
    gravity: Option<GravityDto>,
    /// Also write per-region nodal stress, `stress_nodal.json` (default false). Deprecated: use `export: "regions"`, whose `sigma_Pa` is each tet's stress taken at the node (a hex or wedge gives its centroid stress); this file's mean of centroid stresses reads low on a face under bending (0.56 of the face's stress on a two-element-deep plate).
    #[serde(default)]
    nodal_stress: bool,
    /// How much `export.json` carries: `faces` (default), `stress` or `regions` (ADR-0062).
    #[serde(default)]
    export: ExportDto,
    /// Thin elastic bonds between two regions (default none; ADR-0067). Every joint of the thermal run must be a bond here, with the same `between` in the same order.
    #[serde(default)]
    bonds: Vec<BondDto>,
    /// Bolt pretensions (default none; ADR-0079): a tension `force_n` through the cut between the regions `a` and `b`, which must share a face. A support on b's side of the cut fixes the copies the cut makes: hold side a, or swap `between`. A pair a bond also names is refused.
    #[serde(default)]
    pretension: Vec<PretensionDto>,
    /// The output time, in s, to read from a transient thermal run (`rumi-thermal-transient`): required there, one of its `output_times_s`; refused for a steady run (default none).
    #[serde(default)]
    time_s: Option<f64>,
}

/// JSON Schema of a request type.
pub(crate) fn schema<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null)
}

/// Maps a `rumi_mesh_gmsh::Error` to a kind by variant, never by its text (which holds Gmsh's stderr and
/// face names). Shared by `mesh` and `inspect`.
fn gmsh_error_kind(e: &rumi_mesh_gmsh::Error) -> &'static str {
    use rumi_mesh_gmsh::Error as E;
    match e {
        E::InvalidMesh(_) | E::Folded(_) | E::FoldedMixed(_) => "invalid_mesh",
        E::GmshUnavailable { .. } => "gmsh_unavailable",
        E::GmshFailed { .. } | E::FaceMap { .. } | E::RegionName { .. } => "gmsh_failed",
        E::Setting { .. } => "invalid_request",
        E::Io(_) | E::Mesh(_) | E::Names(_) | E::Summary(_) => "io",
        _ => "internal",
    }
}

/// Maps a `rumi_mesh_gmsh::Error` that `rumi-thermal` or `rumi-structural` flattened to its Display text. Each match is anchored
/// on the start of that text, which is fixed; the rest holds caller-controlled text.
fn gmsh_kind(text: &str) -> &'static str {
    if text.starts_with(&format!(
        "gmsh {} is not usable",
        rumi_mesh_gmsh::GMSH_VERSION
    )) {
        "gmsh_unavailable"
    } else if text.starts_with("invalid mesh") {
        "invalid_mesh"
    } else if text.starts_with("gmsh run directory")
        || text.starts_with("gmsh output")
        || text.starts_with("gmsh names.json read:")
        || text.starts_with("gmsh summary.json read:")
    {
        "io"
    } else {
        "gmsh_failed"
    }
}

/// Whether a `mount` failure is an unknown face: `mount <i>: no face tag "<name>"; known: ...`.
fn is_unknown_mount_face(detail: &str) -> bool {
    detail
        .strip_prefix("mount ")
        .and_then(|rest| rest.split_once(": "))
        .is_some_and(|(i, msg)| {
            i.bytes().all(|b| b.is_ascii_digit()) && msg.starts_with("no face tag ")
        })
}

/// `e` as a tool error; a `Failed` whose `what` no tool maps takes `fallback`.
fn mapped_error(e: &rumi_core::Error, fallback: &'static str) -> ToolError {
    match e {
        rumi_core::Error::NotImplemented { .. } => err("not_implemented", e.to_string()),
        rumi_core::Error::Failed { what, detail } => {
            if *what == "sidecar" {
                return err(
                    "invalid_request",
                    format!(
                        "{e}; the in-house mesher names faces `brep:<i>`, `brep:<k>:<i>` or a face's own tag"
                    ),
                );
            }
            let kind = match *what {
                "gmsh" | "mesh run" => gmsh_kind(detail),
                "face selection" | "convection" | "face match" => "unknown_face",
                "mount" if is_unknown_mount_face(detail) => "unknown_face",
                "mount" => "bad_mount",
                "material" => "unknown_region",
                "io" | "run" => "io",
                "invalid mesh" => "invalid_mesh",
                "stale run" => "stale_run",
                "step"
                | "flux"
                | "power"
                | "heat source"
                | "pressure"
                | "gravity"
                | "general material"
                | "conductivity tensor"
                | "faces"
                | "chord"
                | "setting" => "invalid_request",
                "joint" | "bond" | "pretension" => "invalid_request",
                "modes" => "invalid_request",
                "cholesky" | "elastic solve" | "conduction solve" | "modal solve"
                | "base shake" | "element stress" | "nodal stress" | "reactions" => "solve_failed",
                _ => fallback,
            };
            err(kind, e.to_string())
        }
        _ => err("internal", e.to_string()),
    }
}

fn core_error(e: &rumi_core::Error) -> ToolError {
    mapped_error(e, "internal")
}

/// The in-house mesher's error as a tool error: an unmapped failure is `invalid_mesh`, not `internal`.
fn inhouse_mesh_error(e: &rumi_core::Error) -> ToolError {
    mapped_error(e, "invalid_mesh")
}

/// An error of `rumi_mesh_inhouse::mesh_parts_run`: a part refused for its parameters (`Failed` `parts`) is
/// `invalid_request`; anything else, a part the kernel would not build from valid parameters (`part build`)
/// included, maps as [`inhouse_mesh_error`] maps it (`invalid_mesh` for a mesher's own failure).
fn parts_mesh_error(e: &rumi_core::Error) -> ToolError {
    match e {
        rumi_core::Error::Failed { what: "parts", .. } => err("invalid_request", e.to_string()),
        _ => inhouse_mesh_error(e),
    }
}

/// Meshes `source` in-house at `spec`'s size; the one call of `mesh_step` and of `mesh_parts_run`, so every
/// in-house failure maps alike. A part whose parameters are refused is `invalid_request`.
fn inhouse_mesh(
    source: MeshSource<'_>,
    spec: &MeshSpec,
    faces: &[FaceQuery],
    chords: &rumi_mesh_inhouse::Chords,
    settings: &rumi_mesh_inhouse::Settings,
    runs_root: &Path,
) -> Result<(Run, rumi_mesh::VolumeMesh), ToolError> {
    let order = match spec.order {
        ElementOrder::Linear => rumi_mesh_inhouse::Order::Linear,
        ElementOrder::Quadratic => rumi_mesh_inhouse::Order::Quadratic,
        other => {
            return Err(err(
                "not_implemented",
                format!("order {other:?}: mesher inhouse makes Tet4 and Tet10"),
            ));
        }
    };
    match source {
        MeshSource::Step(step) => {
            let inhouse = rumi_mesh_inhouse::Spec {
                max_edge: spec.size,
                import_tolerance: spec.boolean_tolerance,
            };
            // Tet10 of a STEP of one solid or several (ADR-0068, ADR-0070).
            rumi_mesh_inhouse::mesh_step_set(
                step, &inhouse, faces, order, chords, settings, runs_root,
            )
            .map_err(|e| inhouse_mesh_error(&e))
        }
        MeshSource::Parts(parts) => rumi_mesh_inhouse::mesh_parts_run_set(
            &parts, spec.size, order, chords, settings, runs_root,
        )
        .map_err(|e| parts_mesh_error(&e)),
    }
}

/// An error of [`hex_lenses::write_run`] or [`hex_lenses::joined_mesh`]: a lens that is refused, is not its solid or
/// names none, and a face map that does not parse, is `invalid_request`; a rim that does not meet its grid is
/// `invalid_mesh`; anything else maps as [`core_error`] maps it.
fn hex_lenses_error(e: &rumi_core::Error) -> ToolError {
    match e {
        // The core's `what` for a lens is the module's name, not the request's: only its detail is shown.
        rumi_core::Error::Failed {
            what: "hex_lenses",
            detail,
        } => err("invalid_request", format!("hex_solids: {detail}")),
        rumi_core::Error::Failed {
            what: "parts" | "drop" | "merge" | "sidecar",
            ..
        } => err("invalid_request", format!("hex_solids: {e}")),
        rumi_core::Error::Failed { what: "weld", .. } => {
            err("invalid_mesh", format!("hex_solids: {e}"))
        }
        _ => core_error(e),
    }
}

/// The largest `warn_angle_deg`: a regular tet's dihedral angle is 70.5 degrees, so over it every mesh would warn.
const MAX_WARN_ANGLE_DEG: f64 = 70.0;

/// The angle under which a mesh is warned of.
#[derive(Debug, Clone, Copy)]
enum WarnAngle {
    /// R6's bar, `R6_MIN_DIHEDRAL`.
    Default,
    /// `warn_angle_deg`, above zero.
    Given(f64),
}

/// The warning of a mesh with a tet under `warn`; `None` when it has none. On a mixed mesh it counts tets, and
/// names no `inspect`, which refuses a `hex-lenses` run.
fn low_angle_text(mesh: &rumi_mesh::VolumeMesh, warn: WarnAngle) -> Option<String> {
    let bar = match warn {
        WarnAngle::Default => rumi_core::tolerance::R6_MIN_DIHEDRAL,
        WarnAngle::Given(a) => rumi_core::tolerance::AngTol::new(a.to_radians()).ok()?,
    };
    let low = rumi_validate::low_angles(mesh, bar)?;
    // Rounded down, so an angle under the bar never reads as the bar.
    let angle = (low.angle.radians().to_degrees() * 100.0).floor() / 100.0;
    let bar = match warn {
        WarnAngle::Default => format!("{:.0}", bar.radians().to_degrees()),
        WarnAngle::Given(a) => a.to_string(),
    };
    let region = (mesh.regions.get(low.worst)).map_or_else(String::new, |r| format!(" in {r:?}"));
    let (x, y, z) = (low.at.x.value(), low.at.y.value(), low.at.z.value());
    let (of, cell, inspect) = if mesh.is_all_tets() {
        ("", "element", ": inspect writes every element's angle")
    } else {
        ("'s tets", "tet", "")
    };
    Some(format!(
        "the worst angle of the mesh{of} is {angle:.2} degrees, under {bar} ({} of {} {cell}s are under it). The worst {cell} is{region} \
         at ({x:.3}, {y:.3}, {z:.3}) mm. A result near such elements is less accurate. Mesh again with a smaller size_mm, or check \
         that the results you need are not near them{inspect}.",
        low.count,
        mesh.tets.len(),
    ))
}

/// `mesh`.
pub(crate) fn mesh(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: MeshRequest = parse(req)?;
    let spec = req.spec()?;
    let step = req.step()?;
    // With `hex_solids` the result is the mixed run's, upstream the Gmsh run it was made from.
    let (run, mesh, ties) = match req.lenses()? {
        Lenses::Joined(names) => {
            let (run, mesh) = req.joined_mesh(step.path()?, &names, &spec, runs_root)?;
            (run, mesh, Some(Vec::new()))
        }
        Lenses::Tied(lenses) => {
            let (run, mesh) = match req.mesher {
                MesherDto::Gmsh => req.gmsh_mesh(step.path()?, &spec, runs_root)?,
                MesherDto::Inhouse => {
                    let (faces, chords) = (req.face_queries(), req.chords());
                    inhouse_mesh(step, &spec, &faces, &chords, &req.settings()?, runs_root)?
                }
            };
            if lenses.is_empty() {
                (run, mesh, None)
            } else {
                let (run, mesh, ties) =
                    hex_lenses::write_run(&run.id, &mesh, &lenses, spec.size, runs_root)
                        .map_err(|e| hex_lenses_error(&e))?;
                (run, mesh, Some(ties))
            }
        }
    };
    let mut warnings = run_warnings(&run, "mesh run", runs_root)?;
    if let Some(text) = (req.warn_angle()).and_then(|warn| low_angle_text(&mesh, warn)) {
        // On stderr too, as an in-house run's own warnings are: `rumi mesh` prints only the run id.
        // Not `eprintln!`, which panics when stderr is closed: the mesh is made.
        let _ =
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("warning: {text}\n"));
        warnings.push(text);
    }
    let regions: std::collections::BTreeSet<&String> = mesh.regions.iter().collect();
    let run_id = run.id.as_str().to_string();
    let mut result = json!({
        "run_id": run_id,
        "hit": run.hit,
        "nodes": mesh.nodes.len(),
        "tets": mesh.tets.len(),
        "regions": regions,
        "faces": mesh.face_tags(),
    });
    if !mesh.pyramids.is_empty() {
        result["pyramids"] = json!(mesh.pyramids.len());
    }
    if let Some(ties) = ties {
        result["hexes"] = json!(mesh.hexes.len());
        result["wedges"] = json!(mesh.wedges.len());
        result["ties"] = (ties.iter())
            .map(|t| json!({"slave": t.slave, "master": t.master}))
            .collect();
    }
    warn_in(&mut result, &warnings);
    Ok(ToolOutput { result, run_id })
}

/// Puts what a mesh run warns of into a tool's `result`: only a run with something to warn of gives it the key (spec E8-01).
fn warn_in(result: &mut Value, warnings: &[String]) {
    if !warnings.is_empty() {
        result["warnings"] = json!(warnings);
    }
}

/// The mesher that wrote a mesh run: the one list of mesh tools, matched by `read_mesh_run` and `structural_static`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mesher {
    Gmsh,
    Inhouse,
    /// The mixed mesh run of [`hex_lenses`]; no mesher a request names.
    HexLenses,
}

/// `not_implemented`: `tool` does not take the `hex-lenses` run `run`.
fn refuse_hex_lenses(tool: &str, run: &RunId) -> ToolError {
    err(
        "not_implemented",
        format!(
            "{tool}: run {} is a {} run, which {tool} does not take yet",
            run.as_str(),
            hex_lenses::TOOL
        ),
    )
}

/// The mesher of `run`, by its manifest's tool (`gmsh`, `inhouse` or `hex-lenses`); any other tool is `run_not_found`, its
/// detail starting with the request `field`.
fn mesher_of(run: &Run, field: &str) -> Result<Mesher, ToolError> {
    match run.manifest.tool.as_str() {
        "gmsh" => Ok(Mesher::Gmsh),
        "inhouse" => Ok(Mesher::Inhouse),
        hex_lenses::TOOL => Ok(Mesher::HexLenses),
        other => Err(err(
            "run_not_found",
            format!(
                "{field}: run {} is a {other} run, not a gmsh, inhouse or hex-lenses mesh run",
                run.id.as_str()
            ),
        )),
    }
}

/// Which mesh the warnings a `hex-lenses` run repeats are of: added to each of its texts, and on stderr a line of its own.
const OF_THE_GMSH_MESH: &str = "This is of the Gmsh mesh before hex_solids replaced its lenses: the hexahedra have \
                                faces of their own, which no repair moved";

/// [`OF_THE_GMSH_MESH`] for a joined run, whose Gmsh mesh never had the lenses.
const OF_THE_REST: &str = "This is of the Gmsh mesh of the part around the hex_solids lenses, which were joined to \
                           it afterwards: the hexahedra and wedges are not in it, and no repair moved them";

/// Follows a repeated text that advises the in-house mesher: the Gmsh run of a tied mesh is all tets, so its text is
/// written with that advice, which the mesh with its lenses replaced refuses.
const NO_IN_HOUSE: &str =
    "With hex_solids only a smaller size_mm helps: mesher: inhouse takes no hex_solids";

/// What the mesh run `run` (request `field`) warns of, by its mesher. A `hex-lenses` run keeps nothing of its own: it
/// gives what the Gmsh run it was made from keeps, and says which mesh this is of (before the lenses were replaced, or of
/// the part the lenses were joined to: only a joined run has the input `solids.json`), also on stderr, where the Gmsh
/// step printed its texts before that.
fn run_warnings(run: &Run, field: &str, runs_root: &Path) -> Result<Vec<String>, ToolError> {
    match mesher_of(run, field)? {
        Mesher::Gmsh => rumi_mesh_gmsh::run_warnings(&run.dir)
            .map_err(|e| err(gmsh_error_kind(&e), e.to_string())),
        Mesher::Inhouse => rumi_mesh_inhouse::run_warnings(&run.dir).map_err(|e| core_error(&e)),
        Mesher::HexLenses => {
            let of = if run.manifest.inputs.contains_key("solids.json") {
                OF_THE_REST
            } else {
                OF_THE_GMSH_MESH
            };
            let (mut texts, mut taken_back) = (Vec::new(), false);
            for made_from in &run.manifest.upstream {
                let gmsh_run = open_run(field, made_from.as_str(), runs_root)?;
                for text in run_warnings(&gmsh_run, field, runs_root)? {
                    if text.contains("in-house mesher") {
                        texts.push(format!("{text}. {of}. {NO_IN_HOUSE}"));
                        taken_back = true;
                    } else {
                        texts.push(format!("{text}. {of}"));
                    }
                }
            }
            if !texts.is_empty() {
                // Not `eprintln!`, which panics when stderr is closed: the mesh is made.
                let _ = std::io::Write::write_fmt(
                    &mut std::io::stderr(),
                    format_args!("warning: {of}\n"),
                );
            }
            if taken_back {
                let _ = std::io::Write::write_fmt(
                    &mut std::io::stderr(),
                    format_args!("warning: {NO_IN_HOUSE}\n"),
                );
            }
            Ok(texts)
        }
    }
}

/// The unvalidated mesh of the mesh run `run` (field `mesh_run_id`), read by its mesher: `gmsh` with
/// `rumi_mesh_gmsh::read_run`, `inhouse` with `rumi_mesh_inhouse::read_run`, `hex-lenses` with
/// [`hex_lenses::read_run`]; any other tool is `run_not_found`.
fn read_mesh_run(run: &Run) -> Result<rumi_mesh::VolumeMesh, ToolError> {
    match mesher_of(run, "mesh_run_id")? {
        Mesher::Gmsh => {
            rumi_mesh_gmsh::read_run(&run.dir).map_err(|e| err(gmsh_error_kind(&e), e.to_string()))
        }
        Mesher::Inhouse => rumi_mesh_inhouse::read_run(&run.dir).map_err(|e| core_error(&e)),
        Mesher::HexLenses => hex_lenses::read_run(&run.dir)
            .map(|(mesh, _)| mesh)
            .map_err(|e| core_error(&e)),
    }
}

/// `inspect`.
pub(crate) fn inspect(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    use std::fmt::Write;
    let req: InspectRequest = parse(req)?;
    let mesh_run = open_run("mesh_run_id", &req.mesh_run_id, runs_root)?;
    // `inspect` reports tets and validates the whole mesh, while a tied mesh is checked part by part (ADR-0088).
    if mesh_run.manifest.tool == hex_lenses::TOOL {
        return Err(refuse_hex_lenses("inspect", &mesh_run.id));
    }
    let worst = req.worst;
    let io = |e: std::io::Error| err("io", format!("inspect run directory: {e}"));
    let worst_text = worst.to_string();
    let run = Run::start(
        runs_root,
        "rumi-inspect",
        env!("CARGO_PKG_VERSION"),
        &[("worst", worst_text.as_bytes())],
        std::slice::from_ref(&mesh_run.id),
    )
    .map_err(|e| match e {
        rumi_jobs::StartError::Stale(stale) => {
            let label = tool_label(&mesh_run.manifest.tool);
            err("stale_run", format!("inspect: {label} {stale}"))
        }
        e @ rumi_jobs::StartError::Io(_) => err("io", format!("inspect run directory: {e}")),
    })?;
    if run.hit {
        let report = std::fs::read_to_string(run.dir.join("report.txt")).map_err(io)?;
        let run_id = run.id.as_str().to_string();
        return Ok(ToolOutput {
            result: json!({ "run_id": run_id, "hit": true, "report": report }),
            run_id,
        });
    }
    // A miss built in a temporary directory: any failure removes it, so a failed run leaves nothing.
    let built = (|| -> Result<String, ToolError> {
        // `read_mesh_run`, not `open_mesh`: `inspect_mesh` validates once, and its report is judged here as
        // `open_mesh` judges its own (#646).
        let mesh = read_mesh_run(&mesh_run)?;
        // The report and `quality.vtk` measure tets only.
        if !mesh.pyramids.is_empty() {
            return Err(err(
                "not_implemented",
                format!(
                    "inspect: run {} holds pyramids, which inspect does not take yet",
                    mesh_run.id.as_str()
                ),
            ));
        }
        let got = inspect_mesh(&mesh);
        let ran = got.report().ran();
        if !got.report().is_pass() || !Check::ALL.iter().all(|c| ran.contains(c)) {
            let e = rumi_mesh_gmsh::Error::InvalidMesh(got.report().clone());
            return Err(err(gmsh_error_kind(&e), e.to_string()));
        }
        if let Some(folded) = rumi_validate::folded(&mesh, rumi_validate::SolveFor::Displacement) {
            let e = rumi_mesh_gmsh::Error::Folded(folded);
            return Err(err(gmsh_error_kind(&e), e.to_string()));
        }
        // Worst first: lowest aspect ratio, ties by tet index (the order of `Inspection::worst`).
        let mut ranked = got.tets().to_vec();
        ranked.sort_by(|x, y| {
            (x.aspect_ratio.value().total_cmp(&y.aspect_ratio.value())).then(x.tet.cmp(&y.tet))
        });
        let mut report = format!("{}\n", got.report());
        // What a Gmsh run keeps, and a fold it says nothing of: in a run from before the repair, or in an in-house one.
        let mut warnings = rumi_mesh_gmsh::run_warnings(&mesh_run.dir)
            .map_err(|e| err(gmsh_error_kind(&e), e.to_string()))?;
        for text in rumi_mesh_gmsh::mesh_warnings(&mesh) {
            if !warnings.contains(&text) {
                warnings.push(text);
            }
        }
        for text in warnings {
            let _ = writeln!(report, "warning: {text}");
        }
        let _ = writeln!(
            report,
            "worst {} of {} tets (aspect ratio, dihedral range in degrees):",
            worst.min(ranked.len()),
            got.tets().len()
        );
        for q in ranked.iter().take(worst) {
            let _ = writeln!(
                report,
                "tet {}: aspect {:.4}, dihedral {:.2} to {:.2}",
                q.tet,
                q.aspect_ratio.value(),
                q.min_dihedral.radians().to_degrees(),
                q.max_dihedral.radians().to_degrees()
            );
        }
        report.push_str("dihedral histogram (10 degree bins from 0):\n");
        for (k, n) in got.histogram().iter().enumerate() {
            let _ = writeln!(report, "{:3}-{:3}: {n}", k * 10, (k + 1) * 10);
        }
        let lows: Vec<Ratio> = got
            .tets()
            .iter()
            .map(|q| Ratio::new(q.min_dihedral.radians()))
            .collect();
        let aspects: Vec<Ratio> = got
            .tets()
            .iter()
            .map(|q| Ratio::new(q.aspect_ratio.value()))
            .collect();
        if lows.len() != mesh.tets.len() {
            return Err(err(
                "invalid_mesh",
                format!(
                    "{} of {} tets have quality values; the cell data need one per tet",
                    lows.len(),
                    mesh.tets.len()
                ),
            ));
        }
        let cells: [(&str, &[Ratio]); 2] =
            [("min_dihedral_rad", &lows), ("aspect_ratio", &aspects)];
        let vtk = rumi_mesh::vtk::write_vtk_cells(&mesh, &cells);
        std::fs::write(run.dir.join("report.txt"), &report).map_err(io)?;
        std::fs::write(run.dir.join("quality.vtk"), &vtk).map_err(io)?;
        Ok(report)
    })();
    let report = match built {
        Ok(report) => report,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run.dir);
            return Err(e);
        }
    };
    let run = match run.finish() {
        Ok(run) => run,
        Err(e) => return Err(io(e)),
    };
    let run_id = run.id.as_str().to_string();
    Ok(ToolOutput {
        result: json!({ "run_id": run_id, "hit": false, "report": report }),
        run_id,
    })
}

/// The films' own values and face names, before anything is looked up or meshed: `h_w_per_m2_k` >= 0, and no
/// `gmsh:<id>` face under `mesher: inhouse`.
fn check_convection(convection: &[ConvectionDto], mesh: &MeshRequest) -> Result<(), ToolError> {
    for c in convection {
        if c.h_w_per_m2_k.is_nan() || c.h_w_per_m2_k < 0.0 {
            return Err(err(
                "invalid_request",
                format!(
                    "convection h_w_per_m2_k must be >= 0, got {}",
                    c.h_w_per_m2_k
                ),
            ));
        }
    }
    if mesh.mesher == MesherDto::Inhouse
        && let Some(c) = convection.iter().find(|c| c.face.starts_with("gmsh:"))
    {
        return Err(err(
            "invalid_request",
            format!(
                "convection face {}: Gmsh's face id; mesher inhouse names faces `brep:<i>`, `brep:<k>:<i>` or a face's own tag",
                c.face
            ),
        ));
    }
    Ok(())
}

/// The result of the thermal run `id`: its id, and what the mesh it made or reused warns of, as `mesh` says it.
fn thermal_output(id: &RunId, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let run_id = id.as_str().to_string();
    let mut result = json!({ "run_id": run_id });
    for mesh_run in &open_run("thermal run", &run_id, runs_root)?
        .manifest
        .upstream
    {
        let field = "mesh run";
        let mesh_run = open_run(field, mesh_run.as_str(), runs_root)?;
        warn_in(&mut result, &run_warnings(&mesh_run, field, runs_root)?);
    }
    Ok(ToolOutput { result, run_id })
}

/// `thermal_steady`.
pub(crate) fn thermal_steady(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: ThermalRequest = parse(req)?;
    // Every `invalid_request` comes before any `not_implemented` (quadratic in `spec`).
    check_convection(&req.convection, &req.mesh)?;
    if req.mesh.mesher == MesherDto::Inhouse {
        let named = (req.fixed_faces.iter().map(|f| ("fixed_faces", &f.face)))
            .chain(req.flux.iter().map(|f| ("flux", &f.face)))
            .chain(req.power.iter().map(|f| ("power", &f.face)));
        for (field, face) in named {
            if face.starts_with("gmsh:") {
                return Err(err(
                    "invalid_request",
                    format!(
                        "{field} face {face}: Gmsh's face id; mesher inhouse names faces `brep:<i>`, `brep:<k>:<i>` or a face's own tag"
                    ),
                ));
            }
        }
    }
    // The heat source's own shape (counts, spacing, value count), before anything is looked up or meshed;
    // whether it covers the mesh is the core's to say.
    let source = req.heat_source.map(|s| rumi_thermal::HeatField {
        origin: Point3 {
            x: Length::new(s.origin_mm[0]),
            y: Length::new(s.origin_mm[1]),
            z: Length::new(s.origin_mm[2]),
        },
        spacing: s.spacing_mm.map(Length::new),
        counts: s.counts,
        values: s.q_w_per_m3.into_iter().map(HeatGeneration::new).collect(),
    });
    if let Some(source) = &source {
        source.check().map_err(|e| core_error(&e))?;
    }
    // The conductivity tensors' own values, before anything is looked up or meshed; whether each names
    // a region is the core's to say.
    let mut tensors = BTreeMap::new();
    for (region, tensor) in &req.conductivity_tensors {
        if req.conductivity_w_per_m_k.contains_key(region) {
            return Err(err(
                "invalid_request",
                format!(
                    "{region} is in both conductivity_w_per_m_k and conductivity_tensors: a region has one"
                ),
            ));
        }
        tensors.insert(region.clone(), tensor.tensor(region)?);
    }
    let joints = joints_of(&req.joints)?;
    let spec = req.mesh.spec_without_warn_angle()?;
    let lenses = req.mesh.lenses()?;
    let mut fixed = Vec::new();
    for f in req.fixed {
        fixed.push((
            FacePlane {
                axis: f.axis.into(),
                at: Length::new(f.at_mm),
            },
            Temperature::new(f.t_k),
        ));
    }
    let mut convection = Vec::new();
    for c in req.convection {
        convection.push(Convection {
            face: c.face,
            h: HeatTransferCoeff::new(c.h_w_per_m2_k),
            ambient: Temperature::new(c.ambient_k),
        });
    }
    let mut k = BTreeMap::new();
    for (region, v) in req.conductivity_w_per_m_k {
        k.insert(region, Conductivity::new(v));
    }
    let q = req.heat_generation_w_per_m3;
    let fixed_faces: Vec<(String, Temperature)> = req
        .fixed_faces
        .into_iter()
        .map(|f| (f.face, Temperature::new(f.t_k)))
        .collect();
    let flux: Vec<rumi_thermal::Flux> = req
        .flux
        .into_iter()
        .map(|f| rumi_thermal::Flux {
            face: f.face,
            q: HeatFlux::new(f.q_w_per_m2),
        })
        .collect();
    let power: Vec<rumi_thermal::Power> = req
        .power
        .into_iter()
        .map(|f| rumi_thermal::Power {
            face: f.face,
            p: HeatFlow::new(f.p_w),
        })
        .collect();
    let step = req.mesh.step()?;
    let loads = rumi_thermal::SteadyLoads {
        fixed: &fixed,
        fixed_faces: &fixed_faces,
        convection: &convection,
        flux: &flux,
        power: &power,
        k: &k,
        q: HeatGeneration::new(q),
        source: source.as_ref(),
    };
    let export = ExportDetail::from(req.export);
    let id = match (&lenses, req.mesh.mesher) {
        // With no tensor and no joint these are `run_steady_meshed_exporting` and
        // `run_steady_on_mesh_exporting`: the tensors and the joints are run inputs only when given.
        // With `hex_solids` (`gmsh` only) the solve is on the mixed run `mesh` makes: tied as its `ties.json` says for
        // parts, joined with no tie for named solids.
        (Lenses::Joined(names), _) => {
            let (mesh_run, mesh) = req
                .mesh
                .joined_mesh(step.path()?, names, &spec, runs_root)?;
            rumi_thermal::run_steady_on_mesh_joined(
                &mesh,
                &mesh_run.id,
                &loads,
                export,
                &tensors,
                &joints,
                runs_root,
            )
        }
        (Lenses::Tied(lenses), MesherDto::Gmsh) if !lenses.is_empty() => {
            let (gmsh_run, mesh) = req.mesh.gmsh_mesh(step.path()?, &spec, runs_root)?;
            let (mesh_run, mesh, ties) =
                hex_lenses::write_run(&gmsh_run.id, &mesh, lenses, spec.size, runs_root)
                    .map_err(|e| hex_lenses_error(&e))?;
            rumi_thermal::run_steady_on_mesh_tied(
                &mesh,
                &mesh_run.id,
                &loads,
                export,
                &tensors,
                &joints,
                &ties,
                runs_root,
            )
        }
        // The run of a mesh with a Gmsh setting is made as an in-house mesh's is; `run_steady_meshed_joined` takes none.
        (_, MesherDto::Gmsh) if req.mesh.gmsh_settings() != Default::default() => {
            let (mesh_run, mesh) = req.mesh.gmsh_mesh(step.path()?, &spec, runs_root)?;
            rumi_thermal::run_steady_on_mesh_joined(
                &mesh,
                &mesh_run.id,
                &loads,
                export,
                &tensors,
                &joints,
                runs_root,
            )
        }
        (_, MesherDto::Gmsh) => rumi_thermal::run_steady_meshed_joined(
            step.path()?,
            &spec,
            &loads,
            export,
            &tensors,
            &joints,
            runs_root,
        ),
        (_, MesherDto::Inhouse) => {
            let (mesh_run, mesh) = inhouse_mesh(
                step,
                &spec,
                &req.mesh.face_queries(),
                &req.mesh.chords(),
                &req.mesh.settings()?,
                runs_root,
            )?;
            rumi_thermal::run_steady_on_mesh_joined(
                &mesh,
                &mesh_run.id,
                &loads,
                export,
                &tensors,
                &joints,
                runs_root,
            )
        }
    }
    .map_err(|e| core_error(&e))?;
    thermal_output(&id, runs_root)
}

/// A map of region name to number as a map of region name to quantity.
fn by_region<T>(m: BTreeMap<String, f64>, f: fn(f64) -> T) -> BTreeMap<String, T> {
    m.into_iter().map(|(r, v)| (r, f(v))).collect()
}

/// `thermal_transient`.
pub(crate) fn thermal_transient(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: ThermalTransientRequest = parse(req)?;
    check_convection(&req.convection, &req.mesh)?;
    let fixed: Vec<(FacePlane, Temperature)> = (req.fixed.iter())
        .map(|f| {
            (
                FacePlane {
                    axis: f.axis.into(),
                    at: Length::new(f.at_mm),
                },
                Temperature::new(f.t_k),
            )
        })
        .collect();
    let convection: Vec<Convection> = (req.convection.into_iter())
        .map(|c| Convection {
            face: c.face,
            h: HeatTransferCoeff::new(c.h_w_per_m2_k),
            ambient: Temperature::new(c.ambient_k),
        })
        .collect();
    let k = by_region(req.conductivity_w_per_m_k, Conductivity::new);
    let rho = by_region(req.density_kg_per_m3, Density::new);
    let cp = by_region(req.specific_heat_j_per_kg_k, SpecificHeat::new);
    let times: Vec<Time> = req.output_times_s.iter().map(|&t| Time::new(t)).collect();
    let input = rumi_thermal::TransientRunInput {
        fixed: &fixed,
        convection: &convection,
        k: &k,
        q: HeatGeneration::new(req.heat_generation_w_per_m3),
        t0: Temperature::new(req.t0_k),
        dt: Time::new(req.dt_s),
        times: &times,
        rho: &rho,
        cp: &cp,
    };
    // Everything that needs no mesh, before the STEP is looked for or meshed. A bad time or step is the
    // request's, `invalid_request` with the check's own text; a region error is `unknown_region`.
    input.check().map_err(|e| match &e {
        rumi_core::Error::Failed {
            what: "transient",
            detail,
        } => err("invalid_request", detail.clone()),
        _ => core_error(&e),
    })?;
    let spec = req.mesh.spec_without_warn_angle()?;
    req.mesh.refuse_hex_solids_in("thermal_transient")?;
    let step = req.mesh.step()?;
    let id = match req.mesh.mesher {
        MesherDto::Gmsh if req.mesh.gmsh_settings() != Default::default() => {
            let (mesh_run, mesh) = req.mesh.gmsh_mesh(step.path()?, &spec, runs_root)?;
            rumi_thermal::run_transient_on_mesh(&mesh, &mesh_run.id, &input, runs_root)
        }
        MesherDto::Gmsh => {
            rumi_thermal::run_transient_meshed(step.path()?, &spec, &input, runs_root)
        }
        MesherDto::Inhouse => {
            let (mesh_run, mesh) = inhouse_mesh(
                step,
                &spec,
                &req.mesh.face_queries(),
                &req.mesh.chords(),
                &req.mesh.settings()?,
                runs_root,
            )?;
            rumi_thermal::run_transient_on_mesh(&mesh, &mesh_run.id, &input, runs_root)
        }
    }
    .map_err(|e| core_error(&e))?;
    thermal_output(&id, runs_root)
}

/// The opened run `id` names under `runs_root`, whatever its tool: `id` must be 64 lowercase hex digits and have a
/// manifest (`run_not_found` otherwise); a manifest that does not parse is `io`.
fn open_run(field: &str, id: &str, runs_root: &Path) -> Result<Run, ToolError> {
    if id.len() != 64 || !id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(err(
            "invalid_request",
            format!("{field} must be 64 lowercase hex digits"),
        ));
    }
    let run: RunId = serde_json::from_value(Value::String(id.to_string()))
        .map_err(|e| err("invalid_request", format!("{field}: {e}")))?;
    if !runs_root.join(id).join("manifest.json").is_file() {
        return Err(err(
            "run_not_found",
            format!("{field}: no run {id} under {}", runs_root.display()),
        ));
    }
    Run::open(runs_root, &run)
        .map_err(|e| err("io", format!("{field}: run {id}: manifest.json: {e}")))
}

/// A tool name without its `rumi-` prefix.
fn tool_label(tool: &str) -> &str {
    tool.strip_prefix("rumi-").unwrap_or(tool)
}

/// Refuses `run` as `stale_run` when a file an upstream run wrote has changed since `run` read it, before any
/// of those files is opened. The detail is `<run's tool> run <id>: <upstream's tool> run <id>: <file> changed
/// since it was read`, each tool from its manifest without the `rumi-` prefix.
fn check_upstream(run: &Run, runs_root: &Path) -> Result<(), ToolError> {
    let Err(stale) = rumi_jobs::check_upstream(runs_root, run) else {
        return Ok(());
    };
    let upstream_tool = Run::open(runs_root, &stale.upstream)
        .map(|u| tool_label(&u.manifest.tool).to_string())
        .unwrap_or_else(|_| "upstream".to_string());
    Err(err(
        "stale_run",
        format!(
            "{} run {}: {upstream_tool} {stale}",
            tool_label(&run.manifest.tool),
            run.id.as_str()
        ),
    ))
}

/// `invalid_request` for the first isotropic material, `(region, E in Pa, Poisson's ratio)`, that no stable solid has.
fn check_elastic<'a>(
    mut materials: impl Iterator<Item = (&'a String, f64, f64)>,
) -> Result<(), ToolError> {
    match materials.find(|&(_, e, nu)| !(e > 0.0 && nu > -1.0 && nu < 0.5)) {
        Some((region, e, nu)) => Err(err(
            "invalid_request",
            format!(
                "materials of {region}: e_pa must be > 0 and nu in (-1, 0.5), got {e} and {nu}"
            ),
        )),
        None => Ok(()),
    }
}

/// `structural_static`.
pub(crate) fn structural_static(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: StructuralRequest = parse(req)?;
    check_mounts(&req.mounts)?;
    // `invalid_request` before the run lookups: a density that is not >= 0.
    if let Some((region, rho)) = (req.gravity.iter())
        .flat_map(|g| &g.density_kg_per_m3)
        .find(|(_, rho)| rho.is_nan() || **rho < 0.0)
    {
        return Err(err(
            "invalid_request",
            format!("gravity density_kg_per_m3 of {region} must be >= 0, got {rho}"),
        ));
    }
    check_elastic(req.materials.iter().map(|(r, m)| (r, m.e_pa, m.nu)))?;
    // The general materials' own values, before the run lookups; whether each names a region is the
    // core's to say.
    let t_ref = Temperature::new(req.t_ref_k);
    let mut general = BTreeMap::new();
    for (region, material) in &req.general_materials {
        if req.materials.contains_key(region) {
            return Err(err(
                "invalid_request",
                format!("{region} is in both materials and general_materials: a region has one"),
            ));
        }
        general.insert(region.clone(), material.material(region, t_ref)?);
    }
    let bonds = bonds_of(&req.bonds)?;
    let pretension = pretension_of(&req.pretension)?;
    let thermal = open_run("thermal_run_id", &req.thermal_run_id, runs_root)?;
    if !matches!(
        thermal.manifest.tool.as_str(),
        "rumi-thermal" | "rumi-thermal-transient"
    ) {
        return Err(err(
            "run_not_found",
            format!(
                "thermal_run_id: run {} is a {} run, not a rumi-thermal or rumi-thermal-transient run",
                req.thermal_run_id, thermal.manifest.tool
            ),
        ));
    }
    let time = req.time_s.map(Time::new);
    // A bad time is the request's, before the stale check.
    rumi_structural::stored_time(&thermal, time).map_err(|e| match &e {
        rumi_core::Error::Failed { what: "time", .. } => err("invalid_request", e.to_string()),
        _ => core_error(&e),
    })?;
    // The thermal run's mesh run must exist (`run_not_found` otherwise) and be a Gmsh, in-house or `hex-lenses` run; an
    // upstream that is not exactly one run is left to the core.
    let mesher = match thermal.manifest.upstream.as_slice() {
        [mesh_run] => {
            let field = "thermal_run_id: mesh run";
            Some(mesher_of(
                &open_run(field, mesh_run.as_str(), runs_root)?,
                field,
            )?)
        }
        _ => None,
    };
    check_upstream(&thermal, runs_root)?;
    let mut materials = BTreeMap::new();
    for (region, m) in req.materials {
        materials.insert(
            region,
            ElasticMaterial {
                e: Stress::new(m.e_pa),
                nu: Ratio::new(m.nu),
                alpha: Cte::new(m.alpha_per_k),
            },
        );
    }
    let mut body_force = [BodyForce::default(); 3];
    for (slot, v) in body_force.iter_mut().zip(req.body_force_n_per_m3) {
        *slot = BodyForce::new(v);
    }
    let (rollers, mounts) = supports(&req.rollers, &req.mounts);
    let input = StaticInput {
        t_ref,
        materials: &materials,
        body_force,
        rollers: &rollers,
        mounts: &mounts,
        nodal_stress: req.nodal_stress,
    };
    let pressure: Vec<Pressure> = req
        .pressure
        .into_iter()
        .map(|p| Pressure {
            face: p.face,
            p: Stress::new(p.p_pa),
        })
        .collect();
    let density: Option<([Acceleration; 3], BTreeMap<String, Density>)> = req.gravity.map(|g| {
        let density = g.density_kg_per_m3.into_iter();
        (
            g.g_m_per_s2.map(Acceleration::new),
            density
                .map(|(region, rho)| (region, Density::new(rho)))
                .collect(),
        )
    });
    let options = StaticOptions {
        export: ExportDetail::from(req.export),
        pressure: &pressure,
        gravity: density
            .as_ref()
            .map(|(g, density)| Gravity { g: *g, density }),
        ..Default::default()
    };
    // An in-house or `hex-lenses` mesh is opened here, the latter with its ties; a Gmsh mesh by `run_static`.
    // General materials, bonds and ties are run inputs only when given.
    let mesh_dir = || runs_root.join(thermal.manifest.upstream[0].as_str());
    let (mesh, ties) = match mesher {
        Some(Mesher::Inhouse) => {
            let mesh = rumi_mesh_inhouse::open_mesh(&mesh_dir()).map_err(|e| core_error(&e))?;
            (Some(mesh), Vec::new())
        }
        Some(Mesher::HexLenses) => {
            let (mesh, ties) = hex_lenses::read_run(&mesh_dir()).map_err(|e| core_error(&e))?;
            (Some(mesh), ties)
        }
        Some(Mesher::Gmsh) | None => (None, Vec::new()),
    };
    let options = rumi_structural::StaticOptions {
        mesh: mesh.as_ref(),
        ties: &ties,
        general: Some(&general),
        bonds: &bonds,
        pretension: &pretension,
        time,
        ..options
    };
    let run = rumi_structural::run_static(&thermal.id, &input, &options, runs_root)
        .map_err(|e| core_error(&e))?;
    supported(run.as_str(), runs_root)
}

/// A bolt pretension: the tension through the cut between two regions.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct PretensionDto {
    /// The two regions `[a, b]` whose shared face is the cut (region names, as `materials` names them); b's side of the cut gets the copies.
    between: [String; 2],
    /// The tension through the cut, in N, > 0 and finite.
    force_n: f64,
}

/// The pretensions a request gives, their forces checked before anything is looked up. Whether each pair
/// names two regions that share a face is the core's to say.
fn pretension_of(
    pretension: &[PretensionDto],
) -> Result<Vec<rumi_structural::Pretension>, ToolError> {
    pretension
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if !(p.force_n.is_finite() && p.force_n > 0.0) {
                return Err(err(
                    "invalid_request",
                    format!("pretension[{i}]: force_n must be positive and finite"),
                ));
            }
            Ok(rumi_structural::Pretension {
                between: p.between.clone(),
                force: Force::new(p.force_n),
            })
        })
        .collect()
}

// Row interface-layers (ADR-0067): the `joints` of `thermal_steady` and the `bonds` of `structural_static`.

/// A thin conducting joint between two regions: the heat flux across it from a to b is `h (T_a - T_b)`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct JointDto {
    /// The two regions `[a, b]` whose shared interface the joint is (STEP product names, as `conductivity_w_per_m_k` names them). The run gives region b its own nodes there; their ids follow the mesh's own in `nodal.json` and `export.json`, and `interfaces.json` lists them.
    between: [String; 2],
    /// The joint's conductance, in W/(m²·K), > 0: a thin layer of conductivity k and thickness t is k / t.
    h_w_per_m2_k: f64,
}

/// A thin elastic bond between two regions, with its stiffnesses per unit area, thickness and expansion.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct BondDto {
    /// The two regions `[a, b]` whose shared interface the bond is (region names, as `materials` names them); the jump is b's displacement minus a's.
    between: [String; 2],
    /// The traction along the interface's normal per metre of opening, in Pa/m, > 0. For a layer of modulus E and thickness t, E / t; for a bonded elastomer disc, the apparent modulus over t (the crate `rumi-fem`'s `apparent_modulus`).
    k_n_pa_per_m: f64,
    /// The traction across the normal per metre of sliding, in Pa/m, >= 0: the layer's shear modulus over its thickness.
    k_s_pa_per_m: f64,
    /// The layer's thickness, in mm, >= 0: it grows by `alpha_per_k * thickness_mm * dT` across itself, dT the mean of its two sides' temperatures minus `t_ref_k`.
    thickness_mm: f64,
    /// The layer's coefficient of expansion, in 1/K.
    alpha_per_k: f64,
}

/// The joints a request gives, their values checked before anything is looked up or meshed: an `h` not
/// positive and finite, or a joint between a region and itself, is `invalid_request`. Whether each names a
/// region is the core's to say.
fn joints_of(joints: &[JointDto]) -> Result<Vec<rumi_thermal::Joint>, ToolError> {
    joints
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let [a, b] = &j.between;
            if a == b {
                return Err(err(
                    "invalid_request",
                    format!("joints[{i}]: between {a} and {b}: both are {a}"),
                ));
            }
            let h = j.h_w_per_m2_k;
            if !(h.is_finite() && h > 0.0) {
                return Err(err(
                    "invalid_request",
                    format!("joints[{i}] {a}|{b}: h_w_per_m2_k must be > 0 and finite, got {h}"),
                ));
            }
            Ok(rumi_thermal::Joint {
                between: j.between.clone(),
                h: HeatTransferCoeff::new(h),
            })
        })
        .collect()
}

/// The bonds a request gives, their values checked (`rumi_structural::BondLayer::check`) before any run is
/// looked up: a layer that is not one, or a bond between a region and itself, is `invalid_request`.
fn bonds_of(bonds: &[BondDto]) -> Result<Vec<rumi_structural::Bond>, ToolError> {
    bonds
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let [ra, rb] = &b.between;
            if ra == rb {
                return Err(err(
                    "invalid_request",
                    format!("bonds[{i}]: between {ra} and {rb}: both are {ra}"),
                ));
            }
            let layer = rumi_structural::BondLayer {
                k_n: StiffnessPerArea::new(b.k_n_pa_per_m),
                k_s: StiffnessPerArea::new(b.k_s_pa_per_m),
                thickness: Length::new(b.thickness_mm),
                alpha: Cte::new(b.alpha_per_k),
            };
            layer
                .check()
                .map_err(|e| err("invalid_request", format!("bonds[{i}] {ra}|{rb}: {e}")))?;
            Ok(rumi_structural::Bond {
                between: b.between.clone(),
                layer,
            })
        })
        .collect()
}

/// An isotropic elastic material for a modal run: no expansion, a modal run has no temperature.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct ElasticDto {
    /// Young's modulus, in Pa, > 0.
    e_pa: f64,
    /// Poisson's ratio, in (-1, 0.5).
    nu: f64,
}

/// One point of a tabulated spectrum.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct SpectrumPointDto {
    /// The frequency, in Hz, > 0.
    f_hz: f64,
    /// The acceleration spectral density there, in (m/s²)²/Hz, > 0 (1 g²/Hz is 96.17).
    asd_m2_per_s4_per_hz: f64,
}

/// The base's acceleration spectral density, zero outside its band.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
enum SpectrumDto {
    /// One level between two frequencies.
    Flat {
        /// The band's lower end, in Hz, > 0.
        from_hz: f64,
        /// The band's upper end, in Hz, > `from_hz`.
        to_hz: f64,
        /// The level, in (m/s²)²/Hz, > 0.
        asd_m2_per_s4_per_hz: f64,
    },
    /// Two or more points, frequencies strictly increasing, straight between them on log-log axes.
    Table(Vec<SpectrumPointDto>),
}

/// A random base shake (ADR-0066): the supports move together along `direction`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
struct BaseShakeDto {
    /// `[x, y, z]`, any non-zero vector; it is normalised.
    direction: [f64; 3],
    /// Every mode's damping ratio, in (0, 1) (default 0.05, Q = 10, ADR-0066).
    #[serde(default = "default_damping_ratio")]
    damping_ratio: f64,
    /// The base's acceleration spectral density.
    spectrum: SpectrumDto,
}

/// The damping ratio a base shake takes when the request gives none: 0.05 (Q = 10), the usual
/// assumption when nothing is measured (ADR-0066). The library's `BaseShake::damping` has no default.
fn default_damping_ratio() -> f64 {
    0.05
}

impl BaseShakeDto {
    /// The core's shake, checked by `BaseShake::check`; a refusal is `invalid_request`.
    fn shake(&self) -> Result<BaseShake, ToolError> {
        let spectrum = match &self.spectrum {
            SpectrumDto::Flat {
                from_hz,
                to_hz,
                asd_m2_per_s4_per_hz,
            } => Spectrum::Flat {
                from: Frequency::new(*from_hz),
                to: Frequency::new(*to_hz),
                level: AccelerationPsd::new(*asd_m2_per_s4_per_hz),
            },
            SpectrumDto::Table(points) => Spectrum::Table(
                points
                    .iter()
                    .map(|p| {
                        (
                            Frequency::new(p.f_hz),
                            AccelerationPsd::new(p.asd_m2_per_s4_per_hz),
                        )
                    })
                    .collect(),
            ),
        };
        let shake = BaseShake {
            direction: self.direction.map(Ratio::new),
            damping: Ratio::new(self.damping_ratio),
            spectrum,
        };
        shake
            .check()
            .map_err(|e| err("invalid_request", e.to_string()))?;
        Ok(shake)
    }
}

/// `modal` request (row `modal`, ADR-0066).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct ModalRequest {
    /// 64-hex id of a Gmsh or in-house mesh run. Face and region names are that run's (the `mesh` result's `faces` and `regions`).
    mesh_run_id: String,
    /// Region name to elastic material, one entry per region.
    materials: BTreeMap<String, ElasticDto>,
    /// Region name to density in kg/m³, > 0, one entry per region.
    density_kg_per_m3: BTreeMap<String, f64>,
    /// Rollers, as `structural_static`'s.
    rollers: Vec<RollerDto>,
    /// Mounts, as `structural_static`'s, that only hold: each given component of `u_mm` is 0, `null` leaves it free (default none).
    #[serde(default)]
    mounts: Vec<MountDto>,
    /// How many of the lowest modes to compute, rigid-body modes included; at least 1 and at most 100 (`rumi_core::tolerance::MODAL_MAX_MODES`).
    modes: usize,
    /// A random base shake; adds each face node's and each face's RMS displacement relative to the base (default none).
    #[serde(default)]
    base_shake: Option<BaseShakeDto>,
}

/// The roller and mount DTOs as the core's supports.
fn supports(rollers: &[RollerDto], mounts: &[MountDto]) -> (Vec<(FacePlane, Axis)>, Vec<Mount>) {
    let rollers = rollers
        .iter()
        .map(|r| {
            (
                FacePlane {
                    axis: r.axis.into(),
                    at: Length::new(r.at_mm),
                },
                Axis::from(r.fix),
            )
        })
        .collect();
    let u_of = |u: [Option<f64>; 3]| u.map(|c| c.map(Length::new));
    let mounts = mounts
        .iter()
        .map(|m| match m {
            MountDto::Face(f) => Mount::Face {
                name: f.face.clone(),
                u: u_of(f.u_mm),
            },
            MountDto::Point(p) => {
                let [x, y, z] = p.at_mm.map(Length::new);
                let (at, u) = (Point3 { x, y, z }, u_of(p.u_mm));
                match p.within_mm {
                    None => Mount::Point { at, u },
                    Some(mm) => Mount::NearPoint {
                        at,
                        within: rumi_core::tolerance::DistTol::new(Length::new(mm)),
                        u,
                    },
                }
            }
        })
        .collect();
    (rollers, mounts)
}

/// `invalid_request` for a `within_mm` that no mesh could take: not above zero, or not finite.
fn check_mounts(mounts: &[MountDto]) -> Result<(), ToolError> {
    for (i, m) in mounts.iter().enumerate() {
        if let MountDto::Point(p) = m
            && let Some(mm) = p.within_mm.filter(|mm| !(mm.is_finite() && *mm > 0.0))
        {
            return Err(err(
                "invalid_request",
                format!("mounts[{i}].within_mm: {mm} must be finite and above 0"),
            ));
        }
    }
    Ok(())
}

/// The result of a run with supports: its id, and with a `within_mm` given `mounts`, the run's `mounts.json`.
fn supported(run_id: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let mut result = json!({ "run_id": run_id });
    let path = runs_root.join(run_id).join("mounts.json");
    let io = |e: String| err("io", format!("{}: {e}", path.display()));
    if path.is_file() {
        let bytes = std::fs::read(&path).map_err(|e| io(e.to_string()))?;
        result["mounts"] = serde_json::from_slice(&bytes).map_err(|e| io(e.to_string()))?;
    }
    Ok(ToolOutput {
        result,
        run_id: run_id.to_string(),
    })
}

/// `modal`.
pub(crate) fn modal(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: ModalRequest = parse(req)?;
    // Every value the request alone shows to be bad is `invalid_request`, before the mesh run is looked up.
    let bad = |detail: String| Err(err("invalid_request", detail));
    if req.modes == 0 {
        return bad("modes must be at least 1".into());
    }
    let max = rumi_core::tolerance::MODAL_MAX_MODES;
    if req.modes > max {
        return bad(format!("modes must be at most {max}, got {}", req.modes));
    }
    if let Some((region, rho)) =
        (req.density_kg_per_m3.iter()).find(|(_, rho)| rho.is_nan() || **rho <= 0.0)
    {
        return bad(format!(
            "density_kg_per_m3 of {region} must be > 0, got {rho}"
        ));
    }
    check_elastic(req.materials.iter().map(|(r, m)| (r, m.e_pa, m.nu)))?;
    check_mounts(&req.mounts)?;
    for (i, m) in req.mounts.iter().enumerate() {
        let u = match m {
            MountDto::Face(f) => f.u_mm,
            MountDto::Point(p) => p.u_mm,
        };
        if let Some(v) = u.iter().flatten().find(|v| **v != 0.0) {
            return bad(format!(
                "mounts[{i}]: a modal run only holds a component: give 0 or null, not {v}"
            ));
        }
    }
    let shake = req
        .base_shake
        .as_ref()
        .map(BaseShakeDto::shake)
        .transpose()?;

    let mesh_run = open_run("mesh_run_id", &req.mesh_run_id, runs_root)?;
    let mesh = match mesher_of(&mesh_run, "mesh_run_id")? {
        Mesher::Gmsh => rumi_mesh_gmsh::open_mesh(&mesh_run.dir)
            .map_err(|e| err(gmsh_error_kind(&e), e.to_string()))?,
        Mesher::Inhouse => {
            rumi_mesh_inhouse::open_mesh(&mesh_run.dir).map_err(|e| core_error(&e))?
        }
        Mesher::HexLenses => return Err(refuse_hex_lenses("modal", &mesh_run.id)),
    };
    let materials: BTreeMap<String, ElasticMaterial> = (req.materials.iter())
        .map(|(region, m)| {
            let material = ElasticMaterial {
                e: Stress::new(m.e_pa),
                nu: Ratio::new(m.nu),
                alpha: Cte::new(0.0),
            };
            (region.clone(), material)
        })
        .collect();
    let density: BTreeMap<String, Density> = (req.density_kg_per_m3.iter())
        .map(|(region, rho)| (region.clone(), Density::new(*rho)))
        .collect();
    let (rollers, mounts) = supports(&req.rollers, &req.mounts);
    let input = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &rollers,
        mounts: &mounts,
        modes: req.modes,
        base_shake: shake.as_ref(),
    };
    let run = rumi_structural::run_modal_on_mesh(&mesh, &mesh_run.id, &input, runs_root)
        .map_err(|e| core_error(&e))?;
    supported(run.as_str(), runs_root)
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    fn failed(what: &'static str, detail: impl Into<String>) -> rumi_core::Error {
        rumi_core::Error::Failed {
            what,
            detail: detail.into(),
        }
    }

    /// Given a mesh request with no `mesher`, one with `inhouse` and one naming an unknown mesher; when parsed;
    /// then the first is `gmsh`, the second `inhouse`, the third `invalid_request`.
    /// oracle: spec E8-01 `mesher` field, default `gmsh`
    #[test]
    fn mesher_defaults_to_gmsh_and_rejects_unknown() {
        let base = r#""step_path": "a.step", "size_mm": 5.0, "order": "linear""#;
        let r: MeshRequest = parse(&format!("{{{base}}}")).unwrap();
        assert_eq!(r.mesher, MesherDto::Gmsh);
        let r: MeshRequest = parse(&format!(r#"{{{base}, "mesher": "inhouse"}}"#)).unwrap();
        assert_eq!(r.mesher, MesherDto::Inhouse);
        let e = parse::<MeshRequest>(&format!(r#"{{{base}, "mesher": "tetgen"}}"#)).unwrap_err();
        assert_eq!(e.kind, "invalid_request");
    }

    /// Given `inspect`'s request schema; when `mesh_run_id`'s description is read; then it says that a run with
    /// `hex_solids`, or one that holds pyramids, is `not_implemented`.
    /// oracle: spec E8-01 `inspect`, which runs it refuses
    #[test]
    fn inspect_schema_names_the_refused_runs() {
        let schema = schema::<InspectRequest>();
        let text = schema["properties"]["mesh_run_id"]["description"]
            .as_str()
            .unwrap();
        assert!(
            text.contains(
                "a run with `hex_solids`, or one that holds pyramids, is `not_implemented`"
            ),
            "{text}"
        );
    }

    /// Given a `structural_static` request's roller on `z = -2` fixing `z`, a face mount holding x and a point
    /// mount holding y; when converted by `supports`, which `structural_static` and `modal` share; then the
    /// core's roller plane and axis and the two mounts, each component in mm as given and `null` free.
    /// oracle: spec E8-01 `structural_static` `rollers` and `mounts` (ADR-0019)
    #[test]
    fn supports_converts_rollers_and_mounts_as_given() {
        let req: StructuralRequest = parse(
            r#"{"thermal_run_id": "t", "t_ref_k": 293.0, "materials": {},
                "rollers": [{"axis": "z", "at_mm": -2.0, "fix": "z"}],
                "mounts": [{"face": "opt:0", "u_mm": [0.0, null, null]},
                           {"at_mm": [1.0, 2.0, 3.0], "u_mm": [null, 0.5, null]}]}"#,
        )
        .unwrap();
        let (rollers, mounts) = supports(&req.rollers, &req.mounts);
        assert_eq!(
            rollers,
            [(
                FacePlane {
                    axis: Axis::Z,
                    at: Length::new(-2.0)
                },
                Axis::Z
            )]
        );
        assert_eq!(
            mounts,
            [
                Mount::Face {
                    name: "opt:0".into(),
                    u: [Some(Length::new(0.0)), None, None]
                },
                Mount::Point {
                    at: Point3 {
                        x: Length::new(1.0),
                        y: Length::new(2.0),
                        z: Length::new(3.0)
                    },
                    u: [None, Some(Length::new(0.5)), None]
                }
            ]
        );
    }

    /// Given `mesher: inhouse` with `boolean_tolerance_mm` or `order: quadratic`; when the spec is built; then the
    /// first is `invalid_request` with the issue's message and the second builds, quadratic (a STEP of more than
    /// one solid is refused by the run, ADR-0068); `gmsh` takes both.
    /// oracle: property typed errors (roadmap `### AK`, finding 10); ADR-0068
    #[test]
    fn inhouse_spec_refuses_boolean_tolerance_and_takes_quadratic() {
        let base = r#""step_path": "a.step", "size_mm": 5.0"#;
        let r: MeshRequest = parse(&format!(
            r#"{{{base}, "order": "linear", "mesher": "inhouse", "boolean_tolerance_mm": 0.01}}"#
        ))
        .unwrap();
        let e = r.spec().unwrap_err();
        assert_eq!(e.kind, "invalid_request");
        assert_eq!(
            e.detail,
            "boolean_tolerance_mm: Gmsh's fragment tolerance; mesher inhouse takes none"
        );
        let r: MeshRequest = parse(&format!(
            r#"{{{base}, "mesher": "inhouse", "order": "quadratic"}}"#
        ))
        .unwrap();
        assert_eq!(r.spec().unwrap().order, ElementOrder::Quadratic);
        let r: MeshRequest = parse(&format!(
            r#"{{{base}, "boolean_tolerance_mm": 0.01, "order": "quadratic"}}"#
        ))
        .unwrap();
        r.spec().unwrap();
    }

    /// Given a `core_error` of kind `sidecar`; when mapped; then `invalid_request` naming the accepted face forms.
    /// oracle: property typed errors (roadmap `### AK`, finding 10)
    #[test]
    fn sidecar_refusal_is_invalid_request_naming_accepted_forms() {
        let e = core_error(&failed("sidecar", "a.faces.json: no map"));
        assert_eq!(e.kind, "invalid_request");
        assert!(e.detail.contains("a.faces.json"), "{}", e.detail);
        assert!(e.detail.contains("brep:<k>:<i>"), "{}", e.detail);
    }

    /// Given a `core_error` `Failed` of `what` `invalid mesh` and one of `what` `step`; when mapped; then
    /// `invalid_mesh` and `invalid_request`, not `internal`.
    /// oracle: spec E8-01 Error kinds (`invalid_mesh`, `invalid_request`)
    #[test]
    fn inhouse_invalid_mesh_and_bad_step_get_their_kinds() {
        assert_eq!(
            core_error(&failed("invalid mesh", "tet 3 inverted")).kind,
            "invalid_mesh"
        );
        let e = core_error(&failed("step", "bad.step: not Part 21 at byte 0"));
        assert_eq!(e.kind, "invalid_request");
        assert!(e.detail.contains("bad.step"), "{}", e.detail);
    }

    /// Given an in-house `thermal_steady` whose convection names `gmsh:1`; when called; then `invalid_request`
    /// naming it and the accepted forms, before any mesh is made.
    /// oracle: property typed errors (roadmap `### AK`, finding 10)
    #[test]
    fn inhouse_thermal_refuses_gmsh_face() {
        let req = r#"{"mesh": {"step_path": "a.step", "size_mm": 5.0, "order": "linear", "mesher": "inhouse"},
            "fixed": [], "convection": [{"face": "gmsh:1", "h_w_per_m2_k": 1.0, "ambient_k": 293.0}],
            "conductivity_w_per_m_k": {}}"#;
        let e = thermal_steady(req, Path::new("/nonexistent-runs")).unwrap_err();
        assert_eq!(e.kind, "invalid_request");
        assert!(e.detail.contains("gmsh:1"), "{}", e.detail);
        assert!(e.detail.contains("brep:<i>"), "{}", e.detail);
    }

    /// Given a `thermal_transient` with an output time of 1.5 dt, and one whose density names no region the
    /// conductivity names, over a STEP that does not exist; when called; then `invalid_request` naming the time
    /// and the nearest multiples, and `unknown_region`, each before the STEP is looked for or meshed.
    /// oracle: spec E5-06 items 3 and 4 (the checks need no mesh); spec E8-01 Error kinds
    #[test]
    fn a_bad_transient_request_is_refused_before_meshing() {
        let req = |times: &str, rho: &str| {
            format!(
                r#"{{"mesh": {{"step_path": "/nonexistent.step", "size_mm": 5.0, "order": "linear"}}, "fixed": [],
                "conductivity_w_per_m_k": {{"gmsh:1": 1.0}}, "density_kg_per_m3": {rho},
                "specific_heat_j_per_kg_k": {{"gmsh:1": 1.0}}, "t0_k": 300.0, "dt_s": 1.0,
                "output_times_s": {times}}}"#
            )
        };
        let e = thermal_transient(
            &req("[1.5]", r#"{"gmsh:1": 1.0}"#),
            Path::new("/nonexistent-runs"),
        )
        .unwrap_err();
        assert_eq!(e.kind, "invalid_request", "{}", e.detail);
        for needle in ["1.5", "1 s", "2 s"] {
            assert!(e.detail.contains(needle), "{needle} in {}", e.detail);
        }
        let e = thermal_transient(&req("[1.0]", "{}"), Path::new("/nonexistent-runs")).unwrap_err();
        assert_eq!(e.kind, "unknown_region", "{}", e.detail);
    }

    /// Given an in-house `thermal_steady` whose `fixed_faces`, `flux` or `power` names `gmsh:1`; when
    /// called; then `invalid_request` naming the field and the accepted forms, before any mesh is made.
    /// oracle: spec E8-01 as amended by row `loads-by-face`: a face is named as `convection`'s is
    #[test]
    fn inhouse_thermal_refuses_gmsh_face_in_a_load_by_face() {
        for (field, entry) in [
            ("fixed_faces", r#"{"face": "gmsh:1", "t_k": 300.0}"#),
            ("flux", r#"{"face": "gmsh:1", "q_w_per_m2": 1.0}"#),
            ("power", r#"{"face": "gmsh:1", "p_w": 1.0}"#),
        ] {
            let req = format!(
                r#"{{"mesh": {{"step_path": "a.step", "size_mm": 5.0, "order": "linear", "mesher": "inhouse"}},
                "fixed": [], "{field}": [{entry}], "conductivity_w_per_m_k": {{}}}}"#
            );
            let e = thermal_steady(&req, Path::new("/nonexistent-runs")).unwrap_err();
            assert_eq!(e.kind, "invalid_request", "{field}: {}", e.detail);
            assert!(e.detail.contains(field), "{}", e.detail);
            assert!(e.detail.contains("brep:<i>"), "{}", e.detail);
        }
    }

    /// Given the core's refusals of a load by face (`flux`, `power`, `heat source`, `pressure`,
    /// `gravity`); when `core_error` maps each; then `invalid_request`, an existing kind.
    /// oracle: spec E8-01 Error kinds as amended by row `loads-by-face` (no new kind)
    #[test]
    fn load_refusals_are_invalid_request() {
        for what in ["flux", "power", "heat source", "pressure", "gravity"] {
            let e = core_error(&failed(what, "boom"));
            assert_eq!(e.kind, "invalid_request", "{what}");
            assert!(e.detail.contains("boom"), "{}", e.detail);
        }
    }

    /// Given an in-house `thermal_steady` with `boolean_tolerance_mm`, or with `size_mm` -5; when called; then
    /// `invalid_request` from the mesh fields, before any mesh is made.
    /// oracle: spec E8-01 `invalid_request` first
    #[test]
    fn inhouse_thermal_checks_mesh_fields_first() {
        for mesh in [
            r#"{"step_path": "a.step", "size_mm": 5.0, "order": "linear", "mesher": "inhouse", "boolean_tolerance_mm": 0.01}"#,
            r#"{"step_path": "a.step", "size_mm": -5.0, "order": "linear", "mesher": "inhouse"}"#,
        ] {
            let req = format!(
                r#"{{"mesh": {mesh}, "fixed": [], "convection": [], "conductivity_w_per_m_k": {{}}}}"#
            );
            let e = thermal_steady(&req, Path::new("/nonexistent-runs")).unwrap_err();
            assert_eq!(e.kind, "invalid_request", "{mesh}: {}", e.detail);
        }
    }

    /// Given `Failed` `mesh-tet` and an unlisted tag; when `core_error` maps each; then the kind is `internal`
    /// and `detail` is the error's text.
    /// oracle: plan 2913 Non-goal "core_error keeps internal as its fallback for the gmsh, solve and structural
    /// paths" (spec E8-01's `internal` row)
    #[test]
    fn core_error_falls_back_to_internal() {
        for what in ["mesh-tet", "some-unlisted-tag"] {
            let e = core_error(&failed(what, "boom"));
            assert_eq!(e.kind, "internal", "{what}");
            assert_eq!(e.detail, failed(what, "boom").to_string(), "{what}");
        }
    }

    /// Given `drop_regions`' refusal of a tagged triangle no cell owns; when `hex_lenses_error` maps it; then
    /// `invalid_mesh`, not `invalid_request`: the mesh is bad, not the request's `hex_solids`.
    /// oracle: property an error names whose fault it is
    #[test]
    fn hex_lenses_error_does_not_blame_the_request_for_an_unowned_face() {
        let mesh = rumi_mesh::VolumeMesh {
            boundary: std::collections::BTreeMap::from([("stray".to_string(), vec![[0, 1, 2]])]),
            ..rumi_mesh::VolumeMesh::default()
        };
        let e = rumi_mesh::merge::drop_regions(&mesh, &[]).expect_err("no cell owns it");
        let e = hex_lenses_error(&e);
        assert_eq!(e.kind, "invalid_mesh", "{}", e.detail);
        assert!(!e.detail.contains("hex_solids"), "{}", e.detail);
        assert!(e.detail.contains("stray"), "{}", e.detail);
    }

    /// Given a structural run that could not open its Gmsh mesh run, and one whose stress or reactions failed after
    /// the solve; when `core_error` maps them; then the first takes the kind `mesh` gives the same text, and the
    /// others are `solve_failed`, never `internal`.
    /// oracle: spec E8-01 Error kinds (the `invalid_mesh`, `io` and `solve_failed` rows as amended by ADR-0099)
    #[test]
    fn a_structural_failure_after_the_mesh_has_a_kind() {
        for (what, detail, kind) in [
            (
                "mesh run",
                "invalid mesh: 1 of 9 quadratic tets is folded",
                "invalid_mesh",
            ),
            ("mesh run", "gmsh run directory: no mesh.msh", "io"),
            (
                "element stress",
                "system is singular (tet 3 ...)",
                "solve_failed",
            ),
            (
                "nodal stress",
                "region r: node 7 has a non-finite stress",
                "solve_failed",
            ),
            (
                "reactions",
                "Mount 0 carries a non-finite force",
                "solve_failed",
            ),
        ] {
            assert_eq!(
                core_error(&failed(what, detail)).kind,
                kind,
                "{what}: {detail}"
            );
        }
    }

    /// Given `Failed` `mesh-tet` and an unlisted tag; when `inhouse_mesh_error` maps them; then `invalid_mesh`
    /// with the error's text as `detail`, and `io` stays `io`.
    /// oracle: spec E8-01 Error kinds (the `invalid_mesh` row as amended)
    #[test]
    fn inhouse_mesh_error_falls_back_to_invalid_mesh() {
        for what in ["mesh-tet", "some-unlisted-tag"] {
            let e = inhouse_mesh_error(&failed(what, "boom"));
            assert_eq!(e.kind, "invalid_mesh", "{what}");
            assert_eq!(e.detail, failed(what, "boom").to_string(), "{what}");
        }
        assert_eq!(inhouse_mesh_error(&failed("io", "boom")).kind, "io");
    }

    /// Given a part refused for its parameters (`Failed` `parts`) and a part the kernel refused to build from
    /// valid parameters (`Failed` `part build`); when `parts_mesh_error` maps them; then the first is the
    /// request's fault, `invalid_request`, and the second is the mesher's, `invalid_mesh`, each with the error's
    /// text as `detail`; other in-house failures map as `inhouse_mesh_error` maps them.
    /// oracle: spec E8-01 Error kinds (`invalid_request`: the request; `invalid_mesh`: the in-house mesher fails)
    #[test]
    fn a_kernel_refusal_of_a_part_is_invalid_mesh() {
        let e = parts_mesh_error(&failed("parts", "part \"p\": radius"));
        assert_eq!(e.kind, "invalid_request");
        let e = parts_mesh_error(&failed("part build", "part \"p\": a loop is open"));
        assert_eq!(e.kind, "invalid_mesh");
        assert_eq!(
            e.detail,
            failed("part build", "part \"p\": a loop is open").to_string()
        );
        assert_eq!(parts_mesh_error(&failed("io", "boom")).kind, "io");
    }

    /// Given `Error::Failed` with `what` `mesh-tet`, each `mesh-surf` tag (`edge`, `face`, `gap`, `params`,
    /// `surface check`, `tag`), `mesh-inhouse overlay`, `inhouse`, `boundary` and `mesh-surf not-yet-written`; when
    /// the in-house mapping maps each; then the kind is `invalid_mesh`, never `internal`, and `detail` is the
    /// error's text. Given `Failed` `io`, `run`, `sidecar`, `step`, `invalid mesh` and `NotImplemented { what:
    /// "rumi_mesh_surf::mesh: slit loop or trim" }`; then `io`, `io`, `invalid_request`, `invalid_request`,
    /// `invalid_mesh`, `not_implemented`, as today.
    /// oracle: spec E8-01 Error kinds (the `invalid_mesh` row as amended), roadmap row AN
    #[test]
    fn inhouse_mesher_failures_are_invalid_mesh() {
        for what in [
            "mesh-tet",
            "mesh-surf edge",
            "mesh-surf face",
            "mesh-surf gap",
            "mesh-surf params",
            "mesh-surf surface check",
            "mesh-surf tag",
            "mesh-inhouse overlay",
            "inhouse",
            "boundary",
            "mesh-surf not-yet-written",
        ] {
            let e = inhouse_mesh_error(&failed(what, "boom"));
            assert_eq!(e.kind, "invalid_mesh", "{what}");
            assert_eq!(e.detail, failed(what, "boom").to_string(), "{what}");
        }
        for (what, kind) in [
            ("io", "io"),
            ("run", "io"),
            ("sidecar", "invalid_request"),
            ("step", "invalid_request"),
            ("invalid mesh", "invalid_mesh"),
        ] {
            assert_eq!(
                inhouse_mesh_error(&failed(what, "boom")).kind,
                kind,
                "{what}"
            );
        }
        let ni = rumi_core::Error::NotImplemented {
            what: "rumi_mesh_surf::mesh: slit loop or trim",
        };
        assert_eq!(inhouse_mesh_error(&ni).kind, "not_implemented");
    }

    /// Given an in-house `thermal_steady` and an in-house `mesh` of the same STEP path, which does not exist; when
    /// both are called; then both fail with the same error kind, and it is not `not_implemented`.
    /// oracle: spec E8-01 each core error maps to exactly one kind, whichever tool meets it
    #[test]
    fn inhouse_thermal_of_a_missing_step_fails_like_inhouse_mesh() {
        let mesh = r#"{"step_path": "/nonexistent/a.step", "size_mm": 5.0, "order": "linear", "mesher": "inhouse"}"#;
        let root = Path::new("/nonexistent-runs");
        let meshed = super::mesh(mesh, root).unwrap_err();
        let req = format!(
            r#"{{"mesh": {mesh}, "fixed": [], "convection": [], "conductivity_w_per_m_k": {{}}}}"#
        );
        let thermal = thermal_steady(&req, root).unwrap_err();
        assert_ne!(thermal.kind, "not_implemented", "{}", thermal.detail);
        assert_eq!(thermal.kind, meshed.kind, "{}", thermal.detail);
    }

    /// Given an in-house `thermal_steady` of an existing file that is not a STEP (the crate's README); when called;
    /// then `invalid_request`, from the in-house arm and not from Gmsh.
    /// oracle: spec E8-01 each core error maps to exactly one kind, whichever tool meets it
    #[test]
    fn inhouse_thermal_of_a_non_step_is_invalid_request() {
        let readme = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
        let req = format!(
            r#"{{"mesh": {{"step_path": "{readme}", "size_mm": 5.0, "order": "linear", "mesher": "inhouse"}},
            "fixed": [], "convection": [], "conductivity_w_per_m_k": {{}}}}"#
        );
        let e = thermal_steady(&req, Path::new("/nonexistent-runs")).unwrap_err();
        assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    }

    /// Given an in-house `thermal_steady` with `order: quadratic` and convection face `gmsh:1`, and one with
    /// face `brep:0` and `h_w_per_m2_k` -1; when called; then both are `invalid_request`, not `not_implemented`.
    /// oracle: spec E8-01 `invalid_request` first
    #[test]
    fn inhouse_thermal_checks_convection_before_not_implemented() {
        for (extra, face, h) in [
            (r#", "order": "quadratic""#, "gmsh:1", "1.0"),
            ("", "brep:0", "-1.0"),
        ] {
            let req = format!(
                r#"{{"mesh": {{"step_path": "a.step", "size_mm": 5.0, "order": "linear", "mesher": "inhouse"{extra}}},
                "fixed": [], "convection": [{{"face": "{face}", "h_w_per_m2_k": {h}, "ambient_k": 293.0}}],
                "conductivity_w_per_m_k": {{}}}}"#
            );
            let e = thermal_steady(&req, Path::new("/nonexistent-runs")).unwrap_err();
            assert_eq!(e.kind, "invalid_request", "{face} {h}: {}", e.detail);
        }
    }

    fn gmsh_failed(stderr: &str) -> rumi_mesh_gmsh::Error {
        rumi_mesh_gmsh::Error::GmshFailed {
            status: std::process::ExitStatus::from_raw(1 << 8),
            stderr: stderr.to_string(),
        }
    }

    fn static_req(thermal_run_id: &str, extra: &str) -> String {
        format!(
            r#"{{"thermal_run_id": "{thermal_run_id}", "t_ref_k": 293.0, "materials": {{}}, "rollers": []{extra}}}"#
        )
    }

    fn time_root(name: &str) -> std::path::PathBuf {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")).join(name);
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// Given a `rumi-thermal-transient` run that stored 5 and 20; when `structural_static` runs without `time_s`;
    /// then it is `invalid_request` with the spec's text.
    /// oracle: spec E5-06 item 6, E8-01 `structural_static`
    #[test]
    fn a_transient_thermal_run_needs_time_s() {
        let root = time_root("a_transient_thermal_run_needs_time_s");
        let run = Run::create(&root, "rumi-thermal-transient", "0", &[], &[]).unwrap();
        std::fs::write(run.dir.join("times.json"), r#"{"keys": ["5", "20"]}"#).unwrap();
        let e = structural_static(&static_req(run.id.as_str(), ""), &root).unwrap_err();
        assert_eq!(e.kind, "invalid_request", "{}", e.detail);
        assert_eq!(
            e.detail,
            format!(
                "time: thermal run {} is transient: time_s is required; stored: 5, 20",
                run.id.as_str()
            )
        );
    }

    /// Given a steady `rumi-thermal` run; when `structural_static` runs with `time_s`; then it is `invalid_request`.
    /// oracle: spec E5-06 item 6 (a steady run with a time is refused)
    #[test]
    fn time_s_on_a_steady_run_is_invalid() {
        let root = time_root("time_s_on_a_steady_run_is_invalid");
        let run = Run::create(&root, "rumi-thermal", "0", &[], &[]).unwrap();
        let e =
            structural_static(&static_req(run.id.as_str(), r#", "time_s": 5"#), &root).unwrap_err();
        assert_eq!(e.kind, "invalid_request", "{}", e.detail);
        assert!(e.detail.starts_with("time:"), "{}", e.detail);
    }

    /// Given a transient run whose mesh run's file changed since it was read; when `structural_static` runs
    /// without `time_s`; then the time error comes, not `stale_run`.
    /// oracle: spec E8-01's ordering paragraph (the time check after the run lookup, before `stale_run`)
    #[test]
    fn a_time_error_comes_before_stale_run() {
        let root = time_root("a_time_error_comes_before_stale_run");
        let mesh = Run::start(&root, "gmsh", "0", &[], &[]).unwrap();
        std::fs::write(mesh.dir.join("mesh.bin"), b"a").unwrap();
        let mesh = mesh.finish().unwrap();
        let run = Run::start(
            &root,
            "rumi-thermal-transient",
            "0",
            &[],
            std::slice::from_ref(&mesh.id),
        )
        .unwrap();
        std::fs::write(run.dir.join("times.json"), r#"{"keys": ["5"]}"#).unwrap();
        let run = run.finish().unwrap();
        std::fs::write(mesh.dir.join("mesh.bin"), b"b").unwrap();
        let e = structural_static(&static_req(run.id.as_str(), ""), &root).unwrap_err();
        assert_eq!(e.kind, "invalid_request", "{}", e.detail);
        let e =
            structural_static(&static_req(run.id.as_str(), r#", "time_s": 5"#), &root).unwrap_err();
        assert_eq!(e.kind, "stale_run", "{}", e.detail);
    }

    /// Given a mesh run's id as `thermal_run_id`; when `structural_static` runs; then it is `run_not_found`.
    /// oracle: spec E8-01 Error kinds: a run of another tool is `run_not_found`
    #[test]
    fn a_mesh_run_as_thermal_run_id_is_run_not_found() {
        let root = time_root("a_mesh_run_as_thermal_run_id_is_run_not_found");
        let run = Run::create(&root, "gmsh", "0", &[], &[]).unwrap();
        let e = structural_static(&static_req(run.id.as_str(), ""), &root).unwrap_err();
        assert_eq!(e.kind, "run_not_found", "{}", e.detail);
    }

    /// Given a run whose manifest tool is `rumi-thermal`; when `read_mesh_run` reads it; then it is `run_not_found`,
    /// its detail starts with `mesh_run_id` and names both `gmsh` and `inhouse`.
    /// oracle: spec E8-01 Error kinds: a run of another tool is `run_not_found`
    #[test]
    fn read_mesh_run_refuses_another_tool() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("read_mesh_run_refuses_another_tool");
        let _ = std::fs::remove_dir_all(&root);
        let run = Run::create(&root, "rumi-thermal", "0", &[], &[]).unwrap();
        let e = read_mesh_run(&run).unwrap_err();
        assert_eq!(e.kind, "run_not_found", "{}", e.detail);
        assert!(e.detail.starts_with("mesh_run_id"), "{}", e.detail);
        assert!(
            e.detail.contains("gmsh") && e.detail.contains("inhouse"),
            "{}",
            e.detail
        );
    }

    /// Given a thermal run, not a mesh run; when `mesher_of` reads it under a field; then it is `run_not_found`,
    /// the detail starts with the field and names `gmsh` and `inhouse`.
    /// oracle: property the field prefix is the caller's, so each tool's errors name their own request field
    #[test]
    fn mesher_of_refuses_another_tool() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("mesher_of_refuses_another_tool");
        let _ = std::fs::remove_dir_all(&root);
        let run = Run::create(&root, "rumi-thermal", "0", &[], &[]).unwrap();
        let e = mesher_of(&run, "thermal_run_id: mesh run").unwrap_err();
        assert_eq!(e.kind, "run_not_found", "{}", e.detail);
        assert!(
            e.detail.starts_with("thermal_run_id: mesh run"),
            "{}",
            e.detail
        );
        assert!(
            e.detail.contains("gmsh") && e.detail.contains("inhouse"),
            "{}",
            e.detail
        );
    }

    /// Given a `hex-lenses` run holding one tet; when `read_mesh_run` reads it; then it is that mesh.
    /// oracle: property a mesh run's files read back as they state
    #[test]
    fn read_mesh_run_reads_a_hex_lenses_run() {
        let root = time_root("read_mesh_run_reads_a_hex_lenses_run");
        let run = Run::start(&root, "hex-lenses", "0", &[], &[]).unwrap();
        let vtk = "# vtk DataFile Version 3.0\nt\nASCII\nDATASET UNSTRUCTURED_GRID\nPOINTS 4 double\n\
                   0 0 0\n1 0 0\n0 1 0\n0 0 1\nCELLS 1 5\n4 0 1 2 3\nCELL_TYPES 1\n10\n";
        let tags = json!({"regions": ["a"], "boundary": {}, "boundary_quads": {}, "tet_mids": [],
                          "boundary_mids": {}});
        std::fs::write(run.dir.join("mesh.vtk"), vtk).unwrap();
        std::fs::write(run.dir.join("tags.json"), tags.to_string()).unwrap();
        std::fs::write(run.dir.join("ties.json"), "[]").unwrap();
        let mesh = read_mesh_run(&run.finish().unwrap()).unwrap();
        assert_eq!(mesh.tets, [[0, 1, 2, 3]]);
        assert_eq!(mesh.regions, ["a"]);
    }

    /// Given a `hex-lenses` run; when `inspect` and `modal` run on it; then each is `not_implemented`, naming
    /// itself and the `hex-lenses` run.
    /// oracle: plan #3390 M1 (#3400): the tools not built for the mixed mesh refuse it by name
    #[test]
    fn other_tools_refuse_a_hex_lenses_run_by_name() {
        let root = time_root("other_tools_refuse_a_hex_lenses_run_by_name");
        let mesh = Run::start(&root, "hex-lenses", "0", &[], &[]).unwrap();
        let mesh = mesh.finish().unwrap();
        let id = mesh.id.as_str();
        let modal_req = json!({"mesh_run_id": id, "materials": {}, "density_kg_per_m3": {},
                               "rollers": [], "mounts": [], "modes": 1});
        let refusals = [
            (
                "inspect",
                inspect(&json!({"mesh_run_id": id}).to_string(), &root),
            ),
            ("modal", modal(&modal_req.to_string(), &root)),
        ];
        for (tool, result) in refusals {
            let e = result.expect_err(tool);
            assert_eq!(e.kind, "not_implemented", "{tool}: {}", e.detail);
            for name in [tool, "hex-lenses", id] {
                assert!(e.detail.contains(name), "{tool}: {}", e.detail);
            }
        }
    }

    /// Given the in-house mesh run of the hex prism whose mesh then holds one tet twice; when `inspect` runs on it;
    /// then it is `invalid_mesh`, as for a Gmsh run (#646).
    /// oracle: property a face shared by three tets is not conforming, so `rumi-validate` refuses the copy
    #[test]
    fn inspect_of_an_invalid_inhouse_run_is_invalid_mesh() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("inspect_of_an_invalid_inhouse_run_is_invalid_mesh");
        let _ = std::fs::remove_dir_all(&root);
        let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
        let req =
            json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": "inhouse"});
        let meshed = mesh(&req.to_string(), &root).unwrap();
        let dir = root.join(&meshed.run_id);
        let mut m = rumi_mesh_inhouse::read_run(&dir).unwrap();
        m.tets.push(m.tets[m.tets.len() - 1]);
        let last = m.regions[m.regions.len() - 1].clone();
        m.regions.push(last);
        std::fs::write(dir.join("mesh.vtk"), rumi_mesh::write_vtk(&m, None, None)).unwrap();
        let tags = json!({"regions": m.regions, "boundary": m.boundary});
        std::fs::write(dir.join("tags.json"), tags.to_string()).unwrap();
        // The run's own manifest must match its edited files, so only the mesh is invalid, not the upstream.
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        for name in ["mesh.vtk", "tags.json"] {
            assert!(
                manifest["outputs"].get(name).is_some(),
                "{name} is not listed in the manifest"
            );
            let out = std::process::Command::new("shasum")
                .args(["-a", "256"])
                .arg(dir.join(name))
                .output()
                .unwrap();
            let text = String::from_utf8(out.stdout).unwrap();
            manifest["outputs"][name] = json!(text.split_whitespace().next().unwrap());
        }
        std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
        let e = inspect(&json!({"mesh_run_id": meshed.run_id}).to_string(), &root).unwrap_err();
        assert_eq!(e.kind, "invalid_mesh", "{}", e.detail);
    }

    /// Given a `rumi_mesh_gmsh::Error::Mesh`; when `thermal_steady` sees its flattened Display text; then
    /// `gmsh_kind` gives the kind `gmsh_error_kind` gives the error (`io`), so both tools agree.
    /// oracle: spec E8-01:91 each core error maps to exactly one kind
    #[test]
    fn flattened_gmsh_output_error_is_io() {
        let e = rumi_mesh_gmsh::Error::Mesh(rumi_mesh::Error::Parse {
            what: "x".to_string(),
        });
        assert_eq!(gmsh_error_kind(&e), "io");
        assert_eq!(gmsh_kind(&e.to_string()), gmsh_error_kind(&e));
    }

    /// Given a `Summary` error, direct and flattened to its Display text; when `gmsh_error_kind` and `gmsh_kind`
    /// map it; then both give `io` (the plan names `tests/tools.rs`, but both functions are private).
    /// oracle: spec E8-01:91 each core error maps to exactly one kind
    #[test]
    fn summary_error_is_io() {
        let json_err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let e = rumi_mesh_gmsh::Error::Summary(json_err);
        assert_eq!(gmsh_error_kind(&e), "io");
        assert_eq!(gmsh_kind(&e.to_string()), "io");
    }

    /// Given a `Names` error flattened to its Display text; when `gmsh_kind` and `gmsh_error_kind` map it;
    /// then both give `io`, though `FaceMap` and `RegionName` stay `gmsh_failed`.
    /// oracle: spec E8-01:91 each core error maps to exactly one kind
    #[test]
    fn flattened_names_error_is_io() {
        let json_err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let e = rumi_mesh_gmsh::Error::Names(json_err);
        assert_eq!(gmsh_error_kind(&e), "io");
        assert_eq!(gmsh_kind(&e.to_string()), "io");
    }

    /// Given `FaceMap` and `RegionName` errors flattened to their Display text; when `gmsh_kind` and
    /// `gmsh_error_kind` map them; then both give `gmsh_failed`, not the `io` of a `Names` error.
    /// oracle: spec E8-01:91 each core error maps to exactly one kind
    #[test]
    fn flattened_face_map_and_region_name_errors_are_gmsh_failed() {
        let detail = "bad entry".to_string();
        let face_map = rumi_mesh_gmsh::Error::FaceMap {
            detail: detail.clone(),
        };
        let region = rumi_mesh_gmsh::Error::RegionName { detail };
        for e in [face_map, region] {
            assert_eq!(gmsh_error_kind(&e), "gmsh_failed", "{e}");
            assert_eq!(gmsh_kind(&e.to_string()), "gmsh_failed", "{e}");
        }
    }

    /// Given a mount face named `x no face tag` and a `GmshFailed` whose stderr says `invalid mesh`, `is not
    /// usable` or `run directory`; when the error maps to a kind (core path and mesh path); then each keeps
    /// its own kind, and a real unknown face or invalid mesh still gets its kind.
    /// oracle: spec E8-01 Error kinds: a kind comes from the error's type, not text a caller controls
    #[test]
    fn kind_ignores_text_in_face_names_and_stderr() {
        let conflict = "node 5 X: mount 0 (face \"x no face tag\") gives 1 mm, a roller gives 2 mm";
        assert_eq!(core_error(&failed("mount", conflict)).kind, "bad_mount");
        let unknown = "mount 2: no face tag \"x\"; known: a, b";
        assert_eq!(core_error(&failed("mount", unknown)).kind, "unknown_face");

        for text in ["invalid mesh", "gmsh run directory", "is not usable"] {
            let e = gmsh_failed(text);
            let flat = failed("gmsh", e.to_string());
            assert_eq!(core_error(&flat).kind, "gmsh_failed", "{text}");
            assert_eq!(gmsh_error_kind(&e), "gmsh_failed", "{text}");
        }

        let unusable = rumi_mesh_gmsh::Error::GmshUnavailable {
            detail: "invalid mesh".to_string(),
        };
        let io = rumi_mesh_gmsh::Error::Io(std::io::Error::other("is not usable"));
        for (e, kind) in [(unusable, "gmsh_unavailable"), (io, "io")] {
            assert_eq!(core_error(&failed("gmsh", e.to_string())).kind, kind);
            assert_eq!(gmsh_error_kind(&e), kind);
        }
    }

    /// The `mesh` object on `triplet.step` at 2 mm with its three lenses as hex lenses:
    /// `fixtures/step/triplet.py`'s `LENSES`.
    fn hex_lens_mesh() -> Value {
        let lenses: [(f64, f64, f64, f64, f64, f64); 3] = [
            (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
            (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
            (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
        ];
        let parts: Vec<Value> = (lenses.iter().enumerate())
            .map(|(k, &(rim, zb, zt, rb, ab, rt))| {
                json!({
                    "kind": "capped_disc", "name": format!("lens{}", k + 1),
                    "frame": {"origin_mm": [0.0, 0.0, zb]},
                    "radius_mm": rim, "thickness_mm": zt - zb,
                    "front": {"curvature_radius_mm": rb, "cap_radius_mm": ab},
                    "back": {"curvature_radius_mm": -rt},
                    "front_tag": format!("opt:{}", 2 * k), "back_tag": format!("opt:{}", 2 * k + 1),
                })
            })
            .collect();
        let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step");
        json!({"step_path": step, "size_mm": 2.0, "order": "quadratic", "hex_solids": parts})
    }

    /// Given the triplet with its lenses as `hex_solids`; when `mesh` runs twice; then the result counts hexes and
    /// wedges, names the four regions, lists the quad faces `opt:0` to `opt:5` and the three ties, the run is a
    /// `hex-lenses` run, and the second call hits it.
    /// oracle: property `tie_rows`' placement (ADR-0079); spec E2-04 (a run id is the hash of its inputs)
    #[test]
    fn mesh_with_hex_lenses_lists_quad_faces_and_ties() {
        let root = time_root("mesh_with_hex_lenses_lists_quad_faces_and_ties");
        let req = hex_lens_mesh().to_string();
        let first = mesh(&req, &root).unwrap();
        let result = &first.result;
        assert_eq!(result["hit"], json!(false));
        assert_eq!(
            result["regions"],
            json!(["barrel", "lens1", "lens2", "lens3"])
        );
        for cells in ["tets", "hexes", "wedges"] {
            assert!(result[cells].as_u64().is_some_and(|n| n > 0), "{cells}");
        }
        let faces = result["faces"].as_array().unwrap();
        for k in 0..6 {
            assert!(faces.contains(&json!(format!("opt:{k}"))), "opt:{k}");
        }
        let ties: Vec<Value> = (1..=3)
            .map(
                |k| json!({"slave": format!("barrel:lens{k}"), "master": format!("lens{k}:seat0")}),
            )
            .collect();
        assert_eq!(result["ties"], Value::from(ties));
        let run = open_run("mesh_run_id", &first.run_id, &root).unwrap();
        assert_eq!(run.manifest.tool, "hex-lenses");

        let second = mesh(&req, &root).unwrap();
        assert_eq!(second.run_id, first.run_id);
        assert_eq!(second.result["hit"], json!(true));
        assert_eq!(second.result["ties"], result["ties"]);
    }

    /// Given the triplet with its lenses as `hex_solids` and `warn_angle_deg: 70`, then the same request without them;
    /// when `mesh` runs each; then the mixed mesh's low-angle warning counts tets and names no `inspect`, which
    /// refuses a `hex-lenses` run, and the all-tet mesh's counts elements and names it.
    /// oracle: property `low_angles` reads tets only; `inspect` refuses a `hex-lenses` run
    #[test]
    fn a_low_angle_warning_on_hex_lenses_counts_tets_and_names_no_inspect() {
        let root = time_root("a_low_angle_warning_on_hex_lenses_counts_tets_and_names_no_inspect");
        let mut req = hex_lens_mesh();
        req["warn_angle_deg"] = json!(70);
        let low_angle = |req: &Value| {
            let result = mesh(&req.to_string(), &root).unwrap().result;
            (result["warnings"].as_array().unwrap().iter())
                .filter_map(Value::as_str)
                .find(|w| w.starts_with("the worst angle of the mesh"))
                .unwrap()
                .to_string()
        };
        let mixed = low_angle(&req);
        assert!(mixed.contains("tets are under it"), "{mixed}");
        assert!(!mixed.contains("inspect"), "{mixed}");

        req.as_object_mut().unwrap().remove("hex_solids");
        let tets = low_angle(&req);
        assert!(tets.contains("elements are under it"), "{tets}");
        assert!(
            tets.ends_with("not near them: inspect writes every element's angle."),
            "{tets}"
        );
    }

    /// Given the triplet at 3.9 mm, where Gmsh folds elements, with its lenses as `hex_solids`; when `mesh` runs twice and
    /// `thermal_steady` once; then each result has the repair's text as the all-tet mesh's result has it, followed by
    /// what it is of.
    /// oracle: property a mixed mesh is made from the repaired Gmsh mesh, whose run keeps the text (ADR-0100)
    #[test]
    fn a_repaired_mesh_under_hex_lenses_is_warned_of() {
        let root = time_root("a_repaired_mesh_under_hex_lenses_is_warned_of");
        let mut mixed = hex_lens_mesh();
        mixed["size_mm"] = json!(3.9);
        let mut tets = mixed.clone();
        tets.as_object_mut().unwrap().remove("hex_solids");
        let repairs = |result: &Value| -> Vec<String> {
            (result["warnings"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .filter(|w| w.contains("came out of Gmsh folded"))
                .map(String::from)
                .collect()
        };
        let all_tet = repairs(&mesh(&tets.to_string(), &root).unwrap().result);
        assert_eq!(all_tet.len(), 1, "{all_tet:?}");

        let thermal = json!({"mesh": mixed, "fixed": [{"axis": "z", "at_mm": -1.914, "t_k": 293.15}],
            "conductivity_w_per_m_k": {"barrel": 167.0, "lens1": 1.1, "lens2": 1.1, "lens3": 1.1}});
        for result in [
            mesh(&mixed.to_string(), &root).unwrap().result,
            mesh(&mixed.to_string(), &root).unwrap().result,
            thermal_steady(&thermal.to_string(), &root).unwrap().result,
        ] {
            let told = repairs(&result);
            assert_eq!(told.len(), 1, "{result}");
            let rest = told[0].strip_prefix(&all_tet[0]).expect("the same text");
            assert!(
                rest.contains("before hex_solids replaced its lenses"),
                "{rest}"
            );
        }
    }

    /// Given the triplet at 3.9 mm, where the Gmsh mesh is repaired; when `mesh` runs with its lenses as `hex_solids`
    /// and without; then the mixed mesh's repair text is followed by what takes back the advice of the in-house mesher,
    /// and the all-tet mesh's is not; and the mixed mesh's low-angle text advises only a smaller size.
    /// oracle: property `mesh` with `hex_solids` refuses `mesher: inhouse`; `inspect` refuses a `hex-lenses` run
    #[test]
    fn no_text_of_a_hex_lens_mesh_leaves_the_in_house_mesher_advised() {
        let root = time_root("no_text_of_a_hex_lens_mesh_leaves_the_in_house_mesher_advised");
        let mut mixed = hex_lens_mesh();
        mixed["size_mm"] = json!(3.9);
        mixed["warn_angle_deg"] = json!(70);
        let mut tets = mixed.clone();
        tets.as_object_mut().unwrap().remove("hex_solids");
        let warnings = |req: &Value| -> Vec<String> {
            let result = mesh(&req.to_string(), &root).unwrap().result;
            (result["warnings"].as_array().unwrap().iter())
                .map(|w| w.as_str().unwrap().to_string())
                .collect()
        };
        let take_back =
            "With hex_solids only a smaller size_mm helps: mesher: inhouse takes no hex_solids";
        let told = warnings(&mixed);
        assert_eq!(told.len(), 2, "{told:?}");
        assert!(told[0].contains("in-house mesher"), "{told:?}");
        assert!(told[0].ends_with(take_back), "{told:?}");
        assert!(
            told[1].ends_with(
                "Mesh again with a smaller size_mm, or check that the results you need are not near them."
            ),
            "{told:?}"
        );
        let told = warnings(&tets);
        assert!(!told.iter().any(|w| w.contains(take_back)), "{told:?}");
    }

    /// Given a flat tet, a corner tet with legs 1, 1 and 0.1 mm, and a wedge whose section has a smaller angle
    /// (atan 0.05); when the low-angle text is made with the wedge and without it; then with it the text gives the tet's
    /// angle as the worst of the mesh's tets and places the worst tet, and without it it speaks of the mesh and its
    /// elements.
    /// oracle: closed-form the corner tet's smallest dihedral angle is atan(0.1 sqrt 2), at its edge of length sqrt 2
    #[test]
    fn the_low_angle_text_names_the_tets_when_a_mesh_has_wedges() {
        let node = |x, y, z| rumi_core::Point3 {
            x: rumi_core::Length::new(x),
            y: rumi_core::Length::new(y),
            z: rumi_core::Length::new(z),
        };
        let mut mesh = rumi_mesh::VolumeMesh {
            nodes: vec![
                node(0.0, 0.0, 0.0),
                node(1.0, 0.0, 0.0),
                node(0.0, 1.0, 0.0),
                node(0.0, 0.0, 0.1),
                node(2.0, 0.0, 0.0),
                node(3.0, 0.0, 0.0),
                node(3.0, 0.05, 0.0),
                node(2.0, 0.0, 1.0),
                node(3.0, 0.0, 1.0),
                node(3.0, 0.05, 1.0),
            ],
            tets: vec![[0, 1, 2, 3]],
            hexes: Vec::new(),
            wedges: vec![[4, 5, 6, 7, 8, 9]],
            pyramids: Vec::new(),
            regions: vec!["barrel".to_string(), "lens".to_string()],
            boundary: Default::default(),
            boundary_quads: Default::default(),
            tet_mids: Vec::new(),
            boundary_mids: Default::default(),
        };
        let degrees = (0.1 * std::f64::consts::SQRT_2).atan().to_degrees();
        let angle = format!("{:.2}", (degrees * 100.0).floor() / 100.0);

        let mixed = low_angle_text(&mesh, WarnAngle::Default).unwrap();
        let start = format!("the worst angle of the mesh's tets is {angle} degrees,");
        assert!(mixed.starts_with(&start), "{mixed}");
        assert!(mixed.contains("The worst tet is"), "{mixed}");
        assert!(
            mixed.contains("The worst tet is in \"barrel\" at (0.250, 0.250, 0.025) mm."),
            "{mixed}"
        );

        mesh.wedges.clear();
        mesh.regions.pop();
        let tets = low_angle_text(&mesh, WarnAngle::Default).unwrap();
        let start = format!("the worst angle of the mesh is {angle} degrees,");
        assert!(tets.starts_with(&start), "{tets}");
        assert!(tets.contains("The worst element is"), "{tets}");
    }

    /// Given `hex_solids` under `mesher: inhouse`, with `order: linear`, empty, holding a part that is no
    /// `capped_disc`, or naming a solid the STEP does not have; when `mesh` runs; then each is `invalid_request`
    /// naming the field.
    /// oracle: spec E8-01 `hex_solids` (plan #3390)
    #[test]
    fn hex_lenses_refuses_inhouse_linear_and_unknown_solids() {
        let root = time_root("hex_lenses_refuses_inhouse_linear_and_unknown_solids");
        let refused = |change: &dyn Fn(&mut Value), needle: &str| {
            let mut req = hex_lens_mesh();
            change(&mut req);
            let e = mesh(&req.to_string(), &root).unwrap_err();
            assert_eq!(e.kind, "invalid_request", "{needle}: {}", e.detail);
            assert!(e.detail.starts_with("hex_solids"), "{}", e.detail);
            assert!(e.detail.contains(needle), "{needle} in {}", e.detail);
            assert!(!e.detail.contains("hex_lenses"), "{}", e.detail);
        };
        refused(
            &|r| r["mesher"] = json!("inhouse"),
            "hex_solids: mesher gmsh only",
        );
        refused(&|r| r["order"] = json!("linear"), "order quadratic");
        refused(&|r| r["hex_solids"] = json!([]), "at least one");
        refused(
            &|r| {
                r["hex_solids"][1] = json!({"kind": "spacer", "name": "lens2",
                    "inner_radius_mm": 1.0, "outer_radius_mm": 2.0, "length_mm": 1.0})
            },
            "capped_disc",
        );
        refused(&|r| r["hex_solids"][2]["name"] = json!("lens9"), "lens9");
        // A part that is not its solid is the core's own refusal, which must not name the field a second way.
        refused(&|r| r["hex_solids"][0]["radius_mm"] = json!(12.0), "lens1");
    }

    /// Given the triplet with its lenses as `hex_solids`, the barrel's bottom at 293.15 K and each lens's back face
    /// at 313.15 K; when `thermal_steady` runs; then its upstream is the run `mesh` gives the same object, `ties`
    /// is a run input, `export.json` has `opt:0` to `opt:5`, and the barrel's side of every tie is heated, which
    /// only the tie can do: the barrel shares no node with a lens.
    /// oracle: property conduction through a tie (ADR-0079); untied, the barrel would be uniform at 293.15 K
    #[test]
    fn thermal_on_hex_lenses_takes_their_ties() {
        let root = time_root("thermal_on_hex_lenses_takes_their_ties");
        let mesh_request = hex_lens_mesh();
        let back_faces: Vec<Value> = [1, 3, 5]
            .map(|k| json!({"face": format!("opt:{k}"), "t_k": 313.15}))
            .into();
        let req = json!({"mesh": mesh_request,
            "fixed": [{"axis": "z", "at_mm": -1.914, "t_k": 293.15}], "fixed_faces": back_faces,
            "conductivity_w_per_m_k": {"barrel": 167.0, "lens1": 1.1, "lens2": 1.1, "lens3": 1.1}});
        let thermal = thermal_steady(&req.to_string(), &root).unwrap();

        let meshed = mesh(&mesh_request.to_string(), &root).unwrap();
        assert_eq!(meshed.result["hit"], json!(true));
        let run = open_run("thermal_run_id", &thermal.run_id, &root).unwrap();
        assert_eq!(run.manifest.upstream.len(), 1);
        assert_eq!(run.manifest.upstream[0].as_str(), meshed.run_id);
        assert!(run.manifest.inputs.contains_key("ties"));
        let read = |name: &str| -> Value {
            serde_json::from_slice(&std::fs::read(run.dir.join(name)).unwrap()).unwrap()
        };
        let export = read("export.json");
        for k in 0..6 {
            let tag = format!("opt:{k}");
            assert!(export["faces"].get(&tag).is_some(), "{tag}: {export}");
        }
        let (mixed, ties) = hex_lenses::read_run(&root.join(&meshed.run_id)).unwrap();
        let nodal = read("nodal.json");
        assert_eq!(ties.len(), 3);
        for tie in ties {
            let hottest = mixed
                .face_nodes(&tie.slave, false)
                .into_iter()
                .map(|n| nodal[n]["T_K"].as_f64().unwrap())
                .fold(f64::NEG_INFINITY, f64::max);
            let untied = 293.15 + rumi_core::tolerance::XCHECK_T.kelvin().value();
            assert!(hottest > untied, "{}: hottest {hottest} K", tie.slave);
        }
    }

    /// Given a `thermal_steady` run on the triplet with its lenses as `hex_solids`, and supports on the barrel's
    /// bottom only; when `structural_static` runs on it; then `ties` is a run input, `export.json` has `u_mm` on
    /// `opt:0` to `opt:5` (nothing but the ties holds a lens), and a pressure or gravity is `not_implemented`.
    /// oracle: property the lenses share no node with the barrel, so untied they are free and there is no solution
    #[test]
    fn structure_on_hex_lenses_takes_their_ties() {
        let root = time_root("structure_on_hex_lenses_takes_their_ties");
        let k = json!({"barrel": 167.0, "lens1": 1.1, "lens2": 1.1, "lens3": 1.1});
        let thermal = json!({"mesh": hex_lens_mesh(),
            "fixed": [{"axis": "z", "at_mm": -1.914, "t_k": 293.15}],
            "fixed_faces": [{"face": "opt:1", "t_k": 313.15}], "conductivity_w_per_m_k": k});
        let thermal = thermal_steady(&thermal.to_string(), &root).unwrap();

        let glass = json!({"e_pa": 82e9, "nu": 0.206, "alpha_per_k": 7.1e-6});
        let req = json!({"thermal_run_id": thermal.run_id, "t_ref_k": 293.15,
            "materials": {"barrel": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 23.6e-6},
                          "lens1": glass, "lens2": glass, "lens3": glass},
            "rollers": [{"axis": "z", "at_mm": -1.914, "fix": "z"}],
            "mounts": [{"at_mm": [14.5, 0.0, -1.914], "u_mm": [0.0, 0.0, null]},
                       {"at_mm": [11.715, 0.0, -1.914], "u_mm": [null, 0.0, null]}]});
        let solved = structural_static(&req.to_string(), &root).unwrap();

        let run = open_run("structural_run_id", &solved.run_id, &root).unwrap();
        assert!(run.manifest.inputs.contains_key("ties"));
        let export = std::fs::read(run.dir.join("export.json")).unwrap();
        let export: Value = serde_json::from_slice(&export).unwrap();
        for k in 0..6 {
            let u = export["faces"][format!("opt:{k}")]["u_mm"].as_array();
            assert!(u.is_some_and(|u| !u.is_empty()), "opt:{k}");
        }

        let loads = [
            ("pressure", json!([{"face": "opt:0", "p_pa": 1.0}])),
            (
                "gravity",
                json!({"g_m_per_s2": [0.0, 0.0, -9.81],
                       "density_kg_per_m3": {"barrel": 1.0, "lens1": 1.0, "lens2": 1.0, "lens3": 1.0}}),
            ),
        ];
        for (field, load) in loads {
            let mut req = req.clone();
            req[field] = load;
            let e = structural_static(&req.to_string(), &root).unwrap_err();
            assert_eq!(e.kind, "not_implemented", "{field}: {}", e.detail);
            assert!(e.detail.contains(field), "{}", e.detail);
        }
    }

    /// Given a `thermal_transient` whose `mesh` has `hex_solids`; when called; then `not_implemented`, naming the
    /// tool and the field, before the STEP is looked for.
    /// oracle: plan #3390 M1: the tools not built for the mixed mesh refuse it by name
    #[test]
    fn thermal_transient_refuses_hex_lenses_by_name() {
        let mut mesh = hex_lens_mesh();
        mesh["step_path"] = json!("/nonexistent.step");
        let req = json!({"mesh": mesh, "fixed": [], "conductivity_w_per_m_k": {"barrel": 1.0},
            "density_kg_per_m3": {"barrel": 1.0}, "specific_heat_j_per_kg_k": {"barrel": 1.0},
            "t0_k": 300.0, "dt_s": 1.0, "output_times_s": [1.0]});
        let e = thermal_transient(&req.to_string(), Path::new("/nonexistent-runs")).unwrap_err();
        assert_eq!(e.kind, "not_implemented", "{}", e.detail);
        for needle in ["thermal_transient", "hex_solids"] {
            assert!(e.detail.contains(needle), "{needle} in {}", e.detail);
        }
    }

    /// The `mesh` object on the Cooke at 1 mm with its two lenses named.
    fn step_solid_mesh() -> Value {
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/Cooke Triplet Barrel Demo.step");
        json!({"step_path": step, "size_mm": 1.0, "order": "quadratic", "hex_solids": [
            {"kind": "step_solid", "name": "Lens 1"}, {"kind": "step_solid", "name": "Lens 3"}]})
    }

    /// Given the Cooke with `hex_solids` naming its lenses; when `thermal_steady` and then `mesh` run; then the mesh is
    /// the joined one, with pyramids and no tie, the thermal run is made on it, and no warning says that the lenses
    /// were replaced.
    /// oracle: spec E8-01 `hex_solids` naming a solid (plan #3571)
    #[test]
    fn a_named_solid_joins_and_takes_a_thermal_run() {
        let root = time_root("a_named_solid_joins_and_takes_a_thermal_run");
        let held: Vec<Value> = ["opt:1", "opt:5"]
            .map(|face| json!({"face": face, "t_k": 313.15}))
            .into();
        let req = json!({"mesh": step_solid_mesh(),
            "fixed": [{"axis": "z", "at_mm": -1.91390912242583, "t_k": 293.15}], "fixed_faces": held,
            "conductivity_w_per_m_k": {"Barrel": 167.0, "Lens 1": 1.1, "Lens 3": 1.1}});
        let thermal = thermal_steady(&req.to_string(), &root).unwrap();

        let meshed = mesh(&step_solid_mesh().to_string(), &root).unwrap();
        let result = &meshed.result;
        assert_eq!(result["hit"], json!(true));
        assert_eq!(result["regions"], json!(["Barrel", "Lens 1", "Lens 3"]));
        assert_eq!(result["ties"], json!([]));
        for cells in ["tets", "hexes", "wedges", "pyramids"] {
            assert!(result[cells].as_u64().is_some_and(|n| n > 0), "{cells}");
        }
        let run = open_run("thermal run", &thermal.run_id, &root).unwrap();
        assert_eq!(run.manifest.upstream.len(), 1);
        assert_eq!(run.manifest.upstream[0].as_str(), meshed.run_id);
        for result in [&thermal.result, result] {
            let warnings = result["warnings"].to_string();
            assert!(!warnings.contains("replaced"), "{warnings}");
        }
    }

    /// Given the Gmsh run a joined mesh was made from, which holds pyramids; when `inspect` runs on it, twice; then
    /// each is `not_implemented`, says pyramids, and leaves no folder in the runs directory.
    /// oracle: spec E8-01 `inspect` (CR #3638)
    #[test]
    fn inspect_refuses_a_gmsh_run_with_pyramids_by_name() {
        let root = time_root("inspect_refuses_a_gmsh_run_with_pyramids_by_name");
        let meshed = mesh(&step_solid_mesh().to_string(), &root).unwrap();
        let joined = open_run("mesh_run_id", &meshed.run_id, &root).unwrap();
        let gmsh = joined.manifest.upstream[0].as_str();
        let folders = || {
            let entries = std::fs::read_dir(&root).unwrap();
            let names = entries.map(|e| e.unwrap().file_name());
            names.collect::<std::collections::BTreeSet<_>>()
        };
        let before = folders();
        for _ in 0..2 {
            let e = inspect(&json!({"mesh_run_id": gmsh}).to_string(), &root).unwrap_err();
            assert_eq!(e.kind, "not_implemented", "{}", e.detail);
            assert!(e.detail.contains("pyramids"), "{}", e.detail);
            assert_eq!(folders(), before);
        }
    }

    /// Given `hex_solids` naming a solid the STEP lacks, one solid twice, a list of both kinds, and the in-house
    /// mesher; when `mesh` runs; then each is `invalid_request`; and `parts` takes no `step_solid`.
    /// oracle: spec E8-01 `hex_solids` naming a solid (plan #3571)
    #[test]
    fn a_named_solid_that_is_wrong_is_refused() {
        let root = time_root("a_named_solid_that_is_wrong_is_refused");
        let refused = |req: Value, needle: &str| {
            let e = mesh(&req.to_string(), &root).unwrap_err();
            assert_eq!(e.kind, "invalid_request", "{needle}: {}", e.detail);
            assert!(e.detail.contains(needle), "{needle} in {}", e.detail);
        };
        let mut unknown = step_solid_mesh();
        unknown["hex_solids"][1]["name"] = json!("Lens 9");
        let e = mesh(&unknown.to_string(), &root).unwrap_err();
        assert_eq!(e.kind, "invalid_request");
        assert_eq!(e.detail, "hex_solids: no solid Lens 9");

        let mut twice = step_solid_mesh();
        twice["hex_solids"][1]["name"] = json!("Lens 1");
        refused(twice, "hex_solids: Lens 1 is named twice");

        let mut mixed = step_solid_mesh();
        mixed["hex_solids"][1] = hex_lens_mesh()["hex_solids"][0].clone();
        refused(mixed, "hex_solids: one list holds one kind");

        let mut inhouse = step_solid_mesh();
        inhouse["mesher"] = json!("inhouse");
        refused(inhouse, "hex_solids: mesher gmsh only");

        let parts = json!({"parts": [{"kind": "step_solid", "name": "Lens 1"}], "size_mm": 1.0,
            "order": "quadratic", "mesher": "inhouse"});
        refused(parts, "parts[0]: kind step_solid is for hex_solids only");
    }

    /// Given a joined run and a tied run, each made from a Gmsh run that keeps a warning; when their warnings are read;
    /// then the joined one says the text is of the part around the lenses, the tied one of the mesh before they were
    /// replaced.
    /// oracle: spec E8-01 `warnings` of a `hex-lenses` run
    #[test]
    fn a_joined_run_says_which_mesh_its_warnings_are_of() {
        let root = time_root("a_joined_run_says_which_mesh_its_warnings_are_of");
        let gmsh = Run::start(&root, "gmsh", "0", &[], &[]).unwrap();
        std::fs::write(
            gmsh.dir.join("mesh_notes.json"),
            r#"{"warnings": ["a text"]}"#,
        )
        .unwrap();
        let gmsh = gmsh.finish().unwrap();
        let warnings = |input: &str| {
            let upstream = std::slice::from_ref(&gmsh.id);
            let run = Run::start(&root, "hex-lenses", "0", &[(input, b"[]")], upstream).unwrap();
            run_warnings(&run.finish().unwrap(), "mesh run", &root).unwrap()
        };
        assert_eq!(warnings("solids.json"), [format!("a text. {OF_THE_REST}")]);
        assert_eq!(
            warnings("parts.json"),
            [format!("a text. {OF_THE_GMSH_MESH}")]
        );
    }
}
