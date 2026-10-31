//! `record_oracle`: writes `step_import`'s records beside a STEP file's name (protocol
//! `agent_docs/oracles/gmsh.md`, "step_import").
//!
//! oracle: fixture `fixtures/step/bar.oracle.json` and `bar.mass.json`, recorded from `step_import` on `bar.step`

use std::path::Path;

use crate::{Error, step_import};

/// What `record_oracle` did with one STEP file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recorded {
    /// `<stem>.oracle.json` and `<stem>.mass.json` were written.
    Recorded,
    /// OCCT refused the file; `<stem>.occt-refused.json` holds this error text.
    OcctRefused(String),
}

/// Runs `step_import` on `step` and writes its records into `out_dir`, named by the file stem:
/// `<stem>.oracle.json` (the run's `summary.json`) and `<stem>.mass.json` (its `mass.json`), byte for byte; or,
/// when Gmsh's run fails ([`Error::GmshFailed`], OCCT refused the file), `<stem>.occt-refused.json` with the
/// error; the other outcome's stale files are removed. Any other error is returned. The run itself is kept in a
/// hidden directory of `out_dir` and removed.
pub fn record_oracle(step: &Path, out_dir: &Path) -> Result<Recorded, Error> {
    let stem = step
        .file_stem()
        .ok_or_else(|| std::io::Error::other(format!("{}: no file name", step.display())))?
        .to_string_lossy()
        .into_owned();
    let root = out_dir.join(format!(".{stem}.record-run"));
    let _ = std::fs::remove_dir_all(&root);
    let out = (|| match step_import(step, &root) {
        Ok((run, _)) => {
            std::fs::copy(
                run.dir.join("summary.json"),
                out_dir.join(format!("{stem}.oracle.json")),
            )?;
            std::fs::copy(
                run.dir.join("mass.json"),
                out_dir.join(format!("{stem}.mass.json")),
            )?;
            remove_stale(&out_dir.join(format!("{stem}.occt-refused.json")))?;
            Ok(Recorded::Recorded)
        }
        Err(e @ Error::GmshFailed { .. }) => {
            for ext in ["oracle", "mass"] {
                remove_stale(&out_dir.join(format!("{stem}.{ext}.json")))?;
            }
            let text = e.to_string();
            let json = serde_json::json!({ "error": text });
            std::fs::write(
                out_dir.join(format!("{stem}.occt-refused.json")),
                json.to_string(),
            )?;
            Ok(Recorded::OcctRefused(text))
        }
        Err(e) => Err(e),
    })();
    let _ = std::fs::remove_dir_all(&root);
    out
}

/// Removes a stale record; a file that is already absent is fine, any other failure is an error.
fn remove_stale(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StepSummary;

    #[test]
    fn records_bar_as_committed() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
        let out = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("rumi-record-oracle-bar");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let got = record_oracle(&fixtures.join("bar.step"), &out).unwrap();
        assert_eq!(got, Recorded::Recorded);
        let read = |dir: &Path, name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        let parse = |dir: &Path| {
            StepSummary::from_json(&read(dir, "bar.oracle.json"))
                .unwrap()
                .with_masses_json(&read(dir, "bar.mass.json"))
                .unwrap()
        };
        assert_eq!(parse(&out), parse(&fixtures));
        let mut names: Vec<_> = std::fs::read_dir(&out)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["bar.mass.json", "bar.oracle.json"]);
    }

    #[test]
    fn recording_removes_a_stale_refusal() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
        let out = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("rumi-record-oracle-stale");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("bar.occt-refused.json"), "{}").unwrap();
        let got = record_oracle(&fixtures.join("bar.step"), &out).unwrap();
        assert_eq!(got, Recorded::Recorded);
        let mut names: Vec<_> = std::fs::read_dir(&out)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["bar.mass.json", "bar.oracle.json"]);
    }

    #[test]
    fn a_stale_record_that_cannot_be_removed_is_an_error() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
        let out = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("rumi-record-oracle-unremovable");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        std::fs::copy(fixtures.join("bar.step"), out.join("bar.step")).unwrap();
        // A directory in the stale file's place: `remove_file` fails, and not with NotFound.
        std::fs::create_dir(out.join("bar.occt-refused.json")).unwrap();
        let r = record_oracle(&out.join("bar.step"), &out);
        assert!(
            matches!(&r, Err(Error::Io(e)) if e.kind() != std::io::ErrorKind::NotFound),
            "{r:?}"
        );
    }

    #[test]
    fn a_failed_record_removes_its_run_dir() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
        let out = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join("rumi-record-oracle-failed-run-dir");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        std::fs::copy(fixtures.join("bar.step"), out.join("bar.step")).unwrap();
        std::fs::create_dir(out.join("bar.occt-refused.json")).unwrap();
        assert!(record_oracle(&out.join("bar.step"), &out).is_err());
        assert!(!out.join(".bar.record-run").exists());
    }
}
