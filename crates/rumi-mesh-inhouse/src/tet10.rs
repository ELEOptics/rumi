//! Tet4 to Tet10 (backlog E4-10, ADR-0064): one mid-edge node per mesh edge, shared by every tet of the edge.
//!
//! A mid-edge node is the edge's straight midpoint, except on the boundary of a curved part: the mid node of an
//! edge between two faces (its boundary triangles carry two tags, of one part or of two bonded parts) is the point
//! nearest the midpoint of a curved B-rep edge of those faces that both end nodes lie on, and the mid node of an
//! edge inside a curved face is the face's point nearest the midpoint (`rumi_brep::query::closest_point`).
//! A tet whose curved edges make its Jacobian determinant zero or negative at a quadrature point is refused:
//! nothing is straightened behind the caller's back.

use std::collections::{BTreeMap, BTreeSet};

use rumi_brep::{Brep, EdgeId, FaceId, query};
use rumi_core::Error;
use rumi_core::tolerance::{COINCIDENT, DistTol, MESH_CHORD, MID_NODE_SAG};
use rumi_core::units::{Length, Param, Point3};
use rumi_mesh::VolumeMesh;
use rumi_nurbs::{Analytic, Curve3D};
use rumi_parts::Part;

use crate::faces::faces_of;

/// The corner pair of each mid-edge node of a tet, in VTK_QUADRATIC_TETRA order (`CONVENTIONS.md`, Meshes).
const TET_EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];
/// The corner pair of each mid-edge node of a boundary triangle (ADR-0024).
const TRI_EDGES: [[usize; 2]; 3] = [[0, 1], [1, 2], [2, 0]];
/// Samples per knot span when an edge curve is searched for its point nearest a target, before Newton.
const SAMPLES_PER_SPAN: usize = 16;
/// Newton steps on `(C(t) - P) . C'(t) = 0` from the best sample; the nearest point seen is kept, so a step
/// that does not help costs nothing.
const NEWTON_STEPS: usize = 12;

/// Keast's 4-point rule's `a = (5 - sqrt 5) / 20` and `b = (5 + 3 sqrt 5) / 20` (Keast 1986, rule 2).
const A2: f64 = 0.138_196_601_125_010_5;
const B2: f64 = 0.585_410_196_624_968_5;
/// The barycentric points at which a Tet10's Jacobian is checked: those of the two rules `rumi-fem` integrates
/// a Tet10 with, Keast (1986) rule 2 (4 points, degree 2, the stiffness) and rule 3 (5 points, degree 3, the
/// loads).
const QUADRATURE_POINTS: [[f64; 4]; 9] = [
    [A2, A2, A2, B2],
    [A2, A2, B2, A2],
    [A2, B2, A2, A2],
    [B2, A2, A2, A2],
    [0.25, 0.25, 0.25, 0.25],
    [1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0, 0.5],
    [1.0 / 6.0, 1.0 / 6.0, 0.5, 1.0 / 6.0],
    [1.0 / 6.0, 0.5, 1.0 / 6.0, 1.0 / 6.0],
    [0.5, 1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0],
];

type V = [f64; 3];

fn failed(detail: String) -> Error {
    Error::Failed {
        what: "tet10",
        detail,
    }
}

fn xyz(p: Point3) -> V {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn point(p: V) -> Point3 {
    Point3 {
        x: Length::new(p[0]),
        y: Length::new(p[1]),
        z: Length::new(p[2]),
    }
}

fn dist(a: V, b: V) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

/// The point of `curve` over `domain` nearest `target`, and its distance: the best of `SAMPLES_PER_SPAN`
/// samples per span, then Newton on `(C(t) - P) . C'(t) = 0`, the nearest point seen kept. On a closed curve
/// the parameter wraps.
fn nearest_on_curve(curve: &Curve3D, domain: (f64, f64), target: V) -> Result<(V, f64), Error> {
    let at = |t: f64| -> Result<V, Error> {
        curve
            .evaluate(Param::new(t))
            .map(xyz)
            .map_err(|e| failed(format!("edge curve: {e}")))
    };
    let (a, z) = domain;
    let mut knots: Vec<f64> = curve
        .spans()
        .iter()
        .map(|k| k.value().clamp(a, z))
        .collect();
    knots.insert(0, a);
    knots.push(z);
    knots.dedup();
    let mut best = (a, at(a)?);
    let mut best_d = dist(best.1, target);
    for w in knots.windows(2) {
        for i in 1..=SAMPLES_PER_SPAN {
            let t = w[0] + (w[1] - w[0]) * i as f64 / SAMPLES_PER_SPAN as f64;
            let p = at(t)?;
            let d = dist(p, target);
            if d < best_d {
                (best, best_d) = ((t, p), d);
            }
        }
    }
    // A closed curve (a full circle) has no end to stop at: a step past one end goes on from the other. Stopped
    // at the end instead, a target just before the closing point, nearer that point than any sample, would be
    // given the closing point itself.
    let closed = dist(at(a)?, at(z)?) <= COINCIDENT.length().value() && z > a;
    let mut t = best.0;
    for _ in 0..NEWTON_STEPS {
        let d = curve
            .derivatives(Param::new(t), 2)
            .map_err(|e| failed(format!("edge curve: {e}")))?;
        let c = [d[0].x.value(), d[0].y.value(), d[0].z.value()];
        let c1 = [d[1].x.value(), d[1].y.value(), d[1].z.value()];
        let c2 = [d[2].x.value(), d[2].y.value(), d[2].z.value()];
        let r = [c[0] - target[0], c[1] - target[1], c[2] - target[2]];
        let dot = |u: V, v: V| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        let (f, df) = (dot(r, c1), dot(c1, c1) + dot(r, c2));
        let step = f / df;
        if !step.is_finite() {
            break;
        }
        t = if closed {
            a + (t - step - a).rem_euclid(z - a)
        } else {
            (t - step).clamp(a, z)
        };
        let p = at(t)?;
        let d = dist(p, target);
        if d < best_d {
            (best, best_d) = ((t, p), d);
        }
    }
    Ok((best.1, best_d))
}

/// The chord each face's surface was meshed at (B2 of #3325): a face of part `k` in `faces[k]` at its own, every
/// other face at `default`.
#[derive(Debug, Clone)]
pub(crate) struct FaceChords {
    pub(crate) default: DistTol,
    pub(crate) faces: Vec<BTreeMap<FaceId, DistTol>>,
}

impl FaceChords {
    /// Every face at `chord`.
    pub(crate) fn uniform(chord: DistTol) -> Self {
        Self {
            default: chord,
            faces: Vec::new(),
        }
    }
}

/// A face of one of the solids, and whether its surface is a plane.
struct FaceRef {
    part: usize,
    face: FaceId,
    planar: bool,
}

/// The parts' faces and curved edges by face tag.
struct Geometry<'a> {
    parts: &'a [&'a Brep],
    faces: BTreeMap<&'a str, Vec<FaceRef>>,
    /// The curved edges of each tag's faces: `(part, edge)`, each once. A straight edge is left out: its
    /// midpoint is already on it.
    curves: BTreeMap<&'a str, Vec<(usize, EdgeId)>>,
    /// How far across parts a mid node may move off its edge's midpoint onto a curve, per tag: `MID_NODE_SAG` at
    /// `MESH_CHORD`, and the same factor (2) of the chord the tag's faces were meshed at, their smallest (B1 and B2
    /// of #3325). An edge takes the smallest of its tags'.
    sag: BTreeMap<&'a str, f64>,
}

impl<'a> Geometry<'a> {
    #[cfg(test)]
    fn new(parts: &'a [&'a Brep]) -> Self {
        Self::new_at(parts, &FaceChords::uniform(MESH_CHORD))
    }

    /// [`Geometry::new`] for a surface whose faces were meshed at `chords`.
    fn new_at(parts: &'a [&'a Brep], chords: &FaceChords) -> Self {
        let factor = MID_NODE_SAG.length().value() / MESH_CHORD.length().value();
        let chord_of = |k: usize, face: FaceId| {
            chords
                .faces
                .get(k)
                .and_then(|f| f.get(&face))
                .unwrap_or(&chords.default)
                .length()
                .value()
        };
        let mut sag: BTreeMap<&str, f64> = BTreeMap::new();
        let mut faces: BTreeMap<&str, Vec<FaceRef>> = BTreeMap::new();
        let mut curves: BTreeMap<&str, Vec<(usize, EdgeId)>> = BTreeMap::new();
        for (k, brep) in parts.iter().enumerate() {
            let brep: &Brep = brep;
            for face in faces_of(brep) {
                let f = brep.face(face);
                let Some(tag) = f.tag.as_deref() else {
                    continue;
                };
                let planar = matches!(
                    brep.surface(f.surface).analytic(),
                    Some(Analytic::Plane { .. })
                );
                let s = factor * chord_of(k, face);
                sag.entry(tag).and_modify(|v| *v = v.min(s)).or_insert(s);
                faces.entry(tag).or_default().push(FaceRef {
                    part: k,
                    face,
                    planar,
                });
                let list = curves.entry(tag).or_default();
                for l in &f.loops {
                    for t in &brep.loop_(*l).trims {
                        let Some(edge) = brep.trim(*t).edge else {
                            continue;
                        };
                        let curve = brep.curve3d(brep.edge(edge).curve);
                        let straight = curve.degree() == 1 && curve.control_points().len() == 2;
                        if !straight && !list.contains(&(k, edge)) {
                            list.push((k, edge));
                        }
                    }
                }
            }
        }
        Self {
            parts,
            faces,
            curves,
            sag,
        }
    }

    /// The mid-edge node of the boundary edge from `a` to `b`, which the boundary triangles of `tags` share.
    fn mid(&self, a: V, b: V, tags: &BTreeSet<&str>) -> Result<V, Error> {
        let straight = [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ];
        let on = COINCIDENT.length().value();
        // Between two faces: the edge is a piece of a B-rep edge of those faces. Of one part, an edge two of them
        // share: a straight edge between two faces whose ends both lie on a third edge's arc (a D-cut's chord, its
        // ends where the arc meets it) is not that arc's. Where two bonded parts meet (a capped disc's rim circle
        // on a barrel's seat), the curve is an edge of one part's faces and need not be of the other's: every
        // curved edge of every tag's faces, in every part, is a candidate. A candidate both end nodes lie on
        // (within `COINCIDENT`) takes the mid node, the nearest of several (a short edge near a vertex). An edge
        // with one tag is never taken for a piece of a B-rep edge, even with both ends on one: a chord across the
        // corner of a planar face joins two nodes of its circle, and its mid node belongs inside the face. Across
        // parts no shared edge says the curve is the edge's, so a candidate whose nearest point is farther from the
        // midpoint than `MID_NODE_SAG` (twice `MESH_CHORD`; twice the smallest chord of the edge's faces at other
        // chords) is not taken: the surface mesher holds every boundary chord within its faces' chord of its curve at
        // its own parameters, so a piece of a curved edge passes, and a straight edge whose two ends lie on one part's
        // arc (a D-cut's chord on a mount) keeps its midpoint.
        if tags.len() >= 2 {
            let across = self.parts_of(tags).len() > 1;
            let sag = tags
                .iter()
                .filter_map(|t| self.sag.get(t))
                .fold(f64::INFINITY, |a, &b| a.min(b));
            let mut seen: Vec<(usize, EdgeId)> = Vec::new();
            let mut best: Option<(V, f64)> = None;
            for tag in tags {
                for &(k, edge) in self.curves.get(tag).into_iter().flatten() {
                    if seen.contains(&(k, edge)) {
                        continue;
                    }
                    if !across {
                        let shared = tags
                            .iter()
                            .filter(|t| self.curves.get(*t).is_some_and(|l| l.contains(&(k, edge))))
                            .count();
                        if shared < 2 {
                            continue;
                        }
                    }
                    seen.push((k, edge));
                    let brep = self.parts[k];
                    let e = brep.edge(edge);
                    let curve = brep.curve3d(e.curve);
                    let domain = (e.domain.0.value(), e.domain.1.value());
                    if nearest_on_curve(curve, domain, a)?.1 > on
                        || nearest_on_curve(curve, domain, b)?.1 > on
                    {
                        continue;
                    }
                    let (p, d) = nearest_on_curve(curve, domain, straight)?;
                    if across && d > sag {
                        continue;
                    }
                    if best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((p, d));
                    }
                }
            }
            return Ok(best.map_or(straight, |(p, _)| p));
        }
        // Inside one face: on a plane the midpoint is on it; on a curved face, the face's nearest point.
        let Some(tag) = tags.iter().next().copied() else {
            return Ok(straight);
        };
        let faces = self.faces.get(tag).ok_or_else(|| {
            failed(format!(
                "boundary tag {tag:?} names no face of the parts: the mid-edge nodes of its triangles have no surface"
            ))
        })?;
        if faces.iter().all(|f| f.planar) {
            return Ok(straight);
        }
        let mut best: Option<(V, f64)> = None;
        for f in faces {
            let c = query::closest_point(self.parts[f.part], f.face, point(straight))?;
            if best.is_none_or(|(_, d)| c.distance.value() < d) {
                best = Some((xyz(c.point), c.distance.value()));
            }
        }
        Ok(best.map_or(straight, |(p, _)| p))
    }

    /// The parts whose faces `tags` name.
    fn parts_of(&self, tags: &BTreeSet<&str>) -> BTreeSet<usize> {
        tags.iter()
            .flat_map(|t| self.faces.get(t).into_iter().flatten().map(|f| f.part))
            .collect()
    }

    /// Whether `tag` names a face of the parts.
    fn has(&self, tag: &str) -> bool {
        self.faces.contains_key(tag)
    }
}

/// `det J` of the Tet10 with nodes `x` (corners, then mid-edge nodes in VTK order) at barycentric `l`:
/// `J = sum x_i (x) dN_i/d(L1, L2, L3)` with the quadratic shape functions (Zienkiewicz, Taylor and Zhu, The
/// Finite Element Method: Its Basis and Fundamentals, 7th ed., ch. 6).
fn det_jacobian(x: &[V; 10], l: [f64; 4]) -> f64 {
    let mut j = [[0.0; 3]; 3];
    for (i, xi) in x.iter().enumerate() {
        // dN_i/dL_k for the four barycentric coordinates, then L0 = 1 - L1 - L2 - L3.
        let mut row = [0.0; 4];
        if i < 4 {
            row[i] = 4.0 * l[i] - 1.0;
        } else {
            let [a, b] = TET_EDGES[i - 4];
            row[a] = 4.0 * l[b];
            row[b] = 4.0 * l[a];
        }
        let d = [row[1] - row[0], row[2] - row[0], row[3] - row[0]];
        for c in 0..3 {
            for e in 0..3 {
                j[c][e] += xi[c] * d[e];
            }
        }
    }
    j[0][0] * (j[1][1] * j[2][2] - j[1][2] * j[2][1])
        - j[0][1] * (j[1][0] * j[2][2] - j[1][2] * j[2][0])
        + j[0][2] * (j[1][0] * j[2][1] - j[1][1] * j[2][0])
}

/// The Tet10 mesh of the Tet4 mesh `mesh` of `parts` ([`crate::mesh_parts`]): its nodes, then one mid-edge
/// node per edge in the order the tets first use them, with `tet_mids` and `boundary_mids` in VTK order
/// (ADR-0024). A mid-edge node is its edge's midpoint, except on the boundary of a curved part (ADR-0064): on an
/// edge between two faces of one part it is the point nearest the midpoint of a curved B-rep edge they share and
/// both end nodes are on; between faces of two bonded parts, of a curved B-rep edge of any of those faces both end
/// nodes are on, within `MID_NODE_SAG` of the midpoint; inside a curved face, the face's (`rumi_brep::query::closest_point`).
/// That bound is for a mesh at the default chord; `mesh_parts_run` promotes a sized mesh at its faces' own chords,
/// twice the smallest of the edge's faces' (B1 and B2 of #3325).
///
/// # Errors
/// `Error::Failed` with `what` `"tet10"`:
/// `mesh` is Tet10 already; a boundary tag names no face of `parts`; or a
/// tet's Jacobian determinant is not above zero at a quadrature point once its mid-edge nodes are on the
/// boundary (the detail names the tet: mesh finer, the boundary curves more than the element is thick).
/// Nothing is straightened to pass.
pub fn promote(mesh: &VolumeMesh, parts: &[Part]) -> Result<VolumeMesh, Error> {
    promote_at(mesh, parts, &FaceChords::uniform(MESH_CHORD))
}

/// [`promote`] of a mesh whose faces were meshed at `chords` (a sized mesh's, `crate::sized_chord`, B1; the caller's,
/// B2 of #3325): across parts a mid node goes on a curve within twice the smallest chord of its edge's faces of the
/// midpoint (ADR-0070's factor; `MID_NODE_SAG` at `MESH_CHORD`).
pub(crate) fn promote_at(
    mesh: &VolumeMesh,
    parts: &[Part],
    chords: &FaceChords,
) -> Result<VolumeMesh, Error> {
    let breps: Vec<&Brep> = parts.iter().map(|p| &p.brep).collect();
    promote_bonded_at(mesh, &breps, chords)
}

/// [`promote`] on B-reps whose faces carry the mesh's boundary tags (parts, or a STEP's solids tagged by
/// `crate::faces::tag_copies`), any number of them: the Tet10 of a bonded mesh of several parts too (ADR-0064,
/// ADR-0070). An edge where two parts meet carries a tag of each, and its mid-edge node goes on the curved B-rep edge
/// of either part that both its end nodes lie on, within `MID_NODE_SAG` of the midpoint.
#[cfg(test)]
pub(crate) fn promote_bonded(mesh: &VolumeMesh, parts: &[&Brep]) -> Result<VolumeMesh, Error> {
    promote_bonded_at(mesh, parts, &FaceChords::uniform(MESH_CHORD))
}

/// [`promote_bonded`] of a mesh whose faces were meshed at `chords` (B1 and B2 of #3325): across parts a mid node goes
/// on a curve within twice the smallest chord of its edge's faces of the midpoint.
pub(crate) fn promote_bonded_at(
    mesh: &VolumeMesh,
    parts: &[&Brep],
    chords: &FaceChords,
) -> Result<VolumeMesh, Error> {
    if !mesh.tet_mids.is_empty() || !mesh.boundary_mids.is_empty() {
        return Err(failed("the mesh has mid-edge nodes already".into()));
    }
    let geometry = Geometry::new_at(parts, chords);
    if let Some(tag) = mesh.boundary.keys().find(|t| !geometry.has(t)) {
        return Err(failed(format!(
            "boundary tag {tag:?} names no face of the parts: the mid-edge nodes of its triangles have no surface"
        )));
    }
    // The tags of the boundary triangles on each boundary edge.
    let mut edge_tags: BTreeMap<(usize, usize), BTreeSet<&str>> = BTreeMap::new();
    for (tag, tris) in &mesh.boundary {
        for t in tris {
            for [a, b] in TRI_EDGES {
                edge_tags
                    .entry(key(t[a], t[b]))
                    .or_default()
                    .insert(tag.as_str());
            }
        }
    }
    let mut out = mesh.clone();
    let mut mid_of: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    // The mid-edge nodes that left their edge's midpoint.
    let mut moved: BTreeSet<usize> = BTreeSet::new();
    out.tet_mids = Vec::with_capacity(mesh.tets.len());
    for t in &mesh.tets {
        let mut mids = [0; 6];
        for (m, [a, b]) in mids.iter_mut().zip(TET_EDGES) {
            let e = key(t[a], t[b]);
            *m = match mid_of.get(&e) {
                Some(&id) => id,
                None => {
                    let (pa, pb) = (xyz(mesh.nodes[e.0]), xyz(mesh.nodes[e.1]));
                    let straight = [
                        (pa[0] + pb[0]) / 2.0,
                        (pa[1] + pb[1]) / 2.0,
                        (pa[2] + pb[2]) / 2.0,
                    ];
                    let p = match edge_tags.get(&e) {
                        Some(tags) => geometry.mid(pa, pb, tags)?,
                        None => straight,
                    };
                    let id = out.nodes.len();
                    if p != straight {
                        moved.insert(id);
                    }
                    out.nodes.push(point(p));
                    mid_of.insert(e, id);
                    id
                }
            };
        }
        out.tet_mids.push(mids);
    }
    for (tag, tris) in &mesh.boundary {
        let mids = tris
            .iter()
            .map(|t| TRI_EDGES.map(|[a, b]| mid_of[&key(t[a], t[b])]))
            .collect();
        out.boundary_mids.insert(tag.clone(), mids);
    }
    // A tet with every mid node at its edge's midpoint is the Tet4 it was (constant Jacobian, checked by
    // `Orientation`); one with a moved node is checked where the solver integrates it.
    for (i, (t, mids)) in out.tets.iter().zip(&out.tet_mids).enumerate() {
        if !mids.iter().any(|m| moved.contains(m)) {
            continue;
        }
        let x: [V; 10] =
            std::array::from_fn(|k| xyz(out.nodes[if k < 4 { t[k] } else { mids[k - 4] }]));
        for l in QUADRATURE_POINTS {
            let det = det_jacobian(&x, l);
            if det.is_nan() || det <= 0.0 {
                return Err(failed(format!(
                    "tet {i} (corners {t:?}): det J = {det:e} mm^3 at barycentric {l:?} with its mid-edge nodes on the boundary; mesh finer"
                )));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tolerances::DET_J_REL;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        point([x, y, z])
    }

    /// Given the unit right tet with straight mid-edge nodes; when `det J` is read at every quadrature point;
    /// then it is 6 times the volume, 1. Given the mid node of edge 0-1 pushed through the opposite corner's
    /// side; then `det J` is negative at some quadrature point.
    /// oracle: closed-form det J of an affine tet is 6 V = 1 for the unit right tet
    #[test]
    fn det_j_of_a_straight_tet_is_six_volumes() {
        let c: [V; 4] = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let mut x: [V; 10] = std::array::from_fn(|k| {
            if k < 4 {
                c[k]
            } else {
                let [a, b] = TET_EDGES[k - 4];
                [0, 1, 2].map(|i| (c[a][i] + c[b][i]) / 2.0)
            }
        });
        for l in QUADRATURE_POINTS {
            let det = det_jacobian(&x, l);
            assert!((det - 1.0).abs() <= DET_J_REL, "{det}");
        }
        x[4] = [0.5, 2.0, 2.0];
        assert!(
            QUADRATURE_POINTS
                .iter()
                .any(|&l| det_jacobian(&x, l) <= 0.0),
            "a folded tet has a quadrature point with det J <= 0"
        );
    }

    /// Given a full circle of radius 9 as one closed edge curve (four rational quarter arcs, 64 samples: 0.88 mm
    /// apart) and the midpoint of a chord from its closing point back to 0.09 rad before it, nearer the closing
    /// point than any sample; when the nearest point is asked for; then it is the arc's midpoint, 0.045 rad
    /// before the closing point, not the closing point.
    /// oracle: closed-form a circle's point nearest a chord's midpoint is the arc's midpoint
    #[test]
    fn the_nearest_point_of_a_closed_circle_wraps_past_its_closing_point() {
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let r = 9.0;
        let corners = [
            (r, 0.0, 1.0),
            (r, r, w),
            (0.0, r, 1.0),
            (-r, r, w),
            (-r, 0.0, 1.0),
            (-r, -r, w),
            (0.0, -r, 1.0),
            (r, -r, w),
            (r, 0.0, 1.0),
        ];
        let curve = Curve3D::new(
            2,
            [0., 0., 0., 1., 1., 2., 2., 3., 3., 4., 4., 4.]
                .map(Param::new)
                .to_vec(),
            corners.iter().map(|&(x, y, _)| p(x, y, 0.0)).collect(),
            Some(
                corners
                    .iter()
                    .map(|c| rumi_core::units::Ratio::new(c.2))
                    .collect(),
            ),
        )
        .expect("a rational circle");
        let on = |angle: f64| [r * angle.cos(), r * angle.sin(), 0.0];
        let (a, b) = (on(0.0), on(-0.09));
        let target = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
        let (got, _) = nearest_on_curve(&curve, (0.0, 4.0), target).unwrap();
        assert!(
            dist(got, on(-0.045)) <= crate::tolerances::ON_SURFACE_MM,
            "{got:?}"
        );
    }

    /// A half disc of radius `r` in z = 0 (face `d:front`, its outer loop the arc from `(r, 0, 0)` round to
    /// `(-r, 0, 0)`, then the chord back along the diameter) and the flat face `d:flat` on the plane y = 0 that the
    /// chord bounds: a D-cut's chord between two faces of one part, both its ends on the arc.
    fn half_disc(r: f64, front_tag: Option<&str>, flat_tag: Option<&str>) -> Brep {
        use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
        use rumi_core::units::{Point2, Vector3};
        use rumi_nurbs::{Curve2D, Surface, circle_arc_2d, circle_arc_3d};
        use std::f64::consts::PI;
        let q = Param::new;
        let lin = [0., 0., 1., 1.].map(q).to_vec();
        let uv = |u: f64, v: f64| Point2 { x: mm(u), y: mm(v) };
        let quad = |o: V, a: V, b: V| {
            let at = |s: f64, t: f64| {
                p(
                    o[0] + s * a[0] + t * b[0],
                    o[1] + s * a[1] + t * b[1],
                    o[2] + s * a[2] + t * b[2],
                )
            };
            Surface::new(
                1,
                1,
                lin.clone(),
                lin.clone(),
                vec![vec![at(0., 0.), at(0., 1.)], vec![at(1., 0.), at(1., 1.)]],
                None,
            )
            .expect("a plane")
        };
        let mut b = BrepBuilder::new(NoChecker);
        let front = b.add_surface(quad([-r, -r, 0.], [2. * r, 0., 0.], [0., 2. * r, 0.]));
        let flat = b.add_surface(quad([-r, 0., 0.], [2. * r, 0., 0.], [0., 0., 1.]));
        let (v0, v1) = (b.add_vertex(p(r, 0., 0.)), b.add_vertex(p(-r, 0., 0.)));
        let frame = rumi_nurbs::Frame {
            origin: p(0., 0., 0.),
            x_axis: Vector3 {
                x: mm(1.),
                y: mm(0.),
                z: mm(0.),
            },
            z_axis: Vector3 {
                x: mm(0.),
                y: mm(0.),
                z: mm(1.),
            },
        };
        let arc3 = b.add_curve3d(circle_arc_3d(&frame, mm(r), q(0.), q(PI)).expect("an arc"));
        let arc = b.add_edge(arc3, (q(0.), q(PI)), [v0, v1]);
        let chord3 = b.add_curve3d(
            Curve3D::new(1, lin.clone(), vec![p(-r, 0., 0.), p(r, 0., 0.)], None).expect("a line"),
        );
        let chord = b.add_edge(chord3, (q(0.), q(1.)), [v1, v0]);
        let line2 =
            |a: Point2, z: Point2| Curve2D::new(1, lin.clone(), vec![a, z], None).expect("a line");
        let arc2 =
            b.add_curve2d(circle_arc_2d(uv(0.5, 0.5), mm(0.5), q(0.), q(PI)).expect("an arc"));
        let chord2 = b.add_curve2d(line2(uv(0., 0.5), uv(1., 0.5)));
        let flat2 = b.add_curve2d(line2(uv(1., 0.), uv(0., 0.)));
        let trim = |edge, vertices, reversed, curve, domain| TrimInput {
            edge: Some(edge),
            vertices,
            reversed,
            kind: None,
            curve,
            domain,
        };
        let t_arc = b.add_trim(trim(arc, [v0, v1], false, arc2, (q(0.), q(PI))));
        let t_chord = b.add_trim(trim(chord, [v1, v0], false, chord2, (q(0.), q(1.))));
        let t_flat = b.add_trim(trim(chord, [v0, v1], true, flat2, (q(0.), q(1.))));
        let l_front = b.add_loop(LoopKind::Outer, vec![t_arc, t_chord]);
        let l_flat = b.add_loop(LoopKind::Outer, vec![t_flat]);
        let f_front = b.add_face(front, false, vec![l_front], front_tag.map(String::from));
        let f_flat = b.add_face(flat, false, vec![l_flat], flat_tag.map(String::from));
        let sh = b.add_shell(vec![f_front, f_flat], 0);
        b.add_solid(vec![sh]);
        b.build().expect("the half disc")
    }

    /// Given a half disc of one part whose flat face meets it along the chord (a D-cut), and a mesh edge along the
    /// whole chord (tags `d:front` and `d:flat`, both its ends on the arc of `d:front`); when its mid-edge node is
    /// placed; then it is the chord's midpoint: the arc is not an edge both faces share, so a straight edge of one
    /// part stays straight (ADR-0064, the two-tag rule of one part).
    /// oracle: closed-form the midpoint of the chord from (-5, 0, 0) to (5, 0, 0) is the origin
    #[test]
    fn a_straight_edge_between_two_faces_of_one_part_keeps_its_midpoint() {
        let r = 5.0;
        let brep = half_disc(r, Some("d:front"), Some("d:flat"));
        let parts = [&brep];
        let geometry = Geometry::new(&parts);
        let tags: BTreeSet<&str> = ["d:front", "d:flat"].into_iter().collect();
        let got = geometry
            .mid([-r, 0.0, 0.0], [r, 0.0, 0.0], &tags)
            .expect("a mid-edge node");
        assert_eq!(got, [0.0, 0.0, 0.0], "{got:?}");
    }

    /// Given the half disc's two faces as two parts (the D face `d:front` of one, the flat face `e:flat` of the
    /// other, as a D-cut lens on a mount's flat); when the mid-edge node of a mesh edge along the whole chord (tags
    /// of both parts, both ends on the arc of `d:front`) is placed, and of a short edge along the arc from angle 0
    /// to 0.1 rad (tags of both parts, sag 6.2e-3 mm); then the chord's node is its midpoint (the arc is 5 mm from
    /// it, beyond `MESH_CHORD`, now `MID_NODE_SAG`), and the short edge's is on the arc (its sag is within it).
    /// oracle: closed-form the chord's midpoint is the origin; a circle's point nearest a chord's midpoint is the
    /// arc's midpoint, at radius r
    #[test]
    fn across_parts_a_mid_node_moves_no_farther_than_the_chord_tolerance() {
        let r = 5.0;
        let (d, e) = (
            half_disc(r, Some("d:front"), None),
            half_disc(r, None, Some("e:flat")),
        );
        let parts = [&d, &e];
        let geometry = Geometry::new(&parts);
        let tags: BTreeSet<&str> = ["d:front", "e:flat"].into_iter().collect();
        let chord = geometry
            .mid([-r, 0.0, 0.0], [r, 0.0, 0.0], &tags)
            .expect("a mid-edge node");
        assert_eq!(chord, [0.0, 0.0, 0.0], "{chord:?}");
        let short = geometry
            .mid(
                [r, 0.0, 0.0],
                [r * 0.1_f64.cos(), r * 0.1_f64.sin(), 0.0],
                &tags,
            )
            .expect("a mid-edge node");
        let at = [r * 0.05_f64.cos(), r * 0.05_f64.sin(), 0.0];
        assert!(
            dist(short, at) <= crate::tolerances::ON_SURFACE_MM,
            "{short:?}"
        );
    }

    /// Given the same two parts; when the mid-edge node of a short edge along the arc from angle 0 to 0.155 rad is
    /// placed (tags of both parts; its sag 5 (1 - cos 0.0775) = 1.5e-2 mm, over `MESH_CHORD` and within
    /// `MID_NODE_SAG`); then it is on the arc: an edge whose sag the surface mesher measured just under `MESH_CHORD`
    /// at other parameters is still a piece of the curve (review round 3 of the Tet10 lift; the user, 2026-12-09).
    /// oracle: closed-form a circle's point nearest a chord's midpoint is the arc's midpoint, at radius r
    #[test]
    fn across_parts_a_mid_node_with_a_sag_over_the_mesh_chord_goes_on_the_arc() {
        let r = 5.0;
        let (d, e) = (
            half_disc(r, Some("d:front"), None),
            half_disc(r, None, Some("e:flat")),
        );
        let parts = [&d, &e];
        let geometry = Geometry::new(&parts);
        let tags: BTreeSet<&str> = ["d:front", "e:flat"].into_iter().collect();
        let theta = 0.155_f64;
        let sag = r * (1.0 - (theta / 2.0).cos());
        assert!(
            sag > rumi_core::tolerance::MESH_CHORD.length().value()
                && sag <= rumi_core::tolerance::MID_NODE_SAG.length().value()
        );
        let got = geometry
            .mid(
                [r, 0.0, 0.0],
                [r * theta.cos(), r * theta.sin(), 0.0],
                &tags,
            )
            .expect("a mid-edge node");
        let at = [r * (theta / 2.0).cos(), r * (theta / 2.0).sin(), 0.0];
        assert!(dist(got, at) <= crate::tolerances::ON_SURFACE_MM, "{got:?}");
    }

    /// Given the same two parts; when the mid-edge node of a short edge along the arc from angle 0 to 0.22 rad is
    /// placed (tags of both parts; its sag 5 (1 - cos 0.11) = 3.0e-2 mm, over `MID_NODE_SAG`); then it is the
    /// edge's straight midpoint: the cutoff's upper side (review of the margin, 2026-12-09).
    /// oracle: closed-form the chord's midpoint ((r + r cos t) / 2, r sin t / 2, 0)
    #[test]
    fn across_parts_a_mid_node_with_a_sag_over_the_cutoff_keeps_its_midpoint() {
        let r = 5.0;
        let (d, e) = (
            half_disc(r, Some("d:front"), None),
            half_disc(r, None, Some("e:flat")),
        );
        let parts = [&d, &e];
        let geometry = Geometry::new(&parts);
        let tags: BTreeSet<&str> = ["d:front", "e:flat"].into_iter().collect();
        let theta = 0.22_f64;
        assert!(r * (1.0 - (theta / 2.0).cos()) > MID_NODE_SAG.length().value());
        let (a, b) = ([r, 0.0, 0.0], [r * theta.cos(), r * theta.sin(), 0.0]);
        let got = geometry.mid(a, b, &tags).expect("a mid-edge node");
        assert_eq!(got, [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0), "{got:?}");
    }

    /// The chords of `brep`'s faces of `tags`, each at `chord`.
    fn at(brep: &Brep, tags: &[&str], chord: f64) -> BTreeMap<FaceId, DistTol> {
        faces_of(brep)
            .into_iter()
            .filter(|&f| {
                brep.face(f)
                    .tag
                    .as_deref()
                    .is_some_and(|t| tags.contains(&t))
            })
            .map(|f| (f, DistTol::new(mm(chord))))
            .collect()
    }

    /// Given the half disc's two faces as two parts meshed at a chord of 0.002 mm (`d:front`, `e:flat`), and a third
    /// part's face `f:coarse` at 0.05 mm that the edge does not touch; when the mid-edge node of a short edge along
    /// the arc from angle 0 to 0.22 rad is placed (tags of the first two parts, both ends on the arc of `d:front`; its
    /// sag 5 (1 - cos 0.11) = 3.0e-2 mm, over twice 0.002 and within twice 0.05); then it is the edge's straight
    /// midpoint: the bound is twice the smallest chord of the edge's own faces, so a coarse face elsewhere does not
    /// loosen it (the user's "Per-edge bound", 2026-12-16, #3363).
    /// oracle: closed-form the chord's midpoint ((r + r cos t) / 2, r sin t / 2, 0)
    #[test]
    fn across_parts_the_bound_is_twice_the_smallest_chord_of_the_edges_own_faces() {
        let r = 5.0;
        let (d, e, f) = (
            half_disc(r, Some("d:front"), None),
            half_disc(r, None, Some("e:flat")),
            half_disc(r, Some("f:coarse"), None),
        );
        let parts = [&d, &e, &f];
        let chords = FaceChords {
            default: DistTol::new(mm(0.002)),
            faces: vec![
                at(&d, &["d:front"], 0.002),
                at(&e, &["e:flat"], 0.002),
                at(&f, &["f:coarse"], 0.05),
            ],
        };
        assert!(chords.faces.iter().all(|c| c.len() == 1), "{chords:?}");
        let geometry = Geometry::new_at(&parts, &chords);
        let tags: BTreeSet<&str> = ["d:front", "e:flat"].into_iter().collect();
        let theta = 0.22_f64;
        let sag = r * (1.0 - (theta / 2.0).cos());
        assert!(sag > 2.0 * 0.002 && sag < 2.0 * 0.05, "{sag}");
        let (a, b) = ([r, 0.0, 0.0], [r * theta.cos(), r * theta.sin(), 0.0]);
        let got = geometry.mid(a, b, &tags).expect("a mid-edge node");
        assert_eq!(got, [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0), "{got:?}");
        // and with the third part at 0.002 too, the same edge keeps its midpoint, as before
        let fine = FaceChords::uniform(DistTol::new(mm(0.002)));
        let got = Geometry::new_at(&parts, &fine)
            .mid(a, b, &tags)
            .expect("a mid-edge node");
        assert_eq!(got, [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0), "{got:?}");
    }

    use rumi_parts::{
        Barrel, BoreStep, CapFace, CappedDisc, Frame, PartSpec, Profile, Ring, axis_frame,
    };
    use rumi_validate::{BrepChecks, Check, Validate};

    fn at_z(z: f64) -> Frame {
        Frame {
            origin: p(0.0, 0.0, z),
            ..axis_frame()
        }
    }

    fn mm(v: f64) -> Length {
        Length::new(v)
    }

    fn sag(r: f64, a: f64) -> f64 {
        r - (r * r - a * a).sqrt()
    }

    /// A face's distance from its closed form, in mm, for a point `x`.
    type Off = Box<dyn Fn(V) -> f64>;

    fn sphere(centre_z: f64, r: f64) -> Off {
        Box::new(move |x: V| (dist(x, [0.0, 0.0, centre_z]) - r).abs())
    }

    fn cylinder(r: f64) -> Off {
        Box::new(move |x: V| (x[0].hypot(x[1]) - r).abs())
    }

    fn plane(z: f64) -> Off {
        Box::new(move |x: V| (x[2] - z).abs())
    }

    /// The triplet's lens 1 (`fixtures/step/triplet.py`, `LENSES[0]`) on the seat of the barrel's first cell, as
    /// `tests/bonded.rs` has them, and every face's closed form by tag.
    fn lens_on_seat() -> (Vec<PartSpec>, Vec<(&'static str, Off)>) {
        let (zb, zt, rim, rf, af, rb) = (-0.091, 4.279, 12.43, 60.0, 11.0, 40.0);
        let (z0, ceil, seat) = (-1.914, 6.0, zb + sag(rf, af));
        let (hole, bore) = ((af + rim) / 2.0, rim + 0.5);
        let lens = CappedDisc {
            name: "lens1".into(),
            frame: at_z(zb),
            radius: mm(rim),
            thickness: mm(zt - zb),
            front: CapFace {
                profile: Profile::Sphere { radius: mm(rf) },
                cap_radius: Some(mm(af)),
            },
            back: CapFace {
                profile: Profile::Sphere { radius: mm(-rb) },
                cap_radius: None,
            },
            front_tag: Some("opt:0".into()),
            back_tag: Some("opt:1".into()),
        };
        let barrel = Barrel {
            name: "barrel".into(),
            frame: at_z(z0),
            outer_radius: mm(14.5),
            bore: vec![
                BoreStep {
                    radius: mm(hole),
                    length: mm(seat - z0),
                },
                BoreStep {
                    radius: mm(bore),
                    length: mm(ceil - seat),
                },
            ],
        };
        let faces: Vec<(&'static str, Off)> = vec![
            ("opt:0", sphere(zb + rf, rf)),
            ("opt:1", sphere(zt - rb, rb)),
            ("lens1:rim", cylinder(rim)),
            ("lens1:seat0", plane(seat)),
            ("barrel:outer", cylinder(14.5)),
            ("barrel:end0", plane(z0)),
            ("barrel:end1", plane(ceil)),
            ("barrel:bore0", cylinder(hole)),
            ("barrel:bore1", cylinder(bore)),
            ("barrel:seat0", plane(seat)),
        ];
        (
            vec![PartSpec::CappedDisc(lens), PartSpec::Barrel(barrel)],
            faces,
        )
    }

    /// A retainer of radii 9 and 12 mm, 2.5 mm long, on the end of a spacer of the same section, and every exposed
    /// face's closed form by tag.
    fn retainer_on_spacer() -> (Vec<PartSpec>, Vec<(&'static str, Off)>) {
        let ring = |name: &str, z: f64| Ring {
            name: name.into(),
            frame: at_z(z),
            inner_radius: mm(9.0),
            outer_radius: mm(12.0),
            length: mm(2.5),
        };
        let faces: Vec<(&'static str, Off)> = vec![
            ("spacer:inner", cylinder(9.0)),
            ("spacer:outer", cylinder(12.0)),
            ("spacer:end0", plane(0.0)),
            ("retainer:inner", cylinder(9.0)),
            ("retainer:outer", cylinder(12.0)),
            ("retainer:end1", plane(5.0)),
        ];
        (
            vec![
                PartSpec::Spacer(ring("spacer", 0.0)),
                PartSpec::Retainer(ring("retainer", 2.5)),
            ],
            faces,
        )
    }

    /// Given the triplet's lens 1 on its barrel seat, and a retainer on a spacer, each meshed bonded at 1 mm
    /// (`crate::mesh_parts`); when the Tet4 mesh is promoted with both parts ([`promote_bonded`]); then every mesh
    /// checker passes (the Jacobian check of `promote` passed first), every mid-edge node of a boundary triangle is
    /// on the closed form of its tag's face within `ON_SURFACE_MM` (a node on an edge where two parts meet is on
    /// both parts' faces: the rim circle of the lens on the barrel's seat plane and the lens's rim cylinder, the
    /// barrel's hole circle on its bore and the lens's seat), and every mid-edge node is equidistant from its
    /// edge's corners within `MID_EQUIDISTANT_MM`, or within `MID_ON_CURVE_EQUIDISTANT_MM` on an edge of two or
    /// more tags (a node on a curve, where `nearest_on_curve` settles on a flat distance minimum). Some edges carry
    /// tags of both parts and their mid nodes left the straight midpoint (the rule across parts is exercised).
    /// oracle: closed forms `|x - c| = R` of a sphere, `x^2 + y^2 = r^2` of a cylinder about `z`, `z = c` of a
    /// plane; property `rumi-validate` checkers
    #[test]
    fn bonded_parts_promote_with_their_mid_edge_nodes_on_both_parts_faces() {
        use crate::tolerances::{MID_EQUIDISTANT_MM, MID_ON_CURVE_EQUIDISTANT_MM, ON_SURFACE_MM};
        for (name, (specs, faces)) in [
            ("lens 1 on the barrel's seat", lens_on_seat()),
            ("retainer on spacer", retainer_on_spacer()),
        ] {
            let parts: Vec<Part> = specs
                .iter()
                .map(|s| s.build(BrepChecks).expect("the part builds"))
                .collect();
            let linear = crate::mesh_parts(&parts, mm(1.0)).expect("the parts mesh bonded");
            let breps: Vec<&Brep> = parts.iter().map(|p| &p.brep).collect();
            let m = promote_bonded(&linear, &breps).expect("the bonded mesh promotes");
            let report = m.validate();
            assert!(report.is_pass(), "{name}: {report}");
            for check in Check::ALL {
                assert!(report.ran().contains(&check), "{name}: {check} did not run");
            }
            assert_eq!(m.tets, linear.tets);
            assert_eq!(m.boundary, linear.boundary);
            let tags: BTreeSet<&str> = m.boundary.keys().map(String::as_str).collect();
            assert_eq!(
                tags,
                faces.iter().map(|f| f.0).collect::<BTreeSet<_>>(),
                "{name}: boundary tags"
            );

            let mut worst = 0.0_f64;
            for (tag, off) in &faces {
                for id in m.boundary_mids[*tag].iter().flatten() {
                    let d = off(xyz(m.nodes[*id]));
                    worst = worst.max(d);
                    assert!(
                        d <= ON_SURFACE_MM,
                        "{name} {tag}: mid-edge node {id} is {d} mm off"
                    );
                }
            }
            let mut on_tags: BTreeMap<(usize, usize), BTreeSet<&str>> = BTreeMap::new();
            for (tag, tris) in &m.boundary {
                for t in tris {
                    for [a, b] in TRI_EDGES {
                        on_tags.entry(key(t[a], t[b])).or_default().insert(tag);
                    }
                }
            }
            // A node on a curve (an edge with two tags) is placed by distance on a flat minimum
            // (`MID_ON_CURVE_EQUIDISTANT_MM`); every other one is a midpoint or a face's nearest point.
            let (mut uneven, mut uneven_curve) = (0.0_f64, 0.0_f64);
            for (t, mids) in m.tets.iter().zip(&m.tet_mids) {
                for (k, [a, b]) in TET_EDGES.into_iter().enumerate() {
                    let x = xyz(m.nodes[mids[k]]);
                    let d = (dist(x, xyz(m.nodes[t[a]])) - dist(x, xyz(m.nodes[t[b]]))).abs();
                    let on_curve = on_tags.get(&key(t[a], t[b])).is_some_and(|s| s.len() >= 2);
                    let bound = if on_curve {
                        uneven_curve = uneven_curve.max(d);
                        MID_ON_CURVE_EQUIDISTANT_MM
                    } else {
                        uneven = uneven.max(d);
                        MID_EQUIDISTANT_MM
                    };
                    assert!(
                        d <= bound,
                        "{name}: mid-edge node {} of edge {:?} on {:?} is {d} mm nearer one corner",
                        mids[k],
                        (t[a], t[b]),
                        on_tags.get(&key(t[a], t[b]))
                    );
                }
            }

            // The edges where the two parts meet: boundary edges with a tag of each part.
            let owner: BTreeMap<&str, usize> = parts
                .iter()
                .enumerate()
                .flat_map(|(k, p)| p.tags().into_iter().map(move |t| (t, k)))
                .collect();
            let mut edge_parts: BTreeMap<(usize, usize), BTreeSet<usize>> = BTreeMap::new();
            let mut edge_mid: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            for (tag, tris) in &m.boundary {
                for (t, mids) in tris.iter().zip(&m.boundary_mids[tag]) {
                    for (k, [a, b]) in TRI_EDGES.into_iter().enumerate() {
                        edge_parts
                            .entry(key(t[a], t[b]))
                            .or_default()
                            .insert(owner[tag.as_str()]);
                        edge_mid.insert(key(t[a], t[b]), mids[k]);
                    }
                }
            }
            let across: Vec<(usize, usize)> = edge_parts
                .iter()
                .filter(|(_, p)| p.len() == 2)
                .map(|(e, _)| *e)
                .collect();
            let moved = across
                .iter()
                .filter(|e| {
                    let (a, b) = (xyz(m.nodes[e.0]), xyz(m.nodes[e.1]));
                    let straight = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
                    xyz(m.nodes[edge_mid[*e]]) != straight
                })
                .count();
            assert!(
                moved > 0,
                "{name}: no edge across the parts left its midpoint"
            );
            println!(
                "{name} Tet10 1 mm: {} corner nodes, {} nodes, {} edges across the parts ({moved} off their midpoint), \
                 worst {worst:e} mm off a face, worst {uneven:e} mm uneven ({uneven_curve:e} on a curve)",
                linear.nodes.len(),
                m.nodes.len(),
                across.len()
            );
        }
    }

    /// `fixtures/step/triplet.py`'s `LENSES`: rim radius, `z` of the front and back vertices, the front's radius of
    /// curvature and cap radius, the back's radius of curvature, in mm.
    const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
        (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
        (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
        (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
    ];

    /// The triplet from parameters as `tests/bonded.rs` builds it: the barrel (`BARREL_Z` -1.914 to 19.5 mm, outer
    /// 14.5, `CEIL1` 6, `CEIL2` 12.5, `CLEARANCE` 0.5; per lens a hole of radius (cap radius + rim) / 2 up to its
    /// seat, then the rim plus the clearance up to the next ceiling) and each lens a capped disc on its shoulder, caps
    /// `opt:<2 k>` and `opt:<2 k + 1>`. Also the circles where the parts meet, as (radius, z): per lens its rim
    /// on its seat plane and the barrel's hole on the same plane.
    fn triplet() -> (Vec<PartSpec>, Vec<(f64, f64)>) {
        let (z0, z1, ceil1, ceil2, clearance) = (-1.914, 19.5, 6.0, 12.5, 0.5);
        let seat = |k: usize| LENSES[k].1 + sag(LENSES[k].3, LENSES[k].4);
        let hole = |k: usize| (LENSES[k].4 + LENSES[k].0) / 2.0;
        let bore = |k: usize| LENSES[k].0 + clearance;
        let steps = [
            (hole(0), z0, seat(0)),
            (bore(0), seat(0), ceil1),
            (hole(1), ceil1, seat(1)),
            (bore(1), seat(1), ceil2),
            (hole(2), ceil2, seat(2)),
            (bore(2), seat(2), z1),
        ];
        let mut specs = vec![PartSpec::Barrel(Barrel {
            name: "barrel".into(),
            frame: at_z(z0),
            outer_radius: mm(14.5),
            bore: steps
                .iter()
                .map(|&(r, a, b)| BoreStep {
                    radius: mm(r),
                    length: mm(b - a),
                })
                .collect(),
        })];
        let mut circles = Vec::new();
        for (k, &(rim, zb, zt, rb, ab, rt)) in LENSES.iter().enumerate() {
            specs.push(PartSpec::CappedDisc(CappedDisc {
                name: format!("lens{}", k + 1),
                frame: at_z(zb),
                radius: mm(rim),
                thickness: mm(zt - zb),
                front: CapFace {
                    profile: Profile::Sphere { radius: mm(rb) },
                    cap_radius: Some(mm(ab)),
                },
                back: CapFace {
                    profile: Profile::Sphere { radius: mm(-rt) },
                    cap_radius: None,
                },
                front_tag: Some(format!("opt:{}", 2 * k)),
                back_tag: Some(format!("opt:{}", 2 * k + 1)),
            }));
            circles.push((rim, seat(k)));
            circles.push((hole(k), seat(k)));
        }
        (specs, circles)
    }

    /// Given the triplet from parameters (`triplet`) meshed bonded at 1 mm; when promoted with its four parts
    /// ([`promote_bonded`]); then every mesh checker passes (`det J` positive at the nine points first), every
    /// mid-edge node of an `opt:` face is on its sphere and of a lens's rim on its cylinder within `ON_SURFACE_MM`,
    /// and every edge where two parts meet has its mid-edge node off the straight midpoint and on one of the circles
    /// where a lens's seat meets the barrel within `ON_SURFACE_MM`.
    /// oracle: closed forms `|x - c| = R` of a sphere, `x^2 + y^2 = r^2` of a cylinder, a circle `(r, z)` about the
    /// axis; property `rumi-validate` checkers
    #[test]
    fn the_triplet_from_parameters_promotes_bonded() {
        use crate::tolerances::ON_SURFACE_MM;
        let (specs, circles) = triplet();
        let parts: Vec<Part> = specs
            .iter()
            .map(|s| s.build(BrepChecks).expect("the part builds"))
            .collect();
        let linear = crate::mesh_parts(&parts, mm(1.0)).expect("the triplet meshes bonded");
        let breps: Vec<&Brep> = parts.iter().map(|p| &p.brep).collect();
        let m = promote_bonded(&linear, &breps).expect("the triplet promotes");
        let report = m.validate();
        assert!(report.is_pass(), "{report}");
        for check in Check::ALL {
            assert!(report.ran().contains(&check), "{check} did not run");
        }
        let mut worst = 0.0_f64;
        for (k, &(rim, zb, zt, rb, _, rt)) in LENSES.iter().enumerate() {
            let faces: [(String, Off); 3] = [
                (format!("opt:{}", 2 * k), sphere(zb + rb, rb)),
                (format!("opt:{}", 2 * k + 1), sphere(zt - rt, rt)),
                (format!("lens{}:rim", k + 1), cylinder(rim)),
            ];
            for (tag, off) in &faces {
                for id in m.boundary_mids[tag].iter().flatten() {
                    let d = off(xyz(m.nodes[*id]));
                    worst = worst.max(d);
                    assert!(
                        d <= ON_SURFACE_MM,
                        "{tag}: mid-edge node {id} is {d} mm off"
                    );
                }
            }
        }
        let owner: BTreeMap<&str, usize> = parts
            .iter()
            .enumerate()
            .flat_map(|(k, p)| p.tags().into_iter().map(move |t| (t, k)))
            .collect();
        let mut edge_parts: BTreeMap<(usize, usize), (BTreeSet<usize>, usize)> = BTreeMap::new();
        for (tag, tris) in &m.boundary {
            for (t, mids) in tris.iter().zip(&m.boundary_mids[tag]) {
                for (k, [a, b]) in TRI_EDGES.into_iter().enumerate() {
                    let e = edge_parts.entry(key(t[a], t[b])).or_default();
                    e.0.insert(owner[tag.as_str()]);
                    e.1 = mids[k];
                }
            }
        }
        let mut across = 0;
        let mut worst_circle = 0.0_f64;
        for (&(a, b), (owners, mid)) in &edge_parts {
            if owners.len() < 2 {
                continue;
            }
            across += 1;
            let (pa, pb, x) = (xyz(m.nodes[a]), xyz(m.nodes[b]), xyz(m.nodes[*mid]));
            assert_ne!(
                x,
                [0, 1, 2].map(|i| (pa[i] + pb[i]) / 2.0),
                "edge {a}-{b} kept its midpoint"
            );
            let d = circles
                .iter()
                .map(|&(r, z)| (x[0].hypot(x[1]) - r).hypot(x[2] - z))
                .fold(f64::INFINITY, f64::min);
            worst_circle = worst_circle.max(d);
            assert!(
                d <= ON_SURFACE_MM,
                "edge {a}-{b}: mid-edge node {mid} is {d} mm off every circle"
            );
        }
        assert!(across > 0, "no edge where two parts meet");
        println!(
            "triplet from parameters Tet10 1 mm: {} corner nodes, {} nodes, {} tets, {across} edges across parts \
             (worst {worst_circle:e} mm off its circle), worst {worst:e} mm off an opt: face or rim",
            linear.nodes.len(),
            m.nodes.len(),
            m.tets.len()
        );
    }

    /// Given a Tet10 mesh, or a Tet4 mesh with a boundary tag no part has; when promoted; then `Failed` `tet10`.
    /// oracle: spec E4-18 (Errors of `promote`)
    #[test]
    fn a_mesh_promote_cannot_place_is_failed() {
        let mesh = VolumeMesh {
            nodes: vec![p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)],
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["r".into()],
            boundary: [(
                "nowhere".to_string(),
                vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
            )]
            .into(),
            ..Default::default()
        };
        match promote(&mesh, &[]) {
            Err(Error::Failed {
                what: "tet10",
                detail,
            }) => assert!(detail.contains("nowhere"), "{detail}"),
            other => panic!("expected tet10, got {other:?}"),
        }
        let mut twice = mesh.clone();
        twice.tet_mids = vec![[0; 6]];
        match promote(&twice, &[]) {
            Err(Error::Failed {
                what: "tet10",
                detail,
            }) => assert!(detail.contains("already"), "{detail}"),
            other => panic!("expected tet10, got {other:?}"),
        }
    }
}
