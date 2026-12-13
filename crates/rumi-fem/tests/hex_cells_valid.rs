//! Spec E4-13's test plan (row AW): AP's scripted Hex8 bricks and Wedge6 columns (`tests/common/hex.rs`, plan #2980)
//! pass `rumi_validate::validate_cells`, the hex and wedge checkers row AW added, regular and with Irons' moved node.
//!
//! oracle: property ADR-0058: a brick of positive cells wound face 0-1-2-3 counter-clockwise from 4-5-6-7, its skin
//! the tagged outward quads, has a positive Jacobian at every corner and a closed skin of its one-cell faces.

mod common;
#[path = "common/hex.rs"]
mod hex;
mod tolerances;

use rumi_validate::{Check, validate_cells};

/// Given AP's 3 x 3 x 3 brick and wedge column, regular and with the interior node moved (Irons' patch), and the
/// cantilever as a brick and as a column; when `validate_cells` runs; then both checks ran and found nothing.
#[test]
fn ap_bricks_and_wedge_columns_pass_the_cell_checks() {
    let moved = Some([0.31, -0.17, 0.23]);
    let meshes = [
        ("brick", hex::brick([3, 3, 3], [3.0, 2.0, 5.0], None)),
        (
            "brick, moved",
            hex::brick([3, 3, 3], [3.0, 2.0, 5.0], moved),
        ),
        (
            "wedge column",
            hex::wedge_column([3, 3, 3], [3.0, 2.0, 5.0], None),
        ),
        (
            "wedge column, moved",
            hex::wedge_column([3, 3, 3], [3.0, 2.0, 5.0], moved),
        ),
        ("cantilever brick", hex::cantilever_brick()),
        ("cantilever wedge", hex::cantilever_wedge()),
    ];
    for (name, mesh) in meshes {
        let report = validate_cells(&mesh);
        assert_eq!(
            report.ran(),
            [Check::CellJacobian, Check::CellFaces],
            "{name}"
        );
        assert!(report.is_pass(), "{name}: {report}");
    }
}
