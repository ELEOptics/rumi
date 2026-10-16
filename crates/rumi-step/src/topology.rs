//! Topology (spec E3-06, "Topology: the `rumi-brep` mapping"): `MANIFOLD_SOLID_BREP` down to
//! `VERTEX_POINT`, the product and placement chain above it, and `rumi_step::read`.
//!
//! Faces and their loops are collected first and the shell last, because the shell is only checkable whole.

use std::collections::{HashMap, HashSet};

use rumi_brep::{Brep, BrepBuilder, BrepChecker, EdgeId, LoopKind, TrimInput, VertexId};
use rumi_core::tolerance::DistTol;
use rumi_core::units::{Length, Param, Point3};
use rumi_nurbs::{Curve2D, Curve3D};
use rumi_predicates::{Orientation, orient3d};

use crate::Error;
use crate::geometry::Geometry;
use crate::part21::{self, File, Instance, Param as P};
use crate::pcurve::{self, Trim};

/// The solids of a file.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StepModel {
    /// One per `MANIFOLD_SOLID_BREP` per placement, in the file's order.
    pub solids: Vec<StepSolid>,
}

/// One solid.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StepSolid {
    /// Its B-rep: one solid, one shell, passing `Check::BREP` under the caller's checker.
    pub brep: Brep,
    /// The product's name.
    pub product: String,
    /// The `MANIFOLD_SOLID_BREP` instance number.
    pub instance: u64,
    /// The `NEXT_ASSEMBLY_USAGE_OCCURRENCE` that placed it, if any.
    pub occurrence: Option<u64>,
}

type Ix<'a> = &'a HashMap<u64, &'a Instance>;
type V = [f64; 3];

/// Samples per trim for the loop polygon (spec E3-06, "Topology": 16 per span; a pcurve here is one span).
const POLYGON_SAMPLES: usize = 16;
/// The plane's uv box is enlarged by this much so a pcurve never sits on the patch edge by accident
/// (spec E3-06, "Surface extent"): 1 mm.
const BOX_MARGIN: f64 = 1.0;

/// Read a STEP file into one `Brep` per solid (spec E3-06). `tolerance` is every vertex's and edge's
/// tolerance and the builder's ceiling; `checker` goes to every `BrepBuilder::new` (ADR-0026).
pub fn read(
    bytes: &[u8],
    tolerance: DistTol,
    checker: impl BrepChecker + Clone + 'static,
) -> Result<StepModel, Error> {
    let file = part21::parse(bytes)?;
    let g = Geometry::new(&file)?;
    let ix = g.instances();
    let placements = placements(&g, &file)?;
    let mut solids = Vec::new();
    for inst in &file.instances {
        let [part] = inst.parts.as_slice() else {
            continue;
        };
        if part.name != "SHAPE_DEFINITION_REPRESENTATION" {
            continue;
        }
        let rep = reference(inst.id, "SHAPE_DEFINITION_REPRESENTATION", &part.params, 1)?;
        if name_of(ix, rep)? != "ADVANCED_BREP_SHAPE_REPRESENTATION" {
            continue;
        }
        let product = product_name(
            ix,
            reference(inst.id, "SHAPE_DEFINITION_REPRESENTATION", &part.params, 0)?,
        )?;
        let items = entity(ix, rep, "ADVANCED_BREP_SHAPE_REPRESENTATION")?;
        let placed = placements.get(&rep).map(Vec::as_slice).unwrap_or(&[]);
        for item in references(rep, "ADVANCED_BREP_SHAPE_REPRESENTATION", items, 1)? {
            match name_of(ix, item)? {
                "MANIFOLD_SOLID_BREP" => {}
                n @ ("BREP_WITH_VOIDS" | "FACETED_BREP") => {
                    return Err(Error::Unsupported {
                        entity: n.into(),
                        id: item,
                    });
                }
                "MAPPED_ITEM" => {
                    return Err(Error::Unsupported {
                        entity: "ADVANCED_BREP_SHAPE_REPRESENTATION".into(),
                        id: item,
                    });
                }
                _ => continue,
            }
            let mut build = |tr: Option<&Placement>, occurrence| -> Result<(), Error> {
                let brep = match tr {
                    Some(t) if !t.is_identity() => {
                        let moved = place(&file, t);
                        let g = Geometry::new(&moved)?;
                        solid(&g, item, tolerance, checker.clone())?
                    }
                    _ => solid(&g, item, tolerance, checker.clone())?,
                };
                solids.push(StepSolid {
                    brep,
                    product: product.clone(),
                    instance: item,
                    occurrence,
                });
                Ok(())
            };
            if placed.is_empty() {
                build(None, None)?;
            }
            for (t, nauo) in placed {
                build(Some(t), Some(*nauo))?;
            }
        }
    }
    // Never a partial model (spec E3-06): a solid that no product chain reached is refused, not skipped.
    let built: HashSet<u64> = solids.iter().map(|s: &StepSolid| s.instance).collect();
    for inst in &file.instances {
        let [part] = inst.parts.as_slice() else {
            continue;
        };
        if part.name != "MANIFOLD_SOLID_BREP" || built.contains(&inst.id) {
            continue;
        }
        let holder = file.instances.iter().find_map(|h| {
            let [hp] = h.parts.as_slice() else {
                return None;
            };
            hp.params
                .iter()
                .any(|p| matches!(p, P::List(l) if l.iter().any(|x| matches!(x, P::Ref(r) if *r == inst.id))))
                .then(|| hp.name.clone())
        });
        return Err(Error::Unsupported {
            entity: holder.unwrap_or_else(|| part.name.clone()),
            id: inst.id,
        });
    }
    Ok(StepModel { solids })
}

// ---- instance access ----

fn name_of<'a>(ix: Ix<'a>, id: u64) -> Result<&'a str, Error> {
    ix.get(&id)
        .and_then(|i| i.parts.first())
        .map(|p| p.name.as_str())
        .ok_or(Error::Dangling {
            id,
            expected: "instance",
        })
}

/// The parameters of a simple instance of kind `expected`.
fn entity<'a>(ix: Ix<'a>, id: u64, expected: &'static str) -> Result<&'a [P], Error> {
    match ix.get(&id).map(|i| i.parts.as_slice()) {
        Some([part]) if part.name == expected => Ok(&part.params),
        Some([part, ..]) => Err(Error::Unsupported {
            entity: part.name.clone(),
            id,
        }),
        _ => Err(Error::Dangling { id, expected }),
    }
}

fn bad(id: u64, entity: &'static str, detail: String) -> Error {
    Error::BadParameter { id, entity, detail }
}

fn reference(id: u64, entity: &'static str, params: &[P], at: usize) -> Result<u64, Error> {
    match params.get(at) {
        Some(P::Ref(r)) => Ok(*r),
        _ => Err(bad(
            id,
            entity,
            format!("parameter {at} is not a reference"),
        )),
    }
}

fn references(id: u64, entity: &'static str, params: &[P], at: usize) -> Result<Vec<u64>, Error> {
    match params.get(at) {
        Some(P::List(items)) => items
            .iter()
            .map(|p| match p {
                P::Ref(r) => Ok(*r),
                _ => Err(bad(
                    id,
                    entity,
                    format!("parameter {at} holds a non-reference"),
                )),
            })
            .collect(),
        _ => Err(bad(id, entity, format!("parameter {at} is not a list"))),
    }
}

fn boolean(id: u64, entity: &'static str, params: &[P], at: usize) -> Result<bool, Error> {
    match params.get(at) {
        Some(P::Enum(e)) if e == "T" => Ok(true),
        Some(P::Enum(e)) if e == "F" => Ok(false),
        _ => Err(bad(id, entity, format!("parameter {at} is not .T. or .F."))),
    }
}

fn raw_point(ix: Ix, id: u64) -> Result<V, Error> {
    let ps = entity(ix, id, "CARTESIAN_POINT")?;
    match ps.get(1) {
        Some(P::List(c)) if c.len() == 3 => {
            let mut out = [0.0; 3];
            for (o, p) in out.iter_mut().zip(c) {
                *o = match p {
                    P::Real(x) => *x,
                    P::Int(i) => *i as f64,
                    _ => {
                        return Err(bad(
                            id,
                            "CARTESIAN_POINT",
                            "coordinate is not a number".into(),
                        ));
                    }
                };
            }
            Ok(out)
        }
        _ => Err(bad(
            id,
            "CARTESIAN_POINT",
            "expected three coordinates".into(),
        )),
    }
}

fn product_name(ix: Ix, definition_shape: u64) -> Result<String, Error> {
    const PDS: &str = "PRODUCT_DEFINITION_SHAPE";
    let pds = entity(ix, definition_shape, PDS)?;
    let pd = reference(definition_shape, PDS, pds, 2)?;
    let pd_ps = entity(ix, pd, "PRODUCT_DEFINITION")?;
    let pdf = reference(pd, "PRODUCT_DEFINITION", pd_ps, 2)?;
    let pdf_ps = entity(ix, pdf, "PRODUCT_DEFINITION_FORMATION")?;
    let product = reference(pdf, "PRODUCT_DEFINITION_FORMATION", pdf_ps, 2)?;
    match entity(ix, product, "PRODUCT")?.get(1) {
        Some(P::Str(s)) => Ok(s.clone()),
        _ => Err(bad(product, "PRODUCT", "name is not a string".into())),
    }
}

// ---- placements ----

/// A rigid map in the file's own length unit: `p -> rot * p + shift`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placement {
    rot: [V; 3],
    shift: V,
}

impl Placement {
    fn is_identity(&self) -> bool {
        self.rot == [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] && self.shift == [0.0; 3]
    }
}

fn mul(m: &[V; 3], v: V) -> V {
    [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}

/// The axes of a frame as columns `[x, y, z]`, right-handed.
fn axes(g: &Geometry, frame: u64) -> Result<[V; 3], Error> {
    let f = g.frame(frame)?;
    let x = [f.x_axis.x.value(), f.x_axis.y.value(), f.x_axis.z.value()];
    let z = [f.z_axis.x.value(), f.z_axis.y.value(), f.z_axis.z.value()];
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    Ok([x, y, z])
}

/// Per part representation, its placements under `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s: `T = F2 * F1^-1` of
/// the `ITEM_DEFINED_TRANSFORMATION` (spec E3-06, "Units and placements"), with the NAUO's number.
fn placements(g: &Geometry, file: &File) -> Result<HashMap<u64, Vec<(Placement, u64)>>, Error> {
    const CDSR: &str = "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION";
    let ix = g.instances();
    let mut out: HashMap<u64, Vec<(Placement, u64)>> = HashMap::new();
    // A nested assembly is refused, not composed (spec E3-06, "Units and placements"): an NAUO whose
    // relating product definition is another NAUO's related one.
    const NAUO: &str = "NEXT_ASSEMBLY_USAGE_OCCURRENCE";
    let mut usages = Vec::new();
    for inst in &file.instances {
        if let [part] = inst.parts.as_slice()
            && part.name == NAUO
        {
            usages.push((
                inst.id,
                reference(inst.id, NAUO, &part.params, 3)?,
                reference(inst.id, NAUO, &part.params, 4)?,
            ));
        }
    }
    for &(id, relating, _) in &usages {
        if usages.iter().any(|&(_, _, related)| related == relating) {
            return Err(Error::Unsupported {
                entity: NAUO.into(),
                id,
            });
        }
    }
    for inst in &file.instances {
        let [part] = inst.parts.as_slice() else {
            continue;
        };
        if part.name != CDSR {
            continue;
        }
        let relation = reference(inst.id, CDSR, &part.params, 0)?;
        let pds = reference(inst.id, CDSR, &part.params, 1)?;
        let nauo = reference(
            pds,
            "PRODUCT_DEFINITION_SHAPE",
            entity(ix, pds, "PRODUCT_DEFINITION_SHAPE")?,
            2,
        )?;
        entity(ix, nauo, "NEXT_ASSEMBLY_USAGE_OCCURRENCE")?;
        let parts = &ix
            .get(&relation)
            .ok_or(Error::Dangling {
                id: relation,
                expected: "REPRESENTATION_RELATIONSHIP",
            })?
            .parts;
        let find = |n: &'static str| {
            parts
                .iter()
                .find(|p| p.name == n)
                .map(|p| p.params.as_slice())
                .ok_or(Error::Dangling {
                    id: relation,
                    expected: n,
                })
        };
        let rep_1 = reference(
            relation,
            "REPRESENTATION_RELATIONSHIP",
            find("REPRESENTATION_RELATIONSHIP")?,
            2,
        )?;
        let idt = reference(
            relation,
            "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION",
            find("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")?,
            0,
        )?;
        let ps = entity(ix, idt, "ITEM_DEFINED_TRANSFORMATION")?;
        let (f1, f2) = (
            reference(idt, "ITEM_DEFINED_TRANSFORMATION", ps, 2)?,
            reference(idt, "ITEM_DEFINED_TRANSFORMATION", ps, 3)?,
        );
        let (a1, a2) = (axes(g, f1)?, axes(g, f2)?);
        // rot = A2 * A1^T, the frames' axes as columns.
        let mut rot = [[0.0; 3]; 3];
        for (r, row) in rot.iter_mut().enumerate() {
            for (c, x) in row.iter_mut().enumerate() {
                *x = (0..3).map(|k| a2[k][r] * a1[k][c]).sum();
            }
        }
        let origin = |frame: u64| -> Result<V, Error> {
            let ps = entity(ix, frame, "AXIS2_PLACEMENT_3D")?;
            raw_point(ix, reference(frame, "AXIS2_PLACEMENT_3D", ps, 1)?)
        };
        let (o1, o2) = (origin(f1)?, origin(f2)?);
        let r1 = mul(&rot, o1);
        let shift = [o2[0] - r1[0], o2[1] - r1[1], o2[2] - r1[2]];
        let det = rot[0][0] * (rot[1][1] * rot[2][2] - rot[1][2] * rot[2][1])
            - rot[0][1] * (rot[1][0] * rot[2][2] - rot[1][2] * rot[2][0])
            + rot[0][2] * (rot[1][0] * rot[2][1] - rot[1][1] * rot[2][0]);
        if (det - 1.0).abs() > rumi_core::tolerance::KNOT_ROUND_OFF.param().value() {
            return Err(bad(
                idt,
                "ITEM_DEFINED_TRANSFORMATION",
                format!("determinant {det}, not a rigid map"),
            ));
        }
        let t = Placement { rot, shift };
        out.entry(rep_1).or_default().push((t, nauo));
    }
    Ok(out)
}

/// A copy of `file` with every 3D point and direction carried through `t`: the geometry layer then builds
/// placed geometry with no transform API in `rumi-nurbs`.
fn place(file: &File, t: &Placement) -> File {
    let mut out = file.clone();
    for inst in &mut out.instances {
        let [part] = inst.parts.as_mut_slice() else {
            continue;
        };
        let is_point = part.name == "CARTESIAN_POINT";
        if !is_point && part.name != "DIRECTION" {
            continue;
        }
        let Some(P::List(c)) = part.params.get_mut(1) else {
            continue;
        };
        let num = |p: &P| match p {
            P::Real(x) => Some(*x),
            P::Int(i) => Some(*i as f64),
            _ => None,
        };
        let v: Vec<f64> = c.iter().filter_map(num).collect();
        let [x, y, z] = v.as_slice() else {
            continue;
        };
        let mut w = mul(&t.rot, [*x, *y, *z]);
        if is_point {
            for (a, b) in w.iter_mut().zip(t.shift) {
                *a += b;
            }
        }
        *c = w.iter().map(|x| P::Real(*x)).collect();
    }
    out
}

// ---- one solid ----

/// A face bound as the file states it.
struct Bound {
    declared_outer: bool,
    trims: Vec<RawTrim>,
}

struct RawTrim {
    edge: u64,
    /// Travel from the `EDGE_CURVE`'s start to its end.
    forward: bool,
}

struct EdgeInfo {
    id: EdgeId,
    curve: Curve3D,
    start: VertexId,
    end: VertexId,
    same_sense: bool,
    points: [Point3; 2],
}

struct Solid<'a> {
    g: &'a Geometry<'a>,
    ix: Ix<'a>,
    b: BrepBuilder,
    tol: DistTol,
    vertices: HashMap<u64, (VertexId, Point3)>,
    edges: HashMap<u64, EdgeInfo>,
    used_vertices: HashSet<usize>,
    used_edges: HashSet<usize>,
    inner_loops: usize,
}

fn solid(
    g: &Geometry,
    id: u64,
    tol: DistTol,
    checker: impl BrepChecker + 'static,
) -> Result<Brep, Error> {
    let ix = g.instances();
    let ps = entity(ix, id, "MANIFOLD_SOLID_BREP")?;
    let shell = reference(id, "MANIFOLD_SOLID_BREP", ps, 1)?;
    let faces = references(shell, "CLOSED_SHELL", entity(ix, shell, "CLOSED_SHELL")?, 1)?;
    let mut s = Solid {
        g,
        ix,
        b: BrepBuilder::new(checker).with_ceiling(tol),
        tol,
        vertices: HashMap::new(),
        edges: HashMap::new(),
        used_vertices: HashSet::new(),
        used_edges: HashSet::new(),
        inner_loops: 0,
    };
    let mut ids = Vec::with_capacity(faces.len());
    for f in &faces {
        ids.push(s.face(*f)?);
    }
    let (v, e, f, r) = (
        s.used_vertices.len(),
        s.used_edges.len(),
        ids.len(),
        s.inner_loops,
    );
    let chi = v as i64 - e as i64 + f as i64 - r as i64;
    let genus = (2 - chi) / 2;
    if chi % 2 != 0 || !(0..).contains(&genus) {
        return Err(Error::Genus { shell, v, e, f, r });
    }
    let sh = s.b.add_shell(ids, genus as u32);
    s.b.add_solid(vec![sh]);
    Ok(s.b.build()?)
}

impl Solid<'_> {
    fn vertex(&mut self, id: u64) -> Result<(VertexId, Point3), Error> {
        if let Some(v) = self.vertices.get(&id) {
            return Ok(*v);
        }
        let ps = entity(self.ix, id, "VERTEX_POINT")?;
        let p = self.g.point(reference(id, "VERTEX_POINT", ps, 1)?)?;
        let v = (self.b.add_vertex_tol(p, self.tol), p);
        self.vertices.insert(id, v);
        Ok(v)
    }

    fn edge(&mut self, id: u64) -> Result<&EdgeInfo, Error> {
        if !self.edges.contains_key(&id) {
            const E: &str = "EDGE_CURVE";
            let ps = entity(self.ix, id, E)?;
            let (a, pa) = self.vertex(reference(id, E, ps, 1)?)?;
            let (z, pz) = self.vertex(reference(id, E, ps, 2)?)?;
            let same_sense = boolean(id, E, ps, 4)?;
            let mut geom = reference(id, E, ps, 3)?;
            if let Some(p) = self.ix.get(&geom).and_then(|i| i.parts.first())
                && (p.name == "SURFACE_CURVE" || p.name == "SEAM_CURVE")
            {
                geom = reference(geom, "SURFACE_CURVE", &p.params, 1)?;
            }
            let (first, last, points) = if same_sense {
                (a, z, [pa, pz])
            } else {
                (z, a, [pz, pa])
            };
            let curve = self.g.line(geom, points[0], points[1])?;
            let cid = self.b.add_curve3d(curve.clone());
            let eid = self
                .b
                .add_edge_tol(cid, curve.domain(), [first, last], self.tol);
            self.edges.insert(
                id,
                EdgeInfo {
                    id: eid,
                    curve,
                    start: a,
                    end: z,
                    same_sense,
                    points,
                },
            );
        }
        Ok(&self.edges[&id])
    }

    fn bound(&mut self, id: u64) -> Result<Bound, Error> {
        let name = name_of(self.ix, id)?;
        let (entity_name, declared_outer) = match name {
            "FACE_OUTER_BOUND" => ("FACE_OUTER_BOUND", true),
            _ => ("FACE_BOUND", false),
        };
        let ps = entity(self.ix, id, entity_name)?;
        let lp = reference(id, entity_name, ps, 1)?;
        let bound_ori = boolean(id, entity_name, ps, 2)?;
        let lps = entity(self.ix, lp, "EDGE_LOOP")?;
        let mut trims = Vec::new();
        for oe in references(lp, "EDGE_LOOP", lps, 1)? {
            const OE: &str = "ORIENTED_EDGE";
            let ops = entity(self.ix, oe, OE)?;
            let ec = reference(oe, OE, ops, 3)?;
            let ori = boolean(oe, OE, ops, 4)?;
            trims.push(RawTrim {
                edge: ec,
                forward: ori == bound_ori,
            });
        }
        if !bound_ori {
            trims.reverse();
        }
        Ok(Bound {
            declared_outer,
            trims,
        })
    }

    fn face(&mut self, id: u64) -> Result<rumi_brep::FaceId, Error> {
        const F: &str = "ADVANCED_FACE";
        let fps = entity(self.ix, id, F)?;
        let sid = reference(id, F, fps, 2)?;
        let same_sense = boolean(id, F, fps, 3)?;
        let mut bounds = Vec::new();
        for b in references(id, F, fps, 1)? {
            bounds.push(self.bound(b)?);
        }
        // The plane's uv box over every vertex of the face.
        let sps = entity(self.ix, sid, "PLANE")?;
        let frame = self.g.frame(reference(sid, "PLANE", sps, 1)?)?;
        let at = |p: Point3| [p.x, p.y, p.z].map(|c| c.value());
        let o = at(frame.origin);
        let x = [
            frame.x_axis.x.value(),
            frame.x_axis.y.value(),
            frame.x_axis.z.value(),
        ];
        let z = [
            frame.z_axis.x.value(),
            frame.z_axis.y.value(),
            frame.z_axis.z.value(),
        ];
        let y = [
            z[1] * x[2] - z[2] * x[1],
            z[2] * x[0] - z[0] * x[2],
            z[0] * x[1] - z[1] * x[0],
        ];
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for t in bounds.iter().flat_map(|b| &b.trims) {
            for p in self.edge(t.edge)?.points {
                let d = [at(p)[0] - o[0], at(p)[1] - o[1], at(p)[2] - o[2]];
                for (k, axis) in [x, y].iter().enumerate() {
                    let c = d[0] * axis[0] + d[1] * axis[1] + d[2] * axis[2];
                    lo[k] = lo[k].min(c);
                    hi[k] = hi[k].max(c);
                }
            }
        }
        if !lo[0].is_finite() {
            return Err(bad(id, F, "face has no edges".into()));
        }
        let r = |k: usize| {
            (
                Length::new(lo[k] - BOX_MARGIN),
                Length::new(hi[k] + BOX_MARGIN),
            )
        };
        let surface = self.g.face_plane(id, r(0), r(1))?;
        let sface = self.b.add_surface(surface.clone());

        let mut loops = Vec::new();
        for bound in &bounds {
            let mut ids = Vec::new();
            let mut polygon: Vec<[f64; 2]> = Vec::new();
            for t in &bound.trims {
                let tol = self.tol.length();
                let e = self.edge(t.edge)?;
                let (eid, start, end, same_sense_e) = (e.id, e.start, e.end, e.same_sense);
                let reversed = t.forward != same_sense_e;
                let travel = if t.forward {
                    [start, end]
                } else {
                    [end, start]
                };
                let pc = pcurve::fit(&Trim {
                    surface: &surface,
                    edge: &self.edges[&t.edge].curve,
                    reversed,
                    tolerance: tol,
                    face: id,
                    edge_id: t.edge,
                })?;
                sample(&pc, &mut polygon)?;
                let domain = pc.domain();
                let cid = self.b.add_curve2d(pc);
                for v in travel {
                    self.used_vertices.insert(v.index());
                }
                self.used_edges.insert(eid.index());
                ids.push(self.b.add_trim(TrimInput {
                    edge: Some(eid),
                    vertices: travel,
                    reversed,
                    kind: None,
                    curve: cid,
                    domain,
                }));
            }
            loops.push((bound.declared_outer, signed_area(&polygon), ids));
        }

        // Outer loop: a declared FACE_OUTER_BOUND, the lone bound, else the one loop that runs
        // counter-clockwise seen with the outward normal (clockwise in uv on a reversed face).
        let outer = {
            let declared: Vec<usize> = (0..loops.len()).filter(|&i| loops[i].0).collect();
            if !declared.is_empty() {
                declared
            } else if loops.len() == 1 {
                vec![0]
            } else {
                (0..loops.len())
                    .filter(|&i| {
                        if same_sense {
                            loops[i].1 > 0.0
                        } else {
                            loops[i].1 < 0.0
                        }
                    })
                    .collect()
            }
        };
        let [outer] = outer.as_slice() else {
            return Err(Error::OuterBound { face: id });
        };
        let outer = *outer;
        let mut loop_ids = Vec::new();
        let mut inner = Vec::new();
        for (i, (_, _, trims)) in loops.into_iter().enumerate() {
            if i == outer {
                loop_ids.push(self.b.add_loop(LoopKind::Outer, trims));
            } else {
                self.inner_loops += 1;
                inner.push(self.b.add_loop(LoopKind::Inner, trims));
            }
        }
        loop_ids.extend(inner);
        Ok(self.b.add_face(sface, !same_sense, loop_ids, None))
    }
}

/// Append `POLYGON_SAMPLES` points of `pc`, from its start up to but not including its end.
fn sample(pc: &Curve2D, out: &mut Vec<[f64; 2]>) -> Result<(), Error> {
    let (a, b) = pc.domain();
    for k in 0..POLYGON_SAMPLES {
        let t = a.value() + (b.value() - a.value()) * k as f64 / POLYGON_SAMPLES as f64;
        let q = pc
            .evaluate(Param::new(t))
            .map_err(|e| Error::Nurbs(rumi_nurbs::Error::Inversion(e.to_string())))?;
        out.push([q.x.value(), q.y.value()]);
    }
    Ok(())
}

/// The signed area of a polygon, positive counter-clockwise. Each fan triangle from the first point takes
/// its sign from the exact `orient3d` of the lifted points (ADR-0007) and its size from the cross product.
fn signed_area(poly: &[[f64; 2]]) -> f64 {
    let lift = |p: [f64; 2], z: f64| Point3 {
        x: Length::new(p[0]),
        y: Length::new(p[1]),
        z: Length::new(z),
    };
    let Some(&p0) = poly.first() else {
        return 0.0;
    };
    poly.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let size =
                ((a[0] - p0[0]) * (b[1] - p0[1]) - (a[1] - p0[1]) * (b[0] - p0[0])).abs() / 2.0;
            // A point above the plane lies on the positive side exactly when p0, a, b run counter-clockwise.
            match orient3d(lift(p0, 0.0), lift(a, 0.0), lift(b, 0.0), lift(p0, 1.0)) {
                Orientation::Positive => size,
                Orientation::Negative => -size,
                Orientation::Zero => 0.0,
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::IMPORT_BOOLEAN;
    use rumi_validate::{BrepChecks, Check, Validate};

    fn read_fixture(stem: &str) -> StepModel {
        let path = format!(
            "{}/../../fixtures/step/{stem}.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(&path).unwrap();
        read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"))
    }

    /// The z range of a solid's vertices, and its x and y ranges.
    fn bbox(b: &Brep) -> ([f64; 3], [f64; 3]) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for v in b.vertices() {
            let p = [v.point.x.value(), v.point.y.value(), v.point.z.value()];
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }

    fn passes(stem: &str, b: &Brep) {
        let r = b.validate();
        assert!(r.is_pass(), "{stem}: {r}");
        for c in Check::BREP {
            assert!(r.ran().contains(&c), "{stem}: {c:?} did not run");
        }
    }

    #[test]
    fn cooke_is_unsupported_not_empty() {
        // oracle: spec E3-06 "never a partial model"; the Cooke's ABSRs #44-#48 are reached only
        // through SHAPE_REPRESENTATION_RELATIONSHIP, so no solid is built from them.
        let path = format!(
            "{}/../../fixtures/step/Cooke Triplet Barrel Demo.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(path).unwrap();
        let e = read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, .. } if entity == "ADVANCED_BREP_SHAPE_REPRESENTATION"),
            "{e:?}"
        );
    }

    #[test]
    fn bar_builds_one_solid() {
        // oracle: closed-form fixtures/step/bar.geo, a 10 x 10 x 100 mm box at the origin.
        let m = read_fixture("bar");
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("bar", b);
        assert_eq!(
            (b.faces().len(), b.edges().len(), b.vertices().len()),
            (6, 12, 8)
        );
        assert_eq!(b.solids().len(), 1);
        assert_eq!(b.shells()[0].genus, 0);
        let tol = rumi_core::tolerance::ORACLE_BBOX.length().value();
        let (lo, hi) = bbox(b);
        for k in 0..3 {
            assert!(lo[k].abs() <= tol, "{lo:?}");
            assert!((hi[k] - [10.0, 10.0, 100.0][k]).abs() <= tol, "{hi:?}");
        }
    }

    #[test]
    fn nested_assembly_is_unsupported() {
        // oracle: spec E3-06 "Units and placements": a part under a sub-assembly is refused, not composed.
        // two_slab's NAUO #376 relates #5 to #31; a third one relating #31 to #380 makes #31 a sub-assembly.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let at = text.rfind("ENDSEC;").unwrap();
        let nested = format!(
            "{}#900 = NEXT_ASSEMBLY_USAGE_OCCURRENCE('3','','',#31,#380,$);\n{}",
            &text[..at],
            &text[at..]
        );
        let e = read(nested.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id } if entity == "NEXT_ASSEMBLY_USAGE_OCCURRENCE" && *id == 900),
            "{e:?}"
        );
    }

    #[test]
    fn two_slab_places_its_second_solid() {
        // oracle: fixture fixtures/step/two_slab.py: metal z 0..30, glass z 30..50, both 10 x 10 in x and y.
        let m = read_fixture("two_slab");
        let names: Vec<_> = m.solids.iter().map(|s| s.product.as_str()).collect();
        assert_eq!(names, ["metal", "glass"]);
        let tol = rumi_core::tolerance::ORACLE_BBOX.length().value();
        for (s, (z0, z1)) in m.solids.iter().zip([(0.0, 30.0), (30.0, 50.0)]) {
            passes(&s.product, &s.brep);
            assert!(s.occurrence.is_some());
            let (lo, hi) = bbox(&s.brep);
            for (got, want) in [lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]]
                .into_iter()
                .zip([0.0, 0.0, z0, 10.0, 10.0, z1])
            {
                assert!((got - want).abs() <= tol, "{}: {lo:?} {hi:?}", s.product);
            }
        }
    }

    #[test]
    fn every_planar_fixture_passes_check_brep() {
        for stem in ["bar", "two_slab", "cutters", "overlap3"] {
            let m = read_fixture(stem);
            assert!(!m.solids.is_empty(), "{stem}");
            for s in &m.solids {
                passes(stem, &s.brep);
            }
        }
    }
}
