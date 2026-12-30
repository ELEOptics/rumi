# E2-04 (#2797): Run reuse, build identity and the upstream check

- Status: approved 2026-12-03 (plan #2794; by the user on #2817, ADR-0012)
  Amended by ADR-0100 (2026-12-26; the user's "Repair them"): an upstream that was made again with an output more counts as changed, for a
  hit and for `check_upstream`. A mesh run that repairs its mesh writes one, `mesh_notes.json`, beside a `mesh.msh` with the same bytes.
- Source: ADR-0010 ("cache hits skip recomputation"); the roadmap's row AM; no paper. The dirty-tree rule is the
  user's answer on #2795 (`diff`), stated here as the plan's change log words it.
- Crate: `rumi-jobs`. Public entry points (additive; `Run::create` keeps its signature and behaviour):
  `Run::start(root: &Path, tool: &str, tool_version: &str, inputs: &[(&str, &[u8])], upstream: &[RunId]) -> Result<Run, StartError>`,
  `Run::finish(self) -> io::Result<Run>`, `Run::hit: bool`, `rumi_jobs::check_upstream(root: &Path, run: &Run) -> Result<(), Stale>`,
  `rumi_jobs::build() -> Option<&'static str>`. `Manifest` gains `build`, `outputs`, `upstream_outputs`.

## Purpose
A repeated tool call of the same build reuses its run and never rewrites it, and a run records the output hashes
of each upstream run as it read them, so a downstream run whose upstream was rewritten since is refused, not
silently wrong. The run id is unchanged (ADR-0010: a hash of tool, version, inputs and upstream ids, "same id,
anywhere"); the build is a condition of a hit, not part of the key.

## Inputs and preconditions
- `root`, `tool`, `tool_version`, `inputs`, `upstream` as `Run::create` takes them. Each `upstream` run exists
  under `root` and its `manifest.json` parses (`io::ErrorKind::NotFound` / `InvalidData` otherwise, as `Run::open`).
- A tool using `Run::start` writes its files only into `run.dir` when `run.hit` is false, and calls `finish` last.
  `run.dir` on a miss is a temporary directory (Algorithm, 3), not `<root>/<id>`.
- No tolerance is used; hashes are exact (SHA-256, lowercase hex).
- Not a geometry or mesh item: no `rumi-validate` checker applies.

### The build
`rumi_jobs::build()` is a string baked at compile time by `crates/rumi-jobs/build.rs` into `RUMI_BUILD`, or `None`.
- The path set is `crates/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (repo-relative). Docs, plans, specs,
  `scripts/` and `tools/` are outside it and change no build.
- Clean: the tree of the path set equals HEAD's. The build is `git rev-parse HEAD`, 40 hex.
- Dirty: the build is `<HEAD>-dirty-<h>`, `h` the first 12 hex of the hash below. A dirty build hits only runs
  made from the same uncommitted source, and never a clean build's run (nor a clean run a dirty build's).
- The hash: with `GIT_INDEX_FILE` set to a temporary file, `git read-tree HEAD`, `git add -A -- <path set>`,
  `git write-tree`. The tree differs from `git rev-parse HEAD^{tree}` iff the path set differs from HEAD (a tracked
  edit, a deletion or an untracked new file). `git diff HEAD` alone would miss an untracked file a worker has not
  committed. Ignored files (`target/`) are not added.
- No `.git`, or `git` fails: `build()` is `None`, and no run of this process is ever a hit (and `Manifest.build` is
  `null`). `Manifest.git_commit` stays beside it as provenance, unchanged.
- The build script reruns on any edit of the path set (`cargo:rerun-if-changed` on each entry, recursive) and on
  HEAD moving (`cargo:rerun-if-changed` on `git rev-parse --git-path logs/HEAD` and on `packed-refs`, resolved with
  `git rev-parse --git-path` so a worktree finds its own), so the baked build is never older than the source it was
  compiled from.

## Outputs and postconditions
`Manifest` (`manifest.json`), new fields each `#[serde(default)]`, so a manifest from before this spec parses:
- `build: Option<String>`: `rumi_jobs::build()` when the run was finished.
- `outputs: BTreeMap<String, String>`: every regular file under the run directory except `manifest.json`,
  keyed by its path relative to the run directory with `/` separators, to its hex SHA-256. Empty for a run made by
  `Run::create`, and for a manifest from before this spec: such a run is **incomplete**.
- `upstream_outputs: BTreeMap<String, BTreeMap<String, String>>`: for each upstream run id, that upstream's
  `outputs` as `start` hashed them on disk. An upstream that lists no outputs records an empty map and is not
  checked.

`Run` gains `hit: bool`. `Run::create` returns `hit: false` and writes no `build`, `outputs` or
`upstream_outputs` (it lists no outputs, so it is never a hit, and a run it made is rebuilt by `start`).

### The hit rule
`Run::start` returns `hit: true` iff all hold, for `<root>/<id>`:
1. its `manifest.json` parses and `outputs` is non-empty (a complete run);
2. `build()` is `Some` and equals the manifest's `build`;
3. every file in `outputs` exists and hashes as listed (a changed or missing file is a miss; extra files are not
   looked at: the listing is what the run claims);
4. every upstream's `outputs` hash on disk as `upstream_outputs` records, and its manifest lists no output that is not recorded there.
A hit returns the existing run unchanged: `start` writes, renames and deletes nothing, so the directory's bytes and
mtimes are the same before and after. Any other state is a miss.

### Errors
- `StartError::Stale(Stale)`: an upstream's files on disk do not hash as that upstream's own manifest lists
  (checked before the hit rule, on a miss as well). The caller must not build on it.
- `StartError::Io(io::Error)`.
- `Stale { upstream: RunId, file: String }`: the first mismatch in id then file order, a missing file included.
  `check_upstream(root, &run)` re-hashes the files each `run.manifest.upstream_outputs` entry records and returns
  `Stale` on the first that differs or is missing (so a downstream is stale even when its upstream was rebuilt
  consistently with other bytes), or else on the first that the upstream's manifest lists and the entry does not.
  An entry with no files passes.
  Display: `run <id>: <file> changed since it was read` (`<id>` the upstream's), since `Stale` carries no tool. A
  caller prefixes the run it was opening and the upstream's tool, which it reads from the upstream run's manifest
  (`thermal run <id>: mesh run <id>: mesh.msh changed since it was read`; spec E8-01).

## Algorithm
1. Compute the id as `Run::create` does (unchanged).
2. Hash each upstream's `outputs` files on disk; one that differs from that upstream's own manifest is
   `StartError::Stale`. These hashes are `upstream_outputs`.
3. Apply the hit rule. On a hit, return it.
4. On a miss, make a fresh `<root>/<id>.tmp-<pid>-<n>` (`n` a process counter) and return a `Run` with `dir` the
   temporary directory, `id` the run's id, `hit: false`, and the manifest unwritten.
5. `finish`: hash every regular file under `dir` (except `manifest.json`) into `outputs`, write `manifest.json`
   with `build`, `outputs`, `upstream_outputs` last, then publish with `rename` to `<root>/<id>`:
   - nothing there: rename.
   - a complete run of this build is there (a concurrent job won): drop this copy; the winner is returned.
   - any other run is there (another build, incomplete, or pre-AM): `rename` it to `<root>/<id>.old-<pid>-<n>`,
     rename this copy into place, delete the old. Nothing is deleted in place, so a reader of the old run keeps
     its files until it closes them.
     If the second rename fails, rename the old run back to `<root>/<id>`; if that rename fails too (another
     job's run is there, or any other error), delete the old run; then the winner rule applies: a complete run
     of this build at `<root>/<id>` is returned, otherwise `finish` returns the error. No `<id>.old-*` is left.
   `finish` returns the `Run` with `dir` `<root>/<id>`.
6. A run never `finish`ed (a failed tool) leaves `<id>.tmp-*` and is never visible as `<root>/<id>`: a failed or
   `invalid_mesh` miss is rebuilt on the next call. Cleaning leftover `.tmp-*` and `.old-*` is the caller's
   `rm -r` (Out of scope).
Degenerate cases: a manifest that does not parse is a miss, not an error (an unreadable run is rebuilt); a clock
or mtime plays no part (a hit is decided by hashes); two jobs of one id both miss and both build, in their own
temporary directories, and the first rename wins.

## Conventions touched
None. ADR-0010 is built, not amended: its "cache hits skip recomputation" and the manifest it lists (tool version,
git commit, upstream run ids) stay; the manifest gains the fields above.

## Complexity and performance budget
A hit hashes the run's outputs and each upstream's: O(bytes of the files), a few MB for a `bar.step` run, ms. A
miss adds one more hash pass in `finish`. The build script adds under 10 s to an incremental
`cargo test -p rumi-thermal --no-run` after a one-line edit in `rumi-thermal`, and to
`cargo test -p rumi-step --no-run` after a one-line edit in a `crates/rumi-step/tests/*.rs` file (plan #2794,
Assumptions; measured in #2800; over either, a CR).

## Test plan
- Unit: `the_build_names_head_and_marks_a_dirty_tree` (oracle: `git rev-parse HEAD`, `git write-tree` on a
  temporary index); `rumi-jobs` `tests/cache.rs`: `a_finished_run_of_this_build_is_a_hit_and_unchanged`,
  `a_run_of_another_build_is_rebuilt`, `a_run_with_no_outputs_is_rebuilt`, `a_hit_whose_file_changed_is_rebuilt`,
  `an_unfinished_run_is_not_visible`, `a_changed_upstream_output_is_stale`, `a_hit_whose_upstream_changed_is_rebuilt`,
  `an_output_added_to_the_upstream_is_a_change`, `start_on_a_changed_upstream_is_stale`; `rumi-jobs` `src/lib.rs` `tests`:
  `a_failed_second_rename_leaves_no_old_run` (another job publishes a complete run of this build between the two
  renames: `finish` returns that run, no `.old-*`), `a_lone_failed_second_rename_restores_the_old_run` (nothing
  published: `finish` errs, `<id>` holds the earlier run byte for byte, no `.old-*`).
- Property: the run directory's bytes and mtimes are equal before and after a hit.
- Metamorphic: a run built, then `build` edited in its manifest, is rebuilt with the same id.
- Oracle: this spec (the hit rule; `git` for the build).
- Checkers run: none (no mesh produced here); every tool's own checkers run as today.
- Corpus impact: none.
- Probe (plan #2794's course check): a one-line edit under `crates/rumi-thermal`, then `mesh` into a fresh root,
  changes the manifest's `build`.

## Out of scope
Garbage collection of a runs root and a `--no-cache` flag (delete `<runs>/<id>` to recompute); a lock for two
concurrent jobs of one id; the build in the run id; `hit` in the `thermal_steady` and `structural_static` results;
reuse for the oracle runs (`rumi-ccx`'s `calculix`, `rumi-mesh-gmsh`'s `gmsh-step-import`, which keep
`Run::create`); fixing any nondeterminism of the meshers (measured by spike #2799, a difference is an issue);
signing or tamper-proofing a manifest (a hash check detects drift, not forgery).
