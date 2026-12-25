//! Hex lenses in a tet barrel (plan #3390, ADR-0088): the lens solids of a mesh replaced by `rumi-mesh-axi`
//! hexahedra and wedges, each tied to the face it left in the rest of the mesh.

use rumi_core::units::{Length, Point3};
use rumi_fem::{Interp, Tie, tie_rows};
use rumi_mesh::merge::drop_regions;
use rumi_mesh::{VolumeMesh, merge};
use rumi_mesh_axi::{Sizes, mesh_capped_disc};
use rumi_parts::{CappedDisc, Profile};

/// `mesh` (all tets) with each solid a lens of `lenses` names replaced by that lens's structured mesh at `size`
/// (region the lens's name), and one tie per lens, in their order: the slave is `barrel:<lens>`, the face the
/// dropped solid left in the region `barrel`, and the master is whichever of `<lens>:seat0` and `<lens>:seat1`
/// [`tie_rows`] places every slave node on.
///
/// # Errors
/// [`rumi_core::Error::Failed`] `"hex_lenses"`, naming the lens: its largest node radius or `z` range differs
/// from its solid's by more than the part's own sagitta at `size`, `size²/(8ρ)` (`ρ` its smallest radius of
/// curvature), the part is refused or not meshed, or neither or both of its seats take the tie. `"drop"` for a
/// lens naming no region, `"merge"` for a tag or region in two parts; [`rumi_core::Error::NotImplemented`] as
/// the mesher, the merge or the tie give it.
pub fn tied_mesh(
    mesh: &VolumeMesh,
    lenses: &[CappedDisc],
    size: Length,
) -> Result<(VolumeMesh, Vec<Tie>), rumi_core::Error> {
    let names: Vec<&str> = lenses.iter().map(|l| l.name.as_str()).collect();
    let mut out = drop_regions(mesh, &names)?;
    for disc in lenses {
        let sizes = Sizes {
            max_edge: size,
            sectors: None,
        };
        let lens = mesh_capped_disc(disc, &sizes).map_err(|e| match e {
            rumi_mesh_axi::Error::Part(part) => part.into(),
            e => failed(format!("{}: {e}", disc.name)),
        })?;
        check_is_its_solid(disc, size, mesh, &lens)?;
        out = merge(&out, &lens)?;
    }
    let ties = lenses
        .iter()
        .map(|disc| seat_tie(&out, &disc.name))
        .collect::<Result<_, _>>()?;
    Ok((out, ties))
}

fn failed(detail: String) -> rumi_core::Error {
    rumi_core::Error::Failed {
        what: "hex_lenses",
        detail,
    }
}

/// The largest radius about `disc`'s axis and the least and greatest height along it of `nodes`, in mm.
fn extent(disc: &CappedDisc, nodes: impl Iterator<Item = Point3>) -> [f64; 3] {
    let xyz = |x: Length, y: Length, z: Length| [x.value(), y.value(), z.value()];
    let f = &disc.frame;
    let (o, a) = (
        xyz(f.origin.x, f.origin.y, f.origin.z),
        xyz(f.z_axis.x, f.z_axis.y, f.z_axis.z),
    );
    nodes.fold([0.0, f64::INFINITY, f64::NEG_INFINITY], |[r, lo, hi], p| {
        let p = xyz(p.x, p.y, p.z);
        let d: [f64; 3] = std::array::from_fn(|k| p[k] - o[k]);
        let z: f64 = (0..3).map(|k| d[k] * a[k]).sum();
        let off: [f64; 3] = std::array::from_fn(|k| d[k] - z * a[k]);
        let radius = off[0].hypot(off[1]).hypot(off[2]);
        [r.max(radius), lo.min(z), hi.max(z)]
    })
}

/// Refuses `lens`, `disc`'s mesh, when it does not fill the region of `disc`'s name in `mesh`. Both meshes'
/// nodes lie on the true surfaces, so their extents differ by at most the sagitta of a chord of length `size`.
fn check_is_its_solid(
    disc: &CappedDisc,
    size: Length,
    mesh: &VolumeMesh,
    lens: &VolumeMesh,
) -> Result<(), rumi_core::Error> {
    let cells = mesh
        .regions
        .iter()
        .enumerate()
        .filter(|(_, r)| **r == disc.name);
    let solid = cells.flat_map(|(c, _)| {
        let mids = mesh.tet_mids.get(c).into_iter().flatten();
        mesh.tets[c].iter().chain(mids).map(|&n| mesh.nodes[n])
    });
    let (part, solid) = (
        extent(disc, lens.nodes.iter().copied()),
        extent(disc, solid),
    );
    let rho = [disc.front.profile, disc.back.profile]
        .into_iter()
        .filter_map(|p| match p {
            Profile::Flat => None,
            Profile::Sphere { radius } => Some(radius.value().abs()),
        })
        .fold(disc.radius.value(), f64::min);
    let sagitta = size.value() * size.value() / (8.0 * rho);
    if (0..3).any(|k| (part[k] - solid[k]).abs() > sagitta) {
        return Err(failed(format!(
            "{}: the part is not the solid it replaces: largest radius, least and greatest z are {part:?} mm \
             in the part and {solid:?} mm in the solid, more than {sagitta} mm apart",
            disc.name
        )));
    }
    Ok(())
}

/// The tie of `barrel:<lens>` to the one seat of the lens that takes every one of its nodes.
fn seat_tie(mesh: &VolumeMesh, lens: &str) -> Result<Tie, rumi_core::Error> {
    let slave = format!("barrel:{lens}");
    let [seat0, seat1] = ["seat0", "seat1"].map(|seat| {
        let tie = Tie {
            slave: slave.clone(),
            master: format!("{lens}:{seat}"),
        };
        match tie_rows(mesh, &tie, Interp::Tri6, 1) {
            Ok(_) => Ok(Ok(tie)),
            Err(rumi_fem::Error::NotImplemented { what }) => {
                Err(rumi_core::Error::NotImplemented { what })
            }
            Err(e) => Ok(Err(e)),
        }
    });
    match (seat0?, seat1?) {
        (Ok(tie), Err(_)) | (Err(_), Ok(tie)) => Ok(tie),
        (Ok(a), Ok(b)) => Err(failed(format!(
            "{lens}: {slave} ties to both {} and {}",
            a.master, b.master
        ))),
        (Err(a), Err(b)) => Err(failed(format!(
            "{lens}: {slave} ties to neither {lens}:seat0 nor {lens}:seat1: {a}; {b}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use rumi_core::tolerance::IMPORT_BOOLEAN;
    use rumi_core::units::Point3;
    use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
    use rumi_parts::{CapFace, Profile, axis_frame};
    use rumi_validate::{Validate, validate_cells};

    use super::*;

    const H_MM: f64 = 2.0;

    /// `fixtures/step/triplet.py`'s `LENSES`: rim radius, `z` of the front and back vertices, the front's radius
    /// of curvature and cap radius, the back's radius of curvature, in mm.
    const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
        (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
        (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
        (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
    ];

    fn lenses() -> Vec<CappedDisc> {
        let sphere = |r: f64| Profile::Sphere {
            radius: Length::new(r),
        };
        LENSES
            .iter()
            .enumerate()
            .map(|(k, &(rim, zb, zt, rb, ab, rt))| {
                let mut frame = axis_frame();
                frame.origin = Point3 {
                    z: Length::new(zb),
                    ..Point3::default()
                };
                CappedDisc {
                    name: format!("lens{}", k + 1),
                    frame,
                    radius: Length::new(rim),
                    thickness: Length::new(zt - zb),
                    front: CapFace {
                        profile: sphere(rb),
                        cap_radius: Some(Length::new(ab)),
                    },
                    back: CapFace {
                        profile: sphere(-rt),
                        cap_radius: None,
                    },
                    front_tag: Some(format!("opt:{}", 2 * k)),
                    back_tag: Some(format!("opt:{}", 2 * k + 1)),
                }
            })
            .collect()
    }

    /// The all-Tet10 Gmsh mesh of `triplet.step` at `H_MM`, its runs under a directory of the test's own.
    fn triplet(name: &str) -> VolumeMesh {
        let runs = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join(format!("rumi-mcp-hex-lenses-{name}"));
        let _ = std::fs::remove_dir_all(&runs);
        let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step");
        let spec = MeshSpec {
            size: Length::new(H_MM),
            order: ElementOrder::Quadratic,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        let (_, mesh) = mesh_step_spec(&step, &spec, &runs).expect("gmsh meshes the triplet");
        std::fs::remove_dir_all(&runs).expect("remove the runs");
        mesh
    }

    /// oracle: property `rumi-validate`'s checkers and `tie_rows`' placement (ADR-0079)
    #[test]
    fn the_triplet_ties_three_seats() {
        let (mesh, ties) =
            tied_mesh(&triplet("tied"), &lenses(), Length::new(H_MM)).expect("the triplet ties");
        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
        assert_eq!(
            regions,
            BTreeSet::from(["barrel", "lens1", "lens2", "lens3"])
        );
        assert!(!mesh.tets.is_empty() && !mesh.hexes.is_empty() && !mesh.wedges.is_empty());
        assert_eq!(mesh.tet_mids.len(), mesh.tets.len());

        let mut tags: BTreeSet<String> = (0..6).map(|k| format!("opt:{k}")).collect();
        for k in 1..=3 {
            tags.extend([
                format!("barrel:lens{k}"),
                format!("lens{k}:rim"),
                format!("lens{k}:seat0"),
            ]);
        }
        // The barrel keeps the Gmsh run's own `gmsh:<n>` tags on its unnamed faces.
        let got: BTreeSet<String> = mesh
            .face_tags()
            .into_iter()
            .filter(|t| !t.starts_with("gmsh:"))
            .map(String::from)
            .collect();
        assert_eq!(got, tags);

        let expected: Vec<Tie> = (1..=3)
            .map(|k| Tie {
                slave: format!("barrel:lens{k}"),
                master: format!("lens{k}:seat0"),
            })
            .collect();
        assert_eq!(ties, expected);

        let cells = validate_cells(&mesh);
        assert!(cells.is_pass(), "{cells}");
        // The mesh checks read tet meshes only, so they run on the barrel: the first nodes, the tets, and the
        // tags that have mid-edge nodes.
        let mut barrel = VolumeMesh {
            nodes: mesh.nodes.clone(),
            tets: mesh.tets.clone(),
            regions: mesh.regions[..mesh.tets.len()].to_vec(),
            boundary: mesh.boundary.clone(),
            tet_mids: mesh.tet_mids.clone(),
            boundary_mids: mesh.boundary_mids.clone(),
            ..VolumeMesh::default()
        };
        barrel
            .boundary
            .retain(|tag, _| mesh.boundary_mids.contains_key(tag));
        let corners = mesh.tets.iter().flatten();
        let last = corners.chain(mesh.tet_mids.iter().flatten()).max();
        barrel
            .nodes
            .truncate(last.expect("the barrel has tets") + 1);
        assert!(barrel.regions.iter().all(|r| r == "barrel"));
        let report = barrel.validate();
        assert!(report.is_pass(), "{report}");
    }

    /// oracle: property the part must be the solid it replaces, to its own sagitta
    #[test]
    fn a_lens_that_is_not_its_solid_is_refused() {
        let solid = triplet("wider");
        let mut wider = lenses();
        wider[0].radius = Length::new(wider[0].radius.value() + 0.5);
        let e = tied_mesh(&solid, &wider, Length::new(H_MM)).expect_err("a wider lens is refused");
        let rumi_core::Error::Failed { what, detail } = e else {
            panic!("expected Failed, got {e}");
        };
        assert_eq!(what, "hex_lenses");
        assert!(detail.contains("lens1"), "{detail}");

        let mut taller = lenses();
        taller[1].thickness = Length::new(taller[1].thickness.value() + 0.5);
        let e =
            tied_mesh(&solid, &taller, Length::new(H_MM)).expect_err("a taller lens is refused");
        assert!(e.to_string().contains("lens2"), "{e}");
    }
}
