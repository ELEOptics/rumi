//! Reads a named STEP fixture and meshes each solid's surface, as `rumi-mesh-surf`'s `tests/fixtures.rs` does.
//! A helper of this crate's own: it names fixtures rather than globbing `fixtures/step/*.step`, which reaches
//! `gap.step`, a file `rumi_step::read` refuses.
//!
//! oracle: fixture fixtures/step/*.step as named by each caller (the bar: `fixtures/step/bar.geo`, a 10 x 10 x 100 mm box)

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_surf::{Params, mesh};
use rumi_step::StepModel;
use rumi_validate::BrepChecks;

/// The model read from `fixtures/step/<stem>.step` and the `SurfaceMesh` of each of its solids, in order.
/// The Cooke alone reads at `IMPORT_COOKE` (its export lies up to 1.253 um off its faces, #1152).
pub fn read(stem: &str) -> (StepModel, Vec<SurfaceMesh>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let import = if stem.starts_with("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    let model =
        rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"));
    let params = Params::default();
    let surfaces = model
        .solids
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let solid = s.brep.solid_ids().next().unwrap();
            mesh(&s.brep, solid, &params).unwrap_or_else(|e| panic!("{stem} solid {k}: {e}"))
        })
        .collect();
    (model, surfaces)
}
