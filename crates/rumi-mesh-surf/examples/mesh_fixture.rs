//! `cargo run -p rumi-mesh-surf --example mesh_fixture -- <step> <out.vtk>`: reads the STEP, meshes each
//! solid and reports. One solid writes `<out.vtk>`; several write `<out>-<k>.vtk`, one per solid, each named in
//! the output. A `Cooke*` stem reads at `IMPORT_COOKE` (#1152), any other at `IMPORT_BOOLEAN`.

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Validate};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, step, out] = args.as_slice() else {
        return Err("usage: mesh_fixture <step> <out.vtk>".into());
    };
    let stem = std::path::Path::new(step)
        .file_stem()
        .map_or_else(|| step.clone(), |s| s.to_string_lossy().into_owned());
    let tol = if stem.starts_with("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    let model = rumi_step::read(&std::fs::read(step)?, tol, BrepChecks)?;
    let params = Params::default();
    let (mut faces, mut nodes, mut triangles) = (0, 0, 0);
    let mut written = Vec::new();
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
        let path = if model.solids.len() == 1 {
            out.clone()
        } else {
            let o = std::path::Path::new(out);
            let name = o
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            o.with_file_name(format!("{name}-{k}.vtk"))
                .to_string_lossy()
                .into_owned()
        };
        std::fs::write(&path, rumi_mesh::write_vtk_surface(&m))?;
        written.push(path);
    }
    println!(
        "{stem}: {} solid, {faces} faces, {nodes} nodes, {triangles} triangles, surface checks pass; wrote {}",
        model.solids.len(),
        written.join(", ")
    );
    Ok(())
}
