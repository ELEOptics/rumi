//! Roadmap row `own-meshers` (the director's follow-up of 2026-12-09): speeding up `rumi_mesh_tet::recover` must
//! not change a mesh. Each thin tube here is meshed and its mesh reduced to a digest (FNV-1a 64 over every node's
//! coordinate bits, every tet, region and boundary triangle, in order); the digest is the one the code before the
//! speed-up gave.
//!
//! oracle: metamorphic the code before and after the speed-up give one mesh: the digests recorded on f2ccd59a (before the speed-up; the same in two processes, so hash order
//! does not reach the mesh), bit for bit: the same mesh

use rumi_core::units::Length;
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::mesh_parts;
use rumi_parts::{PartSpec, Ring, axis_frame};
use rumi_validate::BrepChecks;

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

/// The thin tube of `rumi-mesh-score`'s timing line (outer radius 4 mm, bore 2 mm, mesh size 2 mm) of `length` mm.
fn tube(length: f64) -> VolumeMesh {
    let ring = Ring {
        name: "tube".into(),
        frame: axis_frame(),
        inner_radius: Length::new(2.0),
        outer_radius: Length::new(4.0),
        length: Length::new(length),
    };
    let part = PartSpec::Spacer(ring)
        .build(BrepChecks)
        .expect("the tube builds");
    mesh_parts(&[part], Length::new(2.0)).expect("the tube meshes")
}

/// Given the 2 mm and 5 mm thin tubes; when each is meshed; then its mesh is the one the code before the speed-up
/// gave, to the bit.
#[test]
fn thin_tubes_mesh_as_before_the_speed_up() {
    for (length, nodes, tets, want) in [
        (2.0, 2385, 7738, 0x52e8_c65e_fe46_7d21),
        (5.0, 1771, 6457, 0xa0fe_9d4f_6992_6a8b),
    ] {
        let mesh = tube(length);
        let got = digest(&mesh);
        println!(
            "tube {length} mm: {} nodes, {} tets, digest {got:#018x}",
            mesh.nodes.len(),
            mesh.tets.len()
        );
        assert_eq!(
            (mesh.nodes.len(), mesh.tets.len()),
            (nodes, tets),
            "tube {length} mm"
        );
        assert_eq!(got, want, "tube {length} mm: the mesh changed");
    }
}
