//! Reads the `*NODE PRINT` blocks of CalculiX's `job.dat` (`agent_docs/oracles/calculix.md`, "job.dat
//! format"): a header line (`displacements (vx,vy,vz) for set NALL and time ...` or `temperatures ...`),
//! a blank line, then one row per node: the 1-based node id and the values. CalculiX node n is rumi node
//! n - 1; displacements are in m and are returned in mm.

use rumi_core::{Length, Temperature};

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
            let kind = if lower.starts_with("displacements") {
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

    #[test]
    fn reads_temperature_block() {
        let s =
            " temperatures for set NALL and time  0.1E+01\n\n 1 3.000000E+02\n 2 3.100000E+02\n";
        let t = read(s, 2).unwrap().temperature.unwrap();
        assert_eq!(t[0].value(), 300.0);
        assert_eq!(t[1].value(), 310.0);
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
}
