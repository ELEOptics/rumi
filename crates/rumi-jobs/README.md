# rumi-jobs

Every tool result lives in an immutable run directory keyed by the hash of its inputs, with a provenance
manifest (ADR-0010). This is the walking-skeleton subset; cache hits, submit/status/result/cancel and a
schemars manifest are E2-04.

## Key types
- `Run::create(root, tool, tool_version, inputs, upstream)`: makes `root/<id>` and writes `manifest.json`.
  The id is the hex SHA-256 of the tool, version, input names and hashes, and upstream ids.
- `Run::open(root, id)`: reads a run back.
- `Manifest`: `tool`, `version`, `git_commit`, `inputs` (name to SHA-256), `upstream` (run ids),
  `timestamp_unix_s`.
- `RunId`: the id; `as_str()` is the directory name.

## Test
`cargo test -p rumi-jobs`
