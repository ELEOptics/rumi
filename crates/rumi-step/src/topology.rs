//! Topology (spec E3-06, "Topology: the `rumi-brep` mapping"): `MANIFOLD_SOLID_BREP` down to
//! `VERTEX_POINT`, the product and placement chain above it, and `rumi_step::read`.
//!
//! Faces and their loops are collected first and the shell last, because the shell is only checkable whole.

use std::collections::{HashMap, HashSet};

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use rumi_brep::{
    Brep, BrepBuilder, BrepChecker, EdgeId, HealReport, LoopKind, TrimInput, VertexId, Widened,
};
use rumi_core::tolerance::{BAND_SPLIT, COINCIDENT, DistTol, KNOT_ROUND_OFF, POLE_TIE};
use rumi_core::units::{Length, Param, Point2, Point3};
use rumi_nurbs::{Curve2D, Curve3D, Surface};
use rumi_predicates::{Orientation, orient3d};

use crate::Error;
use crate::geometry::{Geometry, Quadric, Shape, cross, dist, frame_along_axis, full_turn_floor};
use crate::part21::{self, File, Instance, Param as P};
use crate::pcurve::{self, Trim};

/// The solids of a file.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StepModel {
    /// One per `MANIFOLD_SOLID_BREP` per placement, in the file's order.
    pub solids: Vec<StepSolid>,
    /// One per `GEOMETRIC_CURVE_SET` (a sketch's free curves, spec E3-06 "Free curves"): in no solid.
    pub free_curves: Vec<FreeCurveSet>,
}

/// A `GEOMETRIC_CURVE_SET`: its `TRIMMED_CURVE` members are counted, not mapped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FreeCurveSet {
    /// The `GEOMETRIC_CURVE_SET` instance number.
    pub id: u64,
    /// Its `TRIMMED_CURVE` members.
    pub curves: usize,
}

/// The file's `GEOMETRIC_CURVE_SET`s, in file order.
fn free_curve_sets(file: &File) -> Vec<FreeCurveSet> {
    let name: HashMap<u64, &str> = file
        .instances
        .iter()
        .filter_map(|i| Some((i.id, i.parts.first()?.name.as_str())))
        .collect();
    file.instances
        .iter()
        .filter_map(|i| {
            let part = i.parts.iter().find(|p| p.name == "GEOMETRIC_CURVE_SET")?;
            let curves = part
                .params
                .iter()
                .filter_map(|p| match p {
                    P::List(l) => Some(l),
                    _ => None,
                })
                .flatten()
                .filter(|x| matches!(x, P::Ref(r) if name.get(r) == Some(&"TRIMMED_CURVE")))
                .count();
            Some(FreeCurveSet { id: i.id, curves })
        })
        .collect()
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
    /// The `FACE_BOUND` ids whose loops the edge-use repair reversed (empty for a consistent shell; spec E3-06).
    pub reversed_loops: Vec<u64>,
    /// The uncertainty the solid's own context declares (`GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`, in mm), if any.
    pub declared: Option<DistTol>,
    /// The tolerances `build()` widened (`BrepBuilder::widened`), largest `to` first.
    pub widened: Vec<Widened>,
    /// Per full-turn cylinder face the reader gave no seam edge, the distinct seam edges the file gave there per
    /// closed direction (`[u, v]`; zero when it gave none): what `SolidSummary::turns` counts (spec E3-06).
    pub seam_pieces: Vec<(rumi_brep::FaceId, [usize; 2])>,
}

type Ix<'a> = &'a HashMap<u64, &'a Instance>;
type V = [f64; 3];

/// Samples per trim for the loop polygon (spec E3-06, "Topology": 16 per span; a pcurve here is one span).
const POLYGON_SAMPLES: usize = 16;
/// The plane's uv box is enlarged by this much so a pcurve never sits on the patch edge by accident
/// (spec E3-06, "Surface extent"): 1 mm.
const BOX_MARGIN: f64 = 1.0;
/// Samples per edge for a face's surface extent (a quarter-turn knot of a full circle falls on a sample).
const EDGE_SAMPLES: usize = 16;
/// Samples along a lifted pcurve when the face's box is set to cover it (E1-06's 64 steps of `PcurveOnEdge`).
const LIFT_BOX_SAMPLES: usize = 64;
/// Golden-section steps that find a peak of a lifted pcurve's `v` between two samples: the bracket of two sample
/// steps shrinks by `GOLDEN` a step, to under 1e-9 of it.
const LIFT_BOX_REFINE: usize = 40;
/// The golden ratio's inverse, `(sqrt(5) - 1) / 2`.
const GOLDEN: f64 = 0.618_033_988_749_894_9;
/// Read a STEP file into one `Brep` per solid (spec E3-06). `tolerance` is every vertex's and edge's
/// tolerance and the threshold above which an edge or vertex is listed in `StepSolid::widened`; `read`
/// refuses on no gap size (no builder ceiling, ADR-0045). `StepSolid::declared` keeps the length uncertainty
/// the solid's own context declares (`GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`, converted by its length unit; spec
/// E3-06 "Inputs", ADR-0037). `checker` goes to every `BrepBuilder::new` (ADR-0026).
/// An unreached solid, an ABSR `MAPPED_ITEM` or a nested `NEXT_ASSEMBLY_USAGE_OCCURRENCE` is `Error::Unsupported`.
pub fn read(
    bytes: &[u8],
    tolerance: DistTol,
    checker: impl BrepChecker + Clone + 'static,
) -> Result<StepModel, Error> {
    read_with(bytes, tolerance, None, checker).map(|h| h.model)
}

/// A model read with healing (spec E3-10).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct HealedModel {
    /// The solids, as [`read`] returns them.
    pub model: StepModel,
    /// One report per solid of `model.solids`, in the same order.
    pub reports: Vec<HealReport>,
}

/// [`read`] with healing (spec E3-10): each solid is built with no edge ceiling (ADR-0041), its vertices' healed points
/// are computed from their B-spline edge ends and its `LINE` edges built through them, then
/// `BrepBuilder::heal(heal)` moves each vertex within `heal` of its edges' ends before `build()`. The reports
/// list what moved and what `build()` widened.
pub fn read_healed(
    bytes: &[u8],
    import: DistTol,
    heal: DistTol,
    checker: impl BrepChecker + Clone + 'static,
) -> Result<HealedModel, Error> {
    read_with(bytes, import, Some(heal), checker)
}

fn read_with(
    bytes: &[u8],
    tolerance: DistTol,
    heal: Option<DistTol>,
    checker: impl BrepChecker + Clone + 'static,
) -> Result<HealedModel, Error> {
    let file = part21::parse(bytes)?;
    // Unbound until the solid-holding representations are known: the units come from their contexts.
    let index = Geometry::indexed(&file);
    let ix = index.instances();
    let placements = placements(&index, &file)?;
    let joined = joined_representations(&file)?;
    let mut solids = Vec::new();
    let mut reports = Vec::new();
    // A solid item listed by two representations (an SR and the ABSR an SRR joins to it, or an ABSR reached by
    // two SDRs) is one solid: built once, with the placements of every representation that lists it (CR #1510).
    let mut built_items: HashSet<u64> = HashSet::new();
    // First pass: per ABSR, the representations that reach it (itself when an SDR names it, and each SR joined
    // to it). The placement belongs to those, not to the first SDR in file order.
    let sdr_absrs = |inst: &Instance| -> Result<Option<(u64, u64, Vec<u64>)>, Error> {
        let [part] = inst.parts.as_slice() else {
            return Ok(None);
        };
        if part.name != "SHAPE_DEFINITION_REPRESENTATION" {
            return Ok(None);
        }
        let product_ref =
            Geometry::reference(inst.id, "SHAPE_DEFINITION_REPRESENTATION", &part.params, 0)?;
        // A geometric-validation-property SDR names a `PROPERTY_DEFINITION` of a `SHAPE_ASPECT`, not a product's
        // shape: its representation repeats the solid, and the product chain is another SDR (CR #1509).
        if !name_of(ix, product_ref).is_ok_and(|n| n == "PRODUCT_DEFINITION_SHAPE") {
            return Ok(None);
        }
        let rep = Geometry::reference(inst.id, "SHAPE_DEFINITION_REPRESENTATION", &part.params, 1)?;
        // The AP214 chain names the ABSR directly; the AP242 chain names a `SHAPE_REPRESENTATION` that a plain
        // `SHAPE_REPRESENTATION_RELATIONSHIP` joins to it (spec E3-06, coverage table). A sketch's
        // `SHAPE_REPRESENTATION` joins to a curve-set representation instead: free curves, never a solid.
        let absrs: Vec<u64> = match name_of(ix, rep)? {
            "ADVANCED_BREP_SHAPE_REPRESENTATION" => vec![rep],
            "SHAPE_REPRESENTATION" => {
                // The representation itself when it lists a solid (a plain `SHAPE_REPRESENTATION` as an
                // SDR's representation), then each ABSR an SRR joins to it.
                let items = entity(ix, rep, "SHAPE_REPRESENTATION")?;
                let lists_solid = references(rep, "SHAPE_REPRESENTATION", items, 1)?
                    .into_iter()
                    .any(|i| name_of(ix, i).is_ok_and(|n| n == "MANIFOLD_SOLID_BREP"));
                let mut v: Vec<u64> = lists_solid.then_some(rep).into_iter().collect();
                v.extend(joined.get(&rep).into_iter().flatten());
                v
            }
            _ => return Ok(None),
        };
        Ok(Some((rep, product_ref, absrs)))
    };
    let mut reaching: HashMap<u64, Vec<u64>> = HashMap::new();
    for inst in &file.instances {
        if let Some((rep, _, absrs)) = sdr_absrs(inst)? {
            for absr in absrs {
                let reps = reaching.entry(absr).or_default();
                if !reps.contains(&rep) {
                    reps.push(rep);
                }
            }
        }
    }
    let rep_kind = |rep: u64| -> Result<&'static str, Error> {
        Ok(
            if name_of(ix, rep)? == "ADVANCED_BREP_SHAPE_REPRESENTATION" {
                "ADVANCED_BREP_SHAPE_REPRESENTATION"
            } else {
                "SHAPE_REPRESENTATION"
            },
        )
    };
    // Per listed item, the representations that list it, in representation order.
    let mut listing: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut listers: Vec<u64> = reaching.keys().copied().collect();
    listers.sort_unstable();
    for rep in listers {
        let kind = rep_kind(rep)?;
        let items = entity(ix, rep, kind)?;
        for item in references(rep, kind, items, 1)? {
            listing.entry(item).or_default().push(rep);
        }
    }
    // The units of the solid-holding representations' contexts (spec E3-06, "Units and placements"), in
    // representation order so a disagreement names the same context every time.
    let mut holders: Vec<u64> = reaching.keys().copied().collect();
    holders.sort_unstable();
    let contexts: Vec<Option<u64>> = holders
        .iter()
        .map(|rep| {
            let params = ix.get(rep).and_then(|i| i.parts.first()).map(|p| &p.params);
            match params.and_then(|p| p.get(2)) {
                Some(P::Ref(c)) => Some(*c),
                _ => None,
            }
        })
        .collect();
    let units = index.context_units(&file, &contexts)?;
    let g = Geometry::indexed(&file).bound(units);
    for inst in &file.instances {
        let Some((_, product_ref, absrs)) = sdr_absrs(inst)? else {
            continue;
        };
        if absrs.is_empty() {
            continue;
        }
        let product = product_name(ix, product_ref)?;
        for rep in absrs {
            let is_absr = name_of(ix, rep)? == "ADVANCED_BREP_SHAPE_REPRESENTATION";
            let kind = rep_kind(rep)?;
            let items = entity(ix, rep, kind)?;
            for item in references(rep, kind, items, 1)? {
                match name_of(ix, item)? {
                    "MANIFOLD_SOLID_BREP" => {}
                    n @ ("BREP_WITH_VOIDS" | "FACETED_BREP") => {
                        return Err(Error::Unsupported {
                            entity: n.into(),
                            id: item,
                        });
                    }
                    "MAPPED_ITEM" if is_absr => {
                        return Err(Error::Unsupported {
                            entity: "MAPPED_ITEM".into(),
                            id: item,
                        });
                    }
                    _ => continue,
                }
                if !built_items.insert(item) {
                    continue;
                }
                // The CDSR's `rep_1` is the SDR's own representation in both chains (spec E3-06, "Units and
                // placements"). The placements of every representation that reaches a representation listing
                // the item, and of those representations themselves, are merged by NAUO.
                let mut placed: Vec<&(Placement, u64)> = Vec::new();
                for lister in &listing[&item] {
                    for key in reaching[lister].iter().chain(std::iter::once(lister)) {
                        for p in placements.get(key).into_iter().flatten() {
                            if !placed.iter().any(|q| q.1 == p.1) {
                                placed.push(p);
                            }
                        }
                    }
                }
                // `bounded` (the loop-closure limit of both routes) is the larger of the caller's
                // tolerance and the uncertainty the solid's own context declares
                // (the first of the representations listing it that declares one), which `StepSolid::declared` keeps.
                let declared = listing[&item]
                    .iter()
                    .find_map(|rep| match ix.get(rep)?.parts.first()?.params.get(2) {
                        Some(P::Ref(c)) => index.context_uncertainty(*c),
                        _ => None,
                    })
                    .map(|mm| DistTol::new(Length::new(mm)));
                // Neither route has an edge ceiling (ADR-0041, ADR-0045); `bounded` is the loop-closure limit.
                let bounded = declared.filter(|u| *u > tolerance).unwrap_or(tolerance);
                let mut build = |tr: Option<&Placement>, occurrence| -> Result<(), Error> {
                    let (brep, report, reversed_loops, widened, seam_pieces) = match tr {
                        Some(t) if !t.is_identity() => {
                            let moved = place(&file, t);
                            let g = Geometry::indexed(&moved).bound(units);
                            solid(&g, item, tolerance, bounded, heal, checker.clone())?
                        }
                        _ => solid(&g, item, tolerance, bounded, heal, checker.clone())?,
                    };
                    reports.push(report);
                    solids.push(StepSolid {
                        brep,
                        product: product.clone(),
                        instance: item,
                        occurrence,
                        reversed_loops,
                        declared,
                        widened,
                        seam_pieces,
                    });
                    Ok(())
                };
                if placed.is_empty() {
                    build(None, None)?;
                }
                for (t, nauo) in placed.iter().copied() {
                    build(Some(t), Some(*nauo))?;
                }
            }
        }
    }
    // Never a partial model (spec E3-06): a solid that no product chain reached is refused, not skipped.
    let built: HashSet<u64> = solids.iter().map(|s: &StepSolid| s.instance).collect();
    for inst in &file.instances {
        let [part] = inst.parts.as_slice() else {
            continue;
        };
        if !matches!(
            part.name.as_str(),
            "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" | "FACETED_BREP"
        ) || built.contains(&inst.id)
        {
            continue;
        }
        return Err(Error::Unsupported {
            entity: part.name.clone(),
            id: inst.id,
        });
    }
    Ok(HealedModel {
        model: StepModel {
            solids,
            free_curves: free_curve_sets(&file),
        },
        reports,
    })
}

/// Per `SHAPE_REPRESENTATION`, the `ADVANCED_BREP_SHAPE_REPRESENTATION`s a plain `SHAPE_REPRESENTATION_RELATIONSHIP`
/// joins it to (the Cooke's AP242 solid chain, spec E3-06). A relationship to any other representation is a
/// sketch's free curves and is left to `StepModel::free_curves`.
fn joined_representations(file: &File) -> Result<HashMap<u64, Vec<u64>>, Error> {
    const SRR: &str = "SHAPE_REPRESENTATION_RELATIONSHIP";
    let name: HashMap<u64, &str> = file
        .instances
        .iter()
        .filter_map(|i| Some((i.id, i.parts.first()?.name.as_str())))
        .collect();
    let mut out: HashMap<u64, Vec<u64>> = HashMap::new();
    for inst in &file.instances {
        let [part] = inst.parts.as_slice() else {
            continue;
        };
        if part.name != SRR {
            continue;
        }
        let ends = [
            Geometry::reference(inst.id, SRR, &part.params, 2)?,
            Geometry::reference(inst.id, SRR, &part.params, 3)?,
        ];
        // In either order: the ABSR end is joined to the other end.
        for [sr, absr] in [ends, [ends[1], ends[0]]] {
            if name.get(&absr) == Some(&"ADVANCED_BREP_SHAPE_REPRESENTATION")
                && name.get(&sr) != Some(&"ADVANCED_BREP_SHAPE_REPRESENTATION")
            {
                let v = out.entry(sr).or_default();
                if !v.contains(&absr) {
                    v.push(absr);
                }
            }
        }
    }
    Ok(out)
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

fn product_name(ix: Ix, definition_shape: u64) -> Result<String, Error> {
    const PDS: &str = "PRODUCT_DEFINITION_SHAPE";
    let pds = entity(ix, definition_shape, PDS)?;
    let pd = Geometry::reference(definition_shape, PDS, pds, 2)?;
    let pd_ps = entity(ix, pd, "PRODUCT_DEFINITION")?;
    let pdf = Geometry::reference(pd, "PRODUCT_DEFINITION", pd_ps, 2)?;
    // The AP242 export writes the subtype with a `make_or_buy` source after the same three attributes.
    let pdf_kind = match name_of(ix, pdf)? {
        "PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE" => {
            "PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE"
        }
        _ => "PRODUCT_DEFINITION_FORMATION",
    };
    let pdf_ps = entity(ix, pdf, pdf_kind)?;
    let product = Geometry::reference(pdf, pdf_kind, pdf_ps, 2)?;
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
    Ok([x, cross(z, x), z])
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
                Geometry::reference(inst.id, NAUO, &part.params, 3)?,
                Geometry::reference(inst.id, NAUO, &part.params, 4)?,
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
        let relation = Geometry::reference(inst.id, CDSR, &part.params, 0)?;
        let pds = Geometry::reference(inst.id, CDSR, &part.params, 1)?;
        let nauo = Geometry::reference(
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
        let rep_1 = Geometry::reference(
            relation,
            "REPRESENTATION_RELATIONSHIP",
            find("REPRESENTATION_RELATIONSHIP")?,
            2,
        )?;
        let idt = Geometry::reference(
            relation,
            "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION",
            find("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")?,
            0,
        )?;
        let ps = entity(ix, idt, "ITEM_DEFINED_TRANSFORMATION")?;
        let (f1, f2) = (
            Geometry::reference(idt, "ITEM_DEFINED_TRANSFORMATION", ps, 2)?,
            Geometry::reference(idt, "ITEM_DEFINED_TRANSFORMATION", ps, 3)?,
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
            let point = Geometry::reference(frame, "AXIS2_PLACEMENT_3D", ps, 1)?;
            Geometry::reals(
                point,
                "CARTESIAN_POINT",
                entity(ix, point, "CARTESIAN_POINT")?.get(1),
            )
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

/// A bound's `FACE_BOUND` sense and its loop's `(EDGE_CURVE, ORIENTED_EDGE sense)` uses, in file order.
fn loop_uses(
    ix: Ix,
    id: u64,
    entity_name: &'static str,
) -> Result<(bool, Vec<(u64, bool)>), Error> {
    let ps = entity(ix, id, entity_name)?;
    let lp = Geometry::reference(id, entity_name, ps, 1)?;
    let bound_ori = boolean(id, entity_name, ps, 2)?;
    let lps = entity(ix, lp, "EDGE_LOOP")?;
    let mut uses = Vec::new();
    for oe in references(lp, "EDGE_LOOP", lps, 1)? {
        const OE: &str = "ORIENTED_EDGE";
        let ops = entity(ix, oe, OE)?;
        uses.push((
            Geometry::reference(oe, OE, ops, 3)?,
            boolean(oe, OE, ops, 4)?,
        ));
    }
    Ok((bound_ori, uses))
}

/// The shell-wide edge-use repair (CR #1389): ISO 10303-42 has a closed shell use each edge once each way, and
/// OCCT 7.8.1 writes a concave fillet torus's loop running the same way as its neighbours over two edges. A
/// use's direction is its `ORIENTED_EDGE` flag against its bound's. A loop is reversed only when it holds every edge
/// used the same way twice, reversing it leaves none of its edges used the same way twice, and no other loop
/// does the same. Returns the reversed loops' `FACE_BOUND` ids. Anything else
/// inconsistent is reported by `edge_use_scan`, and `read` refuses it (spec E3-06).
#[cfg(test)]
fn edge_use_repair(ix: Ix, faces: &[u64]) -> Result<Vec<u64>, Error> {
    Ok(edge_use_scan(ix, faces)?.0)
}

/// `edge_use_repair`'s reversed loops, and the lowest `EDGE_CURVE` still used the same way twice when none is
/// reversed (the shell `build()` would refuse).
fn edge_use_scan(ix: Ix, faces: &[u64]) -> Result<(Vec<u64>, Option<u64>), Error> {
    let mut loops: Vec<(u64, Vec<(u64, bool)>)> = Vec::new();
    for f in faces {
        for b in references(*f, "ADVANCED_FACE", entity(ix, *f, "ADVANCED_FACE")?, 1)? {
            let name = match name_of(ix, b)? {
                "FACE_OUTER_BOUND" => "FACE_OUTER_BOUND",
                _ => "FACE_BOUND",
            };
            let lp = Geometry::reference(b, name, entity(ix, b, name)?, 1)?;
            if name_of(ix, lp)? != "EDGE_LOOP" {
                continue;
            }
            let (bound_ori, uses) = loop_uses(ix, b, name)?;
            loops.push((
                b,
                uses.into_iter().map(|(e, o)| (e, o == bound_ori)).collect(),
            ));
        }
    }
    // Per edge, its uses forward and backward.
    let mut counts: HashMap<u64, [usize; 2]> = HashMap::new();
    for (_, uses) in &loops {
        for (e, fwd) in uses {
            counts.entry(*e).or_default()[usize::from(*fwd)] += 1;
        }
    }
    let doubled = |e: &u64| counts[e].iter().any(|c| *c >= 2);
    // A candidate holds every edge of the shell used the same way twice, and flipped leaves none of its edges
    // used the same way twice. Exactly one candidate is the loop to reverse; none or several is ambiguous. One
    // such edge alone is ambiguous too: it says nothing about which of its two loops is the wrong one.
    let bad: Vec<u64> = counts.keys().copied().filter(|e| doubled(e)).collect();
    let candidates: Vec<u64> = loops
        .iter()
        .filter(|(_, uses)| {
            bad.len() >= 2
                && bad.iter().all(|b| uses.iter().any(|(e, _)| e == b))
                && uses.iter().all(|(e, _)| {
                    let mut c = counts[e];
                    for (_, fwd) in uses.iter().filter(|(x, _)| x == e) {
                        c[usize::from(*fwd)] -= 1;
                        c[usize::from(!*fwd)] += 1;
                    }
                    c.iter().all(|n| *n <= 1)
                })
        })
        .map(|(b, _)| *b)
        .collect();
    if let [only] = candidates.as_slice() {
        return Ok((vec![*only], None));
    }
    Ok((Vec::new(), bad.iter().min().copied()))
}

/// The key of a face's synthesised seam in `Solid::edges`: no `EDGE_CURVE` has this instance number.
const SYNTHESISED_SEAM: u64 = u64::MAX;

/// The seam of a B-spline band: the iso-line with the closed direction's coordinate `at` (direction `axis`),
/// from the other coordinate `from` at rim a's vertex to `to` at `end` on rim b, where rim b is `split` when
/// its vertex is off the line.
struct BandSeam {
    axis: usize,
    at: f64,
    from: f64,
    to: f64,
    end: Point3,
    split: Option<Point3>,
}

/// A trim along the synthesised seam.
const fn seam_trim(forward: bool) -> RawTrim {
    RawTrim {
        edge: SYNTHESISED_SEAM,
        forward,
    }
}

/// The key in `Solid::edges` of half `k` (0 or 1) of the `n`th split edge: no `EDGE_CURVE` has this number.
const fn half_key(n: usize, k: usize) -> u64 {
    u64::MAX - 1 - 2 * n as u64 - k as u64
}

/// Where a cylinder face's period is cut and how its loops are placed there (spec E3-06, "Seam-free analytic faces").
struct Cut {
    /// The cut's angle: where the `Outer` rim starts.
    anchor: f64,
    /// Each bound's starting `u`: a rim that turns `-1` starts a period on.
    starts: Vec<f64>,
    /// The bound that is `Outer`.
    outer: usize,
    /// The bound that is the other rim.
    other: usize,
}

/// A face bound as the file states it.
#[derive(Clone)]
struct Bound {
    declared_outer: bool,
    trims: Vec<RawTrim>,
}

#[derive(Clone, Copy)]
struct RawTrim {
    edge: u64,
    /// Travel from the `EDGE_CURVE`'s start to its end.
    forward: bool,
}

/// The edges a face's bounds use twice in opposite senses: its seams.
fn seam_edges(bounds: &[Bound]) -> HashSet<u64> {
    let mut uses: HashMap<u64, Vec<bool>> = HashMap::new();
    for t in bounds.iter().flat_map(|b| &b.trims) {
        uses.entry(t.edge).or_default().push(t.forward);
    }
    uses.into_iter()
        .filter(|(_, u)| matches!(u.as_slice(), [a, b] if a != b))
        .map(|(edge, _)| edge)
        .collect()
}

struct EdgeInfo {
    id: EdgeId,
    curve: Curve3D,
    start: VertexId,
    end: VertexId,
    same_sense: bool,
    /// The end points in the geometry's sense.
    points: [Point3; 2],
}

/// An interval `(lo, hi)` of a surface parameter, in radians or mm.
type Range = (f64, f64);

/// The `(u, v)` box of a face on a periodic kind: the full turn from `u0` in `u` (a surface takes one revolution at
/// most), and in `v` `vrange` (a torus's is empty: the samples' range sweeps past 2 pi) grown to cover every lifted
/// pcurve at 65 samples and at each peak of `v` between them (spec E3-06, "Surface extent").
fn lifted_box(
    urange: (f64, f64),
    vrange: (f64, f64),
    curves: &[Curve2D],
) -> Result<(Range, Range), Error> {
    let mut v = vrange;
    for c in curves {
        let (a, z) = c.domain();
        let at = |f: f64| -> Result<f64, Error> {
            Ok(
                c.evaluate(Param::new(a.value() + f * (z.value() - a.value())))
                    .map_err(nurbs)?
                    .y
                    .value(),
            )
        };
        let step = 1.0 / LIFT_BOX_SAMPLES as f64;
        let ys = (0..=LIFT_BOX_SAMPLES)
            .map(|k| at(k as f64 * step))
            .collect::<Result<Vec<f64>, Error>>()?;
        for (k, &y) in ys.iter().enumerate() {
            (v.0, v.1) = (v.0.min(y), v.1.max(y));
            // A sample no lower (`sign` 1; no higher, -1) than both neighbours brackets a peak of `v` between the
            // samples beside it: the peak is found by golden-section search, so the box reaches it. A sample
            // within round-off of both neighbours (a circle of constant height) has no peak to find.
            let (before, after) = (ys[k.saturating_sub(1)], ys[(k + 1).min(LIFT_BOX_SAMPLES)]);
            let flat = KNOT_ROUND_OFF.param().value() * y.abs().max(1.0);
            for sign in [1.0, -1.0] {
                let (rise_a, rise_b) = (sign * (y - before), sign * (y - after));
                if rise_a < 0.0 || rise_b < 0.0 || rise_a.max(rise_b) <= flat {
                    continue;
                }
                let (mut lo, mut hi) = (
                    (k as f64 - 1.0).max(0.0) * step,
                    (k as f64 + 1.0).min(LIFT_BOX_SAMPLES as f64) * step,
                );
                for _ in 0..LIFT_BOX_REFINE {
                    let (p, q) = (hi - (hi - lo) * GOLDEN, lo + (hi - lo) * GOLDEN);
                    if sign * at(p)? >= sign * at(q)? {
                        hi = q;
                    } else {
                        lo = p;
                    }
                }
                let peak = at(0.5 * (lo + hi))?;
                (v.0, v.1) = (v.0.min(peak), v.1.max(peak));
            }
        }
    }
    Ok((urange, v))
}

/// A trim ready for the builder: its pcurve and the points it runs between, in travel order.
struct Built {
    edge: Option<EdgeId>,
    vertices: [VertexId; 2],
    points: [Point3; 2],
    reversed: bool,
    pc: Curve2D,
}

/// How a rim runs on a quadric, for `classify` (spec E3-06, "Poles, seams, the whole sphere").
enum Run {
    /// A full circle of constant `v`.
    Horizontal,
    /// A seam: constant `u`.
    Vertical,
    /// Neither: a rim that is not a uniform circle nor a seam.
    Other,
}

struct Solid<'a> {
    g: &'a Geometry<'a>,
    ix: Ix<'a>,
    b: BrepBuilder,
    tol: DistTol,
    /// The loop-closure limit of both `read` and `read_healed`, not an edge ceiling (an edge past it is
    /// read and reported in `widened`, ADR-0045): the larger of `tol` and the declared uncertainty.
    bounded: DistTol,
    vertices: HashMap<u64, (VertexId, Point3)>,
    /// Per `VERTEX_POINT`, the point the pre-pass heals it to (spec E3-10); a `LINE` is built through these.
    healed: HashMap<u64, Point3>,
    edges: HashMap<u64, EdgeInfo>,
    used_vertices: HashSet<usize>,
    used_edges: HashSet<usize>,
    inner_loops: usize,
    /// Per cylinder face read with turning loops, the seam edges the file gave it, per closed direction.
    /// Its length is the seam term of the genus count (spec E3-06): one seam edge per face its closing replaced.
    seam_pieces: Vec<(rumi_brep::FaceId, [usize; 2])>,
    /// `FACE_BOUND`s whose loops the edge-use repair reverses.
    reversed: HashSet<u64>,
    /// Per closed `EDGE_CURVE` that a seamless periodic face splits (spec E3-06): the point it splits at. Every
    /// face using the edge then uses its two halves ([`Solid::expand_splits`]).
    split_at: HashMap<u64, Point3>,
    /// Per split `EDGE_CURVE`, the `edges` keys of its halves, in the curve's sense: the part from the edge's
    /// vertex to the split point, then the rest.
    halves: HashMap<u64, [u64; 2]>,
}

/// What `solid` returns: the brep, the heal report, the reversed loops, the widened tolerances, the seam pieces.
type SolidParts = (
    Brep,
    HealReport,
    Vec<u64>,
    Vec<Widened>,
    Vec<(rumi_brep::FaceId, [usize; 2])>,
);

fn solid(
    g: &Geometry,
    id: u64,
    tol: DistTol,
    bounded: DistTol,
    heal: Option<DistTol>,
    checker: impl BrepChecker + 'static,
) -> Result<SolidParts, Error> {
    let ix = g.instances();
    let ps = entity(ix, id, "MANIFOLD_SOLID_BREP")?;
    let shell = Geometry::reference(id, "MANIFOLD_SOLID_BREP", ps, 1)?;
    let faces = references(shell, "CLOSED_SHELL", entity(ix, shell, "CLOSED_SHELL")?, 1)?;
    let mut s = Solid {
        g,
        ix,
        b: BrepBuilder::new(checker).with_ceiling(DistTol::new(Length::new(f64::MAX))),
        tol,
        bounded,
        healed: HashMap::new(),
        vertices: HashMap::new(),
        edges: HashMap::new(),
        used_vertices: HashSet::new(),
        used_edges: HashSet::new(),
        inner_loops: 0,
        seam_pieces: Vec::new(),
        reversed: HashSet::new(),
        split_at: HashMap::new(),
        halves: HashMap::new(),
    };
    let (reversed_loops, unrepaired) = edge_use_scan(ix, &faces)?;
    s.reversed = reversed_loops.iter().copied().collect();
    if let Some(h) = heal {
        s.healed = healed_points(g, &faces, tol, h)?;
    }
    for f in &faces {
        // A face that cannot be planned fails in its own pass below, with the error that names it.
        let _ = s.plan_split(*f);
    }
    let mut ids = Vec::with_capacity(faces.len());
    for f in &faces {
        ids.push(s.face(*f)?);
    }
    // After the faces, so a face's own typed error comes first; before `build()`, whose checker would panic.
    if let Some(edge) = unrepaired {
        return Err(Error::BadParameter {
            id: edge,
            entity: "EDGE_CURVE",
            detail: "used the same way twice in the shell, and no loop can be reversed to fix it"
                .into(),
        });
    }
    let (v, e, f, r) = (
        s.used_vertices.len(),
        s.used_edges.len() + s.seam_pieces.len(),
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
    // Plain `read` drops the report: skip the heal pass for it.
    let mut report = match heal {
        Some(h) => s.b.heal(h)?,
        None => HealReport::default(),
    };
    let widened = s.b.widened();
    if heal.is_some() {
        report.widened = widened.clone();
    }
    let seam_pieces = std::mem::take(&mut s.seam_pieces);
    Ok((s.b.build()?, report, reversed_loops, widened, seam_pieces))
}

/// The pre-pass of `read_healed` (spec E3-10, CR #1328): per `VERTEX_POINT` of the shell's faces, the point the
/// centroid rule of `BrepBuilder::heal` gives from the ends of its curve-defined (B-spline) edges, for a vertex
/// that rule would move. A `LINE` is built through these, since `heal` never moves a 3D curve.
fn healed_points(
    g: &Geometry,
    faces: &[u64],
    tol: DistTol,
    heal: DistTol,
) -> Result<HashMap<u64, Point3>, Error> {
    let ix = g.instances();
    let mut seen: HashSet<u64> = HashSet::new();
    let mut ends: HashMap<u64, Vec<Point3>> = HashMap::new();
    for f in faces {
        const F: &str = "ADVANCED_FACE";
        let fps = entity(ix, *f, F)?;
        for bound in references(*f, F, fps, 1)? {
            let ps = match name_of(ix, bound)? {
                "FACE_OUTER_BOUND" => entity(ix, bound, "FACE_OUTER_BOUND")?,
                _ => entity(ix, bound, "FACE_BOUND")?,
            };
            let lp = Geometry::reference(bound, "FACE_BOUND", ps, 1)?;
            if name_of(ix, lp)? != "EDGE_LOOP" {
                continue;
            }
            for oe in references(lp, "EDGE_LOOP", entity(ix, lp, "EDGE_LOOP")?, 1)? {
                let ops = entity(ix, oe, "ORIENTED_EDGE")?;
                let ec = Geometry::reference(oe, "ORIENTED_EDGE", ops, 3)?;
                if !seen.insert(ec) {
                    continue;
                }
                const E: &str = "EDGE_CURVE";
                let ps = entity(ix, ec, E)?;
                let (a, z) = (
                    Geometry::reference(ec, E, ps, 1)?,
                    Geometry::reference(ec, E, ps, 2)?,
                );
                let same_sense = boolean(ec, E, ps, 4)?;
                let mut geom = Geometry::reference(ec, E, ps, 3)?;
                if let Some(p) = ix.get(&geom).and_then(|i| i.parts.first())
                    && (p.name == "SURFACE_CURVE" || p.name == "SEAM_CURVE")
                {
                    geom = Geometry::reference(geom, "SURFACE_CURVE", &p.params, 1)?;
                }
                if !ix.get(&geom).is_some_and(|i| {
                    i.parts
                        .iter()
                        .any(|p| p.name == "B_SPLINE_CURVE_WITH_KNOTS")
                }) {
                    continue;
                }
                let curve = g.bspline_curve(geom)?;
                let (d0, d1) = curve.domain();
                let (Ok(p0), Ok(p1)) = (curve.evaluate(d0), curve.evaluate(d1)) else {
                    continue;
                };
                let (at_a, at_z) = if same_sense { (p0, p1) } else { (p1, p0) };
                ends.entry(a).or_default().push(at_a);
                ends.entry(z).or_default().push(at_z);
            }
        }
    }
    let (t, h) = (tol.length().value(), heal.length().value());
    let mut out = HashMap::new();
    for (v, pts) in ends {
        let vps = entity(ix, v, "VERTEX_POINT")?;
        let at = g.point(Geometry::reference(v, "VERTEX_POINT", vps, 1)?)?;
        if pts.iter().all(|p| dist(at, *p) <= t) {
            continue;
        }
        let n = pts.len() as f64;
        let mean = |f: fn(&Point3) -> f64| pts.iter().map(f).sum::<f64>() / n;
        let after = Point3 {
            x: Length::new(mean(|p| p.x.value())),
            y: Length::new(mean(|p| p.y.value())),
            z: Length::new(mean(|p| p.z.value())),
        };
        let apart = pts.iter().any(|p| pts.iter().any(|q| dist(*p, *q) > h));
        let far = pts.iter().any(|p| dist(*p, at) > h || dist(*p, after) > t);
        if !apart && !far {
            out.insert(v, after);
        }
    }
    Ok(out)
}

impl Solid<'_> {
    fn vertex(&mut self, id: u64) -> Result<(VertexId, Point3), Error> {
        if let Some(v) = self.vertices.get(&id) {
            return Ok(*v);
        }
        let ps = entity(self.ix, id, "VERTEX_POINT")?;
        let p = self
            .g
            .point(Geometry::reference(id, "VERTEX_POINT", ps, 1)?)?;
        let v = (self.b.add_vertex_tol(p, self.tol), p);
        self.vertices.insert(id, v);
        Ok(v)
    }

    /// The two end vertices of the `EDGE_CURVE` `id` in the file's order. Adds no edge to the B-rep.
    fn edge_ends(&mut self, id: u64) -> Result<[(VertexId, Point3); 2], Error> {
        const E: &str = "EDGE_CURVE";
        let ps = entity(self.ix, id, E)?;
        let (a, z) = (
            Geometry::reference(id, E, ps, 1)?,
            Geometry::reference(id, E, ps, 2)?,
        );
        Ok([self.vertex(a)?, self.vertex(z)?])
    }

    fn edge(&mut self, id: u64) -> Result<&EdgeInfo, Error> {
        if !self.edges.contains_key(&id) {
            const E: &str = "EDGE_CURVE";
            let ps = entity(self.ix, id, E)?;
            let (a_id, z_id) = (
                Geometry::reference(id, E, ps, 1)?,
                Geometry::reference(id, E, ps, 2)?,
            );
            let (a, pa) = self.vertex(a_id)?;
            let (z, pz) = self.vertex(z_id)?;
            let same_sense = boolean(id, E, ps, 4)?;
            let mut geom = Geometry::reference(id, E, ps, 3)?;
            if let Some(p) = self.ix.get(&geom).and_then(|i| i.parts.first())
                && (p.name == "SURFACE_CURVE" || p.name == "SEAM_CURVE")
            {
                geom = Geometry::reference(geom, "SURFACE_CURVE", &p.params, 1)?;
            }
            let (first, last, points) = if same_sense {
                (a, z, [pa, pz])
            } else {
                (z, a, [pz, pa])
            };
            // A `LINE` runs through the healed points (`healed_points`); any other curve is its own.
            let is_line = self
                .ix
                .get(&geom)
                .and_then(|i| i.parts.first())
                .is_some_and(|p| p.name == "LINE");
            let healed = |v: u64, at: Point3| {
                self.healed
                    .get(&v)
                    .copied()
                    .filter(|_| is_line)
                    .unwrap_or(at)
            };
            let (ha, hz) = (healed(a_id, pa), healed(z_id, pz));
            let through = if same_sense { [ha, hz] } else { [hz, ha] };
            let curve = self.g.curve(geom, through[0], through[1])?;
            // A split edge is built as its two halves, in the curve's sense from its vertex (spec E3-06);
            // the whole is never an `Edge`, so its `id` here is the first half's and no trim uses it.
            let eid = if let Some(w) = self.split_at.get(&id).copied() {
                let p = through[0];
                let wv = self.b.add_vertex_tol(w, self.tol);
                let n = self.halves.len();
                let mut keys = [0; 2];
                let mut first_half = None;
                for (k, (from, to, ends)) in
                    [(p, w, [a, wv]), (w, p, [wv, a])].into_iter().enumerate()
                {
                    let half = self.g.curve(geom, from, to)?;
                    let hid = self.b.add_curve3d(half.clone());
                    let eid = self.b.add_edge_tol(hid, half.domain(), ends, self.tol);
                    keys[k] = half_key(n, k);
                    first_half.get_or_insert(eid);
                    self.edges.insert(
                        keys[k],
                        EdgeInfo {
                            id: eid,
                            curve: half,
                            start: ends[0],
                            end: ends[1],
                            same_sense: true,
                            points: [from, to],
                        },
                    );
                }
                self.halves.insert(id, keys);
                first_half.unwrap_or_else(|| unreachable!("two halves"))
            } else {
                let cid = self.b.add_curve3d(curve.clone());
                self.b
                    .add_edge_tol(cid, curve.domain(), [first, last], self.tol)
            };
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
        let (mut bound_ori, uses) = loop_uses(self.ix, id, entity_name)?;
        // The edge-use repair reverses the loop: the other bound sense runs every use the other way.
        if self.reversed.contains(&id) {
            bound_ori = !bound_ori;
        }
        let mut trims: Vec<RawTrim> = uses
            .into_iter()
            .map(|(edge, ori)| RawTrim {
                edge,
                forward: ori == bound_ori,
            })
            .collect();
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
        let sid = Geometry::reference(id, F, fps, 2)?;
        let same_sense = boolean(id, F, fps, 3)?;
        let bound_ids = references(id, F, fps, 1)?;
        if self.g.is_bspline_surface(sid) {
            return self.bspline_face(id, sid, same_sense, bound_ids);
        }
        let mut quadric = self.g.quadric(sid)?;
        if let [b] = bound_ids.as_slice()
            && let (lp, "VERTEX_LOOP") = self.loop_name(*b)?
        {
            return self.whole_sphere(id, sid, lp, &quadric, same_sense);
        }
        let mut bounds = Vec::new();
        let mut apex = None;
        for b in bound_ids {
            if let (lp, "VERTEX_LOOP") = self.loop_name(b)? {
                apex = Some(self.apex_vertex(lp, &quadric, apex.is_some())?);
            } else {
                bounds.push(self.bound(b)?);
            }
        }
        // A cone or sphere face whose one loop turns once about the axis is a cap: its rim and a pole loop.
        if matches!(quadric.shape, Shape::Cone(..) | Shape::Sphere(_)) {
            if let Some(face) = self.cap_face(id, sid, &quadric, same_sense, apex, &bounds)? {
                return Ok(face);
            }
            // A `VERTEX_LOOP` apex with no rim to turn about it is no face this reader knows.
            if apex.is_some() {
                return Err(Error::Unsupported {
                    entity: name_of(self.ix, sid)?.to_string(),
                    id: sid,
                });
            }
        }
        // A cylinder face has no seam: its bounds relink into loops and the rims pair (spec E3-06, "Seam-free analytic faces").
        // A cone whose edges reach the apex and is no cap (a half cone) keeps the rules of a partial face.
        let mut at_apex = false;
        if matches!(quadric.shape, Shape::Cone(..)) {
            let tol = self.tol.length().value();
            // A seam is tested by its end vertices: `edge` would add it to the B-rep, where no trim uses it once
            // `relink` drops it (#3526).
            let seams = seam_edges(&bounds);
            for t in bounds.iter().flat_map(|b| &b.trims) {
                if seams.contains(&t.edge) {
                    for (_, p) in self.edge_ends(t.edge)? {
                        at_apex |= quadric.lateral(p) <= tol;
                    }
                } else {
                    for p in sample_points(&self.edge(t.edge)?.curve)? {
                        at_apex |= quadric.lateral(p) <= tol;
                    }
                }
            }
        }
        let cylinder_face = !at_apex
            && matches!(
                quadric.shape,
                Shape::Cylinder(_) | Shape::Cone(..) | Shape::Torus(..)
            );
        let mut dropped = 0;
        if cylinder_face {
            (bounds, dropped) = self.relink(id, bounds)?;
            // A torus closed in both directions has only its two seams: nothing left to bound a patch.
            if bounds.is_empty() && matches!(quadric.shape, Shape::Torus(..)) {
                return Err(Error::Unsupported {
                    entity: name_of(self.ix, sid)?.to_string(),
                    id: sid,
                });
            }
        } else {
            let holes;
            (bounds, holes) = self.split_holes(&quadric, bounds)?;
            bounds.extend(holes);
        }
        self.expand_splits(&mut bounds)?;
        self.set_tube_cut(&mut quadric, &bounds)?;
        let mut samples = Vec::new();
        for t in bounds.iter().flat_map(|b| &b.trims) {
            samples.extend(sample_points(&self.edge(t.edge)?.curve)?);
        }
        // A cone whose edges reach the apex is placed at it, so `v` is the height above the apex and the
        // apex row is the patch's collapsed one (spec E3-06, "The apex cone").
        if matches!(quadric.shape, Shape::Cone(..))
            && samples
                .iter()
                .any(|p| quadric.lateral(*p) <= self.tol.length().value())
        {
            quadric = quadric.at_apex();
            // An edge end a rounding below the apex (within the import tolerance) is a point of the face, and a lifted
            // pcurve there has `v < 0`, which the apex patch does not evaluate: the apex moves down to it.
            if let Shape::Cone(_, half) = quadric.shape {
                let low = samples
                    .iter()
                    .map(|p| quadric.coords(*p)[1])
                    .fold(0.0, f64::min);
                if -low * half.value().tan().abs() <= self.tol.length().value() {
                    quadric = lowered_apex(&quadric, low);
                }
            }
        }
        let mut cut: Option<Cut> = None;
        let (surface, urange, vrange) = match quadric.shape {
            Shape::Plane => {
                // The plane's uv box over every sample of the face's edges.
                let mut lo = [f64::INFINITY; 2];
                let mut hi = [f64::NEG_INFINITY; 2];
                for p in &samples {
                    let c = quadric.coords(*p);
                    for k in 0..2 {
                        lo[k] = lo[k].min(c[k]);
                        hi[k] = hi[k].max(c[k]);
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
                (self.g.face_plane(id, r(0), r(1))?, (0.0, 0.0), (0.0, 0.0))
            }
            _ => {
                if cylinder_face {
                    // The surface only carries the frame the loops are lifted on; the cut comes from the pairing.
                    let provisional = quadric.patch(sid, (0.0, TAU), (0.0, 1.0))?;
                    cut = self.pair_rims(
                        id,
                        sid,
                        &quadric,
                        &provisional,
                        &mut bounds,
                        !same_sense,
                        dropped > 0,
                    )?;
                    if let Some(c) = &cut {
                        self.tube_cut_between_rims(&mut quadric, &bounds, [c.outer, c.other])?;
                    }
                }
                self.periodic_surface_at(
                    id,
                    sid,
                    &quadric,
                    &bounds,
                    &samples,
                    cut.as_ref().map(|c| c.anchor),
                )?
            }
        };
        // The face box of a periodic kind is rebuilt from the lifted pcurves; a bound that went through
        // `closed_seam_trims` keeps the patch from the edges' samples.
        let rebuilt = quadric.shape != Shape::Plane;
        // Every bound starts at the period nearest the range's start in `u` and, on a torus, nearest the middle
        // of the tube range `(tube_cut - 2 pi, tube_cut]`, so an inner loop lands in the outer loop's period.
        let start = [urange.0, quadric.tube_cut - PI];

        let mut loops = Vec::new();
        let mut all: Vec<Curve2D> = Vec::new();
        for (i, bound) in bounds.iter().enumerate() {
            let start = [cut.as_ref().map_or(start[0], |c| c.starts[i]), start[1]];
            let built = if quadric.shape == Shape::Plane {
                self.plane_trims(id, &surface, bound)?
            } else if cylinder_face {
                self.lifted_trims(id, &surface, start, bound, !same_sense)?
                    .0
            } else {
                self.periodic_trims(id, &surface, start, bound, !same_sense)?
            };
            if rebuilt {
                // `commit` takes the trims; the box is read from their pcurves first.
                all.extend(built.iter().map(|b| b.pc.clone()));
            }
            let (ids, polygon) = self.commit(built)?;
            let declared = cut.as_ref().map_or(bound.declared_outer, |c| c.outer == i);
            loops.push((declared, signed_area(&polygon), ids));
        }
        let sface = if rebuilt {
            // A torus's `v` starts empty: the samples' range sweeps past 2 pi.
            let seed = if matches!(quadric.shape, Shape::Torus(..)) {
                (f64::INFINITY, f64::NEG_INFINITY)
            } else {
                vrange
            };
            let (u, v) = lifted_box(urange, seed, &all)?;
            self.b.add_surface(quadric.patch(
                sid,
                u,
                snap_to_poles(&quadric, v, self.tol.length().value()),
            )?)
        } else {
            self.b.add_surface(surface.clone())
        };
        let face = self.finish_face(id, sface, same_sense, loops)?;
        if cut.is_some() {
            // The second rim is a loop of the face, not a hole: the genus counts the seam it replaces instead.
            self.inner_loops -= 1;
            self.seam_pieces.push((face, [dropped, 0]));
        }
        Ok(face)
    }

    /// The bounds of a cylinder face as loops (spec E3-06, "Seam-free analytic faces", 1): an edge the face uses twice in
    /// opposite senses is a seam and is dropped, whatever its place in its bound, and the oriented edges that
    /// remain of the bounds that held one are relinked end vertex to start vertex, in the order the vertices
    /// give, so a bound that starts mid-rim (#2080) and a hole across the seam, written as two open runs
    /// (#1733), both come out as loops. The other bounds are loops already. Also how many distinct seam edges were dropped.
    fn relink(&mut self, face: u64, bounds: Vec<Bound>) -> Result<(Vec<Bound>, usize), Error> {
        let seams = seam_edges(&bounds);
        let seam = |t: &RawTrim| seams.contains(&t.edge);
        if !bounds.iter().flat_map(|b| &b.trims).any(seam) {
            return Ok((bounds, 0));
        }
        let (mut pool, mut kept) = (Vec::new(), Vec::new());
        let mut dropped = HashSet::new();
        let mut at = None;
        for (i, b) in bounds.into_iter().enumerate() {
            if b.trims.iter().any(seam) {
                at.get_or_insert(i);
                for t in b.trims {
                    if seam(&t) {
                        dropped.insert(t.edge);
                        // A seam that meets no rim leaves its vertices on no edge: the genus count refuses it.
                        for (v, _) in self.edge_ends(t.edge)? {
                            self.used_vertices.insert(v.index());
                        }
                    } else {
                        pool.push(t);
                    }
                }
            } else {
                kept.push((i, b));
            }
        }
        let mut pool = [Bound {
            declared_outer: false,
            trims: pool,
        }];
        self.expand_splits(&mut pool)?;
        let [Bound { trims, .. }] = pool;
        let mut rest = Vec::new();
        for t in trims {
            let vertices = self.travel(&t)?.1;
            rest.push((t, vertices));
        }
        let unlinked = |detail: &str| Error::BadParameter {
            id: face,
            entity: "ADVANCED_FACE",
            detail: detail.into(),
        };
        let mut loops = Vec::new();
        while !rest.is_empty() {
            let (first, [start, mut end]) = rest.remove(0);
            let mut trims = vec![first];
            while end != start {
                let mut next = (0..rest.len()).filter(|&i| rest[i].1[0] == end);
                let (Some(i), None) = (next.next(), next.next()) else {
                    return Err(unlinked(
                        "the edges left by the seam do not link end vertex to start vertex",
                    ));
                };
                let (t, vertices) = rest.remove(i);
                trims.push(t);
                end = vertices[1];
            }
            loops.push(Bound {
                declared_outer: false,
                trims,
            });
        }
        let at = at.unwrap_or(0);
        let mut out = Vec::new();
        let mut loops = Some(loops);
        for (i, b) in kept {
            if i > at
                && let Some(l) = loops.take()
            {
                out.extend(l);
            }
            out.push(b);
        }
        out.extend(loops.into_iter().flatten());
        Ok((out, dropped.len()))
    }

    /// The pairing rule of a cylinder face's loops (spec E3-06, "Seam-free analytic faces", 2 to 4 and 8): each loop
    /// is lifted for its turns; none turning is a partial face and has no cut (`None`); two that turn by `+1` and
    /// `-1` are the rims, at two heights, and the one that turns `+1` (`-1` on a reversed face) is `Outer`; any
    /// other count of turning loops is refused. The cut is at the angle of the `Outer` rim's first vertex that
    /// the other rim has a vertex at too, and both rims start there.
    #[allow(clippy::too_many_arguments)]
    fn pair_rims(
        &mut self,
        face: u64,
        sid: u64,
        q: &Quadric,
        surface: &Surface,
        bounds: &mut [Bound],
        face_reversed: bool,
        seamed: bool,
    ) -> Result<Option<Cut>, Error> {
        let unsupported = |id: u64, entity: &str| Error::Unsupported {
            entity: entity.to_string(),
            id,
        };
        let surface_id = |s: &Self| Ok::<Error, Error>(unsupported(sid, name_of(s.ix, sid)?));
        let mut turning = Vec::new();
        for (i, b) in bounds.iter().enumerate() {
            let (_, turns) = self.lifted_trims(face, surface, [0.0, 0.0], b, face_reversed)?;
            if turns[1] != 0 {
                return Err(surface_id(self)?);
            }
            if turns[0] != 0 {
                turning.push((i, turns[0]));
            }
        }
        let (outer, other) = match turning.as_slice() {
            [] => return Ok(None),
            [(a, x), (b, y)] if x != y => {
                if (*x > 0) != face_reversed {
                    (*a, *b)
                } else {
                    (*b, *a)
                }
            }
            [(_, _)] if !seamed => return Err(surface_id(self)?),
            [_] | [_, _] => {
                // A rim with no partner, or two that turn alike, is not closed: a whole turn of the surface.
                // Fitted rims (the Cooke's B-splines, which `classify` finds no circle) are refused naming the surface.
                for (b, _) in &turning {
                    for t in bounds[*b].trims.clone() {
                        if bounds[*b].trims.len() != 1 {
                            continue;
                        }
                        let reversed = self.travel(&t)?.2;
                        let curve = &self.edges[&t.edge].curve;
                        if matches!(classify(q, curve, reversed, self.tol)?, Run::Other) {
                            return Err(surface_id(self)?);
                        }
                    }
                }
                let Shape::Cylinder(r) = q.shape else {
                    return Err(surface_id(self)?);
                };
                return Err(Error::LoopNotClosed {
                    face,
                    gap: Length::new(r.value() * TAU),
                });
            }
            _ => return Err(surface_id(self)?),
        };
        let start = |s: &mut Self, b: &Bound, k: usize| -> Result<Point3, Error> {
            Ok(s.travel(&b.trims[k])?.3[0])
        };
        // Two rims at one height are no band: the surface is not the one the edges lie on.
        let (po, pt) = (
            start(self, &bounds[outer], 0)?,
            start(self, &bounds[other], 0)?,
        );
        if (q.coords(po)[1] - q.coords(pt)[1]).abs() <= COINCIDENT.length().value() {
            return Err(unsupported(face, "ADVANCED_FACE"));
        }
        let tol = self.tol.length().value();
        let mut found = None;
        'outer: for i in 0..bounds[outer].trims.len() {
            let p = start(self, &bounds[outer], i)?;
            for j in 0..bounds[other].trims.len() {
                let r = start(self, &bounds[other], j)?;
                if q.lateral(p) * wrap(q.angle(p) - q.angle(r)).abs() <= tol {
                    found = Some((i, j, q.angle(p)));
                    break 'outer;
                }
            }
        }
        let Some((i, j, anchor)) = found else {
            return Err(surface_id(self)?);
        };
        bounds[outer].trims.rotate_left(i);
        bounds[other].trims.rotate_left(j);
        let mut starts = vec![anchor; bounds.len()];
        for (b, turns) in &turning {
            if *turns < 0 {
                starts[*b] = anchor + TAU;
            }
        }
        Ok(Some(Cut {
            anchor,
            starts,
            outer,
            other,
        }))
    }

    /// A `B_SPLINE_SURFACE_WITH_KNOTS` face: the surface as the file gives it, each bound fitted to it as a
    /// plane's is (`plane_trims` and `pcurve::fit` are generic over `Surface`), except a loop with a synthesised
    /// seam or with the file's own seam on a closed surface.
    fn bspline_face(
        &mut self,
        id: u64,
        sid: u64,
        same_sense: bool,
        bound_ids: Vec<u64>,
    ) -> Result<rumi_brep::FaceId, Error> {
        let surface = self.g.bspline_surface(sid)?;
        let mut bounds = Vec::new();
        for b in bound_ids {
            bounds.push(self.bound(b)?);
        }
        let seamed = self.synthesise_closed_seam(sid, &surface, &bounds)?;
        if let Some(bound) = seamed {
            bounds = vec![bound];
        }
        self.expand_splits(&mut bounds)?;
        let sface = self.b.add_surface(surface.clone());
        let closed = closed_axis(&surface)?.is_some();
        let mut loops = Vec::new();
        for bound in &bounds {
            let built = if bound.trims.iter().any(|t| t.edge == SYNTHESISED_SEAM) {
                self.closed_seam_trims(id, sid, &surface, bound)?
            } else if closed && !seam_edges(std::slice::from_ref(bound)).is_empty() {
                self.own_seam_trims(id, sid, &surface, bound)?
            } else {
                self.plane_trims(id, &surface, bound)?
            };
            let (ids, polygon) = self.commit(built)?;
            loops.push((bound.declared_outer, signed_area(&polygon), ids));
        }
        self.finish_face(id, sface, same_sense, loops)
    }

    /// Outer loop: a declared FACE_OUTER_BOUND, the lone bound, else the one loop that runs
    /// counter-clockwise seen with the outward normal (clockwise in uv on a reversed face).
    fn finish_face(
        &mut self,
        id: u64,
        sface: rumi_brep::SurfaceId,
        same_sense: bool,
        loops: Vec<(bool, f64, Vec<rumi_brep::TrimId>)>,
    ) -> Result<rumi_brep::FaceId, Error> {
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

    /// The loop a `FACE_BOUND` holds, with its entity name.
    fn loop_name(&self, bound: u64) -> Result<(u64, &str), Error> {
        let ps = match name_of(self.ix, bound)? {
            "FACE_OUTER_BOUND" => entity(self.ix, bound, "FACE_OUTER_BOUND")?,
            _ => entity(self.ix, bound, "FACE_BOUND")?,
        };
        let lp = Geometry::reference(bound, "FACE_BOUND", ps, 1)?;
        Ok((lp, name_of(self.ix, lp)?))
    }

    /// A `VERTEX_LOOP` bound that is the whole `SPHERICAL_SURFACE` face, its vertex at a pole (spec E3-06,
    /// "Poles, seams, the whole sphere"): the other pole's vertex and two loops of one `Singular` trim each,
    /// the south pole's the outer loop (it turns `+1`, `-1` on a reversed face), the north pole's the other, with no meridian and no edge. A
    /// `VERTEX_LOOP` anywhere else is [`Error::Unsupported`].
    fn whole_sphere(
        &mut self,
        id: u64,
        sid: u64,
        lp: u64,
        q: &Quadric,
        same_sense: bool,
    ) -> Result<rumi_brep::FaceId, Error> {
        let refused = || Error::Unsupported {
            entity: "VERTEX_LOOP".into(),
            id: lp,
        };
        let Shape::Sphere(r) = q.shape else {
            return Err(refused());
        };
        let vps = entity(self.ix, lp, "VERTEX_LOOP")?;
        let (given, at) = self.vertex(Geometry::reference(lp, "VERTEX_LOOP", vps, 1)?)?;
        let f = q.frame;
        let pole = |sign: f64| Point3 {
            x: Length::new(f.origin.x.value() + sign * r.value() * f.z_axis.x.value()),
            y: Length::new(f.origin.y.value() + sign * r.value() * f.z_axis.y.value()),
            z: Length::new(f.origin.z.value() + sign * r.value() * f.z_axis.z.value()),
        };
        if dist(at, pole(-1.0)).min(dist(at, pole(1.0))) > self.tol.length().value() {
            return Err(refused());
        }
        let given_is_north = q.coords(at)[1] > 0.0;
        let (south, north) = if given_is_north {
            (self.b.add_vertex_tol(pole(-1.0), self.tol), given)
        } else {
            (given, self.b.add_vertex_tol(pole(1.0), self.tol))
        };
        let turn = full_turn_floor(0.0, TAU);
        let surface = q.patch(sid, (0.0, turn), (-FRAC_PI_2, FRAC_PI_2))?;
        let (ua, ub) = if same_sense { (turn, 0.0) } else { (0.0, turn) };
        let (s, n) = (pole(-1.0), pole(1.0));
        let pole_trim = |vertex, point, from, to| -> Result<Built, Error> {
            Ok(Built {
                edge: None,
                vertices: [vertex, vertex],
                points: [point, point],
                reversed: false,
                pc: segment(from, to)?,
            })
        };
        let sface = self.b.add_surface(surface);
        // No meridian: each pole is a loop of its own, the south one the face's outer loop.
        let (north_ids, north_polygon) =
            self.commit(vec![pole_trim(north, n, [ua, FRAC_PI_2], [ub, FRAC_PI_2])?])?;
        let (south_ids, south_polygon) = self.commit(vec![pole_trim(
            south,
            s,
            [ub, -FRAC_PI_2],
            [ua, -FRAC_PI_2],
        )?])?;
        // The north loop counts as the one inner loop of the genus: V - E + F - R = 2 - 0 + 1 - 1.
        self.finish_face(
            id,
            sface,
            same_sense,
            vec![
                (false, signed_area(&north_polygon), north_ids),
                (true, signed_area(&south_polygon), south_ids),
            ],
        )
    }

    /// The vertex of a `VERTEX_LOOP` bound of a `CONICAL_SURFACE` face, which must be the cone's apex (spec E3-06,
    /// "The apex cone"). A `VERTEX_LOOP` on another surface, away from the apex, or a second one is
    /// [`Error::Unsupported`].
    fn apex_vertex(
        &mut self,
        lp: u64,
        q: &Quadric,
        second: bool,
    ) -> Result<(VertexId, Point3), Error> {
        let refused = || Error::Unsupported {
            entity: "VERTEX_LOOP".into(),
            id: lp,
        };
        if !matches!(q.shape, Shape::Cone(..)) || second {
            return Err(refused());
        }
        let vps = entity(self.ix, lp, "VERTEX_LOOP")?;
        let (v, at) = self.vertex(Geometry::reference(lp, "VERTEX_LOOP", vps, 1)?)?;
        let o = q.at_apex().frame.origin;
        if dist(at, o) > self.tol.length().value() {
            return Err(refused());
        }
        Ok((v, at))
    }

    /// A cap or an apex face (spec E3-06, "Poles, seams, the whole sphere"): a cone or sphere face whose one bound,
    /// once the seam the file may give is dropped, is a loop that turns once about the axis. It reads as two loops,
    /// the rim's lifted trims and one `Singular` trim along the pole row that turns back, with no seam. The pole is
    /// the cone's apex, or the sphere's pole that the rim's turn says is inside: north when the rim turns towards
    /// increasing `u` on a face of the sphere's sense. `None` when the face is no such cap.
    fn cap_face(
        &mut self,
        id: u64,
        sid: u64,
        quadric: &Quadric,
        same_sense: bool,
        given: Option<(VertexId, Point3)>,
        bounds: &[Bound],
    ) -> Result<Option<rumi_brep::FaceId>, Error> {
        let q = quadric.at_apex();
        let tol = self.tol.length().value();
        // The apex or pole vertex the file's own seam ends at, when it gives one.
        let mut seam_end = None;
        let seams = seam_edges(bounds);
        for t in bounds.iter().flat_map(|b| &b.trims) {
            if seams.contains(&t.edge) {
                for (v, p) in self.edge_ends(t.edge)? {
                    if q.lateral(p) <= tol {
                        seam_end = Some((v, p));
                    }
                }
            }
        }
        let (mut rest, _) = self.relink(id, bounds.to_vec())?;
        self.expand_splits(&mut rest)?;
        let [Bound { trims, .. }] = rest.as_slice() else {
            return Ok(None);
        };
        if !self.full_turn(&q, trims)? {
            return Ok(None);
        }
        let bound = Bound {
            declared_outer: true,
            trims: trims.clone(),
        };
        let mut samples = Vec::new();
        for t in &bound.trims {
            samples.extend(sample_points(&self.edge(t.edge)?.curve)?);
        }
        // A rim off the surface is no cap of it: the face is read as any other, and refused where it is.
        let limit = self.closure_limit();
        let off = |p: &Point3| match q.shape {
            Shape::Cone(_, half) => {
                (q.lateral(*p) * half.value().cos() - q.coords(*p)[1] * half.value().sin()).abs()
            }
            Shape::Sphere(r) => (dist(*p, q.frame.origin) - r.value()).abs(),
            _ => f64::INFINITY,
        };
        if samples.iter().any(|p| off(p) > limit) {
            return Ok(None);
        }
        let start = q.angle(self.travel(&bound.trims[0])?.3[0]);
        // The turn comes from a provisional surface whose rows reach every pole the face might.
        let ends = axis_ends(&q);
        let all: Vec<Point3> = samples.iter().chain(&ends).copied().collect();
        let (provisional, _, _) = self.periodic_surface_at(id, sid, &q, &[], &all, Some(start))?;
        let (_, turns) = self.lifted_trims(id, &provisional, [start, 0.0], &bound, !same_sense)?;
        if turns[1] != 0 || turns[0].abs() != 1 {
            return Ok(None);
        }
        let known = given.or(seam_end);
        let (pv, pp) = match (known, ends.as_slice()) {
            (Some(known), _) => known,
            (None, [at]) => (self.b.add_vertex_tol(*at, self.tol), *at),
            // The pole inside a sphere cap: north when the rim turns towards increasing `u` on a face of the sense.
            (None, [south, north]) => {
                let at = if (turns[0] > 0) == same_sense {
                    *north
                } else {
                    *south
                };
                (self.b.add_vertex_tol(at, self.tol), at)
            }
            _ => return Ok(None),
        };
        samples.push(pp);
        let (surface, urange, vrange) =
            self.periodic_surface_at(id, sid, &q, &[], &samples, Some(start))?;
        let rows = PoleRows::Surface(pcurve::poles(&surface)?);
        let Some((_, row)) = rows.at(pp, tol) else {
            return Ok(None);
        };
        let from = if turns[0] < 0 { start + TAU } else { start };
        let (rim, _) = self.lifted_trims(id, &surface, [from, 0.0], &bound, !same_sense)?;
        let to = from + f64::from(turns[0]) * TAU;
        let turn_back = Built {
            edge: None,
            vertices: [pv; 2],
            points: [pp; 2],
            reversed: false,
            pc: segment([to, row], [from, row])?,
        };
        // The box grows to hold the lifted rim, which can sit a rounding past the samples' range.
        let curves: Vec<Curve2D> = rim
            .iter()
            .chain([&turn_back])
            .map(|b| b.pc.clone())
            .collect();
        let (u, v) = lifted_box(urange, vrange, &curves)?;
        let surface = q.patch(sid, u, snap_to_poles(&q, v, tol))?;
        let (rim_ids, rim_polygon) = self.commit(rim)?;
        let (pole_ids, pole_polygon) = self.commit(vec![turn_back])?;
        let sface = self.b.add_surface(surface);
        // `Outer` is the loop that turns +1 (-1 on a reversed face), as `pair_rims` has it; the pole loop turns back.
        let rim_outer = (turns[0] > 0) == same_sense;
        self.finish_face(
            id,
            sface,
            same_sense,
            vec![
                (rim_outer, signed_area(&rim_polygon), rim_ids),
                (!rim_outer, signed_area(&pole_polygon), pole_ids),
            ],
        )
        .map(Some)
    }

    /// The two closed circles of a seamless periodic face (spec E3-06, "The seamless periodic face"), read
    /// without registering any edge: their trims, vertices and vertex points. `None` when the face is not
    /// that form.
    #[allow(clippy::type_complexity)]
    fn two_circles(
        &mut self,
        q: &Quadric,
        bounds: &[Bound],
    ) -> Result<Option<[(RawTrim, VertexId, Point3); 2]>, Error> {
        let (Shape::Cylinder(_) | Shape::Cone(..) | Shape::Torus(..), [a, b]) = (q.shape, bounds)
        else {
            return Ok(None);
        };
        let (Some(ta), Some(tb)) = (a.trims.first(), b.trims.first()) else {
            return Ok(None);
        };
        if a.trims.len() != 1 || b.trims.len() != 1 || ta.edge == tb.edge {
            return Ok(None);
        }
        let mut out = Vec::new();
        for t in [ta, tb] {
            const E: &str = "EDGE_CURVE";
            let ps = entity(self.ix, t.edge, E)?;
            let (from, to) = (
                Geometry::reference(t.edge, E, ps, 1)?,
                Geometry::reference(t.edge, E, ps, 2)?,
            );
            if from != to {
                return Ok(None);
            }
            let (v, p) = self.vertex(from)?;
            out.push((*t, v, p));
        }
        Ok(Some([out[0], out[1]]))
    }

    /// True when the edge's curve stays at one distance from the surface's axis and one height (in mm: a
    /// torus's `v` is radians, scaled by `v_scale`): a circle about the axis, to the import tolerance.
    fn about_axis(&self, q: &Quadric, curve: &Curve3D) -> Result<bool, Error> {
        let tol = self.tol.length().value();
        let first = trim_point(curve, false, 0.0)?;
        let (r0, h0) = (q.lateral(first), q.coords(first)[1]);
        for k in 1..8 {
            let p = trim_point(curve, false, k as f64 / 8.0)?;
            if (q.lateral(p) - r0).abs() > tol || (q.coords(p)[1] - h0).abs() * q.v_scale() > tol {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// True when `trims` chain into a closed loop whose signed sweep about the axis is a full turn: arcs that
    /// go round the surface and so need a seam to anchor `u`.
    fn full_turn(&mut self, q: &Quadric, trims: &[RawTrim]) -> Result<bool, Error> {
        let mut sweep = 0.0;
        let mut joins = Vec::new();
        for t in trims {
            let (_, v, reversed, p) = self.travel(t)?;
            // The angle means nothing on the axis (a cone's apex, a pole): such a loop is no band.
            if p.iter()
                .any(|x| q.lateral(*x) <= COINCIDENT.length().value())
            {
                return Ok(false);
            }
            // Through the arc's quarter points: each step is under a half turn even on a closed edge, whose
            // halves are exactly pi and so leave the sign of the sweep unknown.
            let curve = &self.edges[&t.edge].curve;
            let mut at = p[0];
            for k in 1..=4 {
                let next = if k == 4 {
                    p[1]
                } else {
                    trim_point(curve, reversed, k as f64 / 4.0)?
                };
                sweep += wrap(q.angle(next) - q.angle(at));
                at = next;
            }
            joins.push(v);
        }
        let closed = (0..joins.len()).all(|k| joins[k][1] == joins[(k + 1) % joins.len()][0]);
        Ok(closed && sweep.abs() > PI)
    }

    /// The vertex, its point and the curve of a closed `EDGE_CURVE`, `None` for an open one. Read from the
    /// entity, not `edge`: this runs in `plan_split` too, before the edge may be built, and an edge built here
    /// would be built whole, past the split a face records.
    fn closed_edge(&mut self, edge: u64) -> Result<Option<(VertexId, Point3, Curve3D)>, Error> {
        const E: &str = "EDGE_CURVE";
        let ps = entity(self.ix, edge, E)?;
        let (from, to) = (
            Geometry::reference(edge, E, ps, 1)?,
            Geometry::reference(edge, E, ps, 2)?,
        );
        if from != to {
            return Ok(None);
        }
        let (v, p) = self.vertex(from)?;
        let mut geom = Geometry::reference(edge, E, ps, 3)?;
        if let Some(part) = self.ix.get(&geom).and_then(|i| i.parts.first())
            && (part.name == "SURFACE_CURVE" || part.name == "SEAM_CURVE")
        {
            geom = Geometry::reference(geom, "SURFACE_CURVE", &part.params, 1)?;
        }
        Ok(Some((v, p, self.g.curve(geom, p, p)?)))
    }

    /// The holes of a seamless periodic face (NIST FTC 10 rb's cylinder with two cross holes): when exactly two of
    /// its bounds, more than two in all, are a lone closed circle about the axis, those two are the face's
    /// rims and the rest are holes in the wall. Returns the rims and the holes; with any other count, all the
    /// bounds and no holes.
    fn split_holes(
        &mut self,
        q: &Quadric,
        bounds: Vec<Bound>,
    ) -> Result<(Vec<Bound>, Vec<Bound>), Error> {
        if !matches!(
            q.shape,
            Shape::Cylinder(_) | Shape::Cone(..) | Shape::Torus(..)
        ) || bounds.len() < 3
        {
            return Ok((bounds, Vec::new()));
        }
        let (mut rims, mut holes) = (Vec::new(), Vec::new());
        for b in bounds {
            let about = match b.trims.as_slice() {
                [t] => match self.closed_edge(t.edge)? {
                    Some((_, _, curve)) => self.about_axis(q, &curve)?,
                    None => false,
                },
                _ => false,
            };
            if about { &mut rims } else { &mut holes }.push(b);
        }
        if rims.len() == 2 {
            Ok((rims, holes))
        } else {
            rims.extend(holes);
            Ok((rims, Vec::new()))
        }
    }

    /// The seamless band (spec E3-06, "The seamless band"): one bound of several arcs that sum to a full turn
    /// beside one closed circle, on a face periodic in `u`. Returns the circle's trim, vertex and point, the
    /// first arc's trim, start vertex and point, and the arcs in order. `None` when the face is not that
    /// form; arcs that do not sum to a full turn are [`Error::Unsupported`] naming the surface.
    #[allow(clippy::type_complexity)]
    fn band_beside_circle(
        &mut self,
        sid: u64,
        q: &Quadric,
        bounds: &[Bound],
    ) -> Result<
        Option<(
            (RawTrim, VertexId, Point3),
            (RawTrim, VertexId, Point3),
            Vec<RawTrim>,
        )>,
        Error,
    > {
        let (Shape::Cylinder(_) | Shape::Cone(..) | Shape::Torus(..), [a, b]) = (q.shape, bounds)
        else {
            return Ok(None);
        };
        let (circle, band) = match (a.trims.len(), b.trims.len()) {
            (1, n) if n > 1 => (a, b),
            (n, 1) if n > 1 => (b, a),
            _ => return Ok(None),
        };
        let c = circle.trims[0];
        let Some((cv, cp, curve)) = self.closed_edge(c.edge)? else {
            return Ok(None);
        };
        // A band is no seamed bound, and its lone circle runs about the surface's axis at one height.
        let used: HashSet<u64> = band.trims.iter().map(|t| t.edge).collect();
        if used.len() != band.trims.len() || !self.about_axis(q, &curve)? {
            return Ok(None);
        }
        if !self.full_turn(q, &band.trims)? {
            return Err(Error::Unsupported {
                entity: name_of(self.ix, sid)?.to_string(),
                id: sid,
            });
        }
        let first = band.trims[0];
        let (_, v, _, p) = self.travel(&first)?;
        Ok(Some(((c, cv, cp), (first, v[0], p[0]), band.trims.clone())))
    }

    /// The seam of a seamless periodic face and where it splits the second circle: the second circle's point
    /// at the first circle's angle (the second vertex's point turned about the axis), `None` when the two
    /// vertices already share an angle. Circles at one height (or tube angle) are [`Error::Unsupported`]
    /// naming the face: its bounds fit no seam (spec E3-06, "The surface swap").
    fn seam_point(
        &self,
        face: u64,
        q: &Quadric,
        pa: Point3,
        pb: Point3,
    ) -> Result<Option<Point3>, Error> {
        // The import tolerance, not `COINCIDENT`: the Cooke's two vertices sit 5 nm of arc apart (12-digit
        // coordinates, 0.7 um off the cylinder), and the seam joins them within the edge tolerance anyway.
        let tol = self.tol.length().value();
        let turn = wrap(q.angle(pa) - q.angle(pb));
        let (ha, hb) = (q.coords(pa)[1], q.coords(pb)[1]);
        let apart = match q.shape {
            Shape::Torus(_, minor) => wrap(ha - hb).abs() * minor.value(),
            _ => (ha - hb).abs(),
        };
        if apart <= COINCIDENT.length().value() {
            return Err(Error::Unsupported {
                entity: name_of(self.ix, face)?.to_string(),
                id: face,
            });
        }
        if q.lateral(pb) * turn.abs() <= tol {
            return Ok(None);
        }
        Ok(Some(turned(q, pb, turn)))
    }

    /// Where an apex cone's or a sphere cap's rim must split: its closed rim's point on the reference direction (angle 0,
    /// where OCCT splits it), `None` when the rim's vertex is already there. The rim is the face's only
    /// other bound, one closed edge; any other form is none. Reads the entity, so the rim is not yet built.
    fn apex_rim_split(
        &mut self,
        q: &Quadric,
        bounds: &[Bound],
    ) -> Result<Option<(u64, Point3)>, Error> {
        let (Shape::Cone(..) | Shape::Sphere(_), [Bound { trims, .. }]) = (q.shape, bounds) else {
            return Ok(None);
        };
        let [rim] = trims.as_slice() else {
            return Ok(None);
        };
        // A sphere's cap is a rim about the axis; any other rim is no cap and is left whole.
        let Some((_, pr, c)) = self.closed_edge(rim.edge)? else {
            return Ok(None);
        };
        if matches!(q.shape, Shape::Sphere(_)) && !self.about_axis(q, &c)? {
            return Ok(None);
        }
        let turn = wrap(-q.angle(pr));
        if q.lateral(pr) * turn.abs() <= self.tol.length().value() {
            return Ok(None);
        }
        Ok(Some((rim.edge, turned(q, pr, turn))))
    }

    /// Where the rim of a hemisphere must split: a sphere face bounded by one closed edge that is a great circle
    /// through both poles (NIST FTC 6 rd's face #351), starting at one pole, splits at the other, so each half is
    /// a meridian from pole to pole. `None` for any other bound. Reads the entity, so the rim is not yet built.
    fn hemisphere_split(
        &mut self,
        q: &Quadric,
        bound: &Bound,
    ) -> Result<Option<(u64, Point3)>, Error> {
        let (Shape::Sphere(r), [rim]) = (q.shape, bound.trims.as_slice()) else {
            return Ok(None);
        };
        let Some((_, from, curve)) = self.closed_edge(rim.edge)? else {
            return Ok(None);
        };
        let o = q.frame.origin;
        let z = q.frame.z_axis;
        let across = Point3 {
            x: Length::new(2.0 * o.x.value() - from.x.value()),
            y: Length::new(2.0 * o.y.value() - from.y.value()),
            z: Length::new(2.0 * o.z.value() - from.z.value()),
        };
        let tol = self.tol.length().value();
        let pole = |sign: f64| Point3 {
            x: Length::new(o.x.value() + sign * r.value() * z.x.value()),
            y: Length::new(o.y.value() + sign * r.value() * z.y.value()),
            z: Length::new(o.z.value() + sign * r.value() * z.z.value()),
        };
        let at_pole = dist(from, pole(1.0)).min(dist(from, pole(-1.0))) <= tol;
        // The edge's own midpoint is the other pole (a great circle's antipode), so the rim is the whole circle.
        let half = trim_point(&curve, false, 0.5)?;
        Ok((at_pole && dist(half, across) <= tol).then_some((rim.edge, across)))
    }

    /// Pre-pass for one face: when it is a seamless periodic face whose circles differ in angle, record the
    /// split of its second circle (or, beside a seamless band, its closed circle at the first arc's start angle), so every face using that edge (whichever is built first) uses its halves.
    fn plan_split(&mut self, id: u64) -> Result<(), Error> {
        const F: &str = "ADVANCED_FACE";
        let fps = entity(self.ix, id, F)?;
        let sid = Geometry::reference(id, F, fps, 2)?;
        let bound_ids = references(id, F, fps, 1)?;
        if self.g.is_bspline_surface(sid) {
            return self.plan_band_split(sid, &bound_ids);
        }
        if let [b] = bound_ids.as_slice() {
            if self.loop_name(*b)?.1 != "VERTEX_LOOP" {
                let q = self.g.quadric(sid)?;
                let bound = self.bound(*b)?;
                let split = match self.hemisphere_split(&q, &bound)? {
                    Some(at) => Some(at),
                    None => self.apex_rim_split(&q, &[bound])?,
                };
                if let Some((edge, w)) = split {
                    self.split_at.entry(edge).or_insert(w);
                }
            }
            return Ok(());
        }
        if bound_ids.len() < 2 {
            return Ok(());
        }
        let q = self.g.quadric(sid)?;
        let mut bounds = Vec::new();
        let mut apex = false;
        for b in bound_ids {
            if self.loop_name(b)?.1 == "VERTEX_LOOP" {
                apex = true;
            } else {
                bounds.push(self.bound(b)?);
            }
        }
        let (bounds, _) = self.split_holes(&q, bounds)?;
        if apex {
            // An apex cone: OCCT splits its rim at the reference direction (angle 0), so a rim vertex elsewhere splits the rim.
            if let Some((edge, w)) = self.apex_rim_split(&q, &bounds)? {
                self.split_at.entry(edge).or_insert(w);
            }
            return Ok(());
        }
        if let Some([(_, _, pa), (tb, _, pb)]) = self.two_circles(&q, &bounds)?
            && let Some(w) = self.seam_point(id, &q, pa, pb)?
        {
            self.split_at.entry(tb.edge).or_insert(w);
        } else if let Some(((tc, _, pc), (_, _, pf), _)) =
            self.band_beside_circle(sid, &q, &bounds)?
            && let Some(w) = self.seam_point(id, &q, pf, pc)?
        {
            self.split_at.entry(tc.edge).or_insert(w);
        }
        Ok(())
    }

    /// Pre-pass for a B-spline band face: when its second rim's vertex is off the seam's iso-line (the one
    /// through the first rim's vertex), record the rim's split there, so every face using that edge (the cap
    /// beside the band too) uses its halves. A face that is not that form records nothing; a band whose
    /// crossing is not found is refused here ([`Error::Unsupported`] naming its surface), as `band_seam` does.
    fn plan_band_split(&mut self, sid: u64, bound_ids: &[u64]) -> Result<(), Error> {
        let [a, b] = bound_ids else {
            return Ok(());
        };
        let surface = self.g.bspline_surface(sid)?;
        let (ba, bb) = (self.bound(*a)?, self.bound(*b)?);
        let ([ta], [tb]) = (ba.trims.as_slice(), bb.trims.as_slice()) else {
            return Ok(());
        };
        let (Some((_, pa, _)), Some((_, pb, curve))) =
            (self.closed_edge(ta.edge)?, self.closed_edge(tb.edge)?)
        else {
            return Ok(());
        };
        if ta.edge == tb.edge {
            return Ok(());
        }
        if let Some(seam) = self.band_seam(sid, &surface, pa, pb, &curve)?
            && let Some(w) = seam.split
        {
            self.split_at.entry(tb.edge).or_insert(w);
        }
        Ok(())
    }

    /// The seam of a B-spline band closed in one direction, between rim a's vertex at `pa` and rim b's at
    /// `pb` (rim b's edge `curve` is closed): on the iso-line of the closed direction through `pa`, ending on
    /// rim b at its crossing with that line, or at `pb` when it is already on it. `None` when the surface is
    /// closed in neither direction; a crossing not found is [`Error::Unsupported`] naming the surface.
    fn band_seam(
        &self,
        sid: u64,
        surface: &Surface,
        pa: Point3,
        pb: Point3,
        curve: &Curve3D,
    ) -> Result<Option<BandSeam>, Error> {
        let Some(axis) = closed_axis(surface)? else {
            return Ok(None);
        };
        let refused = |_| Error::Unsupported {
            entity: name_of(self.ix, sid)
                .unwrap_or("B_SPLINE_SURFACE_WITH_KNOTS")
                .to_string(),
            id: sid,
        };
        // Spec E3-06: rim b is split only when its vertex is off the iso-line by more than `BAND_SPLIT`.
        let tol = BAND_SPLIT.length().value();
        let ua = pcurve::invert_point(surface, pa, tol).map_err(refused)?;
        let split = pcurve::crossing(surface, curve, axis, ua[axis], tol).map_err(refused)?;
        let end = split.unwrap_or(pb);
        let ub = pcurve::invert_point(surface, end, tol).map_err(refused)?;
        Ok(Some(BandSeam {
            axis,
            at: ua[axis],
            from: ua[1 - axis],
            to: ub[1 - axis],
            end,
            split,
        }))
    }

    /// Add the synthesised seam edge: `curve` from `vertices[0]` at `points[0]` to `vertices[1]`.
    fn add_seam_edge(&mut self, curve: Curve3D, vertices: [VertexId; 2], points: [Point3; 2]) {
        let cid = self.b.add_curve3d(curve.clone());
        let eid = self.b.add_edge_tol(cid, curve.domain(), vertices, self.tol);
        // No file instance has this number, so the seam cannot clash with an `EDGE_CURVE`.
        self.edges.insert(
            SYNTHESISED_SEAM,
            EdgeInfo {
                id: eid,
                curve,
                start: vertices[0],
                end: vertices[1],
                same_sense: true,
                points,
            },
        );
    }

    /// The parts of the split edge `cut` as a loop runs them from the split point: the rest of the edge,
    /// then the part up to the split point. The edge is built, so its halves exist.
    fn parts_from_split(&mut self, cut: RawTrim) -> Result<Vec<RawTrim>, Error> {
        self.edge(cut.edge)?;
        let mut halves = [Bound {
            declared_outer: false,
            trims: vec![cut],
        }];
        self.expand_splits(&mut halves)?;
        let [Bound { mut trims, .. }] = halves;
        trims.rotate_left(1);
        Ok(trims)
    }

    /// Replace each trim of a split edge by its two halves, in the order they run from the edge's vertex.
    fn expand_splits(&mut self, bounds: &mut [Bound]) -> Result<(), Error> {
        for b in bounds {
            let mut out = Vec::new();
            for t in &b.trims {
                if !self.split_at.contains_key(&t.edge) {
                    out.push(*t);
                    continue;
                }
                let same_sense = self.edge(t.edge)?.same_sense;
                let [h0, h1] = self.halves[&t.edge];
                let half = |edge, forward| RawTrim { edge, forward };
                if t.forward == same_sense {
                    out.extend([half(h0, true), half(h1, true)]);
                } else {
                    out.extend([half(h1, false), half(h0, false)]);
                }
            }
            b.trims = out;
        }
        Ok(())
    }

    /// A B-spline face closed in u or in v whose bounds are two closed edges and no seam edge (the Cooke's ruled
    /// annulus, a band closed in v): the one bound that joins them with a synthesised seam along the surface's
    /// iso-line of the closed direction through the first rim's vertex, as the first rim, seam, the second
    /// rim, seam back (spec E3-06, "Poles, seams, the whole sphere"). When the second rim's vertex is off that
    /// line the seam ends on the rim at its crossing, which splits it there ([`Self::plan_split`]), and the
    /// loop runs the rim's two parts from that point. `None` when the face is not that form; a seam that
    /// cannot be fitted or a crossing that was not planned is [`Error::Unsupported`] naming the surface.
    fn synthesise_closed_seam(
        &mut self,
        sid: u64,
        surface: &Surface,
        bounds: &[Bound],
    ) -> Result<Option<Bound>, Error> {
        let [a, b] = bounds else {
            return Ok(None);
        };
        let ([ta], [tb]) = (a.trims.as_slice(), b.trims.as_slice()) else {
            return Ok(None);
        };
        if ta.edge == tb.edge || closed_axis(surface)?.is_none() {
            return Ok(None);
        }
        let mut ends = Vec::new();
        for t in [ta, tb] {
            let e = self.edge(t.edge)?;
            if e.start != e.end {
                return Ok(None);
            }
            ends.push((e.start, e.points[0]));
        }
        let ((va, pa), (vb, pb)) = (ends[0], ends[1]);
        let refused = || Error::Unsupported {
            entity: name_of(self.ix, sid)
                .unwrap_or("B_SPLINE_SURFACE_WITH_KNOTS")
                .to_string(),
            id: sid,
        };
        let curve_b = self.edges[&tb.edge].curve.clone();
        let Some(seam) = self.band_seam(sid, surface, pa, pb, &curve_b)? else {
            return Ok(None);
        };
        let (end_vertex, parts) = match seam.split {
            None => (vb, vec![*tb]),
            Some(w) => {
                // Another face may have split the edge elsewhere; the halves must meet this seam.
                if self
                    .split_at
                    .get(&tb.edge)
                    .is_none_or(|at| dist(*at, w) > self.tol.length().value())
                {
                    return Err(refused());
                }
                let [h0, _] = self.halves[&tb.edge];
                (self.edges[&h0].end, self.parts_from_split(*tb)?)
            }
        };
        let curve = pcurve::iso_curve(
            surface,
            seam.axis,
            seam.at,
            seam.from,
            seam.to,
            self.tol.length().value(),
        )
        .map_err(|_| refused())?;
        self.add_seam_edge(curve, [va, end_vertex], [pa, seam.end]);
        let mut trims = vec![*ta, seam_trim(true)];
        trims.extend(parts);
        trims.push(seam_trim(false));
        Ok(Some(Bound {
            declared_outer: false,
            trims,
        }))
    }

    /// Pcurves of the loop [`Self::synthesise_closed_seam`] made: the first rim from the end of the closed
    /// direction (u or v) it runs away from, the seam at the end it reaches, the second rim fitted from there
    /// (it runs back), and the seam at the end it reaches. The seam is the iso-curve the loop's synthesiser
    /// fitted, so the first rim may start anywhere in the closed direction, its pcurve unwrapped across the knot
    /// range's end, and the second rim may be the two parts of a split. A second rim that does not end where the
    /// first started is refused.
    fn closed_seam_trims(
        &mut self,
        face: u64,
        sid: u64,
        surface: &Surface,
        bound: &Bound,
    ) -> Result<Vec<Built>, Error> {
        let [ra, sf, rims @ .., sb] = bound.trims.as_slice() else {
            unreachable!("synthesise_closed_seam makes at least four trims")
        };
        let [rb, more @ ..] = rims else {
            unreachable!("synthesise_closed_seam makes at least four trims")
        };
        // `k` is the closed direction (0 for u, 1 for v); points are `[u, v]`, built by `uv(along k, other)`.
        let k = closed_axis(surface)?.unwrap_or(0);
        let uv = |c: f64, x: f64| if k == 0 { [c, x] } else { [x, c] };
        let (us, vs) = surface.domains();
        let (lo, hi) = if k == 0 { us } else { vs };
        let (lo, hi) = (lo.value(), hi.value());
        let round = KNOT_ROUND_OFF.param().value();
        let refused = |this: &Self| -> Error {
            Error::Unsupported {
                entity: name_of(this.ix, sid)
                    .unwrap_or("B_SPLINE_SURFACE_WITH_KNOTS")
                    .to_string(),
                id: sid,
            }
        };
        let ends = |pc: &Curve2D| -> Result<([f64; 2], [f64; 2]), Error> {
            let (c, d) = pc.domain();
            let (p, q) = (
                pc.evaluate(c).map_err(nurbs)?,
                pc.evaluate(d).map_err(nurbs)?,
            );
            let at = |p: Point2| {
                if k == 0 {
                    [p.x.value(), p.y.value()]
                } else {
                    [p.y.value(), p.x.value()]
                }
            };
            Ok((at(p), at(q)))
        };
        let fit = |this: &mut Self, t: &RawTrim, start: Option<[f64; 2]>| {
            #[cfg(test)]
            tests::SEAM_HINTS.with(|h| h.borrow_mut().push(start));
            let (eid, vertices, reversed, points) = this.travel(t)?;
            let pc = pcurve::fit_from(
                &Trim {
                    surface,
                    edge: &this.edges[&t.edge].curve,
                    reversed,
                    tolerance: this.tol.length(),
                    ceiling: this.b.ceiling().length(),
                    face,
                    edge_id: t.edge,
                },
                start,
            )?;
            Ok::<_, Error>(Built {
                edge: Some(eid),
                vertices,
                points,
                reversed,
                pc,
            })
        };
        // Two values along the closed direction at `v` (the other coordinate) are one end when they agree to `KNOT_ROUND_OFF` or the surface points
        // lie within the import tolerance (inversion of 12-digit file coordinates is about 1e-10 off).
        let tol = self.tol.length().value();
        // Not across the closed surface: u at `lo` and at `hi` are one point in 3D and two ends in the pcurve.
        let near = |x: f64, y: f64, v: f64| -> Result<bool, Error> {
            if (x - y).abs() <= round {
                return Ok(true);
            }
            if (x - y).abs() >= 0.5 * (hi - lo) {
                return Ok(false);
            }
            // A coordinate unwrapped across the knot range's end is the same point of the closed surface.
            let at = |u: f64| {
                let u = if (lo..=hi).contains(&u) {
                    u
                } else {
                    lo + (u - lo).rem_euclid(hi - lo)
                };
                let [su, sv] = uv(u, v);
                surface
                    .evaluate(Param::new(su), Param::new(sv))
                    .map_err(nurbs)
            };
            let (p, q) = (at(x)?, at(y)?);
            Ok(dist(p, q) <= tol)
        };
        // The first rim starts at the u end it runs away from, so it stays inside the knot range.
        let mut a = fit(self, ra, None)?;
        // The direction is read a quarter along the rim: a full circle's two ends are one u end up to noise.
        let ([su, sv], _) = ends(&a.pc)?;
        let (c, d) = a.pc.domain();
        let q =
            a.pc.evaluate(Param::new(c.value() + 0.25 * (d.value() - c.value())))
                .map_err(nurbs)?;
        let quarter = if k == 0 { q.x.value() } else { q.y.value() };
        let want = if quarter > su { lo } else { hi };
        // A band's first rim may start between the ends: its pcurve then starts there and runs a period.
        let interior = !near(su, lo, sv)? && !near(su, hi, sv)?;
        if !interior && !near(su, want, sv)? {
            a = fit(self, ra, Some(uv(want, sv)))?;
        }
        let ([au, av], [a1, _]) = ends(&a.pc)?;
        if !interior && !near(au, want, av)? {
            return Err(refused(self));
        }
        let keep = |x: f64| if interior { x } else { x.clamp(lo, hi) };
        let a1 = keep(a1);
        // Rim b starts at its own vertex: its parameter on the surface, unwrapped to the seam's end `a1`
        // (half a period of it), else rim a's `v` at `a1` when the inversion fails.
        let own = {
            let p = self.travel(rb)?.3[0];
            let w = hi - lo;
            let g = uv(a1, av);
            surface
                .invert(p, (Param::new(g[0]), Param::new(g[1])))
                .ok()
                .map(|(pu, pv)| {
                    let [x, y] = if k == 0 {
                        [pu.value(), pv.value()]
                    } else {
                        [pv.value(), pu.value()]
                    };
                    let x = x + w * ((a1 - x) / w).round();
                    uv(x, y)
                })
        };
        // The second rim's parts, each starting where the one before ended.
        let mut bs = vec![fit(self, rb, Some(own.unwrap_or_else(|| uv(a1, av))))?];
        for t in more {
            let [c, x] = ends(&bs[bs.len() - 1].pc)?.1;
            bs.push(fit(self, t, Some(uv(c, x)))?);
        }
        let ([bu, bv], _) = ends(&bs[0].pc)?;
        if !near(bu, a1, bv)? {
            return Err(refused(self));
        }
        let a2 = keep(ends(&bs[bs.len() - 1].pc)?.1[0]);
        // Rim b's last part must end where rim a started: else `back` joins points a period apart, which the
        // loop's closure widening would hide.
        if !near(a2, au, av)? {
            return Err(refused(self));
        }
        let seam = |this: &mut Self, t: &RawTrim, u: f64, from: f64, to: f64| {
            let (eid, vertices, reversed, points) = this.travel(t)?;
            Ok::<_, Error>(Built {
                edge: Some(eid),
                vertices,
                points,
                reversed,
                pc: segment(uv(u, from), uv(u, to))?,
            })
        };
        let down = seam(self, sf, a1, av, bv)?;
        let back = seam(self, sb, a2, bv, av)?;
        let mut out = vec![a, down];
        out.extend(bs);
        out.push(back);
        Ok(out)
    }

    /// Commit built trims to the builder: their pcurves, trims, and the vertices and edges they use. Also
    /// the loop's uv polygon.
    fn commit(
        &mut self,
        built: Vec<Built>,
    ) -> Result<(Vec<rumi_brep::TrimId>, Vec<[f64; 2]>), Error> {
        let mut ids = Vec::new();
        let mut polygon = Vec::new();
        for t in built {
            sample(&t.pc, &mut polygon)?;
            let domain = t.pc.domain();
            let cid = self.b.add_curve2d(t.pc);
            for v in t.vertices {
                self.used_vertices.insert(v.index());
            }
            if let Some(e) = t.edge {
                self.used_edges.insert(e.index());
            }
            ids.push(self.b.add_trim(TrimInput {
                edge: t.edge,
                vertices: t.vertices,
                reversed: t.reversed,
                kind: None,
                curve: cid,
                domain,
            }));
        }
        Ok((ids, polygon))
    }

    /// The trim's travel: edge, vertices, whether it runs against the edge's curve, and its end points.
    fn travel(&mut self, t: &RawTrim) -> Result<(EdgeId, [VertexId; 2], bool, [Point3; 2]), Error> {
        let e = self.edge(t.edge)?;
        let (from, to) = if e.same_sense {
            (e.points[0], e.points[1])
        } else {
            (e.points[1], e.points[0])
        };
        let reversed = t.forward != e.same_sense;
        Ok(if t.forward {
            (e.id, [e.start, e.end], reversed, [from, to])
        } else {
            (e.id, [e.end, e.start], reversed, [to, from])
        })
    }

    /// Pcurves of a planar face's trim, by inversion and fit.
    fn plane_trims(
        &mut self,
        face: u64,
        surface: &Surface,
        bound: &Bound,
    ) -> Result<Vec<Built>, Error> {
        let mut out = Vec::new();
        for t in &bound.trims {
            out.push(self.fitted_trim(face, surface, t, None)?);
        }
        insert_pole_trims(
            &PoleRows::Surface(pcurve::poles(surface)?),
            out,
            self.tol.length().value(),
        )
    }

    /// One trim by inversion and fit, its pcurve starting near `start` when given ([`pcurve::fit_from`]).
    fn fitted_trim(
        &mut self,
        face: u64,
        surface: &Surface,
        t: &RawTrim,
        start: Option<[f64; 2]>,
    ) -> Result<Built, Error> {
        let (eid, vertices, reversed, points) = self.travel(t)?;
        let trim = Trim {
            surface,
            edge: &self.edges[&t.edge].curve,
            reversed,
            tolerance: self.tol.length(),
            ceiling: self.b.ceiling().length(),
            face,
            edge_id: t.edge,
        };
        Ok(Built {
            edge: Some(eid),
            vertices,
            points,
            reversed,
            pc: pcurve::fit_from(&trim, start)?,
        })
    }

    /// The trims of a loop in order, each fitted from where the one before ended, the first from `start`.
    fn chained_trims(
        &mut self,
        face: u64,
        surface: &Surface,
        trims: &[RawTrim],
        mut start: Option<[f64; 2]>,
    ) -> Result<Vec<Built>, Error> {
        let mut out = Vec::new();
        for t in trims {
            let built = self.fitted_trim(face, surface, t, start)?;
            start = Some(uv_at(&built.pc, built.pc.domain().1)?);
            out.push(built);
        }
        Ok(out)
    }

    /// Pcurves of a loop that uses an edge of a closed B-spline surface both ways (the file's own seam): the trims
    /// are chained, so the seam's two uses land on the two ends of the closed direction. A loop off by a period (a
    /// joint or a seam trim half a period or more off, or another trim past the surface's range by more than the
    /// loop's largest joint gap) is [`Error::Unsupported`] naming the surface; a smaller gap reads, widened by
    /// `build()` (ADR-0045). A loop with a second joint at a collapsed row (a pole) is `Unsupported` too, naming
    /// the surface.
    fn own_seam_trims(
        &mut self,
        face: u64,
        sid: u64,
        surface: &Surface,
        bound: &Bound,
    ) -> Result<Vec<Built>, Error> {
        let tol = self.tol.length().value();
        let rows = PoleRows::Surface(pcurve::poles(surface)?);
        // Across a collapsed row the coordinate along it jumps, and a hint would undo the jump: start after one.
        let mut trims = bound.trims.clone();
        for i in 0..trims.len() {
            if rows.at(self.travel(&trims[i])?.3[0], tol).is_some() {
                trims.rotate_left(i);
                break;
            }
        }
        let closed = closed_directions(surface)?;
        let (us, vs) = surface.domains();
        let (lo, hi) = ([us.0.value(), vs.0.value()], [us.1.value(), vs.1.value()]);
        let width = [hi[0] - lo[0], hi[1] - lo[1]];
        let samples = |built: &[Built]| -> Result<Vec<[f64; 2]>, Error> {
            let mut out = Vec::new();
            for b in built {
                sample(&b.pc, &mut out)?;
                out.push(uv_at(&b.pc, b.pc.domain().1)?);
            }
            Ok(out)
        };
        let mut out = self.chained_trims(face, surface, &trims, None)?;
        // The first trim's side of the seam is a guess: a loop a whole period off is fitted again, shifted back.
        let points = samples(&out)?;
        let mut shift = [0.0; 2];
        for k in (0..2).filter(|&k| closed[k]) {
            let min = points.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
            let max = points
                .iter()
                .map(|p| p[k])
                .fold(f64::NEG_INFINITY, f64::max);
            shift[k] = width[k] * ((lo[k] + hi[k] - min - max) / (2.0 * width[k])).round();
        }
        if shift != [0.0; 2] {
            let [u, v] = uv_at(&out[0].pc, out[0].pc.domain().0)?;
            let start = Some([u + shift[0], v + shift[1]]);
            out = self.chained_trims(face, surface, &trims, start)?;
        }
        let refused = || Error::Unsupported {
            entity: name_of(self.ix, sid)
                .unwrap_or("B_SPLINE_SURFACE_WITH_KNOTS")
                .to_string(),
            id: sid,
        };
        // A joint refuses only when it is off by a period, half of one or more: `build()` widens and reports any
        // smaller gap (ADR-0045). The largest gap says how far past the range's end the loop may then run.
        let mut gap = [0.0_f64; 2];
        // The loop starts after the first pole; at a second one the chained fit undoes the jump (#3602).
        let mut pole_joints = 0;
        for (i, a) in out.iter().enumerate() {
            let b = &out[(i + 1) % out.len()];
            // At a pole the two ends differ along the row: `insert_pole_trims` joins them.
            if a.vertices[1] == b.vertices[0] && rows.at(a.points[1], tol).is_some() {
                pole_joints += 1;
                if pole_joints > 1 {
                    return Err(refused());
                }
                continue;
            }
            let end = uv_at(&a.pc, a.pc.domain().1)?;
            let next = uv_at(&b.pc, b.pc.domain().0)?;
            for k in 0..2 {
                let d = (end[k] - next[k]).abs();
                if closed[k] && d >= 0.5 * width[k] {
                    return Err(refused());
                }
                gap[k] = gap[k].max(d);
            }
        }
        let at = |p: [f64; 2]| {
            let [u, v] = [0, 1].map(|k| {
                if closed[k] && !(lo[k]..=hi[k]).contains(&p[k]) {
                    lo[k] + (p[k] - lo[k]).rem_euclid(width[k])
                } else {
                    p[k].clamp(lo[k], hi[k])
                }
            });
            surface
                .evaluate(Param::new(u), Param::new(v))
                .map_err(nurbs)
        };
        // A loop that crosses the seam (a hole across it) does so on an edge it uses once: past the range by more
        // than the gap and, in space, by more than the import tolerance, that is refused. The file's seam edge
        // lies along the surface's seam by the file's own word, so where it strays is a gap, and reading refuses on
        // no gap size (ADR-0045): near a pole a small miss is a large angle. Half a period off is the other side.
        let seams = seam_edges(std::slice::from_ref(bound));
        for (t, built) in trims.iter().zip(&out) {
            for p in samples(std::slice::from_ref(built))? {
                let q = [0, 1].map(|k| p[k].clamp(lo[k] - gap[k], hi[k] + gap[k]));
                let near = (0..2).all(|k| !closed[k] || (p[k] - q[k]).abs() < 0.5 * width[k]);
                if !(near && (seams.contains(&t.edge) || dist(at(p)?, at(q)?) <= tol)) {
                    return Err(refused());
                }
            }
        }
        insert_pole_trims(&rows, out, tol)
    }

    /// Set a torus's tube cut opposite the circular mean of the samples' tube angles, so a rim on the default cut at
    /// +-pi does not straddle it (a band's cut comes from its rims, `tube_cut_between_rims`). Other shapes are untouched.
    fn set_tube_cut(&mut self, q: &mut Quadric, bounds: &[Bound]) -> Result<(), Error> {
        if !matches!(q.shape, Shape::Torus(..)) {
            return Ok(());
        }
        let (mut sin, mut cos) = (0.0_f64, 0.0_f64);
        for t in bounds.iter().flat_map(|b| &b.trims) {
            for p in sample_points(&self.edge(t.edge)?.curve)? {
                let (s, c) = q.coords(p)[1].sin_cos();
                sin += s;
                cos += c;
            }
        }
        if sin.hypot(cos) > 0.0 {
            q.tube_cut = sin.atan2(cos) + PI;
        }
        Ok(())
    }

    /// Set a torus band's tube cut opposite the middle of its tube range: from the `Outer` rim's tube angle on to
    /// the other rim's (the face lies on the side the `Outer` rim turns with, spec E3-06, "Seam-free analytic
    /// faces"), so a band past half the tube reads on the side the rims say (#1648). Other shapes are untouched.
    fn tube_cut_between_rims(
        &mut self,
        q: &mut Quadric,
        bounds: &[Bound],
        [outer, other]: [usize; 2],
    ) -> Result<(), Error> {
        if !matches!(q.shape, Shape::Torus(..)) {
            return Ok(());
        }
        let mut at = [0.0; 2];
        for (a, i) in at.iter_mut().zip([outer, other]) {
            *a = q.coords(self.travel(&bounds[i].trims[0])?.3[0])[1];
        }
        q.tube_cut = at[0] + 0.5 * (at[1] - at[0]).rem_euclid(TAU) + PI;
        Ok(())
    }

    /// A cylinder or sphere patch for the face: the full turn from the seam's angle, over the range of
    /// heights or latitudes its edges reach (spec E3-06, "Surface extent"). Returns the surface and its
    /// `u` and `v` ranges.
    /// Cut at `anchor` when the loops give one (a cylinder's rims, spec E3-06, "Seam-free analytic faces"),
    /// at the seam's angle otherwise.
    #[allow(clippy::type_complexity)]
    fn periodic_surface_at(
        &mut self,
        id: u64,
        surface: u64,
        q: &Quadric,
        bounds: &[Bound],
        samples: &[Point3],
        anchor: Option<f64>,
    ) -> Result<(Surface, (f64, f64), (f64, f64)), Error> {
        let mut seen = HashSet::new();
        let mut seam = None;
        for t in bounds.iter().flat_map(|b| &b.trims) {
            if !seen.insert(t.edge) {
                seam = Some(t.edge);
            }
        }
        // No seam and a bound that is one closed edge or arcs round a whole turn: a whole turn with no seam to anchor u0 (CR #918), so it is not read rather than read as u0 = 0. The
        // error names the surface (the entity), not the face.
        if seam.is_none() && anchor.is_none() {
            for b in bounds {
                let whole = match b.trims.as_slice() {
                    [t] => {
                        let e = self.edge(t.edge)?;
                        e.start == e.end
                    }
                    trims => self.full_turn(q, trims)?,
                };
                if whole {
                    return Err(Error::Unsupported {
                        entity: name_of(self.ix, surface)?.to_string(),
                        id: surface,
                    });
                }
            }
        }
        // The seam's angle; at a pole the angle means nothing, so the end farther from the axis gives it.
        let u0 = match seam {
            _ if anchor.is_some() => anchor.unwrap_or(0.0),
            Some(e) => {
                let [a, z] = self.edge(e)?.points;
                if q.lateral(a) >= q.lateral(z) {
                    q.angle(a)
                } else {
                    q.angle(z)
                }
            }
            None => 0.0,
        };
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in samples {
            let v = q.coords(*p)[1];
            lo = lo.min(v);
            hi = hi.max(v);
        }
        if !lo.is_finite() || !hi.is_finite() || hi <= lo {
            return Err(bad(
                id,
                "ADVANCED_FACE",
                "face spans no height or latitude".into(),
            ));
        }
        // A torus face whose samples reach round the whole tube is closed in `v`: the patch would need a seam
        // in `v` too. The samples are `EDGE_SAMPLES` steps per edge, so a full circle reaches within one step
        // of 2 pi; two steps is the margin.
        if matches!(q.shape, Shape::Torus(..)) && hi - lo > TAU - 2.0 * TAU / EDGE_SAMPLES as f64 {
            return Err(Error::Unsupported {
                entity: name_of(self.ix, surface)?.to_string(),
                id: surface,
            });
        }
        let (lo, hi) = match q.shape {
            Shape::Sphere(_) => (lo.max(-FRAC_PI_2), hi.min(FRAC_PI_2)),
            _ => (lo, hi),
        };
        let urange = (u0, full_turn_floor(u0, TAU));
        let (lo, hi) = snap_to_poles(q, (lo, hi), self.tol.length().value());
        Ok((q.patch(surface, urange, (lo, hi))?, urange, (lo, hi)))
    }

    /// The loop-closure limit: `bounded`, the larger of the edge tolerance and the declared uncertainty (ADR-0037).
    /// A loop past it widens the edge where it fails to close (ADR-0045).
    fn closure_limit(&self) -> f64 {
        self.bounded.length().value()
    }

    /// Trims of a loop on a cylinder, cone, sphere or torus: the lifted kind over each edge, the first at the period nearest `u0`
    /// (and, on a torus, the tube period nearest `v0`; spec E3-06, "Pcurves"). A loop that closes only within the
    /// remainder `pcurve::lift_loop` returns widens the edge of its last trim (ADR-0045).
    fn lifted_trims(
        &mut self,
        face: u64,
        surface: &Surface,
        [u0, v0]: [f64; 2],
        bound: &Bound,
        face_reversed: bool,
    ) -> Result<(Vec<Built>, [i32; 2]), Error> {
        let mut travelled = Vec::new();
        for t in &bound.trims {
            travelled.push((t.edge, self.travel(t)?));
        }
        let lifted = {
            let trims: Vec<Trim> = travelled
                .iter()
                .map(|(edge_id, (_, _, reversed, _))| Trim {
                    surface,
                    edge: &self.edges[edge_id].curve,
                    reversed: *reversed,
                    tolerance: self.tol.length(),
                    ceiling: self.b.ceiling().length(),
                    face,
                    edge_id: *edge_id,
                })
                .collect();
            // `lift_loop` counts a joint as a pole's by the predicate `insert_pole_trims` uses: the trims share
            // the vertex and it lies on a known row within its own tolerance, the closing joint included.
            let rows = PoleRows::Surface(pcurve::poles(surface)?);
            let n = travelled.len();
            let joints: Vec<bool> = (0..n)
                .map(|i| {
                    let (a, b) = (&travelled[i].1, &travelled[(i + 1) % n].1);
                    a.1[1] == b.1[0] && rows.at(a.3[1], self.tol.length().value()).is_some()
                })
                .collect();
            let mut lifted = pcurve::lift_loop(&trims, Param::new(u0), Param::new(v0), &joints)?;
            // `lift_loop` keeps `u` continuous across a pole, so a loop round it ends a whole turn from where it
            // started: the trims after the first pole are lifted again a turn back, and `insert_pole_trims` adds
            // the `Singular` trim across the step. A meridian a half turn from the one before the pole is a tie
            // for continuity (a hemisphere): the side that runs the loop the way the face wants is taken. So it is
            // when the closing joint is a pole's too (a lune between two meridians): nothing but the poles joins
            // the two sides, so continuity says nothing and `turns` is the nearer side only.
            let pole = (0..n.saturating_sub(1)).find(|&i| joints[i]);
            if let Some(i) = pole {
                let turns = ((uv_end(&lifted.curves[n - 1], true)?
                    - uv_end(&lifted.curves[0], false)?)
                    / TAU)
                    .round();
                // The later trims lifted again from where the first of them started, `shift` turns on.
                let first = uv_end(&lifted.curves[i + 1], false)?;
                let relift = |shift: f64| -> Result<Vec<Curve2D>, Error> {
                    let at = first + shift * TAU;
                    Ok(
                        pcurve::lift_loop(&trims[i + 1..], Param::new(at), Param::new(v0), &[])?
                            .curves,
                    )
                };
                let mut curves = lifted.curves[..=i].to_vec();
                let mut back = relift(-turns)?;
                let d = uv_end(&back[0], false)? - uv_end(&curves[i], true)?;
                if joints[n - 1] || (d.abs() - PI).abs() <= POLE_TIE.radians() {
                    let mut all = curves.clone();
                    all.extend(back.iter().cloned());
                    // The loops of a face that is not reversed run counter-clockwise in `(u, v)`.
                    if (uv_area(&all)? < 0.0) != face_reversed {
                        back = relift(-turns - d.signum())?;
                    }
                }
                curves.extend(back);
                lifted.curves = curves;
            }
            lifted
        };
        let gap = lifted.remainder.value().abs();
        if gap > self.closure_limit()
            && let Some((_, (eid, ..))) = travelled.last()
        {
            self.b.widen_edge(*eid, DistTol::new(Length::new(gap)));
        }
        let turns = lifted.turns;
        Ok((
            travelled
                .into_iter()
                .zip(lifted.curves)
                .map(|((_, (eid, vertices, reversed, points)), pc)| Built {
                    edge: Some(eid),
                    vertices,
                    points,
                    reversed,
                    pc,
                })
                .collect(),
            turns,
        ))
    }

    /// Trims of a loop on a cylinder, cone, sphere or torus: every trim is lifted (`lifted_trims`) and a `Singular`
    /// trim inserted where two meet at a pole with different `u` (spec E3-06, "Poles, seams, the whole sphere").
    fn periodic_trims(
        &mut self,
        face: u64,
        surface: &Surface,
        start: [f64; 2],
        bound: &Bound,
        face_reversed: bool,
    ) -> Result<Vec<Built>, Error> {
        let (lifted, _) = self.lifted_trims(face, surface, start, bound, face_reversed)?;
        insert_pole_trims(
            &PoleRows::Surface(pcurve::poles(surface)?),
            lifted,
            self.tol.length().value(),
        )
    }
}

/// The `u` of `c` at its end (`last`) or its start.
fn uv_end(c: &Curve2D, last: bool) -> Result<f64, Error> {
    let (a, z) = c.domain();
    Ok(c.evaluate(if last { z } else { a })
        .map_err(nurbs)?
        .x
        .value())
}

/// The `[u, v]` of `c` at its parameter `t`.
fn uv_at(c: &Curve2D, t: Param) -> Result<[f64; 2], Error> {
    let p = c.evaluate(t).map_err(nurbs)?;
    Ok([p.x.value(), p.y.value()])
}

/// The signed `(u, v)` area (counter-clockwise positive) of the polygon `commit` would build for `curves`.
fn uv_area(curves: &[Curve2D]) -> Result<f64, Error> {
    let mut polygon = Vec::new();
    for c in curves {
        sample(c, &mut polygon)?;
    }
    Ok(signed_area(&polygon))
}

/// `v` with an end within `tol`, the vertex's own tolerance, of a pole row of `q` (a sphere's latitude +-pi/2,
/// an apex cone's height 0) snapped onto it, so the box reaches the row exactly and `Surface::poles` finds it.
fn snap_to_poles(q: &Quadric, (lo, hi): Range, tol: f64) -> Range {
    let snap = |v: f64, row: f64, per_unit: f64| {
        if (v - row).abs() * per_unit <= tol {
            row
        } else {
            v
        }
    };
    match q.shape {
        Shape::Sphere(r) => (
            snap(lo, -FRAC_PI_2, r.value()),
            snap(hi, FRAC_PI_2, r.value()),
        ),
        Shape::Cone(r, half) if r.value() == 0.0 => {
            let k = half.value().tan().abs();
            (snap(lo, 0.0, k), snap(hi, 0.0, k))
        }
        _ => (lo, hi),
    }
}

/// Where a face's collapsed rows are: the rows `pcurve::poles` finds on a surface.
enum PoleRows {
    Surface(Vec<pcurve::Pole>),
}

impl PoleRows {
    /// The collapsed row `point` lies on within `tol`, the vertex's own tolerance, as (fixed axis, its value);
    /// `None` if it is on none.
    fn at(&self, point: Point3, tol: f64) -> Option<(usize, f64)> {
        match self {
            PoleRows::Surface(rows) => rows
                .iter()
                .find(|p| dist(p.point, point) <= tol)
                .map(|p| (p.axis, p.value)),
        }
    }
}

/// Where two trims of a loop meet at a pole or apex with different coordinates along its row, a `Singular` trim
/// between them.
fn insert_pole_trims(rows: &PoleRows, mut out: Vec<Built>, tol: f64) -> Result<Vec<Built>, Error> {
    let n = out.len();
    let mut poles = Vec::new();
    for i in 0..n {
        let (a, b) = (&out[i], &out[(i + 1) % n]);
        let pole = a.points[1];
        if a.vertices[1] != b.vertices[0] {
            continue;
        }
        let Some((axis, _)) = rows.at(pole, tol) else {
            continue;
        };
        let end = a.pc.evaluate(a.pc.domain().1).map_err(nurbs)?;
        let start = b.pc.evaluate(b.pc.domain().0).map_err(nurbs)?;
        // The coordinate along the row: `u` for a collapsed `v` row, `v` for a collapsed `u` row.
        let (e, s) = if axis == 1 {
            (end.x.value(), start.x.value())
        } else {
            (end.y.value(), start.y.value())
        };
        if (e - s).abs() > KNOT_ROUND_OFF.param().value() {
            poles.push((
                i + 1,
                Built {
                    edge: None,
                    vertices: [a.vertices[1]; 2],
                    points: [pole, pole],
                    reversed: false,
                    // From one curve's end to the next's start: short of the row when the file's curve is.
                    pc: segment(
                        [end.x.value(), end.y.value()],
                        [start.x.value(), start.y.value()],
                    )?,
                },
            ));
        }
    }
    for (at, t) in poles.into_iter().rev() {
        out.insert(at, t);
    }
    Ok(out)
}

fn nurbs(e: impl ToString) -> Error {
    Error::Nurbs(rumi_nurbs::Error::Inversion(e.to_string()))
}

/// The edge curve at the trim fraction `s`, through the E1-06 trim-to-edge map.
fn trim_point(curve: &Curve3D, reversed: bool, s: f64) -> Result<Point3, Error> {
    let (c, d) = curve.domain();
    let s = if reversed { 1.0 - s } else { s };
    curve
        .evaluate(Param::new(c.value() + s * (d.value() - c.value())))
        .map_err(nurbs)
}

/// `EDGE_SAMPLES + 1` points along an edge curve, for the extent of a face's surface.
fn sample_points(curve: &Curve3D) -> Result<Vec<Point3>, Error> {
    (0..=EDGE_SAMPLES)
        .map(|k| trim_point(curve, false, k as f64 / EDGE_SAMPLES as f64))
        .collect()
}

/// The direction (0 for u, 1 for v) in which the surface's first and last ends coincide, u first (a closed, not necessarily periodic, form); `None` if neither.
fn closed_axis(surface: &Surface) -> Result<Option<usize>, Error> {
    Ok(closed_directions(surface)?.iter().position(|&c| c))
}

/// Per direction (u, v), whether the surface's first and last ends coincide.
fn closed_directions(surface: &Surface) -> Result<[bool; 2], Error> {
    let (us, vs) = surface.domains();
    let mut closed = [true; 2];
    for (k, (a0, a1), (o0, o1)) in [(0, us, vs), (1, vs, us)] {
        let ev = |c: f64, x: f64| {
            let [u, v] = if k == 0 { [c, x] } else { [x, c] };
            surface
                .evaluate(Param::new(u), Param::new(v))
                .map_err(nurbs)
        };
        for f in [0.0, 0.5, 1.0] {
            let x = o0.value() + f * (o1.value() - o0.value());
            if dist(ev(a0.value(), x)?, ev(a1.value(), x)?) > COINCIDENT.length().value() {
                closed[k] = false;
                break;
            }
        }
    }
    Ok(closed)
}

/// The points of the axis a cap may reach: a cone's apex, a sphere's south and north poles.
fn axis_ends(q: &Quadric) -> Vec<Point3> {
    let f = q.frame;
    let at = |s: f64, r: f64| Point3 {
        x: Length::new(f.origin.x.value() + s * r * f.z_axis.x.value()),
        y: Length::new(f.origin.y.value() + s * r * f.z_axis.y.value()),
        z: Length::new(f.origin.z.value() + s * r * f.z_axis.z.value()),
    };
    match q.shape {
        Shape::Cone(..) => vec![at(0.0, 0.0)],
        Shape::Sphere(r) => vec![at(-1.0, r.value()), at(1.0, r.value())],
        _ => Vec::new(),
    }
}

/// A degree-1 pcurve from `from` to `to` over `[0, 1]`.
fn segment(from: [f64; 2], to: [f64; 2]) -> Result<Curve2D, Error> {
    let p = |a: [f64; 2]| Point2 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
    };
    let knots = [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec();
    Ok(Curve2D::new(1, knots, vec![p(from), p(to)], None)?)
}

/// The angle `a` (radians) wrapped into `(-pi, pi]`.
fn wrap(a: f64) -> f64 {
    let w = a.rem_euclid(TAU);
    if w > PI { w - TAU } else { w }
}

/// The point `p` turned by `turn` radians about the quadric's axis (Rodrigues' rotation through the frame's origin).
fn turned(q: &Quadric, p: Point3, turn: f64) -> Point3 {
    let f = &q.frame;
    let z = [f.z_axis.x.value(), f.z_axis.y.value(), f.z_axis.z.value()];
    let o = [f.origin.x.value(), f.origin.y.value(), f.origin.z.value()];
    let d = [p.x.value() - o[0], p.y.value() - o[1], p.z.value() - o[2]];
    let h = d[0] * z[0] + d[1] * z[1] + d[2] * z[2];
    let r = [d[0] - h * z[0], d[1] - h * z[1], d[2] - h * z[2]];
    let k = cross(z, r);
    let (c, sn) = (turn.cos(), turn.sin());
    Point3 {
        x: Length::new(o[0] + h * z[0] + r[0] * c + k[0] * sn),
        y: Length::new(o[1] + h * z[1] + r[1] * c + k[1] * sn),
        z: Length::new(o[2] + h * z[2] + r[2] * c + k[2] * sn),
    }
}

/// How a trim runs on a cylinder or sphere, from four samples along it.
fn classify(q: &Quadric, curve: &Curve3D, reversed: bool, tol: DistTol) -> Result<Run, Error> {
    // The import tolerance, not `COINCIDENT`: the Cooke's edges lie up to 0.7 um off their cylinders.
    let coincident = tol.length().value();
    let mut ps = Vec::new();
    for s in [0.0, 0.125, 0.5, 1.0] {
        ps.push(trim_point(curve, reversed, s)?);
    }
    let c: Vec<[f64; 2]> = ps.iter().map(|p| q.coords(*p)).collect();
    if dist(ps[0], ps[3]) <= coincident
        && c.iter()
            .all(|x| (x[1] - c[0][1]).abs() * q.v_scale() <= coincident)
    {
        let dir = if wrap(c[1][0] - c[0][0]) > 0.0 {
            1.0
        } else {
            -1.0
        };
        // A rim uniform in angle is `Horizontal`: an edge that is not (a fitted B-spline circle) is `Other`.
        let uniform = [0.125, 0.5]
            .iter()
            .zip(&ps[1..3])
            .zip(&c[1..3])
            .all(|((s, p), x)| {
                q.lateral(*p) * wrap(x[0] - c[0][0] - dir * s * TAU).abs() <= coincident
            });
        if uniform {
            return Ok(Run::Horizontal);
        }
    }
    let far = (0..ps.len())
        .max_by(|&i, &j| q.lateral(ps[i]).total_cmp(&q.lateral(ps[j])))
        .unwrap_or(0);
    if (0..ps.len()).all(|k| q.lateral(ps[k]) * wrap(c[k][0] - c[far][0]).abs() <= coincident) {
        return Ok(Run::Vertical);
    }
    Ok(Run::Other)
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

/// `quadric` (a cone at its apex) with its placement moved `low` mm along the axis, to an edge end a rounding
/// below the apex.
fn lowered_apex(quadric: &Quadric, low: f64) -> Quadric {
    let mut moved = Quadric::new(quadric.shape, frame_along_axis(&quadric.frame, low));
    moved.tube_cut = quadric.tube_cut;
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_brep::LoopKind;
    use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE, IMPORT_HEAL};
    use rumi_core::units::Vector3;
    use rumi_nurbs::circle_arc_3d;
    use rumi_validate::{BrepChecks, Check, Validate};

    #[test]
    fn a_cone_moved_to_its_apex_reads_from_the_new_origin() {
        // oracle: closed form. A cone of half angle 0.5 rad about a tilted axis (1, 2, 2) / 3, apex placement,
        // moved 1e-3 mm down the axis: the point h = 4 mm above the moved origin has height 4 and angle 0.
        let len = Length::new;
        let z = Vector3 {
            x: len(1.0 / 3.0),
            y: len(2.0 / 3.0),
            z: len(2.0 / 3.0),
        };
        let x = Vector3 {
            x: len(2.0 / 3.0),
            y: len(1.0 / 3.0),
            z: len(-2.0 / 3.0),
        };
        let frame = rumi_nurbs::Frame {
            origin: Point3 {
                x: len(1.0),
                y: len(2.0),
                z: len(3.0),
            },
            x_axis: x,
            z_axis: z,
        };
        let q = Quadric::new(Shape::Cone(len(0.0), Param::new(0.5)), frame);
        let low = -1e-3;
        let moved = lowered_apex(&q, low);
        let o = moved.frame.origin;
        let h = 4.0;
        let p = Point3 {
            x: len(o.x.value() + h * z.x.value()),
            y: len(o.y.value() + h * z.y.value()),
            z: len(o.z.value() + h * z.z.value()),
        };
        let v = moved.coords(p)[1];
        assert!(
            (v - h).abs() <= KNOT_ROUND_OFF.param().value(),
            "v = {v}, want {h}"
        );
    }

    #[test]
    fn raw_trim_copies_keep_edge_and_direction() {
        // oracle: by construction, a copied trim is the trim.
        let t = RawTrim {
            edge: 42,
            forward: false,
        };
        let u = t;
        assert_eq!((t.edge, t.forward), (42, false));
        assert_eq!((u.edge, u.forward), (42, false));
    }

    #[test]
    fn a_sphere_octant_maps_its_pole_as_a_singular_trim() {
        // oracle: fixture octant.step (Gmsh occ addSphere, fixtures/step/octant.py): one SPHERICAL_SURFACE face
        // of three edges (equator arc, two meridians) with a vertex at the pole; the pole is one Singular
        // trim (no edge) at v = pi/2, where the two meridians meet at different u.
        let m = read_fixture("octant");
        let b = &m.solids[0].brep;
        passes("octant", b);
        let singular = b
            .trims()
            .iter()
            .filter(|t| t.kind == rumi_brep::TrimKind::Singular)
            .count();
        assert_eq!(singular, 1);
    }

    #[test]
    fn a_loop_through_a_pole_widens_no_edge() {
        // oracle: spec E3-06 "The integer test": the remainder is the sum over the joints that are not a pole's, and
        // a pole's joint is closed by the `Singular` trim, so a closed loop through a pole widens nothing. Fixture:
        // octant.step, whose face has the equator arc (a quarter turn) and two meridians meeting at the pole a
        // quarter turn apart, every joint meeting. The loop with a real gap in a direction with no pole is
        // `a_mid_loop_discontinuity_widens_its_edge`.
        let m = read_fixture("octant");
        assert!(
            m.solids[0].widened.is_empty(),
            "widened {:?}",
            m.solids[0].widened
        );
    }

    #[test]
    fn a_meridian_that_overshoots_the_axis_widens_by_its_gap() {
        // oracle: spec E3-06 `Pole` rule, ADR-0045: octant.step with the centre of a meridian circle (#29 of
        // circle #27, #90 of circle #88) moved 2e-3 mm, so that meridian's end passes the axis by that gap,
        // more than the vertex's import tolerance (1e-3 mm): the edge widens by the gap, never by the pole's
        // angle (a quarter turn of the 5 mm sphere, 7.85 mm; both meridians' step, 15.7 mm).
        let path = format!(
            "{}/../../fixtures/step/octant.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        const GAP: f64 = 2e-3; // the move in the file, mm
        for (was, now) in [
            (
                "#29 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#29 = CARTESIAN_POINT('',(0.,-2.E-3,0.));",
            ),
            (
                "#90 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#90 = CARTESIAN_POINT('',(-2.E-3,0.,0.));",
            ),
        ] {
            let moved = text.replace(was, now);
            assert_ne!(moved, text);
            let m = read(moved.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
            let widest = m.solids[0]
                .widened
                .iter()
                .map(|w| w.to.length().value())
                .fold(0.0_f64, f64::max);
            assert!(
                widest <= GAP + COINCIDENT.length().value(),
                "{now}: widest {widest} mm of {:?}",
                m.solids[0].widened
            );
        }
    }

    #[test]
    fn a_pole_vertex_1e_5_mm_off_the_axis_reads_its_singular_trim() {
        // closed-form: octant.step with pole vertex #25 moved from (0, 0, 5) to (1e-5, 1e-5, 5), 1.4e-5 mm off
        // the axis: within the vertex's import tolerance (1e-3 mm) and beyond COINCIDENT (1e-6 mm), so the
        // sphere's `v` box still ends at pi/2, `Surface::poles` has that one row and the loop has one Singular trim.
        let path = format!(
            "{}/../../fixtures/step/octant.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let moved = text.replace(
            "(3.399077683617E-32,3.061616997868E-16,5.)",
            "(1.E-5,1.E-5,5.)",
        );
        assert_ne!(moved, text);
        let m = read(moved.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let b = &m.solids[0].brep;
        passes("octant moved", b);
        let rows: usize = b
            .faces()
            .iter()
            .map(|f| b.surface(f.surface).poles().len())
            .sum();
        assert_eq!(rows, 1);
        let singular = b
            .trims()
            .iter()
            .filter(|t| t.kind == rumi_brep::TrimKind::Singular)
            .count();
        assert_eq!(singular, 1);
    }

    #[test]
    fn a_collapsed_row_maps_its_pole_as_a_singular_trim() {
        // oracle: fixture pole_row.step (fixtures/step/pole_row.py, modelled on NIST CTC 2 ap242-e2 face #2891): a
        // pyramid whose four B-spline sides each collapse their u = 0 row onto the apex, so each side's loop meets
        // itself at the apex at two different v and a Singular trim joins them; 4 sides, 4 Singular trims, as the
        // octant's pole is one.
        let m = read_fixture("pole_row");
        let b = &m.solids[0].brep;
        passes("pole_row", b);
        let singular = b
            .trims()
            .iter()
            .filter(|t| t.kind == rumi_brep::TrimKind::Singular)
            .count();
        assert_eq!(singular, 4);
    }

    #[test]
    fn a_vertex_1e_5_mm_off_the_pole_row_gets_its_singular_trim() {
        // closed-form: a two-trim loop whose shared vertex is BAND_SPLIT (1e-5 mm) off the only collapsed row,
        // within the import tolerance (1e-3 mm) and beyond COINCIDENT (1e-6 mm), meets at that pole: the two
        // pcurve ends differ by 1 in `u`, so one Singular trim joins them (length 2 in, length 3 out).
        let pt = |x: f64| Point3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(0.0),
        };
        let off = BAND_SPLIT.length().value();
        let mut b = BrepBuilder::new(BrepChecks);
        let v = [b.add_vertex(pt(0.0)), b.add_vertex(pt(1.0))];
        let built = vec![
            Built {
                edge: None,
                vertices: [v[0], v[1]],
                points: [pt(0.0), pt(off)],
                reversed: false,
                pc: segment([0.0, 1.0], [1.0, 0.0]).unwrap(),
            },
            Built {
                edge: None,
                vertices: [v[1], v[0]],
                points: [pt(off), pt(2.0)],
                reversed: false,
                pc: segment([2.0, 0.0], [3.0, 1.0]).unwrap(),
            },
        ];
        let rows = PoleRows::Surface(vec![pcurve::Pole {
            axis: 1,
            value: 0.0,
            point: pt(0.0),
        }]);
        let out = insert_pole_trims(&rows, built, IMPORT_BOOLEAN.length().value()).unwrap();
        assert_eq!(out.len(), 3);
        assert!(out[1].edge.is_none() && out[1].vertices[0] == out[1].vertices[1]);
    }

    #[test]
    fn insert_pole_trims_leaves_a_loop_with_no_pole_unchanged() {
        // oracle: closed-form: a two-trim loop whose shared vertex is 1 mm off the only collapsed row, and one with
        // no collapsed row at all, meet at no pole, so no Singular trim joins them (length 2 in, length 2 out).
        let pt = |x: f64| Point3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(0.0),
        };
        let mut b = BrepBuilder::new(BrepChecks);
        let v = [b.add_vertex(pt(0.0)), b.add_vertex(pt(1.0))];
        let built = || {
            vec![
                Built {
                    edge: None,
                    vertices: [v[0], v[1]],
                    points: [pt(0.0), pt(1.0)],
                    reversed: false,
                    pc: segment([0.0, 0.0], [1.0, 0.0]).unwrap(),
                },
                Built {
                    edge: None,
                    vertices: [v[1], v[0]],
                    points: [pt(1.0), pt(0.0)],
                    reversed: false,
                    pc: segment([2.0, 0.0], [3.0, 0.0]).unwrap(),
                },
            ]
        };
        let off_row = PoleRows::Surface(vec![pcurve::Pole {
            axis: 1,
            value: 0.0,
            point: pt(2.0),
        }]);
        for rows in [PoleRows::Surface(vec![]), off_row] {
            let out = insert_pole_trims(&rows, built(), IMPORT_BOOLEAN.length().value()).unwrap();
            assert_eq!(out.len(), 2);
            assert!(
                out.iter()
                    .all(|t| t.edge.is_none() && t.vertices[0] != t.vertices[1])
            );
        }
    }

    #[test]
    fn a_circle_edge_on_a_plane_gets_an_exact_pcurve() {
        // closed-form: the octant of a sphere of radius 5 has three planar quarter-discs (25 pi / 4 each) and
        // the sphere patch (25 pi / 2): 25 pi * 1.25. A cubic fit of a quarter-disc's arc reads +2.01e-4 mm2.
        // Only the solid's area is public, so the sum stands for the three discs (the patch is exact, #1777).
        let m = read_fixture("octant");
        let mp = rumi_brep::mass::properties(
            &m.solids[0].brep,
            m.solids[0].brep.solid_ids().next().unwrap(),
        )
        .unwrap();
        let want = 25.0 * PI * 1.25;
        let rel = rumi_core::tolerance::MASS_OCCT_REL.ratio().value();
        assert!(
            (mp.area.value() - want).abs() <= rel * want,
            "area {} vs {want}",
            mp.area.value()
        );
    }

    #[test]
    fn a_loop_across_u0_with_bspline_edges_bounds_the_oracle_volume() {
        // oracle: reference OCCT through Gmsh's occ kernel (fixtures/step/seam_fillet.mass.json, ADR-0004):
        // volume 6.3976e-4 mm3, area 0.42282 mm2, centroid (4.6146, -1.7705, 3.8372) mm. Face #173's loop crosses
        // the cylinder's u = 0 with B-spline edges #156 and #145, which run past their vertices unless the
        // reader clips them (CR #1840). The tier is MASS_OCCT_BSPLINE_REL (ADR-0030: a fitted pcurve).
        let m = read_fixture("seam_fillet");
        let b = &m.solids[0].brep;
        passes("seam_fillet", b);
        let got = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap()).unwrap();
        let rel = rumi_core::tolerance::MASS_OCCT_BSPLINE_REL.ratio().value();
        let close = |a: f64, w: f64| (a - w).abs() <= rel * w.abs();
        assert!(
            close(got.volume.value(), 0.0006397597285972286),
            "volume {}",
            got.volume.value()
        );
        assert!(
            close(got.area.value(), 0.42281885273579917),
            "area {}",
            got.area.value()
        );
        let c = got.centroid;
        for (a, w) in [
            (c.x.value(), 4.614620564904592),
            (c.y.value(), -1.7705462649710402),
            (c.z.value(), 3.837249828752886),
        ] {
            assert!(close(a, w), "centroid {c:?}");
        }
    }

    #[test]
    fn cooke_free_curve_sets_are_in_the_model() {
        // fixture: the Cooke file has 40 GEOMETRIC_CURVE_SETs of 279 TRIMMED_CURVEs (spec E3-06, "Free curves").
        let m = read_fixture("Cooke Triplet Barrel Demo");
        assert_eq!(m.free_curves.len(), 40);
        assert_eq!(m.free_curves.iter().map(|c| c.curves).sum::<usize>(), 279);
        assert_eq!(m.free_curves[0].id, 3747);
    }

    fn read_fixture(stem: &str) -> StepModel {
        let path = format!(
            "{}/../../fixtures/step/{stem}.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(&path).unwrap();
        // The Cooke's export lies up to 1.253 um off its faces (#1152), so it alone reads at `IMPORT_COOKE`.
        let import = if stem.starts_with("Cooke") {
            IMPORT_COOKE
        } else {
            IMPORT_BOOLEAN
        };
        read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"))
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
    fn cooke_ap242_chain_yields_the_five_named_solids() {
        // oracle: fixture Cooke Triplet Barrel Demo.step: SDR #3792 -> SHAPE_REPRESENTATION #3837 ('Lens 1')
        // -> SRR #305 -> ABSR #44; five ABSRs #44-#48 hold one solid each (spec E3-06 coverage table).
        let path = format!(
            "{}/../../fixtures/step/Cooke Triplet Barrel Demo.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(path).unwrap();
        let m = read(&bytes, IMPORT_COOKE, BrepChecks).unwrap();
        assert_eq!(m.solids.len(), 5);
        assert!(m.solids.iter().any(|s| s.product == "Lens 1"));
        assert!(m.solids.iter().all(|s| s.occurrence.is_none()));
    }

    #[test]
    fn a_cooke_barrel_cylinder_face_is_lifted() {
        // oracle: fixture Cooke Triplet Barrel Demo.step: a cylinder face of two whole rims that are fitted
        // B-splines (not circles), lifted with no seam edge; its trims are the lifted kind like any
        // cylinder's (spec E3-06, "Pcurves"; CR #2349).
        let path = format!(
            "{}/../../fixtures/step/Cooke Triplet Barrel Demo.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(path).unwrap();
        let m = read(&bytes, IMPORT_COOKE, BrepChecks).unwrap();
        let mut seen = 0;
        for s in &m.solids {
            let b = &s.brep;
            for f in b
                .solid_ids()
                .flat_map(|x| b.solid(x).shells.clone())
                .flat_map(|sh| b.shell(sh).faces.clone())
            {
                let face = b.face(f);
                if !matches!(
                    b.surface(face.surface).analytic(),
                    Some(rumi_nurbs::Analytic::Cylinder { .. })
                ) {
                    continue;
                }
                for &l in &face.loops {
                    for &t in &b.loop_(l).trims {
                        let trim = b.trim(t);
                        if trim.kind != rumi_brep::TrimKind::Singular {
                            seen += 1;
                            assert!(
                                b.curve2d(trim.curve).lifted().is_some(),
                                "{}: a cylinder trim is a fitted curve, not the lifted kind",
                                s.product
                            );
                        }
                    }
                }
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn an_off_circle_cone_rim_is_lifted() {
        // oracle: fixture Cooke Triplet Barrel Demo.step, solid 4's cone band: two whole rims that are fitted
        // B-splines (not circles); read as the cylinder's are (spec E3-06, "Seam-free analytic faces" and
        // "Pcurves"), every trim is the lifted kind and none is a seam.
        let path = format!(
            "{}/../../fixtures/step/Cooke Triplet Barrel Demo.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let m = read(&std::fs::read(path).unwrap(), IMPORT_COOKE, BrepChecks).unwrap();
        let mut seen = 0;
        for s in &m.solids {
            let b = &s.brep;
            for f in b
                .solid_ids()
                .flat_map(|x| b.solid(x).shells.clone())
                .flat_map(|sh| b.shell(sh).faces.clone())
            {
                let face = b.face(f);
                if !matches!(
                    b.surface(face.surface).analytic(),
                    Some(rumi_nurbs::Analytic::Cone { .. })
                ) {
                    continue;
                }
                for &l in &face.loops {
                    for &t in &b.loop_(l).trims {
                        let trim = b.trim(t);
                        if trim.kind != rumi_brep::TrimKind::Singular {
                            seen += 1;
                            assert!(
                                b.curve2d(trim.curve).lifted().is_some(),
                                "{}: a cone trim is a fitted curve, not the lifted kind",
                                s.product
                            );
                            assert_ne!(
                                trim.kind,
                                rumi_brep::TrimKind::Seam,
                                "{}: a cone seam",
                                s.product
                            );
                        }
                    }
                }
            }
        }
        assert!(seen > 0);
    }

    /// The trims of every face of `m` on an analytic surface of the kind `is`: (lifted, singular).
    fn lifted_and_singular(m: &StepModel, is: fn(&rumi_nurbs::Analytic) -> bool) -> (usize, usize) {
        let (mut lifted, mut singular) = (0, 0);
        for s in &m.solids {
            let b = &s.brep;
            for f in b
                .solid_ids()
                .flat_map(|x| b.solid(x).shells.clone())
                .flat_map(|sh| b.shell(sh).faces.clone())
            {
                let face = b.face(f);
                if !b.surface(face.surface).analytic().is_some_and(is) {
                    continue;
                }
                for &l in &face.loops {
                    for &t in &b.loop_(l).trims {
                        let trim = b.trim(t);
                        if trim.kind == rumi_brep::TrimKind::Singular {
                            singular += 1;
                        } else if b.curve2d(trim.curve).lifted().is_some() {
                            lifted += 1;
                        }
                    }
                }
            }
        }
        (lifted, singular)
    }

    #[test]
    fn an_apex_cone_rim_is_lifted() {
        // oracle: spec E3-06 ("Pcurves": a cone's trim is the lifted kind); fixture apex.step (cone of height 10,
        // base radius 5, apex at the origin): the cone face is the rim's own lifted trim and the one `Singular` trim
        // of the pole loop, where the turn of the rim is taken back (ADR-0057 section C).
        let m = read_fixture("apex");
        let got = lifted_and_singular(&m, |a| matches!(a, rumi_nurbs::Analytic::Cone { .. }));
        assert_eq!(got.0, 1, "a cone trim is not lifted");
        assert_eq!(got.1, 1, "one Singular trim across the apex");
    }

    #[test]
    fn the_outer_loop_of_a_sphere_and_a_cap_turns_plus_one() {
        // oracle: CONVENTIONS.md (:15-18) and spec E1-06 ("Which loop is `Outer`"): the loop that turns +1 on a
        // face that is not reversed is `Outer`, as `pair_rims` has it; fixtures sphere.step (the whole sphere)
        // and apex.step (a cone cap), both faces of the surface's own sense.
        for stem in ["sphere", "apex"] {
            let m = read_fixture(stem);
            let b = &m.solids[0].brep;
            let mut seen = 0;
            for f in b
                .solid_ids()
                .flat_map(|x| b.solid(x).shells.clone())
                .flat_map(|sh| b.shell(sh).faces.clone())
            {
                let face = b.face(f);
                if face.loops.len() != 2 {
                    continue;
                }
                assert!(!face.reversed, "{stem}: a reversed face");
                for &l in &face.loops {
                    if b.loop_(l).kind == rumi_brep::LoopKind::Outer {
                        seen += 1;
                        let t = rumi_brep::query::turns(b, l).unwrap();
                        assert_eq!(t, [1, 0], "{stem}: the Outer loop's turns");
                    }
                }
            }
            assert_eq!(seen, 1, "{stem}: one two-loop face");
        }
    }

    #[test]
    fn the_outer_loop_of_a_reversed_sphere_and_cap_turns_minus_one() {
        // oracle: CONVENTIONS.md (:15-18) and spec E1-06 ("Which loop is `Outer`"): on a reversed face the loop
        // that turns -1 is `Outer`; fixtures sphere.step and apex.step with each ADVANCED_FACE's same_sense set
        // to `.F.` (no fixture has a reversed whole sphere or cap).
        for stem in ["sphere", "apex"] {
            let path = format!(
                "{}/../../fixtures/step/{stem}.step",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(path).unwrap();
            let step = text.lines().map(|l| {
                if l.contains("= ADVANCED_FACE(") {
                    l.replace(",.T.);", ",.F.);")
                } else {
                    l.to_string()
                }
            });
            let step = step.collect::<Vec<_>>().join("\n");
            let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
                .unwrap_or_else(|e| panic!("{stem}: {e}"));
            let b = &m.solids[0].brep;
            let mut seen = 0;
            for f in b
                .solid_ids()
                .flat_map(|x| b.solid(x).shells.clone())
                .flat_map(|sh| b.shell(sh).faces.clone())
            {
                let face = b.face(f);
                if face.loops.len() != 2 {
                    continue;
                }
                assert!(face.reversed, "{stem}: a face that is not reversed");
                for &l in &face.loops {
                    if b.loop_(l).kind == rumi_brep::LoopKind::Outer {
                        seen += 1;
                        let t = rumi_brep::query::turns(b, l).unwrap();
                        assert_eq!(t, [-1, 0], "{stem}: the Outer loop's turns");
                    }
                }
            }
            assert_eq!(seen, 1, "{stem}: one two-loop face");
        }
    }

    #[test]
    fn a_cap_has_a_rim_and_a_pole_loop() {
        // oracle: ADR-0057 section C and the plan's O1 (a full-turn analytic face reads with no seam); fixture
        // apex.step (cone of height 10, base radius 5, apex at the origin, its file holding a seam to the apex):
        // the cone face is two loops, the rim's one lifted trim turning once in `u`, and the apex's one `Singular`
        // trim turning back; no trim is a seam and the solid's one edge is the rim.
        let m = read_fixture("apex");
        let b = &m.solids[0].brep;
        assert_eq!(b.edges().len(), 1, "only the rim is an edge");
        let mut cones = 0;
        for f in b
            .solid_ids()
            .flat_map(|x| b.solid(x).shells.clone())
            .flat_map(|sh| b.shell(sh).faces.clone())
        {
            let face = b.face(f);
            if !matches!(
                b.surface(face.surface).analytic(),
                Some(rumi_nurbs::Analytic::Cone { .. })
            ) {
                continue;
            }
            cones += 1;
            assert_eq!(face.loops.len(), 2, "a rim and a pole loop");
            let mut turns = Vec::new();
            for &l in &face.loops {
                let trims = &b.loop_(l).trims;
                assert_eq!(trims.len(), 1);
                let t = b.trim(trims[0]);
                assert_ne!(t.kind, rumi_brep::TrimKind::Seam);
                turns.push((t.kind, rumi_brep::query::turns(b, l).unwrap()));
            }
            turns.sort_by_key(|(_, t)| t[0]);
            assert_eq!(turns[0].1[1], 0);
            assert_eq!(turns[0].1[0], -turns[1].1[0], "{turns:?}");
            assert_eq!(turns[0].1[0].abs(), 1, "{turns:?}");
            assert_eq!(
                turns
                    .iter()
                    .filter(|(k, _)| *k == rumi_brep::TrimKind::Singular)
                    .count(),
                1
            );
        }
        assert_eq!(cones, 1);
    }

    #[test]
    fn an_oblique_apex_rim_reads() {
        // oracle: closed form. A sphere of radius 10 about the origin cut by the plane through (3.6, 0, 4.8) with
        // normal (0.6, 0, 0.8), 6 mm from the centre: the cap on the normal's side has height h = 4, so volume
        // pi h^2 (3 R - h) / 3 and area 2 pi R h + pi (R^2 - 36). Its rim is a circle in a tilted plane, no circle
        // about the sphere's axis, and it turns once about it, so the north pole (0, 0, 10) is inside.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let m = apex_step(|t| {
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,0.463647609001)",
                "SPHERICAL_SURFACE('',#32,10.)",
            );
            let t = swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))");
            let t = swap(
                &t,
                "#23 = CARTESIAN_POINT('',(5.,-1.224646799147E-15,10.));",
                "#23 = CARTESIAN_POINT('',(10.,0.,0.));",
            );
            let t = swap(&t, "#25 = CIRCLE('',#26,5.);", "#25 = CIRCLE('',#26,8.);");
            let t = swap(
                &t,
                "#27 = CARTESIAN_POINT('',(0.,0.,10.));",
                "#27 = CARTESIAN_POINT('',(3.6,0.,4.8));",
            );
            let t = swap(
                &t,
                "#28 = DIRECTION('',(0.,0.,1.));",
                "#28 = DIRECTION('',(0.6,0.,0.8));",
            );
            let t = swap(
                &t,
                "#29 = DIRECTION('',(1.,0.,-0.));",
                "#29 = DIRECTION('',(0.8,0.,-0.6));",
            );
            let t = swap(
                &t,
                "#45 = CARTESIAN_POINT('',(0.,0.,10.));",
                "#45 = CARTESIAN_POINT('',(3.6,0.,4.8));",
            );
            let t = swap(
                &t,
                "#46 = DIRECTION('',(0.,0.,1.));",
                "#46 = DIRECTION('',(-0.6,0.,-0.8));",
            );
            let t = swap(
                &t,
                "#47 = DIRECTION('',(1.,0.,-0.));",
                "#47 = DIRECTION('',(0.8,0.,-0.6));",
            );
            let t = swap(
                &t,
                "#20 = ORIENTED_EDGE('',*,*,#21,.F.);",
                "#20 = ORIENTED_EDGE('',*,*,#21,.T.);",
            );
            swap(
                &t,
                "#81 = ORIENTED_EDGE('',*,*,#21,.T.);",
                "#81 = ORIENTED_EDGE('',*,*,#21,.F.);",
            )
        });
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("oblique cap", b);
        assert_eq!(b.faces().len(), 2);
        let got = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap()).unwrap();
        let rel = rumi_core::tolerance::MASS_OCCT_BSPLINE_REL.ratio().value();
        let volume = PI * 16.0 * 26.0 / 3.0;
        let area = 2.0 * PI * 10.0 * 4.0 + PI * 64.0;
        assert!(
            (got.volume.value() - volume).abs() <= rel * volume,
            "volume {} against {volume}",
            got.volume.value()
        );
        assert!(
            (got.area.value() - area).abs() <= rel * area,
            "area {} against {area}",
            got.area.value()
        );
    }

    #[test]
    fn a_torus_fillet_lifts_across_its_tube_cut() {
        // oracle: spec E3-06 ("Pcurves"); fixture boss.step's two fillet faces #168 and #485 (torus R 6, r 1), each
        // of two rims and no seam (the tube cut is opposite the middle of the band): every trim is the lifted kind
        // (2 trims a face, 4 in all).
        let m = read_fixture("boss");
        let got = lifted_and_singular(&m, |a| matches!(a, rumi_nurbs::Analytic::Torus { .. }));
        assert_eq!(got.0, 4, "a torus trim is not lifted");
    }

    #[test]
    fn cooke_ap242_chain_names_every_solid_from_its_sdr_product() {
        // oracle: fixture Cooke Triplet Barrel Demo.step: the SDR's param-0 product names the solid, so no solid
        // reached through SDR #3792 -> SRR #305 -> ABSR carries an empty product name; 'Lens 1' is one of them.
        let path = format!(
            "{}/../../fixtures/step/Cooke Triplet Barrel Demo.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(path).unwrap();
        let m = read(&bytes, IMPORT_COOKE, BrepChecks).unwrap();
        assert!(m.solids.iter().all(|s| !s.product.is_empty()));
        assert_eq!(m.solids.iter().filter(|s| s.product == "Lens 1").count(), 1);
    }

    #[test]
    fn vertex_loop_one_millimetre_from_the_pole_is_unsupported() {
        // oracle: closed-form, the sphere fixture's south pole is (0, 0, -10); a vertex at (1, 0, -10) lies 1 mm
        // from it, far beyond COINCIDENT, so the pole-distance check refuses it.
        let path = format!(
            "{}/../../fixtures/step/sphere.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let moved = text.replace(
            "(6.123233995737E-16,-1.499759782662E-31,-10.)",
            "(1.,0.,-10.)",
        );
        assert_ne!(moved, text, "the fixture's vertex line changed");
        let e = read(moved.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, .. } if entity == "VERTEX_LOOP"),
            "{e:?}"
        );
    }

    #[test]
    fn the_whole_sphere_has_no_seam_trim() {
        // oracle: ADR-0057 section C and the plan's O1 (a full-turn analytic face reads with no seam); fixture
        // sphere.step (R 10): the face is on `Surface::sphere` with two loops of one `Singular` pole trim each,
        // no trim of it is an edge's, and the solid's brep has no edge at all.
        let path = format!(
            "{}/../../fixtures/step/sphere.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let m = read(&std::fs::read(path).unwrap(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let mut faces = 0;
        for s in &m.solids {
            let b = &s.brep;
            assert_eq!(b.edges().len(), 0, "the whole sphere has an edge");
            for f in b
                .solid_ids()
                .flat_map(|x| b.solid(x).shells.clone())
                .flat_map(|sh| b.shell(sh).faces.clone())
            {
                let face = b.face(f);
                if !matches!(
                    b.surface(face.surface).analytic(),
                    Some(rumi_nurbs::Analytic::Sphere { .. })
                ) {
                    continue;
                }
                faces += 1;
                assert_eq!(face.loops.len(), 2, "a pole loop each");
                for &l in &face.loops {
                    let trims = &b.loop_(l).trims;
                    assert_eq!(trims.len(), 1);
                    let trim = b.trim(trims[0]);
                    assert_eq!(trim.kind, rumi_brep::TrimKind::Singular);
                    assert!(trim.edge.is_none());
                }
            }
        }
        assert_eq!(faces, 1);
    }

    #[test]
    fn a_whole_sphere_pole_vertex_1e_5_mm_off_the_axis_reads() {
        // oracle: spec E3-06, "Poles, seams, the whole sphere": the vertex is on a pole within its own tolerance.
        // sphere.step with vertex #21 moved 1e-5 mm off the south pole along x: within the import tolerance
        // (1e-3 mm), beyond COINCIDENT (1e-6 mm), so the face reads with its two Singular trims.
        let path = format!(
            "{}/../../fixtures/step/sphere.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let moved = text.replace(
            "(6.123233995737E-16,-1.499759782662E-31,-10.)",
            "(1.E-5,0.,-10.)",
        );
        assert_ne!(moved, text, "the fixture's vertex line changed");
        let m = read(moved.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let b = &m.solids[0].brep;
        passes("sphere moved", b);
        let singular = b
            .trims()
            .iter()
            .filter(|t| t.kind == rumi_brep::TrimKind::Singular)
            .count();
        assert_eq!(singular, 2);
    }

    #[test]
    fn vertex_loop_at_the_centre_is_unsupported() {
        // oracle: spec E3-06 coverage table, `VERTEX_LOOP` row: its vertex at a pole. The sphere fixture with
        // the vertex moved to the centre lies on the frame's axis but not on the sphere.
        let path = format!(
            "{}/../../fixtures/step/sphere.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let moved = text.replace(
            "(6.123233995737E-16,-1.499759782662E-31,-10.)",
            "(0.,0.,0.)",
        );
        assert_ne!(moved, text, "the fixture's vertex line changed");
        let e = read(moved.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, .. } if entity == "VERTEX_LOOP"),
            "{e:?}"
        );
    }

    /// A minimal STEP: two planar caps and a cylinder face bounded by two closed circles, no `SEAM_CURVE`:
    /// the form the Cooke fixture's cylinders take.
    fn seamless_cylinder_step() -> String {
        // oracle: spec E3-06 "never a partial model"; a minimal STEP (two planar caps, one cylinder
        // face bounded by two closed circles, no SEAM_CURVE) is the form the Cooke fixture's cylinders take.
        let step = r####"ISO-10303-21;
HEADER;
FILE_NAME('Open CASCADE Shape Model','2026-10-06T00:00:00',('Author'),(
    'Open CASCADE'),'Open CASCADE STEP processor 7.8','Open CASCADE 7.8'
  ,'Unknown');
FILE_DESCRIPTION(('Open CASCADE Model'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('cyl','cyl','',(#8));
#8 = PRODUCT_CONTEXT('',#2,'mechanical');
#9 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');
#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#15),#27);
#15 = MANIFOLD_SOLID_BREP('',#16);
#16 = CLOSED_SHELL('',(#100,#110,#120));
#40 = CARTESIAN_POINT('',(0.,0.,0.));
#41 = CARTESIAN_POINT('',(0.,0.,5.));
#42 = DIRECTION('',(0.,0.,1.));
#43 = DIRECTION('',(1.,0.,0.));
#44 = AXIS2_PLACEMENT_3D('',#40,#42,#43);
#45 = AXIS2_PLACEMENT_3D('',#41,#42,#43);
#50 = CARTESIAN_POINT('',(10.,0.,0.));
#51 = CARTESIAN_POINT('',(10.,0.,5.));
#52 = VERTEX_POINT('',#50);
#53 = VERTEX_POINT('',#51);
#60 = CIRCLE('',#44,10.);
#61 = CIRCLE('',#45,10.);
#62 = EDGE_CURVE('',#52,#52,#60,.T.);
#63 = EDGE_CURVE('',#53,#53,#61,.T.);
#70 = PLANE('',#44);
#71 = PLANE('',#45);
#72 = CYLINDRICAL_SURFACE('',#44,10.);
#100 = ADVANCED_FACE('',(#101),#70,.F.);
#101 = FACE_BOUND('',#102,.T.);
#102 = EDGE_LOOP('',(#103));
#103 = ORIENTED_EDGE('',*,*,#62,.F.);
#110 = ADVANCED_FACE('',(#111),#71,.T.);
#111 = FACE_BOUND('',#112,.T.);
#112 = EDGE_LOOP('',(#113));
#113 = ORIENTED_EDGE('',*,*,#63,.T.);
#120 = ADVANCED_FACE('',(#121,#124),#72,.T.);
#121 = FACE_BOUND('',#122,.T.);
#122 = EDGE_LOOP('',(#123));
#123 = ORIENTED_EDGE('',*,*,#62,.T.);
#124 = FACE_BOUND('',#125,.T.);
#125 = EDGE_LOOP('',(#126));
#126 = ORIENTED_EDGE('',*,*,#63,.F.);
#27 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) 
GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#31)) GLOBAL_UNIT_ASSIGNED_CONTEXT(
(#28,#29,#30)) REPRESENTATION_CONTEXT('Context #1',
  '3D Context with UNIT and UNCERTAINTY') );
#28 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );
#29 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );
#30 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );
#31 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#28,'distance_accuracy_value','confusion accuracy');
ENDSEC;
END-ISO-10303-21;
"####;
        step.to_string()
    }

    /// A 10 mm cube whose top face is a single-bound bicubic `B_SPLINE_SURFACE_WITH_KNOTS` (a flat
    /// net) with `B_SPLINE_CURVE_WITH_KNOTS` edges: the form of a Cooke cap (face #241).
    fn bspline_cap_step() -> String {
        // oracle: fixture Cooke Triplet Barrel Demo face #241, a single-bound bicubic cap; the net is the
        // plane z = 10 so the cube's faces, edges and vertices are known by construction (6, 12, 8).
        let step = r####"ISO-10303-21;
HEADER;
FILE_NAME('cap','2026-10-16T00:00:00',('Author'),('Org'),'rumi','rumi','Unknown');
FILE_DESCRIPTION(('cap'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('cap','cap','',(#8));
#8 = PRODUCT_CONTEXT('',#2,'mechanical');
#9 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');
#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#15),#900);
#15 = MANIFOLD_SOLID_BREP('',#16);
#16 = CLOSED_SHELL('',(#163,#172,#181,#190,#199,#208));
#21 = CARTESIAN_POINT('',(0.,0.,10.));
#31 = VERTEX_POINT('',#21);
#22 = CARTESIAN_POINT('',(10.,0.,10.));
#32 = VERTEX_POINT('',#22);
#23 = CARTESIAN_POINT('',(10.,10.,10.));
#33 = VERTEX_POINT('',#23);
#24 = CARTESIAN_POINT('',(0.,10.,10.));
#34 = VERTEX_POINT('',#24);
#25 = CARTESIAN_POINT('',(0.,0.,0.));
#35 = VERTEX_POINT('',#25);
#26 = CARTESIAN_POINT('',(10.,0.,0.));
#36 = VERTEX_POINT('',#26);
#27 = CARTESIAN_POINT('',(10.,10.,0.));
#37 = VERTEX_POINT('',#27);
#28 = CARTESIAN_POINT('',(0.,10.,0.));
#38 = VERTEX_POINT('',#28);
#40 = DIRECTION('',(1.,0.,0.));
#41 = DIRECTION('',(0.,1.,0.));
#42 = DIRECTION('',(0.,0.,1.));
#43 = DIRECTION('',(-1.,0.,0.));
#44 = DIRECTION('',(0.,-1.,0.));
#45 = DIRECTION('',(0.,0.,-1.));
#50 = VECTOR('',#40,1.);
#102 = CARTESIAN_POINT('',(0,0,10));
#103 = CARTESIAN_POINT('',(3.33333333333,0,10));
#104 = CARTESIAN_POINT('',(6.66666666667,0,10));
#105 = CARTESIAN_POINT('',(10,0,10));
#100 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#102,#103,#104,#105),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#101 = EDGE_CURVE('',#31,#32,#100,.T.);
#108 = CARTESIAN_POINT('',(10,0,10));
#109 = CARTESIAN_POINT('',(10,3.33333333333,10));
#110 = CARTESIAN_POINT('',(10,6.66666666667,10));
#111 = CARTESIAN_POINT('',(10,10,10));
#106 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#108,#109,#110,#111),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#107 = EDGE_CURVE('',#32,#33,#106,.T.);
#114 = CARTESIAN_POINT('',(10,10,10));
#115 = CARTESIAN_POINT('',(6.66666666667,10,10));
#116 = CARTESIAN_POINT('',(3.33333333333,10,10));
#117 = CARTESIAN_POINT('',(0,10,10));
#112 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#114,#115,#116,#117),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#113 = EDGE_CURVE('',#33,#34,#112,.T.);
#120 = CARTESIAN_POINT('',(0,10,10));
#121 = CARTESIAN_POINT('',(0,6.66666666667,10));
#122 = CARTESIAN_POINT('',(0,3.33333333333,10));
#123 = CARTESIAN_POINT('',(0,0,10));
#118 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#120,#121,#122,#123),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#119 = EDGE_CURVE('',#34,#31,#118,.T.);
#124 = LINE('',#21,#50);
#125 = EDGE_CURVE('',#31,#35,#124,.T.);
#126 = LINE('',#22,#50);
#127 = EDGE_CURVE('',#32,#36,#126,.T.);
#128 = LINE('',#23,#50);
#129 = EDGE_CURVE('',#33,#37,#128,.T.);
#130 = LINE('',#24,#50);
#131 = EDGE_CURVE('',#34,#38,#130,.T.);
#132 = LINE('',#25,#50);
#133 = EDGE_CURVE('',#35,#36,#132,.T.);
#134 = LINE('',#26,#50);
#135 = EDGE_CURVE('',#36,#37,#134,.T.);
#136 = LINE('',#27,#50);
#137 = EDGE_CURVE('',#37,#38,#136,.T.);
#138 = LINE('',#28,#50);
#139 = EDGE_CURVE('',#38,#35,#138,.T.);
#140 = ORIENTED_EDGE('',*,*,#101,.T.);
#141 = ORIENTED_EDGE('',*,*,#107,.T.);
#142 = ORIENTED_EDGE('',*,*,#113,.T.);
#143 = ORIENTED_EDGE('',*,*,#119,.T.);
#144 = EDGE_LOOP('',(#140,#141,#142,#143));
#145 = FACE_OUTER_BOUND('',#144,.T.);
#146 = CARTESIAN_POINT('',(0,0,10.));
#147 = CARTESIAN_POINT('',(0,3.33333333333,10.));
#148 = CARTESIAN_POINT('',(0,6.66666666667,10.));
#149 = CARTESIAN_POINT('',(0,10,10.));
#150 = CARTESIAN_POINT('',(3.33333333333,0,10.));
#151 = CARTESIAN_POINT('',(3.33333333333,3.33333333333,10.));
#152 = CARTESIAN_POINT('',(3.33333333333,6.66666666667,10.));
#153 = CARTESIAN_POINT('',(3.33333333333,10,10.));
#154 = CARTESIAN_POINT('',(6.66666666667,0,10.));
#155 = CARTESIAN_POINT('',(6.66666666667,3.33333333333,10.));
#156 = CARTESIAN_POINT('',(6.66666666667,6.66666666667,10.));
#157 = CARTESIAN_POINT('',(6.66666666667,10,10.));
#158 = CARTESIAN_POINT('',(10,0,10.));
#159 = CARTESIAN_POINT('',(10,3.33333333333,10.));
#160 = CARTESIAN_POINT('',(10,6.66666666667,10.));
#161 = CARTESIAN_POINT('',(10,10,10.));
#162 = B_SPLINE_SURFACE_WITH_KNOTS('',3,3,((#146,#147,#148,#149),(#150,#151,#152,#153),(#154,#155,#156,#157),(#158,#159,#160,#161)),.UNSPECIFIED.,.F.,.F.,.F.,(4,4),(4,4),(0.,1.),(0.,1.),.UNSPECIFIED.);
#163 = ADVANCED_FACE('',(#145),#162,.T.);
#164 = ORIENTED_EDGE('',*,*,#139,.F.);
#165 = ORIENTED_EDGE('',*,*,#137,.F.);
#166 = ORIENTED_EDGE('',*,*,#135,.F.);
#167 = ORIENTED_EDGE('',*,*,#133,.F.);
#168 = EDGE_LOOP('',(#164,#165,#166,#167));
#169 = FACE_OUTER_BOUND('',#168,.T.);
#170 = AXIS2_PLACEMENT_3D('',#25,#45,#40);
#171 = PLANE('',#170);
#172 = ADVANCED_FACE('',(#169),#171,.T.);
#173 = ORIENTED_EDGE('',*,*,#133,.T.);
#174 = ORIENTED_EDGE('',*,*,#127,.F.);
#175 = ORIENTED_EDGE('',*,*,#101,.F.);
#176 = ORIENTED_EDGE('',*,*,#125,.T.);
#177 = EDGE_LOOP('',(#173,#174,#175,#176));
#178 = FACE_OUTER_BOUND('',#177,.T.);
#179 = AXIS2_PLACEMENT_3D('',#25,#44,#40);
#180 = PLANE('',#179);
#181 = ADVANCED_FACE('',(#178),#180,.T.);
#182 = ORIENTED_EDGE('',*,*,#135,.T.);
#183 = ORIENTED_EDGE('',*,*,#129,.F.);
#184 = ORIENTED_EDGE('',*,*,#107,.F.);
#185 = ORIENTED_EDGE('',*,*,#127,.T.);
#186 = EDGE_LOOP('',(#182,#183,#184,#185));
#187 = FACE_OUTER_BOUND('',#186,.T.);
#188 = AXIS2_PLACEMENT_3D('',#26,#40,#41);
#189 = PLANE('',#188);
#190 = ADVANCED_FACE('',(#187),#189,.T.);
#191 = ORIENTED_EDGE('',*,*,#137,.T.);
#192 = ORIENTED_EDGE('',*,*,#131,.F.);
#193 = ORIENTED_EDGE('',*,*,#113,.F.);
#194 = ORIENTED_EDGE('',*,*,#129,.T.);
#195 = EDGE_LOOP('',(#191,#192,#193,#194));
#196 = FACE_OUTER_BOUND('',#195,.T.);
#197 = AXIS2_PLACEMENT_3D('',#27,#41,#40);
#198 = PLANE('',#197);
#199 = ADVANCED_FACE('',(#196),#198,.T.);
#200 = ORIENTED_EDGE('',*,*,#139,.T.);
#201 = ORIENTED_EDGE('',*,*,#125,.F.);
#202 = ORIENTED_EDGE('',*,*,#119,.F.);
#203 = ORIENTED_EDGE('',*,*,#131,.T.);
#204 = EDGE_LOOP('',(#200,#201,#202,#203));
#205 = FACE_OUTER_BOUND('',#204,.T.);
#206 = AXIS2_PLACEMENT_3D('',#28,#43,#41);
#207 = PLANE('',#206);
#208 = ADVANCED_FACE('',(#205),#207,.T.);
#900 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) 
GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#904)) GLOBAL_UNIT_ASSIGNED_CONTEXT(
(#901,#902,#903)) REPRESENTATION_CONTEXT('Context #1',
  '3D Context with UNIT and UNCERTAINTY') );
#901 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );
#902 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );
#903 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );
#904 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#901,'distance_accuracy_value','confusion accuracy');
ENDSEC;
END-ISO-10303-21;
"####;
        step.to_string()
    }

    #[test]
    fn bspline_cap_reads() {
        let m = read(bspline_cap_step().as_bytes(), IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("bspline_cap", b);
        assert_eq!((b.faces().len(), b.edges().len()), (6, 12));
    }

    #[test]
    fn bspline_cap_with_a_vertex_moved_is_reported_by_read_and_healed_by_read_healed() {
        // oracle: closed-form. Vertex #31 (0,0,10) moves 1e-2 mm along the vertical edge #125's line, so the
        // cap's B-spline edges still end at (0,0,10): a 1e-2 mm vertex gap, ten times the import tolerance.
        use rumi_core::tolerance::{BREP_DEFAULT, IMPORT_HEAL};
        let moved = bspline_cap_step().replacen(
            "#21 = CARTESIAN_POINT('',(0.,0.,10.));",
            "#21 = CARTESIAN_POINT('',(0.,0.,10.01));",
            1,
        );
        // `read` reads it and reports the gap (ADR-0045).
        let w = widest_widened(read(moved.as_bytes(), IMPORT_BOOLEAN, BrepChecks))
            .expect("the gap is reported");
        assert!(w >= 0.01 - BREP_DEFAULT.length().value(), "widened to {w}");
        let h = read_healed(moved.as_bytes(), IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks)
            .unwrap_or_else(|e| panic!("{e}"));
        let b = &h.model.solids[0].brep;
        passes("bspline_cap_healed", b);
        assert_eq!(h.reports.len(), 1);
        let [m] = h.reports[0].moved.as_slice() else {
            panic!("wanted one Moved, got {:?}", h.reports[0].moved);
        };
        assert!((m.distance.value() - 0.01).abs() <= BREP_DEFAULT.length().value());
        assert!((m.before.z.value() - 10.01).abs() <= BREP_DEFAULT.length().value());
        assert!((m.after.z.value() - 10.0).abs() <= BREP_DEFAULT.length().value());
        assert_eq!(b.vertices().len(), 8);
        let v = b
            .vertices()
            .iter()
            .find(|v| v.point == m.after)
            .expect("moved vertex");
        assert_eq!(v.tolerance, IMPORT_BOOLEAN, "moved, not widened");
    }

    /// The cap fixture with vertex #21 raised to `z`, its length unit replaced by `unit` (a `#901` line) and its
    /// uncertainty by `uncertainty` (`None` drops the declaration), `extra` appended before `ENDSEC`.
    fn cap_declaring(unit: &str, uncertainty: Option<&str>, z: &str, extra: &str) -> String {
        let mut s = bspline_cap_step().replacen(
            "#21 = CARTESIAN_POINT('',(0.,0.,10.));",
            &format!("#21 = CARTESIAN_POINT('',(0.,0.,{z}));"),
            1,
        );
        s = s.replacen(
            "#901 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );",
            unit,
            1,
        );
        s = match uncertainty {
            Some(u) => s.replacen("LENGTH_MEASURE(1.E-07)", &format!("LENGTH_MEASURE({u})"), 1),
            None => s.replacen("GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#904)) ", "", 1),
        };
        s.replacen("ENDSEC;\nEND-ISO", &format!("{extra}ENDSEC;\nEND-ISO"), 1)
    }

    const MM: &str = "#901 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );";
    const INCH: &str = "#901 = ( CONVERSION_BASED_UNIT('INCH',#9001) LENGTH_UNIT() NAMED_UNIT(#9002) );\n\
        #9001 = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#9003);\n\
        #9002 = DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);\n\
        #9003 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );";

    /// The largest tolerance `read` widened (`None` when nothing widened); `read` never refuses on a gap (ADR-0045).
    fn widest_widened(r: Result<StepModel, Error>) -> Option<f64> {
        let m = r.unwrap_or_else(|e| panic!("{e}"));
        m.solids[0].widened.first().map(|w| w.to.length().value())
    }

    #[test]
    fn read_reports_widened_edges_largest_first_with_the_declared_value() {
        // oracle: closed-form. An inch context declaring 0.002 in is 0.0508 mm; vertex #21 rising 0.0001 in
        // leaves a 0.00254 mm gap, over IMPORT_BOOLEAN, so `build()` widens, and `widened` is in descending `to`.
        let f = cap_declaring(INCH, Some("0.002"), "10.0001", "");
        let m = read(f.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect("reads");
        let s = &m.solids[0];
        let d = s.declared.expect("declares").length().value();
        assert!(
            (d - 0.0508).abs() <= rumi_core::tolerance::BREP_DEFAULT.length().value(),
            "declared {d}"
        );
        assert!(!s.widened.is_empty(), "the gap widens something");
        assert!(
            s.widened.windows(2).all(|w| w[0].to >= w[1].to),
            "{:?}",
            s.widened
        );
        let none = cap_declaring(MM, None, "10", "");
        let m = read(none.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect("reads");
        assert_eq!(m.solids[0].declared, None);
    }

    #[test]
    fn solid_lists_widenings_largest_first() {
        // oracle: property. `solid()` takes `BrepBuilder::widened` as it is, so a fixture with several
        // widened entries lists them in non-increasing `to` order.
        let f = cap_declaring(INCH, Some("0.002"), "10.0001", "");
        let m = read(f.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect("reads");
        let w = &m.solids[0].widened;
        assert!(w.len() >= 2, "needs two entries to order: {w:?}");
        assert!(w.windows(2).all(|p| p[0].to >= p[1].to), "{w:?}");
    }

    #[test]
    fn read_healed_has_no_edge_ceiling() {
        // oracle: closed-form. Vertex #21 rises 0.003 in = 0.0762 mm over a context declaring 0.002 in
        // (0.0508 mm): neither route has an edge ceiling (ADR-0041, ADR-0045); both report the widening.
        let f = cap_declaring(INCH, Some("0.002"), "10.003", "");
        let c = widest_widened(read(f.as_bytes(), IMPORT_BOOLEAN, BrepChecks));
        assert!(c.is_some(), "read reports the widening");
        let h = read_healed(
            f.as_bytes(),
            IMPORT_BOOLEAN,
            rumi_core::tolerance::IMPORT_HEAL,
            BrepChecks,
        )
        .expect("read_healed reads");
        let s = &h.model.solids[0];
        let declared = s.declared.expect("declares");
        assert!(!s.widened.is_empty(), "the gap is reported");
        assert!(
            s.widened[0].to > declared,
            "{:?} past {declared:?}",
            s.widened
        );
    }

    #[test]
    fn read_healed_reports_the_solids_widened_list_largest_first() {
        // oracle: closed-form. Vertex #21 rises 0.003 in = 0.0762 mm, so something widens; the report and the
        // solid carry the one list, in descending `to`.
        let f = cap_declaring(INCH, Some("0.002"), "10.003", "");
        let h = read_healed(
            f.as_bytes(),
            IMPORT_BOOLEAN,
            rumi_core::tolerance::IMPORT_HEAL,
            BrepChecks,
        )
        .expect("read_healed reads");
        let w = &h.reports[0].widened;
        assert!(!w.is_empty(), "the gap widens something");
        assert!(w.windows(2).all(|p| p[0].to >= p[1].to), "{w:?}");
        // Pins the contract that the solid carries the report's list; since #1884 both are one clone.
        assert_eq!(w, &h.model.solids[0].widened);
    }

    #[test]
    fn the_declared_uncertainty_is_kept_and_nothing_refuses() {
        // oracle: closed-form. Vertex #21 rises by `z` - 10 file units. An inch context declares 0.002 in =
        // 0.002 * 25.4 = 0.0508 mm (a value left unconverted would be 0.002 mm). `read` refuses on no gap size
        // (ADR-0045): a 0.0001 in (0.00254 mm) gap and a 0.003 in (0.0762 mm) one both read, the second widened
        // to its gap, and the declared value is kept for the caller. The threshold above which an entity is
        // listed is the caller's tolerance.
        let ok = cap_declaring(INCH, Some("0.002"), "10.0001", "");
        let m = read(ok.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect("reads");
        let d = m.solids[0].declared.expect("declares").length().value();
        assert!((d - 0.0508).abs() <= rumi_core::tolerance::BREP_DEFAULT.length().value());
        let h = read_healed(
            ok.as_bytes(),
            IMPORT_BOOLEAN,
            rumi_core::tolerance::IMPORT_HEAL,
            BrepChecks,
        );
        assert!(h.is_ok(), "read_healed reads it too");
        let bad = cap_declaring(INCH, Some("0.002"), "10.003", "");
        let w = widest_widened(read(bad.as_bytes(), IMPORT_BOOLEAN, BrepChecks))
            .expect("the 0.0762 mm gap is listed");
        assert!(
            w >= 0.0762 - rumi_core::tolerance::BREP_DEFAULT.length().value(),
            "widened to {w}"
        );

        // A gap under the caller's tolerance is not listed; one over it is, declared or not.
        let tiny = cap_declaring(MM, Some("1.E-07"), "10.01", "");
        let w = widest_widened(read(tiny.as_bytes(), IMPORT_BOOLEAN, BrepChecks));
        assert!(w.expect("listed") >= 0.01 - IMPORT_BOOLEAN.length().value());
        let none = cap_declaring(MM, None, "10.01", "");
        let w = widest_widened(read(none.as_bytes(), IMPORT_BOOLEAN, BrepChecks));
        assert!(w.is_some(), "listed with no uncertainty declared");
    }

    #[test]
    fn the_solids_context_uncertainty_wins_over_another_contexts() {
        // oracle: closed-form. Context #910 is not the solid's; its uncertainty (1 mm / 1e-7 mm) must not count.
        // `StepSolid::declared` is the flag threshold's source (ADR-0045), so it is what must pick the solid's own.
        let other = |u: &str| {
            format!(
                "#910 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#911)) \
                 GLOBAL_UNIT_ASSIGNED_CONTEXT((#901,#902,#903)) REPRESENTATION_CONTEXT('Other','') );\n\
                 #911 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({u}),#901,'distance_accuracy_value','');\n"
            )
        };
        let declared = |f: &str| {
            read(f.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
                .expect("reads")
                .solids[0]
                .declared
                .map(|d| d.length().value())
        };
        let wide_other = cap_declaring(MM, Some("1.E-07"), "10.0025", &other("1.0"));
        assert_eq!(
            declared(&wide_other),
            Some(1e-7),
            "the other context's 1 mm ignored"
        );
        let wide_own = cap_declaring(MM, Some("0.02"), "10.0025", &other("1.E-07"));
        assert_eq!(declared(&wide_own), Some(0.02), "the solid's 0.02 mm wins");
    }

    #[test]
    fn read_skips_the_widening_report_but_builds_what_read_healed_reports() {
        // oracle: closed-form. Vertex #21 (0,0,10) moves 5e-4 mm, under IMPORT_BOOLEAN (1e-3 mm): the gap is
        // covered by the import tolerance every entity is read at, so nothing widens and nothing moves.
        // `read` (which skips the report) and `read_healed` (which keeps it) must build the same tolerances.
        use rumi_core::tolerance::IMPORT_HEAL;
        let off = bspline_cap_step().replacen(
            "#21 = CARTESIAN_POINT('',(0.,0.,10.));",
            "#21 = CARTESIAN_POINT('',(0.,0.,10.0005));",
            1,
        );
        let plain =
            read(off.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
        let h = read_healed(off.as_bytes(), IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks)
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(h.reports[0].moved.is_empty() && h.reports[0].widened.is_empty());
        let tols = |b: &rumi_brep::Brep| {
            let mut t: Vec<_> = b.vertices().iter().map(|v| v.tolerance).collect();
            t.extend(b.edges().iter().map(|e| e.tolerance));
            t
        };
        assert_eq!(tols(&plain.solids[0].brep), tols(&h.model.solids[0].brep));
    }

    /// The control points of a closed cubic B-spline rim of radius `r` at height `z`: two Bezier halves
    /// of a circle, `P0 == P6`, as points `#base+1..#base+7` and the curve `#base`.
    fn rim(base: u32, r: f64, z: f64) -> String {
        let k = 4.0 * r / 3.0;
        let pts = [
            (r, 0.0),
            (r, k),
            (-r, k),
            (-r, 0.0),
            (-r, -k),
            (r, -k),
            (r, 0.0),
        ];
        let mut s = String::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            s += &format!(
                "#{} = CARTESIAN_POINT('',({x:?},{y:?},{z:?}));\n",
                base + 1 + i as u32
            );
        }
        let refs: Vec<String> = (1..=7).map(|i| format!("#{}", base + i)).collect();
        s += &format!(
            "#{base} = B_SPLINE_CURVE_WITH_KNOTS('',3,({}),.UNSPECIFIED.,.T.,.F.,(4,3,4),(0.,0.5,1.),.UNSPECIFIED.);\n",
            refs.join(",")
        );
        s
    }

    /// A ruled `B_SPLINE_SURFACE_WITH_KNOTS` (3 x 1) closed in u between the rims `#a` (v = 0) and `#b` (v = 1).
    fn ruled(id: u32, a: u32, b: u32) -> String {
        let rows: Vec<String> = (1..=7)
            .map(|i| format!("(#{},#{})", a + i, b + i))
            .collect();
        format!(
            "#{id} = B_SPLINE_SURFACE_WITH_KNOTS('',3,1,({}),.RULED_SURF.,.T.,.F.,.F.,(4,3,4),(2,2),(0.,0.5,1.),(0.,1.),.UNSPECIFIED.);\n",
            rows.join(",")
        )
    }

    /// A solid disc of radius 10 and height 5 whose top is a flat ring (r 5 to 10) round a disc, and whose
    /// wall and ring are `B_SPLINE_SURFACE_WITH_KNOTS` faces closed in u with two closed rims and no seam edge:
    /// the form of the Cooke's face #239.
    fn closed_bspline_annulus_step() -> String {
        // oracle: fixture Cooke face #239 on surface #231 (a ruled annulus over knot range 0..1, each rim one
        // closed edge); the counts are by construction: V 3 (one per rim), E 5 (three rims and one synthesised
        // seam for each of the two faces), F 4, so V - E + F = 2.
        let base = seamless_cylinder_step();
        let head = base.split("#40 = ").next().unwrap();
        let tail = &base[base.find("#27 = ").unwrap()..];
        let mut s = head.replace("(#100,#110,#120)", "(#100,#110,#120,#130)");
        s += "#40 = CARTESIAN_POINT('',(0.,0.,0.));\n#41 = CARTESIAN_POINT('',(0.,0.,5.));\n\
              #42 = DIRECTION('',(0.,0.,1.));\n#43 = DIRECTION('',(1.,0.,0.));\n\
              #44 = AXIS2_PLACEMENT_3D('',#40,#42,#43);\n#45 = AXIS2_PLACEMENT_3D('',#41,#42,#43);\n\
              #50 = CARTESIAN_POINT('',(10.,0.,0.));\n#51 = CARTESIAN_POINT('',(10.,0.,5.));\n\
              #55 = CARTESIAN_POINT('',(5.,0.,5.));\n\
              #52 = VERTEX_POINT('',#50);\n#53 = VERTEX_POINT('',#51);\n#54 = VERTEX_POINT('',#55);\n\
              #62 = EDGE_CURVE('',#52,#52,#200,.T.);\n#63 = EDGE_CURVE('',#53,#53,#210,.T.);\n\
              #64 = EDGE_CURVE('',#54,#54,#220,.T.);\n\
              #70 = PLANE('',#44);\n#71 = PLANE('',#45);\n";
        s += &rim(200, 10.0, 0.0);
        s += &rim(210, 10.0, 5.0);
        s += &rim(220, 5.0, 5.0);
        s += &ruled(230, 200, 210);
        s += &ruled(231, 220, 210);
        s += "#100 = ADVANCED_FACE('',(#101),#70,.F.);\n#101 = FACE_BOUND('',#102,.T.);\n\
              #102 = EDGE_LOOP('',(#103));\n#103 = ORIENTED_EDGE('',*,*,#62,.F.);\n\
              #110 = ADVANCED_FACE('',(#111),#71,.T.);\n#111 = FACE_BOUND('',#112,.T.);\n\
              #112 = EDGE_LOOP('',(#113));\n#113 = ORIENTED_EDGE('',*,*,#64,.T.);\n\
              #120 = ADVANCED_FACE('',(#121,#124),#230,.T.);\n#121 = FACE_BOUND('',#122,.T.);\n\
              #122 = EDGE_LOOP('',(#123));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n\
              #124 = FACE_BOUND('',#125,.T.);\n#125 = EDGE_LOOP('',(#126));\n\
              #126 = ORIENTED_EDGE('',*,*,#63,.F.);\n\
              #130 = ADVANCED_FACE('',(#131,#134),#231,.F.);\n#131 = FACE_BOUND('',#132,.T.);\n\
              #132 = EDGE_LOOP('',(#133));\n#133 = ORIENTED_EDGE('',*,*,#63,.T.);\n\
              #134 = FACE_BOUND('',#135,.T.);\n#135 = EDGE_LOOP('',(#136));\n\
              #136 = ORIENTED_EDGE('',*,*,#64,.F.);\n";
        s += tail;
        s
    }

    thread_local! {
        /// The uv hints `closed_seam_trims` passed to `fit_from`, in call order.
        pub(super) static SEAM_HINTS: std::cell::RefCell<Vec<Option<[f64; 2]>>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// A closed rational quadratic B-spline circle of radius `r` at height `z`, from angle 0, as points
    /// `#base+1..#base+9` and the curve `#base`. Its knots (0, .2, .5, .8, 1) are not uniform in angle, so the
    /// reader classifies it as no horizontal run and fits it.
    fn exact_rim(base: u32, r: f64, z: f64) -> String {
        exact_rim_from(base, r, z, 0)
    }

    /// `exact_rim` starting `half_turns` half turns on: the same circle from angle `pi * half_turns`.
    fn exact_rim_from(base: u32, r: f64, z: f64, half_turns: usize) -> String {
        let mut pts = [
            (r, 0.0),
            (r, r),
            (0.0, r),
            (-r, r),
            (-r, 0.0),
            (-r, -r),
            (0.0, -r),
            (r, -r),
            (r, 0.0),
        ];
        pts[..8].rotate_left(4 * (half_turns % 2));
        pts[8] = pts[0];
        let mut s = String::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            s += &format!(
                "#{} = CARTESIAN_POINT('',({x:?},{y:?},{z:?}));\n",
                base + 1 + i as u32
            );
        }
        let refs: Vec<String> = (1..=9).map(|i| format!("#{}", base + i)).collect();
        let w = std::f64::consts::FRAC_1_SQRT_2;
        s += &format!(
            "#{base} = ( BOUNDED_CURVE() B_SPLINE_CURVE(2,({}),.UNSPECIFIED.,.T.,.F.) \
             B_SPLINE_CURVE_WITH_KNOTS((3,2,2,2,3),(0.,0.2,0.5,0.8,1.),.UNSPECIFIED.) CURVE() \
             GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_CURVE((1.,{w:?},1.,{w:?},1.,{w:?},1.,{w:?},1.)) \
             REPRESENTATION_ITEM('') );\n",
            refs.join(",")
        );
        s
    }

    #[test]
    fn periodic_seam_loop_closes() {
        // oracle: fixture NIST FTC 9 rd (`nist_ftc_09_asme1_rd.stp`): a cylinder face whose loop has a trim
        // that is not a uniform circle, so every pcurve is fitted, ending on the seam at u = 2 pi with the
        // next trim starting at u = 0. Here a cylinder wall of radius 10 and height 5: the rims are closed
        // B-spline circles from angle 0 and one `LINE` seam joins them, so the loop is rim, seam, rim, seam.
        // The reader must unwrap u across the seam, so the brep passes the debug checker (loop closure).
        let base = seamless_cylinder_step();
        let step = base
            .replace("#60 = CIRCLE('',#44,10.);", &exact_rim(200, 10.0, 0.0))
            .replace("#61 = CIRCLE('',#45,10.);", &exact_rim(210, 10.0, 5.0))
            .replace("#62 = EDGE_CURVE('',#52,#52,#60,.T.);", "#62 = EDGE_CURVE('',#52,#52,#200,.T.);")
            .replace("#63 = EDGE_CURVE('',#53,#53,#61,.T.);", "#63 = EDGE_CURVE('',#53,#53,#210,.T.);\n\
                #64 = EDGE_CURVE('',#52,#53,#65,.T.);\n#65 = LINE('',#50,#66);\n\
                #66 = VECTOR('',#42,5.);")
            .replace("(#121,#124),#72", "(#121),#72")
            .replace(
                "#122 = EDGE_LOOP('',(#123));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n#124 = FACE_BOUND('',#125,.T.);\n#125 = EDGE_LOOP('',(#126));\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                "#122 = EDGE_LOOP('',(#123,#127,#126,#128));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n\
                 #127 = ORIENTED_EDGE('',*,*,#64,.T.);\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);\n\
                 #128 = ORIENTED_EDGE('',*,*,#64,.F.);",
            );
        let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
        passes("periodic seam loop", &m.solids[0].brep);
    }

    #[test]
    fn periodic_seam_first_loop_closes() {
        // oracle: CR #1517 review evidence: `periodic_seam_loop_closes`'s face with its loop rotated to start on
        // the seam; the same geometry must read. Fixture, as there: a cylinder face whose loop has a trim
        // that is not a uniform circle, so every pcurve is fitted, ending on the seam at u = 2 pi with the
        // next trim starting at u = 0. Here a cylinder wall of radius 10 and height 5: the rims are closed
        // B-spline circles from angle 0 and one `LINE` seam joins them, so the loop is rim, seam, rim, seam.
        // The reader must unwrap u across the seam, so the brep passes the debug checker (loop closure).
        let base = seamless_cylinder_step();
        let step = base
            .replace("#60 = CIRCLE('',#44,10.);", &exact_rim(200, 10.0, 0.0))
            .replace("#61 = CIRCLE('',#45,10.);", &exact_rim(210, 10.0, 5.0))
            .replace("#62 = EDGE_CURVE('',#52,#52,#60,.T.);", "#62 = EDGE_CURVE('',#52,#52,#200,.T.);")
            .replace("#63 = EDGE_CURVE('',#53,#53,#61,.T.);", "#63 = EDGE_CURVE('',#53,#53,#210,.T.);\n\
                #64 = EDGE_CURVE('',#52,#53,#65,.T.);\n#65 = LINE('',#50,#66);\n\
                #66 = VECTOR('',#42,5.);")
            .replace("(#121,#124),#72", "(#121),#72")
            .replace(
                "#122 = EDGE_LOOP('',(#123));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n#124 = FACE_BOUND('',#125,.T.);\n#125 = EDGE_LOOP('',(#126));\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                "#122 = EDGE_LOOP('',(#127,#126,#128,#123));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n\
                 #127 = ORIENTED_EDGE('',*,*,#64,.T.);\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);\n\
                 #128 = ORIENTED_EDGE('',*,*,#64,.F.);",
            );
        let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
        passes("periodic seam loop", &m.solids[0].brep);
    }

    /// The closed shell of `periodic_seam_first_loop_closes` whose top rim is 0.01 mm off the cylinder: the seam is a
    /// line on the cylinder and no part of the face once read (plan #2664), so the discontinuity sits in the rim
    /// that stays. A periodic loop that cannot close.
    fn mid_loop_break_step() -> String {
        let base = seamless_cylinder_step();
        base
            .replace("#60 = CIRCLE('',#44,10.);", &exact_rim(200, 10.0, 0.0))
            .replace("#61 = CIRCLE('',#45,10.);", &exact_rim(210, 10.01, 5.0))
            .replace("#62 = EDGE_CURVE('',#52,#52,#60,.T.);", "#62 = EDGE_CURVE('',#52,#52,#200,.T.);")
            .replace("#63 = EDGE_CURVE('',#53,#53,#61,.T.);", "#63 = EDGE_CURVE('',#53,#53,#210,.T.);\n\
                #64 = EDGE_CURVE('',#52,#53,#65,.T.);\n#65 = LINE('',#50,#66);\n\
                #66 = VECTOR('',#42,5.);")
            .replace("(#121,#124),#72", "(#121),#72")
            .replace(
                "#122 = EDGE_LOOP('',(#123));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n#124 = FACE_BOUND('',#125,.T.);\n#125 = EDGE_LOOP('',(#126));\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                "#122 = EDGE_LOOP('',(#123,#127,#126,#128));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n\
                 #127 = ORIENTED_EDGE('',*,*,#64,.T.);\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);\n\
                 #128 = ORIENTED_EDGE('',*,*,#64,.F.);",
            )
    }

    #[test]
    fn read_healed_keeps_an_unbounded_loop_closure() {
        // oracle: spec E3-10:80, ADR-0045 (plan #2051 O3, CR #2114): `read_healed`'s loop-closure limit is unbounded, so a
        // fitted periodic loop that cannot close widens its edge, never `LoopNotClosed` and never a checker panic. Fixture: the
        // closed shell of `a_mid_loop_discontinuity_widens_its_edge`.
        let step = mid_loop_break_step();
        let h = read_healed(step.as_bytes(), IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(h.model.solids.len(), 1);
        assert!(
            !h.model.solids[0].widened.is_empty(),
            "the loop widens an edge"
        );
        // oracle: CR #2114: AD's flipped copy stops at the edge-use refusal of #2059 before any loop closes.
        let path = format!(
            "{}/../../fixtures/step/nist/nist_ftc_11_asme1_rb.stp",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let from = "#81=ORIENTED_EDGE('',*,*,#80,.F.);";
        assert_eq!(text.matches(from).count(), 1);
        let text = text.replace(from, "#81=ORIENTED_EDGE('',*,*,#80,.T.);");
        let e = read_healed(text.as_bytes(), IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks).unwrap_err();
        assert!(matches!(e, Error::LoopNotClosed { .. }), "{e:?}");
    }

    #[test]
    fn a_mid_loop_discontinuity_widens_its_edge() {
        // oracle: ADR-0045 (plan #2051 O3, CR #2123): a fitted periodic loop that cannot close widens its edge
        // and never panics the checker. Fixture: `mid_loop_break_step`, the closed shell of
        // `periodic_seam_first_loop_closes` whose top rim is 0.01 mm off the cylinder (radius 10.01 against 10).
        // The seam is a line on the cylinder that `relink` drops (plan #2664), so what is left is a one-trim rim
        // loop whose closing joint, its end to its start, is the break; CR #2849.
        let step = mid_loop_break_step();
        let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.solids.len(), 1);
        assert!(!m.solids[0].widened.is_empty(), "the loop widens an edge");
    }

    #[test]
    fn unclosable_periodic_loop_is_loop_not_closed() {
        // oracle: CR #1517, ADR-0045: a fitted periodic loop that cannot close widens its edge, never a checker panic.
        // Fixture: the cylinder wall of radius 10 and height 5 with B-spline rims from angle 0, but the one
        // `LINE` seam runs along z at x = -10 (angle pi) between its own vertices. The rims start at angle 0,
        // so the loop rim, seam, rim, seam cannot close at either end of the knot range, and the reader
        // would return `LoopNotClosed` for face #120 before ADR-0045.
        let base = seamless_cylinder_step();
        let step = base
            .replace("#60 = CIRCLE('',#44,10.);", &exact_rim(200, 10.0, 0.0))
            .replace("#61 = CIRCLE('',#45,10.);", &exact_rim(210, 10.0, 5.0))
            .replace("#62 = EDGE_CURVE('',#52,#52,#60,.T.);", "#62 = EDGE_CURVE('',#52,#52,#200,.T.);")
            .replace("#63 = EDGE_CURVE('',#53,#53,#61,.T.);", "#63 = EDGE_CURVE('',#53,#53,#210,.T.);\n\
                #64 = EDGE_CURVE('',#56,#57,#65,.T.);\n#65 = LINE('',#54,#66);\n#54 = CARTESIAN_POINT('',(-10.,0.,0.));\n#55 = CARTESIAN_POINT('',(-10.,0.,5.));\n#56 = VERTEX_POINT('',#54);\n#57 = VERTEX_POINT('',#55);\n\
                #66 = VECTOR('',#42,5.);")
            .replace("(#121,#124),#72", "(#121),#72")
            .replace(
                "#122 = EDGE_LOOP('',(#123));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n#124 = FACE_BOUND('',#125,.T.);\n#125 = EDGE_LOOP('',(#126));\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                "#122 = EDGE_LOOP('',(#123,#127,#126,#128));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n\
                 #127 = ORIENTED_EDGE('',*,*,#64,.T.);\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);\n\
                 #128 = ORIENTED_EDGE('',*,*,#64,.F.);",
            );
        // ADR-0045, plan #2051 M2: the loop widens its edge and the face is built, with no panic. The fixture's
        // three faces and detached seam are not a closed shell, so the read ends at the genus check, past the face.
        let e = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(matches!(e, Error::Genus { .. }), "{e:?}");
    }

    #[test]
    fn an_own_seam_loop_that_does_not_close_is_refused() {
        // oracle: plan #3559, O1. By construction: the closed wall of radius 10 between z = 0 and 5 bounded by its
        // bottom rim and a seam used both ways, with no top rim and no pole. The rim turns once, so the loop ends a
        // whole period from where it started.
        let base = seamless_cylinder_step();
        let head = base.split("#40 = ").next().unwrap();
        let tail = &base[base.find("#27 = ").unwrap()..];
        let mut step = head.replace("(#100,#110,#120)", "(#120)");
        step += "#50 = CARTESIAN_POINT('',(10.,0.,0.));\n#51 = CARTESIAN_POINT('',(10.,0.,5.));\n\
                 #52 = VERTEX_POINT('',#50);\n#53 = VERTEX_POINT('',#51);\n#42 = DIRECTION('',(0.,0.,1.));\n\
                 #62 = EDGE_CURVE('',#52,#52,#200,.T.);\n#64 = EDGE_CURVE('',#52,#53,#65,.T.);\n\
                 #65 = LINE('',#50,#66);\n#66 = VECTOR('',#42,5.);\n";
        step += &rim(200, 10.0, 0.0);
        step += &rim(210, 10.0, 5.0);
        step += &ruled(230, 200, 210);
        step += "#120 = ADVANCED_FACE('',(#121),#230,.T.);\n#121 = FACE_BOUND('',#122,.T.);\n\
                 #122 = EDGE_LOOP('',(#123,#127,#128));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n\
                 #127 = ORIENTED_EDGE('',*,*,#64,.T.);\n#128 = ORIENTED_EDGE('',*,*,#64,.F.);\n";
        step += tail;
        let e = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(matches!(e, Error::Unsupported { id: 230, .. }), "{e:?}");
    }

    #[test]
    fn closed_seam_hint_carries_the_rim_v() {
        // oracle: by construction, the hint's v equals the rim's start v. The annulus wall's rims sit at
        // v = 0 and v = 1 (the ruled surface's two rows); the cap's second face starts on the v = 1 rim.
        SEAM_HINTS.with(|h| h.borrow_mut().clear());
        read(
            closed_bspline_annulus_step().as_bytes(),
            IMPORT_BOOLEAN,
            BrepChecks,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let hints = SEAM_HINTS.with(|h| h.borrow().clone());
        let vs: Vec<f64> = hints.iter().flatten().map(|h| h[1]).collect();
        assert!(!vs.is_empty(), "no hints recorded");
        assert!(
            vs.iter()
                .any(|v| (v - 1.0).abs() <= KNOT_ROUND_OFF.param().value()),
            "no hint carries a rim at v = 1: {vs:?}"
        );
    }

    #[test]
    fn each_rim_is_hinted_at_its_own_vertex() {
        // oracle: by construction, the rims' vertices. The annulus wall's rims sit at v = 0 and v = 1 and
        // the cap's at v = 1 and v = 0 (each face's first bound is its rim a), and both vertices lie at the
        // closed direction's end u = 1; so rim b's hint is (1, v of b), where it was rim a's v.
        SEAM_HINTS.with(|h| h.borrow_mut().clear());
        read(
            closed_bspline_annulus_step().as_bytes(),
            IMPORT_BOOLEAN,
            BrepChecks,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let hints = SEAM_HINTS.with(|h| h.borrow().clone());
        let near = |h: &Option<[f64; 2]>, want: [f64; 2]| {
            h.is_some_and(|h| {
                h.iter()
                    .zip(want)
                    .all(|(x, w)| (x - w).abs() <= KNOT_ROUND_OFF.param().value())
            })
        };
        assert!(
            near(&hints[1], [1.0, 1.0]) && near(&hints[3], [1.0, 0.0]),
            "rim b not hinted at its own vertex: {hints:?}"
        );
    }

    #[test]
    fn a_skew_band_splits_its_second_rim_at_the_seam() {
        // oracle: closed-form from `fixtures/step/band_skew.py`: the band is the cylinder of radius 5 mm; rim a's
        // vertex is at 0.6 rad (z about 0.0087), rim b's at 1.2 rad on the plane through (0, 0, 9.95) whose
        // normal is (-0.0099995, 0, 0.99995), z = 9.95 + 0.0099995 / 0.99995 * x. The seam runs on the iso-line
        // at 0.6 rad, so rim b is split at (5 cos 0.6, 5 sin 0.6, z there): three vertices, four edges (OCCT's
        // count on `band_skew.step`, the record).
        let m = read_fixture("band_skew");
        let b = &m.solids[0].brep;
        passes("band_skew", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 4));
        let (x, y) = (5.0 * 0.6_f64.cos(), 5.0 * 0.6_f64.sin());
        let z = 9.95 + 0.0099995 / 0.99995 * x;
        let at = |p: Point3, want: [f64; 3]| {
            let got = [p.x.value(), p.y.value(), p.z.value()];
            got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 1e-4)
        };
        assert_eq!(b.vertices().len(), 3);
        assert!(
            b.vertices().iter().any(|v| at(v.point, [x, y, z])),
            "no vertex at the seam's end on rim b"
        );
    }

    #[test]
    fn a_skew_band_loop_is_rim_seam_two_parts_seam() {
        // oracle: closed-form from `a_skew_band_splits_its_second_rim_at_the_seam`: the band's one loop runs rim a,
        // the seam, rim b's two parts, the seam back (five trims, `closed_seam_trims`), and the seam is the one
        // edge both seam trims use, one in each direction; the two caps' loops are rim a (one trim) and rim b's
        // two parts (two trims).
        let m = read_fixture("band_skew");
        let b = &m.solids[0].brep;
        let mut sizes: Vec<usize> = b.loops().iter().map(|l| l.trims.len()).collect();
        sizes.sort_unstable();
        assert_eq!(sizes, [1, 2, 5]);
        let band = b.loops().iter().find(|l| l.trims.len() == 5).unwrap();
        let edge = |i: usize| b.trim(band.trims[i]).edge;
        assert_eq!(edge(1), edge(4), "the seam edge is used twice");
        assert_ne!(
            b.trim(band.trims[1]).reversed,
            b.trim(band.trims[4]).reversed
        );
    }

    /// `band_skew.step` with rim b's vertex moved along rim b to `offset` mm past rim a's iso-line (0.6 rad).
    fn band_skew_with_rim_b_off_by(offset: f64) -> String {
        let path = format!(
            "{}/../../fixtures/step/band_skew.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let phi = 0.6 + offset / 5.0;
        let (x, y) = (5.0 * f64::cos(phi), 5.0 * f64::sin(phi));
        let z = 9.95 + 0.0099995 / 0.99995 * x;
        std::fs::read_to_string(path).unwrap().replace(
            "#24 = CARTESIAN_POINT('',(1.811788772383368,4.660195429836131,9.968117887723833));",
            &format!("#24 = CARTESIAN_POINT('',({x:?},{y:?},{z:?}));"),
        )
    }

    #[test]
    fn a_band_rim_off_the_seam_line_by_more_than_band_split_is_split() {
        // oracle: CR #1947's measurements on NIST CTC 2 ap203, where OCCT splits rim b of band #1474 at 8.6e-5 mm
        // off rim a's iso-line and not rim b of #1475 at 3.3e-6 mm. The same on the skew band (the cylinder of
        // radius 5 mm, rim a's vertex at 0.6 rad) with rim b's vertex moved to those offsets along rim b:
        // 3 faces, 4 edges when split, 3 when not (OCCT's count on `band_skew.step` is 4 for a vertex far off).
        for (offset, edges) in [(8.6e-5, 4), (3.3e-6, 3)] {
            let step = band_skew_with_rim_b_off_by(offset);
            let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
                .unwrap_or_else(|e| panic!("offset {offset}: {e}"));
            let b = &m.solids[0].brep;
            assert_eq!(
                (b.faces().len(), b.edges().len()),
                (3, edges),
                "rim b off by {offset} mm"
            );
        }
    }

    #[test]
    fn a_band_whose_seam_cannot_be_fitted_is_unsupported_naming_its_surface() {
        // oracle: by construction, `band_skew.step` with rim b made a 0.5 mm circle about (2.3, 4.66, 10.0):
        // it winds round no part of the band, so it never crosses the seam's iso-line and the face is refused,
        // naming the band's surface (#162) as the importer's other refusals do.
        let path = format!(
            "{}/../../fixtures/step/band_skew.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let text = text
            .replace(
                "#23 = CARTESIAN_POINT('',(0.,0.,9.95));",
                "#23 = CARTESIAN_POINT('',(2.311538772383368,4.660195429836131,9.973117887723833));",
            )
            .replace(
                "ELLIPSE('',#51,5.000249993750312,5.0)",
                "ELLIPSE('',#51,0.5,0.5)",
            );
        let err =
            read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect_err("the band is refused");
        assert!(matches!(err, Error::Unsupported { id: 162, .. }), "{err}");
    }

    #[test]
    fn a_band_whose_rims_do_not_meet_on_the_seam_is_refused() {
        // oracle: by construction, `band_skew.step` with rim b run the same way as rim a (its oriented edge
        // `.F.` made `.T.`): rim b then ends a period from rim a's start, not on it, and the band is refused
        // naming its surface (#162) rather than read with a seam joining points a period apart.
        let path = format!(
            "{}/../../fixtures/step/band_skew.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap().replace(
            "#83 = ORIENTED_EDGE('',*,*,#71,.F.);",
            "#83 = ORIENTED_EDGE('',*,*,#71,.T.);",
        );
        let err =
            read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect_err("the band is refused");
        assert!(matches!(err, Error::Unsupported { id: 162, .. }), "{err}");
    }

    #[test]
    fn a_band_whose_iso_curve_cannot_be_fitted_is_unsupported_naming_its_surface() {
        // oracle: by construction, `band_skew.step` with a kink in the band's parameterisation along the seam:
        // a middle row of poles on the same cylinder at z = 9.9 mm, u = 1, so z runs 12 to 9.9 over u in [0, 1]
        // and 9.9 to -2 over [1, 10]. The surface and both rims are the same cylinder, the crossing is found,
        // but the iso-line between the rims (u from 0.976 to 8.45) is not a chord and has a kink 0.003 of the
        // way along from rim b, which a cubic misses by about 0.01 mm at 64 spans, above `IMPORT_BOOLEAN`
        // (1e-3 mm). The read is refused naming the band's surface (#162), by the iso-curve fit, not the crossing.
        let path = format!(
            "{}/../../fixtures/step/band_skew.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let top: Vec<String> = (120..=136)
            .map(|id| {
                let line = text
                    .lines()
                    .find(|l| l.starts_with(&format!("#{id} = ")))
                    .unwrap();
                line.replace(&format!("#{id} "), &format!("#{} ", id + 200))
                    .replace(",12.0))", ",9.9))")
            })
            .collect();
        let middle = (320..=336)
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        let weights = "1.0,0.9238795325112867,1.0,0.9238795325112867,1.0,0.9238795325112867,1.0,0.9238795325112867,1.0,0.9238795325112867,1.0,0.9238795325112867,1.0,0.9238795325112867,1.0,0.9238795325112867,1.0";
        let weights_from = format!("{weights}),({weights}");
        // each edit below must match exactly once, or the refusal could come from the crossing instead
        for pattern in [
            "#162 = ( BOUNDED",
            "#136),(#137",
            "(2,2),(3,2,",
            "(0.,10.)",
            weights_from.as_str(),
        ] {
            assert_eq!(text.matches(pattern).count(), 1, "{pattern}");
        }
        let text = text
            .replace(
                "#162 = ( BOUNDED",
                &format!("{}\n#162 = ( BOUNDED", top.join("\n")),
            )
            .replace("#136),(#137", &format!("#136),({middle}),(#137"))
            .replace("(2,2),(3,2,", "(2,1,2),(3,2,")
            .replace("(0.,10.)", "(0.,1.,10.)")
            .replace(
                &format!("{weights}),({weights}"),
                &format!("{weights}),({weights}),({weights}"),
            );
        let err =
            read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect_err("the band is refused");
        assert!(matches!(err, Error::Unsupported { id: 162, .. }), "{err}");
    }

    #[test]
    fn closed_bspline_annulus_reads_with_a_synthesised_seam() {
        // oracle: spec E3-06 as amended, "Poles, seams, the whole sphere"; fixture: Cooke face #239, a ruled
        // annulus closed in u with two closed rims and no seam edge. The seam counts once per face.
        let m = read(
            closed_bspline_annulus_step().as_bytes(),
            IMPORT_BOOLEAN,
            BrepChecks,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("closed bspline annulus", b);
        assert_eq!((b.faces().len(), b.edges().len()), (4, 5));
    }

    /// A minimal STEP holding the Cooke's solid "Lens 1" (shell #265: faces #239, #240, #241): the shell's
    /// entities copied from the fixture with their 12-digit coordinates, in the fixture's metres.
    fn cooke_lens_1_step() -> String {
        let path = format!(
            "{}/../../fixtures/step/Cooke Triplet Barrel Demo.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let data = &text[text.find("DATA;").unwrap() + 5..];
        let mut ents = std::collections::BTreeMap::new();
        for stmt in data.split(';') {
            let flat: String = stmt.split_whitespace().collect();
            if let Some((id, body)) = flat.split_once('=')
                && let Some(id) = id.strip_prefix('#').and_then(|n| n.parse::<u32>().ok())
            {
                ents.insert(id, body.to_string());
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut todo = vec![265_u32];
        while let Some(id) = todo.pop() {
            if seen.insert(id) {
                let body = &ents[&id];
                for r in body.split('#').skip(1) {
                    let n: String = r.chars().take_while(char::is_ascii_digit).collect();
                    todo.push(n.parse().unwrap());
                }
            }
        }
        let mut s = String::from(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('x'),'2;1');\nFILE_NAME('Lens 1','2026-10-09T00:00:00',(''),(''),'','','');\n\
             FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n\
             #1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);\n\
             #2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');\n\
             #3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);\n#4 = PRODUCT_DEFINITION_SHAPE('','',#5);\n\
             #5 = PRODUCT_DEFINITION('design','',#6,#9);\n#6 = PRODUCT_DEFINITION_FORMATION('','',#7);\n\
             #7 = PRODUCT('Lens 1','Lens 1','',(#8));\n#8 = PRODUCT_CONTEXT('',#2,'mechanical');\n\
             #9 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');\n\
             #10 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#295),#27);\n\
             #27 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#31)) \
             GLOBAL_UNIT_ASSIGNED_CONTEXT((#28,#29,#30)) REPRESENTATION_CONTEXT('Lens 1','3D') );\n\
             #28 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.) );\n\
             #29 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );\n\
             #30 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );\n\
             #31 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(2.E-5),#28,'distance_accuracy_value','x');\n\
             #295 = MANIFOLD_SOLID_BREP('Lens 1',#265);\n",
        );
        for id in seen {
            s += &format!("#{id} = {};\n", ents[&id]);
        }
        s + "ENDSEC;\nEND-ISO-10303-21;\n"
    }

    #[test]
    fn cooke_ruled_annulus_reads_with_a_synthesised_seam() {
        // oracle: fixture Cooke face #239 on surface #231 (a ruled annulus over knot range 0..1, closed in u,
        // each rim one closed edge), its entities copied with their 12-digit coordinates. Faces #239, #240
        // and #241; vertices 2, edges 2 rims plus the one synthesised seam; V - E + F = 2 - 3 + 3 = 2.
        let m = read(cooke_lens_1_step().as_bytes(), IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("Lens 1", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 3));
    }

    #[test]
    fn seamless_cylinder_reads_with_no_seam() {
        // oracle: spec E3-06, "Seam-free analytic faces" (plan #2664, ADR-0057 B): the Cooke record's 3 faces and
        // 3 edges per lens are two circles and a seam OCCT counts; the reader has the two circles and one turn.
        let m = read(
            seamless_cylinder_step().as_bytes(),
            IMPORT_BOOLEAN,
            BrepChecks,
        )
        .unwrap();
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("seamless cylinder", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 2));
    }

    #[test]
    fn seamless_cylinder_with_a_closed_hole_reads_with_a_synthesised_seam() {
        // oracle: NIST FTC 10 rb's cylinder face #4676 (CR #1678): two circles about the axis and, beside them, two
        // closed B-spline loops that bound no turn (cross holes). Here the 10 mm cylinder of the seamless
        // fixture, 5 mm tall, gets one such hole: the cubic interpolant of a radius-1 cross hole whose axis is -X at
        // z = 2.5 (x = -sqrt(100 - y^2), y = cos t, z = 2.5 + sin t, 24 steps, 3e-5 mm off the cylinder), a
        // single closed edge, away from the seam at u = 0. The face reads: the two circles are lifted with no
        // seam edge, as in the fixture above, and the hole stays a loop of its own.
        let hole = "#700 = CARTESIAN_POINT('',(-9.9498743710662,1,2.5));\n\
#701 = CARTESIAN_POINT('',(-9.94967797706223,1.00054316255148,2.67467387294719));\n\
#702 = CARTESIAN_POINT('',(-9.95745230990333,0.929604278161092,2.9359284345157));\n\
#703 = CARTESIAN_POINT('',(-9.97497509223062,0.715221360234336,3.21522798482477));\n\
#704 = CARTESIAN_POINT('',(-9.98807865537237,0.50574669750254,3.37597542572725));\n\
#705 = CARTESIAN_POINT('',(-9.99766335259443,0.261791849755506,3.47702273497286));\n\
#706 = CARTESIAN_POINT('',(-10.0011683782163,1.74090561488978e-07,3.51148859211571));\n\
#707 = CARTESIAN_POINT('',(-9.99766313454039,-0.261792546117751,3.47702289656428));\n\
#708 = CARTESIAN_POINT('',(-9.98807952758852,-0.50574426023468,3.37597477936157));\n\
#709 = CARTESIAN_POINT('',(-9.97497182142004,-0.715230412943527,3.21523040869609));\n\
#710 = CARTESIAN_POINT('',(-9.96184521651131,-0.875974775110497,3.00574427297337));\n\
#711 = CARTESIAN_POINT('',(-9.95222384804856,-0.977022909321118,2.76179249941044));\n\
#712 = CARTESIAN_POINT('',(-9.94869963257502,-1.01148854533944,2.5));\n\
#713 = CARTESIAN_POINT('',(-9.95222384804856,-0.977022909321118,2.23820750058956));\n\
#714 = CARTESIAN_POINT('',(-9.96184521651131,-0.875974775110497,1.99425572702663));\n\
#715 = CARTESIAN_POINT('',(-9.97497182142004,-0.715230412943527,1.78476959130391));\n\
#716 = CARTESIAN_POINT('',(-9.98807952758852,-0.505744260234681,1.62402522063843));\n\
#717 = CARTESIAN_POINT('',(-9.9976631345404,-0.261792546117752,1.52297710343572));\n\
#718 = CARTESIAN_POINT('',(-10.0011683782163,1.74090560924265e-07,1.48851140788429));\n\
#719 = CARTESIAN_POINT('',(-9.99766335259443,0.261791849755505,1.52297726502714));\n\
#720 = CARTESIAN_POINT('',(-9.98807865537237,0.505746697502539,1.62402457427275));\n\
#721 = CARTESIAN_POINT('',(-9.97497509223062,0.715221360234335,1.78477201517523));\n\
#722 = CARTESIAN_POINT('',(-9.95745230990333,0.929604278161092,2.0640715654843));\n\
#723 = CARTESIAN_POINT('',(-9.94967797706223,1.00054316255148,2.32532612705281));\n\
#724 = CARTESIAN_POINT('',(-9.9498743710662,1,2.5));\n\
#690 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#700,#701,#702,#703,#704,#705,#706,#707,#708,#709,#710,#711,#712,#713,#714,#715,#716,#717,#718,#719,#720,#721,#722,#723,#724),.UNSPECIFIED.,.F.,.F.,(4,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,4),(0,0.523598775598299,0.785398163397448,1.0471975511966,1.30899693899575,1.5707963267949,1.83259571459405,2.09439510239319,2.35619449019234,2.61799387799149,2.87979326579064,3.14159265358979,3.40339204138894,3.66519142918809,3.92699081698724,4.18879020478639,4.45058959258554,4.71238898038469,4.97418836818384,5.23598775598299,5.49778714378214,5.75958653158129,6.28318530717959),.UNSPECIFIED.);";
        let step = edited(
            seamless_cylinder_step(),
            &[(
                "#120 = ADVANCED_FACE('',(#121,#124),#72,.T.);",
                &format!(
                    "#120 = ADVANCED_FACE('',(#121,#124,#130),#72,.T.);\n{hole}\n\
#691 = VERTEX_POINT('',#700);\n#692 = EDGE_CURVE('',#691,#691,#690,.T.);\n\
#693 = ORIENTED_EDGE('',*,*,#692,.T.);\n#694 = EDGE_LOOP('',(#693));\n#130 = FACE_BOUND('',#694,.T.);"
                ),
            )],
        );
        let file = part21::parse(step.as_bytes()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let mut s = solid_over(&g);
        s.face(120).unwrap();
        assert_eq!(s.inner_loops, 1);
    }

    #[test]
    fn a_seam_free_cylinder_face_counts_one_seam_piece_for_the_genus() {
        // oracle: spec E3-06 genus count, V - E + F - (L - F) = 2 - 2G, on the seamless cylinder fixture: two
        // rims (2 edges) plus the one seam the reader replaced (`seam_pieces.len()`) make the 3 edges of
        // V = 2, F = 3 (Euler 2 - 3 + 3 = 2); the closing adds no inner loop.
        let step = seamless_cylinder_step();
        let file = part21::parse(step.as_bytes()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let mut s = solid_over(&g);
        s.face(120).unwrap();
        assert_eq!(s.seam_pieces.len(), 1);
        assert_eq!(s.inner_loops, 0);
        assert_eq!(s.used_edges.len() + s.seam_pieces.len(), 3);
    }

    /// A `Solid` over `g`, to run one face of it.
    fn solid_over<'a>(g: &'a Geometry) -> Solid<'a> {
        Solid {
            g,
            ix: g.instances(),
            b: BrepBuilder::new(BrepChecks),
            tol: IMPORT_BOOLEAN,
            bounded: IMPORT_BOOLEAN,
            healed: HashMap::new(),
            vertices: HashMap::new(),
            edges: HashMap::new(),
            used_vertices: HashSet::new(),
            used_edges: HashSet::new(),
            inner_loops: 0,
            seam_pieces: Vec::new(),
            reversed: HashSet::new(),
            split_at: HashMap::new(),
            halves: HashMap::new(),
        }
    }

    #[test]
    fn about_axis_measures_a_torus_height_in_mm_not_tube_radians() {
        // oracle: by construction (review M2 round 2, finding 2): a torus (major 200, minor 100) and a circle
        // of radius 300 tilted 1e-4 rad about X, so its tube angle varies by 3e-4 rad (under the 1e-3 mm
        // tolerance read as radians) and its height by 3e-2 mm (over it), while its distance from the axis
        // varies by 1.5e-6 mm. It is no circle about the axis.
        let path = format!(
            "{}/../../fixtures/step/boss.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = part21::parse(&std::fs::read(path).unwrap()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let mm = |x: f64, y: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let origin = Point3 {
            x: Length::new(0.0),
            y: Length::new(0.0),
            z: Length::new(0.0),
        };
        let torus = rumi_nurbs::Frame {
            origin,
            x_axis: mm(1.0, 0.0, 0.0),
            z_axis: mm(0.0, 0.0, 1.0),
        };
        let q = Quadric::new(Shape::Torus(Length::new(200.0), Length::new(100.0)), torus);
        let tilt = 1e-4_f64;
        let tilted = rumi_nurbs::Frame {
            origin,
            x_axis: mm(1.0, 0.0, 0.0),
            z_axis: mm(0.0, -tilt.sin(), tilt.cos()),
        };
        let curve = circle_arc_3d(
            &tilted,
            Length::new(300.0),
            Param::new(0.0),
            Param::new(TAU),
        )
        .unwrap();
        assert!(!solid_over(&g).about_axis(&q, &curve).unwrap());
        // The same circle untilted is about the axis.
        let curve =
            circle_arc_3d(&torus, Length::new(300.0), Param::new(0.0), Param::new(TAU)).unwrap();
        assert!(solid_over(&g).about_axis(&q, &curve).unwrap());
    }

    #[test]
    fn apex_rim_split_leaves_a_rim_of_two_vertices_whole() {
        // oracle: the rule of `apex_rim_split` before CR #1732 (plan #1569, #1683): the rim is one closed edge,
        // so fixture boss.step's EDGE_CURVE #57, which runs between two different vertices (#58 and #60), is
        // no rim and gives no split, for a cone and for a sphere.
        let path = format!(
            "{}/../../fixtures/step/boss.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = part21::parse(&std::fs::read(path).unwrap()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let frame = rumi_nurbs::Frame {
            origin: Point3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let bounds = [Bound {
            declared_outer: true,
            trims: vec![RawTrim {
                edge: 57,
                forward: true,
            }],
        }];
        for shape in [
            Shape::Cone(Length::new(0.0), Param::new(0.5)),
            Shape::Sphere(Length::new(5.0)),
        ] {
            let q = Quadric::new(shape, frame);
            assert!(
                solid_over(&g)
                    .apex_rim_split(&q, &bounds)
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn periodic_surface_at_starts_at_the_seam_or_the_anchor() {
        // oracle: spec E3-06 ("Seam-free analytic faces"), closed form: boss.step's cylinder face #423 has its
        // seam along the axis, so with no anchor the patch's u range is the full turn from that seam line's
        // angle, and with an anchor it is the full turn from the anchor itself.
        let path = format!(
            "{}/../../fixtures/step/boss.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = part21::parse(&std::fs::read(path).unwrap()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let (face, surf, bound) = (423, 211, 424);
        let mut s = solid_over(&g);
        let q = g.quadric(surf).unwrap();
        let bounds = vec![s.bound(bound).unwrap()];
        let mut samples = Vec::new();
        let mut seen = HashSet::new();
        let mut seam = None;
        for t in &bounds[0].trims {
            if !seen.insert(t.edge) {
                seam = Some(t.edge);
            }
            samples.extend(sample_points(&s.edge(t.edge).unwrap().curve).unwrap());
        }
        let seam_angle = q.angle(s.edge(seam.unwrap()).unwrap().points[0]);
        let tol = rumi_core::tolerance::KNOT_ROUND_OFF.param().value();
        let (_, u, _) = s
            .periodic_surface_at(face, surf, &q, &bounds, &samples, None)
            .unwrap();
        assert!(
            (u.0 - seam_angle).abs() <= tol,
            "{} vs seam {seam_angle}",
            u.0
        );
        assert!((u.1 - u.0 - TAU).abs() <= tol);
        let anchor = seam_angle + 1.0;
        let (_, u, _) = s
            .periodic_surface_at(face, surf, &q, &bounds, &samples, Some(anchor))
            .unwrap();
        assert!((u.0 - anchor).abs() <= tol, "{} vs anchor {anchor}", u.0);
        assert!((u.1 - u.0 - TAU).abs() <= tol);
    }

    #[test]
    fn a_cylinder_rim_is_lifted_not_fitted() {
        // oracle: spec E3-06 ("Pcurves": a cylinder's trim is the lifted kind, never fitted); fixture boss.step's
        // cylinder face #423 (R 5, two rims and two seams): every trim `periodic_trims` writes is a lifted
        // `Curve2D` over its own edge, and the box set from them is the full turn from `u0` and covers each lifted pcurve's `v` at 65 samples.
        let path = format!(
            "{}/../../fixtures/step/boss.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = part21::parse(&std::fs::read(path).unwrap()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let (face, surf, bound) = (423, 211, 424);
        solid_over(&g).face(face).unwrap();
        let mut s = solid_over(&g);
        let q = g.quadric(surf).unwrap();
        let bounds = vec![s.bound(bound).unwrap()];
        let mut samples = Vec::new();
        for t in bounds.iter().flat_map(|b| &b.trims) {
            samples.extend(sample_points(&s.edge(t.edge).unwrap().curve).unwrap());
        }
        let (surface, urange, vrange) = s
            .periodic_surface_at(face, surf, &q, &bounds, &samples, None)
            .unwrap();
        let built = s
            .periodic_trims(face, &surface, [urange.0, 0.0], &bounds[0], false)
            .unwrap();
        assert_eq!(built.len(), 4);
        for b in &built {
            assert!(b.pc.lifted().is_some(), "a cylinder trim is not lifted");
        }
        let curves: Vec<Curve2D> = built.iter().map(|b| b.pc.clone()).collect();
        let (u, v) = lifted_box(urange, vrange, &curves).unwrap();
        assert_eq!(u, urange, "the box is the full turn from u0");
        for c in &curves {
            let (a, z) = c.domain();
            for k in 0..=64 {
                let t = a.value() + (z.value() - a.value()) * k as f64 / 64.0;
                let y = c.evaluate(Param::new(t)).unwrap().y.value();
                assert!(v.0 <= y && y <= v.1, "v {y} outside the box {v:?}");
            }
        }
    }

    #[test]
    fn torus_face_closed_in_v_is_unsupported() {
        // oracle: spec E3-06 as amended; a hand-written torus face (the boss's concave torus R 6, r 1) whose
        // only edge is the full tube circle at u = 0, run forward then back. Its v samples cover the whole
        // tube, so no cut leaves a patch: refused, naming the surface (TOROIDAL_SURFACE #5).
        let text = r####"ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('x'),'2;1');
FILE_NAME('t','2026-10-29T00:00:00',(''),(''),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1 = CARTESIAN_POINT('',(0.,0.,6.));
#2 = DIRECTION('',(0.,0.,-1.));
#3 = DIRECTION('',(1.,0.,0.));
#4 = AXIS2_PLACEMENT_3D('',#1,#2,#3);
#5 = TOROIDAL_SURFACE('',#4,6.,1.);
#6 = CARTESIAN_POINT('',(6.,0.,6.));
#7 = DIRECTION('',(0.,1.,0.));
#8 = DIRECTION('',(1.,0.,0.));
#9 = AXIS2_PLACEMENT_3D('',#6,#7,#8);
#10 = CIRCLE('',#9,1.);
#11 = CARTESIAN_POINT('',(7.,0.,6.));
#12 = VERTEX_POINT('',#11);
#13 = EDGE_CURVE('',#12,#12,#10,.T.);
#14 = ORIENTED_EDGE('',*,*,#13,.T.);
#15 = ORIENTED_EDGE('',*,*,#13,.F.);
#16 = EDGE_LOOP('',(#14,#15));
#17 = FACE_BOUND('',#16,.T.);
#18 = ADVANCED_FACE('',(#17),#5,.T.);
#27 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#31)) GLOBAL_UNIT_ASSIGNED_CONTEXT((#28,#29,#30)) REPRESENTATION_CONTEXT('c','3D') );
#28 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );
#29 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );
#30 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );
#31 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#28,'distance_accuracy_value','x');
ENDSEC;
END-ISO-10303-21;
"####;
        let file = part21::parse(text.as_bytes()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let e = solid_over(&g).face(18).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id: 5 } if entity == "TOROIDAL_SURFACE"),
            "{e:?}"
        );
    }

    #[test]
    fn seamless_partial_turn_concave_torus_face_reads() {
        // oracle: plan #1569 (#1404); a hand-written concave fillet face on the torus R 10, r 2: u in
        // [0, pi/2], v in [3 pi/4, 5 pi/4], so its rims straddle the default cut at v = pi. Four edges, none used
        // twice (no seam): two circles of constant v, two tube arcs of constant u. The tube cut goes opposite
        // the samples' circular mean (v = pi), so the face reads as a patch 90 degrees wide in v, not as closed.
        let text = r####"ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('x'),'2;1');
FILE_NAME('t','2026-10-29T00:00:00',(''),(''),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1 = CARTESIAN_POINT('',(0.,0.,0.));
#2 = DIRECTION('',(0.,0.,1.));
#3 = DIRECTION('',(1.,0.,0.));
#4 = AXIS2_PLACEMENT_3D('',#1,#2,#3);
#5 = TOROIDAL_SURFACE('',#4,10.,2.);
#10 = CARTESIAN_POINT('',(0.,0.,1.4142135623730951));
#11 = AXIS2_PLACEMENT_3D('',#10,#2,#3);
#12 = CIRCLE('',#11,8.585786437626905);
#13 = CARTESIAN_POINT('',(0.,0.,-1.4142135623730951));
#14 = AXIS2_PLACEMENT_3D('',#13,#2,#3);
#15 = CIRCLE('',#14,8.585786437626905);
#16 = CARTESIAN_POINT('',(10.,0.,0.));
#17 = DIRECTION('',(0.,-1.,0.));
#18 = AXIS2_PLACEMENT_3D('',#16,#17,#3);
#19 = CIRCLE('',#18,2.);
#20 = CARTESIAN_POINT('',(0.,10.,0.));
#21 = DIRECTION('',(1.,0.,0.));
#22 = DIRECTION('',(0.,1.,0.));
#23 = AXIS2_PLACEMENT_3D('',#20,#21,#22);
#24 = CIRCLE('',#23,2.);
#30 = CARTESIAN_POINT('',(8.585786437626905,0.,1.4142135623730951));
#31 = CARTESIAN_POINT('',(8.585786437626905,0.,-1.4142135623730951));
#32 = CARTESIAN_POINT('',(0.,8.585786437626905,1.4142135623730951));
#33 = CARTESIAN_POINT('',(0.,8.585786437626905,-1.4142135623730951));
#34 = VERTEX_POINT('',#30);
#35 = VERTEX_POINT('',#31);
#36 = VERTEX_POINT('',#32);
#37 = VERTEX_POINT('',#33);
#40 = EDGE_CURVE('',#34,#36,#12,.T.);
#41 = EDGE_CURVE('',#36,#37,#24,.T.);
#42 = EDGE_CURVE('',#35,#37,#15,.T.);
#43 = EDGE_CURVE('',#34,#35,#19,.T.);
#50 = ORIENTED_EDGE('',*,*,#40,.T.);
#51 = ORIENTED_EDGE('',*,*,#41,.T.);
#52 = ORIENTED_EDGE('',*,*,#42,.F.);
#53 = ORIENTED_EDGE('',*,*,#43,.F.);
#54 = EDGE_LOOP('',(#50,#51,#52,#53));
#55 = FACE_BOUND('',#54,.T.);
#56 = ADVANCED_FACE('',(#55),#5,.F.);
#60 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#64)) GLOBAL_UNIT_ASSIGNED_CONTEXT((#61,#62,#63)) REPRESENTATION_CONTEXT('c','3D') );
#61 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );
#62 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );
#63 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );
#64 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#61,'distance_accuracy_value','x');
ENDSEC;
END-ISO-10303-21;
"####;
        let file = part21::parse(text.as_bytes()).unwrap();
        let g = Geometry::new(&file).unwrap();
        solid_over(&g).face(56).unwrap();
    }

    #[test]
    fn classify_tells_a_circle_a_generator_and_neither() {
        // oracle: spec E3-06, "The rules kept and the rules gone" (`classify` stays):
        // a full circle of constant height is Horizontal in both senses, a straight edge along the axis direction is
        // Vertical, and a half circle (its ends apart) is neither. Fixture: the seamless cylinder #72, radius 10 about +Z.
        let tol = IMPORT_BOOLEAN;
        let text = seamless_cylinder_step();
        let file = part21::parse(text.as_bytes()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let q = g.quadric(72).unwrap();
        let Shape::Cylinder(r) = q.shape else {
            panic!("#72 is a cylinder");
        };
        let full = circle_arc_3d(&q.frame, r, Param::new(0.0), Param::new(TAU)).unwrap();
        for reversed in [false, true] {
            let run = classify(&q, &full, reversed, tol).unwrap();
            assert!(
                matches!(run, Run::Horizontal),
                "full circle, reversed {reversed}"
            );
        }
        let half = circle_arc_3d(&q.frame, r, Param::new(0.0), Param::new(PI)).unwrap();
        let run = classify(&q, &half, false, tol).unwrap();
        assert!(matches!(run, Run::Other), "half circle");
        let point = |z: f64| Point3 {
            x: Length::new(10.0),
            y: Length::new(0.0),
            z: Length::new(z),
        };
        let ks = [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec();
        let line = Curve3D::new(1, ks, vec![point(0.0), point(5.0)], None).unwrap();
        let run = classify(&q, &line, false, tol).unwrap();
        assert!(matches!(run, Run::Vertical), "generator");
    }

    #[test]
    fn seamless_cone_reads_with_no_seam() {
        // oracle: spec E3-06 as #929 amended it, "Poles, seams, the whole sphere"; fixture: the Cooke record's
        // 3 faces and 3 edges per seamless periodic face, which ADR-0057 B lowers by the seam edge: the cone
        // reads with no seam, 3 faces and 2 edges (the edges plus one turn make OCCT's 3). The frustum grows
        // 1 mm in radius over 5 mm of height, so the semi-angle is atan(0.2).
        let step = seamless_cylinder_step()
            .replace(
                "#51 = CARTESIAN_POINT('',(10.,0.,5.));",
                "#51 = CARTESIAN_POINT('',(11.,0.,5.));",
            )
            .replace("#61 = CIRCLE('',#45,10.);", "#61 = CIRCLE('',#45,11.);")
            .replace(
                "#72 = CYLINDRICAL_SURFACE('',#44,10.);",
                "#72 = CONICAL_SURFACE('',#44,10.,0.19739555984988078);",
            );
        let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("seamless cone", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 2));
    }

    /// `step` with each `(from, to)` applied, each asserted to change it.
    fn edited(step: String, edits: &[(&str, &str)]) -> String {
        edits.iter().fold(step, |text, (from, to)| {
            let next = text.replace(from, to);
            assert_ne!(next, text, "the fixture lost {from}");
            next
        })
    }

    #[test]
    fn a_cylinder_whose_rims_do_not_meet_on_the_seam_is_refused() {
        // oracle: by construction, `seamless_cylinder_step` with the top circle's oriented edge on the cylinder
        // (#126), fitted B-spline rims as the Cooke's, run the same way as the bottom's (`.F.` made `.T.`): rim b then ends a period from rim a's start,
        // not on it, and the quadric closed-seam path refuses naming the cylinder (#72) rather than reading a
        // seam joining points a period apart.
        let step = edited(
            seamless_cylinder_step(),
            &[
                ("#60 = CIRCLE('',#44,10.);", &exact_rim(200, 10.0, 0.0)),
                ("#61 = CIRCLE('',#45,10.);", &exact_rim(210, 10.0, 5.0)),
                (
                    "#62 = EDGE_CURVE('',#52,#52,#60,.T.);",
                    "#62 = EDGE_CURVE('',#52,#52,#200,.T.);",
                ),
                (
                    "#63 = EDGE_CURVE('',#53,#53,#61,.T.);",
                    "#63 = EDGE_CURVE('',#53,#53,#210,.T.);",
                ),
                (
                    "#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                    "#126 = ORIENTED_EDGE('',*,*,#63,.T.);",
                ),
            ],
        );
        let err =
            read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect_err("the cylinder is refused");
        assert!(matches!(err, Error::Unsupported { id: 72, .. }), "{err}");
    }

    #[test]
    fn seamless_cylinder_circles_at_differing_angles_read_with_a_split() {
        // oracle: spec E3-06 as amended (plan #1569, #1581), "The seamless periodic face": circles 90 and 180
        // degrees apart; the cut at the first circle's angle splits the second circle there, so the solid has
        // 3 faces, 3 edges (2 halves, the first circle) and 3 vertices, and one turn (ADR-0057 B, `keep-splits`).
        for top in ["(0.,10.,5.)", "(-10.,0.,5.)"] {
            let step = edited(
                seamless_cylinder_step(),
                &[(
                    "#51 = CARTESIAN_POINT('',(10.,0.,5.));",
                    &format!("#51 = CARTESIAN_POINT('',{top});"),
                )],
            );
            let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
            let b = &m.solids[0].brep;
            passes("cylinder at differing angles", b);
            assert_eq!((b.faces().len(), b.edges().len()), (3, 3), "{top}");
        }
    }

    #[test]
    fn seamless_torus_circles_at_differing_angles_read_with_a_split() {
        // oracle: spec E3-06 as amended (plan #1569, #1581): a torus band (major 10, minor 2) from the outer
        // equator at u = 0 to the tube top at u = 90 or 180 degrees, closed by a disk at each end; the seam is
        // the tube arc at the first circle's angle. ADR-0057 B: the face splits there, so it reads 3 faces and 3
        // edges (the cylinder's 2 plus the split), with no seam edge; the edges plus one turn make OCCT's 4.
        for top in ["(0.,10.,2.)", "(-10.,0.,2.)"] {
            let step = edited(
                seamless_cylinder_step(),
                &[
                    (
                        "#41 = CARTESIAN_POINT('',(0.,0.,5.));",
                        "#41 = CARTESIAN_POINT('',(0.,0.,2.));",
                    ),
                    (
                        "#50 = CARTESIAN_POINT('',(10.,0.,0.));",
                        "#50 = CARTESIAN_POINT('',(12.,0.,0.));",
                    ),
                    (
                        "#51 = CARTESIAN_POINT('',(10.,0.,5.));",
                        &format!("#51 = CARTESIAN_POINT('',{top});"),
                    ),
                    ("#60 = CIRCLE('',#44,10.);", "#60 = CIRCLE('',#44,12.);"),
                    (
                        "#72 = CYLINDRICAL_SURFACE('',#44,10.);",
                        "#72 = TOROIDAL_SURFACE('',#44,10.,2.);",
                    ),
                ],
            );
            let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
            let b = &m.solids[0].brep;
            passes("torus at differing angles", b);
            assert_eq!((b.faces().len(), b.edges().len()), (3, 3), "{top}");
        }
    }

    #[test]
    fn a_seamless_torus_band_with_a_hole_and_offset_rims_reads() {
        // oracle: CR #2932 (review M2 round 1, finding 2): the torus band of the test above (major 10, minor 2,
        // from the outer equator at u = 0 to the tube top at u = 180 degrees) gets one closed hole, a 0.1 mm
        // circle in (u, v) about u = 90 degrees, tube angle 45 degrees, as a 48-segment polyline (2e-4 mm off
        // the torus), a single closed edge. The rims sit at different angles, so the face splits; the hole
        // stays a loop of its own.
        let hole = "#700 = CARTESIAN_POINT('',(-0.099998720751,11.4137755148,1.41421356237));\n\
#701 = CARTESIAN_POINT('',(-0.0990628106447,11.4045236796,1.42341297493));\n\
#702 = CARTESIAN_POINT('',(-0.096435559651,11.3953863422,1.43239590547));\n\
#703 = CARTESIAN_POINT('',(-0.0921658397057,11.3865235305,1.44101284066));\n\
#704 = CARTESIAN_POINT('',(-0.0863301371322,11.3780924814,1.44912329998));\n\
#705 = CARTESIAN_POINT('',(-0.0790309968551,11.3702445519,1.45659778228));\n\
#706 = CARTESIAN_POINT('',(-0.0703950689612,11.3631221387,1.46331935495));\n\
#707 = CARTESIAN_POINT('',(-0.0605708068818,11.3568556937,1.46918490068));\n\
#708 = CARTESIAN_POINT('',(-0.049725867969,11.3515609232,1.47410605303));\n\
#709 = CARTESIAN_POINT('',(-0.0380442667644,11.3473362548,1.47800986414));\n\
#710 = CARTESIAN_POINT('',(-0.0257233292919,11.3442606491,1.48083925473));\n\
#711 = CARTESIAN_POINT('',(-0.0129704937854,11.3423918238,1.48255329777));\n\
#712 = CARTESIAN_POINT('',(6.94482806808e-16,11.3417649447,1.48312738269));\n\
#713 = CARTESIAN_POINT('',(0.0129704937854,11.3423918238,1.48255329777));\n\
#714 = CARTESIAN_POINT('',(0.0257233292919,11.3442606491,1.48083925473));\n\
#715 = CARTESIAN_POINT('',(0.0380442667644,11.3473362548,1.47800986414));\n\
#716 = CARTESIAN_POINT('',(0.049725867969,11.3515609232,1.47410605303));\n\
#717 = CARTESIAN_POINT('',(0.0605708068818,11.3568556937,1.46918490068));\n\
#718 = CARTESIAN_POINT('',(0.0703950689612,11.3631221387,1.46331935495));\n\
#719 = CARTESIAN_POINT('',(0.0790309968551,11.3702445519,1.45659778228));\n\
#720 = CARTESIAN_POINT('',(0.0863301371322,11.3780924814,1.44912329998));\n\
#721 = CARTESIAN_POINT('',(0.0921658397057,11.3865235305,1.44101284066));\n\
#722 = CARTESIAN_POINT('',(0.096435559651,11.3953863422,1.43239590547));\n\
#723 = CARTESIAN_POINT('',(0.0990628106448,11.4045236796,1.42341297493));\n\
#724 = CARTESIAN_POINT('',(0.099998720751,11.4137755148,1.41421356237));\n\
#725 = CARTESIAN_POINT('',(0.0992231450387,11.4229820434,1.40495391484));\n\
#726 = CARTESIAN_POINT('',(0.0967452956664,11.4319865503,1.39579438671));\n\
#727 = CARTESIAN_POINT('',(0.0926038585223,11.4406380655,1.38689653293));\n\
#728 = CARTESIAN_POINT('',(0.0868665759948,11.448793759,1.37841998733));\n\
#729 = CARTESIAN_POINT('',(0.0796292875202,11.4563210465,1.37051920842));\n\
#730 = CARTESIAN_POINT('',(0.0710144326613,11.4630993882,1.36334018698));\n\
#731 = CARTESIAN_POINT('',(0.0611690350053,11.469021782,1.35701721714));\n\
#732 = CARTESIAN_POINT('',(0.0502621985064,11.473995966,1.35166983558));\n\
#733 = CARTESIAN_POINT('',(0.0384821604977,11.4779453547,1.34740003025));\n\
#734 = CARTESIAN_POINT('',(0.026032956982,11.4808097397,1.34428981312));\n\
#735 = CARTESIAN_POINT('',(0.0131307656377,11.48254579,1.3423992399));\n\
#736 = CARTESIAN_POINT('',(7.03138759671e-16,11.4831273827,1.34176494466));\n\
#737 = CARTESIAN_POINT('',(-0.0131307656377,11.48254579,1.3423992399));\n\
#738 = CARTESIAN_POINT('',(-0.026032956982,11.4808097397,1.34428981312));\n\
#739 = CARTESIAN_POINT('',(-0.0384821604977,11.4779453547,1.34740003025));\n\
#740 = CARTESIAN_POINT('',(-0.0502621985064,11.473995966,1.35166983558));\n\
#741 = CARTESIAN_POINT('',(-0.0611690350053,11.469021782,1.35701721714));\n\
#742 = CARTESIAN_POINT('',(-0.0710144326613,11.4630993882,1.36334018698));\n\
#743 = CARTESIAN_POINT('',(-0.0796292875202,11.4563210465,1.37051920842));\n\
#744 = CARTESIAN_POINT('',(-0.0868665759948,11.448793759,1.37841998733));\n\
#745 = CARTESIAN_POINT('',(-0.0926038585223,11.4406380655,1.38689653293));\n\
#746 = CARTESIAN_POINT('',(-0.0967452956664,11.4319865503,1.39579438671));\n\
#747 = CARTESIAN_POINT('',(-0.0992231450387,11.4229820434,1.40495391484));\n\
#748 = CARTESIAN_POINT('',(-0.099998720751,11.4137755148,1.41421356237));\n\
#690 = B_SPLINE_CURVE_WITH_KNOTS('',1,(#700,#701,#702,#703,#704,#705,#706,#707,#708,#709,#710,#711,#712,#713,#714,#715,#716,#717,#718,#719,#720,#721,#722,#723,#724,#725,#726,#727,#728,#729,#730,#731,#732,#733,#734,#735,#736,#737,#738,#739,#740,#741,#742,#743,#744,#745,#746,#747,#748),.POLYLINE_FORM.,.F.,.F.,(2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,2),(0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48),.UNSPECIFIED.);";
        let step = edited(
            seamless_cylinder_step(),
            &[
                (
                    "#41 = CARTESIAN_POINT('',(0.,0.,5.));",
                    "#41 = CARTESIAN_POINT('',(0.,0.,2.));",
                ),
                (
                    "#50 = CARTESIAN_POINT('',(10.,0.,0.));",
                    "#50 = CARTESIAN_POINT('',(12.,0.,0.));",
                ),
                (
                    "#51 = CARTESIAN_POINT('',(10.,0.,5.));",
                    "#51 = CARTESIAN_POINT('',(-10.,0.,2.));",
                ),
                ("#60 = CIRCLE('',#44,10.);", "#60 = CIRCLE('',#44,12.);"),
                (
                    "#72 = CYLINDRICAL_SURFACE('',#44,10.);",
                    "#72 = TOROIDAL_SURFACE('',#44,10.,2.);",
                ),
                (
                    "#120 = ADVANCED_FACE('',(#121,#124),#72,.T.);",
                    &format!(
                        "#120 = ADVANCED_FACE('',(#121,#124,#130),#72,.T.);\n{hole}\n\
#691 = VERTEX_POINT('',#700);\n#692 = EDGE_CURVE('',#691,#691,#690,.T.);\n\
#693 = ORIENTED_EDGE('',*,*,#692,.T.);\n#694 = EDGE_LOOP('',(#693));\n#130 = FACE_BOUND('',#694,.T.);"
                    ),
                ),
            ],
        );
        let file = part21::parse(step.as_bytes()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let mut s = solid_over(&g);
        s.plan_split(120).unwrap();
        s.face(120).unwrap();
        assert_eq!(s.inner_loops, 1);
    }

    #[test]
    fn a_torus_band_past_half_the_tube_reads() {
        // oracle: spec E3-06, "Seam-free analytic faces", the rims' direction; closed form: a torus band (major 10,
        // minor 2) from the tube angle 0 (the outer equator, radius 12 at z = 0) to 270 degrees (radius 10 at
        // z = -2), the `Outer` rim turning with the face, so its tube range is 3 pi / 2, past half of 2 pi. The face
        // read reversed (`.F.`, both rims the other way) is the same band, so the same range.
        for reversed in [false, true] {
            let mut edits = vec![
                (
                    "#41 = CARTESIAN_POINT('',(0.,0.,5.));",
                    "#41 = CARTESIAN_POINT('',(0.,0.,-2.));",
                ),
                (
                    "#50 = CARTESIAN_POINT('',(10.,0.,0.));",
                    "#50 = CARTESIAN_POINT('',(12.,0.,0.));",
                ),
                (
                    "#51 = CARTESIAN_POINT('',(10.,0.,5.));",
                    "#51 = CARTESIAN_POINT('',(10.,0.,-2.));",
                ),
                ("#60 = CIRCLE('',#44,10.);", "#60 = CIRCLE('',#44,12.);"),
                (
                    "#72 = CYLINDRICAL_SURFACE('',#44,10.);",
                    "#72 = TOROIDAL_SURFACE('',#44,10.,2.);",
                ),
            ];
            if reversed {
                edits.extend([
                    (
                        "#120 = ADVANCED_FACE('',(#121,#124),#72,.T.);",
                        "#120 = ADVANCED_FACE('',(#121,#124),#72,.F.);",
                    ),
                    (
                        "#123 = ORIENTED_EDGE('',*,*,#62,.T.);",
                        "#123 = ORIENTED_EDGE('',*,*,#62,.F.);",
                    ),
                    (
                        "#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                        "#126 = ORIENTED_EDGE('',*,*,#63,.T.);",
                    ),
                    (
                        "#103 = ORIENTED_EDGE('',*,*,#62,.F.);",
                        "#103 = ORIENTED_EDGE('',*,*,#62,.T.);",
                    ),
                    (
                        "#113 = ORIENTED_EDGE('',*,*,#63,.T.);",
                        "#113 = ORIENTED_EDGE('',*,*,#63,.F.);",
                    ),
                ]);
            }
            let step = edited(seamless_cylinder_step(), &edits);
            let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
            let b = &m.solids[0].brep;
            passes("torus band past half the tube", b);
            let mut seen = 0;
            for f in b.faces() {
                let s = b.surface(f.surface);
                if matches!(s.analytic(), Some(rumi_nurbs::Analytic::Torus { .. })) {
                    seen += 1;
                    let (_, (v0, v1)) = s.domains();
                    assert!(
                        (v1.value() - v0.value() - 1.5 * PI).abs()
                            <= KNOT_ROUND_OFF.param().value() * 1.5 * PI,
                        "reversed {reversed}: tube range {} to {}",
                        v0.value(),
                        v1.value()
                    );
                }
            }
            assert_eq!(seen, 1);
        }
    }

    /// `seamless_cylinder_step` with its top circle (edge #63) replaced by `n` equal arcs on the same circle,
    /// from the vertex #53 round: the cap's loop runs them forward, the cylinder's reversed, so the first arc
    /// of the cylinder's bound starts at #53.
    fn banded_cylinder_step(n: usize) -> String {
        let vertex = |k: usize| if k == 0 { 53 } else { 200 + k };
        let mut points = String::new();
        let mut edges = String::new();
        for k in 1..n {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            points += &format!(
                "#{} = CARTESIAN_POINT('',({:.12},{:.12},5.));\n#{} = VERTEX_POINT('',#{});\n",
                300 + k,
                10.0 * a.cos(),
                10.0 * a.sin(),
                200 + k,
                300 + k
            );
        }
        for k in 0..n {
            edges += &format!(
                "#{} = EDGE_CURVE('',#{},#{},#61,.T.);\n",
                400 + k,
                vertex(k),
                vertex((k + 1) % n)
            );
        }
        let oriented = |ks: Vec<usize>, sense: &str| {
            ks.into_iter()
                .map(|k| {
                    format!(
                        "#{} = ORIENTED_EDGE('',*,*,#{},{sense});\n",
                        500 + k,
                        400 + k
                    )
                })
                .collect::<String>()
        };
        let list = |ks: Vec<usize>| {
            ks.into_iter()
                .map(|k| format!("#{}", 500 + k))
                .collect::<Vec<_>>()
                .join(",")
        };
        let forward: Vec<usize> = (0..n).collect();
        let backward: Vec<usize> = (0..n).rev().collect();
        // The cylinder's bound uses the same oriented edges reversed, `.F.`, numbered apart from the cap's.
        let back_uses: String = backward
            .iter()
            .map(|k| format!("#{} = ORIENTED_EDGE('',*,*,#{},.F.);\n", 600 + k, 400 + k))
            .collect();
        let back_list = backward
            .iter()
            .map(|k| format!("#{}", 600 + k))
            .collect::<Vec<_>>()
            .join(",");
        edited(
            seamless_cylinder_step(),
            &[
                (
                    "#63 = EDGE_CURVE('',#53,#53,#61,.T.);",
                    &format!(
                        "{points}{edges}{}{back_uses}",
                        oriented(forward.clone(), ".T.")
                    ),
                ),
                (
                    "#112 = EDGE_LOOP('',(#113));",
                    &format!("#112 = EDGE_LOOP('',({}));", list(forward)),
                ),
                (
                    "#125 = EDGE_LOOP('',(#126));",
                    &format!("#125 = EDGE_LOOP('',({back_list}));"),
                ),
            ],
        )
    }

    #[test]
    fn seamless_band_of_arcs_beside_a_closed_circle_reads_with_no_seam() {
        // oracle: spec E3-06 as amended (plan #1569, #932), "The seamless band": 12 arcs summing to a full turn
        // beside a closed circle, no seam (ADR-0057 B). The solid has 3 faces and 13 edges (12 arcs, the
        // circle) and one turn: V - (E + 1) + F = 13 - 14 + 3 = 2.
        let m = read(
            banded_cylinder_step(12).as_bytes(),
            IMPORT_BOOLEAN,
            BrepChecks,
        )
        .unwrap();
        let b = &m.solids[0].brep;
        passes("seamless band", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 13));
    }

    #[test]
    fn seamless_band_beside_a_circle_at_another_angle_splits_the_circle_at_the_seam() {
        // oracle: spec E3-06 as amended (plan #1569, CR #1643), "The seamless band": the circle's vertex is 7
        // degrees from the first arc's start vertex (#53), so the seam at #53's angle splits the circle there.
        // The solid has 3 faces and 12 arcs + the circle's 2 halves = 14 edges, 14 vertices (the 12 arcs' starts,
        // the circle's own and the split point), and one turn (ADR-0057 B, `keep-splits`): V - (E + 1) + F = 14 - 15 + 3 = 2.
        let a = 7f64.to_radians();
        let step = edited(
            banded_cylinder_step(12),
            &[(
                "#50 = CARTESIAN_POINT('',(10.,0.,0.));",
                &format!(
                    "#50 = CARTESIAN_POINT('',({:.12},{:.12},0.));",
                    10.0 * a.cos(),
                    10.0 * a.sin()
                ),
            )],
        );
        let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let b = &m.solids[0].brep;
        passes("band beside a circle at another angle", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 14));
    }

    #[test]
    fn half_cylinder_strip_of_two_half_turn_arcs_reads() {
        // oracle: fixture fixtures/step/nist/nist_ctc_03_asme1_rc.stp (CTC 3 rc), face #293 on cylinder #125: a loop of two exact half-turn
        // arcs at two heights and two axial lines is a strip, not a full turn (plan #1569, CR #1641). Here
        // the half cylinder y >= 0 of radius 10 and height 5: 4 faces, 6 edges, 4 vertices, V - E + F = 2.
        let step = edited(
            seamless_cylinder_step(),
            &[
                (
                    "#16 = CLOSED_SHELL('',(#100,#110,#120));",
                    "#16 = CLOSED_SHELL('',(#100,#110,#120,#130));",
                ),
                (
                    "#62 = EDGE_CURVE('',#52,#52,#60,.T.);\n#63 = EDGE_CURVE('',#53,#53,#61,.T.);",
                    "#54 = CARTESIAN_POINT('',(-10.,0.,0.));\n#55 = CARTESIAN_POINT('',(-10.,0.,5.));\n\
#56 = VERTEX_POINT('',#54);\n#57 = VERTEX_POINT('',#55);\n\
#73 = AXIS2_PLACEMENT_3D('',#40,#74,#43);\n#74 = DIRECTION('',(0.,-1.,0.));\n#75 = PLANE('',#73);\n\
#80 = LINE('',#50,#81);\n#81 = VECTOR('',#82,1.);\n#82 = DIRECTION('',(0.,0.,1.));\n\
#83 = LINE('',#54,#81);\n#84 = DIRECTION('',(-1.,0.,0.));\n#85 = VECTOR('',#84,1.);\n\
#86 = LINE('',#50,#85);\n#87 = LINE('',#51,#85);\n\
#62 = EDGE_CURVE('',#52,#56,#60,.T.);\n#63 = EDGE_CURVE('',#53,#57,#61,.T.);\n\
#64 = EDGE_CURVE('',#52,#53,#80,.T.);\n#65 = EDGE_CURVE('',#56,#57,#83,.T.);\n\
#66 = EDGE_CURVE('',#52,#56,#86,.T.);\n#67 = EDGE_CURVE('',#53,#57,#87,.T.);",
                ),
                (
                    "#102 = EDGE_LOOP('',(#103));",
                    "#102 = EDGE_LOOP('',(#103,#104));",
                ),
                (
                    "#103 = ORIENTED_EDGE('',*,*,#62,.F.);",
                    "#103 = ORIENTED_EDGE('',*,*,#66,.T.);\n#104 = ORIENTED_EDGE('',*,*,#62,.F.);",
                ),
                (
                    "#112 = EDGE_LOOP('',(#113));",
                    "#112 = EDGE_LOOP('',(#113,#114));",
                ),
                (
                    "#113 = ORIENTED_EDGE('',*,*,#63,.T.);",
                    "#113 = ORIENTED_EDGE('',*,*,#63,.T.);\n#114 = ORIENTED_EDGE('',*,*,#67,.F.);",
                ),
                ("(#121,#124),#72", "(#121),#72"),
                (
                    "#122 = EDGE_LOOP('',(#123));",
                    "#122 = EDGE_LOOP('',(#123,#127,#128,#129));",
                ),
                (
                    "#123 = ORIENTED_EDGE('',*,*,#62,.T.);",
                    "#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n#127 = ORIENTED_EDGE('',*,*,#65,.T.);\n\
#128 = ORIENTED_EDGE('',*,*,#63,.F.);\n#129 = ORIENTED_EDGE('',*,*,#64,.F.);",
                ),
                (
                    "#124 = FACE_BOUND('',#125,.T.);\n#125 = EDGE_LOOP('',(#126));\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                    "#130 = ADVANCED_FACE('',(#131),#75,.T.);\n#131 = FACE_BOUND('',#132,.T.);\n\
#132 = EDGE_LOOP('',(#133,#134,#135,#136));\n#133 = ORIENTED_EDGE('',*,*,#66,.F.);\n\
#134 = ORIENTED_EDGE('',*,*,#64,.T.);\n#135 = ORIENTED_EDGE('',*,*,#67,.T.);\n\
#136 = ORIENTED_EDGE('',*,*,#65,.F.);",
                ),
            ],
        );
        let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let b = &m.solids[0].brep;
        passes("half cylinder", b);
        assert_eq!((b.faces().len(), b.edges().len()), (4, 6));
    }

    /// `band_beside_circle` on the cylinder #72 of `step`, bounds #121 then #124.
    fn band_guard(step: &str) -> bool {
        let file = part21::parse(step.as_bytes()).unwrap();
        let g = Geometry::new(&file).unwrap();
        let mut s = solid_over(&g);
        let q = g.quadric(72).unwrap();
        let bounds = vec![s.bound(121).unwrap(), s.bound(124).unwrap()];
        s.band_beside_circle(72, &q, &bounds).unwrap().is_some()
    }

    #[test]
    fn band_guard_leaves_a_seamed_bound_beside_a_closed_circle() {
        // oracle: spec E3-06, "The seamless band" (plan #1569, #1647): a bound that runs an edge twice (a
        // seam, circle, circle reversed, seam) is a seamed wall, not a band of arcs; its closed edges
        // are not a sweep of a turn each.
        let step = edited(
            seamless_cylinder_step(),
            &[
                (
                    "#62 = EDGE_CURVE('',#52,#52,#60,.T.);",
                    "#62 = EDGE_CURVE('',#52,#52,#60,.T.);\n#64 = EDGE_CURVE('',#52,#53,#65,.T.);\n\
#65 = LINE('',#50,#66);\n#66 = VECTOR('',#42,1.);",
                ),
                (
                    "#122 = EDGE_LOOP('',(#123));",
                    "#122 = EDGE_LOOP('',(#123,#127,#128,#129));",
                ),
                (
                    "#123 = ORIENTED_EDGE('',*,*,#62,.T.);",
                    "#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n#127 = ORIENTED_EDGE('',*,*,#64,.T.);\n\
#128 = ORIENTED_EDGE('',*,*,#63,.F.);\n#129 = ORIENTED_EDGE('',*,*,#64,.F.);",
                ),
            ],
        );
        assert!(!band_guard(&step));
    }

    #[test]
    fn band_guard_leaves_a_hole_that_is_not_a_circle_about_the_axis() {
        // oracle: plan #1569 item #1647 (spec E3-06's band bullet does not say "about the axis"): the lone
        // closed edge of a band is the circle about the axis; a closed hole of radius 2 centred off the axis is a hole in a wall.
        let step = edited(
            banded_cylinder_step(12),
            &[
                (
                    "#60 = CIRCLE('',#44,10.);",
                    "#60 = CIRCLE('',#46,2.);\n#46 = AXIS2_PLACEMENT_3D('',#47,#42,#43);\n\
#47 = CARTESIAN_POINT('',(5.,0.,0.));",
                ),
                (
                    "#50 = CARTESIAN_POINT('',(10.,0.,0.));",
                    "#50 = CARTESIAN_POINT('',(7.,0.,0.));",
                ),
            ],
        );
        assert!(!band_guard(&step));
    }

    #[test]
    fn band_guard_still_takes_a_band_of_arcs_beside_the_axial_circle() {
        // oracle: spec E3-06, "The seamless band" (#932): 12 arcs of a full turn beside the circle about the axis.
        assert!(band_guard(&banded_cylinder_step(12)));
    }

    #[test]
    fn seamless_band_without_a_circle_beside_it_is_unsupported_naming_its_surface() {
        // oracle: spec E3-06 as amended (#932), "The seamless band": a bound of arcs with no closed circle beside
        // it is `Unsupported` with the surface's id, not read with u0 = 0.
        let step = edited(
            banded_cylinder_step(12),
            &[("(#121,#124),#72", "(#124),#72")],
        );
        let e = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id: 72 } if entity == "CYLINDRICAL_SURFACE"),
            "{e:?}"
        );
    }

    #[test]
    fn the_swapped_plane_face_is_caught() {
        // oracle: fixture plan #1994's `seed.py` (NIST FTC 11's plane face #115 given cylinder #72); spec E3-06,
        // "The surface swap": refused, naming the `ADVANCED_FACE`, not the surface.
        let bytes = std::fs::read(format!(
            "{}/../../fixtures/step/defects/surface_swap.step",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let e = read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id: 115 } if entity == "ADVANCED_FACE"),
            "{e:?}"
        );
    }

    #[test]
    fn seamless_face_with_one_bound_is_unsupported_naming_its_surface() {
        // oracle: spec E3-06 Errors table: `id` is the entity's instance number, here the CYLINDRICAL_SURFACE #72
        // and not its face #120. One closed circle is not the two-circle form the seam rule covers.
        let step = seamless_cylinder_step().replace("(#121,#124),#72", "(#121),#72");
        let e = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id: 72 } if entity == "CYLINDRICAL_SURFACE"),
            "{e:?}"
        );
    }

    /// `fixtures/step/apex.step` (a cone of height 10 and base radius 5, apex at the origin) with `edit` applied.
    fn apex_step(edit: impl Fn(String) -> String) -> StepModel {
        let path = format!(
            "{}/../../fixtures/step/apex.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = edit(std::fs::read_to_string(path).unwrap());
        read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"))
    }

    fn assert_apex_cone(m: &StepModel) {
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("apex cone", b);
        assert_eq!(b.faces().len(), 2);
        let (lo, hi) = bbox(b);
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(
            lo[2].abs() <= tol && (hi[2] - 10.0).abs() <= tol,
            "{lo:?} {hi:?}"
        );
    }

    #[test]
    fn cone_with_radius_zero_reads_to_its_apex() {
        // oracle: fixture apex.step (Gmsh occ addCone(0,0,0, 0,0,10, 0, 5), plan #1569 O2): a CONICAL_SURFACE of
        // radius 0 whose face holds the rim, a seam to the apex vertex and the seam back (spec E3-06, "The apex cone").
        assert_apex_cone(&apex_step(|t| t));
    }

    #[test]
    fn cone_with_radius_of_minus_29_picometres_reads_as_zero() {
        // oracle: spec E3-06, "The apex cone": |r| <= COINCIDENT is read as 0 (STC 7's -2.9e-11 mm, about 29 femtometres;
        // the test name's "picometres" is wrong, and renaming it is ADR-0011's).
        assert_apex_cone(&apex_step(|t| {
            let u = t.replace(
                "CONICAL_SURFACE('',#32,0.,",
                "CONICAL_SURFACE('',#32,-2.9E-11,",
            );
            assert_ne!(u, t);
            u
        }));
    }

    #[test]
    fn cone_of_positive_radius_closed_by_a_vertex_loop_at_the_apex_reads() {
        // oracle: spec E3-06, "The apex cone": a positive placement radius (5 mm at z = 10, half angle atan(0.5), so
        // the apex is at the origin) whose face holds the rim and a VERTEX_LOOP at the apex, with no seam edge.
        // Each target must be present, so a drifted fixture fails here instead of passing on the seam form.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        assert_apex_cone(&apex_step(|t| {
            let t = swap(
                &t,
                "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#33 = CARTESIAN_POINT('',(0.,0.,10.));",
            );
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,",
                "CONICAL_SURFACE('',#32,5.,",
            );
            let t = swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))");
            swap(
                &t,
                "ADVANCED_FACE('',(#18),#31,.T.);",
                "ADVANCED_FACE('',(#18,#90),#31,.T.);\n#90 = FACE_BOUND('',#91,.T.);\n#91 = VERTEX_LOOP('',#56);",
            )
        }));
    }

    #[test]
    fn an_apex_vertex_1e_5_mm_off_the_axis_reads_at_its_apex() {
        // closed-form: the vertex-loop apex cone (placement r = 5 at z = 10) with apex vertex #57 moved from the origin
        // to (1e-5, 1e-5, 0), 1.4e-5 mm off the axis: within the vertex's import tolerance (1e-3 mm) and beyond
        // COINCIDENT (1e-6 mm), so the cone is reframed at its apex, has one pole row and the loop one Singular trim.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let m = apex_step(|t| {
            let t = swap(
                &t,
                "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#33 = CARTESIAN_POINT('',(0.,0.,10.));",
            );
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,",
                "CONICAL_SURFACE('',#32,5.,",
            );
            let t = swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))");
            let t = swap(
                &t,
                "#57 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#57 = CARTESIAN_POINT('',(1.E-5,1.E-5,0.));",
            );
            swap(
                &t,
                "ADVANCED_FACE('',(#18),#31,.T.);",
                "ADVANCED_FACE('',(#18,#90),#31,.T.);\n#90 = FACE_BOUND('',#91,.T.);\n#91 = VERTEX_LOOP('',#56);",
            )
        });
        let b = &m.solids[0].brep;
        passes("apex moved", b);
        let rows: usize = b
            .faces()
            .iter()
            .map(|f| b.surface(f.surface).poles().len())
            .sum();
        assert_eq!(rows, 1);
        let singular = b
            .trims()
            .iter()
            .filter(|t| t.kind == rumi_brep::TrimKind::Singular)
            .count();
        assert_eq!(singular, 1);
    }

    #[test]
    fn apex_cone_whose_rim_vertex_is_off_the_reference_direction_reads_with_a_split_rim() {
        // oracle: reference OCCT through Gmsh `occ importShapes` on this file: 3 non-degenerate edges (the rim as two
        // halves, split where the cone's reference direction meets it, and the generator seam), of which the reader
        // gives the two halves and the seam is a turn (ADR-0057 section B). CTC 1 rd's cone
        // #370 is this form: its rim vertex is a half turn from the cone's reference direction.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let m = apex_step(|t| {
            let t = swap(
                &t,
                "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#33 = CARTESIAN_POINT('',(0.,0.,10.));",
            );
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,",
                "CONICAL_SURFACE('',#32,5.,",
            );
            let t = swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))");
            let t = swap(
                &t,
                "#35 = DIRECTION('',(1.,0.,-0.));",
                "#35 = DIRECTION('',(-1.,0.,0.));",
            );
            swap(
                &t,
                "ADVANCED_FACE('',(#18),#31,.T.);",
                "ADVANCED_FACE('',(#18,#90),#31,.T.);\n#90 = FACE_BOUND('',#91,.T.);\n#91 = VERTEX_LOOP('',#56);",
            )
        });
        let b = &m.solids[0].brep;
        passes("apex cone, rim split", b);
        assert_eq!((b.faces().len(), b.edges().len()), (2, 2));
    }

    #[test]
    fn apex_cone_with_a_split_rim_has_the_lateral_area_of_a_cone() {
        // oracle: closed form. The cone of the test above (apex at the origin, height 10, base radius 5, rim vertex
        // a half turn from the reference direction) has area pi r (sqrt(r^2 + h^2) + r) with its base, and its
        // centroid at z = 3h/4 = 7.5. A rim whose halves ran below the surface's u range (CTC 1 rd's cones
        // #370 and #372) went out and back along one half, so the lateral face had no area.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let m = apex_step(|t| {
            let t = swap(
                &t,
                "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#33 = CARTESIAN_POINT('',(0.,0.,10.));",
            );
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,",
                "CONICAL_SURFACE('',#32,5.,",
            );
            let t = swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))");
            let t = swap(
                &t,
                "#35 = DIRECTION('',(1.,0.,-0.));",
                "#35 = DIRECTION('',(-1.,0.,0.));",
            );
            swap(
                &t,
                "ADVANCED_FACE('',(#18),#31,.T.);",
                "ADVANCED_FACE('',(#18,#90),#31,.T.);\n#90 = FACE_BOUND('',#91,.T.);\n#91 = VERTEX_LOOP('',#56);",
            )
        });
        let b = &m.solids[0].brep;
        let got = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap()).unwrap();
        let rel = rumi_core::tolerance::MASS_OCCT_BSPLINE_REL.ratio().value();
        let area = PI * 5.0 * ((5.0f64 * 5.0 + 10.0 * 10.0).sqrt() + 5.0);
        assert!(
            (got.area.value() - area).abs() <= rel * area,
            "area {} against {area}",
            got.area.value()
        );
        assert!(
            (got.centroid.z.value() - 7.5).abs() <= rel * 7.5,
            "centroid z {} against 7.5",
            got.centroid.z.value()
        );
    }

    #[test]
    fn cone_face_bounded_by_a_circle_off_its_axis_gets_no_apex() {
        // oracle: property. The rim-alone cone of the test below with the cone placed 3 mm off the circle's centre: the
        // one closed edge is no rim about the axis, so it closes at no apex and the face is refused, as before the
        // apex rule (review M3 r1, finding 9).
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let text = std::fs::read_to_string(format!(
            "{}/../../fixtures/step/apex.step",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let t = swap(
            &text,
            "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
            "#33 = CARTESIAN_POINT('',(3.,0.,10.));",
        );
        let t = swap(
            &t,
            "CONICAL_SURFACE('',#32,0.,",
            "CONICAL_SURFACE('',#32,5.,",
        );
        let t = swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))");
        let e = read(t.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(matches!(e, Error::Unsupported { .. }), "{e:?}");
    }

    #[test]
    fn cone_face_bounded_by_its_rim_alone_reads_to_its_implicit_apex() {
        // oracle: closed form. apex.step re-cut as NIST FTC 7 rd's face #6710 is: a cone of positive placement radius
        // (5 mm at z = 10, apex at the origin) whose face holds the rim and neither a seam nor a VERTEX_LOOP, the apex
        // implicit. Area pi r (sqrt(r^2 + h^2) + r) = pi 5 (sqrt(125) + 5), as the test above.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let m = apex_step(|t| {
            let t = swap(
                &t,
                "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#33 = CARTESIAN_POINT('',(0.,0.,10.));",
            );
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,",
                "CONICAL_SURFACE('',#32,5.,",
            );
            swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))")
        });
        assert_apex_cone(&m);
        let b = &m.solids[0].brep;
        let got = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap()).unwrap();
        let rel = rumi_core::tolerance::MASS_OCCT_BSPLINE_REL.ratio().value();
        let area = PI * 5.0 * ((5.0f64 * 5.0 + 10.0 * 10.0).sqrt() + 5.0);
        assert!(
            (got.area.value() - area).abs() <= rel * area,
            "area {} against {area}",
            got.area.value()
        );
    }

    #[test]
    fn sphere_cap_bounded_by_its_rim_alone_reads_to_its_implicit_pole() {
        // oracle: closed form. apex.step re-cut as NIST FTC 6 rd's sphere faces #304, #351 and #353 are: a sphere
        // (centre (0, 0, 20), radius sqrt(125), so the plane z = 10 cuts it in apex.step's rim of radius 5) whose face
        // holds that rim alone, no seam and no VERTEX_LOOP, the south pole implicit. The solid is the cap below the
        // plane: volume pi h^2 (3 R - h) / 3 and area 2 pi R h + pi 25, h = R - 10.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let m = apex_step(|t| {
            let t = swap(
                &t,
                "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#33 = CARTESIAN_POINT('',(0.,0.,20.));",
            );
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,0.463647609001)",
                "SPHERICAL_SURFACE('',#32,11.1803398875)",
            );
            swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))")
        });
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("sphere cap", b);
        assert_eq!(b.faces().len(), 2);
        let got = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap()).unwrap();
        let rel = rumi_core::tolerance::MASS_OCCT_BSPLINE_REL.ratio().value();
        let r = 125.0f64.sqrt();
        let h = r - 10.0;
        let volume = PI * h * h * (3.0 * r - h) / 3.0;
        let area = 2.0 * PI * r * h + PI * 25.0;
        assert!(
            (got.volume.value() - volume).abs() <= rel * volume,
            "volume {} against {volume}",
            got.volume.value()
        );
        assert!(
            (got.area.value() - area).abs() <= rel * area,
            "area {} against {area}",
            got.area.value()
        );
    }

    #[test]
    fn hemisphere_bounded_by_its_equator_alone_reads_its_seam_on_the_edge() {
        // oracle: closed form. The cap test's re-cut with the sphere centred on the rim's plane (centre (0, 0, 10),
        // radius 5): a hemisphere whose face holds its equator alone, as NIST STC 6 e3's face #1954. It
        // reads as a cap (`cap_face`): two loops, the equator's lifted trims and one `Singular` trim along the pole
        // row, with no seam and no meridian halves. Volume 2 pi R^3 / 3, area 3 pi R^2.
        let swap = |t: &str, from: &str, to: &str| {
            assert!(t.contains(from), "apex.step lacks {from:?}");
            t.replace(from, to)
        };
        let m = apex_step(|t| {
            let t = swap(
                &t,
                "#33 = CARTESIAN_POINT('',(0.,0.,0.));",
                "#33 = CARTESIAN_POINT('',(0.,0.,10.));",
            );
            let t = swap(
                &t,
                "CONICAL_SURFACE('',#32,0.,0.463647609001)",
                "SPHERICAL_SURFACE('',#32,5.)",
            );
            swap(&t, "EDGE_LOOP('',(#20,#54,#77))", "EDGE_LOOP('',(#20))")
        });
        assert_eq!(m.solids.len(), 1);
        let b = &m.solids[0].brep;
        passes("hemisphere", b);
        let got = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap()).unwrap();
        let rel = rumi_core::tolerance::MASS_OCCT_BSPLINE_REL.ratio().value();
        let volume = 2.0 * PI * 125.0 / 3.0;
        let area = 3.0 * PI * 25.0;
        assert!(
            (got.volume.value() - volume).abs() <= rel * volume,
            "volume {} against {volume}",
            got.volume.value()
        );
        assert!(
            (got.area.value() - area).abs() <= rel * area,
            "area {} against {area}",
            got.area.value()
        );
    }

    /// A half cone (apex at the origin, height 10, rim radius 5, `y >= 0`) in the corpus form of CTC 2 e2's face
    /// #2513: a radius-0 cone face bounded by two generator `LINE`s from the apex vertex to the rim and a half-circle
    /// rim arc (no `SEAM_CURVE`, no pcurves), closed by the base half-disk and the triangle in the plane `y = 0`.
    const HALF_CONE: &str = "ISO-10303-21;
HEADER;
FILE_DESCRIPTION((''),'2;1');
FILE_NAME('','',(''),(''),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1 = MANIFOLD_SOLID_BREP('',#2);
#2 = CLOSED_SHELL('',(#10,#20,#30));
#10 = ADVANCED_FACE('',(#11),#100,.T.);
#11 = FACE_OUTER_BOUND('',#12,.T.);
#12 = EDGE_LOOP('',(#13,#14,#15));
#13 = ORIENTED_EDGE('',*,*,#40,.T.);
#14 = ORIENTED_EDGE('',*,*,#42,.T.);
#15 = ORIENTED_EDGE('',*,*,#41,.F.);
#20 = ADVANCED_FACE('',(#21),#110,.T.);
#21 = FACE_OUTER_BOUND('',#22,.T.);
#22 = EDGE_LOOP('',(#23,#24));
#23 = ORIENTED_EDGE('',*,*,#42,.T.);
#24 = ORIENTED_EDGE('',*,*,#43,.F.);
#30 = ADVANCED_FACE('',(#31),#120,.T.);
#31 = FACE_OUTER_BOUND('',#32,.T.);
#32 = EDGE_LOOP('',(#33,#34,#35));
#33 = ORIENTED_EDGE('',*,*,#40,.T.);
#34 = ORIENTED_EDGE('',*,*,#43,.T.);
#35 = ORIENTED_EDGE('',*,*,#41,.F.);
#40 = EDGE_CURVE('',#50,#51,#60,.T.);
#41 = EDGE_CURVE('',#50,#52,#61,.T.);
#42 = EDGE_CURVE('',#51,#52,#62,.T.);
#43 = EDGE_CURVE('',#51,#52,#63,.T.);
#50 = VERTEX_POINT('',#70);
#51 = VERTEX_POINT('',#71);
#52 = VERTEX_POINT('',#72);
#60 = LINE('',#70,#80);
#61 = LINE('',#70,#81);
#62 = CIRCLE('',#90,5.);
#63 = LINE('',#71,#82);
#70 = CARTESIAN_POINT('',(0.,0.,0.));
#71 = CARTESIAN_POINT('',(5.,0.,10.));
#72 = CARTESIAN_POINT('',(-5.,0.,10.));
#73 = CARTESIAN_POINT('',(0.,0.,10.));
#80 = VECTOR('',#83,11.180339887);
#81 = VECTOR('',#84,11.180339887);
#82 = VECTOR('',#85,10.);
#83 = DIRECTION('',(0.4472135955,0.,0.894427191));
#84 = DIRECTION('',(-0.4472135955,0.,0.894427191));
#85 = DIRECTION('',(-1.,0.,0.));
#90 = AXIS2_PLACEMENT_3D('',#73,#91,#92);
#91 = DIRECTION('',(0.,0.,1.));
#92 = DIRECTION('',(1.,0.,0.));
#100 = CONICAL_SURFACE('',#101,0.,0.463647609001);
#101 = AXIS2_PLACEMENT_3D('',#70,#91,#92);
#110 = PLANE('',#111);
#111 = AXIS2_PLACEMENT_3D('',#73,#91,#92);
#120 = PLANE('',#121);
#121 = AXIS2_PLACEMENT_3D('',#70,#122,#92);
#122 = DIRECTION('',(0.,-1.,0.));
#130 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#134)) GLOBAL_UNIT_ASSIGNED_CONTEXT((#131,#132,#133)) REPRESENTATION_CONTEXT('','') );
#131 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );
#132 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );
#133 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );
#134 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#131,'distance_accuracy_value','');
#140 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#1,#90),#130);
#141 = SHAPE_DEFINITION_REPRESENTATION(#142,#140);
#142 = PRODUCT_DEFINITION_SHAPE('','',#143);
#143 = PRODUCT_DEFINITION('design','',#144,#147);
#144 = PRODUCT_DEFINITION_FORMATION('','',#145);
#145 = PRODUCT('half','half','',(#146));
#146 = PRODUCT_CONTEXT('',#148,'mechanical');
#147 = PRODUCT_DEFINITION_CONTEXT('part definition',#148,'design');
#148 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
ENDSEC;
END-ISO-10303-21;
";

    #[test]
    fn an_off_surface_arc_widens_to_its_gap_whatever_the_declared_value() {
        // oracle: closed form. HALF_CONE's rim is replaced by a half ellipse with semi-axes 5 (through the two
        // rim vertices) and 5.005 mm: at its crest the rim is 5e-3 mm outside the cone's radius 5. The rim is
        // lifted onto the unbounded cone (ADR-0047), so its gap is the crest's perpendicular distance to it,
        // 5e-3 * cos(atan(0.5)) = 4.472e-3 mm. An ellipse is no circle about the axis, so the rim is lifted, not
        // an analytic circle. Declared 1e-2 mm (the ceiling)
        // it reads and the edge widens to that gap (ADR-0027); declared 1e-3 mm it reads the same, since `read`
        // refuses on no gap size (ADR-0045).
        let off = |u: &str| {
            let t = HALF_CONE.to_string();
            assert!(t.contains("#62 = CIRCLE('',#90,5.);"));
            assert!(t.contains("LENGTH_MEASURE(1.E-07)"));
            t.replacen(
                "#62 = CIRCLE('',#90,5.);",
                "#62 = ELLIPSE('',#90,5.,5.005);",
                1,
            )
            .replacen("LENGTH_MEASURE(1.E-07)", &format!("LENGTH_MEASURE({u})"), 1)
        };
        let m = read(off("1.E-02").as_bytes(), IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("reads within the declared 1e-2 mm: {e:?}"));
        let widest = m.solids[0]
            .brep
            .edges()
            .iter()
            .map(|e| e.tolerance.length().value())
            .fold(0.0, f64::max);
        let gap = 4.472e-3;
        assert!(
            (widest - gap).abs() <= rumi_core::tolerance::COINCIDENT.length().value(),
            "the rim widens to its {gap} mm gap, got {widest}"
        );
        let m = read(off("1.E-03").as_bytes(), IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("reads past the declared 1e-3 mm: {e:?}"));
        let widest = m.solids[0]
            .brep
            .edges()
            .iter()
            .map(|e| e.tolerance.length().value())
            .fold(0.0, f64::max);
        assert!(
            (widest - gap).abs() <= rumi_core::tolerance::COINCIDENT.length().value(),
            "the rim widens to its {gap} mm gap, got {widest}"
        );
    }

    #[test]
    fn half_turn_apex_cone_face_bounded_by_two_generators_reads() {
        // oracle: closed form. Half cone, apex 0, height 10, rim radius 5, slant sqrt(125): area = half the lateral
        // area (pi/2 * 5 * sqrt(125)) + half the base disk (pi/2 * 25) + the triangle (1/2 * 10 * 10).
        // Red before #1607: `PcurveFit` with a gap equal to the generator's length (the apex sample's arbitrary `u`).
        let m = read(HALF_CONE.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("{e}"));
        let b = &m.solids[0].brep;
        passes("half cone", b);
        assert_eq!(b.faces().len(), 3);
        let area = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap())
            .unwrap()
            .area
            .value();
        let want = std::f64::consts::FRAC_PI_2 * (5.0 * 125.0_f64.sqrt() + 25.0) + 50.0;
        let rel = rumi_core::tolerance::MASS_OCCT_BSPLINE_REL.ratio().value();
        assert!((area - want).abs() <= rel * want, "{area} vs {want}");
    }

    #[test]
    fn half_turn_cone_placed_off_its_apex_reads() {
        const ALPHA: f64 = 0.3;
        // oracle: closed form. HALF_CONE re-cut as NIST CTC 5 rd's face #4932 is: a wide cone (apex (0, 0, 7), rim
        // radius 5 at z = 10, so tan(semi-angle) = 5/3) placed 1.5 mm above its apex with radius 2.5 and its
        // reference direction -x, so the rim half circle runs `u` from pi to 2 pi; the solid lies outside the cone
        // (every face and bound reversed, as the file's cone face is), and all of it is turned about the axis by
        // ALPHA so the generator at `u = pi` is a rounding off it. A half-cone solid has 3 faces and 4 edges (two
        // generators, the rim, the base diameter). Red before #1680: `LoopNotClosed`, gap 2 pi * 5 mm (the pcurve
        // of the generator after the apex left from `u = 0`, a period off the vertex at pi).
        let swap = |t: String, from: &str, to: &str| {
            assert!(t.contains(from), "{from}");
            t.replacen(from, to, 1)
        };
        let t = HALF_CONE.to_string();
        // Turned about the axis by ALPHA, so the generator at `u = pi` is a rounding off it, as in the file.
        let (sn, cs) = ALPHA.sin_cos();
        let (h, k) = (0.857492926_f64, 0.514495756);
        let t = swap(
            t,
            "#70 = CARTESIAN_POINT('',(0.,0.,0.));",
            "#70 = CARTESIAN_POINT('',(0.,0.,7.));\n#74 = CARTESIAN_POINT('',(0.,0.,8.5));",
        );
        let t = swap(
            t,
            "#71 = CARTESIAN_POINT('',(5.,0.,10.));",
            &format!("#71 = CARTESIAN_POINT('',({},{},10.));", 5. * cs, 5. * sn),
        );
        let t = swap(
            t,
            "#72 = CARTESIAN_POINT('',(-5.,0.,10.));",
            &format!("#72 = CARTESIAN_POINT('',({},{},10.));", -5. * cs, -5. * sn),
        );
        let t = swap(
            t,
            "#80 = VECTOR('',#83,11.180339887);",
            "#80 = VECTOR('',#83,5.830951895);",
        );
        let t = swap(
            t,
            "#81 = VECTOR('',#84,11.180339887);",
            "#81 = VECTOR('',#84,5.830951895);",
        );
        let t = swap(
            t,
            "#83 = DIRECTION('',(0.4472135955,0.,0.894427191));",
            &format!("#83 = DIRECTION('',({},{},{k}));", h * cs, h * sn),
        );
        let t = swap(
            t,
            "#84 = DIRECTION('',(-0.4472135955,0.,0.894427191));",
            &format!("#84 = DIRECTION('',({},{},{k}));", -h * cs, -h * sn),
        );
        let t = swap(
            t,
            "#85 = DIRECTION('',(-1.,0.,0.));",
            &format!("#85 = DIRECTION('',({},{},0.));", -cs, -sn),
        );
        let t = swap(
            t,
            "#92 = DIRECTION('',(1.,0.,0.));",
            &format!(
                "#92 = DIRECTION('',({cs},{sn},0.));\n#93 = DIRECTION('',({},{},0.));",
                -cs, -sn
            ),
        );
        let t = swap(
            t,
            "#122 = DIRECTION('',(0.,-1.,0.));",
            &format!("#122 = DIRECTION('',({sn},{},0.));", -cs),
        );
        let t = swap(
            t,
            "#100 = CONICAL_SURFACE('',#101,0.,0.463647609001);",
            "#100 = CONICAL_SURFACE('',#101,2.5,1.030376827);",
        );
        let t = swap(
            t,
            "#101 = AXIS2_PLACEMENT_3D('',#70,#91,#92);",
            "#101 = AXIS2_PLACEMENT_3D('',#74,#91,#93);",
        );
        let t = swap(
            t,
            "#13 = ORIENTED_EDGE('',*,*,#40,.T.);\n#14 = ORIENTED_EDGE('',*,*,#42,.T.);\n#15 = ORIENTED_EDGE('',*,*,#41,.F.);",
            "#13 = ORIENTED_EDGE('',*,*,#42,.T.);\n#14 = ORIENTED_EDGE('',*,*,#41,.F.);\n#15 = ORIENTED_EDGE('',*,*,#40,.T.);",
        );
        let t = swap(
            t,
            "#11 = FACE_OUTER_BOUND('',#12,.T.);",
            "#11 = FACE_OUTER_BOUND('',#12,.F.);",
        );
        let t = swap(
            t,
            "#21 = FACE_OUTER_BOUND('',#22,.T.);",
            "#21 = FACE_OUTER_BOUND('',#22,.F.);",
        );
        let t = swap(
            t,
            "#31 = FACE_OUTER_BOUND('',#32,.T.);",
            "#31 = FACE_OUTER_BOUND('',#32,.F.);",
        );
        let t = swap(
            t,
            "#10 = ADVANCED_FACE('',(#11),#100,.T.);",
            "#10 = ADVANCED_FACE('',(#11),#100,.F.);",
        );
        let t = swap(
            t,
            "#20 = ADVANCED_FACE('',(#21),#110,.T.);",
            "#20 = ADVANCED_FACE('',(#21),#110,.F.);",
        );
        let t = swap(
            t,
            "#30 = ADVANCED_FACE('',(#31),#120,.T.);",
            "#30 = ADVANCED_FACE('',(#31),#120,.F.);",
        );
        let m = read(t.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e:?}"));
        let b = &m.solids[0].brep;
        passes("half cone off apex", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 4));
    }

    fn shell_faces(text: &str) -> (File, u64) {
        let file = part21::parse(text.as_bytes()).unwrap();
        let shell = file
            .instances
            .iter()
            .find(|i| i.parts.iter().any(|p| p.name == "CLOSED_SHELL"))
            .unwrap()
            .id;
        (file, shell)
    }

    fn repair_of(file: &File, shell: u64) -> Vec<u64> {
        let g = Geometry::new(file).unwrap();
        let ix = g.instances();
        let faces = references(
            shell,
            "CLOSED_SHELL",
            entity(ix, shell, "CLOSED_SHELL").unwrap(),
            1,
        )
        .unwrap();
        edge_use_repair(ix, &faces).unwrap()
    }

    #[test]
    fn boss_shell_repair_reverses_the_concave_fillet_loop() {
        // oracle: spec ISO 10303-42 / E3-06, each edge of a closed shell is used once in each direction; CR
        // #1389's count from the file: loop #170 (bound #169) runs the same way as its neighbours over
        // EDGE_CURVE #21 and #196.
        let path = format!(
            "{}/../../fixtures/step/boss.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let (file, shell) = shell_faces(&text);
        assert_eq!(repair_of(&file, shell), vec![169]);
    }

    #[test]
    fn edge_use_repair_leaves_an_ambiguous_shell_refused() {
        // oracle: spec E3-06 as CR #1389 decides it. The triplet's first cylinder face with one circle's use
        // flipped (as `loop_not_closed_is_reported`): one edge used the same way twice does not say which
        // of its two loops is wrong (flipping the plane's circle or the cylinder's loop), so nothing is reversed and the
        // build refuses the loop with its typed error.
        let path = format!(
            "{}/../../fixtures/step/triplet.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let from = "#118 = ORIENTED_EDGE('',*,*,#87,.T.);";
        assert!(text.contains(from));
        let text = text.replace(from, "#118 = ORIENTED_EDGE('',*,*,#87,.F.);");
        let (file, shell) = shell_faces(&text);
        assert_eq!(repair_of(&file, shell), Vec::<u64>::new());
        let e = read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(matches!(e, Error::LoopNotClosed { face: 115, .. }), "{e:?}");
    }

    #[test]
    fn read_reports_the_boss_reversed_loop() {
        // oracle: CR #1389's count from the file: FACE_BOUND #169 (loop #170) of the concave fillet face #168.
        let m = read_fixture("boss");
        assert_eq!(m.solids[0].reversed_loops, vec![169]);
    }

    #[test]
    fn boss_reads_and_validates() {
        // oracle: spec E3-06, a trim's pcurve lies on its edge within the import tolerance; reference OCCT
        // reads the same file to 10 faces and 19 edges (fixtures/step/boss.oracle.json), the one the reader
        // counts as `turns` (plan #2664, ADR-0057 A) is a seam it no longer holds.
        let m = read_fixture("boss");
        let b = &m.solids[0].brep;
        passes("boss", b);
        assert_eq!((b.faces().len(), b.edges().len()), (10, 16));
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
    fn unreached_brep_with_voids_is_unsupported() {
        // oracle: spec E3-06 "never a partial model": a solid entity no product chain reaches is refused, not dropped.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let at = text.rfind("ENDSEC;").unwrap();
        for solid in ["BREP_WITH_VOIDS('',#38,())", "FACETED_BREP('',#38)"] {
            let extra = format!(
                "{}#901 = {solid};\n#902 = SHAPE_REPRESENTATION('',(#901),$);\n{}",
                &text[..at],
                &text[at..]
            );
            let e = read(extra.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
            assert!(
                matches!(&e, Error::Unsupported { id, .. } if *id == 901),
                "{solid}: {e:?}"
            );
        }
    }

    #[test]
    fn placement_with_a_bad_origin_is_reported() {
        // oracle: spec E3-06 "Units and placements": a placement origin is three coordinates; two_slab's
        // #12 is the origin of the AXIS2_PLACEMENT_3D #11 that ITEM_DEFINED_TRANSFORMATION #374 names.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let bad = text.replace(
            "#12 = CARTESIAN_POINT('',(0.,0.,0.));",
            "#12 = CARTESIAN_POINT('',(0.,0.));",
        );
        assert_ne!(bad, text);
        let e = read(bad.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::BadParameter { id, entity, .. } if *id == 12 && *entity == "CARTESIAN_POINT"),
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
    fn solid_in_sr_and_absr_is_built_once() {
        // oracle: CR #1510, by construction: two_slab's SDR #29 names SR #900 listing the same MSB #37 as
        // the ABSR #36 an SRR joins it to; real writers list one MSB in both. One metal solid, not two.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let bad = text.replace(
            "#29 = SHAPE_DEFINITION_REPRESENTATION(#30,#36);",
            "#29 = SHAPE_DEFINITION_REPRESENTATION(#30,#900);\n\
             #900 = SHAPE_REPRESENTATION('',(#11,#37),#367);\n\
             #901 = SHAPE_REPRESENTATION_RELATIONSHIP('','',#900,#36);",
        );
        assert_ne!(bad, text);
        let m = read(bad.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let names: Vec<_> = m.solids.iter().map(|s| s.product.as_str()).collect();
        assert_eq!(names, ["metal", "glass"]);
    }

    #[test]
    fn absr_reached_twice_is_built_once() {
        // oracle: by construction, a minimal STEP with one ABSR holding one MANIFOLD_SOLID_BREP, reached by
        // two SDRs (#3 directly, #200 through SHAPE_REPRESENTATION #900 -> SRR #901); both name one solid.
        let text = seamless_cylinder_step();
        let mut two = text.clone();
        let end = two.rfind("ENDSEC;").unwrap();
        two.insert_str(
            end,
            "#200 = SHAPE_DEFINITION_REPRESENTATION(#4,#900);\n\
             #900 = SHAPE_REPRESENTATION('',(#40),#27);\n\
             #901 = SHAPE_REPRESENTATION_RELATIONSHIP('','',#900,#10);\n",
        );
        assert_ne!(two, text);
        let m = read(two.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        assert_eq!(m.solids.len(), 1);
    }

    #[test]
    fn ap242_chain_part_keeps_its_placement() {
        // oracle: fixture two_slab.step, part "metal" rewritten to the AP242 chain as CR #946 gives it
        // (SDR -> SHAPE_REPRESENTATION #900 -> plain SRR #901 -> ABSR #36; the CDSR names #900); the expected
        // occurrence and placed bbox come from reading the original file.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let original = read_fixture("two_slab");
        let want = &original.solids[0];
        assert_eq!(want.product, "metal");
        assert!(want.occurrence.is_some());
        let mut rewritten = text
            .replace(
                "#29 = SHAPE_DEFINITION_REPRESENTATION(#30,#36);",
                "#29 = SHAPE_DEFINITION_REPRESENTATION(#30,#900);",
            )
            .replace(
                "REPRESENTATION_RELATIONSHIP('','',#36,#10)",
                "REPRESENTATION_RELATIONSHIP('','',#900,#10)",
            );
        assert_ne!(rewritten, text);
        let end = rewritten.rfind("ENDSEC;").unwrap();
        rewritten.insert_str(
            end,
            "#900 = SHAPE_REPRESENTATION('',(#11),#367);\n\
             #901 = SHAPE_REPRESENTATION_RELATIONSHIP('','',#900,#36);\n",
        );
        let m = read(rewritten.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let got = m.solids.iter().find(|s| s.product == "metal").unwrap();
        assert_eq!(got.occurrence, want.occurrence);
        assert_eq!(bbox(&got.brep), bbox(&want.brep));
    }

    /// two_slab with part "metal" moved to a `SHAPE_REPRESENTATION` #900 (SDR #29 and the CDSR name it), plus `extra`.
    fn metal_in_900(extra: &str) -> (String, StepSolid) {
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let want = read_fixture("two_slab").solids.remove(0);
        assert_eq!(want.product, "metal");
        let mut s = text
            .replace(
                "#29 = SHAPE_DEFINITION_REPRESENTATION(#30,#36);",
                "#29 = SHAPE_DEFINITION_REPRESENTATION(#30,#900);",
            )
            .replace(
                "REPRESENTATION_RELATIONSHIP('','',#36,#10)",
                "REPRESENTATION_RELATIONSHIP('','',#900,#10)",
            );
        assert_ne!(s, text);
        let end = s.rfind("ENDSEC;").unwrap();
        s.insert_str(end, extra);
        (s, want)
    }

    #[test]
    fn reversed_srr_reads_as_two_slab() {
        // oracle: as ap242_chain_part_keeps_its_placement, but the SRR lists the ABSR first and the
        // SHAPE_REPRESENTATION second; the expected solid comes from reading the original file.
        let (text, want) = metal_in_900(
            "#900 = SHAPE_REPRESENTATION('',(#11),#367);\n\
             #901 = SHAPE_REPRESENTATION_RELATIONSHIP('','',#36,#900);\n",
        );
        let m = read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let got = m.solids.iter().find(|s| s.product == "metal").unwrap();
        assert_eq!(got.occurrence, want.occurrence);
        assert_eq!(bbox(&got.brep), bbox(&want.brep));
    }

    #[test]
    fn validation_sdr_is_skipped() {
        // oracle: metamorphic: two_slab plus a geometric-validation-property SDR (a `PROPERTY_DEFINITION` of a
        // `SHAPE_ASPECT`, as NIST CTC 5 rd #6622 has) whose `SHAPE_REPRESENTATION` lists the solid #37 reads
        // as the unmodified file.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut text = std::fs::read_to_string(path).unwrap();
        let at = text.rfind("ENDSEC;").unwrap();
        text.insert_str(
            at,
            "#910 = SHAPE_ASPECT('','solid data',#30,.F.);\n\
             #911 = PROPERTY_DEFINITION('geometric validation property','',#910);\n\
             #912 = SHAPE_REPRESENTATION('',(#37),#367);\n\
             #913 = SHAPE_DEFINITION_REPRESENTATION(#911,#912);\n",
        );
        let want = read_fixture("two_slab");
        let m = read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        assert_eq!(m.solids.len(), want.solids.len());
        for (g, w) in m.solids.iter().zip(&want.solids) {
            assert_eq!(g.product, w.product);
            assert_eq!(g.occurrence, w.occurrence);
            assert_eq!(bbox(&g.brep), bbox(&w.brep));
        }
    }

    #[test]
    fn solid_in_shape_representation_reads() {
        // oracle: as ap242_chain_part_keeps_its_placement, but #900 lists the MANIFOLD_SOLID_BREP #37 itself and
        // no SRR joins an ABSR; the expected solid comes from reading the original file.
        let (text, want) = metal_in_900("#900 = SHAPE_REPRESENTATION('',(#11,#37),#367);\n");
        let m = read(text.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let metal: Vec<_> = m.solids.iter().filter(|s| s.product == "metal").collect();
        assert_eq!(metal.len(), 1);
        assert_eq!(metal[0].instance, want.instance);
        assert_eq!(metal[0].occurrence, want.occurrence);
        assert_eq!(bbox(&metal[0].brep), bbox(&want.brep));
    }

    #[test]
    fn unreached_solid_names_itself() {
        // oracle: the issue's example: a solid listed by a presentation entity and an ABSR no SDR reaches is
        // `Unsupported` with its own entity and number, not the holder's; an ABSR's `MAPPED_ITEM` likewise.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let at = text.rfind("ENDSEC;").unwrap();
        let extra = format!(
            "{}#903 = PRESENTATION_LAYER_ASSIGNMENT('L','',(#904));\n#904 = MANIFOLD_SOLID_BREP('',#38);\n\
             #905 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#904),$);\n{}",
            &text[..at],
            &text[at..]
        );
        let e = read(extra.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id } if entity == "MANIFOLD_SOLID_BREP" && *id == 904),
            "{e:?}"
        );
        let mapped = text
            .replace(
                "#36 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#11,#37),#367);",
                "#36 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#11,#37,#906),#367);",
            )
            .replace(
                "ENDSEC;\nEND-ISO",
                "#906 = MAPPED_ITEM('',#11,#11);\nENDSEC;\nEND-ISO",
            );
        assert_ne!(mapped, text);
        let e = read(mapped.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id } if entity == "MAPPED_ITEM" && *id == 906),
            "{e:?}"
        );
    }

    #[test]
    fn ap242_and_direct_sdr_keep_the_placement() {
        // oracle: fixture two_slab.step, part "metal" rewritten as CR #958 gives it: the CDSR names #900, a
        // second SDR #9200 reaches #900 -> SRR #901 -> ABSR #36, and the direct SDR #29 -> #36 is kept; the
        // expected occurrence and placed bbox come from reading the original file.
        let path = format!(
            "{}/../../fixtures/step/two_slab.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let original = read_fixture("two_slab");
        let want = &original.solids[0];
        assert_eq!(want.product, "metal");
        assert!(want.occurrence.is_some());
        let mut rewritten = text.replace(
            "REPRESENTATION_RELATIONSHIP('','',#36,#10)",
            "REPRESENTATION_RELATIONSHIP('','',#900,#10)",
        );
        assert_ne!(rewritten, text);
        let end = rewritten.rfind("ENDSEC;").unwrap();
        rewritten.insert_str(
            end,
            "#9200 = SHAPE_DEFINITION_REPRESENTATION(#30,#900);\n\
             #900 = SHAPE_REPRESENTATION('',(#11),#367);\n\
             #901 = SHAPE_REPRESENTATION_RELATIONSHIP('','',#900,#36);\n",
        );
        let m = read(rewritten.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let metal: Vec<_> = m.solids.iter().filter(|s| s.product == "metal").collect();
        assert_eq!(metal.len(), 1);
        assert_eq!(metal[0].occurrence, want.occurrence);
        assert_eq!(bbox(&metal[0].brep), bbox(&want.brep));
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

    /// What a frame file gets wrong, if anything.
    #[derive(Clone, Copy, PartialEq)]
    enum Fault {
        None,
        /// Both bounds of the top face are `FACE_OUTER_BOUND`.
        TwoOuter,
        /// The shell leaves out one face.
        DropFace,
        /// The shell names an instance that does not exist.
        MissingFace,
        /// One vertex point has two coordinates.
        ShortPoint,
        /// The length unit is micrometres, which the reader does not support.
        MicroUnit,
    }

    /// The options of [`frame`].
    #[derive(Clone, Copy)]
    struct Frame {
        /// Every `ADVANCED_FACE` is `.F.` and every plane axis is flipped.
        face_flip: bool,
        /// Every bound is `.F.`, its loop listed backwards.
        bound_flip: bool,
        /// Every `EDGE_CURVE` is `.F.`, its line running from end to start.
        edge_flip: bool,
        /// Coordinates in metres, not millimetres.
        metres: bool,
        fault: Fault,
    }

    const PLAIN: Frame = Frame {
        face_flip: false,
        bound_flip: false,
        edge_flip: false,
        metres: false,
        fault: Fault::None,
    };

    fn sub(a: V, b: V) -> V {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    /// A 30 x 30 x 10 mm frame with a 10 x 10 hole through it (0..30, hole 10..20), as minimal STEP.
    fn frame(o: Frame) -> String {
        let k = if o.metres { 1e-3 } else { 1.0 };
        let mut lines: Vec<String> = Vec::new();
        let mut next = 0u64;
        let mut add = |lines: &mut Vec<String>, body: String| -> u64 {
            next += 1;
            lines.push(format!("#{next}={body};"));
            next
        };
        let unit = if o.fault == Fault::MicroUnit {
            "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MICRO.,.METRE.))"
        } else if o.metres {
            "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.))"
        } else {
            "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))"
        };
        add(&mut lines, unit.into());
        let pt = |lines: &mut Vec<String>,
                  add: &mut dyn FnMut(&mut Vec<String>, String) -> u64,
                  p: V| {
            add(
                lines,
                format!(
                    "CARTESIAN_POINT('',({:?},{:?},{:?}))",
                    p[0] * k,
                    p[1] * k,
                    p[2] * k
                ),
            )
        };
        let dir = |lines: &mut Vec<String>,
                   add: &mut dyn FnMut(&mut Vec<String>, String) -> u64,
                   d: V| {
            add(
                lines,
                format!("DIRECTION('',({:?},{:?},{:?}))", d[0], d[1], d[2]),
            )
        };
        // Vertices 0..8 are the outer corners (bottom ring, top ring), 8..16 the hole's.
        let ring = [[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]];
        let hole = [[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]];
        let mut corner: Vec<V> = Vec::new();
        for r in [&ring, &hole] {
            for z in [0.0, 10.0] {
                for c in r {
                    corner.push([c[0], c[1], z]);
                }
            }
        }
        let mut vertex = Vec::new();
        for (i, c) in corner.iter().enumerate() {
            let p = if i == 0 && o.fault == Fault::ShortPoint {
                add(&mut lines, "CARTESIAN_POINT('',(0.,0.))".into())
            } else {
                pt(&mut lines, &mut add, *c)
            };
            vertex.push(add(&mut lines, format!("VERTEX_POINT('',#{p})")));
        }
        let at = |ringno: usize, z: usize, i: usize| ringno * 8 + z * 4 + i % 4;
        // Faces: (outward normal, loops as vertex cycles).
        let mut faces: Vec<(V, Vec<Vec<usize>>)> = Vec::new();
        for (z, n) in [(0, [0.0, 0.0, -1.0]), (1, [0.0, 0.0, 1.0])] {
            faces.push((
                n,
                vec![
                    (0..4).map(|i| at(0, z, i)).collect(),
                    (0..4).map(|i| at(1, z, i)).collect(),
                ],
            ));
        }
        let side =
            |r: usize, i: usize| vec![at(r, 0, i), at(r, 0, i + 1), at(r, 1, i + 1), at(r, 1, i)];
        for (i, n) in [
            [0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
        ]
        .into_iter()
        .enumerate()
        {
            faces.push((n, vec![side(0, i)]));
        }
        for (i, n) in [
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0],
        ]
        .into_iter()
        .enumerate()
        {
            faces.push((n, vec![side(1, i)]));
        }
        // Edges by vertex pair, start the lower index.
        let mut edge: std::collections::BTreeMap<(usize, usize), u64> = Default::default();
        let mut face_ids = Vec::new();
        for (n, loops) in &faces {
            let mut bounds = Vec::new();
            for (li, cyc) in loops.iter().enumerate() {
                // Counter-clockwise about the outward normal for the outer loop, clockwise for a hole.
                let mut cyc = cyc.clone();
                let mut turn = 0.0;
                for i in 0..cyc.len() {
                    let (a, b, c) = (
                        corner[cyc[i]],
                        corner[cyc[(i + 1) % cyc.len()]],
                        corner[cyc[(i + 2) % cyc.len()]],
                    );
                    let w = cross(sub(b, a), sub(c, b));
                    turn += w[0] * n[0] + w[1] * n[1] + w[2] * n[2];
                }
                if (turn > 0.0) != (li == 0) {
                    cyc.reverse();
                }
                let mut oriented = Vec::new();
                for i in 0..cyc.len() {
                    let (a, b) = (cyc[i], cyc[(i + 1) % cyc.len()]);
                    let key = (a.min(b), a.max(b));
                    let ec = *edge.entry(key).or_insert_with(|| {
                        let (s, e) = (corner[key.0], corner[key.1]);
                        let (from, to) = if o.edge_flip { (e, s) } else { (s, e) };
                        let p = pt(&mut lines, &mut add, from);
                        let d = dir(&mut lines, &mut add, unit_vector(sub(to, from)));
                        let v = add(&mut lines, format!("VECTOR('',#{d},1.)"));
                        let l = add(&mut lines, format!("LINE('',#{p},#{v})"));
                        let sense = if o.edge_flip { ".F." } else { ".T." };
                        add(
                            &mut lines,
                            format!(
                                "EDGE_CURVE('',#{},#{},#{l},{sense})",
                                vertex[key.0], vertex[key.1]
                            ),
                        )
                    });
                    let forward = a == key.0;
                    oriented.push((ec, forward));
                }
                if o.bound_flip {
                    oriented.reverse();
                }
                let oes: Vec<String> = oriented
                    .iter()
                    .map(|&(ec, forward)| {
                        let flag = if forward != o.bound_flip {
                            ".T."
                        } else {
                            ".F."
                        };
                        let id = add(&mut lines, format!("ORIENTED_EDGE('',*,*,#{ec},{flag})"));
                        format!("#{id}")
                    })
                    .collect();
                let lp = add(&mut lines, format!("EDGE_LOOP('',({}))", oes.join(",")));
                let outer = li == 0 || (o.fault == Fault::TwoOuter && n[2] == 1.0);
                let name = if outer {
                    "FACE_OUTER_BOUND"
                } else {
                    "FACE_BOUND"
                };
                let ori = if o.bound_flip { ".F." } else { ".T." };
                bounds.push(format!(
                    "#{}",
                    add(&mut lines, format!("{name}('',#{lp},{ori})"))
                ));
            }
            let first = corner[loops[0][0]];
            let origin = pt(&mut lines, &mut add, first);
            let axis = if o.face_flip {
                [-n[0], -n[1], -n[2]]
            } else {
                *n
            };
            let axis = dir(&mut lines, &mut add, axis);
            let ref_d = {
                let a = loops[0][0];
                let b = loops[0][1];
                dir(&mut lines, &mut add, unit_vector(sub(corner[b], corner[a])))
            };
            let frame = add(
                &mut lines,
                format!("AXIS2_PLACEMENT_3D('',#{origin},#{axis},#{ref_d})"),
            );
            let plane = add(&mut lines, format!("PLANE('',#{frame})"));
            let sense = if o.face_flip { ".F." } else { ".T." };
            face_ids.push(add(
                &mut lines,
                format!("ADVANCED_FACE('',({}),#{plane},{sense})", bounds.join(",")),
            ));
        }
        let mut listed: Vec<String> = face_ids.iter().map(|f| format!("#{f}")).collect();
        match o.fault {
            Fault::DropFace => {
                listed.pop();
            }
            Fault::MissingFace => listed[0] = "#9999".into(),
            _ => {}
        }
        let shell = add(
            &mut lines,
            format!("CLOSED_SHELL('',({}))", listed.join(",")),
        );
        let solid = add(&mut lines, format!("MANIFOLD_SOLID_BREP('',#{shell})"));
        let context = add(
            &mut lines,
            "PRODUCT_DEFINITION_CONTEXT('part definition',$,'design')".into(),
        );
        let pc = add(&mut lines, "PRODUCT_CONTEXT('',$,'mechanical')".into());
        let product = add(&mut lines, format!("PRODUCT('frame','frame','',(#{pc}))"));
        let pdf = add(
            &mut lines,
            format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"),
        );
        let pd = add(
            &mut lines,
            format!("PRODUCT_DEFINITION('design','',#{pdf},#{context})"),
        );
        let pds = add(&mut lines, format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"));
        let rep = add(
            &mut lines,
            format!("ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{solid}),$)"),
        );
        add(
            &mut lines,
            format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{rep})"),
        );
        format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('frame','',(''),(''),'','','');\n\
             FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n{}\nENDSEC;\nEND-ISO-10303-21;\n",
            lines.join("\n")
        )
    }

    fn unit_vector(v: V) -> V {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / n, v[1] / n, v[2] / n]
    }

    fn read_frame(o: Frame) -> Result<StepModel, Error> {
        read(frame(o).as_bytes(), IMPORT_BOOLEAN, BrepChecks)
    }

    /// The frame's closed-form answers: genus 1, 10 faces, 24 edges, 0..30 x 0..30 x 0..10 mm, and the
    /// 30 x 30 loop outer on the top and bottom faces.
    fn assert_frame(name: &str, m: &StepModel) {
        assert_eq!(m.solids.len(), 1, "{name}");
        let b = &m.solids[0].brep;
        passes(name, b);
        assert_eq!(b.shells()[0].genus, 1, "{name}");
        assert_eq!((b.faces().len(), b.edges().len()), (10, 24), "{name}");
        let tol = rumi_core::tolerance::ORACLE_BBOX.length().value();
        let (lo, hi) = bbox(b);
        for k in 0..3 {
            assert!(lo[k].abs() <= tol, "{name}: {lo:?}");
            assert!(
                (hi[k] - [30.0, 30.0, 10.0][k]).abs() <= tol,
                "{name}: {hi:?}"
            );
        }
        let mut two_loop_faces = 0;
        for f in b.faces().iter().filter(|f| f.loops.len() == 2) {
            two_loop_faces += 1;
            let outer = b.loop_(f.loops[0]);
            assert_eq!(outer.kind, LoopKind::Outer, "{name}");
            let xs: Vec<f64> = outer
                .trims
                .iter()
                .map(|&t| b.vertex(b.trim(t).vertices[0]).point.x.value())
                .collect();
            let width = xs.iter().cloned().fold(f64::MIN, f64::max)
                - xs.iter().cloned().fold(f64::MAX, f64::min);
            assert!(
                (width - 30.0).abs() <= tol,
                "{name}: outer loop {width} wide"
            );
        }
        assert_eq!(two_loop_faces, 2, "{name}");
    }

    #[test]
    fn frame_same_sense_combinations_agree() {
        // oracle: closed-form, the 30 x 30 x 10 mm frame with a 10 x 10 hole: genus 1 (V 16 - E 24 + F 10 - R 2 = 0).
        let cases = [
            ("plain", PLAIN),
            (
                "face .F.",
                Frame {
                    face_flip: true,
                    ..PLAIN
                },
            ),
            (
                "bound .F.",
                Frame {
                    bound_flip: true,
                    ..PLAIN
                },
            ),
            (
                "edge .F.",
                Frame {
                    edge_flip: true,
                    ..PLAIN
                },
            ),
        ];
        for (name, o) in cases {
            let m = read_frame(o).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_frame(name, &m);
        }
    }

    #[test]
    fn frame_in_metres_matches_mm() {
        // oracle: closed-form, the same frame spelt in metres reads to the same millimetre model.
        let mm = read_frame(PLAIN).unwrap();
        let m = read_frame(Frame {
            metres: true,
            ..PLAIN
        })
        .unwrap();
        assert_frame("metres", &m);
        let tol = rumi_core::tolerance::ORACLE_BBOX.length().value();
        let (a, b) = (bbox(&mm.solids[0].brep), bbox(&m.solids[0].brep));
        for k in 0..3 {
            assert!((a.0[k] - b.0[k]).abs() <= tol && (a.1[k] - b.1[k]).abs() <= tol);
        }
    }

    #[test]
    fn a_closure_gap_within_the_declared_uncertainty_reads() {
        // oracle: ADR-0037, `bounded`, the loop-closure limit, is the declared uncertainty. closure_gap.step
        // declares 5e-3 mm and its cylinder face (#164) closes with a 3.1e-3 mm gap, above the import
        // tolerance 1e-3 mm and under that limit: it reads.
        let path = format!(
            "{}/../../fixtures/step/closure_gap.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(path).unwrap();
        read(&bytes, IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("reads within the declared 5e-3 mm: {e:?}"));
    }

    #[test]
    fn loop_not_closed_is_reported() {
        // oracle: spec E3-06 Errors, `LoopNotClosed`: the triplet's first cylinder face with its first
        // circle reversed runs both circles the same way round, so the second does not start at the seam
        // the seams give.
        let path = format!(
            "{}/../../fixtures/step/triplet.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let from = "#118 = ORIENTED_EDGE('',*,*,#87,.T.);";
        assert!(text.contains(from));
        let bytes = text.replace(from, "#118 = ORIENTED_EDGE('',*,*,#87,.F.);");
        let e = read(bytes.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::LoopNotClosed { face: 115, gap } if gap.value() > 0.0),
            "{e:?}"
        );
    }

    #[test]
    fn loop_not_closed_gap_is_the_full_turn() {
        // oracle: spec E3-06 Errors, `LoopNotClosed`: the same faulted triplet face (cylinder radius 14.5 mm,
        // `#104`); the cursor `u` only holds an end of the knot range, so the gap is one full turn, 2 pi r.
        let path = format!(
            "{}/../../fixtures/step/triplet.step",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let from = "#118 = ORIENTED_EDGE('',*,*,#87,.T.);";
        assert!(text.contains(from));
        let bytes = text.replace(from, "#118 = ORIENTED_EDGE('',*,*,#87,.F.);");
        let e = read(bytes.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        let Error::LoopNotClosed { gap, .. } = &e else {
            panic!("{e:?}");
        };
        let turn = 14.5 * std::f64::consts::TAU;
        assert!(
            (gap.value() - turn).abs() <= rumi_core::tolerance::COINCIDENT.length().value(),
            "gap {} mm, full turn {turn} mm",
            gap.value()
        );
    }

    #[test]
    fn outer_bound_is_reported() {
        // oracle: closed-form, a face with two FACE_OUTER_BOUNDs has no single outer loop (spec E3-06, "Topology").
        let e = read_frame(Frame {
            fault: Fault::TwoOuter,
            ..PLAIN
        })
        .unwrap_err();
        assert!(matches!(e, Error::OuterBound { .. }), "{e:?}");
    }

    #[test]
    fn a_band_of_two_inner_bounds_picks_one_outer() {
        // oracle: fixture band.step (fixtures/step/band.py): a rational B-spline band closed in v, bounded by
        // two FACE_BOUNDs that are each one closed ellipse on a tilted cap; three faces (spec E3-06, "Poles,
        // seams, the whole sphere").
        let m = read_fixture("band");
        let b = &m.solids[0].brep;
        assert_eq!(b.faces().len(), 3);
        passes("band", b);
    }

    #[test]
    fn genus_is_reported() {
        // oracle: closed-form, nine of the frame's ten faces give V 16 - E 24 + F 9 - R 2 = -1, odd.
        let e = read_frame(Frame {
            fault: Fault::DropFace,
            ..PLAIN
        })
        .unwrap_err();
        assert!(
            matches!(
                e,
                Error::Genus {
                    v: 16,
                    e: 24,
                    f: 9,
                    r: 2,
                    ..
                }
            ),
            "{e:?}"
        );
    }

    #[test]
    fn dangling_is_reported() {
        // oracle: closed-form, the shell names #9999, which the file does not hold.
        let e = read_frame(Frame {
            fault: Fault::MissingFace,
            ..PLAIN
        })
        .unwrap_err();
        assert!(
            matches!(
                e,
                Error::Dangling {
                    id: 9999,
                    expected: "ADVANCED_FACE"
                }
            ),
            "{e:?}"
        );
    }

    #[test]
    fn bad_parameter_is_reported() {
        // oracle: closed-form, a point has three coordinates.
        let e = read_frame(Frame {
            fault: Fault::ShortPoint,
            ..PLAIN
        })
        .unwrap_err();
        assert!(
            matches!(
                e,
                Error::BadParameter {
                    entity: "CARTESIAN_POINT",
                    ..
                }
            ),
            "{e:?}"
        );
    }

    #[test]
    fn units_is_reported() {
        // oracle: closed-form, micrometres are not milli, centi, kilo or none (spec E3-06, "Units").
        let e = read_frame(Frame {
            fault: Fault::MicroUnit,
            ..PLAIN
        })
        .unwrap_err();
        assert!(matches!(e, Error::Units { .. }), "{e:?}");
    }

    #[test]
    fn brep_is_reported() {
        // oracle: closed-form, a tolerance a thousandth of BREP_FLOOR is below BREP_FLOOR, which build() refuses (spec E3-06, "Errors").
        let below_floor = DistTol::new(Length::new(
            rumi_core::tolerance::BREP_FLOOR.length().value() / 1000.0,
        ));
        let e = read(frame(PLAIN).as_bytes(), below_floor, BrepChecks).unwrap_err();
        assert!(
            matches!(
                e,
                Error::Brep(rumi_brep::BrepError::ToleranceBelowFloor { .. })
            ),
            "{e:?}"
        );
    }

    #[test]
    fn read_healed_retries_a_rim_from_the_far_end_as_read_does() {
        // oracle: metamorphic. `read` and `read_healed` map a rim that turns the other way the same way (both
        // lift it; ADR-0041 drops the ceiling), so the brep mass is `Ok` and equal on both: measured
        // difference 0 in area and volume, within `MASS_OCCT_REL` (1e-10), the tolerance for two sums of one quadrature.
        // fixture: nist_ftc_06_asme1_rd.stp (NIST FTC 6, committed), whose rims turn the other way.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/nist/nist_ftc_06_asme1_rd.stp");
        let bytes = std::fs::read(path).unwrap();
        let mass = |m: &StepModel| {
            m.solids
                .iter()
                .map(|s| {
                    let id = s.brep.solid_ids().next().unwrap();
                    rumi_brep::mass::properties(&s.brep, id)
                        .map(|p| (p.area.value(), p.volume.value()))
                        .map_err(|e| e.to_string())
                })
                .collect::<Vec<_>>()
        };
        let r = read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("read reads");
        let h = read_healed(
            &bytes,
            IMPORT_BOOLEAN,
            rumi_core::tolerance::IMPORT_HEAL,
            BrepChecks,
        )
        .expect("read_healed reads");
        let (a, b) = (mass(&r), mass(&h.model));
        assert!(a.iter().all(Result::is_ok), "read mass {a:?}");
        assert!(b.iter().all(Result::is_ok), "healed mass {b:?}");
        assert!(!a.is_empty(), "the fixture has solids");
        assert_eq!(a.len(), b.len(), "both routes return the same solids");
        for (x, y) in a.iter().zip(&b) {
            let (x, y) = (x.as_ref().unwrap(), y.as_ref().unwrap());
            let rel = rumi_core::tolerance::MASS_OCCT_REL.ratio().value();
            assert!(
                (x.1 - y.1).abs() <= rel * x.1.abs().max(1.0)
                    && (x.0 - y.0).abs() <= rel * x.0.abs().max(1.0),
                "{x:?} vs {y:?}"
            );
        }
    }

    /// The loops of the one cylinder face of `m`'s first solid: each loop's kind, turns and trim count, and
    /// the number of `Seam` trims on the face.
    fn cylinder_loops(m: &StepModel) -> (Vec<(LoopKind, [i32; 2], usize)>, usize) {
        let b = &m.solids[0].brep;
        let (f, face) = b
            .faces()
            .iter()
            .enumerate()
            .find(|(_, f)| {
                matches!(
                    b.surface(f.surface).analytic(),
                    Some(rumi_nurbs::Analytic::Cylinder { .. })
                )
            })
            .expect("a cylinder face");
        let _ = f;
        let mut seams = 0;
        let loops = face
            .loops
            .iter()
            .map(|&l| {
                seams += b
                    .loop_(l)
                    .trims
                    .iter()
                    .filter(|&&t| b.trim(t).kind == rumi_brep::TrimKind::Seam)
                    .count();
                (
                    b.loop_(l).kind,
                    rumi_brep::query::turns(b, l).unwrap(),
                    b.loop_(l).trims.len(),
                )
            })
            .collect();
        (loops, seams)
    }

    /// `seamless_cylinder_step` with the cylinder's one bound written as OCCT writes it: rim, seam up, rim
    /// back, seam down (the seam a `LINE` from the lower to the upper rim vertex).
    fn seamed_cylinder_step() -> String {
        edited(
            seamless_cylinder_step(),
            &[
                (
                    "#63 = EDGE_CURVE('',#53,#53,#61,.T.);",
                    "#63 = EDGE_CURVE('',#53,#53,#61,.T.);\n\
                     #64 = EDGE_CURVE('',#52,#53,#65,.T.);\n#65 = LINE('',#50,#66);\n#66 = VECTOR('',#42,5.);",
                ),
                ("(#121,#124),#72", "(#121),#72"),
                (
                    "#122 = EDGE_LOOP('',(#123));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n#124 = FACE_BOUND('',#125,.T.);\n#125 = EDGE_LOOP('',(#126));\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                    "#122 = EDGE_LOOP('',(#123,#127,#126,#128));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);\n\
                     #127 = ORIENTED_EDGE('',*,*,#64,.T.);\n#126 = ORIENTED_EDGE('',*,*,#63,.F.);\n\
                     #128 = ORIENTED_EDGE('',*,*,#64,.F.);",
                ),
            ],
        )
    }

    #[test]
    fn a_seamed_bound_relinks_into_its_rims() {
        // oracle: spec E3-06, "Seam-free analytic faces" 1 to 4: the bound rim, seam, rim back, seam loses the seam
        // (an edge used twice in opposite senses) and its two rims relink end vertex to start vertex into two
        // loops, one turning +1 (`Outer`), one -1; the solid has the two rims for its edges (V 2, E 2, F 3).
        let m = read(
            seamed_cylinder_step().as_bytes(),
            IMPORT_BOOLEAN,
            BrepChecks,
        )
        .unwrap();
        let b = &m.solids[0].brep;
        passes("seamed cylinder", b);
        assert_eq!((b.faces().len(), b.edges().len()), (3, 2));
        let (loops, seams) = cylinder_loops(&m);
        assert_eq!(seams, 0);
        assert_eq!(
            loops,
            vec![(LoopKind::Outer, [1, 0], 1), (LoopKind::Inner, [-1, 0], 1)]
        );
    }

    #[test]
    fn a_bound_that_starts_mid_rim_relinks() {
        // oracle: spec E3-06, "Seam-free analytic faces" 1 (#2080): the first rim in two half circles, the bound
        // starting at the second half, so the loop of the rim starts mid-circle and is closed only by relinking
        // the first half after the rest: half 2, seam, rim back, seam, half 1.
        let halves = |e: &str| {
            e.replace(
                "#62 = EDGE_CURVE('',#52,#52,#60,.T.);",
                "#54 = CARTESIAN_POINT('',(-10.,0.,0.));\n#55 = VERTEX_POINT('',#54);\n\
                 #56 = EDGE_CURVE('',#52,#55,#60,.T.);\n#57 = EDGE_CURVE('',#55,#52,#60,.T.);\n\
                 #62 = EDGE_CURVE('',#52,#52,#60,.T.);",
            )
        };
        let step = halves(&seamed_cylinder_step());
        let step = edited(
            step,
            &[
                (
                    "#103 = ORIENTED_EDGE('',*,*,#62,.F.);",
                    "#103 = ORIENTED_EDGE('',*,*,#57,.F.);\n#104 = ORIENTED_EDGE('',*,*,#56,.F.);",
                ),
                (
                    "#102 = EDGE_LOOP('',(#103));",
                    "#102 = EDGE_LOOP('',(#103,#104));",
                ),
                (
                    "#122 = EDGE_LOOP('',(#123,#127,#126,#128));\n#123 = ORIENTED_EDGE('',*,*,#62,.T.);",
                    "#122 = EDGE_LOOP('',(#129,#127,#126,#128,#123));\n#123 = ORIENTED_EDGE('',*,*,#56,.T.);\n\
                     #129 = ORIENTED_EDGE('',*,*,#57,.T.);",
                ),
            ],
        );
        let m = read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap();
        let b = &m.solids[0].brep;
        passes("mid-rim cylinder", b);
        let (loops, seams) = cylinder_loops(&m);
        assert_eq!(seams, 0);
        assert_eq!(
            loops,
            vec![(LoopKind::Outer, [1, 0], 2), (LoopKind::Inner, [-1, 0], 1)]
        );
    }

    #[test]
    fn unpaired_rims_are_unsupported() {
        // oracle: spec E3-06, "Seam-free analytic faces" 3: two rims that turn the same way pair with nothing,
        // and a file with no seam to close them is refused naming the cylinder (#72), as `a_cylinder_whose_rims_do_not_meet_on_the_seam_is_refused`
        // did; rims at one height are refused naming the face (the swap).
        let same_way = edited(
            seamless_cylinder_step(),
            &[
                ("#60 = CIRCLE('',#44,10.);", &exact_rim(200, 10.0, 0.0)),
                ("#61 = CIRCLE('',#45,10.);", &exact_rim(210, 10.0, 5.0)),
                (
                    "#62 = EDGE_CURVE('',#52,#52,#60,.T.);",
                    "#62 = EDGE_CURVE('',#52,#52,#200,.T.);",
                ),
                (
                    "#63 = EDGE_CURVE('',#53,#53,#61,.T.);",
                    "#63 = EDGE_CURVE('',#53,#53,#210,.T.);",
                ),
                (
                    "#126 = ORIENTED_EDGE('',*,*,#63,.F.);",
                    "#126 = ORIENTED_EDGE('',*,*,#63,.T.);",
                ),
            ],
        );
        let e = read(same_way.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(matches!(&e, Error::Unsupported { id: 72, .. }), "{e:?}");
        let one_height = edited(
            seamless_cylinder_step(),
            &[(
                "#51 = CARTESIAN_POINT('',(10.,0.,5.));",
                "#51 = CARTESIAN_POINT('',(10.,0.,0.));",
            )],
        );
        let e = read(one_height.as_bytes(), IMPORT_BOOLEAN, BrepChecks).unwrap_err();
        assert!(
            matches!(&e, Error::Unsupported { entity, id: 120 } if entity == "ADVANCED_FACE"),
            "{e:?}"
        );
    }
}
