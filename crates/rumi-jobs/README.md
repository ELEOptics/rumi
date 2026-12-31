# rumi-jobs

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Every tool result lives in an immutable run directory keyed by the hash of its inputs, with a provenance
manifest (ADR-0010), run reuse (spec E2-04) and an in-process job table.

## Key types
- `Run::create(root, tool, tool_version, inputs, upstream)`: makes `root/<id>` and writes `manifest.json`.
  The id is the hex SHA-256 of the tool, version, input names and hashes, and upstream ids.
- `Run::start(root, tool, tool_version, inputs, upstream)`: a hit (`hit` true) is a complete run of this
  build whose `outputs` still hash as listed, returned untouched. A miss has `dir` a temporary
  `<id>.tmp-<pid>-<n>` beside `root/<id>`; write the files there, then call `Run::finish`.
  It never reuses an existing temporary directory. It hashes each upstream's listed files on disk:
  one that differs from that upstream's own manifest is `StartError::Stale(Stale)`; the hashes
  read become `upstream_outputs`, and a hit needs them still to hash as recorded, with no output added.
- `check_upstream(root, &run)`: re-hashes the files `run.manifest.upstream_outputs` records and returns
  `Stale { upstream, file }` for the first that differs or is missing, or that the upstream lists now and did not then.
- `Run::finish(self)`: hashes every file into `outputs`, writes `manifest.json` last, then renames the
  directory to `root/<id>` (a run of another build is renamed aside and removed; a complete run of this
  build already there wins and this copy is dropped). An unfinished run is never visible. A failed `finish` removes its temporary directory; if the second rename fails, the run renamed aside goes back to `root/<id>`, or is removed when that fails too (for example a complete run is already there).
- `build()`: the build identity baked by `build.rs`, from git in a rumi checkout and from `.cargo_vcs_info.json` in a
  package from crates.io (`src/build_id.rs`, ADR-0102); `None` means no run is ever a hit.
- `Run::open(root, id)`: reads a run back.
- `Manifest`: `tool`, `version`, `git_commit`, `inputs` (name to SHA-256), `upstream` (run ids),
  `timestamp_unix_s`, `build`, `outputs` (relative path to SHA-256; empty is incomplete),
  `upstream_outputs`; the last three are `serde(default)`.
- `RunId`: the id; `as_str()` is the directory name.
- `JobTable`: the in-process job table. `submit`, `status`, `result`, `cancel`, `wait`. Clones share jobs. `JobTable::at_most(n)` runs
  at most `n` jobs at once; the others wait in their order, and `waiting` says whether a `Running` job does. `submit_stoppable` gives the job a `Stopper`, which it tells what stops it (`on_cancel`) or that nothing
  does (`cannot_stop`); `runs_on` says whether a cancelled job still runs, as one of plain `submit` does until it ends.
- `spawn(&mut Command)`: `Command::spawn`, one at a time in the process. Every process that rumi starts goes through it, because on macOS one
  started at the same moment as another can get the other's pipe and hold it open.
- `tag_unfinished(tag)`: ends the names of this process's unfinished run folders with `-<tag>`, for a process that another starts and cleans up after.
- `JobId`: `job-<n>-<16 hex>`; `as_str()`, and `parse` for an id a client sent back.
- `JobStatus`: `Running`, `Done(RunId)`, `Failed(JobFailure)`, `Cancelled`.
- `JobError`: why `result` has no run id (`NotFound`, `Running`, `Failed`, `Cancelled`).
- `JobFailure`: `kind` (stable error kind) and `detail` (free text).

## Test
`cargo test -p rumi-jobs`
