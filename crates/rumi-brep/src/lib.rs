//! The B-rep model: ON_Brep's entities in arenas with typed ids (spec E1-06, ADR-0026, ADR-0027).
//!
//! A [`Brep`] is built only through [`BrepBuilder`]. Field names follow ON_Brep. Derived fields
//! (`Vertex::edges`, `Edge::trims`, `Trim::loop_`, `Loop::face`, `Trim::kind`) are filled by
//! `build()`. The builder takes a [`BrepChecker`] (ADR-0026) and the `Brep` stores it; `build()` and `move_vertex` call it in debug builds.

mod builder;
pub mod mass;
pub mod query;

pub use builder::{
    BrepBuilder, BrepError, HealReport, Moved, PCURVE_EDGE_SAMPLES, SampleGapError, TrimInput,
    Widened, pcurve_edge_sample_gap, point_gap,
};

use rumi_core::tolerance::{DistTol, ParamTol};
use rumi_core::units::{Param, Point3};
use rumi_nurbs::{Curve2D, Curve3D, Surface};
use std::sync::Arc;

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

/// Why a [`BrepChecker`] refused a `Brep`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("brep check {check} failed at {site}: {detail}")]
pub struct CheckFailure {
    /// The failed check, e.g. `"VertexOnEdge"`.
    pub check: String,
    /// Where: the entity, e.g. `"vertex 3"`.
    pub site: String,
    /// What is wrong there.
    pub detail: String,
}

/// Checks a `Brep`; the builder stores one on every `Brep` it builds (ADR-0026).
pub trait BrepChecker: Send + Sync {
    /// `Ok` when the `Brep` passes, else the first failure.
    fn check(&self, brep: &Brep) -> Result<(), CheckFailure>;
}

/// The visible no-op: a caller that wants no checking passes this.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoChecker;

impl BrepChecker for NoChecker {
    fn check(&self, _: &Brep) -> Result<(), CheckFailure> {
        Ok(())
    }
}

/// The B-rep: one arena per entity kind, and the checker its builder was given.
///
/// The stored checker is outside `PartialEq` and `Debug`: two `Brep`s with the same arenas are equal.
///
/// `BrepBuilder::build` is the only public way to a `Brep`; there is no `Default`.
///
/// ```compile_fail,E0599
/// let _ = rumi_brep::Brep::default();
/// ```
#[derive(Clone)]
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
    pub(crate) checker: Arc<dyn BrepChecker>,
    /// `query::closest_point`'s per-face sweeps, kept between queries; outside `PartialEq` and `Debug`.
    pub(crate) sweeps: crate::query::Sweeps,
}

impl Brep {
    /// An empty `Brep` holding `NoChecker`, for `BrepBuilder::new` to fill and for the tests.
    pub(crate) fn empty() -> Self {
        Self {
            vertices: Vec::new(),
            edges: Vec::new(),
            trims: Vec::new(),
            loops: Vec::new(),
            faces: Vec::new(),
            shells: Vec::new(),
            solids: Vec::new(),
            curves3d: Vec::new(),
            curves2d: Vec::new(),
            surfaces: Vec::new(),
            checker: Arc::new(NoChecker),
            sweeps: crate::query::Sweeps::default(),
        }
    }
}

impl PartialEq for Brep {
    fn eq(&self, o: &Self) -> bool {
        self.vertices == o.vertices
            && self.edges == o.edges
            && self.trims == o.trims
            && self.loops == o.loops
            && self.faces == o.faces
            && self.shells == o.shells
            && self.solids == o.solids
            && self.curves3d == o.curves3d
            && self.curves2d == o.curves2d
            && self.surfaces == o.surfaces
    }
}

impl std::fmt::Debug for Brep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Brep")
            .field("vertices", &self.vertices)
            .field("edges", &self.edges)
            .field("trims", &self.trims)
            .field("loops", &self.loops)
            .field("faces", &self.faces)
            .field("shells", &self.shells)
            .field("solids", &self.solids)
            .field("curves3d", &self.curves3d)
            .field("curves2d", &self.curves2d)
            .field("surfaces", &self.surfaces)
            .finish_non_exhaustive()
    }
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

impl Brep {
    /// The id of every solid, in arena order.
    pub fn solid_ids(&self) -> impl Iterator<Item = SolidId> + use<> {
        (0..self.solids.len() as u32).map(SolidId)
    }

    /// Sets a vertex's point. Every tolerance stays as it is: `build()` alone widens (E1-06), so a move
    /// that opens a gap shows up to the checkers.
    ///
    /// # Panics
    /// In a debug build, if the stored [`BrepChecker`] refuses the result (ADR-0026); the message names the
    /// check. Release builds do not call it.
    pub fn move_vertex(&mut self, id: VertexId, point: Point3) {
        self.vertices[id.index()].point = point;
        self.sweeps = crate::query::Sweeps::default();
        self.debug_check("move_vertex");
    }

    /// Sets each listed face's tag (`CONVENTIONS.md`, Meshes; spec E3-09 v2, row `step-faces`), replacing any it
    /// had; other faces keep theirs. Geometry and tolerances are untouched.
    ///
    /// # Panics
    /// If a `FaceId`'s index is past this B-rep's faces, in any build, naming the index and the count (a `FaceId`
    /// of another B-rep whose index is smaller cannot be told from one of this B-rep's, and tags that face); in a
    /// debug build, if the stored [`BrepChecker`] refuses the result (ADR-0026), as every mutator.
    pub fn set_face_tags(&mut self, tags: &[(FaceId, String)]) {
        for (face, tag) in tags {
            assert!(
                face.index() < self.faces.len(),
                "set_face_tags: face {} is not of this B-rep (its index is past its {} faces)",
                face.index(),
                self.faces.len()
            );
            self.faces[face.index()].tag = Some(tag.clone());
        }
        self.sweeps = crate::query::Sweeps::default();
        self.debug_check("set_face_tags");
    }

    /// Runs the stored checker after a mutation, in debug builds only.
    pub(crate) fn debug_check(&self, op: &str) {
        if cfg!(debug_assertions)
            && let Err(failure) = self.checker.check(self)
        {
            panic!("{op}: {failure}");
        }
    }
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

#[cfg(test)]
mod tests {
    // oracle: spec E1-06 Tolerances (propagation happens at `build()` only; mutators do not widen)
    use super::*;
    use rumi_core::tolerance::BREP_DEFAULT;
    use rumi_core::units::Length;

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    #[test]
    fn move_vertex_keeps_tolerances() {
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        let line = Curve3D::new(1, k, vec![p3(0., 0., 0.), p3(1., 0., 0.)], None).unwrap();
        let mut b = BrepBuilder::new(NoChecker);
        let c = b.add_curve3d(line);
        // The end vertex is 1e-5 mm off the edge end, so build() widens it and the edge.
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let v1 = b.add_vertex(p3(1. + 1e-5, 0., 0.));
        b.add_edge(c, (Param::new(0.0), Param::new(1.0)), [v0, v1]);
        let mut brep = b.build().expect("one edge builds");
        let before = brep.clone();
        assert!(
            before.vertex(v1).tolerance > BREP_DEFAULT,
            "the setup widened"
        );
        let moved = p3(1. + 1e-3, 0.5, 0.);
        brep.move_vertex(v1, moved);
        assert_eq!(brep.vertex(v1).point, moved);
        assert_eq!(brep.vertex(v1).tolerance, before.vertex(v1).tolerance);
        assert_eq!(brep.vertex(v0), before.vertex(v0));
        for (a, e) in brep.edges().iter().zip(before.edges()) {
            assert_eq!(a.tolerance, e.tolerance);
        }
    }

    /// Given a built `Brep` with one untagged face; when `set_face_tags` names it; then that face has the tag and
    /// everything else is as built.
    /// oracle: spec E3-09 v2 (a tag is opaque data on its face; the mutator changes nothing else)
    #[test]
    fn set_face_tags_changes_only_the_tags() {
        let mut b = BrepBuilder::new(NoChecker);
        let k = |a: f64, z: f64| vec![Param::new(a), Param::new(a), Param::new(z), Param::new(z)];
        let surface = rumi_nurbs::Surface::new(
            1,
            1,
            k(0., 1.),
            k(0., 1.),
            vec![
                vec![p3(0., 0., 0.), p3(0., 1., 0.)],
                vec![p3(1., 0., 0.), p3(1., 1., 0.)],
            ],
            None,
        )
        .unwrap();
        let s = b.add_surface(surface);
        let f = b.add_face(s, false, vec![], None);
        let mut brep = b.build().expect("a face with no loop builds");
        let before = brep.clone();
        brep.set_face_tags(&[(f, "opt:0".to_string())]);
        assert_eq!(brep.face(f).tag.as_deref(), Some("opt:0"));
        let mut back = brep.clone();
        back.faces[f.index()].tag = None;
        assert_eq!(back, before);
    }

    /// Given a B-rep of one face and a `FaceId` of another B-rep's second face; when `set_face_tags` is given it;
    /// then it panics, in any build, naming the face and the count, rather than tagging a face it does not hold.
    /// oracle: spec E3-09 v2 (`set_face_tags`' Panics)
    #[test]
    #[should_panic(expected = "is not of this B-rep")]
    fn set_face_tags_refuses_a_foreign_face() {
        let k = |a: f64, z: f64| vec![Param::new(a), Param::new(a), Param::new(z), Param::new(z)];
        let one_face = |faces: usize| {
            let mut b = BrepBuilder::new(NoChecker);
            let surface = rumi_nurbs::Surface::new(
                1,
                1,
                k(0., 1.),
                k(0., 1.),
                vec![
                    vec![p3(0., 0., 0.), p3(0., 1., 0.)],
                    vec![p3(1., 0., 0.), p3(1., 1., 0.)],
                ],
                None,
            )
            .unwrap();
            let s = b.add_surface(surface);
            let ids: Vec<FaceId> = (0..faces)
                .map(|_| b.add_face(s, false, vec![], None))
                .collect();
            (b.build().expect("faces with no loop build"), ids)
        };
        let (mut brep, _) = one_face(1);
        let (_, other) = one_face(2);
        brep.set_face_tags(&[(other[1], "a".to_string())]);
    }

    /// Given a B-rep of one face and a `FaceId` of another B-rep's third face; when `set_face_tags` is given it;
    /// then the panic names the index (2) and this B-rep's face count (1), in any build, and leaves no tag set.
    /// oracle: spec E3-09 v2 (`set_face_tags`' Panics: an index past this B-rep's faces)
    #[test]
    fn set_face_tags_names_the_index_past_the_faces() {
        let k = |a: f64, z: f64| vec![Param::new(a), Param::new(a), Param::new(z), Param::new(z)];
        let faces = |n: usize| {
            let mut b = BrepBuilder::new(NoChecker);
            let surface = rumi_nurbs::Surface::new(
                1,
                1,
                k(0., 1.),
                k(0., 1.),
                vec![
                    vec![p3(0., 0., 0.), p3(0., 1., 0.)],
                    vec![p3(1., 0., 0.), p3(1., 1., 0.)],
                ],
                None,
            )
            .unwrap();
            let s = b.add_surface(surface);
            let ids: Vec<FaceId> = (0..n).map(|_| b.add_face(s, false, vec![], None)).collect();
            (b.build().expect("faces with no loop build"), ids)
        };
        let (mut brep, _) = faces(1);
        let (_, other) = faces(3);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            brep.set_face_tags(&[(other[2], "a".to_string())]);
        }));
        let payload = caught.expect_err("an index past the faces panics");
        let message = payload
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_default();
        assert!(
            message.contains("face 2") && message.contains("past its 1 faces"),
            "{message}"
        );
        assert!(brep.faces().iter().all(|f| f.tag.is_none()));
    }
}
