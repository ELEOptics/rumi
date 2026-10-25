//! `cargo run -p rumi-mesh-surf --example mesh_fixture -- <step> <out.vtk>`: reads the STEP, meshes each
//! solid and reports; writes the first solid's surface mesh as VTK.

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Validate};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, step, out] = args.as_slice() else {
        return Err("usage: mesh_fixture <step> <out.vtk>".into());
    };
    let model = rumi_step::read(&std::fs::read(step)?, IMPORT_BOOLEAN, BrepChecks)?;
    let stem = std::path::Path::new(step)
        .file_stem()
        .map_or_else(|| step.clone(), |s| s.to_string_lossy().into_owned());
    let params = Params::default();
    let (mut faces, mut nodes, mut triangles) = (0, 0, 0);
    for (k, solid) in model.solids.iter().enumerate() {
        let id = solid.brep.solid_ids().next().ok_or("solid has no id")?;
        let m = mesh(&solid.brep, id, &params)
            .map_err(|e| format!("solid {k} ({}): {e}", solid.product))?;
        let report = m.validate();
        if !report.is_pass() {
            return Err(format!(
                "solid {k} ({}): surface checks fail: {report}",
                solid.product
            )
            .into());
        }
        faces += m.boundary.len();
        nodes += m.nodes.len();
        triangles += m.boundary.values().map(Vec::len).sum::<usize>();
        if k == 0 {
            std::fs::write(out, rumi_mesh::write_vtk_surface(&m))?;
        }
    }
    println!(
        "{stem}: {} solid, {faces} faces, {nodes} nodes, {triangles} triangles, surface checks pass",
        model.solids.len()
    );
    Ok(())
}
