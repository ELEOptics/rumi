//! The build script's own output (plan #2794, #2838).

use std::path::{Path, PathBuf};

/// The file holding the build script's stdout. Cargo 1.100's build-dir layout keeps it at
/// `build/<pkg>/<hash>/run/stdout` beside `out/`; the older layout at `build/<pkg>-<hash>/output`.
fn build_output() -> PathBuf {
    let unit = Path::new(env!("OUT_DIR")).parent().unwrap();
    let new = unit.join("run").join("stdout");
    if new.exists() {
        new
    } else {
        unit.join("output")
    }
}

/// oracle: property (Cargo treats a missing `rerun-if-changed` path as always stale, so every watched path must exist).
#[test]
fn every_watched_path_exists() {
    let output = build_output();
    let text = std::fs::read_to_string(&output).unwrap();
    let watched: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("cargo:rerun-if-changed="))
        .collect();
    assert!(
        !watched.is_empty(),
        "no rerun-if-changed lines in {output:?}"
    );
    for p in watched {
        assert!(Path::new(p).exists(), "watched path is missing: {p}");
    }
}

/// oracle: url https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-changed (a directory path is watched recursively, so a new branch ref reruns the script).
#[test]
fn watches_refs_heads() {
    let git_in = |dir: &str, args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let top = git_in(
        env!("CARGO_MANIFEST_DIR"),
        &["rev-parse", "--show-toplevel"],
    );
    // `--git-path` is relative to the directory git runs in: the build script runs it in the toplevel.
    let want = Path::new(&top).join(git_in(&top, &["rev-parse", "--git-path", "refs/heads"]));
    let output = build_output();
    let text = std::fs::read_to_string(&output).unwrap();
    let hit = text
        .lines()
        .filter_map(|l| l.strip_prefix("cargo:rerun-if-changed="))
        .any(|p| Path::new(p) == want);
    assert!(hit, "{want:?} is not watched in {output:?}");
    assert!(want.is_dir(), "{want:?} is not a directory");
}

/// oracle: url https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-changed (a path named twice is redundant; one line ending in `refs/heads` is the branch directory).
#[test]
fn refs_heads_is_watched_once() {
    let output = build_output();
    let text = std::fs::read_to_string(&output).unwrap();
    let n = text
        .lines()
        .filter_map(|l| l.strip_prefix("cargo:rerun-if-changed="))
        .filter(|p| p.ends_with("refs/heads"))
        .count();
    assert_eq!(n, 1, "refs/heads watched {n} times in {output:?}");
}
