# Plan #2913: In-house failures have a kind

Status: done 2026-12-04
Branch: `plan/2913-inhouse-failure-kind` PR: #2918 Depends on: none Roadmap: `agent_docs/roadmap.md`, row AN
Course check: none — one milestone. Switch signal: M1's review finds one or more of the ten in-house tags is a postcondition of rumi's own code (`boundary` is the candidate) or an input fault no smaller `size_mm` affects (`inhouse`), and so should not read as `invalid_mesh`

## Problem

An agent that meshes with `mesher: inhouse` and hits a mesher failure gets `internal`, the kind spec E8-01
keeps for panics and failures with no row, whose fix is "report it". Spike #2799 met it on `triplet.step` at
`size_mm` 5 (#2816): `mesh-tet: 4 interior faces are not locally Delaunay` reached the agent as `internal`
because `core_error`'s `_ => "internal"` (`crates/rumi-mcp/src/tools.rs:374`) also catches the ten in-house
`Failed` tags: `mesh-tet`, `mesh-surf {edge, face, gap, params, surface check, tag}`, `mesh-inhouse overlay`,
`inhouse` and `boundary`. (The long `rumi_mesh_surf::mesh: …` tags are `NotImplemented` and already
`not_implemented`.) The agent should get `invalid_mesh` with a fix it can act on: a smaller `size_mm`, or
`mesher: gmsh`.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Every in-house mesher `Failed` with no kind of its own is `invalid_mesh`, on both tools that mesh in-house (`mesh`, `thermal_steady`, through the one helper `inhouse_mesh`); the in-house errors with a kind keep it | Given `Error::Failed` with `what` `mesh-tet`, each `mesh-surf` tag (`edge`, `face`, `gap`, `params`, `surface check`, `tag`), `mesh-inhouse overlay`, `inhouse`, `boundary` and a synthetic unlisted tag (`mesh-surf not-yet-written`); when the in-house mapping maps each; then the kind is `invalid_mesh`, never `internal`, and `detail` is the error's text. Given `Failed` `io`, `run`, `sidecar`, `step`, `invalid mesh` and `NotImplemented { what: "rumi_mesh_surf::mesh: slit loop or trim" }`; then `io`, `io`, `invalid_request`, `invalid_request`, `invalid_mesh`, `not_implemented`, as today | spec E8-01, Error kinds (the `invalid_mesh` row as amended by item 2, the other rows unchanged); roadmap row AN | `rumi-mcp` `tools::tests::inhouse_mesher_failures_are_invalid_mesh` |
| O2 | The guide tells the agent what to do about `invalid_mesh` under `mesher: inhouse` | Given `docs/agent-guide.md`; when its `## Errors` row for `invalid_mesh` is read; then its Fix names `mesher: inhouse`, a smaller `size_mm` and `mesher: gmsh` | roadmap row AN (exit criterion: "a smaller `size_mm`, or `mesher: gmsh`") | `rumi-cli` `contract::guide_gives_inhouse_invalid_mesh_fix` |

Spec E8-01's `invalid_mesh` row naming the in-house sources (the exit criterion's middle clause) is item 2,
O1's oracle, shown by the demo's diff. No cargo test reads `agent_docs/` (`DOCS_RE`, `scripts/workflow.env:4-6`:
a spec-only commit skips cargo), so a test on the spec would go unchecked by the docs-only gate.

## Non-goals

- `triplet.step` meshing in-house at `size_mm` 5 (#2816's first defect): cut by the row's review (findings 1, 5, 7); re-measured on AI's surface after plan #2664 merges, then a spike, before any fix row.
- A new E8-01 kind (say `mesh_failed`), or `inhouse` as `invalid_request`: a new kind or another row's sources is the user's (kill row AN); `inhouse` ("no solid", "no shell") is not reachable from a file today (a STEP with no solid is refused earlier as `step`).
- A changed kind for any non-in-house path: `core_error` keeps `internal` as its fallback for the gmsh, solve and structural paths.
- `read_run` and `open_mesh` of an in-house run (`inspect`, `structural_static`): they emit only `io`, `run` and `invalid mesh`, all with rows.
- A `tests/fail/` request for the in-house case: `guide_matches_tools` asserts `seen == 3` (an existing assertion), and no committed small fixture fails the in-house mesher; the triplet run is in the demo instead.
- `rumi-jobs` hardening (#2844, #2845, #2903, #2904): the roadmap's runner-up, its own row.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #2816 | related | Its second defect (`internal`) is this plan; it stays open for the first (the triplet at 5 mm), per row AN's note |
| #1830 | related | `NotDelaunay` checks `recovered.mesh`; a `rumi-mesh-tet` defect, not this row |
| #1912 | related | `InvalidSurface` undocumented in `rumi-mesh-tet`; it reaches `rumi-mcp` as `mesh-tet`, so this plan gives it a kind |

## Constraints and assumptions

- Every in-house `TetError` reaches `rumi-mcp` as `Failed { what: "mesh-tet" }` (`tet_error`, `crates/rumi-mesh-inhouse/src/lib.rs:38`), so one tag covers `NotDelaunay` and every other `rumi-mesh-tet` error.
- `rumi_mesh_inhouse::mesh_step` is called in two places, `mesh` (`tools.rs:395`) and `thermal_steady` (`tools.rs:626`), each building its own `rumi_mesh_inhouse::Spec`; item 1 makes both call one helper. `thermal_steady`'s solve error (`tools.rs:638`) keeps `core_error`.
- `mesh_step` passes no upstream (`crates/rumi-mesh-inhouse/src/lib.rs:391`), so `stale run` cannot come from it.
- No file of plan #2664's (AI) is touched: `tools.rs`, `contract.rs`, spec E8-01 and the guide only.

## Decisions

- ADRs relied on: ADR-0012 (an approved spec changes before the code that rests on it), ADR-0011 (skip guards name their issue).
- Core changes, approved with the plan (`workflow.md`, Plans: listed core changes are approved with the plan; this listing is the "by CR" the row names): `agent_docs/specs/E8-01-mcp-tools.md`, the `invalid_mesh` row of Error kinds: When gains "or the in-house mesher fails (`mesh`, `thermal_steady` under `mesher: inhouse`)"; Core source gains "`Error::Failed` `mesh-tet`, `mesh-surf …`, `mesh-inhouse overlay`, `inhouse`, `boundary` and any other in-house `Failed` with no row above". No kind added, removed or renamed. `rumi-mcp`'s public API keeps its shape; these failures move from `internal` to `invalid_mesh`.

## Milestones

### M1: in-house mesher failures are `invalid_mesh` ✅ done 2026-12-04 GitHub: `P2913 M1: In-house failures are invalid_mesh`

Demo: `cargo test -p rumi-mcp inhouse_mesher_failures_are_invalid_mesh` and `cargo test -p rumi-cli --test contract` pass;
`git diff main -- docs/agent-guide.md agent_docs/specs/E8-01-mcp-tools.md` shows the two amended rows; and, valid
until plan #2664 merges, #2816's reproduction: `rumi mesh req.json --runs <tmp>` on a copy of `fixtures/step/triplet.step`
without its `triplet.faces.json`, `{"step_path": …, "size_mm": 5, "mesher": "inhouse"}`, exits 1 with
`error: invalid_mesh: mesh-tet: 4 interior faces are not locally Delaunay` (today `error: internal: …`). Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2914 | O1, O2 acceptance tests, skipped; the helper `inhouse_mesh(step, &spec, runs_root) -> Result<(Run, VolumeMesh), ToolError>` builds `rumi_mesh_inhouse::Spec`, calls `mesh_step` and maps its error through `inhouse_mesh_error` (today `core_error`, behaviour unchanged); `mesh` and `thermal_steady` both call it | one helper because it puts `mesh_step` once in `tools.rs`, so the mapping cannot miss a call site, and removes the duplicated `Spec` block (`tools.rs:391-394`, `:621-624`); considered a bare `inhouse_mesh_error` called at each site, ruled out since no test would see a site left on `core_error`. Skipped tests: forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-cli/tests/contract.rs` | the two acceptance tests, each `#[ignore = "#<this issue>: …"]`; the existing `inhouse_*` tests in `tools::tests` stay green | |
| #2915 | Spec E8-01's `invalid_mesh` row names the in-house sources (the core change in Decisions) | the row's When and Core source cells grow, no new row, because a new kind is the user's (kill row AN); considered amending only Core source, ruled out since When ("fails a `rumi-validate` check") would then be false for `mesh-tet` | `agent_docs/specs/E8-01-mcp-tools.md` | none of its own (docs-only path, `DOCS_RE`); O1's oracle | #2914 |
| #2916 | `core_error`'s `Failed` match becomes `fn failed_kind(what, detail) -> Option<&'static str>`; `core_error` falls back to `internal`, `inhouse_mesh_error` to `invalid_mesh`. The guide's `invalid_mesh` row: Meaning adds "or the in-house mesher fails"; Fix adds "under `mesher: inhouse`, try a smaller `size_mm`; if it still fails, `mesher: gmsh`, and report the `detail`". User-visible: `rumi mesh req.json --runs runs` (in-house, a mesher failure) prints `error: invalid_mesh: mesh-tet: …` and exits 1, where it printed `error: internal: …` | split the match because each fallback is then chosen by its caller, not by rewriting the output string `"internal"` (a listed tag that means `internal` would be rewritten too), and a list of in-house tags would miss the next one (the row: "any the match does not list"; AI is changing `rumi-mesh-surf` now); considered an allow-list of the ten tags, ruled out by that. The guide in the same item because it owns the agent-facing fix (`workflow.md`, Docs) and an agent reads the row for its kind; considered a later item, ruled out since the guide's `internal` row would say "report it" in between | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` | new `tools::tests::inhouse_mesh_error_falls_back_to_invalid_mesh` (one unlisted tag and `mesh-tet` to `invalid_mesh`, `io` kept; red before), and `core_error`'s existing tests green | #2915 |
| #2917 | Unskip O1, O2 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-cli/tests/contract.rs` | the two tests, unignored, green | #2916 |
| #2920 | CR #2919 (review M1 round 1): `failed_kind` inlined into `mapped_error`, `_ => fallback`; no kind changes | inline because `mapped_error` already takes the fallback, so a separate `Option`-returning function has one caller and adds nothing; considered keeping it as the plan named it, ruled out by the review (necessity) | `crates/rumi-mcp/src/tools.rs` | new `tools::tests::core_error_falls_back_to_internal` (the pre-commit hook needs a test; pins the fallback the Non-goals keep), and the existing `inhouse_*` and `core_error` tests green | #2916 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `boundary` (a postcondition of rumi's own recovery, `crates/rumi-mesh-inhouse/src/lib.rs:149`) and `inhouse` (no solid or shell) are not meshes a smaller `size_mm` fixes; as `invalid_mesh` an agent retries instead of reporting | a rumi bug reported later | the guide's Fix ends "`mesher: gmsh`, and report the `detail`"; `detail` keeps the tag; the switch signal |
| Plan #2664 (AI) adds a `rumi-mesh-surf` tag before this merges | none: the in-house fallback is not a list | O1's synthetic unlisted tag |
| AI merges first and changes `tools.rs` | merge conflict | AI's files do not include `tools.rs` (row note); whichever merges second re-runs the gate |

## Change log

- 2026-12-04 headless: planned row AN from its row note and exit criterion; one milestone, four items (row: Choose, add or reorder rows).
- 2026-12-04 headless: approved; no contested Approach cells (row: Choose, add or reorder rows).
- 2026-12-04 headless: #2816, #1830, #1912 related, none absorbed (#2816 stays open per row AN's note) (row: Choose, add or reorder rows).
- 2026-12-04 headless: spec E8-01's `invalid_mesh` row amended as a core change listed in this plan, which stands for the row's "by CR"; no new kind (row: Choose, add or reorder rows).
- 2026-12-04 headless: critic (Fable) applied: item 3 has its own red-first test (the pre-commit hook); the long `rumi_mesh_surf::mesh` tags are `NotImplemented`, out of O1's mapped set; no test on the spec (`DOCS_RE`), O2 folded into O1's oracle; spec item before code; `boundary`/`inhouse` in Risks and the guide's Fix ends "report the `detail`"; one `inhouse_mesh` helper for both call sites; the triplet run in the demo; code and guide merged into one item; `failed_kind` split instead of rewriting `"internal"`; `stale run` case dropped; switch signal made a finding count. Rejected: none (row: Choose, add or reorder rows).
- 2026-12-04 headless: review M1 round 1 blocking finding filed as CR #2919, accepted (a refactor inside M1's Files, every invariant kept); fix item #2920 (row: Split, CR triage, commit order, wave dispatch); kill row AN not met (no change in AI's files, no new kind).
- 2026-12-04 headless: #2920 added `core_error_falls_back_to_internal` because the pre-commit hook refused the refactor without a test (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-04 headless: review M1 round 2: 0 blocking, nothing pulled in; M1 ticked.
- 2026-12-04 headless: M1 accepted: both acceptance tests have machine oracles (spec E8-01, roadmap row AN), no `proposed` ADR exercised (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-04 headless: `CLAUDE.md` commands re-verified on MacMini2: `scripts/setup.sh` (all done), `scripts/check.sh` full (on each push) and `--fast`, `scripts/push.sh`, the Gmsh venv `PATH`, `rumi tools` (lists `mesh`, ...), and the `rumi-mcp-mesh`, `-thermal`, `-structural` binaries exist; main had not moved, so there was no catch-up.
- 2026-12-04 headless: done; roadmap row AN done.
- 2026-12-04 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
