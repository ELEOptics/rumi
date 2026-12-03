# rumi-jobs

Every tool result lives in an immutable run directory keyed by the hash of its inputs, with a provenance
manifest (ADR-0010). This is the walking-skeleton subset plus an in-process job table; cache hits and a
schemars manifest are E2-04.

## Key types
- `Run::create(root, tool, tool_version, inputs, upstream)`: makes `root/<id>` and writes `manifest.json`.
  The id is the hex SHA-256 of the tool, version, input names and hashes, and upstream ids.
- `Run::open(root, id)`: reads a run back.
- `Manifest`: `tool`, `version`, `git_commit`, `inputs` (name to SHA-256), `upstream` (run ids),
  `timestamp_unix_s`.
- `RunId`: the id; `as_str()` is the directory name.
- `JobTable`: the in-process job table. `submit`, `status`, `result`, `cancel`, `wait`. Clones share jobs.
- `JobId`: `job-<n>-<16 hex>`; `as_str()`, and `parse` for an id a client sent back.
- `JobStatus`: `Running`, `Done(RunId)`, `Failed(JobFailure)`, `Cancelled`.
- `JobError`: why `result` has no run id (`NotFound`, `Running`, `Failed`, `Cancelled`).
- `JobFailure`: `kind` (stable error kind) and `detail` (free text).

## Test
`cargo test -p rumi-jobs`
