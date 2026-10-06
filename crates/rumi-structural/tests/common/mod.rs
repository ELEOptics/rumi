//! Helpers shared by the rumi-structural acceptance tests (#51): reading a run's JSON files and
//! following its provenance chain.
//!
//! oracle: spec ADR-0010, a run's `manifest.json` and its `upstream` list (`agent_docs/adr/0010-provenance.md`).

use std::path::Path;

use serde_json::Value;

/// The JSON at `path`; panics naming the file on a read or parse error.
pub fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The one upstream run id in a run's `manifest.json`; panics unless there is exactly one.
pub fn upstream_of(manifest: &Value) -> &str {
    let up = manifest["upstream"].as_array().expect("upstream");
    assert_eq!(up.len(), 1, "one upstream run: {up:?}");
    up[0].as_str().expect("upstream id")
}
