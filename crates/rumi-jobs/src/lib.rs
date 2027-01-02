//! Run directories keyed by the SHA-256 of their inputs, each with a `manifest.json` (ADR-0010).

mod jobs;
mod spawn;

pub use jobs::{JobError, JobFailure, JobId, JobStatus, JobTable, Stopper};
pub use spawn::spawn;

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
    /// [`build`] when the run was finished; `None` for a run `Run::create` made.
    #[serde(default)]
    pub build: Option<String>,
    /// Every regular file under the run directory except `manifest.json`, by `/`-separated relative
    /// path, to its hex SHA-256. Empty means the run is incomplete and is never a hit.
    #[serde(default)]
    pub outputs: BTreeMap<String, String>,
    /// For each upstream run id, that upstream's `outputs` as hashed on disk when this run started.
    #[serde(default)]
    pub upstream_outputs: BTreeMap<String, BTreeMap<String, String>>,
}

/// Why [`Run::start`] failed.
#[derive(Debug)]
pub enum StartError {
    /// The filesystem failed.
    Io(io::Error),
    /// An upstream's file on disk does not hash as that upstream's own manifest lists: the first
    /// mismatch in id then file order, a missing file included. The caller must not build on it.
    Stale(Stale),
}

/// An upstream output that no longer hashes as recorded ([`check_upstream`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    /// The upstream run.
    pub upstream: RunId,
    /// Its output file, relative to the run directory.
    pub file: String,
}

impl std::fmt::Display for Stale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "run {}: {} changed since it was read",
            self.upstream.as_str(),
            self.file
        )
    }
}

impl std::error::Error for Stale {}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Io(e) => e.fmt(f),
            StartError::Stale(s) => s.fmt(f),
        }
    }
}

impl std::error::Error for StartError {}

impl From<io::Error> for StartError {
    fn from(e: io::Error) -> Self {
        StartError::Io(e)
    }
}

/// A run directory `root/<id>` and its manifest.
#[derive(Debug, Clone)]
pub struct Run {
    /// The run's id.
    pub id: RunId,
    /// `root/<id>`.
    pub dir: PathBuf,
    /// The manifest as written; for a miss from [`Run::start`], as it will be written by `finish`.
    pub manifest: Manifest,
    /// True when `Run::start` found a complete run of this build whose files hash as listed.
    pub hit: bool,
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
        let (id, manifest) = identify(tool, tool_version, inputs, upstream);
        let dir = root.join(id.as_str());
        std::fs::create_dir_all(&dir)?;
        // A run made here lists no outputs, so `start` never takes it for a hit.
        std::fs::write(
            dir.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(Run {
            id,
            dir,
            manifest,
            hit: false,
        })
    }

    /// Reuses the complete run of this build for these arguments, or opens a miss to build.
    ///
    /// A hit (`hit` true) is the existing run, untouched. A miss has `dir` a fresh temporary directory
    /// beside `root/<id>`: write the files there, then call [`Run::finish`], which publishes it. A run
    /// never finished is never visible as `root/<id>`.
    pub fn start(
        root: &Path,
        tool: &str,
        tool_version: &str,
        inputs: &[(&str, &[u8])],
        upstream: &[RunId],
    ) -> Result<Run, StartError> {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let (id, manifest) = identify(tool, tool_version, inputs, upstream);
        let dir = root.join(id.as_str());
        let mut manifest = manifest;
        for up in upstream {
            let own = Run::open(root, up)?.manifest.outputs;
            let disk = first_mismatch(&root.join(up.as_str()), &own);
            if let Some(file) = disk {
                return Err(StartError::Stale(Stale {
                    upstream: up.clone(),
                    file,
                }));
            }
            manifest
                .upstream_outputs
                .insert(up.as_str().to_string(), own);
        }
        if let Some(manifest) = complete(&dir) {
            return Ok(Run {
                id,
                dir,
                manifest,
                hit: true,
            });
        }
        std::fs::create_dir_all(root)?;
        // `create_dir` fails on a leftover of a killed process whose pid came round again: take the next.
        let tmp = loop {
            let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let tag = TAG.get().map_or(String::new(), |t| format!("-{t}"));
            let pid = std::process::id();
            let tmp = root.join(format!("{}.tmp-{pid}-{n}{tag}", id.as_str()));
            match std::fs::create_dir(&tmp) {
                Ok(()) => break tmp,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        };
        Ok(Run {
            id,
            dir: tmp,
            manifest,
            hit: false,
        })
    }

    /// Hashes every file under `dir`, writes `manifest.json` last, and publishes the directory as
    /// `root/<id>`. A run of another build, or an incomplete one, there is replaced by renaming, never
    /// deleted in place; a complete run of this build already there wins and this copy is dropped.
    ///
    /// On any error the temporary directory is removed. If the second rename fails, the replaced run is
    /// renamed back to `<id>`; when that fails too (for example a complete run is already there) it is
    /// removed, so no `<id>.old-` directory is left.
    pub fn finish(self) -> io::Result<Run> {
        let tmp = self.dir.clone();
        let result = self.publish();
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
        }
        result
    }

    fn publish(mut self) -> io::Result<Run> {
        let root = self.dir.parent().unwrap_or(Path::new("."));
        let target = root.join(self.id.as_str());
        if self.dir == target {
            return Ok(self);
        }
        let mut outputs = BTreeMap::new();
        hash_tree(&self.dir, &self.dir, &mut outputs)?;
        self.manifest.build = build().map(str::to_string);
        self.manifest.outputs = outputs;
        std::fs::write(
            self.dir.join("manifest.json"),
            serde_json::to_vec_pretty(&self.manifest)?,
        )?;
        let published = if complete(&target).is_some() {
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        } else if target.exists() {
            let name = self.dir.file_name().map_or_else(String::new, |n| {
                n.to_string_lossy().replace(".tmp-", ".old-")
            });
            let old = root.join(name);
            std::fs::rename(&target, &old).and_then(|()| {
                #[cfg(test)]
                if let Some(hook) = BETWEEN_RENAMES.with(|h| h.borrow_mut().take()) {
                    hook();
                }
                std::fs::rename(&self.dir, &target).inspect_err(|_| {
                    if std::fs::rename(&old, &target).is_err() {
                        let _ = std::fs::remove_dir_all(&old);
                    }
                })?;
                let _ = std::fs::remove_dir_all(&old);
                Ok(())
            })
        } else {
            std::fs::rename(&self.dir, &target)
        };
        match published {
            Ok(()) => {
                self.dir = target;
                Ok(self)
            }
            // Another job published first (or the rename lost a race to it): its complete run wins.
            Err(e) => match complete(&target) {
                Some(winner) => {
                    std::fs::remove_dir_all(&self.dir)?;
                    Ok(Run {
                        id: self.id,
                        dir: target,
                        manifest: winner,
                        hit: false,
                    })
                }
                None => Err(e),
            },
        }
    }

    /// Reads back the run `root/<id>`.
    pub fn open(root: &Path, id: &RunId) -> io::Result<Run> {
        let dir = root.join(id.as_str());
        let manifest = serde_json::from_slice(&std::fs::read(dir.join("manifest.json"))?)?;
        Ok(Run {
            id: id.clone(),
            dir,
            manifest,
            hit: false,
        })
    }
}

/// Re-hashes the files each of `run.manifest.upstream_outputs` records, under `root`, and returns the
/// first (in id then file order) that differs or is missing, or else the first the upstream's manifest lists
/// now and `run` did not record: the upstream was made again since.
pub fn check_upstream(root: &Path, run: &Run) -> Result<(), Stale> {
    for (up, files) in &run.manifest.upstream_outputs {
        if let Some(file) = first_change(&root.join(up), files) {
            return Err(Stale {
                upstream: RunId(up.clone()),
                file,
            });
        }
    }
    Ok(())
}

/// The first output of the run in `dir` that is not as `files` recorded it: a [`first_mismatch`], or one the run's
/// manifest lists and `files` does not. A run that listed no outputs when it was read records no files, and is not
/// checked.
fn first_change(dir: &Path, files: &BTreeMap<String, String>) -> Option<String> {
    first_mismatch(dir, files).or_else(|| {
        let mut listed = manifest_in(dir)?.outputs.into_keys();
        listed.find(|name| !files.is_empty() && !files.contains_key(name))
    })
}

/// The manifest of the run in `dir`, when there is one that parses.
fn manifest_in(dir: &Path) -> Option<Manifest> {
    serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).ok()?).ok()
}

/// The first of `files` (relative path to hex SHA-256) that is missing under `dir` or hashes differently.
fn first_mismatch(dir: &Path, files: &BTreeMap<String, String>) -> Option<String> {
    files
        .iter()
        .find(|(name, hash)| {
            !std::fs::read(dir.join(name)).is_ok_and(|bytes| sha256_hex(&bytes) == **hash)
        })
        .map(|(name, _)| name.clone())
}

/// The id of a run and its manifest before any file is written.
fn identify(
    tool: &str,
    tool_version: &str,
    inputs: &[(&str, &[u8])],
    upstream: &[RunId],
) -> (RunId, Manifest) {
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
        build: None,
        outputs: BTreeMap::new(),
        upstream_outputs: BTreeMap::new(),
    };
    (id, manifest)
}

/// The manifest of `dir` when it is a complete run of this build whose files hash as listed.
fn complete(dir: &Path) -> Option<Manifest> {
    let manifest = manifest_in(dir)?;
    let this = build()?;
    if manifest.outputs.is_empty() || manifest.build.as_deref() != Some(this) {
        return None;
    }
    let root = dir.parent()?;
    let upstream_ok = manifest
        .upstream_outputs
        .iter()
        .all(|(up, files)| first_change(&root.join(up), files).is_none());
    (first_mismatch(dir, &manifest.outputs).is_none() && upstream_ok).then_some(manifest)
}

/// Hashes every regular file under `dir` except the top `manifest.json`, keyed relative to `top`.
fn hash_tree(top: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            hash_tree(top, &path, out)?;
        } else if path.is_file() {
            let rel = path.strip_prefix(top).unwrap_or(&path);
            if rel == Path::new("manifest.json") {
                continue;
            }
            let name: Vec<_> = rel.iter().map(|c| c.to_string_lossy()).collect();
            out.insert(name.join("/"), sha256_hex(&std::fs::read(&path)?));
        }
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The identity of the source this crate was built from, baked by `build.rs`: HEAD's hash, plus
/// `-dirty-<12 hex>` of the uncommitted source's tree when it differs from HEAD's. Built from crates.io, it is the
/// commit the package was made from. `None` when neither could tell at build time.
pub fn build() -> Option<&'static str> {
    option_env!("RUMI_BUILD").filter(|b| !b.is_empty())
}

/// The commit [`build`] starts with: the one this crate was built from, without the mark of uncommitted changes.
fn git_commit() -> Option<String> {
    build()?.split('-').next().map(str::to_string)
}

/// The tag of [`tag_unfinished`].
static TAG: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Ends the names of the folders of this process's unfinished runs with `-<tag>`, so that who started the process can tell them from those
/// of any other and remove them when it is stopped. Only the first tag counts.
pub fn tag_unfinished(tag: &str) {
    let _ = TAG.set(tag.to_string());
}

/// A test's step run by `publish` between its two renames, taken before the call.
#[cfg(test)]
type Hook = Box<dyn FnOnce()>;

#[cfg(test)]
thread_local! {
    static BETWEEN_RENAMES: std::cell::RefCell<Option<Hook>> = const { std::cell::RefCell::new(None) };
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

    /// oracle: spec E2-04 step 5 as amended (#2922): a failed second rename, lost to a complete run, leaves no old run.
    #[test]
    fn a_failed_second_rename_leaves_no_old_run() {
        let root = root("second-rename");
        let args = ("gmsh", "4.15.2", [("geo", b"box".as_slice())]);
        // An incomplete run at `<id>`: `create` lists no outputs.
        let stale = Run::create(&root, args.0, args.1, &args.2, &[]).unwrap();
        let run = Run::start(&root, args.0, args.1, &args.2, &[]).unwrap();
        assert!(!run.hit);
        let planted = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot = planted.clone();
        let hook_root = root.clone();
        BETWEEN_RENAMES.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                let other = Run::start(&hook_root, args.0, args.1, &args.2, &[]).unwrap();
                std::fs::write(other.dir.join("out.txt"), b"planted").unwrap();
                *slot.borrow_mut() = Some(other.finish().unwrap().manifest);
            }));
        });
        let done = run.finish().unwrap();
        let planted = planted.borrow_mut().take().expect("the hook ran");
        assert_eq!(done.dir, root.join(stale.id.as_str()));
        assert_eq!(done.manifest, planted);
        let left: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".old-"))
            .collect();
        assert!(left.is_empty(), "old runs left: {left:?}");
    }

    /// oracle: spec E2-04 step 5 (#2922): a second rename that fails with nothing at `<id>` restores the old run.
    #[test]
    fn a_lone_failed_second_rename_restores_the_old_run() {
        let root = root("lone-second-rename");
        let args = ("gmsh", "4.15.2", [("geo", b"box".as_slice())]);
        let stale = Run::create(&root, args.0, args.1, &args.2, &[]).unwrap();
        let before = std::fs::read(stale.dir.join("manifest.json")).unwrap();
        let run = Run::start(&root, args.0, args.1, &args.2, &[]).unwrap();
        let tmp = run.dir.clone();
        BETWEEN_RENAMES.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                std::fs::remove_dir_all(&tmp).unwrap();
            }));
        });
        assert!(run.finish().is_err());
        assert_eq!(
            std::fs::read(stale.dir.join("manifest.json")).unwrap(),
            before
        );
        let left: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".old-") || n.contains(".tmp-"))
            .collect();
        assert!(left.is_empty(), "left: {left:?}");
    }
}
