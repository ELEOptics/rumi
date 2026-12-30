//! Record types and comparison helpers shared by `fixtures.rs` and `corpus.rs` (plan #1449): one record schema
//! and one tolerance routing, generic over the directory the records sit in.
//!
//! oracle: reference OCCT through `step_import` (rumi-mesh-gmsh), the recorded `.oracle.json` and `.mass.json`

#![allow(dead_code)] // each test crate uses a part

use serde::Deserialize;

/// The fields of `<stem>.oracle.json` the comparison reads (`rumi-mesh-gmsh`'s `StepSummary` writes it).
#[derive(Debug, Deserialize)]
pub struct Record {
    pub free_curves: usize,
    pub volumes: Vec<Volume>,
}

#[derive(Debug, Deserialize)]
pub struct Volume {
    pub faces: usize,
    pub edges: usize,
    pub degenerate_edges: usize,
    pub bbox: Bbox,
    #[serde(default)]
    pub tessellation_bbox: Option<Bbox>,
}

#[derive(Debug, Deserialize)]
pub struct Bbox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

pub fn xyz(p: rumi_core::units::Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// Spec E3-05 `MassProperties` (mm^2, mm^3, mm) as plain numbers.
#[derive(Debug, Clone, Copy)]
pub struct Mass {
    pub area: f64,
    pub volume: f64,
    pub centroid: [f64; 3],
}

pub fn mass_of(brep: &rumi_brep::Brep, solid: rumi_brep::SolidId) -> Mass {
    let m = rumi_brep::mass::properties(brep, solid).expect("mass properties");
    Mass {
        area: m.area.value(),
        volume: m.volume.value(),
        centroid: [
            m.centroid.x.value(),
            m.centroid.y.value(),
            m.centroid.z.value(),
        ],
    }
}

/// `<stem>.mass.json`, recorded by `step_import` (#976): one entry per OCCT volume, in `.oracle.json`'s order.
#[derive(Debug, Deserialize)]
pub struct MassRecord {
    pub volumes: Vec<MassVolume>,
}

#[derive(Debug, Deserialize)]
pub struct MassVolume {
    pub area: f64,
    pub volume: f64,
    pub centroid: [f64; 3],
}

/// A fixture with a B-spline face or a fitted pcurve (ADR-0029, ADR-0030). `boss` and `rational` are in the
/// class: `coverage.rs` compares both at `MASS_OCCT_BSPLINE_REL`.
pub fn has_bspline(stem: &str) -> bool {
    stem == "triplet" || stem == "boss" || stem == "rational" || stem.starts_with("Cooke")
}

/// The solid-based form of [`has_bspline`] (ADR-0029, ADR-0030): the B-rep has a curved pcurve (degree above 1:
/// `rumi-step` fits one for every trim of a B-spline face except a non-rational (1,1) surface's straight edges,
/// and for an analytic face's trims it cannot read as straight uv segments: a plane's circles, which are an exact
/// rational-quadratic pcurve, and a torus's meridians).
/// Neither the file name nor the rest of the file is read.
pub fn bspline_class(brep: &rumi_brep::Brep) -> bool {
    brep.curves2d().iter().any(|c| c.degree() > 1)
}

/// Area and volume within `rel * max(1, |expected|)`; each centroid coordinate within `rel * max(1, |expected|)` mm.
pub fn mass_within(got: &Mass, want: &Mass, rel: f64) -> bool {
    let near = |g: f64, w: f64| (g - w).abs() <= rel * w.abs().max(1.0);
    near(got.area, want.area)
        && near(got.volume, want.volume)
        && (0..3).all(|a| near(got.centroid[a], want.centroid[a]))
}

/// `<dir>/<stem>.oracle.json` and `.mass.json` of one model, read as `fixtures.rs` reads them.
pub fn read_json<T: serde::de::DeserializeOwned>(dir: &std::path::Path, name: &str) -> T {
    let path = dir.join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}
