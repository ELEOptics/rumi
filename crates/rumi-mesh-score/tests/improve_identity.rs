//! Row improve-speed (plan #3280, O1): the speed-ups of `improve` and its callers change no mesh. Triplet-2816, the
//! one committed fixture that runs split rounds, refinement and an `improve` that inserts, is meshed at 5 mm and its
//! mesh reduced to a digest (FNV-1a 64 over every node's coordinate bits, every tet, region and boundary triangle,
//! in order; `fnv` and `digest` are copied from `rumi-mesh-inhouse/tests/identity.rs`, where they are private).
//!
//! The test is live, not skipped: it pins the base head's mesh and cannot fail first. A digest that moves stops the
//! row; it is never re-recorded.
//!
//! oracle: metamorphic the code at the plan's base head 9ebbdfb5 and after the speed-ups give one mesh, bit for bit:
//! the digest recorded at 9ebbdfb5 on fixtures/repro/triplet-2816.txt

use std::path::PathBuf;

use rumi_core::Length;
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::mesh_surface;
use rumi_mesh_score::from_dump;

/// FNV-1a 64 over `bytes`, continuing from `h`.
fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// The mesh's digest: its nodes' coordinate bits, tets, regions and boundary (tag, then triangles), in order.
fn digest(mesh: &VolumeMesh) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325;
    for p in &mesh.nodes {
        for v in [p.x, p.y, p.z] {
            h = fnv(h, &v.value().to_bits().to_le_bytes());
        }
    }
    for t in &mesh.tets {
        for n in t {
            h = fnv(h, &(*n as u64).to_le_bytes());
        }
    }
    for r in &mesh.regions {
        h = fnv(h, r.as_bytes());
    }
    for (tag, tris) in &mesh.boundary {
        h = fnv(h, tag.as_bytes());
        for t in tris {
            for n in t {
                h = fnv(h, &(*n as u64).to_le_bytes());
            }
        }
    }
    h
}

/// Given triplet-2816's surface dump; when `mesh_surface` meshes it at 5 mm; then the mesh's counts and digest are
/// the ones recorded at the base head 9ebbdfb5.
#[test]
fn triplet_2816_meshes_as_at_the_base_head() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/repro/triplet-2816.txt");
    let text = std::fs::read_to_string(path).expect("the fixture reads");
    let surface = from_dump(&text).expect("the dump parses");
    let mesh = mesh_surface(&surface, Length::new(5.0)).expect("the triplet meshes");
    let got = digest(&mesh);
    println!(
        "triplet-2816: {} nodes, {} tets, digest {got:#018x}",
        mesh.nodes.len(),
        mesh.tets.len()
    );
    assert_eq!(
        (mesh.nodes.len(), mesh.tets.len(), got),
        (7192, 26296, 0x23b8_7b28_4750_d9fe),
        "triplet-2816: the mesh changed"
    );
}
