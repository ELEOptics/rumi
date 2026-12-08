//! oracle: property ADR-0067's split of a conformal interface: each region of the split mesh, with the
//! interface's side as a tag, passes every `rumi-validate` mesh check on its own; the split adds exactly the
//! nodes the two regions shared (counted on the original mesh, independently of the split); every pair is
//! coincident; and putting each copy back on the node it copies gives the original mesh, Tet4 and Tet10, on a
//! scripted two-region box and on `two_slab.step` meshed by Gmsh.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use rumi_core::{Length, Point3};
use rumi_mesh::{Interface, VolumeMesh, split_interface};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use rumi_validate::Validate;

/// Outward faces of a positive tet (VTK_TETRA), as `rumi_fem`'s pressure load has them.
const OUTWARD: [[usize; 3]; 4] = [[1, 2, 3], [2, 0, 3], [0, 1, 3], [0, 2, 1]];

fn sorted(mut t: [usize; 3]) -> [usize; 3] {
    t.sort_unstable();
    t
}

/// `n × n × 2` Kuhn cells of side 1 mm: region `a` for z < 1, `b` above; boundary triangles tagged by box
/// face and wound outward; Tet10 with chord-midpoint mid-edge nodes when `quadratic`.
fn two_layer_box(n: usize, quadratic: bool) -> VolumeMesh {
    let node = |i: usize, j: usize, k: usize| (k * (n + 1) + j) * (n + 1) + i;
    let mut nodes = Vec::new();
    for k in 0..=2 {
        for j in 0..=n {
            for i in 0..=n {
                nodes.push(Point3 {
                    x: Length::new(i as f64),
                    y: Length::new(j as f64),
                    z: Length::new(k as f64),
                });
            }
        }
    }
    let (mut tets, mut regions) = (Vec::new(), Vec::new());
    for k in 0..2 {
        for j in 0..n {
            for i in 0..n {
                // The tet along axes p0, p1, p2 has the volume sign of the permutation: odd ones swap.
                for (perm, odd) in [
                    ([0, 1, 2], false),
                    ([0, 2, 1], true),
                    ([1, 0, 2], true),
                    ([1, 2, 0], false),
                    ([2, 0, 1], false),
                    ([2, 1, 0], true),
                ] {
                    let mut c = [i, j, k];
                    let mut tet = [node(i, j, k); 4];
                    for (step, &ax) in perm.iter().enumerate() {
                        c[ax] += 1;
                        tet[step + 1] = node(c[0], c[1], c[2]);
                    }
                    if odd {
                        tet.swap(2, 3);
                    }
                    tets.push(tet);
                    regions.push(if k == 0 { "a" } else { "b" }.to_string());
                }
            }
        }
    }
    let mut count: HashMap<[usize; 3], usize> = HashMap::new();
    for t in &tets {
        for local in OUTWARD {
            *count.entry(sorted(local.map(|i| t[i]))).or_default() += 1;
        }
    }
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for t in &tets {
        for local in OUTWARD {
            let tri = local.map(|i| t[i]);
            if count[&sorted(tri)] != 1 {
                continue;
            }
            for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
                let top = if axis == 2 { 2.0 } else { n as f64 };
                for (end, at) in [(0, 0.0), (1, top)] {
                    let c = |v: usize| [nodes[v].x, nodes[v].y, nodes[v].z][axis].value();
                    if tri.iter().all(|&v| c(v) == at) {
                        boundary
                            .entry(format!("{name}{end}"))
                            .or_default()
                            .push(tri);
                    }
                }
            }
        }
    }
    let mut mesh = VolumeMesh {
        nodes,
        tets,
        regions,
        boundary,
        ..Default::default()
    };
    if quadratic {
        let mut mids: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let mut mid = |nodes: &mut Vec<Point3>, p: usize, q: usize| {
            *mids.entry((p.min(q), p.max(q))).or_insert_with(|| {
                let (u, v) = (nodes[p], nodes[q]);
                let h = |s: Length, t: Length| Length::new(0.5 * (s.value() + t.value()));
                nodes.push(Point3 {
                    x: h(u.x, v.x),
                    y: h(u.y, v.y),
                    z: h(u.z, v.z),
                });
                nodes.len() - 1
            })
        };
        let tets = mesh.tets.clone();
        mesh.tet_mids = tets
            .iter()
            .map(|t| {
                [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]]
                    .map(|[p, q]| mid(&mut mesh.nodes, t[p], t[q]))
            })
            .collect();
        let boundary = mesh.boundary.clone();
        mesh.boundary_mids = boundary
            .iter()
            .map(|(tag, tris)| {
                let m = tris
                    .iter()
                    .map(|t| {
                        [[0, 1], [1, 2], [2, 0]].map(|[p, q]| mid(&mut mesh.nodes, t[p], t[q]))
                    })
                    .collect();
                (tag.clone(), m)
            })
            .collect();
    }
    mesh
}

/// `two_slab.step` (`metal` under `glass`) meshed by Gmsh at 5 mm.
fn two_slab(order: ElementOrder) -> VolumeMesh {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("rumi-split-{order:?}"));
    let _ = std::fs::remove_dir_all(&root);
    let spec = MeshSpec {
        size: Length::new(5.0),
        order,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    mesh_step_spec(&step, &spec, &root)
        .unwrap_or_else(|e| panic!("two_slab: {e}"))
        .1
}

/// Region `r` of `split` as a mesh of its own: its tets, the nodes they use (renumbered in ascending order),
/// the tags' triangles its tets own, and the interface's side as the tag `interface`, wound outward of `r`.
fn region(split: &VolumeMesh, iface: &Interface, r: &str) -> VolumeMesh {
    let quadratic = !split.tet_mids.is_empty();
    let tets: Vec<usize> = (0..split.tets.len())
        .filter(|&e| split.regions[e] == r)
        .collect();
    let mut used = BTreeSet::new();
    for &e in &tets {
        used.extend(split.tets[e]);
        if quadratic {
            used.extend(split.tet_mids[e]);
        }
    }
    let new: HashMap<usize, usize> = used.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    let map = |t: [usize; 3]| t.map(|n| new[&n]);
    let owned: BTreeSet<[usize; 3]> = tets
        .iter()
        .flat_map(|&e| OUTWARD.map(|l| sorted(l.map(|i| split.tets[e][i]))))
        .collect();
    let mut sub = VolumeMesh {
        nodes: used.iter().map(|&n| split.nodes[n]).collect(),
        tets: tets
            .iter()
            .map(|&e| split.tets[e].map(|n| new[&n]))
            .collect(),
        regions: tets.iter().map(|_| r.to_string()).collect(),
        tet_mids: if quadratic {
            tets.iter()
                .map(|&e| split.tet_mids[e].map(|n| new[&n]))
                .collect()
        } else {
            Vec::new()
        },
        ..Default::default()
    };
    for (tag, tris) in &split.boundary {
        for (i, t) in tris.iter().enumerate() {
            if owned.contains(&sorted(*t)) {
                sub.boundary.entry(tag.clone()).or_default().push(map(*t));
                if quadratic {
                    sub.boundary_mids
                        .entry(tag.clone())
                        .or_default()
                        .push(map(split.boundary_mids[tag][i]));
                }
            }
        }
    }
    let (side, mids, flip) = if r == iface.a {
        (&iface.a_side, &iface.a_mids, false)
    } else {
        (&iface.b_side, &iface.b_mids, true)
    };
    for (i, t) in side.iter().enumerate() {
        // Reversing (0, 1, 2) to (0, 2, 1) takes the mid-edge nodes of edges 2-0, 1-2, 0-1.
        let tri = if flip { [t[0], t[2], t[1]] } else { *t };
        sub.boundary
            .entry("interface".into())
            .or_default()
            .push(map(tri));
        if quadratic {
            let m = mids[i];
            let m = if flip { [m[2], m[1], m[0]] } else { m };
            sub.boundary_mids
                .entry("interface".into())
                .or_default()
                .push(map(m));
        }
    }
    sub
}

/// The nodes that a tet of `a` and a tet of `b` both use, mid-edge nodes included.
fn shared_nodes(mesh: &VolumeMesh, a: &str, b: &str) -> usize {
    let of = |r: &str| -> BTreeSet<usize> {
        (0..mesh.tets.len())
            .filter(|&e| mesh.regions[e] == r)
            .flat_map(|e| {
                let mids = mesh.tet_mids.get(e).map_or(&[][..], |m| &m[..]);
                mesh.tets[e].iter().chain(mids).copied().collect::<Vec<_>>()
            })
            .collect()
    };
    of(a).intersection(&of(b)).count()
}

fn check(mesh: &VolumeMesh, a: &str, b: &str) {
    let (split, iface) = split_interface(mesh, a, b).expect("splits");
    let added = split.nodes.len() - mesh.nodes.len();
    assert_eq!(added, shared_nodes(mesh, a, b));
    assert_eq!(added, iface.copied.len());
    for (pa, pb) in iface
        .a_side
        .iter()
        .flatten()
        .zip(iface.b_side.iter().flatten())
        .chain(
            iface
                .a_mids
                .iter()
                .flatten()
                .zip(iface.b_mids.iter().flatten()),
        )
    {
        assert_ne!(pa, pb);
        assert_eq!(split.nodes[*pa], split.nodes[*pb], "pair {pa} {pb}");
    }
    for r in [a, b] {
        let report = region(&split, &iface, r).validate();
        assert!(report.is_pass(), "region {r}: {:?}", report.violations());
    }
    // Merging back.
    let first = iface.first(&split);
    let back = |n: usize| {
        if n >= first {
            iface.copied[n - first]
        } else {
            n
        }
    };
    let mut merged = split.clone();
    merged.nodes.truncate(first);
    for t in &mut merged.tets {
        *t = t.map(back);
    }
    for t in &mut merged.tet_mids {
        *t = t.map(back);
    }
    for tris in merged
        .boundary
        .values_mut()
        .chain(merged.boundary_mids.values_mut())
    {
        for t in tris {
            *t = t.map(back);
        }
    }
    assert_eq!(&merged, mesh);
    println!(
        "{a}|{b}: {} nodes, {} added, {} pairs",
        mesh.nodes.len(),
        added,
        iface.a_side.len()
    );
}

#[test]
fn box_splits_per_region_valid() {
    check(&two_layer_box(3, false), "a", "b");
    check(&two_layer_box(3, true), "a", "b");
}

#[test]
fn two_slab_splits_per_region_valid() {
    let tet4 = two_slab(ElementOrder::Linear);
    assert!(tet4.validate().is_pass());
    check(&tet4, "metal", "glass");
    check(&two_slab(ElementOrder::Quadratic), "metal", "glass");
}
