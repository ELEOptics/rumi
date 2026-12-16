//! [`merge`]: two meshes as one.

use std::collections::{BTreeMap, BTreeSet};

use crate::VolumeMesh;

/// `a` with `b`'s nodes, cells, regions, boundary tags and mid-edge nodes appended; `b`'s node ids are offset by
/// `a`'s node count. Cells keep ADR-0058's order (tets, then hexes, then wedges), so `regions` is rebuilt to
/// match. A boundary tag or region name in both meshes, or a mesh whose `regions` is not one per cell, is
/// `Error::Failed { what: "merge" }` naming it.
pub fn merge(a: &VolumeMesh, b: &VolumeMesh) -> Result<VolumeMesh, rumi_core::Error> {
    for (name, m) in [("a", a), ("b", b)] {
        let cells = m.tets.len() + m.hexes.len() + m.wedges.len();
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
    let (at, ah) = (a.tets.len(), a.hexes.len());
    let (bt, bh) = (b.tets.len(), b.hexes.len());
    let mut regions = Vec::new();
    let (ra, rb) = (&a.regions, &b.regions);
    regions.extend_from_slice(&ra[..at]);
    regions.extend_from_slice(&rb[..bt]);
    regions.extend_from_slice(&ra[at..at + ah]);
    regions.extend_from_slice(&rb[bt..bt + bh]);
    regions.extend_from_slice(&ra[at + ah..]);
    regions.extend_from_slice(&rb[bt + bh..]);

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

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Length, Point3};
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
}
