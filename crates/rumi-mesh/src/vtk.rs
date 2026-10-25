//! Legacy VTK ASCII writer (`UNSTRUCTURED_GRID`) for a Tet4 or Tet10 mesh with nodal result fields.
//!
//! Tet4 is written as `VTK_TETRA` (10) with the node order unchanged (`CONVENTIONS.md`, Meshes). A Tet10 is
//! written as its corner `VTK_TETRA` cells, its mid-edge nodes as points only (plan #472 Non-goals).
//! [`write_vtk`] writes point data: scalar `T_K` and vector `u_mm`, each when given. [`write_vtk_cells`]
//! writes the same geometry with `CELL_DATA`: named per-tet scalars, each a `SCALARS <name> double 1` block.

use rumi_core::{Length, Ratio, Temperature};

use crate::{SurfaceMesh, VolumeMesh};

/// Legacy VTK text of `mesh` with nodal `temperature` (`T_K`) and `displacement` (`u_mm`), each written
/// when `Some`. Panics when a field's length is not the node count.
pub fn write_vtk(
    mesh: &VolumeMesh,
    temperature: Option<&[Temperature]>,
    displacement: Option<&[[Length; 3]]>,
) -> String {
    use std::fmt::Write;
    let n = mesh.nodes.len();
    let mut s = geometry(mesh);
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

/// Legacy VTK text of `mesh` with a `CELL_DATA` block of named per-tet scalars, one `SCALARS` block per
/// `(name, values)` in order. Values are dimensionless ([`Ratio`]); an angle goes in rad and its name says
/// so (`min_dihedral_rad`). No `CELL_DATA` block when `cells` is empty. Panics when a field's length is not
/// the tet count, or a field name is empty or contains whitespace (the file would not parse).
pub fn write_vtk_cells(mesh: &VolumeMesh, cells: &[(&str, &[Ratio])]) -> String {
    use std::fmt::Write;
    let mut s = geometry(mesh);
    if cells.is_empty() {
        return s;
    }
    let _ = writeln!(s, "CELL_DATA {}", mesh.tets.len());
    for (name, values) in cells {
        assert!(
            !name.is_empty() && !name.contains(char::is_whitespace),
            "field name {name:?} must be non-empty with no whitespace"
        );
        assert_eq!(values.len(), mesh.tets.len(), "one {name} per tet");
        let _ = writeln!(s, "SCALARS {name} double 1\nLOOKUP_TABLE default");
        for v in *values {
            let _ = writeln!(s, "{}", v.value());
        }
    }
    s
}

/// Legacy VTK text of a [`SurfaceMesh`]: its triangles as `VTK_TRIANGLE` (5) cells in face-tag order (the
/// `boundary` map's order), with `CELL_DATA` scalar `face`, the index of the cell's tag among the sorted tags.
/// Panics when a triangle indexes past the nodes.
pub fn write_vtk_surface(mesh: &SurfaceMesh) -> String {
    use std::fmt::Write;
    let n = mesh.nodes.len();
    let mut s = format!(
        "# vtk DataFile Version 3.0\nrumi surface\nASCII\nDATASET UNSTRUCTURED_GRID\nPOINTS {n} double\n"
    );
    for p in &mesh.nodes {
        let _ = writeln!(s, "{} {} {}", p.x.value(), p.y.value(), p.z.value());
    }
    let cells: usize = mesh.boundary.values().map(Vec::len).sum();
    let _ = writeln!(s, "CELLS {cells} {}", 4 * cells);
    for tri in mesh.boundary.values().flatten() {
        assert!(
            tri.iter().all(|&i| i < n),
            "triangle {tri:?} past {n} nodes"
        );
        let [a, b, c] = tri;
        let _ = writeln!(s, "3 {a} {b} {c}");
    }
    let _ = writeln!(s, "CELL_TYPES {cells}");
    s.push_str(&"5\n".repeat(cells));
    let _ = writeln!(
        s,
        "CELL_DATA {cells}\nSCALARS face int 1\nLOOKUP_TABLE default"
    );
    for (i, tris) in mesh.boundary.values().enumerate() {
        for _ in tris {
            let _ = writeln!(s, "{i}");
        }
    }
    s
}

/// The header, points, cells and cell types shared by both writers.
fn geometry(mesh: &VolumeMesh) -> String {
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

    #[test]
    fn tetrahedron_surface_as_tri3_with_face_index() {
        // oracle: spec VTK file formats (legacy ASCII; VTK_TRIANGLE = 5; CELL_DATA scalar `face`)
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mesh = SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
            ],
            boundary: [
                ("a", [0, 2, 1]),
                ("b", [0, 1, 3]),
                ("c", [0, 3, 2]),
                ("d", [1, 2, 3]),
            ]
            .map(|(t, tri)| (t.to_string(), vec![tri]))
            .into_iter()
            .collect(),
            shells: vec![["a", "b", "c", "d"].map(String::from).to_vec()],
            genus: vec![0],
        };
        let want = "\
# vtk DataFile Version 3.0
rumi surface
ASCII
DATASET UNSTRUCTURED_GRID
POINTS 4 double
0 0 0
1 0 0
0 1 0
0 0 1
CELLS 4 16
3 0 2 1
3 0 1 3
3 0 3 2
3 1 2 3
CELL_TYPES 4
5
5
5
5
CELL_DATA 4
SCALARS face int 1
LOOKUP_TABLE default
0
1
2
3
";
        assert_eq!(write_vtk_surface(&mesh), want);
    }
}
