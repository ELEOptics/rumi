//! Summary and the oracle comparison (spec E3-06, "Summary and the oracle comparison").

use std::collections::HashSet;

use rumi_brep::EdgeId;
use rumi_core::units::{Length, Param, Point3};

use crate::Error;
use crate::part21::File;
use crate::topology::StepModel;

/// One solid's comparison data.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidSummary {
    /// Distinct faces.
    pub faces: usize,
    /// Distinct edges referenced by non-singular trims.
    pub edges: usize,
    /// Axis-aligned box: (min, max) corners.
    pub bbox: (Point3, Point3),
}

/// The comparison data of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    /// Per solid, in the model's order.
    pub solids: Vec<SolidSummary>,
    /// Free-curve sets.
    pub free_curves: usize,
}

/// Samples per edge for the box (spec E3-06, "Bounding box": 16 per span; a planar edge is one span).
const EDGE_SAMPLES: usize = 16;

/// Summarise a model; `free_curves` is [`free_curve_sets`] of its file.
///
/// The box is the box of each edge curve sampled across its domain. That is exact for planar solids; a
/// non-planar face's interior needs the surface samples of the spec's step (b), which the analytic items add.
pub fn summarize(model: &StepModel, free_curves: usize) -> Result<Summary, Error> {
    let solids = model
        .solids
        .iter()
        .map(|s| {
            let b = &s.brep;
            let edges: HashSet<EdgeId> = b.trims().iter().filter_map(|t| t.edge).collect();
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for id in &edges {
                let e = b.edge(*id);
                let (a, z) = (e.domain.0.value(), e.domain.1.value());
                for k in 0..=EDGE_SAMPLES {
                    let u = a + (z - a) * k as f64 / EDGE_SAMPLES as f64;
                    let p = b.curve3d(e.curve).evaluate(Param::new(u)).map_err(|err| {
                        Error::BadParameter {
                            id: s.instance,
                            entity: "MANIFOLD_SOLID_BREP",
                            detail: format!("edge curve: {err}"),
                        }
                    })?;
                    let p = [p.x.value(), p.y.value(), p.z.value()];
                    for c in 0..3 {
                        lo[c] = lo[c].min(p[c]);
                        hi[c] = hi[c].max(p[c]);
                    }
                }
            }
            let pt = |a: [f64; 3]| Point3 {
                x: Length::new(a[0]),
                y: Length::new(a[1]),
                z: Length::new(a[2]),
            };
            Ok(SolidSummary {
                faces: b.faces().len(),
                edges: edges.len(),
                bbox: (pt(lo), pt(hi)),
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(Summary {
        solids,
        free_curves,
    })
}

/// `GEOMETRIC_CURVE_SET` instances in the file (spec E3-06, "Free curves"): not in any solid.
pub fn free_curve_sets(file: &File) -> usize {
    file.instances
        .iter()
        .filter(|i| i.parts.iter().any(|p| p.name == "GEOMETRIC_CURVE_SET"))
        .count()
}
