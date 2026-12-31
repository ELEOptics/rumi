//! Where a mesh lies off the part it was made from (ADR-0101).
//!
//! Gmsh puts its nodes on the part and joins them with straight edges, or in a Tet10 with one bend. An element that spans
//! much of the turn of a small round face cuts the turn off, and nothing in the mesh itself shows it. So the boundary is
//! measured against the surfaces `rumi-step` reads from the same STEP file.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::f64::consts::SQRT_2;
use std::thread::JoinHandle;

use rumi_brep::{Brep, NoChecker, VertexId};
use rumi_core::tolerance::{
    COINCIDENT, IMPORT_BOOLEAN, IMPORT_HEAL, INVERT_COSINE, MESH_CHORD, MESH_OFF_RADIUS,
};
use rumi_core::units::Vector3;
use rumi_core::{Length, Param, Point3};
use rumi_mesh::VolumeMesh;
use rumi_nurbs::{Analytic, Surface};
use rumi_step::StepModel;

use crate::GmshSettings;

type V = [f64; 3];
type Uv = (Param, Param);

/// The points of a freeform surface an inversion can start from, to a knot span each way. Fewer make a face of very many spans quicker, but
/// then a search on a face folded back on itself can start, and end, on the wrong fold. A count, not a tolerance.
const STARTS: usize = 8;

/// The most faces a warning names one by one. A count, not a tolerance.
const NAMED: usize = 3;

/// The [`crate::GmshSettings::elements_per_turn`] a warning names. With it none of the 23 meshes of ADR-0101 that Gmsh could make lay far
/// off its part. A count, not a tolerance.
const PER_TURN: u32 = 12;

/// The part a mesh is made from, read on a thread of its own: Gmsh works meanwhile, so the wait hardly grows, and a reader
/// that panics does not take the mesh with it.
pub(crate) struct Part(JoinHandle<Result<StepModel, rumi_step::Error>>);

impl Part {
    /// Starts to read the STEP file `step`.
    pub(crate) fn read(step: Vec<u8>) -> Self {
        // Not checked: the comparison reads surfaces and vertices, and a fault in how the edges join would take it away.
        Self(std::thread::spawn(move || {
            rumi_step::read(&step, IMPORT_BOOLEAN, NoChecker)
        }))
    }

    /// What `mesh`, made from this part, is warned of: that it lies far off some round faces (farther than `MESH_OFF_RADIUS`
    /// of their radius), with the worst of them, the place and the element size that follows them; and what was not
    /// compared, because `rumi-step` does not read it. Empty for a mesh that follows its part.
    ///
    /// A face between two bonded solids is no boundary face, so it is not looked at; nor are those whose tags `between` names, which
    /// a mesh that joins its solids by ties lists. The advice depends on the `settings` and the `size` the mesh was made with.
    pub(crate) fn warnings_at(
        self,
        size: Length,
        mesh: &VolumeMesh,
        between: &[&str],
        settings: &GmshSettings,
    ) -> Vec<String> {
        let unread = match self.0.join() {
            Ok(Ok(model)) => {
                let faces = model.solids.iter().flat_map(|s| faces(&s.brep));
                let faces: Vec<_> = faces.collect();
                return compared_at(size, &faces, mesh, between, settings);
            }
            Ok(Err(e)) => format!("rumi cannot read the STEP file ({e})"),
            Err(_) => "rumi failed while it read the STEP file".to_string(),
        };
        vec![format!(
            "the mesh was not compared with the part, because {unread}. Where a round face matters, use an element size of at \
             most half its radius"
        )]
    }

    /// [`Self::warnings_at`] a size so small that the smallest size it gives by default is in no one's way.
    #[cfg(test)]
    fn warnings(self, mesh: &VolumeMesh, between: &[&str], settings: &GmshSettings) -> Vec<String> {
        self.warnings_at(Length::new(0.0), mesh, between, settings)
    }
}

/// [`Part::warnings`] of a part with these `faces`.
#[cfg(test)]
fn compared(
    faces: &[PartFace],
    mesh: &VolumeMesh,
    between: &[&str],
    settings: &GmshSettings,
) -> Vec<String> {
    compared_at(Length::new(0.0), faces, mesh, between, settings)
}

/// [`Part::warnings_at`] of a part with these `faces`.
fn compared_at(
    size: Length,
    faces: &[PartFace],
    mesh: &VolumeMesh,
    between: &[&str],
    settings: &GmshSettings,
) -> Vec<String> {
    let mesh_faces: Vec<MeshFace> = (mesh.face_tags().into_iter())
        .filter(|tag| !between.contains(tag))
        .map(|tag| MeshFace::new(faces, mesh, tag))
        .collect();
    // The faces of the part that have a face of the mesh for sure: one that lies on no other.
    let taken = mesh_faces.iter().filter_map(|m| match m.on[..] {
        [only] => Some(only),
        _ => None,
    });
    let taken: BTreeSet<usize> = taken.collect();
    let (mut far, mut unknown) = (Vec::new(), Vec::new());
    for face in &mesh_faces {
        let tag = face.tag;
        let Some(points) = far_points(faces, mesh, face, &taken) else {
            unknown.push(tag);
            continue;
        };
        let worst = points.iter().max_by(|a, b| a.off.total_cmp(&b.off));
        if let Some(&worst) = worst {
            let tightest = points
                .iter()
                .map(|p| p.radius)
                .fold(f64::INFINITY, f64::min);
            far.push(FarFace {
                tag,
                worst,
                tightest,
            });
        }
    }
    let of = mesh_faces.len();
    let all_tets = mesh.hexes.is_empty() && mesh.wedges.is_empty();
    let mut texts: Vec<String> =
        (far_text(&far, of, all_tets, size, settings).into_iter()).collect();
    if !unknown.is_empty() {
        let named: Vec<String> = unknown
            .iter()
            .take(NAMED)
            .map(|t| format!("{t:?}"))
            .collect();
        let more = match unknown.len().saturating_sub(NAMED) {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        texts.push(format!(
            "{} of the mesh's {of} faces were not compared with the part, because they lie on no face that rumi reads from \
             the STEP file: {}{more}",
            unknown.len(),
            named.join(", "),
        ));
    }
    texts
}

/// The text of the faces a mesh lies `far` off, `of` as many as were looked at; `None` when there are none. Only for a mesh of `all_tets` does
/// it name the in-house mesher, which takes no `hex_solids`. A caller with `hex_solids` sees that text too, on stderr, before its solids are
/// replaced, so it says so. It names no setting that the mesh was made with already, and a smallest size that stands in the way: one to leave out,
/// or, where the default at the mesh's size `made_at` would stand in the way too, one to make smaller.
fn far_text(
    far: &[FarFace],
    of: usize,
    all_tets: bool,
    made_at: Length,
    settings: &GmshSettings,
) -> Option<String> {
    let first = (far.iter()).max_by(|a, b| a.worst.off.total_cmp(&b.worst.off))?;
    let tightest = far.iter().map(|f| f.tightest).fold(f64::INFINITY, f64::min);
    // Half the radius, not the radius that `MESH_OFF_RADIUS` allows: Gmsh overshoots its size (ADR-0101).
    let (size, all) = (mm(first.tightest / 2.0), mm(tightest / 2.0));
    let default = made_at.value() / GmshSettings::SIZE_OVER_LEAST;
    let held = (settings.min_size).map_or(default, Length::value) > tightest / 2.0;
    let least = if !held {
        String::new()
    } else if default > tightest / 2.0 {
        format!(
            "with a min_size_mm of {all} mm or less, because a larger one, or size_mm / {} when it is left out, keeps the elements \
             too large there, and ",
            GmshSettings::SIZE_OVER_LEAST
        )
    } else {
        "without min_size_mm, which keeps the elements too large there, and ".to_string()
    };
    let turns = if !held && settings.elements_per_turn.is_some_and(|n| n >= PER_TURN) {
        String::new()
    } else {
        format!(
            "with elements_per_turn {PER_TURN} (Gmsh then refines the round faces only, but it fails on some parts) or "
        )
    };
    let size = if size == all {
        format!("{size} mm or less")
    } else {
        format!("{size} mm or less to follow that face, {all} mm or less to follow all of them")
    };
    let in_house = if all_tets {
        ", or, without hex_solids, with the in-house mesher"
    } else {
        ""
    };
    let Sample { off, radius, at } = first.worst;
    Some(format!(
        "the mesh lies far off the part on {} of its {of} faces: its elements are too large for the radius there. \
         The worst is {:?}, {} mm off at a radius of {} mm, near ({:.3}, {:.3}, {:.3}) mm. The mesh has another shape there than \
         the part, which changes mass, stiffness and stress. Mesh again {least}{turns}with an element size of {size}{in_house}; or \
         check that the results you need do not depend on these faces",
        far.len(),
        first.tag,
        mm(off),
        mm(radius),
        at[0],
        at[1],
        at[2],
    ))
}

/// `x` mm to two significant digits, and to a whole number from 100 mm.
fn mm(x: f64) -> String {
    let digits = (1.0 - x.log10().floor()).clamp(0.0, 9.0);
    format!("{x:.*}", digits as usize)
}

/// A face the mesh lies far off.
struct FarFace<'m> {
    tag: &'m str,
    /// The point farthest off.
    worst: Sample,
    /// The smallest radius among the points that are far off, mm.
    tightest: f64,
}

/// A point of the mesh that is far off the part.
#[derive(Clone, Copy)]
struct Sample {
    at: V,
    /// Its distance from the part, mm.
    off: f64,
    /// The part's radius there ([`PartFace::radius`]), mm.
    radius: f64,
}

/// A face of the mesh.
struct MeshFace<'m> {
    tag: &'m str,
    /// Its corner nodes.
    nodes: Vec<V>,
    /// The faces of the part that all of them lie on, as places in the list of faces.
    on: Vec<usize>,
}

impl<'m> MeshFace<'m> {
    fn new(faces: &[PartFace], mesh: &VolumeMesh, tag: &'m str) -> Self {
        let mut nodes: Vec<usize> = triangles(mesh, tag).concat();
        nodes.extend(quads(mesh, tag).iter().flatten());
        nodes.sort_unstable();
        nodes.dedup();
        let nodes: Vec<V> = nodes.into_iter().map(|n| xyz(mesh.nodes[n])).collect();
        let on = (0..faces.len())
            .filter(|&i| faces[i].holds(&nodes))
            .collect();
        Self { tag, nodes, on }
    }
}

/// The points of a face of the mesh that lie far off the face of the part it was made on; `None` when it lies on no face that rumi
/// reads.
///
/// Where it lies on several, it is the one with the most vertices, all of them among its nodes ([`PartFace::outline`]), if that one is
/// not `taken` by another face of the mesh; and then the one its triangles are closest to. The distance alone can't say: a groove the
/// elements span has all its nodes on its rim, so its triangles lie in the flat face it is cut into. Nor can the vertices alone:
/// the flat face that closes a groove can have the same nodes.
fn far_points(
    faces: &[PartFace],
    mesh: &VolumeMesh,
    face: &MeshFace,
    taken: &BTreeSet<usize>,
) -> Option<Vec<Sample>> {
    if let [only] = face.on[..]
        && faces[only].is_plane()
    {
        return Some(Vec::new());
    }
    let points = between_nodes(mesh, face.tag);
    let vertices = |i: usize| {
        if taken.contains(&i) {
            0
        } else {
            faces[i].outline(&face.nodes)
        }
    };
    (face.on.iter())
        .map(|&i| (Reverse(vertices(i)), faces[i].measure(&points)))
        .min_by(|(a, x), (b, y)| a.cmp(b).then(x.largest.total_cmp(&y.largest)))
        .map(|(_, measured)| measured.far)
}

fn triangles<'m>(mesh: &'m VolumeMesh, tag: &str) -> &'m [[usize; 3]] {
    mesh.boundary.get(tag).map_or(&[], Vec::as_slice)
}

fn quads<'m>(mesh: &'m VolumeMesh, tag: &str) -> &'m [[usize; 4]] {
    mesh.boundary_quads.get(tag).map_or(&[], Vec::as_slice)
}

/// The points of the triangles and quads of `tag` that can lie farthest off the surface their nodes are on: the middle of each edge
/// and the centroid. A Tri6 has a node in the middle of each edge, so also the two points where an edge bent along a circle
/// lies farthest off it: at 1/sqrt(2) of the way from its middle to each end.
fn between_nodes(mesh: &VolumeMesh, tag: &str) -> Vec<V> {
    let at = |n: usize| xyz(mesh.nodes[n]);
    let sum = |terms: &[(f64, V)]| -> V {
        std::array::from_fn(|k| terms.iter().map(|(w, p)| w * p[k]).sum())
    };
    const EDGES: [(usize, usize); 3] = [(0, 1), (1, 2), (2, 0)];
    let mids = mesh.boundary_mids.get(tag);
    let mut points = Vec::new();
    for (i, corners) in triangles(mesh, tag).iter().enumerate() {
        let c = corners.map(at);
        match mids.map(|m| m[i].map(at)) {
            None => {
                points.extend(EDGES.map(|(a, b)| sum(&[(0.5, c[a]), (0.5, c[b])])));
                points.push(sum(&c.map(|p| (1.0 / 3.0, p))));
            }
            // The quadratic shape functions at those points.
            Some(m) => {
                let (near, far) = ((1.0 + SQRT_2) / 4.0, (1.0 - SQRT_2) / 4.0);
                for ((a, b), m) in EDGES.into_iter().zip(m) {
                    points.push(m);
                    points.push(sum(&[(near, c[a]), (0.5, m), (far, c[b])]));
                    points.push(sum(&[(far, c[a]), (0.5, m), (near, c[b])]));
                }
                let (corner, mid) = (-1.0 / 9.0, 4.0 / 9.0);
                points.push(sum(&[
                    (corner, c[0]),
                    (corner, c[1]),
                    (corner, c[2]),
                    (mid, m[0]),
                    (mid, m[1]),
                    (mid, m[2]),
                ]));
            }
        }
    }
    for corners in quads(mesh, tag) {
        let c = corners.map(at);
        points.extend((0..4).map(|i| sum(&[(0.5, c[i]), (0.5, c[(i + 1) % 4])])));
        points.push(sum(&c.map(|p| (0.25, p))));
    }
    points
}

/// The faces of `brep`, without those whose surface does not evaluate.
fn faces(brep: &Brep) -> Vec<PartFace<'_>> {
    (brep.solid_ids())
        .flat_map(|id| &brep.solid(id).shells)
        .flat_map(|shell| &brep.shell(*shell).faces)
        .filter_map(|face| {
            let face = brep.face(*face);
            let trims = face.loops.iter().flat_map(|l| &brep.loop_(*l).trims);
            let ends: BTreeSet<VertexId> = trims.flat_map(|t| brep.trim(*t).vertices).collect();
            let vertices = ends.into_iter().map(|v| xyz(brep.vertex(v).point));
            PartFace::new(brep.surface(face.surface), vertices.collect())
        })
        .collect()
}

/// A face of the part, as its surface within that surface's parameter box. Of its loops only the vertices are looked at: another
/// face on the same surface is as good to measure against.
struct PartFace<'a> {
    surface: &'a Surface,
    /// Where its edges end.
    vertices: Vec<V>,
    /// Points of the surface an inversion can start from. One for an analytic surface, which inverts in closed form.
    starts: Vec<(Uv, V)>,
    /// No point of the surface is farther than this from the nearest start, mm.
    reach: f64,
    /// The largest radius of a surface that runs into a point, mm. The few elements that meet at a cone's tip each turn through
    /// much of a circle at any size, so the radius near the tip would have every cone told.
    widest: Option<f64>,
}

/// The nearest point found on a surface, and how far off it is, mm.
#[derive(Clone, Copy)]
struct Foot {
    uv: Uv,
    at: V,
    off: f64,
}

/// How far the points of a face of the mesh lie off a face of the part.
struct Measured {
    /// The largest distance, mm.
    largest: f64,
    far: Vec<Sample>,
}

impl<'a> PartFace<'a> {
    /// `None` for a surface that does not evaluate.
    fn new(surface: &'a Surface, vertices: Vec<V>) -> Option<Self> {
        let ((u0, u1), (v0, v1)) = surface.domains();
        let start = |u, v| Some(((u, v), xyz(surface.evaluate(u, v).ok()?)));
        let analytic = surface.analytic().is_some();
        let (us, vs) = if analytic {
            (vec![u0], vec![v0])
        } else {
            let (us, vs) = surface.spans();
            (divided(&us, u0, u1), divided(&vs, v0, v1))
        };
        let starts: Vec<(Uv, V)> = (us.iter())
            .flat_map(|&u| vs.iter().map(move |&v| start(u, v)))
            .collect::<Option<_>>()?;
        // A point in a cell of four starts is within half the cell's arc along u and half along v of one of them, and half an
        // arc is shorter than its chord, unless an eighth of a span turns through more than 3.7 rad.
        let step = |a: usize, b: usize| dist(starts[a].1, starts[b].1);
        let row = vs.len();
        let reach = if analytic {
            f64::INFINITY
        } else {
            (row..starts.len())
                .map(|i| step(i - row, i))
                .fold(0.0, f64::max)
                + (1..starts.len())
                    .filter(|i| i % row != 0)
                    .map(|i| step(i - 1, i))
                    .fold(0.0, f64::max)
        };
        let widest = (!surface.poles().is_empty()).then(|| {
            let middle = Param::new((v0.value() + v1.value()) / 2.0);
            ([v0, middle, v1]
                .map(|v| radius(surface, (u0, v)))
                .into_iter())
            .filter(|r| r.is_finite())
            .fold(0.0, f64::max)
        });
        Some(Self {
            surface,
            vertices,
            starts,
            reach,
            widest,
        })
    }

    fn is_plane(&self) -> bool {
        matches!(self.surface.analytic(), Some(Analytic::Plane { .. }))
    }

    /// The radius a point near `uv` is judged by: the smallest radius of curvature there, or [`Self::widest`].
    fn radius(&self, uv: Uv) -> f64 {
        self.widest.unwrap_or_else(|| radius(self.surface, uv))
    }

    /// Whether a point of the mesh with this foot is far off.
    fn is_far(&self, foot: &Foot) -> bool {
        foot.off > MESH_CHORD.length().value()
            && foot.off > MESH_OFF_RADIUS.ratio().value() * self.radius(foot.uv)
    }

    /// The start nearest `p`, of those that are not at the point `but`.
    fn start(&self, p: V, but: Option<V>) -> Option<Foot> {
        let same = COINCIDENT.length().value();
        (self.starts.iter())
            .filter(|(_, at)| but.is_none_or(|b| dist(b, *at) > same))
            .map(|&(uv, at)| Foot {
                uv,
                at,
                off: dist(p, at),
            })
            .min_by(|a, b| a.off.total_cmp(&b.off))
    }

    /// The foot of `p` that an inversion from `start` finds.
    fn foot_from(&self, p: V, start: Uv) -> Option<Foot> {
        let uv = self.surface.invert(point(p), start).ok()?;
        let at = xyz(self.surface.evaluate(uv.0, uv.1).ok()?);
        Some(Foot {
            uv,
            at,
            off: dist(p, at),
        })
    }

    /// The foot of `p`: the one found from `near`, the foot of a point beside it, when that is `good`; else the nearer of that
    /// and the one found from the nearest start.
    fn foot(&self, p: V, near: Option<Uv>, good: impl Fn(&Foot) -> bool) -> Option<Foot> {
        let quick = near.and_then(|uv| self.foot_from(p, uv));
        if quick.as_ref().is_some_and(good) {
            return quick;
        }
        let start = self.start(p, None)?;
        // No search can leave a point the surface runs into (a cone's tip, a dome's pole): one that fails begins again beside it.
        let found = (self.foot_from(p, start.uv))
            .or_else(|| self.foot_from(p, self.start(p, Some(start.at))?.uv));
        ([quick, found, Some(start)].into_iter().flatten()).min_by(|a, b| a.off.total_cmp(&b.off))
    }

    /// Whether all of `nodes` lie on the surface, within the most the import's healing moves a point.
    fn holds(&self, nodes: &[V]) -> bool {
        let on = IMPORT_HEAL.length().value();
        let near_it = |p: &V| {
            self.start(*p, None)
                .is_some_and(|s| s.off <= self.reach + on)
        };
        if !nodes.first().is_some_and(near_it) {
            return false;
        }
        let mut near = None;
        nodes.iter().all(|&p| {
            let foot = self.foot(p, near, |f| f.off <= on);
            near = foot.map(|f| f.uv);
            foot.is_some_and(|f| f.off <= on)
        })
    }

    /// How many vertices the face has, when each is one of `nodes`; else 0. Gmsh puts a node on every vertex but some where two halves
    /// of a circle meet, so a face of the mesh that lacks one was most likely made on another face, or on a piece of this one.
    fn outline(&self, nodes: &[V]) -> usize {
        let on = IMPORT_HEAL.length().value();
        let met = |v: &V| nodes.iter().any(|n| dist(*v, *n) <= on);
        if self.vertices.iter().all(met) {
            self.vertices.len()
        } else {
            0
        }
    }

    /// How far `points` lie off the surface.
    fn measure(&self, points: &[V]) -> Measured {
        let (mut largest, mut far, mut near) = (0.0_f64, Vec::new(), None);
        for &at in points {
            let Some(foot) = self.foot(at, near, |f| !self.is_far(f)) else {
                continue;
            };
            near = Some(foot.uv);
            largest = largest.max(foot.off);
            if self.is_far(&foot) {
                far.push(Sample {
                    at,
                    off: foot.off,
                    radius: self.radius(foot.uv),
                });
            }
        }
        Measured { largest, far }
    }
}

/// The knots of a direction from `a` to `z`, each span divided into [`STARTS`].
fn divided(knots: &[Param], a: Param, z: Param) -> Vec<Param> {
    let mut ends: Vec<f64> = knots.iter().map(|k| k.value()).collect();
    ends.extend([a.value(), z.value()]);
    ends.sort_by(f64::total_cmp);
    ends.dedup();
    let inside = ends
        .windows(2)
        .flat_map(|w| (0..STARTS).map(move |i| w[0] + (w[1] - w[0]) * i as f64 / STARTS as f64));
    inside.chain([z.value()]).map(Param::new).collect()
}

/// The smallest radius of curvature of `surface` at `uv`, mm: infinite where it is flat or has no normal, which is where
/// its tangents are parallel or one vanishes (the rule of `rumi_brep::query::face_normal`).
fn radius(surface: &Surface, (u, v): Uv) -> f64 {
    let Ok(d) = surface.partials(u, v, 2) else {
        return f64::INFINITY;
    };
    let xyz = |v: &Vector3| [v.x.value(), v.y.value(), v.z.value()];
    let [su, sv, suu, suv, svv] = [1, 2, 3, 4, 5].map(|i| xyz(&d[i]));
    let normal = cross(su, sv);
    let [area, along_u, along_v] = [normal, su, sv].map(|x| dot(x, x).sqrt());
    let none = INVERT_COSINE.ratio().value();
    if area <= none * along_u * along_v || along_u.min(along_v) <= none * along_u.max(along_v) {
        return f64::INFINITY;
    }
    // The two fundamental forms, (E, F, G) and (L, M, N), give the mean curvature H and the Gauss curvature K; the larger
    // principal curvature is |H| + sqrt(H^2 - K).
    let bend = |s: V| dot(s, normal) / area;
    let (e, f, g) = (dot(su, su), dot(su, sv), dot(sv, sv));
    let (l, m, n) = (bend(suu), bend(suv), bend(svv));
    let mean = (e * n - 2.0 * f * m + g * l) / (2.0 * area * area);
    let gauss = (l * n - m * m) / (area * area);
    1.0 / (mean.abs() + (mean * mean - gauss).max(0.0).sqrt())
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

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dist(a: V, b: V) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    dot(d, d).sqrt()
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use rumi_core::tolerance::NURBS_ORACLE;
    use rumi_core::{Length, Point3};
    use rumi_nurbs::{Frame, cylinder_patch, sphere_patch, torus_patch};

    use super::*;

    /// A mesh made without settings.
    const PLAIN: GmshSettings = GmshSettings {
        elements_per_turn: None,
        min_size: None,
        max_nodes: None,
    };

    /// What `mesh` is warned of when it was made from the STEP file `step`.
    fn warnings(step: Vec<u8>, mesh: &VolumeMesh) -> Vec<String> {
        Part::read(step).warnings(mesh, &[], &PLAIN)
    }

    /// The radii and the length of `fixtures/step/ring.step`, mm: a ring about +z from z = 0 (its `ring.py`).
    const OUTER: f64 = 12.0;
    const INNER: f64 = 9.0;
    const LENGTH: f64 = 2.5;

    fn ring_step() -> Vec<u8> {
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/step/ring.step"
        ))
        .unwrap()
    }

    /// The boundary of a ring meshed with `outer` elements round its outer wall and `inner` round its inner one, each a quad
    /// cut in two, and a cap at z = LENGTH whose nodes all lie on the outer rim, so on two faces of the part. With `mids`
    /// the triangles are Tri6, their mid-edge nodes on the wall.
    fn ring(outer: usize, inner: usize, mids: bool) -> VolumeMesh {
        let mut mesh = VolumeMesh::default();
        // The point at `turn` turns round a wall of radius `r`.
        let mut node = |r: f64, turn: f64, z: f64| {
            let (sin, cos) = (2.0 * PI * turn).sin_cos();
            mesh.nodes.push(Point3 {
                x: Length::new(r * cos),
                y: Length::new(r * sin),
                z: Length::new(z),
            });
            mesh.nodes.len() - 1
        };
        for (tag, r, sides) in [("outer", OUTER, outer), ("inner", INNER, inner)] {
            let (mut tris, mut bends) = (Vec::new(), Vec::new());
            let mut rim = Vec::new();
            for i in 0..sides {
                let (a, b) = (i as f64 / sides as f64, (i + 1) as f64 / sides as f64);
                let half = (a + b) / 2.0;
                let [p, q, s, t] = [(a, 0.0), (b, 0.0), (b, LENGTH), (a, LENGTH)]
                    .map(|(turn, z)| node(r, turn, z));
                let [low, end, high, start, middle] = [
                    (half, 0.0),
                    (b, LENGTH / 2.0),
                    (half, LENGTH),
                    (a, LENGTH / 2.0),
                    (half, LENGTH / 2.0),
                ]
                .map(|(turn, z)| node(r, turn, z));
                tris.extend([[p, q, s], [p, s, t]]);
                bends.extend([[low, end, middle], [middle, high, start]]);
                rim.push(t);
            }
            mesh.boundary.insert(tag.into(), tris);
            if mids {
                mesh.boundary_mids.insert(tag.into(), bends);
            } else if tag == "outer" {
                let cap = rim[1..].windows(2).map(|w| [rim[0], w[0], w[1]]);
                mesh.boundary.insert("cap".into(), cap.collect());
            }
        }
        mesh
    }

    /// The frame of the ring's end at height `z`, mm.
    fn frame(z: f64) -> Frame {
        let axis = |x: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(z),
        };
        Frame {
            origin: Point3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(z),
            },
            x_axis: axis(1.0, 0.0),
            z_axis: axis(0.0, 1.0),
        }
    }

    /// A full cylinder of radius `r` from z = 0 to LENGTH as a rational patch, which a circle is exactly.
    fn wall(r: f64) -> Surface {
        let turn = (Param::new(0.0), Param::new(2.0 * PI));
        let height = (Length::new(0.0), Length::new(LENGTH));
        cylinder_patch(&frame(0.0), Length::new(r), turn, height).unwrap()
    }

    /// Given a ring's walls meshed with six elements round one and seven round the other; when they are compared with the part, as
    /// the STEP file's cylinders and as freeform patches of the same shape; then the one of six is told, with its distance off, its
    /// radius and half that radius as the size, and the one of seven is not, nor is a flat cap whose nodes all lie on the
    /// round wall too, also when the cap is a piece of a larger flat face and has a vertex of the wall but none of its own.
    /// oracle: closed-form the middle of a chord that spans the angle t of a circle of radius r lies r (1 - cos(t / 2)) off it:
    /// 0.134 r for six chords round it, 0.099 r for seven
    #[test]
    fn six_elements_round_a_circle_are_told_and_seven_are_not() {
        let across = (Length::new(-OUTER), Length::new(OUTER));
        let end = Surface::plane(&frame(LENGTH), across, across).unwrap();
        let ends = |r: f64| [0.0, LENGTH].map(|z| [r, 0.0, z]).to_vec();
        let patches = [
            (wall(OUTER), ends(OUTER)),
            (wall(INNER), ends(INNER)),
            (end, vec![[OUTER, OUTER, LENGTH]]),
        ];
        assert!(patches[0].0.analytic().is_none());
        let as_patches = |mesh: &VolumeMesh| {
            let faces = patches.each_ref().map(|(s, v)| PartFace::new(s, v.clone()));
            compared(&faces.map(Option::unwrap), mesh, &[], &PLAIN)
        };
        for (sides, tag, off, radius, size) in [
            ((6, 7), "outer", "1.6", "12", "6.0"),
            ((7, 6), "inner", "1.2", "9.0", "4.5"),
        ] {
            let mesh = ring(sides.0, sides.1, false);
            for texts in [warnings(ring_step(), &mesh), as_patches(&mesh)] {
                let [text] = &texts[..] else {
                    panic!("{sides:?}: one text: {texts:?}");
                };
                for part in [
                    "on 1 of its 3 faces".to_string(),
                    format!("{tag:?}, {off} mm off at a radius of {radius} mm"),
                    format!("an element size of {size} mm or less"),
                ] {
                    assert!(text.contains(&part), "{text:?} lacks {part:?}");
                }
            }
        }
        let coarse = ring(7, 7, false);
        assert_eq!(warnings(ring_step(), &coarse), [""; 0]);
        assert_eq!(as_patches(&coarse), [""; 0]);
    }

    /// Given a ring's walls of quads, as hexahedra have them, six round one and seven round the other; when they are compared; then the one of
    /// six is told, with its distance off and what a mesh with hexahedra can be made with, and not the in-house mesher; and when that wall is one
    /// between two solids, nothing is told and it does not count.
    /// oracle: closed-form as for triangles: 0.134 * 12 mm
    #[test]
    fn a_wall_of_quads_is_measured_unless_it_is_between_two_solids() {
        let mut mesh = ring(6, 7, false);
        mesh.boundary.remove("cap");
        for (tag, triangles) in std::mem::take(&mut mesh.boundary) {
            // The two triangles of a quad are [p, q, s] and [p, s, t].
            let quads = triangles
                .chunks(2)
                .map(|t| [t[0][0], t[0][1], t[0][2], t[1][2]]);
            mesh.boundary_quads.insert(tag, quads.collect());
        }
        mesh.hexes.push([0; 8]);
        let texts = Part::read(ring_step()).warnings(&mesh, &[], &PLAIN);
        let [text] = &texts[..] else {
            panic!("one text: {texts:?}");
        };
        for part in [
            "on 1 of its 2 faces",
            "\"outer\", 1.6 mm off at a radius of 12 mm",
            "elements_per_turn 12",
            "an element size of 6.0 mm or less",
        ] {
            assert!(text.contains(part), "{text:?} lacks {part:?}");
        }
        assert!(!text.contains("in-house"), "{text}");
        assert_eq!(
            Part::read(ring_step()).warnings(&mesh, &["outer"], &PLAIN),
            [""; 0]
        );
    }

    /// Given a ring's walls of six elements, of 12 and 9 mm radius, made with settings of Gmsh; when they are compared; then the text names what the
    /// mesh was not made with: with 12 elements to a turn only a size, and with a smallest size above the 4.5 mm that follows both walls
    /// first that it stands in the way; one of 4.4 mm does not.
    /// oracle: property a mesh with those settings has the element size that `min_size` allows
    #[test]
    fn the_advice_is_not_what_the_mesh_was_made_with() {
        let again = |elements_per_turn: Option<u32>, min_size: Option<f64>| {
            let settings = GmshSettings {
                elements_per_turn,
                min_size: min_size.map(Length::new),
                max_nodes: None,
            };
            let texts = Part::read(ring_step()).warnings(&ring(6, 6, false), &[], &settings);
            let (_, rest) = texts[0].split_once("Mesh again ").expect("advice");
            rest.to_string()
        };
        let size = "with an element size of 6.0 mm or less";
        let turns = "with elements_per_turn 12 (";
        let held = "without min_size_mm, which keeps the elements too large there, and with elements_per_turn 12 (";
        for (made_with, start) in [
            ((None, None), turns),
            ((Some(11), Some(4.4)), turns),
            ((Some(12), Some(4.4)), size),
            ((Some(12), Some(4.6)), held),
            ((None, Some(4.6)), held),
        ] {
            let advice = again(made_with.0, made_with.1);
            assert!(advice.starts_with(start), "{made_with:?}: {advice}");
            assert!(advice.contains(size), "{made_with:?}: {advice}");
        }
    }

    /// Given the ring's walls of six elements, which take elements of 4.5 mm, made at 1000 mm, where `min_size_mm` is 10 mm when it is left out
    /// with `elements_per_turn`; when they are compared; then the text asks for a smaller smallest size and not to leave it out, unless the one given is
    /// small enough. At 440 mm, where it is 4.4 mm, leaving out a larger one helps.
    /// oracle: spec E8-01 (the default of `min_size_mm`)
    #[test]
    fn the_advice_counts_with_the_default_smallest_size() {
        let again = |size: f64, elements_per_turn: Option<u32>, min_size: Option<f64>| {
            let settings = GmshSettings {
                elements_per_turn,
                min_size: min_size.map(Length::new),
                max_nodes: None,
            };
            let part = Part::read(ring_step());
            let texts = part.warnings_at(Length::new(size), &ring(6, 6, false), &[], &settings);
            let (_, rest) = texts[0].split_once("Mesh again ").expect("advice");
            rest.to_string()
        };
        let turns = "with elements_per_turn 12 (";
        let smaller = "with a min_size_mm of 4.5 mm or less, because a larger one, or size_mm / 100 when it is left out, keeps the elements too \
                       large there, and with elements_per_turn 12 (";
        let without = "without min_size_mm, which keeps the elements too large there, and with elements_per_turn 12 (";
        for (size, turn, least, start) in [
            (1000.0, Some(12), Some(10.0), smaller),
            (1000.0, None, Some(5.0), smaller),
            (1000.0, None, None, smaller),
            (1000.0, Some(11), Some(4.4), turns),
            (440.0, None, None, turns),
            (440.0, Some(12), Some(5.0), without),
        ] {
            let advice = again(size, turn, least);
            assert!(
                advice.starts_with(start),
                "{size} {turn:?} {least:?}: {advice}"
            );
        }
    }

    /// Given a patch folded like a row of six fins, 1 mm apart and 10 mm high, of 93 knot spans along the fold and one across; when
    /// nodes on it, a third of a span apart, are looked at in an order that jumps from leaf to leaf; then all lie on it, together and each alone, and a node half
    /// way between two leaves does not. A search that starts on the wrong leaf stays there.
    /// oracle: property a point evaluated on the patch lies on it; closed-form the leaves are 0.5 mm apart
    #[test]
    fn nodes_on_a_patch_folded_back_on_itself_lie_on_it() {
        let (leaves, each) = (12, 8);
        let row = |y: f64| -> Vec<Point3> {
            let leaf = |k: usize| {
                (0..each).map(move |i| {
                    let up = 10.0 * i as f64 / (each - 1) as f64;
                    let z = if k & 1 == 0 { up } else { 10.0 - up };
                    point([k as f64 / 2.0, y, z])
                })
            };
            (0..leaves).flat_map(leaf).collect()
        };
        let spans = leaves * each - 3;
        let mut along = vec![Param::new(0.0); 3];
        along.extend((0..=spans).map(|k| Param::new(k as f64)));
        along.extend([Param::new(spans as f64); 3]);
        let across = [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec();
        let patch = Surface::new(1, 3, across, along, vec![row(0.0), row(5.0)], None).unwrap();
        let face = PartFace::new(&patch, Vec::new()).unwrap();
        let count = 3 * spans;
        // 100 has no divisor in common with the 279 of them, so this visits each once.
        let nodes: Vec<V> = (0..count)
            .map(|i| {
                let along = (i * 100 % count) as f64 / 3.0;
                let at = patch.evaluate(Param::new(0.5), Param::new(along));
                xyz(at.unwrap())
            })
            .collect();
        assert!(face.holds(&nodes), "each from the one before");
        for node in nodes {
            assert!(face.holds(&[node]), "{node:?}");
        }
        assert!(!face.holds(&[[2.75, 2.5, 5.0]]), "between two leaves");
    }

    /// Given a torus whose tube, of 3 mm radius, runs 5 mm from its axis, and a sphere of 4 mm, both as patches; when their
    /// smallest radius of curvature is asked for; then it is the tube's outside and on top, the 2 mm of the hole on the inside,
    /// where the surface is a saddle, and the sphere's; and there is none at the sphere's pole.
    /// oracle: closed-form a torus' other principal radius is (5 + 3 cos v) / |cos v| at the tube angle v: 8, infinite and 2 mm
    #[test]
    fn the_radius_is_the_smallest_radius_of_curvature() {
        let p = Param::new;
        let turn = (p(0.0), p(2.0 * PI));
        let up = frame(0.0);
        let torus = torus_patch(&up, Length::new(5.0), Length::new(3.0), turn, turn).unwrap();
        let sphere = sphere_patch(&up, Length::new(4.0), turn, (p(0.0), p(PI / 2.0))).unwrap();
        for (surface, at, want) in [
            (&torus, (p(1.0), p(0.0)), 3.0),
            (&torus, (p(1.0), p(PI / 2.0)), 3.0),
            (&torus, (p(1.0), p(PI)), 2.0),
            (&sphere, (p(1.0), p(0.7)), 4.0),
        ] {
            let got = radius(surface, at);
            let apart = (got - want).abs();
            assert!(
                apart <= NURBS_ORACLE.ratio().value() * want,
                "{at:?}: {got}"
            );
        }
        assert_eq!(radius(&sphere, (p(1.0), p(PI / 2.0))), f64::INFINITY);
    }

    /// Given a patch whose first row is one point, as a STEP file writes it: the same control point repeated; when the node looked
    /// at is that point, or lies 0.14 mm beside it, nearer to it than to any other row a search can start from; then it lies on
    /// the patch; and a node 0.1 mm above that one does not.
    /// oracle: closed-form the patch is (4 v (1 - u), 4 v u, 2 - 2 v^2) mm: the point (0, 0, 2) at v = 0, and (0.1, 0.1, 1.995) at
    /// u = 1/2 and v = 1/20
    #[test]
    fn a_node_beside_a_point_that_a_patch_runs_into_lies_on_it() {
        let knots = |ends: usize| {
            let ends = [0.0, 1.0].map(|k| vec![Param::new(k); ends]);
            ends.concat()
        };
        let row = |x: f64, y: f64| {
            let net = [[0.0, 0.0, 2.0], [x / 2.0, y / 2.0, 2.0], [x, y, 0.0]];
            net.map(point).to_vec()
        };
        let net = vec![row(4.0, 0.0), row(0.0, 4.0)];
        let patch = Surface::new(1, 2, knots(2), knots(3), net, None).unwrap();
        let face = PartFace::new(&patch, Vec::new()).unwrap();
        assert!(face.holds(&[[0.0, 0.0, 2.0]]), "the point itself");
        assert!(face.holds(&[[0.1, 0.1, 1.995]]), "a node beside it");
        assert!(!face.holds(&[[0.1, 0.1, 2.095]]), "a node above that");
    }

    /// Given both walls of six elements; when they are compared; then the text is about the one farther off, and names the size
    /// that follows it and the smaller one that follows both.
    /// oracle: closed-form half of 12 mm and half of 9 mm
    #[test]
    fn of_two_faces_far_off_the_farther_is_told_with_both_sizes() {
        let texts = warnings(ring_step(), &ring(6, 6, false));
        let [text] = &texts[..] else {
            panic!("one text: {texts:?}");
        };
        for part in [
            "on 2 of its 3 faces",
            "The worst is \"outer\", 1.6 mm off",
            "size of 6.0 mm or less to follow that face, 4.5 mm or less to follow all of them,",
        ] {
            assert!(text.contains(part), "{text:?} lacks {part:?}");
        }
    }

    /// Given a point 0.134 of the radius inside a small round wall, a half turn from where its patch begins, where a search from
    /// there would end on the wrong side; when the radius is 0.07 mm; then it is not told, for it lies
    /// within the distance the in-house mesher keeps to; and when it is 0.08 mm, it is.
    /// oracle: closed-form 0.134 * 0.07 = 0.0094 mm and 0.134 * 0.08 = 0.0107 mm, on either side of `MESH_CHORD`, 0.01 mm
    #[test]
    fn a_distance_within_the_chord_is_not_told() {
        for (r, told) in [(0.07, 0), (0.08, 1)] {
            let wall = wall(r);
            let face = PartFace::new(&wall, Vec::new()).unwrap();
            let measured = face.measure(&[[-r * (1.0 - 0.134), 0.0, LENGTH / 2.0]]);
            assert_eq!(measured.far.len(), told, "at a radius of {r} mm");
        }
    }

    /// Given the same walls of Tri6 whose middle nodes lie on the wall; when each element goes half way round; then it is told,
    /// although its nodes are all on the part; and a third of the way round it is not.
    /// oracle: closed-form a quadratic edge over the angle t of a unit circle, its middle node on it too, comes as near as
    /// sqrt(1 - (1 - cos(t / 2))^2 / 4) to the center: 0.134 off at t = pi, 0.032 at 2 pi / 3
    #[test]
    fn a_quadratic_element_is_measured_along_its_bend() {
        let texts = warnings(ring_step(), &ring(2, 3, true));
        let [text] = &texts[..] else {
            panic!("one text: {texts:?}");
        };
        assert!(text.contains("\"outer\", 1.6 mm off"), "{text}");
        assert_eq!(warnings(ring_step(), &ring(3, 3, true)), [""; 0]);
    }

    /// Given a half-round channel in a flat face, which two triangles span from rim to rim, so that they and their nodes lie in the flat
    /// face; when they are compared with the part; then the channel is told, also where a flat face beside it ends in two of its
    /// vertices. But where the triangles are the cover of a channel that has a mesh of its own, nothing is told.
    /// oracle: closed-form the middle of the edge from rim to rim is the channel's axis, one radius from its surface; and four chords
    /// over its half turn lie 1 - cos(22.5 deg) = 0.076 of the radius off
    #[test]
    fn a_channel_the_elements_span_is_not_taken_for_the_flat_face_round_it() {
        const RADIUS: f64 = 2.0;
        let [near, far] = [0.0, LENGTH].map(|y| [[-RADIUS, y, 0.0], [RADIUS, y, 0.0]]);
        let rims: Vec<V> = [near, far].concat();
        let mut mesh = VolumeMesh {
            nodes: rims.iter().map(|&p| point(p)).collect(),
            ..Default::default()
        };
        mesh.boundary
            .insert("channel".into(), vec![[0, 1, 2], [1, 3, 2]]);

        let axis = |y: f64, z: f64| Vector3 {
            x: Length::new(0.0),
            y: Length::new(y),
            z: Length::new(z),
        };
        let along = Frame {
            origin: point([0.0; 3]),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: axis(1.0, 0.0),
        };
        let half = (Param::new(0.0), Param::new(PI));
        let length = (Length::new(0.0), Length::new(LENGTH));
        let channel = cylinder_patch(&along, Length::new(RADIUS), half, length).unwrap();
        let across = (Length::new(-OUTER), Length::new(OUTER));
        let flat = Surface::plane(&frame(0.0), across, across).unwrap();
        let away = vec![[OUTER, OUTER, 0.0], rims[0]];
        let texts = |mesh: &VolumeMesh, ends: Vec<V>| {
            let faces = [(&flat, ends), (&channel, rims.clone())]
                .map(|(surface, vertices)| PartFace::new(surface, vertices).unwrap());
            compared(&faces, mesh, &[], &PLAIN)
        };
        for ends in [away.clone(), near.to_vec()] {
            let texts = texts(&mesh, ends);
            let [text] = &texts[..] else {
                panic!("one text: {texts:?}");
            };
            let told = "\"channel\", 2.0 mm off at a radius of 2.0 mm";
            assert!(text.contains(told), "{text:?} lacks {told:?}");
        }

        let cover = mesh.boundary.remove("channel").unwrap();
        mesh.boundary.insert("cover".into(), cover);
        let mut round = Vec::new();
        for i in 0..4 {
            let [a, b] = [i, i + 1].map(|i| PI * f64::from(i) / 4.0);
            let [p, q, s, t] = [(a, 0.0), (b, 0.0), (b, LENGTH), (a, LENGTH)].map(|(turn, y)| {
                let at = [RADIUS * turn.cos(), y, -RADIUS * turn.sin()];
                mesh.nodes.push(point(at));
                mesh.nodes.len() - 1
            });
            round.extend([[p, q, s], [p, s, t]]);
        }
        mesh.boundary.insert("channel".into(), round);
        assert_eq!(texts(&mesh, away), [""; 0]);
    }

    /// Given the ring's mesh with its inner wall moved 1 mm along the axis, past the ring's end; when they are compared; then
    /// the text says that face was not compared, and names it.
    /// oracle: closed-form the wall's far nodes lie 1 mm from the nearest point of the part's inner wall
    #[test]
    fn a_face_that_lies_on_no_face_of_the_part_is_said() {
        let mut mesh = ring(7, 7, false);
        for n in mesh.boundary["inner"].concat() {
            let z = &mut mesh.nodes[n].z;
            *z = Length::new(z.value() + 1.0);
        }
        let texts = warnings(ring_step(), &mesh);
        let [text] = &texts[..] else {
            panic!("one text: {texts:?}");
        };
        for part in ["1 of the mesh's 3 faces", "not compared", "\"inner\""] {
            assert!(text.contains(part), "{text:?} lacks {part:?}");
        }

        // The moved wall five times over: three are named, and the others counted.
        let moved = mesh.boundary.remove("inner").unwrap();
        for tag in ["a", "b", "c", "d", "e"] {
            mesh.boundary.insert(tag.into(), moved.clone());
        }
        let texts = warnings(ring_step(), &mesh);
        let named = "5 of the mesh's 7 faces were not compared with the part, because they lie on no face that rumi reads from \
                     the STEP file: \"a\", \"b\", \"c\" and 2 more";
        assert_eq!(texts, [named]);
    }

    /// Given a reader that panics; when the mesh is asked for its warnings; then it has one, that it was not compared.
    /// oracle: property the user's rule "Warn clearly everywhere": a check that could not run is said, and takes no mesh away
    #[test]
    fn a_reader_that_panics_is_said() {
        let part = Part(std::thread::spawn(|| panic!("a reader's bug")));
        let texts = part.warnings(&ring(7, 7, false), &[], &PLAIN);
        assert_eq!(texts.len(), 1, "{texts:?}");
        assert!(texts[0].contains("was not compared"), "{texts:?}");
    }
}
