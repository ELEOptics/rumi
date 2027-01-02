//! R13 (roadmap row `export-fields`): the field export's optional keys (ADR-0062) on top of ADR-0018's
//! version 1: stress at face nodes, each face's region, per region its peak tensile stress and, on request,
//! its nodes, cells, temperature, displacement and stress.
//!
//! oracle: property the export round-trips every field (text → `FullExport` → text is the identity, and every
//! value written is the value given), and a version 1 reader still reads it: `rumi_mesh::FieldExport`, the
//! type ADR-0018's schema was generated from and which this row leaves untouched, parses every export and
//! finds the version 1 fields unchanged; with no detail asked, the text is `write_export`'s byte for byte.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{Force, Length, Point3, Stress, Temperature};
use rumi_mesh::{
    ExportDetail, ExportFields, FieldExport, FullExport, SupportForce, SupportKind, VolumeMesh,
    write_export, write_export_fields,
};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// A deterministic value in [-1, 1) from a counter: a 64-bit LCG (Knuth's MMIX constants), so each case is
/// reproducible with no dependency. Each value is a multiple of 1/256 and the cases scale it by small
/// integers and powers of two only, so every number has a short exact decimal form: serde_json's default
/// float parse is not exact on long ones (`11-quirks.md`, 2026-12-01), and this test compares exactly.
struct Values(u64);

impl Values {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 55) as f64 / 256.0 - 1.0
    }
}

/// Two tets sharing face (1, 2, 3), one per region, with two tagged boundary faces: `opt:0` on `glass` and
/// `gmsh:7` on `metal`. With `quadratic`, a Tet10 mesh: one mid-edge node per edge.
fn two_region_mesh(quadratic: bool) -> VolumeMesh {
    let mut mesh = VolumeMesh {
        nodes: vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
            p(1.0, 1.0, 1.0),
        ],
        tets: vec![[0, 1, 2, 3], [1, 2, 3, 4]],
        regions: vec!["glass".into(), "metal".into()],
        boundary: BTreeMap::from([
            ("opt:0".to_string(), vec![[0, 2, 1]]),
            ("gmsh:7".to_string(), vec![[1, 2, 4], [2, 3, 4]]),
        ]),
        ..Default::default()
    };
    if quadratic {
        // Mid-edge nodes in VTK_QUADRATIC_TETRA order (edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3), shared edges once.
        let mut mid_of: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let tets = mesh.tets.clone();
        for t in &tets {
            let mut mids = [0; 6];
            for (k, (a, b)) in [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)]
                .into_iter()
                .enumerate()
            {
                let key = (t[a].min(t[b]), t[a].max(t[b]));
                mids[k] = *mid_of.entry(key).or_insert_with(|| {
                    let (pa, pb) = (mesh.nodes[key.0], mesh.nodes[key.1]);
                    mesh.nodes.push(p(
                        (pa.x.value() + pb.x.value()) / 2.0,
                        (pa.y.value() + pb.y.value()) / 2.0,
                        (pa.z.value() + pb.z.value()) / 2.0,
                    ));
                    mesh.nodes.len() - 1
                });
            }
            mesh.tet_mids.push(mids);
        }
    }
    mesh
}

/// Per-region nodal stress in `rumi_fem::nodal_stress`'s shape: every node of the region's tets, ascending.
fn stress_of(
    mesh: &VolumeMesh,
    values: &mut Values,
) -> BTreeMap<String, Vec<(usize, [Stress; 6])>> {
    let mut out: BTreeMap<String, Vec<(usize, [Stress; 6])>> = BTreeMap::new();
    for (k, (t, region)) in mesh.tets.iter().zip(&mesh.regions).enumerate() {
        let mut nodes: Vec<usize> = t.to_vec();
        if let Some(mids) = mesh.tet_mids.get(k) {
            nodes.extend(mids);
        }
        nodes.sort_unstable();
        let entry = out.entry(region.clone()).or_default();
        for n in nodes {
            entry.push((n, [(); 6].map(|_| Stress::new(1e6 * values.next()))));
        }
    }
    out
}

struct Case {
    mesh: VolumeMesh,
    t: Vec<Temperature>,
    u: Vec<[Length; 3]>,
    stress: BTreeMap<String, Vec<(usize, [Stress; 6])>>,
    peak: BTreeMap<String, (usize, Stress)>,
    reactions: Vec<SupportForce>,
}

fn case(seed: u64, quadratic: bool) -> Case {
    let mut values = Values(seed);
    let mesh = two_region_mesh(quadratic);
    let n = mesh.nodes.len();
    let t = (0..n)
        .map(|_| Temperature::new(300.0 + 20.0 * values.next()))
        .collect();
    let u = (0..n)
        .map(|_| [(); 3].map(|_| Length::new(values.next() / 16.0)))
        .collect();
    let stress = stress_of(&mesh, &mut values);
    let peak = stress
        .iter()
        .map(|(region, nodes)| {
            (
                region.clone(),
                (nodes[0].0, Stress::new(2e6 * values.next())),
            )
        })
        .collect();
    // A roller and two mounts, each with its own force.
    let reactions = [
        (SupportKind::Roller, 0),
        (SupportKind::Mount, 0),
        (SupportKind::Mount, 1),
    ]
    .map(|(kind, index)| SupportForce {
        kind,
        index,
        force: [(); 3].map(|_| Force::new(64.0 * values.next())),
    })
    .to_vec();
    Case {
        mesh,
        t,
        u,
        stress,
        peak,
        reactions,
    }
}

fn fields<'a>(c: &'a Case, thermal: bool, detail: ExportDetail) -> ExportFields<'a> {
    ExportFields {
        temperature: Some(&c.t),
        displacement: (!thermal).then_some(c.u.as_slice()),
        stress: (!thermal).then_some(&c.stress),
        peak_tensile: (!thermal).then_some(&c.peak),
        reactions: if thermal { &[] } else { &c.reactions },
        detail,
    }
}

#[test]
fn every_field_round_trips_and_a_version_1_reader_still_reads_it() {
    for seed in 1..=8u64 {
        for quadratic in [false, true] {
            for thermal in [false, true] {
                for detail in [
                    ExportDetail::Faces,
                    ExportDetail::Stress,
                    ExportDetail::Regions,
                ] {
                    let c = case(seed, quadratic);
                    let label =
                        format!("seed {seed} quadratic {quadratic} thermal {thermal} {detail:?}");
                    let f = fields(&c, thermal, detail);
                    let text = write_export_fields(&c.mesh, "run-b", &["run-a", "mesh-0"], &f);

                    // Text → type → text is the identity: no field is dropped or changed on the way.
                    let full: FullExport =
                        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{label}: {e}"));
                    assert_eq!(
                        serde_json::to_string_pretty(&full).unwrap(),
                        text,
                        "{label}"
                    );

                    // The version 1 reader reads it, and reads what `write_export` alone would have written.
                    let v1: FieldExport =
                        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{label}: {e}"));
                    let displacement = (!thermal).then_some(c.u.as_slice());
                    let base = write_export(
                        &c.mesh,
                        "run-b",
                        &["run-a", "mesh-0"],
                        Some(&c.t),
                        displacement,
                    );
                    let want: FieldExport = serde_json::from_str(&base).unwrap();
                    assert_eq!(v1, want, "{label}: the version 1 fields");
                    if detail == ExportDetail::Faces {
                        assert_eq!(text, base, "{label}: no detail asked, no key added");
                    }

                    // Every value written is the value given.
                    for (tag, face) in &full.faces {
                        let detail_on = detail != ExportDetail::Faces;
                        assert_eq!(face.region.is_some(), detail_on, "{label} {tag}: region");
                        assert_eq!(
                            face.sigma_pa.is_some(),
                            detail_on && !thermal,
                            "{label} {tag}: sigma_Pa"
                        );
                        let Some(region) = &face.region else { continue };
                        let want_region = if tag == "opt:0" { "glass" } else { "metal" };
                        assert_eq!(
                            region, want_region,
                            "{label} {tag}: the region of the face's tet"
                        );
                        if let Some(sigma) = &face.sigma_pa {
                            assert_eq!(sigma.len(), face.nodes.len(), "{label} {tag}");
                            for (n, s) in face.nodes.iter().zip(sigma) {
                                let (_, given) = c.stress[region]
                                    .iter()
                                    .find(|(node, _)| *node as u64 == *n)
                                    .expect("the face's node is a node of its region");
                                assert_eq!(*s, given.map(|v| v.value()), "{label} {tag} node {n}");
                            }
                        }
                    }
                    if detail == ExportDetail::Faces {
                        assert!(full.regions.is_empty(), "{label}: no regions");
                        assert!(full.reactions.is_empty(), "{label}: no reactions");
                        continue;
                    }
                    let given: Vec<(SupportKind, u64, [f64; 3])> = f
                        .reactions
                        .iter()
                        .map(|r| (r.kind, r.index as u64, r.force.map(|c| c.value())))
                        .collect();
                    let written: Vec<(SupportKind, u64, [f64; 3])> = full
                        .reactions
                        .iter()
                        .map(|r| (r.kind, r.index, r.force_n))
                        .collect();
                    assert_eq!(written, given, "{label}: reactions");
                    assert_eq!(
                        full.regions.keys().map(String::as_str).collect::<Vec<_>>(),
                        ["glass", "metal"],
                        "{label}"
                    );
                    for (name, region) in &full.regions {
                        if thermal {
                            assert_eq!(region.peak_tensile_pa, None, "{label} {name}");
                        } else {
                            let (node, peak) = c.peak[name];
                            assert_eq!(
                                region.peak_tensile_pa,
                                Some(peak.value()),
                                "{label} {name}"
                            );
                            assert_eq!(
                                region.peak_tensile_node,
                                Some(node as u64),
                                "{label} {name}"
                            );
                        }
                        if detail != ExportDetail::Regions {
                            assert!(
                                region.nodes.is_none() && region.cells.is_none(),
                                "{label} {name}"
                            );
                            continue;
                        }
                        let nodes = region.nodes.as_ref().expect("nodes");
                        let given: Vec<u64> =
                            c.stress[name].iter().map(|(n, _)| *n as u64).collect();
                        assert_eq!(
                            nodes, &given,
                            "{label} {name}: every node of the region's tets, ascending"
                        );
                        let xyz = region.xyz_mm.as_ref().expect("xyz_mm");
                        let t = region.t_k.as_ref().expect("T_K");
                        for (i, &n) in nodes.iter().enumerate() {
                            let q = c.mesh.nodes[n as usize];
                            assert_eq!(
                                xyz[i],
                                [q.x.value(), q.y.value(), q.z.value()],
                                "{label} {name}"
                            );
                            assert_eq!(t[i], c.t[n as usize].value(), "{label} {name}");
                        }
                        let cells = region.cells.as_ref().expect("cells");
                        let (kind, per_cell) = if quadratic {
                            ("tet10", 10)
                        } else {
                            ("tet4", 4)
                        };
                        assert_eq!(
                            cells.keys().map(String::as_str).collect::<Vec<_>>(),
                            [kind],
                            "{label} {name}"
                        );
                        let k = if name == "glass" { 0 } else { 1 };
                        let mut want_cell: Vec<u64> =
                            c.mesh.tets[k].iter().map(|&n| n as u64).collect();
                        if quadratic {
                            want_cell.extend(c.mesh.tet_mids[k].iter().map(|&n| n as u64));
                        }
                        assert_eq!(want_cell.len(), per_cell);
                        assert_eq!(
                            cells[kind],
                            vec![want_cell],
                            "{label} {name}: corners, then mid-edge nodes"
                        );
                        if thermal {
                            assert!(
                                region.u_mm.is_none() && region.sigma_pa.is_none(),
                                "{label} {name}"
                            );
                        } else {
                            let u = region.u_mm.as_ref().expect("u_mm");
                            let sigma = region.sigma_pa.as_ref().expect("sigma_Pa");
                            for (i, &n) in nodes.iter().enumerate() {
                                assert_eq!(
                                    u[i],
                                    c.u[n as usize].map(|v| v.value()),
                                    "{label} {name}"
                                );
                                assert_eq!(
                                    sigma[i],
                                    c.stress[name][i].1.map(|v| v.value()),
                                    "{label} {name}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn an_export_recorded_before_this_row_reads_with_both_readers() {
    // The mirror's exports were recorded by `write_export` before ADR-0062 (`fixtures/mirror/README.md`).
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mirror/export");
    for name in ["edge-gravity", "free-gradient", "pads", "thermal-gradient"] {
        let text = std::fs::read_to_string(dir.join(format!("{name}.json"))).expect(name);
        let v1: FieldExport = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let full: FullExport =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(full.version, 1, "{name}");
        assert!(
            full.regions.is_empty() && full.reactions.is_empty(),
            "{name}"
        );
        assert_eq!(full.faces.len(), v1.faces.len(), "{name}");
        for (tag, face) in &full.faces {
            let old = &v1.faces[tag];
            assert_eq!(
                (&face.nodes, &face.xyz_mm, &face.t_k, &face.u_mm),
                (&old.nodes, &old.xyz_mm, &old.t_k, &old.u_mm),
                "{name} {tag}"
            );
            assert!(
                face.region.is_none() && face.sigma_pa.is_none(),
                "{name} {tag}"
            );
        }
    }
}

#[test]
fn a_recorded_export_with_the_optional_keys_reads_with_both_readers() {
    // oracle: fixture the exports recorded with ADR-0062's keys (`fixtures/bar/README.md`,
    // `fixtures/mirror/README.md`): the extended reader finds them, and re-serialises the file it read;
    // the version 1 reader reads the same files and finds the faces' version 1 fields.
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    for (name, regions, reactions) in [
        ("bar/export/thermal.regions.json", true, 0),
        ("bar/export/structural.regions.json", true, 4),
        ("mirror/export/pads.stress.json", false, 6),
    ] {
        let text = std::fs::read_to_string(fixtures.join(name)).expect(name);
        let v1: FieldExport = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let full: FullExport =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(full.reactions.len(), reactions, "{name}");
        assert!(!full.regions.is_empty(), "{name}");
        for (region, field) in &full.regions {
            assert_eq!(field.nodes.is_some(), regions, "{name} {region}: nodes");
            assert_eq!(field.cells.is_some(), regions, "{name} {region}: cells");
        }
        for (tag, face) in &full.faces {
            let old = &v1.faces[tag];
            assert_eq!(
                (&face.nodes, &face.xyz_mm, &face.t_k, &face.u_mm),
                (&old.nodes, &old.xyz_mm, &old.t_k, &old.u_mm),
                "{name} {tag}"
            );
            let region = face
                .region
                .as_ref()
                .unwrap_or_else(|| panic!("{name} {tag}: region"));
            assert!(full.regions.contains_key(region), "{name} {tag}: {region}");
        }
        // Nothing the file holds is lost on the way through the type.
        let again: serde_json::Value = serde_json::to_value(&full).expect("serialises");
        let read: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(again, read, "{name}");
    }
}

/// A value in [0, 1) with a full 53-bit mantissa from a counter (the LCG of [`Values`]): almost every one
/// has a 16 or 17 digit decimal form, the kind a JSON parse may not give back exactly.
fn long(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

#[test]
fn every_number_is_written_from_the_value_given() {
    // oracle: property a face and a region of one file give the same text for the same node, and that text
    // is the shortest decimal form of the value given (what `serde_json` writes for an `f64`), for values
    // with long decimal forms: nothing between the caller's value and the file may round it.
    let mut state = 7u64;
    let mut mesh = two_region_mesh(true);
    for node in &mut mesh.nodes {
        *node = p(
            10.0 * long(&mut state),
            10.0 * long(&mut state),
            10.0 * long(&mut state),
        );
    }
    let n = mesh.nodes.len();
    let t: Vec<Temperature> = (0..n)
        .map(|_| Temperature::new(250.0 + 100.0 * long(&mut state)))
        .collect();
    let u: Vec<[Length; 3]> = (0..n)
        .map(|_| [(); 3].map(|_| Length::new(1e-3 * (long(&mut state) - 0.5))))
        .collect();
    let mut stress: BTreeMap<String, Vec<(usize, [Stress; 6])>> = BTreeMap::new();
    for (k, region) in mesh.regions.iter().enumerate() {
        let mut nodes: Vec<usize> = mesh.tets[k]
            .iter()
            .chain(&mesh.tet_mids[k])
            .copied()
            .collect();
        nodes.sort_unstable();
        let list = nodes
            .into_iter()
            .map(|node| {
                (
                    node,
                    [(); 6].map(|_| Stress::new(1e7 * (long(&mut state) - 0.5))),
                )
            })
            .collect();
        stress.insert(region.clone(), list);
    }
    let fields = ExportFields {
        temperature: Some(&t),
        displacement: Some(&u),
        stress: Some(&stress),
        peak_tensile: None,
        reactions: &[],
        detail: ExportDetail::Regions,
    };
    let text = write_export_fields(&mesh, "run-b", &["run-a"], &fields);
    // The text without its white space: each array is then `serde_json::to_string`'s form of its values.
    let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut checked = 0;
    let mut check = |owner: &str, nodes: &[usize], region: &str| {
        let xyz: Vec<[f64; 3]> = nodes
            .iter()
            .map(|&i| {
                let q = mesh.nodes[i];
                [q.x.value(), q.y.value(), q.z.value()]
            })
            .collect();
        let t_k: Vec<f64> = nodes.iter().map(|&i| t[i].value()).collect();
        let u_mm: Vec<[f64; 3]> = nodes.iter().map(|&i| u[i].map(|c| c.value())).collect();
        let sigma: Vec<[f64; 6]> = nodes
            .iter()
            .map(|&i| {
                let list = &stress[region];
                let at = list.binary_search_by_key(&i, |(node, _)| *node).unwrap();
                list[at].1.map(|c| c.value())
            })
            .collect();
        for (key, want) in [
            ("xyz_mm", json(&xyz)),
            ("T_K", json(&t_k)),
            ("u_mm", json(&u_mm)),
            ("sigma_Pa", json(&sigma)),
        ] {
            let needle = format!("\"{key}\":{want}");
            assert!(
                squeezed.contains(&needle),
                "{owner}: {key} is not written from the values given"
            );
            checked += 1;
        }
    };
    for (tag, tris) in &mesh.boundary {
        let mut nodes: Vec<usize> = tris.iter().flatten().copied().collect();
        nodes.sort_unstable();
        nodes.dedup();
        let region = if tag == "opt:0" { "glass" } else { "metal" };
        check(tag, &nodes, region);
    }
    for (k, region) in mesh.regions.iter().enumerate() {
        let mut nodes: Vec<usize> = mesh.tets[k]
            .iter()
            .chain(&mesh.tet_mids[k])
            .copied()
            .collect();
        nodes.sort_unstable();
        check(region, &nodes, region);
    }
    assert_eq!(checked, 16, "two faces and two regions, four fields each");
}

/// `serde_json`'s compact text of `v`: for an `f64`, its shortest decimal form.
fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).expect("numbers serialise")
}

#[test]
fn a_tag_across_two_regions_names_no_region() {
    // oracle: spec ADR-0062: a face's `region` is the region whose elements it bounds; a tag whose triangles
    // bound elements of two regions has none, and no `sigma_Pa` (a region's stress is that region's), while
    // a tag inside one region keeps both.
    let mut mesh = two_region_mesh(false);
    // `mixed`: one triangle of the glass tet (0, 1, 3) and one of the metal tet (1, 3, 4).
    mesh.boundary
        .insert("mixed".to_string(), vec![[0, 1, 3], [1, 3, 4]]);
    let mut values = Values(3);
    let stress = stress_of(&mesh, &mut values);
    let fields = ExportFields {
        temperature: None,
        displacement: None,
        stress: Some(&stress),
        peak_tensile: None,
        reactions: &[],
        detail: ExportDetail::Stress,
    };
    let text = write_export_fields(&mesh, "run-b", &[], &fields);
    let full: FullExport = serde_json::from_str(&text).unwrap();
    let mixed = &full.faces["mixed"];
    assert_eq!(mixed.region, None);
    assert_eq!(mixed.sigma_pa, None);
    assert_eq!(mixed.nodes, [0, 1, 3, 4]);
    let glass = &full.faces["opt:0"];
    assert_eq!(glass.region.as_deref(), Some("glass"));
    assert_eq!(glass.sigma_pa.as_ref().map(Vec::len), Some(3));
    // `gmsh:7`'s two triangles are both the metal tet's.
    let metal = &full.faces["gmsh:7"];
    assert_eq!(metal.region.as_deref(), Some("metal"));
    assert_eq!(metal.sigma_pa.as_ref().map(Vec::len), Some(4));
}
