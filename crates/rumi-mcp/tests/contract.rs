//! E8-01 tool table text.
//! oracle: spec E8-01 (the `mesher` field)

use rumi_mcp::tools;

/// Given the tool table; when the `mesh` tool's description is read; then it names both meshers.
/// oracle: spec E8-01, the `mesher` field (`gmsh` default, `inhouse`)
#[test]
fn the_mesh_description_names_both_meshers() {
    let tools = tools();
    let mesh = tools.iter().find(|t| t.name == "mesh").expect("mesh tool");
    assert!(
        mesh.description.contains("gmsh") && mesh.description.contains("inhouse"),
        "mesh description names both meshers: {}",
        mesh.description
    );
}
