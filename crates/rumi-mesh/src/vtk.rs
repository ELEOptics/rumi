//! Legacy VTK ASCII writer (`UNSTRUCTURED_GRID`) for a Tet4 mesh with nodal result fields.
//!
//! Tet4 is written as `VTK_TETRA` (10) with the node order unchanged (`CONVENTIONS.md`, Meshes). Point data:
//! scalar `T_K` and vector `u_mm`, each when given. No cell data.

use rumi_core::{Length, Temperature};

use crate::VolumeMesh;

/// Legacy VTK text of `mesh` with nodal `temperature` (`T_K`) and `displacement` (`u_mm`), each written
/// when `Some`. Panics when a field's length is not the node count.
pub fn write_vtk(
    mesh: &VolumeMesh,
    temperature: Option<&[Temperature]>,
    displacement: Option<&[[Length; 3]]>,
) -> String {
    use std::fmt::Write;
    let n = mesh.nodes.len();
    // Writing to a String cannot fail.
    let mut s = String::new();
    let _ = writeln!(
        s,
        "# vtk DataFile Version 3.0\nrumi result\nASCII\nDATASET UNSTRUCTURED_GRID\nPOINTS {n} double"
    );
    for p in &mesh.nodes {
        let _ = writeln!(s, "{} {} {}", p.x.value(), p.y.value(), p.z.value());
    }
    let cells = mesh.tets.len();
    let _ = writeln!(s, "CELLS {cells} {}", 5 * cells);
    for [a, b, c, d] in &mesh.tets {
        let _ = writeln!(s, "4 {a} {b} {c} {d}");
    }
    let _ = writeln!(s, "CELL_TYPES {cells}");
    s.push_str(&"10\n".repeat(cells));
    if temperature.is_none() && displacement.is_none() {
        return s;
    }
    let _ = writeln!(s, "POINT_DATA {n}");
    if let Some(t) = temperature {
        assert_eq!(t.len(), n, "one temperature per node");
        s.push_str("SCALARS T_K double 1\nLOOKUP_TABLE default\n");
        for t in t {
            let _ = writeln!(s, "{}", t.value());
        }
    }
    if let Some(u) = displacement {
        assert_eq!(u.len(), n, "one displacement per node");
        s.push_str("VECTORS u_mm double\n");
        for [x, y, z] in u {
            let _ = writeln!(s, "{} {} {}", x.value(), y.value(), z.value());
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Point3;

    #[test]
    fn one_tet_with_t_and_u() {
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.5),
            ],
            tets: vec![[0, 1, 2, 3]],
            boundary: Default::default(),
            ..Default::default()
        };
        let t = [300.0, 310.0, 320.0, 330.5].map(Temperature::new);
        let u = [
            [0.0, 0.0, 0.0],
            [0.25, 0.0, 0.0],
            [0.0, 0.25, 0.0],
            [0.0, 0.0, -0.125],
        ]
        .map(|c| c.map(Length::new));
        let want = "\
# vtk DataFile Version 3.0
rumi result
ASCII
DATASET UNSTRUCTURED_GRID
POINTS 4 double
0 0 0
1 0 0
0 1 0
0 0 1.5
CELLS 1 5
4 0 1 2 3
CELL_TYPES 1
10
POINT_DATA 4
SCALARS T_K double 1
LOOKUP_TABLE default
300
310
320
330.5
VECTORS u_mm double
0 0 0
0.25 0 0
0 0.25 0
0 0 -0.125
";
        assert_eq!(write_vtk(&mesh, Some(&t), Some(&u)), want);
    }
}
