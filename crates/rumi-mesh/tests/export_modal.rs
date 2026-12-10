//! Roadmap row `modal` (R16, ADR-0066): a modal run's `export.json` adds optional keys to ADR-0018's
//! version 1 (the top-level `modes` and `base_shake`, and per face `mode_shapes`, `u_rms_mm` and
//! `u_mean_rms_mm`) and changes nothing that exists.
//!
//! oracle: property the export round-trips every field (text → `ModalExport` → text is the identity, and
//! every value written is the value given), a version 1 reader (`FieldExport`, ADR-0018) and the extended
//! reader (`FullExport`, ADR-0062) both read it with the version 1 fields `write_export` writes for the
//! same mesh, and the committed schema is `schema_for!(ModalExport)`.

use std::collections::BTreeMap;

use rumi_core::{Acceleration, Frequency, Length, Mass, Point3, Ratio};
use rumi_mesh::{
    FieldExport, FullExport, ModalExport, ModalFields, ShakeFields, VolumeMesh, write_export,
    write_export_modal,
};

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

/// Short exact decimals (multiples of 1/256), so the text round-trips exactly (`11-quirks.md`,
/// 2026-12-01).
fn value(k: usize) -> f64 {
    ((k * 37) % 512) as f64 / 256.0 - 1.0
}

struct Case {
    frequency: Vec<Frequency>,
    participation: Vec<[Ratio; 3]>,
    effective_mass: Vec<[Mass; 3]>,
    shapes: Vec<Vec<[Ratio; 3]>>,
    u_rms: Vec<[Length; 3]>,
    u_mean_rms: BTreeMap<String, [Length; 3]>,
}

fn case(mesh: &VolumeMesh) -> Case {
    let n = mesh.nodes.len();
    let modes = 3;
    Case {
        frequency: (0..modes)
            .map(|i| Frequency::new(100.0 * (i + 1) as f64))
            .collect(),
        participation: (0..modes)
            .map(|i| std::array::from_fn(|c| Ratio::new(value(3 * i + c))))
            .collect(),
        effective_mass: (0..modes)
            .map(|i| std::array::from_fn(|c| Mass::new(value(3 * i + c).powi(2))))
            .collect(),
        shapes: (0..modes)
            .map(|i| {
                (0..n)
                    .map(|k| std::array::from_fn(|c| Ratio::new(value(100 * i + 3 * k + c))))
                    .collect()
            })
            .collect(),
        u_rms: (0..n)
            .map(|k| std::array::from_fn(|c| Length::new(value(7 * k + c).abs() / 64.0)))
            .collect(),
        u_mean_rms: mesh
            .boundary
            .keys()
            .enumerate()
            .map(|(k, tag)| {
                (
                    tag.clone(),
                    std::array::from_fn(|c| Length::new(value(11 * k + c).abs() / 32.0)),
                )
            })
            .collect(),
    }
}

#[test]
fn a_modal_export_round_trips_and_version_1_readers_read_it() {
    let mesh = mesh();
    let c = case(&mesh);
    let shake = ShakeFields {
        direction: [Ratio::new(0.0), Ratio::new(0.0), Ratio::new(1.0)],
        damping: Ratio::new(0.05),
        band: [Frequency::new(20.0), Frequency::new(2000.0)],
        input_rms: Acceleration::new(6.5),
        u_rms: &c.u_rms,
        u_mean_rms: &c.u_mean_rms,
    };
    for with_shake in [false, true] {
        let fields = ModalFields {
            frequency: &c.frequency,
            participation: &c.participation,
            effective_mass: &c.effective_mass,
            shapes: &c.shapes,
            shake: with_shake.then_some(shake),
        };
        let text = write_export_modal(&mesh, "run-m", &["run-mesh"], &fields);

        // The modal reader gets every value given.
        let modal: ModalExport = serde_json::from_str(&text).expect("ModalExport parses");
        assert_eq!(
            serde_json::to_string_pretty(&modal).expect("serialises"),
            text
        );
        assert_eq!(modal.version, 1);
        assert_eq!(modal.modes.len(), 3);
        for (i, m) in modal.modes.iter().enumerate() {
            assert_eq!(m.frequency_hz, c.frequency[i].value());
            assert_eq!(m.participation, c.participation[i].map(Ratio::value));
            assert_eq!(m.effective_mass_kg, c.effective_mass[i].map(Mass::value));
        }
        for (tag, face) in &modal.faces {
            assert_eq!(face.mode_shapes.len(), 3, "{tag}");
            for (i, shape) in face.mode_shapes.iter().enumerate() {
                assert_eq!(shape.len(), face.nodes.len(), "{tag}");
                for (k, &n) in face.nodes.iter().enumerate() {
                    assert_eq!(shape[k], c.shapes[i][n as usize].map(Ratio::value));
                }
            }
            if with_shake {
                let u = face.u_rms_mm.as_ref().expect("u_rms_mm");
                for (k, &n) in face.nodes.iter().enumerate() {
                    assert_eq!(u[k], c.u_rms[n as usize].map(Length::value));
                }
                assert_eq!(
                    face.u_mean_rms_mm,
                    Some(c.u_mean_rms[tag].map(Length::value))
                );
            } else {
                assert_eq!(face.u_rms_mm, None);
                assert_eq!(face.u_mean_rms_mm, None);
            }
        }
        match (&modal.base_shake, with_shake) {
            (Some(b), true) => {
                assert_eq!(b.direction, [0.0, 0.0, 1.0]);
                assert_eq!(b.damping_ratio, 0.05);
                assert_eq!(b.band_hz, [20.0, 2000.0]);
                assert_eq!(b.input_rms_m_s2, 6.5);
            }
            (None, false) => {}
            (b, _) => panic!("base_shake {b:?} with shake {with_shake}"),
        }

        // A version 1 reader and the extended reader read the file, with version 1's fields as
        // `write_export` writes them for the same mesh and no field.
        let plain: FieldExport =
            serde_json::from_str(&write_export(&mesh, "run-m", &["run-mesh"], None, None))
                .expect("plain");
        let v1: FieldExport = serde_json::from_str(&text).expect("FieldExport reads it");
        assert_eq!(v1, plain);
        let full: FullExport = serde_json::from_str(&text).expect("FullExport reads it");
        assert_eq!(full.faces.len(), plain.faces.len());
        for (tag, face) in &full.faces {
            assert_eq!(face.nodes, plain.faces[tag].nodes);
            assert_eq!(face.xyz_mm, plain.faces[tag].xyz_mm);
            assert_eq!(face.u_mm, None);
        }
    }
}

// oracle: spec ADR-0066: the modal export's committed schema is `schema_for!(ModalExport)`.
#[test]
fn committed_modal_schema_matches_type() {
    let committed: serde_json::Value =
        serde_json::from_str(include_str!("../schema/export-modal.schema.json"))
            .expect("committed schema is JSON");
    let generated =
        serde_json::to_value(schemars::schema_for!(ModalExport)).expect("schema serialises");
    assert_eq!(
        generated, committed,
        "regenerate crates/rumi-mesh/schema/export-modal.schema.json from ModalExport (ADR-0066)"
    );
    let version = &generated["properties"]["version"];
    assert_eq!(version["minimum"].as_f64(), Some(1.0), "{version}");
    assert_eq!(version["maximum"].as_f64(), Some(1.0), "{version}");
}
