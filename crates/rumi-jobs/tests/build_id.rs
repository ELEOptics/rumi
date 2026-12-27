//! Which source a copy of this crate names (ADR-0102): a rumi checkout, a package from crates.io, or none.
//! oracle: url https://doc.rust-lang.org/cargo/commands/cargo-package.html (`.cargo_vcs_info.json`: its keys, and
//! `dirty` for a package made with uncommitted changes)

#[path = "../src/build_id.rs"]
mod build_id;

use std::path::{Path, PathBuf};

use build_id::{Source, git, source};

const COMMIT: &str = "3370b5cac045ceb5fb1dca8713ed0b0be8c93fc5";

/// An empty git repository that is not rumi's, with a directory in it for a copy of this crate.
fn copy_in_another_repository(name: &str) -> PathBuf {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&top);
    let copy = top.join("vendor/rumi-jobs");
    std::fs::create_dir_all(&copy).unwrap();
    git(&top, None, &["init", "-q"]).expect("git init");
    copy
}

fn vcs_info(dirty: &str) -> String {
    format!(
        "{{\n  \"git\": {{\n    \"sha1\": \"{COMMIT}\"{dirty}\n  }},\n  \"path_in_vcs\": \"crates/rumi-jobs\"\n}}"
    )
}

/// Given this checkout; when its copy is asked; then it names the checkout.
#[test]
fn a_checkout_names_its_top() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let top = git(here, None, &["rev-parse", "--show-toplevel"]).expect("a checkout");
    assert_eq!(source(here), Source::Checkout(PathBuf::from(top)));
}

/// Given a package from crates.io inside another repository; when asked; then it names the packaged commit.
#[test]
fn a_package_names_the_commit_cargo_wrote() {
    let copy = copy_in_another_repository("build_id_package");
    std::fs::write(copy.join(".cargo_vcs_info.json"), vcs_info("")).unwrap();
    assert_eq!(source(&copy), Source::Package(Some(COMMIT.to_string())));
}

/// Given a package made with uncommitted changes, or one whose commit is not a hash; when asked; then it names none.
#[test]
fn a_package_whose_commit_is_not_its_source_names_none() {
    let copy = copy_in_another_repository("build_id_dirty");
    for info in [
        vcs_info(",\n    \"dirty\": true"),
        vcs_info("").replace(COMMIT, "main"),
        "{}".to_string(),
    ] {
        std::fs::write(copy.join(".cargo_vcs_info.json"), &info).unwrap();
        assert_eq!(source(&copy), Source::Package(None), "{info}");
    }
}

/// Given a bare copy inside another repository; when asked; then it does not name that repository's commit.
#[test]
fn a_copy_in_another_repository_names_none() {
    let copy = copy_in_another_repository("build_id_foreign");
    assert_eq!(source(&copy), Source::Unknown);
}
