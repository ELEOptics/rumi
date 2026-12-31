//! The field export, `export.json` (ADR-0018): a run's nodal fields on each boundary face, with the frame and
//! the run's provenance, for phos-core to read with `serde_json` and the committed JSON Schema
//! (`crates/rumi-mesh/schema/export.schema.json`).
//!
//! The types are the wire format: plain numbers with the unit in the key (ADR-0018, Consequences).

use std::collections::BTreeMap;

use rumi_core::{Acceleration, Force, Frequency, Length, Mass, Ratio, Stress, Temperature, Time};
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
/// When a field's length is not the node count, or when an exported `xyz_mm`, `T_K` or `u_mm` value is not finite (JSON has no NaN or Inf; `serde_json` would write `null`, breaking the schema). The message
/// names the face and field: `export.json: face "glass:top" T_K is NaN`.
pub fn write_export(
    mesh: &VolumeMesh,
    run: &str,
    upstream: &[&str],
    temperature: Option<&[Temperature]>,
    displacement: Option<&[[Length; 3]]>,
) -> String {
    let export = build_export(mesh, run, upstream, temperature, displacement);
    // Plain structs, string keys and numbers: serialising cannot fail.
    serde_json::to_string_pretty(&export).expect("FieldExport serialises")
}

/// The version 1 export as a value: what [`write_export`] serialises and [`write_export_fields`] extends,
/// so both write each face's numbers from the same `f64`s. Panics as [`write_export`] does.
fn build_export(
    mesh: &VolumeMesh,
    run: &str,
    upstream: &[&str],
    temperature: Option<&[Temperature]>,
    displacement: Option<&[[Length; 3]]>,
) -> FieldExport {
    let n = mesh.nodes.len();
    if let Some(t) = temperature {
        assert_eq!(t.len(), n, "one temperature per node");
    }
    if let Some(u) = displacement {
        assert_eq!(u.len(), n, "one displacement per node");
    }
    let faces = mesh
        .face_tags()
        .into_iter()
        .map(|tag| {
            let nodes = mesh.face_nodes(tag, false);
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
            (tag.to_string(), field)
        })
        .collect();
    FieldExport {
        version: 1,
        run: run.to_string(),
        upstream: upstream.iter().map(|s| s.to_string()).collect(),
        frame: "step".to_string(),
        faces,
    }
}

/// What a run adds to the version 1 export (ADR-0062). Every addition is a new optional key: a version 1
/// reader ([`FieldExport`]) reads all three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportDetail {
    /// ADR-0018's version 1 and nothing else: the text [`write_export`] writes.
    #[default]
    Faces,
    /// Also each face's `region` and, for a structural run, `T_K` (the temperature the run read) and
    /// `sigma_Pa` at its nodes, each region's `peak_tensile_Pa` and `peak_tensile_node`, and the
    /// `reactions`: the force each roller and mount applies to the body.
    Stress,
    /// Also each region's `nodes`, `xyz_mm`, `cells` and its fields at those nodes.
    Regions,
}

/// Per-region stress at nodes, in the shape `rumi_fem::stress_at_nodes` returns: region → `(node, σ)` for every node of
/// that region's cells, ascending by node; σ is Voigt `[xx, yy, zz, xy, yz, zx]`.
pub type RegionStress = BTreeMap<String, Vec<(usize, [Stress; 6])>>;

/// The fields [`write_export_fields`] writes, each indexed like `mesh.nodes` unless said otherwise.
#[derive(Debug, Clone, Copy)]
pub struct ExportFields<'a> {
    /// Nodal temperature (`T_K`).
    pub temperature: Option<&'a [Temperature]>,
    /// Nodal displacement (`u_mm`); structural runs.
    pub displacement: Option<&'a [[Length; 3]]>,
    /// Per-region nodal stress (`sigma_Pa`); structural runs. Read from [`ExportDetail::Stress`] up.
    pub stress: Option<&'a RegionStress>,
    /// Per region, the node with the largest principal stress and that stress (`peak_tensile_node`,
    /// `peak_tensile_Pa`); structural runs. Read from [`ExportDetail::Stress`] up.
    pub peak_tensile: Option<&'a BTreeMap<String, (usize, Stress)>>,
    /// The force each roller and mount applies to the body (`reactions`); structural runs. Read from
    /// [`ExportDetail::Stress`] up.
    pub reactions: &'a [SupportForce],
    /// How much to write.
    pub detail: ExportDetail,
}

/// Which list of a structural request a support is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SupportKind {
    /// A roller: a plane's faces held along one axis.
    Roller,
    /// A mount (ADR-0019): a face or a point with given displacement components.
    Mount,
}

/// The force one roller or mount applies to the body: the sum, over the displacement components it
/// holds, of the reaction there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SupportForce {
    /// The list it is in.
    pub kind: SupportKind,
    /// Its index in that list.
    pub index: usize,
    /// The force `[x, y, z]`, in the frame of the mesh.
    pub force: [Force; 3],
}

/// [`FieldExport`] with ADR-0062's optional keys: what [`write_export_fields`] writes and a reader of the
/// extended form parses. `version` stays 1; a file with none of the optional keys is a plain ADR-0018 file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FullExport {
    /// The export format's version: 1 (ADR-0018; ADR-0062 adds keys, not a version).
    #[schemars(range(min = 1, max = 1))]
    #[serde(deserialize_with = "known_version")]
    pub version: u32,
    /// The id of the run that wrote this file (its directory name).
    pub run: String,
    /// The run's upstream chain, nearest first, back to the mesh run.
    pub upstream: Vec<String>,
    /// The frame of every coordinate and displacement: `step`.
    pub frame: String,
    /// Each boundary face tag to its fields.
    pub faces: BTreeMap<String, FullFace>,
    /// Each region name to its summary and, on request, its fields. Absent from a plain version 1 file.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub regions: BTreeMap<String, RegionField>,
    /// The force each roller and each mount of the request applies to the body; structural runs. Absent
    /// from a plain version 1 file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<SupportReaction>,
}

/// [`FaceField`] with ADR-0062's optional keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FullFace {
    /// The face's node ids, ascending: the `id`s of the run's `nodal.json`.
    pub nodes: Vec<u64>,
    /// Each node's coordinates in mm, in `frame`.
    pub xyz_mm: Vec<[f64; 3]>,
    /// Each node's temperature in K: a thermal run's result, or the temperature a structural run read
    /// (structural runs write it from `stress` up).
    #[serde(rename = "T_K", default, skip_serializing_if = "Option::is_none")]
    pub t_k: Option<Vec<f64>>,
    /// Each node's displacement in mm, in `frame`; structural runs only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_mm: Option<Vec<[f64; 3]>>,
    /// The region whose elements the face bounds (a key of `regions`). Absent when the face's triangles
    /// bound elements of more than one region (a tag on a bonded interface), and `sigma_Pa` with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// Each node's stress in Pa, Voigt `[xx, yy, zz, xy, yz, zx]` in `frame`: the stress of the
    /// face's region at the node (each of that region's tets' stress evaluated at the node itself and each of its
    /// hexes' and wedges' centroid stress, their volume-weighted mean); structural runs only.
    #[serde(rename = "sigma_Pa", default, skip_serializing_if = "Option::is_none")]
    pub sigma_pa: Option<Vec<[f64; 6]>>,
}

/// One region's summary and, with [`ExportDetail::Regions`], its nodes, cells and fields, index for index
/// with `nodes`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
pub struct RegionField {
    /// The largest principal stress over the region's nodes, in Pa (negative when the whole region is in
    /// compression); structural runs only.
    #[serde(
        rename = "peak_tensile_Pa",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub peak_tensile_pa: Option<f64>,
    /// The node `peak_tensile_Pa` is at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_tensile_node: Option<u64>,
    /// The region's node ids, ascending: every node of its cells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodes: Option<Vec<u64>>,
    /// Each node's coordinates in mm, in `frame`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xyz_mm: Option<Vec<[f64; 3]>>,
    /// The region's cells by kind, each cell its node ids in VTK order: `tet4` (4 corners), `tet10` (4
    /// corners, then the mid-edge nodes of edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3), `hex8` (8 nodes, VTK_HEXAHEDRON),
    /// `wedge6` (6 nodes, VTK_WEDGE) or `pyramid5` (5 nodes, VTK_PYRAMID). A later cell kind is a new key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<BTreeMap<String, Vec<Vec<u64>>>>,
    /// Each node's temperature in K.
    #[serde(rename = "T_K", default, skip_serializing_if = "Option::is_none")]
    pub t_k: Option<Vec<f64>>,
    /// Each node's displacement in mm, in `frame`; structural runs only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_mm: Option<Vec<[f64; 3]>>,
    /// Each node's stress in Pa, Voigt `[xx, yy, zz, xy, yz, zx]`: this region's stress at the node (as a
    /// face's `sigma_Pa`), so a node on a bonded interface has one value in each region; structural runs only.
    #[serde(rename = "sigma_Pa", default, skip_serializing_if = "Option::is_none")]
    pub sigma_pa: Option<Vec<[f64; 6]>>,
}

/// The force one roller or mount of the request applies to the body, summed over the displacement
/// components it holds. A component two supports hold belongs to the first (rollers, then mounts, each in
/// request order).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SupportReaction {
    /// The request's list the support is in: `roller` or `mount`.
    pub kind: SupportKind,
    /// Its index in that list.
    pub index: u64,
    /// The force it applies to the body, `[x, y, z]` in N, in `frame`.
    #[serde(rename = "force_N")]
    pub force_n: [f64; 3],
}

/// The region of each boundary face tag: the one region whose cells' faces its triangles and quads are. A tag
/// with no face, one whose faces are no cell's, and one whose faces bound cells of more than one region (a
/// tag on a bonded interface) have no entry.
fn face_regions<'a>(mesh: &'a VolumeMesh) -> BTreeMap<&'a str, &'a str> {
    let key = |nodes: &[usize]| {
        let mut k = nodes.to_vec();
        k.sort_unstable();
        k
    };
    let mut tag_of: BTreeMap<Vec<usize>, &str> = BTreeMap::new();
    for (tag, tris) in &mesh.boundary {
        tag_of.extend(tris.iter().map(|t| (key(t), tag.as_str())));
    }
    for (tag, quads) in &mesh.boundary_quads {
        tag_of.extend(quads.iter().map(|q| (key(q), tag.as_str())));
    }
    // Tag -> its region, or `None` once two regions have claimed it.
    let mut seen: BTreeMap<&'a str, Option<&'a str>> = BTreeMap::new();
    let mut claim = |nodes: Vec<usize>, region: &'a str| {
        if let Some(tag) = tag_of.get(&key(&nodes)) {
            seen.entry(*tag)
                .and_modify(|r| {
                    if *r != Some(region) {
                        *r = None;
                    }
                })
                .or_insert(Some(region));
        }
    };
    // ADR-0058's cell order: tets, hexes, wedges, pyramids (ADR-0106).
    let mut regions = mesh.regions.iter().map(String::as_str);
    for t in &mesh.tets {
        let region = regions.next().expect("one region per cell");
        for f in [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]] {
            claim(f.map(|i| t[i]).to_vec(), region);
        }
    }
    for h in &mesh.hexes {
        let region = regions.next().expect("one region per cell");
        for f in [
            [0, 1, 2, 3],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ] {
            claim(f.map(|i| h[i]).to_vec(), region);
        }
    }
    for w in &mesh.wedges {
        let region = regions.next().expect("one region per cell");
        for f in [[0, 1, 2], [3, 4, 5]] {
            claim(f.map(|i| w[i]).to_vec(), region);
        }
        for f in [[0, 1, 4, 3], [1, 2, 5, 4], [0, 2, 5, 3]] {
            claim(f.map(|i| w[i]).to_vec(), region);
        }
    }
    for p in &mesh.pyramids {
        let region = regions.next().expect("one region per cell");
        claim(p[..4].to_vec(), region);
        for f in [[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]] {
            claim(f.map(|i| p[i]).to_vec(), region);
        }
    }
    seen.into_iter()
        .filter_map(|(tag, region)| Some((tag, region?)))
        .collect()
}

/// `export.json` text with ADR-0062's optional keys, as much as `fields.detail` asks: [`write_export`]'s
/// text exactly for [`ExportDetail::Faces`]; from [`ExportDetail::Stress`] up, each face's `region` and
/// (given `fields.stress`) its nodes' `sigma_Pa`, and each region's `peak_tensile_Pa` and
/// `peak_tensile_node` (given `fields.peak_tensile`) and the `reactions`; with [`ExportDetail::Regions`], each region's `nodes`
/// (every node of its cells, mid-edge nodes included, ascending), `xyz_mm`, `cells` and the given fields at
/// those nodes.
///
/// # Panics
///
/// As [`write_export`]: a field whose length is not the node count, or a non-finite value, naming the face
/// or region and the field (`reactions` for a support's force). Also when `fields.stress` lacks a region of the mesh or a node of a region
/// (`rumi_fem::stress_at_nodes` gives every one).
pub fn write_export_fields(
    mesh: &VolumeMesh,
    run: &str,
    upstream: &[&str],
    fields: &ExportFields<'_>,
) -> String {
    if fields.detail == ExportDetail::Faces {
        return write_export(mesh, run, upstream, fields.temperature, fields.displacement);
    }
    // The value, not its text: a number parsed back from JSON text can differ from the one written in its
    // last digit (`11-quirks.md`, 2026-12-01), and a face would then disagree with its region.
    let base = build_export(mesh, run, upstream, fields.temperature, fields.displacement);
    let xyz = |i: usize| {
        let p = mesh.nodes[i];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    // A region's stress at `node`: its list is ascending by node.
    let sigma_at = |region: &str, node: usize| -> [f64; 6] {
        let list = fields
            .stress
            .and_then(|s| s.get(region))
            .unwrap_or_else(|| panic!("export.json: no stress for region {region:?}"));
        let at = list
            .binary_search_by_key(&node, |(n, _)| *n)
            .unwrap_or_else(|_| {
                panic!("export.json: region {region:?} has no stress at node {node}")
            });
        list[at].1.map(|c| c.value())
    };
    let regions_of = face_regions(mesh);
    let faces = base
        .faces
        .into_iter()
        .map(|(tag, face)| {
            let region = regions_of.get(tag.as_str()).map(|r| r.to_string());
            let sigma_pa = match (&region, fields.stress) {
                (Some(region), Some(_)) => {
                    let sigma: Vec<[f64; 6]> = face
                        .nodes
                        .iter()
                        .map(|&n| sigma_at(region, n as usize))
                        .collect();
                    assert_finite(&tag, "sigma_Pa", sigma.iter().flatten());
                    Some(sigma)
                }
                _ => None,
            };
            let full = FullFace {
                nodes: face.nodes,
                xyz_mm: face.xyz_mm,
                t_k: face.t_k,
                u_mm: face.u_mm,
                region,
                sigma_pa,
            };
            (tag, full)
        })
        .collect();

    // Region → its cells (index in ADR-0058's order), in that order.
    let mut tets_of: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (k, region) in mesh.regions.iter().enumerate() {
        tets_of.entry(region.as_str()).or_default().push(k);
    }
    let (n_tets, n_hexes) = (mesh.tets.len(), mesh.hexes.len());
    let n_wedges = mesh.wedges.len();
    let quadratic = !mesh.tet_mids.is_empty();
    let regions = tets_of
        .into_iter()
        .map(|(name, tets)| {
            let mut field = RegionField::default();
            if let Some((node, peak)) = fields.peak_tensile.and_then(|p| p.get(name)) {
                assert_finite(name, "peak_tensile_Pa", std::iter::once(&peak.value()));
                field.peak_tensile_pa = Some(peak.value());
                field.peak_tensile_node = Some(*node as u64);
            }
            if fields.detail == ExportDetail::Regions {
                let ids = |c: &[usize]| -> Vec<u64> { c.iter().map(|&n| n as u64).collect() };
                // Each cell's kind and its node ids in VTK order.
                let cells: Vec<(&str, Vec<u64>)> = tets
                    .iter()
                    .map(|&k| {
                        if k < n_tets {
                            let mids = mesh.tet_mids.get(k).into_iter().flatten();
                            let all: Vec<usize> =
                                mesh.tets[k].iter().chain(mids).copied().collect();
                            (if quadratic { "tet10" } else { "tet4" }, ids(&all))
                        } else if k < n_tets + n_hexes {
                            ("hex8", ids(&mesh.hexes[k - n_tets]))
                        } else if k < n_tets + n_hexes + n_wedges {
                            ("wedge6", ids(&mesh.wedges[k - n_tets - n_hexes]))
                        } else {
                            (
                                "pyramid5",
                                ids(&mesh.pyramids[k - n_tets - n_hexes - n_wedges]),
                            )
                        }
                    })
                    .collect();
                let mut nodes: Vec<usize> = cells
                    .iter()
                    .flat_map(|(_, c)| c)
                    .map(|&n| n as usize)
                    .collect();
                nodes.sort_unstable();
                nodes.dedup();
                field.xyz_mm = Some(nodes.iter().map(|&n| xyz(n)).collect());
                field.t_k = fields
                    .temperature
                    .map(|t| nodes.iter().map(|&n| t[n].value()).collect());
                field.u_mm = fields
                    .displacement
                    .map(|u| nodes.iter().map(|&n| u[n].map(|c| c.value())).collect());
                field.sigma_pa = fields
                    .stress
                    .map(|_| nodes.iter().map(|&n| sigma_at(name, n)).collect());
                assert_finite(name, "xyz_mm", field.xyz_mm.iter().flatten().flatten());
                assert_finite(name, "T_K", field.t_k.iter().flatten());
                assert_finite(name, "u_mm", field.u_mm.iter().flatten().flatten());
                assert_finite(name, "sigma_Pa", field.sigma_pa.iter().flatten().flatten());
                field.nodes = Some(nodes.iter().map(|&n| n as u64).collect());
                let mut by_kind: BTreeMap<String, Vec<Vec<u64>>> = BTreeMap::new();
                for (kind, cell) in cells {
                    by_kind.entry(kind.to_string()).or_default().push(cell);
                }
                field.cells = Some(by_kind);
            }
            (name.to_string(), field)
        })
        .collect();
    let export = FullExport {
        version: base.version,
        run: base.run,
        upstream: base.upstream,
        frame: base.frame,
        faces,
        regions,
        reactions: fields
            .reactions
            .iter()
            .map(|r| {
                let force_n = r.force.map(|c| c.value());
                assert_finite("reactions", "force_N", force_n.iter());
                SupportReaction {
                    kind: r.kind,
                    index: r.index as u64,
                    force_n,
                }
            })
            .collect(),
    };
    // Plain structs, string keys and finite numbers: serialising cannot fail.
    serde_json::to_string_pretty(&export).expect("FullExport serialises")
}

/// A modal run's `export.json` (ADR-0066): [`FieldExport`] with the modes and, after a base shake, the RMS
/// response. `version` stays 1 and every addition is a new key, so a version 1 reader ([`FieldExport`])
/// and the extended reader ([`FullExport`]) both read the file. A modal run's faces carry `nodes` and
/// `xyz_mm` and no `T_K` or `u_mm`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ModalExport {
    /// The export format's version: 1 (ADR-0018; ADR-0066 adds keys, not a version).
    #[schemars(range(min = 1, max = 1))]
    #[serde(deserialize_with = "known_version")]
    pub version: u32,
    /// The id of the run that wrote this file (its directory name).
    pub run: String,
    /// The run's upstream chain, nearest first, back to the mesh run.
    pub upstream: Vec<String>,
    /// The frame of every coordinate and shape: `step`.
    pub frame: String,
    /// Each boundary face tag to its fields.
    pub faces: BTreeMap<String, ModalFace>,
    /// The modes, ascending in frequency.
    pub modes: Vec<ModeRecord>,
    /// The base shake the RMS values answer; absent without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_shake: Option<BaseShakeRecord>,
}

/// One mode of a [`ModalExport`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ModeRecord {
    /// The natural frequency in Hz; 0 for a rigid-body mode.
    #[serde(rename = "frequency_Hz")]
    pub frequency_hz: f64,
    /// The participation factor along x, y and z, dimensionless (the shape is scaled to a modal mass of
    /// 1 kg): `φᵀ M r / (1 kg)` for `r` the unit translation along the axis.
    pub participation: [f64; 3],
    /// The effective mass along x, y and z in kg: the participation squared times 1 kg.
    pub effective_mass_kg: [f64; 3],
}

/// The base shake of a [`ModalExport`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BaseShakeRecord {
    /// The unit direction the supports move along, in `frame`.
    pub direction: [f64; 3],
    /// The damping ratio ζ of every mode.
    pub damping_ratio: f64,
    /// The spectrum's first and last frequency, Hz.
    #[serde(rename = "band_Hz")]
    pub band_hz: [f64; 2],
    /// The RMS of the base acceleration over the band, m/s².
    pub input_rms_m_s2: f64,
}

/// One boundary face of a [`ModalExport`]: its nodes and, index for index, the modes' shapes and the RMS
/// response there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ModalFace {
    /// The face's node ids, ascending (its triangles' corners, as [`FieldExport`]'s faces).
    pub nodes: Vec<u64>,
    /// Each node's coordinates in mm, in `frame`.
    pub xyz_mm: Vec<[f64; 3]>,
    /// Per mode, each node's shape `[x, y, z]`, dimensionless, scaled to a modal mass of 1 kg.
    pub mode_shapes: Vec<Vec<[f64; 3]>>,
    /// Each node's RMS displacement relative to the base, per component, in mm; with a base shake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_rms_mm: Option<Vec<[f64; 3]>>,
    /// The RMS of the face's area-mean displacement relative to the base, per component, in mm; with a
    /// base shake. Not derivable from `u_rms_mm`, which carries no phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_mean_rms_mm: Option<[f64; 3]>,
}

/// What [`write_export_modal`] writes: the modes (one entry per mode, each shape indexed like
/// `mesh.nodes`) and, after a base shake, its response.
#[derive(Debug, Clone, Copy)]
pub struct ModalFields<'a> {
    /// Each mode's natural frequency.
    pub frequency: &'a [Frequency],
    /// Each mode's participation along x, y, z.
    pub participation: &'a [[Ratio; 3]],
    /// Each mode's effective mass along x, y, z.
    pub effective_mass: &'a [[Mass; 3]],
    /// Each mode's shape at every node.
    pub shapes: &'a [Vec<[Ratio; 3]>],
    /// The base shake and its response, if any.
    pub shake: Option<ShakeFields<'a>>,
}

/// A base shake and its RMS response, for [`ModalFields`].
#[derive(Debug, Clone, Copy)]
pub struct ShakeFields<'a> {
    /// The unit direction of the shake.
    pub direction: [Ratio; 3],
    /// The damping ratio of every mode.
    pub damping: Ratio,
    /// The spectrum's first and last frequency.
    pub band: [Frequency; 2],
    /// The RMS of the base acceleration over the band.
    pub input_rms: Acceleration,
    /// Each node's RMS displacement relative to the base, indexed like `mesh.nodes`.
    pub u_rms: &'a [[Length; 3]],
    /// Each boundary tag's RMS area-mean displacement relative to the base.
    pub u_mean_rms: &'a BTreeMap<String, [Length; 3]>,
}

/// A modal run's `export.json` text (ADR-0066): [`write_export`]'s faces (nodes and coordinates, no
/// field), each with `mode_shapes` and, given `fields.shake`, `u_rms_mm` and `u_mean_rms_mm`, and the
/// top-level `modes` and `base_shake`.
///
/// # Panics
///
/// As [`write_export`]: a per-mode list whose length is not the mode count, a shape or `u_rms` whose
/// length is not the node count, a face with no `u_mean_rms` entry, or a non-finite value, naming the
/// face (or `modes`, `base_shake`) and the field.
pub fn write_export_modal(
    mesh: &VolumeMesh,
    run: &str,
    upstream: &[&str],
    fields: &ModalFields<'_>,
) -> String {
    assert!(
        mesh.hexes.is_empty(),
        "export.json: write_export_modal does not take hexes"
    );
    assert!(
        mesh.pyramids.is_empty(),
        "export.json: write_export_modal does not take pyramids"
    );
    let count = fields.frequency.len();
    assert_eq!(
        fields.participation.len(),
        count,
        "one participation per mode"
    );
    assert_eq!(
        fields.effective_mass.len(),
        count,
        "one effective mass per mode"
    );
    assert_eq!(fields.shapes.len(), count, "one shape per mode");
    let n = mesh.nodes.len();
    for shape in fields.shapes {
        assert_eq!(shape.len(), n, "one shape value per node");
    }
    if let Some(shake) = &fields.shake {
        assert_eq!(shake.u_rms.len(), n, "one RMS displacement per node");
    }
    let base = build_export(mesh, run, upstream, None, None);
    let faces = base
        .faces
        .into_iter()
        .map(|(tag, face)| {
            let at = |k: u64| k as usize;
            let mode_shapes: Vec<Vec<[f64; 3]>> = fields
                .shapes
                .iter()
                .map(|s| {
                    face.nodes
                        .iter()
                        .map(|&k| s[at(k)].map(Ratio::value))
                        .collect()
                })
                .collect();
            assert_finite(&tag, "mode_shapes", mode_shapes.iter().flatten().flatten());
            let (u_rms_mm, u_mean_rms_mm) = match &fields.shake {
                Some(shake) => {
                    let u: Vec<[f64; 3]> = face
                        .nodes
                        .iter()
                        .map(|&k| shake.u_rms[at(k)].map(Length::value))
                        .collect();
                    assert_finite(&tag, "u_rms_mm", u.iter().flatten());
                    let mean = shake
                        .u_mean_rms
                        .get(&tag)
                        .unwrap_or_else(|| panic!("export.json: face {tag:?} has no u_mean_rms_mm"))
                        .map(Length::value);
                    assert_finite(&tag, "u_mean_rms_mm", mean.iter());
                    (Some(u), Some(mean))
                }
                None => (None, None),
            };
            let modal = ModalFace {
                nodes: face.nodes,
                xyz_mm: face.xyz_mm,
                mode_shapes,
                u_rms_mm,
                u_mean_rms_mm,
            };
            (tag, modal)
        })
        .collect();
    let modes = (0..count)
        .map(|i| {
            let record = ModeRecord {
                frequency_hz: fields.frequency[i].value(),
                participation: fields.participation[i].map(Ratio::value),
                effective_mass_kg: fields.effective_mass[i].map(Mass::value),
            };
            let values = [record.frequency_hz]
                .into_iter()
                .chain(record.participation)
                .chain(record.effective_mass_kg)
                .collect::<Vec<_>>();
            assert_finite(
                "modes",
                "frequency_Hz, participation, effective_mass_kg",
                values.iter(),
            );
            record
        })
        .collect();
    let base_shake = fields.shake.as_ref().map(|shake| {
        let record = BaseShakeRecord {
            direction: shake.direction.map(Ratio::value),
            damping_ratio: shake.damping.value(),
            band_hz: shake.band.map(Frequency::value),
            input_rms_m_s2: shake.input_rms.value(),
        };
        let values = record
            .direction
            .into_iter()
            .chain([record.damping_ratio, record.input_rms_m_s2])
            .chain(record.band_hz)
            .collect::<Vec<_>>();
        assert_finite("base_shake", "values", values.iter());
        record
    });
    let export = ModalExport {
        version: base.version,
        run: base.run,
        upstream: base.upstream,
        frame: base.frame,
        faces,
        modes,
        base_shake,
    };
    // Plain structs, string keys and finite numbers: serialising cannot fail.
    serde_json::to_string_pretty(&export).expect("ModalExport serialises")
}

/// Panics naming `tag` (a face or a region) and `field` when a value in `values` is not finite.
fn assert_finite<'a>(tag: &str, field: &str, mut values: impl Iterator<Item = &'a f64>) {
    if let Some(v) = values.find(|v| !v.is_finite()) {
        panic!("export.json: face {tag:?} {field} is {v}");
    }
}

/// The one `version` of `export_series.json` this reader knows; separate from export.json's [`KNOWN_VERSION`].
const SERIES_VERSION: u32 = 1;

/// Deserialises `ExportSeries::version`, rejecting any but [`SERIES_VERSION`].
fn series_version<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let v = u32::deserialize(d)?;
    if v == SERIES_VERSION {
        Ok(v)
    } else {
        Err(serde::de::Error::custom(format!(
            "export_series.json version {v}; this reader knows {SERIES_VERSION}"
        )))
    }
}

/// `export_series.json` (spec E5-06 item 7): a transient run's output times and, on each boundary face, the
/// temperature at every one of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExportSeries {
    /// The format's version: 1. The schema pins it, and deserialising rejects any other.
    // The range is literal because schemars needs one: keep it equal to `SERIES_VERSION`.
    #[schemars(range(min = 1, max = 1))]
    #[serde(deserialize_with = "series_version")]
    pub version: u32,
    /// The id of the transient run that wrote this file.
    pub run: String,
    /// The run's upstream chain, nearest first, as in ADR-0018.
    pub upstream: Vec<String>,
    /// The frame of `xyz_mm`: `step`.
    pub frame: String,
    /// The output times in s, ascending.
    pub times_s: Vec<f64>,
    /// Each boundary face tag to its nodes and temperatures.
    pub faces: BTreeMap<String, SeriesFace>,
}

/// One face of an [`ExportSeries`]: nodes that do not change with time, and the temperature at each time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesFace {
    /// The face's node ids, ascending, as in `export.json`.
    pub nodes: Vec<u64>,
    /// Each node's coordinates in mm, in `frame`.
    pub xyz_mm: Vec<[f64; 3]>,
    /// One entry per `times_s` element: each node's temperature in K at that time, over `nodes`.
    #[serde(rename = "T_K_series")]
    pub t_k_series: Vec<Vec<f64>>,
}

/// `export_series.json` text for `mesh`'s boundary faces: `fields[i]` is the nodal temperature at `times[i]`.
/// Each time's `T_K` comes from [`write_export`]'s own builder, so it is bit for bit that time's `export.json`.
///
/// # Panics
///
/// As [`write_export`], for each time's field; and when `times` and `fields` differ in length.
pub fn write_export_series(
    mesh: &VolumeMesh,
    run: &str,
    upstream: &[&str],
    times: &[Time],
    fields: &[&[Temperature]],
) -> String {
    assert!(
        mesh.hexes.is_empty(),
        "export.json: write_export_series does not take hexes"
    );
    assert!(
        mesh.pyramids.is_empty(),
        "export.json: write_export_series does not take pyramids"
    );
    assert_eq!(times.len(), fields.len(), "one temperature field per time");
    // With no time, the faces still list their nodes: build once without a field.
    let mut faces: BTreeMap<String, SeriesFace> = build_export(mesh, run, upstream, None, None)
        .faces
        .into_iter()
        .map(|(tag, face)| {
            let face = SeriesFace {
                nodes: face.nodes,
                xyz_mm: face.xyz_mm,
                t_k_series: Vec::new(),
            };
            (tag, face)
        })
        .collect();
    for field in fields {
        let at = build_export(mesh, run, upstream, Some(field), None);
        for (tag, face) in at.faces {
            let t = face.t_k.expect("temperature was given");
            faces
                .get_mut(&tag)
                .expect("the same faces at every time")
                .t_k_series
                .push(t);
        }
    }
    let series = ExportSeries {
        version: SERIES_VERSION,
        run: run.to_string(),
        upstream: upstream.iter().map(|s| s.to_string()).collect(),
        frame: "step".to_string(),
        times_s: times.iter().map(|t| t.value()).collect(),
        faces,
    };
    // Plain structs, string keys and numbers: serialising cannot fail.
    serde_json::to_string_pretty(&series).expect("ExportSeries serialises")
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

    /// A hex (region "h"), a wedge on its top face (region "w") and a tet on the wedge's cap (region "t"),
    /// with tags in `boundary`, `boundary_quads` and both.
    fn mixed() -> VolumeMesh {
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(1.0, 1.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(1.0, 0.0, 1.0),
                p(1.0, 1.0, 1.0),
                p(0.0, 1.0, 1.0),
                p(0.0, 0.0, 2.0),
                p(1.0, 0.0, 2.0),
                p(1.0, 1.0, 2.0),
                p(2.0, 0.0, 2.0),
            ],
            tets: vec![[8, 9, 10, 11]],
            hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
            wedges: vec![[4, 5, 6, 8, 9, 10]],
            regions: vec!["t".into(), "h".into(), "w".into()],
            boundary: [
                ("cap".to_string(), vec![[9, 10, 11]]),
                ("mixed".to_string(), vec![[4, 5, 6], [8, 9, 11]]),
            ]
            .into(),
            boundary_quads: [
                ("bottom".to_string(), vec![[0, 1, 2, 3]]),
                ("mixed".to_string(), vec![[0, 1, 5, 4]]),
                ("side".to_string(), vec![[4, 5, 9, 8]]),
            ]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_mixed_mesh_exports_every_face_node() {
        let mesh = mixed();
        let text = write_export(&mesh, "r", &[], None, None);
        let got: FieldExport = serde_json::from_str(&text).expect("export.json parses");
        let tags: Vec<&str> = got.faces.keys().map(String::as_str).collect();
        assert_eq!(tags, mesh.face_tags());
        for (tag, face) in &got.faces {
            let want: Vec<u64> = mesh
                .face_nodes(tag, false)
                .into_iter()
                .map(|n| n as u64)
                .collect();
            assert_eq!(face.nodes, want, "{tag}");
        }
        let fields = ExportFields {
            temperature: None,
            displacement: None,
            stress: None,
            peak_tensile: None,
            reactions: &[],
            detail: ExportDetail::Regions,
        };
        let text = write_export_fields(&mesh, "r", &[], &fields);
        let full: FullExport = serde_json::from_str(&text).expect("export.json parses");
        let region = |tag: &str| full.faces[tag].region.as_deref();
        assert_eq!(region("bottom"), Some("h"));
        assert_eq!(region("side"), Some("w"));
        assert_eq!(region("cap"), Some("t"));
        assert_eq!(region("mixed"), None, "wedge and tet claim it");
        let cells = |r: &str| full.regions[r].cells.clone().expect("cells");
        assert_eq!(cells("h")["hex8"], vec![vec![0, 1, 2, 3, 4, 5, 6, 7]]);
        assert_eq!(cells("w")["wedge6"], vec![vec![4, 5, 6, 8, 9, 10]]);
        assert_eq!(cells("t")["tet4"], vec![vec![8, 9, 10, 11]]);
        assert_eq!(full.regions["h"].nodes, Some((0..8).collect()));
    }

    // oracle: spec ADR-0106 (`pyramid5`, five nodes in VTK_PYRAMID order, after the wedges) and ADR-0062
    // (`schema/export-fields.schema.json` is the type both readers here parse into).
    #[test]
    fn a_mesh_with_a_pyramid_exports() {
        // `mixed` plus a pyramid on the hex's x = 1 face.
        let mut mesh = mixed();
        mesh.nodes.push(Point3 {
            x: Length::new(2.0),
            y: Length::new(0.5),
            z: Length::new(0.5),
        });
        mesh.pyramids = vec![[1, 2, 6, 5, 12]];
        mesh.regions.push("p".into());
        mesh.boundary
            .insert("flank".to_string(), vec![[1, 2, 12], [6, 5, 12]]);
        mesh.boundary_quads
            .insert("joint".to_string(), vec![[1, 2, 6, 5]]);
        let fields = ExportFields {
            temperature: None,
            displacement: None,
            stress: None,
            peak_tensile: None,
            reactions: &[],
            detail: ExportDetail::Regions,
        };
        let text = write_export_fields(&mesh, "r", &[], &fields);
        let v1: FieldExport = serde_json::from_str(&text).expect("version 1 reads it");
        assert_eq!(v1.faces["flank"].nodes, [1, 2, 5, 6, 12]);
        let full: FullExport = serde_json::from_str(&text).expect("export.json parses");
        assert_eq!(full.faces["flank"].region.as_deref(), Some("p"));
        assert_eq!(full.faces["joint"].region, None, "hex and pyramid claim it");
        let cells = full.regions["p"].cells.clone().expect("cells");
        assert_eq!(cells["pyramid5"], vec![vec![1, 2, 6, 5, 12]]);
        assert_eq!(cells.len(), 1);
        assert_eq!(full.regions["p"].nodes, Some(vec![1, 2, 5, 6, 12]));
    }

    #[test]
    fn modal_export_refuses_hexes() {
        let mesh = mixed();
        let modal = std::panic::catch_unwind(|| {
            let fields = ModalFields {
                frequency: &[],
                participation: &[],
                effective_mass: &[],
                shapes: &[],
                shake: None,
            };
            write_export_modal(&mixed(), "r", &[], &fields)
        })
        .expect_err("refuses");
        assert!(panic_message(modal).contains("hexes"));
        let series = std::panic::catch_unwind(|| write_export_series(&mixed(), "r", &[], &[], &[]))
            .expect_err("refuses");
        assert!(panic_message(series).contains("hexes"));
        drop(mesh);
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

    // oracle: spec ADR-0062: the extended export's committed schema is `schema_for!(FullExport)`.
    #[test]
    fn committed_fields_schema_matches_type() {
        let committed: serde_json::Value =
            serde_json::from_str(include_str!("../schema/export-fields.schema.json"))
                .expect("committed schema is JSON");
        let generated =
            serde_json::to_value(schemars::schema_for!(FullExport)).expect("schema serialises");
        assert_eq!(
            generated, committed,
            "regenerate crates/rumi-mesh/schema/export-fields.schema.json from FullExport (ADR-0062)"
        );
    }

    // oracle: spec E5-06 item 7: the series schema is `schema_for!(ExportSeries)`.
    #[test]
    fn committed_series_schema_matches_type() {
        let committed: serde_json::Value =
            serde_json::from_str(include_str!("../schema/export_series.schema.json"))
                .expect("committed schema is JSON");
        let generated =
            serde_json::to_value(schemars::schema_for!(ExportSeries)).expect("schema serialises");
        assert_eq!(
            generated, committed,
            "regenerate crates/rumi-mesh/schema/export_series.schema.json from ExportSeries (spec E5-06 item 7)"
        );
    }

    // oracle: spec E5-06 item 7: a reader validating against the schema alone rejects any other version.
    #[test]
    fn series_schema_pins_version_1() {
        let schema =
            serde_json::to_value(schemars::schema_for!(ExportSeries)).expect("schema serialises");
        let version = &schema["properties"]["version"];
        assert_eq!(version["minimum"].as_f64(), Some(1.0), "{version}");
        assert_eq!(version["maximum"].as_f64(), Some(1.0), "{version}");
    }

    // oracle: spec E5-06 item 7: "a reader rejects an unknown version".
    #[test]
    fn a_series_of_version_2_is_refused() {
        let doc = |v: u32| {
            format!(
                r#"{{"version":{v},"run":"r","upstream":[],"frame":"step","times_s":[],"faces":{{}}}}"#
            )
        };
        let err = serde_json::from_str::<ExportSeries>(&doc(2)).expect_err("version 2 parsed");
        assert!(err.to_string().contains("version 2"), "{err}");
        assert_eq!(
            serde_json::from_str::<ExportSeries>(&doc(1))
                .expect("version 1")
                .version,
            1
        );
    }

    // oracle: spec E5-06 item 7: the series format has its own version, apart from export.json's.
    #[test]
    fn a_series_version_error_names_export_series_json() {
        let doc = r#"{"version":2,"run":"r","upstream":[],"frame":"step","times_s":[],"faces":{}}"#;
        let err = serde_json::from_str::<ExportSeries>(doc).expect_err("version 2 parsed");
        assert!(
            err.to_string().contains("export_series.json version 2"),
            "{err}"
        );
    }
}
