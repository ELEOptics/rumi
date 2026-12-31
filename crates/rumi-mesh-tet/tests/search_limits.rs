//! The caller's limits on the searches for the tet that holds a point (spec E4-06 step 3, E4-09).

use rumi_core::units::Point3;
use rumi_core::{Length, Ratio};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_tet::{
    DEFAULT_RADIUS_EDGE, SearchLimits, recover_split, recover_split_within, refine_restored_graded,
    refine_restored_graded_within, restore_walls,
};

/// A box of `n` by `n` by `n` cells of side 1, each face of a cell cut in two.
fn grid_box(n: usize) -> SurfaceMesh {
    let mut s = SurfaceMesh::default();
    let mut ids = std::collections::BTreeMap::new();
    let mut shell = std::collections::BTreeSet::new();
    for axis in 0..3 {
        for side in [0, n] {
            for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
                let mut node = |du: usize, dv: usize| {
                    let mut at = [0; 3];
                    at[axis] = side;
                    at[(axis + 1) % 3] = i + du;
                    at[(axis + 2) % 3] = j + dv;
                    *ids.entry(at).or_insert_with(|| {
                        let [x, y, z] = at.map(|v| Length::new(v as f64));
                        s.nodes.push(Point3 { x, y, z });
                        s.nodes.len() - 1
                    })
                };
                let [a, b, c, d] = [node(0, 0), node(1, 0), node(1, 1), node(0, 1)];
                for t in [[a, b, c], [a, c, d]] {
                    let t = if side == 0 { [t[0], t[2], t[1]] } else { t };
                    let tag = format!("face:{axis}{}", usize::from(side > 0));
                    s.boundary.entry(tag).or_default().push(t);
                    shell.insert(t);
                }
            }
        }
    }
    s.shells = vec![s.boundary.keys().cloned().collect()];
    s
}

/// Given a box and refinement in its inside; when both limits are at 1, the least a caller can give; then the mesh is the default's, bit
/// for bit: no search of a sound mesh comes near a limit.
/// oracle: metamorphic against the calls without limits, which use the defaults
#[test]
fn limits_that_no_search_reaches_leave_the_mesh_as_it_is() {
    let surface = grid_box(3);
    let least = SearchLimits {
        find_steps_per_tet: 1,
        place_steps_per_tet: 1,
    };
    let (edge, slope) = (Length::new(0.8), Ratio::new(0.5));
    let recovered = recover_split(&surface, &[], 6).expect("recovers");
    let restored = restore_walls(&recovered, 10_000).expect("restores");
    let mesh = refine_restored_graded(restored, DEFAULT_RADIUS_EDGE, edge, slope, 10_000)
        .expect("refines");
    let recovered = recover_split_within(&surface, &[], 6, least).expect("recovers");
    let restored = restore_walls(&recovered, 10_000).expect("restores");
    let same =
        refine_restored_graded_within(restored, DEFAULT_RADIUS_EDGE, edge, slope, 10_000, least)
            .expect("refines");
    assert!(mesh.inserted > 0, "nothing was added inside");
    assert_eq!(mesh.refined.mesh, same.refined.mesh);
}
