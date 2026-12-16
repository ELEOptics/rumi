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
    let import = if path.contains("Cooke") {
        rumi_core::tolerance::IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    let model = rumi_step::read(&bytes, import, BrepChecks).unwrap();
    let params = Params {
        sizing: Some(Sizing {
            max_edge: rumi_core::Length::new(size.parse().unwrap()),
            min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    for (k, sol) in model.solids.iter().enumerate() {
        let b = &sol.brep;
        let solid = b.solid_ids().next().unwrap();
        eprintln!("STEPSOLID {k}");
        let t = std::time::Instant::now();
        match mesh_with_report(b, solid, &params) {
            Ok((m, rep)) => {
                let p = |i: usize| {
                    [
                        m.nodes[i].x.value(),
                        m.nodes[i].y.value(),
                        m.nodes[i].z.value(),
                    ]
                };
                let tol = rumi_core::tolerance::COINCIDENT.length().value();
                let mut idx: Vec<usize> = (0..m.nodes.len()).collect();
                idx.sort_by(|&a, &b| p(a)[0].total_cmp(&p(b)[0]));
                let mut pairs = 0;
                for (n, &i) in idx.iter().enumerate() {
                    for &j in &idx[n + 1..] {
                        if p(j)[0] - p(i)[0] >= tol {
                            break;
                        }
                        if (0..3)
                            .map(|c| (p(i)[c] - p(j)[c]).powi(2))
                            .sum::<f64>()
                            .sqrt()
                            < tol
                        {
                            pairs += 1;
                        }
                    }
                }
                for (tag, tris) in &m.boundary {
                    let worst = tris
                        .iter()
                        .map(|t| {
                            let q = t.map(p);
                            (0..3)
                                .map(|c| {
                                    let (a, b, d) = (q[c], q[(c + 1) % 3], q[(c + 2) % 3]);
                                    let u = [0, 1, 2].map(|j| b[j] - a[j]);
                                    let w = [0, 1, 2].map(|j| d[j] - a[j]);
                                    let dot = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
                                    let n = (u.iter().map(|x| x * x).sum::<f64>()
                                        * w.iter().map(|x| x * x).sum::<f64>())
                                    .sqrt();
                                    (dot / n).clamp(-1.0, 1.0).acos().to_degrees()
                                })
                                .fold(180.0f64, f64::min)
                        })
                        .fold(180.0f64, f64::min);
                    eprintln!(
                        "STEPFACE {k} {tag}: {} triangles, worst {worst:.4} deg",
                        tris.len()
                    );
                }
                eprintln!(
                    "STEPSURF {spec} {k}: meshed in {:.1} s, {} rounds, {} nodes, {} triangles, node pairs within COINCIDENT {pairs}",
                    t.elapsed().as_secs_f64(),
                    rep.rounds,
                    m.nodes.len(),
                    m.boundary.values().map(Vec::len).sum::<usize>()
                );
            }
            Err(e) => eprintln!(
                "STEPSURF {spec}: error {e} in {:.1} s",
                t.elapsed().as_secs_f64()
            ),
        }
    }
}
