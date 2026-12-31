//! Invariant checkers (E2-05, E4-02). [`Validate::validate`] runs the checks a structure has and returns a
//! [`Report`]: the checks that ran and their violations, each naming the check, the element or face and why.
//!
//! A report records what ran because a report from no check must not read as a pass (No fake numbers):
//! [`Report::is_pass`] is true only when at least one check ran and none found a violation.

use std::fmt;

use rumi_brep::Brep;
use rumi_mesh::{SurfaceMesh, VolumeMesh};

/// The [`rumi_brep::BrepChecker`] that runs `Check::BREP` (ADR-0026); pass it to `BrepBuilder::new`.
pub use brep::BrepChecks;
pub use cells::validate_cells;
pub use delaunay::constrained_delaunay;
pub use folded::{Folded, SolveFor, folded};
pub use inspect::{AspectRatio, Inspection, TetQuality, WORST, inspect};
pub use quality::{LowAngles, low_angles};
pub use regions::{INTERFACE_TAG, failing_region, region_mesh, validate_regions};

mod brep;
mod cells;
mod delaunay;
mod folded;
mod inspect;
mod mesh;
mod quality;
mod regions;
mod surface;
mod topology;

/// One invariant check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Check {
    /// Every cell (tet, hex, wedge, pyramid), triangle and quad index, mid-edge nodes included, lies within `nodes`,
    /// `regions` has one entry per cell, and `tet_mids` and `boundary_mids` are parallel to their corner arrays
    /// (`boundary_mids` is empty when `tet_mids` is; with wedges or pyramids, a tag with no tet's face needs
    /// none).
    Index,
    /// Every tet is positively oriented, every hex and wedge corner and pyramid base corner is right-handed, every
    /// boundary triangle and quad is wound with the outward normal (`CONVENTIONS.md`, Meshes), and the two cells
    /// of a shared face wind it oppositely: they lie on opposite sides of it.
    Orientation,
    /// No two nodes coincide, no cell repeats, and no face is in more than two cells.
    Conformity,
    /// The tagged boundary triangles and quads, as node sets, are exactly the skin: the faces in exactly one cell.
    Watertightness,
    /// The cells around each edge and each vertex are connected through shared faces.
    Manifoldness,
    /// 2·χ(M) = χ(∂M), counted in integers (V − E + F − C of the cells against V − E + F of the skin).
    Euler,
    /// B-rep: every id resolves, loops and faces agree on membership, edges' trims and vertices' edges match,
    /// and stored trim kinds agree with the edge's trim count (spec E1-06, Checkers).
    Referential,
    /// B-rep: per shell, V − E + F − R = 2 (1 − genus), counted in integers (Mäntylä 1988, ch. 2).
    EulerPoincare,
    /// B-rep: consecutive trims of a loop meet in parameter space and in 3D.
    LoopClosure,
    /// B-rep: every edge has two trims of opposite sense; each `Singular` trim has equal vertices (E1-06).
    TrimSense,
    /// B-rep: each edge's ends lie within tolerance of its vertices.
    VertexOnEdge,
    /// B-rep: each pcurve through its surface lies on its edge within tolerance.
    PcurveOnEdge,
    /// Surface mesh: each undirected edge is in exactly two triangles, one in each direction.
    ClosedManifold,
    /// Surface mesh: the signed volume of each shell is positive (outward winding).
    SurfaceOrientation,
    /// Surface mesh: no two nodes within `COINCIDENT`.
    SurfaceCoincident,
    /// Surface mesh: per shell, V - E + F = 2(1 - genus), counted in integers; the genus is from
    /// `SurfaceMesh::genus` (0 when absent).
    SurfaceEuler,
    /// Volume mesh: every face of two tets that is not a boundary face is locally Delaunay (`insphere`, E4-02).
    /// Not in [`Check::ALL`] (ADR-0021): Gmsh's meshes need not be Delaunay. Run by [`constrained_delaunay`].
    ConstrainedDelaunay,
    /// Volume mesh: every Hex8 and Wedge6 corner and Pyramid5 base corner has a positive Jacobian, decided exactly (spec E4-13). Not in
    /// [`Check::ALL`] (ADR-0021). Run by [`validate_cells`].
    CellJacobian,
    /// Volume mesh: no face is in more than two cells, two cells sharing a face wind it oppositely, the faces of one cell are exactly the tagged boundary
    /// triangles and quads, and the tagged boundary is closed (spec E4-13). Not in [`Check::ALL`]. Run by
    /// [`validate_cells`].
    CellFaces,
}

impl Check {
    /// Every check, in the order a full validation runs them.
    pub const ALL: [Check; 6] = [
        Check::Index,
        Check::Orientation,
        Check::Conformity,
        Check::Watertightness,
        Check::Manifoldness,
        Check::Euler,
    ];

    /// The B-rep checks, in the order a B-rep validation runs them. Not in [`Check::ALL`], which stays the
    /// six mesh checks (ADR-0021).
    pub const BREP: [Check; 6] = [
        Check::Referential,
        Check::EulerPoincare,
        Check::LoopClosure,
        Check::TrimSense,
        Check::VertexOnEdge,
        Check::PcurveOnEdge,
    ];

    /// The surface-mesh checks, in the order a surface validation runs them. Not in [`Check::ALL`], which
    /// stays the six volume-mesh checks (ADR-0021): a surface mesh has no tets.
    pub const SURFACE: [Check; 4] = [
        Check::ClosedManifold,
        Check::SurfaceOrientation,
        Check::SurfaceCoincident,
        Check::SurfaceEuler,
    ];
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Check::Index => "index",
            Check::Orientation => "orientation",
            Check::Conformity => "conformity",
            Check::Watertightness => "watertightness",
            Check::Manifoldness => "manifoldness",
            Check::Euler => "euler",
            Check::Referential => "referential",
            Check::EulerPoincare => "euler-poincare",
            Check::LoopClosure => "loop-closure",
            Check::TrimSense => "trim-sense",
            Check::VertexOnEdge => "vertex-on-edge",
            Check::PcurveOnEdge => "pcurve-on-edge",
            Check::ClosedManifold => "closed-manifold",
            Check::SurfaceOrientation => "surface-orientation",
            Check::SurfaceCoincident => "surface-coincident",
            Check::SurfaceEuler => "surface-euler",
            Check::ConstrainedDelaunay => "constrained-delaunay",
            Check::CellJacobian => "cell-jacobian",
            Check::CellFaces => "cell-faces",
        })
    }
}

/// Where a violation is: a node, a tet, or a boundary triangle by face tag and index within it, or a B-rep
/// entity by its index in its arena.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Site {
    /// The node at this index in `nodes`.
    Node(usize),
    /// The tet at this index in `tets`.
    Tet(usize),
    /// The edge between these two nodes (indices into `nodes`).
    Edge(usize, usize),
    /// A triangle of the mesh, by its three node indices (a skin face, tagged or not).
    Triangle([usize; 3]),
    /// The mesh as a whole.
    Mesh,
    /// Triangle `triangle` of boundary face `tag`.
    Face {
        /// The face tag (a key of `boundary`).
        tag: String,
        /// The triangle's index within the face's list.
        triangle: usize,
    },
    /// The B-rep vertex at this index.
    BrepVertex(usize),
    /// The B-rep edge at this index.
    BrepEdge(usize),
    /// The B-rep trim at this index.
    BrepTrim(usize),
    /// The B-rep loop at this index.
    BrepLoop(usize),
    /// The B-rep face at this index.
    BrepFace(usize),
    /// The B-rep shell at this index.
    BrepShell(usize),
    /// The B-rep as a whole.
    Brep,
    /// The cell at this index in ADR-0058's cell order: tets, then hexes, then wedges, then pyramids.
    Cell(usize),
}

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Site::Node(n) => write!(f, "node {n}"),
            Site::Tet(t) => write!(f, "tet {t}"),
            Site::Edge(a, b) => write!(f, "edge {a}-{b}"),
            Site::Triangle([a, b, c]) => write!(f, "triangle {a}-{b}-{c}"),
            Site::Mesh => f.write_str("mesh"),
            Site::Face { tag, triangle } => write!(f, "face {tag:?} triangle {triangle}"),
            Site::BrepVertex(i) => write!(f, "brep vertex {i}"),
            Site::BrepEdge(i) => write!(f, "brep edge {i}"),
            Site::BrepTrim(i) => write!(f, "brep trim {i}"),
            Site::BrepLoop(i) => write!(f, "brep loop {i}"),
            Site::BrepFace(i) => write!(f, "brep face {i}"),
            Site::BrepShell(i) => write!(f, "brep shell {i}"),
            Site::Brep => f.write_str("brep"),
            Site::Cell(i) => write!(f, "cell {i}"),
        }
    }
}

/// One failed invariant: which check, where, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The check that found it.
    pub check: Check,
    /// The element or face it is at.
    pub site: Site,
    /// Why, as a predicate on the site (`is wound inward`).
    pub why: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} {}", self.check, self.site, self.why)
    }
}

/// A dihedral angle, in radians (`CONVENTIONS.md`: rad internally).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Dihedral(f64);

impl Dihedral {
    /// From a value in radians.
    pub fn new(radians: f64) -> Self {
        Self(radians)
    }

    /// The value in radians.
    pub fn radians(self) -> f64 {
        self.0
    }
}

/// Bins in [`Report::dihedral_histogram`]: 18 bins of 10° over [0°, 180°]; bin `k` holds [10k°, 10(k+1)°).
pub const DIHEDRAL_BINS: usize = 18;

/// The checks that ran, in order, and the violations they found, plus the dihedral statistics of the mesh
/// (empty until computed).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    ran: Vec<Check>,
    violations: Vec<Violation>,
    dihedral_histogram: Vec<usize>,
    dihedral_range: Option<(Dihedral, Dihedral)>,
}

impl Report {
    /// The checks that ran, in the order they ran.
    pub fn ran(&self) -> &[Check] {
        &self.ran
    }

    /// Every violation found, in the order found.
    pub fn violations(&self) -> &[Violation] {
        &self.violations
    }

    /// The dihedral-angle histogram of all tets, [`DIHEDRAL_BINS`] counts of 10° each; empty until computed.
    pub fn dihedral_histogram(&self) -> &[usize] {
        &self.dihedral_histogram
    }

    /// The smallest dihedral angle of the mesh; `None` until computed.
    pub fn min_dihedral(&self) -> Option<Dihedral> {
        self.dihedral_range.map(|(min, _)| min)
    }

    /// The largest dihedral angle of the mesh; `None` until computed.
    pub fn max_dihedral(&self) -> Option<Dihedral> {
        self.dihedral_range.map(|(_, max)| max)
    }

    /// True when at least one check ran and none found a violation. A report from no check is not a pass.
    pub fn is_pass(&self) -> bool {
        !self.ran.is_empty() && self.violations.is_empty()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ran.is_empty() {
            return f.write_str("no check ran");
        }
        let ran: Vec<String> = self.ran.iter().map(Check::to_string).collect();
        write!(f, "ran {}", ran.join(", "))?;
        if self.violations.is_empty() {
            return f.write_str("; no violation");
        }
        for v in &self.violations {
            write!(f, "; {v}")?;
        }
        Ok(())
    }
}

/// A structure with invariant checks.
pub trait Validate {
    /// Runs every check this structure has and reports what ran and what it found.
    fn validate(&self) -> Report;
}

impl Validate for VolumeMesh {
    /// Runs the index check first; orientation and conformity follow if it passed; watertightness,
    /// manifoldness and Euler follow if conformity passed. Each reads every cell, tets, hexes, wedges and pyramids, alone
    /// or mixed. The dihedral histogram and range are filled once index passed, from every tet whose faces all
    /// have area (a degenerate tet, which orientation flags, is left out; other cells have none). A mesh
    /// with no cell runs no check: there is nothing to validate, and an empty mesh must not read as a pass.
    fn validate(&self) -> Report {
        mesh::validate(self)
    }
}

impl Validate for SurfaceMesh {
    /// Runs `Check::SURFACE`: closed-manifold and coincident-node checks first; orientation and Euler follow
    /// if the surface is closed and manifold (they count edges and volumes that assume it). A mesh with no
    /// triangle runs no check: an empty mesh must not read as a pass.
    fn validate(&self) -> Report {
        surface::validate(self)
    }
}

impl Validate for Brep {
    /// Runs the referential checks, then the rest of `Check::BREP` if the referential checks
    /// passed (the others follow ids). A B-rep with no shell runs all of them, over nothing.
    fn validate(&self) -> Report {
        brep::validate(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_report_ran_no_check() {
        // oracle: spec CLAUDE.md No fake numbers: a report from no check must not read as a pass.
        let report = VolumeMesh::default().validate();
        assert!(report.ran().is_empty(), "ran: {:?}", report.ran());
        assert!(report.violations().is_empty());
        assert!(!report.is_pass(), "a report from no check reads as a pass");
        assert_eq!(report.to_string(), "no check ran");
    }
}
