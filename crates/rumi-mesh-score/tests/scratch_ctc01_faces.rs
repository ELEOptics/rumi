//! SCRATCH (#3296): what nist ctc_01 rd's faces 77-80 are: surface kind, loops, trims, edge lengths, extent.
// oracle: measurement a printout of the B-rep, asserting nothing
use rumi_core::Param;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_validate::BrepChecks;

fn len3(c: &impl Fn(f64) -> [f64; 3], a: f64, b: f64) -> f64 {
    let n = 256;
    let mut s = 0.0;
    let mut p = c(a);
    for k in 1..=n {
        let q = c(a + (b - a) * k as f64 / n as f64);
        s += ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt();
        p = q;
    }
    s
}

#[test]
fn scratch_ctc01_faces() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/step/nist/nist_ctc_01_asme1_rd.stp"
    );
    let model = rumi_step::read(&std::fs::read(path).unwrap(), IMPORT_BOOLEAN, BrepChecks).unwrap();
    println!("SCRATCH solids {}", model.solids.len());
    for (si, solid) in model.solids.iter().enumerate() {
        let b = &solid.brep;
        println!("SCRATCH solid {si}: {} faces", b.faces().len());
        let want: Vec<usize> = std::env::var("SCRATCH_FACES")
            .map(|v| v.split(',').map(|x| x.parse().unwrap()).collect())
            .unwrap_or_else(|_| (0..b.faces().len()).collect());
        for (fi, f) in b.faces().iter().enumerate() {
            let s = b.surface(f.surface);
            let ((u0, u1), (v0, v1)) = s.domains();
            let kind = match s.analytic() {
                Some(a) => format!("{a:?}").chars().take(160).collect::<String>(),
                None => format!(
                    "patch degrees {:?} spans {}x{} rational {}",
                    s.degrees(),
                    s.spans().0.len() - 1,
                    s.spans().1.len() - 1,
                    s.is_rational()
                ),
            };
            let trims: usize = f.loops.iter().map(|l| b.loop_(*l).trims.len()).sum();
            let mut lens: Vec<f64> = Vec::new();
            let mut cps = 0usize;
            for l in &f.loops {
                for t in &b.loop_(*l).trims {
                    if let Some(e) = b.trim(*t).edge {
                        let e = b.edge(e);
                        let c = b.curve3d(e.curve);
                        cps += c.control_points().len();
                        let ev = |x: f64| {
                            let p = c.evaluate(Param::new(x)).unwrap();
                            [p.x.value(), p.y.value(), p.z.value()]
                        };
                        lens.push(len3(&ev, e.domain.0.value(), e.domain.1.value()));
                    }
                }
            }
            let total: f64 = lens.iter().sum();
            let (mn, mx) = lens
                .iter()
                .fold((f64::MAX, 0.0f64), |(a, z), &l| (a.min(l), z.max(l)));
            let line = format!(
                "face {fi}: loops {} trims {trims} edge-curve control points {cps}; edges {} total {:.2} mm, shortest {:.4}, longest {:.2}; uv domain [{:.4}, {:.4}] x [{:.4}, {:.4}]; reversed {}; {kind}",
                f.loops.len(),
                lens.len(),
                total,
                mn,
                mx,
                u0.value(),
                u1.value(),
                v0.value(),
                v1.value(),
                f.reversed
            );
            if want.contains(&fi) {
                println!("SCRATCH {line}");
                let sid = b.solid_ids().next().unwrap();
                let id = b
                    .solid(sid)
                    .shells
                    .iter()
                    .flat_map(|sh| b.shell(*sh).faces.iter().copied())
                    .find(|id| id.index() == fi);
                if let Some(id) = id {
                    if let Ok((lo, hi)) = rumi_brep::query::face_bbox(b, id) {
                        println!("SCRATCH   bbox {lo:?} {hi:?}");
                    }
                }
            } else {
                println!("ALL {line}");
            }
        }
    }
}
