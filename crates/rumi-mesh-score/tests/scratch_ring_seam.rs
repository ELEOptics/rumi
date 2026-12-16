//! SCRATCH (#3296): one ring (a bore and an outer cylinder, two circle loops each) meshed at a size, from
//! `SCRATCH_RING` = "inner,outer,length,size" in mm. Run under `ulimit -t` with `RUMI_FACE_LOG` set.
//! The seam-runaway prototypes in mesh-surf's `refine` are switched on by `RUMI_SEAM_WRAP` (A), `RUMI_SEAM_ENC` (A2),
//! `RUMI_SEAM_B` (B), `RUMI_SEAM_FLOOR` (F), `RUMI_SEAM_GUARD` (C) and `RUMI_SEAM_SNAP` (G,
//! a placed point within `COINCIDENT` of the cut is on it; with B, the candidate), and `RUMI_SEAM_V2` (B and G on
//! every two-use piece: the cut or a seam edge). `RUMI_SCRATCH_CHORD` (mm) replaces mesh-surf's default chord, `RUMI_CHORD_MID` splits a chord-bad triangle at its most-sagging side (C1) and `RUMI_CHORD_PER_SIZE` = k makes a sized chord max(chord, k * size) (B1; #3325). `RUMI_FACE_LOG` also prints the angle loop's count per pass, and `RUMI_ANGLE_RELOCATE`, `RUMI_ANGLE_REQUEUE` and `RUMI_ANGLE_PATIENCE` switch its candidates (#3332).
// oracle: measurement a printout of the run, asserting nothing
use rumi_core::Length;
use rumi_validate::BrepChecks;

#[test]
fn scratch_ring_seam() {
    let Ok(spec) = std::env::var("SCRATCH_RING") else {
        return;
    };
    let v: Vec<f64> = spec.split(',').map(|x| x.parse().unwrap()).collect();
    let ring = rumi_parts::Ring {
        name: "ring".into(),
        frame: rumi_parts::axis_frame(),
        inner_radius: Length::new(v[0]),
        outer_radius: Length::new(v[1]),
        length: Length::new(v[2]),
    };
    let part = rumi_parts::PartSpec::Spacer(ring)
        .build(BrepChecks)
        .unwrap();
    for id in part.face_ids() {
        eprintln!("RING face {} tag {:?}", id.index(), part.brep.face(id).tag);
    }
    let t = std::time::Instant::now();
    let r = rumi_mesh_inhouse::mesh_parts(&[part], Length::new(v[3]));
    eprintln!(
        "RING {spec}: {} in {:.1} s",
        match &r {
            Ok(m) => format!("meshed, {} nodes", m.nodes.len()),
            Err(e) => format!("error {e}"),
        },
        t.elapsed().as_secs_f64()
    );
}
