# Plan #3458: joint_wall's tests share one mesh per element order

Status: done 2026-12-25
Branch: `plan/3458-joint-wall-run-dir` PR: #3459 Depends on: none Roadmap: `agent_docs/roadmap.md`, row BA
Course check: none — one milestone of one item. Switch signal: `joint_wall` fails once more on a missing file in its run directory after the item lands

## Problem

The full gate, and so every push, goes red at random with no code change, until someone reruns it (#3455). The tests
in `crates/rumi-fem/tests/joint_wall.rs` run in parallel, and each call of their mesh helper deletes a directory that
another test's Gmsh may be writing to: `FileNotFoundError: 'names.json'`.

## Ground truth

- `two_slab(order)` (`joint_wall.rs`) runs `remove_dir_all` on `joint-wall-<order>`, then Gmsh. Five tests call it: three with
  `Linear`, two with `Quadratic`.
- `triplet_mesh` (`crates/rumi-mesh-gmsh/tests/triplet.rs:43`) already solves this: a `OnceLock` around the clearing and the Gmsh run.
- The full gate runs `cargo test --workspace`: one process per test binary, so a `static` covers every test in the file.
- Reproduced on bfe3c104 (`agent_docs/roadmap-history.md`, `### BA`): two tests of one order started 0.05 to 0.4 s apart failed
  at 8 of 21 offsets, a pair on different directories at none.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A run of `joint_wall`'s tests clears and meshes each order's directory once, so none can delete another's files | given one test process / when `two_slab` is called twice for each order, both results kept alive / then both calls give the same mesh in memory (`nodes.as_ptr()` equal), and `tet_mids` is empty for `Linear` only | spec `agent_docs/roadmap.md` row BA, exit criterion ("one mesh per order behind a `OnceLock`") | `crates/rumi-fem/tests/joint_wall.rs::two_slab_is_meshed_once_per_order` |

## Non-goals

- A directory per test, #3455's own proposal: it also ends the clash, but keeps five Gmsh runs where two do.
- A shared helper or a lint for run directories across crates: this is the only file with the clash (`roadmap-history.md`, `### BA`).
- `two_slab` in `crates/rumi-mesh-gmsh/tests/interface_split.rs`: same shape, one calling test, so it is safe. The quirks entry warns its next author.
- Two processes of this binary running at once on one target directory: they would still share it. The gate never does that.
- Any change to `rumi-fem`'s sources (row AX's ground, plan #3390) or to an assertion or tolerance.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3455 | absorb | the work item, reused |
| #1503 | related | duplicated Gmsh setup in `record.rs`, no shared directory |

## Constraints and assumptions

- `ElementOrder` is `#[non_exhaustive]`, so the match on it needs a `_` arm; it panics naming the order.
- `two_slab` then returns `&'static VolumeMesh`, so its callers pass `mesh`, not `&mesh` (clippy's `needless_borrow` is denied).
  These are `let` and argument lines, not assertions, so `scripts/check-immutable.sh` stays quiet.
- `get_or_init`, not `LazyLock`: a failed Gmsh run leaves the cell empty, so each test reports its own error.
- Independent of plan #3390 (row AX): no shared file but `agent_docs/roadmap.md`, a row edit each.

## Decisions

None. No ADR, no core change, no new dependency.

## Milestones

### M1: One mesh per order ✅ done 2026-12-25 GitHub: `P3458 M1: One mesh per order`

Demo: `cargo test -p rumi-fem --test joint_wall` (with the Gmsh venv on `PATH`) passes with the new test in the list; against the old
helper the new test, run alone, fails on its `nodes.as_ptr()` assertion (output on #3455). Then the full `scripts/check.sh` is green. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3455 reuse | `two_slab` meshes each order once per process and returns the shared mesh; `11-quirks.md` records the trap in one dated entry at its end: `rumi-jobs` allows concurrent runs in one root, the caller's `remove_dir_all` is what breaks them, so a helper that clears a fixed directory needs a `OnceLock` or a name per caller (`interface_split.rs`'s has one caller today) | one `static OnceLock<VolumeMesh>` per order inside `two_slab`, as `triplet_mesh`, because the clearing then happens once and five Gmsh runs become two; considered a directory per test (#3455), which keeps all five runs and relies on no name being repeated; considered dropping the clear (`rumi-jobs` publishes a run atomically), which still starts up to five runs per new build and leaves a rename race in `publish` over an older build's run | `crates/rumi-fem/tests/joint_wall.rs`, `agent_docs/knowledge/11-quirks.md` | `joint_wall.rs::two_slab_is_meshed_once_per_order`, with its own comment `oracle: spec agent_docs/roadmap.md row BA`. Red first against the old helper, alone, so the clash itself cannot fail it: `cargo test -p rumi-fem --test joint_wall two_slab_is_meshed_once_per_order` fails on the `nodes.as_ptr()` assertion | none |

The acceptance test is written and passed in this one item, never committed skipped: the milestone's first item is also its last.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The clash has a second cause | the gate still goes red at random | the course check line's switch signal; reopen #3455 with the output |

## Change log

- 2026-12-25 headless: planned from row BA, one milestone of one item; #3455 absorbed, #1503 left open (row: Choose, add or reorder rows).
- 2026-12-25 headless: O1's oracle is the row's own exit criterion, so no new oracle (row: Choose, add or reorder rows).
- 2026-12-25 critique on opus (You've hit your Fable limit · resets Dec 29 at 3pm (America/Phoenix)): findings 1 to 5 applied (the red run is filtered to the new test, the dropped-clear alternative, the quirks entry's cause, the shared roadmap file, the test's oracle comment). Finding 6, a second call from another thread, rejected: it guards only a per-thread cache nobody proposes.
- 2026-12-25 headless: plan approved, O1's test and oracle with it; no contested Approach cell (row: Choose, add or reorder rows).
- 2026-12-25 headless: #3455 done (785ae3d9); full `scripts/check.sh` green on the pushed head.
- 2026-12-25 review M1 round 1: 0 blocking, nothing filed or pulled in.
- 2026-12-25 headless: M1 accepted, its acceptance test has a machine oracle and no `proposed` ADR is exercised (row: milestone acceptance within the plan).
- 2026-12-25 headless: caught up with `origin/main` (catchup.sh: clean merge, d4211dd2); `scripts/push.sh` runs the full gate on the merge and this commit together, and pushes neither if it is red.
- 2026-12-25 headless: `CLAUDE.md` commands re-verified after the catch-up: `rumi tools` lists the tools; the `rumi-mcp-mesh`, `-thermal` and `-structural` bins exist; `core.hooksPath` is `.githooks`; cargo-deny 0.20.2, `uvx`, the Gmsh venv and the CalculiX `ccx` are present; the named scripts exist.
- 2026-12-25 headless: Status done; roadmap row BA marked done.
- 2026-12-25 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
