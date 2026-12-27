# rumi-mesh-score

The in-house mesher scored on a corpus (roadmap R11, E4-11; row AZ). Each model is meshed by `rumi_mesh_inhouse`
in a process of its own under a CPU-time limit (`ulimit -t`), so a model that never finishes costs its budget and
no more, and a panic is an outcome. The scoreboard is JSON in a `rumi-jobs` run (`scoreboard.json`, tool `mesh-score`).

**Near the limit, a model's outcome depends on the machine and its load.** Waiting costs a model no CPU time, but a CPU
second does less work on a busy machine, and a different amount on each Mac. So the committed tier's limit is twice the
slowest run measured of a model that must finish (ADR-0098). A model that need not finish can end over budget in one run
and not in the next, which fails no gate.

## Key types

- `Model`: a STEP file (meshed at its bounding box's diagonal times `Options::per_diagonal`), or the thin tube of
  the `own-meshers` follow-up (`Tube { length }`: outer radius 4 mm, bore 2 mm, a `rumi_parts` ring at 2 mm), or a
  surface dump (`Dump(path)`, meshed alone by `rumi_mesh_inhouse::mesh_surface` at `Options::size`, which it needs).
- `from_dump` / `to_dump`: a `SurfaceMesh` in `fixtures/repro/`'s dump format (`n`/`t`/`s` lines, coordinates as
  their bits; `fixtures/README.md`), byte for byte.
- `Options { per_diagonal, cpu, jobs, reference, size, sizes }` (`size`: one fixed mesh size in place of
  `per_diagonal`; `sizes`: a STEP model's own size, by name, from a baseline; `step_size` resolves them: `size`, then
  the model's own, then `per_diagonal` of its diagonal); `wall()` is the wall cap, ten times the CPU budget and a minute.
- `Outcome`, best first (R11's order): `Pass` (every `rumi-validate` check and R6's 15 degree bar),
  `UnderBar`, `Checks(names)`, `OverBudget`, `Refused(kind)`, `Crashed(how)` (a timeout above a refusal: ADR-0084,
  the user's "a refusal is worse than a timeout", 2026-12-17). `kind()` writes it
  (`refused:mesh-surf face`: `rumi-mesh-surf`'s `what` holds a space), `parse` reads it back. `kind_of(&Error)` is a refusal's kind: the error's `what`,
  then the first word of its detail when that word ends in a colon; never its numbers.
- `Entry`: one model's outcome, size, time, `Quality` (nodes, tets, min dihedral, max aspect = 1 / the smallest
  normalised radius ratio) and, with `reference`, Gmsh's mesh at the same size (`Reference`).
- `score(models, options, exe, runs_root)`: each model in a child of `exe` (this crate's binary), `jobs` at a time;
  with `reference`, Gmsh's runs are kept under `runs_root` (nothing goes in the system temp dir).
  `score_here` is one model in this process (the child's work). `write_board` / `read_board`: the run.
- `Baseline` (`{"per_diagonal", "cpu_s", "models": {name: kind}}`, and optionally `"sizes": {name: {"mm", "rule"}}`:
  a model meshed at its own size, set by the rule stated beside it, CR #3319; `Options::sizes`) and `regressions`: a model regresses when its
  outcome is later in R11's order than its baseline's, or it has no entry. A refusal of another kind, or any
  better outcome, is not a regression. Raising a model's baseline to a better outcome adds a check; lowering it
  changes an expected value (ADR-0011: an ADR and the `tests-changed-approved` label).

## Binary

```text
rumi-mesh-score score --runs <dir> [--baseline <file>] [--per-diagonal <r>] [--cpu-s <s>] [--jobs <n>]
                      [--reference] [--tube <length_mm>]... <model.step>...
rumi-mesh-score dump <file.step> <size_mm> <prefix>
```

`score` prints a line per model and the run's directory; exits 1 when a model regressed against `--baseline`, whose
size, own sizes and budget it uses unless given (`--per-diagonal` sets the baseline's own sizes aside too).
`dump` writes each solid's surface at that size (`rumi_mesh_inhouse::solid_surfaces`) as `<prefix>-<k>.txt`.
`one` is the child's command (`step`, `step-at`, `tube`, `dump-at`), ending `alone` or `reference <runs dir>`;
`tools/shrink/` runs it alone.

## Test

`cargo test -p rumi-mesh-score` (Gmsh on `PATH`: `tools/oracle-gmsh/README.md`). `tests/committed.rs` scores the
committed tier (`fixtures/step/nist/`) against `fixtures/step/nist/inhouse.baseline.json`, with Gmsh as reference,
in the gate: about a quarter of an hour on a MacBook Pro, most of it the models that run out of their CPU budget, and
up to 6 GB of memory. `tests/regression.rs` seeds regressions; `tests/budget.rs` checks the CPU limit; `tests/stall.rs` scores nist
ftc_09 alone under the baseline's size over the diagonal (not ftc_09's own) and budget and checks it is not killed over
budget (`improve`'s stall end test, CR #3299, is proved by `rumi-mesh-inhouse`'s `tests/stall_rule.rs`);
`tests/merging.rs` scores nist ctc_01 rd without the tier's budget and checks that taking nodes out lifts its worst angle (CR #3486);
`tests/sized.rs` checks a baseline's own sizes (read, refused
without their rule, used, and `--per-diagonal` setting them aside; CR #3319), whose ftc_09 entry `committed.rs` checks; `tests/dump.rs` round-trips the committed dumps;
`tests/repro.rs` checks each repro of `fixtures/repro/` (`<name>.repro.json`): its dump alone fails with the recorded
kind and words in a child, and its shrunk STEP file is smaller than its source (that the dump is that file's surface
is its provenance in `fixtures/README.md`, not a gate check).
