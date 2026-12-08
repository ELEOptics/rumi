//! Writes the model blocks of CalculiX's `job.inp` that both analyses share (`agent_docs/oracles/calculix.md`,
//! Constraints): nodes, elements, one element set and solid section per region, materials, the initial
//! temperature, the `NALL` set, and the fixed temperatures and displacement constraints rumi applied.
//! SI units: coordinates in m (rumi's mm / 1000), ids from 1. Cards and node order are the CalculiX 2.23
//! manual's: a `C3D10` lists its four corners, then the mid-edge nodes of edges 1-2, 2-3, 3-1, 1-4, 2-4, 3-4,
//! which is the order of `VolumeMesh::tet_mids` (VTK_QUADRATIC_TETRA, ADR-0024). Hexes and wedges are `C3D8`
//! and `C3D6` in their VTK order unchanged (probes, `calculix.md`), numbered after the tets (ADR-0058).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rumi_core::{BodyForce, Conductivity, Length, Temperature};
use rumi_mesh::VolumeMesh;
use rumi_structural::{Axis, ElasticMaterial};
use rumi_thermal::Convection;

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

/// The widest data field ccx 2.23 reads: a longer one fails the card (`*ERROR reading *NODE`), found by
/// bisecting a gmsh bar deck against the binary (CR #547).
const FIELD_WIDTH: usize = 20;

/// A float as the `.inp` carries it: shortest exact `e` form, or when that is wider than ccx's
/// [`FIELD_WIDTH`] the most significant digits that fit (at least 13, round-off for the oracle).
fn num(x: f64) -> String {
    let s = format!("{x:e}");
    if s.len() <= FIELD_WIDTH {
        return s;
    }
    (0..17)
        .rev()
        .map(|p| format!("{x:.p$e}"))
        .find(|s| s.len() <= FIELD_WIDTH)
        .expect("a one-digit mantissa and exponent fit")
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
    let (nt, nh) = (mesh.tets.len(), mesh.hexes.len());
    if mesh.regions.len() != nt + nh + mesh.wedges.len() {
        return Err(bad(
            "regions is not parallel to the cells (tets, hexes, wedges)".into(),
        ));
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
    let finite = |x: f64, what: &str| {
        if x.is_finite() {
            Ok(x)
        } else {
            Err(bad(format!("{what} is not finite")))
        }
    };
    finite(model.t_ref.value(), "t_ref")?;
    let mut out = String::new();
    out.push_str("*NODE, NSET=NALL\n");
    for (i, p) in mesh.nodes.iter().enumerate() {
        let (x, y, z) = (p.x.m(), p.y.m(), p.z.m());
        if !(x.is_finite() && y.is_finite() && z.is_finite()) {
            return Err(bad(format!("node {i} has a non-finite coordinate")));
        }
        writeln!(out, "{}, {}, {}, {}", i + 1, num(x), num(y), num(z)).unwrap();
    }

    // Regions in name order, each with its cells in ADR-0058's cell order: tets, then hexes, then wedges.
    let mut regions: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (c, r) in mesh.regions.iter().enumerate() {
        regions.entry(r.as_str()).or_default().push(c);
    }
    let tet_kind = if tet10 { "C3D10" } else { "C3D4" };
    for (i, (name, cells)) in regions.iter().enumerate() {
        writeln!(out, "** region {}", name.escape_debug()).unwrap();
        // One card per kind present, all under the region's ELSET. VTK_HEXAHEDRON and VTK_WEDGE order are
        // the manual's `C3D8` and `C3D6` order (probes of the pinned ccx, calculix.md, Element cards).
        for (kind, lo, hi) in [
            (tet_kind, 0, nt),
            ("C3D8", nt, nt + nh),
            ("C3D6", nt + nh, usize::MAX),
        ] {
            let mut first = true;
            for &c in cells.iter().filter(|&&c| c >= lo && c < hi) {
                let mut ids = match kind {
                    "C3D8" => mesh.hexes[c - nt].to_vec(),
                    "C3D6" => mesh.wedges[c - nt - nh].to_vec(),
                    _ => mesh.tets[c].to_vec(),
                };
                if kind == tet_kind && tet10 {
                    ids.extend(mesh.tet_mids[c]);
                }
                for &id in &ids {
                    check(id, "element")?;
                }
                if first {
                    writeln!(out, "*ELEMENT, TYPE={kind}, ELSET=REGION{}", i + 1).unwrap();
                    first = false;
                }
                write!(out, "{}, ", c + 1).unwrap();
                push_ids(&mut out, ids);
            }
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
            finite(m.e.value(), &format!("e of region {name}"))?;
            finite(m.nu.value(), &format!("nu of region {name}"))?;
            finite(m.alpha.value(), &format!("alpha of region {name}"))?;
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
            finite(k.value(), &format!("k of region {name}"))?;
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
        finite(t.value(), &format!("fixed temperature of node {node}"))?;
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
        let m = finite(u.m(), &format!("constraint value of node {node}"))?;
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

/// One analysis step (`write_step`).
#[derive(Debug, Clone, Copy)]
pub enum Step<'a> {
    /// `*HEAT TRANSFER, STEADY STATE` with `*FILM` on the faces of each convection tag, printing `NT`.
    Thermal {
        /// Convection by boundary tag.
        convection: &'a [Convection],
    },
    /// `*STATIC` with the body force and the nodal temperatures, printing `U`.
    Static {
        /// Body force `[x, y, z]`, N/m^3.
        body_force: [BodyForce; 3],
        /// Nodal temperature by rumi node id.
        temperature: &'a [Temperature],
    },
}

/// Corner indices of a tet's faces F1..F4 (F1 = 1-2-3, F2 = 1-4-2, F3 = 2-4-3, F4 = 3-4-1), the same for
/// `C3D4` and `C3D10`. Source: probes of the pinned `ccx` 2.23 (see `inp::tests::film_face_numbers`).
const TET_FACES: [[usize; 3]; 4] = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];

/// The step block of `job.inp` for `mesh`: it follows [`write_model`]'s blocks. The `*BOUNDARY` blocks
/// there stay in force through the step (a model-level boundary persists), so none is repeated here.
/// A convection tag the mesh does not have, one with quad faces (row AX) or a face of no tet, a temperature list not one per node, or a
/// non-finite value is `Error::Model`.
pub fn write_step(mesh: &VolumeMesh, step: &Step) -> Result<String, Error> {
    let finite = |x: f64, what: &str| {
        if x.is_finite() {
            Ok(x)
        } else {
            Err(bad(format!("{what} is not finite")))
        }
    };
    let mut out = String::from("*STEP\n");
    match step {
        Step::Thermal { convection } => {
            out.push_str("*HEAT TRANSFER, STEADY STATE, SOLVER=SPOOLES\n*FILM\n");
            let mut faces: BTreeMap<[usize; 3], (usize, usize)> = BTreeMap::new();
            for (t, tet) in mesh.tets.iter().enumerate() {
                for (f, c) in TET_FACES.iter().enumerate() {
                    let mut key = c.map(|i| tet[i]);
                    key.sort_unstable();
                    faces.entry(key).or_insert((t, f + 1));
                }
            }
            for c in *convection {
                if mesh
                    .boundary_quads
                    .get(&c.face)
                    .is_some_and(|q| !q.is_empty())
                {
                    return Err(bad(format!(
                        "convection tag {} has quad faces: *FILM on quad faces is refused until row AX (ADR-0058)",
                        c.face
                    )));
                }
                let tris = mesh.boundary.get(&c.face).ok_or_else(|| {
                    bad(format!("convection tag {} is not a boundary tag", c.face))
                })?;
                let h = finite(c.h.value(), &format!("h of tag {}", c.face))?;
                let amb = finite(c.ambient.value(), &format!("ambient of tag {}", c.face))?;
                for tri in tris {
                    let mut key = *tri;
                    key.sort_unstable();
                    let (t, f) = faces.get(&key).ok_or_else(|| {
                        bad(format!("a face of tag {} belongs to no tet", c.face))
                    })?;
                    writeln!(out, "{}, F{f}, {}, {}", t + 1, num(amb), num(h)).unwrap();
                }
            }
            out.push_str("*NODE PRINT, NSET=NALL\nNT\n");
        }
        Step::Static {
            body_force,
            temperature,
        } => {
            if temperature.len() != mesh.nodes.len() {
                return Err(bad(format!(
                    "{} temperatures for {} nodes",
                    temperature.len(),
                    mesh.nodes.len()
                )));
            }
            out.push_str("*STATIC, SOLVER=SPOOLES\n");
            let b = [
                finite(body_force[0].value(), "body force x")?,
                finite(body_force[1].value(), "body force y")?,
                finite(body_force[2].value(), "body force z")?,
            ];
            let mag = b.iter().map(|x| x * x).sum::<f64>().sqrt();
            if mag > 0.0 {
                // `*DLOAD` `GRAV` is a magnitude and a direction; `*DENSITY` is 1 (write_model).
                let regions: std::collections::BTreeSet<&str> =
                    mesh.regions.iter().map(String::as_str).collect();
                out.push_str("*DLOAD\n");
                for i in 1..=regions.len() {
                    writeln!(
                        out,
                        "REGION{i}, GRAV, {}, {}, {}, {}",
                        num(mag),
                        num(b[0] / mag),
                        num(b[1] / mag),
                        num(b[2] / mag)
                    )
                    .unwrap();
                }
            }
            out.push_str("*TEMPERATURE\n");
            for (i, t) in temperature.iter().enumerate() {
                writeln!(
                    out,
                    "{}, {}",
                    i + 1,
                    num(finite(t.value(), "a temperature")?)
                )
                .unwrap();
            }
            out.push_str("*NODE PRINT, NSET=NALL\nU\n");
        }
    }
    out.push_str("*END STEP\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::HeatTransferCoeff;
    use rumi_core::units::{Cte, Point3, Ratio, Stress};

    /// oracle: property. A value whose shortest form is wider than ccx's field is written with the most
    /// digits that fit it; a short one is written as its shortest form, which parses back bit-exact.
    #[test]
    fn num_fits_the_ccx_field() {
        for x in [5.0919685802133414e-3, -1.2345678901234567e-10] {
            let s = num(x);
            assert!(format!("{x:e}").len() > FIELD_WIDTH);
            assert!(s.len() <= FIELD_WIDTH, "{s}");
            let p = s
                .split('.')
                .nth(1)
                .unwrap()
                .split('e')
                .next()
                .unwrap()
                .len();
            assert_eq!(s, format!("{x:.p$e}"));
            assert!(format!("{x:.q$e}", q = p + 1).len() > FIELD_WIDTH);
        }
        for x in [0.1, -3.25e-2, 0.0] {
            let s = num(x);
            assert_eq!(s, format!("{x:e}"));
            assert_eq!(s.parse::<f64>().unwrap().to_bits(), x.to_bits());
        }
    }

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
            ..Default::default()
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

    /// oracle: spec CalculiX manual: a line starting `**` is a comment, one starting `*` a keyword card. A
    /// region name holding a newline adds no card line: every card line equals one of the plain-name deck.
    #[test]
    fn region_name_newline_stays_a_comment() {
        let cards = |inp: &str| -> Vec<String> {
            inp.lines()
                .filter(|l| l.starts_with('*') && !l.starts_with("**"))
                .map(str::to_string)
                .collect()
        };
        let plain = cards(&write_model(&one_tet10(), &model()).unwrap());
        let evil = "a\n*BOUNDARY\nNALL, 1, 1, 0";
        let mut mesh = one_tet10();
        mesh.regions = vec![evil.to_string()];
        let mut m = model();
        let mat = m.materials["a"];
        let k = m.k["a"];
        m.materials = BTreeMap::from([(evil.to_string(), mat)]);
        m.k = BTreeMap::from([(evil.to_string(), k)]);
        let inp = write_model(&mesh, &m).unwrap();
        assert_eq!(cards(&inp), plain);
        assert!(inp.contains("** region a\\n*BOUNDARY"));
    }

    /// oracle: spec, `write_model`'s doc: a non-finite value is `Error::Model`, naming the value.
    #[test]
    fn non_finite_material_is_a_model_error() {
        type Break = Box<dyn Fn(&mut Model)>;
        let cases: Vec<(&str, Break)> = vec![
            ("t_ref", Box::new(|m| m.t_ref = Temperature::new(f64::NAN))),
            (
                "e of",
                Box::new(|m| m.materials.get_mut("a").unwrap().e = Stress::new(f64::NAN)),
            ),
            (
                "nu of",
                Box::new(|m| m.materials.get_mut("a").unwrap().nu = Ratio::new(f64::NAN)),
            ),
            (
                "alpha of",
                Box::new(|m| m.materials.get_mut("a").unwrap().alpha = Cte::new(f64::INFINITY)),
            ),
            (
                "k of",
                Box::new(|m| {
                    m.k.insert("a".into(), Conductivity::new(f64::NAN));
                }),
            ),
            (
                "fixed temperature",
                Box::new(|m| {
                    m.fixed.insert(1, Temperature::new(f64::NAN));
                }),
            ),
            (
                "constraint value",
                Box::new(|m| {
                    m.constraints
                        .push((0, Axis::X, Length::new(f64::NEG_INFINITY)))
                }),
            ),
        ];
        for (what, f) in cases {
            let mut m = model();
            f(&mut m);
            match write_model(&one_tet10(), &m) {
                Err(Error::Model { detail }) => assert!(detail.contains(what), "{what}: {detail}"),
                other => panic!("{what}: {other:?}"),
            }
        }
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

    fn cells_mesh(tets: usize, hexes: usize, wedges: usize, regions: &[&str]) -> VolumeMesh {
        VolumeMesh {
            nodes: (0..12).map(|i| pt(i as f64 * 100.0, 0.0, 0.0)).collect(),
            tets: vec![[0, 1, 2, 3]; tets],
            hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]; hexes],
            wedges: vec![[0, 1, 2, 3, 4, 5]; wedges],
            regions: regions.iter().map(|r| r.to_string()).collect(),
            ..Default::default()
        }
    }

    /// oracle: reference probes of the pinned `ccx` 2.23 (2026-12-07): one `C3D8` with the VTK_HEXAHEDRON
    /// order of the unit cube ran, the same with nodes 2 and 4 swapped (a negative volume) gave "nonpositive jacobian".
    #[test]
    fn hex_card_order() {
        let inp = write_model(&cells_mesh(0, 1, 0, &["a"]), &model()).unwrap();
        assert!(inp.contains("*ELEMENT, TYPE=C3D8, ELSET=REGION1\n1, 1, 2, 3, 4, 5, 6, 7, 8\n"));
    }

    /// oracle: reference probes of the pinned `ccx` 2.23 (2026-12-07): one `C3D6` in VTK_WEDGE order (nodes
    /// 1-2-3 counter-clockwise seen from 4-5-6, as rumi's rule) ran; with 2/3 and 5/6 swapped it gave
    /// "nonpositive jacobian". So no swap is needed.
    #[test]
    fn wedge_card_order() {
        let inp = write_model(&cells_mesh(0, 0, 1, &["a"]), &model()).unwrap();
        assert!(inp.contains("*ELEMENT, TYPE=C3D6, ELSET=REGION1\n1, 1, 2, 3, 4, 5, 6\n"));
    }

    /// oracle: ADR-0058's cell order (tets, hexes, wedges): ids run over it, and one region's cells of every
    /// kind share its `ELSET`, one card per kind.
    #[test]
    fn mixed_cells_share_the_region_elset() {
        let inp = write_model(&cells_mesh(1, 2, 1, &["a", "b", "a", "a"]), &model_ab()).unwrap();
        assert!(inp.contains(
            "*ELEMENT, TYPE=C3D4, ELSET=REGION1\n1, 1, 2, 3, 4\n\
             *ELEMENT, TYPE=C3D8, ELSET=REGION1\n3, 1, 2, 3, 4, 5, 6, 7, 8\n\
             *ELEMENT, TYPE=C3D6, ELSET=REGION1\n4, 1, 2, 3, 4, 5, 6\n"
        ));
        assert!(inp.contains("*ELEMENT, TYPE=C3D8, ELSET=REGION2\n2, 1, 2, 3, 4, 5, 6, 7, 8\n"));
        assert_eq!(inp.matches("*SOLID SECTION, ELSET=REGION1").count(), 1);
    }

    fn model_ab() -> Model {
        let mut m = model();
        let a = m.materials["a"];
        m.materials.insert("b".to_string(), a);
        m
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

    /// One Tet4 whose four faces carry tags f1..f4, each triangle's corners in a scrambled order.
    fn tagged_tet4() -> VolumeMesh {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        mesh.nodes.truncate(4);
        // Corners 0-based a, b, c, d = 0, 1, 2, 3.
        mesh.boundary.insert("f1".into(), vec![[2, 0, 1]]);
        mesh.boundary.insert("f2".into(), vec![[3, 1, 0]]);
        mesh.boundary.insert("f3".into(), vec![[1, 2, 3]]);
        mesh.boundary.insert("f4".into(), vec![[0, 3, 2]]);
        mesh
    }

    fn film(tag: &str) -> Convection {
        Convection {
            face: tag.to_string(),
            h: HeatTransferCoeff::new(5.0),
            ambient: Temperature::new(300.0),
        }
    }

    #[test]
    fn film_face_numbers() {
        // Oracle: probe of the pinned `ccx` 2.23, 2026-10-12 (the manual was not read). One tet, three nodes
        // fixed at 400 K, `*FILM` to 300 K on face n: the free node cools exactly when it lies on face n. All
        // 16 node/face runs gave F1 = nodes 1-2-3, F2 = 1-4-2, F3 = 2-4-3, F4 = 3-4-1 (same on a C3D10).
        let conv: Vec<Convection> = ["f1", "f2", "f3", "f4"].map(film).to_vec();
        let step = write_step(&tagged_tet4(), &Step::Thermal { convection: &conv }).unwrap();
        assert_eq!(
            step,
            "*STEP\n*HEAT TRANSFER, STEADY STATE, SOLVER=SPOOLES\n*FILM\n1, F1, 3e2, 5e0\n1, F2, 3e2, 5e0\n\
             1, F3, 3e2, 5e0\n1, F4, 3e2, 5e0\n*NODE PRINT, NSET=NALL\nNT\n*END STEP\n"
        );
        // A tag the mesh does not have is named.
        let e = write_step(
            &tagged_tet4(),
            &Step::Thermal {
                convection: &[film("nope")],
            },
        )
        .unwrap_err();
        assert!(e.to_string().contains("nope"), "{e}");
    }

    /// oracle: spec ADR-0058 ("`*FILM` on quad faces refused until AX"): a quad-only tag and a mixed tag
    /// both give the typed refusal naming AX.
    #[test]
    fn film_on_quad_faces_is_refused() {
        let mut mesh = tagged_tet4();
        mesh.boundary_quads.insert("q".into(), vec![[0, 1, 2, 3]]);
        mesh.boundary_quads.insert("f1".into(), vec![[0, 1, 2, 3]]);
        for tag in ["q", "f1"] {
            let e = write_step(
                &mesh,
                &Step::Thermal {
                    convection: &[film(tag)],
                },
            )
            .unwrap_err();
            assert!(matches!(e, Error::Model { .. }), "{e:?}");
            let m = e.to_string();
            assert!(m.contains("AX") && m.contains(tag), "{m}");
            assert!(!m.contains("not a boundary tag"), "{m}");
        }
    }

    #[test]
    fn static_step_block() {
        // Oracle: probe of the pinned `ccx` 2.23, 2026-10-12 (the manual was not read). One tet with these
        // cards (`*STATIC`, `*DLOAD` as `elset, GRAV, magnitude, nx, ny, nz`, `*TEMPERATURE` as `node, value`,
        // `*NODE PRINT`) ran clean and gave u_z = -6.25e-7 m for 2.5 N/m^3 along -z, and 2.5e-4 m for node 4
        // at +100 K.
        let mut mesh = tagged_tet4();
        mesh.boundary.clear();
        let t = [300.0, 300.0, 300.0, 400.0].map(Temperature::new);
        let g = [0.0, 0.0, -2.5].map(BodyForce::new);
        let step = write_step(
            &mesh,
            &Step::Static {
                body_force: g,
                temperature: &t,
            },
        )
        .unwrap();
        assert_eq!(
            step,
            "*STEP\n*STATIC, SOLVER=SPOOLES\n*DLOAD\nREGION1, GRAV, 2.5e0, 0e0, 0e0, -1e0\n*TEMPERATURE\n\
             1, 3e2\n2, 3e2\n3, 3e2\n4, 4e2\n*NODE PRINT, NSET=NALL\nU\n*END STEP\n"
        );
        // No body force: no *DLOAD. A temperature list of the wrong length is an error.
        let none = write_step(
            &mesh,
            &Step::Static {
                body_force: [0.0; 3].map(BodyForce::new),
                temperature: &t,
            },
        )
        .unwrap();
        assert!(!none.contains("*DLOAD"));
        let e = write_step(
            &mesh,
            &Step::Static {
                body_force: g,
                temperature: &t[..3],
            },
        )
        .unwrap_err();
        assert!(matches!(e, Error::Model { .. }), "{e}");
    }
}
