//! Row graded-size (ADR-0083, CR #3370): the user's oracle (2026-12-17, "Split it, 15% bar"): nist stc_08 ap242-e3's
//! refined mesh (the frozen driver's output, before `improve`) has under 15% of its tets with a minimum dihedral under
//! 25 degrees (`IMPROVE_INSERT_BELOW`), graded at `GRADE_SLOPE` (the user's "0.35", 2026-12-17).
//!
//! oracle: user the 15% bar (2026-12-17); fixture the fetched corpus (ADR-0034, `fixtures/corpus.toml`), NIST MBE PMI
//! test files, published for use without any restrictions; the size, 19.301101028289303 mm, is the fetched tier's
//! (0.05 times the bounding box's diagonal, `rumi-mesh-score one step ... 0.05`)

use std::path::PathBuf;

use rumi_core::tolerance::{
    GRADE_SLOPE, IMPORT_BOOLEAN, IMPROVE_INSERT_BELOW, RESTORE_SPLIT_ROUNDS,
};
use rumi_core::units::Length;
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Spec, solid_surfaces};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, recover_split, refine_frozen_graded};
use rumi_validate::BrepChecks;

/// The fraction of `m`'s tets whose smallest dihedral angle is under `below` radians.
fn fraction_under(m: &VolumeMesh, below: f64) -> f64 {
    let p = |v: usize| {
        let q = &m.nodes[v];
        [q.x.value(), q.y.value(), q.z.value()]
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let bad = m
        .tets
        .iter()
        .filter(|t| {
            let q = t.map(p);
            [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
                .iter()
                .any(|&(i, j)| {
                    let o: Vec<usize> = (0..4).filter(|&k| k != i && k != j).collect();
                    let e = sub(q[j], q[i]);
                    let n1 = cross(e, sub(q[o[0]], q[i]));
                    let n2 = cross(e, sub(q[o[1]], q[i]));
                    let c = dot(n1, n2) / (dot(n1, n1).sqrt() * dot(n2, n2).sqrt());
                    c.clamp(-1.0, 1.0).acos() < below
                })
        })
        .count();
    bad as f64 / m.tets.len() as f64
}

/// Given nist stc_08 ap242-e3 at the fetched tier's size; when its surface is recovered with the split rounds and
/// refined frozen, graded, as the in-house mesher does (`volume_of`: sqrt(2) h, 100 nodes per surface node); then
/// under 15% of the refined tets have a dihedral under 25 degrees. Measured: 14.71% at 875,296 nodes (36.67% ungraded,
/// 15.58% at a slope of 0.5; ADR-0083's ladder, on 4b20f5f2, before B1's chord).
#[test]
#[ignore = "#3343: under B1's chord (#3325) stc_08 is refused in recover_split before the frozen driver, so the bar cannot be read on this stack; and #3370: fetched tier, run by hand (ADR-0034): from the repo root, RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-mesh-inhouse --test graded_stc08 -- --ignored --nocapture, about 8 CPU min"]
fn stc_08_refined_mesh_has_under_15_percent_of_tets_under_25_degrees() {
    let dir = PathBuf::from(
        std::env::var("RUMI_CORPUS").expect("RUMI_CORPUS: the fetched nist directory"),
    );
    let bytes =
        std::fs::read(dir.join("nist_stc_08_asme1_ap242-e3.stp")).expect("the fetched stc_08");
    let step = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("reads");
    let max_edge = Length::new(19.301101028289303);
    let spec = Spec {
        max_edge,
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let surfaces = solid_surfaces(&step, &spec).expect("sized surfaces");
    for (k, surface) in surfaces.iter().enumerate() {
        let recovered = recover_split(surface, &[], RESTORE_SPLIT_ROUNDS).expect("recovers");
        let bound = Length::new(max_edge.value() * std::f64::consts::SQRT_2);
        let frozen = refine_frozen_graded(
            &recovered,
            DEFAULT_RADIUS_EDGE,
            bound,
            GRADE_SLOPE,
            surface.nodes.len() * 100,
        )
        .expect("refines");
        let m = &frozen.refined.mesh;
        let f = fraction_under(m, IMPROVE_INSERT_BELOW.radians());
        println!(
            "solid {k}: {} nodes, {} tets, {:.2}% under 25 degrees",
            m.nodes.len(),
            m.tets.len(),
            100.0 * f
        );
        assert!(
            f < 0.15,
            "solid {k}: {:.2}% of the refined tets are under 25 degrees, the bar is 15%",
            100.0 * f
        );
    }
}
