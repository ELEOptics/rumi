//! Roadmap row `own-meshers` (the director's follow-up of 2026-12-09): speeding up `rumi_mesh_tet::recover` must
//! not change a mesh. Each thin tube here is meshed and its mesh reduced to a digest (FNV-1a 64 over every node's
//! coordinate bits, every tet, region and boundary triangle, in order); the digest is the one the code before the
//! speed-up gave.
//!
//! oracle: metamorphic the code before and after the speed-up give one mesh, bit for bit: the digests recorded on
//! f2ccd59a, before the speed-up (the same in two processes, so hash order does not reach the mesh); re-recorded under
//! ADR-0083 (CR #3370, graded interior size at `GRADE_SLOPE`, the user's "0.35"), which changes every in-house mesh
//! whose surface is finer than its size: 2 mm (652, 2064, 0x9362108875b30eec) to (1310, 6078, 0xd8e38605c38b25b2);
//! 5 mm (1756, 6327, 0xfb72bd6fbd4e89f2) to (4335, 22360, 0x89e38b6289d147d2); the 5 mm tube re-recorded under
//! ADR-0085 (CR #3375, flat faces, the user's "Approve"), whose circles now sample exactly in their planes: (4335,
//! 22360, 0x89e38b6289d147d2) to (4344, 22410, 0x5bea1d8d14b43be7); the 2 mm tube is unchanged; both re-recorded under
//! ADR-0095 (CR #3486, the improvement pass takes nodes out, the user's "Approve proposed (Recommended)"): 2 mm (1310,
//! 6078, 0xd8e38605c38b25b2) to (1292, 5972, 0xc750c7317bf00114); 5 mm (4344, 22410, 0x5bea1d8d14b43be7) to (4331,
//! 22341, 0xa4287e2858bd6c2d). Linux has digests of its own (ADR-0103, recorded on 4a7189ba, Ubuntu 24.04, x86-64): the
//! mesher calls `sin`, `cos` and `hypot`, whose last bit is the C library's. A change that re-records one pair
//! re-records the other: the test prints each digest before it compares it, on GitHub's Linux machine too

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
    for (length, nodes, tets, on_macos, on_linux) in [
        (
            2.0,
            1292,
            5972,
            0xc750_c731_7bf0_0114,
            0xeb73_9682_4e5f_0d3e,
        ),
        (
            5.0,
            4331,
            22341,
            0xa428_7e28_58bd_6c2d,
            0xab50_8ded_bc74_dcb9,
        ),
    ] {
        let want: u64 = if cfg!(target_os = "macos") {
            on_macos
        } else {
            on_linux
        };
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
