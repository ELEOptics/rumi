//! The `mesh` and `thermal_steady` tools: request DTOs that convert to the core types (no core type gains a
//! derive, ADR-0009), the calls, and the core-error to error-kind map (spec E8-01).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rmcp::schemars::{self, JsonSchema};
use rumi_core::{Conductivity, HeatGeneration, HeatTransferCoeff, Length, Temperature};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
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
                "material" => "unknown_region",
                "io" => "io",
                "cholesky" | "elastic solve" => "solve_failed",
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
