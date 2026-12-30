//! Thermal and structural finite element analysis: give rumi a part's dimensions or a STEP file, its materials, loads
//! and supports, and it gives back temperature, displacement and stress on every named face.
//!
//! This crate is the one to depend on. It has no code of its own: each module is one of rumi's crates, and [`units`],
//! [`tolerance`] and [`Error`] come from `rumi-core`. An analysis takes five steps:
//!
//! | Step | Module |
//! | -- | -- |
//! | Describe the part | [`parts`], from its dimensions, or a STEP file |
//! | Choose the material | [`materials`] |
//! | Mesh | [`mesh_inhouse`], rumi's own mesher, or [`mesh_gmsh`], which runs Gmsh as a separate program |
//! | Solve for temperature | [`thermal`] |
//! | Solve for displacement and stress | [`structural`] |
//!
//! The [getting-started page](https://github.com/ELEOptics/rumi/blob/main/docs/getting-started.md) goes through an
//! example with an exact answer, and
//! [the status page](https://github.com/ELEOptics/rumi/blob/main/docs/status.md) says what works and what doesn't yet.
//! Optimize your debug builds (`opt-level = 2` under `[profile.dev]`): without it, meshing and solving are far slower.

pub use rumi_brep as brep;
pub use rumi_core::{Error, tolerance, units};
pub use rumi_fem as fem;
pub use rumi_jobs as jobs;
pub use rumi_kinematic as kinematic;
pub use rumi_materials as materials;
pub use rumi_mesh as mesh;
pub use rumi_mesh_gmsh as mesh_gmsh;
pub use rumi_mesh_inhouse as mesh_inhouse;
pub use rumi_parts as parts;
pub use rumi_step as step;
pub use rumi_structural as structural;
pub use rumi_thermal as thermal;
pub use rumi_validate as validate;
