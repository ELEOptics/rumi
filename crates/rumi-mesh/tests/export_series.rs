//! Spec E5-06 item 7: a transient run's `export_series.json`.
//!
//! oracle: property spec E5-06 item 7: a hand tet mesh with `opt:0` and one other tag, exact-decimal
//! temperatures at two times; for each time and tag, `nodes` and `xyz_mm` equal `write_export`'s and
//! `T_K_series[i]` equals its `T_K` bit for bit; text to `ExportSeries` to text is the identity; the text
//! equals the committed `tests/export_series.json` byte for byte.

use std::collections::BTreeMap;

use rumi_core::{Length, Point3, Temperature, Time};
use rumi_mesh::{ExportSeries, FieldExport, VolumeMesh, write_export, write_export_series};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// Two tets sharing face (1, 2, 3) with two tagged boundary faces.
fn mesh() -> VolumeMesh {
    VolumeMesh {
        nodes: vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
            p(1.0, 1.0, 1.0),
        ],
        tets: vec![[0, 1, 2, 3], [1, 2, 3, 4]],
        regions: vec!["block".into(), "block".into()],
        boundary: BTreeMap::from([
            ("opt:0".to_string(), vec![[0, 2, 1]]),
            ("gmsh:7".to_string(), vec![[1, 2, 4], [2, 3, 4]]),
        ]),
        ..Default::default()
    }
}

/// Short exact decimals (multiples of 1/256), so the text round-trips exactly (`11-quirks.md`, 2026-12-01).
fn field(time: usize, n: usize) -> Vec<Temperature> {
    (0..n)
        .map(|k| Temperature::new(293.0 + ((k * 37 + time * 101) % 512) as f64 / 256.0))
        .collect()
}

#[test]
#[ignore = "#3201: unskipped once the fixture (#3200) is committed"]
fn time_series_round_trips_every_output_time() {
    let mesh = mesh();
    let times = [Time::new(5.0), Time::new(20.0)];
    let owned: Vec<Vec<Temperature>> = (0..2).map(|i| field(i, mesh.nodes.len())).collect();
    let fields: Vec<&[Temperature]> = owned.iter().map(Vec::as_slice).collect();
    let text = write_export_series(&mesh, "run-t", &["run-mesh"], &times, &fields);

    let series: ExportSeries = serde_json::from_str(&text).expect("ExportSeries parses");
    assert_eq!(
        serde_json::to_string_pretty(&series).expect("serialises"),
        text
    );
    assert_eq!(series.times_s, [5.0, 20.0]);
    assert!(series.faces.contains_key("opt:0"));
    for (i, f) in fields.iter().enumerate() {
        let at: FieldExport =
            serde_json::from_str(&write_export(&mesh, "run-t", &["run-mesh"], Some(f), None))
                .expect("FieldExport parses");
        assert_eq!(series.faces.len(), at.faces.len());
        for (tag, face) in &series.faces {
            let one = &at.faces[tag];
            assert_eq!(face.nodes, one.nodes, "{tag}");
            assert_eq!(face.xyz_mm, one.xyz_mm, "{tag}");
            let t = one.t_k.as_ref().expect("T_K");
            let same = face.t_k_series[i]
                .iter()
                .zip(t)
                .all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(
                same && face.t_k_series[i].len() == t.len(),
                "{tag} time {i}"
            );
        }
    }
    let committed = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/export_series.json"
    ))
    .expect("the committed fixture (#3200)");
    assert_eq!(text, committed, "the committed fixture is this text");
}

#[test]
fn the_fixture_is_the_writers_text() {
    let mesh = mesh();
    let times = [Time::new(5.0), Time::new(20.0)];
    let owned: Vec<Vec<Temperature>> = (0..2).map(|i| field(i, mesh.nodes.len())).collect();
    let fields: Vec<&[Temperature]> = owned.iter().map(Vec::as_slice).collect();
    let text = write_export_series(&mesh, "run-t", &["run-mesh"], &times, &fields);
    let committed = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/export_series.json"
    ))
    .expect("the committed fixture (#3200)");
    assert_eq!(text, committed, "the committed fixture is this text");
}
