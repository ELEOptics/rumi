//! Volume meshes: `Point3` nodes in mm, Tet4 or Tet10 elements (plus Hex8, Wedge6 and Pyramid5 cells), boundary
//! Tri3 or Tri6 (plus Quad4) grouped by face tag.
//!
//! Node order is VTK (`CONVENTIONS.md`, Meshes): every Tet4 is positively oriented.

use std::collections::{BTreeMap, BTreeSet};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Length, Point3};
use rumi_predicates::Orientation;

pub mod export;
pub mod interface;
pub mod merge;
pub mod msh;
pub mod vtk;

pub use export::{
    BaseShakeRecord, ExportDetail, ExportFields, ExportSeries, FaceField, FieldExport, FullExport,
    FullFace, ModalExport, ModalFace, ModalFields, ModeRecord, RegionField, RegionStress,
    SeriesFace, ShakeFields, SupportForce, SupportKind, SupportReaction, write_export,
    write_export_fields, write_export_modal, write_export_series,
};
pub use interface::{Interface, SplitRecord, split_interface, split_interfaces, split_records};
pub use merge::merge;
pub use msh::read_msh;
pub use vtk::{write_vtk, write_vtk_surface};

/// A volume mesh of tets, hexes, wedges and pyramids with its tagged boundary triangles and quads.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VolumeMesh {
    /// Node coordinates, in mm. Elements index into this.
    pub nodes: Vec<Point3>,
    /// Each tet's four corner nodes in VTK_TETRA order, positively oriented; a Tet10's mid-edge nodes are in
    /// `tet_mids` (ADR-0024).
    pub tets: Vec<[usize; 4]>,
    /// Each hex's eight nodes in VTK_HEXAHEDRON order (ADR-0058).
    pub hexes: Vec<[usize; 8]>,
    /// Each wedge's six nodes in VTK_WEDGE order (ADR-0058).
    pub wedges: Vec<[usize; 6]>,
    /// Each pyramid's five nodes in VTK_PYRAMID order: the base counter-clockwise seen from the apex, which is
    /// last (ADR-0106). Empty on a mesh without them.
    pub pyramids: Vec<[usize; 5]>,
    /// The region of each cell, in ADR-0058's cell order: tets, then hexes, then wedges, then pyramids
    /// (ADR-0106; hex `i` is cell `tets.len() + i`). For a tet-only mesh that is parallel to `tets` (`gmsh:<volume entity tag>` for a
    /// Gmsh mesh). Opaque.
    pub regions: Vec<String>,
    /// Each boundary triangle's three corner nodes by face tag; a Tri6's mid-edge nodes are in `boundary_mids`
    /// (ADR-0024). Face tags (`gmsh:<surface id>` for a Gmsh mesh) are opaque.
    /// Interior surfaces (shared by two regions) are not boundary and are not here.
    pub boundary: BTreeMap<String, Vec<[usize; 3]>>,
    /// Each boundary quad's four corner nodes in VTK_QUAD order by face tag, beside `boundary`; a tag may be in
    /// either map or both (ADR-0058).
    pub boundary_quads: BTreeMap<String, Vec<[usize; 4]>>,
    /// Tet10 mid-edge nodes, parallel to `tets`, in VTK_QUADRATIC_TETRA edge order (edges 0-1, 1-2, 2-0, 0-3,
    /// 1-3, 2-3 of the corners). Empty for a Tet4 mesh (ADR-0024).
    pub tet_mids: Vec<[usize; 6]>,
    /// Mid-edge nodes of each boundary triangle (edges 0-1, 1-2, 2-0), parallel to `boundary` per tag. Empty
    /// for a Tet4 mesh (ADR-0024).
    pub boundary_mids: BTreeMap<String, Vec<[usize; 3]>>,
}

/// A closed triangle surface: `Point3` nodes in mm and outward Tri3 by face tag, in the shape of
/// [`VolumeMesh::boundary`], plus the face tags of each shell.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurfaceMesh {
    /// Node coordinates, in mm. Triangles index into this.
    pub nodes: Vec<Point3>,
    /// Each triangle's three corner nodes by face tag, outward (counter-clockwise seen from outside).
    pub boundary: BTreeMap<String, Vec<[usize; 3]>>,
    /// The face tags of each shell, outer shell first, so a checker can take one shell's volume.
    pub shells: Vec<Vec<String>>,
    /// The genus of each shell, parallel to `shells`; a shell with no entry is genus 0. `SurfaceEuler` wants
    /// V - E + F = 2 (1 - genus) per shell.
    pub genus: Vec<u32>,
}

impl VolumeMesh {
    /// How many cells the mesh has, of every kind: the length `regions` must have.
    pub fn cell_count(&self) -> usize {
        self.tets.len() + self.hexes.len() + self.wedges.len() + self.pyramids.len()
    }

    /// True when every cell is a tet, as on a mesh with no cell.
    pub fn is_all_tets(&self) -> bool {
        self.hexes.is_empty() && self.wedges.is_empty() && self.pyramids.is_empty()
    }

    /// The distinct nodes of boundary face `tag`, ascending: its triangles' and quads' corners, plus the
    /// triangles' mid-edge nodes when `with_mids`. Empty for a tag the mesh does not have.
    pub fn face_nodes(&self, tag: &str, with_mids: bool) -> Vec<usize> {
        let mut nodes = BTreeSet::new();
        for tri in self.boundary.get(tag).into_iter().flatten() {
            nodes.extend(tri);
        }
        for quad in self.boundary_quads.get(tag).into_iter().flatten() {
            nodes.extend(quad);
        }
        if with_mids {
            for mids in self.boundary_mids.get(tag).into_iter().flatten() {
                nodes.extend(mids);
            }
        }
        nodes.into_iter().collect()
    }

    /// Every boundary face tag, sorted, once each: the union of `boundary`'s and `boundary_quads`' tags.
    pub fn face_tags(&self) -> Vec<&str> {
        let tags: BTreeSet<&str> = self
            .boundary
            .keys()
            .chain(self.boundary_quads.keys())
            .map(String::as_str)
            .collect();
        tags.into_iter().collect()
    }
}

/// A coordinate axis of the part's right-handed frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The x axis.
    X,
    /// The y axis.
    Y,
    /// The z axis.
    Z,
}

/// The plane `axis = at`. Selects every boundary face lying in it (within `rumi_core::tolerance::COINCIDENT`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacePlane {
    /// The axis normal to the plane.
    pub axis: Axis,
    /// The plane's coordinate along `axis`.
    pub at: Length,
}

impl FacePlane {
    /// True when `p` lies in the plane, within `rumi_core::tolerance::COINCIDENT`.
    pub fn contains(&self, p: &Point3) -> bool {
        let c = match self.axis {
            Axis::X => p.x,
            Axis::Y => p.y,
            Axis::Z => p.z,
        };
        (c.value() - self.at.value()).abs() <= COINCIDENT.length().value()
    }
}

/// The value `map` gives each cell's region, parallel to `mesh.regions` (ADR-0058's cell order). `what` names the values in errors
/// (e.g. `"conductivity"`).
///
/// A region with no entry, or an entry naming no region (a typo), is `Error::Failed { what: "material" }`;
/// one error names every missing region and every unused key, each once, sorted by name.
pub fn per_region<T: Clone>(
    mesh: &VolumeMesh,
    map: &BTreeMap<String, T>,
    what: &str,
) -> Result<Vec<T>, rumi_core::Error> {
    let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    let missing: Vec<&str> = regions
        .iter()
        .copied()
        .filter(|r| !map.contains_key(*r))
        .collect();
    let unused: Vec<&str> = map
        .keys()
        .map(String::as_str)
        .filter(|k| !regions.contains(k))
        .collect();
    let mut problems = Vec::new();
    if !missing.is_empty() {
        problems.push(format!("regions with no {what}: {}", missing.join(", ")));
    }
    if !unused.is_empty() {
        problems.push(format!(
            "{what} for no region of the mesh: {}",
            unused.join(", ")
        ));
    }
    if !problems.is_empty() {
        return Err(rumi_core::Error::Failed {
            what: "material",
            detail: problems.join("; "),
        });
    }
    Ok(mesh.regions.iter().map(|r| map[r].clone()).collect())
}

/// Why a mesh could not be read.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// The file does not follow the format. `what` says where and what was expected.
    Parse {
        /// The section and the expectation that failed.
        what: String,
    },
    /// An element type the reader does not handle (Gmsh element type number).
    UnsupportedElement {
        /// Gmsh element type, e.g. 11 for a 10-node tet.
        element_type: u64,
    },
    /// A Tet4 whose signed volume is not positive: inverted (`Negative`) or flat (`Zero`).
    NonPositiveTet {
        /// The element's tag in the file.
        element_tag: u64,
        /// Its exact orientation.
        orientation: Orientation,
    },
    /// A conformal interface that cannot be split into face pairs ([`split_interface`], ADR-0067): an
    /// unknown region, two equal regions, regions that share no triangle, or a third region on the rim.
    Interface {
        /// What is wrong, naming the regions and nodes.
        what: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Parse { what } => write!(f, "malformed mesh: {what}"),
            Error::UnsupportedElement { element_type } => write!(
                f,
                "unsupported Gmsh element type {element_type}; mesh with first- or second-order tets (type 4 or 11)"
            ),
            Error::NonPositiveTet {
                element_tag,
                orientation,
            } => write!(
                f,
                "tet {element_tag} is not positively oriented ({orientation:?}); \
                 check the node order is VTK_TETRA and the element is not degenerate"
            ),
            Error::Interface { what } => write!(f, "cannot split the interface: {what}"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_nodes_with_and_without_mids() {
        // oracle: spec ADR-0024 (corners from `boundary`, mid-edge nodes from `boundary_mids`, distinct)
        // Two triangles sharing the edge 1-2; their shared mid-edge node 6 appears once.
        let mesh = VolumeMesh {
            boundary: BTreeMap::from([("a".to_string(), vec![[0, 1, 2], [2, 1, 3]])]),
            boundary_mids: BTreeMap::from([("a".to_string(), vec![[4, 6, 5], [6, 7, 8]])]),
            ..VolumeMesh::default()
        };
        assert_eq!(mesh.face_nodes("a", false), [0, 1, 2, 3]);
        assert_eq!(mesh.face_nodes("a", true), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(mesh.face_nodes("b", true), Vec::<usize>::new());
    }

    #[test]
    fn face_nodes_includes_quads() {
        // oracle: spec ADR-0058 (`face_nodes` covers both boundary maps, distinct, ascending)
        // A tri and a quad of tag `a` share nodes 1 and 2; tag `q` is quad-only.
        let mesh = VolumeMesh {
            boundary: BTreeMap::from([("a".to_string(), vec![[0, 1, 2]])]),
            boundary_quads: BTreeMap::from([
                ("a".to_string(), vec![[1, 3, 4, 2]]),
                ("q".to_string(), vec![[5, 6, 7, 8]]),
            ]),
            ..VolumeMesh::default()
        };
        assert_eq!(mesh.face_nodes("a", false), [0, 1, 2, 3, 4]);
        assert_eq!(mesh.face_nodes("q", true), [5, 6, 7, 8]);
    }

    #[test]
    fn face_tags_unions_both_maps() {
        // oracle: spec ADR-0058 (`face_tags` lists the union of both maps' tags, sorted, once each)
        let mesh = VolumeMesh {
            boundary: BTreeMap::from([
                ("b".to_string(), vec![[0, 1, 2]]),
                ("a".to_string(), vec![]),
            ]),
            boundary_quads: BTreeMap::from([
                ("b".to_string(), vec![[0, 1, 2, 3]]),
                ("c".to_string(), vec![[0, 1, 2, 3]]),
            ]),
            ..VolumeMesh::default()
        };
        assert_eq!(mesh.face_tags(), ["a", "b", "c"]);
        assert!(VolumeMesh::default().face_tags().is_empty());
    }

    #[test]
    fn cell_count_counts_every_kind() {
        // oracle: spec ADR-0058 (a mesh's cells are its tets, hexes and wedges)
        assert_eq!(VolumeMesh::default().cell_count(), 0);
        let mesh = VolumeMesh {
            tets: vec![[0; 4]; 1],
            hexes: vec![[0; 8]; 2],
            wedges: vec![[0; 6]; 4],
            ..VolumeMesh::default()
        };
        assert_eq!(mesh.cell_count(), 7);
    }

    #[test]
    fn is_all_tets_is_false_with_a_hex_or_a_wedge() {
        // oracle: spec ADR-0058 (hexes and wedges are the cells that are not tets)
        let tets = VolumeMesh {
            tets: vec![[0; 4]; 1],
            ..VolumeMesh::default()
        };
        assert!(tets.is_all_tets());
        assert!(VolumeMesh::default().is_all_tets());
        let hex = VolumeMesh {
            hexes: vec![[0; 8]],
            ..tets.clone()
        };
        assert!(!hex.is_all_tets());
        let wedge = VolumeMesh {
            wedges: vec![[0; 6]],
            ..tets
        };
        assert!(!wedge.is_all_tets());
    }

    #[test]
    fn face_plane_contains_on_and_off() {
        let plane = FacePlane {
            axis: Axis::Z,
            at: Length::new(10.0),
        };
        let tol = COINCIDENT.length().value();
        let p = |z: f64| Point3 {
            x: Length::new(1.0),
            y: Length::new(2.0),
            z: Length::new(z),
        };
        assert!(plane.contains(&p(10.0)));
        assert!(plane.contains(&p(10.0 + 0.5 * tol)));
        assert!(!plane.contains(&p(10.0 + 2.0 * tol)));
        assert!(!plane.contains(&p(9.0)));
    }

    #[test]
    fn per_region_names_every_missing_region() {
        // Only `regions` matters to `per_region`.
        let mesh = VolumeMesh {
            regions: ["metal", "glass", "metal", "foam", "glass"]
                .map(String::from)
                .to_vec(),
            ..VolumeMesh::default()
        };
        let mut map = BTreeMap::from([("metal".to_string(), 1)]);
        match per_region(&mesh, &map, "conductivity") {
            Err(rumi_core::Error::Failed { what, detail }) => {
                assert_eq!(what, "material");
                assert!(detail.contains("foam, glass"), "{detail}");
            }
            other => panic!("want one Error::Failed naming foam and glass, got {other:?}"),
        }
        // Keys for no region are named in the same error.
        map.insert("glas".to_string(), 2);
        map.insert("metl".to_string(), 3);
        match per_region(&mesh, &map, "conductivity") {
            Err(rumi_core::Error::Failed { what, detail }) => {
                assert_eq!(what, "material");
                assert!(detail.contains("foam, glass"), "{detail}");
                assert!(detail.contains("glas, metl"), "{detail}");
            }
            other => {
                panic!("want one Error::Failed naming foam, glass, glas and metl, got {other:?}")
            }
        }
        map.insert("glass".to_string(), 4);
        map.insert("foam".to_string(), 5);
        map.remove("glas");
        map.remove("metl");
        assert_eq!(
            per_region(&mesh, &map, "conductivity"),
            Ok(vec![1, 4, 1, 5, 4])
        );
    }

    #[test]
    fn per_region_names_each_missing_region_once() {
        // oracle: spec per_region's rustdoc (every missing region and unused key, each once, sorted by name)
        let mesh = VolumeMesh {
            regions: ["glass", "metal", "foam", "glass", "foam"]
                .map(String::from)
                .to_vec(),
            ..VolumeMesh::default()
        };
        let map = BTreeMap::from([("metal".to_string(), 1)]);
        match per_region(&mesh, &map, "conductivity") {
            Err(rumi_core::Error::Failed { what, detail }) => {
                assert_eq!(what, "material");
                assert_eq!(detail.matches("glass").count(), 1, "{detail}");
                assert_eq!(detail.matches("foam").count(), 1, "{detail}");
                assert!(detail.contains("foam, glass"), "{detail}");
            }
            other => {
                panic!("want one Error::Failed naming foam and glass once each, got {other:?}")
            }
        }
    }

    #[test]
    fn per_region_names_sorted_by_name() {
        // oracle: spec per_region's rustdoc (each once, sorted by name, not mesh order)
        let mesh = VolumeMesh {
            regions: ["glass", "metal", "foam"].map(String::from).to_vec(),
            ..VolumeMesh::default()
        };
        let map = BTreeMap::from([
            ("metal".to_string(), 1),
            ("metl".to_string(), 2),
            ("glas".to_string(), 3),
        ]);
        match per_region(&mesh, &map, "conductivity") {
            Err(rumi_core::Error::Failed { what, detail }) => {
                assert_eq!(what, "material");
                assert_eq!(
                    detail,
                    "regions with no conductivity: foam, glass; \
                     conductivity for no region of the mesh: glas, metl"
                );
            }
            other => panic!("want one Error::Failed with names sorted, got {other:?}"),
        }
    }
}
