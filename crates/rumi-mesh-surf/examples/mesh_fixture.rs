//! `cargo run -p rumi-mesh-surf --example mesh_fixture -- <step> <out.vtk>`: reads the STEP, meshes each
//! solid and reports; writes the first solid's surface mesh as VTK.

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::BrepChecks;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, step, out] = args.as_slice() else {
        return Err("usage: mesh_fixture <step> <out.vtk>".into());
    };
    let model = rumi_step::read(&std::fs::read(step)?, IMPORT_BOOLEAN, BrepChecks)?;
    println!("{step}: {} solid(s)", model.solids.len());
    let params = Params::default();
    for (k, solid) in model.solids.iter().enumerate() {
        let id = solid.brep.solid_ids().next().ok_or("solid has no id")?;
        match mesh(&solid.brep, id, &params) {
            Ok(m) => {
                println!("solid {k} ({}): {} nodes", solid.product, m.nodes.len());
                if k == 0 {
                    std::fs::write(out, rumi_mesh::write_vtk_surface(&m))?;
                }
            }
            Err(e) => println!("solid {k} ({}): {e}", solid.product),
        }
    }
    Ok(())
}
