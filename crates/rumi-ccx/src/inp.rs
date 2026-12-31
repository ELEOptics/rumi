//! Writes the model blocks of CalculiX's `job.inp` that both analyses share (`agent_docs/oracles/calculix.md`,
//! Constraints): nodes, elements, one element set and solid section per region, materials, the initial
//! temperature, the `NALL` set, and the fixed temperatures and displacement constraints rumi applied, then
//! the `*EQUATION` rows, the `*SURFACE` pairs and `*TIE, ADJUST=NO` of the ties (plan #3227, ADR-0079), and
//! the `*SURFACE` and `*PRE-TENSION SECTION` of the pretension sections (plan #3304).
//! SI units: coordinates in m (rumi's mm / 1000), ids from 1. Cards and node order are the CalculiX 2.23
//! manual's: a `C3D10` lists its four corners, then the mid-edge nodes of edges 1-2, 2-3, 3-1, 1-4, 2-4, 3-4,
//! which is the order of `VolumeMesh::tet_mids` (VTK_QUADRATIC_TETRA, ADR-0024). Hexes and wedges are `C3D8`
//! and `C3D6` in their VTK order unchanged (probes, `calculix.md`), numbered after the tets (ADR-0058).
//! Pyramids come last and are `C3D8` with the apex listed four times (ADR-0106).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use rumi_core::tolerance::PRETENSION_TILT;
use rumi_core::{
    BodyForce, Conductivity, Density, Force, Length, Ratio, SpecificHeat, Temperature, Time,
};
use rumi_mesh::VolumeMesh;
use rumi_structural::{Axis, ElasticMaterial, Expansion, GeneralMaterial, MaterialFrame};
use rumi_thermal::{ConductivityTensor, Convection};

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
    /// General elastic material by region name (ADR-0065): `*ELASTIC, TYPE=ORTHO` (`TYPE=ANISO` when the
    /// stiffness is not orthotropic in its frame), `*EXPANSION, TYPE=ORTHO` and `*ORIENTATION`. A region
    /// is in `materials` or here, not both.
    pub general: BTreeMap<String, GeneralMaterial>,
    /// Conductivity tensor by region name (ADR-0065): `*CONDUCTIVITY, TYPE=ORTHO` and `*ORIENTATION`. A
    /// region is in `k` or here, not both.
    pub tensors: BTreeMap<String, ConductivityTensor>,
    /// Density by region name (`*DENSITY`), for a frequency step (roadmap row `modal`, ADR-0066). Empty, every
    /// region's `*DENSITY` is 1, as a static deck's body force needs (`agent_docs/oracles/calculix.md`,
    /// Constraints); given, every region needs one.
    pub density: BTreeMap<String, Density>,
    /// Specific heat by region name (`*SPECIFIC HEAT`, after `*DENSITY`), for a transient step (spec E5-06).
    /// Empty, no card is written; given, every region needs one.
    pub specific_heat: BTreeMap<String, SpecificHeat>,
    /// Constraint rows written as `*EQUATION` after everything else (plan #3227, ADR-0079): structural dofs
    /// 1-3, or temperature dof 11 when the model has no elastic material. A row with `b` != 0, or a gap that
    /// [`Model::gaps`] does not declare, is `Error::Model` (not implemented).
    pub equations: Vec<rumi_fem::Constraint>,
    /// Ties written as two element-face `*SURFACE`s and `*TIE, ADJUST=NO` after the equations (plan #3227):
    /// the slave surface first, so CalculiX keeps the slave nodes where rumi has them (#3056). A tag that
    /// is not a boundary tag, has quad faces (row AX) or has a face of no tet is `Error::Model`.
    pub ties: Vec<rumi_fem::Tie>,
    /// How many gaps the rows name (`Constraint::gap`'s index), plan #3304 (ADR-0079). Each is a reference
    /// node placed after the mesh's nodes (gap `k` is rumi node id `mesh.nodes.len() + k`) in its own node
    /// set `NGAP`, not `NALL`; its dof 1 is the row's `g` term. A row naming a gap beyond this count is
    /// `Error::Model` (not implemented), as before gaps existed. A static model only: the gap is a displacement.
    pub gaps: usize,
    /// Pretension sections written last, each as a `*SURFACE` and `*PRE-TENSION SECTION` (plan #3304).
    /// Section `k`'s reference node follows the gaps' in `NGAP` (rumi node id `mesh.nodes.len() + gaps + k`);
    /// its dof 1 is the section's opening. A static model only, on a hex's faces only.
    pub sections: Vec<PretensionSection>,
}

/// A cut through a bolt that CalculiX pretensions itself: `*PRE-TENSION SECTION` on an undivided mesh (no
/// duplicated nodes), for [`Model::sections`]. The force is the step's ([`Step::StaticGapped`]), positive for
/// tension.
#[derive(Debug, Clone, PartialEq)]
pub struct PretensionSection {
    /// The cut's element faces `(cell, face)`, all of the cut (its outline is on the mesh's outside) and all on one side of it: `cell` in ADR-0058's
    /// cell order, a hex (`C3D8`; the card is about 20 times off on tets, ADR-0079), and `face` CalculiX's number 1-6
    /// (2 is the top, z-max, of a hex in VTK order).
    pub faces: Vec<(usize, usize)>,
    /// The section's normal, pointing out of the cells of `faces` and within
    /// [`rumi_core::tolerance::PRETENSION_TILT`] of each face's own (the cross product of its diagonals), so the cut is
    /// flat; its length does not matter.
    pub normal: [Ratio; 3],
}

fn bad(detail: String) -> Error {
    Error::Model { detail }
}

fn finite(x: f64, what: &str) -> Result<f64, Error> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(bad(format!("{what} is not finite")))
    }
}

/// The widest data field ccx 2.23 reads: a longer one fails the card (`*ERROR reading *NODE`), found by
/// bisecting a gmsh bar deck against the binary (CR #547).
const FIELD_WIDTH: usize = 20;

/// A float as the `.inp` carries it: shortest exact `e` form, or when that is wider than ccx's
/// [`FIELD_WIDTH`] the most significant digits that fit (at least 13, round-off for the oracle).
fn num(x: f64) -> String {
    num_within(x, FIELD_WIDTH)
}

/// `x` in the shortest exact `e` form, or when that is wider than `width` the most significant digits that fit.
fn num_within(x: f64, width: usize) -> String {
    let s = format!("{x:e}");
    if s.len() <= width {
        return s;
    }
    (0..17)
        .rev()
        .map(|p| format!("{x:.p$e}"))
        .find(|s| s.len() <= width)
        .expect("a one-digit mantissa and exponent fit")
}

/// The widest field of a data line holding eight values: the manual (2.23, section 7, input deck format)
/// caps a line at 132 columns, and eight fields of 15 with seven commas are 127.
const FIELD_WIDTH_OF_EIGHT: usize = 15;

/// [`num`] for a line of eight values: the shortest exact `e` form, or when that is wider than
/// [`FIELD_WIDTH_OF_EIGHT`] the most significant digits that fit (at least 9: `-1.23456789e-10`, far
/// below the `.dat` print resolution the cross-check reads).
fn num8(x: f64) -> String {
    num_within(x, FIELD_WIDTH_OF_EIGHT)
}

/// The Voigt index of the tensor index pair `(i, j)`, 1-based as the manual writes `D1123`: rumi's order
/// is xx, yy, zz, xy, yz, zx.
fn voigt(i: usize, j: usize) -> usize {
    match (i.min(j), i.max(j)) {
        (1, 1) => 0,
        (2, 2) => 1,
        (3, 3) => 2,
        (1, 2) => 3,
        (2, 3) => 4,
        (1, 3) => 5,
        _ => unreachable!("tensor indices are 1, 2, 3"),
    }
}

/// `D1111, D1122, D2222, D1133, D2233, D3333, D1212, D1313`, then `D2323`: the manual's `TYPE=ORTHO`
/// pair of lines (2.23, `*ELASTIC`).
const ORTHO: [[usize; 4]; 9] = [
    [1, 1, 1, 1],
    [1, 1, 2, 2],
    [2, 2, 2, 2],
    [1, 1, 3, 3],
    [2, 2, 3, 3],
    [3, 3, 3, 3],
    [1, 2, 1, 2],
    [1, 3, 1, 3],
    [2, 3, 2, 3],
];

/// The manual's `TYPE=ANISO` set of three lines (2.23, `*ELASTIC`): eight, eight and five constants.
const ANISO: [[usize; 4]; 21] = [
    [1, 1, 1, 1],
    [1, 1, 2, 2],
    [2, 2, 2, 2],
    [1, 1, 3, 3],
    [2, 2, 3, 3],
    [3, 3, 3, 3],
    [1, 1, 1, 2],
    [2, 2, 1, 2],
    [3, 3, 1, 2],
    [1, 2, 1, 2],
    [1, 1, 1, 3],
    [2, 2, 1, 3],
    [3, 3, 1, 3],
    [1, 2, 1, 3],
    [1, 3, 1, 3],
    [1, 1, 2, 3],
    [2, 2, 2, 3],
    [3, 3, 2, 3],
    [1, 2, 2, 3],
    [1, 3, 2, 3],
    [2, 3, 2, 3],
];

/// The `*ELASTIC` and `*EXPANSION` cards of a general material, in its material frame (the section's
/// `*ORIENTATION` carries the frame).
///
/// The constants, derived from the manual's definition (2.23, `*ELASTIC`, equation 892), not from
/// memory: `S_IJ = D_IJKL E_KL` summed over all nine `K, L`. With `D_IJKL = D_IJLK` and the engineering
/// shear `γ_KL = E_KL + E_LK`, that is `S_IJ = Σ_K D_IJKK E_KK + Σ_{K<L} D_IJKL γ_KL`, so rumi's
/// stiffness `C` (`σ = C ε`, engineering shear, order xx, yy, zz, xy, yz, zx) is
/// `C[voigt(I, J)][voigt(K, L)] = D_IJKL` with no factor of two anywhere. In particular
/// `D1212 = C[3][3] = G₁₂`, `D2323 = C[4][4] = G₂₃`, `D1313 = C[5][5] = G₃₁`, as the manual's isotropic
/// case says (`D1212 = D1313 = D2323 = µ`). `TYPE=ORTHO` lists nine of them and takes the other twelve
/// as zero, so it is written only when they are exactly zero; otherwise all 21 go out as `TYPE=ANISO`.
/// `tests/anisotropic.rs` checks the order, the shear convention and the frame on one element by hand.
///
/// `*EXPANSION` holds total coefficients about `ZERO` (the manual's equation 894:
/// `ε = α(T)(T − T_ref) − α(T₀)(T₀ − T_ref)`), so a constant coefficient with `ZERO` and the initial
/// temperature both at `t_ref` is rumi's `α (T − t_ref)`. A table of instantaneous coefficients
/// (ADR-0065) is not that: its strain, the area under the table, is not a total coefficient linear
/// between the same points, so it is refused, as is an expansion with shear terms in its frame (the
/// manual does not say whether `TYPE=ANISO`'s `α12` is the tensor or the engineering shear term).
fn general_cards(
    out: &mut String,
    name: &str,
    m: &GeneralMaterial,
    t_ref: Temperature,
) -> Result<(), Error> {
    m.check()
        .map_err(|e| bad(format!("general material of region {name}: {e}")))?;
    // The symmetric part, as the solver uses it.
    let c = |[i, j, k, l]: [usize; 4]| {
        let (a, b) = (voigt(i, j), voigt(k, l));
        0.5 * (m.stiffness[a][b].value() + m.stiffness[b][a].value())
    };
    let orthotropic = ANISO
        .iter()
        .filter(|d| !ORTHO.contains(d))
        .all(|&d| c(d) == 0.0);
    let (kind, constants): (&str, &[[usize; 4]]) = if orthotropic {
        ("ORTHO", &ORTHO)
    } else {
        ("ANISO", &ANISO)
    };
    writeln!(out, "*ELASTIC, TYPE={kind}").unwrap();
    let lines: Vec<String> = constants
        .chunks(8)
        .map(|line| {
            line.iter()
                .map(|&d| num8(c(d)))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect();
    // A line that is not the last of its set ends in a comma, as the manual's example does.
    writeln!(out, "{}", lines.join(",\n")).unwrap();
    let a = match &m.expansion {
        Expansion::Constant(a) => a,
        Expansion::Curve(_) => {
            return Err(bad(format!(
                "region {name} has an expansion table: CalculiX's *EXPANSION holds total coefficients, \
                 not the instantaneous ones of the table, so it is not written"
            )));
        }
    };
    for (i, j) in [(0, 1), (1, 2), (0, 2)] {
        if a[i][j].value() != 0.0 || a[j][i].value() != 0.0 {
            return Err(bad(format!(
                "region {name} has an expansion with shear terms in its material frame: turn the frame \
                 to the expansion's principal axes"
            )));
        }
    }
    writeln!(
        out,
        "*EXPANSION, TYPE=ORTHO, ZERO={}\n{}, {}, {}",
        num(t_ref.value()),
        num(a[0][0].value()),
        num(a[1][1].value()),
        num(a[2][2].value())
    )
    .unwrap();
    Ok(())
}

/// The `*CONDUCTIVITY, TYPE=ORTHO` card of a conductivity tensor, in its material frame: `κ11, κ22, κ33`
/// (manual 2.23, `*CONDUCTIVITY`). A tensor with off-diagonal terms in its frame is refused: give it in
/// its principal axes.
fn tensor_cards(out: &mut String, name: &str, t: &ConductivityTensor) -> Result<(), Error> {
    t.check()
        .map_err(|e| bad(format!("conductivity tensor of region {name}: {e}")))?;
    for (i, j) in [(0, 1), (1, 2), (0, 2)] {
        if t.k[i][j].value() != 0.0 || t.k[j][i].value() != 0.0 {
            return Err(bad(format!(
                "region {name} has a conductivity tensor with off-diagonal terms in its material frame: \
                 turn the frame to the tensor's principal axes"
            )));
        }
    }
    writeln!(
        out,
        "*CONDUCTIVITY, TYPE=ORTHO\n{}, {}, {}",
        num(t.k[0][0].value()),
        num(t.k[1][1].value()),
        num(t.k[2][2].value())
    )
    .unwrap();
    Ok(())
}

/// The frame of a region's section: its general material's and its conductivity tensor's, which must be
/// one frame (a section has one `*ORIENTATION`), or `None` when it is the part's frame or the region has
/// neither.
fn section_frame(
    name: &str,
    general: Option<&GeneralMaterial>,
    tensor: Option<&ConductivityTensor>,
) -> Result<Option<MaterialFrame>, Error> {
    let frame = match (general.map(|g| g.frame), tensor.map(|t| t.frame)) {
        (Some(a), Some(b)) if a != b => {
            return Err(bad(format!(
                "region {name} has a general material and a conductivity tensor in different frames: a \
                 section has one orientation"
            )));
        }
        (Some(a), _) | (None, Some(a)) => a,
        (None, None) => return Ok(None),
    };
    Ok((frame != MaterialFrame::PART).then_some(frame))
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
/// neither an elastic material nor a conductivity, or a non-finite value is `Error::Model`. So is a
/// region with both an isotropic and a general material (or conductivity and tensor), a general material
/// or tensor that fails its `check`, one the deck cannot hold (an expansion table, an expansion or a
/// conductivity with off-diagonal terms in its frame), and a region whose general material and
/// conductivity tensor are in different frames. Also `Error::Model`: an equation row with `b` != 0 or a
/// gap `model.gaps` does not declare (not implemented), a tie tag with quad faces (refused until row AX), a tie tag that is
/// not a boundary tag, and a tie face that belongs to no tet. And a pretension section with no face, a face
/// that is not a hex's (a tet's, a wedge's or a pyramid's, ADR-0079) or is listed twice, a normal that does not point out
/// of the faces' cells or is tilted from a face's own by more than `PRETENSION_TILT`, or an outline that stops
/// inside the mesh, so a face of the cut is missing (CalculiX would take any of them silently and answer wrong),
/// or in a model with no elastic material.
pub fn write_model(mesh: &VolumeMesh, model: &Model) -> Result<String, Error> {
    let n = mesh.nodes.len();
    let tet10 = !mesh.tet_mids.is_empty();
    if tet10 && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(bad("tet_mids is not parallel to tets".into()));
    }
    let (nt, nh) = (mesh.tets.len(), mesh.hexes.len());
    let first_pyramid = nt + nh + mesh.wedges.len();
    if mesh.regions.len() != mesh.cell_count() {
        return Err(bad(
            "regions is not parallel to the cells (tets, hexes, wedges, pyramids)".into(),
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
    let references = model.gaps + model.sections.len();
    if references > 0 {
        // Reference nodes sit at the origin: no element holds them, only the rows, the sections and the load do.
        out.push_str("*NODE, NSET=NGAP\n");
        for k in 0..references {
            writeln!(out, "{}, 0e0, 0e0, 0e0", n + k + 1).unwrap();
        }
    }

    // Regions in name order, each with its cells in ADR-0058's cell order: tets, hexes, wedges, then pyramids.
    let mut regions: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (c, r) in mesh.regions.iter().enumerate() {
        regions.entry(r.as_str()).or_default().push(c);
    }
    let tet_kind = if tet10 { "C3D10" } else { "C3D4" };
    for (i, (name, cells)) in regions.iter().enumerate() {
        writeln!(out, "** region {}", name.escape_debug()).unwrap();
        // One card per kind present, all under the region's ELSET. VTK_HEXAHEDRON and VTK_WEDGE order are
        // the manual's `C3D8` and `C3D6` order (probes of the pinned ccx, calculix.md, Element cards). A pyramid
        // is a `C3D8` with its top four nodes in one place (ADR-0106).
        for (kind, lo, hi) in [
            (tet_kind, 0, nt),
            ("C3D8", nt, nt + nh),
            ("C3D6", nt + nh, first_pyramid),
            ("C3D8", first_pyramid, usize::MAX),
        ] {
            let mut first = true;
            for &c in cells.iter().filter(|&&c| c >= lo && c < hi) {
                let mut ids = if c >= first_pyramid {
                    let [a, b, d, e, apex] = mesh.pyramids[c - first_pyramid];
                    vec![a, b, d, e, apex, apex, apex, apex]
                } else if c >= nt + nh {
                    mesh.wedges[c - nt - nh].to_vec()
                } else if c >= nt {
                    mesh.hexes[c - nt].to_vec()
                } else {
                    mesh.tets[c].to_vec()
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
        let (general, tensor) = (model.general.get(*name), model.tensors.get(*name));
        if m.is_none() && k.is_none() && general.is_none() && tensor.is_none() {
            return Err(bad(format!(
                "region {name} has neither an elastic material nor a conductivity"
            )));
        }
        if m.is_some() && general.is_some() {
            return Err(bad(format!(
                "region {name} has both an elastic material and a general material"
            )));
        }
        if k.is_some() && tensor.is_some() {
            return Err(bad(format!(
                "region {name} has both a conductivity and a conductivity tensor"
            )));
        }
        // `*ORIENTATION` (manual 2.23): a rectangular system is given by a point `a` on the local X' axis
        // and a point `b` in the X'-Y' plane, right-handed. The frame's x and y axes are such points.
        let frame = section_frame(name, general, tensor)?;
        if let Some(frame) = frame {
            let [a, b] = [frame.x, frame.y].map(|axis| axis.map(|c| num(c.value())).join(", "));
            writeln!(out, "*ORIENTATION, NAME=OR{}\n{a}, {b}", i + 1).unwrap();
        }
        writeln!(out, "*MATERIAL, NAME=MAT{}", i + 1).unwrap();
        if let Some(general) = general {
            general_cards(&mut out, name, general, model.t_ref)?;
        }
        if let Some(tensor) = tensor {
            tensor_cards(&mut out, name, tensor)?;
        }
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
        // The body force is written as the vector rho * g, so the density is 1 (calculix.md, Constraints);
        // a frequency step's mass needs the real one.
        if model.density.is_empty() {
            out.push_str("*DENSITY\n1.\n");
        } else {
            let rho = model
                .density
                .get(*name)
                .ok_or_else(|| bad(format!("region {name} has no density")))?;
            let rho = finite(rho.value(), &format!("density of region {name}"))?;
            if rho <= 0.0 {
                return Err(bad(format!(
                    "the density of region {name} is {rho}, not positive"
                )));
            }
            writeln!(out, "*DENSITY\n{}", num(rho)).unwrap();
        }
        if !model.specific_heat.is_empty() {
            let cp = model
                .specific_heat
                .get(*name)
                .ok_or_else(|| bad(format!("region {name} has no specific heat")))?;
            let cp = finite(cp.value(), &format!("specific heat of region {name}"))?;
            if cp <= 0.0 {
                return Err(bad(format!(
                    "the specific heat of region {name} is {cp}, not positive"
                )));
            }
            writeln!(out, "*SPECIFIC HEAT\n{}", num(cp)).unwrap();
        }
        write!(
            out,
            "*SOLID SECTION, ELSET=REGION{0}, MATERIAL=MAT{0}",
            i + 1
        )
        .unwrap();
        if frame.is_some() {
            write!(out, ", ORIENTATION=OR{}", i + 1).unwrap();
        }
        out.push('\n');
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

    // Constraint rows: `slave - Σ c_i master_i = 0`, four `node, dof, coefficient` triples to a line.
    if !model.equations.is_empty() {
        let thermal = model.materials.is_empty() && model.general.is_empty();
        out.push_str("*EQUATION\n");
        for (r, row) in model.equations.iter().enumerate() {
            if row.b != 0.0 {
                return Err(bad(format!(
                    "equation row {r} has a constant: not implemented"
                )));
            }
            let gap = match row.gap {
                None => None,
                Some((k, _)) if thermal || k >= model.gaps => {
                    return Err(bad(format!(
                        "equation row {r} names gap {k}, which the model does not declare in a static deck \
                         (gaps: {}): not implemented",
                        model.gaps
                    )));
                }
                // A zero coefficient writes no term (and ccx never sees a zero-coefficient dof).
                Some((k, c_g)) => (c_g != 0.0).then_some((k, c_g)),
            };
            let limit = if thermal { 1 } else { 3 };
            if row.slave.1 >= limit || row.terms.iter().any(|&((_, comp), _)| comp >= limit) {
                return Err(bad(format!(
                    "equation row {r} has a component outside 0..{limit}"
                )));
            }
            let mut terms = vec![(row.slave, 1.0)];
            terms.extend(row.terms.iter().map(|&(d, c)| (d, -c)));
            for &((node, _), _) in &terms {
                check(node, "equation")?;
            }
            // The gap is a node after the mesh's, so it is added after `check`: its dof 1, coefficient `-c_g`.
            terms.extend(gap.map(|(k, c_g)| ((n + k, 0), -c_g)));
            writeln!(out, "{}", terms.len()).unwrap();
            for line in terms.chunks(4) {
                let mut cells = Vec::with_capacity(line.len());
                for &((node, comp), c) in line {
                    let c = finite(c, &format!("coefficient of equation row {r}"))?;
                    let d = if thermal { 11 } else { comp + 1 };
                    cells.push(format!("{}, {d}, {}", node + 1, num(c)));
                }
                writeln!(out, "{}", cells.join(", ")).unwrap();
            }
        }
    }
    write_ties(&mut out, mesh, &model.ties)?;
    write_sections(&mut out, mesh, model)?;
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
    /// `*HEAT TRANSFER, DIRECT` for `total` in fixed increments of `dt`, the films as `Thermal` writes them,
    /// printing `NT` at every increment (spec E5-06, The CalculiX deck).
    Transient {
        /// Convection by boundary tag.
        convection: &'a [Convection],
        /// The fixed increment.
        dt: Time,
        /// The step's length.
        total: Time,
    },
    /// `*STATIC` with the body force and the nodal temperatures, printing `U`.
    Static {
        /// Body force `[x, y, z]`, N/m^3.
        body_force: [BodyForce; 3],
        /// Nodal temperature by rumi node id.
        temperature: &'a [Temperature],
    },
    /// [`Step::Static`] with a load on each reference node of [`Model::gaps`], then of [`Model::sections`]:
    /// `*CLOAD` on the node's dof 1, then `*NODE PRINT, NSET=NGAP` of `U` after `NALL`'s. An empty `gap_force`
    /// is `Static`'s block. The count agreeing with the model's gaps and sections is the caller's: the step
    /// sees the mesh, not the model.
    StaticGapped {
        /// Body force `[x, y, z]`, N/m^3.
        body_force: [BodyForce; 3],
        /// Nodal temperature by rumi node id (mesh nodes only, not the gaps).
        temperature: &'a [Temperature],
        /// The load on reference node `k`, N, the gaps then the sections: the generalized force of a gap's
        /// `g` (`-F` for a tension `F`), or a section's tension (`+F`).
        gap_force: &'a [Force],
    },
    /// `*FREQUENCY, SOLVER=SPOOLES` for the lowest `modes` eigenfrequencies (roadmap row `modal`,
    /// ADR-0066), which CalculiX prints to `job.dat` as its eigenvalue table; no `*NODE PRINT`.
    Frequency {
        /// How many eigenfrequencies, at least 1.
        modes: usize,
    },
}

/// Corner indices of a tet's faces F1..F4 (F1 = 1-2-3, F2 = 1-4-2, F3 = 2-4-3, F4 = 3-4-1), the same for
/// `C3D4` and `C3D10`. Source: probes of the pinned `ccx` 2.23 (see `inp::tests::film_face_numbers`).
const TET_FACES: [[usize; 3]; 4] = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];

/// Each tet face by its sorted corners: the tet and its face number 1-4, the first tet that has it.
fn tet_faces(mesh: &VolumeMesh) -> BTreeMap<[usize; 3], (usize, usize)> {
    let mut faces = BTreeMap::new();
    for (t, tet) in mesh.tets.iter().enumerate() {
        for (f, c) in TET_FACES.iter().enumerate() {
            let mut key = c.map(|i| tet[i]);
            key.sort_unstable();
            faces.entry(key).or_insert((t, f + 1));
        }
    }
    faces
}

/// The triangles of boundary tag `tag` as `(tet, face)` pairs; quad faces (row AX) and unknown tags are refused.
fn tag_faces(
    mesh: &VolumeMesh,
    faces: &BTreeMap<[usize; 3], (usize, usize)>,
    tag: &str,
    what: &str,
) -> Result<Vec<(usize, usize)>, Error> {
    if mesh.boundary_quads.get(tag).is_some_and(|q| !q.is_empty()) {
        return Err(bad(format!(
            "{what} tag {tag} has quad faces: refused until row AX (ADR-0058)"
        )));
    }
    let tris = mesh
        .boundary
        .get(tag)
        .ok_or_else(|| bad(format!("{what} tag {tag} is not a boundary tag")))?;
    tris.iter()
        .map(|tri| {
            let mut key = *tri;
            key.sort_unstable();
            faces
                .get(&key)
                .copied()
                .ok_or_else(|| bad(format!("a face of tag {tag} belongs to no tet")))
        })
        .collect()
}

/// The `*SURFACE` pairs and `*TIE, ADJUST=NO` of each tie, slave surface first.
fn write_ties(out: &mut String, mesh: &VolumeMesh, ties: &[rumi_fem::Tie]) -> Result<(), Error> {
    if ties.is_empty() {
        return Ok(());
    }
    let faces = tet_faces(mesh);
    for (i, tie) in ties.iter().enumerate() {
        let i = i + 1;
        for (name, tag) in [
            (format!("TIES{i}"), &tie.slave),
            (format!("TIEM{i}"), &tie.master),
        ] {
            writeln!(out, "*SURFACE, NAME={name}").unwrap();
            for (t, f) in tag_faces(mesh, &faces, tag, "tie")? {
                writeln!(out, "{}, S{f}", t + 1).unwrap();
            }
        }
        writeln!(out, "*TIE, NAME=TIE{i}, ADJUST=NO\nTIES{i}, TIEM{i}").unwrap();
    }
    Ok(())
}

/// Corner indices of a hex's faces S1..S6, as the manual lists them (2.23, `*SURFACE`, 7.129: 1-2-3-4, 5-8-7-6,
/// 1-5-6-2, 2-6-7-3, 3-7-8-4, 4-8-5-1): counter-clockwise seen from inside the hex.
const HEX_FACES: [[usize; 4]; 6] = [
    [0, 1, 2, 3],
    [4, 7, 6, 5],
    [0, 4, 5, 1],
    [1, 5, 6, 2],
    [2, 6, 7, 3],
    [3, 7, 4, 0],
];

/// Corner indices of a wedge's faces, wound as [`HEX_FACES`] and [`TET_FACES`] are: counter-clockwise seen from inside.
const WEDGE_FACES: [&[usize]; 5] = [
    &[0, 1, 2],
    &[3, 5, 4],
    &[0, 3, 4, 1],
    &[1, 4, 5, 2],
    &[2, 5, 3, 0],
];

/// Corner indices of a pyramid's faces, the base then the four sides, wound as [`HEX_FACES`] are.
const PYRAMID_FACES: [&[usize]; 5] = [
    &[0, 1, 2, 3],
    &[0, 4, 1],
    &[1, 4, 2],
    &[2, 4, 3],
    &[3, 4, 0],
];

/// The edges, smaller node first, of the faces on the mesh's outside: those no other cell has the other way round.
fn outer_edges(mesh: &VolumeMesh) -> BTreeSet<[usize; 2]> {
    // A face from its least node on, so the same winding is the same key.
    let from_least = |mut face: Vec<usize>| {
        let least = (0..face.len()).min_by_key(|&i| face[i]).unwrap_or(0);
        face.rotate_left(least);
        face
    };
    let mut open: BTreeSet<Vec<usize>> = BTreeSet::new();
    let mut add = |cell: &[usize], corners: &[usize]| {
        let face: Vec<usize> = corners.iter().map(|&i| cell[i]).collect();
        let other_way = from_least(face.iter().rev().copied().collect());
        if !open.remove(&other_way) {
            open.insert(from_least(face));
        }
    };
    for tet in &mesh.tets {
        TET_FACES.iter().for_each(|f| add(tet, f));
    }
    for hex in &mesh.hexes {
        HEX_FACES.iter().for_each(|f| add(hex, f));
    }
    for wedge in &mesh.wedges {
        WEDGE_FACES.iter().for_each(|f| add(wedge, f));
    }
    for pyramid in &mesh.pyramids {
        PYRAMID_FACES.iter().for_each(|f| add(pyramid, f));
    }
    open.iter().flat_map(|face| edges(face)).collect()
}

/// The edges of a face's corner loop, smaller node first.
fn edges(face: &[usize]) -> impl Iterator<Item = [usize; 2]> + '_ {
    (0..face.len()).map(|i| {
        let (a, b) = (face[i], face[(i + 1) % face.len()]);
        [a.min(b), a.max(b)]
    })
}

/// The `*SURFACE` and `*PRE-TENSION SECTION` of each of the model's sections.
fn write_sections(out: &mut String, mesh: &VolumeMesh, model: &Model) -> Result<(), Error> {
    if !model.sections.is_empty() && model.materials.is_empty() && model.general.is_empty() {
        return Err(bad(
            "a pretension section needs a static model: its opening is a displacement".into(),
        ));
    }
    if model.sections.is_empty() {
        return Ok(());
    }
    let outside = outer_edges(mesh);
    let first = mesh.nodes.len() + model.gaps + 1;
    for (k, section) in model.sections.iter().enumerate() {
        let refused = |why: String| bad(format!("pretension section {k} {why}"));
        if section.faces.is_empty() {
            return Err(refused("has no face".into()));
        }
        let mut n = [0.0; 3];
        for (n, c) in n.iter_mut().zip(&section.normal) {
            *n = finite(c.value(), &format!("the normal of pretension section {k}"))?;
        }
        writeln!(out, "*SURFACE, NAME=PRE{}", k + 1).unwrap();
        let mut seen = BTreeSet::new();
        // How many of the section's faces use each edge.
        let mut used: BTreeMap<[usize; 2], usize> = BTreeMap::new();
        for &(cell, face) in &section.faces {
            let corners = section_face(mesh, cell, face).map_err(refused)?;
            if !seen.insert((cell, face)) {
                return Err(refused(format!("lists face {face} of cell {cell} twice")));
            }
            // A check of the caller's normal, not a mesh decision (ADR-0007): the side the cell is on comes
            // from the face's winding. ccx takes the wrong sense silently, as a compression.
            let [a, b, c, d] = corners.map(|i| {
                let p = &mesh.nodes[i];
                [p.x.value(), p.y.value(), p.z.value()]
            });
            let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
            let (p, q) = (sub(d, b), sub(c, a));
            let outward = [
                p[1] * q[2] - p[2] * q[1],
                p[2] * q[0] - p[0] * q[2],
                p[0] * q[1] - p[1] * q[0],
            ];
            let along: f64 = outward.iter().zip(&n).map(|(o, n)| o * n).sum();
            if along.is_nan() || along <= 0.0 {
                return Err(refused(format!(
                    "has a normal that does not point out of cell {cell} at its face {face}"
                )));
            }
            // By atan2 of the cross product: near a cosine of 1 an acos loses half the digits.
            let across = (0..3).map(|i| {
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                (outward[j] * n[k] - outward[k] * n[j]).powi(2)
            });
            let tilt = across.sum::<f64>().sqrt().atan2(along);
            let limit = PRETENSION_TILT.radians();
            if tilt > limit {
                return Err(refused(format!(
                    "has a normal tilted {tilt:.3e} rad from the outward normal of face {face} of cell {cell}: \
                     the limit is {limit:e} rad"
                )));
            }
            for edge in edges(&corners) {
                *used.entry(edge).or_default() += 1;
            }
            writeln!(out, "{}, S{face}", cell + 1).unwrap();
        }
        // The cut's outline is on the mesh's outside, or a face of it is missing: ccx runs that cleanly too.
        let stops = used
            .iter()
            .find(|&(edge, &n)| n == 1 && !outside.contains(edge));
        if let Some(([a, b], _)) = stops {
            return Err(refused(format!(
                "stops inside the mesh, at the edge of nodes {a} and {b}: list every face of the cut"
            )));
        }
        writeln!(
            out,
            "*PRE-TENSION SECTION, SURFACE=PRE{}, NODE={}\n{}, {}, {}",
            k + 1,
            first + k,
            num(n[0]),
            num(n[1]),
            num(n[2])
        )
        .unwrap();
    }
    Ok(())
}

/// The corners of face `face` (1-6) of cell `cell`, or why the pretension card cannot take it.
fn section_face(mesh: &VolumeMesh, cell: usize, face: usize) -> Result<[usize; 4], String> {
    let nt = mesh.tets.len();
    let other = |kind: &str| {
        Err(format!(
            "has a face of {kind} cell {cell}: *PRE-TENSION SECTION is checked on C3D8 faces only, and is \
             about 20 times off on tets (ADR-0079); use the *EQUATION rows and a gap"
        ))
    };
    if cell < nt {
        return other("tet");
    }
    if cell >= mesh.cell_count() {
        return Err(format!(
            "names cell {cell}, outside the mesh's {} cells",
            mesh.cell_count()
        ));
    }
    let Some(hex) = mesh.hexes.get(cell - nt) else {
        let wedge = cell < nt + mesh.hexes.len() + mesh.wedges.len();
        return other(if wedge { "wedge" } else { "pyramid" });
    };
    let corners = face.checked_sub(1).and_then(|f| HEX_FACES.get(f));
    corners
        .map(|c| c.map(|i| hex[i]))
        .ok_or_else(|| format!("names face {face} of cell {cell}: a C3D8 has faces 1 to 6"))
}

/// The `*FILM` block of a thermal step: one card per face of each convection tag.
fn write_films(
    out: &mut String,
    mesh: &VolumeMesh,
    convection: &[Convection],
) -> Result<(), Error> {
    out.push_str("*FILM\n");
    let faces = tet_faces(mesh);
    for c in convection {
        let tag_faces = tag_faces(mesh, &faces, &c.face, "convection")?;
        let h = finite(c.h.value(), &format!("h of tag {}", c.face))?;
        let amb = finite(c.ambient.value(), &format!("ambient of tag {}", c.face))?;
        for (t, f) in tag_faces {
            writeln!(out, "{}, F{f}, {}, {}", t + 1, num(amb), num(h)).unwrap();
        }
    }
    Ok(())
}

/// The `*STATIC` block of [`write_step`]: the body force, the nodal temperatures and the `U` print.
fn write_static(
    out: &mut String,
    mesh: &VolumeMesh,
    body_force: &[BodyForce; 3],
    temperature: &[Temperature],
    gap_load: &str,
) -> Result<(), Error> {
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
        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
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
    if !gap_load.is_empty() {
        out.push_str("*CLOAD\n");
        out.push_str(gap_load);
    }
    out.push_str("*NODE PRINT, NSET=NALL\nU\n");
    if !gap_load.is_empty() {
        out.push_str("*NODE PRINT, NSET=NGAP\nU\n");
    }
    Ok(())
}

/// The step block of `job.inp` for `mesh`: it follows [`write_model`]'s blocks. The `*BOUNDARY` blocks
/// there stay in force through the step (a model-level boundary persists), so none is repeated here.
/// A convection tag the mesh does not have, one with quad faces (row AX) or a face of no tet, a temperature list not one per node, or a
/// non-finite value is `Error::Model`. So is a `Step::Transient` unless `0 < dt <= total` holds, or when
/// `ceil(total / dt)` is over 1e7 increments (the step's `INC` is that count plus one).
pub fn write_step(mesh: &VolumeMesh, step: &Step) -> Result<String, Error> {
    let mut out = String::from("*STEP\n");
    match step {
        Step::Thermal { convection } => {
            out.push_str("*HEAT TRANSFER, STEADY STATE, SOLVER=SPOOLES\n");
            write_films(&mut out, mesh, convection)?;
            out.push_str("*NODE PRINT, NSET=NALL\nNT\n");
        }
        Step::Transient {
            convection,
            dt,
            total,
        } => {
            let (dt, total) = (
                finite(dt.value(), "dt")?,
                finite(total.value(), "total time")?,
            );
            if dt <= 0.0 || total < dt {
                return Err(bad(format!(
                    "a transient step needs 0 < dt <= total, got dt {dt} and total {total}"
                )));
            }
            // ccx caps a step at 100 increments unless INC says more; +1 covers the
            // floating-point remainder increment (spike #3054).
            // The cast saturates, so an infinite ratio is u64::MAX and is refused below.
            const MAX_STEPS: u64 = 10_000_000;
            let steps = (total / dt).ceil() as u64;
            if steps > MAX_STEPS {
                return Err(bad(format!(
                    "a transient step of {steps} increments is over the cap of {MAX_STEPS}"
                )));
            }
            let inc = steps + 1;
            out = format!("*STEP, INC={inc}\n");
            writeln!(
                out,
                "*HEAT TRANSFER, DIRECT, SOLVER=SPOOLES\n{}, {}",
                num(dt),
                num(total)
            )
            .unwrap();
            write_films(&mut out, mesh, convection)?;
            out.push_str("*NODE PRINT, NSET=NALL, FREQUENCY=1\nNT\n");
        }
        Step::Static {
            body_force,
            temperature,
        } => write_static(&mut out, mesh, body_force, temperature, "")?,
        Step::StaticGapped {
            body_force,
            temperature,
            gap_force,
        } => {
            let mut load = String::new();
            for (k, f) in gap_force.iter().enumerate() {
                let f = finite(f.value(), &format!("gap force {k}"))?;
                writeln!(load, "{}, 1, {}", mesh.nodes.len() + k + 1, num(f)).unwrap();
            }
            write_static(&mut out, mesh, body_force, temperature, &load)?
        }
        // The manual's `*FREQUENCY` (2.23): the data line's first entry is the number of eigenfrequencies
        // wanted; the frequency range's bounds are left at their defaults (all).
        Step::Frequency { modes } => {
            if *modes == 0 {
                return Err(bad("a frequency step asks for no mode".into()));
            }
            writeln!(out, "*FREQUENCY, SOLVER=SPOOLES\n{modes}").unwrap();
        }
    }
    out.push_str("*END STEP\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::units::{Cte, Point3, Stress};
    use rumi_core::{HeatTransferCoeff, SpecificHeat, Time};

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

    /// oracle: spec CalculiX 2.23 manual, `*EQUATION` (7.56): the card, then per equation a line with its
    /// term count and lines of up to four `node, dof, coefficient` triples; the equation sums to zero, so
    /// the slave is first with 1 and a master `i` follows with `-c_i`. Structural dofs are 1-3, temperature 11.
    #[test]
    fn equation_cards() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        let row = |slave, terms: &[((usize, usize), f64)]| rumi_fem::Constraint {
            slave,
            terms: terms.to_vec(),
            gap: None,
            b: 0.0,
        };
        let mut m = model();
        m.equations = vec![
            row((3, 2), &[((0, 2), 0.25), ((1, 2), 0.75)]),
            row(
                (2, 0),
                &[((0, 0), 0.5), ((1, 0), 0.5), ((0, 1), 0.5), ((1, 1), 0.5)],
            ),
        ];
        let inp = write_model(&mesh, &m).unwrap();
        assert!(
            inp.ends_with(
                "*EQUATION\n3\n4, 3, 1e0, 1, 3, -2.5e-1, 2, 3, -7.5e-1\n\
             5\n3, 1, 1e0, 1, 1, -5e-1, 2, 1, -5e-1, 1, 2, -5e-1\n2, 2, -5e-1\n"
            ),
            "{inp}"
        );
        // A thermal model (no elastic material) writes dof 11.
        let mut th = Model::default();
        th.k.insert("a".to_string(), Conductivity::new(1.0));
        th.equations = vec![row((3, 0), &[((0, 0), 1.0)])];
        let inp = write_model(&mesh, &th).unwrap();
        assert!(
            inp.ends_with("*EQUATION\n2\n4, 11, 1e0, 1, 11, -1e0\n"),
            "{inp}"
        );
        // A constant, and a gap the model does not declare, are not implemented.
        for bad_row in [
            rumi_fem::Constraint {
                b: 1.0,
                ..row((3, 2), &[])
            },
            rumi_fem::Constraint {
                gap: Some((0, 1.0)),
                ..row((3, 2), &[])
            },
        ] {
            m.equations = vec![bad_row];
            assert!(
                matches!(write_model(&mesh, &m), Err(Error::Model { detail }) if detail.contains("not implemented"))
            );
        }
    }

    /// Given a row with a constant; when the deck is written; then the refusal names the row and promises no roadmap row: AV
    /// is done and did not bring it (#3388).
    /// oracle: spec #3388, "say 'not implemented'"
    #[test]
    fn a_constant_is_refused_with_no_row_promised() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        let mut m = model();
        m.equations = vec![rumi_fem::Constraint {
            slave: (3, 2),
            terms: Vec::new(),
            gap: None,
            b: 1.0,
        }];
        let e = write_model(&mesh, &m).unwrap_err().to_string();
        assert!(e.contains("row 0") && e.contains("not implemented"), "{e}");
        assert!(!e.contains("until"), "{e}");
    }

    /// oracle: spec CalculiX 2.23 manual, `*EQUATION` (7.56), `*CLOAD` and `*NODE PRINT`. A declared gap is a
    /// node after the mesh's nodes in its own set `NGAP`, not in `NALL`; its dof 1 is the `g` term of a row
    /// (`slave - Σ c m - c_g g = 0`, so `-c_g`), written only where `c_g` is not 0 and counted in the row's
    /// term count; the step loads it with `*CLOAD` and prints `NGAP`. An undeclared gap stays refused, and a
    /// step without gap forces is the deck it was.
    #[test]
    fn declared_gap_writes_a_reference_node() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        mesh.nodes.truncate(4);
        let row = |slave, terms: &[((usize, usize), f64)], gap| rumi_fem::Constraint {
            slave,
            terms: terms.to_vec(),
            gap,
            b: 0.0,
        };
        let mut m = model();
        m.gaps = 2;
        m.equations = vec![
            row((3, 2), &[((0, 2), 1.0)], Some((0, -0.5))),
            row((3, 0), &[((0, 0), 1.0)], Some((1, 0.0))),
            row((3, 1), &[((0, 1), 1.0)], Some((1, 2.0))),
        ];
        let inp = write_model(&mesh, &m).unwrap();
        // Both gaps follow the 4 mesh nodes, in their own set.
        assert!(
            inp.contains("*NODE, NSET=NALL\n1, 0e0, 0e0, 0e0\n"),
            "{inp}"
        );
        assert!(
            inp.contains("*NODE, NSET=NGAP\n5, 0e0, 0e0, 0e0\n6, 0e0, 0e0, 0e0\n"),
            "{inp}"
        );
        // Gap 0 is node 5, gap 1 node 6; dof 1; the term is -c_g; c_g = 0 writes none.
        assert!(
            inp.ends_with(
                "*EQUATION\n3\n4, 3, 1e0, 1, 3, -1e0, 5, 1, 5e-1\n\
                 2\n4, 1, 1e0, 1, 1, -1e0\n\
                 3\n4, 2, 1e0, 1, 2, -1e0, 6, 1, -2e0\n"
            ),
            "{inp}"
        );
        // A gap row the model does not declare, and a gap in a thermal model, are refused.
        m.gaps = 1;
        let got = write_model(&mesh, &m);
        assert!(
            matches!(&got, Err(Error::Model { detail })
                if detail.contains("equation row 1") && detail.contains("not implemented")),
            "{got:?}"
        );
        let mut th = Model::default();
        th.k.insert("a".to_string(), Conductivity::new(1.0));
        th.gaps = 1;
        th.equations = vec![row((3, 0), &[((0, 0), 1.0)], Some((0, 1.0)))];
        assert!(matches!(write_model(&mesh, &th), Err(Error::Model { .. })));
        // No gap: no NGAP set.
        m.equations.clear();
        m.gaps = 0;
        assert!(!write_model(&mesh, &m).unwrap().contains("NGAP"));

        // The step loads each gap on its node's dof 1 and prints the set after NALL's.
        let t = [300.0; 4].map(Temperature::new);
        let step = |gap_force: &[Force]| {
            write_step(
                &mesh,
                &Step::StaticGapped {
                    body_force: [0.0; 3].map(BodyForce::new),
                    temperature: &t,
                    gap_force,
                },
            )
        };
        let f = [-1000.0, 0.0].map(Force::new);
        assert_eq!(
            step(&f).unwrap(),
            "*STEP\n*STATIC, SOLVER=SPOOLES\n*TEMPERATURE\n1, 3e2\n2, 3e2\n3, 3e2\n4, 3e2\n\
             *CLOAD\n5, 1, -1e3\n6, 1, 0e0\n*NODE PRINT, NSET=NALL\nU\n*NODE PRINT, NSET=NGAP\nU\n*END STEP\n"
        );
        let plain = step(&[]).unwrap();
        assert!(
            !plain.contains("CLOAD") && !plain.contains("NGAP"),
            "{plain}"
        );
        let e = step(&[Force::new(f64::NAN)]).unwrap_err();
        assert!(matches!(e, Error::Model { .. }), "{e}");
    }

    /// A component outside the model's dofs (structural 0-2, thermal 0) is refused, naming the row.
    #[test]
    fn equation_component_out_of_range_is_refused() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        let row = |slave, terms: &[((usize, usize), f64)]| rumi_fem::Constraint {
            slave,
            terms: terms.to_vec(),
            gap: None,
            b: 0.0,
        };
        let mut m = model();
        let mut th = Model::default();
        th.k.insert("a".to_string(), Conductivity::new(1.0));
        let cases = [
            (row((3, 2), &[((0, 3), 1.0)]), false),
            (row((3, 3), &[((0, 2), 1.0)]), false),
            (row((3, 0), &[((0, 1), 1.0)]), true),
        ];
        for (r, thermal) in cases {
            let model = if thermal { &mut th } else { &mut m };
            model.equations = vec![r];
            let got = write_model(&mesh, model);
            assert!(
                matches!(&got, Err(Error::Model { detail })
                    if detail.contains("equation row 0") && detail.contains("component")),
                "{got:?}"
            );
        }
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

    /// The manual's own `*ELASTIC, TYPE=ORTHO` example (2.23, section 7.47): `500000., 157200., 400000.,
    /// 157200., 157200., 300000., 126200., 126200.,` then `126200.`, as rumi's 6 × 6.
    fn manual_ortho() -> GeneralMaterial {
        let mut c = [[0.0; 6]; 6];
        (c[0][0], c[1][1], c[2][2]) = (5e5, 4e5, 3e5);
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            c[i][j] = 1.572e5;
            c[j][i] = 1.572e5;
        }
        (c[3][3], c[4][4], c[5][5]) = (1.262e5, 1.262e5, 1.262e5);
        GeneralMaterial {
            stiffness: c.map(|row| row.map(Stress::new)),
            expansion: Expansion::principal([1e-6, 2e-6, 3e-6].map(Cte::new)),
            frame: MaterialFrame::PART,
        }
    }

    fn general_model(material: GeneralMaterial) -> Model {
        Model {
            t_ref: Temperature::new(293.15),
            general: BTreeMap::from([("a".to_string(), material)]),
            ..Model::default()
        }
    }

    /// oracle: spec CalculiX 2.23 manual, `*ELASTIC` (`TYPE=ORTHO`: `D1111, D1122, D2222, D1133, D2233,
    /// D3333, D1212, D1313,` then `D2323`), `*EXPANSION` (`TYPE=ORTHO`: `α11, α22, α33`), `*ORIENTATION`
    /// (a point on the local X' axis, then a point in the X'-Y' plane) and `*SOLID SECTION`
    /// (`ORIENTATION=`). Each constant here is distinct, so the card shows which entry went where.
    #[test]
    fn general_material_cards() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        let inp = write_model(&mesh, &general_model(manual_ortho())).unwrap();
        assert!(inp.contains(
            "*MATERIAL, NAME=MAT1\n*ELASTIC, TYPE=ORTHO\n\
             5e5,1.572e5,4e5,1.572e5,1.572e5,3e5,1.262e5,1.262e5,\n1.262e5\n\
             *EXPANSION, TYPE=ORTHO, ZERO=2.9315e2\n1e-6, 2e-6, 3e-6\n*DENSITY\n1.\n\
             *SOLID SECTION, ELSET=REGION1, MATERIAL=MAT1\n"
        ));
        assert!(!inp.contains("*ORIENTATION"), "the part's frame needs none");

        // Nine distinct constants: D1212 is C[3][3], D1313 is C[5][5] (zx) and D2323 is C[4][4] (yz).
        let mut m = manual_ortho();
        let set = |m: &mut GeneralMaterial, i: usize, j: usize, v: f64| {
            m.stiffness[i][j] = Stress::new(v);
            m.stiffness[j][i] = Stress::new(v);
        };
        set(&mut m, 0, 1, 1.1e5);
        set(&mut m, 0, 2, 1.2e5);
        set(&mut m, 1, 2, 1.3e5);
        set(&mut m, 3, 3, 7e4);
        set(&mut m, 4, 4, 8e4);
        set(&mut m, 5, 5, 9e4);
        // The frame's x axis along the part's y, its y along the part's z.
        m.frame = MaterialFrame {
            x: [0.0, 1.0, 0.0].map(Ratio::new),
            y: [0.0, 0.0, 1.0].map(Ratio::new),
            z: [1.0, 0.0, 0.0].map(Ratio::new),
        };
        let inp = write_model(&mesh, &general_model(m.clone())).unwrap();
        assert!(inp.contains(
            "*ORIENTATION, NAME=OR1\n0e0, 1e0, 0e0, 0e0, 0e0, 1e0\n*MATERIAL, NAME=MAT1\n\
             *ELASTIC, TYPE=ORTHO\n5e5,1.1e5,4e5,1.2e5,1.3e5,3e5,7e4,9e4,\n8e4\n"
        ));
        assert!(
            inp.contains("*SOLID SECTION, ELSET=REGION1, MATERIAL=MAT1, ORIENTATION=OR1\n"),
            "{inp}"
        );

        // One coupling term more and all 21 go out, in the manual's `TYPE=ANISO` order: D1112 is
        // C[0][3], the seventh.
        set(&mut m, 0, 3, 1e3);
        let inp = write_model(&mesh, &general_model(m)).unwrap();
        assert!(inp.contains(
            "*ELASTIC, TYPE=ANISO\n5e5,1.1e5,4e5,1.2e5,1.3e5,3e5,1e3,0e0,\n\
             0e0,7e4,0e0,0e0,0e0,0e0,9e4,0e0,\n0e0,0e0,0e0,0e0,8e4\n"
        ));
    }

    /// oracle: spec CalculiX 2.23 manual, section 7 (input deck format): a line must not exceed 132
    /// columns. Eight constants of the widest form stay inside it, each with nine significant digits; a
    /// short one is written as its shortest form.
    #[test]
    fn eight_constants_fit_a_line() {
        let widest = num8(-5e-10 / 3.0);
        assert_eq!(widest, "-1.66666667e-10");
        assert_eq!(widest.len(), FIELD_WIDTH_OF_EIGHT);
        let line = vec![widest; 8].join(",");
        assert!(line.len() <= 132, "{} columns", line.len());
        assert_eq!(num8(0.1), "1e-1");
        assert_eq!(num8(1.572e5), "1.572e5");
        assert_eq!(num8(1.0e11 / 3.0), "3.3333333333e10");
    }

    /// oracle: spec `write_model`'s doc: what the deck cannot hold is `Error::Model` naming the region and
    /// the reason.
    #[test]
    fn what_the_deck_cannot_hold_is_a_model_error() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        let refused = |model: &Model| match write_model(&mesh, model) {
            Err(Error::Model { detail }) => detail,
            other => panic!("{other:?}"),
        };
        // A region in both maps.
        let mut both = model();
        both.general.insert("a".to_string(), manual_ortho());
        assert!(refused(&both).contains("both an elastic material and a general material"));
        let mut both = model();
        both.tensors.insert(
            "a".to_string(),
            ConductivityTensor::isotropic(Conductivity::new(1.0)),
        );
        assert!(refused(&both).contains("both a conductivity and a conductivity tensor"));
        // A material that is not one.
        let mut m = manual_ortho();
        m.stiffness[0][1] = Stress::new(1.0);
        let detail = refused(&general_model(m));
        assert!(
            detail.contains("region a") && detail.contains("not symmetric"),
            "{detail}"
        );
        // An expansion table, and an expansion with shear terms in its frame.
        let mut m = manual_ortho();
        m.expansion = Expansion::Curve(rumi_structural::ExpansionCurve::isotropic(&[
            (Temperature::new(280.0), Cte::new(1e-6)),
            (Temperature::new(320.0), Cte::new(2e-6)),
        ]));
        assert!(refused(&general_model(m)).contains("expansion table"));
        let mut m = manual_ortho();
        let mut a = [[Cte::new(0.0); 3]; 3];
        (a[0][0], a[1][1], a[2][2]) = (Cte::new(1e-6), Cte::new(1e-6), Cte::new(1e-6));
        (a[0][1], a[1][0]) = (Cte::new(1e-7), Cte::new(1e-7));
        m.expansion = Expansion::Constant(a);
        assert!(refused(&general_model(m)).contains("shear terms"));
        // A conductivity tensor with off-diagonal terms, and one in another frame than the elastic
        // material's.
        let mut t = ConductivityTensor::principal(
            [4.0, 5.0, 6.0].map(Conductivity::new),
            MaterialFrame::PART,
        );
        let mut with = general_model(manual_ortho());
        with.tensors.insert("a".to_string(), t);
        let inp = write_model(&mesh, &with).unwrap();
        assert!(
            inp.contains("*CONDUCTIVITY, TYPE=ORTHO\n4e0, 5e0, 6e0\n"),
            "{inp}"
        );
        t.frame = MaterialFrame {
            x: [0.0, 1.0, 0.0].map(Ratio::new),
            y: [0.0, 0.0, 1.0].map(Ratio::new),
            z: [1.0, 0.0, 0.0].map(Ratio::new),
        };
        with.tensors.insert("a".to_string(), t);
        assert!(refused(&with).contains("different frames"));
        t.frame = MaterialFrame::PART;
        (t.k[0][2], t.k[2][0]) = (Conductivity::new(0.5), Conductivity::new(0.5));
        with.tensors.insert("a".to_string(), t);
        assert!(refused(&with).contains("off-diagonal"));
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
    fn transient_step_writes_the_spikes_cards() {
        // Oracle: spec E5-06, The CalculiX deck (spike #3054).
        let conv = [film("f1")];
        let step = write_step(
            &tagged_tet4(),
            &Step::Transient {
                convection: &conv,
                dt: Time::new(1.0),
                total: Time::new(40.0),
            },
        )
        .unwrap();
        assert_eq!(
            step,
            "*STEP, INC=41\n*HEAT TRANSFER, DIRECT, SOLVER=SPOOLES\n1e0, 4e1\n*FILM\n1, F1, 3e2, 5e0\n\
             *NODE PRINT, NSET=NALL, FREQUENCY=1\nNT\n*END STEP\n"
        );
    }

    #[test]
    fn transient_step_caps_increments_above_the_default() {
        // Oracle: spike #3054 (ccx stops at 100 increments by default; the remainder adds one).
        let conv = [film("f1")];
        let step = write_step(
            &tagged_tet4(),
            &Step::Transient {
                convection: &conv,
                dt: Time::new(0.25),
                total: Time::new(40.0),
            },
        )
        .unwrap();
        assert!(step.starts_with("*STEP, INC=161\n"), "{step}");
    }

    #[test]
    fn transient_step_over_the_step_cap_is_refused() {
        // Oracle: TRANSIENT_CCX_TIME_REL's reason covers up to 1e7 steps.
        let conv = [film("f1")];
        let mesh = tagged_tet4();
        let run = |dt: f64, total: f64| {
            write_step(
                &mesh,
                &Step::Transient {
                    convection: &conv,
                    dt: Time::new(dt),
                    total: Time::new(total),
                },
            )
        };
        let err = run(1.0, 1e7 + 1.0).unwrap_err().to_string();
        assert!(
            err.contains("10000001") && err.contains("10000000"),
            "{err}"
        );
        let err = run(1e-300, 1e10).unwrap_err().to_string();
        assert!(err.contains("10000000"), "{err}");
        assert!(run(1.0, 1e7).is_ok());
    }

    #[test]
    fn specific_heat_is_written_per_region() {
        let mut mesh = one_tet10();
        mesh.tet_mids.clear();
        let mut m = model();
        m.density.insert("a".into(), Density::new(2330.0));
        m.specific_heat.insert("a".into(), SpecificHeat::new(700.0));
        let inp = write_model(&mesh, &m).unwrap();
        assert!(
            inp.contains("*DENSITY\n2.33e3\n*SPECIFIC HEAT\n7e2\n*SOLID SECTION"),
            "{inp}"
        );
        m.specific_heat.clear();
        assert!(!write_model(&mesh, &m).unwrap().contains("SPECIFIC"));
        // Every region needs one once any is given.
        m.specific_heat.insert("b".into(), SpecificHeat::new(700.0));
        let e = write_model(&mesh, &m).unwrap_err();
        assert!(e.to_string().contains("no specific heat"), "{e}");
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

    /// oracle: spec ADR-0058: a `*FILM` on a quad-faced tag is refused with `tag_faces`' wording (tag, "quad faces", row AX).
    #[test]
    fn film_quad_refusal_goes_through_tag_faces() {
        let mut mesh = tagged_tet4();
        mesh.boundary_quads.insert("f1".into(), vec![[0, 1, 2, 3]]);
        let e = write_step(
            &mesh,
            &Step::Thermal {
                convection: &[film("f1")],
            },
        )
        .unwrap_err();
        assert!(matches!(e, Error::Model { .. }), "{e:?}");
        let m = e.to_string();
        assert!(
            m.contains("f1") && m.contains("quad faces") && m.contains("row AX"),
            "{m}"
        );
    }

    /// oracle: CalculiX 2.23 manual, `*SURFACE` (element faces `Sn`) and `*TIE` (`ADJUST=NO`, dependent surface
    /// first); the face numbers are `film_face_numbers`'.
    #[test]
    fn tie_cards() {
        let mut mesh = tagged_tet4();
        let mut m = model();
        m.ties = vec![rumi_fem::Tie {
            slave: "f1".into(),
            master: "f2".into(),
        }];
        let inp = write_model(&mesh, &m).unwrap();
        assert!(
            inp.ends_with(
                "*SURFACE, NAME=TIES1\n1, S1\n*SURFACE, NAME=TIEM1\n1, S2\n\
                 *TIE, NAME=TIE1, ADJUST=NO\nTIES1, TIEM1\n"
            ),
            "{inp}"
        );
        // A quad face on either tag (row AX) or an unknown tag is a model error naming the tag.
        mesh.boundary_quads.insert("f2".into(), vec![[0, 1, 2, 3]]);
        let e = write_model(&mesh, &m).unwrap_err().to_string();
        assert!(e.contains("AX") && e.contains("f2"), "{e}");
        m.ties[0].master = "nope".into();
        let e = write_model(&tagged_tet4(), &m).unwrap_err().to_string();
        assert!(e.contains("nope"), "{e}");
    }

    /// One tet (cell 0), two unit hexes stacked in z (cells 1 and 2, sharing the plane z = 1) and one wedge (cell 3).
    fn stacked_hexes() -> VolumeMesh {
        let mut nodes = Vec::new();
        for z in 0..3 {
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                nodes.push(pt(x, y, f64::from(z)));
            }
        }
        VolumeMesh {
            nodes,
            tets: vec![[0, 1, 2, 4]],
            hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7], [4, 5, 6, 7, 8, 9, 10, 11]],
            wedges: vec![[0, 1, 2, 4, 5, 6]],
            regions: vec!["a".into(); 4],
            ..Default::default()
        }
    }

    fn section(faces: &[(usize, usize)], normal: [f64; 3]) -> PretensionSection {
        PretensionSection {
            faces: faces.to_vec(),
            normal: normal.map(Ratio::new),
        }
    }

    /// oracle: spec CalculiX 2.23 manual, `*PRE-TENSION SECTION` (7.107) and `*SURFACE` (7.129, the hexahedron
    /// faces), in the deck form #3106 ran exact on a `C3D8` bar: the cut's element faces, then
    /// `SURFACE=, NODE=` and the normal. The reference node is in `NGAP`, after the declared gaps.
    #[test]
    fn pretension_section_card_on_hex_faces() {
        let mesh = stacked_hexes();
        let mut m = model();
        m.gaps = 1;
        m.sections = vec![
            section(&[(1, 2)], [0.0, 0.0, 1.0]),
            section(&[(1, 6), (2, 6)], [-1.0, 0.0, 0.0]),
        ];
        let inp = write_model(&mesh, &m).unwrap();
        // 12 mesh nodes, the gap is node 13, the sections' reference nodes 14 and 15.
        assert!(
            inp.contains(
                "*NODE, NSET=NGAP\n13, 0e0, 0e0, 0e0\n14, 0e0, 0e0, 0e0\n15, 0e0, 0e0, 0e0\n"
            ),
            "{inp}"
        );
        // Element ids run over the tet first, so hex cells 1 and 2 are elements 2 and 3.
        assert!(
            inp.ends_with(
                "*SURFACE, NAME=PRE1\n2, S2\n*PRE-TENSION SECTION, SURFACE=PRE1, NODE=14\n0e0, 0e0, 1e0\n\
                 *SURFACE, NAME=PRE2\n2, S6\n3, S6\n*PRE-TENSION SECTION, SURFACE=PRE2, NODE=15\n\
                 -1e0, 0e0, 0e0\n"
            ),
            "{inp}"
        );
    }

    /// oracle: spec ADR-0079 (the card is about 20 times off on tets, exact on `C3D8`) and the manual's face
    /// numbers; for the normal's sense and a repeated face, probes of the pinned `ccx` 2.23 on a `C3D8` bar
    /// (`agent_docs/oracles/calculix.md`): both ran clean with a wrong stress. On the unit cube the outward
    /// normals of faces 1 to 6 are -z, +z, -y, +x, +y, -x.
    #[test]
    fn a_section_the_card_gets_wrong_is_refused() {
        let mesh = stacked_hexes();
        let write = |s: PretensionSection| {
            write_model(
                &mesh,
                &Model {
                    sections: vec![s],
                    ..model()
                },
            )
        };
        let outward = [
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 1.0],
            [0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
        ];
        for (f, n) in outward.into_iter().enumerate() {
            assert!(write(section(&[(1, f + 1)], n)).is_ok(), "face {}", f + 1);
            let e = write(section(&[(1, f + 1)], n.map(|c| -c))).unwrap_err();
            assert!(e.to_string().contains("out of cell 1"), "{e}");
        }
        let up = [0.0, 0.0, 1.0];
        for (faces, normal, why) in [
            (vec![(0, 1)], up, "tet"),
            (vec![(1, 2), (0, 1)], up, "tet"),
            (vec![(3, 2)], up, "wedge"),
            (vec![(4, 2)], up, "outside"),
            (vec![(1, 0)], up, "face 0"),
            (vec![(1, 7)], up, "face 7"),
            (vec![(1, 2), (1, 2)], up, "twice"),
            (vec![(1, 2), (2, 1)], up, "out of cell 2"),
            (vec![], up, "no face"),
            (vec![(1, 2)], [0.0; 3], "out of cell 1"),
            (vec![(1, 2)], [0.0, f64::NAN, 1.0], "not finite"),
        ] {
            let got = write(section(&faces, normal));
            assert!(
                matches!(&got, Err(Error::Model { detail })
                    if detail.contains("pretension section 0") && detail.contains(why)),
                "{why}: {got:?}"
            );
        }
        // The opening is a displacement: a thermal model has none.
        let mut th = Model::default();
        th.k.insert("a".to_string(), Conductivity::new(1.0));
        th.sections = vec![section(&[(1, 2)], up)];
        let e = write_model(&mesh, &th).unwrap_err();
        assert!(e.to_string().contains("static"), "{e}");
    }

    /// Given a section on a unit hex's top face, or on its bottom and side faces; when the normal is tilted from a face's
    /// outward normal by just over `PRETENSION_TILT`; then it is refused, naming the face and the angle, and just under, or
    /// any length along the face's own normal, is written.
    /// oracle: closed-form the angle of (sin t, 0, cos t) from z is t; that a tilt is wrong at all is CalculiX 2.23's own
    /// answer, 12.5 MPa for 10 at (0.6, 0, 0.8) (CR #3413)
    #[test]
    fn a_tilted_section_normal_is_refused() {
        let mesh = stacked_hexes();
        let write = |faces: &[(usize, usize)], normal: [f64; 3]| {
            let sections = vec![section(faces, normal)];
            write_model(
                &mesh,
                &Model {
                    sections,
                    ..model()
                },
            )
        };
        let limit = PRETENSION_TILT.radians();
        for length in [1.0, 1e-3, 40.0] {
            let tilted = |t: f64, axis: usize| {
                let mut n = [0.0, 0.0, length * t.cos()];
                n[axis] = length * t.sin();
                n
            };
            for (t, axis) in [(limit, 0), (-limit, 0), (limit, 1)] {
                let under = write(&[(1, 2)], tilted(0.999 * t, axis));
                assert!(under.is_ok(), "{under:?}");
                let e = write(&[(1, 2)], tilted(1.001 * t, axis))
                    .expect_err("a tilt over the limit")
                    .to_string();
                assert!(
                    e.contains("face 2 of cell 1") && e.contains("1.001e-5 rad"),
                    "{e}"
                );
            }
            assert!(write(&[(1, 2)], tilted(0.0, 0)).is_ok());
        }
        // Two faces at right angles have no common normal: along the first, it is square to the second, and between them it is
        // tilted from both (atan(0.6 / 0.8) from the first).
        let e = write(&[(2, 1), (2, 6)], [-0.6, 0.0, -0.8]).unwrap_err();
        assert!(e.to_string().contains("6.435e-1 rad"), "{e}");
    }

    /// Given the cut z = 1 of a 2 x 2 x 2 hex block of 0.1 mm edges, turned to no axis and 10 m from the origin; when the normal
    /// is the turned z, or the one its own nodes give; then the section is written, so `PRETENSION_TILT` does not refuse a
    /// normal for being computed in `f64`. When that normal is tilted by a tenth over the limit; then it is refused.
    /// oracle: closed-form a rotation takes the cut's normal z to its third column
    #[test]
    fn a_normal_computed_on_a_small_turned_cut_far_from_the_origin_is_accepted() {
        let limit = PRETENSION_TILT.radians();
        for (a, b, c) in [(0.3, 0.7, 1.1), (1.3, -0.4, 2.9), (-2.2, 1.234, 0.05)] {
            let ((sa, ca), (sb, cb), (sc, cc)) =
                (f64::sin_cos(a), f64::sin_cos(b), f64::sin_cos(c));
            // Rz(a) Ry(b) Rx(c), by rows.
            let turn = [
                [ca * cb, ca * sb * sc - sa * cc, ca * sb * cc + sa * sc],
                [sa * cb, sa * sb * sc + ca * cc, sa * sb * cc - ca * sc],
                [-sb, cb * sc, cb * cc],
            ];
            let mut mesh = hex_block(&[]);
            for p in &mut mesh.nodes {
                let q = [p.x, p.y, p.z].map(|c| 0.1 * c.value());
                let at = turn.map(|r| r[0] * q[0] + r[1] * q[1] + r[2] * q[2]);
                *p = pt(at[0] + 6000.0, at[1] - 7000.0, at[2] + 4000.0);
            }
            let write = |normal: [f64; 3]| {
                let sections = vec![section(&[(0, 2), (1, 2), (2, 2), (3, 2)], normal)];
                write_model(
                    &mesh,
                    &Model {
                        sections,
                        ..model()
                    },
                )
            };
            let z = turn.map(|r| r[2]);
            let got = write(z);
            assert!(got.is_ok(), "{got:?}");
            // Nodes 9, 10 and 12 are the cut's corner and its neighbors along x and y.
            let xyz =
                |n: usize| [mesh.nodes[n].x, mesh.nodes[n].y, mesh.nodes[n].z].map(|c| c.value());
            let (o, x, y) = (xyz(9), xyz(10), xyz(12));
            let (u, v) = (
                [0, 1, 2].map(|i| x[i] - o[i]),
                [0, 1, 2].map(|i| y[i] - o[i]),
            );
            let own = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let got = write(own);
            assert!(got.is_ok(), "{got:?}");
            let over = [0, 1, 2].map(|i| z[i] + 1.1 * limit * turn[i][0]);
            assert!(
                write(over)
                    .unwrap_err()
                    .to_string()
                    .contains("1.100e-5 rad")
            );
        }
    }

    /// A 2 x 2 x 2 block of unit hexes, cell `(k * 2 + j) * 2 + i`, its nodes `(k * 3 + j) * 3 + i`; the cells of `wedged`
    /// are each two wedges instead, after the hexes.
    fn hex_block(wedged: &[usize]) -> VolumeMesh {
        let id = |i: usize, j: usize, k: usize| (k * 3 + j) * 3 + i;
        let mut m = VolumeMesh::default();
        for n in 0..27 {
            m.nodes
                .push(pt((n % 3) as f64, (n / 3 % 3) as f64, (n / 9) as f64));
        }
        for c in 0..8 {
            let (i, j, k) = (c % 2, c / 2 % 2, c / 4);
            let base = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(x, y)| id(i + x, j + y, k));
            let [a, b, c1, d] = base;
            let [e, f, g, h] = base.map(|n| n + 9);
            if wedged.contains(&c) {
                m.wedges.extend([[a, b, c1, e, f, g], [a, c1, d, e, g, h]]);
            } else {
                m.hexes.push([a, b, c1, d, e, f, g, h]);
            }
        }
        m.regions = vec!["a".into(); m.hexes.len() + m.wedges.len()];
        m
    }

    /// Given the cut z = 1 of a 2 x 2 x 2 hex block; when all four faces are listed; then the section is written. When one
    /// or more is missing, or the cut goes on through wedges, whose faces cannot be listed; then it is refused, naming
    /// an edge the cut stops at inside the mesh. CalculiX runs a cut with a hole cleanly and answers wrong: on a bar with
    /// 3 of 4 faces listed the opening is 4.4% low and the stress runs from -23 to +24 MPa where 10 is right (#3388).
    /// oracle: closed-form the edges of the block's cells: the cut's own outline is on the block's outside, and the four
    /// edges from the cut's center node 13 are not
    #[test]
    fn a_section_that_stops_inside_the_mesh_is_refused() {
        let write = |mesh: &VolumeMesh, faces: &[(usize, usize)], normal| {
            let sections = vec![section(faces, normal)];
            write_model(
                mesh,
                &Model {
                    sections,
                    ..model()
                },
            )
        };
        let (block, up) = (hex_block(&[]), [0.0, 0.0, 1.0]);
        let tops = [(0, 2), (1, 2), (2, 2), (3, 2)];
        assert!(write(&block, &tops, up).is_ok());
        // The same cut from the other side.
        assert!(write(&block, &[(4, 1), (5, 1), (6, 1), (7, 1)], [0.0, 0.0, -1.0]).is_ok());
        for listed in [&tops[..3], &tops[..2], &tops[..1], &[tops[0], tops[3]]] {
            let got = write(&block, listed, up);
            assert!(
                matches!(&got, Err(Error::Model { detail })
                    if detail.contains("pretension section 0") && detail.contains("inside the mesh")
                        && detail.contains("13")),
                "{listed:?}: {got:?}"
            );
        }
        // Cell 3 and the one over it are wedges: the hexes' three faces stop at them. With cells 2, 3, 6 and 7 wedges the
        // hexes' two do.
        for (wedged, listed) in [(&[3, 7][..], &tops[..3]), (&[2, 3, 6, 7][..], &tops[..2])] {
            let got = write(&hex_block(wedged), listed, up);
            assert!(
                matches!(&got, Err(Error::Model { detail }) if detail.contains("inside the mesh")),
                "{wedged:?}: {got:?}"
            );
        }
    }

    /// oracle: spec ADR-0106 (a pyramid is `C3D8` with the apex listed four times) and ADR-0058's cell order
    /// (tets, hexes, wedges, pyramids): ids run over it, and a region's pyramids share its `ELSET`.
    #[test]
    fn pyramid_card_repeats_the_apex() {
        let mut mesh = cells_mesh(1, 1, 1, &["a", "b", "a", "a"]);
        mesh.pyramids = vec![[0, 1, 2, 3, 8]];
        let inp = write_model(&mesh, &model_ab()).unwrap();
        assert!(
            inp.contains(
                "*ELEMENT, TYPE=C3D6, ELSET=REGION1\n3, 1, 2, 3, 4, 5, 6\n\
                 *ELEMENT, TYPE=C3D8, ELSET=REGION1\n4, 1, 2, 3, 4, 9, 9, 9, 9\n"
            ),
            "{inp}"
        );
        mesh.pyramids[0][4] = 12;
        let e = write_model(&mesh, &model_ab()).unwrap_err().to_string();
        assert!(e.contains("element node 12"), "{e}");
    }

    /// Given two stacked hexes with a pyramid on each one's `x = 1` face and a tet between the two pyramids; when the
    /// face between the hexes is cut; then the cut stops inside the mesh at their shared `x = 1` edge. A pyramid's
    /// face is not one the card takes.
    /// oracle: closed-form the faces round the edge of nodes 5 and 6 close up, so it is not on the mesh's outside
    #[test]
    fn a_section_beside_pyramids_sees_them() {
        let mut mesh = stacked_hexes();
        mesh.nodes.extend([pt(2.0, 0.5, 0.5), pt(2.0, 0.5, 1.5)]);
        mesh.tets = vec![[5, 12, 6, 13]];
        mesh.wedges.clear();
        mesh.pyramids = vec![[1, 2, 6, 5, 12], [5, 6, 10, 9, 13]];
        mesh.regions = vec!["a".into(); 5];
        let write = |faces: &[(usize, usize)]| {
            write_model(
                &mesh,
                &Model {
                    sections: vec![section(faces, [0.0, 0.0, 1.0])],
                    ..model()
                },
            )
        };
        let e = write(&[(1, 2)]).unwrap_err().to_string();
        assert!(
            e.contains("inside the mesh, at the edge of nodes 5 and 6"),
            "{e}"
        );
        let e = write(&[(3, 1)]).unwrap_err().to_string();
        assert!(e.contains("pyramid cell 3"), "{e}");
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
