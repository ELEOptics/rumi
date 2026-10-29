//! Plan #1208 O5: the gap fixture read healed meshes watertight, with OCCT's area and volume.
//!
//! oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/gap.mass.json`, ADR-0004); property the
//! surface checks

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_HEAL, MESH_OCCT_REL};
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Check, Validate};
use serde_json::Value;

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
fn healed_gap_fixture_meshes_watertight() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let bytes = std::fs::read(dir.join("gap.step")).unwrap();
    let healed = rumi_step::read_healed(&bytes, IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks)
        .unwrap_or_else(|e| panic!("{e}"));
    let mass: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("gap.mass.json")).unwrap()).unwrap();
    let want = &mass["volumes"][0];
    let (want_area, want_volume) = (
        want["area"].as_f64().expect("area"),
        want["volume"].as_f64().expect("volume"),
    );
    assert_eq!(healed.model.solids.len(), 1);
    let brep = &healed.model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    let m = mesh(brep, solid, &Params::default()).unwrap_or_else(|e| panic!("{e}"));
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    assert_eq!(report.ran(), Check::SURFACE);

    let (mut area, mut volume) = (0.0, 0.0);
    for tri in m.boundary.values().flatten() {
        let p = tri.map(|i| {
            [
                m.nodes[i].x.value(),
                m.nodes[i].y.value(),
                m.nodes[i].z.value(),
            ]
        });
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        area += 0.5 * dot(n, n).sqrt();
        volume += dot(p[0], cross(p[1], p[2])) / 6.0;
    }
    eprintln!(
        "gap mesh: {} nodes, {} triangles, area {area} vs OCCT {want_area}, volume {volume} vs OCCT {want_volume}",
        m.nodes.len(),
        m.boundary.values().map(Vec::len).sum::<usize>()
    );
    let rel = MESH_OCCT_REL.ratio().value();
    assert!(
        (area - want_area).abs() <= rel * want_area,
        "area {area} vs OCCT {want_area}"
    );
    assert!(
        (volume - want_volume).abs() <= rel * want_volume.abs().max(1.0),
        "volume {volume} vs OCCT {want_volume}"
    );
}
