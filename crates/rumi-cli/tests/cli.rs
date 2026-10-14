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

/// Given an unknown tool and a request file that does not exist; when `rumi` runs; then it exits 1 with
/// `error: invalid_request: unknown tool`, not an io error (spec E8-01 puts `invalid_request` first).
#[test]
fn unknown_tool_before_reading_file() {
    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args(["bogus", "missing.json"])
        .output()
        .expect("run rumi");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("error: invalid_request: unknown tool"),
        "stderr was {err:?}"
    );
}

/// Given an argument that is not UTF-8; when `rumi` runs; then it exits 2 with `error: usage: ...`, not a panic.
#[cfg(unix)]
#[test]
fn non_utf8_argument_is_usage_error() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .arg(OsStr::from_bytes(b"to\xffol"))
        .output()
        .expect("run rumi");
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.starts_with("error: usage: "), "stderr was {err:?}");
    assert!(!err.contains("panicked"), "stderr was {err:?}");
}
