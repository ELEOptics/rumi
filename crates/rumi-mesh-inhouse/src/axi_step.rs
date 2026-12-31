//! A lens solid of a STEP file as a hexahedral mesh (spec E4-13, "A lens read from a STEP solid"; plan #3571): a
//! [`CappedDisc`] fitted to the solid, meshed by [`crate::axi`], its cap nodes then moved onto the solid's own caps,
//! which are not exactly spheres of one axis.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use rumi_brep::{Brep, EdgeId, FaceId, query};
use rumi_core::tolerance::{COINCIDENT, PROBE};
use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_mesh::VolumeMesh;
use rumi_nurbs::Analytic;
use rumi_parts::{CapFace, CappedDisc, Frame, Profile};

use crate::axi::{Error, Sizes, check_cells, mesh_with_rows};
use crate::faces::faces_of;

/// Chords a rim circle is sampled at for its centre, radius and plane.
const RIM_SAMPLES: usize = 360;
/// Parameter steps each way at which a cap's surface is sampled for its sphere.
const CAP_STEPS: usize = 16;

/// A lens read from a STEP solid and meshed, with its rim's grid: what the run that meshes the part around it needs
/// for its quads to meet this mesh's.
#[derive(Debug, Clone)]
pub struct StepLens {
    /// Hex8 with Wedge6 on the axis, every cell in the lens's region, tagged with the caps' names and `<name>:rim`.
    pub mesh: VolumeMesh,
    /// Cells around the rim, `4 ceil(2 pi a / (4 h))`, at least 8. A node row starts at the rim's seam.
    pub sectors: usize,
    /// Cells across the rim's height `e`, `ceil(2 e / h)`.
    pub rows: usize,
    /// The fitted rim radius `a`.
    pub radius: Length,
}

type V = [f64; 3];

fn xyz(p: Point3) -> V {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn point(v: V) -> Point3 {
    Point3 {
        x: Length::new(v[0]),
        y: Length::new(v[1]),
        z: Length::new(v[2]),
    }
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

fn unit(a: V) -> V {
    add_scaled([0.0; 3], 1.0 / norm(a), a)
}

/// A failure of the B-rep or its surfaces on a face of the lens `name`.
fn failed(name: &str, detail: impl std::fmt::Display) -> Error {
    Error::Failed {
        what: "step lens",
        detail: format!("solid {name:?}: {detail}"),
    }
}

fn refused(name: &str, detail: &str) -> Error {
    Error::InvalidInput(format!("solid {name:?} {detail}"))
}

fn edges_of(brep: &Brep, face: FaceId) -> BTreeSet<EdgeId> {
    (brep.face(face).loops.iter())
        .flat_map(|l| brep.loop_(*l).trims.iter())
        .filter_map(|t| brep.trim(*t).edge)
        .collect()
}

/// The two caps, each with the one closed edge that bounds it, in the solid's face order. The third face, the rim,
/// holds both edges.
fn caps_of(brep: &Brep, name: &str) -> Result<[(FaceId, EdgeId); 2], Error> {
    let faces = faces_of(brep);
    let not = |found: &str| {
        refused(
            name,
            &format!("is not two caps and a rim: {found} ({} faces)", faces.len()),
        )
    };
    if faces.len() != 3 {
        return Err(not("it needs three faces"));
    }
    let caps: Vec<(FaceId, EdgeId)> = (faces.iter())
        .filter_map(|&f| {
            let edges = edges_of(brep, f);
            let edge = *edges.first()?;
            let [a, b] = brep.edge(edge).vertices;
            (brep.face(f).loops.len() == 1 && edges.len() == 1 && a == b).then_some((f, edge))
        })
        .collect();
    let [front, back] = caps[..] else {
        return Err(not("two of them need one closed edge each"));
    };
    let rim = faces.iter().find(|&&f| f != front.0 && f != back.0);
    let joins = rim.is_some_and(|&f| {
        let edges = edges_of(brep, f);
        edges.contains(&front.1) && edges.contains(&back.1)
    });
    if !joins {
        return Err(not("the third face does not join the other two"));
    }
    Ok([front, back])
}

/// A closed edge as a circle: its centre, radius, and the normal it winds about.
struct Circle {
    centre: V,
    radius: f64,
    normal: V,
}

fn circle(brep: &Brep, name: &str, edge: EdgeId) -> Result<Circle, Error> {
    let e = brep.edge(edge);
    let curve = brep.curve3d(e.curve);
    let (t0, t1) = (e.domain.0.value(), e.domain.1.value());
    let points = (0..=RIM_SAMPLES)
        .map(|k| {
            let t = t0 + (t1 - t0) * k as f64 / RIM_SAMPLES as f64;
            curve
                .evaluate(Param::new(t))
                .map(xyz)
                .map_err(|e| failed(name, e))
        })
        .collect::<Result<Vec<V>, Error>>()?;
    // The centroid of the chords, weighted by length: the parameter need not run evenly with the angle.
    let (mut sum, mut length) = ([0.0; 3], 0.0);
    for w in points.windows(2) {
        let l = norm(sub(w[1], w[0]));
        sum = add_scaled(sum, l / 2.0, add_scaled(w[0], 1.0, w[1]));
        length += l;
    }
    let centre = add_scaled([0.0; 3], 1.0 / length, sum);
    let mut normal = [0.0; 3];
    for w in points.windows(2) {
        normal = add_scaled(normal, 1.0, cross(sub(w[0], centre), sub(w[1], centre)));
    }
    let radius = (points[1..].iter())
        .map(|&p| norm(sub(p, centre)))
        .sum::<f64>()
        / RIM_SAMPLES as f64;
    Ok(Circle {
        centre,
        radius,
        normal: unit(normal),
    })
}

/// The least-squares sphere centred on the axis through `origin` along `n` that fits `face`: the height of its
/// vertex along `n` from `origin` and its signed radius (`Profile::Sphere`).
fn sphere(brep: &Brep, name: &str, face: FaceId, origin: V, n: V) -> Result<(f64, Profile), Error> {
    let surface = brep.surface(brep.face(face).surface);
    if matches!(surface.analytic(), Some(Analytic::Plane { .. })) {
        return Err(refused(
            name,
            "has a flat cap, not two spherical caps and a rim",
        ));
    }
    let ((u0, u1), (v0, v1)) = surface.domains();
    let at = |a: Param, b: Param, k: usize| {
        Param::new(a.value() + (b.value() - a.value()) * k as f64 / CAP_STEPS as f64)
    };
    // (height, distance from the axis squared) of the surface's samples on the face.
    let mut samples = Vec::new();
    for i in 0..=CAP_STEPS {
        for j in 0..=CAP_STEPS {
            let p = surface
                .evaluate(at(u0, u1, i), at(v0, v1, j))
                .map_err(|e| failed(name, e))?;
            // Off the face, the closest point is on the face's edge, away from `p`.
            let near = query::closest_point(brep, face, p).map_err(|e| failed(name, e))?;
            if near.distance.value() <= PROBE.length().value() {
                let d = sub(xyz(p), origin);
                let z = dot(d, n);
                samples.push((z, dot(d, d) - z * z));
            }
        }
    }
    // `r^2 + (z - centre)^2 = rho^2` is linear in `centre` and `rho^2 - centre^2`; heights from their mean.
    let count = samples.len() as f64;
    let mean = samples.iter().map(|s| s.0).sum::<f64>() / count;
    let (mut zz, mut zq, mut q) = (0.0, 0.0, 0.0);
    for &(z, r2) in &samples {
        let dz = z - mean;
        zz += dz * dz;
        zq += dz * (r2 + dz * dz);
        q += r2 + dz * dz;
    }
    let centre = zq / (2.0 * zz);
    let rho = (q / count + centre * centre).sqrt();
    if !(centre.is_finite() && rho.is_finite()) {
        return Err(failed(name, "no sphere fits a cap"));
    }
    // The cap is on the side of the centre its samples are: `z - mean` averages 0.
    let radius = if centre > 0.0 { rho } else { -rho };
    let profile = Profile::Sphere {
        radius: Length::new(radius),
    };
    Ok((mean + centre - radius, profile))
}

/// The name of `points` within `PROBE` of `face`, if one is.
fn cap_name(
    brep: &Brep,
    name: &str,
    face: FaceId,
    points: &[(String, Point3)],
) -> Result<Option<String>, Error> {
    let mut found: Option<&String> = None;
    for (tag, at) in points {
        let near = query::closest_point(brep, face, *at).map_err(|e| failed(name, e))?;
        if near.distance.value() <= PROBE.length().value()
            && let Some(other) = found.replace(tag)
        {
            return Err(refused(
                name,
                &format!("has a cap with two names, {other:?} and {tag:?}"),
            ));
        }
    }
    Ok(found.cloned())
}

/// Spaces the rim's rows evenly between its two moved edges, as Gmsh's transfinite quads on the part around the lens
/// are: left at the fitted disc's heights they are a few um off the barrel's, past what a weld may move.
fn even_rim_rows(mesh: &mut VolumeMesh, name: &str, rows: usize) {
    // Each rim quad goes around the rim from its node 0 to 1 and across it, front to back, from 0 to 3.
    let quads = &mesh.boundary_quads[&format!("{name}:rim")];
    let up: BTreeMap<usize, usize> = quads.iter().map(|q| (q[0], q[3])).collect();
    let behind: BTreeSet<usize> = up.values().copied().collect();
    for &start in up.keys().filter(|n| !behind.contains(n)) {
        let column: Vec<usize> =
            std::iter::successors(Some(start), |n| up.get(n).copied()).collect();
        let (first, last) = (xyz(mesh.nodes[start]), xyz(mesh.nodes[column[rows]]));
        for (j, &node) in column.iter().enumerate().take(rows).skip(1) {
            let step = add_scaled([0.0; 3], j as f64 / rows as f64, sub(last, first));
            mesh.nodes[node] = point(add_scaled(first, 1.0, step));
        }
    }
}

/// Meshes the lens `brep`, a solid of two spherical caps and a rim as `rumi_step::read` gives it, as Hex8 with
/// Wedge6 on the axis, every cell in region `name`. `points` are named points (`<stem>.faces.json`): a cap takes the
/// name whose point is within `PROBE` of it, else `<name>:front` or `<name>:back` (the first or second cap of the
/// solid). The other points are not read. Every cap node is on the solid's own cap, a rim node of a cap on its edge,
/// and the rim's rows between the caps are evenly spaced.
///
/// # Errors
/// [`Error::InvalidInput`] for `max_edge` not positive and finite, a solid that is not two curved caps and a rim, or a
/// cap two points name; [`Error::Part`] when the fitted disc is refused; [`Error::Failed`] when a surface cannot be
/// evaluated (`"step lens"`) or a cell fails `validate_cells` (`"map"` for a folded cell).
pub fn mesh_step_lens(
    brep: &Brep,
    name: &str,
    points: &[(String, Point3)],
    max_edge: Length,
) -> Result<StepLens, Error> {
    let h = max_edge.value();
    if !(h.is_finite() && h > 0.0) {
        return Err(Error::InvalidInput(format!(
            "max_edge {h} mm is not positive and finite"
        )));
    }
    let [front, back] = caps_of(brep, name)?;
    let rims = [circle(brep, name, front.1)?, circle(brep, name, back.1)?];
    // The axis runs from the front rim circle to the back one.
    let along = |n: V, towards: V| {
        if dot(n, towards) < 0.0 {
            add_scaled([0.0; 3], -1.0, n)
        } else {
            n
        }
    };
    let across = sub(rims[1].centre, rims[0].centre);
    let first = along(rims[0].normal, across);
    let n = unit(add_scaled(first, 1.0, along(rims[1].normal, first)));
    let middle = add_scaled(rims[0].centre, 0.5, across);
    let a = (rims[0].radius + rims[1].radius) / 2.0;

    // The seam: where each rim circle starts, and Gmsh's with it.
    let seam = |edge: EdgeId| xyz(brep.vertex(brep.edge(edge).vertices[0]).point);
    let height = dot(sub(seam(back.1), seam(front.1)), n);
    let out = sub(seam(front.1), middle);
    let x = unit(add_scaled(out, -dot(out, n), n));

    let (v0, front_profile) = sphere(brep, name, front.0, middle, n)?;
    let (v1, back_profile) = sphere(brep, name, back.0, middle, n)?;
    let vector = |v: V| Vector3 {
        x: Length::new(v[0]),
        y: Length::new(v[1]),
        z: Length::new(v[2]),
    };
    let origin = add_scaled(middle, v0, n);
    let cap = |profile| CapFace {
        profile,
        cap_radius: None,
    };
    let disc = CappedDisc {
        name: name.to_string(),
        frame: Frame {
            origin: point(origin),
            x_axis: vector(x),
            z_axis: vector(n),
        },
        radius: Length::new(a),
        thickness: Length::new(v1 - v0),
        front: cap(front_profile),
        back: cap(back_profile),
        front_tag: cap_name(brep, name, front.0, points)?,
        back_tag: cap_name(brep, name, back.0, points)?,
    };

    let sectors = (4 * ((2.0 * PI * a / (4.0 * h)).ceil() as usize)).max(8);
    // Less `COINCIDENT`: a height of a whole number of half cells, read back a round-off over, takes no row more.
    let rows = ((2.0 * (height - COINCIDENT.length().value()) / h).ceil() as usize).max(1);
    let sizes = Sizes {
        max_edge,
        sectors: Some(sectors),
    };
    let mut mesh = mesh_with_rows(&disc, &sizes, Some(rows))?;
    for (face, tag) in [
        (front.0, disc.front_face_tag()),
        (back.0, disc.back_face_tag()),
    ] {
        for node in mesh.face_nodes(&tag, false) {
            let near =
                query::closest_point(brep, face, mesh.nodes[node]).map_err(|e| failed(name, e))?;
            mesh.nodes[node] = near.point;
        }
    }
    even_rim_rows(&mut mesh, name, rows);
    check_cells(&mesh)?;
    Ok(StepLens {
        mesh,
        sectors,
        rows,
        radius: disc.radius,
    })
}
