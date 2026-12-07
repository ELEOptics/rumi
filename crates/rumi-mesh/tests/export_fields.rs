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

use rumi_core::{Length, Point3, Stress, Temperature};
use rumi_mesh::{
    ExportDetail, ExportFields, FieldExport, FullExport, VolumeMesh, write_export,
    write_export_fields,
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
    Case {
        mesh,
        t,
        u,
        stress,
        peak,
    }
}

fn fields<'a>(c: &'a Case, thermal: bool, detail: ExportDetail) -> ExportFields<'a> {
    ExportFields {
        temperature: Some(&c.t),
        displacement: (!thermal).then_some(c.u.as_slice()),
        stress: (!thermal).then_some(&c.stress),
        peak_tensile: (!thermal).then_some(&c.peak),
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
                        continue;
                    }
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
