# ADR-0055: `structural_static` on an in-house run solves, so the test that pins its refusal is removed

Status: accepted. Removing an existing test changes an existing assertion, so PR [#2730] needs the human's `tests-changed-approved` label (ADR-0011; `scripts/check-immutable.sh` passes only with it). The decision and the label were asked for together, in M1's course check ([#2745]).
Date: 2026-12-01

Plan: [#2718] (in-house path end to end), milestone M1, work item [#2723]. Removes one test,
`structural_on_an_inhouse_run_is_run_not_found` in `crates/rumi-mcp/tests/tools.rs`. The removal lands with the
`structural_static` work item of M2 ([#2727]), which waits on the label.

## Context

Spec E8-01 has `structural_static` read Gmsh runs only; a thermal run on an in-house mesh is `run_not_found`, and
`structural_on_an_inhouse_run_is_run_not_found` holds that refusal. Plan [#2718] makes the in-house mesh run
readable by `structural_static` (`read_mesh_run` picks the reader from the mesh run's manifest tool), so the same
request is now a success. The refusal's case no longer exists; the assertion cannot stay.

## Decision

`structural_on_an_inhouse_run_is_run_not_found` is removed, not edited: its request (an in-house hex prism
`thermal_steady` run, then `structural_static`) has no refusal left to assert. Its case is held, as a success, by:

- O3, `bar_session_inhouse` (`crates/rumi-cli/tests/session.rs`): the guide's four steps on `bar.step` in-house,
  with an empty `PATH`, `nodal.json`'s u = alpha * dT * x at every node.
- `structural_on_an_inhouse_run_solves` (`crates/rumi-mcp/tests/tools.rs`, [#2727]): the same hex prism request,
  upstream the thermal run, one `nodal.json` entry per node.

The `run_not_found` kinds that remain are held unchanged: `structural_on_a_missing_mesh_run_is_run_not_found`,
`inspect_of_a_thermal_run_is_run_not_found` and `contract.rs`.

## Consequences

- One assertion fewer on the refusal of an in-house run; the weaker check is that no test now asserts a mesh run
  of a tool other than `gmsh` and `inhouse` is refused by `structural_static`. `read_mesh_run_refuses_another_tool`
  ([#2722]) holds that for the helper both `inspect` and `structural_static` use.
- Considered and rejected: keeping the test with its assertion flipped to success. That is the new test under the
  old name, and the old name and doc comment would say the opposite of what it checks.
- Revisit if a third mesher is added: the refusal then needs a case of its own.

## Verdict

M1 of plan [#2718] built the in-house run's `tags.json` and the manifest-chosen reader the decision rests on; O1 and O2 are green. Go (user, [#2745]).

Decision as built: unchanged. The removal itself lands in M2 with [#2727].

[#2718]: https://github.com/ELEOptics/rumi/issues/2718
[#2722]: https://github.com/ELEOptics/rumi/issues/2722
[#2723]: https://github.com/ELEOptics/rumi/issues/2723
[#2727]: https://github.com/ELEOptics/rumi/issues/2727
[#2730]: https://github.com/ELEOptics/rumi/pull/2730
[#2745]: https://github.com/ELEOptics/rumi/issues/2745
