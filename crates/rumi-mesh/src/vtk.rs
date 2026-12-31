//! Legacy VTK ASCII writer (`UNSTRUCTURED_GRID`) for a Tet4, Tet10, Hex8, Wedge6 or Pyramid5 mesh with nodal result
//! fields.
//!
//! Tet4 is written as `VTK_TETRA` (10) with the node order unchanged (`CONVENTIONS.md`, Meshes). A Tet10 is
//! written as its corner `VTK_TETRA` cells, its mid-edge nodes as points only (plan #472 Non-goals).
//! [`write_vtk`] writes point data: scalar `T_K` and vector `u_mm`, each when given. [`write_vtk_cells`]
//! writes the same geometry with `CELL_DATA`: named per-cell scalars, each a `SCALARS <name> double 1` block.

use rumi_core::{Length, Point3, Ratio, Temperature};

use crate::{Error, SurfaceMesh, VolumeMesh};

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

/// Legacy VTK text of `mesh` with a `CELL_DATA` block of named per-cell scalars, one `SCALARS` block per
/// `(name, values)` in order. Values are dimensionless ([`Ratio`]); an angle goes in rad and its name says
/// so (`min_dihedral_rad`). No `CELL_DATA` block when `cells` is empty. Panics when a field's length is not
/// the cell count (tets, hexes, wedges, pyramids), or a field name is empty or contains whitespace (the file would not parse).
pub fn write_vtk_cells(mesh: &VolumeMesh, cells: &[(&str, &[Ratio])]) -> String {
    use std::fmt::Write;
    let mut s = geometry(mesh);
    if cells.is_empty() {
        return s;
    }
    let ncells = mesh.cell_count();
    let _ = writeln!(s, "CELL_DATA {ncells}");
    for (name, values) in cells {
        assert!(
            !name.is_empty() && !name.contains(char::is_whitespace),
            "field name {name:?} must be non-empty with no whitespace"
        );
        if mesh.is_all_tets() {
            assert_eq!(values.len(), mesh.tets.len(), "one {name} per tet");
        } else {
            assert_eq!(values.len(), ncells, "one {name} per cell");
        }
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

/// The Tet4, Hex8, Wedge6 and Pyramid5 geometry [`write_vtk`] wrote, back (types 10, 12, 13, 14, ADR-0058 and
/// ADR-0106): POINTS (`str::parse::<f64>`, exact for what `{}` wrote),
/// CELLS and CELL_TYPES. `regions`, `boundary` and the mid-edge tables are empty: the file has none. A cell
/// type other than 10, 12, 13 or 14 (or one whose node count is not 4, 8, 6 or 5), a count that disagrees, a node index past the points, or a `POINT_DATA` or
/// `CELL_DATA` block is [`Error::Parse`].
pub fn read_vtk(text: &str) -> Result<VolumeMesh, Error> {
    let bad = |what: String| Error::Parse { what };
    let mut lines = text.lines();
    let mut next = |want: &str| {
        lines
            .next()
            .ok_or_else(|| bad(format!("vtk: missing {want}")))
    };
    let header = next("header")?;
    if !header.starts_with("# vtk DataFile Version") {
        return Err(bad(format!("vtk: header {header:?}")));
    }
    next("title")?;
    if next("format")?.trim() != "ASCII" {
        return Err(bad("vtk: not ASCII".into()));
    }
    if next("DATASET")?.trim() != "DATASET UNSTRUCTURED_GRID" {
        return Err(bad("vtk: DATASET is not UNSTRUCTURED_GRID".into()));
    }
    let count = |line: &str, key: &str, tail: Option<&str>| -> Result<usize, Error> {
        let mut w = line.split_whitespace();
        let ok = w.next() == Some(key);
        let n = w.next().and_then(|n| n.parse::<usize>().ok());
        let t = w.next();
        match (ok, n) {
            (true, Some(n)) if tail.is_none() || t == tail => Ok(n),
            _ => Err(bad(format!("vtk: expected {key} <count>, got {line:?}"))),
        }
    };
    let n = count(next("POINTS")?, "POINTS", Some("double"))?;
    let mut nodes = Vec::new();
    for i in 0..n {
        let line = next("a point")?;
        let c: Vec<f64> = line
            .split_whitespace()
            .map(str::parse::<f64>)
            .collect::<Result<_, _>>()
            .map_err(|_| bad(format!("vtk: point {i} {line:?}")))?;
        let [x, y, z] = c[..] else {
            return Err(bad(format!("vtk: point {i} has {} coordinates", c.len())));
        };
        nodes.push(Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        });
    }
    let line = next("CELLS")?;
    let cells = count(line, "CELLS", None)?;
    let size = line
        .split_whitespace()
        .nth(2)
        .and_then(|s| s.parse::<usize>().ok());
    let mut raw: Vec<Vec<usize>> = Vec::new();
    for i in 0..cells {
        let line = next("a cell")?;
        let c: Vec<usize> = line
            .split_whitespace()
            .map(str::parse::<usize>)
            .collect::<Result<_, _>>()
            .map_err(|_| bad(format!("vtk: cell {i} {line:?}")))?;
        if c.first().is_none_or(|&k| k != c.len() - 1) {
            return Err(bad(format!("vtk: cell {i} node count: {line:?}")));
        }
        if c[1..].iter().any(|&k| k >= n) {
            return Err(bad(format!("vtk: cell {i} indexes past {n} points")));
        }
        raw.push(c[1..].to_vec());
    }
    if size != Some(raw.iter().map(|c| c.len() + 1).sum()) {
        return Err(bad(format!(
            "vtk: CELLS size disagrees with its cells: {line:?}"
        )));
    }
    if count(next("CELL_TYPES")?, "CELL_TYPES", None)? != cells {
        return Err(bad("vtk: CELL_TYPES count disagrees with CELLS".into()));
    }
    let (mut tets, mut hexes, mut wedges) = (Vec::new(), Vec::new(), Vec::new());
    let mut pyramids = Vec::new();
    for (i, c) in raw.iter().enumerate() {
        let line = next("a cell type")?;
        match (line.trim(), c.len()) {
            ("10", 4) => tets.push(c[..].try_into().expect("4 nodes")),
            ("12", 8) => hexes.push(c[..].try_into().expect("8 nodes")),
            ("13", 6) => wedges.push(c[..].try_into().expect("6 nodes")),
            ("14", 5) => pyramids.push(c[..].try_into().expect("5 nodes")),
            (t, k) => {
                return Err(bad(format!(
                    "vtk: cell {i} type {t:?} with {k} nodes, want 10 (4), 12 (8), 13 (6) or 14 (5)"
                )));
            }
        }
    }
    if let Some(extra) = lines.find(|l| !l.trim().is_empty()) {
        return Err(bad(format!("vtk: unexpected {extra:?} (no field data)")));
    }
    Ok(VolumeMesh {
        nodes,
        tets,
        hexes,
        wedges,
        pyramids,
        ..Default::default()
    })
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
    let (t, h, w) = (mesh.tets.len(), mesh.hexes.len(), mesh.wedges.len());
    let p = mesh.pyramids.len();
    let size = 5 * t + 9 * h + 7 * w + 6 * p;
    let _ = writeln!(s, "CELLS {} {size}", mesh.cell_count());
    for [a, b, c, d] in &mesh.tets {
        let _ = writeln!(s, "4 {a} {b} {c} {d}");
    }
    for c in &mesh.hexes {
        let _ = writeln!(s, "8 {}", join(c));
    }
    for c in &mesh.wedges {
        let _ = writeln!(s, "6 {}", join(c));
    }
    for c in &mesh.pyramids {
        let _ = writeln!(s, "5 {}", join(c));
    }
    let _ = writeln!(s, "CELL_TYPES {}", mesh.cell_count());
    s.push_str(&"10\n".repeat(t));
    s.push_str(&"12\n".repeat(h));
    s.push_str(&"13\n".repeat(w));
    s.push_str(&"14\n".repeat(p));
    s
}

fn join(c: &[usize]) -> String {
    c.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> VolumeMesh {
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        VolumeMesh {
            nodes: vec![
                p(0.1, 0.0, -0.0),
                p(1.0 / 3.0, 0.0, 1e-300),
                p(0.0, 2.0f64.sqrt(), 0.0),
                p(0.0, 0.0, 1.5e17),
                p(1.0, 1.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3], [1, 2, 3, 4]],
            ..Default::default()
        }
    }

    #[test]
    fn a_mesh_round_trips_through_vtk() {
        // oracle: metamorphic write then read is the identity, bit for bit
        let mesh = sample();
        let back = read_vtk(&write_vtk(&mesh, None, None)).unwrap();
        assert_eq!(back, mesh);
        for (a, b) in back.nodes.iter().zip(&mesh.nodes) {
            assert_eq!(a.x.value().to_bits(), b.x.value().to_bits());
            assert_eq!(a.z.value().to_bits(), b.z.value().to_bits());
        }
    }

    #[test]
    fn a_mixed_mesh_round_trips() {
        // oracle: metamorphic write then read is the identity (ADR-0058 order: tets, hexes, wedges)
        let mut mesh = sample();
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        mesh.nodes.extend([
            p(2.0, 0.0, 0.0),
            p(2.0, 1.0, 0.0),
            p(3.0, 1.0, 0.0),
            p(3.0, 0.0, 0.0),
            p(2.0, 0.0, 1.0),
            p(2.0, 1.0, 1.0),
            p(3.0, 1.0, 1.0),
            p(3.0, 0.0, 1.0),
        ]);
        mesh.hexes = vec![[5, 6, 7, 8, 9, 10, 11, 12]];
        mesh.wedges = vec![[0, 1, 2, 5, 6, 7], [1, 2, 3, 6, 7, 8]];
        let back = read_vtk(&write_vtk(&mesh, None, None)).unwrap();
        assert_eq!(back, mesh);
    }

    #[test]
    fn a_mesh_of_all_four_kinds_round_trips() {
        // oracle: metamorphic write then read is the identity (ADR-0106 order: tets, hexes, wedges, pyramids)
        let mut mesh = sample();
        mesh.hexes = vec![[0, 1, 2, 3, 4, 0, 1, 2]];
        mesh.wedges = vec![[0, 1, 2, 3, 4, 0]];
        mesh.pyramids = vec![[0, 1, 2, 3, 4], [4, 3, 2, 1, 0]];
        let text = write_vtk(&mesh, None, None);
        // oracle: spec VTK file formats (VTK_PYRAMID = 14, five nodes)
        assert!(
            text.ends_with("5 0 1 2 3 4\n5 4 3 2 1 0\nCELL_TYPES 6\n10\n10\n12\n13\n14\n14\n"),
            "{text}"
        );
        assert_eq!(read_vtk(&text).unwrap(), mesh);
        let r = vec![Ratio::new(1.0); 6];
        assert!(write_vtk_cells(&mesh, &[("q", &r)]).contains("CELL_DATA 6\n"));
    }

    #[test]
    fn a_non_tet_cell_is_refused() {
        let text = write_vtk(&sample(), None, None).replacen("\n10\n", "\n14\n", 1);
        let Err(Error::Parse { what }) = read_vtk(&text) else {
            panic!("a type 14 cell must be Parse");
        };
        assert!(what.contains("type"), "{what}");
    }

    #[test]
    fn field_data_is_refused() {
        let mesh = sample();
        let t = vec![Temperature::new(300.0); mesh.nodes.len()];
        let point = write_vtk(&mesh, Some(&t), None);
        assert!(matches!(read_vtk(&point), Err(Error::Parse { .. })));
        let r = vec![Ratio::new(1.0); mesh.tets.len()];
        let cell = write_vtk_cells(&mesh, &[("q", &r)]);
        assert!(matches!(read_vtk(&cell), Err(Error::Parse { .. })));
        let short = write_vtk(&mesh, None, None).replace("CELL_TYPES 2", "CELL_TYPES 3");
        assert!(matches!(read_vtk(&short), Err(Error::Parse { .. })));
    }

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
