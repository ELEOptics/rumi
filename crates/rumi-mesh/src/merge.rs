//! [`merge`]: two meshes as one; [`weld`]: two as one that shares the nodes of a quad face; [`drop_regions`]: a
//! mesh without some regions.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rumi_core::{Length, Point3};

use crate::VolumeMesh;

/// `a` with `b`'s nodes, cells, regions, boundary tags and mid-edge nodes appended; `b`'s node ids are offset by
/// `a`'s node count. Cells keep ADR-0058's order (tets, then hexes, then wedges, then pyramids), so `regions` is
/// rebuilt to match. A boundary tag or region name in both meshes, or a mesh whose `regions` is not one per cell, is
/// `Error::Failed { what: "merge" }` naming it.
pub fn merge(a: &VolumeMesh, b: &VolumeMesh) -> Result<VolumeMesh, rumi_core::Error> {
    for (name, m) in [("a", a), ("b", b)] {
        let cells = m.cell_count();
        if m.regions.len() != cells {
            return Err(rumi_core::Error::Failed {
                what: "merge",
                detail: format!(
                    "mesh {name} has {} regions for {cells} cells; regions must be one per cell",
                    m.regions.len()
                ),
            });
        }
    }
    let shared_tags: Vec<&str> = a
        .face_tags()
        .into_iter()
        .filter(|t| b.face_tags().contains(t))
        .collect();
    let a_regions: BTreeSet<&str> = a.regions.iter().map(String::as_str).collect();
    let shared_regions: BTreeSet<&str> = b
        .regions
        .iter()
        .map(String::as_str)
        .filter(|r| a_regions.contains(r))
        .collect();
    if !shared_tags.is_empty() || !shared_regions.is_empty() {
        let mut parts = Vec::new();
        if !shared_tags.is_empty() {
            parts.push(format!(
                "boundary tag in both meshes: {}",
                shared_tags.join(", ")
            ));
        }
        if !shared_regions.is_empty() {
            let r: Vec<&str> = shared_regions.into_iter().collect();
            parts.push(format!("region in both meshes: {}", r.join(", ")));
        }
        return Err(rumi_core::Error::Failed {
            what: "merge",
            detail: parts.join("; "),
        });
    }

    let off = a.nodes.len();
    fn shift<const N: usize>(
        cells: &[[usize; N]],
        off: usize,
    ) -> impl Iterator<Item = [usize; N]> + '_ {
        cells.iter().map(move |c| c.map(|n| n + off))
    }
    fn tags<const N: usize>(
        a: &BTreeMap<String, Vec<[usize; N]>>,
        b: &BTreeMap<String, Vec<[usize; N]>>,
        off: usize,
    ) -> BTreeMap<String, Vec<[usize; N]>> {
        let mut out = a.clone();
        for (t, v) in b {
            out.insert(t.clone(), shift(v, off).collect());
        }
        out
    }
    let (at, ah, aw) = (a.tets.len(), a.hexes.len(), a.wedges.len());
    let (bt, bh, bw) = (b.tets.len(), b.hexes.len(), b.wedges.len());
    let mut regions = Vec::new();
    let (ra, rb) = (&a.regions, &b.regions);
    regions.extend_from_slice(&ra[..at]);
    regions.extend_from_slice(&rb[..bt]);
    regions.extend_from_slice(&ra[at..at + ah]);
    regions.extend_from_slice(&rb[bt..bt + bh]);
    regions.extend_from_slice(&ra[at + ah..at + ah + aw]);
    regions.extend_from_slice(&rb[bt + bh..bt + bh + bw]);
    regions.extend_from_slice(&ra[at + ah + aw..]);
    regions.extend_from_slice(&rb[bt + bh + bw..]);

    Ok(VolumeMesh {
        nodes: a.nodes.iter().chain(&b.nodes).copied().collect(),
        tets: a.tets.iter().copied().chain(shift(&b.tets, off)).collect(),
        hexes: a
            .hexes
            .iter()
            .copied()
            .chain(shift(&b.hexes, off))
            .collect(),
        wedges: a
            .wedges
            .iter()
            .copied()
            .chain(shift(&b.wedges, off))
            .collect(),
        pyramids: a
            .pyramids
            .iter()
            .copied()
            .chain(shift(&b.pyramids, off))
            .collect(),
        regions,
        boundary: tags(&a.boundary, &b.boundary, off),
        boundary_quads: tags(&a.boundary_quads, &b.boundary_quads, off),
        tet_mids: a
            .tet_mids
            .iter()
            .copied()
            .chain(shift(&b.tet_mids, off))
            .collect(),
        boundary_mids: tags(&a.boundary_mids, &b.boundary_mids, off),
    })
}

/// [`merge`] of `a` and `b` with `b`'s face `tag_b` joined to `a`'s face `tag_a`: each node of `b`'s face becomes the
/// nearest node of `a`'s, whose position is kept, and the two tags, now interior, are dropped. `a`'s node ids do not
/// change; `b`'s other nodes follow in their order.
///
/// Both faces are quads only. It is `Error::Failed { what: "weld" }`, naming the two tags, when a tag has no quad
/// or has triangles, the faces differ in quads or nodes, a node of `b`'s face is over `reach` from its nearest
/// (the worst distance is named), two take the same node, or the quads are not carried onto `a`'s (either
/// winding). [`merge`]'s own refusals stand.
///
/// Moving `b`'s nodes can fold a cell of `b`. No cell is checked here: run `rumi-validate` on the result.
pub fn weld(
    a: &VolumeMesh,
    tag_a: &str,
    b: &VolumeMesh,
    tag_b: &str,
    reach: Length,
) -> Result<VolumeMesh, rumi_core::Error> {
    let failed = |detail: String| rumi_core::Error::Failed {
        what: "weld",
        detail: format!("{tag_b} onto {tag_a}: {detail}"),
    };
    let face = |m: &VolumeMesh, tag: &str| {
        let triangles = m.boundary.get(tag).map_or(0, Vec::len);
        let quads = m.boundary_quads.get(tag).cloned().unwrap_or_default();
        if quads.is_empty() || triangles > 0 {
            return Err(failed(format!(
                "face {tag} has {} quads and {triangles} triangles; a weld takes quads only",
                quads.len()
            )));
        }
        let nodes: BTreeSet<usize> = quads.iter().flatten().copied().collect();
        Ok((quads, nodes))
    };
    let (quads_a, nodes_a) = face(a, tag_a)?;
    let (quads_b, nodes_b) = face(b, tag_b)?;
    if (quads_a.len(), nodes_a.len()) != (quads_b.len(), nodes_b.len()) {
        return Err(failed(format!(
            "{tag_a} has {} quads on {} nodes, {tag_b} has {} quads on {} nodes",
            quads_a.len(),
            nodes_a.len(),
            quads_b.len(),
            nodes_b.len()
        )));
    }

    // Each node of `b`'s face, its nearest of `a`'s.
    let distance = |p: Point3, q: Point3| {
        (p.x.value() - q.x.value())
            .hypot(p.y.value() - q.y.value())
            .hypot(p.z.value() - q.z.value())
    };
    let mut onto: BTreeMap<usize, usize> = BTreeMap::new();
    let mut worst: f64 = 0.;
    for &n in &nodes_b {
        let (d, m) = nodes_a
            .iter()
            .map(|&m| (distance(b.nodes[n], a.nodes[m]), m))
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .expect("a face with a quad has nodes");
        worst = worst.max(d);
        onto.insert(n, m);
    }
    if worst > reach.value() {
        return Err(failed(format!(
            "a node would move {worst} mm, over the reach of {} mm",
            reach.value()
        )));
    }
    let taken: BTreeSet<usize> = onto.values().copied().collect();
    if taken.len() != onto.len() {
        return Err(failed(format!(
            "not one to one: the {} nodes of {tag_b} are nearest to only {} nodes of {tag_a}",
            onto.len(),
            taken.len()
        )));
    }
    // A quad as the least of its rotations in both windings.
    let canonical = |q: [usize; 4]| {
        (0..4)
            .flat_map(|r| {
                let at = |k: usize| q[(r + k) % 4];
                [[at(0), at(1), at(2), at(3)], [at(0), at(3), at(2), at(1)]]
            })
            .min()
            .expect("eight windings")
    };
    let mut want: Vec<_> = quads_a.iter().map(|q| canonical(*q)).collect();
    let mut got: Vec<_> = quads_b
        .iter()
        .map(|q| canonical(q.map(|n| onto[&n])))
        .collect();
    want.sort_unstable();
    got.sort_unstable();
    if want != got {
        return Err(failed("the quads do not match".to_string()));
    }

    // The merged mesh with `b`'s face nodes replaced by `a`'s and dropped.
    let mut mesh = merge(a, b)?;
    let off = a.nodes.len();
    let mut nodes = a.nodes.clone();
    let mut new_id: Vec<usize> = (0..off).collect();
    for (n, p) in b.nodes.iter().enumerate() {
        new_id.push(match onto.get(&n) {
            Some(&m) => m,
            None => {
                nodes.push(*p);
                nodes.len() - 1
            }
        });
    }
    mesh.nodes = nodes;
    fn renumber<'a, const N: usize>(
        cells: impl IntoIterator<Item = &'a mut [usize; N]>,
        new_id: &[usize],
    ) {
        for cell in cells {
            *cell = cell.map(|n| new_id[n]);
        }
    }
    for tag in [tag_a, tag_b] {
        mesh.boundary.remove(tag);
        mesh.boundary_quads.remove(tag);
        mesh.boundary_mids.remove(tag);
    }
    renumber(&mut mesh.tets, &new_id);
    renumber(&mut mesh.hexes, &new_id);
    renumber(&mut mesh.wedges, &new_id);
    renumber(&mut mesh.pyramids, &new_id);
    renumber(&mut mesh.tet_mids, &new_id);
    renumber(mesh.boundary.values_mut().flatten(), &new_id);
    renumber(mesh.boundary_quads.values_mut().flatten(), &new_id);
    renumber(mesh.boundary_mids.values_mut().flatten(), &new_id);
    Ok(mesh)
}

/// The local corners of the face opposite each corner of a positively oriented tet (VTK_TETRA), counter-clockwise
/// seen from outside (the same table `interface.rs` uses).
const OUTWARD: [[usize; 3]; 4] = [[1, 2, 3], [2, 0, 3], [0, 1, 3], [0, 2, 1]];

/// The index in `tet_mids` (edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3) of the edge between local corners `a` and `b`.
fn edge_slot(a: usize, b: usize) -> usize {
    match (a.min(b), a.max(b)) {
        (0, 1) => 0,
        (1, 2) => 1,
        (0, 2) => 2,
        (0, 3) => 3,
        (1, 3) => 4,
        _ => 5,
    }
}

fn sorted3(mut t: [usize; 3]) -> [usize; 3] {
    t.sort_unstable();
    t
}

/// `mesh` without the cells of `regions`, the boundary faces only they bound and the nodes only they use (the
/// rest renumbered, `tet_mids` and `boundary_mids` with them). Each face a kept cell shared with a dropped one
/// is tagged `<kept region>:<dropped region>`, wound outward from the kept cell, with its mid-edge nodes when
/// the mesh has them; a tag's exposed faces are in the order of the kept cells that own them. A region the mesh
/// does not have, or a mesh whose `regions` is not one per cell, is `Error::Failed { what: "drop" }`; a tagged
/// triangle or quad no cell owns (a tet owns no quad, so any tagged quad) is
/// `Error::Failed { what: "invalid mesh" }` naming the tag; a mesh with hexes or wedges is
/// `Error::NotImplemented`, and so is one with pyramids.
pub fn drop_regions(mesh: &VolumeMesh, regions: &[&str]) -> Result<VolumeMesh, rumi_core::Error> {
    if !mesh.pyramids.is_empty() {
        return Err(rumi_core::Error::NotImplemented {
            what: "drop_regions on a mesh with pyramids",
        });
    }
    if !mesh.is_all_tets() {
        return Err(rumi_core::Error::NotImplemented {
            what: "drop_regions on a mesh with hexes or wedges",
        });
    }
    let failed = |detail: String| rumi_core::Error::Failed {
        what: "drop",
        detail,
    };
    if mesh.regions.len() != mesh.tets.len() {
        return Err(failed(format!(
            "{} regions for {} cells; regions must be one per cell",
            mesh.regions.len(),
            mesh.tets.len()
        )));
    }
    let have: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    if let Some(r) = regions.iter().find(|r| !have.contains(**r)) {
        return Err(failed(format!("no region {r}")));
    }
    let unowned = |face: &str, tag: &str| rumi_core::Error::Failed {
        what: "invalid mesh",
        detail: format!("no cell owns a {face} tagged {tag}"),
    };
    if let Some((tag, _)) = mesh.boundary_quads.iter().find(|(_, q)| !q.is_empty()) {
        return Err(unowned("quad", tag));
    }
    let dropped = |c: usize| regions.contains(&mesh.regions[c].as_str());
    let with_mids = mesh.tet_mids.len() == mesh.tets.len();

    // Each face's owning cells, by its sorted corners.
    let mut owners: HashMap<[usize; 3], Vec<(usize, usize)>> = HashMap::new();
    for (c, t) in mesh.tets.iter().enumerate() {
        for (k, f) in OUTWARD.iter().enumerate() {
            owners
                .entry(sorted3(f.map(|i| t[i])))
                .or_default()
                .push((c, k));
        }
    }

    // The faces kept (old tags) and the exposed ones (new tags), as (corners, mids).
    type Face = ([usize; 3], Option<[usize; 3]>);
    let mut kept_tags: BTreeMap<String, Vec<Face>> = BTreeMap::new();
    for (tag, tris) in &mesh.boundary {
        let mids = mesh
            .boundary_mids
            .get(tag)
            .filter(|m| m.len() == tris.len());
        for (i, tri) in tris.iter().enumerate() {
            let Some(o) = owners.get(&sorted3(*tri)) else {
                return Err(unowned("triangle", tag));
            };
            let any_kept = o.iter().any(|(c, _)| !dropped(*c));
            let any_dropped = o.iter().any(|(c, _)| dropped(*c));
            if any_kept && !any_dropped {
                kept_tags
                    .entry(tag.clone())
                    .or_default()
                    .push((*tri, mids.map(|m| m[i])));
            }
        }
    }
    // In cell order, not the map's, so every call lists the exposed faces alike.
    for (kc, t) in mesh.tets.iter().enumerate() {
        for (k, local) in OUTWARD.iter().enumerate() {
            let o = &owners[&sorted3(local.map(|i| t[i]))];
            let first_kept = o.iter().find(|(c, _)| !dropped(*c));
            let gone = o.iter().find(|(c, _)| dropped(*c));
            let (true, Some(&(dc, _))) = (first_kept == Some(&(kc, k)), gone) else {
                continue;
            };
            let tri = local.map(|i| t[i]);
            let mids = with_mids.then(|| {
                let m = &mesh.tet_mids[kc];
                [
                    m[edge_slot(local[0], local[1])],
                    m[edge_slot(local[1], local[2])],
                    m[edge_slot(local[2], local[0])],
                ]
            });
            let tag = format!("{}:{}", mesh.regions[kc], mesh.regions[dc]);
            kept_tags.entry(tag).or_default().push((tri, mids));
        }
    }

    // Surviving nodes: those of kept cells and their mid-edge nodes.
    let mut used = BTreeSet::new();
    let mut cells = Vec::new();
    let mut regions_out = Vec::new();
    let mut mids_out = Vec::new();
    for (c, t) in mesh.tets.iter().enumerate() {
        if dropped(c) {
            continue;
        }
        used.extend(t);
        if with_mids {
            used.extend(&mesh.tet_mids[c]);
            mids_out.push(mesh.tet_mids[c]);
        }
        cells.push(*t);
        regions_out.push(mesh.regions[c].clone());
    }
    let new_id: BTreeMap<usize, usize> = used.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let re = |n: &usize| new_id[n];

    let mut boundary = BTreeMap::new();
    let mut boundary_mids = BTreeMap::new();
    for (tag, faces) in kept_tags {
        let tris: Vec<[usize; 3]> = faces.iter().map(|(t, _)| t.map(|n| re(&n))).collect();
        if with_mids && faces.iter().all(|(_, m)| m.is_some()) {
            let m: Vec<[usize; 3]> = faces
                .iter()
                .map(|(_, m)| m.unwrap().map(|n| re(&n)))
                .collect();
            boundary_mids.insert(tag.clone(), m);
        }
        boundary.insert(tag, tris);
    }
    Ok(VolumeMesh {
        nodes: used.iter().map(|n| mesh.nodes[*n]).collect(),
        tets: cells.iter().map(|t| t.map(|n| re(&n))).collect(),
        hexes: Vec::new(),
        wedges: Vec::new(),
        pyramids: Vec::new(),
        regions: regions_out,
        boundary,
        boundary_quads: BTreeMap::new(),
        tet_mids: mids_out.iter().map(|m| m.map(|n| re(&n))).collect(),
        boundary_mids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// One tet at offset `dz`, region `region`, one boundary triangle tagged `tag`.
    fn one_tet(dz: f64, region: &str, tag: &str) -> VolumeMesh {
        VolumeMesh {
            nodes: vec![
                p(0., 0., dz),
                p(1., 0., dz),
                p(0., 1., dz),
                p(0., 0., dz + 1.),
            ],
            tets: vec![[0, 1, 2, 3]],
            regions: vec![region.to_string()],
            boundary: BTreeMap::from([(tag.to_string(), vec![[0, 1, 2]])]),
            ..VolumeMesh::default()
        }
    }

    #[test]
    fn two_one_tet_meshes_merge_with_offset_ids() {
        // oracle: arithmetic (4 + 4 nodes; b's ids offset by a's 4 nodes)
        let m = merge(&one_tet(0., "a", "ta"), &one_tet(2., "b", "tb")).unwrap();
        assert_eq!(m.nodes.len(), 8);
        assert_eq!(m.tets, [[0, 1, 2, 3], [4, 5, 6, 7]]);
        assert_eq!(m.regions, ["a", "b"]);
        assert_eq!(m.boundary["ta"], [[0, 1, 2]]);
        assert_eq!(m.boundary["tb"], [[4, 5, 6]]);
    }

    #[test]
    fn a_shared_tag_or_region_is_refused_naming_it() {
        // oracle: the item's behaviour (a name in both meshes is an Error naming it)
        let tag = merge(&one_tet(0., "a", "shared"), &one_tet(2., "b", "shared")).unwrap_err();
        assert!(tag.to_string().contains("shared"), "{tag}");
        let region = merge(&one_tet(0., "same", "ta"), &one_tet(2., "same", "tb")).unwrap_err();
        assert!(region.to_string().contains("same"), "{region}");
    }

    #[test]
    fn cell_order_stays_tets_then_hexes_then_wedges() {
        // oracle: ADR-0058 cell order (regions parallel to tets, hexes, wedges)
        let hex = |dz: f64, r: &str| {
            let mut m = one_tet(dz, r, &format!("t{r}"));
            m.tets.clear();
            m.regions = vec![r.to_string()];
            m.nodes = (0..8).map(|i| p(i as f64, 0., dz)).collect();
            m.hexes = vec![[0, 1, 2, 3, 4, 5, 6, 7]];
            m
        };
        let mut a = one_tet(0., "ta", "x");
        a.hexes = vec![[0, 1, 2, 3, 0, 1, 2, 3]];
        a.regions.push("ha".into());
        let b = hex(5., "hb");
        let m = merge(&a, &b).unwrap();
        // tets: a's one; hexes: a's then b's
        assert_eq!(m.regions, ["ta", "ha", "hb"]);
        assert_eq!(m.hexes[1], [4, 5, 6, 7, 8, 9, 10, 11]);
    }

    #[test]
    fn regions_not_one_per_cell_is_refused() {
        // oracle: the item's behaviour (regions.len() must equal the cell count; the error names the mesh and counts)
        let mut a = one_tet(0., "a", "ta");
        a.regions.clear();
        let e = merge(&a, &one_tet(2., "b", "tb")).unwrap_err().to_string();
        assert!(e.contains("merge"), "{e}");
        assert!(
            e.contains("mesh a") && e.contains("0 regions") && e.contains("1 cell"),
            "{e}"
        );
        let mut b = one_tet(2., "b", "tb");
        b.regions.push("extra".into());
        let e = merge(&one_tet(0., "a", "ta"), &b).unwrap_err().to_string();
        assert!(
            e.contains("mesh b") && e.contains("2 regions") && e.contains("1 cell"),
            "{e}"
        );
    }

    #[test]
    fn dropping_with_a_tagged_triangle_no_cell_owns_is_an_error_naming_the_tag() {
        // oracle: property a public function that returns `Result` does not panic on a bad mesh
        let mut mesh = one_tet(0., "a", "ta");
        mesh.nodes.push(p(2., 2., 2.));
        mesh.boundary.insert("stray".into(), vec![[0, 1, 4]]);
        let e = drop_regions(&mesh, &[]).unwrap_err();
        assert!(
            matches!(
                &e,
                rumi_core::Error::Failed {
                    what: "invalid mesh",
                    ..
                }
            ),
            "{e}"
        );
        assert!(e.to_string().contains("stray"), "{e}");
    }

    /// Given a tets-only mesh with a tagged quad; when `drop_regions` runs; then it is refused, naming the tag.
    /// oracle: property no tag is dropped silently
    #[test]
    fn dropping_from_a_tet_mesh_with_a_quad_tag_is_refused_naming_it() {
        let mut mesh = one_tet(0., "a", "ta");
        mesh.boundary_quads
            .insert("quad".into(), vec![[0, 1, 2, 3]]);
        let e = drop_regions(&mesh, &[]).expect_err("a tet cell owns no quad");
        assert!(
            matches!(
                &e,
                rumi_core::Error::Failed {
                    what: "invalid mesh",
                    ..
                }
            ),
            "{e}"
        );
        assert!(e.to_string().contains("quad tagged quad"), "{e}");
    }

    /// Two Tet10 tets bonded on the triangle (0, 1, 2) (area 1/2), `a` above it and `b` below, with real
    /// mid-edge nodes and one outer face tagged on each.
    fn bonded_pair() -> VolumeMesh {
        let mut nodes = vec![
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(0., 0., -1.),
        ];
        let mid = |nodes: &[Point3], i: usize, j: usize| {
            p(
                (nodes[i].x.value() + nodes[j].x.value()) / 2.,
                (nodes[i].y.value() + nodes[j].y.value()) / 2.,
                (nodes[i].z.value() + nodes[j].z.value()) / 2.,
            )
        };
        // 5, 6, 7: shared edges 0-1, 1-2, 2-0; 8, 9, 10: a's 0-3, 1-3, 2-3; 11, 12, 13: b's 0-4, 2-4, 1-4.
        for (i, j) in [
            (0, 1),
            (1, 2),
            (2, 0),
            (0, 3),
            (1, 3),
            (2, 3),
            (0, 4),
            (2, 4),
            (1, 4),
        ] {
            let m = mid(&nodes, i, j);
            nodes.push(m);
        }
        VolumeMesh {
            nodes,
            tets: vec![[0, 1, 2, 3], [0, 2, 1, 4]],
            regions: vec!["a".into(), "b".into()],
            boundary: BTreeMap::from([
                ("outer_a".to_string(), vec![[0, 1, 3]]),
                ("outer_b".to_string(), vec![[1, 0, 4]]),
            ]),
            tet_mids: vec![[5, 6, 7, 8, 9, 10], [7, 6, 5, 11, 12, 13]],
            boundary_mids: BTreeMap::from([
                ("outer_a".to_string(), vec![[5, 9, 8]]),
                ("outer_b".to_string(), vec![[5, 11, 13]]),
            ]),
            ..VolumeMesh::default()
        }
    }

    #[test]
    fn dropping_a_region_tags_the_exposed_interface() {
        // oracle: closed form (the contact triangle (0,0,0), (1,0,0), (0,1,0) has area 1/2; its normal out of
        // the kept tet `a`, which lies above it, is -z)
        let m = drop_regions(&bonded_pair(), &["b"]).unwrap();
        assert_eq!(m.regions, ["a"]);
        assert_eq!(m.tets.len(), 1);
        assert_eq!(m.tet_mids.len(), 1);
        assert!(!m.boundary.contains_key("outer_b"));
        assert_eq!(m.boundary["outer_a"].len(), 1);
        let face = &m.boundary["a:b"];
        assert_eq!(face.len(), 1);
        let [p0, p1, p2] = face[0].map(|n| m.nodes[n]);
        let u = [
            p1.x.value() - p0.x.value(),
            p1.y.value() - p0.y.value(),
            p1.z.value() - p0.z.value(),
        ];
        let v = [
            p2.x.value() - p0.x.value(),
            p2.y.value() - p0.y.value(),
            p2.z.value() - p0.z.value(),
        ];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        assert_eq!(n, [0., 0., -1.], "twice the signed area, outward is -z");
        // mid-edge nodes lie on the face's edges
        let mids = &m.boundary_mids["a:b"][0];
        for (k, mid) in mids.iter().enumerate() {
            let (c, d) = (m.nodes[face[0][k]], m.nodes[face[0][(k + 1) % 3]]);
            let q = m.nodes[*mid];
            assert_eq!(q.x.value(), (c.x.value() + d.x.value()) / 2.);
            assert_eq!(q.y.value(), (c.y.value() + d.y.value()) / 2.);
        }
        // no orphan node, every index in range, the kept tet still positive
        let mut used: BTreeSet<usize> = m.tets[0].iter().chain(&m.tet_mids[0]).copied().collect();
        assert_eq!(used.len(), m.nodes.len());
        used.extend(m.boundary.values().flatten().flatten());
        used.extend(m.boundary_mids.values().flatten().flatten());
        assert_eq!(used.len(), m.nodes.len());
        let q = m.tets[0].map(|i| m.nodes[i]);
        assert_eq!(
            rumi_predicates::orient3d(q[0], q[1], q[2], q[3]),
            rumi_predicates::Orientation::Positive
        );
        // an unknown region
        let e = drop_regions(&bonded_pair(), &["nope"]).unwrap_err();
        assert!(
            matches!(&e, rumi_core::Error::Failed { what: "drop", .. }),
            "{e}"
        );
    }

    /// Two 2x2x1 slabs of unit cubes, each cube six Tet10 tets (Kuhn), bonded on `z = 1`: region `a` below and
    /// `b` above, so the interface has eight triangles.
    fn bonded_boxes() -> VolumeMesh {
        // Node ids on a half-unit grid, so the mid-edge nodes are grid points too.
        let id = |x: [usize; 3]| x[0] + 5 * x[1] + 25 * x[2];
        let mut mesh = VolumeMesh::default();
        for k in 0..5 {
            for j in 0..5 {
                for i in 0..5 {
                    mesh.nodes
                        .push(p(i as f64 / 2., j as f64 / 2., k as f64 / 2.));
                }
            }
        }
        for (cz, cy, cx) in (0..2).flat_map(|z| (0..4).map(move |i| (z, i / 2, i % 2))) {
            for (axes, even) in [
                ([0, 1, 2], true),
                ([1, 2, 0], true),
                ([2, 0, 1], true),
                ([0, 2, 1], false),
                ([2, 1, 0], false),
                ([1, 0, 2], false),
            ] {
                let mut at = [2 * cx, 2 * cy, 2 * cz];
                let mut path = [at; 4];
                for (step, axis) in axes.into_iter().enumerate() {
                    at[axis] += 2;
                    path[step + 1] = at;
                }
                if !even {
                    path.swap(1, 2);
                }
                let mid = |i: usize, j: usize| id([0, 1, 2].map(|d| (path[i][d] + path[j][d]) / 2));
                mesh.tets.push(path.map(id));
                mesh.tet_mids.push([
                    mid(0, 1),
                    mid(1, 2),
                    mid(2, 0),
                    mid(0, 3),
                    mid(1, 3),
                    mid(2, 3),
                ]);
                mesh.regions.push(["a", "b"][cz].to_string());
            }
        }
        mesh
    }

    #[test]
    fn dropping_a_region_twice_gives_the_same_faces_in_order() {
        // oracle: property the same input gives the same output; the order is read off the input's cell order
        let boxes = bonded_boxes();
        let first = drop_regions(&boxes, &["b"]).unwrap();
        let faces = &first.boundary["a:b"];
        assert_eq!(faces.len(), 8);
        let owners: Vec<usize> = faces
            .iter()
            .map(|f| {
                let owns = |t: &[usize; 4]| f.iter().all(|n| t.contains(n));
                first
                    .tets
                    .iter()
                    .position(owns)
                    .expect("a kept cell owns the face")
            })
            .collect();
        assert!(owners.is_sorted(), "owning cells, face by face: {owners:?}");
        // The mid-edge nodes come in the same order: the i-th are those of the i-th face's edges.
        let mids = &first.boundary_mids["a:b"];
        assert_eq!(mids.len(), faces.len());
        for (f, m) in faces.iter().zip(mids) {
            for (e, n) in m.iter().enumerate() {
                let (a, b) = (first.nodes[f[e]], first.nodes[f[(e + 1) % 3]]);
                let half = |a: Length, b: Length| (a.value() + b.value()) / 2.;
                assert_eq!(
                    first.nodes[*n],
                    p(half(a.x, b.x), half(a.y, b.y), half(a.z, b.z))
                );
            }
        }
        assert!(
            drop_regions(&boxes, &["b"]).unwrap() == first,
            "a second call"
        );
    }

    type Grid = [usize; 3];

    /// `n` hexes along i, j and k, node `(i, j, k)` at `at(i, j, k)`, i closed on itself when `ring`. One region,
    /// and the faces at `k = 0` and `k = n[2]` tagged `<region>:k0` and `<region>:k1`, the rest `<region>:side`,
    /// each wound outward.
    fn block(region: &str, n: Grid, ring: bool, at: impl Fn(Grid) -> Point3) -> VolumeMesh {
        let ni = if ring { n[0] } else { n[0] + 1 };
        let id = |i: usize, j: usize, k: usize| i % ni + ni * (j + (n[1] + 1) * k);
        let mut m = VolumeMesh::default();
        for k in 0..=n[2] {
            for j in 0..=n[1] {
                for i in 0..ni {
                    m.nodes.push(at([i, j, k]));
                }
            }
        }
        for k in 0..n[2] {
            for j in 0..n[1] {
                for i in 0..n[0] {
                    let c = |k| {
                        [
                            id(i, j, k),
                            id(i + 1, j, k),
                            id(i + 1, j + 1, k),
                            id(i, j + 1, k),
                        ]
                    };
                    let (lo, hi) = (c(k), c(k + 1));
                    let h = [lo[0], lo[1], lo[2], lo[3], hi[0], hi[1], hi[2], hi[3]];
                    m.hexes.push(h);
                    m.regions.push(region.to_string());
                    let sides = [
                        (k == 0, "k0", [0, 3, 2, 1]),
                        (k + 1 == n[2], "k1", [4, 5, 6, 7]),
                        (j == 0, "side", [0, 1, 5, 4]),
                        (!ring && i + 1 == n[0], "side", [1, 2, 6, 5]),
                        (j + 1 == n[1], "side", [2, 3, 7, 6]),
                        (!ring && i == 0, "side", [3, 0, 4, 7]),
                    ];
                    for (outer, name, f) in sides {
                        if outer {
                            m.boundary_quads
                                .entry(format!("{region}:{name}"))
                                .or_default()
                                .push(f.map(|l| h[l]));
                        }
                    }
                }
            }
        }
        m
    }

    /// A brick of unit cubes, `nx` by `ny` by one, from `(0, y0, z0)`.
    fn brick(region: &str, nx: usize, ny: usize, y0: f64, z0: f64) -> VolumeMesh {
        block(region, [nx, ny, 1], false, |[i, j, k]| {
            p(i as f64, y0 + j as f64, z0 + k as f64)
        })
    }

    const SECTORS: usize = 12;

    /// A ring of hexes between radii `r0` and `r1`, `rows` high in z, turned by `turn` rad. `k` runs inward in
    /// radius (from `r1`), so `<region>:k0` is the outer face and `<region>:k1` the inner one.
    fn annulus(region: &str, r0: f64, r1: f64, rows: usize, z0: f64, turn: f64) -> VolumeMesh {
        block(region, [SECTORS, rows, 1], true, |[i, j, k]| {
            let t = turn + std::f64::consts::TAU * i as f64 / SECTORS as f64;
            let r = [r1, r0][k];
            p(r * t.cos(), r * t.sin(), z0 + 0.5 * j as f64)
        })
    }

    /// Each face of the hexes is shared by two of them or is one boundary quad, and no boundary quad is interior.
    fn assert_closed(m: &VolumeMesh) {
        let key = |mut f: [usize; 4]| {
            f.sort_unstable();
            f
        };
        let mut faces: BTreeMap<[usize; 4], usize> = BTreeMap::new();
        for h in &m.hexes {
            for f in [
                [0, 3, 2, 1],
                [4, 5, 6, 7],
                [0, 1, 5, 4],
                [1, 2, 6, 5],
                [2, 3, 7, 6],
                [3, 0, 4, 7],
            ] {
                *faces.entry(key(f.map(|l| h[l]))).or_default() += 1;
            }
        }
        let mut open: Vec<_> = faces
            .iter()
            .filter(|(_, n)| **n == 1)
            .map(|(f, _)| *f)
            .collect();
        assert!(faces.values().all(|n| *n <= 2));
        let mut tagged: Vec<_> = m
            .boundary_quads
            .values()
            .flatten()
            .map(|q| key(*q))
            .collect();
        open.sort_unstable();
        tagged.sort_unstable();
        assert_eq!(
            open, tagged,
            "the unshared faces are exactly the tagged ones"
        );
        let used: BTreeSet<usize> = m.hexes.iter().flatten().copied().collect();
        assert_eq!(used.len(), m.nodes.len(), "every node is a cell's");
    }

    fn mm(x: f64) -> Length {
        Length::new(x)
    }

    #[test]
    fn two_bricks_weld_into_one_closed_mesh() {
        // oracle: arithmetic (3 x 2 faces share 12 nodes: 24 + 24 - 12 = 36)
        let a = brick("a", 3, 2, 0., 0.);
        let mut b = brick("b", 3, 2, 0., 1.);
        for n in &mut b.nodes {
            n.x = mm(n.x.value() + 1e-3); // within reach: a's positions are kept
        }
        let m = weld(&a, "a:k1", &b, "b:k0", mm(3e-3)).unwrap();
        assert_eq!(m.nodes.len(), 36);
        assert_eq!(m.nodes[..24], a.nodes[..]);
        assert_eq!(m.hexes.len(), 12);
        assert_eq!(m.regions, [["a"; 6], ["b"; 6]].concat());
        assert_eq!(
            m.face_tags(),
            ["a:k0", "a:side", "b:k1", "b:side"],
            "the welded faces are interior"
        );
        assert_closed(&m);
    }

    #[test]
    fn a_tet10_and_pyramid_mesh_keeps_its_mid_edge_nodes() {
        // oracle: property `a`'s ids and positions are kept, so its mid-edge tables are unchanged
        // A pyramid on the square z = 0 with its apex below, and a Tet10 apart from it; `b` is one hex on top.
        let corners = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
        let mut a = VolumeMesh {
            nodes: corners.iter().map(|&(x, y)| p(x, y, 0.)).collect(),
            ..VolumeMesh::default()
        };
        a.nodes.push(p(0.5, 0.5, -1.));
        a.pyramids = vec![[0, 1, 2, 3, 4]];
        a.boundary_quads.insert("rim:a".into(), vec![[0, 1, 2, 3]]);
        let mut tet = bonded_pair();
        for n in &mut tet.nodes {
            n.x = mm(n.x.value() + 5.);
        }
        a.tets = vec![tet.tets[0].map(|n| n + 5)];
        a.tet_mids = vec![tet.tet_mids[0].map(|n| n + 5)];
        a.nodes.extend(&tet.nodes);
        a.boundary.insert(
            "outer".into(),
            vec![tet.boundary["outer_a"][0].map(|n| n + 5)],
        );
        a.boundary_mids.insert(
            "outer".into(),
            vec![tet.boundary_mids["outer_a"][0].map(|n| n + 5)],
        );
        a.regions = vec!["a".into(), "a".into()];
        let b = brick("b", 1, 1, 0., 0.);
        let m = weld(&a, "rim:a", &b, "b:k0", mm(3e-3)).unwrap();
        assert_eq!(m.nodes.len(), a.nodes.len() + 4);
        assert_eq!(m.nodes[..a.nodes.len()], a.nodes[..]);
        assert_eq!(m.tets, a.tets);
        assert_eq!(m.tet_mids, a.tet_mids);
        assert_eq!(m.pyramids, a.pyramids);
        assert_eq!(m.boundary, a.boundary);
        assert_eq!(m.boundary_mids, a.boundary_mids);
        let n = a.nodes.len();
        assert_eq!(m.hexes, [[0, 1, 2, 3, n, n + 1, n + 3, n + 2]]);
    }

    /// `weld`'s refusal, as text.
    fn refusal(a: &VolumeMesh, b: &VolumeMesh, reach: f64) -> String {
        let e = weld(a, "a:k1", b, "b:k0", mm(reach)).expect_err("refused");
        assert!(
            matches!(&e, rumi_core::Error::Failed { what: "weld", .. }),
            "{e}"
        );
        let e = e.to_string();
        assert!(e.contains("a:k1") && e.contains("b:k0"), "{e}");
        e
    }

    #[test]
    fn a_grid_with_one_more_row_is_refused_naming_the_counts() {
        // oracle: arithmetic (3 x 2 = 6 quads on 12 nodes, 3 x 3 = 9 quads on 16)
        let e = refusal(&brick("a", 3, 2, 0., 0.), &brick("b", 3, 3, 0., 1.), 3e-3);
        for count in ["6 quads", "12 nodes", "9 quads", "16 nodes"] {
            assert!(e.contains(count), "{count}: {e}");
        }
    }

    #[test]
    fn a_grid_shifted_by_a_row_is_refused_naming_the_distance() {
        // oracle: arithmetic (the far row is 1 mm from the nearest node of `a`)
        let (a, b) = (brick("a", 3, 2, 0., 0.), brick("b", 3, 2, 1., 1.));
        let e = refusal(&a, &b, 3e-3);
        assert!(e.contains("1 mm"), "{e}");
        // and no reach makes it one to one
        let e = refusal(&a, &b, 10.);
        assert!(e.contains("12 nodes") && e.contains("8 nodes"), "{e}");
    }

    #[test]
    fn a_ring_turned_by_a_third_of_a_cell_is_refused_naming_the_distance() {
        // oracle: closed form (the chord of a third of a 30 deg sector on radius 1 mm: 2 sin(5 deg) = 0.174311 mm)
        let a = annulus("a", 1., 2., 2, 0., 0.);
        // `a`'s inner face is the radius `b`'s outer face is on.
        let third = std::f64::consts::TAU / (3. * SECTORS as f64);
        let b = annulus("b", 0.5, 1., 2, 0., third);
        let e = refusal(&a, &b, 3e-3);
        assert!(e.contains("0.1743"), "{e}");
        // the distance is all that is wrong: a longer reach pulls it into place
        let m = weld(&a, "a:k1", &b, "b:k0", mm(0.2)).unwrap();
        assert_closed(&m);
    }

    #[test]
    fn quads_that_do_not_match_are_refused() {
        // oracle: property the welded quads of `b` are quads of `a`
        let (a, mut b) = (brick("a", 2, 1, 0., 0.), brick("b", 2, 1, 0., 1.));
        b.boundary_quads.get_mut("b:k0").unwrap()[0].swap(0, 1);
        let e = refusal(&a, &b, 3e-3);
        assert!(e.contains("quads do not match"), "{e}");
    }

    #[test]
    fn a_tag_with_no_quads_or_with_triangles_is_refused_naming_it() {
        // oracle: the item's behaviour (two quad faces; a refusal names what is wrong)
        let (a, b) = (brick("a", 1, 1, 0., 0.), brick("b", 1, 1, 0., 1.));
        let e = weld(&a, "nope", &b, "b:k0", mm(3e-3)).unwrap_err();
        assert!(e.to_string().contains("nope"), "{e}");
        let mut tri = a.clone();
        tri.boundary.insert("a:k1".into(), vec![[4, 5, 6]]);
        let e = refusal(&tri, &b, 3e-3);
        assert!(e.contains("1 triangle"), "{e}");
    }
}
