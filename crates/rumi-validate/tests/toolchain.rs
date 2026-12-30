//! O1 of plan #1036: in a rumi clone, `rustc` and `cargo clippy` are the release `rust-toolchain.toml` pins,
//! whatever the machine's default stable.
//!
//! oracle: spec rust-toolchain.toml (its channel; the release is the user's, #1027)

use std::path::PathBuf;
use std::process::Command;

/// The `channel` value of `rust-toolchain.toml` at the workspace root (a line match, no TOML dependency).
fn pinned_channel() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../rust-toolchain.toml");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    channel_in(&text).unwrap_or_else(|| panic!("no `channel` line in {}", path.display()))
}

/// The `channel` value in the text of a `rust-toolchain.toml`.
fn channel_in(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        // A TOML comment runs from `#` to the end of the line; a channel never contains `#`.
        let value = value.split_once('#').map_or(value, |(v, _)| v);
        (key.trim() == "channel").then(|| value.trim().trim_matches(['"', '\'']).to_string())
    })
}

/// The first line of a command's stdout.
fn version_line(program: &str, args: &[&str]) -> String {
    let out = Command::new(program)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("cannot run {program}: {e}"));
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string()
}

/// The `(<hash> <date>)` of a version line, as (hash, date).
fn build_of(line: &str) -> Option<(String, String)> {
    let inner = line.split_once('(')?.1.split_once(')')?.0;
    let (hash, date) = inner.split_once(' ')?;
    Some((hash.to_string(), date.to_string()))
}

#[test]
fn rustc_and_clippy_are_the_pinned_release() {
    let channel = pinned_channel();
    let rustc = version_line("rustc", &["--version"]);
    let clippy = version_line("cargo", &["clippy", "--version"]);
    let report = format!("pinned channel: {channel}\n  rustc:  {rustc}\n  clippy: {clippy}");

    assert!(
        rustc.starts_with(&format!("rustc {channel} ")),
        "rustc is not the pinned release\n  {report}"
    );
    let (Some((rh, rd)), Some((ch, cd))) = (build_of(&rustc), build_of(&clippy)) else {
        panic!("no `(<hash> <date>)` in a version line\n  {report}");
    };
    assert!(
        rd == cd && (rh.starts_with(&ch) || ch.starts_with(&rh)),
        "clippy is not the same build as rustc\n  {report}"
    );
}

#[test]
fn channel_ignores_a_trailing_comment() {
    let text = "[toolchain]\nchannel = \"1.99.1\" # note\n";
    assert_eq!(channel_in(text).as_deref(), Some("1.99.1"));
}

#[test]
fn channel_reads_a_literal_string() {
    let text = "[toolchain]\nchannel = '1.99.1'\n";
    assert_eq!(channel_in(text).as_deref(), Some("1.99.1"));
}
