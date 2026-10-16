//! `BrepBuilder`: collects entities, then `build()` resolves every id and derives the back-references.

use crate::*;
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, KNOT_ROUND_OFF};

/// Why `build()` refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum BrepError {
    /// An id names no entity in its arena.
    #[error("{entity} {id} is referenced but was never added")]
    DanglingReference {
        /// Arena the id points into, e.g. `"edge"`.
        entity: &'static str,
        /// The index.
        id: u32,
    },
    /// A domain with `start >= end`, or outside its curve's domain.
    #[error("{entity} {id} has an empty or out-of-range domain")]
    DomainEmpty {
        /// Entity kind.
        entity: &'static str,
        /// Its index.
        id: u32,
    },
    /// An entity is not in exactly one owner, or an input disagrees with itself.
    #[error("mismatch: {0}")]
    Mismatch(String),
}

impl From<BrepError> for rumi_core::Error {
    fn from(e: BrepError) -> Self {
        rumi_core::Error::Failed {
            what: "brep",
            detail: e.to_string(),
        }
    }
}

/// A trim as the caller states it; `loop_` and, with `kind: None`, the kind are derived.
#[derive(Debug, Clone, PartialEq)]
pub struct TrimInput {
    /// The edge; `None` for a singular trim.
    pub edge: Option<EdgeId>,
    /// Start and end vertex in loop travel direction.
    pub vertices: [VertexId; 2],
    /// The 3D edge runs opposite to the trim.
    pub reversed: bool,
    /// `None` derives `Boundary`, `Mated`, `Seam` or `Singular` at `build()`.
    pub kind: Option<TrimKind>,
    /// The pcurve.
    pub curve: Curve2DId,
    /// Sub-interval of the pcurve's domain.
    pub domain: (Param, Param),
}

/// Collects entities; ids may be given before their targets are added, `build()` checks them.
#[derive(Debug, Default)]
pub struct BrepBuilder {
    brep: Brep,
    kinds: Vec<Option<TrimKind>>,
    ceiling: Option<DistTol>,
}

fn push<T>(v: &mut Vec<T>, x: T) -> u32 {
    v.push(x);
    u32::try_from(v.len() - 1).expect("arena index fits u32")
}

fn dangling(entity: &'static str, id: u32, len: usize) -> Result<(), BrepError> {
    if (id as usize) < len {
        Ok(())
    } else {
        Err(BrepError::DanglingReference { entity, id })
    }
}

fn non_empty(entity: &'static str, id: u32, d: (Param, Param)) -> Result<(), BrepError> {
    if d.0.value() < d.1.value() {
        Ok(())
    } else {
        Err(BrepError::DomainEmpty { entity, id })
    }
}

fn within(
    entity: &'static str,
    id: u32,
    d: (Param, Param),
    of: (Param, Param),
) -> Result<(), BrepError> {
    // A domain on a knot boundary may differ by round-off.
    let slack = KNOT_ROUND_OFF.param().value();
    if d.0.value() >= of.0.value() - slack && d.1.value() <= of.1.value() + slack {
        Ok(())
    } else {
        Err(BrepError::DomainEmpty { entity, id })
    }
}

impl BrepBuilder {
    /// An empty builder with the default ceiling, `IMPORT_BOOLEAN`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the tolerance ceiling (an importer raises it with its import tolerance).
    pub fn with_ceiling(mut self, ceiling: DistTol) -> Self {
        self.ceiling = Some(ceiling);
        self
    }

    /// The ceiling in force.
    pub fn ceiling(&self) -> DistTol {
        self.ceiling.unwrap_or(IMPORT_BOOLEAN)
    }

    /// Add a 3D curve.
    pub fn add_curve3d(&mut self, c: Curve3D) -> Curve3DId {
        Curve3DId(push(&mut self.brep.curves3d, c))
    }
    /// Add a pcurve.
    pub fn add_curve2d(&mut self, c: Curve2D) -> Curve2DId {
        Curve2DId(push(&mut self.brep.curves2d, c))
    }
    /// Add a surface.
    pub fn add_surface(&mut self, s: Surface) -> SurfaceId {
        SurfaceId(push(&mut self.brep.surfaces, s))
    }
    /// Add a vertex with the programmatic default tolerance (`COINCIDENT`, ADR-0027's `BREP_DEFAULT`).
    pub fn add_vertex(&mut self, point: Point3) -> VertexId {
        let v = Vertex {
            point,
            tolerance: COINCIDENT,
            edges: Vec::new(),
        };
        VertexId(push(&mut self.brep.vertices, v))
    }
    /// Add an edge with the default tolerance.
    pub fn add_edge(
        &mut self,
        curve: Curve3DId,
        domain: (Param, Param),
        vertices: [VertexId; 2],
    ) -> EdgeId {
        let e = Edge {
            curve,
            domain,
            vertices,
            trims: Vec::new(),
            tolerance: COINCIDENT,
        };
        EdgeId(push(&mut self.brep.edges, e))
    }
    /// Add a trim.
    pub fn add_trim(&mut self, t: TrimInput) -> TrimId {
        self.kinds.push(t.kind);
        let trim = Trim {
            edge: t.edge,
            vertices: t.vertices,
            reversed: t.reversed,
            kind: t.kind.unwrap_or(TrimKind::Boundary),
            loop_: LoopId(u32::MAX),
            curve: t.curve,
            domain: t.domain,
            tolerance: [KNOT_ROUND_OFF; 2],
        };
        TrimId(push(&mut self.brep.trims, trim))
    }
    /// Add a loop of trims in travel order.
    pub fn add_loop(&mut self, kind: LoopKind, trims: Vec<TrimId>) -> LoopId {
        let l = Loop {
            trims,
            kind,
            face: FaceId(u32::MAX),
        };
        LoopId(push(&mut self.brep.loops, l))
    }
    /// Add a face; `loops` are outer first.
    pub fn add_face(
        &mut self,
        surface: SurfaceId,
        reversed: bool,
        loops: Vec<LoopId>,
        tag: Option<String>,
    ) -> FaceId {
        let f = Face {
            surface,
            reversed,
            loops,
            tag,
        };
        FaceId(push(&mut self.brep.faces, f))
    }
    /// Add a shell.
    pub fn add_shell(&mut self, faces: Vec<FaceId>, genus: u32) -> ShellId {
        ShellId(push(&mut self.brep.shells, Shell { faces, genus }))
    }
    /// Add a solid; the first shell is the outer one.
    pub fn add_solid(&mut self, shells: Vec<ShellId>) -> SolidId {
        SolidId(push(&mut self.brep.solids, Solid { shells }))
    }

    /// Resolve every id, derive the back-references and trim kinds, and return the B-rep.
    pub fn build(self) -> Result<Brep, BrepError> {
        let Self {
            mut brep, kinds, ..
        } = self;
        let b = &brep;
        for (i, e) in (0u32..).zip(&b.edges) {
            dangling("curve3d", e.curve.0, b.curves3d.len())?;
            for v in e.vertices {
                dangling("vertex", v.0, b.vertices.len())?;
            }
            non_empty("edge", i, e.domain)?;
            within("edge", i, e.domain, b.curve3d(e.curve).domain())?;
        }
        for (i, t) in (0u32..).zip(&b.trims) {
            if let Some(e) = t.edge {
                dangling("edge", e.0, b.edges.len())?;
            } else if t.kind != TrimKind::Singular && kinds[i as usize].is_some() {
                return Err(BrepError::Mismatch(format!(
                    "trim {i} has no edge but is not singular"
                )));
            }
            for v in t.vertices {
                dangling("vertex", v.0, b.vertices.len())?;
            }
            dangling("curve2d", t.curve.0, b.curves2d.len())?;
            non_empty("trim", i, t.domain)?;
            within("trim", i, t.domain, b.curve2d(t.curve).domain())?;
        }
        for l in &b.loops {
            for t in &l.trims {
                dangling("trim", t.0, b.trims.len())?;
            }
        }
        for f in &b.faces {
            dangling("surface", f.surface.0, b.surfaces.len())?;
            for l in &f.loops {
                dangling("loop", l.0, b.loops.len())?;
            }
        }
        for s in &b.shells {
            for f in &s.faces {
                dangling("face", f.0, b.faces.len())?;
            }
        }
        for s in &b.solids {
            for sh in &s.shells {
                dangling("shell", sh.0, b.shells.len())?;
            }
        }

        // Back-references: each trim in exactly one loop, each loop in exactly one face.
        let mut trim_loop: Vec<Option<LoopId>> = vec![None; brep.trims.len()];
        for (li, l) in (0u32..).zip(&brep.loops) {
            for t in &l.trims {
                if trim_loop[t.index()].replace(LoopId(li)).is_some() {
                    return Err(BrepError::Mismatch(format!("trim {} is in two loops", t.0)));
                }
            }
        }
        let mut loop_face: Vec<Option<FaceId>> = vec![None; brep.loops.len()];
        for (fi, f) in (0u32..).zip(&brep.faces) {
            for l in &f.loops {
                if loop_face[l.index()].replace(FaceId(fi)).is_some() {
                    return Err(BrepError::Mismatch(format!("loop {} is in two faces", l.0)));
                }
            }
        }
        for (i, slot) in trim_loop.iter().enumerate() {
            brep.trims[i].loop_ =
                slot.ok_or_else(|| BrepError::Mismatch(format!("trim {i} is in no loop")))?;
        }
        for (i, slot) in loop_face.iter().enumerate() {
            brep.loops[i].face =
                slot.ok_or_else(|| BrepError::Mismatch(format!("loop {i} is in no face")))?;
        }
        for (ti, t) in (0u32..).zip(&brep.trims.clone()) {
            if let Some(e) = t.edge {
                brep.edges[e.index()].trims.push(TrimId(ti));
            }
        }
        for (ei, e) in (0u32..).zip(&brep.edges.clone()) {
            let [a, z] = e.vertices;
            brep.vertices[a.index()].edges.push(EdgeId(ei));
            if z != a {
                brep.vertices[z.index()].edges.push(EdgeId(ei));
            }
        }
        for (i, k) in kinds.iter().enumerate() {
            if k.is_some() {
                continue;
            }
            let t = &brep.trims[i];
            brep.trims[i].kind = match t.edge {
                None => TrimKind::Singular,
                Some(e) => {
                    let users = &brep.edges[e.index()].trims;
                    match users.len() {
                        1 => TrimKind::Boundary,
                        _ if users.iter().all(|u| brep.trims[u.index()].loop_ == t.loop_) => {
                            TrimKind::Seam
                        }
                        _ => TrimKind::Mated,
                    }
                }
            };
        }
        Ok(brep)
    }
}

#[cfg(test)]
mod tests {
    // oracle: spec E1-06 preconditions (every input id must name an entity already added)
    use super::*;
    use rumi_core::units::{Length, Point2, Ratio};

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }
    fn p2(x: f64, y: f64) -> Point2 {
        Point2 {
            x: Length::new(x),
            y: Length::new(y),
        }
    }
    fn line3() -> Curve3D {
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        Curve3D::new(1, k, vec![p3(0., 0., 0.), p3(1., 0., 0.)], None).unwrap()
    }
    fn line2() -> Curve2D {
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        Curve2D::new(1, k, vec![p2(0., 0.), p2(1., 0.)], None).unwrap()
    }
    fn plane() -> Surface {
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        let net = vec![
            vec![p3(0., 0., 0.), p3(0., 1., 0.)],
            vec![p3(1., 0., 0.), p3(1., 1., 0.)],
        ];
        Surface::new(1, 1, k.clone(), k, net, None::<Vec<Vec<Ratio>>>).unwrap()
    }
    const DOM: (Param, Param) = (Param::new(0.0), Param::new(1.0));

    #[test]
    fn one_face_one_loop_builds() {
        let mut b = BrepBuilder::new();
        let c3 = b.add_curve3d(line3());
        let c2 = b.add_curve2d(line2());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let v1 = b.add_vertex(p3(1., 0., 0.));
        let e = b.add_edge(c3, DOM, [v0, v1]);
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        let f = b.add_face(s, false, vec![l], Some("bottom".into()));
        let brep = b.build().expect("builds");
        assert_eq!(brep.faces().len(), 1);
        assert_eq!(brep.trim(t).loop_, l);
        assert_eq!(brep.loop_(l).face, f);
        assert_eq!(brep.edge(e).trims, vec![t]);
        assert_eq!(brep.vertex(v1).edges, vec![e]);
        assert_eq!(brep.trim(t).kind, TrimKind::Boundary);
    }

    #[test]
    fn trim_on_a_missing_edge_is_an_error() {
        let mut b = BrepBuilder::new();
        let c2 = b.add_curve2d(line2());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let t = b.add_trim(TrimInput {
            edge: Some(EdgeId(7)),
            vertices: [v0, v0],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        b.add_face(s, false, vec![l], None);
        let err = b.build().unwrap_err();
        assert_eq!(
            err,
            BrepError::DanglingReference {
                entity: "edge",
                id: 7
            }
        );
        let core: rumi_core::Error = err.into();
        assert!(matches!(
            core,
            rumi_core::Error::Failed { what: "brep", .. }
        ));
    }
}
