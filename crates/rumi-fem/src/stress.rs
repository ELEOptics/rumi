//! Scalar measures of a Voigt stress `[xx, yy, zz, xy, yz, zx]` (the order [`crate::element_stress`]
//! returns): von Mises equivalent stress and the principal stresses; and nodal stress averaged per region.

use std::collections::BTreeMap;

use faer::{Mat, Side};
use rumi_core::Stress;
use rumi_mesh::VolumeMesh;

use crate::{Error, Loads};
use rumi_core::Length;

/// Per-cell stress `σ = D (B u − α ΔT [1, 1, 1, 0, 0, 0])` in Pa, Voigt `[xx, yy, zz, xy, yz, zx]`, for the
/// displacement `u` (mm, per node, as [`crate::solve_elastic`] returns it) on `mesh` with `material[c]` in cell `c`,
/// one stress per cell in ADR-0058's order (`mesh.tets`, then `hexes`, then `wedges`, then `pyramids`).
/// ΔT is the tet's mean of `loads.temperature − loads.t_ref`, the thermal strain [`crate::solve_elastic`] loads
/// with; B and D are the ones its stiffness uses, so a solved `u` gives the stress of that solve. Tet4
/// stress is constant in each tet. On a Tet10 mesh (`mesh.tet_mids` non-empty) it is the stress at the tet's
/// centroid (ADR-0024), with B through the isoparametric Jacobian and ΔT interpolated from all ten nodes.
/// `loads.body_force` does not enter. A hex's or wedge's stress is at its centroid (Hex8 at `ξ = 0`, where
/// `Hex8::Incompatible`'s modes add no strain; Wedge6 at `(1/3, 1/3, 0)`), ΔT the mean of its corners'. A
/// pyramid's is at its centroid, a quarter of the way from its base to its apex, ΔT interpolated there: 3/4 of
/// the base's mean plus 1/4 of the apex's (ADR-0106).
///
/// A `material` that is not one per cell (then `nodes` is the cell count), or a `temperature` or `u` that is
/// not one value per node, returns [`Error::SourceLength`]; a Tet10 with a non-positive centroid Jacobian is
/// [`Error::Folded`] naming the tet, or [`Error::Singular`] when its corners are inverted; a hex, wedge or
/// pyramid with one there or at a quadrature point is [`Error::Singular`] naming it. A hex, wedge or
/// pyramid corner outside the mesh is [`Error::NodeOutOfRange`], one in `tet_mids` [`Error::MidNodeInCell`].
pub fn element_stress(
    mesh: &VolumeMesh,
    material: &[crate::ElasticMaterial],
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<Vec<[Stress; 6]>, Error> {
    crate::elastic::element_stress(mesh, material, loads, u)
}

/// [`nodal_stress`]'s result: region -> `(node, σ)` per node of that region, ascending by node; σ is a Voigt
/// stress `[xx, yy, zz, xy, yz, zx]` in Pa.
pub type NodalStress = BTreeMap<String, Vec<(usize, [Stress; 6])>>;

/// Per-region nodal stress: for each region of `mesh.regions`, `(node, σ)` for every node of that region's
/// cells (mid-edge nodes too on a Tet10 mesh), ascending by node, σ the volume-weighted mean of `sigma` (one
/// Voigt stress per cell in ADR-0058's order, as [`crate::element_stress`] returns) over the node's cells
/// in that region only. Tet4 stress jumps across a bonded interface, so a node shared by two regions gets one
/// value in each, never a blend.
///
/// `mesh.regions` or `sigma` without one entry per cell returns [`Error::SourceLength`] (`nodes` is the cell
/// count), as does a non-empty `mesh.tet_mids` without one per tet (`nodes` is the tet count). A hex, wedge or
/// pyramid weighs `∫ det J dV` by its quadrature rule; one with a non-positive Jacobian is [`Error::Singular`], and its
/// corners are checked as [`crate::element_stress`] checks them. A tet's weight is its absolute corner volume, so orientation does not change a mean. A tet of
/// zero volume is not an error: a node whose tet volumes sum to zero gets `0 / 0`, so its values are
/// non-finite. Callers check for non-finite values, as `rumi_structural::run_static` does; there a
/// zero-volume tet's own element stress is already non-finite, and `stress.json`'s check fails first.
///
/// On a Tet10 mesh (`mesh.tet_mids` non-empty) a tet's one centroid stress goes to its ten nodes, the six
/// mid-edge nodes included, so every node of a region appears in its result.
pub fn nodal_stress(mesh: &VolumeMesh, sigma: &[[Stress; 6]]) -> Result<NodalStress, Error> {
    let tets = mesh.tets.len();
    let cells = mesh.cell_count();
    for len in [mesh.regions.len(), sigma.len()] {
        if len != cells {
            return Err(Error::SourceLength { len, nodes: cells });
        }
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != tets {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: tets,
        });
    }
    // region -> node -> (Σ V σ, Σ V)
    let mut sums: BTreeMap<&str, BTreeMap<usize, ([f64; 6], f64)>> = BTreeMap::new();
    let xyz = crate::elastic::nodes_m(mesh);
    for (k, ((t, region), s)) in mesh.tets.iter().zip(&mesh.regions).zip(sigma).enumerate() {
        // |V| of the corner tet: orientation must not change a mean.
        let v = crate::tet4::volume_and_gradients(t.map(|i| xyz[i])).0.abs();
        let nodes = sums.entry(region.as_str()).or_default();
        // A Tet10's one (centroid) stress goes to its mid-edge nodes too.
        let mids = mesh.tet_mids.get(k).into_iter().flatten();
        for &n in t.iter().chain(mids) {
            let (acc, w) = nodes.entry(n).or_insert(([0.0; 6], 0.0));
            for (a, c) in acc.iter_mut().zip(s) {
                *a += v * c.value();
            }
            *w += v;
        }
    }
    let others = crate::elastic::linear_cells(mesh, &xyz)?;
    for ((cell, region), s) in others.iter().zip(&mesh.regions[tets..]).zip(&sigma[tets..]) {
        let nodes = sums.entry(region.as_str()).or_default();
        for &n in cell.nodes {
            let (acc, w) = nodes.entry(n).or_insert(([0.0; 6], 0.0));
            for (a, c) in acc.iter_mut().zip(s) {
                *a += cell.volume * c.value();
            }
            *w += cell.volume;
        }
    }
    Ok(sums
        .into_iter()
        .map(|(region, nodes)| {
            let mean = nodes
                .into_iter()
                .map(|(n, (acc, w))| (n, acc.map(|a| Stress::new(a / w))))
                .collect();
            (region.to_string(), mean)
        })
        .collect())
}

/// Von Mises equivalent stress of the Voigt stress `s` `[xx, yy, zz, xy, yz, zx]`:
/// `√(½ ((σxx − σyy)² + (σyy − σzz)² + (σzz − σxx)²) + 3 (τxy² + τyz² + τzx²))`.
pub fn von_mises(s: [Stress; 6]) -> Stress {
    let [xx, yy, zz, xy, yz, zx] = s.map(Stress::value);
    let normal = (xx - yy).powi(2) + (yy - zz).powi(2) + (zz - xx).powi(2);
    let shear = xy * xy + yz * yz + zx * zx;
    Stress::new((0.5 * normal + 3.0 * shear).sqrt())
}

/// Principal stresses of the Voigt stress `s` `[xx, yy, zz, xy, yz, zx]`, ascending: the eigenvalues of the
/// symmetric 3×3 stress tensor, from faer's self-adjoint eigensolver, which handles repeated roots.
/// A non-finite component, or a solver that does not converge, gives three NaN. Non-finite input is
/// checked before the solver, which can otherwise return a partial result with some entries finite.
pub fn principal_stresses(s: [Stress; 6]) -> [Stress; 3] {
    let [xx, yy, zz, xy, yz, zx] = s.map(Stress::value);
    if ![xx, yy, zz, xy, yz, zx].iter().all(|v| v.is_finite()) {
        return [Stress::new(f64::NAN); 3];
    }
    let tensor = [[xx, xy, zx], [xy, yy, yz], [zx, yz, zz]];
    let m = Mat::from_fn(3, 3, |i, j| tensor[i][j]);
    match m.self_adjoint_eigenvalues(Side::Lower) {
        Ok(ev) => [ev[0], ev[1], ev[2]].map(Stress::new),
        Err(_) => [Stress::new(f64::NAN); 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voigt(v: [f64; 6]) -> [Stress; 6] {
        v.map(Stress::new)
    }

    fn close(got: Stress, want: f64, scale: f64, what: &str) {
        assert!(
            (got.value() - want).abs() <= crate::tolerances::STRESS_REL * scale,
            "{what} = {} Pa, want {want} Pa",
            got.value()
        );
    }

    fn principal_close(got: [Stress; 3], want: [f64; 3], scale: f64, what: &str) {
        for (k, (g, w)) in got.into_iter().zip(want).enumerate() {
            close(g, w, scale, &format!("{what} σ{}", k + 1));
        }
    }

    #[test]
    fn von_mises_and_principal_closed_forms() {
        // oracle: closed-form. Uniaxial σxx = s has principal stresses (0, 0, s) and von Mises |s|; pure
        // shear τxy = τ has (−τ, 0, τ) and √3 τ; hydrostatic p has (p, p, p) and 0 (a triple root).
        let s = -12.5e6;
        let uniaxial = voigt([s, 0.0, 0.0, 0.0, 0.0, 0.0]);
        principal_close(
            principal_stresses(uniaxial),
            [s, 0.0, 0.0],
            s.abs(),
            "uniaxial",
        );
        close(von_mises(uniaxial), s.abs(), s.abs(), "uniaxial von Mises");

        let s = 12.5e6;
        let uniaxial_z = voigt([0.0, 0.0, s, 0.0, 0.0, 0.0]);
        principal_close(
            principal_stresses(uniaxial_z),
            [0.0, 0.0, s],
            s,
            "uniaxial z",
        );
        close(von_mises(uniaxial_z), s, s, "uniaxial z von Mises");

        let tau = 3.0e6;
        for (i, what) in [(3, "τxy"), (4, "τyz"), (5, "τzx")] {
            let mut v = [0.0; 6];
            v[i] = tau;
            let shear = voigt(v);
            principal_close(principal_stresses(shear), [-tau, 0.0, tau], tau, what);
            close(von_mises(shear), 3f64.sqrt() * tau, tau, what);
        }

        let p = -0.1e6;
        let hydro = voigt([p, p, p, 0.0, 0.0, 0.0]);
        principal_close(principal_stresses(hydro), [p, p, p], p.abs(), "hydrostatic");
        close(von_mises(hydro), 0.0, p.abs(), "hydrostatic von Mises");
    }

    /// Points in mm.
    fn mesh(points: &[[f64; 3]], tets: &[[usize; 4]], regions: &[&str]) -> VolumeMesh {
        use rumi_core::{Length, Point3};
        VolumeMesh {
            nodes: points
                .iter()
                .map(|&[x, y, z]| Point3 {
                    x: Length::new(x),
                    y: Length::new(y),
                    z: Length::new(z),
                })
                .collect(),
            tets: tets.to_vec(),
            regions: regions.iter().map(|r| r.to_string()).collect(),
            ..Default::default()
        }
    }

    fn voigt_close(got: [Stress; 6], want: [Stress; 6], what: &str) {
        let scale = want.iter().map(|s| s.value().abs()).fold(0.0, f64::max);
        for (k, (g, w)) in got.into_iter().zip(want).enumerate() {
            close(g, w.value(), scale, &format!("{what} σ[{k}]"));
        }
    }

    #[test]
    fn hex_and_wedge_stress_takes_the_corner_mean_dt() {
        // oracle: closed-form. u = 0, so σ = −D α ΔT̄ [1, 1, 1] = −E α ΔT̄ / (1 − 2ν) on the normals, ΔT̄
        // the mean of the cell's corner ΔT. The corners' ΔT are not symmetric about the centroid's value.
        use rumi_core::{Cte, Ratio, Temperature};
        let (e, nu, alpha) = (70e9, 0.3, 23e-6);
        let material = crate::ElasticMaterial {
            e: Stress::new(e),
            nu: Ratio::new(nu),
            alpha: Cte::new(alpha),
        };
        let cube = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        let prism = [0, 1, 3, 4, 5, 7].map(|i| cube[i]);
        let mut hex = mesh(&cube, &[], &["r"]);
        hex.hexes.push([0, 1, 2, 3, 4, 5, 6, 7]);
        let mut wedge = mesh(&prism, &[], &["r"]);
        wedge.wedges.push([0, 1, 2, 3, 4, 5]);
        for (m, kind) in [(hex, "hex"), (wedge, "wedge")] {
            let n = m.nodes.len();
            let dt: Vec<f64> = (0..n).map(|i| (i * i) as f64).collect();
            let mean = dt.iter().sum::<f64>() / n as f64;
            let temperature: Vec<_> = dt.iter().map(|&t| Temperature::new(t)).collect();
            let loads = crate::Loads {
                temperature: &temperature,
                t_ref: Temperature::new(0.0),
                body_force: &[],
            };
            let u = vec![[rumi_core::Length::new(0.0); 3]; n];
            let got = element_stress(&m, &[material], &loads, &u).expect("element stress");
            let p = -e * alpha * mean / (1.0 - 2.0 * nu);
            voigt_close(got[0], voigt([p, p, p, 0.0, 0.0, 0.0]), kind);
        }
    }

    #[test]
    fn nodal_stress_weights_hexes_and_wedges_by_volume() {
        // oracle: closed-form. In each mesh two cells of one region share only node 0, the second twice the
        // first's size, so eight times its volume: node 0's mean is (σ₁ + 8 σ₂) / 9.
        let small = [
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        let large = small.map(|p| p.map(|c| -2.0 * c));
        let points: Vec<_> = [[0.0; 3]].into_iter().chain(small).chain(large).collect();
        // The large cell is the small one reflected through node 0 (negative determinant), so its
        // bottom and top are swapped to keep it positively oriented.
        let mut hex = mesh(&points, &[], &["r", "r"]);
        hex.hexes = vec![[0, 1, 2, 3, 4, 5, 6, 7], [11, 12, 13, 14, 0, 8, 9, 10]];
        let mut wedge = mesh(&points, &[], &["r", "r"]);
        wedge.wedges = vec![[0, 1, 3, 4, 5, 7], [11, 12, 14, 0, 8, 10]];
        let s1 = voigt([9.0e6, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let s2 = voigt([0.0, 0.0, 0.0, 0.0, 0.0, 9.0e6]);
        for (m, kind) in [(hex, "hex"), (wedge, "wedge")] {
            let got = nodal_stress(&m, &[s1, s2]).expect("valid input");
            let (node, s) = got["r"][0];
            assert_eq!(node, 0, "{kind}");
            voigt_close(s, voigt([1.0e6, 0.0, 0.0, 0.0, 0.0, 8.0e6]), kind);
        }
    }

    #[test]
    fn pyramid_stress_takes_dt_at_the_centroid() {
        // oracle: closed-form. u = 0, so σ = −E α ΔT / (1 − 2ν) on the normals. A pyramid's centroid is a
        // quarter of the height up, where its shape functions weigh the base 3/4 and the apex 1/4.
        use rumi_core::{Cte, Ratio, Temperature};
        let (e, nu, alpha) = (70e9, 0.3, 23e-6);
        let material = crate::ElasticMaterial {
            e: Stress::new(e),
            nu: Ratio::new(nu),
            alpha: Cte::new(alpha),
        };
        let mut m = mesh(
            &[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.5, 0.5, 1.0],
            ],
            &[],
            &["r"],
        );
        m.pyramids.push([0, 1, 2, 3, 4]);
        let temperature = [1.0, 4.0, 9.0, 16.0, 100.0].map(Temperature::new);
        let loads = crate::Loads {
            temperature: &temperature,
            t_ref: Temperature::new(0.0),
            body_force: &[],
        };
        let u = [[Length::new(0.0); 3]; 5];
        let got = element_stress(&m, &[material], &loads, &u).expect("element stress");
        let dt = 0.75 * 7.5 + 0.25 * 100.0;
        let p = -e * alpha * dt / (1.0 - 2.0 * nu);
        voigt_close(got[0], voigt([p, p, p, 0.0, 0.0, 0.0]), "pyramid");
    }

    #[test]
    fn nodal_stress_weights_pyramids_by_volume() {
        // oracle: closed-form. Two pyramids of one region share only node 0, the second twice the first's
        // size, so eight times its volume: node 0's mean is (σ₁ + 8 σ₂) / 9.
        let small = [
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.5, 0.5, 1.0],
        ];
        let large = small.map(|p| p.map(|c| -2.0 * c));
        let points: Vec<_> = [[0.0; 3]].into_iter().chain(small).chain(large).collect();
        let mut m = mesh(&points, &[], &["r", "r"]);
        // The large one is reflected through node 0, so its base runs the other way.
        m.pyramids = vec![[0, 1, 2, 3, 4], [0, 7, 6, 5, 8]];
        let s1 = voigt([9.0e6, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let s2 = voigt([0.0, 0.0, 0.0, 0.0, 0.0, 9.0e6]);
        let got = nodal_stress(&m, &[s1, s2]).expect("valid input");
        let (node, s) = got["r"][0];
        assert_eq!(node, 0);
        voigt_close(s, voigt([1.0e6, 0.0, 0.0, 0.0, 0.0, 8.0e6]), "pyramid");
    }

    #[test]
    fn nodal_stress_never_mixes_regions() {
        // oracle: spec, issue #195. Two tets share the face (1, 2, 3); "metal" holds one, "glass" the
        // other. With one tet per region a node's per-region mean is that tet's σ, so each shared node
        // appears once per region with that region's σ, never a blend.
        let m = mesh(
            &[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 1.0, 1.0],
            ],
            &[[0, 1, 2, 3], [1, 2, 3, 4]],
            &["metal", "glass"],
        );
        let metal = voigt([-1.61e6, -1.61e6, 0.0, 0.0, 0.0, 0.0]);
        let glass = voigt([-0.56e6, -0.56e6, 0.0, 2.0e5, 0.0, 0.0]);
        let got = nodal_stress(&m, &[metal, glass]).expect("valid input");
        let nodes = |r: &str| {
            got.get(r)
                .map(|v| v.iter().map(|&(n, _)| n).collect::<Vec<_>>())
        };
        assert_eq!(nodes("metal"), Some(vec![0, 1, 2, 3]), "{got:?}");
        assert_eq!(nodes("glass"), Some(vec![1, 2, 3, 4]), "{got:?}");
        assert_eq!(got.len(), 2, "{got:?}");
        for (region, want) in [("metal", metal), ("glass", glass)] {
            for &(n, s) in &got[region] {
                voigt_close(s, want, &format!("{region} node {n}"));
            }
        }
    }

    #[test]
    fn nodal_stress_weights_by_volume() {
        // oracle: closed-form. Two tets of one region share only node 0, with volumes 1/6 and 8/6 mm³, so
        // node 0's mean is (σ₁ + 8 σ₂) / 9; every other node is in one tet and keeps its σ.
        let m = mesh(
            &[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [-2.0, 0.0, 0.0],
                [0.0, -2.0, 0.0],
                [0.0, 0.0, -2.0],
            ],
            &[[0, 1, 2, 3], [0, 5, 4, 6]],
            &["r", "r"],
        );
        let s1 = voigt([9.0e6, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let s2 = voigt([0.0, 0.0, 0.0, 0.0, 0.0, 9.0e6]);
        let got = nodal_stress(&m, &[s1, s2]).expect("valid input");
        let r = &got["r"];
        assert_eq!(
            r.iter().map(|&(n, _)| n).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6]
        );
        voigt_close(r[0].1, voigt([1.0e6, 0.0, 0.0, 0.0, 0.0, 8.0e6]), "node 0");
        for &(n, s) in &r[1..] {
            voigt_close(s, if n <= 3 { s1 } else { s2 }, &format!("node {n}"));
        }
    }

    #[test]
    fn inverted_tet_equals_its_twin() {
        // oracle: property. Orientation does not change a mean: the second tet of
        // `nodal_stress_weights_by_volume` with two corners swapped (inverted) gives the same nodal stress
        // as its positively oriented twin.
        let points = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [-2.0, 0.0, 0.0],
            [0.0, -2.0, 0.0],
            [0.0, 0.0, -2.0],
        ];
        let sigma = [
            voigt([9.0e6, 0.0, 0.0, 0.0, 0.0, 0.0]),
            voigt([0.0, 0.0, 0.0, 0.0, 0.0, 9.0e6]),
        ];
        let twin = nodal_stress(
            &mesh(&points, &[[0, 1, 2, 3], [0, 5, 4, 6]], &["r", "r"]),
            &sigma,
        )
        .expect("valid input");
        let inverted = nodal_stress(
            &mesh(&points, &[[0, 1, 2, 3], [0, 4, 5, 6]], &["r", "r"]),
            &sigma,
        )
        .expect("valid input");
        assert_eq!(twin["r"].len(), inverted["r"].len(), "{inverted:?}");
        for (&(n, a), &(m, b)) in twin["r"].iter().zip(&inverted["r"]) {
            assert_eq!(n, m);
            voigt_close(b, a, &format!("node {n}"));
        }
    }

    #[test]
    fn tet10_mid_nodes_get_stress() {
        // oracle: property. A single Tet10 has one stress at its centroid, so each of its ten nodes (four
        // corners and six mid-edge nodes) gets exactly that stress.
        let m = crate::promote_tet10(crate::one_tet());
        let m = VolumeMesh {
            regions: vec!["r".into()],
            ..m
        };
        let s = voigt([1.0e6, -2.0e6, 3.0e6, 4.0e5, 5.0e5, 6.0e5]);
        let got = nodal_stress(&m, &[s]).expect("valid input");
        assert_eq!(
            got["r"].iter().map(|&(n, _)| n).collect::<Vec<_>>(),
            (0..10).collect::<Vec<_>>(),
            "{got:?}"
        );
        for &(n, v) in &got["r"] {
            voigt_close(v, s, &format!("node {n}"));
        }
    }

    #[test]
    fn nodal_stress_wrong_lengths_are_errors() {
        // oracle: spec, `nodal_stress`' rustdoc: regions or sigma without one entry per cell is SourceLength
        // with nodes the cell count.
        let m = crate::one_tet();
        let s = voigt([0.0; 6]);
        assert_eq!(
            nodal_stress(&m, &[s]),
            Err(Error::SourceLength { len: 0, nodes: 1 }),
            "no region per tet"
        );
        let m = VolumeMesh {
            regions: vec!["r".into()],
            ..m
        };
        assert_eq!(
            nodal_stress(&m, &[s, s]),
            Err(Error::SourceLength { len: 2, nodes: 1 }),
            "two stresses for one tet"
        );
    }

    #[test]
    fn short_tet_mids_is_source_length() {
        // oracle: spec, `nodal_stress`' rustdoc: a non-empty `tet_mids` not parallel to `tets` is
        // SourceLength with nodes the tet count, as `solve_elastic` returns.
        let one = crate::promote_tet10(crate::one_tet());
        let m = VolumeMesh {
            tets: vec![one.tets[0], one.tets[0]],
            regions: vec!["r".into(), "r".into()],
            tet_mids: one.tet_mids.clone(),
            ..one
        };
        let s = voigt([0.0; 6]);
        assert_eq!(
            nodal_stress(&m, &[s, s]),
            Err(Error::SourceLength { len: 1, nodes: 2 })
        );
    }

    #[test]
    fn nodal_stress_zero_volume_tet_is_non_finite() {
        // oracle: closed-form. Node 3 moved onto node 0 gives a tet of zero volume, so every node's mean is
        // Σ V σ / Σ V = 0 / 0: non-finite, as `nodal_stress`' rustdoc says, for the caller to check.
        let mut m = crate::one_tet();
        m.nodes[3] = m.nodes[0];
        m.regions = vec!["r".into()];
        let got = nodal_stress(&m, &[voigt([1.0e6; 6])]).expect("valid lengths");
        assert_eq!(got["r"].len(), 4, "{got:?}");
        for &(n, s) in &got["r"] {
            assert!(
                s.iter().all(|c| !c.value().is_finite()),
                "node {n} gives {s:?}, want non-finite"
            );
        }
    }

    #[test]
    fn non_finite_component_gives_three_nan() {
        // oracle: spec, `principal_stresses`' rustdoc: a non-finite component gives three NaN (Pa).
        for v in [
            [1e6, 1e6, 1e6, f64::NAN, 1e6, 1e6],
            [f64::INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0],
        ] {
            let got = principal_stresses(voigt(v)).map(Stress::value);
            assert!(
                got.iter().all(|x| x.is_nan()),
                "{v:?} gives {got:?}, want three NaN"
            );
        }
    }
}
