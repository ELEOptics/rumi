//! Axisymmetric mesher (spec E4-13, roadmap row AW, R9): a [`CappedDisc`]'s half-section in `(r, z)` mapped onto
//! structured quads by transfinite interpolation (Gordon and Hall 1973) over one block, or two cut at the smaller seat
//! radius, then revolved about the part's axis: a quad off the axis becomes Hex8 cells, a quad with a side on the axis
//! Wedge6 cells (ADR-0058's layout). No triangulation and no Delaunay step. The boundary faces carry the part's tags
//! (spec E4-18): the two caps', `<name>:rim`, `<name>:seat0` and `<name>:seat1`.

use std::f64::consts::PI;

use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_parts::{CappedDisc, PartError, Profile};
use rumi_validate::{BrepChecks, Check, validate_cells};

/// How finely to mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// The target edge length `h`, in the section and along the rim's circumference; positive and finite.
    pub max_edge: Length,
    /// The number of sectors about the axis: a multiple of 4, at least 8. `None` is `4 ceil(2 pi a / (4 h))`, at
    /// least 8, `a` the rim radius.
    pub sectors: Option<usize>,
}

/// Why a capped disc was not meshed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    /// A size no mesh can have (`max_edge` not positive and finite, or `sectors` under 8 or not a multiple of 4), or
    /// a STEP solid that [`mesh_step_lens`](crate::axi_step::mesh_step_lens) refuses.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The mesh was built but fails a check: `what` is `"map"` when the transfinite map folds a cell (a Jacobian
    /// not positive at a corner; a smaller `h` may help), `"cells"` for any other cell check, which is a defect here.
    #[error("{what} failed: {detail}")]
    Failed {
        /// Which step.
        what: &'static str,
        /// The checker's report.
        detail: String,
    },
    /// The part's own refusal (`CappedDisc::build`).
    #[error(transparent)]
    Part(#[from] PartError),
}

/// One cap or flat face of the section: its height at the axis (`v`), signed sphere radius (`None` flat), reach.
#[derive(Debug, Clone, Copy)]
struct Cap {
    v: f64,
    radius: Option<f64>,
    reach: f64,
}

impl Cap {
    fn z(self, r: f64) -> f64 {
        match self.radius {
            None => self.v,
            Some(rr) => self.v + rr - rr.signum() * (rr * rr - r * r).sqrt(),
        }
    }
}

/// A piece of a section side, from `t = 0` to `t = 1`, with the tag of the faces it sweeps.
#[derive(Debug, Clone)]
enum Curve {
    Line {
        from: [f64; 2],
        to: [f64; 2],
    },
    /// The arc of the sphere of signed radius `radius` centred on the axis at `centre`, between the polar angles
    /// `phi0` and `phi1` measured from the axis: `r = |R| sin phi`, `z = centre - R cos phi`.
    Arc {
        centre: f64,
        radius: f64,
        phi0: f64,
        phi1: f64,
    },
}

impl Curve {
    fn at(&self, t: f64) -> [f64; 2] {
        match *self {
            Curve::Line { from, to } => {
                if t == 1.0 {
                    to
                } else {
                    [
                        from[0] + t * (to[0] - from[0]),
                        from[1] + t * (to[1] - from[1]),
                    ]
                }
            }
            Curve::Arc {
                centre,
                radius,
                phi0,
                phi1,
            } => {
                let phi = phi0 + t * (phi1 - phi0);
                [radius.abs() * phi.sin(), centre - radius * phi.cos()]
            }
        }
    }

    fn length(&self) -> f64 {
        match *self {
            Curve::Line { from, to } => (to[0] - from[0]).hypot(to[1] - from[1]),
            Curve::Arc {
                radius, phi0, phi1, ..
            } => radius.abs() * (phi1 - phi0).abs(),
        }
    }
}

/// A piece of a cap or seat side between radii `r0 < r1`, tagged `tag`.
#[derive(Debug, Clone)]
struct Piece {
    curve: Curve,
    tag: String,
    segments: usize,
}

/// The piece of `cap` from `r0` to `r1`.
fn cap_piece(cap: Cap, r0: f64, r1: f64, tag: &str) -> Piece {
    let curve = match cap.radius {
        None => Curve::Line {
            from: [r0, cap.v],
            to: [r1, cap.v],
        },
        Some(rr) => Curve::Arc {
            centre: cap.v + rr,
            radius: rr,
            phi0: (r0 / rr.abs()).asin(),
            phi1: (r1 / rr.abs()).asin(),
        },
    };
    Piece {
        curve,
        tag: tag.to_string(),
        segments: 0,
    }
}

/// The pieces of a cap side (`cap`, then its seat when it stops short of the rim `a`) from `r0` to `a`.
fn boundary(cap: Cap, r0: f64, a: f64, cap_tag: &str, seat_tag: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    if r0 < cap.reach {
        out.push(cap_piece(cap, r0, cap.reach, cap_tag));
    }
    if cap.reach < a {
        let z = cap.z(cap.reach);
        out.push(Piece {
            curve: Curve::Line {
                from: [r0.max(cap.reach), z],
                to: [a, z],
            },
            tag: seat_tag.to_string(),
            segments: 0,
        });
    }
    out
}

fn count(length: f64, h: f64) -> usize {
    ((length / h).ceil() as usize).max(1)
}

/// Gives each piece `ceil(L / h)` segments, then makes `a` and `b` (a block's opposite sides) equal in total by
/// adding the deficit to the smaller side's longest piece.
fn match_counts(a: &mut [Piece], b: &mut [Piece], h: f64) {
    for p in a.iter_mut().chain(b.iter_mut()) {
        p.segments = count(p.curve.length(), h);
    }
    let (na, nb): (usize, usize) = (
        a.iter().map(|p| p.segments).sum(),
        b.iter().map(|p| p.segments).sum(),
    );
    let (short, deficit) = if na < nb { (a, nb - na) } else { (b, na - nb) };
    if deficit > 0 {
        let longest = short
            .iter_mut()
            .max_by(|x, y| x.curve.length().total_cmp(&y.curve.length()))
            .expect("a side has a piece");
        longest.segments += deficit;
    }
}

/// The side's nodes (`n + 1` for `n` segments), each piece at equal length, and the tag of each segment.
fn nodes(pieces: &[Piece]) -> (Vec<[f64; 2]>, Vec<String>) {
    let mut pts = vec![pieces[0].curve.at(0.0)];
    let mut tags = Vec::new();
    for p in pieces {
        for k in 1..=p.segments {
            pts.push(p.curve.at(k as f64 / p.segments as f64));
            tags.push(p.tag.clone());
        }
    }
    (pts, tags)
}

/// A vertical side from `(r, z0)` to `(r, z1)` in `n` equal segments.
fn vertical(r: f64, z0: f64, z1: f64, n: usize) -> Vec<[f64; 2]> {
    let line = Curve::Line {
        from: [r, z0],
        to: [r, z1],
    };
    (0..=n).map(|k| line.at(k as f64 / n as f64)).collect()
}

/// The transfinite (bilinearly blended Coons) map of a block with sides `bottom`, `top` (`n + 1` nodes each, left
/// to right) and `left`, `right` (`m + 1` each, bottom to top): `grid[j][i]`, the sides' own nodes on the border.
fn transfinite(
    bottom: &[[f64; 2]],
    top: &[[f64; 2]],
    left: &[[f64; 2]],
    right: &[[f64; 2]],
) -> Vec<Vec<[f64; 2]>> {
    let (n, m) = (bottom.len() - 1, left.len() - 1);
    let (p00, p10, p01, p11) = (bottom[0], bottom[n], top[0], top[n]);
    (0..=m)
        .map(|j| {
            (0..=n)
                .map(|i| {
                    if j == 0 {
                        return bottom[i];
                    }
                    if j == m {
                        return top[i];
                    }
                    if i == 0 {
                        return left[j];
                    }
                    if i == n {
                        return right[j];
                    }
                    let (u, v) = (i as f64 / n as f64, j as f64 / m as f64);
                    let mix = |k: usize| {
                        (1.0 - v) * bottom[i][k]
                            + v * top[i][k]
                            + (1.0 - u) * left[j][k]
                            + u * right[j][k]
                            - ((1.0 - u) * (1.0 - v) * p00[k]
                                + u * (1.0 - v) * p10[k]
                                + (1.0 - u) * v * p01[k]
                                + u * v * p11[k])
                    };
                    [mix(0), mix(1)]
                })
                .collect()
        })
        .collect()
}

/// The section's structured grid: `grid[j][i]` (`i` outward from the axis, `j` from the front to the back) and the
/// tags of the bottom, top and right segments.
struct Section {
    grid: Vec<Vec<[f64; 2]>>,
    bottom_tags: Vec<String>,
    top_tags: Vec<String>,
    rim_tag: String,
}

/// The section of `disc` at size `h`, with `rows` cells from cap to cap; `None` is the thickest place's count.
fn section(disc: &CappedDisc, h: f64, rows: Option<usize>) -> Section {
    let a = disc.radius.value();
    let t = disc.thickness.value();
    let cap = |profile: Profile, v: f64, reach: Option<Length>| Cap {
        v,
        radius: match profile {
            Profile::Flat => None,
            Profile::Sphere { radius } => Some(radius.value()),
        },
        reach: reach.map_or(a, Length::value),
    };
    let front = cap(disc.front.profile, 0.0, disc.front.cap_radius);
    let back = cap(disc.back.profile, t, disc.back.cap_radius);
    let (front_tag, back_tag) = (disc.front_face_tag(), disc.back_face_tag());
    let (seat0, seat1, rim) = (
        format!("{}:seat0", disc.name),
        format!("{}:seat1", disc.name),
        format!("{}:rim", disc.name),
    );
    let c = front.reach.min(back.reach);
    let zf = |r: f64| front.z(r.min(front.reach));
    let zb = |r: f64| back.z(r.min(back.reach));

    // Block A: from the axis to the cut at `c` (the whole section when there is no seat).
    let mut bottom_a = vec![cap_piece(front, 0.0, c, &front_tag)];
    let mut top_a = vec![cap_piece(back, 0.0, c, &back_tag)];
    match_counts(&mut bottom_a, &mut top_a, h);
    // Block B: from the cut to the rim, when a seat makes one.
    let mut b_sides = (c < a).then(|| {
        let mut bottom = boundary(front, c, a, &front_tag, &seat0);
        let mut top = boundary(back, c, a, &back_tag, &seat1);
        match_counts(&mut bottom, &mut top, h);
        (bottom, top)
    });
    let m = rows.unwrap_or_else(|| {
        count(t, h)
            .max(count(zb(c) - zf(c), h))
            .max(count(zb(a) - zf(a), h))
    });

    let (ba, ba_tags) = nodes(&bottom_a);
    let (ta, ta_tags) = nodes(&top_a);
    let axis = vertical(0.0, 0.0, t, m);
    let cut = vertical(c, zf(c), zb(c), m);
    let mut grid = transfinite(&ba, &ta, &axis, &cut);
    let (mut bottom_tags, mut top_tags) = (ba_tags, ta_tags);
    if let Some((bottom, top)) = b_sides.as_mut() {
        let (bb, bb_tags) = nodes(bottom);
        let (tb, tb_tags) = nodes(top);
        let outer = vertical(a, zf(a), zb(a), m);
        let block = transfinite(&bb, &tb, &cut, &outer);
        for (row, more) in grid.iter_mut().zip(block) {
            row.extend(more.into_iter().skip(1));
        }
        bottom_tags.extend(bb_tags);
        top_tags.extend(tb_tags);
    }
    Section {
        grid,
        bottom_tags,
        top_tags,
        rim_tag: rim,
    }
}

/// Meshes `disc` as Hex8 with Wedge6 on the axis (spec E4-13), every cell in region `disc.name`.
///
/// # Errors
/// [`Error::InvalidInput`] for `sizes` no mesh can have; [`Error::Part`] when [`CappedDisc::build`] refuses the
/// disc; [`Error::Failed`] when a cell fails [`validate_cells`] (`"map"`: a Jacobian not positive).
pub fn mesh_capped_disc(disc: &CappedDisc, sizes: &Sizes) -> Result<VolumeMesh, Error> {
    mesh_with_rows(disc, sizes, None)
}

/// [`mesh_capped_disc`] with the section's rows, cap to cap, given (at least 1).
pub(crate) fn mesh_with_rows(
    disc: &CappedDisc,
    sizes: &Sizes,
    rows: Option<usize>,
) -> Result<VolumeMesh, Error> {
    let h = sizes.max_edge.value();
    if !(h.is_finite() && h > 0.0) {
        return Err(Error::InvalidInput(format!(
            "max_edge {h} mm is not positive and finite"
        )));
    }
    if let Some(s) = sizes.sectors
        && (s < 8 || s % 4 != 0)
    {
        return Err(Error::InvalidInput(format!(
            "sectors {s} is under 8 or not a multiple of 4"
        )));
    }
    disc.build(BrepChecks)?;
    let a = disc.radius.value();
    let s = sizes
        .sectors
        .unwrap_or_else(|| (4 * ((2.0 * PI * a / (4.0 * h)).ceil() as usize)).max(8));
    let sec = section(disc, h, rows);
    let (n, m) = (sec.grid[0].len() - 1, sec.grid.len() - 1);

    // Nodes: an axis node once, any other once per sector.
    let f = &disc.frame;
    let unit = |v: rumi_core::units::Vector3| [v.x.value(), v.y.value(), v.z.value()];
    let (x, z) = (unit(f.x_axis), unit(f.z_axis));
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    let o = [f.origin.x.value(), f.origin.y.value(), f.origin.z.value()];
    let place = |r: f64, zz: f64, k: usize| {
        let theta = 2.0 * PI * k as f64 / s as f64;
        let (cx, sy) = (r * theta.cos(), r * theta.sin());
        let w = |d: usize| o[d] + cx * x[d] + sy * y[d] + zz * z[d];
        Point3 {
            x: Length::new(w(0)),
            y: Length::new(w(1)),
            z: Length::new(w(2)),
        }
    };
    let mut mesh = VolumeMesh::default();
    let mut ids = vec![vec![Vec::new(); n + 1]; m + 1];
    for (j, row) in sec.grid.iter().enumerate() {
        for (i, &[r, zz]) in row.iter().enumerate() {
            let copies = if i == 0 { 1 } else { s };
            for k in 0..copies {
                ids[j][i].push(mesh.nodes.len());
                mesh.nodes.push(place(if i == 0 { 0.0 } else { r }, zz, k));
            }
        }
    }
    let id = |i: usize, j: usize, k: usize| {
        if i == 0 {
            ids[j][0][0]
        } else {
            ids[j][i][k % s]
        }
    };

    // Cells, and the boundary faces each sweeps, wound outward.
    let mut tris: std::collections::BTreeMap<String, Vec<[usize; 3]>> = Default::default();
    let mut quads: std::collections::BTreeMap<String, Vec<[usize; 4]>> = Default::default();
    for j in 0..m {
        for i in 0..n {
            for k in 0..s {
                let (a0, b0, c0, d0) = (
                    id(i, j, k),
                    id(i + 1, j, k),
                    id(i + 1, j + 1, k),
                    id(i, j + 1, k),
                );
                let (a1, b1, c1, d1) = (
                    id(i, j, k + 1),
                    id(i + 1, j, k + 1),
                    id(i + 1, j + 1, k + 1),
                    id(i, j + 1, k + 1),
                );
                if i == 0 {
                    mesh.wedges.push([a0, b0, b1, d0, c0, c1]);
                    if j == 0 {
                        tris.entry(sec.bottom_tags[i].clone())
                            .or_default()
                            .push([a0, b1, b0]);
                    }
                    if j + 1 == m {
                        tris.entry(sec.top_tags[i].clone())
                            .or_default()
                            .push([d0, c0, c1]);
                    }
                } else {
                    mesh.hexes.push([a0, d0, c0, b0, a1, d1, c1, b1]);
                    if j == 0 {
                        quads
                            .entry(sec.bottom_tags[i].clone())
                            .or_default()
                            .push([a0, a1, b1, b0]);
                    }
                    if j + 1 == m {
                        quads
                            .entry(sec.top_tags[i].clone())
                            .or_default()
                            .push([d0, c0, c1, d1]);
                    }
                }
                if i + 1 == n {
                    quads
                        .entry(sec.rim_tag.clone())
                        .or_default()
                        .push([b0, b1, c1, c0]);
                }
            }
        }
    }
    // ADR-0058's cell order: the hexes, then the wedges.
    mesh.regions = vec![disc.name.clone(); mesh.hexes.len() + mesh.wedges.len()];
    mesh.boundary = tris;
    mesh.boundary_quads = quads;

    check_cells(&mesh)?;
    Ok(mesh)
}

/// [`validate_cells`] as this module's [`Error::Failed`].
pub(crate) fn check_cells(mesh: &VolumeMesh) -> Result<(), Error> {
    let report = validate_cells(mesh);
    if !report.is_pass() {
        let map = report
            .violations()
            .iter()
            .any(|v| v.check == Check::CellJacobian);
        return Err(Error::Failed {
            what: if map { "map" } else { "cells" },
            detail: report.to_string(),
        });
    }
    Ok(())
}
