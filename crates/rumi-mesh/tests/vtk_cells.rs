// oracle: spec VTK legacy file format (vtk.org, "VTK File Formats": CELL_DATA, SCALARS, LOOKUP_TABLE)
use rumi_core::{Length, Point3, Ratio};
use rumi_mesh::VolumeMesh;
use rumi_mesh::vtk::write_vtk_cells;

#[test]
fn cell_data_block() {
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
    let dih = [Ratio::new(1.5)];
    let asp = [Ratio::new(2.25)];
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
CELL_DATA 1
SCALARS min_dihedral_rad double 1
LOOKUP_TABLE default
1.5
SCALARS aspect_ratio double 1
LOOKUP_TABLE default
2.25
";
    let got = write_vtk_cells(&mesh, &[("min_dihedral_rad", &dih), ("aspect_ratio", &asp)]);
    assert_eq!(got, want);
}

#[test]
#[should_panic(expected = "field name")]
fn cell_name_with_space_panics() {
    let mesh = VolumeMesh::default();
    write_vtk_cells(&mesh, &[("min dihedral", &[])]);
}

#[test]
#[should_panic(expected = "field name")]
fn cell_name_empty_panics() {
    let mesh = VolumeMesh::default();
    write_vtk_cells(&mesh, &[("", &[])]);
}

#[test]
fn hex_and_wedge_cells_written() {
    let p = |x, y, z| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    // A tet, a unit hex and a wedge; cells are tets, then hexes, then wedges.
    let mesh = VolumeMesh {
        nodes: vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(1.0, 1.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
            p(1.0, 0.0, 1.0),
            p(1.0, 1.0, 1.0),
            p(0.0, 1.0, 1.0),
        ],
        tets: vec![[0, 1, 3, 4]],
        hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
        wedges: vec![[0, 1, 2, 4, 5, 6]],
        ..Default::default()
    };
    let vals = [Ratio::new(1.0), Ratio::new(2.0), Ratio::new(3.0)];
    let want = "\
# vtk DataFile Version 3.0
rumi result
ASCII
DATASET UNSTRUCTURED_GRID
POINTS 8 double
0 0 0
1 0 0
1 1 0
0 1 0
0 0 1
1 0 1
1 1 1
0 1 1
CELLS 3 21
4 0 1 3 4
8 0 1 2 3 4 5 6 7
6 0 1 2 4 5 6
CELL_TYPES 3
10
12
13
CELL_DATA 3
SCALARS k double 1
LOOKUP_TABLE default
1
2
3
";
    assert_eq!(write_vtk_cells(&mesh, &[("k", &vals)]), want);
}
