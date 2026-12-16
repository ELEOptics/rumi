//! SCRATCH (#3296): a STEP's first solid's surface by `mesh_with_report`, from `SCRATCH_SURF_STEP` = "path,size" (the
//! size in mm), at `mesh_parts`' params (the size, 20 degrees). Prints the result, the time, the rounds and the nodes.
// oracle: measurement a printout of the run, asserting nothing
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_mesh_surf::{Params, Sizing, mesh_with_report};
use rumi_validate::BrepChecks;

#[test]
fn scratch_step_surf() {
    let Ok(spec) = std::env::var("SCRATCH_SURF_STEP") else {
        return;
    };
    let (path, size) = spec.rsplit_once(',').unwrap();
    let bytes = std::fs::read(path).unwrap();
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
    let b = &model.solids[0].brep;
    let solid = b.solid_ids().next().unwrap();
    let params = Params {
        sizing: Some(Sizing {
            max_edge: rumi_core::Length::new(size.parse().unwrap()),
            min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let t = std::time::Instant::now();
    match mesh_with_report(b, solid, &params) {
        Ok((m, rep)) => eprintln!(
            "STEPSURF {spec}: meshed in {:.1} s, {} rounds, {} nodes, {} triangles",
            t.elapsed().as_secs_f64(),
            rep.rounds,
            m.nodes.len(),
            m.boundary.values().map(Vec::len).sum::<usize>()
        ),
        Err(e) => eprintln!(
            "STEPSURF {spec}: error {e} in {:.1} s",
            t.elapsed().as_secs_f64()
        ),
    }
}
