//! SCRATCH (#3325 follow-up): a STEP meshed as the scorer meshes it, from `SCRATCH_ASPECT` = "path,size" (mm), then the
//! tets `rumi_validate::inspect` gives the smallest aspect ratio, each with its four nodes and independent readings:
//! the orientation determinant from each corner, the six dihedrals by projection across each edge, and the aspect
//! 3 r_in / R with R from the opposite-edge products. Also counts the tets whose two readings disagree.
// oracle: measurement a printout of the run, asserting nothing
use rumi_core::Length;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_validate::BrepChecks;

type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}

/// The dihedral at edge (i, j): the angle between k and l projected on the plane across the edge.
fn dihedral(p: &[V; 4], i: usize, j: usize) -> f64 {
    let [k, l] = {
        let mut o = (0..4).filter(|&x| x != i && x != j);
        [o.next().unwrap(), o.next().unwrap()]
    };
    let e = sub(p[j], p[i]);
    let ee = dot(e, e);
    let perp = |q: V| {
        let v = sub(q, p[i]);
        let s = dot(v, e) / ee;
        [v[0] - s * e[0], v[1] - s * e[1], v[2] - s * e[2]]
    };
    let (a, b) = (perp(p[k]), perp(p[l]));
    (dot(a, b) / (len(a) * len(b))).clamp(-1.0, 1.0).acos()
}

/// 3 r_in / R with R = sqrt(product) / (24 V) from the products of opposite edges, r_in = 3 V / S.
fn aspect(p: &[V; 4]) -> (f64, f64, f64, f64) {
    let d = |i: usize, j: usize| len(sub(p[i], p[j]));
    let vol = dot(sub(p[1], p[0]), cross(sub(p[2], p[0]), sub(p[3], p[0]))).abs() / 6.0;
    let area = |i: usize, j: usize, k: usize| len(cross(sub(p[j], p[i]), sub(p[k], p[i]))) / 2.0;
    let s = area(1, 2, 3) + area(0, 2, 3) + area(0, 1, 3) + area(0, 1, 2);
    let (a, b, c) = (d(0, 1) * d(2, 3), d(0, 2) * d(1, 3), d(0, 3) * d(1, 2));
    let prod = (a + b + c) * (a + b - c) * (a - b + c) * (-a + b + c);
    let r = prod.max(0.0).sqrt() / (24.0 * vol);
    let r_in = 3.0 * vol / s;
    (3.0 * r_in / r, vol, r, r_in)
}

#[test]
fn scratch_aspect() {
    let Ok(spec) = std::env::var("SCRATCH_ASPECT") else {
        return;
    };
    let (path, size) = spec.rsplit_once(',').unwrap();
    let bytes = std::fs::read(path).unwrap();
    let step = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
    let spec_ = rumi_mesh_inhouse::Spec {
        max_edge: Length::new(size.parse().unwrap()),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let t = std::time::Instant::now();
    let mesh = match rumi_mesh_inhouse::mesh_solids(&step, &spec_) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("ASPECT error {e}");
            return;
        }
    };
    let (outcome, q) = rumi_mesh_score::judge(&mesh);
    eprintln!(
        "ASPECT meshed in {:.1} s: {} tets; judge: {outcome:?}, min dihedral {:.4} deg, max aspect {:?}",
        t.elapsed().as_secs_f64(),
        mesh.tets.len(),
        q.min_dihedral.value().to_degrees(),
        q.max_aspect.map(|r| r.value())
    );
    let ins = rumi_validate::inspect(&mesh);
    eprintln!(
        "ASPECT inspect kept {} of {} tets",
        ins.tets().len(),
        mesh.tets.len()
    );
    let at = |i: usize| {
        let n = mesh.nodes[i];
        [n.x.value(), n.y.value(), n.z.value()]
    };
    let mut worst: Vec<_> = ins.tets().to_vec();
    worst.sort_by(|a, b| a.aspect_ratio.value().total_cmp(&b.aspect_ratio.value()));
    let disagree = ins
        .tets()
        .iter()
        .filter(|t| t.aspect_ratio.value() < 1e-6 && t.min_dihedral.radians().to_degrees() > 1.0)
        .count();
    eprintln!("ASPECT tets with inspect aspect under 1e-6 and min dihedral over 1 deg: {disagree}");
    for t in worst.iter().take(5) {
        let ids = mesh.tets[t.tet];
        let p = ids.map(at);
        eprintln!(
            "ASPECT tet {} nodes {ids:?}: inspect aspect {:e}, min {:.4} max {:.4} deg",
            t.tet,
            t.aspect_ratio.value(),
            t.min_dihedral.radians().to_degrees(),
            t.max_dihedral.radians().to_degrees()
        );
        for (k, x) in p.iter().enumerate() {
            eprintln!(
                "ASPECT   node {}: ({:e}, {:e}, {:e})",
                ids[k], x[0], x[1], x[2]
            );
        }
        let dets: Vec<f64> = (0..4)
            .map(|o| {
                let r: Vec<usize> = (0..4).map(|k| (o + k) % 4).collect();
                let sign = if o % 2 == 1 { -1.0 } else { 1.0 };
                sign * dot(
                    sub(p[r[1]], p[r[0]]),
                    cross(sub(p[r[2]], p[r[0]]), sub(p[r[3]], p[r[0]])),
                )
            })
            .collect();
        let edges: Vec<f64> = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
            .iter()
            .map(|&(i, j)| len(sub(p[i], p[j])))
            .collect();
        let dih: Vec<f64> = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
            .iter()
            .map(|&(i, j)| dihedral(&p, i, j).to_degrees())
            .collect();
        let (asp, vol, r, r_in) = aspect(&p);
        eprintln!("ASPECT   det from each corner {dets:?}; edges {edges:.6?}");
        eprintln!(
            "ASPECT   independent: volume {vol:e}, R {r:e}, r_in {r_in:e}, aspect {asp:e}; dihedrals {dih:.4?}"
        );
    }
}
