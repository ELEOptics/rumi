//! Command-line surface of `rumi` that needs no tool run.
//! oracle: spec E8-01 (the CLI's usage line) and review M1 round 1, finding 10

use std::process::Command;

/// Given no arguments; when `rumi` runs; then it exits 2 and stderr is `error: usage: rumi <tool> ...`, with
/// `usage:` appearing once.
#[test]
fn usage_says_usage_once() {
    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .output()
        .expect("run rumi");
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("error: usage: rumi <tool>"),
        "stderr was {err:?}"
    );
    assert_eq!(err.matches("usage:").count(), 1, "stderr was {err:?}");
}
