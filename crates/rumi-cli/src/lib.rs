//! rumi's tool table and MCP servers (ADR-0008): [`tools`] lists the tools, [`call`] runs one on a request
//! JSON (spec E8-01). Each tool wraps one typed core function and adds no numerics.

use std::path::Path;

pub mod hex_lenses;
mod one_call;
mod server;
mod tools;

pub use one_call::one_call;
pub use server::{Discipline, serve};

/// One tool of the table.
pub struct Tool {
    /// The tool's name.
    pub name: &'static str,
    /// What it does.
    pub description: &'static str,
    /// JSON Schema of its request.
    pub input_schema: serde_json::Value,
}

/// A successful call.
#[derive(Debug)]
pub struct ToolOutput {
    /// The run id.
    pub run_id: String,
    /// The result object.
    pub result: serde_json::Value,
}

/// A failed call.
#[derive(Debug)]
pub struct ToolError {
    /// Stable kind.
    pub kind: &'static str,
    /// Free text.
    pub detail: String,
}

/// The table.
pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "mesh",
            description: "Mesh a STEP file into a run (mesher gmsh, the default, or inhouse); returns its run id, counts, regions and face tags.",
            input_schema: tools::schema::<tools::MeshRequest>(),
        },
        Tool {
            name: "inspect",
            description: "Inspects a mesh run: writes report.txt and quality.vtk (min_dihedral_rad, aspect_ratio per tet) into an inspect run; returns its run id and the report text.",
            input_schema: tools::schema::<tools::InspectRequest>(),
        },
        Tool {
            name: "thermal_steady",
            description: "Meshes a STEP file and solves steady heat conduction; returns the thermal run id.",
            input_schema: tools::schema::<tools::ThermalRequest>(),
        },
        Tool {
            name: "thermal_transient",
            description: "Meshes a STEP file and solves transient heat conduction (implicit Euler at a fixed step from a uniform start); returns the thermal run id, whose t/<time>/ directories each hold one output time's field.",
            input_schema: tools::schema::<tools::ThermalTransientRequest>(),
        },
        Tool {
            name: "structural_static",
            description: "Solves linear static thermo-elasticity on a thermal run's mesh and temperatures; returns the structural run id.",
            input_schema: tools::schema::<tools::StructuralRequest>(),
        },
        Tool {
            name: "modal",
            description: "Computes the lowest natural frequencies and mode shapes of a mesh run's body (optionally its RMS displacement under a random base shake) into a modal run; returns its run id.",
            input_schema: tools::schema::<tools::ModalRequest>(),
        },
    ]
}

/// Runs the tool `tool` on the request JSON `request`, with runs written under `runs_root`. A request with `max_cpu_s` runs in a process of
/// its own, for which the program's `main` calls [`one_call`] first; in any other program it is `invalid_request`.
pub fn call(tool: &str, request: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    match one_call::limit(tool, request) {
        Some(seconds) => one_call::run(tool, request, runs_root, seconds),
        None => call_here(tool, request, runs_root),
    }
}

/// [`call`] in this process, whatever `max_cpu_s` is.
fn call_here(tool: &str, request: &str, runs_root: &Path) -> Result<ToolOutput, ToolError> {
    match tool {
        "mesh" => tools::mesh(request, runs_root),
        "inspect" => tools::inspect(request, runs_root),
        "thermal_steady" => tools::thermal_steady(request, runs_root),
        "thermal_transient" => tools::thermal_transient(request, runs_root),
        "structural_static" => tools::structural_static(request, runs_root),
        "modal" => tools::modal(request, runs_root),
        other => Err(tools::err(
            "invalid_request",
            format!("unknown tool: {other}"),
        )),
    }
}
