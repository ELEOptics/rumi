//! Writes the model blocks of CalculiX's `job.inp` that both analyses share (`agent_docs/oracles/calculix.md`,
//! Constraints): nodes, elements, one element set and solid section per region, materials, the initial
//! temperature, the `NALL` set, and the fixed temperatures and displacement constraints rumi applied.
//! SI units: coordinates in m (rumi's mm / 1000), ids from 1. Cards and node order are the CalculiX 2.23
//! manual's: a `C3D10` lists its four corners, then the mid-edge nodes of edges 1-2, 2-3, 3-1, 1-4, 2-4, 3-4,
//! which is the order of `VolumeMesh::tet_mids` (VTK_QUADRATIC_TETRA, ADR-0024).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rumi_core::{Conductivity, Length, Temperature};
use rumi_mesh::VolumeMesh;
use rumi_structural::{Axis, ElasticMaterial};

use crate::Error;

/// What [`write_model`] writes besides the mesh. Fill only what the analysis uses: a thermal run gives `k`
/// and `fixed`, a static run gives `materials` and `constraints`.
#[derive(Debug, Clone, Default)]
pub struct Model {
    /// The temperature at which thermal strain is zero: `*EXPANSION`'s reference and the initial temperature.
    pub t_ref: Temperature,
    /// Elastic material by region name (`*ELASTIC`, `*EXPANSION`).
    pub materials: BTreeMap<String, ElasticMaterial>,
    /// Conductivity by region name (`*CONDUCTIVITY`).
    pub k: BTreeMap<String, Conductivity>,
    /// Nodes held at a temperature, by rumi node id (`rumi_thermal::fixed_nodes`).
    pub fixed: BTreeMap<usize, Temperature>,
    /// Eliminated displacement components `(node, axis, u)` (`rumi_structural::constraints`).
    pub constraints: Vec<(usize, Axis, Length)>,
}

fn bad(detail: String) -> Error {
    Error::Model { detail }
}

/// A float as the `.inp` carries it: shortest exact `e` form.
fn num(x: f64) -> String {
    format!("{x:e}")
}

/// Appends `ids` (rumi ids, written 1-based) as data lines of at most 16 per line, as the manual allows.
fn push_ids(out: &mut String, ids: impl IntoIterator<Item = usize>) {
    let ids: Vec<String> = ids.into_iter().map(|n| (n + 1).to_string()).collect();
    for line in ids.chunks(16) {
        out.push_str(&line.join(", "));
        out.push('\n');
    }
}

fn dof(axis: Axis) -> u8 {
    match axis {
        Axis::X => 1,
        Axis::Y => 2,
        Axis::Z => 3,
    }
}

/// The shared model blocks of `job.inp` for `mesh` and `model`. A node id outside the mesh, a region with
/// neither an elastic material nor a conductivity, or a non-finite value is `Error::Model`.
pub fn write_model(mesh: &VolumeMesh, model: &Model) -> Result<String, Error> {
    let n = mesh.nodes.len();
    let tet10 = !mesh.tet_mids.is_empty();
    if tet10 && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(bad("tet_mids is not parallel to tets".into()));
    }
    if mesh.regions.len() != mesh.tets.len() {
        return Err(bad("regions is not parallel to tets".into()));
    }
    let check = |id: usize, what: &str| {
        if id < n {
            Ok(())
        } else {
            Err(bad(format!(
                "{what} node {id} is outside the mesh's {n} nodes"
            )))
        }
    };
    let mut out = String::new();
    out.push_str("*NODE, NSET=NALL\n");
    for (i, p) in mesh.nodes.iter().enumerate() {
        let (x, y, z) = (p.x.m(), p.y.m(), p.z.m());
        if !(x.is_finite() && y.is_finite() && z.is_finite()) {
            return Err(bad(format!("node {i} has a non-finite coordinate")));
        }
        writeln!(out, "{}, {}, {}, {}", i + 1, num(x), num(y), num(z)).unwrap();
    }

    // Regions in name order, each with its tets.
    let mut regions: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (t, r) in mesh.regions.iter().enumerate() {
        regions.entry(r.as_str()).or_default().push(t);
    }
    let kind = if tet10 { "C3D10" } else { "C3D4" };
    for (i, (name, tets)) in regions.iter().enumerate() {
        writeln!(out, "** region {name}").unwrap();
        writeln!(out, "*ELEMENT, TYPE={kind}, ELSET=REGION{}", i + 1).unwrap();
        for &t in tets {
            let mut ids = mesh.tets[t].to_vec();
            if tet10 {
                ids.extend(mesh.tet_mids[t]);
            }
            for &id in &ids {
                check(id, "element")?;
            }
            write!(out, "{}, ", t + 1).unwrap();
            push_ids(&mut out, ids);
        }
    }
    for (i, (name, _)) in regions.iter().enumerate() {
        let (m, k) = (model.materials.get(*name), model.k.get(*name));
        if m.is_none() && k.is_none() {
            return Err(bad(format!(
                "region {name} has neither an elastic material nor a conductivity"
            )));
        }
        writeln!(out, "*MATERIAL, NAME=MAT{}", i + 1).unwrap();
        if let Some(m) = m {
            writeln!(out, "*ELASTIC\n{}, {}", num(m.e.value()), num(m.nu.value())).unwrap();
            writeln!(
                out,
                "*EXPANSION, ZERO={}\n{}",
                num(model.t_ref.value()),
                num(m.alpha.value())
            )
            .unwrap();
        }
        if let Some(k) = k {
            writeln!(out, "*CONDUCTIVITY\n{}", num(k.value())).unwrap();
        }
        // The body force is written as the vector rho * g, so the density is 1 (calculix.md, Constraints).
        out.push_str("*DENSITY\n1.\n");
        writeln!(
            out,
            "*SOLID SECTION, ELSET=REGION{0}, MATERIAL=MAT{0}",
            i + 1
        )
        .unwrap();
    }
    writeln!(
        out,
        "*INITIAL CONDITIONS, TYPE=TEMPERATURE\nNALL, {}",
        num(model.t_ref.value())
    )
    .unwrap();

    // Fixed temperatures: one set per distinct value.
    let mut by_t: BTreeMap<u64, (f64, Vec<usize>)> = BTreeMap::new();
    for (&node, t) in &model.fixed {
        check(node, "fixed")?;
        by_t.entry(t.value().to_bits())
            .or_insert((t.value(), Vec::new()))
            .1
            .push(node);
    }
    for (i, (t, nodes)) in by_t.values().enumerate() {
        writeln!(out, "*NSET, NSET=FIXT{}", i + 1).unwrap();
        push_ids(&mut out, nodes.iter().copied());
        writeln!(out, "*BOUNDARY\nFIXT{}, 11, 11, {}", i + 1, num(*t)).unwrap();
    }

    // Constraints: one set per (component, value), values in m.
    let mut by_c: BTreeMap<(u8, u64), (f64, Vec<usize>)> = BTreeMap::new();
    for &(node, axis, u) in &model.constraints {
        check(node, "constraint")?;
        let m = u.m();
        by_c.entry((dof(axis), m.to_bits()))
            .or_insert((m, Vec::new()))
            .1
            .push(node);
    }
    for (i, ((d, _), (m, nodes))) in by_c.iter().enumerate() {
        writeln!(out, "*NSET, NSET=CON{}", i + 1).unwrap();
        push_ids(&mut out, nodes.iter().copied());
        writeln!(out, "*BOUNDARY\nCON{}, {d}, {d}, {}", i + 1, num(*m)).unwrap();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::units::{Cte, Point3, Ratio, Stress};

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// One Tet10 with distinct mid-edge ids 4..=9, in VTK edge order (0-1, 1-2, 2-0, 0-3, 1-3, 2-3).
    fn one_tet10() -> VolumeMesh {
        VolumeMesh {
            nodes: (0..10).map(|i| pt(i as f64 * 100.0, 0.0, 0.0)).collect(),
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["a".to_string()],
            boundary: BTreeMap::new(),
            tet_mids: vec![[4, 5, 6, 7, 8, 9]],
            boundary_mids: BTreeMap::new(),
        }
    }

    fn model() -> Model {
        let mut m = Model {
            t_ref: Temperature::new(293.15),
            ..Model::default()
        };
        m.materials.insert(
            "a".to_string(),
            ElasticMaterial {
                e: Stress::new(70e9),
                nu: Ratio::new(0.3),
                alpha: Cte::new(2.3e-5),
            },
        );
        m.k.insert("a".to_string(), Conductivity::new(167.0));
        m
    }

    #[test]
    fn one_tet10_card_order() {
        let inp = write_model(&one_tet10(), &model()).unwrap();
        // Manual, C3D10: corners 1-4, then mid-edge nodes of edges 1-2, 2-3, 3-1, 1-4, 2-4, 3-4.
        assert!(
            inp.contains("*ELEMENT, TYPE=C3D10, ELSET=REGION1\n1, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10\n")
        );
        assert!(inp.contains("*NODE, NSET=NALL\n1, 0e0, 0e0, 0e0\n"));
        assert!(!inp.contains("C3D4"));
    }

    #[test]
    fn units_and_material_cards() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        let mut m = model();
        m.fixed.insert(1, Temperature::new(300.0));
        m.fixed.insert(2, Temperature::new(300.0));
        m.constraints.push((3, Axis::Z, Length::new(0.0)));
        m.constraints.push((0, Axis::X, Length::new(2.0)));
        let inp = write_model(&mesh, &m).unwrap();
        // mm -> m: node 2 is at x = 100 mm = 0.1 m.
        assert!(inp.contains("2, 1e-1, 0e0, 0e0\n"));
        assert!(inp.contains("*ELEMENT, TYPE=C3D4, ELSET=REGION1\n1, 1, 2, 3, 4\n"));
        assert!(inp.contains("*ELASTIC\n7e10, 3e-1\n"));
        assert!(inp.contains("*EXPANSION, ZERO=2.9315e2\n2.3e-5\n"));
        assert!(inp.contains("*CONDUCTIVITY\n1.67e2\n"));
        assert!(inp.contains("*DENSITY\n1.\n"));
        assert!(inp.contains("*SOLID SECTION, ELSET=REGION1, MATERIAL=MAT1\n"));
        assert!(inp.contains("*INITIAL CONDITIONS, TYPE=TEMPERATURE\nNALL, 2.9315e2\n"));
        assert!(inp.contains("*NSET, NSET=FIXT1\n2, 3\n*BOUNDARY\nFIXT1, 11, 11, 3e2\n"));
        // 2 mm = 0.002 m on x; z fixed at 0.
        assert!(inp.contains("*BOUNDARY\nCON1, 1, 1, 2e-3\n"));
        assert!(inp.contains("*BOUNDARY\nCON2, 3, 3, 0e0\n"));
    }
}
