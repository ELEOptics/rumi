//! The thin-wall cap's feature points (spec E4-05, row graded-surface; the user's "Thin-wall cap, prototype",
//! 2026-12-19): a wall's thickness read from a surface meshed at h, by casting a ray from each triangle's centroid into
//! the material along its inward normal to the first opposed triangle (normals within `MESH_THIN_OPPOSED` of
//! anti-parallel). By default a wall of thickness t gives a feature point of size `MESH_THIN_K` times t at the centroid, where that is
//! under h and not under `MESH_THIN_LEAST` times h (a thinner wall costs too much to grade, and is left at h); one is kept
//! per cell of side `MESH_THIN_CELL` times h, the one of least size.
//!
//! The ray test is an `f64` test (Moller and Trumbore 1997): it only chooses where the surface is refined, never a
//! topological decision (ADR-0007), as spec E4-08's "The `f64` decision" reads for encroachment. A misjudged hit
//! refines a wall a little more or less.

use crate::ThinWalls;
use rumi_core::tolerance::{MESH_THIN_CELL, MESH_THIN_OPPOSED};
use rumi_mesh::SurfaceMesh;
use std::collections::HashMap;

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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

/// The distance along `d` (unit) from `o` to the triangle `p`, if the ray hits it at a positive distance.
fn hit(o: V, d: V, p: [V; 3]) -> Option<f64> {
    let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let q = cross(d, e2);
    let det = dot(e1, q);
    if det == 0.0 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, p[0]);
    let u = dot(s, q) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let r = cross(s, e1);
    let v = dot(d, r) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let l = dot(e2, r) * inv;
    (l > 0.0).then_some(l)
}

/// [`points_of`] at the default walls.
#[cfg(test)]
pub(crate) fn points(m: &SurfaceMesh, h: f64) -> (Vec<V>, Vec<f64>) {
    points_of(m, h, &ThinWalls::default())
}

/// The feature points of the walls of `m`, meshed at `h`, and their sizes, `walls.size_per_thickness` times each wall's
/// thickness where that is under `h` and the wall is not thinner than `walls.thinnest_per_size` times `h`, in cell order.
pub(crate) fn points_of(m: &SurfaceMesh, h: f64, walls: &ThinWalls) -> (Vec<V>, Vec<f64>) {
    let k = walls.size_per_thickness.value();
    // A wall h / k thick or more asks for no size under h, so the ray stops there. The least size is taken in this order because
    // the default's product is `MESH_THIN_LEAST` to the bit.
    let (reach, least) = (h / k, k * walls.thinnest_per_size.value() * h);
    let opposed = -MESH_THIN_OPPOSED.radians().cos();
    let pos: Vec<V> = m
        .nodes
        .iter()
        .map(|p| [p.x.value(), p.y.value(), p.z.value()])
        .collect();
    let tris: Vec<(&str, [usize; 3])> = m
        .boundary
        .iter()
        .flat_map(|(g, ts)| ts.iter().map(move |t| (g.as_str(), *t)))
        .collect();
    let g = MESH_THIN_CELL.value() * h;
    let cell = |x: V| [0, 1, 2].map(|i| (x[i] / g).floor() as i64);
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    // The cells the triangles are in, over which no ray need look: it may reach far past the part.
    let mut span = [[i64::MAX; 3], [i64::MIN; 3]];
    let mut normal = Vec::with_capacity(tris.len());
    for (i, (_, t)) in tris.iter().enumerate() {
        let p = t.map(|v| pos[v]);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let l = dot(n, n).sqrt();
        normal.push(if l > 0.0 { n.map(|x| x / l) } else { [0.0; 3] });
        let lo = cell([0, 1, 2].map(|k| p[0][k].min(p[1][k]).min(p[2][k])));
        let hi = cell([0, 1, 2].map(|k| p[0][k].max(p[1][k]).max(p[2][k])));
        for k in 0..3 {
            span[0][k] = span[0][k].min(lo[k]);
            span[1][k] = span[1][k].max(hi[k]);
        }
        for a in lo[0]..=hi[0] {
            for b in lo[1]..=hi[1] {
                for c in lo[2]..=hi[2] {
                    grid.entry([a, b, c]).or_default().push(i);
                }
            }
        }
    }
    let mut seen = vec![usize::MAX; tris.len()];
    let mut best_in: HashMap<[i64; 3], (V, f64)> = HashMap::new();
    for (i, (_, t)) in tris.iter().enumerate() {
        let n = normal[i];
        if n == [0.0; 3] {
            continue;
        }
        let p = t.map(|v| pos[v]);
        let o = [0, 1, 2].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
        let d = n.map(|x| -x);
        let e = [0, 1, 2].map(|k| o[k] + reach * d[k]);
        let lo = cell([0, 1, 2].map(|k| o[k].min(e[k])));
        let hi = cell([0, 1, 2].map(|k| o[k].max(e[k])));
        let lo = [0, 1, 2].map(|k| lo[k].max(span[0][k]));
        let hi = [0, 1, 2].map(|k| hi[k].min(span[1][k]));
        let mut best: Option<(f64, usize)> = None;
        for a in lo[0]..=hi[0] {
            for b in lo[1]..=hi[1] {
                for c in lo[2]..=hi[2] {
                    for &j in grid.get(&[a, b, c]).into_iter().flatten() {
                        if seen[j] == i || j == i {
                            continue;
                        }
                        seen[j] = i;
                        let u = tris[j].1;
                        if u.iter().any(|v| t.contains(v)) || dot(normal[j], n) > opposed {
                            continue;
                        }
                        if let Some(l) = hit(o, d, u.map(|v| pos[v]))
                            && l < reach
                            && best.is_none_or(|(b, _)| l < b)
                        {
                            best = Some((l, j));
                        }
                    }
                }
            }
        }
        let Some((t_wall, _)) = best else { continue };
        let size = k * t_wall;
        if size < h && size >= least {
            let slot = best_in.entry(cell(o)).or_insert((o, f64::INFINITY));
            if size < slot.1 {
                *slot = (o, size);
            }
        }
    }
    let mut cells: Vec<_> = best_in.into_iter().collect();
    cells.sort_by_key(|(c, _)| *c);
    cells.into_iter().map(|(_, (p, s))| (p, s)).unzip()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::{MESH_THIN_K, MESH_THIN_LEAST};
    use rumi_core::units::Ratio;
    use rumi_core::{Length, Point3};

    /// A box 10 x 10 x `t` mm, outward-wound, two triangles a face.
    fn slab(t: f64) -> SurfaceMesh {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let nodes = vec![
            p(0.0, 0.0, 0.0),
            p(10.0, 0.0, 0.0),
            p(10.0, 10.0, 0.0),
            p(0.0, 10.0, 0.0),
            p(0.0, 0.0, t),
            p(10.0, 0.0, t),
            p(10.0, 10.0, t),
            p(0.0, 10.0, t),
        ];
        let faces: [(&str, [[usize; 3]; 2]); 6] = [
            ("bottom", [[0, 2, 1], [0, 3, 2]]),
            ("top", [[4, 5, 6], [4, 6, 7]]),
            ("y0", [[0, 1, 5], [0, 5, 4]]),
            ("x1", [[1, 2, 6], [1, 6, 5]]),
            ("y1", [[2, 3, 7], [2, 7, 6]]),
            ("x0", [[3, 0, 4], [3, 4, 7]]),
        ];
        SurfaceMesh {
            nodes,
            boundary: faces
                .into_iter()
                .map(|(g, ts)| (g.to_string(), ts.to_vec()))
                .collect(),
            shells: vec![faces.map(|(g, _)| g.to_string()).to_vec()],
            genus: vec![0],
        }
    }

    /// Given a 10 x 10 mm slab 1 mm thick meshed at h = 10 mm; when its thin walls are read; then the top and bottom
    /// faces each see the other 1 mm across, so every feature point has the size `MESH_THIN_K` x 1 mm and lies on one of
    /// them, while the sides, 10 mm apart (not under h), give none. A slab 3 mm thick gives both centroids of both faces. A slab 4 mm thick gives none: 3 x 4 = 12 mm is not
    /// under h.
    /// oracle: closed-form the ray from a centroid of z = 1 along -z meets z = 0 at 1 mm, and the reverse; the side
    /// walls are h apart, and 3 h is not under h
    #[test]
    fn a_slab_thinner_than_h_over_k_gives_feature_points_of_k_times_its_thickness_on_its_faces() {
        let (pts, sizes) = points(&slab(1.0), 10.0);
        assert!(!pts.is_empty());
        assert_eq!(pts.len(), sizes.len());
        for (p, s) in pts.iter().zip(&sizes) {
            assert_eq!(*s, MESH_THIN_K.value());
            assert!(p[2] == 0.0 || p[2] == 1.0, "{p:?} on the top or bottom");
        }
        // At 3 mm the two faces are in different cells of h / 4, so each keeps the points of its own two centroids.
        let (pts, sizes) = points(&slab(3.0), 10.0);
        let on = |z: f64| pts.iter().filter(|p| p[2] == z).count();
        assert_eq!((pts.len(), on(0.0), on(3.0)), (4, 2, 2));
        assert_eq!(sizes, vec![MESH_THIN_K.value() * 3.0; 4]);
        assert_eq!(points(&slab(4.0), 10.0), (vec![], vec![]));
    }

    /// Given 10 x 10 mm slabs meshed at h = 10 mm, one whose 3 t is just over `MESH_THIN_LEAST` x h and one just under;
    /// when their thin walls are read; then the first gives points and the second none.
    /// oracle: closed-form t = 0.1 x 10 / 3 = 1/3 mm divides them
    #[test]
    fn a_wall_too_thin_for_the_least_size_gives_no_feature_point() {
        let t = MESH_THIN_LEAST.value() * 10.0 / MESH_THIN_K.value();
        assert!(!points(&slab(1.01 * t), 10.0).0.is_empty());
        assert_eq!(points(&slab(0.99 * t), 10.0), (vec![], vec![]));
    }

    /// Given a slab 2 mm thick meshed at 5 mm; when its walls are to have elements of a tiny part of their thickness, so that a ray may
    /// run nearly without end; then the search stops where the slab does: every wall point asks for that part of 2 mm, or of 10 mm
    /// from side to side, or, where the wall must be far thicker than the slab, there is none.
    /// oracle: closed-form the slab's sides, 2 and 10 mm, times the size per thickness
    #[test]
    fn a_ray_ends_where_the_part_does() {
        let walls = |k: f64, m: f64| ThinWalls {
            size_per_thickness: Ratio::new(k),
            thinnest_per_size: Ratio::new(m),
        };
        for k in [1e-9, 1e-300, 1e-310] {
            let (at, sizes) = points_of(&slab(2.0), 5.0, &walls(k, 0.0));
            assert!(!at.is_empty(), "{k}");
            assert!(sizes.contains(&(k * 2.0)), "{k}: {sizes:?}");
            assert!(
                (sizes.iter()).all(|s| [k * 2.0, k * 10.0].contains(s)),
                "{k}: {sizes:?}"
            );
        }
        assert!(
            points_of(&slab(2.0), 5.0, &walls(0.001, 999.0))
                .0
                .is_empty()
        );
    }
}
