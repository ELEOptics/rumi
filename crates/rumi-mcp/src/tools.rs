//! The `mesh`, `inspect`, `thermal_steady`, `structural_static` and `modal` tools: request DTOs that convert to the core types (no core type gains a
//! derive, ADR-0009), the calls, and the core-error to error-kind map (spec E8-01).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rmcp::schemars::{self, JsonSchema};
use rumi_core::{
    Acceleration, AccelerationPsd, BodyForce, Conductivity, Cte, Density, Frequency, HeatFlow,
    HeatFlux, HeatGeneration, HeatTransferCoeff, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_jobs::Run;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{
    BaseShake, ElasticMaterial, EngineeringConstants, Expansion, ExpansionCurve, ExportDetail,
    GeneralMaterial, Gravity, MaterialFrame, ModalInput, Mount, Pressure, RunId, Spectrum,
    StaticInput, StaticOptions,
};
use rumi_thermal::{Axis, ConductivityTensor, Convection, FacePlane};
use rumi_validate::{Check, WORST, inspect as inspect_mesh};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{ToolError, ToolOutput};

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

/// The element order of a mesh.
#[derive(Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
enum OrderDto {
    /// Tet4.
    #[default]
    Linear,
    /// Tet10.
    Quadratic,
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

/// `mesh` request (also nested in `thermal_steady`).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct MeshRequest {
    /// STEP file, read relative to the working directory. With `mesher` `gmsh`, a `<stem>.faces.json` beside it names faces and a `<stem>.heal.json` drops or cuts solids; `inhouse` reads neither and refuses a STEP that has one (mesh a copy without it).
    step_path: PathBuf,
    /// Element size at most, in mm (> 0).
    size_mm: f64,
    /// `linear` (Tet4, default) or `quadratic` (Tet10; `gmsh` only, `inhouse` is `not_implemented`).
    #[serde(default)]
    order: OrderDto,
    /// `gmsh` only (`inhouse` refuses it). Tolerance of the boolean fragment that bonds the import's solids, in mm (> 0, finite); absent, `rumi-core::tolerance::IMPORT_BOOLEAN` (1 um). Raise it for a dirty export whose parts do not quite touch.
    #[serde(default)]
    boolean_tolerance_mm: Option<f64>,
    /// `gmsh` (default) or `inhouse`.
    #[serde(default)]
    mesher: MesherDto,
}

impl MeshRequest {
    fn spec(&self) -> Result<MeshSpec, ToolError> {
        if self.size_mm <= 0.0 {
            return Err(err("invalid_request", "size_mm must be > 0"));
        }
        if self.mesher == MesherDto::Inhouse {
            if self.boolean_tolerance_mm.is_some() {
                return Err(err(
                    "invalid_request",
                    "boolean_tolerance_mm: Gmsh's fragment tolerance; mesher inhouse takes none",
                ));
            }
            if self.order == OrderDto::Quadratic {
                return Err(err(
                    "not_implemented",
                    "order quadratic: mesher inhouse makes Tet4 only; use order linear or mesher gmsh",
                ));
            }
        }
        let boolean_tolerance = match self.boolean_tolerance_mm {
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

    fn step(&self) -> Result<&Path, ToolError> {
        let not_found = |e: String| {
            err(
                "step_not_found",
                format!("{}: {e}", self.step_path.display()),
            )
        };
        let meta = std::fs::metadata(&self.step_path).map_err(|e| not_found(e.to_string()))?;
        if !meta.is_file() {
            return Err(not_found("not a file".to_string()));
        }
        std::fs::File::open(&self.step_path).map_err(|e| not_found(e.to_string()))?;
        Ok(&self.step_path)
    }
}

/// `inspect` request.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct InspectRequest {
    /// 64-hex id of a `mesh` run (mesher gmsh or inhouse) under the runs root.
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
    /// 64-hex id of a thermal run whose mesh run is a Gmsh or an in-house run (`mesher` `gmsh` or `inhouse`). Mount faces and region keys are the mesh run's: a Gmsh run's `gmsh:<id>` or face-map names, an in-house run's `brep:<i>`, `brep:<k>:<i>` or a face's own tag and STEP product names (the `mesh` result's `regions`).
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
    /// Also write per-region nodal stress (default false).
    #[serde(default)]
    nodal_stress: bool,
    /// How much `export.json` carries: `faces` (default), `stress` or `regions` (ADR-0062).
    #[serde(default)]
    export: ExportDto,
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
        E::InvalidMesh(_) => "invalid_mesh",
        E::GmshUnavailable { .. } => "gmsh_unavailable",
        E::GmshFailed { .. } | E::FaceMap { .. } | E::RegionName { .. } => "gmsh_failed",
        E::Io(_) | E::Mesh(_) | E::Names(_) | E::Summary(_) => "io",
        _ => "internal",
    }
}

/// Maps a `rumi_mesh_gmsh::Error` that `rumi-thermal` flattened to its Display text. Each match is anchored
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
                "gmsh" => gmsh_kind(detail),
                "face selection" | "convection" => "unknown_face",
                "mount" if is_unknown_mount_face(detail) => "unknown_face",
                "mount" => "bad_mount",
                "material" => "unknown_region",
                "io" | "run" => "io",
                "invalid mesh" => "invalid_mesh",
                "stale run" => "stale_run",
                "step" | "flux" | "power" | "heat source" | "pressure" | "gravity" => {
                    "invalid_request"
                }
                "modes" => "invalid_request",
                "cholesky" | "elastic solve" | "conduction solve" | "modal solve"
                | "base shake" => "solve_failed",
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

/// Meshes `step` in-house at `spec`'s size; the one call of `mesh_step`, so every in-house failure maps alike.
fn inhouse_mesh(
    step: &Path,
    spec: &MeshSpec,
    runs_root: &Path,
) -> Result<(Run, rumi_mesh::VolumeMesh), ToolError> {
    let inhouse = rumi_mesh_inhouse::Spec {
        max_edge: spec.size,
        import_tolerance: spec.boolean_tolerance,
    };
    rumi_mesh_inhouse::mesh_step(step, &inhouse, runs_root).map_err(|e| inhouse_mesh_error(&e))
}

/// `mesh`.
pub(crate) fn mesh(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: MeshRequest = parse(req)?;
    let spec = req.spec()?;
    let step = req.step()?;
    let (run, mesh) = match req.mesher {
        MesherDto::Gmsh => rumi_mesh_gmsh::mesh_step_spec(step, &spec, runs_root)
            .map_err(|e| err(gmsh_error_kind(&e), e.to_string()))?,
        MesherDto::Inhouse => inhouse_mesh(step, &spec, runs_root)?,
    };
    let regions: std::collections::BTreeSet<&String> = mesh.regions.iter().collect();
    let run_id = run.id.as_str().to_string();
    Ok(ToolOutput {
        result: json!({
            "run_id": run_id,
            "hit": run.hit,
            "nodes": mesh.nodes.len(),
            "tets": mesh.tets.len(),
            "regions": regions,
            "faces": mesh.boundary.keys().collect::<Vec<_>>(),
        }),
        run_id,
    })
}

/// The mesher that wrote a mesh run: the one list of mesh tools, matched by `read_mesh_run` and `structural_static`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mesher {
    Gmsh,
    Inhouse,
}

/// The mesher of `run`, by its manifest's tool (`gmsh` or `inhouse`); any other tool is `run_not_found`, its
/// detail starting with the request `field`.
fn mesher_of(run: &Run, field: &str) -> Result<Mesher, ToolError> {
    match run.manifest.tool.as_str() {
        "gmsh" => Ok(Mesher::Gmsh),
        "inhouse" => Ok(Mesher::Inhouse),
        other => Err(err(
            "run_not_found",
            format!(
                "{field}: run {} is a {other} run, not a gmsh or inhouse mesh run",
                run.id.as_str()
            ),
        )),
    }
}

/// The unvalidated mesh of the mesh run `run` (field `mesh_run_id`), read by its mesher: `gmsh` with
/// `rumi_mesh_gmsh::read_run`, `inhouse` with `rumi_mesh_inhouse::read_run`; any other tool is `run_not_found`.
fn read_mesh_run(run: &Run) -> Result<rumi_mesh::VolumeMesh, ToolError> {
    match mesher_of(run, "mesh_run_id")? {
        Mesher::Gmsh => {
            rumi_mesh_gmsh::read_run(&run.dir).map_err(|e| err(gmsh_error_kind(&e), e.to_string()))
        }
        Mesher::Inhouse => rumi_mesh_inhouse::read_run(&run.dir).map_err(|e| core_error(&e)),
    }
}

/// `inspect`.
pub(crate) fn inspect(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    use std::fmt::Write;
    let req: InspectRequest = parse(req)?;
    let mesh_run = open_run("mesh_run_id", &req.mesh_run_id, runs_root)?;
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
        let got = inspect_mesh(&mesh);
        let ran = got.report().ran();
        if !got.report().is_pass() || !Check::ALL.iter().all(|c| ran.contains(c)) {
            let e = rumi_mesh_gmsh::Error::InvalidMesh(got.report().clone());
            return Err(err(gmsh_error_kind(&e), e.to_string()));
        }
        // Worst first: lowest aspect ratio, ties by tet index (the order of `Inspection::worst`).
        let mut ranked = got.tets().to_vec();
        ranked.sort_by(|x, y| {
            (x.aspect_ratio.value().total_cmp(&y.aspect_ratio.value())).then(x.tet.cmp(&y.tet))
        });
        let mut report = format!("{}\n", got.report());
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

/// `thermal_steady`.
pub(crate) fn thermal_steady(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: ThermalRequest = parse(req)?;
    // Every `invalid_request` comes before any `not_implemented` (quadratic in `spec`).
    for c in &req.convection {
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
    if req.mesh.mesher == MesherDto::Inhouse
        && let Some(c) = req.convection.iter().find(|c| c.face.starts_with("gmsh:"))
    {
        return Err(err(
            "invalid_request",
            format!(
                "convection face {}: Gmsh's face id; mesher inhouse names faces `brep:<i>`, `brep:<k>:<i>` or a face's own tag",
                c.face
            ),
        ));
    }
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
    let spec = req.mesh.spec()?;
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
    let id = match req.mesh.mesher {
        // With no tensor these are `run_steady_meshed_exporting` and `run_steady_on_mesh_exporting`: the
        // tensors are a run input only when given.
        MesherDto::Gmsh => rumi_thermal::run_steady_meshed_general(
            step, &spec, &loads, export, &tensors, runs_root,
        ),
        MesherDto::Inhouse => {
            let (mesh_run, mesh) = inhouse_mesh(step, &spec, runs_root)?;
            rumi_thermal::run_steady_on_mesh_general(
                &mesh,
                &mesh_run.id,
                &loads,
                export,
                &tensors,
                runs_root,
            )
        }
    }
    .map_err(|e| core_error(&e))?;
    let run_id = id.as_str().to_string();
    Ok(ToolOutput {
        result: json!({ "run_id": run_id }),
        run_id,
    })
}

/// The opened run `id` names under `runs_root`: `id` must be 64 lowercase hex digits and have a manifest.
/// `field` is the request field `id` came from; the errors name it. The manifest's tool must be `tool`
/// (`run_not_found` otherwise); a manifest that does not parse is `io`.
fn existing_run(field: &str, tool: &str, id: &str, runs_root: &Path) -> Result<Run, ToolError> {
    let opened = open_run(field, id, runs_root)?;
    if opened.manifest.tool != tool {
        return Err(err(
            "run_not_found",
            format!(
                "{field}: run {id} is a {} run, not a {tool} run",
                opened.manifest.tool
            ),
        ));
    }
    Ok(opened)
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

/// `structural_static`.
pub(crate) fn structural_static(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: StructuralRequest = parse(req)?;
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
    let thermal = existing_run(
        "thermal_run_id",
        "rumi-thermal",
        &req.thermal_run_id,
        runs_root,
    )?;
    // The thermal run's mesh run must exist (`run_not_found` otherwise) and be a Gmsh or in-house run; an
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
    let mut rollers = Vec::new();
    for r in req.rollers {
        rollers.push((
            FacePlane {
                axis: r.axis.into(),
                at: Length::new(r.at_mm),
            },
            Axis::from(r.fix),
        ));
    }
    let mut mounts = Vec::new();
    for m in req.mounts {
        let u_of = |u: [Option<f64>; 3]| u.map(|c| c.map(Length::new));
        mounts.push(match m {
            MountDto::Face(f) => Mount::Face {
                name: f.face,
                u: u_of(f.u_mm),
            },
            MountDto::Point(p) => Mount::Point {
                at: Point3 {
                    x: Length::new(p.at_mm[0]),
                    y: Length::new(p.at_mm[1]),
                    z: Length::new(p.at_mm[2]),
                },
                u: u_of(p.u_mm),
            },
        });
    }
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
    };
    let run = if mesher == Some(Mesher::Inhouse) {
        let mesh_dir = runs_root.join(thermal.manifest.upstream[0].as_str());
        let mesh = rumi_mesh_inhouse::open_mesh(&mesh_dir).map_err(|e| core_error(&e))?;
        rumi_structural::run_static_on_mesh_general(
            &mesh,
            &thermal.id,
            &input,
            &options,
            &general,
            runs_root,
        )
    } else {
        // With no general material this is `run_static_opts`: they are a run input only when given.
        rumi_structural::run_static_general(&thermal.id, &input, &options, &general, runs_root)
    }
    .map_err(|e| core_error(&e))?;
    let run_id = run.as_str().to_string();
    Ok(ToolOutput {
        result: json!({ "run_id": run_id }),
        run_id,
    })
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
            MountDto::Point(p) => Mount::Point {
                at: Point3 {
                    x: Length::new(p.at_mm[0]),
                    y: Length::new(p.at_mm[1]),
                    z: Length::new(p.at_mm[2]),
                },
                u: u_of(p.u_mm),
            },
        })
        .collect();
    (rollers, mounts)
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
    if let Some((region, m)) =
        (req.materials.iter()).find(|(_, m)| !(m.e_pa > 0.0 && m.nu > -1.0 && m.nu < 0.5))
    {
        return bad(format!(
            "materials of {region}: e_pa must be > 0 and nu in (-1, 0.5), got {} and {}",
            m.e_pa, m.nu
        ));
    }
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
    let run_id = run.as_str().to_string();
    Ok(ToolOutput {
        result: json!({ "run_id": run_id }),
        run_id,
    })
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
        let base = r#""step_path": "a.step", "size_mm": 5.0"#;
        let r: MeshRequest = parse(&format!("{{{base}}}")).unwrap();
        assert_eq!(r.mesher, MesherDto::Gmsh);
        let r: MeshRequest = parse(&format!(r#"{{{base}, "mesher": "inhouse"}}"#)).unwrap();
        assert_eq!(r.mesher, MesherDto::Inhouse);
        let e = parse::<MeshRequest>(&format!(r#"{{{base}, "mesher": "tetgen"}}"#)).unwrap_err();
        assert_eq!(e.kind, "invalid_request");
    }

    /// Given `mesher: inhouse` with `boolean_tolerance_mm` or `order: quadratic`; when the spec is built; then the
    /// first is `invalid_request` with the issue's message and the second `not_implemented`; `gmsh` takes both.
    /// oracle: property typed errors (roadmap `### AK`, finding 10)
    #[test]
    fn inhouse_spec_refuses_boolean_tolerance_and_quadratic() {
        let base = r#""step_path": "a.step", "size_mm": 5.0"#;
        let r: MeshRequest = parse(&format!(
            r#"{{{base}, "mesher": "inhouse", "boolean_tolerance_mm": 0.01}}"#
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
        let e = r.spec().unwrap_err();
        assert_eq!(e.kind, "not_implemented");
        assert!(e.detail.contains("Tet4"), "{}", e.detail);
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
        let req = r#"{"mesh": {"step_path": "a.step", "size_mm": 5.0, "mesher": "inhouse"},
            "fixed": [], "convection": [{"face": "gmsh:1", "h_w_per_m2_k": 1.0, "ambient_k": 293.0}],
            "conductivity_w_per_m_k": {}}"#;
        let e = thermal_steady(req, Path::new("/nonexistent-runs")).unwrap_err();
        assert_eq!(e.kind, "invalid_request");
        assert!(e.detail.contains("gmsh:1"), "{}", e.detail);
        assert!(e.detail.contains("brep:<i>"), "{}", e.detail);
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
                r#"{{"mesh": {{"step_path": "a.step", "size_mm": 5.0, "mesher": "inhouse"}},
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
            r#"{"step_path": "a.step", "size_mm": 5.0, "mesher": "inhouse", "boolean_tolerance_mm": 0.01}"#,
            r#"{"step_path": "a.step", "size_mm": -5.0, "mesher": "inhouse"}"#,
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
        let mesh = r#"{"step_path": "/nonexistent/a.step", "size_mm": 5.0, "mesher": "inhouse"}"#;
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
            r#"{{"mesh": {{"step_path": "{readme}", "size_mm": 5.0, "mesher": "inhouse"}},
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
                r#"{{"mesh": {{"step_path": "a.step", "size_mm": 5.0, "mesher": "inhouse"{extra}}},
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

    /// Given the in-house mesh run of the hex prism whose mesh then holds one tet twice; when `inspect` runs on it;
    /// then it is `invalid_mesh`, as for a Gmsh run (#646).
    /// oracle: property a face shared by three tets is not conforming, so `rumi-validate` refuses the copy
    #[test]
    fn inspect_of_an_invalid_inhouse_run_is_invalid_mesh() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("inspect_of_an_invalid_inhouse_run_is_invalid_mesh");
        let _ = std::fs::remove_dir_all(&root);
        let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
        let req = json!({"step_path": step, "size_mm": 5.0, "mesher": "inhouse"});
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
}
