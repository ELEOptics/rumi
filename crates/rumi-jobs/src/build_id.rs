//! Where this crate's source came from, for the build script (`build.rs`), which compiles this file as its own module;
//! so does `tests/build_id.rs`. It is no module of the library.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Where a copy of this crate came from.
#[derive(Debug, PartialEq)]
pub enum Source {
    /// The top of the rumi checkout the copy is in.
    Checkout(PathBuf),
    /// A package cargo made (crates.io), and the commit cargo wrote in it: `None` when that commit is not the source.
    Package(Option<String>),
    /// Neither: nothing names this source.
    Unknown,
}

pub fn git(top: &Path, index: Option<&Path>, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(top);
    if let Some(index) = index {
        cmd.env("GIT_INDEX_FILE", index);
    }
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Where the copy of this crate in the directory `manifest` came from. A package is read first, and a git repository
/// counts only when it holds this crate at `crates/rumi-jobs`: a package can lie inside a repository that is not rumi's
/// (a vendored copy, or a home directory kept in git), whose commit says nothing about this source.
pub fn source(manifest: &Path) -> Source {
    if let Ok(info) = std::fs::read_to_string(manifest.join(".cargo_vcs_info.json")) {
        return Source::Package(packed_commit(&info));
    }
    let Some(top) = git(manifest, None, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
    else {
        return Source::Unknown;
    };
    match (
        top.join("crates/rumi-jobs").canonicalize(),
        manifest.canonicalize(),
    ) {
        (Ok(ours), Ok(here)) if ours == here => Source::Checkout(top),
        _ => Source::Unknown,
    }
}

/// The commit in cargo's `.cargo_vcs_info.json` (`{"git": {"sha1": "<hash>"}, ..}`). `None` for a package made with
/// uncommitted changes, which cargo marks `"dirty": true`. Read by hand: a JSON parser would be a build dependency.
fn packed_commit(info: &str) -> Option<String> {
    let info: String = info.chars().filter(|c| !c.is_whitespace()).collect();
    if info.contains("\"dirty\":true") {
        return None;
    }
    let hash = info.split_once("\"sha1\":\"")?.1.split_once('"')?.0;
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    (matches!(hash.len(), 40 | 64) && hash.bytes().all(hex)).then(|| hash.to_string())
}
