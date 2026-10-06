//! Helpers shared by the rumi-thermal acceptance tests (#99): reading a run's JSON files.
//!
//! oracle: spec ADR-0010, the JSON files a run writes (`agent_docs/adr/0010-provenance.md`).

use std::path::Path;

use serde_json::Value;

/// The JSON at `path`; panics naming the file on a read or parse error.
pub fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
