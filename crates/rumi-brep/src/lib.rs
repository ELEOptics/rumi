//! The B-rep model: ON_Brep's entities in arenas with typed ids (spec E1-06, ADR-0026, ADR-0027).
//!
//! A [`Brep`] is built only through [`BrepBuilder`]. Field names follow ON_Brep. Derived fields
//! (`Vertex::edges`, `Edge::trims`, `Trim::loop_`, `Loop::face`, `Trim::kind`) are filled by
//! `build()`. Checkers, mutators and the debug hook are later items.

mod builder;

pub use builder::{BrepBuilder, BrepError, TrimInput, Widened};

use rumi_core::tolerance::{DistTol, ParamTol};
use rumi_core::units::{Param, Point3};
use rumi_nurbs::{Curve2D, Curve3D, Surface};

macro_rules! id {
    ($($(#[$m:meta])* $name:ident),*) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub(crate) u32);
        impl $name {
            /// The index into its arena.
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    )*};
}

id!(
    /// Index of a [`Vertex`].
    VertexId,
    /// Index of an [`Edge`].
    EdgeId,
    /// Index of a [`Trim`].
    TrimId,
    /// Index of a [`Loop`].
    LoopId,
    /// Index of a [`Face`].
    FaceId,
    /// Index of a [`Shell`].
    ShellId,
    /// Index of a [`Solid`].
    SolidId,
    /// Index of a [`Curve3D`] in the 3D curve arena.
    Curve3DId,
    /// Index of a [`Curve2D`] in the pcurve arena.
    Curve2DId,
    /// Index of a [`Surface`] in the surface arena.
    SurfaceId
);

/// How a trim relates to its edge (ON_Brep `m_type`; `crvonsrf`, `ptonsrf`, `unknown` not ported).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimKind {
    /// Edge used by this trim only.
    Boundary,
    /// Edge shared with a trim of another loop.
    Mated,
    /// Edge shared with another trim of the same loop.
    Seam,
    /// No edge: collapsed to a point, e.g. a pole.
    Singular,
    /// Slit.
    Slit,
}

/// Loop role on its face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopKind {
    /// Outer boundary.
    Outer,
    /// A hole.
    Inner,
    /// Slit.
    Slit,
}

/// A B-rep vertex.
#[derive(Debug, Clone, PartialEq)]
pub struct Vertex {
    /// Location.
    pub point: Point3,
    /// Local distance tolerance.
    pub tolerance: DistTol,
    /// Edges ending here (derived at `build()`).
    pub edges: Vec<EdgeId>,
}

/// A B-rep edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// The 3D curve.
    pub curve: Curve3DId,
    /// Sub-interval of the curve's domain, `domain.0 < domain.1`.
    pub domain: (Param, Param),
    /// Start and end vertex (equal for a closed edge).
    pub vertices: [VertexId; 2],
    /// Trims using this edge (derived at `build()`).
    pub trims: Vec<TrimId>,
    /// Local distance tolerance.
    pub tolerance: DistTol,
}

/// A B-rep trim (ON_Brep's coedge).
#[derive(Debug, Clone, PartialEq)]
pub struct Trim {
    /// The edge; `None` only for `Singular`.
    pub edge: Option<EdgeId>,
    /// Start and end vertex, in loop travel direction.
    pub vertices: [VertexId; 2],
    /// The 3D edge runs opposite to the trim (`m_bRev3d`).
    pub reversed: bool,
    /// Relation to the edge.
    pub kind: TrimKind,
    /// Owning loop (derived at `build()`).
    pub loop_: LoopId,
    /// The pcurve.
    pub curve: Curve2DId,
    /// Sub-interval of the pcurve's domain.
    pub domain: (Param, Param),
    /// Parameter tolerance `(u, v)`.
    pub tolerance: [ParamTol; 2],
}

/// A B-rep loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    /// Trims in travel order, cyclic.
    pub trims: Vec<TrimId>,
    /// Role.
    pub kind: LoopKind,
    /// Owning face (derived at `build()`).
    pub face: FaceId,
}

/// A B-rep face.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// The surface.
    pub surface: SurfaceId,
    /// The face normal is the surface normal negated (`m_bRev`).
    pub reversed: bool,
    /// Loops, outer first.
    pub loops: Vec<LoopId>,
    /// Opaque face tag (`CONVENTIONS.md`, Meshes).
    pub tag: Option<String>,
}

/// A shell: a set of faces.
#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    /// Member faces.
    pub faces: Vec<FaceId>,
    /// Declared genus, checked by Euler-Poincare.
    pub genus: u32,
}

/// A solid: an outer shell and void shells.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// First is outer, the rest voids.
    pub shells: Vec<ShellId>,
}

/// The B-rep: one arena per entity kind.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Brep {
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) edges: Vec<Edge>,
    pub(crate) trims: Vec<Trim>,
    pub(crate) loops: Vec<Loop>,
    pub(crate) faces: Vec<Face>,
    pub(crate) shells: Vec<Shell>,
    pub(crate) solids: Vec<Solid>,
    pub(crate) curves3d: Vec<Curve3D>,
    pub(crate) curves2d: Vec<Curve2D>,
    pub(crate) surfaces: Vec<Surface>,
}

macro_rules! arena {
    ($($arena:ident, $one:ident, $id:ident, $ty:ty;)*) => {
        impl Brep {$(
            /// The whole arena, indexed by id.
            pub fn $arena(&self) -> &[$ty] {
                &self.$arena
            }
            /// One entity by id. Ids from this `Brep` always resolve.
            pub fn $one(&self, id: $id) -> &$ty {
                &self.$arena[id.index()]
            }
        )*}
    };
}

arena! {
    vertices, vertex, VertexId, Vertex;
    edges, edge, EdgeId, Edge;
    trims, trim, TrimId, Trim;
    loops, loop_, LoopId, Loop;
    faces, face, FaceId, Face;
    shells, shell, ShellId, Shell;
    solids, solid, SolidId, Solid;
    curves3d, curve3d, Curve3DId, Curve3D;
    curves2d, curve2d, Curve2DId, Curve2D;
    surfaces, surface, SurfaceId, Surface;
}
