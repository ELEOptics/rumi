//! Spec E4-07 step 6.0 (ADR-0035): the patches of the working surface and the segments between them.

use std::collections::{BTreeMap, BTreeSet};

use rumi_mesh::SurfaceMesh;
use rumi_predicates::{Orientation, orient3d};

/// A maximal set of same-tag, edge-connected triangles whose vertices are all exactly coplanar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Patch {
    /// The face tag of every triangle of the patch.
    pub tag: String,
    /// The triangles, as wound in the surface, in the order they were added.
    pub triangles: Vec<[usize; 3]>,
    /// The outline: sorted node pairs of the edges used by exactly one triangle of the patch, in order.
    /// An annulus has both its loops here.
    pub outline: Vec<[usize; 2]>,
}

/// The patches, ordered by their least triangle index (tags in string order, then the tag's own order), and the
/// segments, sorted node pairs in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Patches {
    pub patches: Vec<Patch>,
    pub segments: Vec<[usize; 2]>,
}

fn key(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

fn edges_of(t: [usize; 3]) -> [[usize; 2]; 3] {
    [key(t[0], t[1]), key(t[1], t[2]), key(t[2], t[0])]
}

/// Compute step 6.0 on `surface` (the working surface: planarized and pre-flipped).
pub(crate) fn patches(surface: &SurfaceMesh) -> Patches {
    let tris: Vec<(&str, [usize; 3])> = surface
        .boundary
        .iter()
        .flat_map(|(tag, ts)| ts.iter().map(move |&t| (tag.as_str(), t)))
        .collect();
    let mut by_edge: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
    for (i, &(_, t)) in tris.iter().enumerate() {
        for e in edges_of(t) {
            by_edge.entry(e).or_default().push(i);
        }
    }
    let coplanar = |seed: [usize; 3], t: [usize; 3]| {
        let p = |i: usize| surface.nodes[i];
        t.iter()
            .all(|&v| orient3d(p(seed[0]), p(seed[1]), p(seed[2]), p(v)) == Orientation::Zero)
    };
    let mut taken = vec![false; tris.len()];
    let mut out = Vec::new();
    for start in 0..tris.len() {
        if taken[start] {
            continue;
        }
        let (tag, seed) = tris[start];
        taken[start] = true;
        let mut members = vec![start];
        let mut next = 0;
        while next < members.len() {
            let t = tris[members[next]].1;
            next += 1;
            for e in edges_of(t) {
                for &n in &by_edge[&e] {
                    if !taken[n] && tris[n].0 == tag && coplanar(seed, tris[n].1) {
                        taken[n] = true;
                        members.push(n);
                    }
                }
            }
        }
        let mut uses: BTreeMap<[usize; 2], usize> = BTreeMap::new();
        for &m in &members {
            for e in edges_of(tris[m].1) {
                *uses.entry(e).or_default() += 1;
            }
        }
        out.push(Patch {
            tag: tag.to_string(),
            triangles: members.iter().map(|&m| tris[m].1).collect(),
            outline: uses
                .into_iter()
                .filter(|&(_, n)| n == 1)
                .map(|(e, _)| e)
                .collect(),
        });
    }
    // An edge inside a patch is used twice by it and is no segment; every other edge is on an outline.
    let segments: BTreeSet<[usize; 2]> = out.iter().flat_map(|p| p.outline.clone()).collect();
    Patches {
        patches: out,
        segments: segments.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Length, Point3};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn mesh(nodes: Vec<Point3>, faces: Vec<(&str, Vec<[usize; 3]>)>) -> SurfaceMesh {
        SurfaceMesh {
            nodes,
            shells: vec![faces.iter().map(|(t, _)| t.to_string()).collect()],
            boundary: faces.into_iter().map(|(t, v)| (t.to_string(), v)).collect(),
            genus: vec![0],
        }
    }

    // oracle: spec E4-07 step 6.0, "a box": one patch per face, the 12 box edges the segments, no face diagonal.
    #[test]
    fn a_box_has_six_patches_and_twelve_segments() {
        let mut nodes = Vec::new();
        for x in [0., 1.] {
            for y in [0., 1.] {
                for z in [0., 1.] {
                    nodes.push(p(x, y, z));
                }
            }
        }
        let s = mesh(
            nodes,
            vec![
                ("-x", vec![[0, 1, 3], [0, 3, 2]]),
                ("+x", vec![[4, 6, 7], [4, 7, 5]]),
                ("-y", vec![[0, 4, 5], [0, 5, 1]]),
                ("+y", vec![[2, 3, 7], [2, 7, 6]]),
                ("-z", vec![[0, 2, 6], [0, 6, 4]]),
                ("+z", vec![[1, 5, 7], [1, 7, 3]]),
            ],
        );
        let r = patches(&s);
        assert_eq!(r.patches.len(), 6);
        assert_eq!(r.segments.len(), 12);
        // The diagonals of -x (0,3), +x (4,7), -y (0,5), +y (2,7), -z (0,6), +z (1,7).
        for d in [[0, 3], [4, 7], [0, 5], [2, 7], [0, 6], [1, 7]] {
            assert!(!r.segments.contains(&d), "diagonal {d:?} is a segment");
        }
    }

    // oracle: spec E4-07 step 6.0 and its edge-case table, "a fan-triangulated cocircular cap": one patch, the rim its outline.
    #[test]
    fn a_fan_cap_is_one_patch_with_the_rim_as_outline() {
        let n = 16;
        let mut nodes = Vec::new();
        for z in [0., 1.] {
            for k in 0..n {
                let a = std::f64::consts::TAU * k as f64 / n as f64;
                nodes.push(p(a.cos(), a.sin(), z));
            }
        }
        let (c0, c1) = (nodes.len(), nodes.len() + 1);
        nodes.push(p(0., 0., 0.));
        nodes.push(p(0., 0., 1.));
        let bottom = (0..n).map(|k| [c0, (k + 1) % n, k]).collect();
        let top = (0..n).map(|k| [c1, n + k, n + (k + 1) % n]).collect();
        let mut side = Vec::new();
        for k in 0..n {
            let k1 = (k + 1) % n;
            side.push([k, k1, n + k1]);
            side.push([k, n + k1, n + k]);
        }
        let s = mesh(
            nodes,
            vec![("bottom", bottom), ("side", side), ("top", top)],
        );
        let r = patches(&s);
        for tag in ["bottom", "top"] {
            let caps: Vec<_> = r.patches.iter().filter(|q| q.tag == tag).collect();
            assert_eq!(caps.len(), 1, "{tag}");
            assert_eq!(caps[0].triangles.len(), n);
            assert_eq!(caps[0].outline.len(), n);
        }
        // No interior chord of a cap is a segment: only rim edges touch the caps' segments.
        assert!(r.segments.iter().all(|e| e[1] < 2 * n));
    }

    // oracle: spec E4-07 edge-case table, "a flat face whose nodes are coplanar only to an ulp" (tilted).
    #[test]
    fn a_node_one_ulp_off_the_plane_splits_the_pair() {
        let off = f64::from_bits(2.0f64.to_bits() + 1);
        let s = mesh(
            vec![p(0., 0., 0.), p(1., 0., 1.), p(1., 1., off), p(0., 1., 1.)],
            vec![("f", vec![[0, 1, 2], [0, 2, 3]])],
        );
        let r = patches(&s);
        assert_eq!(r.patches.len(), 2);
        assert!(r.segments.contains(&[0, 2]));
    }

    // oracle: spec E4-07 edge-case table, "a patch with a hole (an annulus)": one patch, both loops in the outline.
    #[test]
    fn an_annulus_is_one_patch_with_two_loops() {
        let nodes = vec![
            p(0., 0., 0.),
            p(4., 0., 0.),
            p(4., 4., 0.),
            p(0., 4., 0.),
            p(1., 1., 0.),
            p(3., 1., 0.),
            p(3., 3., 0.),
            p(1., 3., 0.),
        ];
        let tris = (0..4)
            .flat_map(|i| {
                let j = (i + 1) % 4;
                [[i, j, 4 + j], [i, 4 + j, 4 + i]]
            })
            .collect();
        let r = patches(&mesh(nodes, vec![("a", tris)]));
        assert_eq!(r.patches.len(), 1);
        assert_eq!(r.patches[0].outline.len(), 8);
        assert_eq!(r.segments.len(), 8);
    }
}
