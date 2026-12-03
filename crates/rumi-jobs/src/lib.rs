//! Run directories keyed by the SHA-256 of their inputs, each with a `manifest.json` (ADR-0010).

mod jobs;

pub use jobs::{JobError, JobFailure, JobId, JobStatus, JobTable};

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A run's id: the hex SHA-256 of its tool, version, inputs and upstream runs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(String);

impl RunId {
    /// The id as a string, also the run's directory name under the runs root.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What `manifest.json` holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// The tool that produced the run, e.g. `"gmsh"`, `"rumi-thermal"`.
    pub tool: String,
    /// The tool's version.
    pub version: String,
    /// HEAD of the rumi checkout this crate was built from, `None` when git cannot tell.
    pub git_commit: Option<String>,
    /// Input name to its hex SHA-256.
    pub inputs: BTreeMap<String, String>,
    /// The runs this one consumed.
    pub upstream: Vec<RunId>,
    /// Creation time, seconds since the Unix epoch.
    pub timestamp_unix_s: u64,
}

/// A run directory `root/<id>` and its manifest.
#[derive(Debug, Clone)]
pub struct Run {
    /// The run's id.
    pub id: RunId,
    /// `root/<id>`.
    pub dir: PathBuf,
    /// The manifest as written.
    pub manifest: Manifest,
}

impl Run {
    /// Makes `root/<id>` and writes its `manifest.json`. `inputs` are (name, bytes) pairs.
    ///
    /// The id hashes the tool, its version, each input's name and hash, and the upstream ids, so
    /// two tools fed the same bytes never share a directory.
    pub fn create(
        root: &Path,
        tool: &str,
        tool_version: &str,
        inputs: &[(&str, &[u8])],
        upstream: &[RunId],
    ) -> io::Result<Run> {
        let inputs: BTreeMap<String, String> = inputs
            .iter()
            .map(|(name, bytes)| (name.to_string(), sha256_hex(bytes)))
            .collect();
        let mut key = Vec::new();
        let fields = [tool, tool_version].into_iter();
        let fields = fields.chain(inputs.iter().flat_map(|(n, h)| [n.as_str(), h.as_str()]));
        for field in fields.chain(upstream.iter().map(RunId::as_str)) {
            // Length-prefixed, so ("ab", "c") and ("a", "bc") differ.
            key.extend_from_slice(&(field.len() as u64).to_le_bytes());
            key.extend_from_slice(field.as_bytes());
        }
        let id = RunId(sha256_hex(&key));
        let manifest = Manifest {
            tool: tool.to_string(),
            version: tool_version.to_string(),
            git_commit: git_commit(),
            inputs,
            upstream: upstream.to_vec(),
            timestamp_unix_s: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
        };
        let dir = root.join(id.as_str());
        std::fs::create_dir_all(&dir)?;
        // ponytail: an existing run is overwritten; cache hits (reuse, never rewrite) are E2-04.
        std::fs::write(
            dir.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(Run { id, dir, manifest })
    }

    /// Reads back the run `root/<id>`.
    pub fn open(root: &Path, id: &RunId) -> io::Result<Run> {
        let dir = root.join(id.as_str());
        let manifest = serde_json::from_slice(&std::fs::read(dir.join("manifest.json"))?)?;
        Ok(Run {
            id: id.clone(),
            dir,
            manifest,
        })
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The identity of the source this crate was built from, baked by `build.rs`: HEAD's hash, plus
/// `-dirty-<12 hex>` of the uncommitted source's tree when it differs from HEAD's. `None` when git
/// could not tell at build time.
pub fn build() -> Option<&'static str> {
    option_env!("RUMI_BUILD").filter(|b| !b.is_empty())
}

/// The commit of the rumi checkout this crate was built from, if git can tell.
fn git_commit() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join(format!("rumi-jobs-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn git(index: Option<&Path>, args: &[&str]) -> String {
        let mut cmd = std::process::Command::new("git");
        cmd.args(args).current_dir(env!("CARGO_MANIFEST_DIR"));
        if let Some(index) = index {
            cmd.env("GIT_INDEX_FILE", index);
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    #[test]
    fn the_build_names_head_and_marks_a_dirty_tree() {
        let head = git(None, &["rev-parse", "HEAD"]);
        let head_tree = git(None, &["rev-parse", "HEAD^{tree}"]);
        let index = root("build-index");
        let top = git(None, &["rev-parse", "--show-toplevel"]);
        let index_git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(args)
                .current_dir(&top)
                .env("GIT_INDEX_FILE", &index)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        std::fs::create_dir_all(index.parent().unwrap()).unwrap();
        index_git(&["read-tree", "HEAD"]);
        index_git(&[
            "add",
            "-A",
            "--",
            "crates",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
        ]);
        let tree = index_git(&["write-tree"]);
        let _ = std::fs::remove_file(&index);
        let want = if tree == head_tree {
            head
        } else {
            format!("{head}-dirty-{}", &tree[..12])
        };
        assert_eq!(build(), Some(want.as_str()));
    }

    #[test]
    fn same_inputs_same_id_different_input_different_id() {
        let root = root("ids");
        let a = Run::create(&root, "gmsh", "4.15.2", &[("geo", b"box")], &[]).unwrap();
        let b = Run::create(&root, "gmsh", "4.15.2", &[("geo", b"box")], &[]).unwrap();
        let c = Run::create(&root, "gmsh", "4.15.2", &[("geo", b"bar")], &[]).unwrap();
        assert_eq!(a.id, b.id);
        assert_ne!(a.id, c.id);
        assert_eq!(a.dir, root.join(a.id.as_str()));
    }

    #[test]
    fn manifest_round_trips_upstream() {
        let root = root("manifest");
        let mesh = Run::create(&root, "gmsh", "4.15.2", &[("geo", b"box")], &[]).unwrap();
        let up = std::slice::from_ref(&mesh.id);
        let thermal = Run::create(&root, "rumi-thermal", "0.1.0", &[("k", b"1")], up).unwrap();

        let back = Run::open(&root, &thermal.id).unwrap();
        assert_eq!(back.manifest, thermal.manifest);
        assert_eq!(back.manifest.upstream, vec![mesh.id.clone()]);

        // The keys the O1 acceptance test reads.
        let text = std::fs::read_to_string(thermal.dir.join("manifest.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["tool"], "rumi-thermal");
        assert_eq!(json["version"], "0.1.0");
        assert_eq!(json["upstream"][0], mesh.id.as_str());
    }
}
