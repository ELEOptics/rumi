# rumi (agent entry)

For any AI agent, not only Claude: `AGENTS.md` is a link to this file. Edit this one.

rumi = Rust Unified Multi-physics Implementation (formerly stopkit; crates `rumi-<name>`, ADR-0015).
Rust workspace for the geometry, meshing and thermal-structural side of STOP (structural-thermal-optical
performance) analysis. phos-core (`ELEOptics/phos-core`, formerly aurora) builds the optical side on top
of it; phos wraps both in a GUI (ADR-0017).
Read `agent_docs/agents/workflow.md` before any task. Roadmap: `agent_docs/roadmap.md`.
Plans: `agent_docs/plans/`. Decisions: `agent_docs/adr/`. Architecture and humans: `README.md`.
Before geometry, mesh or solver code, read `CONVENTIONS.md`. Before researching anything, check
`agent_docs/knowledge/` (index in its README) and read the docs your work item links.

## Commands

- Setup: stable Rust, edition 2024. Each plan adds the crates it creates to
  `members` in `Cargo.toml` (`crates/<name>`, package name = directory name).
- Bootstrap a clone: `scripts/setup.sh` once per clone, and again whenever the gate's tools are missing. Idempotent:
  git hooks, the Gmsh venv, CalculiX (via micromamba), cargo-deny, `uv`, and a `.env` check; prints a summary.
  Needs python3, cargo and Homebrew (on Linux: `uv`, `micromamba` and the packages in `CONTRIBUTING.md`). Gmsh and
  CalculiX tests fail, never skip, without it.
- Gmsh `PATH`, for a plain `cargo test` or `rumi` (`scripts/check.sh` sets it itself): `export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"`
  (`tools/oracle-gmsh/README.md`).
- Onshape (`tools/oracle-onshape/mass.py`): `ONSHAPE_ACCESS_KEY` and `ONSHAPE_SECRET_KEY` in the environment or the
  repo-root `.env` (gitignored, mode 600, one per clone; the script refuses if git does not ignore it).
- Tests: `cargo test --workspace`
- Everything CI runs: `scripts/check.sh` (bare-`#[ignore]` check, `scripts/lint-predicates.sh`, `scripts/check-immutable.sh`, `scripts/test-scripts.sh`, licenses, fmt, clippy `-D warnings`, `cargo check --release --workspace --all-targets`, test, rustdoc `-D warnings`, docs site build).
- Release to crates.io: a person, never an agent (`dev_docs/releasing.md`, ADR-0102).
- Run an analysis with `rumi`: `rumi <tool> <request.json> [--runs <dir>]` (`rumi tools` lists them); stdio MCP
  servers `rumi-mcp-mesh`, `rumi-mcp-thermal`, `rumi-mcp-structural`; `docs/agent-guide.md`.
- Fast gate, per work item and before each `farm push` (which runs no check): `scripts/check.sh --fast` (the
  uncommitted change and the commits not yet on the upstream: the touched crates, their reverse dependents in the workspace and the crates naming a changed
  `fixtures/<dir>`, and the touched crates' docs with warnings denied; `scripts/fast-plan.sh` picks them; a root
  manifest, the toolchain, cargo's config or `scripts/` tests the whole workspace). The full gate runs at each row's
  end, and `scripts/push.sh` still runs it before its push; a PR is not marked ready until its head has passed one (the user, 2026-12-09)
- Docs-only gate: with a clean tree, when the commits not yet on the upstream change only `DOCS_RE` paths
  (`scripts/workflow.env`: Markdown under `agent_docs/` and `dev_docs/`), `scripts/check.sh`, and so `scripts/push.sh`,
  runs the checks before `cargo fmt` and the docs site build, then stops (`scripts/docs-only.sh` decides). A pushed
  head runs in full; `scripts/check.sh --full` runs everything whatever the diff.

Keep this section to commands. No counts or dated measurements: they rot.

## Workflow

Parallel waves: max 2

Director: on MacMini2 MacMini1

On top of `agent_docs/agents/workflow.md`:

- `ci.yml` runs `scripts/check.sh` on every pull request once the repository is public; its job is skipped while
  it is private, to use no runner minutes (human, 2026-12-26). Until then, wherever `workflow.md` says
  "CI green", read: full `scripts/check.sh` green locally, run by the orchestrator before each push.
- Roadmap backlog ids (`E4-06`) are stable names; cite them in issues, specs and ADRs.
- `[SPEC]` backlog item: a spec work item writes `agent_docs/specs/<id>-<slug>.md` from its template
  first; the human approves it on the issue; the implementing items run `After` it (ADR-0012).
- `[ADR]` backlog item: the ADR is drafted `proposed` and decided before the code that rests on it.
- `[HUMAN]` backlog item: needs the human (Onshape exports, decisions); the planner says what and when.
- Capture learning in the same work item: anything a future agent would otherwise rediscover (a crate
  quirk, a degenerate case, a paper's unstated assumption) goes in `agent_docs/knowledge/`
  (quirks: `11-quirks.md`, append-only). Each crate has a `README.md` (purpose, key types, how to test);
  update it in the item that changes them.

## Invariants

- **Clean room.** Never read, fetch, vendor or paraphrase GPL, AGPL or LGPL source (Gmsh, TetGen,
  CalculiX, Code_Aster, OpenCASCADE source, Netgen, deal.II, FEniCS). Permissive sources are allowed:
  openNURBS (MIT), truck (Apache-2.0), foxtrot (MIT OR Apache-2.0), ruststep (Apache-2.0), MFEM (BSD-3), papers,
  textbooks. Stuck and want to "see how X does it"? Stop and ask the human (ADR-0002). A file ported from
  permissive code keeps the original copyright and license notice in its header (ADR-0013). A port or binding
  of a restrictively licensed program counts as that program (weka and tritet are Triangle; ADR-0016).
- **Subprocess boundary.** OCCT (inside Gmsh's `occ` kernel), Gmsh and CalculiX run only as separate processes exchanging files
  (`tools/oracle-gmsh`, `tools/oracle-calculix`). Never a link dependency.
- **Tests are immutable.** Add tests freely. Changing an existing assertion, tolerance or expected value
  needs an ADR and the human's `tests-changed-approved` label on the PR. Every `#[ignore]` states why and
  names the issue that removes it: `#[ignore = "#<issue>: why"]`. A bare `#[ignore]` fails (ADR-0011).
- **Exact predicates.** Every topological decision (orientation, in-sphere, in-circle, intersection side)
  goes through `rumi-predicates`. No raw `f64` comparisons for these (ADR-0007).
- **Tolerances live in one place:** `rumi-core::tolerance`. Each constant has a unit, a kind (distance /
  angle / parametric) and a justification comment. No inline epsilons, in code or tests.
- **Units and types at boundaries.** No bare `f64` in a public signature; use `rumi-core` newtypes (ADR-0009).
- **No fake numbers.** Unimplemented paths return `Error::NotImplemented`. Never stub a solver to return
  plausible output. Never report a benchmark you did not run.
- **Provenance.** Every tool that produces a result writes it through `rumi-jobs` (ADR-0010).
- **rumi knows no optics and depends on no ELEO crate.** phos-core and phos depend on rumi, never the reverse.
  Output ends at fields (temperature, displacement, element and nodal stress) on tagged faces and elements (ADR-0014).
- **Dependencies point downward** (layer diagram in `README.md`). No data crate depends on `rumi-validate`
  except in `dev-dependencies`. Debug builds run the `rumi-validate` checkers after every mutating operation.
- **Conventions** (full text `CONVENTIONS.md`): right-handed frames, outward face normals; mm, K, rad, Pa
  internally; surface parameter domain is the knot range, not [0,1]; optical axis +Z; VTK node ordering;
  mesh face tags are `rumi-brep` face tags, never renumbered.

## Core (change request required, see agent_docs/agents/workflow.md)

`agent_docs/adr/`, this file, `CONVENTIONS.md`, `Cargo.toml` (`[workspace.dependencies]`), approved specs
in `agent_docs/specs/`, `rumi-core` units, tolerance and error types, `rumi-predicates`' public API, the
oracle protocols (`agent_docs/oracles/`, `tools/oracle-*/`), `.github/workflows/`, `scripts/`,
`.githooks/`, and every public API phos-core or phos consumes (a breaking change needs a follow-up in that repo).

## Gotchas

- Verify every crate version and API before use; do not guess (`agent_docs/knowledge/05-ai-failure-modes.md` #8).
- Tooling slowed you down? Append to `~/code/papercuts.md` (date · symptom · fix · rumi).
