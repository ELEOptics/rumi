//! The field export, `export.json` (ADR-0018): a run's nodal fields on each boundary face, with the frame and
//! the run's provenance, for phos-core to read with `serde_json` and the committed JSON Schema
//! (`crates/rumi-mesh/schema/export.schema.json`).
//!
//! The types are the wire format: plain numbers with the unit in the key (ADR-0018, Consequences).

use std::collections::BTreeMap;

use rumi_core::{Length, Temperature};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::VolumeMesh;

/// A run's fields on its boundary faces (ADR-0018), written as `export.json` in the run directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldExport {
    /// The export format's version: 1 for ADR-0018. The schema pins it, so a reader validating against
    /// the schema alone rejects any other version.
    #[schemars(range(min = 1, max = 1))]
    #[serde(deserialize_with = "known_version")]
    pub version: u32,
    /// The id of the run that wrote this file (its directory name).
    pub run: String,
    /// The run's upstream chain, nearest first: each run's one upstream run, back to the mesh run.
    pub upstream: Vec<String>,
    /// The frame of `xyz_mm` and `u_mm`: `step`, the root frame of the STEP file the run meshed (`G` for an assembly).
    pub frame: String,
    /// Each boundary face tag (`<region>:<face>` when named, else `gmsh:<id>`; or, from an in-house mesh, `brep:<i>`, `brep:<k>:<i>` or a face's own tag) to its fields.
    pub faces: BTreeMap<String, FaceField>,
}

/// The one `version` this reader knows.
const KNOWN_VERSION: u32 = 1;

/// Deserialises `version`, rejecting any but [`KNOWN_VERSION`] (ADR-0018: a reader rejects a version it does
/// not know), so a reader that parses into the type without the schema still does.
fn known_version<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let v = u32::deserialize(d)?;
    if v == KNOWN_VERSION {
        Ok(v)
    } else {
        Err(serde::de::Error::custom(format!(
            "export.json version {v}; this reader knows {KNOWN_VERSION}"
        )))
    }
}

/// One boundary face's nodes and the run's field values at them, index for index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FaceField {
    /// The face's node ids, ascending: the `id`s of the run's `nodal.json`.
    pub nodes: Vec<u64>,
    /// Each node's coordinates in mm, in `frame`.
    pub xyz_mm: Vec<[f64; 3]>,
    /// Each node's temperature in K; thermal runs only.
    #[serde(rename = "T_K", default, skip_serializing_if = "Option::is_none")]
    pub t_k: Option<Vec<f64>>,
    /// Each node's displacement in mm, in `frame`; structural runs only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_mm: Option<Vec<[f64; 3]>>,
}

/// `export.json` text (ADR-0018) for `mesh`'s boundary faces, written by run `run` whose upstream chain,
/// nearest first, is `upstream`. Each face carries its nodes ascending with their coordinates, nodal
/// `temperature` (`T_K`) and `displacement` (`u_mm`), each when `Some`. The frame is `step`: the mesh's
/// coordinates are the STEP file's.
///
/// # Panics
///
/// When a field's length is not the node count, or when an exported `xyz_mm`, `T_K` or `u_mm` value is
/// not finite (JSON has no NaN or Inf; `serde_json` would write `null`, breaking the schema). The message
/// names the face and field: `export.json: face "glass:top" T_K is NaN`.
pub fn write_export(
    mesh: &VolumeMesh,
    run: &str,
    upstream: &[&str],
    temperature: Option<&[Temperature]>,
    displacement: Option<&[[Length; 3]]>,
) -> String {
    let n = mesh.nodes.len();
    if let Some(t) = temperature {
        assert_eq!(t.len(), n, "one temperature per node");
    }
    if let Some(u) = displacement {
        assert_eq!(u.len(), n, "one displacement per node");
    }
    let faces = mesh
        .boundary
        .iter()
        .map(|(tag, tris)| {
            let mut nodes: Vec<usize> = tris.iter().flatten().copied().collect();
            nodes.sort_unstable();
            nodes.dedup();
            let field = FaceField {
                nodes: nodes.iter().map(|&i| i as u64).collect(),
                xyz_mm: nodes
                    .iter()
                    .map(|&i| {
                        let p = mesh.nodes[i];
                        [p.x.value(), p.y.value(), p.z.value()]
                    })
                    .collect(),
                t_k: temperature.map(|t| nodes.iter().map(|&i| t[i].value()).collect()),
                u_mm: displacement
                    .map(|u| nodes.iter().map(|&i| u[i].map(|c| c.value())).collect()),
            };
            assert_finite(tag, "xyz_mm", field.xyz_mm.iter().flatten());
            if let Some(t) = &field.t_k {
                assert_finite(tag, "T_K", t.iter());
            }
            if let Some(u) = &field.u_mm {
                assert_finite(tag, "u_mm", u.iter().flatten());
            }
            (tag.clone(), field)
        })
        .collect();
    let export = FieldExport {
        version: 1,
        run: run.to_string(),
        upstream: upstream.iter().map(|s| s.to_string()).collect(),
        frame: "step".to_string(),
        faces,
    };
    // Plain structs, string keys and numbers: serialising cannot fail.
    serde_json::to_string_pretty(&export).expect("FieldExport serialises")
}

/// Panics naming `tag` and `field` when a value in `values` is not finite.
fn assert_finite<'a>(tag: &str, field: &str, mut values: impl Iterator<Item = &'a f64>) {
    if let Some(v) = values.find(|v| !v.is_finite()) {
        panic!("export.json: face {tag:?} {field} is {v}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Point3;

    /// The message of a caught panic payload (`String` or `&str`), empty for any other payload.
    fn panic_message(e: Box<dyn std::any::Any + Send>) -> String {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default()
    }

    /// Two tets sharing face 1-2-3; the boundary split into two tags.
    fn two_tets() -> VolumeMesh {
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(1.0, 1.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3], [1, 2, 3, 4]],
            regions: vec!["gmsh:1".into(), "gmsh:1".into()],
            boundary: [
                ("glass:top".to_string(), vec![[3, 2, 4], [1, 3, 4]]),
                (
                    "gmsh:7".to_string(),
                    vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 4]],
                ),
            ]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn two_tet_export_parses_back() {
        let mesh = two_tets();
        let t = [300.0, 301.0, 302.0, 303.0, 304.5].map(Temperature::new);
        let u = [0.0, 0.25, 0.5, 0.75, 1.0].map(|s| [s, -s, 2.0 * s].map(Length::new));
        let text = write_export(&mesh, "run-b", &["run-a", "mesh-0"], Some(&t), Some(&u));
        let got: FieldExport = serde_json::from_str(&text).expect("export.json parses");
        let xyz = |n: usize| {
            let p = mesh.nodes[n];
            [p.x.value(), p.y.value(), p.z.value()]
        };
        let face = |nodes: &[usize]| FaceField {
            nodes: nodes.iter().map(|&n| n as u64).collect(),
            xyz_mm: nodes.iter().map(|&n| xyz(n)).collect(),
            t_k: Some(nodes.iter().map(|&n| t[n].value()).collect()),
            u_mm: Some(nodes.iter().map(|&n| u[n].map(|c| c.value())).collect()),
        };
        let want = FieldExport {
            version: 1,
            run: "run-b".into(),
            upstream: vec!["run-a".into(), "mesh-0".into()],
            frame: "step".into(),
            faces: [
                ("glass:top".to_string(), face(&[1, 2, 3, 4])),
                ("gmsh:7".to_string(), face(&[0, 1, 2, 3, 4])),
            ]
            .into(),
        };
        assert_eq!(got, want);
    }

    #[test]
    fn thermal_export_has_no_u_mm() {
        let mesh = two_tets();
        let t = [300.0; 5].map(Temperature::new);
        let text = write_export(&mesh, "run-t", &["mesh-0"], Some(&t), None);
        let v: serde_json::Value = serde_json::from_str(&text).expect("export.json parses");
        for (tag, face) in v["faces"].as_object().expect("faces") {
            assert!(face.get("u_mm").is_none(), "{tag} has u_mm");
            assert!(face.get("T_K").is_some(), "{tag} has no T_K");
        }
    }

    #[test]
    fn non_finite_value_panics() {
        // oracle: spec ADR-0018 and crates/rumi-mesh/schema/export.schema.json: `T_K` and `u_mm` items
        // are numbers, and JSON has no NaN or Inf.
        let message = |r: std::thread::Result<String>| -> String {
            panic_message(r.expect_err("write_export returned text for a non-finite value"))
        };
        let mesh = two_tets();

        // Node 4 lies on both tags, so either may be named.
        let mut t = [300.0; 5].map(Temperature::new);
        t[4] = Temperature::new(f64::NAN);
        let text = message(std::panic::catch_unwind(|| {
            write_export(&mesh, "run-t", &["mesh-0"], Some(&t), None)
        }));
        assert!(text.contains("T_K"), "{text}");
        assert!(
            text.contains("glass:top") || text.contains("gmsh:7"),
            "{text}"
        );

        // Node 0 lies on `gmsh:7` only.
        let t = [300.0; 5].map(Temperature::new);
        let mut u = [[0.0; 3]; 5].map(|c| c.map(Length::new));
        u[0][2] = Length::new(f64::INFINITY);
        let text = message(std::panic::catch_unwind(|| {
            write_export(&mesh, "run-s", &["run-t"], Some(&t), Some(&u))
        }));
        assert!(text.contains("u_mm"), "{text}");
        assert!(text.contains("gmsh:7"), "{text}");
    }

    #[test]
    fn non_finite_node_coordinate_panics() {
        // oracle: spec ADR-0018 and crates/rumi-mesh/schema/export.schema.json: `xyz_mm` items are
        // numbers, and JSON has no NaN or Inf.
        let mut mesh = two_tets();
        // Node 0 lies on `gmsh:7` only.
        mesh.nodes[0].x = Length::new(f64::NAN);
        let e = std::panic::catch_unwind(|| write_export(&mesh, "run-m", &[], None, None))
            .expect_err("write_export returned text for a non-finite coordinate");
        let text = panic_message(e);
        assert!(text.contains("xyz_mm"), "{text}");
        assert!(text.contains("gmsh:7"), "{text}");
    }

    #[test]
    fn version_2_is_rejected() {
        // oracle: spec ADR-0018: "a reader rejects a version it does not know"; the format's version is 1.
        let doc = |v: u32| {
            format!(
                r#"{{"version": {v}, "run": "r", "upstream": [], "frame": "step", "faces": {{}}}}"#
            )
        };
        let err = serde_json::from_str::<FieldExport>(&doc(2)).expect_err("version 2 parsed");
        let text = err.to_string();
        assert!(
            text.contains("export.json version 2; this reader knows 1"),
            "{text}"
        );
        let ok = serde_json::from_str::<FieldExport>(&doc(1)).expect("version 1 parses");
        assert_eq!(ok.version, 1);
    }

    #[test]
    fn schema_pins_version_1() {
        let schema =
            serde_json::to_value(schemars::schema_for!(FieldExport)).expect("schema serialises");
        let version = &schema["properties"]["version"];
        assert_eq!(version["minimum"].as_f64(), Some(1.0), "{version}");
        assert_eq!(version["maximum"].as_f64(), Some(1.0), "{version}");
    }

    #[test]
    fn committed_schema_matches_type() {
        let committed: serde_json::Value =
            serde_json::from_str(include_str!("../schema/export.schema.json"))
                .expect("committed schema is JSON");
        let generated =
            serde_json::to_value(schemars::schema_for!(FieldExport)).expect("schema serialises");
        assert_eq!(
            generated, committed,
            "regenerate crates/rumi-mesh/schema/export.schema.json from FieldExport (ADR-0018)"
        );
    }
}
