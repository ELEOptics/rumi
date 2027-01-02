//! The Delaunay tetrahedralization of a finite point set (`tetrahedralize`, E4-06, plan #1220), and the
//! conforming tetrahedralization of one solid's surface (`recover`, E4-07, plan #1310) and its Delaunay
//! refinement (`refine`, E4-08, plan #1772).

#[allow(dead_code)] // the store's counts and closure check are used by its tests only
mod triangulation;

mod cavity;
mod constrained;
mod flip;
mod fold;
mod improve;
mod locate;
mod patch;
mod recover;
mod refine;
mod restore;
mod segment;
mod split;
mod subdivide;

pub use improve::{Improved, Ops, improve};
pub use recover::{Flip, Recovered, RecoveredPatch, Steiner, recover};
pub use refine::{DEFAULT_RADIUS_EDGE, RadiusEdge, Refined, refine};
pub use refine::{
    Frozen, Restored, refine_frozen, refine_frozen_graded, refine_frozen_sized,
    refine_restored_graded, refine_restored_graded_within, restore_walls,
};
pub use split::{recover_split, recover_split_within};

use std::collections::HashMap;

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

use triangulation::Triangulation;

/// The face tag of the hull, the one boundary of the mesh.
const HULL_TAG: &str = "hull";
/// The region of every tet.
const REGION: &str = "delaunay";

/// The default of both [`SearchLimits`] (count, steps per tet stored). A walk in a Delaunay mesh visits no tet twice (Edelsbrunner 1990,
/// "An acyclicity theorem for cell complexes in d dimensions"), so it takes at most 1. A mesh with swapped walls may not be Delaunay, and there
/// the walk can go around a loop a few times before its random order leads it out. Measured: at most 0.38 in a mesh of a few tets, 0.12 from
/// 1,000 tets up, over the tests and 38 runs of NIST parts.
pub const DEFAULT_SEARCH_STEPS_PER_TET: u32 = 10;

/// The default of `max_rounds` of [`recover_split_within`] (count): split rounds in a row that leave no fewer faces. It is twice
/// the longest such stretch that a later round made good, 6 in 70 runs of NIST parts (CR #3689).
pub const DEFAULT_STALLED_ROUNDS: u32 = 12;

/// The most steps one search for the tet that holds a point may take, as a multiple of the tets stored at that moment. They guard against a
/// walk that goes in circles ([`TetError::Circling`]), so neither changes a mesh whose walks stay below it. Each is at least 1: with 0 every walk
/// is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchLimits {
    /// For a search that crosses every face: the points of the surface and the splits of its edges ([`Search::Find`]).
    pub find_steps_per_tet: u32,
    /// For a search that stops at walls: the points added inside the solid ([`Search::Place`]).
    pub place_steps_per_tet: u32,
}

impl Default for SearchLimits {
    fn default() -> Self {
        Self {
            find_steps_per_tet: DEFAULT_SEARCH_STEPS_PER_TET,
            place_steps_per_tet: DEFAULT_SEARCH_STEPS_PER_TET,
        }
    }
}

/// Which search went in circles ([`TetError::Circling`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Search {
    /// For the tet that holds a point of the surface or of a split edge.
    Find,
    /// For the tet that holds a point to add inside the solid, up to the first wall.
    Place,
}

/// Why a point set or surface was not tetrahedralized (`tetrahedralize`, `recover` for E4-07, `refine` for E4-08).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TetError {
    /// Fewer than four points: no tetrahedron exists.
    #[error("too few points: a tetrahedralization needs at least four")]
    TooFewPoints,
    /// Two points within `COINCIDENT`, by their indices in the input.
    #[error("points {a} and {b} coincide")]
    Coincident {
        /// Index of the first point.
        a: usize,
        /// Index of the second point.
        b: usize,
    },
    /// Every point lies in one plane: the set has no volume.
    #[error("all points are coplanar")]
    Coplanar,
    /// The skeleton's error (plan #1310, M1); `recover` no longer returns it (ADR-0038, ADR-0040: the point cap
    /// is `UnrecoverableEdge`, a patch the cavity cannot fill `UnrecoverableFacet`).
    #[error("not implemented: rumi_mesh_tet::recover (Steiner points)")]
    NotImplemented,
    /// `recover` hit the cap of `4 * triangles` Steiner points while surface edge `a < b` (node ids)
    /// was still missing. A node id below `surface.nodes.len()` is a surface node index; a Steiner node's id is
    /// `surface.nodes.len()` plus its index in insertion order, and the error returns no mesh to look it up in.
    /// `tag` is the least tag of the edge. A protected tag is no cause: it takes a Steiner
    /// point as the last resort, after the unprotected ones (ADR-0038).
    #[error("surface edge ({a}, {b}) (tag {tag}) is still missing at the Steiner point cap")]
    UnrecoverableEdge {
        /// Lower node id of the edge (a surface node index, or a Steiner node's id).
        a: usize,
        /// Higher node id of the edge (a surface node index, or a Steiner node's id).
        b: usize,
        /// The least protected tag of the edge.
        tag: String,
    },
    /// `recover` could not recover a patch as one facet (spec E4-07 step 6.2, ADR-0040): the gift-wrapping of its
    /// cavity found no apex. `nodes` is the least triangle of the patch (sorted node ids). A node id below
    /// `surface.nodes.len()` is a surface node index; a Steiner node's id is `surface.nodes.len()` plus its index in
    /// insertion order, and the error returns no mesh to look it up in. `tag` is the patch's tag. With no Steiner
    /// point in a facet this is a defect or a Schoenhardt-like cavity.
    #[error("patch with least triangle {nodes:?} (tag {tag}) cannot be recovered as one facet")]
    UnrecoverableFacet {
        /// The triangle's node ids, sorted (a surface node index, or a Steiner node's id).
        nodes: [usize; 3],
        /// The triangle's own tag.
        tag: String,
    },
    /// `recover` found a Steiner point (spec E4-07 step 6c) within `COINCIDENT` of an existing node, so the split
    /// makes no progress. `a < b` are the node ids of the missing working-surface edge being split and `tag` is
    /// its least tag. The input can be valid, e.g. a tilted face whose nodes are coplanar only to an ulp.
    #[error(
        "no progress: a Steiner point on edge ({a}, {b}) (tag {tag}) falls on an existing node"
    )]
    NoProgress {
        /// Lower node id of the edge being split.
        a: usize,
        /// Higher node id of the edge being split.
        b: usize,
        /// The least tag of the edge.
        tag: String,
    },
    /// `refine`'s bound is not finite or not above 2, or its size bound is not finite and positive (spec E4-08).
    #[error("invalid bound: {detail}")]
    InvalidBound {
        /// What was wrong.
        detail: String,
    },
    /// `refine` would exceed its cap: the next point would make the mesh `nodes` nodes, over `max_nodes` (or the
    /// input is over it already). No partial mesh is returned.
    #[error("node cap: {nodes} nodes would exceed the cap of {max_nodes}")]
    NodeCap {
        /// The node count the next point would make (the input's count when it is over the cap already).
        nodes: usize,
        /// The cap the caller passed.
        max_nodes: usize,
    },
    /// `refine`'s input has interior faces that are not locally Delaunay and that the restoring step (spec E4-08
    /// step 1: 2-3 and 3-2 flips, and the in-plane diagonal flips of `flatten`) cannot flip away, so the walled
    /// flood would run on a cavity that is not Delaunay.
    #[error("{faces} interior faces are not locally Delaunay")]
    NotDelaunay {
        /// How many interior faces still fail the constrained Delaunay check after the restoring step.
        faces: usize,
    },
    /// [`recover_split`]'s cap: after `rounds` subsegment-split rounds (spec E4-08 step 1, CR #3223) the restoring
    /// step still leaves `faces` interior faces that are not locally Delaunay.
    #[error(
        "{faces} interior faces are not locally Delaunay after {rounds} subsegment-split rounds"
    )]
    NotDelaunayAfterSplits {
        /// How many interior faces still fail the constrained Delaunay check after the last round's restoring step.
        faces: usize,
        /// The rounds made, each a set of subsegment splits and a new recovery.
        rounds: usize,
    },
    /// [`recover_split_within`]'s limit: `faces` interior faces are still not locally Delaunay after `rounds` subsegment-split
    /// rounds, and the last `limit` of them left no fewer than there were before (spec E4-08 step 1, CR #3689).
    #[error(
        "{faces} interior faces are not locally Delaunay after {rounds} subsegment-split rounds, and {limit} in a row did not lower the number"
    )]
    SplitsStalled {
        /// How many interior faces still fail the constrained Delaunay check after the last round's restoring step.
        faces: usize,
        /// The rounds made.
        rounds: usize,
        /// The limit reached, in rounds in a row without gain.
        limit: u32,
    },
    /// A search for the tet that holds a point took more steps than its limit in [`SearchLimits`] allows: it was going in circles.
    #[error(
        "the search for the element that holds a point was going in circles: stopped after {steps} steps, over {limit} for each element"
    )]
    Circling {
        /// Which search.
        search: Search,
        /// The steps it made.
        steps: u64,
        /// The limit it passed, in steps per tet stored.
        limit: u32,
    },
    /// The surface is not one closed outward shell, or the carve or a Steiner point found it inconsistent;
    /// `refine` returns it when an interior tet is still bad once the queue is empty.
    #[error("invalid surface: {detail}")]
    InvalidSurface {
        /// What was wrong.
        detail: String,
    },
}

/// The Delaunay tetrahedralization of `points` as a `VolumeMesh`.
///
/// Every tet is a positively oriented Tet4 in one region; the hull facets are the boundary under one tag.
/// Refused before insertion: fewer than four points is `TooFewPoints`, two points within `COINCIDENT`
/// is `Coincident`, and a set with no volume is `Coplanar`. The seed tet is the first affinely independent
/// quadruple in input order and the rest are inserted in input order; node `i` of the mesh is `points[i]`.
/// Other degenerate sets (cospherical points, a point on a facet or edge) are meshed: ties are broken by
/// `insphere_sos`, ordered by input index.
pub fn tetrahedralize(points: &[Point3]) -> Result<VolumeMesh, TetError> {
    let tri = delaunay(points)?;
    Ok(to_mesh(tri))
}

/// The Delaunay triangulation of `points`, with the refusals of `tetrahedralize`.
pub(crate) fn delaunay(points: &[Point3]) -> Result<Triangulation, TetError> {
    delaunay_within(points, DEFAULT_SEARCH_STEPS_PER_TET)
}

/// [`delaunay`] with at most `limit` steps per tet stored in each walk.
pub(crate) fn delaunay_within(points: &[Point3], limit: u32) -> Result<Triangulation, TetError> {
    if points.len() < 4 {
        return Err(TetError::TooFewPoints);
    }
    if let Some((a, b)) = find_coincident(points) {
        return Err(TetError::Coincident { a, b });
    }
    let seed = seed(points).ok_or(TetError::Coplanar)?;
    let mut tri = Triangulation::from_seed(points, seed).ok_or(TetError::Coplanar)?;
    for x in (0..points.len()).filter(|i| !seed.contains(i)) {
        tri.insert_at_within(x as u32, limit)?;
    }
    Ok(tri)
}

/// The `VolumeMesh` of a triangulation: finite tets, the ghost facets as the `hull` boundary. The
/// `rumi-validate` hook runs here, once, in debug builds.
pub(crate) fn to_mesh(tri: Triangulation) -> VolumeMesh {
    let mut tets = Vec::new();
    let mut hull = Vec::new();
    for t in &tri.tets {
        let v = t.v.map(|i| i as usize);
        if t.is_ghost() {
            // [a, b, c, INFINITE], (a, b, c) wound outward.
            hull.push([v[0], v[1], v[2]]);
        } else {
            tets.push(v);
        }
    }
    let mesh = VolumeMesh {
        nodes: tri.points,
        regions: vec![REGION.to_string(); tets.len()],
        tets,
        boundary: [(HULL_TAG.to_string(), hull)].into(),
        ..Default::default()
    };
    #[cfg(debug_assertions)]
    {
        use rumi_validate::Validate;
        let report = mesh.validate();
        assert!(report.is_pass(), "tet mesh check: {report}");
    }
    mesh
}

/// Whether `p` and `q` are within `COINCIDENT` of each other (the `Coincident` test).
pub(crate) fn within_coincident(p: &Point3, q: &Point3) -> bool {
    let h = COINCIDENT.length().value();
    let d2 = (p.x.value() - q.x.value()).powi(2)
        + (p.y.value() - q.y.value()).powi(2)
        + (p.z.value() - q.z.value()).powi(2);
    d2 <= h * h
}

/// The pair `(a, b)`, `a < b`, with `b` the first point that has a partner within `COINCIDENT` and `a`
/// the lowest-indexed partner. A hash grid of that cell size: a partner is in the point's cell or a
/// neighbour.
fn find_coincident(points: &[Point3]) -> Option<(usize, usize)> {
    let h = COINCIDENT.length().value();
    let cell = |p: &Point3| [p.x, p.y, p.z].map(|c: Length| (c.value() / h).floor() as i64);
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (j, p) in points.iter().enumerate() {
        let c = cell(p);
        let mut best: Option<usize> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(ids) = grid.get(&[c[0] + dx, c[1] + dy, c[2] + dz]) else {
                        continue;
                    };
                    for &i in ids {
                        if within_coincident(p, &points[i]) && best.is_none_or(|b| i < b) {
                            best = Some(i);
                        }
                    }
                }
            }
        }
        if let Some(i) = best {
            return Some((i, j));
        }
        grid.entry(c).or_default().push(j);
    }
    None
}

/// A coordinate different from `v`, to displace a probe point along one axis.
fn displaced(v: Length) -> Length {
    let x = v.value();
    Length::new(if x == 0.0 { 1.0 } else { 2.0 * x })
}

/// Whether `a`, `b`, `c` are collinear. A probe equal to `a` on two axes makes `orient3d(a, b, c, probe)`
/// the third-axis offset times the 2D orientation of the projection, so its sign is exact.
fn collinear(a: Point3, b: Point3, c: Point3) -> bool {
    let probes = [
        Point3 {
            x: displaced(a.x),
            ..a
        },
        Point3 {
            y: displaced(a.y),
            ..a
        },
        Point3 {
            z: displaced(a.z),
            ..a
        },
    ];
    probes
        .iter()
        .all(|&d| orient3d(a, b, c, d) == Orientation::Zero)
}

/// The indices of the first affinely independent quadruple in input order: `0`, `1`, the first point not
/// collinear with them, then the first point whose `orient3d` against that triple is not `Zero`. `None` if
/// every point lies in one plane (or one line). Needs distinct points, so it runs after `find_coincident`.
fn seed(points: &[Point3]) -> Option<[usize; 4]> {
    let (a, b) = (points[0], points[1]);
    let c = (2..points.len()).find(|&i| !collinear(a, b, points[i]))?;
    let d = (c + 1..points.len())
        .find(|&i| orient3d(a, b, points[c], points[i]) != Orientation::Zero)?;
    Some([0, 1, c, d])
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Length;

    #[test]
    fn not_implemented_message_names_recover() {
        // oracle: spec E4-07 Errors (the variant's message)
        let msg = TetError::NotImplemented.to_string();
        assert!(msg.contains("rumi_mesh_tet::recover"), "{msg}");
    }

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    #[test]
    fn tags_are_the_specs_hull_and_delaunay() {
        let pts = [
            p(0., 0., 0.),
            p(1., 0.1, 0.2),
            p(0.1, 1., 0.3),
            p(0.2, 0.3, 1.),
            p(0.3, 0.35, 0.3),
        ];
        let mesh = tetrahedralize(&pts).unwrap();
        assert!(mesh.regions.iter().all(|r| r == "delaunay"));
        let tags: Vec<&String> = mesh.boundary.keys().collect();
        assert_eq!(tags, vec!["hull"]);
    }

    #[test]
    fn fewer_than_four_points_are_refused() {
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.)];
        assert_eq!(tetrahedralize(&pts).unwrap_err(), TetError::TooFewPoints);
    }

    #[test]
    fn the_seed_is_the_first_affinely_independent_quadruple() {
        // The cube's corners in x-y-z loop order: the first four lie on one face.
        let mut cube = Vec::new();
        for x in [0., 10.] {
            for y in [0., 10.] {
                for z in [0., 10.] {
                    cube.push(p(x, y, z));
                }
            }
        }
        assert_eq!(seed(&cube), Some([0, 1, 2, 4]));
        // A grid whose first four points are collinear.
        let mut grid = Vec::new();
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..4 {
                    grid.push(p(f64::from(x) * 2., f64::from(y) * 2., f64::from(z) * 2.));
                }
            }
        }
        // z runs fastest: 0..4 are on a line, 4 is the first off it, and the first off that plane is 8.
        assert_eq!(seed(&grid), Some([0, 1, 4, 8]));
        // A planar set has no seed.
        assert_eq!(
            seed(&[p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(1., 1., 0.)]),
            None
        );
    }
}
