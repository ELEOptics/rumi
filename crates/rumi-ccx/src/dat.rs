//! Reads the `*NODE PRINT` blocks of CalculiX's `job.dat` (`agent_docs/oracles/calculix.md`, "job.dat
//! format"): a header line (`displacements (vx,vy,vz) for set NALL and time ...` or `temperatures ...`),
//! a blank line, then one row per node: the 1-based node id and the values. CalculiX node n is rumi node
//! n - 1; displacements are in m and are returned in mm.

use rumi_core::{Frequency, Length, Mass, Temperature, Time};

use crate::Error;

/// The per-node tables of a `job.dat`, indexed by rumi node id. A table is `None` when no block of its
/// kind is present.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tables {
    /// The `NT` block: nodal temperature.
    pub temperature: Option<Vec<Temperature>>,
    /// The `U` block: nodal displacement `[x, y, z]`, converted from m to mm.
    pub u: Option<Vec<[Length; 3]>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Temperature,
    Displacement,
}

fn bad(detail: String) -> Error {
    Error::Dat { detail }
}

/// Reads every `*NODE PRINT` block of `text`, a mesh of `node_count` nodes. A node missing from a block,
/// a node printed twice, an id outside `1..=node_count`, a malformed row or a non-finite value is
/// `Error::Dat` naming it.
pub fn read(text: &str, node_count: usize) -> Result<Tables, Error> {
    let mut out = Tables::default();
    let mut current: Option<(Kind, Vec<Option<[f64; 3]>>)> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let first = trimmed.split_whitespace().next().unwrap_or("");
        if first.parse::<u64>().is_err() {
            // A header line (or other text) ends the previous block.
            finish(&mut out, current.take())?;
            let lower = trimmed.to_ascii_lowercase();
            // The gap nodes' block is `read_gap`'s, and its ids are beyond the mesh's.
            let kind = if lower.contains(GAP_SET) {
                None
            } else if lower.starts_with("displacements") {
                Some(Kind::Displacement)
            } else if lower.starts_with("temperatures") {
                Some(Kind::Temperature)
            } else {
                None
            };
            current = kind.map(|k| (k, vec![None; node_count]));
            continue;
        }
        let Some((kind, rows)) = current.as_mut() else {
            continue;
        };
        let width = if *kind == Kind::Displacement { 3 } else { 1 };
        let mut parts = trimmed.split_whitespace();
        let id: usize = parts.next().unwrap_or("").parse().unwrap_or(0);
        if id == 0 || id > node_count {
            return Err(bad(format!(
                "node {id} is outside 1..={node_count} in row `{trimmed}`"
            )));
        }
        let mut v = [0.0; 3];
        for (i, slot) in v.iter_mut().enumerate().take(width) {
            let tok = parts
                .next()
                .ok_or_else(|| bad(format!("node {id}: row `{trimmed}` has too few values")))?;
            *slot = tok
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(|| bad(format!("node {id}: value {i} `{tok}` is not finite")))?;
        }
        if parts.next().is_some() {
            return Err(bad(format!(
                "node {id}: row `{trimmed}` has too many values"
            )));
        }
        if rows[id - 1].replace(v).is_some() {
            return Err(bad(format!("node {id} is printed twice")));
        }
    }
    finish(&mut out, current.take())?;
    Ok(out)
}

/// The set name of the gap reference nodes' print block (`inp::Model::gaps`).
const GAP_SET: &str = "for set ngap";

/// Reads the `displacements ... for set NGAP` block of a gapped static run, a mesh of `node_count` nodes
/// and `gaps` gap nodes (node `node_count + k + 1` is gap `k`, `inp::Model::gaps`): each gap's `g` is the
/// first value of its row, converted from m to mm (the row's other two values are the node's unused dofs).
/// With `gaps == 0` nothing is read and none is required. A missing block, a gap the block lacks, a gap
/// printed twice, a node that is not a gap node or a non-finite value is `Error::Dat` naming it.
pub fn read_gap(text: &str, node_count: usize, gaps: usize) -> Result<Vec<Length>, Error> {
    if gaps == 0 {
        return Ok(Vec::new());
    }
    let mut rows: Option<Vec<Option<f64>>> = None;
    let mut in_block = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let first = trimmed.split_whitespace().next().unwrap_or("");
        if first.parse::<u64>().is_err() {
            let lower = trimmed.to_ascii_lowercase();
            in_block = lower.starts_with("displacements") && lower.contains(GAP_SET);
            if in_block {
                rows.get_or_insert_with(|| vec![None; gaps]);
            }
            continue;
        }
        if !in_block {
            continue;
        }
        let rows = rows.as_mut().expect("a block opened the rows");
        let mut parts = trimmed.split_whitespace();
        let id: usize = parts.next().unwrap_or("").parse().unwrap_or(0);
        if id <= node_count || id > node_count + gaps {
            return Err(bad(format!(
                "node {id} is not a gap node ({}..={}) in row `{trimmed}`",
                node_count + 1,
                node_count + gaps
            )));
        }
        let values: Vec<&str> = parts.collect();
        if values.len() != 3 {
            return Err(bad(format!(
                "node {id}: row `{trimmed}` has {} values, not 3",
                values.len()
            )));
        }
        let g = values[0]
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| bad(format!("node {id}: value 0 `{}` is not finite", values[0])))?;
        if rows[id - node_count - 1].replace(g).is_some() {
            return Err(bad(format!("node {id} is printed twice")));
        }
    }
    let rows = rows.ok_or_else(|| bad("job.dat has no displacements block for set NGAP".into()))?;
    rows.into_iter()
        .enumerate()
        .map(|(k, g)| {
            g.map(Length::from_m)
                .ok_or_else(|| bad(format!("gap node {} is missing", node_count + k + 1)))
        })
        .collect()
}

/// Reads every `temperatures for set NALL and time <t>` table of `text`, a mesh of `node_count` nodes: the
/// text is split at each such header and each block is read by [`read`]. Returns one `(time, temperatures)`
/// entry per table, in file order (ascending). A header whose time does not parse as a finite number, or a
/// block `read` refuses, is `Error::Dat`.
pub fn read_series(text: &str, node_count: usize) -> Result<Vec<(Time, Vec<Temperature>)>, Error> {
    let is_header = |l: &str| {
        l.trim_start()
            .to_ascii_lowercase()
            .starts_with("temperatures")
    };
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if is_header(line) {
            blocks.push(Vec::new());
        }
        if let Some(b) = blocks.last_mut() {
            b.push(line);
        }
    }
    blocks
        .into_iter()
        .map(|b| {
            let header = b[0].trim();
            let tok = header
                .rsplit_once("time")
                .map(|(_, t)| t.trim())
                .unwrap_or("");
            let t = tok
                .parse::<f64>()
                .ok()
                .filter(|t| t.is_finite())
                .ok_or_else(|| {
                    bad(format!(
                        "header `{header}`: time `{tok}` is not a finite number"
                    ))
                })?;
            let table = read(&b.join("\n"), node_count)?
                .temperature
                .ok_or_else(|| bad(format!("header `{header}` has no table")))?;
            Ok((Time::new(t), table))
        })
        .collect()
}

/// The title line of the eigenvalue table a `*FREQUENCY` step prints to `job.dat` (probed with the pinned
/// `ccx` 2.23 on a column of Kuhn tets, 2026-12-07; `agent_docs/oracles/calculix.md`, "job.dat format").
const EIGENVALUE_TITLE: &str = "E I G E N V A L U E   O U T P U T";

/// Reads the eigenvalue table of a frequency step: after the title `E I G E N V A L U E   O U T P U T`
/// and its header lines, one row
/// per mode, `mode eigenvalue rad/time cycles/time imaginary`, each value `E` format with seven significant
/// digits. Returns the `cycles/time` column (Hz for the SI deck) in mode order. No table, a mode out of
/// order, a malformed row or a value that is not finite is `Error::Dat` naming it.
pub fn read_frequencies(text: &str) -> Result<Vec<Frequency>, Error> {
    let mut lines = text.lines().skip_while(|l| l.trim() != EIGENVALUE_TITLE);
    if lines.next().is_none() {
        return Err(bad("job.dat has no eigenvalue table".into()));
    }
    let mut out = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(mode) = parts.next().and_then(|t| t.parse::<usize>().ok()) else {
            // Header lines come before the rows; the first other line after them ends the table.
            if out.is_empty() {
                continue;
            }
            break;
        };
        if mode != out.len() + 1 {
            return Err(bad(format!(
                "eigenvalue row `{trimmed}`: mode {mode} where {} was expected",
                out.len() + 1
            )));
        }
        let values: Vec<f64> = parts
            .map(|t| t.parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|e| bad(format!("eigenvalue row `{trimmed}`: {e}")))?;
        let [_, _, hz, _] = values[..] else {
            return Err(bad(format!(
                "eigenvalue row `{trimmed}` has {} values, not 4",
                values.len()
            )));
        };
        if !values.iter().all(|v| v.is_finite()) {
            return Err(bad(format!("eigenvalue row `{trimmed}` is not finite")));
        }
        out.push(Frequency::new(hz));
    }
    if out.is_empty() {
        return Err(bad("job.dat's eigenvalue table has no row".into()));
    }
    Ok(out)
}

const TOTAL_MASS_TITLE: &str = "T O T A L   E F F E C T I V E   M A S S";

/// Reads the total effective mass of a frequency step: after the title
/// `T O T A L   E F F E C T I V E   M A S S` and its header, one row
/// of six values (`E` format, seven significant digits), the translations along x, y and z, then the
/// rotations. Returns the three translations, in kg for the SI deck. CalculiX sums the free components
/// only: for a translation `r` it is `r_fᵀ M_ff r_f` of its own mass (ADR-0066). No block, a row of
/// another length or a value that is not finite is `Error::Dat`.
pub fn read_total_effective_mass(text: &str) -> Result<[Mass; 3], Error> {
    let mut lines = text.lines().skip_while(|l| l.trim() != TOTAL_MASS_TITLE);
    if lines.next().is_none() {
        return Err(bad("job.dat has no total effective mass".into()));
    }
    // The header holds words; the first line that starts with a number is the row.
    let row = lines
        .map(str::trim)
        .find(|l| {
            l.split_whitespace()
                .next()
                .is_some_and(|t| t.parse::<f64>().is_ok())
        })
        .ok_or_else(|| bad("job.dat's total effective mass has no row".into()))?;
    let values: Vec<f64> = row
        .split_whitespace()
        .map(|t| t.parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|e| bad(format!("total effective mass `{row}`: {e}")))?;
    let [x, y, z, _, _, _] = values[..] else {
        return Err(bad(format!(
            "total effective mass `{row}` has {} values, not 6",
            values.len()
        )));
    };
    if !values.iter().all(|v| v.is_finite()) {
        return Err(bad(format!("total effective mass `{row}` is not finite")));
    }
    Ok([x, y, z].map(Mass::new))
}

fn finish(out: &mut Tables, block: Option<(Kind, Vec<Option<[f64; 3]>>)>) -> Result<(), Error> {
    let Some((kind, rows)) = block else {
        return Ok(());
    };
    let mut vals = Vec::with_capacity(rows.len());
    for (i, r) in rows.iter().enumerate() {
        vals.push(r.ok_or_else(|| bad(format!("node {} is missing", i + 1)))?);
    }
    match kind {
        Kind::Temperature => {
            out.temperature = Some(vals.iter().map(|v| Temperature::new(v[0])).collect())
        }
        Kind::Displacement => {
            out.u = Some(
                vals.iter()
                    .map(|v| {
                        [
                            Length::from_m(v[0]),
                            Length::from_m(v[1]),
                            Length::from_m(v[2]),
                        ]
                    })
                    .collect(),
            )
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    // oracle: spec CalculiX 2.23 manual, `*NODE PRINT` output format; the layout is the one recorded in
    // agent_docs/oracles/calculix.md (checked with the pinned ccx on a one-tet model, 2026-10-12).
    use super::*;

    const DISP: &str = "\n displacements (vx,vy,vz) for set NALL and time  0.1000000E+01\n\n \
        1  0.000000E+00  0.000000E+00  0.000000E+00\n \
        2  4.600000E-04 -1.000000E-06  2.000000E-04\n \
        3  1.000000E-03  0.000000E+00  0.000000E+00\n";

    #[test]
    fn reads_displacement_block() {
        let t = read(DISP, 3).unwrap();
        let u = t.u.unwrap();
        assert_eq!(u.len(), 3);
        // node 2 lands on index 1, metres to millimetres
        assert!((u[1][0].value() - 0.46).abs() < rumi_core::tolerance::COINCIDENT.length().value());
        assert!((u[1][1].value() + 1e-3).abs() < rumi_core::tolerance::COINCIDENT.length().value());
        assert!((u[2][0].value() - 1.0).abs() < rumi_core::tolerance::COINCIDENT.length().value());
        assert!(t.temperature.is_none());
    }

    // oracle: fixture the `job.dat` the pinned ccx 2.23 printed on 2026-12-22 for one C3D4 tet (4 mesh
    // nodes in `NALL`, one gap node 5 in `NGAP`): node 1 held, node 4's x tied to the gap by an `*EQUATION`
    // with the gap node loaded by `*CLOAD` -1000 N (the deck `inp::tests::declared_gap_writes_a_reference_node`
    // writes). Verbatim apart from the `S T E P` banner lines.
    const GAPPED: &str = concat!(
        "\n",
        " displacements (vx,vy,vz) for set NALL and time  0.1000000E+01\n",
        "\n",
        "         1  0.000000E+00  0.000000E+00  0.000000E+00\n",
        "         2  0.000000E+00  0.000000E+00  0.000000E+00\n",
        "         3  0.000000E+00  0.000000E+00  0.000000E+00\n",
        "         4 -7.800000E-05  0.000000E+00  0.000000E+00\n",
        "\n",
        " displacements (vx,vy,vz) for set NGAP and time  0.1000000E+01\n",
        "\n",
        "         5 -7.800000E-05  0.000000E+00  0.000000E+00\n",
    );

    #[test]
    fn reads_the_gap_block() {
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        // The gap is node 5, the first value of its row, metres to millimetres.
        let g = read_gap(GAPPED, 4, 1).unwrap();
        assert_eq!(g.len(), 1);
        assert!((g[0].value() + 0.078).abs() <= tol, "{g:?}");
        // `read` keeps the mesh's table and does not mistake the gap node for a mesh node.
        let u = read(GAPPED, 4).unwrap().u.unwrap();
        assert_eq!(u.len(), 4);
        assert!((u[3][0].value() + 0.078).abs() <= tol);
        // A text with no NGAP block, a gap the block lacks, a gap id outside it, a twice-printed gap and a
        // non-finite value are each `Error::Dat`.
        let e = read_gap(DISP, 3, 1).unwrap_err().to_string();
        assert!(e.contains("no displacements block for set NGAP"), "{e}");
        let e = read_gap(GAPPED, 4, 2).unwrap_err().to_string();
        assert!(e.contains("gap node 6 is missing"), "{e}");
        let e = read_gap(&GAPPED.replace("         5 ", "         7 "), 4, 1)
            .unwrap_err()
            .to_string();
        assert!(e.contains("node 7 is not a gap node"), "{e}");
        let e = read_gap(
            &format!("{GAPPED}         5 1.0E+00 0.0E+00 0.0E+00\n"),
            4,
            1,
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("node 5 is printed twice"), "{e}");
        let nan = GAPPED.replace("5 -7.800000E-05", "5 NaN");
        let e = read_gap(&nan, 4, 1).unwrap_err().to_string();
        assert!(e.contains("node 5") && e.contains("not finite"), "{e}");
        // No gap asked: nothing to read, even with no block.
        assert!(read_gap(DISP, 3, 0).unwrap().is_empty());
    }

    #[test]
    fn reads_temperature_block() {
        let s =
            " temperatures for set NALL and time  0.1E+01\n\n 1 3.000000E+02\n 2 3.100000E+02\n";
        let t = read(s, 2).unwrap().temperature.unwrap();
        assert_eq!(t[0].value(), 300.0);
        assert_eq!(t[1].value(), 310.0);
    }

    // oracle: spec E5-06, "Protocol changes": one `temperatures for set NALL and time <t>` table per kept
    // increment, the time in the header, blocks ascending in one file.
    #[test]
    fn read_series_returns_each_table_with_its_time() {
        let s = concat!(
            "\n temperatures for set NALL and time  0.1000000E+01\n\n 1 3.000000E+02\n 2 3.100000E+02\n",
            "\n temperatures for set NALL and time  0.2500000E+01\n\n 1 3.200000E+02\n 2 3.300000E+02\n",
        );
        let r = read_series(s, 2).unwrap();
        assert_eq!(
            r,
            vec![
                (
                    Time::new(1.0),
                    vec![Temperature::new(300.0), Temperature::new(310.0)]
                ),
                (
                    Time::new(2.5),
                    vec![Temperature::new(320.0), Temperature::new(330.0)]
                ),
            ]
        );
        let bad = s.replacen("0.1000000E+01", "soon", 1);
        let e = read_series(&bad, 2).unwrap_err();
        assert!(matches!(e, Error::Dat { .. }), "{e}");
    }

    #[test]
    fn missing_node_is_an_error() {
        let s = DISP.replace(" 3  1.000000E-03  0.000000E+00  0.000000E+00\n", "");
        let e = read(&s, 3).unwrap_err().to_string();
        assert!(e.contains("node 3 is missing"), "{e}");
    }

    #[test]
    fn repeated_node_is_an_error() {
        let s = format!("{DISP} 2 1.0E+00 0.0E+00 0.0E+00\n");
        let e = read(&s, 3).unwrap_err().to_string();
        assert!(e.contains("node 2 is printed twice"), "{e}");
    }

    #[test]
    fn non_finite_value_is_an_error() {
        let s = DISP.replace("-1.000000E-06", "NaN");
        let e = read(&s, 3).unwrap_err().to_string();
        assert!(e.contains("node 2") && e.contains("not finite"), "{e}");
    }

    // oracle: spec the eigenvalue table as the pinned ccx 2.23 printed it for a column of Kuhn tets held
    // at its base (2026-12-07), cut to its first two rows.
    const EIGEN: &str = concat!(
        "\n",
        "     E I G E N V A L U E   O U T P U T\n",
        "\n",
        " MODE NO    EIGENVALUE                       FREQUENCY   \n",
        "                                     REAL PART            IMAGINARY PART\n",
        "                           (RAD/TIME)      (CYCLES/TIME     (RAD/TIME)\n",
        "\n",
        "      1   0.3074438E+10   0.5544761E+05   0.8824762E+04   0.0000000E+00\n",
        "      2   0.4781577E+10   0.6914895E+05   0.1100540E+05   0.0000000E+00\n",
        "\n",
        "     P A R T I C I P A T I O N   F A C T O R S\n",
        "\n",
        "MODE NO.   X-COMPONENT\n",
        "\n",
        "      1  -0.5877938E-01\n",
    );

    #[test]
    fn reads_the_eigenvalue_table() {
        let f = read_frequencies(EIGEN).unwrap();
        assert_eq!(
            f,
            vec![Frequency::new(0.8824762E+04), Frequency::new(0.1100540E+05)]
        );
    }

    // oracle: spec the total effective mass block as the pinned ccx 2.23 printed it after the
    // eigenvalue table above (2026-12-07): kg for the SI deck, translations then rotations.
    const TOTALS: &str = concat!(
        "\n",
        "     T O T A L   E F F E C T I V E   M A S S\n",
        "\n",
        "           X-COMPONENT     Y-COMPONENT     Z-COMPONENT     X-ROTATION      Y-ROTATION      Z-ROTATION\n",
        "\n",
        "          0.8887500E-02   0.8887500E-02   0.8887500E-02   0.5985000E-05   0.5985000E-05   0.5400000E-06\n",
        "\n",
        "\n",
        "     F R A C T I O N   O F   T O T A L S\n",
    );

    #[test]
    fn reads_the_total_effective_mass() {
        let m = read_total_effective_mass(&format!("{EIGEN}{TOTALS}")).unwrap();
        assert_eq!(m.map(Mass::value), [0.88875e-2, 0.88875e-2, 0.88875e-2]);
    }

    #[test]
    fn a_missing_or_broken_total_effective_mass_is_an_error() {
        let e = read_total_effective_mass(EIGEN).unwrap_err().to_string();
        assert!(e.contains("no total effective mass"), "{e}");
        let short = TOTALS.replace("   0.5985000E-05   0.5985000E-05   0.5400000E-06", "");
        let e = read_total_effective_mass(&short).unwrap_err().to_string();
        assert!(e.contains("not 6"), "{e}");
        let nan = TOTALS.replacen("0.8887500E-02", "NaN", 1);
        let e = read_total_effective_mass(&nan).unwrap_err().to_string();
        assert!(e.contains("not finite"), "{e}");
    }

    #[test]
    fn a_missing_or_broken_eigenvalue_table_is_an_error() {
        let e = read_frequencies(DISP).unwrap_err().to_string();
        assert!(e.contains("no eigenvalue table"), "{e}");
        let skipped = EIGEN.replace("      2   0.47", "      3   0.47");
        let e = read_frequencies(&skipped).unwrap_err().to_string();
        assert!(e.contains("mode 3 where 2 was expected"), "{e}");
        let nan = EIGEN.replace("0.1100540E+05", "NaN");
        let e = read_frequencies(&nan).unwrap_err().to_string();
        assert!(e.contains("not finite"), "{e}");
    }
}
