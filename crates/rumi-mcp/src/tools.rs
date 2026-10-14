//! The `mesh`, `thermal_steady` and `structural_static` tools: request DTOs that convert to the core types (no core type gains a
//! derive, ADR-0009), the calls, and the core-error to error-kind map (spec E8-01).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rmcp::schemars::{self, JsonSchema};
use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, HeatTransferCoeff, Length, Point3, Ratio, Stress,
    Temperature,
};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{ElasticMaterial, Mount, RunId, StaticInput};
use rumi_thermal::{Axis, Convection, FacePlane};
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

fn finite(name: &str, v: f64) -> Result<f64, ToolError> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(err("invalid_request", format!("{name} must be finite")))
    }
}

/// The element order of a mesh.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
enum OrderDto {
    /// Tet4.
    Linear,
    /// Tet10.
    Quadratic,
}

/// A coordinate axis.
#[derive(Debug, Deserialize, JsonSchema)]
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

/// `mesh` request (also nested in `thermal_steady`).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct MeshRequest {
    /// STEP file, read relative to the working directory; a `<stem>.faces.json` beside it names faces.
    step_path: PathBuf,
    /// Element size at most, in mm (> 0).
    size_mm: f64,
    /// `linear` (Tet4, default) or `quadratic` (Tet10).
    #[serde(default = "linear")]
    order: OrderDto,
}

fn linear() -> OrderDto {
    OrderDto::Linear
}

impl MeshRequest {
    fn spec(&self) -> Result<MeshSpec, ToolError> {
        finite("size_mm", self.size_mm)?;
        if self.size_mm <= 0.0 {
            return Err(err("invalid_request", "size_mm must be > 0"));
        }
        Ok(MeshSpec {
            size: Length::new(self.size_mm),
            order: match self.order {
                OrderDto::Linear => ElementOrder::Linear,
                OrderDto::Quadratic => ElementOrder::Quadratic,
            },
        })
    }

    fn step(&self) -> Result<&Path, ToolError> {
        std::fs::metadata(&self.step_path).map_err(|e| {
            err(
                "step_not_found",
                format!("{}: {e}", self.step_path.display()),
            )
        })?;
        Ok(&self.step_path)
    }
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
    /// A face name from the face map, or `gmsh:<id>`.
    face: String,
    /// Heat transfer coefficient, in W/(m²·K).
    h_w_per_m2_k: f64,
    /// Ambient temperature, in K.
    ambient_k: f64,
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
    /// Convective faces (default none).
    #[serde(default)]
    convection: Vec<ConvectionDto>,
    /// Region name to conductivity in W/(m·K), one entry per region.
    conductivity_w_per_m_k: BTreeMap<String, f64>,
    /// Uniform heat generation in W/m³ (default 0).
    #[serde(default)]
    heat_generation_w_per_m3: f64,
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
    /// A face name from the face map, or `gmsh:<id>`.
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

/// `structural_static` request.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(crate = "rmcp::schemars")]
pub(crate) struct StructuralRequest {
    /// 64-hex id of a thermal run.
    thermal_run_id: String,
    /// The stress-free temperature, in K.
    t_ref_k: f64,
    /// Region name to material, one entry per region.
    materials: BTreeMap<String, MaterialDto>,
    /// Body force `[x, y, z]` in N/m³ (default zeros).
    #[serde(default)]
    body_force_n_per_m3: [f64; 3],
    /// Rollers.
    rollers: Vec<RollerDto>,
    /// Mounts (default none).
    #[serde(default)]
    mounts: Vec<MountDto>,
    /// Also write per-region nodal stress (default false).
    #[serde(default)]
    nodal_stress: bool,
}

/// JSON Schema of a request type.
pub(crate) fn schema<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null)
}

/// Maps a `rumi_mesh_gmsh::Error`'s text to a kind; the error is flattened to text by `rumi-thermal`, so
/// both paths go through the text.
fn gmsh_kind(text: &str) -> &'static str {
    if text.contains("is not usable") {
        "gmsh_unavailable"
    } else if text.contains("invalid mesh") {
        "invalid_mesh"
    } else if text.contains("run directory") {
        "io"
    } else {
        "gmsh_failed"
    }
}

fn core_error(e: &rumi_core::Error) -> ToolError {
    match e {
        rumi_core::Error::NotImplemented { .. } => err("not_implemented", e.to_string()),
        rumi_core::Error::Failed { what, detail } => {
            let kind = match *what {
                "gmsh" => gmsh_kind(detail),
                "face selection" | "convection" => "unknown_face",
                "mount" if detail.contains("no face tag") => "unknown_face",
                "mount" => "bad_mount",
                "material" => "unknown_region",
                "io" => "io",
                "cholesky" | "elastic solve" | "conduction solve" => "solve_failed",
                _ => "internal",
            };
            err(kind, e.to_string())
        }
        _ => err("internal", e.to_string()),
    }
}

/// `mesh`.
pub(crate) fn mesh(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: MeshRequest = parse(req)?;
    let spec = req.spec()?;
    let step = req.step()?;
    let (run, mesh) = rumi_mesh_gmsh::mesh_step_spec(step, &spec, runs_root)
        .map_err(|e| err(gmsh_kind(&e.to_string()), e.to_string()))?;
    let regions: std::collections::BTreeSet<&String> = mesh.regions.iter().collect();
    let run_id = run.id.as_str().to_string();
    Ok(ToolOutput {
        result: json!({
            "run_id": run_id,
            "nodes": mesh.nodes.len(),
            "tets": mesh.tets.len(),
            "regions": regions,
            "faces": mesh.boundary.keys().collect::<Vec<_>>(),
        }),
        run_id,
    })
}

/// `thermal_steady`.
pub(crate) fn thermal_steady(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: ThermalRequest = parse(req)?;
    let spec = req.mesh.spec()?;
    let mut fixed = Vec::new();
    for f in req.fixed {
        finite("at_mm", f.at_mm)?;
        finite("t_k", f.t_k)?;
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
        finite("h_w_per_m2_k", c.h_w_per_m2_k)?;
        finite("ambient_k", c.ambient_k)?;
        convection.push(Convection {
            face: c.face,
            h: HeatTransferCoeff::new(c.h_w_per_m2_k),
            ambient: Temperature::new(c.ambient_k),
        });
    }
    let mut k = BTreeMap::new();
    for (region, v) in req.conductivity_w_per_m_k {
        finite("conductivity_w_per_m_k", v)?;
        k.insert(region, Conductivity::new(v));
    }
    let q = finite("heat_generation_w_per_m3", req.heat_generation_w_per_m3)?;
    let step = req.mesh.step()?;
    let id = rumi_thermal::run_steady_meshed(
        step,
        &spec,
        &fixed,
        &convection,
        &k,
        HeatGeneration::new(q),
        runs_root,
    )
    .map_err(|e| core_error(&e))?;
    let run_id = id.as_str().to_string();
    Ok(ToolOutput {
        result: json!({ "run_id": run_id }),
        run_id,
    })
}

fn component(name: &str, v: Option<f64>) -> Result<Option<Length>, ToolError> {
    v.map(|v| finite(name, v).map(Length::new)).transpose()
}

/// `structural_static`.
pub(crate) fn structural_static(req: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    let req: StructuralRequest = parse(req)?;
    let id = req.thermal_run_id;
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(err(
            "invalid_request",
            "thermal_run_id must be 64 hex digits",
        ));
    }
    let thermal_run: RunId = serde_json::from_value(Value::String(id.clone()))
        .map_err(|e| err("invalid_request", e.to_string()))?;
    if !runs_root.join(&id).join("manifest.json").is_file() {
        return Err(err(
            "run_not_found",
            format!("no run {id} under {}", runs_root.display()),
        ));
    }
    let t_ref = Temperature::new(finite("t_ref_k", req.t_ref_k)?);
    let mut materials = BTreeMap::new();
    for (region, m) in req.materials {
        materials.insert(
            region,
            ElasticMaterial {
                e: Stress::new(finite("e_pa", m.e_pa)?),
                nu: Ratio::new(finite("nu", m.nu)?),
                alpha: Cte::new(finite("alpha_per_k", m.alpha_per_k)?),
            },
        );
    }
    let mut body_force = [BodyForce::default(); 3];
    for (slot, v) in body_force.iter_mut().zip(req.body_force_n_per_m3) {
        *slot = BodyForce::new(finite("body_force_n_per_m3", v)?);
    }
    let mut rollers = Vec::new();
    for r in req.rollers {
        finite("at_mm", r.at_mm)?;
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
        let u_of = |u: [Option<f64>; 3]| -> Result<[Option<Length>; 3], ToolError> {
            Ok([
                component("u_mm", u[0])?,
                component("u_mm", u[1])?,
                component("u_mm", u[2])?,
            ])
        };
        mounts.push(match m {
            MountDto::Face(f) => Mount::Face {
                name: f.face,
                u: u_of(f.u_mm)?,
            },
            MountDto::Point(p) => {
                for c in p.at_mm {
                    finite("at_mm", c)?;
                }
                Mount::Point {
                    at: Point3 {
                        x: Length::new(p.at_mm[0]),
                        y: Length::new(p.at_mm[1]),
                        z: Length::new(p.at_mm[2]),
                    },
                    u: u_of(p.u_mm)?,
                }
            }
        });
    }
    let run = rumi_structural::run_static_with(
        &thermal_run,
        &StaticInput {
            t_ref,
            materials: &materials,
            body_force,
            rollers: &rollers,
            mounts: &mounts,
            nodal_stress: req.nodal_stress,
        },
        runs_root,
    )
    .map_err(|e| core_error(&e))?;
    let run_id = run.as_str().to_string();
    Ok(ToolOutput {
        result: json!({ "run_id": run_id }),
        run_id,
    })
}
