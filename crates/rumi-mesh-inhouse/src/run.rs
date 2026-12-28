//! The files of an in-house mesh run and their reader (plan #2718): `mesh.vtk` holds the Tet4 geometry and
//! `tags.json` the regions and boundary tags, `{"regions": [<each tet's region>], "boundary": {"<tag>": [[a, b, c],
//! ...]}}`, integers and strings only (coordinates stay in the VTK file: serde_json's default float parse is not
//! guaranteed exact).

use std::path::Path;

use rumi_core::Error;
use rumi_mesh::{VolumeMesh, write_vtk};

use crate::validated;

fn io(path: &Path, e: &std::io::Error) -> Error {
    Error::Failed {
        what: "io",
        detail: format!("{}: {e}", path.display()),
    }
}

fn run_error(path: &Path, detail: &str) -> Error {
    Error::Failed {
        what: "run",
        detail: format!("{}: {detail}", path.display()),
    }
}

/// Writes `tags.json`, then `mesh.vtk`, into `dir` (the order keeps a torn write from pairing old tags with a new mesh).
pub(crate) fn write_mesh_files(dir: &Path, mesh: &VolumeMesh) -> Result<(), Error> {
    let mut tags = serde_json::json!({"regions": mesh.regions, "boundary": mesh.boundary});
    // A Tet4 mesh writes neither key, so its file is what it was before Tet10 (ADR-0064).
    if !mesh.tet_mids.is_empty() {
        tags["tet_mids"] = serde_json::json!(mesh.tet_mids);
        tags["boundary_mids"] = serde_json::json!(mesh.boundary_mids);
    }
    let tags = tags.to_string();
    let path = dir.join("tags.json");
    std::fs::write(&path, tags).map_err(|e| io(&path, &e))?;
    let path = dir.join("mesh.vtk");
    std::fs::write(&path, write_vtk(mesh, None, None)).map_err(|e| io(&path, &e))
}

/// The file of a run whose mesh was made without the thin-wall cap because the run under it failed (spec E4-09, Run):
/// `{"dropped": "<the error under the cap>"}`, which also names the `thin_walls` the caller gave. Any other run has none.
pub(crate) const CAP_NOTE: &str = "thin_wall_cap.json";

/// Writes [`CAP_NOTE`] with `error` into `dir`.
pub(crate) fn write_cap_note(dir: &Path, error: &str) -> Result<(), Error> {
    let path = dir.join(CAP_NOTE);
    let note = serde_json::json!({ "dropped": error }).to_string();
    std::fs::write(&path, note).map_err(|e| io(&path, &e))
}

/// The error [`CAP_NOTE`] of `dir` holds, `None` with no such file.
pub(crate) fn read_cap_note(dir: &Path) -> Result<Option<String>, Error> {
    let path = dir.join(CAP_NOTE);
    let Some(note) = read_note(&path)? else {
        return Ok(None);
    };
    match note["dropped"].as_str() {
        Some(error) => Ok(Some(error.to_string())),
        None => Err(run_error(&path, "no dropped error")),
    }
}

/// The file of a run whose model has file gaps (spec E4-09, Run; ADR-0093): `{"warnings": ["<each gap, the largest first>"]}`.
/// Any other run has none.
pub(crate) const GAP_NOTE: &str = "file_gaps.json";

/// The file of a run whose mesh falls short of what was asked (spec E4-09, Run): walls left past their chord, or an improvement pass
/// stopped at its node limit, as [`GAP_NOTE`]'s texts. Any other run has none.
pub(crate) const MESH_NOTES: &str = "mesh_notes.json";

/// Writes the note `file` ([`GAP_NOTE`], [`MESH_NOTES`]) with `texts` into `dir`.
pub(crate) fn write_texts(dir: &Path, file: &str, texts: &[String]) -> Result<(), Error> {
    let path = dir.join(file);
    let note = serde_json::json!({ "warnings": texts }).to_string();
    std::fs::write(&path, note).map_err(|e| io(&path, &e))
}

/// The texts the note `file` of `dir` holds, none with no such file.
pub(crate) fn read_texts(dir: &Path, file: &str) -> Result<Vec<String>, Error> {
    let path = dir.join(file);
    let Some(note) = read_note(&path)? else {
        return Ok(Vec::new());
    };
    serde_json::from_value(note["warnings"].clone()).map_err(|e| run_error(&path, &e.to_string()))
}

/// The JSON of the note `path`, `None` with no such file.
fn read_note(path: &Path) -> Result<Option<serde_json::Value>, Error> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| run_error(path, &e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(path, &e)),
    }
}

fn index_list<const N: usize>(
    path: &Path,
    v: &serde_json::Value,
    what: &str,
) -> Result<[usize; N], Error> {
    let bad = || run_error(path, &format!("{what} is not {N} node indices"));
    let a = v.as_array().filter(|a| a.len() == N).ok_or_else(bad)?;
    let mut out = [0; N];
    for (o, x) in out.iter_mut().zip(a) {
        *o = x
            .as_u64()
            .and_then(|k| usize::try_from(k).ok())
            .ok_or_else(bad)?;
    }
    Ok(out)
}

/// The mesh of an in-house run directory, unvalidated: `mesh.vtk` (`rumi_mesh::vtk::read_vtk`) with the regions and
/// boundary of `tags.json`.
///
/// # Errors
/// `Error::Failed` with `what` `"io"` for an unreadable file, naming it (a missing `tags.json` says to mesh again:
/// the run is from before it was written); `what` `"run"`, naming the file, for text that is not the format, regions
/// that are not one per tet, or a boundary node index past the nodes.
pub fn read_run(run_dir: &Path) -> Result<VolumeMesh, Error> {
    let vtk_path = run_dir.join("mesh.vtk");
    let text = std::fs::read_to_string(&vtk_path).map_err(|e| io(&vtk_path, &e))?;
    let mut mesh =
        rumi_mesh::vtk::read_vtk(&text).map_err(|e| run_error(&vtk_path, &e.to_string()))?;
    let path = run_dir.join("tags.json");
    let bytes = std::fs::read(&path).map_err(|e| Error::Failed {
        what: "io",
        detail: format!(
            "{}: {e}; the run has no tags, mesh again to write them",
            path.display()
        ),
    })?;
    let doc: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| run_error(&path, &e.to_string()))?;
    let regions = doc["regions"]
        .as_array()
        .ok_or_else(|| run_error(&path, "no regions list"))?;
    if regions.len() != mesh.tets.len() {
        return Err(run_error(
            &path,
            &format!(
                "{} regions for {} tets in mesh.vtk",
                regions.len(),
                mesh.tets.len()
            ),
        ));
    }
    mesh.regions = regions
        .iter()
        .map(|r| {
            r.as_str()
                .map(str::to_string)
                .ok_or_else(|| run_error(&path, "a region is not a string"))
        })
        .collect::<Result<_, _>>()?;
    let boundary = doc["boundary"]
        .as_object()
        .ok_or_else(|| run_error(&path, "no boundary map"))?;
    let n = mesh.nodes.len();
    for (tag, tris) in boundary {
        let tris = tris
            .as_array()
            .ok_or_else(|| run_error(&path, &format!("tag {tag:?} is not a list")))?;
        let mut out = Vec::with_capacity(tris.len());
        for t in tris {
            let t = index_list::<3>(&path, t, &format!("a triangle of {tag:?}"))?;
            if t.iter().any(|&i| i >= n) {
                return Err(run_error(
                    &path,
                    &format!("a triangle of {tag:?} indexes past {n} nodes"),
                ));
            }
            out.push(t);
        }
        mesh.boundary.insert(tag.clone(), out);
    }
    // A Tet10 run: the mid-edge nodes of each tet and of each boundary triangle (ADR-0024, ADR-0064).
    if let Some(mids) = doc.get("tet_mids") {
        let mids = mids
            .as_array()
            .ok_or_else(|| run_error(&path, "tet_mids is not a list"))?;
        if mids.len() != mesh.tets.len() {
            return Err(run_error(
                &path,
                &format!(
                    "{} tet_mids for {} tets in mesh.vtk",
                    mids.len(),
                    mesh.tets.len()
                ),
            ));
        }
        for m in mids {
            let m = index_list::<6>(&path, m, "a tet's mid-edge nodes")?;
            if m.iter().any(|&i| i >= n) {
                return Err(run_error(
                    &path,
                    &format!("a tet's mid-edge node indexes past {n} nodes"),
                ));
            }
            mesh.tet_mids.push(m);
        }
        let boundary_mids = doc["boundary_mids"]
            .as_object()
            .ok_or_else(|| run_error(&path, "tet_mids without a boundary_mids map"))?;
        for (tag, tris) in boundary_mids {
            let tris = tris
                .as_array()
                .ok_or_else(|| run_error(&path, &format!("boundary_mids {tag:?} is not a list")))?;
            let mut out = Vec::with_capacity(tris.len());
            for t in tris {
                let t =
                    index_list::<3>(&path, t, &format!("a triangle's mid-edge nodes of {tag:?}"))?;
                if t.iter().any(|&i| i >= n) {
                    return Err(run_error(
                        &path,
                        &format!("a mid-edge node of {tag:?} indexes past {n} nodes"),
                    ));
                }
                out.push(t);
            }
            mesh.boundary_mids.insert(tag.clone(), out);
        }
    }
    Ok(mesh)
}

/// The mesh of an in-house run directory, validated: [`read_run`], then every `rumi-validate` check ran and passed.
/// The inverse of what [`crate::mesh_step`] writes.
///
/// # Errors
/// [`read_run`]'s, and `Error::Failed` with `what` `"invalid mesh"` for a mesh that fails a check.
pub fn open_mesh(run_dir: &Path) -> Result<VolumeMesh, Error> {
    validated(read_run(run_dir)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Length;
    use rumi_core::units::Point3;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("rumi-mesh-inhouse-run-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// One tet with its four faces under two tags, region `metal`.
    fn one_tet() -> VolumeMesh {
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0 / 3.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0e-7 + 0.1),
            ],
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["metal".into()],
            boundary: [
                ("brep:0:0".to_string(), vec![[0, 2, 1], [0, 1, 3]]),
                ("brep:0:1".to_string(), vec![[0, 3, 2], [1, 2, 3]]),
            ]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_mesh_round_trips_through_its_files() {
        let dir = scratch("round-trip");
        let mesh = one_tet();
        write_mesh_files(&dir, &mesh).unwrap();
        assert!(read_run(&dir).unwrap() == mesh, "read_run");
        assert!(open_mesh(&dir).unwrap() == mesh, "open_mesh");
    }

    #[test]
    fn a_run_without_tags_is_io_naming_it() {
        let dir = scratch("no-tags");
        write_mesh_files(&dir, &one_tet()).unwrap();
        std::fs::remove_file(dir.join("tags.json")).unwrap();
        match read_run(&dir).unwrap_err() {
            Error::Failed { what: "io", detail } => {
                assert!(detail.contains("tags.json"), "{detail}");
                assert!(detail.contains("mesh again"), "{detail}");
            }
            other => panic!("expected io, got {other:?}"),
        }
    }

    #[test]
    fn tags_that_disagree_with_the_mesh_are_failed() {
        let dir = scratch("disagree");
        write_mesh_files(&dir, &one_tet()).unwrap();
        for tags in [
            r#"{"regions": ["metal", "metal"], "boundary": {}}"#,
            r#"{"regions": ["metal"], "boundary": {"brep:0": [[0, 1, 4]]}}"#,
        ] {
            std::fs::write(dir.join("tags.json"), tags).unwrap();
            match read_run(&dir).unwrap_err() {
                Error::Failed {
                    what: "run",
                    detail,
                } => {
                    assert!(detail.contains("tags.json"), "{detail}")
                }
                other => panic!("expected run, got {other:?}"),
            }
        }
    }

    #[test]
    fn open_mesh_refuses_what_read_run_returns() {
        let dir = scratch("inverted");
        let mut mesh = one_tet();
        mesh.tets[0].swap(2, 3);
        write_mesh_files(&dir, &mesh).unwrap();
        assert!(read_run(&dir).is_ok());
        match open_mesh(&dir).unwrap_err() {
            Error::Failed {
                what: "invalid mesh",
                ..
            } => {}
            other => panic!("expected invalid mesh, got {other:?}"),
        }
    }
}
