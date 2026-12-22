//! Test tolerances for rumi-mesh-axi (`agent_docs/testing/README.md`, Tolerances in tests).
//! oracle: closed-form round-off and chord bounds (the justification on each constant below)
#![allow(dead_code)]

/// Distance of a boundary node from the closed-form surface it was put on, in mm. A section node on a side is
/// evaluated on the side's closed form (a sphere by its angle about the centre, a line by length) and revolved by a
/// cosine and a sine, so it is off the surface by the round-off of a few products of coordinates up to 25 mm: about
/// 1e-14 mm. 1e-9 mm is five decades clear of that (rumi-mesh-inhouse's `ON_SURFACE_MM`), and six under the sag of
/// one interior node put on a cap (a millimetre edge on a 60 mm sphere: 2e-3 mm).
pub const ON_SURFACE_MM: f64 = 1e-9;

/// The factor on the chord bound of an area or a volume, dimensionless. A face of the mesh with every corner on a
/// surface of smallest radius of curvature `rho`, and no edge or diagonal longer than `d`, is within the sag
/// `s = d^2 / (8 rho)` of the surface. To first order its area is off the face's by at most `s (P + A / rho)`
/// (`P` the face's boundary length, `A` its area: a chord cuts a sliver under `s l` off a boundary of length `l`,
/// and a facet tilted by at most `sqrt(2 s / rho)` loses at most `s / rho` of its area), and the volume by at most
/// `s A` summed over the curved faces. 2 covers the second-order terms (rumi-mesh-inhouse's
/// `AREA_CHORD_FACTOR`); a face meshed on the wrong side of its seat circle is off by a whole ring, far more.
pub const CHORD_FACTOR: f64 = 2.0;

/// Volume enclosed by a skin of planar faces against the same polyhedron's closed form, relative. Both are sums of a
/// few dozen products of coordinates of order 1 rounded to about 1e-16; 1e-12 sits four decades clear, and a face
/// wound inward changes the volume by its whole share.
pub const VOLUME_SUM_REL: f64 = 1e-12;

/// R9's band (roadmap R9): the factor on the larger of the hex run's own change under one halving of its size and the
/// all-tet run's own change under its last halving, dimensionless (ADR-0086, the user 2026-12-19; until then the
/// factor was on the hex change alone, floored at the all-tet change, R17's rule, the user 2026-12-10). The hex run is
/// off the extrapolated all-tet value by at most the sum of the two runs' errors, each about its own change under a
/// halving or less (order 1 or better), and that sum is at most twice the larger change.
pub const BAND_FACTOR: f64 = 2.0;
