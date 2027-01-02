//! STEP to a Tet4 `VolumeMesh` with the in-house mesher (plan 2470). `mesh_solids` runs the
//! sized surface, `recover_split` (`recover` with E4-08 step 1's split rounds), `refine_frozen_graded` and `improve`; `mesh_step` reads the file and writes the run.

pub mod axi;
pub mod faces;
mod gaps;
pub mod interface;
mod run;
mod tet10;
#[cfg(test)]
#[path = "../tests/tolerances.rs"]
mod tolerances;

pub use run::{open_mesh, read_run};

use gaps::Gaps;
pub use tet10::promote;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::Path;

use rumi_brep::{Brep, FaceId, SolidId};
#[cfg(test)]
use rumi_core::tolerance::RESTORE_SPLIT_ROUNDS;
use rumi_core::tolerance::{
    AngTol, DistTol, GRADE_SLOPE, MESH_CHORD, OVERLAY_MIN_ANGLE, OVERLAY_POINT_BUDGET,
    SHARED_SPLIT_ROUNDS, SHARED_SWAP_ROUNDS, WALL_SPLIT_ROUNDS,
};
use rumi_core::units::{Angle, Ratio};
use rumi_core::{Error, Length};
use rumi_jobs::Run;
use rumi_mesh::{SurfaceMesh, VolumeMesh};
pub use rumi_mesh_surf::ThinWalls;
use rumi_mesh_surf::{
    Grading, Params, SharedSizing, Sizing, mesh_alone_graded, mesh_shared_graded,
};
#[cfg(test)]
use rumi_mesh_tet::recover;
#[cfg(test)]
use rumi_mesh_tet::recover_split;
use rumi_mesh_tet::{
    DEFAULT_RADIUS_EDGE, DEFAULT_STALLED_ROUNDS, Search, SearchLimits, TetError, improve,
    recover_split_within, refine_restored_graded_within, restore_walls,
};
use rumi_parts::{CapFace, Frame, Part, PartSpec, Profile};
use rumi_predicates::{Orientation, orient3d};
use rumi_step::StepModel;
use rumi_validate::{BrepChecks, Check, Validate};

use faces::FaceQuery;

/// What to mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// The target edge length `h`, at most.
    pub max_edge: Length,
    /// The STEP import tolerance.
    pub import_tolerance: Length,
}

/// The caller's chord (B2 of #3325, the user's "Both: B1 default, B2 override", 2026-12-16): the largest distance from
/// the true surface to a boundary triangle at its centroid and from a curve to a piece's chord, for every face or for the
/// faces of a mesh tag. Empty, every face is meshed at B1's sized chord.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chords {
    /// The chord of every face `by_tag` does not name; `None` is B1's, max(`MESH_CHORD`, `MESH_CHORD_PER_SIZE` x the
    /// size).
    pub default: Option<DistTol>,
    /// The chord of the faces of each mesh tag: a part's `<name>:<face>` or a cap's tag, a STEP face's `brep:<i>`
    /// (`brep:<k>:<i>` of several solids), or a named face's tag.
    pub by_tag: BTreeMap<String, DistTol>,
}

impl Chords {
    /// The smallest chord a face of a mesh sized at `max_edge` can have.
    pub fn smallest(&self, max_edge: Length) -> DistTol {
        let default = self.default.unwrap_or_else(|| sized_chord(max_edge));
        let smallest = (self.by_tag.values())
            .map(|c| c.length().value())
            .fold(default.length().value(), f64::min);
        DistTol::new(Length::new(smallest))
    }
}

/// An angle in degrees, kept as the caller wrote it: a run's `params.json` holds that number, not one through radians and back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Degrees(f64);

impl Degrees {
    /// `degrees`, in or out of any range.
    pub const fn new(degrees: f64) -> Self {
        Self(degrees)
    }

    /// The number of degrees.
    pub const fn value(self) -> f64 {
        self.0
    }

    fn angle(self) -> Angle {
        Angle::new(self.0.to_radians())
    }
}

/// The caller's settings of the mesh besides its size and its chords (spec E8-01, `mesh`). A setting left out is today's
/// default and is not written into the run's `params.json`, so the run keeps its id; one given is written, the default
/// included.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Settings {
    /// The smallest angle the surface's triangles aim for, above zero and at most 30 degrees; `None` is 20 degrees. A triangle that
    /// cannot reach it is kept, and the run warns of it ([`run_warnings`]) when it is not the default.
    pub min_angle: Option<Degrees>,
    /// The largest angle between the surface's normals at two corners of one triangle, above zero and at most
    /// [`MAX_SURFACE_ANGLE`]; `None` is `MESH_ANGLE`.
    pub surface_angle: Option<AngTol>,
    /// How much the element size may grow per unit of distance, away from the surface and along it from a thin wall, finite and
    /// above zero; `None` is `GRADE_SLOPE`.
    pub growth: Option<Ratio>,
    /// Which walls are meshed finer because they are thin.
    pub thin_walls: ThinWallSetting,
    /// The most nodes at element corners in the whole mesh, all solids together, at least 4; `None` is 100 for each node of a solid's
    /// surface, a solid at a time. The mesh is refused when making it takes more, which can be a few over what it ends with; but the
    /// improvement pass, which could do with more, only stops ([`run_warnings`]). A quadratic mesh's nodes on edges are not counted.
    pub max_nodes: Option<u32>,
    /// The most points added inside one face, and inside the convex outline around two faces that bond, at least 1; `None` is 100,000 inside one face
    /// (`rumi_mesh_surf::DEFAULT_FACE_BUDGET`) and `OVERLAY_POINT_BUDGET` where two bond. Over 100,000 it is also the most pieces of one
    /// edge and points on one face's boundary, which are otherwise at most 100,000.
    pub max_face_points: Option<u32>,
    /// The most steps of one search for the tet that holds a point of the surface or of a split of its edges, as a multiple of the tets stored at
    /// that moment, at least 1; `None` is `rumi_mesh_tet::DEFAULT_SEARCH_STEPS_PER_TET`. It guards against a search that goes in circles.
    pub max_find_steps_per_tet: Option<u32>,
    /// The same for a point added inside a solid, whose search stops at the walls.
    pub max_place_steps_per_tet: Option<u32>,
    /// The most wall swaps the boundary check undoes at one point while it looks for the order that gives the surface back, at least 1; `None` is
    /// [`DEFAULT_PUT_BACKS`].
    pub max_put_backs: Option<u32>,
    /// The most rounds in a row that bring the recovery of a solid's surface no further, at least 1; `None` is
    /// `rumi_mesh_tet::DEFAULT_STALLED_ROUNDS`. Each round splits edges of the surface and recovers it again, so a round costs as much as
    /// the first recovery. A round that helps starts the count again.
    pub max_stalled_rounds: Option<u32>,
}

/// The default of [`Settings::max_put_backs`] (count): it covers every order at a point with up to 8 triangles, at most
/// 8 + 8·7 + 8·7·6 + 8·7·6·5 = 2,080. Measured: at most 15 in the tests, 2 on 38 runs of NIST parts.
pub const DEFAULT_PUT_BACKS: u32 = 10_000;

/// The limits in use on the searches that a fault could keep going without end ([`Settings::searches`]).
#[derive(Debug, Clone, Copy)]
struct Searches {
    tet: SearchLimits,
    put_backs: u32,
    stalled_rounds: u32,
}

impl Default for Searches {
    fn default() -> Self {
        Settings::default().searches()
    }
}

/// [`Settings::thin_walls`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum ThinWallSetting {
    /// Not given: [`ThinWalls::default`].
    #[default]
    Default,
    /// Every wall is meshed at the mesh size.
    Off,
    /// The walls given.
    On(ThinWalls),
}

/// The largest [`Settings::min_angle`], in degrees (spec E4-05, `Sizing::min_angle`): the surface's refinement isn't sure to end above it.
const MAX_MIN_ANGLE_DEG: f64 = 30.0;

/// The largest [`Settings::surface_angle`], in rad: over it a triangle's corners could face away from each other.
pub const MAX_SURFACE_ANGLE: f64 = 1.5;

/// The least [`Settings::max_nodes`]: a tet's.
const LEAST_NODES: u32 = 4;

impl Settings {
    /// `Failed` `setting` for a value out of its range, naming the setting as `params.json` and the `mesh` tool do.
    pub fn check(&self) -> Result<(), Error> {
        let bad = |detail: String| {
            Err(Error::Failed {
                what: "setting",
                detail,
            })
        };
        let within = |v: f64, most: f64| v > 0.0 && v <= most;
        if let Some(a) = self.min_angle
            && !within(a.value(), MAX_MIN_ANGLE_DEG)
        {
            return bad(format!(
                "min_angle_deg: {} must be above 0 and at most {MAX_MIN_ANGLE_DEG}",
                a.value()
            ));
        }
        if let Some(a) = self.surface_angle
            && !within(a.radians(), MAX_SURFACE_ANGLE)
        {
            return bad(format!(
                "surface_angle_rad: {} must be above 0 and at most {MAX_SURFACE_ANGLE}",
                a.radians()
            ));
        }
        if let Some(n) = self.max_nodes.filter(|n| *n < LEAST_NODES) {
            return bad(format!("max_nodes: {n} must be at least {LEAST_NODES}"));
        }
        if self.max_face_points == Some(0) {
            return bad("max_face_points: 0 must be at least 1".into());
        }
        for (name, given) in [
            ("max_find_steps_per_tet", self.max_find_steps_per_tet),
            ("max_place_steps_per_tet", self.max_place_steps_per_tet),
            ("max_put_backs", self.max_put_backs),
            ("max_stalled_rounds", self.max_stalled_rounds),
        ] {
            if given == Some(0) {
                return bad(format!("{name}: 0 must be at least 1"));
            }
        }
        self.grading().check().map_err(|e| match e {
            Error::Failed { detail, .. } => Error::Failed {
                what: "setting",
                detail,
            },
            e => e,
        })
    }

    /// The growth in use.
    fn growth(&self) -> Ratio {
        self.growth.unwrap_or(GRADE_SLOPE)
    }

    /// The limits on the searches in use.
    fn searches(&self) -> Searches {
        let tet = SearchLimits::default();
        Searches {
            tet: SearchLimits {
                find_steps_per_tet: (self.max_find_steps_per_tet).unwrap_or(tet.find_steps_per_tet),
                place_steps_per_tet: (self.max_place_steps_per_tet)
                    .unwrap_or(tet.place_steps_per_tet),
            },
            put_backs: self.max_put_backs.unwrap_or(DEFAULT_PUT_BACKS),
            stalled_rounds: (self.max_stalled_rounds).unwrap_or(DEFAULT_STALLED_ROUNDS),
        }
    }

    /// The surface mesher's part.
    fn grading(&self) -> Grading {
        Grading {
            growth: self.growth(),
            thin_walls: match self.thin_walls {
                ThinWallSetting::Default => Some(ThinWalls::default()),
                ThinWallSetting::Off => None,
                ThinWallSetting::On(walls) => Some(walls),
            },
        }
    }

    /// The surface mesher's parameters at `max_edge` and `chord`.
    fn params(&self, max_edge: Length, chord: DistTol) -> Params {
        let default = Params::default();
        Params {
            chord,
            angle: self.surface_angle.unwrap_or(default.angle),
            sizing: Some(Sizing {
                max_edge,
                min_angle: self
                    .min_angle
                    .unwrap_or(Degrees(SURFACE_MIN_ANGLE_DEG))
                    .angle(),
            }),
            max_points_per_face: (self.max_face_points)
                .map_or(default.max_points_per_face, |n| n as usize),
        }
    }

    /// The most points added where two faces bond.
    fn overlay_budget(&self) -> usize {
        self.max_face_points
            .map_or(OVERLAY_POINT_BUDGET, |n| n as usize)
    }

    /// `e`, of the surfaces or their overlay, with [`Self::max_face_points`] when it is given: their errors give a limit's number and not
    /// its name. A small one leaves the limit on an edge and a boundary as it is, which such an error would not say.
    fn name_points(&self, e: Error) -> Error {
        let Some(n) = self.max_face_points else {
            return e;
        };
        let least = Params::default().max_points_per_face;
        let small = if (n as usize) < least {
            format!(
                ", and only one over {least} raises the limit on an edge's pieces and a boundary's points"
            )
        } else {
            String::new()
        };
        match e {
            Error::Failed { what, detail } => Error::Failed {
                what,
                detail: format!("{detail}; max_face_points is {n}{small}"),
            },
            e => e,
        }
    }

    /// The overlay's smallest angle: the surface's.
    fn overlay_angle(&self) -> AngTol {
        // `check` has refused an angle `AngTol` would.
        self.min_angle
            .and_then(|a| AngTol::new(a.angle().value()).ok())
            .unwrap_or(OVERLAY_MIN_ANGLE)
    }

    /// What `mesh` falls short of in the angle asked for ([`Self::min_angle`]): one text for the whole mesh, or `None` when every
    /// surface triangle reaches it. Nothing is said of the default, given or not, which is one run (E2-04) and aims for 20 degrees without a promise
    /// (spec E4-05, Postconditions).
    fn angle_text(&self, mesh: &VolumeMesh) -> Option<String> {
        let asked = (self.min_angle.map(Degrees::value)).filter(|a| *a != SURFACE_MIN_ANGLE_DEG)?;
        // To a hundredth of a degree, as the text writes it, so that rounding is no shortfall.
        let hundredths = |deg: f64| (deg * 100.0).round();
        let bonds = bonded_triangles(mesh);
        let outside = (mesh.boundary.iter())
            .flat_map(|(tag, tris)| tris.iter().map(move |t| (format!("face {tag}"), *t)));
        let bonded =
            (bonds.iter()).map(|(t, [a, b])| (format!("the face between {a} and {b}"), *t));
        let under = outside
            .chain(bonded)
            .map(|(face, t)| {
                let deg = interface::min_angle(t.map(|i| mesh.nodes[i])).to_degrees();
                (face, t, deg)
            })
            .filter(|(_, _, deg)| hundredths(*deg) < hundredths(asked))
            .collect::<Vec<_>>();
        let (face, t, worst) = (under.iter()).min_by(|a, b| a.2.total_cmp(&b.2))?;
        let faces = under.iter().map(|u| &u.0).collect::<BTreeSet<_>>().len();
        let all = mesh.boundary.values().map(Vec::len).sum::<usize>() + bonds.len();
        let c = t.map(|i| xyz_of(mesh.nodes[i]));
        let [x, y, z] = [0, 1, 2].map(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0);
        Some(format!(
            "min_angle_deg: the surface triangles do not all reach the {asked} degrees asked for. The worst has {:.2} degrees, on \
             {face} near ({x:.3}, {y:.3}, {z:.3}) mm; {} of {all} are under {asked}, on {faces} face(s). Where edges meet at a \
             sharp angle or run close together no mesh reaches it; elsewhere a smaller min_angle_deg or size_mm can help.",
            (worst * 100.0).floor() / 100.0,
            under.len(),
        ))
    }

    /// `e`, of a mesh that failed, with the settings given that are not at their defaults, one of which may be the cause: the mesher's own
    /// errors name none, but for the limits, which name themselves. Never the walls to treat as thin: where they matter, the error is
    /// that of the run without them ([`or_without_cap_of`]).
    fn blame(&self, e: Error) -> Error {
        self.blame_with(e, false)
    }

    /// [`Self::blame`] for a step after the mesh (Tet10), where the thin walls may be the cause too, and `max_nodes`, which may have stopped
    /// the improvement pass.
    fn blame_after(&self, e: Error) -> Error {
        self.blame_with(e, true)
    }

    fn blame_with(&self, e: Error, after: bool) -> Error {
        let mut given = Vec::new();
        // Walls left at the size take the fewest nodes, so they are no cause of a mesh over the limit.
        let over =
            matches!(&e, Error::Failed { detail, .. } if detail.starts_with(NodeLimit::NAME));
        if let Some(a) = self
            .min_angle
            .filter(|a| a.value() != SURFACE_MIN_ANGLE_DEG)
        {
            given.push(format!("min_angle_deg {}", a.value()));
        }
        if let Some(a) = self.surface_angle.filter(|a| *a != Params::default().angle) {
            given.push(format!("surface_angle_rad {}", a.radians()));
        }
        if let Some(g) = self.growth.filter(|g| *g != GRADE_SLOPE) {
            given.push(format!("growth {}", g.value()));
        }
        match self.thin_walls {
            ThinWallSetting::Off if !over => given.push("thin_walls false".to_string()),
            ThinWallSetting::On(w) if after && w != ThinWalls::default() => {
                given.push(thin_walls_text(&w));
            }
            _ => {}
        }
        if let Some(n) = self.max_nodes.filter(|_| after) {
            given.push(format!("max_nodes {n}"));
        }
        match e {
            Error::Failed { what, detail } if !given.is_empty() => Error::Failed {
                what,
                detail: format!(
                    "{detail}; meshed with {}, which may be the cause",
                    given.join(", ")
                ),
            },
            e => e,
        }
    }

    /// Writes the settings given into a run's `params.json` object. `min_angle_deg` is always there, at 20 when not given.
    fn record(&self, params: &mut serde_json::Value) {
        params["min_angle_deg"] = self
            .min_angle
            .map_or(SURFACE_MIN_ANGLE_DEG, Degrees::value)
            .into();
        if let Some(a) = self.surface_angle {
            params["surface_angle_rad"] = a.radians().into();
        }
        if let Some(g) = self.growth {
            params["growth"] = g.value().into();
        }
        if let Some(n) = self.max_nodes {
            params["max_nodes"] = n.into();
        }
        if let Some(n) = self.max_face_points {
            params["max_face_points"] = n.into();
        }
        for (name, given) in [
            ("max_find_steps_per_tet", self.max_find_steps_per_tet),
            ("max_place_steps_per_tet", self.max_place_steps_per_tet),
            ("max_put_backs", self.max_put_backs),
            ("max_stalled_rounds", self.max_stalled_rounds),
        ] {
            if let Some(n) = given {
                params[name] = n.into();
            }
        }
        match self.thin_walls {
            ThinWallSetting::Default => {}
            ThinWallSetting::Off => params["thin_walls"] = false.into(),
            ThinWallSetting::On(walls) => {
                params["thin_walls"] = serde_json::json!({
                    "size_per_thickness": walls.size_per_thickness.value(),
                    "thinnest_per_size": walls.thinnest_per_size.value(),
                });
            }
        }
    }
}

/// `walls` by the names a request has for them.
fn thin_walls_text(walls: &ThinWalls) -> String {
    format!(
        "thin_walls.size_per_thickness {}, thin_walls.thinnest_per_size {}",
        walls.size_per_thickness.value(),
        walls.thinnest_per_size.value()
    )
}

/// The triangles two regions of `mesh` share, each once, with the two regions' names.
fn bonded_triangles(mesh: &VolumeMesh) -> Vec<([usize; 3], [&str; 2])> {
    let Some(first) = mesh.regions.first() else {
        return Vec::new();
    };
    if mesh.regions.iter().all(|r| r == first) {
        return Vec::new();
    }
    let mut open: BTreeMap<[usize; 3], &str> = BTreeMap::new();
    let mut out = Vec::new();
    for (tet, region) in mesh.tets.iter().zip(&mesh.regions) {
        for skip in 0..4 {
            let mut t = [1, 2, 3].map(|k| tet[(skip + k) % 4]);
            t.sort_unstable();
            match open.remove(&t) {
                Some(other) if other != region => out.push((t, [other, region.as_str()])),
                Some(_) => {}
                None => {
                    open.insert(t, region);
                }
            }
        }
    }
    out
}

/// The smallest triangle angle the surface mesh aims for, in degrees (spec E4-09).
const SURFACE_MIN_ANGLE_DEG: f64 = 20.0;
/// The frozen driver's size bound over `h` (ADR-0071): an interior tet is split while it has an edge longer than
/// sqrt 2 times `h`, the top of the band `h / sqrt 2` to `sqrt 2 h` in which doc 14 counts an edge at size (its size
/// share). A bound of `h` itself overshoots: on the slab of `fixtures/heat_load` at 0.1 mm it left the median interior
/// edge at 0.71 `h` with 4.3 times Gmsh's nodes, where sqrt 2 `h` gives a median of 1.00 `h` and 1.8 times (ADR-0071).
const INTERIOR_SIZE_BAND: f64 = std::f64::consts::SQRT_2;
/// The node cap of the volume steps, per surface node (count): far above what the measured solids need (about
/// 1.3 times Gmsh's count), so only a runaway reaches it.
const NODES_PER_SURFACE_NODE: usize = 100;
/// The tool name of the run.
const TOOL: &str = "inhouse";

/// `e` of the volume mesher. A search that went in circles names the setting whose limit ended it, with its value.
fn tet_error(e: TetError) -> Error {
    let detail = match &e {
        TetError::Circling { search, limit, .. } => {
            let name = match search {
                Search::Find => "max_find_steps_per_tet",
                Search::Place => "max_place_steps_per_tet",
            };
            format!("{name}, {limit}: {e}. Another size_mm may avoid it")
        }
        TetError::SplitsStalled { limit, .. } => format!(
            "max_stalled_rounds, {limit}: {e}. A larger max_stalled_rounds tries longer, and another size_mm may avoid it"
        ),
        _ => e.to_string(),
    };
    Error::Failed {
        what: "mesh-tet",
        detail,
    }
}

/// [`tet_error`], which for the node cap under a `growth` smaller than the default's says that a larger one needs fewer nodes.
fn slow_growth_error(e: TetError, growth: Ratio) -> Error {
    let slow = matches!(e, TetError::NodeCap { .. }) && growth.value() < GRADE_SLOPE.value();
    match tet_error(e) {
        Error::Failed { what, detail } if slow => Error::Failed {
            what,
            detail: format!(
                "{detail}; growth is {}, and a larger one needs fewer nodes",
                growth.value()
            ),
        },
        e => e,
    }
}

/// What one solid has of the caller's [`Settings::max_nodes`].
#[derive(Debug, Clone, Copy)]
struct NodeLimit {
    /// The setting: the most nodes of the whole mesh.
    all: u32,
    /// The most this solid may have, its surface included.
    here: usize,
}

impl NodeLimit {
    /// How the text of [`Self::over`] begins.
    const NAME: &'static str = "max_nodes: ";

    /// A mesh that takes more nodes than `all` while it is made: the improvement pass may take some out again.
    fn over(all: u32) -> Error {
        Error::Failed {
            what: "mesh-tet",
            detail: format!(
                "{}making the mesh takes more than the {all} nodes allowed; give a larger max_nodes or a larger size_mm",
                Self::NAME
            ),
        }
    }

    /// `e` as [`Self::over`] when it is the limit's, else by `other`.
    fn named(limit: Option<Self>, e: TetError, other: impl Fn(TetError) -> Error) -> Error {
        match (limit, &e) {
            (Some(l), TetError::NodeCap { .. }) => Self::over(l.all),
            _ => other(e),
        }
    }
}

/// The most nodes the volume steps give a solid whose surface has `surface`: the caller's limit, else [`NODES_PER_SURFACE_NODE`]
/// for each.
fn most_nodes(surface: usize, limit: Option<NodeLimit>) -> usize {
    limit.map_or(surface.saturating_mul(NODES_PER_SURFACE_NODE), |l| l.here)
}

/// How bonded solids share the caller's [`Settings::max_nodes`]: each may add what the others leave.
struct SharedNodes {
    all: u32,
    /// The nodes of each solid's overlaid surface, those shared counted in each.
    surface: Vec<usize>,
    /// The nodes that may be added to the surfaces, all solids together.
    spare: usize,
    /// How many each solid has added so far.
    added: std::cell::RefCell<Vec<usize>>,
}

impl SharedNodes {
    /// # Errors
    /// [`NodeLimit::over`] when the surfaces alone have more than `all`.
    fn new(overlaid: &interface::Overlaid, all: u32) -> Result<Self, Error> {
        let surface: Vec<usize> = overlaid.meshes.iter().map(|m| m.nodes.len()).collect();
        let roots = bonded_roots(&surface, &overlaid.bonds);
        let one_each = roots.iter().enumerate().filter(|(g, r)| g == *r).count();
        let spare = (all as usize)
            .checked_sub(one_each)
            .ok_or_else(|| NodeLimit::over(all))?;
        let added = std::cell::RefCell::new(vec![0; surface.len()]);
        Ok(Self {
            all,
            surface,
            spare,
            added,
        })
    }

    /// What solid `k` may have beside what the others have added.
    fn limit(&self, k: usize) -> NodeLimit {
        let added = self.added.borrow();
        let others = added.iter().sum::<usize>() - added[k];
        NodeLimit {
            all: self.all,
            here: self.surface[k] + self.spare.saturating_sub(others),
        }
    }

    /// Notes that solid `k`'s mesh has `nodes`.
    fn note(&self, k: usize, nodes: usize) {
        self.added.borrow_mut()[k] = nodes.saturating_sub(self.surface[k]);
    }

    /// Forgets the meshes of `solids`, which are to be made again, so that none of them is held to what another had before.
    fn forget(&self, solids: &BTreeSet<usize>) {
        let mut added = self.added.borrow_mut();
        for k in solids {
            added[*k] = 0;
        }
    }
}

/// The sized surface mesh of `solid` (`spec.max_edge`, minimum angle 20 degrees).
#[cfg(test)]
fn sized_surface(solid: &rumi_step::StepSolid, spec: &Spec) -> Result<SurfaceMesh, Error> {
    sized_surface_of(&solid.brep, spec.max_edge)
}

/// The chord a mesh sized at `max_edge` is meshed at (B1, #3325): max(`MESH_CHORD`, `MESH_CHORD_PER_SIZE` x
/// `max_edge`), so `MESH_CHORD` exactly up to 10 mm, and a fixed share of the size above.
pub(crate) fn sized_chord(max_edge: Length) -> DistTol {
    let per_size = rumi_core::tolerance::MESH_CHORD_PER_SIZE.value() * max_edge.value();
    DistTol::new(Length::new(MESH_CHORD.length().value().max(per_size)))
}

/// The sized surface mesh of the first solid of `brep` (`max_edge`, minimum angle 20 degrees, the chord
/// [`sized_chord`]).
fn sized_surface_of(brep: &Brep, max_edge: Length) -> Result<SurfaceMesh, Error> {
    sized_surface_at(brep, max_edge, sized_chord(max_edge), &BTreeMap::new())
}

/// The thin-wall cap (spec E4-05) in one run of the mesher ([`or_without_cap`]).
struct Cap {
    /// Whether the run may use it.
    on: bool,
    /// Whether it did: a solid had a thin wall, and meshing under it changed a surface or failed.
    used: bool,
}

/// `run` with the thin-wall cap and, when that used it and failed, `run` once more without (spec E4-09, the user's "Yes, try
/// without it", 2026-12-23): the cap never refuses a model that meshes without it. The second run's mesh or error is the
/// result; when it is a mesh, the first run's error comes with it, and a warning on stderr says so ([`warn_dropped`]). When it is another
/// error, the first run's goes to stderr, so that neither is lost (#3463).
fn or_without_cap<T>(
    run: impl Fn(&mut Cap) -> Result<T, Error>,
) -> Result<(T, Option<String>), Error> {
    or_without_cap_of(ThinWallSetting::Default, run)
}

/// [`or_without_cap`] for the caller's `thin_walls`: the first run's error then says that the walls they asked for were not made.
fn or_without_cap_of<T>(
    asked: ThinWallSetting,
    run: impl Fn(&mut Cap) -> Result<T, Error>,
) -> Result<(T, Option<String>), Error> {
    let mut cap = Cap {
        on: true,
        used: false,
    };
    match run(&mut cap) {
        Err(first) if cap.used => {
            let again = run(&mut Cap {
                on: false,
                used: false,
            });
            let made = again.map_err(|e| match e {
                Error::Failed { what, detail } if matches!(asked, ThinWallSetting::On(_)) => {
                    Error::Failed {
                        what,
                        detail: format!(
                            "{detail}; this is with thin walls at size_mm; with thin_walls as given it failed too: {first}"
                        ),
                    }
                }
                e => {
                    if e.to_string() != first.to_string() {
                        say(&format!(
                            "note: meshing failed twice. This is the error under the thin-wall cap, and the one without it follows: {first}"
                        ));
                    }
                    e
                }
            })?;
            let mut dropped = first.to_string();
            if let ThinWallSetting::On(walls) = asked {
                dropped += &format!(
                    "; so the thin walls have elements of size_mm, not the ones asked for with {}",
                    thin_walls_text(&walls)
                );
            }
            warn_dropped(&dropped);
            Ok((made, Some(dropped)))
        }
        result => result.map(|made| (made, None)),
    }
}

/// Whether two surfaces are the same to every later stage: equal, and their nodes bit for bit (`==` takes -0.0 for 0.0).
fn same_surface(a: &SurfaceMesh, b: &SurfaceMesh) -> bool {
    a == b
        && a.nodes
            .iter()
            .map(node_bits)
            .eq(b.nodes.iter().map(node_bits))
}

/// Says on stderr that a mesh was made without the thin-wall cap, under which it failed with `error`.
fn warn_dropped(error: &str) {
    say(&format!("warning: {}", dropped_text(error)));
}

/// Puts a line on stderr.
fn say(text: &str) {
    #[cfg(test)]
    SAID.with(|s| s.borrow_mut().push(text.to_string()));
    // Not `eprintln!`, which panics when stderr is closed: the mesh is made.
    let _ = writeln!(std::io::stderr(), "{text}");
}

#[cfg(test)]
thread_local! {
    /// What [`say`] said on this thread.
    static SAID: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn dropped_text(error: &str) -> String {
    format!("meshed without the thin-wall cap, under which it failed: {error}")
}

/// What the run directory `run_dir` of this mesher warns of, as said on stderr when it was made and when it is reused: the
/// gaps of its file ([`rumi_mesh_surf::file_gaps`], ADR-0093), the largest first and at most 20 one by one, then a thin-wall cap it
/// was meshed without, then the walls left past their chord, an improvement pass stopped at its node limit and surface triangles under
/// the caller's [`Settings::min_angle`] (spec E4-09, Run).
/// Empty when there is nothing to warn of. A low angle is not in it: the `mesh` tool reads that off the mesh.
///
/// # Errors
/// `Error::Failed` `"io"` or `"run"`, naming the file, for a note that cannot be read or is not one.
pub fn run_warnings(run_dir: &Path) -> Result<Vec<String>, Error> {
    let mut warnings = gaps::told(&run::read_texts(run_dir, run::GAP_NOTE)?);
    warnings.extend(run::read_cap_note(run_dir)?.map(|e| dropped_text(&e)));
    warnings.extend(run::read_texts(run_dir, run::MESH_NOTES)?);
    Ok(warnings)
}

/// The sized surface mesh of the first solid of `brep` (`max_edge`, minimum angle 20 degrees), every face at `chord`
/// but those of `faces`, each at its own (B2 of #3325).
fn sized_surface_at(
    brep: &Brep,
    max_edge: Length,
    chord: DistTol,
    faces: &BTreeMap<FaceId, DistTol>,
) -> Result<SurfaceMesh, Error> {
    or_without_cap(|cap| surface_in_run(brep, max_edge, chord, faces, cap)).map(|(s, _)| s)
}

/// [`sized_surface_at`] in one run: under the thin-wall cap where `cap` lets it and the solid has a thin wall.
fn surface_in_run(
    brep: &Brep,
    max_edge: Length,
    chord: DistTol,
    faces: &BTreeMap<FaceId, DistTol>,
    cap: &mut Cap,
) -> Result<SurfaceMesh, Error> {
    surface_set_in_run(brep, max_edge, chord, faces, &Settings::default(), cap)
}

/// [`surface_in_run`] with the caller's settings.
fn surface_set_in_run(
    brep: &Brep,
    max_edge: Length,
    chord: DistTol,
    faces: &BTreeMap<FaceId, DistTol>,
    settings: &Settings,
    cap: &mut Cap,
) -> Result<SurfaceMesh, Error> {
    let (id, params) = (first_solid(brep)?, settings.params(max_edge, chord));
    let at = settings.grading();
    let (surface, _, walls) = mesh_alone_graded(brep, id, &params, faces, &at)?;
    if walls.is_empty() || !cap.on {
        return Ok(surface);
    }
    cap.used = true;
    let (capped, _) = mesh_shared_graded(brep, id, &params, faces, &walls, &at)?;
    cap.used = !same_surface(&capped, &surface);
    Ok(capped)
}

fn first_solid(brep: &Brep) -> Result<SolidId, Error> {
    brep.solid_ids().next().ok_or(Error::Failed {
        what: "inhouse",
        detail: "the solid has no shell".into(),
    })
}

/// The parameters of a surface sized at `max_edge` with chord `chord`, its minimum angle 20 degrees.
fn sized_params(max_edge: Length, chord: DistTol) -> Params {
    Settings::default().params(max_edge, chord)
}

/// The largest chord a request meshes at: the default (B1's when not given) or a tag's, whichever is larger. The
/// overlay matches two samplings of a curve within it.
fn largest_chord(chords: &Chords, max_edge: Length) -> DistTol {
    let default = chords.default.unwrap_or_else(|| sized_chord(max_edge));
    let largest = chords
        .by_tag
        .values()
        .map(|c| c.length().value())
        .fold(default.length().value(), f64::max);
    DistTol::new(Length::new(largest))
}

/// `Failed` `chord` for a chord of `chords` that is not finite, not above zero, or over `max_edge` (where it cannot
/// bind: a caller error, not a setting; B2 of #3325). A chord finer than `MESH_CHORD` is taken as given ("Allow
/// finer", 2026-12-16).
fn check_chords(chords: &Chords, max_edge: Length) -> Result<(), Error> {
    let h = max_edge.value();
    let given = chords
        .default
        .iter()
        .map(|c| ("every face".to_string(), c))
        .chain(chords.by_tag.iter().map(|(t, c)| (format!("tag {t:?}"), c)));
    for (of, c) in given {
        let v = c.length().value();
        if !(v.is_finite() && v > 0.0) {
            return Err(Error::Failed {
                what: "chord",
                detail: format!("the chord of {of}, {v} mm, must be finite and above zero"),
            });
        }
        if v > h {
            return Err(Error::Failed {
                what: "chord",
                detail: format!(
                    "the chord of {of}, {v} mm, is over the size {h} mm, where it cannot bind"
                ),
            });
        }
    }
    Ok(())
}

/// The caller's chords resolved onto named solids (B2 of #3325): every face's chord but those given by tag, and per
/// solid the faces a tag names, each at its tag's chord; with the caller's settings.
struct Resolved {
    default: DistTol,
    faces: Vec<BTreeMap<FaceId, DistTol>>,
    largest: DistTol,
    settings: Settings,
}

impl Resolved {
    /// The same, as the chords a mesh's faces are made at.
    fn face_chords(&self) -> tet10::FaceChords {
        tet10::FaceChords {
            default: self.default,
            faces: self.faces.clone(),
        }
    }
}

/// Resolves `chords` onto `solids` by each face's mesh tag: its own tag or `brep:<i>`, and with several solids
/// [`assembly_tag`]'s `brep:<k>:<i>`. `Failed` `chord` for a value [`check_chords`] refuses or a tag no face has, so a
/// mistyped tag never silently gets the default.
fn resolve_chords(
    solids: &[(&Brep, &str)],
    max_edge: Length,
    chords: &Chords,
) -> Result<Resolved, Error> {
    check_chords(chords, max_edge)?;
    let several = solids.len() > 1;
    let mut found: BTreeSet<&str> = BTreeSet::new();
    let mut faces = Vec::with_capacity(solids.len());
    for (k, (brep, _)) in solids.iter().enumerate() {
        let mut given = BTreeMap::new();
        if !chords.by_tag.is_empty() {
            for id in brep.solid_ids().take(1) {
                for &s in &brep.solid(id).shells {
                    for &f in &brep.shell(s).faces {
                        let own = brep
                            .face(f)
                            .tag
                            .clone()
                            .unwrap_or_else(|| format!("brep:{}", f.index()));
                        let tag = if several { assembly_tag(k, &own) } else { own };
                        if let Some((t, &c)) = chords.by_tag.get_key_value(tag.as_str()) {
                            given.insert(f, c);
                            found.insert(t.as_str());
                        }
                    }
                }
            }
        }
        faces.push(given);
    }
    if let Some(tag) = chords.by_tag.keys().find(|t| !found.contains(t.as_str())) {
        return Err(Error::Failed {
            what: "chord",
            detail: format!("a chord is given for tag {tag:?}, which no face of the request has"),
        });
    }
    Ok(Resolved {
        default: chords.default.unwrap_or_else(|| sized_chord(max_edge)),
        faces,
        largest: largest_chord(chords, max_edge),
        settings: Settings::default(),
    })
}

/// Writes `chords` into a run's `params.json` object: `chord_mm` when every face's is given, `chord_by_tag` (sorted by
/// tag) when a tag's is; nothing when none is, so a run of B1's chord keeps the bytes and the id it had.
fn record_chords(params: &mut serde_json::Value, chords: &Chords) {
    if let Some(c) = chords.default {
        params["chord_mm"] = c.length().value().into();
    }
    if !chords.by_tag.is_empty() {
        params["chord_by_tag"] = chords
            .by_tag
            .iter()
            .map(|(t, c)| serde_json::json!({"tag": t, "chord_mm": c.length().value()}))
            .collect::<Vec<_>>()
            .into();
    }
}

/// The bits of a node's coordinates, to compare nodes exactly.
fn node_bits(p: &rumi_core::units::Point3) -> [u64; 3] {
    [
        p.x.value().to_bits(),
        p.y.value().to_bits(),
        p.z.value().to_bits(),
    ]
}

/// A triangle's corners rotated to start at the smallest id, so the winding is kept and the rotation is not.
fn canonical(t: [usize; 3]) -> [usize; 3] {
    let k = (0..3).min_by_key(|&i| t[i]).unwrap_or(0);
    [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]
}

/// Whether the triangles `got` are the triangles `want`, except for quads that carry their other diagonal: the
/// triangles lost and gained pair off two for two, each pair the same four nodes and the same directed outline edges
/// (so the winding is kept), every lost and every gained triangle in exactly one pair. By node id only (ADR-0007).
fn same_but_swapped_quads(want: &[[usize; 3]], got: &[[usize; 3]]) -> bool {
    let set = |ts: &[[usize; 3]]| -> Option<BTreeSet<[usize; 3]>> {
        let s: BTreeSet<[usize; 3]> = ts.iter().map(|&t| canonical(t)).collect();
        (s.len() == ts.len()).then_some(s)
    };
    let (Some(want), Some(got)) = (set(want), set(got)) else {
        return false;
    };
    let lost: Vec<[usize; 3]> = want.difference(&got).copied().collect();
    let gained: BTreeSet<[usize; 3]> = got.difference(&want).copied().collect();
    if lost.len() != gained.len() {
        return false;
    }
    // Every lost triangle must have exactly one neighbour (opposite directed shared edge) among the lost whose
    // quad's other diagonal is two gained triangles; each gained triangle is then used in one pair.
    let mut used: BTreeSet<[usize; 3]> = BTreeSet::new();
    for (i, a) in lost.iter().enumerate() {
        let mut found: Vec<[[usize; 3]; 2]> = Vec::new();
        for (j, b) in lost.iter().enumerate() {
            if i == j {
                continue;
            }
            for k in 0..3 {
                let (u, v, w) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
                for l in 0..3 {
                    if b[l] == v && b[(l + 1) % 3] == u {
                        let x = b[(l + 2) % 3];
                        let (s1, s2) = (canonical([x, v, w]), canonical([w, u, x]));
                        if gained.contains(&s1) && gained.contains(&s2) {
                            found.push([s1, s2]);
                        }
                    }
                }
            }
        }
        let [pair] = found.as_slice() else {
            return false;
        };
        for t in pair {
            used.insert(*t);
        }
    }
    // `used` is a set: a pair is found from both of its lost triangles, so each gained triangle is inserted twice
    // and counts once. Every gained triangle used means the pairs cover `gained` exactly.
    used.len() == gained.len()
}

/// Whether every quad of two `want` triangles that `got` carries on its other diagonal (`same_but_swapped_quads`'s
/// pairs) has its two `want` triangles within `FEATURE_ANGLE` ([`within_mesh_angle`]): a swap E4-08 may make, whatever
/// made it (spec E4-09, CR #3324). A lost triangle with no such pair is left to `same_but_swapped_quads`.
fn swapped_quads_within_mesh_angle(
    nodes: &[rumi_core::units::Point3],
    want: &[[usize; 3]],
    got: &[[usize; 3]],
) -> bool {
    let want_set: BTreeSet<[usize; 3]> = want.iter().map(|&t| canonical(t)).collect();
    let got_set: BTreeSet<[usize; 3]> = got.iter().map(|&t| canonical(t)).collect();
    let lost: Vec<[usize; 3]> = want_set.difference(&got_set).copied().collect();
    let gained: BTreeSet<[usize; 3]> = got_set.difference(&want_set).copied().collect();
    for (i, a) in lost.iter().enumerate() {
        for b in &lost[i + 1..] {
            for k in 0..3 {
                let (u, v, w) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
                for l in 0..3 {
                    if b[l] == v && b[(l + 1) % 3] == u {
                        let x = b[(l + 2) % 3];
                        let swapped = gained.contains(&canonical([x, v, w]))
                            && gained.contains(&canonical([w, u, x]));
                        if swapped && !within_mesh_angle(nodes, *a, *b) {
                            return false;
                        }
                    }
                }
            }
        }
    }
    true
}

/// Refuses a volume mesh whose boundary is not the surface mesh: its first `recovered.len()` nodes are `recover`'s,
/// bit for bit (so a later merge by node id holds; they may differ from the surface's by up to `PLANAR_SNAP`, which
/// `recover` snaps by design), the face tags are the surface's, and every tag has the surface's triangles by id, with
/// the same winding, except (spec E4-09): on a tag not in `strict`, each flat patch of two or more triangles is
/// compared as a whole, any triangulation of it with `recover`'s reported Steiner points (the recovered nodes past the
/// surface's) on its outline or inside it ([`tiles_patch`], CR #3223 decisions 4 and 5); a triangle of its own may be split at reported
/// points on its edges, undone first ([`unsplit`], CR #3223), each reported point within `PLANAR_SNAP` of its edge
/// or, inside a flat patch, of its plane (CR #3249), and two such triangles may carry their quad's other
/// diagonal (`same_but_swapped_quads`) when the quad's two surface triangles are within `FEATURE_ANGLE`
/// ([`swapped_quads_within_mesh_angle`], CR #3324); a quad that holds a reported point may carry its other diagonal too, when the
/// two triangles it gives back are within `FEATURE_ANGLE` and they, once the point is undone, are each the surface's or
/// half of a quad of two surface triangles within `FEATURE_ANGLE` on its other diagonal (the restoring step's wall swap,
/// [`unswap_at`], [`surface_or_legal_swap`], CR #3300). Any
/// other boundary change of `recover` shows up in the triangles.
#[cfg(test)]
fn check_boundary(
    surface: &SurfaceMesh,
    recovered: &[rumi_core::units::Point3],
    mesh: &VolumeMesh,
) -> Result<(), Error> {
    check_boundary_strict(surface, recovered, mesh, &BTreeSet::new())
}

/// Whether triangles `p` and `q` have outward normals within `FEATURE_ANGLE` of each other, in `f64` as E4-08 step 1's
/// wall swap tests the two triangles it swaps (`rumi_mesh_tet::restore`'s `swap_diagonal`; CR #3300). A tolerance
/// test, not a topological decision; a degenerate triangle (NaN) is not within.
fn within_mesh_angle(nodes: &[rumi_core::units::Point3], p: [usize; 3], q: [usize; 3]) -> bool {
    let xyz = |v: usize| [nodes[v].x.value(), nodes[v].y.value(), nodes[v].z.value()];
    let normal = |t: [usize; 3]| {
        let (a, b, c) = (xyz(t[0]), xyz(t[1]), xyz(t[2]));
        let (u, w) = (
            [0, 1, 2].map(|i| b[i] - a[i]),
            [0, 1, 2].map(|i| c[i] - a[i]),
        );
        [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ]
    };
    let (np, nq) = (normal(p), normal(q));
    let d = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cos = d(np, nq) / (d(np, np) * d(nq, nq)).sqrt();
    !cos.is_nan() && cos >= rumi_core::tolerance::FEATURE_ANGLE.radians().cos()
}

/// Whether `t` is a triangle of `surface`, or one of the two triangles of a quad of two `surface` triangles (`lost`
/// from the mesh) on its other diagonal, those two within `FEATURE_ANGLE`: a wall swap E4-08 may make (CR #3300).
fn surface_or_legal_swap(
    nodes: &[rumi_core::units::Point3],
    surface: &BTreeSet<[usize; 3]>,
    lost: &[[usize; 3]],
    t: [usize; 3],
) -> bool {
    let t = canonical(t);
    if surface.contains(&t) {
        return true;
    }
    lost.iter().any(|&a| {
        lost.iter().any(|&b| {
            (0..3).any(|k| {
                let (u, v, w) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
                (0..3).any(|l| {
                    b[l] == v && b[(l + 1) % 3] == u && {
                        let x = b[(l + 2) % 3];
                        (t == canonical([x, v, w]) || t == canonical([w, u, x]))
                            && within_mesh_angle(nodes, a, b)
                    }
                })
            })
        })
    })
}

/// The live triangles of a split's triangle list, by their index (`unsplit`'s working set).
type Live = Vec<Option<(usize, [usize; 3])>>;

/// At reported point `s`, whose live triangles are not the `target` count a split leaves (4, or 2 for a
/// point on a flat patch's chain), undo wall swaps (E4-08 step 1's `swap_diagonal`; spec E4-09 as amended by CR #3300) one at a time. A swap is two live
/// triangles of one tag that share an edge, wound one way, whose quad has four distinct nodes and has `s` on one of its
/// diagonals; undoing it puts the quad's other diagonal back. It is undone only if the two triangles it gives back
/// have outward normals within `FEATURE_ANGLE` of each other (the restoring step's own condition, checked here), each
/// undo moves the count one step toward `target`, and at most `|count - target|` undos are made; where several qualify,
/// the orders are searched depth-first in triangle order and an undo after which the point cannot reach a split is
/// backed out (#3342: the first one found may be a legal swap that no second one completes). The point's new
/// triangle ids when it reaches `target` with a fan `unsplit` then undoes; `None` (refused) otherwise. The ids of the
/// triangles it gives back go into `put_back`: they, and what they merge into, must pass [`surface_or_legal_swap`].
#[allow(clippy::too_many_arguments)]
fn unswap_at(
    tris: &mut Live,
    at: &mut BTreeMap<usize, Vec<usize>>,
    put_back: &mut BTreeSet<usize>,
    s: usize,
    target: usize,
    first: usize,
    end: usize,
    nodes: &[rumi_core::units::Point3],
    snap: f64,
    most: &mut PutBacks,
) -> Option<Vec<usize>> {
    let live = |tris: &Live, at: &BTreeMap<usize, Vec<usize>>| -> Vec<usize> {
        at.get(&s)
            .map(|v| v.iter().copied().filter(|&i| tris[i].is_some()).collect())
            .unwrap_or_default()
    };
    // `t` rotated to start at `v`: the two nodes after it.
    let after = |t: [usize; 3], v: usize| -> Option<(usize, usize)> {
        let k = t.iter().position(|&x| x == v)?;
        Some((t[(k + 1) % 3], t[(k + 2) % 3]))
    };
    let near_planar = |p: [usize; 3], q: [usize; 3]| within_mesh_angle(nodes, p, q);
    let push = |tris: &mut Live, at: &mut BTreeMap<usize, Vec<usize>>, g: usize, t: [usize; 3]| {
        let id = tris.len();
        for &v in &t {
            if v >= first && v < end {
                at.entry(v).or_default().push(id);
            }
        }
        tris.push(Some((g, t)));
    };
    // Whether the point's live triangles are a fan `unsplit` undoes: two of one tag in a row (a chain point, whose
    // chain test follows), or four in a closed fan that pairs by tag with `s` within `PLANAR_SNAP` of the merged edge.
    let undoable = |tris: &Live, ids: &[usize]| -> bool {
        let fan: Vec<(usize, usize, usize)> = ids
            .iter()
            .filter_map(|&i| tris[i].and_then(|(g, t)| after(t, s).map(|(u, v)| (u, v, g))))
            .collect();
        if fan.len() != ids.len() || fan.len() != target {
            return false;
        }
        if target == 2 {
            let (a, b) = (fan[0], fan[1]);
            return a.2 == b.2 && (a.1 == b.0 || b.1 == a.0);
        }
        let step: BTreeMap<usize, (usize, usize)> =
            fan.iter().map(|&(u, v, g)| (u, (v, g))).collect();
        if step.len() != 4 {
            return false;
        }
        let (mut p, mut g) = ([0usize; 4], [0usize; 4]);
        let mut cur = *step.keys().next().expect("four");
        for k in 0..4 {
            let Some(&(n, h)) = step.get(&cur) else {
                return false;
            };
            (p[k], g[k]) = (cur, h);
            cur = n;
        }
        if cur != p[0] {
            return false;
        }
        (0..2).any(|i| {
            g[i] == g[(i + 1) % 4]
                && g[(i + 2) % 4] == g[(i + 3) % 4]
                && !off_segment(nodes, p[i], p[(i + 2) % 4], s, snap)
        })
    };
    let ids = live(tris, at);
    let swaps = ids.len().abs_diff(target);
    let grow = ids.len() < target;
    if swaps == 0 {
        return undoable(tris, &ids).then_some(ids);
    }
    // The put-backs that move the count one step toward `target`, within `FEATURE_ANGLE`, in triangle order: (i, j, the
    // tag, the two triangles given back).
    let put_backs = |tris: &Live, at: &BTreeMap<usize, Vec<usize>>| -> Vec<PutBack> {
        let ids = live(tris, at);
        let mut cands: Vec<PutBack> = Vec::new();
        for &i in &ids {
            let Some((g, t)) = tris[i] else { continue };
            let Some((a, b)) = after(t, s) else { continue };
            if grow {
                // (s, a, b) and (b, a, y): diagonal a-b goes back to s-y, giving (s, a, y) and (s, y, b).
                for (k, e) in tris.iter().enumerate() {
                    let Some((h, u)) = *e else { continue };
                    if k == i || h != g || u.contains(&s) {
                        continue;
                    }
                    if let Some((a2, y)) = after(u, b)
                        && a2 == a
                        && y != s
                    {
                        cands.push((i, k, g, [[s, a, y], [s, y, b]]));
                    }
                }
            } else {
                // (s, a, x) and (s, x, b): diagonal s-x goes back to a-b, giving (s, a, b) and (a, x, b).
                for &j in &ids {
                    let Some((h, u)) = tris[j] else { continue };
                    let Some((x2, b2)) = after(u, s) else {
                        continue;
                    };
                    if j != i && h == g && x2 == b && b2 != a && b2 != s && a != s {
                        cands.push((i, j, g, [[s, a, b2], [a, b, b2]]));
                    }
                }
            }
        }
        cands.retain(|&(_, _, _, [n1, n2])| near_planar(n1, n2));
        cands
    };
    // Depth-first over the orders of the put-backs (#3342): the first sequence of `swaps` of them after which the point
    // undoes. Each frame is a step's candidates and the next to try; `made` holds each step's put-back (i, j, their
    // triangles before it, the triangle count before it) to back it out.
    let mut frames: Vec<(Vec<PutBack>, usize)> = vec![(put_backs(tris, at), 0)];
    let mut made: Vec<Made> = Vec::new();
    let mut tries = 0;
    while let Some(top) = frames.last_mut() {
        let Some(&(i, j, g, [n1, n2])) = top.0.get(top.1) else {
            frames.pop();
            if let Some(m) = made.pop() {
                back_out(tris, at, put_back, m);
            }
            continue;
        };
        if tries == most.limit {
            most.stopped_at = Some(s);
            return None;
        }
        tries += 1;
        top.1 += 1;
        made.push((i, j, tris[i], tris[j], tris.len()));
        tris[i] = None;
        tris[j] = None;
        put_back.extend([tris.len(), tris.len() + 1]);
        push(tris, at, g, n1);
        push(tris, at, g, n2);
        if made.len() < swaps {
            frames.push((put_backs(tris, at), 0));
            continue;
        }
        let now = live(tris, at);
        if undoable(tris, &now) {
            return Some(now);
        }
        if let Some(m) = made.pop() {
            back_out(tris, at, put_back, m);
        }
    }
    None
}

/// The most put-backs [`unswap_at`] may make at one point, and the point where it stopped at that ([`Settings::max_put_backs`]).
struct PutBacks {
    limit: u32,
    stopped_at: Option<usize>,
}

/// A put-back of [`unswap_at`]: the two triangles' ids, their tag and the two triangles it gives back.
type PutBack = (usize, usize, usize, [[usize; 3]; 2]);

/// A put-back [`unswap_at`] made: the two triangles' ids, what they were, and the triangle count before it.
type Made = (
    usize,
    usize,
    Option<(usize, [usize; 3])>,
    Option<(usize, [usize; 3])>,
    usize,
);

/// Backs out the put-back `m` (the last made): the two triangles it gave back go, the two it took return.
fn back_out(
    tris: &mut Live,
    at: &mut BTreeMap<usize, Vec<usize>>,
    put_back: &mut BTreeSet<usize>,
    (i, j, ti, tj, n): Made,
) {
    put_back.retain(|&k| k < n);
    tris.truncate(n);
    for l in at.values_mut() {
        l.retain(|&k| k < n);
    }
    tris[i] = ti;
    tris[j] = tj;
}

/// Each tag's triangles once the splits are undone, and those of them a put-back gave back ([`unswap_at`]).
type Unsplit = (
    BTreeMap<String, Vec<[usize; 3]>>,
    BTreeMap<String, Vec<[usize; 3]>>,
);

/// `boundary` with the splits at the reported Steiner points (nodes `first..end`) undone, newest first (spec E4-09 as
/// amended by CR #3223), each point's wall swaps put back first ([`unswap_at`], CR #3300): each point has exactly four triangles, wound one way around it, and two neighbouring pairs of
/// them, each pair under one tag, merge back into the two triangles of the edge it split. Where both pairings are
/// possible (all four under one tag) the point is taken to split the diagonal it lies nearer to, in `f64`: the other
/// pairing gives the same two triangles' quad on its other diagonal, which the comparison after it accepts on a
/// non-strict tag when its two surface triangles are within `FEATURE_ANGLE` (CR #3324). A point on the outline of a flat patch, which is compared as a whole ([`tiles_patch`], CR #3223
/// decision 4), has only this side's two triangles here: they merge back into one when the patch's chain runs the
/// other way between the same two nodes, the points newer than this one skipped (they are undone already: `chains`,
/// each patch outline chain's nodes in order, and where each reported point is on one). `None` when a triangle has a
/// node at or past `end`, or a point is not such a split, or a point of four triangles is more than `PLANAR_SNAP` from
/// the edge it split (CR #3249; a point on a patch's chain is measured in [`tiles_patch`], against the edge the chain
/// replaces). With them, the triangles that a wall swap's put-back gave back, or that they merged into: each must pass
/// [`surface_or_legal_swap`] (CR #3300). `None` too when a point's put-backs reach the limit of `most`, which then has the point.
fn unsplit(
    boundary: &BTreeMap<String, Vec<[usize; 3]>>,
    nodes: &[rumi_core::units::Point3],
    first: usize,
    end: usize,
    chains: &Chains,
    most: &mut PutBacks,
) -> Option<Unsplit> {
    if first == end {
        let none = boundary.keys().map(|t| (t.clone(), Vec::new())).collect();
        return Some((boundary.clone(), none));
    }
    let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
    let tags: Vec<&String> = boundary.keys().collect();
    let mut tris: Vec<Option<(usize, [usize; 3])>> = Vec::new();
    let mut at: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    // The triangles a put-back gave back, and those they merged into (CR #3300).
    let mut put_back: BTreeSet<usize> = BTreeSet::new();
    type Tris = Vec<Option<(usize, [usize; 3])>>;
    let add = |tris: &mut Tris,
               at: &mut BTreeMap<usize, Vec<usize>>,
               tag: usize,
               t: [usize; 3]|
     -> Option<()> {
        let id = tris.len();
        for &v in &t {
            if v >= end {
                return None;
            }
            if v >= first {
                at.entry(v).or_default().push(id);
            }
        }
        tris.push(Some((tag, t)));
        Some(())
    };
    for (k, ts) in boundary.values().enumerate() {
        for &t in ts {
            add(&mut tris, &mut at, k, t)?;
        }
    }
    let gap = |s: usize, a: usize, b: usize| {
        let d = |u: usize, v: usize| {
            let (p, q) = (&nodes[u], &nodes[v]);
            ((p.x.value() - q.x.value()).powi(2)
                + (p.y.value() - q.y.value()).powi(2)
                + (p.z.value() - q.z.value()).powi(2))
            .sqrt()
        };
        d(a, s) + d(s, b) - d(a, b)
    };
    for s in (first..end).rev() {
        let ids: Vec<usize> = at
            .get(&s)
            .map(|v| v.iter().copied().filter(|&i| tris[i].is_some()).collect())
            .unwrap_or_default();
        if ids.is_empty() {
            continue;
        }
        // A wall swap of the restoring step at this point is undone first (CR #3300).
        let target = if chains.at.contains_key(&s) { 2 } else { 4 };
        let ids = if ids.len() == target {
            ids
        } else {
            unswap_at(
                &mut tris,
                &mut at,
                &mut put_back,
                s,
                target,
                first,
                end,
                nodes,
                snap,
                most,
            )?
        };
        if let [i, j] = ids[..] {
            // (s, u, v) and (s, v, w), one tag: the triangle (u, v, w) split at s on its edge w u.
            let fan = |i: usize| -> Option<(usize, usize, usize)> {
                let (g, t) = tris[i]?;
                let k = t.iter().position(|&v| v == s)?;
                Some((t[(k + 1) % 3], t[(k + 2) % 3], g))
            };
            let (a, b) = (fan(i)?, fan(j)?);
            let ((u, v, g), (_, w, h)) = if a.1 == b.0 {
                (a, b)
            } else if b.1 == a.0 {
                (b, a)
            } else {
                return None;
            };
            // The patch side runs u -> s -> w along its chain, older points and surface nodes only.
            let &(c, k) = chains.at.get(&s)?;
            let chain = &chains.list[c];
            let prev = chain[..k].iter().rev().find(|&&x| x < s)?;
            let next = chain[k + 1..].iter().find(|&&x| x < s)?;
            if g != h || u == w || *prev != u || *next != w {
                return None;
            }
            tris[i] = None;
            tris[j] = None;
            if put_back.contains(&i) || put_back.contains(&j) {
                put_back.insert(tris.len());
            }
            add(&mut tris, &mut at, g, [u, v, w])?;
            continue;
        }
        if ids.len() != 4 {
            return None;
        }
        // Each triangle as (s, u, v): the fan's step u -> v.
        let mut step: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        for &i in &ids {
            let (_, t) = tris[i]?;
            let k = t.iter().position(|&v| v == s)?;
            let (u, v) = (t[(k + 1) % 3], t[(k + 2) % 3]);
            if step.insert(u, (v, i)).is_some() {
                return None;
            }
        }
        let p0 = *step.keys().next()?;
        let (mut p, mut f) = ([0usize; 4], [0usize; 4]);
        let mut cur = p0;
        for k in 0..4 {
            let &(next, i) = step.get(&cur)?;
            (p[k], f[k]) = (cur, i);
            cur = next;
        }
        if cur != p0 {
            return None;
        }
        let tag = |i: usize| tris[i].map(|(g, _)| g);
        let pairs = |i: usize| {
            tag(f[i]) == tag(f[(i + 1) % 4]) && tag(f[(i + 2) % 4]) == tag(f[(i + 3) % 4])
        };
        let i = match (pairs(0), pairs(1)) {
            (true, false) => 0,
            (false, true) => 1,
            (true, true) if gap(s, p[1], p[3]) < gap(s, p[0], p[2]) => 1,
            (true, true) => 0,
            (false, false) => return None,
        };
        // The merge restores the edge p[i] p[i + 2], which `s` split.
        if off_segment(nodes, p[i], p[(i + 2) % 4], s, snap) {
            return None;
        }
        let (ga, gb) = (tag(f[i])?, tag(f[(i + 2) % 4])?);
        for &j in &f {
            tris[j] = None;
        }
        let from =
            |a: usize, b: usize| put_back.contains(&f[a % 4]) || put_back.contains(&f[b % 4]);
        let (ka, kb) = (from(i, i + 1), from(i + 2, i + 3));
        if ka {
            put_back.insert(tris.len());
        }
        if kb {
            put_back.insert(tris.len() + 1);
        }
        add(
            &mut tris,
            &mut at,
            ga,
            [p[i], p[(i + 1) % 4], p[(i + 2) % 4]],
        )?;
        add(
            &mut tris,
            &mut at,
            gb,
            [p[(i + 2) % 4], p[(i + 3) % 4], p[i]],
        )?;
    }
    let mut out: BTreeMap<String, Vec<[usize; 3]>> =
        tags.iter().map(|t| ((*t).clone(), Vec::new())).collect();
    let mut exact = out.clone();
    for (k, e) in tris.into_iter().enumerate() {
        let Some((g, t)) = e else { continue };
        if t.iter().any(|&v| v >= first) {
            return None;
        }
        out.get_mut(tags[g])?.push(t);
        if put_back.contains(&k) {
            exact.get_mut(tags[g])?.push(t);
        }
    }
    Some((out, exact))
}

/// Whether `s` is more than `tol` from the closed segment `a b`, by its `f64` distance (CR #3249): for a reported
/// point, the rounding of `recover`'s split point, a few ulps of its coordinates; the evaluation's own error is of the
/// same order, far under `PLANAR_SNAP`. A NaN distance (a NaN coordinate) is off.
fn off_segment(nodes: &[rumi_core::units::Point3], a: usize, b: usize, s: usize, tol: f64) -> bool {
    let xyz = |v: usize| [nodes[v].x.value(), nodes[v].y.value(), nodes[v].z.value()];
    let dist = segment_distance(xyz(a), xyz(b), xyz(s));
    dist.is_nan() || dist > tol
}

/// The distance from `p` to the closed segment `a b`, in `f64`.
fn segment_distance(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> f64 {
    let e = [0, 1, 2].map(|i| b[i] - a[i]);
    let w = [0, 1, 2].map(|i| p[i] - a[i]);
    let ee = e[0] * e[0] + e[1] * e[1] + e[2] * e[2];
    let t = if ee > 0.0 {
        ((w[0] * e[0] + w[1] * e[1] + w[2] * e[2]) / ee).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let d = [0, 1, 2].map(|i| w[i] - t * e[i]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Whether `s` is more than `tol` from the plane of the patch whose seed triangle is `seed` (CR #3249). The patch's
/// nodes are exactly coplanar with the seed (E4-07 6.0), so the plane is exact; the seed's `f64` normal gives the
/// direction in which `s` is moved. The decision is exact `orient3d` on `s` moved `tol` along that unit normal each
/// way: `s` is within when the two sides differ or exactly one is zero. Rounding the moved points shifts the realized
/// bound by at most a few ulps of the coordinates (about 1e-13 mm on a part of 1 m); an error in the normal's
/// direction moves the points less far from the plane, so it can only tighten the bound. Refused when the seed has
/// no usable normal (zero, subnormal, infinite or NaN length) or both moved points are on its plane (a seed whose
/// vertices are exactly collinear, though rounding gave it a nonzero normal), or a coordinate is NaN.
fn off_plane(nodes: &[rumi_core::units::Point3], seed: [usize; 3], s: usize, tol: f64) -> bool {
    let xyz = |v: usize| [nodes[v].x.value(), nodes[v].y.value(), nodes[v].z.value()];
    let [a, b, c] = seed.map(xyz);
    let (u, w) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let p = xyz(s);
    if !len.is_normal() || p.iter().any(|x| x.is_nan()) {
        return true;
    }
    let moved = |k: f64| {
        let q = [0, 1, 2].map(|i| p[i] + k * tol * n[i] / len);
        rumi_core::units::Point3 {
            x: rumi_core::Length::new(q[0]),
            y: rumi_core::Length::new(q[1]),
            z: rumi_core::Length::new(q[2]),
        }
    };
    let side = |q| orient3d(nodes[seed[0]], nodes[seed[1]], nodes[seed[2]], q);
    side(moved(1.0)) == side(moved(-1.0))
}

/// The outline chains of the flat patches (nodes in order, surface node to surface node through reported points) and,
/// for each reported point on one, its chain and position.
#[derive(Default)]
struct Chains {
    list: Vec<Vec<usize>>,
    at: BTreeMap<usize, (usize, usize)>,
}

/// The flat patches of one tag's triangles `tris` (spec E4-07 step 6.0, computed here rather than read from `recover`):
/// grown from the triangle of least index not yet in a patch, through shared edges, by triangles whose vertices are all
/// on the seed triangle's plane, exact `orient3d` `Zero`. Each patch is its triangles' indices, ascending, so its first
/// is its seed.
fn flat_patches(tris: &[[usize; 3]], nodes: &[rumi_core::units::Point3]) -> Vec<Vec<usize>> {
    let key = |a: usize, b: usize| (a.min(b), a.max(b));
    let mut by_edge: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (i, t) in tris.iter().enumerate() {
        for k in 0..3 {
            by_edge
                .entry(key(t[k], t[(k + 1) % 3]))
                .or_default()
                .push(i);
        }
    }
    let mut done = vec![false; tris.len()];
    let mut out = Vec::new();
    for seed in 0..tris.len() {
        if done[seed] {
            continue;
        }
        done[seed] = true;
        let [a, b, c] = tris[seed].map(|v| nodes[v]);
        let on = |t: &[usize; 3]| {
            t.iter()
                .all(|&v| orient3d(a, b, c, nodes[v]) == Orientation::Zero)
        };
        let mut patch = vec![seed];
        let mut k = 0;
        while k < patch.len() {
            let t = tris[patch[k]];
            k += 1;
            for e in 0..3 {
                for &j in &by_edge[&key(t[e], t[(e + 1) % 3])] {
                    if !done[j] && on(&tris[j]) {
                        done[j] = true;
                        patch.push(j);
                    }
                }
            }
        }
        patch.sort_unstable();
        out.push(patch);
    }
    out
}

/// The directed outline of the triangles `ts` (each edge used once), or `None` when an edge is used other than once
/// or twice in opposite directions, or a triangle repeats a node.
fn outline(ts: &[[usize; 3]]) -> Option<Vec<(usize, usize)>> {
    let mut uses: BTreeMap<(usize, usize), (u32, u32)> = BTreeMap::new();
    for t in ts {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if a == b {
                return None;
            }
            let e = uses.entry((a.min(b), a.max(b))).or_default();
            if a < b {
                e.0 += 1;
            } else {
                e.1 += 1;
            }
        }
    }
    let mut out = Vec::new();
    for ((lo, hi), n) in uses {
        match n {
            (1, 1) => {}
            (1, 0) => out.push((lo, hi)),
            (0, 1) => out.push((hi, lo)),
            _ => return None,
        }
    }
    Some(out)
}

/// Whether the volume's triangles `got` tile the flat patch `want` (its triangles, seed first) exactly once, with the
/// reported points (nodes `first..end`) on its outline or inside it (spec E4-09 as amended by CR #3223 decisions 4
/// and 5):
/// 1. their nodes are the patch's, every one of them, and reported points;
/// 2. their outline, directed, is the patch's with each edge replaced by a chain through reported points, each such
///    point on the chain once (one edge in, one out) or not on the outline at all (inside: `recover`'s second round
///    can split a diagonal of a patch the first round's rounded point divided);
/// 3. every other edge is used twice, in opposite directions;
/// 4. every triangle is wound as the seed, by exact orientation in the patch's plane (projected along the seed
///    normal's largest axis, which drops a coordinate and so is exact; a rounded point a few ulps off the plane does
///    not change a sign).
///
/// Together these tile the polygon of the chains once: the winding number of the outline cycle is each point's count
/// of covering triangles, all wound one way, in the projection, with no tolerance. Then each reported point must lie
/// within `PLANAR_SNAP` of where it belongs (CR #3249): a point on a chain, of the edge the chain replaces
/// ([`off_segment`]); a point inside, of the patch's plane ([`off_plane`], exact), so a tent or a dent is refused. The
/// outline chains when it tiles, `None` when not.
fn tiles_patch(
    want: &[[usize; 3]],
    got: &[[usize; 3]],
    nodes: &[rumi_core::units::Point3],
    first: usize,
    end: usize,
) -> Option<Vec<Vec<usize>>> {
    let own: BTreeSet<usize> = want.iter().flatten().copied().collect();
    let used: BTreeSet<usize> = got.iter().flatten().copied().collect();
    if !own.is_subset(&used)
        || used
            .iter()
            .any(|&v| v >= end || (v < first && !own.contains(&v)))
    {
        return None;
    }
    let mut want_outline = outline(want)?;
    let got_outline = outline(got)?;
    let mut next: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut into: BTreeMap<usize, usize> = BTreeMap::new();
    for &(a, b) in &got_outline {
        next.entry(a).or_default().push(b);
        *into.entry(b).or_default() += 1;
    }
    if used.iter().any(|&v| {
        let edges = (
            next.get(&v).map_or(0, Vec::len),
            into.get(&v).copied().unwrap_or(0),
        );
        v >= first && edges != (1, 1) && edges != (0, 0)
    }) {
        return None;
    }
    let mut traced = Vec::new();
    let mut chains = Vec::new();
    let mut walked = 0;
    for &(a, b) in &got_outline {
        if a >= first {
            continue;
        }
        let mut chain = vec![a, b];
        walked += 1;
        while chain[chain.len() - 1] >= first {
            chain.push(next[&chain[chain.len() - 1]][0]);
            walked += 1;
            if walked > got_outline.len() {
                return None;
            }
        }
        traced.push((a, chain[chain.len() - 1]));
        chains.push(chain);
    }
    traced.sort_unstable();
    want_outline.sort_unstable();
    if walked != got_outline.len() || traced != want_outline {
        return None;
    }
    // Each point within `PLANAR_SNAP` of the edge its chain replaces, or, inside, of the patch's plane (CR #3249).
    let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
    let mut on_chain = BTreeSet::new();
    for chain in &chains {
        let (a, b) = (chain[0], chain[chain.len() - 1]);
        for &v in &chain[1..chain.len() - 1] {
            on_chain.insert(v);
            if off_segment(nodes, a, b, v, snap) {
                return None;
            }
        }
    }
    if used
        .iter()
        .any(|&v| v >= first && !on_chain.contains(&v) && off_plane(nodes, want[0], v, snap))
    {
        return None;
    }
    let xyz = |v: usize| [nodes[v].x.value(), nodes[v].y.value(), nodes[v].z.value()];
    let [a, b, c] = want[0].map(xyz);
    let (u, w) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let normal = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let axis = (0..3)
        .max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))
        .unwrap_or(2);
    let flat = |v: usize| {
        let p = xyz(v);
        rumi_core::units::Point3 {
            x: Length::new(p[(axis + 1) % 3]),
            y: Length::new(p[(axis + 2) % 3]),
            z: Length::new(0.0),
        }
    };
    let apex = rumi_core::units::Point3 {
        x: Length::new(0.0),
        y: Length::new(0.0),
        z: Length::new(1.0),
    };
    let wound = |t: &[usize; 3]| orient3d(flat(t[0]), flat(t[1]), flat(t[2]), apex);
    let seed = wound(&want[0]);
    (seed != Orientation::Zero && got.iter().all(|t| wound(t) == seed)).then_some(chains)
}

/// The patch among `ks` (of `patches`, flat or of one triangle, places in `want`) whose triangles are nearest to the
/// triangle `t`'s centroid, in `f64`: only to choose which patch `t` is compared with when its surface nodes are on more
/// than one (a crease, a corner, or no surface node at all) and none of its directed edges is a surface triangle's
/// (#3336); [`tiles_patch`] and the undo then decide exactly, so a wrong choice is a refusal, never a pass. The
/// distance is to the triangles, not to the plane: a face may have two patches in one plane (#3463).
fn nearest_patch(
    ks: &[usize],
    patches: &[&Vec<usize>],
    want: &[[usize; 3]],
    t: [usize; 3],
    nodes: &[rumi_core::units::Point3],
) -> usize {
    let xyz = |v: usize| [nodes[v].x.value(), nodes[v].y.value(), nodes[v].z.value()];
    let g = t.map(xyz);
    let centroid = [0, 1, 2].map(|i| (g[0][i] + g[1][i] + g[2][i]) / 3.0);
    let gap = |k: usize| {
        (patches[k].iter())
            .map(|&i| triangle_distance(want[i].map(xyz), centroid))
            .fold(f64::INFINITY, f64::min)
    };
    ks.iter()
        .copied()
        .map(|k| (k, gap(k)))
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map_or(ks[0], |(k, _)| k)
}

/// The distance from `p` to the triangle `t`, in `f64`: to its plane where `p` projects into it, else to the nearest of
/// its edges.
fn triangle_distance(t: [[f64; 3]; 3], p: [f64; 3]) -> f64 {
    let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| a[i] - b[i]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let edges = [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
    let over = (edges.iter()).all(|&(a, b)| dot(cross(sub(b, a), sub(p, a)), n) >= 0.0);
    if over && dot(n, n) > 0.0 {
        return dot(n, sub(p, t[0])).abs() / dot(n, n).sqrt();
    }
    (edges.iter())
        .map(|&(a, b)| segment_distance(a, b, p))
        .fold(f64::INFINITY, f64::min)
}

/// As [`check_boundary`], except that the tags in `strict` (the faces the overlay bonded) must have exactly the
/// surface's triangles, no other diagonal: two solids must hold the same triangles there (CR #2614).
#[cfg(test)]
fn check_boundary_strict(
    surface: &SurfaceMesh,
    recovered: &[rumi_core::units::Point3],
    mesh: &VolumeMesh,
    strict: &BTreeSet<String>,
) -> Result<(), Error> {
    check_boundary_within(surface, recovered, mesh, strict, DEFAULT_PUT_BACKS)
}

/// [`check_boundary_strict`] with at most `put_backs` wall swaps undone at one point ([`Settings::max_put_backs`]).
fn check_boundary_within(
    surface: &SurfaceMesh,
    recovered: &[rumi_core::units::Point3],
    mesh: &VolumeMesh,
    strict: &BTreeSet<String>,
    put_backs: u32,
) -> Result<(), Error> {
    let fail = |detail: String| Error::Failed {
        what: "boundary",
        detail,
    };
    let n = recovered.len();
    if mesh.nodes.len() < n
        || recovered
            .iter()
            .zip(&mesh.nodes)
            .any(|(a, b)| node_bits(a) != node_bits(b))
    {
        return Err(fail(
            "the volume mesh's first nodes are not recover's".into(),
        ));
    }
    if !surface.boundary.keys().eq(mesh.boundary.keys()) {
        return Err(fail(
            "the volume mesh's face tags are not the surface mesh's".into(),
        ));
    }
    // The reported Steiner points are the recovered nodes past the surface's (CR #3223).
    let first = surface.nodes.len();
    for tag in strict {
        if let Some(v) = mesh
            .boundary
            .get(tag)
            .and_then(|ts| ts.iter().flatten().find(|&&v| v >= first))
        {
            return Err(fail(format!(
                "a Steiner point (node {v}) on the bonded face {tag}"
            )));
        }
    }
    // On a non-strict tag each flat patch of two or more triangles is compared as a whole (CR #3223 decision 4); the
    // rest, the strict tags and the patches of one triangle, by the splits undone (CR #3223).
    let mut chains = Chains::default();
    // The reported points inside a flat patch, and how many patches or rests use each reported point: one inside a
    // patch is that patch's alone (CR #3223 decision 5).
    let mut inside: BTreeSet<usize> = BTreeSet::new();
    let mut uses: BTreeMap<usize, usize> = BTreeMap::new();
    let mut rest_got: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    let mut rest_want: BTreeMap<&String, Vec<[usize; 3]>> = BTreeMap::new();
    for (tag, want) in &surface.boundary {
        let got = &mesh.boundary[tag];
        if strict.contains(tag) {
            rest_got.insert(tag.clone(), got.clone());
            rest_want.insert(tag, want.clone());
            continue;
        }
        let patches = flat_patches(want, &mesh.nodes);
        let all: Vec<&Vec<usize>> = patches.iter().collect();
        let flat: Vec<&Vec<usize>> = patches.iter().filter(|p| p.len() > 1).collect();
        // Each patch's place among the flat ones, `None` for a patch of one triangle.
        let mut place = Vec::with_capacity(patches.len());
        let mut flats = 0;
        let mut of_node: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        // The patch of each directed edge of the tag's triangles: the surface is closed and wound outward, so a directed
        // edge is one triangle's (#3336).
        let mut of_edge: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        // The same directed edges by their start and by their end node, with their patch (#3342).
        let mut from: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        let mut into: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (k, p) in patches.iter().enumerate() {
            place.push((p.len() > 1).then(|| {
                flats += 1;
                flats - 1
            }));
            let vs: BTreeSet<usize> = p.iter().flat_map(|&i| want[i]).collect();
            for v in vs {
                of_node.entry(v).or_default().push(k);
            }
            for &i in p {
                let w = want[i];
                for j in 0..3 {
                    let (a, b) = (w[j], w[(j + 1) % 3]);
                    of_edge.insert((a, b), k);
                    from.entry(a).or_default().push((b, k));
                    into.entry(b).or_default().push((a, k));
                }
            }
        }
        let mut mine: Vec<Vec<[usize; 3]>> = vec![Vec::new(); flat.len()];
        let mut rest = Vec::new();
        for &t in got {
            // The patches, flat or of one triangle, holding all of `t`'s surface nodes (any, when it has none).
            let mut surface_nodes = t.iter().filter(|&&v| v < first);
            let mut ks: Vec<usize> = match surface_nodes.next() {
                Some(v) => of_node.get(v).cloned().unwrap_or_default(),
                None => (0..patches.len()).collect(),
            };
            for &v in surface_nodes {
                let on = of_node.get(&v).map_or(&[][..], Vec::as_slice);
                ks.retain(|k| on.contains(k));
            }
            // Among several, the patch whose triangle holds one of `t`'s directed edges (the same side of that edge,
            // exact, #3336), else the one whose directed edge an edge of `t` runs along from or to a reported point
            // (#3342), else the nearer patch in `f64` (#3463).
            let by_edge = || {
                (0..3).find_map(|i| {
                    of_edge
                        .get(&(t[i], t[(i + 1) % 3]))
                        .copied()
                        .filter(|k| ks.contains(k))
                })
            };
            // Else, an edge with one reported end m: the patch whose triangle's directed edge it runs along, from m to
            // its end b on a surface edge (a, b), or from its start a to m on (a, b), m within `PLANAR_SNAP` of that
            // edge (a swap inside a split triangle leaves a triangle with no surface edge, #3342).
            let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
            let by_split = || {
                (0..3).find_map(|i| {
                    let (u, v) = (t[i], t[(i + 1) % 3]);
                    let along = |a: usize, b: usize, m: usize, k: usize| {
                        ks.contains(&k) && !off_segment(&mesh.nodes, a, b, m, snap)
                    };
                    if u >= first && v < first {
                        into.get(&v)?
                            .iter()
                            .find(|&&(a, k)| along(a, v, u, k))
                            .map(|&(_, k)| k)
                    } else if u < first && v >= first {
                        from.get(&u)?
                            .iter()
                            .find(|&&(b, k)| along(u, b, v, k))
                            .map(|&(_, k)| k)
                    } else {
                        None
                    }
                })
            };
            let k = match ks.as_slice() {
                [] => None,
                [k] => Some(*k),
                _ => by_edge()
                    .or_else(by_split)
                    .or_else(|| Some(nearest_patch(&ks, &all, want, t, &mesh.nodes))),
            };
            // A patch that holds `t`'s surface nodes need not hold `t`: beside it, half of a wall swap has them too (#3463). Such a half has
            // a directed edge of another patch, or a reported point off this one's plane. The splits undone decide on it.
            let off = |k: usize| {
                let edge = |i: usize| of_edge.get(&(t[i], t[(i + 1) % 3]));
                (0..3).any(|i| edge(i).is_some_and(|other| !ks.contains(other)))
                    || (t.iter().filter(|&&v| v >= first))
                        .any(|&v| off_plane(&mesh.nodes, want[patches[k][0]], v, snap))
            };
            match k
                .filter(|&k| place[k].is_some() && !off(k))
                .and_then(|k| place[k])
            {
                Some(f) => mine[f].push(t),
                None => rest.push(t),
            }
        }
        for (k, p) in flat.iter().enumerate() {
            let want_p: Vec<[usize; 3]> = p.iter().map(|&i| want[i]).collect();
            let Some(found) = tiles_patch(&want_p, &mine[k], &mesh.nodes, first, n) else {
                return Err(fail(format!(
                    "the volume mesh's triangles on a flat patch of {tag} (seed triangle {}) do not tile it",
                    p[0]
                )));
            };
            let on_chain: BTreeSet<usize> = found.iter().flatten().copied().collect();
            let points: BTreeSet<usize> = mine[k]
                .iter()
                .flatten()
                .copied()
                .filter(|&v| v >= first)
                .collect();
            for v in points {
                *uses.entry(v).or_default() += 1;
                if !on_chain.contains(&v) {
                    inside.insert(v);
                }
            }
            for chain in found {
                for (k, &v) in chain.iter().enumerate().filter(|&(_, &v)| v >= first) {
                    match chains.at.get(&v) {
                        None => {
                            chains.at.insert(v, (chains.list.len(), k));
                        }
                        // On two flat patches' chains: the same segment from both sides, the other way.
                        Some(&(c, _)) => {
                            let other = &chains.list[c];
                            if (other[0], other[other.len() - 1])
                                != (chain[chain.len() - 1], chain[0])
                            {
                                return Err(fail(format!(
                                    "the reported point {v} is on two flat patches' outlines at different edges"
                                )));
                            }
                        }
                    }
                }
                chains.list.push(chain);
            }
        }
        let points: BTreeSet<usize> = rest
            .iter()
            .flatten()
            .copied()
            .filter(|&v| v >= first)
            .collect();
        for v in points {
            *uses.entry(v).or_default() += 1;
        }
        rest_got.insert(tag.clone(), rest);
        rest_want.insert(
            tag,
            patches
                .iter()
                .filter(|p| p.len() == 1)
                .map(|p| want[p[0]])
                .collect(),
        );
    }
    if let Some(v) = inside.iter().find(|v| uses.get(v) != Some(&1)) {
        return Err(fail(format!(
            "the reported point {v} is inside a flat patch and on another face too"
        )));
    }
    let mut most = PutBacks {
        limit: put_backs,
        stopped_at: None,
    };
    let undone = unsplit(&rest_got, &mesh.nodes, first, n, &chains, &mut most);
    let (unsplit, put_back) = undone.ok_or_else(|| {
        fail(match most.stopped_at {
            Some(v) => {
                let [x, y, z] = xyz_of(mesh.nodes[v]);
                format!(
                    "max_put_backs, {put_backs}: at the point ({x:.3}, {y:.3}, {z:.3}) mm, no order of undoing the wall swaps that gives the \
                     surface back was found within that many. A larger max_put_backs looks further, and another size_mm may avoid it"
                )
            }
            None => {
                "the volume mesh's boundary triangles are not the surface mesh's split at recover's points".into()
            }
        })
    })?;
    for (tag, want) in &rest_want {
        let got = &unsplit[*tag];
        let same = if strict.contains(*tag) {
            let set = |ts: &[[usize; 3]]| -> BTreeSet<[usize; 3]> {
                ts.iter().map(|&t| canonical(t)).collect()
            };
            want.len() == got.len() && set(want) == set(got)
        } else {
            same_but_swapped_quads(want, got)
                && swapped_quads_within_mesh_angle(&mesh.nodes, want, got)
        };
        // A put-back's triangles are the surface's, or half of a quad on its other diagonal that E4-08 may swap, its
        // two surface triangles within `FEATURE_ANGLE` (CR #3300).
        let surface: BTreeSet<[usize; 3]> = want.iter().map(|&t| canonical(t)).collect();
        let kept: BTreeSet<[usize; 3]> = got.iter().map(|&t| canonical(t)).collect();
        let lost: Vec<[usize; 3]> = surface.difference(&kept).copied().collect();
        let legal = put_back[*tag]
            .iter()
            .all(|&t| surface_or_legal_swap(&mesh.nodes, &surface, &lost, t));
        if !same || !legal {
            return Err(fail(
                "the volume mesh's boundary triangles are not the surface mesh's".into(),
            ));
        }
    }
    Ok(())
}

/// [`told_volume_of`] without its texts.
#[cfg(test)]
fn volume_of(
    surface: &SurfaceMesh,
    strict: &BTreeSet<String>,
    product: &str,
    max_edge: Length,
    truth: Option<&Truth>,
) -> Result<VolumeMesh, Error> {
    told_volume_of(surface, strict, product, max_edge, truth).map(|(mesh, _)| mesh)
}

/// One solid's volume mesh on `surface`, sized at `max_edge`: `recover_split`, `refine_frozen_graded` (no tet outside its
/// exception with an edge over [`INTERIOR_SIZE_BAND`] times `max_edge`, ADR-0071, nor over ADR-0083's field graded from
/// the surface at `GRADE_SLOPE`), `improve`, then the boundary check,
/// the tags in `strict` held to the surface's exact triangles. The region is `product`. With it, the texts of what the
/// mesh falls short in ([`wall_texts`], [`limit_text`]).
///
/// With `truth`, the solid's faces and their chords, a wall quad past its chord is split first ([`split_to_recover`]).
fn told_volume_of(
    surface: &SurfaceMesh,
    strict: &BTreeSet<String>,
    product: &str,
    max_edge: Length,
    truth: Option<&Truth>,
) -> Result<(VolumeMesh, Vec<String>), Error> {
    let frozen = frozen_of(surface, strict, max_edge, truth)?;
    let limit = truth.and_then(|t| t.limit);
    let searches = truth.map_or_else(Searches::default, |t| t.searches);
    finished(frozen, strict, product, None, limit, searches)
}

/// A solid between the two halves of [`told_volume_of`]: the surface its last run took, what `recover_split` made of it,
/// the refined mesh, and the wall quads left past their chord.
type FrozenSolid = (
    SurfaceMesh,
    rumi_mesh_tet::Recovered,
    rumi_mesh_tet::Frozen,
    Vec<LeftWall>,
);

/// The first half of [`told_volume_of`], [`split_to_recover`]: the boundary is final after it (`improve` keeps it).
fn frozen_of(
    surface: &SurfaceMesh,
    strict: &BTreeSet<String>,
    max_edge: Length,
    truth: Option<&Truth>,
) -> Result<FrozenSolid, Error> {
    let mut split = surface.clone();
    let (recovered, frozen, left) = split_to_recover(&mut split, strict, max_edge, truth)?;
    Ok((split, recovered, frozen, left))
}

/// The second half of [`told_volume_of`]: `improve`, then the boundary check. `k` is the solid's place among several, whose
/// texts name its part, `limit` what it has of the caller's `max_nodes`, and `searches` the limits on the check's search.
fn finished(
    (split, recovered, frozen, left): FrozenSolid,
    strict: &BTreeSet<String>,
    product: &str,
    k: Option<usize>,
    limit: Option<NodeLimit>,
    searches: Searches,
) -> Result<(VolumeMesh, Vec<String>), Error> {
    let max_nodes = most_nodes(split.nodes.len(), limit);
    #[cfg(test)]
    let max_nodes = IMPROVE_NODES
        .with(std::cell::Cell::get)
        .map_or(max_nodes, |more| frozen.refined.mesh.nodes.len() + more);
    let improved =
        improve(&frozen.refined, max_nodes).map_err(|e| NodeLimit::named(limit, e, tet_error))?;
    let mut mesh = improved.refined.mesh;
    mesh.regions = vec![product.to_string(); mesh.tets.len()];
    check_boundary_within(
        &split,
        &recovered.mesh.nodes,
        &mesh,
        strict,
        searches.put_backs,
    )?;
    let part = k.map_or_else(String::new, |_| format!("part {product:?}, "));
    let mut texts = wall_texts(&left, &part, |tag| {
        k.map_or_else(|| tag.to_string(), |k| assembly_tag(k, tag))
    });
    if improved.ops.capped {
        texts.push(match limit {
            Some(l) => format!(
                "{part}the improvement pass stopped adding nodes at max_nodes, {}, so some elements may keep a lower angle than \
                 they could have. A larger max_nodes may avoid it.",
                l.all
            ),
            None => limit_text(&part, max_nodes),
        });
    }
    Ok((mesh, texts))
}

/// The text of each face with wall quads in `left`, in tag order: how many, how far off the true surface the worst is, its place and the
/// chord. `part` starts each (empty for a model of one solid), and `name` is a tag as the mesh has it.
fn wall_texts(left: &[LeftWall], part: &str, name: impl Fn(&str) -> String) -> Vec<String> {
    let mut faces: BTreeMap<&str, Vec<&LeftWall>> = BTreeMap::new();
    for wall in left {
        faces.entry(&wall.quad.tag).or_default().push(wall);
    }
    faces
        .iter()
        .filter_map(|(tag, walls)| {
            let worst = walls.iter().max_by(|a, b| a.off.total_cmp(&b.off))?;
            // Rounded before it is written, with no "-0.000".
            let [x, y, z] = worst.quad.at.map(|c| (c * 1e3).round() / 1e3 + 0.0);
            Some(format!(
                "{part}face {}: the mesh is still up to {} mm off the true surface after {WALL_SPLIT_ROUNDS} rounds of \
                 splitting, more than the {} mm chord, at {} wall quad(s), the worst near ({x:.3}, {y:.3}, {z:.3}) mm. Use \
                 smaller elements if that face matters.",
                name(tag),
                gaps::digits(worst.off, 3),
                gaps::digits(worst.chord, 2),
                walls.len(),
            ))
        })
        .collect()
}

/// The text of an improvement pass that added no more nodes at its limit of `max_nodes`.
fn limit_text(part: &str, max_nodes: usize) -> String {
    format!(
        "{part}the improvement pass stopped adding nodes at its limit of {max_nodes} nodes ({NODES_PER_SURFACE_NODE} for each \
         node of the surface), so some elements may keep a lower angle than they could have. Another element size may avoid it."
    )
}

/// Says each of `texts` on stderr.
fn warn_texts(texts: &[String]) {
    for text in texts {
        // Not `eprintln!`, which panics when stderr is closed: the mesh is made.
        let _ = writeln!(std::io::stderr(), "warning: {text}");
    }
}

#[cfg(test)]
thread_local! {
    /// How many volumes this thread refined in [`split_to_recover`].
    static REFINEMENTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The rounds of [`split_to_recover`] in place of `WALL_SPLIT_ROUNDS`, to leave a wall past its chord.
    static SPLIT_ROUNDS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// The nodes [`finished`]'s improvement pass may add in place of its real limit.
    static IMPROVE_NODES: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// `recover_split`, the wall swap (`restore_walls`) and the frozen refinement (`refine_restored_graded`) of `surface` (no tet outside its exception with an edge over
/// [`INTERIOR_SIZE_BAND`] times `max_edge`, ADR-0071, nor over ADR-0083's field at `GRADE_SLOPE`). With `truth`, the solid's faces and chords, spec E4-09's split
/// to recover (#3364, the user's "Split to recover", 2026-12-16): for at most `WALL_SPLIT_ROUNDS` rounds while a
/// wall quad of a tag not in `strict` carries its other diagonal (E4-08 step 1's wall swap) with a triangle whose
/// centroid is farther from the true surface than its face's chord, each such quad of `surface` is split at the
/// true-surface point nearest the midpoint of that diagonal (its two triangles become the four around the point, wound
/// as they were) and the recovery and the swap run again. The test comes before the refinement, which never changes a wall, so only
/// the last surface is refined (CR #3488). A quad still past its chord after the rounds is kept, and returned. `surface` is left as the
/// last run's input, so the boundary check compares against it.
fn split_to_recover(
    surface: &mut SurfaceMesh,
    strict: &BTreeSet<String>,
    max_edge: Length,
    truth: Option<&Truth>,
) -> Result<
    (
        rumi_mesh_tet::Recovered,
        rumi_mesh_tet::Frozen,
        Vec<LeftWall>,
    ),
    Error,
> {
    let most = WALL_SPLIT_ROUNDS;
    #[cfg(test)]
    let most = SPLIT_ROUNDS.with(std::cell::Cell::get).unwrap_or(most);
    let bound = Length::new(max_edge.value() * INTERIOR_SIZE_BAND);
    let limit = truth.and_then(|t| t.limit);
    let Searches {
        tet: searches,
        stalled_rounds,
        ..
    } = truth.map_or_else(Searches::default, |t| t.searches);
    let mut rounds = 0;
    loop {
        let max_nodes = most_nodes(surface.nodes.len(), limit);
        let recovered =
            recover_split_within(surface, &[], stalled_rounds, searches).map_err(tet_error)?;
        let restored = restore_walls(&recovered, max_nodes)
            .map_err(|e| NodeLimit::named(limit, e, tet_error))?;
        let past = match truth {
            Some(truth) => {
                walls_past_chord(surface, restored.nodes(), restored.walls(), strict, truth)?
            }
            None => Vec::new(),
        };
        if past.is_empty() || rounds >= most {
            #[cfg(test)]
            REFINEMENTS.with(|n| n.set(n.get() + 1));
            let growth = truth.map_or(GRADE_SLOPE, |t| t.growth);
            let radius_edge = DEFAULT_RADIUS_EDGE;
            let frozen = refine_restored_graded_within(
                restored,
                radius_edge,
                bound,
                growth,
                max_nodes,
                searches,
            )
            .map_err(|e| NodeLimit::named(limit, e, |e| slow_growth_error(e, growth)))?;
            return Ok((recovered, frozen, past));
        }
        for wall in past {
            split_quad(surface, &wall.quad);
        }
        rounds += 1;
    }
}

/// One solid's faces by the tags its surface mesh carries, each tag's chord, how fast its elements may grow, the most nodes the
/// caller lets it have, and the limits on the searches, for [`split_to_recover`].
struct Truth<'a> {
    brep: &'a Brep,
    faces: BTreeMap<String, Vec<FaceId>>,
    chord: BTreeMap<String, f64>,
    growth: Ratio,
    limit: Option<NodeLimit>,
    searches: Searches,
}

impl<'a> Truth<'a> {
    /// Solid `k`'s faces of `brep` under their own tag (`brep:<i>` when untagged) and their assembly tag
    /// ([`assembly_tag`]), each tag at the smallest chord its faces were meshed at (`faces`, else `default`).
    fn new(brep: &'a Brep, k: usize, default: DistTol, chords: &BTreeMap<FaceId, DistTol>) -> Self {
        let mut faces: BTreeMap<String, Vec<FaceId>> = BTreeMap::new();
        let mut chord: BTreeMap<String, f64> = BTreeMap::new();
        for (own, f) in face_tags_all(brep) {
            let c = chords.get(&f).unwrap_or(&default).length().value();
            let assembled = assembly_tag(k, &own);
            for tag in [own, assembled] {
                let list = faces.entry(tag.clone()).or_default();
                if !list.contains(&f) {
                    list.push(f);
                }
                chord.entry(tag).and_modify(|v| *v = v.min(c)).or_insert(c);
            }
        }
        Self {
            brep,
            faces,
            chord,
            growth: GRADE_SLOPE,
            limit: None,
            searches: Searches::default(),
        }
    }

    /// The same, growing at `growth`.
    fn growing(self, growth: Ratio) -> Self {
        Self { growth, ..self }
    }

    /// The same, with at most the nodes of `limit`.
    fn within(self, limit: Option<NodeLimit>) -> Self {
        Self { limit, ..self }
    }

    /// The same, with these limits on the searches.
    fn searching(self, searches: Searches) -> Self {
        Self { searches, ..self }
    }

    /// The point of `tag`'s faces nearest `p`, and its distance; `None` for a tag with no face.
    fn nearest(&self, tag: &str, p: [f64; 3]) -> Result<Option<([f64; 3], f64)>, Error> {
        let mut best: Option<([f64; 3], f64)> = None;
        for &f in self.faces.get(tag).into_iter().flatten() {
            let c = rumi_brep::query::closest_point(self.brep, f, point_of(p))?;
            if best.is_none_or(|(_, d)| c.distance.value() < d) {
                best = Some((xyz_of(c.point), c.distance.value()));
            }
        }
        Ok(best)
    }
}

/// Every face of the first solid of `brep` with its own mesh tag (its tag, else `brep:<i>`), as the surface mesher
/// writes it; a tag may name several faces.
fn face_tags_all(brep: &Brep) -> Vec<(String, FaceId)> {
    let mut out = Vec::new();
    for id in brep.solid_ids().take(1) {
        for &s in &brep.solid(id).shells {
            for &f in &brep.shell(s).faces {
                let tag = brep
                    .face(f)
                    .tag
                    .clone()
                    .unwrap_or_else(|| format!("brep:{}", f.index()));
                out.push((tag, f));
            }
        }
    }
    out
}

fn xyz_of(p: rumi_core::units::Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn point_of(p: [f64; 3]) -> rumi_core::units::Point3 {
    rumi_core::units::Point3 {
        x: Length::new(p[0]),
        y: Length::new(p[1]),
        z: Length::new(p[2]),
    }
}

fn sorted3(t: [usize; 3]) -> [usize; 3] {
    let mut k = t;
    k.sort_unstable();
    k
}

/// A wall quad of `surface` that recovery left on its other diagonal past its face's chord: the tag, the surface's
/// diagonal, and the true-surface point nearest the midpoint of the diagonal the volume mesh carries.
struct PastChord {
    tag: String,
    diagonal: (usize, usize),
    at: [f64; 3],
}

/// A wall quad past its face's chord, and by how much.
struct LeftWall {
    quad: PastChord,
    /// How far the farther of its two triangles' centroids is from the true surface, mm.
    off: f64,
    /// The chord its face was meshed at, mm.
    chord: f64,
}

/// [`walls_past_chord`]'s quads alone.
#[cfg(test)]
fn past_chord(
    surface: &SurfaceMesh,
    nodes: &[rumi_core::units::Point3],
    walls: &BTreeMap<String, Vec<[usize; 3]>>,
    strict: &BTreeSet<String>,
    truth: &Truth,
) -> Result<Vec<PastChord>, Error> {
    let past = walls_past_chord(surface, nodes, walls, strict, truth)?;
    Ok(past.into_iter().map(|wall| wall.quad).collect())
}

/// The wall quads of `walls` over `nodes` (recovered from `surface`, after the wall swap) on their other diagonal past their face's chord
/// ([`split_to_recover`]), in tag then triangle order.
fn walls_past_chord(
    surface: &SurfaceMesh,
    nodes: &[rumi_core::units::Point3],
    walls: &BTreeMap<String, Vec<[usize; 3]>>,
    strict: &BTreeSet<String>,
    truth: &Truth,
) -> Result<Vec<LeftWall>, Error> {
    let n = surface.nodes.len();
    let xyz = |i: usize| xyz_of(nodes[i]);
    let mut out = Vec::new();
    for (tag, tris) in walls {
        if strict.contains(tag) {
            continue;
        }
        let Some(&chord) = truth.chord.get(tag) else {
            continue;
        };
        let theirs = surface.boundary.get(tag).map(Vec::as_slice).unwrap_or(&[]);
        let own: BTreeSet<[usize; 3]> = theirs.iter().map(|&t| sorted3(t)).collect();
        let changed: Vec<[usize; 3]> = tris
            .iter()
            .filter(|&&t| !own.contains(&sorted3(t)) && t.iter().all(|&v| v < n))
            .copied()
            .collect();
        let mut used = BTreeSet::new();
        for (i, a) in changed.iter().enumerate() {
            for b in &changed[i + 1..] {
                let shared: Vec<usize> = a.iter().copied().filter(|v| b.contains(v)).collect();
                if shared.len() != 2 {
                    continue;
                }
                let (Some(&pa), Some(&pb)) = (
                    a.iter().find(|v| !b.contains(v)),
                    b.iter().find(|v| !a.contains(v)),
                ) else {
                    continue;
                };
                // The surface's own diagonal is the other one, its two triangles the quad's.
                let (u, v) = (pa.min(pb), pa.max(pb));
                let halves = theirs
                    .iter()
                    .filter(|t| t.contains(&u) && t.contains(&v))
                    .filter(|t| t.contains(&shared[0]) || t.contains(&shared[1]))
                    .count();
                if halves != 2 || !used.insert((u, v)) {
                    continue;
                }
                let mut worst = 0.0_f64;
                for t in [a, b] {
                    let c = [0, 1, 2].map(|k| t.iter().map(|&i| xyz(i)[k]).sum::<f64>() / 3.0);
                    if let Some((_, d)) = truth.nearest(tag, c)? {
                        worst = worst.max(d);
                    }
                }
                if worst <= chord {
                    continue;
                }
                let (p, q) = (xyz(shared[0]), xyz(shared[1]));
                let mid = [0, 1, 2].map(|k| (p[k] + q[k]) / 2.0);
                if let Some((at, _)) = truth.nearest(tag, mid)? {
                    out.push(LeftWall {
                        quad: PastChord {
                            tag: tag.clone(),
                            diagonal: (u, v),
                            at,
                        },
                        off: worst,
                        chord,
                    });
                }
            }
        }
    }
    Ok(out)
}

/// Splits the two triangles of `q.tag` on the diagonal `q.diagonal` at a new node `q.at` (appended): each becomes two,
/// wound as it was.
fn split_quad(surface: &mut SurfaceMesh, q: &PastChord) {
    let m = surface.nodes.len();
    surface.nodes.push(point_of(q.at));
    let (u, v) = q.diagonal;
    let Some(tris) = surface.boundary.get_mut(&q.tag) else {
        return;
    };
    let mut added = Vec::new();
    for t in tris.iter_mut() {
        if !(t.contains(&u) && t.contains(&v)) {
            continue;
        }
        // Rotate so the diagonal is the first edge, in the triangle's own direction.
        let r = (0..3)
            .find(|&r| {
                let (a, b) = (t[r], t[(r + 1) % 3]);
                (a == u && b == v) || (a == v && b == u)
            })
            .expect("the diagonal is an edge");
        let (a, b, c) = (t[r], t[(r + 1) % 3], t[(r + 2) % 3]);
        *t = [a, m, c];
        added.push([m, b, c]);
    }
    tris.extend(added);
}

/// Every `rumi-validate` check ran and passed.
fn validated(mesh: VolumeMesh) -> Result<VolumeMesh, Error> {
    let report = mesh.validate();
    if !report.is_pass() || !Check::ALL.iter().all(|c| report.ran().contains(c)) {
        return Err(Error::Failed {
            what: "invalid mesh",
            detail: report.to_string(),
        });
    }
    Ok(mesh)
}

/// The root of `i` in the union-find `parent`, the smaller id of a set being its root.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// The assembly tag of the generated tag `brep:<i>` of solid `k` (ADR-0054); a given tag is kept.
fn assembly_tag(k: usize, tag: &str) -> String {
    match tag.strip_prefix("brep:") {
        Some(i) if !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()) => {
            format!("brep:{k}:{i}")
        }
        _ => tag.to_string(),
    }
}

/// The sized surfaces of several solids, overlaid ([`interface::overlay`]): the surfaces their volume meshes start
/// from. Each solid is meshed at its size first; then, where a solid of a [`facing_groups`] group has a thin wall (row
/// graded-surface), every solid of the group is meshed again under the thin walls of all of them. A shared edge is then cut
/// alike on both sides, however far through the group the wall is.
///
/// Where the overlay still finds a shared edge with different nodes, a face of one solid asked to have a piece split (spec
/// E4-05, step 6) that the other solid's faces did not: the splits on faces that may bond join what the group shares
/// ([`SharedSizing::extend_splits`]), each solid splits its own copy of them, and the group is meshed again, at most `SHARED_SPLIT_ROUNDS` times; then the refusal
/// stands.
fn overlaid_surfaces(
    solids: &[(&Brep, &str)],
    max_edge: Length,
    chords: &Resolved,
    cap: &mut Cap,
) -> Result<(interface::Overlaid, tet10::FaceChords), Error> {
    let params = chords.settings.params(max_edge, chords.default);
    let at = chords.settings.grading();
    let first = |k: usize, faces: &BTreeMap<FaceId, DistTol>| {
        let brep = solids[k].0;
        mesh_alone_graded(brep, first_solid(brep)?, &params, faces, &at)
            .map(|(m, report, walls)| (m, (report, walls)))
    };
    let mut faces_at = chords.faces.clone();
    let (mut surfaces, made): (Vec<_>, Vec<_>) = chords
        .faces
        .iter()
        .enumerate()
        .map(|(k, faces)| first(k, faces))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();
    let (mut reports, mut walls): (Vec<_>, Vec<_>) = made.into_iter().unzip();
    if chords.faces.iter().any(|f| !f.is_empty()) {
        let bonded = bonded_chords(solids, chords, &interface::facing(&surfaces)?);
        for (k, faces) in bonded.iter().enumerate() {
            if *faces != chords.faces[k] {
                (surfaces[k], (reports[k], walls[k])) = first(k, faces)?;
            }
        }
        faces_at = bonded;
    }
    let pairs = interface::facing(&surfaces)?;
    // Each group with what its solids share, whether that grew since they were meshed, and whether it has a thin wall.
    let mut groups: Vec<(Vec<usize>, SharedSizing, bool, bool)> =
        facing_groups(solids.len(), &pairs)
            .into_iter()
            .map(|group| {
                let mut all = SharedSizing::default();
                for &k in group.iter().filter(|_| cap.on) {
                    all.extend(&walls[k]);
                }
                let grew = !all.is_empty();
                (group, all, grew, grew)
            })
            .collect();
    let mut round = 0;
    let overlaid = loop {
        let mut changed = false;
        for (group, all, grew, thin) in &mut groups {
            if !std::mem::take(grew) {
                continue;
            }
            cap.used |= *thin;
            for &k in group.iter() {
                let (brep, faces) = (solids[k].0, &faces_at[k]);
                let made = mesh_shared_graded(brep, first_solid(brep)?, &params, faces, all, &at)?;
                changed |= !same_surface(&made.0, &surfaces[k]) || made.1 != reports[k];
                (surfaces[k], reports[k]) = made;
            }
        }
        // The first round is under the walls alone, so its surfaces are to be told from those without. A later one also splits, which
        // could end otherwise without the walls.
        if round == 0 {
            cap.used = changed;
        }
        let (angle, budget) = (
            chords.settings.overlay_angle(),
            chords.settings.overlay_budget(),
        );
        match interface::overlay_budgeted(&surfaces, max_edge, chords.largest, angle, budget) {
            Err(Error::NotImplemented { what })
                if what == interface::DIFFERENT_NODES && round < SHARED_SPLIT_ROUNDS =>
            {
                round += 1;
                for (group, all, grew, _) in &mut groups {
                    for &k in group.iter() {
                        let on = facing_nodes(&surfaces[k], k, &pairs);
                        let splits = reports[k].pieces.iter().filter(|p| on.contains(&p.node));
                        *grew |= all.extend_splits(&surfaces[k], splits);
                    }
                }
                if groups.iter().all(|(_, _, grew, _)| !grew) {
                    return Err(Error::NotImplemented { what });
                }
            }
            other => break other?,
        }
    };
    Ok((
        overlaid,
        tet10::FaceChords {
            default: chords.default,
            faces: faces_at,
        },
    ))
}

/// The nodes of solid `k`'s `surface` on its faces that `pairs` say may bond.
fn facing_nodes(surface: &SurfaceMesh, k: usize, pairs: &[interface::Facing]) -> BTreeSet<usize> {
    pairs
        .iter()
        .flat_map(|(a, b)| [a, b])
        .filter(|(i, _)| *i == k)
        .filter_map(|(_, tag)| surface.boundary.get(tag))
        .flatten()
        .flatten()
        .copied()
        .collect()
}

/// The solids `0..n` in the groups `pairs` joins, directly or through others, each group in solid order. A pair is two
/// faces that may bond ([`interface::facing`]), so a group is never less than the solids that end up bonded.
fn facing_groups(n: usize, pairs: &[interface::Facing]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..n).collect();
    for ((a, _), (b, _)) in pairs {
        let (a, b) = (root(&mut parent, *a), root(&mut parent, *b));
        parent[a.max(b)] = a.min(b);
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for k in 0..n {
        groups.entry(root(&mut parent, k)).or_default().push(k);
    }
    groups.into_values().collect()
}

/// Each face's own mesh tag in the first solid of `brep` (its tag, else `brep:<i>`), as the surface mesher writes it.
fn face_tags(brep: &Brep) -> BTreeMap<String, FaceId> {
    let mut out = BTreeMap::new();
    for id in brep.solid_ids().take(1) {
        for &s in &brep.solid(id).shells {
            for &f in &brep.shell(s).faces {
                let tag = brep
                    .face(f)
                    .tag
                    .clone()
                    .unwrap_or_else(|| format!("brep:{}", f.index()));
                out.insert(tag, f);
            }
        }
    }
    out
}

/// The chords per face once faces that may bond share one (contract point 3, B2 of #3325): the faces of each group
/// `pairs` joins (by `(solid, own tag)`), and every face sharing an edge with one of them, give their smallest chord to
/// the group's faces. A rim the two faces of a bond share is then an edge of chord that smallest on both sides, so both
/// solids sample it alike and the overlay finds one sampling, as with no chord given.
fn bonded_chords(
    solids: &[(&Brep, &str)],
    chords: &Resolved,
    pairs: &[interface::Facing],
) -> Vec<BTreeMap<FaceId, DistTol>> {
    let tags: Vec<BTreeMap<String, FaceId>> = solids.iter().map(|(b, _)| face_tags(b)).collect();
    let chord_of = |k: usize, f: FaceId| {
        chords.faces[k]
            .get(&f)
            .map_or(chords.default.length().value(), |c| c.length().value())
    };
    // Union-find over (solid, face).
    let mut nodes: Vec<(usize, FaceId)> = Vec::new();
    let mut index: BTreeMap<(usize, FaceId), usize> = BTreeMap::new();
    let mut parent: Vec<usize> = Vec::new();
    let mut id = |n: (usize, FaceId), nodes: &mut Vec<(usize, FaceId)>, parent: &mut Vec<usize>| {
        *index.entry(n).or_insert_with(|| {
            nodes.push(n);
            parent.push(parent.len());
            parent.len() - 1
        })
    };
    for ((ka, ta), (kb, tb)) in pairs {
        let (Some(&fa), Some(&fb)) = (tags[*ka].get(ta), tags[*kb].get(tb)) else {
            continue;
        };
        let a = id((*ka, fa), &mut nodes, &mut parent);
        let b = id((*kb, fb), &mut nodes, &mut parent);
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        parent[ra] = rb;
    }
    let mut smallest: BTreeMap<usize, f64> = BTreeMap::new();
    for (i, &(k, f)) in nodes.iter().enumerate() {
        let brep = solids[k].0;
        let mut c = chord_of(k, f);
        for &l in &brep.face(f).loops {
            for &t in &brep.loop_(l).trims {
                if let Some(e) = brep.trim(t).edge {
                    for &t2 in &brep.edge(e).trims {
                        let g = brep.loop_(brep.trim(t2).loop_).face;
                        c = c.min(chord_of(k, g));
                    }
                }
            }
        }
        let r = root(&mut parent, i);
        let m = smallest.entry(r).or_insert(f64::INFINITY);
        *m = m.min(c);
    }
    let mut out = chords.faces.clone();
    for (i, &(k, f)) in nodes.iter().enumerate() {
        let m = smallest[&root(&mut parent, i)];
        if m < chord_of(k, f) {
            out[k].insert(f, DistTol::new(Length::new(m)));
        }
    }
    out
}

/// Each solid of `overlaid` through `freeze`, its bonded faces on one set of triangles: where a solid's restoring step
/// put a quad of a bonded face on its other diagonal (spec E4-08 step 1), both solids' surfaces take that diagonal
/// ([`adopt_swaps`]) and are frozen again, at most `SHARED_SWAP_ROUNDS` times. A quad the two solids still disagree on
/// is left for [`check_boundary_strict`] to refuse. `shared` has each solid's nodes noted as it is frozen.
fn freeze_bonded(
    overlaid: &mut interface::Overlaid,
    strict: &[BTreeSet<String>],
    shared: Option<&SharedNodes>,
    freeze: impl Fn(usize, &SurfaceMesh) -> Result<FrozenSolid, Error>,
) -> Result<Vec<FrozenSolid>, Error> {
    let freeze = |k: usize, surface: &SurfaceMesh| {
        let frozen = freeze(k, surface)?;
        if let Some(s) = shared {
            s.note(k, frozen.2.refined.mesh.nodes.len());
        }
        Ok::<_, Error>(frozen)
    };
    let mut frozen = overlaid
        .meshes
        .iter()
        .enumerate()
        .map(|(k, surface)| freeze(k, surface))
        .collect::<Result<Vec<_>, _>>()?;
    for _ in 0..SHARED_SWAP_ROUNDS {
        let made: Vec<&VolumeMesh> = frozen.iter().map(|f| &f.2.refined.mesh).collect();
        let again = adopt_round(overlaid, strict, &made);
        if again.is_empty() {
            break;
        }
        if let Some(s) = shared {
            s.forget(&again);
        }
        for k in again {
            frozen[k] = freeze(k, &overlaid.meshes[k])?;
        }
    }
    Ok(frozen)
}

/// One round of [`adopt_swaps`] over the solids' `made` meshes: the solids whose surface changed. A solid whose surface has
/// changed in this round has an older mesh, which would undo the change, so its own swaps wait for the next round.
fn adopt_round(
    overlaid: &mut interface::Overlaid,
    strict: &[BTreeSet<String>],
    made: &[&VolumeMesh],
) -> BTreeSet<usize> {
    let mut again = BTreeSet::new();
    for (k, mesh) in made.iter().enumerate() {
        if !strict[k].is_empty() && !again.contains(&k) {
            adopt_swaps(overlaid, k, mesh, &mut again);
        }
    }
    again
}

/// Gives both solids of a bond the diagonal that solid `k`'s mesh has on a quad of two shared triangles, and adds the two
/// solids to `changed`. A quad with a triangle outside the shared ones is left.
fn adopt_swaps(
    overlaid: &mut interface::Overlaid,
    k: usize,
    mesh: &VolumeMesh,
    changed: &mut BTreeSet<usize>,
) {
    let interface::Overlaid { meshes, bonds } = overlaid;
    for bond in bonds {
        let first = bond.a.0 == k;
        if !first && bond.b.0 != k {
            continue;
        }
        let (tag, other) = if first {
            (&bond.a.1, &bond.b)
        } else {
            (&bond.b.1, &bond.a)
        };
        let Some(has) = mesh.boundary.get(tag) else {
            continue;
        };
        let has: BTreeSet<[usize; 3]> = has.iter().map(|&t| canonical(t)).collect();
        let mine = |pair: &([usize; 3], [usize; 3])| if first { pair.0 } else { pair.1 };
        let lost: Vec<usize> = (0..bond.shared.len())
            .filter(|&i| !has.contains(&canonical(mine(&bond.shared[i]))))
            .collect();
        let mut taken = BTreeSet::new();
        for (n, &i) in lost.iter().enumerate() {
            for &j in &lost[n + 1..] {
                if taken.contains(&i) || taken.contains(&j) {
                    continue;
                }
                let Some(new) = other_diagonal(mine(&bond.shared[i]), mine(&bond.shared[j])) else {
                    continue;
                };
                if !new.iter().all(|&t| has.contains(&canonical(t))) {
                    continue;
                }
                // The other solid's nodes: a shared triangle is reversed there, its corners 0, 1, 2 its 0, 2, 1.
                let theirs: BTreeMap<usize, usize> = [i, j]
                    .iter()
                    .flat_map(|&s| {
                        let (a, b) = bond.shared[s];
                        let (m, o) = if first { (a, b) } else { (b, a) };
                        [(m[0], o[0]), (m[1], o[2]), (m[2], o[1])]
                    })
                    .collect();
                for (slot, t) in [(i, new[0]), (j, new[1])] {
                    let old = bond.shared[slot];
                    let o = [theirs[&t[0]], theirs[&t[2]], theirs[&t[1]]];
                    let (mine_old, other_old) = if first { old } else { (old.1, old.0) };
                    replace_triangle(&mut meshes[k], tag, mine_old, t);
                    replace_triangle(&mut meshes[other.0], &other.1, other_old, o);
                    bond.shared[slot] = if first { (t, o) } else { (o, t) };
                }
                taken.extend([i, j]);
                changed.extend([k, other.0]);
            }
        }
    }
}

/// The two triangles of the quad of `a` and `b` on its other diagonal, wound as they are; `None` when they share no edge.
fn other_diagonal(a: [usize; 3], b: [usize; 3]) -> Option<[[usize; 3]; 2]> {
    (0..3).find_map(|k| {
        let (u, v, w) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
        (0..3).find(|&l| b[l] == v && b[(l + 1) % 3] == u).map(|l| {
            let x = b[(l + 2) % 3];
            [[x, v, w], [w, u, x]]
        })
    })
}

fn replace_triangle(m: &mut SurfaceMesh, tag: &str, old: [usize; 3], new: [usize; 3]) {
    let old = canonical(old);
    if let Some(t) = m
        .boundary
        .get_mut(tag)
        .and_then(|ts| ts.iter_mut().find(|t| canonical(**t) == old))
    {
        *t = new;
    }
}

/// Where each of several meshes of `sizes` nodes starts when all are numbered on, and how many there are.
fn offsets(sizes: &[usize]) -> (Vec<usize>, usize) {
    let mut total = 0;
    let offset = (sizes.iter())
        .map(|n| {
            total += n;
            total - n
        })
        .collect();
    (offset, total)
}

/// For each node of meshes of `sizes` nodes, numbered on through all of them, the first node that `bonds` make one with it: the corners of
/// a shared triangle pair up, the second being reversed.
fn bonded_roots(sizes: &[usize], bonds: &[interface::Bond]) -> Vec<usize> {
    let (offset, total) = offsets(sizes);
    let mut parent: Vec<usize> = (0..total).collect();
    for bond in bonds {
        for (ta, tb) in &bond.shared {
            for (x, y) in [(ta[0], tb[0]), (ta[1], tb[2]), (ta[2], tb[1])] {
                let (rx, ry) = (
                    root(&mut parent, offset[bond.a.0] + x),
                    root(&mut parent, offset[bond.b.0] + y),
                );
                parent[rx.max(ry)] = rx.min(ry);
            }
        }
    }
    (0..total).map(|g| root(&mut parent, g)).collect()
}

/// Meshes several solids into one bonded mesh: the overlay, each solid frozen-meshed on its overlaid surface, the
/// nodes merged through the overlay's shared ids (never by coordinates, ADR-0007), the shared triangles dropped
/// from the boundary, tags by ADR-0054.
fn mesh_assembly(
    solids: &[(&Brep, &str)],
    max_edge: Length,
    chords: &Resolved,
    cap: &mut Cap,
) -> Result<(VolumeMesh, How), Error> {
    let mut products = BTreeSet::new();
    if !solids.iter().all(|(_, product)| products.insert(*product)) {
        return Err(Error::NotImplemented {
            what: "rumi_mesh_inhouse::mesh_solids: two solids with one product",
        });
    }
    let (mut overlaid, meshed_at) = overlaid_surfaces(solids, max_edge, chords, cap)
        .map_err(|e| chords.settings.name_points(e))?;
    let shared = (chords.settings.max_nodes)
        .map(|all| SharedNodes::new(&overlaid, all))
        .transpose()?;
    let mut strict: Vec<BTreeSet<String>> = vec![BTreeSet::new(); overlaid.meshes.len()];
    for bond in &overlaid.bonds {
        strict[bond.a.0].insert(bond.a.1.clone());
        strict[bond.b.0].insert(bond.b.1.clone());
    }
    let frozen = freeze_bonded(&mut overlaid, &strict, shared.as_ref(), |k, surface| {
        let none = BTreeMap::new();
        let faces = meshed_at.faces.get(k).unwrap_or(&none);
        let truth = Truth::new(solids[k].0, k, meshed_at.default, faces)
            .growing(chords.settings.growth())
            .searching(chords.settings.searches())
            .within(shared.as_ref().map(|s| s.limit(k)));
        frozen_of(surface, &strict[k], max_edge, Some(&truth))
    })?;
    let mut meshes = Vec::with_capacity(frozen.len());
    let mut texts = Vec::new();
    for (k, f) in frozen.into_iter().enumerate() {
        let limit = shared.as_ref().map(|s| s.limit(k));
        let searches = chords.settings.searches();
        let (mesh, told) = finished(f, &strict[k], solids[k].1, Some(k), limit, searches)?;
        if let Some(s) = &shared {
            s.note(k, mesh.nodes.len());
        }
        meshes.push(mesh);
        texts.extend(told);
    }

    // Merge by the overlay's node ids: the corners of a shared triangle pair up (the second is reversed).
    let sizes: Vec<usize> = meshes.iter().map(|m| m.nodes.len()).collect();
    let (offset, total) = offsets(&sizes);
    let roots = bonded_roots(&sizes, &overlaid.bonds);
    let mut dropped: Vec<BTreeSet<[usize; 3]>> = vec![BTreeSet::new(); meshes.len()];
    for bond in &overlaid.bonds {
        for (ta, tb) in &bond.shared {
            dropped[bond.a.0].insert(canonical(*ta));
            dropped[bond.b.0].insert(canonical(*tb));
        }
    }
    let mut compact = vec![usize::MAX; total];
    let mut merged = VolumeMesh::default();
    for (g, &r) in roots.iter().enumerate() {
        if r == g {
            compact[g] = merged.nodes.len();
            let m = offset.partition_point(|&o| o <= g) - 1;
            merged.nodes.push(meshes[m].nodes[g - offset[m]]);
        }
    }
    let new_id: Vec<usize> = roots.iter().map(|&r| compact[r]).collect();
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for (k, m) in meshes.iter().enumerate() {
        let map = |i: usize| new_id[offset[k] + i];
        merged.tets.extend(m.tets.iter().map(|t| t.map(map)));
        merged.regions.extend(m.regions.iter().cloned());
        for (tag, tris) in &m.boundary {
            let kept: Vec<[usize; 3]> = tris
                .iter()
                .filter(|t| !dropped[k].contains(&canonical(**t)))
                .map(|t| t.map(map))
                .collect();
            if !kept.is_empty() {
                boundary
                    .entry(assembly_tag(k, tag))
                    .or_default()
                    .extend(kept);
            }
        }
    }
    merged.boundary = boundary;
    let how = How {
        chords: meshed_at,
        texts,
    };
    Ok((validated(merged)?, how))
}

/// Meshes the solids of `model` into a `VolumeMesh`: the sized surface (`spec.max_edge`, minimum angle 20 degrees),
/// `recover_split`, `refine_frozen_graded` (the interior sized too, ADR-0071, and graded from the surface, ADR-0083), `improve`, then every `rumi-validate` check. The region is the solid's product name;
/// face tags of one solid are the surface mesh's (`brep:<i>`, ADR-0032). Several solids run the overlay first, mesh
/// each on its overlaid surface, merge the nodes through the overlay's shared ids and drop the shared triangles from
/// the boundary; their tags are `brep:<k>:<i>`, solid `k` and face `i`, and a wholly bonded face has none (ADR-0054).
/// A run under the thin-wall cap (spec E4-05) that fails is run once more without it, and that is the result (spec E4-09).
/// An edge or vertex the file puts farther off its face than the chord is warned of on stderr before the mesh, and named in the
/// error when the mesh fails; it is never refused for its size (ADR-0093).
///
/// # Errors
/// `Error::NotImplemented` for several solids of one product, and the overlay's; `Error::Failed` for no solid, a
/// failing stage (`what` `mesh-surf` stages as they come, `mesh-tet`), a boundary that is not the (overlaid) surface
/// mesh (`boundary`: other nodes than `recover`'s first, other tags, or other triangles per tag than spec E4-09 allows:
/// a flat patch retriangulated at reported points, a triangle split at them, a quad's other diagonal within `FEATURE_ANGLE` (CR #3324), a wall swap at a
/// reported point within `FEATURE_ANGLE` (CR #3300), none of which a bonded face allows), or a mesh that fails a check (`invalid mesh`).
pub fn mesh_solids(model: &StepModel, spec: &Spec) -> Result<VolumeMesh, Error> {
    let solids: Vec<(&Brep, &str)> = model
        .solids
        .iter()
        .map(|s| (&s.brep, s.product.as_str()))
        .collect();
    mesh_named(&solids, spec.max_edge, &Chords::default())
}

/// The surface each solid of `model` is volume-meshed from in [`mesh_solids`], in `StepModel::solids`' order: its
/// sized surface (`spec.max_edge`, minimum angle 20 degrees), overlaid when there are several solids. A failing
/// solid's surface, written out, is a repro of the tet stage alone (row AZ, E4-12); [`mesh_surface`] meshes it.
/// It is the surface of the first run that gets through this stage: [`mesh_solids`] then moves a bonded quad two solids swap to
/// its other diagonal, and where a later stage fails under the thin-wall cap it starts again from a surface without it.
///
/// # Errors
/// `Error::Failed` `inhouse` for no solid; the surface mesher's and the overlay's, as in [`mesh_solids`].
pub fn solid_surfaces(model: &StepModel, spec: &Spec) -> Result<Vec<SurfaceMesh>, Error> {
    match named_solids(model).as_slice() {
        [] => Err(Error::Failed {
            what: "inhouse",
            detail: "the model has no solid".into(),
        }),
        solids => {
            let chords = resolve_chords(solids, spec.max_edge, &Chords::default())?;
            let gaps = Gaps::of(solids, spec.max_edge, &chords.face_chords())?;
            gaps::warn(gaps.texts());
            let surfaces = match solids {
                [(brep, _)] => sized_surface_of(brep, spec.max_edge).map(|s| vec![s]),
                _ => or_without_cap(|cap| overlaid_surfaces(solids, spec.max_edge, &chords, cap))
                    .map(|((overlaid, _), _)| overlaid.meshes),
            };
            surfaces.map_err(|e| gaps.blame(e))
        }
    }
}

/// The volume mesh of one closed surface, sized at `max_edge`, as [`mesh_solids`] meshes a solid's surface:
/// `recover_split`, `refine_frozen_graded`, `improve`, the boundary check, then every `rumi-validate` check. The region is
/// `surface`.
///
/// # Errors
/// `Error::Failed` `mesh-tet`, `boundary` or `invalid mesh`, as in [`mesh_solids`].
pub fn mesh_surface(surface: &SurfaceMesh, max_edge: Length) -> Result<VolumeMesh, Error> {
    let (mesh, texts) = told_volume_of(surface, &BTreeSet::new(), "surface", max_edge, None)?;
    let mesh = validated(mesh)?;
    warn_texts(&texts);
    Ok(mesh)
}

/// A model's solids with their product names, in `StepModel::solids`' order.
fn named_solids(model: &StepModel) -> Vec<(&Brep, &str)> {
    model
        .solids
        .iter()
        .map(|s| (&s.brep, s.product.as_str()))
        .collect()
}

/// [`mesh_solids`] with faces named by value (spec E3-09 v2, row `step-faces`): each query's face
/// ([`faces::match_faces`]) carries the query's tag instead of `brep:<i>` or `brep:<k>:<i>`; every other face keeps
/// its generated tag. With no query it is [`mesh_solids`].
///
/// # Errors
/// [`faces::match_faces`]' (`"faces"`, `"face match"`); [`mesh_solids`]'; `Error::Failed` with `what` `"face match"`
/// when a matched face is bonded to another solid over its whole area, so its tag would carry no triangle.
pub fn mesh_solids_with_faces(
    model: &StepModel,
    spec: &Spec,
    queries: &[FaceQuery],
) -> Result<VolumeMesh, Error> {
    mesh_solids_chords(
        model,
        spec,
        queries,
        &Chords::default(),
        &Settings::default(),
    )
    .map(|made| made.mesh)
}

/// [`mesh_solids_with_faces`] at the caller's `chords` (B2 of #3325), a named face's tag naming it in `by_tag`.
fn mesh_solids_chords(
    model: &StepModel,
    spec: &Spec,
    queries: &[FaceQuery],
    chords: &Chords,
    settings: &Settings,
) -> Result<Meshed, Error> {
    if queries.is_empty() {
        return mesh_named_at(&named_solids(model), spec.max_edge, chords, settings);
    }
    let solids = named_solids(model);
    let matched = faces::match_faces(&solids, queries)?;
    let tagged = faces::tag_copies(&solids, &matched, false);
    let named: Vec<(&Brep, &str)> = tagged.iter().zip(&solids).map(|(b, s)| (b, s.1)).collect();
    let made = mesh_named_at(&named, spec.max_edge, chords, settings)?;
    faces::reached(&made.mesh, &matched, &solids)?;
    Ok(made)
}

/// The Tet10 mesh of a Tet4 mesh of `model`'s solids made with `queries` ([`mesh_solids_with_faces`]): [`promote`]'s
/// rules (ADR-0064), each boundary tag's faces found on a copy of the solids where every face carries its mesh tag:
/// the query's, or the generated `brep:<i>` (one solid) or `brep:<k>:<i>` (several) written onto the face.
///
/// Any number of solids, bonded, as [`promote`] takes any number of parts (ADR-0064, ADR-0070).
///
/// # Errors
/// [`faces::match_faces`]'; [`promote`]'s `"tet10"`.
pub fn promote_solids(
    mesh: &VolumeMesh,
    model: &StepModel,
    queries: &[FaceQuery],
) -> Result<VolumeMesh, Error> {
    promote_solids_at(
        mesh,
        model,
        queries,
        &tet10::FaceChords::uniform(MESH_CHORD),
    )
}

/// [`promote_solids`] of a mesh whose faces were meshed at `chords` (a sized mesh's, [`sized_chord`], B1; the
/// caller's, B2 of #3325).
fn promote_solids_at(
    mesh: &VolumeMesh,
    model: &StepModel,
    queries: &[FaceQuery],
    chords: &tet10::FaceChords,
) -> Result<VolumeMesh, Error> {
    let solids = named_solids(model);
    let matched = if queries.is_empty() {
        Vec::new()
    } else {
        faces::match_faces(&solids, queries)?
    };
    let tagged = faces::tag_copies(&solids, &matched, true);
    let breps: Vec<&Brep> = tagged.iter().collect();
    tet10::promote_bonded_at(mesh, &breps, chords)
}

/// Meshes named solids: one alone, or several bonded ([`mesh_solids`]); the name is the region.
fn mesh_named(
    solids: &[(&Brep, &str)],
    max_edge: Length,
    chords: &Chords,
) -> Result<VolumeMesh, Error> {
    mesh_named_at(solids, max_edge, chords, &Settings::default()).map(|made| made.mesh)
}

/// A mesh with what its run needs of how it was made.
struct Meshed {
    mesh: VolumeMesh,
    /// The chord each face was meshed at (bonded faces at their shared one), for Tet10.
    chords: tet10::FaceChords,
    /// The error under the thin-wall cap, when the mesh was made without it ([`or_without_cap`]).
    dropped: Option<String>,
    /// The gaps of the file, at those chords.
    gaps: Gaps,
    /// What the mesh falls short in ([`wall_texts`], [`limit_text`], [`Settings::angle_text`]).
    texts: Vec<String>,
}

impl Meshed {
    /// Says on stderr, and keeps for the run, that the surface does not reach the angle asked for.
    fn note_angle(&mut self, settings: &Settings) {
        if let Some(text) = settings.angle_text(&self.mesh) {
            warn_texts(std::slice::from_ref(&text));
            self.texts.push(text);
        }
    }
}

/// How one run of the mesher made its mesh.
struct How {
    /// The chord each face was meshed at ([`Meshed::chords`]).
    chords: tet10::FaceChords,
    /// [`Meshed::texts`].
    texts: Vec<String>,
}

/// [`mesh_named`], and how it was made. The file's gaps are warned of before anything is meshed, and named in the error when it
/// fails (ADR-0093).
fn mesh_named_at(
    solids: &[(&Brep, &str)],
    max_edge: Length,
    chords: &Chords,
    settings: &Settings,
) -> Result<Meshed, Error> {
    if solids.is_empty() {
        return Err(Error::Failed {
            what: "inhouse",
            detail: "the model has no solid".into(),
        });
    }
    settings.check()?;
    let resolved = Resolved {
        settings: *settings,
        ..resolve_chords(solids, max_edge, chords)?
    };
    let first = Gaps::of(solids, max_edge, &resolved.face_chords())?;
    gaps::warn(first.texts());
    let ((mesh, How { chords, texts }), dropped) = or_without_cap_of(settings.thin_walls, |cap| {
        mesh_resolved(solids, max_edge, &resolved, cap)
    })
    .map_err(|e| first.blame(e))?;
    // A bonded face may be meshed at its partner's smaller chord, where more is a gap.
    let gaps = Gaps::of(solids, max_edge, &chords)?;
    let told = first.texts();
    let more: Vec<String> = (gaps.texts().iter())
        .filter(|t| !told.contains(t))
        .cloned()
        .collect();
    gaps::warn(&more);
    warn_texts(&texts);
    Ok(Meshed {
        mesh,
        chords,
        dropped,
        gaps,
        texts,
    })
}

/// One run of [`mesh_named_at`].
fn mesh_resolved(
    solids: &[(&Brep, &str)],
    max_edge: Length,
    chords: &Resolved,
    cap: &mut Cap,
) -> Result<(VolumeMesh, How), Error> {
    let [(brep, product)] = solids else {
        return mesh_assembly(solids, max_edge, chords, cap);
    };
    let (default, faces, settings) = (chords.default, &chords.faces[0], &chords.settings);
    let surface = surface_set_in_run(brep, max_edge, default, faces, settings, cap)
        .map_err(|e| settings.name_points(e))?;
    let limit = settings.max_nodes.map(|all| NodeLimit {
        all,
        here: all as usize,
    });
    if let Some(l) = limit.filter(|l| surface.nodes.len() > l.here) {
        return Err(NodeLimit::over(l.all));
    }
    let truth = Truth::new(brep, 0, default, faces)
        .growing(settings.growth())
        .searching(settings.searches())
        .within(limit);
    let strict = BTreeSet::new();
    let (mesh, texts) = told_volume_of(&surface, &strict, product, max_edge, Some(&truth))?;
    let how = How {
        chords: chords.face_chords(),
        texts,
    };
    Ok((validated(mesh)?, how))
}

/// `Failed` `parts` for a face tag two parts give (spec E4-18): two faces of one tag would be merged under one
/// boundary key, so a load on it would load both. Tags are unique within a part already (`rumi-parts`).
fn distinct_tags(parts: &[Part]) -> Result<(), Error> {
    let mut owner: BTreeMap<&str, &str> = BTreeMap::new();
    for part in parts {
        for tag in part.tags() {
            if let Some(first) = owner.insert(tag, &part.name)
                && first != part.name
            {
                return Err(Error::Failed {
                    what: "parts",
                    detail: format!(
                        "tag {tag:?} is given by part {first:?} and part {:?}: tags are unique across parts",
                        part.name
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Meshes parts built from parameters (`rumi-parts`, spec E4-18) into a `VolumeMesh`, as [`mesh_solids`] meshes
/// a STEP's solids: the region of a part is its name and its boundary tags are its faces' tags (the caller's
/// cap tags and `<name>:<face>`), as built. Several parts bond where `mesh_solids` bonds solids (coplanar planar faces that
/// overlap); a wholly bonded face has no tag.
///
/// # Errors
/// As [`mesh_solids`]; a face tag two parts give is `Error::Failed` `parts`; two parts of one name are
/// `Error::NotImplemented`.
pub fn mesh_parts(parts: &[Part], max_edge: Length) -> Result<VolumeMesh, Error> {
    distinct_tags(parts)?;
    mesh_parts_chords(parts, max_edge, &Chords::default(), &Settings::default())
        .map(|made| made.mesh)
}

/// [`mesh_parts`] at the caller's `chords` (B2 of #3325).
fn mesh_parts_chords(
    parts: &[Part],
    max_edge: Length,
    chords: &Chords,
    settings: &Settings,
) -> Result<Meshed, Error> {
    let solids: Vec<(&Brep, &str)> = parts.iter().map(|p| (&p.brep, p.name.as_str())).collect();
    mesh_named_at(&solids, max_edge, chords, settings)
}

/// Meshes the STEP file `step` into a run under `runs_root` (tool `inhouse`), or reuses the complete run of
/// the same arguments (`run.hit`, nothing is meshed), that keeps `input.step`,
/// `params.json`, `tags.json` and `mesh.vtk`. The STEP is read with `spec.import_tolerance`. A missing or unreadable file is
/// `Error::Failed` with `what` `"io"`, naming the path; a `<stem>.faces.json` or `<stem>.heal.json` beside it is
/// `Error::Failed` with `what` `"sidecar"`, naming the file (this mesher reads neither); the rest is [`mesh_solids`].
pub fn mesh_step(step: &Path, spec: &Spec, runs_root: &Path) -> Result<(Run, VolumeMesh), Error> {
    mesh_step_with_faces(step, spec, &[], runs_root)
}

/// [`mesh_step`] with faces named by value ([`mesh_solids_with_faces`], spec E3-09 v2). The queries are checked
/// ([`faces::check_queries`]) before the STEP is read; when there is one, the run also keeps `surfaces.json` (the
/// queries sorted by tag, every field written), so a run with none is [`mesh_step`]'s, with its id.
///
/// # Errors
/// [`faces::check_queries`]' `"faces"` first, then [`mesh_step`]'s and [`mesh_solids_with_faces`]'.
pub fn mesh_step_with_faces(
    step: &Path,
    spec: &Spec,
    queries: &[FaceQuery],
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    mesh_step_ordered(step, spec, queries, Order::Linear, runs_root)
}

/// [`mesh_step_with_faces`] in `order` (ADR-0068): `Order::Linear` is that run, with its id; `Order::Quadratic`
/// promotes the Tet4 mesh of a STEP to Tet10 ([`promote_solids`], then the mesh checks; ADR-0070 for more than one
/// solid), and its
/// `params.json` also holds `"order": "quadratic"`, so it is a run of its own. A Tet10 run's `tags.json` also
/// holds `tet_mids` and `boundary_mids`.
///
/// # Errors
/// [`mesh_step_with_faces`]'; with `Order::Quadratic`, [`promote_solids`]' and the mesh checks' (`"invalid
/// mesh"`).
pub fn mesh_step_ordered(
    step: &Path,
    spec: &Spec,
    queries: &[FaceQuery],
    order: Order,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    mesh_step_chords(step, spec, queries, order, &Chords::default(), runs_root)
}

/// [`mesh_step_ordered`] at the caller's `chords` (B2 of #3325): every face at `chords.default` (B1's sized chord when
/// `None`) but the faces of a tag in `chords.by_tag`, each at its tag's chord; a tag is a face's mesh tag (`brep:<i>`,
/// `brep:<k>:<i>` of several solids, or a named face's). The run's `params.json` also holds `chord_mm` and
/// `chord_by_tag` when given, so a run of other chords is a run of its own, and one with none keeps
/// [`mesh_step_ordered`]'s id.
///
/// # Errors
/// `Error::Failed` `chord` for a chord not finite, not above zero or over `spec.max_edge`, before the STEP is read; and
/// for a tag no face of the model has, leaving no run; then [`mesh_step_ordered`]'s.
pub fn mesh_step_chords(
    step: &Path,
    spec: &Spec,
    queries: &[FaceQuery],
    order: Order,
    chords: &Chords,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    let settings = Settings::default();
    mesh_step_set(step, spec, queries, order, chords, &settings, runs_root)
}

/// [`mesh_step_chords`] with the caller's `settings`. The run's `params.json` also holds each setting given
/// (`min_angle_deg`, which it always holds, at the value given; `surface_angle_rad`, `growth`, `thin_walls`), so a run with
/// other settings is a run of its own, and one with none keeps [`mesh_step_chords`]' id.
///
/// # Errors
/// `Error::Failed` `setting` for a value out of its range, naming the setting, before the STEP is read; then
/// [`mesh_step_chords`]'.
pub fn mesh_step_set(
    step: &Path,
    spec: &Spec,
    queries: &[FaceQuery],
    order: Order,
    chords: &Chords,
    settings: &Settings,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    faces::check_queries(queries)?;
    check_chords(chords, spec.max_edge)?;
    settings.check()?;
    let io = |path: &Path, e: std::io::Error| Error::Failed {
        what: "io",
        detail: format!("{}: {e}", path.display()),
    };
    let bytes = std::fs::read(step).map_err(|e| io(step, e))?;
    for ext in ["faces.json", "heal.json"] {
        let beside = step.with_extension(ext);
        if beside.exists() {
            return Err(Error::Failed {
                what: "sidecar",
                detail: format!(
                    "{}: the in-house mesher reads no face map or heal map; mesh a copy without it",
                    beside.display()
                ),
            });
        }
    }
    // Parsed before the runs root is touched: a file that is not a STEP is `step`, whatever the root.
    let model =
        rumi_step::read(&bytes, DistTol::new(spec.import_tolerance), BrepChecks).map_err(|e| {
            Error::Failed {
                what: "step",
                detail: format!("{}: {e}", step.display()),
            }
        })?;
    let mut params = serde_json::json!({
        "max_edge_mm": spec.max_edge.value(),
        "import_tolerance_mm": spec.import_tolerance.value(),
    });
    // Only a quadratic run names its order, so a linear run keeps the bytes and the id it had.
    if order == Order::Quadratic {
        params["order"] = "quadratic".into();
    }
    record_chords(&mut params, chords);
    settings.record(&mut params);
    let params = params.to_string();
    let surfaces = faces::surfaces_json(queries);
    let mut inputs: Vec<(&str, &[u8])> =
        vec![("input.step", &bytes), ("params.json", params.as_bytes())];
    if !queries.is_empty() {
        inputs.push(("surfaces.json", surfaces.as_bytes()));
    }
    cached_run(runs_root, &inputs, || {
        let mut made = mesh_solids_chords(&model, spec, queries, chords, settings)
            .map_err(|e| settings.blame(e))?;
        if order == Order::Quadratic {
            made.mesh = promote_solids_at(&made.mesh, &model, queries, &made.chords)
                .and_then(validated)
                .map_err(|e| settings.blame_after(made.gaps.blame(e)))?;
        }
        made.note_angle(settings);
        Ok(made)
    })
}

/// The run of `inputs` under `runs_root` (tool `inhouse`): the complete run of the same inputs reused
/// (`run.hit`, its mesh opened), else `build`'s mesh written with the inputs. A failed build leaves no run. The run
/// also keeps the file's gaps as [`run::GAP_NOTE`] when it has any, the error under the thin-wall cap as [`run::CAP_NOTE`] when `build`
/// dropped the cap, and what the mesh falls short in as [`run::MESH_NOTES`] when it does; a reuse warns of each again.
fn cached_run(
    runs_root: &Path,
    inputs: &[(&str, &[u8])],
    build: impl FnOnce() -> Result<Meshed, Error>,
) -> Result<(Run, VolumeMesh), Error> {
    let io = |path: &Path, e: std::io::Error| Error::Failed {
        what: "io",
        detail: format!("{}: {e}", path.display()),
    };
    let run = Run::start(runs_root, TOOL, env!("CARGO_PKG_VERSION"), inputs, &[]).map_err(|e| {
        io(
            runs_root,
            match e {
                rumi_jobs::StartError::Io(e) => e,
                // No upstream is passed, so this never happens.
                stale @ rumi_jobs::StartError::Stale { .. } => {
                    std::io::Error::other(stale.to_string())
                }
            },
        )
    })?;
    if run.hit {
        let mesh = open_mesh(&run.dir)?;
        gaps::warn(&run::read_texts(&run.dir, run::GAP_NOTE)?);
        if let Some(error) = run::read_cap_note(&run.dir)? {
            warn_dropped(&error);
        }
        warn_texts(&run::read_texts(&run.dir, run::MESH_NOTES)?);
        return Ok((run, mesh));
    }
    // A miss builds in a temporary directory; a failed build removes it, so no partial run is visible.
    let built = (|| {
        let Meshed {
            mesh,
            dropped,
            gaps,
            texts,
            ..
        } = build()?;
        for (name, content) in inputs {
            let path = run.dir.join(name);
            std::fs::write(&path, content).map_err(|e| io(&path, e))?;
        }
        run::write_mesh_files(&run.dir, &mesh)?;
        if !gaps.texts().is_empty() {
            run::write_texts(&run.dir, run::GAP_NOTE, gaps.texts())?;
        }
        if !texts.is_empty() {
            run::write_texts(&run.dir, run::MESH_NOTES, &texts)?;
        }
        if let Some(error) = dropped {
            run::write_cap_note(&run.dir, &error)?;
        }
        Ok(mesh)
    })();
    let mesh = match built {
        Ok(mesh) => mesh,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run.dir);
            return Err(e);
        }
    };
    let run = run.finish().map_err(|e| io(runs_root, e))?;
    Ok((run, mesh))
}

/// The element order of a mesh of parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Tet4.
    Linear,
    /// Tet10: [`promote`] of the Tet4 mesh.
    Quadratic,
}

fn frame_json(frame: &Frame) -> serde_json::Value {
    let p = frame.origin;
    let v = |a: rumi_core::units::Vector3| [a.x.value(), a.y.value(), a.z.value()];
    serde_json::json!({
        "origin_mm": [p.x.value(), p.y.value(), p.z.value()],
        "axis": v(frame.z_axis),
        "x_axis": v(frame.x_axis),
    })
}

fn profile_json(profile: Profile) -> serde_json::Value {
    match profile {
        Profile::Flat => serde_json::Value::Null,
        Profile::Sphere { radius } => radius.value().into(),
    }
}

fn cap_face_json(face: &CapFace) -> serde_json::Value {
    serde_json::json!({
        "curvature_radius_mm": profile_json(face.profile),
        "cap_radius_mm": face.cap_radius.map(Length::value),
    })
}

/// The parameters of `specs` as the run's `parts.json`: every field written, defaults included, with the
/// field names of the `mesh` tool's `parts` (spec E4-18), so equal parts give equal bytes.
fn parts_json(specs: &[PartSpec]) -> String {
    let parts: Vec<serde_json::Value> = specs
        .iter()
        .map(|spec| match spec {
            PartSpec::Disc(p) => serde_json::json!({
                "kind": "disc",
                "name": p.name,
                "frame": frame_json(&p.frame),
                "radius_mm": p.radius.value(),
                "thickness_mm": p.thickness.value(),
                "front_curvature_radius_mm": profile_json(p.front),
                "front_tag": p.front_face_tag(),
                "pads": p.pads.iter().map(|pad| serde_json::json!({
                    "radial_mm": pad.radial.value(),
                    "azimuth_rad": pad.azimuth.value(),
                    "radius_mm": pad.radius.value(),
                })).collect::<Vec<_>>(),
            }),
            PartSpec::CappedDisc(p) => serde_json::json!({
                "kind": "capped_disc",
                "name": p.name,
                "frame": frame_json(&p.frame),
                "radius_mm": p.radius.value(),
                "thickness_mm": p.thickness.value(),
                "front": cap_face_json(&p.front),
                "back": cap_face_json(&p.back),
                "front_tag": p.front_face_tag(),
                "back_tag": p.back_face_tag(),
            }),
            PartSpec::Barrel(p) => serde_json::json!({
                "kind": "barrel",
                "name": p.name,
                "frame": frame_json(&p.frame),
                "outer_radius_mm": p.outer_radius.value(),
                "bore": p.bore.iter().map(|s| serde_json::json!({
                    "radius_mm": s.radius.value(),
                    "length_mm": s.length.value(),
                })).collect::<Vec<_>>(),
            }),
            PartSpec::Spacer(p) | PartSpec::Retainer(p) => serde_json::json!({
                "kind": if matches!(spec, PartSpec::Spacer(_)) { "spacer" } else { "retainer" },
                "name": p.name,
                "frame": frame_json(&p.frame),
                "inner_radius_mm": p.inner_radius.value(),
                "outer_radius_mm": p.outer_radius.value(),
                "length_mm": p.length.value(),
            }),
        })
        .collect();
    serde_json::Value::Array(parts).to_string()
}

/// Builds `specs` (each through `rumi_validate::BrepChecks`), meshes them at `max_edge` ([`mesh_parts`]), in
/// `order`, into a run under `runs_root` (tool `inhouse`), or reuses the complete run of the same arguments
/// (`run.hit`). The run keeps `parts.json` (the parameters, every field written), `params.json`, `tags.json`
/// and `mesh.vtk`; the parameters are the request, so no file is read (ADR-0010, ADR-0063). A Tet10 run's
/// `tags.json` also holds `tet_mids` and `boundary_mids`. `Order::Quadratic` takes any number of parts (ADR-0064,
/// ADR-0070).
///
/// # Errors
/// A part that does not build is its [`rumi_parts::PartError`] as `Error::Failed` with `what` `"parts"` (its
/// parameters, or a face tag another part also gives), `"part build"` (the builder refused) or
/// `Error::NotImplemented`, before the runs root is touched; then [`mesh_parts`]'s, [`promote`]'s, and
/// `"io"`.
pub fn mesh_parts_run(
    specs: &[PartSpec],
    max_edge: Length,
    order: Order,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    mesh_parts_run_chords(specs, max_edge, order, &Chords::default(), runs_root)
}

/// [`mesh_parts_run`] at the caller's `chords` (B2 of #3325): every face at `chords.default` (B1's sized chord when
/// `None`) but the faces of a tag in `chords.by_tag` (a part's `<name>:<face>` or a cap's tag), each at its tag's
/// chord. The run's `params.json` also holds `chord_mm` and `chord_by_tag` when given, so a run of other chords is a
/// run of its own, and one with none keeps [`mesh_parts_run`]'s id. A Tet10 mid node across parts is bounded by twice
/// the largest chord in use.
///
/// # Errors
/// `Error::Failed` `chord` for a chord not finite, not above zero or over `max_edge`, or a tag no part's face has,
/// before the runs root is touched; then [`mesh_parts_run`]'s.
pub fn mesh_parts_run_chords(
    specs: &[PartSpec],
    max_edge: Length,
    order: Order,
    chords: &Chords,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    let settings = Settings::default();
    mesh_parts_run_set(specs, max_edge, order, chords, &settings, runs_root)
}

/// [`mesh_parts_run_chords`] with the caller's `settings`, recorded in `params.json` as [`mesh_step_set`] records them.
///
/// # Errors
/// `Error::Failed` `setting` for a value out of its range, naming the setting; then [`mesh_parts_run_chords`]'.
pub fn mesh_parts_run_set(
    specs: &[PartSpec],
    max_edge: Length,
    order: Order,
    chords: &Chords,
    settings: &Settings,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    settings.check()?;
    let parts = specs
        .iter()
        .map(|s| s.build(BrepChecks).map_err(Error::from))
        .collect::<Result<Vec<Part>, Error>>()?;
    distinct_tags(&parts)?;
    let solids: Vec<(&Brep, &str)> = parts.iter().map(|p| (&p.brep, p.name.as_str())).collect();
    resolve_chords(&solids, max_edge, chords)?;
    let record = parts_json(specs);
    let mut params = serde_json::json!({
        "max_edge_mm": max_edge.value(),
        "order": match order {
            Order::Linear => "linear",
            Order::Quadratic => "quadratic",
        },
    });
    record_chords(&mut params, chords);
    settings.record(&mut params);
    let params = params.to_string();
    let inputs: [(&str, &[u8]); 2] = [
        ("parts.json", record.as_bytes()),
        ("params.json", params.as_bytes()),
    ];
    cached_run(runs_root, &inputs, || {
        let mut made =
            mesh_parts_chords(&parts, max_edge, chords, settings).map_err(|e| settings.blame(e))?;
        if order == Order::Quadratic {
            made.mesh = tet10::promote_at(&made.mesh, &parts, &made.chords)
                .and_then(validated)
                .map_err(|e| settings.blame_after(made.gaps.blame(e)))?;
        }
        made.note_angle(settings);
        Ok(made)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_mesh_tet::refine_frozen_graded;

    /// Given five solids of which 3 faces 1, 1 faces 0 (twice) and 2 and 4 face none; when they are grouped; then 0, 1 and 3
    /// are one group, 3 reached through 1, and 2 and 4 are each their own.
    /// oracle: closed-form the connected components of that graph
    #[test]
    fn solids_are_grouped_through_the_faces_they_may_bond() {
        let f = |k: usize, t: &str| (k, t.to_string());
        let pairs = [
            (f(1, "a"), f(3, "b")),
            (f(0, "c"), f(1, "d")),
            (f(0, "e"), f(1, "f")),
        ];
        assert_eq!(facing_groups(5, &pairs), [vec![0, 1, 3], vec![2], vec![4]]);
        assert_eq!(facing_groups(2, &[]), [vec![0], vec![1]]);
    }

    /// Given a unit square of two triangles of one tag on the diagonal 0-2, wound counter-clockwise seen from +z; when it
    /// is split at a point above the square's centre; then the tag has the four triangles around the new node 4, each
    /// wound counter-clockwise seen from +z as the two were, and together they project onto the whole square.
    /// oracle: closed-form the four triangles' projected areas are 1/4 each and sum to the square's, 1
    #[test]
    fn a_split_quad_becomes_the_four_triangles_around_its_point_wound_as_it_was() {
        let p = |x: f64, y: f64| point_of([x, y, 0.0]);
        let mut surface = SurfaceMesh {
            nodes: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
            boundary: BTreeMap::from([("t".to_string(), vec![[0, 1, 2], [0, 2, 3]])]),
            ..Default::default()
        };
        split_quad(
            &mut surface,
            &PastChord {
                tag: "t".into(),
                diagonal: (0, 2),
                at: [0.5, 0.5, 0.1],
            },
        );
        assert_eq!(surface.nodes.len(), 5);
        let tris = &surface.boundary["t"];
        let got: BTreeSet<[usize; 3]> = tris.iter().map(|&t| sorted3(t)).collect();
        let want: BTreeSet<[usize; 3]> = [[0, 1, 4], [1, 2, 4], [2, 3, 4], [0, 3, 4]]
            .into_iter()
            .collect();
        assert_eq!(got, want, "{tris:?}");
        let area = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|i| xyz_of(surface.nodes[i]));
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
        };
        assert!(tris.iter().all(|t| area(t) > 0.0), "{tris:?}");
        assert_eq!(tris.iter().map(area).sum::<f64>(), 1.0);
    }

    /// Given the 9/12 mm spacer's sized surface at 1 mm, meshed at B1's chord (0.01 mm), where no wall quad is left past
    /// its chord; when its volume mesh is made with split to recover and without it (the pipeline before #3364:
    /// `recover_split`, `refine_frozen_sized`, `improve`, the boundary check); then the two are the same mesh, and the
    /// run's `mesh.vtk` text of each is byte for byte the same (the user's "Approve" for #3364's wording, 2026-12-16: a
    /// run with no such quad is node for node the mesh it was before).
    /// oracle: property the split rounds change nothing when no quad is past its chord (spec E4-09, split to recover)
    #[test]
    fn a_mesh_with_no_quad_past_its_chord_is_byte_identical_to_the_mesh_before_split_to_recover() {
        let part = PartSpec::Spacer(rumi_parts::Ring {
            name: "spacer".into(),
            frame: rumi_parts::axis_frame(),
            inner_radius: Length::new(9.0),
            outer_radius: Length::new(12.0),
            length: Length::new(2.5),
        })
        .build(BrepChecks)
        .expect("the spacer");
        let max_edge = Length::new(1.0);
        let chord = sized_chord(max_edge);
        let none = BTreeMap::new();
        let surface = sized_surface_at(&part.brep, max_edge, chord, &none).expect("its surface");
        let truth = Truth::new(&part.brep, 0, chord, &none);
        let strict = BTreeSet::new();
        let before = volume_of(&surface, &strict, "spacer", max_edge, None).expect("before");
        let after = volume_of(&surface, &strict, "spacer", max_edge, Some(&truth)).expect("after");
        assert_eq!(after, before);
        assert_eq!(
            rumi_mesh::write_vtk(&after, None, None).into_bytes(),
            rumi_mesh::write_vtk(&before, None, None).into_bytes()
        );
    }

    /// Given the 9/12 mm spacer's sized surface at 1 mm, meshed at B1's chord (0.01 mm); when it is split to recover;
    /// then no quad is past its chord, so the surface is unchanged, node for node and triangle for triangle, and the mesh
    /// is the one it was before the split rounds (#3364).
    /// oracle: measured on #3364: at the default chord the volume boundary is the surface mesh
    #[test]
    fn a_surface_with_no_quad_past_its_chord_is_not_split() {
        let part = PartSpec::Spacer(rumi_parts::Ring {
            name: "spacer".into(),
            frame: rumi_parts::axis_frame(),
            inner_radius: Length::new(9.0),
            outer_radius: Length::new(12.0),
            length: Length::new(2.5),
        })
        .build(BrepChecks)
        .expect("the spacer");
        let max_edge = Length::new(1.0);
        let chord = sized_chord(max_edge);
        let none = BTreeMap::new();
        let surface = sized_surface_at(&part.brep, max_edge, chord, &none).expect("its surface");
        let truth = Truth::new(&part.brep, 0, chord, &none);
        let mut split = surface.clone();
        split_to_recover(&mut split, &BTreeSet::new(), max_edge, Some(&truth)).expect("meshed");
        assert_eq!(split.nodes, surface.nodes);
        assert_eq!(split.boundary, surface.boundary);
    }

    /// Given the last lens of `triplet.step` at 0.05 of the model's diagonal, one wall quad of which must be split; when it is
    /// split to recover; then the volume is refined once, and the split surface and the refined mesh are, bit for bit, what
    /// refining before each test gives.
    /// oracle: property CR #3488: the frozen driver never changes a wall after the wall swap, so the test reads the same before
    /// the refinement as after it; the other order is written out here
    #[test]
    fn a_solid_whose_wall_is_split_is_refined_once() {
        // 0.05 of the bounding box's diagonal
        let max_edge = Length::new(2.313308991466553);
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/step/triplet.step"),
        )
        .expect("the fixture");
        let model = rumi_step::read(&bytes, rumi_core::tolerance::IMPORT_BOOLEAN, BrepChecks)
            .expect("imports");
        let brep = &model.solids[3].brep;
        let chord = sized_chord(max_edge);
        let none = BTreeMap::new();
        let surface = sized_surface_at(brep, max_edge, chord, &none).expect("its surface");
        let truth = Truth::new(brep, 0, chord, &none);
        let strict = BTreeSet::new();

        // The other order: recover and refine, test the walls, split, and again.
        let mut want = surface.clone();
        let mut splits = 0;
        let refined = loop {
            let recovered = recover_split(&want, &[], RESTORE_SPLIT_ROUNDS).expect("recovers");
            let frozen = refine_frozen_graded(
                &recovered,
                DEFAULT_RADIUS_EDGE,
                Length::new(max_edge.value() * INTERIOR_SIZE_BAND),
                GRADE_SLOPE,
                want.nodes.len() * NODES_PER_SURFACE_NODE,
            )
            .expect("refines");
            let m = &frozen.refined.mesh;
            let past = past_chord(&want, &m.nodes, &m.boundary, &strict, &truth).expect("tested");
            if past.is_empty() {
                break frozen.refined;
            }
            splits += past.len();
            for q in past {
                split_quad(&mut want, &q);
            }
        };
        assert!(splits > 0, "the fixture has a quad to split");

        let mut got = surface.clone();
        REFINEMENTS.with(|n| n.set(0));
        let (_, frozen, _) =
            split_to_recover(&mut got, &strict, max_edge, Some(&truth)).expect("meshed");
        assert_eq!(REFINEMENTS.with(std::cell::Cell::get), 1, "refinements");
        assert_eq!(got, want, "the split surface");
        assert_eq!(frozen.refined.mesh, refined.mesh);
        assert_eq!(frozen.refined.exception, refined.exception);
    }

    /// Rings of 9 and 12 mm, each `length` mm long, one on the other, as parts `ring1` and on.
    fn rings(count: usize, length: f64) -> Vec<PartSpec> {
        (0..count)
            .map(|k| {
                let mut frame = rumi_parts::axis_frame();
                frame.origin.z = Length::new(length * k as f64);
                PartSpec::Spacer(rumi_parts::Ring {
                    name: format!("ring{}", k + 1),
                    frame,
                    inner_radius: Length::new(9.0),
                    outer_radius: Length::new(12.0),
                    length: Length::new(length),
                })
            })
            .collect()
    }

    /// The runs root `name`, removed.
    fn fresh_root(name: &str) -> std::path::PathBuf {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/rumi-mesh-inhouse-lib")
            .join(name);
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// Given one 9/12 mm ring and two bonded ones at 1 mm with a 0.002 mm chord; when they are meshed into a run with no round of
    /// splitting allowed, and with the rounds of a real run; then the first run warns of every face with a wall past its chord, with
    /// that wall's distance, the chord and, of two parts, the part's name, keeps the texts in `mesh_notes.json` and gives them again
    /// when it is reused; and the second, which leaves no such wall, has no note.
    /// oracle: closed-form a point's distance from a cylinder about z is | |(x, y)| - r |; spec E4-09: 2 bore quads of this ring
    /// reach 3.88e-3 mm at this chord without the splits
    #[test]
    fn a_wall_left_past_its_chord_is_warned_of() {
        let chords = Chords {
            default: Some(DistTol::new(Length::new(0.002))),
            ..Chords::default()
        };
        // The test below runs this one in a process of its own, at the same time, so in a directory of its own and for one ring.
        let child = std::env::var("RUMI_TEST_NOTES_DIR").unwrap_or_default();
        let counts = if child.is_empty() { 1..=2 } else { 1..=1 };
        for count in counts {
            let root = fresh_root(&format!("pastchord{count}{child}"));
            let parts = rings(count, 2.5);
            let run = || {
                mesh_parts_run_chords(&parts, Length::new(1.0), Order::Linear, &chords, &root)
                    .expect("meshes")
            };
            SPLIT_ROUNDS.with(|n| n.set(Some(0)));
            let (made, mesh) = run();
            let (again, _) = run();
            SPLIT_ROUNDS.with(|n| n.set(None));
            assert!(!made.hit && again.hit);
            let mut want: Vec<(String, f64)> = Vec::new();
            for (tag, tris) in &mesh.boundary {
                let radius = match tag.split_once(':').expect("a face tag").1 {
                    "inner" => 9.0,
                    "outer" => 12.0,
                    _ => continue,
                };
                let off = |t: &[usize; 3]| {
                    let c = [0, 1]
                        .map(|i| t.iter().map(|&v| xyz_of(mesh.nodes[v])[i]).sum::<f64>() / 3.0);
                    (c[0].hypot(c[1]) - radius).abs()
                };
                let worst = tris.iter().map(off).fold(0.0, f64::max);
                if worst > 0.002 {
                    want.push((tag.clone(), worst));
                }
            }
            assert!(!want.is_empty(), "the rings have a wall past the chord");
            let texts = run_warnings(&made.dir).expect("the notes");
            assert_eq!(texts.len(), want.len(), "{texts:?} for {want:?}");
            for (tag, worst) in &want {
                let part = format!("part {:?}", tag.split(':').next().expect("a name"));
                assert!(
                    texts.iter().any(|t| {
                        t.contains(&format!("face {tag}: "))
                            && t.contains(&format!("up to {worst:.5} mm off"))
                            && t.contains("the 0.0020 mm chord")
                            && t.contains(&part) == (count > 1)
                    }),
                    "{tag} {worst}: {texts:?}"
                );
            }
            assert_eq!(run_warnings(&again.dir).expect("the notes"), texts);
            assert!(made.manifest.outputs.contains_key("mesh_notes.json"));

            let (split, _) = mesh_parts_run_chords(
                &parts,
                Length::new(1.0),
                Order::Linear,
                &chords,
                &fresh_root(&format!("pastchord{count}{child}-split")),
            )
            .expect("meshes");
            assert_eq!(run_warnings(&split.dir).expect("no notes"), [""; 0]);
            assert!(!split.dir.join("mesh_notes.json").exists());
        }
    }

    /// Given the runs of the test above, made and reused in a process of its own; then its stderr has each warning twice.
    /// oracle: property a caller of the library is told what the run's notes say, as of a dropped cap (director, 2026-12-23)
    #[test]
    fn a_wall_left_past_its_chord_is_a_warning_on_stderr() {
        let out = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args([
                "tests::a_wall_left_past_its_chord_is_warned_of",
                "--exact",
                "--nocapture",
            ])
            .env("RUMI_TEST_NOTES_DIR", "-child")
            .output()
            .expect("runs");
        assert!(out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        let mut warnings: Vec<&str> = err.lines().filter(|l| l.starts_with("warning: ")).collect();
        let all = warnings.len();
        warnings.sort_unstable();
        warnings.dedup();
        assert!(!warnings.is_empty(), "stderr was {err:?}");
        assert_eq!(all, 2 * warnings.len(), "stderr was {err:?}");
    }

    /// Given a run with a wall left past its chord, made to look like one of a build from before these warnings: another build in its
    /// manifest and no `mesh_notes.json`; when the same mesh is asked for; then it is made again under the same id, and warns.
    /// oracle: property spec E2-04, the hit rule: a run of another build is not reused
    #[test]
    fn a_run_from_before_the_warnings_is_made_again_and_warns() {
        let root = fresh_root("before_the_warnings");
        let parts = rings(1, 2.5);
        let chords = Chords {
            default: Some(DistTol::new(Length::new(0.002))),
            ..Chords::default()
        };
        let run = || {
            SPLIT_ROUNDS.with(|n| n.set(Some(0)));
            let made =
                mesh_parts_run_chords(&parts, Length::new(1.0), Order::Linear, &chords, &root);
            SPLIT_ROUNDS.with(|n| n.set(None));
            made.expect("meshes").0
        };
        let first = run();
        let told = run_warnings(&first.dir).expect("the notes");
        assert_eq!(told.len(), 1, "{told:?}");
        let path = first.dir.join("manifest.json");
        let text = std::fs::read(&path).expect("the manifest");
        let mut old: serde_json::Value = serde_json::from_slice(&text).expect("JSON");
        old["build"] = "an-earlier-build".into();
        let outputs = old["outputs"].as_object_mut().expect("the files");
        assert!(outputs.remove(run::MESH_NOTES).is_some());
        std::fs::write(&path, old.to_string()).expect("written");
        std::fs::remove_file(first.dir.join(run::MESH_NOTES)).expect("removed");
        assert_eq!(run_warnings(&first.dir).expect("no notes"), [""; 0]);
        let again = run();
        assert!(!again.hit);
        assert_eq!(again.id, first.id);
        assert_eq!(run_warnings(&again.dir).expect("the notes"), told);
    }

    /// Given one ring 0.02 mm thick, so of flat tets, and two bonded ones, whose improvement pass may add no node; when they are meshed into a run; then the run warns
    /// that the pass stopped at its limit, with the limit and, of two parts, each part's name; and with a real run's limit it does not.
    /// oracle: property spec E4-09, step 5: insertion while the node count is under `max_nodes`
    #[test]
    fn a_pass_stopped_at_the_node_limit_is_warned_of() {
        for count in [1, 2] {
            let parts = rings(count, 0.02);
            let run = |name: &str| {
                let root = fresh_root(&format!("nodelimit{count}{name}"));
                let (h, chords) = (Length::new(3.0), Chords::default());
                let (run, mesh) = mesh_parts_run_chords(&parts, h, Order::Linear, &chords, &root)
                    .expect("meshes");
                (run_warnings(&run.dir).expect("the notes"), mesh.nodes.len())
            };
            IMPROVE_NODES.with(|n| n.set(Some(0)));
            let (texts, nodes) = run("");
            IMPROVE_NODES.with(|n| n.set(None));
            assert_eq!(texts.len(), count, "{texts:?}");
            for (k, text) in texts.iter().enumerate() {
                assert!(text.contains("stopped adding nodes"), "{text}");
                // One part's mesh has as many nodes as the limit allows.
                let limit = format!("limit of {nodes} nodes");
                assert!(count > 1 || text.contains(&limit), "{limit}: {text}");
                let part = format!("part \"ring{}\"", k + 1);
                assert_eq!(text.contains(&part), count > 1, "{text}");
            }
            assert_eq!(run("-real").0, [""; 0]);
        }
    }

    /// Given three solids that may add 100 nodes together, of which two have added 60 and 30; when those two are to be made again; then the
    /// first may add all 100, and once it has added 70 the second 30, whatever they had before.
    /// oracle: property the sum of what the solids add is at most 100
    #[test]
    fn solids_made_again_are_not_held_to_what_they_had() {
        let shared = SharedNodes {
            all: 130,
            surface: vec![10, 10, 10],
            spare: 100,
            added: std::cell::RefCell::new(vec![0; 3]),
        };
        shared.note(0, 70);
        shared.note(1, 40);
        assert_eq!([0, 1, 2].map(|k| shared.limit(k).here), [80, 50, 20]);
        shared.forget(&BTreeSet::from([0, 1]));
        assert_eq!(shared.limit(0).here, 110);
        shared.note(0, 80);
        assert_eq!(shared.limit(1).here, 40);
    }

    /// Given two wide rings that bond over part of their ends, so finely meshed that the bonded faces take more points than the default allows; when
    /// their surfaces are made; then they are refused with that number, and with a larger `max_face_points` they are made and bond.
    /// oracle: closed-form a triangle of side h has an area of 0.43 h^2 and a mesh twice as many triangles as points, so the 10,996 mm^2
    /// that the two ends cover together take about 12,700 points at 1 mm
    #[test]
    fn a_bonded_face_over_its_points_is_made_with_a_larger_limit() {
        let ring = |name: &str, z: f64, inner: f64, outer: f64| {
            let frame = rumi_parts::Frame {
                origin: rumi_core::units::Point3 {
                    x: Length::new(0.0),
                    y: Length::new(0.0),
                    z: Length::new(z),
                },
                ..rumi_parts::axis_frame()
            };
            PartSpec::Spacer(rumi_parts::Ring {
                name: name.into(),
                frame,
                inner_radius: Length::new(inner),
                outer_radius: Length::new(outer),
                length: Length::new(2.0),
            })
            .build(BrepChecks)
            .expect("a ring")
        };
        let rings = [ring("a", 0.0, 10.0, 54.0), ring("b", 2.0, 12.0, 60.0)];
        let solids: Vec<(&Brep, &str)> =
            (rings.iter()).map(|p| (&p.brep, p.name.as_str())).collect();
        let h = Length::new(1.0);
        let made = |max_face_points| {
            let chords = Resolved {
                settings: Settings {
                    max_face_points,
                    ..Settings::default()
                },
                ..resolve_chords(&solids, h, &Chords::default()).expect("chords")
            };
            let mut cap = Cap {
                on: true,
                used: false,
            };
            overlaid_surfaces(&solids, h, &chords, &mut cap).map(|(o, _)| o.bonds.len())
        };
        let refused = made(None).unwrap_err().to_string();
        assert!(
            refused.contains("the point budget of 10000 ran out"),
            "{refused}"
        );
        assert_eq!(made(Some(40_000)).expect("bonds"), 1);
    }

    #[test]
    fn a_missing_step_is_io() {
        let spec = Spec {
            max_edge: rumi_core::Length::new(1.0),
            import_tolerance: rumi_core::Length::new(1.0e-3),
        };
        let path = std::path::Path::new("/nonexistent/rumi-inhouse/missing.step");
        let err = mesh_step(path, &spec, std::path::Path::new("/nonexistent/runs"))
            .map(|_| ())
            .unwrap_err();
        match err {
            rumi_core::Error::Failed { what: "io", detail } => {
                assert!(detail.contains("missing.step"), "{detail}")
            }
            other => panic!("expected io, got {other:?}"),
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("rumi-mesh-inhouse-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn hex_step() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step")
    }

    fn hex_spec() -> Spec {
        Spec {
            max_edge: rumi_core::Length::new(5.0),
            import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        }
    }

    /// Given the hex prism at 5 mm; when `mesh_step` meshes it; then every `Check::ALL` passes, the eight faces
    /// carry `brep:0` to `brep:7`, the one region is the product, and the run holds its files.
    /// oracle: property `rumi-validate` checkers; the face tags of ADR-0032
    #[test]
    fn the_hex_prism_meshes() {
        use rumi_validate::{Check, Validate};
        let root = scratch("hex");
        let (run, m) = mesh_step(&hex_step(), &hex_spec(), &root).expect("the hex prism meshes");
        let report = m.validate();
        assert!(report.is_pass(), "{report}");
        for check in Check::ALL {
            assert!(report.ran().contains(&check), "{check} did not run");
        }
        let tags: Vec<&str> = m.boundary.keys().map(String::as_str).collect();
        let mut want: Vec<String> = (0..8).map(|i| format!("brep:{i}")).collect();
        want.sort();
        assert_eq!(tags, want);
        assert!(
            m.regions.iter().all(|r| r == "hex_prism"),
            "{:?}",
            m.regions[0]
        );
        assert_eq!(run.manifest.tool, "inhouse");
        for f in ["input.step", "params.json", "mesh.vtk", "manifest.json"] {
            assert!(run.dir.join(f).is_file(), "{f} is missing");
        }
    }

    /// Given a STEP with a `faces.json` or a `heal.json` beside it; when it is meshed; then the error names the file.
    /// oracle: spec E4-09 (the in-house mesher reads no sidecar)
    #[test]
    fn a_face_map_beside_is_refused() {
        for sidecar in ["faces.json", "heal.json"] {
            let dir = scratch(&format!("beside-{sidecar}"));
            let step = dir.join("hex_prism.step");
            std::fs::copy(hex_step(), &step).unwrap();
            std::fs::write(dir.join(format!("hex_prism.{sidecar}")), "{}").unwrap();
            let err = mesh_step(&step, &hex_spec(), &dir.join("runs"))
                .map(|_| ())
                .unwrap_err();
            match err {
                rumi_core::Error::Failed {
                    what: "sidecar",
                    detail,
                } => {
                    assert!(detail.contains(sidecar), "{detail}")
                }
                other => panic!("expected sidecar, got {other:?}"),
            }
        }
    }

    /// Given the triplet's `lens2` alone at 1 mm; when `mesh_solids` meshes it; then it is Ok: `recover`'s nodes
    /// may differ from the surface's by up to `PLANAR_SNAP` and the check holds the mesh to `recover`'s.
    /// oracle: property `rumi-mesh-tet` README (`recover` snaps planar faces by at most `PLANAR_SNAP`)
    #[test]
    fn a_snapped_lens_meshes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/triplet.step");
        let bytes = std::fs::read(path).unwrap();
        let mut model = rumi_step::read(
            &bytes,
            DistTol::new(rumi_core::tolerance::IMPORT_BOOLEAN.length()),
            BrepChecks,
        )
        .unwrap();
        model.solids.retain(|s| s.product == "lens2");
        assert_eq!(model.solids.len(), 1);
        let spec = Spec {
            max_edge: rumi_core::Length::new(1.0),
            import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        };
        mesh_solids(&model, &spec).expect("lens2 meshes");
    }

    /// Given the hex prism's surface and its volume mesh; when the boundary is compared; then the mesh passes, and
    /// a moved node (one bit), a node added first, a triangle of another tag or a reversed winding is `Failed`.
    /// oracle: metamorphic a boundary edited from the passing one differs from the surface
    #[test]
    fn a_boundary_that_is_not_the_surface_is_failed() {
        let bytes = std::fs::read(hex_step()).unwrap();
        let model = rumi_step::read(
            &bytes,
            DistTol::new(hex_spec().import_tolerance),
            BrepChecks,
        )
        .unwrap();
        let surface = sized_surface(&model.solids[0], &hex_spec()).unwrap();
        let mesh = mesh_solids(&model, &hex_spec()).unwrap();
        let nodes = recover(&surface, &[]).unwrap().mesh.nodes;
        check_boundary(&surface, &nodes, &mesh).expect("the hex prism's boundary is its surface");

        let failed = |m: &VolumeMesh| match check_boundary(&surface, &nodes, m) {
            Err(rumi_core::Error::Failed {
                what: "boundary", ..
            }) => {}
            other => panic!("expected boundary, got {other:?}"),
        };
        let mut moved = mesh.clone();
        let x = moved.nodes[0].x.value();
        moved.nodes[0].x = rumi_core::Length::new(f64::from_bits(x.to_bits() ^ 1));
        failed(&moved);

        let mut shifted = mesh.clone();
        shifted.nodes.remove(0);
        failed(&shifted);

        let mut retagged = mesh.clone();
        let mut tags = retagged.boundary.keys().cloned();
        let (a, b) = (tags.next().unwrap(), tags.next().unwrap());
        let t = retagged.boundary.get_mut(&a).unwrap().pop().unwrap();
        retagged.boundary.get_mut(&b).unwrap().push(t);
        failed(&retagged);

        let mut reversed = mesh.clone();
        let t = &mut reversed.boundary.values_mut().next().unwrap()[0];
        t.swap(1, 2);
        failed(&reversed);
    }

    /// The first pair of triangles of one tag that share an edge with opposite directions, and the pair of the quad's
    /// other diagonal with the same outline: `(tag, [t1, t2], [s1, s2])`.
    fn a_quad(m: &VolumeMesh) -> (String, [[usize; 3]; 2], [[usize; 3]; 2]) {
        for (tag, ts) in &m.boundary {
            for (i, a) in ts.iter().enumerate() {
                for b in &ts[i + 1..] {
                    for k in 0..3 {
                        let (u, v, w) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
                        for l in 0..3 {
                            if b[l] == v && b[(l + 1) % 3] == u {
                                let x = b[(l + 2) % 3];
                                return (tag.clone(), [*a, *b], [[x, v, w], [w, u, x]]);
                            }
                        }
                    }
                }
            }
        }
        panic!("no quad");
    }

    fn replace(m: &mut VolumeMesh, tag: &str, old: [[usize; 3]; 2], new: &[[usize; 3]]) {
        let ts = m.boundary.get_mut(tag).unwrap();
        ts.retain(|t| !old.iter().any(|o| canonical(*o) == canonical(*t)));
        ts.extend_from_slice(new);
    }

    /// Given the hex prism's passing mesh; when one quad's diagonal is changed; then the boundary passes, and
    /// changing one triangle only, a gained pair of another tag or a gained pair of reversed winding is `Failed`.
    /// oracle: metamorphic a boundary edited from the passing one by one diagonal swap (spec E4-09)
    #[test]
    fn a_swapped_quad_is_accepted() {
        let bytes = std::fs::read(hex_step()).unwrap();
        let model = rumi_step::read(
            &bytes,
            DistTol::new(hex_spec().import_tolerance),
            BrepChecks,
        )
        .unwrap();
        let surface = sized_surface(&model.solids[0], &hex_spec()).unwrap();
        let mesh = mesh_solids(&model, &hex_spec()).unwrap();
        let nodes = recover(&surface, &[]).unwrap().mesh.nodes;
        let (tag, old, new) = a_quad(&mesh);

        let mut swapped = mesh.clone();
        replace(&mut swapped, &tag, old, &new);
        check_boundary(&surface, &nodes, &swapped).expect("a swapped quad is accepted");

        let failed = |m: &VolumeMesh| match check_boundary(&surface, &nodes, m) {
            Err(rumi_core::Error::Failed {
                what: "boundary", ..
            }) => {}
            other => panic!("expected boundary, got {other:?}"),
        };
        let mut alone = mesh.clone();
        replace(&mut alone, &tag, [old[0], old[0]], &new[..1]);
        failed(&alone);

        let mut other = mesh.clone();
        let other_tag = mesh.boundary.keys().find(|k| **k != tag).unwrap().clone();
        replace(&mut other, &tag, old, &[]);
        other.boundary.get_mut(&other_tag).unwrap().extend(new);
        failed(&other);

        let mut extra_tag = mesh.clone();
        extra_tag.boundary.insert("brep:none".into(), Vec::new());
        failed(&extra_tag);

        let mut reversed = mesh.clone();
        let rev: Vec<[usize; 3]> = new.iter().map(|t| [t[0], t[2], t[1]]).collect();
        replace(&mut reversed, &tag, old, &rev);
        failed(&reversed);
    }

    /// Given Cooke Lens 2 at 1 mm (`IMPORT_COOKE`); when `mesh_solids` meshes it; then it is Ok: its boundary
    /// differs from the surface's by wall quads that carry their other diagonal.
    /// oracle: property spec E4-09 (a wall quad may carry its other diagonal)
    #[test]
    fn cooke_lens2_meshes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/Cooke Triplet Barrel Demo.step");
        let bytes = std::fs::read(path).unwrap();
        let mut model = rumi_step::read(
            &bytes,
            DistTol::new(rumi_core::tolerance::IMPORT_COOKE.length()),
            BrepChecks,
        )
        .unwrap();
        model.solids.retain(|s| s.product == "Lens 2");
        assert_eq!(model.solids.len(), 1);
        let spec = Spec {
            max_edge: rumi_core::Length::new(1.0),
            import_tolerance: rumi_core::tolerance::IMPORT_COOKE.length(),
        };
        mesh_solids(&model, &spec).expect("Cooke Lens 2 meshes");
    }

    /// Given literal triangle lists; when `same_but_swapped_quads` pairs the lost with the gained triangles; then a
    /// pentagon and a hexagon re-fan and the unpaired cases are false, and two edge-sharing swapped quads are true.
    /// oracle: spec E4-09 (the pairing rule), checked by hand on literal lists
    #[test]
    fn the_quad_pairing_is_unique() {
        // A pentagon fan re-fanned from node 1 is no set of swapped quads, nor is the matching hexagon.
        assert!(!same_but_swapped_quads(
            &[[0, 1, 2], [0, 2, 3], [0, 3, 4]],
            &[[1, 2, 3], [1, 3, 4], [1, 4, 0]]
        ));
        assert!(!same_but_swapped_quads(
            &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]],
            &[[1, 2, 3], [1, 3, 4], [1, 4, 5], [1, 5, 0]]
        ));
        // Two quads sharing an edge, both on their other diagonal.
        assert!(same_but_swapped_quads(
            &[[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]],
            &[[0, 1, 3], [1, 4, 3], [1, 2, 4], [2, 5, 4]]
        ));
        // One lost triangle with two partners, each completing a gained pair: not unique.
        assert!(!same_but_swapped_quads(
            &[[2, 0, 3], [3, 0, 4], [2, 3, 4], [4, 0, 2], [1, 2, 0]],
            &[[1, 2, 4], [4, 0, 1], [2, 4, 3], [3, 0, 2], [0, 4, 2]]
        ));
        // Every lost triangle has one partner, but a gained triangle is left out of the pairs.
        assert!(!same_but_swapped_quads(
            &[[0, 1, 4], [0, 2, 4], [0, 3, 1], [0, 3, 2]],
            &[[0, 1, 2], [0, 3, 4], [1, 4, 3], [2, 4, 3]]
        ));
    }

    /// Given the five literal lists of `the_quad_pairing_is_unique`; when their triangles are listed in reverse order
    /// and each is rotated one corner; then `same_but_swapped_quads` gives the same five answers.
    /// oracle: metamorphic, a triangle set has no order and a rotation keeps the winding
    #[test]
    fn the_quad_pairing_ignores_order() {
        type Tris<'a> = &'a [[usize; 3]];
        let cases: [(Tris, Tris, bool); 5] = [
            (
                &[[0, 1, 2], [0, 2, 3], [0, 3, 4]],
                &[[1, 2, 3], [1, 3, 4], [1, 4, 0]],
                false,
            ),
            (
                &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]],
                &[[1, 2, 3], [1, 3, 4], [1, 4, 5], [1, 5, 0]],
                false,
            ),
            (
                &[[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]],
                &[[0, 1, 3], [1, 4, 3], [1, 2, 4], [2, 5, 4]],
                true,
            ),
            (
                &[[2, 0, 3], [3, 0, 4], [2, 3, 4], [4, 0, 2], [1, 2, 0]],
                &[[1, 2, 4], [4, 0, 1], [2, 4, 3], [3, 0, 2], [0, 4, 2]],
                false,
            ),
            (
                &[[0, 1, 4], [0, 2, 4], [0, 3, 1], [0, 3, 2]],
                &[[0, 1, 2], [0, 3, 4], [1, 4, 3], [2, 4, 3]],
                false,
            ),
        ];
        let shuffled =
            |ts: Tris| -> Vec<[usize; 3]> { ts.iter().rev().map(|&[a, b, c]| [b, c, a]).collect() };
        for (want, got, answer) in cases {
            assert_eq!(
                same_but_swapped_quads(&shuffled(want), &shuffled(got)),
                answer
            );
        }
    }

    /// Given `two_slab.step`; when meshed; then one mesh of regions `metal` and `glass` with no boundary triangle
    /// that is a face of two tets, the tags exactly `brep:<k>:<i>` of each solid's faces but the bonded one, and every
    /// check passes.
    /// oracle: property `rumi-validate`; ADR-0054
    #[test]
    fn two_solids_merge() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/two_slab.step");
        let bytes = std::fs::read(path).unwrap();
        let model = rumi_step::read(
            &bytes,
            DistTol::new(rumi_core::tolerance::IMPORT_BOOLEAN.length()),
            BrepChecks,
        )
        .unwrap();
        let spec = hex_spec();
        let m = mesh_solids(&model, &spec).expect("two slabs mesh");
        let regions: BTreeSet<&str> = m.regions.iter().map(String::as_str).collect();
        assert_eq!(regions, BTreeSet::from(["metal", "glass"]));
        let mut faces: BTreeMap<[usize; 3], Vec<&str>> = BTreeMap::new();
        for (t, r) in m.tets.iter().zip(&m.regions) {
            for f in [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]] {
                let mut n = f.map(|k| t[k]);
                n.sort_unstable();
                faces.entry(n).or_default().push(r);
            }
        }
        let shared: Vec<[usize; 3]> = faces
            .iter()
            .filter(|(_, r)| r.len() == 2 && r[0] != r[1])
            .map(|(f, _)| *f)
            .collect();
        assert!(!shared.is_empty(), "no shared triangle");
        for t in m.boundary.values().flatten() {
            let mut n = *t;
            n.sort_unstable();
            assert!(!shared.contains(&n), "{n:?} is shared and on the boundary");
        }
        let surfaces: Vec<SurfaceMesh> = model
            .solids
            .iter()
            .map(|s| sized_surface(s, &spec).unwrap())
            .collect();
        let overlaid = interface::overlay(&surfaces, spec.max_edge).unwrap();
        assert_eq!(overlaid.bonds.len(), 1);
        let bonded = [&overlaid.bonds[0].a, &overlaid.bonds[0].b];
        let mut want: BTreeSet<String> = BTreeSet::new();
        for (k, surf) in surfaces.iter().enumerate() {
            for tag in surf.boundary.keys() {
                if !bonded.iter().any(|(bk, bt)| *bk == k && bt == tag) {
                    want.insert(assembly_tag(k, tag));
                }
            }
        }
        assert_eq!(want.len(), 10);
        let got: BTreeSet<String> = m.boundary.keys().cloned().collect();
        assert_eq!(got, want);
        assert!(m.validate().is_pass());
    }

    /// Given tags; when assembled for solid 2; then a generated `brep:<i>` becomes `brep:<k>:<i>` and others are kept.
    /// oracle: ADR-0054 (assembly tags are solid then face)
    #[test]
    fn assembly_tags_are_solid_then_face() {
        assert_eq!(assembly_tag(2, "brep:7"), "brep:2:7");
        assert_eq!(assembly_tag(2, "mount"), "mount");
        assert_eq!(assembly_tag(2, "brep:"), "brep:");
        assert_eq!(assembly_tag(2, "brep:x"), "brep:x");
        assert_eq!(assembly_tag(2, "brep:1:2"), "brep:1:2");
    }

    /// Given `two_slab.step`; when meshed; then the boundary tags are each solid's faces as `brep:<k>:<i>` but the
    /// bonded one of each.
    /// oracle: ADR-0054 (the tag rule); fixture `two_slab.step` (faces on z = 30: face 5 of solid 0, face 4 of solid 1, by shell order)
    #[test]
    fn two_slabs_tags_are_solid_then_face() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/two_slab.step");
        let bytes = std::fs::read(path).unwrap();
        let model = rumi_step::read(
            &bytes,
            DistTol::new(rumi_core::tolerance::IMPORT_BOOLEAN.length()),
            BrepChecks,
        )
        .unwrap();
        let m = mesh_solids(&model, &hex_spec()).expect("two slabs mesh");
        let got: Vec<&str> = m.boundary.keys().map(String::as_str).collect();
        let want: Vec<&str> = vec![
            "brep:0:0", "brep:0:1", "brep:0:2", "brep:0:3", "brep:0:4", "brep:1:0", "brep:1:1",
            "brep:1:2", "brep:1:3", "brep:1:5",
        ];
        assert_eq!(got, want);
    }

    /// Given a model of two solids of one product; when meshed; then it is `NotImplemented`.
    /// oracle: ADR-0054 (a duplicate product is refused)
    #[test]
    fn a_duplicate_product_is_not_implemented() {
        let bytes = std::fs::read(hex_step()).unwrap();
        let mut model = rumi_step::read(
            &bytes,
            DistTol::new(hex_spec().import_tolerance),
            BrepChecks,
        )
        .unwrap();
        let again = model.solids[0].clone();
        model.solids.push(again);
        match mesh_solids(&model, &hex_spec()) {
            Err(rumi_core::Error::NotImplemented { what }) => {
                assert!(what.contains("one product"), "{what}")
            }
            other => panic!("expected NotImplemented, got {other:?}"),
        }
    }

    /// Two solids' surfaces bonded on the unit square 0-1-2-3, its diagonal 0-2: mesh 0 tags it "a", mesh 1 "b" with its
    /// nodes numbered 10 higher and its triangles reversed. `shared` of the two triangles are the bond's.
    fn bonded_square(shared: usize) -> interface::Overlaid {
        let (a, b) = (vec![[0, 1, 2], [0, 2, 3]], vec![[10, 12, 11], [10, 13, 12]]);
        let of = |tag: &str, ts: &Vec<[usize; 3]>| SurfaceMesh {
            boundary: BTreeMap::from([(tag.to_string(), ts.clone())]),
            ..Default::default()
        };
        interface::Overlaid {
            meshes: vec![of("a", &a), of("b", &b)],
            bonds: vec![interface::Bond {
                a: (0, "a".into()),
                b: (1, "b".into()),
                shared: a.into_iter().zip(b).take(shared).collect(),
            }],
        }
    }

    fn with_boundary(tag: &str, triangles: &[[usize; 3]]) -> VolumeMesh {
        VolumeMesh {
            boundary: BTreeMap::from([(tag.to_string(), triangles.to_vec())]),
            ..Default::default()
        }
    }

    /// Given two solids bonded on a square, when the mesh of either has the square on its other diagonal, 1-3; then both
    /// surfaces and the bond take 1-3, each solid with its own winding, and both are to be meshed again; taken once more,
    /// nothing changes.
    /// oracle: closed-form the square's two triangulations; property a shared triangle is reversed in the second solid
    #[test]
    fn a_diagonal_one_solid_swaps_on_a_bonded_square_is_taken_by_both() {
        let sorted = |ts: &[[usize; 3]]| -> BTreeSet<[usize; 3]> {
            ts.iter().map(|&t| canonical(t)).collect()
        };
        let (a, b) = ([[0, 1, 3], [1, 2, 3]], [[10, 13, 11], [11, 13, 12]]);
        for (k, tag, has) in [(0, "a", a), (1, "b", b)] {
            let mut o = bonded_square(2);
            let mut changed = BTreeSet::new();
            adopt_swaps(&mut o, k, &with_boundary(tag, &has), &mut changed);
            assert_eq!(changed, BTreeSet::from([0, 1]), "from solid {k}");
            assert_eq!(sorted(&o.meshes[0].boundary["a"]), sorted(&a));
            assert_eq!(sorted(&o.meshes[1].boundary["b"]), sorted(&b));
            for (x, y) in &o.bonds[0].shared {
                assert_eq!([x[0] + 10, x[2] + 10, x[1] + 10], *y, "from solid {k}");
            }
            let (once, mut again) = (o.clone(), BTreeSet::new());
            adopt_swaps(&mut o, k, &with_boundary(tag, &has), &mut again);
            assert!(again.is_empty());
            assert_eq!(o, once);
        }
    }

    /// Given two solids bonded on a square, only one of whose meshes, the first's or the second's, has it on its other diagonal,
    /// 1-3; when a round takes the swaps of both meshes; then both surfaces have 1-3. The other mesh was made before the swap, so
    /// it has no say on it until it is made again.
    /// oracle: metamorphic the order of the solids does not change the diagonal taken
    #[test]
    fn a_swap_is_not_undone_by_the_other_solids_older_mesh() {
        let sorted = |ts: &[[usize; 3]]| -> BTreeSet<[usize; 3]> {
            ts.iter().map(|&t| canonical(t)).collect()
        };
        let (a, b) = ([[0, 1, 3], [1, 2, 3]], [[10, 13, 11], [11, 13, 12]]);
        let strict = [BTreeSet::from(["a".into()]), BTreeSet::from(["b".into()])];
        for swapped in [0, 1] {
            let mut o = bonded_square(2);
            let mut made = [
                with_boundary("a", &o.meshes[0].boundary["a"]),
                with_boundary("b", &o.meshes[1].boundary["b"]),
            ];
            made[swapped] = [with_boundary("a", &a), with_boundary("b", &b)][swapped].clone();
            let again = adopt_round(&mut o, &strict, &[&made[0], &made[1]]);
            assert_eq!(again, BTreeSet::from([0, 1]), "swapped in {swapped}");
            assert_eq!(
                sorted(&o.meshes[0].boundary["a"]),
                sorted(&a),
                "swapped in {swapped}"
            );
            assert_eq!(
                sorted(&o.meshes[1].boundary["b"]),
                sorted(&b),
                "swapped in {swapped}"
            );
        }
    }

    /// Given the square with only one of its two triangles bonded, on its other diagonal in solid 0; then nothing changes:
    /// that diagonal would cross the bond's outline, which the boundary check refuses.
    /// oracle: property the bond's region is the overlap of the two faces, whatever its triangles
    #[test]
    fn a_swap_across_the_bonds_outline_is_not_taken() {
        let mut o = bonded_square(1);
        let (before, mut changed) = (o.clone(), BTreeSet::new());
        let has = with_boundary("a", &[[0, 1, 3], [1, 2, 3]]);
        adopt_swaps(&mut o, 0, &has, &mut changed);
        assert!(changed.is_empty());
        assert_eq!(o, before);
    }

    /// Given the hex prism's passing mesh with one quad on its other diagonal; when the boundary is checked with that
    /// tag strict; then it is `Failed` `boundary`, and with no strict tag it passes.
    /// oracle: metamorphic a swapped quad is allowed on a wall and not on a bonded face (CR #2614)
    #[test]
    fn a_swapped_quad_on_a_strict_tag_is_failed() {
        let bytes = std::fs::read(hex_step()).unwrap();
        let model = rumi_step::read(
            &bytes,
            DistTol::new(hex_spec().import_tolerance),
            BrepChecks,
        )
        .unwrap();
        let surface = sized_surface(&model.solids[0], &hex_spec()).unwrap();
        let mesh = mesh_solids(&model, &hex_spec()).unwrap();
        let nodes = recover(&surface, &[]).unwrap().mesh.nodes;
        let (tag, old, new) = a_quad(&mesh);
        let mut swapped = mesh.clone();
        replace(&mut swapped, &tag, old, &new);
        check_boundary_strict(&surface, &nodes, &swapped, &BTreeSet::new())
            .expect("a swapped quad passes when no tag is strict");
        let strict = BTreeSet::from([tag]);
        match check_boundary_strict(&surface, &nodes, &swapped, &strict) {
            Err(rumi_core::Error::Failed {
                what: "boundary", ..
            }) => {}
            other => panic!("expected boundary, got {other:?}"),
        }
        check_boundary_strict(&surface, &nodes, &mesh, &strict)
            .expect("the unswapped mesh passes strict");
    }
    /// A tetrahedron's surface, one tag per face, wound outward: the unit corner at the origin.
    fn corner() -> SurfaceMesh {
        let p = |x: f64, y: f64, z: f64| rumi_core::units::Point3 {
            x: rumi_core::Length::new(x),
            y: rumi_core::Length::new(y),
            z: rumi_core::Length::new(z),
        };
        SurfaceMesh {
            nodes: vec![p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)],
            boundary: BTreeMap::from([
                ("brep:0".to_string(), vec![[0, 2, 1]]),
                ("brep:1".to_string(), vec![[0, 1, 3]]),
                ("brep:2".to_string(), vec![[0, 3, 2]]),
                ("brep:3".to_string(), vec![[1, 2, 3]]),
            ]),
            shells: vec![(0..4).map(|i| format!("brep:{i}")).collect()],
            genus: vec![0],
        }
    }

    /// `surface` with each of `splits` (an edge and the point's coordinates) made in order: the point appended as the
    /// next node and every triangle on the edge cut in two, as `recover` splits a segment (E4-07 step 6.1).
    fn split_corner(
        splits: &[([usize; 2], [f64; 3])],
    ) -> (Vec<rumi_core::units::Point3>, VolumeMesh) {
        split_of(corner(), splits)
    }

    /// [`split_corner`] on any surface.
    fn split_of(
        s: SurfaceMesh,
        splits: &[([usize; 2], [f64; 3])],
    ) -> (Vec<rumi_core::units::Point3>, VolumeMesh) {
        let mut nodes = s.nodes.clone();
        let mut boundary = s.boundary.clone();
        for &([a, b], [x, y, z]) in splits {
            let m = nodes.len();
            nodes.push(rumi_core::units::Point3 {
                x: rumi_core::Length::new(x),
                y: rumi_core::Length::new(y),
                z: rumi_core::Length::new(z),
            });
            for tris in boundary.values_mut() {
                *tris = tris
                    .iter()
                    .flat_map(|t| {
                        if t.contains(&a) && t.contains(&b) {
                            vec![
                                t.map(|v| if v == b { m } else { v }),
                                t.map(|v| if v == a { m } else { v }),
                            ]
                        } else {
                            vec![*t]
                        }
                    })
                    .collect();
            }
        }
        let mesh = VolumeMesh {
            nodes: nodes.clone(),
            boundary,
            ..Default::default()
        };
        (nodes, mesh)
    }

    fn boundary_failed(r: Result<(), rumi_core::Error>) {
        match r {
            Err(rumi_core::Error::Failed {
                what: "boundary", ..
            }) => {}
            other => panic!("expected boundary, got {other:?}"),
        }
    }

    /// Given a tetrahedron's surface whose edge 0-1 (between two tags) recover split at its midpoint, then the new
    /// edge 0-4 split again; when the boundary is checked with the points reported (the recovered nodes); then it
    /// passes, and so does an edge inside one tag's two triangles.
    /// oracle: property spec E4-09 as amended by CR #3223 (a surface triangle tiled by the volume's triangles whose
    /// extra vertices are reported Steiner points on its edges, same tag and winding); the splits written by hand
    #[test]
    fn a_reported_split_on_an_unbonded_face_passes() {
        let surface = corner();
        let (nodes, mesh) = split_corner(&[([0, 1], [0.5, 0., 0.])]);
        check_boundary(&surface, &nodes, &mesh).expect("one split passes");
        let (nodes, mesh) = split_corner(&[([0, 1], [0.5, 0., 0.]), ([0, 4], [0.25, 0., 0.])]);
        check_boundary(&surface, &nodes, &mesh).expect("a split of a split passes");
        // Both of the edge's triangles under one tag: brep:1 and brep:3 merged into one face of two triangles.
        let mut one = corner();
        let t = one.boundary.remove("brep:3").unwrap();
        one.boundary.get_mut("brep:1").unwrap().extend(t);
        one.shells = vec![vec!["brep:0".into(), "brep:1".into(), "brep:2".into()]];
        let (nodes, mut mesh) = split_corner(&[([1, 3], [0.5, 0., 0.5])]);
        let t = mesh.boundary.remove("brep:3").unwrap();
        mesh.boundary.get_mut("brep:1").unwrap().extend(t);
        check_boundary(&one, &nodes, &mesh).expect("a split inside one tag passes");
    }

    /// Given the split tetrahedron; when a tag that holds the point is strict; then it is `Failed` `boundary`, and a tag
    /// that does not hold it may be strict.
    /// oracle: property spec E4-09 as amended by CR #3223 (a strict, bonded tag stays exact: the other solid would not
    /// share the split)
    #[test]
    fn a_split_on_a_strict_tag_is_failed() {
        let surface = corner();
        let (nodes, mesh) = split_corner(&[([0, 1], [0.5, 0., 0.])]);
        boundary_failed(check_boundary_strict(
            &surface,
            &nodes,
            &mesh,
            &BTreeSet::from(["brep:0".to_string()]),
        ));
        check_boundary_strict(
            &surface,
            &nodes,
            &mesh,
            &BTreeSet::from(["brep:3".to_string()]),
        )
        .expect("the point is not on brep:3");
    }

    /// Given the split tetrahedron; when the point is not among the recovered nodes, when one of its triangles is wound
    /// the other way, or when a split triangle is left whole beside its halves; then each is `Failed` `boundary`.
    /// oracle: metamorphic each edit of the passing split breaks the amended contract (CR #3223)
    #[test]
    fn an_unreported_point_or_a_flipped_half_is_failed() {
        let surface = corner();
        let (nodes, mesh) = split_corner(&[([0, 1], [0.5, 0., 0.])]);
        boundary_failed(check_boundary(&surface, &nodes[..4], &mesh));
        let mut flipped = mesh.clone();
        flipped.boundary.get_mut("brep:0").unwrap()[0].swap(1, 2);
        boundary_failed(check_boundary(&surface, &nodes, &flipped));
        let mut doubled = mesh.clone();
        doubled.boundary.get_mut("brep:1").unwrap().push([0, 1, 3]);
        boundary_failed(check_boundary(&surface, &nodes, &doubled));
    }

    fn pt(x: f64, y: f64, z: f64) -> rumi_core::units::Point3 {
        rumi_core::units::Point3 {
            x: rumi_core::Length::new(x),
            y: rumi_core::Length::new(y),
            z: rumi_core::Length::new(z),
        }
    }

    /// A 10 mm box, one tag per side, each side two triangles wound outward: A B C D the top (z = 10), A' B' C' D' the
    /// bottom, nodes 0 to 7.
    fn a_box() -> SurfaceMesh {
        let nodes = vec![
            pt(0., 0., 10.),
            pt(10., 0., 10.),
            pt(10., 10., 10.),
            pt(0., 10., 10.),
            pt(0., 0., 0.),
            pt(10., 0., 0.),
            pt(10., 10., 0.),
            pt(0., 10., 0.),
        ];
        let boundary = BTreeMap::from([
            ("top".to_string(), vec![[0, 1, 2], [0, 2, 3]]),
            ("front".to_string(), vec![[4, 5, 1], [4, 1, 0]]),
            ("bottom".to_string(), vec![[4, 6, 5], [4, 7, 6]]),
            ("left".to_string(), vec![[4, 0, 3], [4, 3, 7]]),
            ("right".to_string(), vec![[5, 6, 2], [5, 2, 1]]),
            ("back".to_string(), vec![[2, 6, 7], [2, 7, 3]]),
        ]);
        let shells = vec![boundary.keys().cloned().collect()];
        SurfaceMesh {
            nodes,
            boundary,
            shells,
            genus: vec![0],
        }
    }

    /// The box with its top edge A B split at s (5, 0, 10), node 8, and the top and front rebuilt from their outlines
    /// as `recover` returns them when s is a node of its input: s has six triangles.
    fn the_box_rebuilt() -> (Vec<rumi_core::units::Point3>, VolumeMesh) {
        let s = a_box();
        let mut nodes = s.nodes.clone();
        nodes.push(pt(5., 0., 10.));
        let mut boundary = s.boundary.clone();
        boundary.insert("top".into(), vec![[0, 8, 3], [2, 3, 8], [8, 1, 2]]);
        boundary.insert("front".into(), vec![[4, 5, 8], [5, 1, 8], [8, 0, 4]]);
        let mesh = VolumeMesh {
            nodes: nodes.clone(),
            boundary,
            ..Default::default()
        };
        (nodes, mesh)
    }

    /// Given a box whose top edge was split at a reported point and whose top and front `recover` rebuilt from their
    /// outlines (the point has six triangles, a diagonal moved); when the boundary is checked; then it passes.
    /// oracle: measurement the rebuilt top and front are recover's own on the box (the code-reviewer's probe, CR #3223
    /// decision 4); property spec E4-09 as amended there (a flat face is compared as a whole)
    #[test]
    fn a_rebuilt_flat_face_with_a_reported_point_passes() {
        let surface = a_box();
        let (nodes, mesh) = the_box_rebuilt();
        check_boundary(&surface, &nodes, &mesh).expect("the rebuilt box passes");
    }

    /// Given the rebuilt box; when its chain runs through a node that is not reported (a surface node in no triangle),
    /// when a triangle is wound the other way, or when a triangle is doubled; then each is `Failed` `boundary`.
    /// oracle: metamorphic each edit of the passing box breaks spec E4-09 as amended by CR #3223 decision 4 (only
    /// reported points join an outline; every inner edge twice, in opposite directions)
    #[test]
    fn an_unreported_chain_node_a_flipped_or_a_doubled_triangle_is_failed() {
        let (nodes, mesh) = the_box_rebuilt();
        let mut orphan = a_box();
        orphan.nodes.push(nodes[8]);
        boundary_failed(check_boundary(&orphan, &nodes, &mesh));
        let surface = a_box();
        let mut flipped = mesh.clone();
        flipped.boundary.get_mut("top").unwrap()[1].swap(1, 2);
        boundary_failed(check_boundary(&surface, &nodes, &flipped));
        let mut doubled = mesh.clone();
        doubled.boundary.get_mut("top").unwrap().push([8, 1, 2]);
        boundary_failed(check_boundary(&surface, &nodes, &doubled));
    }

    /// Given a flat dart (a quad with a reflex corner) made of its two inner triangles; when the volume's triangles
    /// are the quad's other diagonal, which runs outside the dart, so one triangle folds over (wound the other way in
    /// the plane, though every edge pairs up); then it is `Failed` `boundary`.
    /// oracle: property spec E4-09 as amended by CR #3223 decision 4 (each triangle wound as the face, by exact
    /// orientation in its plane); closed-form the fold: (A, C, D) has signed area -15 mm² in the plane
    #[test]
    fn a_folded_triangle_on_a_flat_face_is_failed() {
        let nodes = vec![
            pt(0., 0., 0.),
            pt(10., 5., 0.),
            pt(0., 10., 0.),
            pt(3., 5., 0.),
        ];
        let surface = SurfaceMesh {
            nodes: nodes.clone(),
            boundary: BTreeMap::from([("dart".to_string(), vec![[0, 1, 3], [1, 2, 3]])]),
            shells: vec![vec!["dart".into()]],
            genus: vec![0],
        };
        let mesh = |tris: Vec<[usize; 3]>| VolumeMesh {
            nodes: nodes.clone(),
            boundary: BTreeMap::from([("dart".to_string(), tris)]),
            ..Default::default()
        };
        check_boundary(&surface, &nodes, &mesh(vec![[1, 3, 0], [3, 1, 2]]))
            .expect("the same triangles pass");
        boundary_failed(check_boundary(
            &surface,
            &nodes,
            &mesh(vec![[0, 1, 2], [0, 2, 3]]),
        ));
    }

    /// Given a flat square face with a square hole (an annulus of eight triangles); when the volume's triangles also
    /// fill the hole; then it is `Failed` `boundary`.
    /// oracle: property spec E4-09 as amended by CR #3223 decision 4 (the outline is the face's loops, the hole's
    /// included)
    #[test]
    fn a_filled_hole_is_failed() {
        let nodes = vec![
            pt(0., 0., 0.),
            pt(10., 0., 0.),
            pt(10., 10., 0.),
            pt(0., 10., 0.),
            pt(3., 3., 0.),
            pt(7., 3., 0.),
            pt(7., 7., 0.),
            pt(3., 7., 0.),
        ];
        let ring = vec![
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        let surface = SurfaceMesh {
            nodes: nodes.clone(),
            boundary: BTreeMap::from([("ring".to_string(), ring.clone())]),
            shells: vec![vec!["ring".into()]],
            genus: vec![1],
        };
        let mut filled = ring.clone();
        filled.extend([[4, 5, 6], [4, 6, 7]]);
        let mesh = |tris: Vec<[usize; 3]>| VolumeMesh {
            nodes: nodes.clone(),
            boundary: BTreeMap::from([("ring".to_string(), tris)]),
            ..Default::default()
        };
        check_boundary(&surface, &nodes, &mesh(ring)).expect("the ring passes");
        boundary_failed(check_boundary(&surface, &nodes, &mesh(filled)));
    }

    /// Given a square pyramid whose base is one flat patch of two triangles and whose sides are a triangle each; when
    /// the base edge 0-1 is split at its midpoint and the new edge 0-5 split again (as `recover` splits, the halves
    /// of each triangle on the edge), or, with the side 0-1-4 under the base's tag, the side edge 1-4 split after 0-1;
    /// then the boundary passes: the base as a whole, each side by undoing its points, newest first, against the
    /// base's chain.
    /// oracle: property spec E4-09 as amended by CR #3223 decision 4 (a point between a flat patch and a triangle of
    /// its own); the splits written by hand
    #[test]
    fn a_split_of_a_split_between_a_flat_patch_and_a_triangle_passes() {
        let pyramid = SurfaceMesh {
            nodes: vec![
                pt(0., 0., 0.),
                pt(10., 0., 0.),
                pt(10., 10., 0.),
                pt(0., 10., 0.),
                pt(5., 5., 8.),
            ],
            boundary: BTreeMap::from([
                ("base".to_string(), vec![[0, 2, 1], [0, 3, 2]]),
                ("s0".to_string(), vec![[0, 1, 4]]),
                ("s1".to_string(), vec![[1, 2, 4]]),
                ("s2".to_string(), vec![[2, 3, 4]]),
                ("s3".to_string(), vec![[3, 0, 4]]),
            ]),
            shells: vec![vec![
                "base".into(),
                "s0".into(),
                "s1".into(),
                "s2".into(),
                "s3".into(),
            ]],
            genus: vec![0],
        };
        let (nodes, mesh) = split_of(pyramid.clone(), &[([0, 1], [5., 0., 0.])]);
        check_boundary(&pyramid, &nodes, &mesh).expect("one split passes");
        let (nodes, mesh) = split_of(
            pyramid.clone(),
            &[([0, 1], [5., 0., 0.]), ([0, 5], [2.5, 0., 0.])],
        );
        check_boundary(&pyramid, &nodes, &mesh).expect("a split of a split passes");
        // The side 0-1-4 under the base's tag, a patch of one triangle beside the flat one, and the side edge 1-4
        // split after 0-1: the side's triangle (5, 1, 6) has one surface node, 1, a corner of the flat patch.
        let mut one_tag = pyramid.clone();
        let side = one_tag.boundary.remove("s0").unwrap();
        one_tag.boundary.get_mut("base").unwrap().extend(side);
        one_tag.shells = vec![vec!["base".into(), "s1".into(), "s2".into(), "s3".into()]];
        let (nodes, mesh) = split_of(
            one_tag.clone(),
            &[([0, 1], [5., 0., 0.]), ([1, 4], [7.5, 2.5, 4.])],
        );
        check_boundary(&one_tag, &nodes, &mesh)
            .expect("a triangle on a flat patch's corner passes");
    }

    /// Five triangles of one tag from nist ctc_03 rc's brep:17 under CR #3332, at `recover`'s nodes bit for bit (#3336):
    /// a flat patch of two (0-2-6, 0-6-3, flat because E4-07 step 1 snapped 0, 2 and 3 onto one line) and three
    /// triangles of one, one of them (3-6-5) a few ulps off the patch's plane across their shared edge 3-6; the
    /// patch's outline edge 2-6 split at node 7 and the single triangle's edge 3-5 at node 8, as `recover` split them.
    fn ctc03_brep17() -> (SurfaceMesh, Vec<rumi_core::units::Point3>, VolumeMesh) {
        let at = |x: u64, y: u64, z: u64| [f64::from_bits(x), f64::from_bits(y), f64::from_bits(z)];
        let surface_nodes = [
            at(0xc0520382d82d825e, 0x407b0bcbd1244a61, 0x402083dc486ad2dc),
            at(0xc051cde38e38e311, 0x407b0bcbd1244a61, 0x402083dc486ad2dc),
            at(0xc0521e527d27d204, 0x407b0bcbd1244a61, 0x402083dc486ad2dc),
            at(0xc051e8b3333332b8, 0x407b0bcbd1244a61, 0x402083dc486ad2dc),
            at(0xc0522bba4fa4f9d6, 0x407b0c83cd21bac3, 0x401d96f517a1483a),
            at(0xc051c07bbbbbbb3e, 0x407b0c18c0040618, 0x401ecdba3ffcdbef),
            at(0xc051f61b05b05a8a, 0x407b0c18c0040618, 0x401ecdba3ffcdbce),
        ];
        let surface = SurfaceMesh {
            nodes: surface_nodes.iter().map(|&[x, y, z]| pt(x, y, z)).collect(),
            boundary: [(
                "f".to_string(),
                vec![[1, 3, 5], [0, 2, 6], [3, 6, 5], [0, 6, 3], [4, 6, 2]],
            )]
            .into_iter()
            .collect(),
            ..SurfaceMesh::default()
        };
        let (nodes, mesh) = split_of(
            surface.clone(),
            &[
                (
                    [2, 6],
                    at(0xc0520a41fdf9a032, 0x407b0bf23315690d, 0x401feb58a9fb4254),
                ),
                (
                    [3, 5],
                    at(0xc051d4a2b40500e4, 0x407b0bf23315690d, 0x401feb58a9fb4253),
                ),
            ],
        );
        (surface, nodes, mesh)
    }

    /// NIST ftc_08 ap242-e2's brep:148 under B1's chord (#3342), as recover and refine left it: the flat patch
    /// 0-1-3, 1-2-3 (one tag, exactly coplanar), the triangle T = 2-4-3 beside it on the edge 2-3, and T's neighbor
    /// 5-3-4 across 3-4, all of the tag `f`; recover split 2-3 at node 6 (ftc_08's 113107, 1.4e-14 mm off T's plane) and
    /// 3-4 at node 7 (113109, 5e-18 mm off), and refine swapped the quad 2-4-7-6 inside T to its other diagonal 2-7.
    /// Surface node ids 22778, 4802, 22779, 54261, 54319, 54061 in the dump, as recover's snap left them: 22779's x one
    /// ulp up onto the plane x = 155.8036 of the other two (E4-07 step 1), which makes 0-1-3, 1-2-3 one flat patch.
    fn ftc08_brep148() -> (SurfaceMesh, Vec<rumi_core::units::Point3>, VolumeMesh) {
        let at = |x: u64, y: u64, z: u64| [f64::from_bits(x), f64::from_bits(y), f64::from_bits(z)];
        let surface_nodes = [
            at(0x406379b71758e219, 0x40542a91228afda0, 0x401c72b020c49ba6),
            at(0x406379b71758e219, 0x40544eab367a0f84, 0x401c72b020c49ba6),
            at(0x406379b71758e219, 0x405472c54a692166, 0x401c72b020c49ba6),
            at(0x4063773472080973, 0x40543c9e2c828692, 0x401f323f5217edb6),
            at(0x4063773472080973, 0x405484d25460aa57, 0x401f323f5217edd9),
            at(0x40637283da89ad5c, 0x405460b840719873, 0x402085cf685bd52d),
        ];
        let surface = SurfaceMesh {
            nodes: surface_nodes.iter().map(|&[x, y, z]| pt(x, y, z)).collect(),
            boundary: [(
                "f".to_string(),
                vec![[0, 1, 3], [1, 2, 3], [2, 4, 3], [5, 3, 4]],
            )]
            .into_iter()
            .collect(),
            ..SurfaceMesh::default()
        };
        let (nodes, mut mesh) = split_of(
            surface.clone(),
            &[
                (
                    [2, 3],
                    at(0x40637875c4b075c6, 0x405457b1bb75d3fc, 0x401dd277b96e44ae),
                ),
                (
                    [3, 4],
                    at(0x4063773472080973, 0x40545f9639a8eda2, 0x401f323f5217edc7),
                ),
            ],
        );
        let tris = mesh.boundary.get_mut("f").expect("the tag f");
        for (old, new) in [([2, 4, 6], [2, 4, 7]), ([6, 4, 7], [7, 6, 2])] {
            let i = tris
                .iter()
                .position(|t| *t == old)
                .expect("recover's split of T");
            tris[i] = new;
        }
        (surface, nodes, mesh)
    }

    /// Given [`ftc08_brep148`]; when its boundary is checked; then it passes: the swapped triangle 7-6-2 has one surface
    /// node and no directed surface edge, but its edge 6 -> 2 runs along T's directed edge 3 -> 2 (6 split 2-3), so it
    /// is compared with T, not with the flat patch whose plane is nearer it in `f64`.
    /// oracle: property spec E4-09 (refine's wall swap within `MESH_ANGLE` of recover's split triangle is accepted, CR
    /// #3300); measurement ftc_08 ap242-e2's B1 surface dump, refused here after refine (#3342)
    #[test]
    fn a_swap_inside_a_split_triangle_beside_a_flat_patch_is_compared_with_that_triangle() {
        let (surface, nodes, mesh) = ftc08_brep148();
        check_boundary(&surface, &nodes, &mesh).expect("the swap inside T passes");
    }

    /// Given [`ftc08_brep148`] with the split point 6 moved ten times `PLANAR_SNAP` off its edge 2-3, across T's plane;
    /// when its boundary is checked; then it is `Failed` `boundary`: an edge runs along a surface edge only from a
    /// point on it, so the rule makes no point farther off its edge pass.
    /// oracle: property spec E4-09 as amended by CR #3249 (a reported point lies within `PLANAR_SNAP` of the edge it
    /// split)
    #[test]
    fn a_swap_inside_a_split_triangle_with_its_point_off_the_edge_is_failed() {
        let (surface, nodes, mut mesh) = ftc08_brep148();
        let off = 10.0 * rumi_core::tolerance::PLANAR_SNAP.length().value();
        mesh.nodes[6].x = rumi_core::Length::new(mesh.nodes[6].x.value() + off);
        let mut moved = nodes;
        moved[6] = mesh.nodes[6];
        boundary_failed(check_boundary(&surface, &moved, &mesh));
    }

    /// NIST ftc_08 ap242-e2's brep:17 under B1's chord (#3342, layer 3), as recover and refine left it: five triangles
    /// of one tag (surface node ids 253, 8144, 18500, 18493, 2758, 18557, 2759 in the dump), of which recover split
    /// the edges 0-1 at node 7, 0-3 at 8, 0-2 at 9 and 1-2 at 10 (ids 113097, 113100, 113101, 113106: each the exact
    /// midpoint), so the triangle 1-0-2 has all three edges split; refine then swapped two diagonals inside it, 7-0 to
    /// 8-9 and 7-2 to 9-10. The point 9 has six triangles, and two put-backs give its four.
    fn ftc08_brep17() -> (SurfaceMesh, Vec<rumi_core::units::Point3>, VolumeMesh) {
        let at = |x: u64, y: u64, z: u64| [f64::from_bits(x), f64::from_bits(y), f64::from_bits(z)];
        let surface_nodes = [
            at(0x40617b7ae147ae14, 0x40589b3333333333, 0x0000000000000000),
            at(0x40617b7ae147ae14, 0x40589b3333333333, 0x3ff451eb851eb850),
            at(0x40617dbcafc22ee7, 0x4058c4b3c2bf38de, 0x3fe9a7d5bd262240),
            at(0x40617c33f17a1edd, 0x4058839e3acc4ca8, 0x3fe4d7e0ba3f5410),
            at(0x40617de6639c83ec, 0x4058c627cab8187e, 0x0000000000000000),
            at(0x40617cb1ff347edd, 0x4058b9bca174f46f, 0x3ff3f1b1543027a8),
            at(0x40617de6639c83ec, 0x4058703e9bae4de7, 0x0000000000000000),
        ];
        let surface = SurfaceMesh {
            nodes: surface_nodes.iter().map(|&[x, y, z]| pt(x, y, z)).collect(),
            boundary: [(
                "f".to_string(),
                vec![[4, 2, 0], [1, 3, 0], [6, 0, 3], [1, 0, 2], [5, 1, 2]],
            )]
            .into_iter()
            .collect(),
            ..SurfaceMesh::default()
        };
        let (nodes, mut mesh) = split_of(
            surface.clone(),
            &[
                (
                    [0, 1],
                    at(0x40617b7ae147ae14, 0x40589b3333333333, 0x3fe451eb851eb850),
                ),
                (
                    [0, 3],
                    at(0x40617bd89aa6d585, 0x40588f41d0a5b8fa, 0x3fd51ca470e8513a),
                ),
                (
                    [0, 2],
                    at(0x40617c9bc884ee7e, 0x4058aff37af93608, 0x3fd9a7d5bd262240),
                ),
                (
                    [1, 2],
                    at(0x40617c9bc884ee7e, 0x4058aff37af93608, 0x3ff092eb31d8e4b8),
                ),
            ],
        );
        // Refine's triangles in the dump's order (the undo tries its put-backs in triangle order): recover's split
        // triangles with the two swaps made, 7-8-0 and 7-0-9 to 9-7-8 and 8-0-9, 7-9-2 and 10-7-2 to 10-7-9 and 9-2-10.
        let refined: Vec<[usize; 3]> = vec![
            [4, 9, 0],
            [4, 2, 9],
            [1, 3, 7],
            [7, 3, 8],
            [6, 0, 8],
            [6, 8, 3],
            [8, 0, 9],
            [9, 7, 8],
            [9, 2, 10],
            [1, 7, 10],
            [10, 7, 9],
            [5, 1, 10],
            [5, 10, 2],
        ];
        let rotated = |t: [usize; 3]| {
            let k = (0..3).min_by_key(|&k| t[k]).unwrap_or(0);
            [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]
        };
        let mut split: Vec<[usize; 3]> = mesh.boundary["f"].iter().map(|&t| rotated(t)).collect();
        for (old, new) in [
            ([7, 8, 0], [9, 7, 8]),
            ([7, 0, 9], [8, 0, 9]),
            ([7, 9, 2], [10, 7, 9]),
            ([10, 7, 2], [9, 2, 10]),
        ] {
            let k = split
                .iter()
                .position(|&t| t == rotated(old))
                .expect("recover's split triangle");
            split[k] = rotated(new);
        }
        let mut sorted: Vec<[usize; 3]> = refined.iter().map(|&t| rotated(t)).collect();
        sorted.sort_unstable();
        split.sort_unstable();
        assert_eq!(
            sorted, split,
            "the refined list is recover's split with the two swaps"
        );
        mesh.boundary.insert("f".to_string(), refined);
        (surface, nodes, mesh)
    }

    /// Given [`ftc08_brep17`]; when its boundary is checked; then it passes. Point 10 undoes first (newest first), its
    /// put-back leaving 9 six triangles. At 9 the first put-back in triangle order, 9-2 to 4-1, is within `MESH_ANGLE`
    /// and moves the count to five, but no second one then gives the four of a split; the undo backs it out and takes
    /// the pair that puts 7-0 and 7-2 back.
    /// oracle: property spec E4-09 as amended by CR #3300 (a wall swap at a reported point is put back within
    /// `MESH_ANGLE`, at most as many as the point's count is off); measurement ftc_08 ap242-e2's B1 surface dump, refused
    /// here (#3342)
    #[test]
    fn a_split_triangle_with_two_swaps_inside_is_undone_by_searching_its_put_backs() {
        let (surface, nodes, mesh) = ftc08_brep17();
        check_boundary(&surface, &nodes, &mesh)
            .expect("the two swaps inside the split triangle are put back");
    }

    /// Given [`ftc08_brep17`], whose point 9 takes more than one put-back; when its boundary is checked with fewer and fewer allowed at one point;
    /// then there is a number from which on it passes, and with one less it is `Failed` `boundary` with the setting, its value and what was
    /// not found.
    /// oracle: spec E8-01, `max_put_backs`: a point that needs more says so and names the setting and its value
    #[test]
    fn the_most_put_backs_end_the_search_at_a_point() {
        let (surface, nodes, mesh) = ftc08_brep17();
        let check = |most| check_boundary_within(&surface, &nodes, &mesh, &BTreeSet::new(), most);
        let enough = (1..=DEFAULT_PUT_BACKS)
            .find(|&most| check(most).is_ok())
            .expect("the default is enough");
        assert!(enough > 1, "the point takes more than one put-back");
        check(u32::MAX).expect("a higher limit changes nothing");
        for most in 1..enough {
            match check(most) {
                Err(Error::Failed {
                    what: "boundary",
                    detail,
                }) => {
                    let start = format!("max_put_backs, {most}: at the point (");
                    assert!(detail.starts_with(&start), "{detail}");
                    assert!(
                        detail.contains("no order of undoing the wall swaps"),
                        "{detail}"
                    );
                }
                other => panic!("{most}: {other:?}"),
            }
        }
    }

    /// Given a ring, and two bonded; when they are meshed with no step allowed in one of the two searches for the tet that holds a point, which
    /// no caller can ask for ([`Settings::check`]) but which stops the first search as one that goes in circles would be; then the mesh is `Failed`, and the text
    /// says so and has that search's setting and its value.
    /// oracle: spec E8-01, `max_find_steps_per_tet`, `max_place_steps_per_tet`: `invalid_mesh`, which says that it was going in circles and names the setting
    #[test]
    fn a_search_in_circles_names_its_own_setting() {
        let find = Settings {
            max_find_steps_per_tet: Some(0),
            ..Settings::default()
        };
        let place = Settings {
            max_place_steps_per_tet: Some(0),
            ..Settings::default()
        };
        for count in [1, 2] {
            let rings: Vec<Part> = (0..count)
                .map(|k| tube(&format!("ring{k}"), 4.0 * f64::from(k)))
                .collect();
            let solids: Vec<(&Brep, &str)> =
                rings.iter().map(|p| (&p.brep, p.name.as_str())).collect();
            for (settings, name) in [
                (find, "max_find_steps_per_tet, 0: "),
                (place, "max_place_steps_per_tet, 0: "),
            ] {
                let resolved = Resolved {
                    settings,
                    ..resolve_chords(&solids, Length::new(2.0), &Chords::default())
                        .expect("the chords")
                };
                let mut cap = Cap {
                    on: true,
                    used: false,
                };
                match mesh_resolved(&solids, Length::new(2.0), &resolved, &mut cap) {
                    Err(Error::Failed {
                        what: "mesh-tet",
                        detail,
                    }) => {
                        assert!(detail.starts_with(name), "{detail}");
                        assert!(detail.contains("going in circles"), "{detail}");
                    }
                    other => panic!("{name}: {:?}", other.map(|(m, _)| m.nodes.len())),
                }
            }
        }
    }

    /// Given the surface of `fixtures/repro/cooke4-0.01.txt`, whose split rounds 2 to 5 leave as many faces as round 1; when at most 4 or 5
    /// rounds in a row may not help; then 4 stops it, and the text has the setting, its value and what a larger one does, and 5 gives
    /// the mesh of none given.
    /// oracle: spec E8-01, `max_stalled_rounds`: `invalid_mesh`, naming the setting and its value
    #[test]
    fn rounds_that_do_not_help_name_their_setting() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/repro/cooke4-0.01.txt"
        );
        let mut surface = SurfaceMesh::default();
        for line in std::fs::read_to_string(path).expect("the fixture").lines() {
            let w: Vec<&str> = line.split(' ').collect();
            let number = |i: usize| w[i].parse::<usize>().expect("a number");
            let mm = |i: usize| f64::from_bits(u64::from_str_radix(w[i], 16).expect("hex"));
            match w[0] {
                "n" => surface.nodes.push(point_of([mm(1), mm(2), mm(3)])),
                "t" => (surface.boundary.entry(w[1].into()).or_default()).push([
                    number(2),
                    number(3),
                    number(4),
                ]),
                "s" => {
                    surface.genus.push(w[1].parse().expect("a genus"));
                    surface
                        .shells
                        .push(w[2..].iter().map(|t| (*t).to_string()).collect());
                }
                other => panic!("{other}"),
            }
        }
        // The solid only carries the limits: none of its faces has a tag of the surface.
        let other = tube("other", 0.0);
        let made = |max_stalled_rounds| {
            let settings = Settings {
                max_stalled_rounds,
                ..Settings::default()
            };
            let chord = sized_chord(Length::new(1.0));
            let truth =
                Truth::new(&other.brep, 0, chord, &BTreeMap::new()).searching(settings.searches());
            split_to_recover(
                &mut surface.clone(),
                &BTreeSet::new(),
                Length::new(1e3),
                Some(&truth),
            )
            .map(|(recovered, ..)| recovered.mesh)
        };
        let Err(Error::Failed {
            what: "mesh-tet",
            detail,
        }) = made(Some(4))
        else {
            panic!("4 rounds are too few");
        };
        assert_eq!(
            detail,
            "max_stalled_rounds, 4: 1 interior faces are not locally Delaunay after 5 subsegment-split rounds, and 4 in a row did not \
             lower the number. A larger max_stalled_rounds tries longer, and another size_mm may avoid it"
        );
        let none = made(None).expect("recovers");
        assert_eq!(made(Some(5)).expect("recovers"), none);
    }

    /// Given a plate whose thin walls get finer elements; when one of the three searches is stopped at its limit; then the plate is made
    /// once more without them.
    /// oracle: spec E8-01: a mesh with a thin wall that one of these three stops is first made again as under `max_nodes`; fixture
    /// `thin/thin_plate.step`
    #[test]
    fn a_search_stopped_under_the_thin_wall_cap_is_tried_without_it() {
        let plate = model_of(&thin_fixture("thin_plate.step"));
        let solids = named_solids(&plate);
        let resolved = Resolved {
            settings: Settings {
                max_find_steps_per_tet: Some(0),
                ..Settings::default()
            },
            ..resolve_chords(&solids, Length::new(30.0), &Chords::default()).expect("the chords")
        };
        let runs = std::cell::Cell::new(0);
        let failed = or_without_cap(|cap| {
            runs.set(runs.get() + 1);
            mesh_resolved(&solids, Length::new(30.0), &resolved, cap)
        });
        let detail = failed.map(|_| ()).expect_err("stopped").to_string();
        assert!(detail.contains("max_find_steps_per_tet, 0: "), "{detail}");
        assert_eq!(runs.get(), 2);
    }

    /// Given [`ftc08_brep17`] with the split point 9 moved ten times `PLANAR_SNAP` off its edge 0-2; when its boundary
    /// is checked; then it is `Failed` `boundary`: the search over put-backs ends only in a split the undo accepts, so
    /// no point farther off its edge passes.
    /// oracle: property spec E4-09 as amended by CR #3249 (a point of four triangles lies within `PLANAR_SNAP` of the
    /// edge it split)
    #[test]
    fn a_split_triangle_with_two_swaps_and_its_point_off_the_edge_is_failed() {
        let (surface, nodes, mut mesh) = ftc08_brep17();
        let off = 10.0 * rumi_core::tolerance::PLANAR_SNAP.length().value();
        mesh.nodes[9].x = rumi_core::Length::new(mesh.nodes[9].x.value() + off);
        let mut moved = nodes;
        moved[9] = mesh.nodes[9];
        boundary_failed(check_boundary(&surface, &moved, &mesh));
    }

    /// Given [`ctc03_brep17`]; when its boundary is checked; then it passes: the half 3-6-8 is on both patches' nodes and
    /// nearer the flat patch's plane in `f64`, but its directed edge 3-6 is the single triangle's, so it is compared
    /// with that one.
    /// oracle: property spec E4-09 (the boundary check accepts `recover`'s splits on a flat patch's outline and of a
    /// triangle beside it); measurement ctc_03 rc's dumped surface under CR #3332, refused at this patch (#3336)
    #[test]
    fn a_split_beside_a_flat_patch_is_compared_with_the_triangle_whose_edge_it_holds() {
        let (surface, nodes, mesh) = ctc03_brep17();
        check_boundary(&surface, &nodes, &mesh).expect("the split beside the flat patch passes");
    }

    /// Given [`ctc03_brep17`] with the single triangle's split point 8 moved ten times `PLANAR_SNAP` off its edge 3-5;
    /// when its boundary is checked; then it is `Failed` `boundary`: choosing the patch by the directed edge makes no
    /// point farther off its edge pass.
    /// oracle: property spec E4-09 as amended by CR #3249 (a point the undo merges back lies within `PLANAR_SNAP` of
    /// the edge it split)
    #[test]
    fn a_split_point_off_its_edge_beside_a_flat_patch_is_failed() {
        let (surface, nodes, mut mesh) = ctc03_brep17();
        let off = 10.0 * rumi_core::tolerance::PLANAR_SNAP.length().value();
        mesh.nodes[8].y = rumi_core::Length::new(mesh.nodes[8].y.value() + off);
        let mut moved = nodes;
        moved[8] = mesh.nodes[8];
        // The undo's refusal, not the flat patch's "do not tile": the triangle went to its own patch and was refused there.
        match check_boundary(&surface, &moved, &mesh) {
            Err(Error::Failed {
                what: "boundary",
                detail,
            }) => assert_eq!(
                detail,
                "the volume mesh's boundary triangles are not the surface mesh's split at recover's points"
            ),
            other => panic!("expected the undo's boundary refusal, got {other:?}"),
        }
    }

    /// The box turned 0.3 rad about z and moved off the origin, so no side is axis-aligned.
    fn rotated_box(theta: f64) -> SurfaceMesh {
        let mut b = a_box();
        let (s, c) = theta.sin_cos();
        for q in &mut b.nodes {
            let (x, y) = (q.x.value(), q.y.value());
            *q = pt(c * x - s * y + 3.1, s * x + c * y + 1.7, q.z.value());
        }
        b
    }

    /// Given the box turned so no side is axis-aligned; when its front's bottom edge 4-5 is split at its rounded
    /// midpoint, then the front's diagonal 4-1 (as `recover_split`'s second round can: the first point, rounded off the
    /// front's plane, splits the front into patches there), by hand or by `recover` on the twice-split surface; then
    /// the boundary passes: the diagonal's point is inside the original flat patch.
    /// oracle: property spec E4-09 as amended by CR #3223 decision 5 (reported points on a flat patch's outline or
    /// inside it); measurement recover's own boundary on the twice-split surface (code-review round 2 on #3224)
    #[test]
    fn a_reported_point_inside_a_tilted_flat_patch_passes() {
        let b = rotated_box(0.3);
        let mid = |i: usize, j: usize| {
            let (p, q) = (b.nodes[i], b.nodes[j]);
            [
                (p.x.value() + q.x.value()) / 2.0,
                (p.y.value() + q.y.value()) / 2.0,
                (p.z.value() + q.z.value()) / 2.0,
            ]
        };
        let (nodes, mesh) = split_of(b.clone(), &[([4, 5], mid(4, 5)), ([4, 1], mid(4, 1))]);
        check_boundary(&b, &nodes, &mesh).expect("the split by hand passes");
        let split = SurfaceMesh {
            nodes: nodes.clone(),
            boundary: mesh.boundary.clone(),
            shells: b.shells.clone(),
            genus: b.genus.clone(),
        };
        let r = recover(&split, &[]).expect("recovers");
        check_boundary(&b, &r.mesh.nodes, &r.mesh).expect("recover's boundary passes");
    }

    /// Given the box with a node at the middle of its front that is a surface node of no triangle; when the front's
    /// diagonal 4-1 is split at that node; then it is `Failed` `boundary`: only a reported point may be inside a patch.
    /// oracle: property spec E4-09 as amended by CR #3223 decisions 4 and 5 (a flat patch's nodes and reported points
    /// only)
    #[test]
    fn an_unreported_node_inside_a_flat_patch_is_failed() {
        let mut surface = a_box();
        surface.nodes.push(pt(5., 0., 5.));
        let (nodes, mesh) = split_of(a_box(), &[([4, 1], [5., 0., 5.])]);
        boundary_failed(check_boundary(&surface, &nodes, &mesh));
    }

    /// Given the box with a reported point at the middle of its top, the top a fan of four triangles around it (a
    /// point inside the flat patch); when the point is also on the front's outline, or also the middle of a fan in the
    /// bottom; then each is `Failed` `boundary`: a point inside one patch belongs to that patch alone.
    /// oracle: property spec E4-09 as amended by CR #3223 decision 5 (a reported point inside a flat patch is that
    /// patch's); metamorphic the passing fan with the point used again (code-review round 3 on #3224)
    #[test]
    fn a_point_inside_a_patch_used_elsewhere_is_failed() {
        let surface = a_box();
        let mut nodes = surface.nodes.clone();
        nodes.push(pt(5., 5., 10.));
        let mut fan = surface.boundary.clone();
        fan.insert(
            "top".into(),
            vec![[0, 1, 8], [1, 2, 8], [2, 3, 8], [3, 0, 8]],
        );
        let mesh = |boundary: BTreeMap<String, Vec<[usize; 3]>>| VolumeMesh {
            nodes: nodes.clone(),
            boundary,
            ..Default::default()
        };
        check_boundary(&surface, &nodes, &mesh(fan.clone())).expect("the fan alone passes");
        let mut front = fan.clone();
        front.insert("front".into(), vec![[4, 5, 1], [4, 1, 8], [4, 8, 0]]);
        boundary_failed(check_boundary(&surface, &nodes, &mesh(front)));
        let mut bottom = fan.clone();
        bottom.insert(
            "bottom".into(),
            vec![[4, 8, 5], [5, 8, 6], [6, 8, 7], [7, 8, 4]],
        );
        boundary_failed(check_boundary(&surface, &nodes, &mesh(bottom)));
    }

    /// Given one face with a flat patch of two triangles and beside it two triangles that are each a patch of their own, whose quad has
    /// three of its corners on the flat patch; when the quad carries its other diagonal, so that one of its triangles has all its nodes on the
    /// flat patch and lies outside it; then the boundary passes. With that triangle twice, or without the other half, it is `Failed`.
    /// oracle: property spec E4-09 (a quad within `FEATURE_ANGLE` may carry its other diagonal, and a flat patch is tiled by its own
    /// triangles); fixture the six points of #3463
    #[test]
    fn a_swapped_quad_with_three_corners_on_a_flat_patch_passes() {
        let nodes = vec![
            pt(0., 0., 0.),
            pt(1., 0., 0.),
            pt(0., 1., 0.),
            pt(-1., -1., 0.),
            pt(1., 1., 0.01),
        ];
        let flat = [[2, 3, 0], [0, 3, 1]];
        let face = |quad: &[[usize; 3]]| {
            let all: Vec<[usize; 3]> = flat.iter().chain(quad).copied().collect();
            BTreeMap::from([("face".to_string(), all)])
        };
        let surface = SurfaceMesh {
            nodes: nodes.clone(),
            boundary: face(&[[0, 1, 4], [0, 4, 2]]),
            ..Default::default()
        };
        let check = |quad: &[[usize; 3]]| {
            let mesh = VolumeMesh {
                nodes: nodes.clone(),
                boundary: face(quad),
                ..Default::default()
            };
            check_boundary(&surface, &nodes, &mesh)
        };
        check(&[[0, 1, 4], [0, 4, 2]]).expect("the surface's own triangles pass");
        check(&[[0, 1, 2], [1, 4, 2]]).expect("the swapped quad passes");
        boundary_failed(check(&[[0, 1, 2], [0, 1, 2], [1, 4, 2]]));
        boundary_failed(check(&[[0, 1, 2]]));
        boundary_failed(check(&[[0, 1, 2], [0, 4, 2]]));

        // The same quad with a reported point on its diagonal, whose four triangles then swap the half diagonal beside the patch.
        let mut with_point = nodes.clone();
        with_point.push(pt(0.5, 0.5, 0.005));
        let split = |quad: &[[usize; 3]]| {
            let mesh = VolumeMesh {
                nodes: with_point.clone(),
                boundary: face(quad),
                ..Default::default()
            };
            check_boundary(&surface, &with_point, &mesh)
        };
        let far = [[1, 4, 5], [4, 2, 5]];
        split(&[far[0], far[1], [0, 1, 5], [2, 0, 5]]).expect("the split quad passes");
        split(&[far[0], far[1], [0, 1, 2], [1, 5, 2]]).expect("the swap beside the patch passes");
        boundary_failed(split(&[far[0], far[1], [0, 1, 2]]));
        boundary_failed(split(&[far[0], far[1], [0, 1, 2], [0, 1, 2], [1, 5, 2]]));
    }

    /// Given one face with two flat patches in the same plane, 10 mm apart, and one triangle of one of them split at the middle of its three
    /// edges, so that the triangle in the middle has reported points only; then the boundary passes, whichever patch it is and also when
    /// both are split. Without the middle triangle, with it twice, or with it on the other patch, it is `Failed`.
    /// oracle: property spec E4-09 (a flat patch is tiled by its own triangles, which hold only the patch's nodes and reported points);
    /// measurement nist ftc_07 ap242-e2's brep:203, refused here at such a triangle (#3463)
    #[test]
    fn a_triangle_of_reported_points_only_is_compared_with_the_patch_it_lies_on() {
        let square = |x: f64| {
            [
                pt(x, 0., 0.),
                pt(x + 1., 0., 0.),
                pt(x + 1., 1., 0.),
                pt(x, 1., 0.),
            ]
        };
        // The middles of the edges 0-1, 1-2 and 2-0 of a square's first triangle.
        let middles = |x: f64| {
            [
                pt(x + 0.5, 0., 0.),
                pt(x + 1., 0.5, 0.),
                pt(x + 0.5, 0.5, 0.),
            ]
        };
        let corners: Vec<_> = square(0.).into_iter().chain(square(10.)).collect();
        let nodes: Vec<_> = (corners.iter().copied())
            .chain(middles(0.))
            .chain(middles(10.))
            .collect();
        let face = |ts: Vec<[usize; 3]>| BTreeMap::from([("face".to_string(), ts)]);
        // The square whose first corner is node `c`, whole, or split at the points from `m`.
        let whole = |c: usize| vec![[c, c + 1, c + 2], [c, c + 2, c + 3]];
        let around = |c: usize, m: usize| {
            vec![
                [c, m, m + 2],
                [m, c + 1, m + 1],
                [m + 1, c + 2, m + 2],
                [c, m + 2, c + 3],
                [m + 2, c + 2, c + 3],
            ]
        };
        let middle = |m: usize| vec![[m, m + 1, m + 2]];
        let surface = SurfaceMesh {
            nodes: corners.clone(),
            boundary: face([whole(0), whole(4)].concat()),
            ..Default::default()
        };
        let check = |parts: &[Vec<[usize; 3]>]| {
            let mesh = VolumeMesh {
                nodes: nodes.clone(),
                boundary: face(parts.concat()),
                ..Default::default()
            };
            check_boundary(&surface, &nodes, &mesh)
        };
        check(&[whole(0), whole(4)]).expect("the surface's own triangles pass");
        check(&[around(0, 8), middle(8), whole(4)]).expect("the first patch split passes");
        check(&[whole(0), around(4, 11), middle(11)]).expect("the second patch split passes");
        check(&[around(0, 8), middle(8), around(4, 11), middle(11)]).expect("both split pass");
        boundary_failed(check(&[whole(0), around(4, 11)]));
        boundary_failed(check(&[whole(0), around(4, 11), middle(11), middle(11)]));
        boundary_failed(check(&[whole(0), middle(8), around(4, 11)]));
    }

    /// Given the box with its top a fan of four triangles around a reported point; when the point is 3 mm above the
    /// top's plane (a tent) or 6 mm below it (a dent); then each is `Failed` `boundary`, and the point on the plane
    /// passes, as does a point half of `PLANAR_SNAP` off it; twice `PLANAR_SNAP` off is `Failed` `boundary`.
    /// oracle: property spec E4-09 as amended by CR #3249 (a reported point inside a flat patch within `PLANAR_SNAP` of
    /// its plane); the tent and dent of code-review round 3 on #3224
    #[test]
    fn a_tent_or_a_dent_inside_a_flat_patch_is_failed() {
        let surface = a_box();
        let fan = |z: f64| {
            let mut nodes = surface.nodes.clone();
            nodes.push(pt(5., 5., z));
            let mut boundary = surface.boundary.clone();
            boundary.insert(
                "top".into(),
                vec![[0, 1, 8], [1, 2, 8], [2, 3, 8], [3, 0, 8]],
            );
            let mesh = VolumeMesh {
                nodes: nodes.clone(),
                boundary,
                ..Default::default()
            };
            check_boundary(&surface, &nodes, &mesh)
        };
        let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
        fan(10.).expect("the point on the plane passes");
        fan(10. + snap / 2.).expect("half the tolerance above passes");
        fan(10. - snap / 2.).expect("half the tolerance below passes");
        boundary_failed(fan(10. + 2. * snap));
        boundary_failed(fan(10. - 2. * snap));
        boundary_failed(fan(13.));
        boundary_failed(fan(4.));
    }

    /// A saddle patch z = h x y over the unit square, two triangles of `brep:0` on diagonal 0-3, and one triangle of
    /// `brep:1` on its edge 0-1, wound outward (+z), with `recover`'s point 5 at the middle of edge 0-1.
    fn saddle(h: f64) -> SurfaceMesh {
        SurfaceMesh {
            nodes: vec![
                pt(0., 0., 0.),
                pt(0., 1., 0.),
                pt(1., 0., 0.),
                pt(1., 1., h),
                pt(-1., 0.5, 0.),
            ],
            boundary: BTreeMap::from([
                ("brep:0".to_string(), vec![[0, 2, 3], [0, 3, 1]]),
                ("brep:1".to_string(), vec![[0, 1, 4]]),
            ]),
            shells: vec![vec!["brep:0".into(), "brep:1".into()]],
            genus: vec![0],
        }
    }

    /// The saddle split at reported point 5 (`at`), then the restoring step's wall swap at it: `brep:0`'s quad 5, 0, 2, 3
    /// carries diagonal 5-2 instead of 0-3, so point 5 has five triangles.
    fn saddle_swapped(h: f64, at: [f64; 3]) -> (Vec<rumi_core::units::Point3>, VolumeMesh) {
        let (nodes, mut mesh) = split_of(saddle(h), &[([0, 1], at)]);
        let t = mesh.boundary.get_mut("brep:0").unwrap();
        assert!(t.contains(&[0, 3, 5]) && t.contains(&[0, 2, 3]), "{t:?}");
        t.retain(|x| *x != [0, 3, 5] && *x != [0, 2, 3]);
        t.extend([[5, 0, 2], [5, 2, 3]]);
        (nodes, mesh)
    }

    /// Given a curved patch split at a reported point, whose quad at that point then carries its other diagonal (an
    /// E4-08 wall swap of two single-triangle patches of one tag, their normals 0.28 rad apart); when the boundary is
    /// checked; then it passes.
    /// oracle: property spec E4-09 as amended by CR #3300 (a quad of two triangles of one tag may carry its other diagonal
    /// where it holds a reported point, when the two triangles it gives back are within `MESH_ANGLE`; E4-08 step 1's
    /// wall swap); the swap written by hand, the angle closed-form: cos = 1 / (1 + h^2)
    #[test]
    fn a_wall_swap_at_a_reported_point_passes() {
        let (nodes, mesh) = saddle_swapped(0.2, [0., 0.5, 0.]);
        check_boundary(&saddle(0.2), &nodes, &mesh)
            .expect("a swap within MESH_ANGLE at the point passes");
        let (nodes, mesh) = split_of(saddle(0.2), &[([0, 1], [0., 0.5, 0.])]);
        check_boundary(&saddle(0.2), &nodes, &mesh).expect("the split alone passes");
    }

    /// Given the saddle with `brep:1` a flat patch of two triangles (z = 0), split at reported point 6 on edge 0-1,
    /// which is on the patch's outline, and `brep:0`'s quad 6, 0, 2, 3 then on diagonal 6-2; when the boundary is
    /// checked; then it passes (the point has three triangles outside the patch, and a split leaves two).
    /// oracle: property spec E4-09 as amended by CR #3300 (two triangles on a flat patch's chain); the swap written by
    /// hand
    #[test]
    fn a_wall_swap_at_a_point_on_a_flat_patch_outline_passes() {
        let mut s = saddle(0.2);
        s.nodes.push(pt(-1., -0.5, 0.));
        s.boundary.get_mut("brep:1").unwrap().push([0, 4, 5]);
        let (nodes, mut mesh) = split_of(s.clone(), &[([0, 1], [0., 0.5, 0.])]);
        check_boundary(&s, &nodes, &mesh).expect("the split alone passes");
        let t = mesh.boundary.get_mut("brep:0").unwrap();
        assert!(t.contains(&[0, 3, 6]) && t.contains(&[0, 2, 3]), "{t:?}");
        t.retain(|x| *x != [0, 3, 6] && *x != [0, 2, 3]);
        t.extend([[6, 0, 2], [6, 2, 3]]);
        check_boundary(&s, &nodes, &mesh).expect("the swap at the chain point passes");
    }

    /// Given the saddle with node 3 moved to (2, 2, 0.45), so that its quad 0, 2, 3, 1 is bent 0.3117 rad, past
    /// `MESH_ANGLE` (E4-08 may not swap it), split at reported point 5 on edge 0-1 and then on diagonal 5-2 as
    /// `saddle_swapped`; when the boundary is checked; then it is `Failed` `boundary`, though putting back the quad
    /// 5, 2, 3, 1 instead gives two triangles 0.2090 rad apart and leaves the surface up to a swapped quad.
    /// oracle: property spec E4-09 as amended by CR #3300 (a put-back's triangles are the surface's, or half of a quad E4-08 may swap); the
    /// case found by PR #3301's review round 1
    #[test]
    fn a_bent_wall_swap_hidden_by_another_put_back_is_failed() {
        let mut s = saddle(0.2);
        s.nodes[3] = pt(2., 2., 0.45);
        let (nodes, mut mesh) = split_of(s.clone(), &[([0, 1], [0., 0.5, 0.])]);
        check_boundary(&s, &nodes, &mesh).expect("the split alone passes");
        let t = mesh.boundary.get_mut("brep:0").unwrap();
        assert!(t.contains(&[0, 3, 5]) && t.contains(&[0, 2, 3]), "{t:?}");
        t.retain(|x| *x != [0, 3, 5] && *x != [0, 2, 3]);
        t.extend([[5, 0, 2], [5, 2, 3]]);
        boundary_failed(check_boundary(&s, &nodes, &mesh));
    }

    /// Given the saddle split at reported point 5 at the middle of its diagonal 0-3, then a swap that removes the
    /// diagonal 5-0 (three triangles at 5: (5, 1, 2) and (1, 0, 2) for (0, 2, 5) and (0, 5, 1)); when the boundary is
    /// checked; then it passes at h = 0.2 (the given-back pair 0.2783 rad apart) and is `Failed` `boundary` at h = 0.23
    /// (0.3183 rad).
    /// oracle: property spec E4-09 as amended by CR #3300 (the count one step toward four, within `MESH_ANGLE`); the
    /// case of PR #3301's review round 1
    #[test]
    fn a_wall_swap_that_removed_a_diagonal_through_the_point_passes_within_mesh_angle() {
        for (h, pass) in [(0.2, true), (0.23, false)] {
            let s = saddle(h);
            let (nodes, mut mesh) = split_of(s.clone(), &[([0, 3], [0.5, 0.5, h / 2.])]);
            check_boundary(&s, &nodes, &mesh).expect("the split alone passes");
            let t = mesh.boundary.get_mut("brep:0").unwrap();
            let before = t.len();
            t.retain(|x| canonical(*x) != [0, 2, 5] && canonical(*x) != [0, 5, 1]);
            assert_eq!(t.len(), before - 2, "{t:?}");
            t.extend([[5, 1, 2], [1, 0, 2]]);
            let r = check_boundary(&s, &nodes, &mesh);
            if pass {
                r.expect("within MESH_ANGLE");
            } else {
                boundary_failed(r);
            }
        }
    }

    /// Given a quad 0, 2, 3, 1 of the saddle's tag on its other diagonal 2-1, split at reported point 5 at that
    /// diagonal's middle, then a swap at 5 that removes its diagonal 5-2 (quad 0, 2, 3, 5 on 0-3); when the boundary
    /// is checked; then it passes on the saddle at h = 0.2 (the put-back leaves the surface's quad on diagonal 2-1, its
    /// two surface triangles 0.2783 rad apart, a swap E4-08 may make), and is `Failed` `boundary` with node 3 at
    /// (1.5, 2, 0) and node 1 at (0, 1, 0.2): the put-back's own pair is 0.2229 rad apart, but the surface quad it
    /// leaves on its other diagonal is 0.3218 rad, which E4-08 may not swap.
    /// oracle: property spec E4-09 as amended by CR #3300 (a put-back's triangles are the surface's, or half of a quad
    /// E4-08 may swap); the shape of nist ftc_09's point 15306 at the committed tier's size (0.0275 rad there); the
    /// angles by hand from the normals
    #[test]
    fn a_put_back_next_to_a_swapped_surface_quad_passes_only_within_mesh_angle() {
        let bent = |mut s: SurfaceMesh| {
            s.nodes[3] = pt(1.5, 2., 0.);
            s.nodes[1] = pt(0., 1., 0.2);
            s
        };
        for (s, pass) in [(saddle(0.2), true), (bent(saddle(0.2)), false)] {
            let mut swapped = s.clone();
            *swapped.boundary.get_mut("brep:0").unwrap() = vec![[0, 2, 1], [2, 3, 1]];
            let mid = |a: usize, b: usize, i: usize| {
                let c = |v: usize| {
                    [
                        s.nodes[v].x.value(),
                        s.nodes[v].y.value(),
                        s.nodes[v].z.value(),
                    ][i]
                };
                (c(a) + c(b)) / 2.
            };
            let at = [mid(2, 1, 0), mid(2, 1, 1), mid(2, 1, 2)];
            let (nodes, mut mesh) = split_of(swapped, &[([2, 1], at)]);
            let t = mesh.boundary.get_mut("brep:0").unwrap();
            let before = t.len();
            t.retain(|x| canonical(*x) != [0, 2, 5] && canonical(*x) != [2, 3, 5]);
            assert_eq!(t.len(), before - 2, "{t:?}");
            t.extend([[0, 2, 3], [0, 3, 5]]);
            let r = check_boundary(&s, &nodes, &mesh);
            if pass {
                r.expect("a swap E4-08 may make");
            } else {
                boundary_failed(r);
            }
        }
    }

    /// Given the saddle at h = 3 split at reported point 5 on edge 0-1, then two swaps at 5: quad 5, 0, 2, 3 onto
    /// diagonal 5-2 and quad 5, 2, 3, 1 onto diagonal 2-1, so that undoing the point leaves the surface's quad 0, 2, 3,
    /// 1 on its other diagonal 2-1, its two surface triangles 1.4706 rad apart; when the boundary is checked; then it is
    /// `Failed` `boundary` (#3324).
    /// oracle: property spec E4-09 as amended by CR #3324 (a quad may carry its other diagonal only when its two
    /// surface triangles are within `MESH_ANGLE`); closed-form the angle: cos = 1 / (1 + h^2) = 0.1, 1.4706 rad at h = 3
    #[test]
    fn a_quad_folded_past_mesh_angle_at_a_reported_point_is_refused() {
        let (nodes, mut mesh) = saddle_swapped(3.0, [0., 0.5, 0.]);
        let t = mesh.boundary.get_mut("brep:0").unwrap();
        assert!(t.contains(&[5, 2, 3]) && t.contains(&[5, 3, 1]), "{t:?}");
        t.retain(|x| *x != [5, 2, 3] && *x != [5, 3, 1]);
        t.extend([[5, 2, 1], [2, 3, 1]]);
        boundary_failed(check_boundary(&saddle(3.0), &nodes, &mesh));
    }

    /// Given the saddle's quad 0, 2, 3, 1 on its own diagonal, on its other diagonal at h = 0.2 and at h = 3, and on its
    /// other diagonal with a third, unswapped triangle beside it; when `swapped_quads_within_mesh_angle` reads them;
    /// then only the swap at h = 3 is out (#3324).
    /// oracle: closed-form the angles: cos = 1 / (1 + h^2), 0.2783 rad at h = 0.2 and 1.4706 rad at h = 3, against
    /// `MESH_ANGLE`'s 0.3 rad
    #[test]
    fn a_swapped_quad_is_within_mesh_angle_by_its_surface_triangles() {
        let want = [[0, 2, 3], [0, 3, 1]];
        let swapped = [[0, 2, 1], [2, 3, 1]];
        for (h, within) in [(0.2, true), (3.0, false)] {
            let nodes = saddle(h).nodes;
            assert!(
                swapped_quads_within_mesh_angle(&nodes, &want, &want),
                "unswapped at h = {h}"
            );
            assert_eq!(
                swapped_quads_within_mesh_angle(&nodes, &want, &swapped),
                within,
                "h = {h}"
            );
            let mut want3 = want.to_vec();
            want3.push([0, 1, 4]);
            let mut got3 = swapped.to_vec();
            got3.push([0, 1, 4]);
            assert_eq!(
                swapped_quads_within_mesh_angle(&nodes, &want3, &got3),
                within,
                "with a third, h = {h}"
            );
        }
    }

    /// Given two quads that share an edge, 0, 1, 2, 3 flat in z = 0 and 3, 2, 4, 5 beyond its side 2-3, both left on
    /// their other diagonals; when `swapped_quads_within_mesh_angle` reads them; then with the second quad flat in the
    /// plane z = 3 (y - 1), 1.2490 rad from the first, they pass (that bent pair, 0, 2, 3 against 3, 2, 4, shares an
    /// edge but is not a swapped pair), and with node 5 lowered to z = 0, which folds the second quad 1.4706 rad on its
    /// own diagonal, they do not (#3324).
    /// oracle: closed-form the normals: the first quad's (0, 0, 1); the second's (0, -3, 1) flat, and (0, -3, 1) against
    /// (-3, 0, 1) folded, cos = 1 / 10; the angles against `MESH_ANGLE`'s 0.3 rad
    #[test]
    fn a_swapped_quad_is_judged_by_its_own_pair_not_by_a_lost_neighbour() {
        let want = [[0, 1, 2], [0, 2, 3], [3, 2, 4], [3, 4, 5]];
        let got = [[0, 1, 3], [1, 2, 3], [3, 2, 5], [2, 4, 5]];
        for (z5, within) in [(3.0, true), (0.0, false)] {
            let nodes = vec![
                pt(0., 0., 0.),
                pt(1., 0., 0.),
                pt(1., 1., 0.),
                pt(0., 1., 0.),
                pt(1., 2., 3.),
                pt(0., 2., z5),
            ];
            assert_eq!(
                swapped_quads_within_mesh_angle(&nodes, &want, &got),
                within,
                "node 5 at z = {z5}"
            );
        }
    }

    /// Given the saddle at h = 3 with no reported point, its quad 0, 2, 3, 1 given on its other diagonal 2-1 (the
    /// surface's two triangles 1.4706 rad apart), and at h = 0.2 the same (0.2783 rad); when the boundary is checked;
    /// then h = 3 is `Failed` `boundary` and h = 0.2 passes (#3324).
    /// oracle: property spec E4-09 as amended by CR #3324 (every swapped quad within `MESH_ANGLE`, whatever made it);
    /// closed-form the angles: cos = 1 / (1 + h^2)
    #[test]
    fn a_two_triangle_quad_folded_past_mesh_angle_is_refused() {
        for (h, pass) in [(3.0, false), (0.2, true)] {
            let (nodes, mut mesh) = split_of(saddle(h), &[]);
            *mesh.boundary.get_mut("brep:0").unwrap() = vec![[0, 2, 1], [2, 3, 1]];
            let r = check_boundary(&saddle(h), &nodes, &mesh);
            if pass {
                r.expect("a swap within MESH_ANGLE passes");
            } else {
                boundary_failed(r);
            }
        }
    }

    /// Given the swapped saddle; when the quad is bent past `MESH_ANGLE` (normals 0.32 rad apart), when the reported
    /// point is twice `PLANAR_SNAP` off its edge, or when the swap is across the two tags instead; then each is
    /// `Failed` `boundary`.
    /// oracle: metamorphic each edit breaks one of CR #3300's conditions (one tag, within `MESH_ANGLE`) or CR #3249's
    /// (`PLANAR_SNAP`); closed-form the angles: cos = 1 / (1 + h^2), 0.2783 rad at h = 0.20, 0.3183 rad at h = 0.23
    #[test]
    fn a_bent_an_off_or_a_cross_tag_swap_at_a_reported_point_is_failed() {
        let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
        let (nodes, mesh) = saddle_swapped(0.23, [0., 0.5, 0.]);
        boundary_failed(check_boundary(&saddle(0.23), &nodes, &mesh));
        let (nodes, mesh) = saddle_swapped(0.2, [2. * snap, 0.5, 0.]);
        boundary_failed(check_boundary(&saddle(0.2), &nodes, &mesh));
        // The quad 0, 3, 5, 4 across the split edge 0-5: `brep:0`'s (0, 3, 5) and `brep:1`'s (0, 5, 4) become
        // (3, 5, 4) and (3, 4, 0), one in each tag.
        let (nodes, mut mesh) = split_of(saddle(0.2), &[([0, 1], [0., 0.5, 0.])]);
        let b0 = mesh.boundary.get_mut("brep:0").unwrap();
        b0.retain(|x| *x != [0, 3, 5]);
        b0.push([3, 5, 4]);
        let b1 = mesh.boundary.get_mut("brep:1").unwrap();
        assert!(b1.contains(&[0, 5, 4]), "{b1:?}");
        b1.retain(|x| *x != [0, 5, 4]);
        b1.push([3, 4, 0]);
        boundary_failed(check_boundary(&saddle(0.2), &nodes, &mesh));
    }

    /// Given the box's top edge 0-1 (between the flat top and front) and the corner's edge 0-1 (between two triangles
    /// of their own) split at a reported point moved off the edge, in the top's plane or off both faces' planes; when
    /// it is half of `PLANAR_SNAP` off (on the corner, half of it along each of two axes, 0.71 of it), then it passes;
    /// when twice `PLANAR_SNAP` (on the corner 2.83 of it) or 0.5 mm off, then it is `Failed` `boundary`.
    /// oracle: property spec E4-09 as amended by CR #3249 (a reported point within `PLANAR_SNAP` of the edge it
    /// splits); closed-form the offsets
    #[test]
    fn a_point_off_its_edge_is_failed_past_the_tolerance() {
        let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
        let surface = a_box();
        let box_at = |at: [f64; 3]| {
            let (nodes, mesh) = split_of(a_box(), &[([0, 1], at)]);
            check_boundary(&surface, &nodes, &mesh)
        };
        box_at([5., snap / 2., 10.]).expect("half the tolerance in the top's plane passes");
        box_at([5., 0., 10. + snap / 2.]).expect("half the tolerance off the top passes");
        boundary_failed(box_at([5., 2. * snap, 10.]));
        boundary_failed(box_at([5., 0., 10. + 2. * snap]));
        boundary_failed(box_at([5., 0.5, 10.]));
        let corner_at = |at: [f64; 3]| {
            let (nodes, mesh) = split_corner(&[([0, 1], at)]);
            check_boundary(&corner(), &nodes, &mesh)
        };
        corner_at([0.5, snap / 2., snap / 2.])
            .expect("half the tolerance off the corner's edge passes");
        boundary_failed(corner_at([0.5, 2. * snap, 2. * snap]));
        boundary_failed(corner_at([0.5, 0.5, 0.]));
    }

    /// Given the box's top as a fan around a surface node 1e-6 mm off edge 0-1, so its first triangle (the patch's seed) is
    /// a sliver, and one other triangle split at a reported point inside it; when the point is half of `PLANAR_SNAP`
    /// off the plane, then it passes; when twice `PLANAR_SNAP` off, then it is `Failed` `boundary`: the bound does not
    /// move with the triangles' shape.
    /// oracle: property spec E4-09 as amended by CR #3249 (a point inside a flat patch within `PLANAR_SNAP` of its
    /// plane, decided by exact `orient3d`); closed-form the offsets
    #[test]
    fn a_sliver_in_a_flat_patch_does_not_move_the_bound() {
        let mut surface = a_box();
        surface.nodes.push(pt(5., 1e-6, 10.));
        surface.boundary.insert(
            "top".into(),
            vec![[0, 1, 8], [1, 2, 8], [2, 3, 8], [3, 0, 8]],
        );
        let split = |z: f64| {
            let mut nodes = surface.nodes.clone();
            nodes.push(pt(8.5, 4., z));
            let mut boundary = surface.boundary.clone();
            boundary.insert(
                "top".into(),
                vec![
                    [0, 1, 8],
                    [1, 2, 9],
                    [2, 8, 9],
                    [8, 1, 9],
                    [2, 3, 8],
                    [3, 0, 8],
                ],
            );
            let mesh = VolumeMesh {
                nodes: nodes.clone(),
                boundary,
                ..Default::default()
            };
            check_boundary(&surface, &nodes, &mesh)
        };
        let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
        split(10.).expect("the point on the plane passes");
        split(10. + snap / 2.).expect("half the tolerance above passes");
        split(10. - snap / 2.).expect("half the tolerance below passes");
        boundary_failed(split(10. + 2. * snap));
        boundary_failed(split(10. - 2. * snap));
    }

    /// Given a reported point with a NaN coordinate splitting the box's top edge 0-1 (a flat patch's chain) or the
    /// corner's edge 0-1 (the undo's four triangles), or inside the box's top; when checked, then each is `Failed`
    /// `boundary`: a NaN distance is not within `PLANAR_SNAP`.
    /// oracle: property spec E4-09 as amended by CR #3249 (every reported point within `PLANAR_SNAP`; a NaN point is
    /// within nothing); the case of code-review round 4 on #3224
    #[test]
    fn a_reported_point_with_a_nan_coordinate_is_failed() {
        let (nodes, mesh) = split_of(a_box(), &[([0, 1], [f64::NAN, 0., 10.])]);
        boundary_failed(check_boundary(&a_box(), &nodes, &mesh));
        let (nodes, mesh) = split_corner(&[([0, 1], [f64::NAN, 0., 0.])]);
        boundary_failed(check_boundary(&corner(), &nodes, &mesh));
        let surface = a_box();
        let mut nodes = surface.nodes.clone();
        nodes.push(pt(5., 5., f64::NAN));
        let mut boundary = surface.boundary.clone();
        boundary.insert(
            "top".into(),
            vec![[0, 1, 8], [1, 2, 8], [2, 3, 8], [3, 0, 8]],
        );
        let mesh = VolumeMesh {
            nodes: nodes.clone(),
            boundary,
            ..Default::default()
        };
        boundary_failed(check_boundary(&surface, &nodes, &mesh));
    }

    /// Given a seed whose three vertices are exactly collinear, though rounding gives its `f64` cross product a nonzero
    /// length, and a point 5 mm off its line; when `off_plane` decides it, then the point is off: both moved points are
    /// on the seed's (degenerate) plane, which places nothing.
    /// oracle: property spec E4-09 as amended by CR #3249 (a point inside within `PLANAR_SNAP` of an exact plane;
    /// with no plane, nothing is within); the vertices of code-review round 4 on #3224, collinear by closed form
    /// (b - a = (8 + 3 2^-50, 2^-50, 0), c - a = 3 (b - a))
    #[test]
    fn a_collinear_seed_places_no_point_on_its_plane() {
        let snap = rumi_core::tolerance::PLANAR_SNAP.length().value();
        let e = 2f64.powi(-50);
        let nodes = vec![
            pt(-e, 0., 0.),
            pt(8. + 2. * e, e, 0.),
            pt(24. + 8. * e, 3. * e, 0.),
            pt(3., 4., 5.),
        ];
        assert!(off_plane(&nodes, [0, 1, 2], 3, snap));
    }

    fn thin_fixture(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/thin")
            .join(name);
        std::fs::read_to_string(path).expect("the fixture")
    }

    fn model_of(step: &str) -> StepModel {
        let tol = DistTol::new(rumi_core::tolerance::IMPORT_BOOLEAN.length());
        rumi_step::read(step.as_bytes(), tol, BrepChecks).expect("reads")
    }

    /// `thin_fin.step` with its finned slab made `wide` x `wide` x `thick` mm and its fin `6 - thick` mm long: a
    /// thin plate with the 10 mm cube bonded on a corner of it. The numbers of the second solid are replaced in the text.
    fn block_on_a_plate(wide: &str, thick: &str) -> String {
        let text = thin_fixture("thin_fin.step");
        let at = text.rfind("MANIFOLD_SOLID_BREP").expect("two solids");
        let (block, plate) = text.split_at(at);
        let mut plate = plate.to_string();
        // The fin's end first, to a mark no number has, so that no replacement is replaced again.
        for (old, new) in [("25.", "@"), ("10.", wide), ("5.", thick), ("@", "6.")] {
            for before in ["(", ",", "-"] {
                plate = plate.replace(&format!("{before}{old}"), &format!("{before}{new}"));
            }
        }
        format!("{block}{plate}")
    }

    /// Given a thin plate with a block bonded on a corner of it, at two sizes where the run under the thin-wall cap fails, one
    /// at the overlay and one at the boundary check, and the run without the cap meshes; when it is meshed; then the mesh is
    /// the one without the cap.
    /// oracle: metamorphic the cap refuses no model that meshes without it (spec E4-09); fixture
    /// `fixtures/step/thin/thin_fin.step` (`thin_fin.py`, Gmsh 4.15.2), its slab's numbers replaced
    #[test]
    fn a_model_the_cap_fails_on_is_meshed_without_it() {
        for (wide, thick, h, stage) in [
            ("20.", "1.0", 2.0, "boundary"),
            ("25.", "0.9", 2.5, "shared edge with different nodes"),
        ] {
            let model = model_of(&block_on_a_plate(wide, thick));
            let (solids, h) = (named_solids(&model), Length::new(h));
            let chords = resolve_chords(&solids, h, &Chords::default()).expect("the chords");
            let run = |on| {
                let mut cap = Cap { on, used: false };
                let made = mesh_resolved(&solids, h, &chords, &mut cap);
                (made.map(|(mesh, _)| mesh), cap.used)
            };
            let (capped, used) = run(true);
            let error = capped.expect_err("the run under the cap fails").to_string();
            assert!(used && error.contains(stage), "used {used}: {error}");
            let (without, used) = run(false);
            assert!(!used);
            let spec = Spec {
                max_edge: h,
                import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
            };
            let mesh = mesh_solids(&model, &spec).expect("meshes without the cap");
            assert_eq!(mesh, without.expect("the run without the cap meshes"));
        }
    }

    /// Given the sheet of the next test; when its surface is made in a process of its own; then its stderr has one warning that the
    /// thin-wall cap was dropped, with the error under it.
    /// oracle: property a mesh made without the cap says so on stderr, and the result does not (director, 2026-12-23)
    #[test]
    fn a_dropped_cap_is_a_warning_on_stderr() {
        let test = "tests::a_sheet_over_the_point_budget_under_the_cap_is_surfaced_without_it";
        let out = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args([test, "--exact", "--nocapture"])
            .output()
            .expect("runs");
        assert!(out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        let warnings: Vec<&str> = err.lines().filter(|l| l.starts_with("warning: ")).collect();
        assert_eq!(warnings.len(), 1, "stderr was {err:?}");
        assert!(warnings[0].contains("without the thin-wall cap"), "{err:?}");
        assert!(warnings[0].contains("insertion budget"), "{err:?}");
    }

    /// Given the sheet of the next test; when its surface is made in a process whose stderr nobody reads any more; then the surface is
    /// made all the same.
    /// oracle: property a warning that cannot be written loses no mesh
    #[test]
    fn a_dropped_cap_with_stderr_closed_still_gives_its_surface() {
        let test = "tests::a_sheet_over_the_point_budget_under_the_cap_is_surfaced_without_it";
        let mut child = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args([test, "--exact", "--nocapture"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("starts");
        drop(child.stderr.take());
        assert!(child.wait().expect("ends").success());
    }

    /// Given a 1300 x 1300 x 1.01 mm sheet at 30 mm, whose cap asks for 3.03 mm triangles over all of it, more than a face's
    /// budget of points; when its surface is made; then it is the surface without the cap.
    /// oracle: closed-form an equilateral triangle of side 3.03 mm is 3.98 mm^2, so a face of 1.69e6 mm^2 takes over 400,000 of
    /// them and 200,000 points, twice `Params::max_points_per_face`; fixture `fixtures/step/thin/sheet.step` (`sheet.geo`,
    /// Gmsh 4.15.2), its numbers replaced
    #[test]
    fn a_sheet_over_the_point_budget_under_the_cap_is_surfaced_without_it() {
        let text = thin_fixture("sheet.step")
            .replace("360.", "1300.")
            .replace("0.3)", "1.01)")
            .replace(",0.3,", ",1.01,");
        let model = model_of(&text);
        let brep = &model.solids[0].brep;
        let spec = Spec {
            max_edge: Length::new(30.0),
            import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        };
        let run = |on| {
            let (chord, mut cap) = (sized_chord(spec.max_edge), Cap { on, used: false });
            let made = surface_in_run(brep, spec.max_edge, chord, &BTreeMap::new(), &mut cap);
            (made, cap.used)
        };
        let (capped, used) = run(true);
        let error = capped.expect_err("the run under the cap fails").to_string();
        assert!(
            used && error.contains("insertion budget"),
            "used {used}: {error}"
        );
        let surfaces = solid_surfaces(&model, &spec).expect("the surface without the cap");
        assert_eq!(surfaces, [run(false).0.expect("the run without the cap")]);
    }

    /// The path of `text` written as `<name>/part.step`, and a runs root beside it, in a fresh scratch directory.
    fn step_and_root(name: &str, text: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/rumi-mesh-inhouse-lib")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let step = dir.join("part.step");
        std::fs::write(&step, text).expect("written");
        (step, dir.join("runs"))
    }

    fn at_size(h: f64) -> Spec {
        Spec {
            max_edge: Length::new(h),
            import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        }
    }

    /// Given a model whose run under the thin-wall cap fails and whose run without it meshes; when it is meshed into a run, twice; then
    /// the run holds `thin_wall_cap.json` with the error under the cap, its manifest lists that file, the second call reuses the
    /// run, and the run's id is that of the STEP and the parameters alone.
    /// oracle: property the run's record and its id (spec E4-09, Run); fixture `fixtures/step/thin/thin_fin.step`, its numbers replaced
    #[test]
    fn a_dropped_cap_is_noted_in_its_run() {
        // The test below runs this one in a process of its own, at the same time, so in a directory of its own.
        let name = std::env::var("RUMI_TEST_CAPNOTE_DIR").unwrap_or("capnote".into());
        let (step, root) = step_and_root(&name, &block_on_a_plate("20.", "1.0"));
        let (made, mesh) = mesh_step(&step, &at_size(2.0), &root).expect("meshes");
        assert!(!made.hit);
        let note = std::fs::read(made.dir.join("thin_wall_cap.json")).expect("the note");
        let note: serde_json::Value = serde_json::from_slice(&note).expect("json");
        let object = note.as_object().expect("an object");
        assert_eq!(object.keys().collect::<Vec<_>>(), ["dropped"]);
        assert!(
            object["dropped"]
                .as_str()
                .expect("a string")
                .contains("boundary")
        );
        assert!(made.manifest.outputs.contains_key("thin_wall_cap.json"));

        let (again, same) = mesh_step(&step, &at_size(2.0), &root).expect("reuses");
        assert!(again.hit);
        assert_eq!(same, mesh);

        let input = |name: &str| std::fs::read(made.dir.join(name)).expect("an input");
        let (part, params) = (input("input.step"), input("params.json"));
        let inputs: [(&str, &[u8]); 2] = [("input.step", &part), ("params.json", &params)];
        let other = root.with_file_name("other");
        let alone = Run::create(&other, TOOL, env!("CARGO_PKG_VERSION"), &inputs, &[]).unwrap();
        assert_eq!(made.dir.file_name(), alone.dir.file_name());
        std::fs::remove_dir_all(root.parent().expect("the scratch directory")).unwrap();
    }

    /// Given the run of the test above, made and reused in a process of its own; then its stderr has the same warning twice.
    /// oracle: property a caller of a reused run is told what the first was (director, 2026-12-23)
    #[test]
    fn a_reused_run_warns_of_its_dropped_cap_again() {
        let out = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args([
                "tests::a_dropped_cap_is_noted_in_its_run",
                "--exact",
                "--nocapture",
            ])
            .env("RUMI_TEST_CAPNOTE_DIR", "capnote-child")
            .output()
            .expect("runs");
        assert!(out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        let warnings: Vec<&str> = err.lines().filter(|l| l.starts_with("warning: ")).collect();
        assert_eq!(warnings.len(), 2, "stderr was {err:?}");
        assert_eq!(warnings[0], warnings[1]);
    }

    /// Given the plate of the tests above, which fails under the thin-wall cap; when it is meshed with the default `thin_walls` given by the
    /// caller; then the run warns with the values asked for and says at what size the thin walls are; left out, it does not.
    /// oracle: property a caller whose setting was not used is told so, by its name (the user's "Warn clearly everywhere", 2026-12-23)
    #[test]
    fn a_dropped_cap_names_the_thin_walls_asked_for() {
        let (step, root) = step_and_root("capasked", &block_on_a_plate("20.", "1.0"));
        let warned = |thin_walls| {
            let settings = Settings {
                thin_walls,
                ..Settings::default()
            };
            let mesh = || {
                let (spec, chords) = (at_size(2.0), Chords::default());
                mesh_step_set(&step, &spec, &[], Order::Linear, &chords, &settings, &root)
            };
            let (made, _) = mesh().expect("meshes without the cap");
            let told = run_warnings(&made.dir).expect("the warnings");
            let again = mesh().expect("reuses").0;
            assert!(again.hit);
            assert_eq!(run_warnings(&again.dir).expect("the warnings"), told);
            told.into_iter()
                .find(|w| w.contains("without the thin-wall cap"))
                .expect("the warning")
        };
        let asked = warned(ThinWallSetting::On(ThinWalls {
            size_per_thickness: Ratio::new(3.0),
            thinnest_per_size: Ratio::new(0.03),
        }));
        for part in [
            "boundary",
            "thin_walls.size_per_thickness 3",
            "thin_walls.thinnest_per_size 0.03",
            "elements of size_mm",
        ] {
            assert!(asked.contains(part), "{part}: {asked}");
        }
        assert!(!warned(ThinWallSetting::Default).contains("thin_walls"));
        std::fs::remove_dir_all(root.parent().expect("the scratch directory")).unwrap();
    }

    /// Given runs that fail under the thin-wall cap and again without it; when the caller gave `thin_walls`; then the error is the second
    /// run's and says that thin walls were tried first, with that error; without the setting, it is the second run's alone.
    /// oracle: property the walls a caller asked for are not the cause of an error at `size_mm`, so the text must not say that they are
    #[test]
    fn a_failure_with_and_without_the_cap_says_both() {
        let run = |cap: &mut Cap| -> Result<(), Error> {
            cap.used = cap.on;
            Err(Error::Failed {
                what: "mesh",
                detail: if cap.on { "first" } else { "second" }.into(),
            })
        };
        let walls = ThinWallSetting::On(ThinWalls::default());
        let detail = |asked| match or_without_cap_of(asked, run) {
            Err(Error::Failed { detail, .. }) => detail,
            other => panic!("{other:?}"),
        };
        assert_eq!(detail(ThinWallSetting::Default), "second");
        let both = detail(walls);
        assert!(
            both.starts_with("second; ") && both.contains("mesh: first"),
            "{both}"
        );
        let settings = Settings {
            thin_walls: ThinWallSetting::On(ThinWalls {
                size_per_thickness: Ratio::new(2.0),
                ..ThinWalls::default()
            }),
            growth: Some(Ratio::new(0.5)),
            ..Settings::default()
        };
        let failed = || Error::Failed {
            what: "mesh",
            detail: "second".into(),
        };
        let told = settings.blame(failed()).to_string();
        assert!(
            told.contains("growth 0.5") && !told.contains("thin_walls"),
            "{told}"
        );
    }

    /// Given runs that fail under the thin-wall cap and again without it, with another error, with the same one, and with the caller's
    /// `thin_walls`; then the first error is said on stderr only in the first case: the others' error already tells it.
    /// oracle: property #3463 (both errors of a mesh that failed twice are reported, each once)
    #[test]
    fn the_first_of_two_failures_is_not_lost() {
        let said = |asked, texts: [&str; 2]| {
            SAID.with(|s| s.borrow_mut().clear());
            let run = |cap: &mut Cap| -> Result<(), Error> {
                cap.used = cap.on;
                Err(Error::Failed {
                    what: "mesh",
                    detail: texts[usize::from(!cap.on)].into(),
                })
            };
            or_without_cap_of(asked, run).expect_err("both fail");
            SAID.with(|s| s.borrow().clone())
        };
        let other = said(ThinWallSetting::Default, ["first", "second"]);
        assert_eq!(other.len(), 1, "{other:?}");
        assert!(other[0].ends_with("mesh: first"), "{other:?}");
        assert!(said(ThinWallSetting::Default, ["same", "same"]).is_empty());
        let walls = ThinWallSetting::On(ThinWalls::default());
        assert!(said(walls, ["first", "second"]).is_empty());
    }

    /// Given a plate that meshes under the thin-wall cap and a prism with no thin wall; when each is meshed into a run; then the run
    /// has no `thin_wall_cap.json`.
    /// oracle: property the note is of a dropped cap only (spec E4-09, Run); fixtures `thin/thin_plate.step`, `hex_prism.step`
    #[test]
    fn a_run_that_kept_its_cap_has_no_note() {
        let prism = std::fs::read_to_string(hex_step()).unwrap();
        for (name, text, h, thin) in [
            ("capkept", thin_fixture("thin_plate.step"), 30.0, true),
            ("capless", prism, hex_spec().max_edge.value(), false),
        ] {
            let mut cap = Cap {
                on: true,
                used: false,
            };
            let solid = &model_of(&text).solids[0];
            let l = Length::new(h);
            surface_in_run(&solid.brep, l, sized_chord(l), &BTreeMap::new(), &mut cap).unwrap();
            assert_eq!(cap.used, thin, "{name}");
            let (step, root) = step_and_root(name, &text);
            let (run, _) = mesh_step(&step, &at_size(h), &root).expect("meshes");
            assert!(run.dir.join("mesh.vtk").is_file());
            assert!(!run.dir.join("thin_wall_cap.json").exists(), "{name}");
            std::fs::remove_dir_all(root.parent().expect("the scratch directory")).unwrap();
        }
    }

    /// A tube of outer radius 5 mm, wall 1.1 mm and length 4 mm, its lower end at `z`.
    fn tube(name: &str, z: f64) -> Part {
        let l = Length::new;
        rumi_parts::Ring {
            name: name.into(),
            frame: rumi_parts::Frame {
                origin: rumi_core::units::Point3 {
                    x: l(0.0),
                    y: l(0.0),
                    z: l(z),
                },
                ..rumi_parts::axis_frame()
            },
            inner_radius: l(3.9),
            outer_radius: l(5.0),
            length: l(4.0),
        }
        .build(BrepChecks)
        .expect("the tube builds")
    }

    /// Given two surfaces equal by `==` whose nodes differ in the sign of a zero; then they are not the same surface.
    /// oracle: property `rumi-mesh-tet` orders nodes by `total_cmp`, where -0.0 is before 0.0, so the two can mesh differently
    #[test]
    fn surfaces_that_differ_in_the_sign_of_a_zero_are_not_the_same() {
        let first = SurfaceMesh {
            nodes: vec![pt(0.0, 1.0, 2.0)],
            ..Default::default()
        };
        let mut other = first.clone();
        assert!(same_surface(&first, &other));
        other.nodes[0] = pt(-0.0, 1.0, 2.0);
        assert_eq!(first, other);
        assert!(!same_surface(&first, &other));
    }

    /// The runs [`or_without_cap`] makes of the surfaces of `solids` when every run fails after them.
    fn runs_when_the_volume_fails(solids: &[(&Brep, &str)], h: f64, chord: f64) -> usize {
        let l = Length::new(h);
        let at = Chords {
            default: Some(DistTol::new(Length::new(chord))),
            ..Default::default()
        };
        let chords = resolve_chords(solids, l, &at).expect("the chords");
        let runs = std::cell::Cell::new(0);
        let failed = or_without_cap(|cap| -> Result<(), Error> {
            runs.set(runs.get() + 1);
            match solids {
                [(brep, _)] => {
                    surface_in_run(brep, l, chords.default, &chords.faces[0], cap)?;
                }
                _ => {
                    overlaid_surfaces(solids, l, &chords, cap)?;
                }
            }
            Err(Error::Failed {
                what: "later",
                detail: "stage".into(),
            })
        });
        match failed {
            Err(Error::Failed { what: "later", .. }) => runs.get(),
            other => panic!("the surfaces failed: {other:?}"),
        }
    }

    /// Given a tube, and two bonded end to end, whose walls are thin but whose surfaces the cap leaves as they were, and a plate and a
    /// bonded pair whose surfaces it changes; when a later stage fails; then the first two are run once and the others twice.
    /// oracle: property a run on the same surfaces ends in the same error (spec E4-09); fixtures `thin/thin_plate.step`,
    /// `thin/thin_fin.step`
    #[test]
    fn a_failed_run_is_run_again_only_where_the_cap_changed_a_surface() {
        let tubes = [tube("lower", 0.0), tube("upper", 4.0)];
        let tubes: Vec<(&Brep, &str)> = tubes.iter().map(|p| (&p.brep, p.name.as_str())).collect();
        for (brep, _) in &tubes {
            let (h, chord) = (Length::new(3.5), DistTol::new(Length::new(0.3)));
            let (id, params) = (first_solid(brep).unwrap(), sized_params(h, chord));
            let (_, _, walls) =
                rumi_mesh_surf::mesh_alone(brep, id, &params, &BTreeMap::new()).unwrap();
            assert!(!walls.is_empty(), "the tube's wall is thin");
        }
        assert_eq!(runs_when_the_volume_fails(&tubes[..1], 3.5, 0.3), 1);
        assert_eq!(runs_when_the_volume_fails(&tubes, 3.5, 0.3), 1);
        let plate = model_of(&thin_fixture("thin_plate.step"));
        assert_eq!(
            runs_when_the_volume_fails(&named_solids(&plate), 30.0, 0.03),
            2
        );
        let pair = model_of(&thin_fixture("thin_fin.step"));
        assert_eq!(
            runs_when_the_volume_fails(&named_solids(&pair), 5.0, 0.01),
            2
        );
    }
}
