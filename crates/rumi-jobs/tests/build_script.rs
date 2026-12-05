//! The build script's own output (plan #2794, #2838).

use std::path::Path;

/// oracle: property (Cargo treats a missing `rerun-if-changed` path as always stale, so every watched path must exist).
#[test]
fn every_watched_path_exists() {
    let output = Path::new(env!("OUT_DIR")).parent().unwrap().join("output");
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
