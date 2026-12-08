//! A STEP's faces matched to surfaces given by value (spec E3-09 v2, roadmap row `step-faces`).
//!
//! The caller gives a tag and the surface its face lies on (a plane, a sphere, a cylinder, a half-cone), a point on
//! the face, or both, and optionally the solid. A face matches when its own analytic surface is the given one
//! within `PROBE` (1e-3 mm) over the face: positions within `PROBE`, directions within `PROBE / L` rad, `L` the
//! diagonal of the face's box. Geometry is compared, never parameters. Zero or several matches are errors naming the
//! candidates; nothing is picked silently. rumi reads nothing into the tag or the surface (ADR-0014).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

use rumi_brep::{Brep, FaceId, query};
use rumi_core::Error;
use rumi_core::tolerance::PROBE;
use rumi_core::units::{Angle, Length, Point3, Vector3};
use rumi_nurbs::Analytic;

/// A surface given by value, in the STEP's frame after `rumi-step`'s conversion to mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GivenSurface {
    /// The plane through `point` normal to `normal` (the normal's sign is not read).
    Plane {
        /// A point of the plane.
        point: Point3,
        /// A normal direction, any length but zero.
        normal: Vector3,
    },
    /// The sphere of `radius` about `centre`.
    Sphere {
        /// The centre.
        centre: Point3,
        /// The radius, above zero.
        radius: Length,
    },
    /// The cylinder of `radius` about the line through `axis_point` along `axis` (the axis's sign is not read).
    Cylinder {
        /// A point of the axis.
        axis_point: Point3,
        /// The axis direction, any length but zero.
        axis: Vector3,
        /// The radius, above zero.
        radius: Length,
    },
    /// The half-cone from `apex` along `axis`: radius `t tan(half_angle)` at distance `t >= 0` along the axis.
    Cone {
        /// The apex.
        apex: Point3,
        /// From the apex into the half-cone, any length but zero.
        axis: Vector3,
        /// Between the axis and a generator, in `(0, pi / 2)`.
        half_angle: Angle,
    },
}

impl GivenSurface {
    fn kind(&self) -> &'static str {
        match self {
            GivenSurface::Plane { .. } => "plane",
            GivenSurface::Sphere { .. } => "sphere",
            GivenSurface::Cylinder { .. } => "cylinder",
            GivenSurface::Cone { .. } => "cone",
        }
    }
}

/// One face to name: its tag and how to find it. At least one of `surface` and `at`.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceQuery {
    /// The tag the face's mesh triangles get. Not empty, not `brep:...` or `gmsh:...`, given once.
    pub tag: String,
    /// The surface the face lies on.
    pub surface: Option<GivenSurface>,
    /// A point within `PROBE` of the face: alone it names the face (the Gmsh path's `<stem>.faces.json` form);
    /// with `surface` it picks among several faces on that surface.
    pub at: Option<Point3>,
    /// The product name of the solid to look in; absent, every solid.
    pub solid: Option<String>,
}

/// The face a query matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedFace {
    /// The query's tag.
    pub tag: String,
    /// The solid's index in the slice given to [`match_faces`] (`StepModel::solids`' order).
    pub solid: usize,
    /// The face in that solid's `Brep`.
    pub face: FaceId,
}

type V = [f64; 3];

fn refused(detail: String) -> Error {
    Error::Failed {
        what: "faces",
        detail,
    }
}

fn no_match(detail: String) -> Error {
    Error::Failed {
        what: "face match",
        detail,
    }
}

fn xyz(p: Point3) -> V {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn dir(v: Vector3) -> V {
    [v.x.value(), v.y.value(), v.z.value()]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add_scaled(a: V, s: f64, b: V) -> V {
    [a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2]]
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

fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}

/// `a` scaled to unit length; the caller has refused a zero or non-finite direction.
fn unit(a: V) -> V {
    let n = norm(a);
    [a[0] / n, a[1] / n, a[2] / n]
}

/// The angle between two directions as lines, in `[0, pi / 2]`.
fn line_angle(a: V, b: V) -> f64 {
    norm(cross(a, b)).atan2(dot(a, b).abs())
}

/// The distance from `p` to the line through `o` along the unit `d`.
fn to_line(p: V, o: V, d: V) -> f64 {
    norm(cross(sub(p, o), d))
}

fn finite_point(p: Point3) -> bool {
    xyz(p).iter().all(|x| x.is_finite())
}

fn good_direction(v: Vector3) -> bool {
    let d = dir(v);
    d.iter().all(|x| x.is_finite()) && norm(d) > 0.0 && norm(d).is_finite()
}

fn good_radius(r: Length) -> bool {
    r.value().is_finite() && r.value() > 0.0
}

/// Refuses a query no geometry is needed to refuse: an empty tag, a generated one (`brep:...`) or one the
/// in-house path refuses as a face name (`gmsh:...`), a tag given twice, neither `surface` nor `at`, a point or
/// direction that is not finite, a zero direction, a radius not above zero, a half angle outside `(0, pi / 2)`.
///
/// # Errors
/// `Error::Failed` with `what` `"faces"`, naming the tag and the value.
pub fn check_queries(queries: &[FaceQuery]) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    for q in queries {
        let t = &q.tag;
        if t.is_empty() {
            return Err(refused("a face's tag is empty".into()));
        }
        for prefix in ["brep:", "gmsh:"] {
            if t.starts_with(prefix) {
                return Err(refused(format!(
                    "tag {t:?}: `{prefix}` tags are generated (brep) or Gmsh's (gmsh); give a tag of your own"
                )));
            }
        }
        if !seen.insert(t.as_str()) {
            return Err(refused(format!("tag {t:?} is given twice")));
        }
        if q.surface.is_none() && q.at.is_none() {
            return Err(refused(format!(
                "tag {t:?}: give a surface, a point on the face (at), or both"
            )));
        }
        if q.at.is_some_and(|p| !finite_point(p)) {
            return Err(refused(format!("tag {t:?}: the point is not finite")));
        }
        if matches!(q.solid.as_deref(), Some("")) {
            return Err(refused(format!("tag {t:?}: the solid name is empty")));
        }
        let ok = match q.surface {
            None => true,
            Some(GivenSurface::Plane { point, normal }) => {
                finite_point(point) && good_direction(normal)
            }
            Some(GivenSurface::Sphere { centre, radius }) => {
                finite_point(centre) && good_radius(radius)
            }
            Some(GivenSurface::Cylinder {
                axis_point,
                axis,
                radius,
            }) => finite_point(axis_point) && good_direction(axis) && good_radius(radius),
            Some(GivenSurface::Cone {
                apex,
                axis,
                half_angle,
            }) => {
                let a = half_angle.value();
                finite_point(apex) && good_direction(axis) && a > 0.0 && a < FRAC_PI_2
            }
        };
        if !ok {
            return Err(refused(format!(
                "tag {t:?}: the {} has a point or direction that is not finite, a zero direction, a radius not \
                 above zero or a half angle outside (0, pi/2)",
                q.surface.map_or("point", |s| s.kind())
            )));
        }
    }
    Ok(())
}

/// How far a face's analytic surface is from the given one: the largest position difference (mm) and the
/// largest direction difference (rad), or `None` when the kinds differ. `c` is the centre of the face's box.
fn deviation(an: &Analytic, given: &GivenSurface, c: V) -> Option<(f64, f64)> {
    match (an, *given) {
        (Analytic::Plane { frame }, GivenSurface::Plane { point, normal }) => {
            let (o, z, n) = (
                xyz(frame.origin),
                unit(dir(frame.z_axis)),
                unit(dir(normal)),
            );
            let on_face = add_scaled(c, -dot(sub(c, o), z), z);
            Some((dot(sub(on_face, xyz(point)), n).abs(), line_angle(z, n)))
        }
        (Analytic::Sphere { frame, radius }, GivenSurface::Sphere { centre, radius: r }) => {
            let pos =
                norm(sub(xyz(frame.origin), xyz(centre))).max((radius.value() - r.value()).abs());
            Some((pos, 0.0))
        }
        (
            Analytic::Cylinder { frame, radius },
            GivenSurface::Cylinder {
                axis_point,
                axis,
                radius: r,
            },
        ) => {
            let (o, z, a) = (xyz(frame.origin), unit(dir(frame.z_axis)), unit(dir(axis)));
            let on_axis = add_scaled(o, dot(sub(c, o), z), z);
            let pos = to_line(on_axis, xyz(axis_point), a).max((radius.value() - r.value()).abs());
            Some((pos, line_angle(z, a)))
        }
        (
            Analytic::Cone {
                frame,
                radius,
                half_angle,
            },
            GivenSurface::Cone {
                apex,
                axis,
                half_angle: beta,
            },
        ) => {
            let (o, z, a) = (xyz(frame.origin), unit(dir(frame.z_axis)), unit(dir(axis)));
            let v = dot(sub(c, o), z);
            let on_axis = add_scaled(o, v, z);
            let tan = half_angle.value().tan();
            let face_radius = radius.value() + v * tan;
            let t = dot(sub(on_axis, xyz(apex)), a);
            let given_radius = t * beta.value().tan();
            let rate = (tan * dot(z, a).signum()).atan();
            let pos = to_line(on_axis, xyz(apex), a).max((face_radius - given_radius).abs());
            let ang = line_angle(z, a).max((rate - beta.value()).abs());
            Some((pos, ang))
        }
        _ => None,
    }
}

/// A `rumi_brep::query` failure on one face while matching `tag`: the same error, its kind (`what`) kept, its
/// detail prefixed with the tag, the solid and the face. A kernel failure on a valid request is not a face the
/// caller failed to name, so it never becomes `"face match"`.
fn face_failed(tag: &str, solid: &str, face: FaceId, e: Error) -> Error {
    match e {
        Error::Failed { what, detail } => Error::Failed {
            what,
            detail: format!(
                "tag {tag:?}: solid {solid:?} face {}: {detail}",
                face.index()
            ),
        },
        other => other,
    }
}

/// A face's box centre and diagonal, measured once per face.
struct Boxes<'a> {
    solids: &'a [(&'a Brep, &'a str)],
    cache: BTreeMap<(usize, FaceId), (V, f64)>,
}

impl Boxes<'_> {
    fn of(&mut self, k: usize, f: FaceId) -> Result<(V, f64), Error> {
        if let Some(b) = self.cache.get(&(k, f)) {
            return Ok(*b);
        }
        let (lo, hi) = query::face_bbox(self.solids[k].0, f)?;
        let (lo, hi) = (xyz(lo), xyz(hi));
        let b = (
            [
                (lo[0] + hi[0]) / 2.0,
                (lo[1] + hi[1]) / 2.0,
                (lo[2] + hi[2]) / 2.0,
            ],
            norm(sub(hi, lo)),
        );
        self.cache.insert((k, f), b);
        Ok(b)
    }
}

/// Every face of the solid `brep`, in shell order.
pub(crate) fn faces_of(brep: &Brep) -> Vec<FaceId> {
    brep.solid_ids()
        .flat_map(|s| brep.solid(s).shells.clone())
        .flat_map(|sh| brep.shell(sh).faces.clone())
        .collect()
}

fn describe(an: Option<&Analytic>) -> String {
    let p = |q: Point3| {
        format!(
            "({:.6}, {:.6}, {:.6})",
            q.x.value(),
            q.y.value(),
            q.z.value()
        )
    };
    let d = |q: Vector3| {
        format!(
            "({:.6}, {:.6}, {:.6})",
            q.x.value(),
            q.y.value(),
            q.z.value()
        )
    };
    match an {
        Some(Analytic::Plane { frame }) => {
            format!(
                "plane through {} normal {}",
                p(frame.origin),
                d(frame.z_axis)
            )
        }
        Some(Analytic::Sphere { frame, radius }) => {
            format!(
                "sphere centre {} radius {:.6}",
                p(frame.origin),
                radius.value()
            )
        }
        Some(Analytic::Cylinder { frame, radius }) => format!(
            "cylinder axis {} through {} radius {:.6}",
            d(frame.z_axis),
            p(frame.origin),
            radius.value()
        ),
        Some(Analytic::Cone {
            frame,
            radius,
            half_angle,
        }) => format!(
            "cone axis {} through {} radius {:.6} there, half angle {:.6} rad",
            d(frame.z_axis),
            p(frame.origin),
            radius.value(),
            half_angle.value()
        ),
        Some(Analytic::Torus { .. }) => "torus".into(),
        None => "B-spline surface".into(),
    }
}

/// The face of each query among `solids` (each a `Brep` and its product name, `StepModel::solids`' order), in
/// query order (spec E3-09 v2, Algorithm). A face with a surface matches when its analytic surface is the given
/// one within `PROBE` at the centre of its box and directions within `PROBE` over its box's diagonal; with `at`,
/// when `query::closest_point` of the face is within `PROBE` of it; with both, when both hold. A B-spline or toroidal
/// face never matches a surface: name it by `at`.
///
/// # Errors
/// [`check_queries`]' `"faces"`; `Error::Failed` with `what` `"face match"` for a `solid` naming no solid, a query
/// matching no face (the detail lists the faces of the same kind, nearest first) or several (each listed, with
/// its box and a point on it), or one face matched by two queries (both tags named); a `rumi_brep::query` failure
/// on a face (its box, its closest point) with its own `what` kept and the tag, the solid and the face put in its
/// detail.
pub fn match_faces(
    solids: &[(&Brep, &str)],
    queries: &[FaceQuery],
) -> Result<Vec<MatchedFace>, Error> {
    check_queries(queries)?;
    let probe = PROBE.length().value();
    let mut boxes = Boxes {
        solids,
        cache: BTreeMap::new(),
    };
    let mut out = Vec::with_capacity(queries.len());
    for q in queries {
        let tag = &q.tag;
        let ks: Vec<usize> = match q.solid.as_deref() {
            None => (0..solids.len()).collect(),
            Some(name) => {
                let ks: Vec<usize> = (0..solids.len()).filter(|&k| solids[k].1 == name).collect();
                if ks.is_empty() {
                    let names: Vec<&str> = solids.iter().map(|s| s.1).collect();
                    return Err(no_match(format!(
                        "tag {tag:?}: solid {name:?} is not in the model (its solids: {names:?})"
                    )));
                }
                ks
            }
        };
        let mut hits: Vec<(usize, FaceId)> = Vec::new();
        // Faces of the given kind that missed, with how far: for the error.
        let mut near: Vec<(f64, usize, FaceId, String)> = Vec::new();
        // Faces that passed the surface (or all, with `at` alone) but lie off the point: listed first.
        let mut off_point: Vec<(f64, usize, FaceId, String)> = Vec::new();
        for &k in &ks {
            let brep = solids[k].0;
            for f in faces_of(brep) {
                if let Some(given) = &q.surface {
                    let an = brep.surface(brep.face(f).surface).analytic();
                    let Some(an) = an else { continue };
                    // A sphere needs no box: its centre and radius are its whole geometry.
                    let (c, l) = match given {
                        GivenSurface::Sphere { .. } => ([0.0; 3], 0.0),
                        _ => boxes
                            .of(k, f)
                            .map_err(|e| face_failed(tag, solids[k].1, f, e))?,
                    };
                    let Some((pos, ang)) = deviation(an, given, c) else {
                        continue;
                    };
                    let theta = if l > 0.0 { probe / l } else { f64::INFINITY };
                    if pos > probe || ang > theta {
                        near.push((pos + ang * l, k, f, describe(Some(an))));
                        continue;
                    }
                }
                if let Some(p) = q.at {
                    let cp = query::closest_point(brep, f, p)
                        .map_err(|e| face_failed(tag, solids[k].1, f, e))?;
                    if cp.distance.value() > probe {
                        let own = brep.surface(brep.face(f).surface).analytic();
                        off_point.push((cp.distance.value(), k, f, describe(own)));
                        continue;
                    }
                }
                hits.push((k, f));
            }
        }
        let what = || match (&q.surface, &q.at) {
            (Some(s), Some(p)) => format!("{s:?} at {p:?}"),
            (Some(s), None) => format!("{s:?}"),
            (None, Some(p)) => format!("the point {p:?}"),
            (None, None) => unreachable!("check_queries refuses a query with neither"),
        };
        match hits.as_slice() {
            [(k, f)] => out.push(MatchedFace {
                tag: tag.clone(),
                solid: *k,
                face: *f,
            }),
            [] => {
                if !off_point.is_empty() {
                    near = off_point;
                }
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                let list: Vec<String> = near
                    .iter()
                    .take(6)
                    .map(|(d, k, f, s)| {
                        format!(
                            "solid {:?} face {} ({s}; off by {d:.3e})",
                            solids[*k].1,
                            f.index()
                        )
                    })
                    .collect();
                let kind = q.surface.map_or("face", |s| s.kind());
                return Err(no_match(format!(
                    "tag {tag:?}: no face lies on {} within {probe} mm; nearest {kind}s: {}",
                    what(),
                    if list.is_empty() {
                        "none".to_string()
                    } else {
                        list.join("; ")
                    }
                )));
            }
            several => {
                let mut list = Vec::new();
                for &(k, f) in several {
                    let brep = solids[k].0;
                    let (lo, hi) = query::face_bbox(brep, f)
                        .map_err(|e| face_failed(tag, solids[k].1, f, e))?;
                    let mid = Point3 {
                        x: Length::new((lo.x.value() + hi.x.value()) / 2.0),
                        y: Length::new((lo.y.value() + hi.y.value()) / 2.0),
                        z: Length::new((lo.z.value() + hi.z.value()) / 2.0),
                    };
                    let on = query::closest_point(brep, f, mid)
                        .map_err(|e| face_failed(tag, solids[k].1, f, e))?
                        .point;
                    list.push(format!(
                        "solid {:?} face {} (box {:?} to {:?}; a point on it {:?})",
                        solids[k].1,
                        f.index(),
                        xyz(lo),
                        xyz(hi),
                        xyz(on)
                    ));
                }
                return Err(no_match(format!(
                    "tag {tag:?}: {} faces lie on {}: {}; add `at` (a point on one) or `solid`",
                    several.len(),
                    what(),
                    list.join("; ")
                )));
            }
        }
    }
    let mut by_face: BTreeMap<(usize, FaceId), &str> = BTreeMap::new();
    for m in &out {
        if let Some(other) = by_face.insert((m.solid, m.face), &m.tag) {
            return Err(no_match(format!(
                "tags {other:?} and {:?} match one face (solid {:?} face {}): give each face once",
                m.tag,
                solids[m.solid].1,
                m.face.index()
            )));
        }
    }
    Ok(out)
}

/// Copies of `solids`' B-reps whose matched faces carry their tags (`Brep::set_face_tags`). With `every`, each
/// other face carries its generated mesh tag too: `brep:<i>` for one solid, `brep:<k>:<i>` for several (ADR-0032,
/// ADR-0054), so that every boundary tag of their mesh names a face.
pub(crate) fn tag_copies(
    solids: &[(&Brep, &str)],
    matched: &[MatchedFace],
    every: bool,
) -> Vec<Brep> {
    let several = solids.len() > 1;
    solids
        .iter()
        .enumerate()
        .map(|(k, (brep, _))| {
            let mut copy = (*brep).clone();
            let mut tags: Vec<(FaceId, String)> = matched
                .iter()
                .filter(|m| m.solid == k)
                .map(|m| (m.face, m.tag.clone()))
                .collect();
            if every {
                for f in faces_of(brep) {
                    if brep.face(f).tag.is_none() && !tags.iter().any(|(g, _)| *g == f) {
                        let tag = if several {
                            format!("brep:{k}:{}", f.index())
                        } else {
                            format!("brep:{}", f.index())
                        };
                        tags.push((f, tag));
                    }
                }
            }
            if !tags.is_empty() {
                copy.set_face_tags(&tags);
            }
            copy
        })
        .collect()
}

/// Refuses a matched face whose tag has no triangle in `mesh`: it is bonded to another solid over its whole area
/// (ADR-0054), so a load or an export could never find it.
pub(crate) fn reached(
    mesh: &rumi_mesh::VolumeMesh,
    matched: &[MatchedFace],
    solids: &[(&Brep, &str)],
) -> Result<(), Error> {
    for m in matched {
        if !mesh.boundary.contains_key(&m.tag) {
            return Err(no_match(format!(
                "tag {:?}: solid {:?} face {} is bonded to another solid over its whole area (ADR-0054), so it has \
                 no boundary triangle to carry the tag",
                m.tag,
                solids[m.solid].1,
                m.face.index()
            )));
        }
    }
    Ok(())
}

fn point_json(p: Point3) -> serde_json::Value {
    serde_json::json!(xyz(p))
}

fn vector_json(v: Vector3) -> serde_json::Value {
    serde_json::json!(dir(v))
}

/// The queries as the run's `surfaces.json`: sorted by tag, every field written (`null` for an absent one), in
/// the `mesh` tool's field names (spec E8-01, `faces`), so equal queries give equal bytes.
pub(crate) fn surfaces_json(queries: &[FaceQuery]) -> String {
    let mut sorted: Vec<&FaceQuery> = queries.iter().collect();
    sorted.sort_by(|a, b| a.tag.cmp(&b.tag));
    let list: Vec<serde_json::Value> = sorted
        .into_iter()
        .map(|q| {
            let surface = q.surface.map(|s| match s {
                GivenSurface::Plane { point, normal } => serde_json::json!({
                    "kind": "plane", "point_mm": point_json(point), "normal": vector_json(normal),
                }),
                GivenSurface::Sphere { centre, radius } => serde_json::json!({
                    "kind": "sphere", "centre_mm": point_json(centre), "radius_mm": radius.value(),
                }),
                GivenSurface::Cylinder {
                    axis_point,
                    axis,
                    radius,
                } => serde_json::json!({
                    "kind": "cylinder", "axis_point_mm": point_json(axis_point),
                    "axis": vector_json(axis), "radius_mm": radius.value(),
                }),
                GivenSurface::Cone {
                    apex,
                    axis,
                    half_angle,
                } => serde_json::json!({
                    "kind": "cone", "apex_mm": point_json(apex), "axis": vector_json(axis),
                    "half_angle_rad": half_angle.value(),
                }),
            });
            serde_json::json!({
                "tag": q.tag,
                "solid": q.solid,
                "at_mm": q.at.map(point_json),
                "surface": surface,
            })
        })
        .collect();
    serde_json::Value::Array(list).to_string()
}
