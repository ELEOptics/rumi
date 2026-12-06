//! Bakes `RUMI_BUILD`, the identity of the source this crate was built from: HEAD, plus
//! `-dirty-<12 hex>` of the tree of the build's path set when the working tree differs from HEAD
//! there (plan #2794). Empty when git cannot tell.
//!
//! Besides the path set, it watches the git paths `HEAD`, `logs/HEAD`, `packed-refs`, `reftable` and
//! `refs/heads` (when they exist). The `refs/heads` directory, not the branch's loose ref file, is what
//! reruns it on a commit with reflogs off: the file is absent after `git pack-refs`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The paths whose content is the build: an edit to any of them changes the identity.
const PATH_SET: [&str; 4] = ["crates", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml"];

fn git(top: &Path, index: Option<&Path>, args: &[&str]) -> Option<String> {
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

fn build(top: &Path, index: &Path) -> Option<String> {
    let head = git(top, None, &["rev-parse", "HEAD"])?;
    let head_tree = git(top, None, &["rev-parse", "HEAD^{tree}"])?;
    let _ = std::fs::remove_file(index);
    // An index that starts as HEAD's, then takes the path set as the working tree has it
    // (untracked and deleted files included), leaves every other path as HEAD's.
    git(top, Some(index), &["read-tree", "HEAD"])?;
    let mut add = vec!["add", "-A", "--"];
    add.extend(PATH_SET);
    git(top, Some(index), &add)?;
    let tree = git(top, Some(index), &["write-tree"])?;
    let _ = std::fs::remove_file(index);
    Some(if tree == head_tree {
        head
    } else {
        format!("{head}-dirty-{}", &tree[..12])
    })
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let index = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("build-index");
    let top = git(&manifest, None, &["rev-parse", "--show-toplevel"]).map(PathBuf::from);
    let Some(top) = top else {
        println!("cargo:rustc-env=RUMI_BUILD=");
        return;
    };
    for path in PATH_SET {
        println!("cargo:rerun-if-changed={}", top.join(path).display());
    }
    // Cargo reruns on a missing watched path, so only paths that exist are named.
    for name in ["HEAD", "logs/HEAD", "packed-refs", "reftable", "refs/heads"] {
        if let Some(p) = git(&top, None, &["rev-parse", "--git-path", name]) {
            let p = top.join(p);
            if p.exists() {
                println!("cargo:rerun-if-changed={}", p.display());
            }
        }
    }
    println!(
        "cargo:rustc-env=RUMI_BUILD={}",
        build(&top, &index).unwrap_or_default()
    );
}
