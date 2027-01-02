Title: Read rumi's time-series export (export_series.json) for transient STOP runs

## Ask

rumi can now run a transient thermal analysis and write the temperature on each boundary face at every output
time. phos-core reads that for one time today only through a steady run's `export.json`. Teach phos-core to read the
new file `export_series.json`, take the temperatures at the output time the caller names, and build the same
optical-face field it builds from `export.json` today. Without it, a transient STOP run has no way into phos-core.

rumi spec: E5-06 item 7 (`agent_docs/specs/E5-06-thermal-transient.md` in ELEOptics/rumi), part of plan 3194
(ELEOptics/rumi#3194, transient consumers).

## The file

`export_series.json` sits at the top of the transient run's directory. Additive to ADR-0018's `export.json`: no
existing key changed, and a version-1 `export.json` reader never meets this file. A JSON object:

| Key | Type | Meaning |
| -- | -- | -- |
| `version` | integer | `1`; reject any other |
| `run` | string | the transient run's id |
| `upstream` | array of strings | the mesh run, as in `export.json` |
| `frame` | string | as in `export.json` (`step`) |
| `times_s` | array of numbers | the output times in seconds, ascending |
| `faces` | object | each boundary face tag to `{ "nodes", "xyz_mm", "T_K_series" }` |

`nodes` and `xyz_mm` are as in `export.json` and do not change with time. `T_K_series` has one entry per `times_s`
element, each an array of `T_K` over `nodes`, index for index: `T_K_series[i][j]` is the temperature in K of node
`nodes[j]` at `times_s[i]`.

The machine-readable format is the JSON Schema `crates/rumi-mesh/schema/export_series.schema.json` in
ELEOptics/rumi.

## What phos-core does

- Read `export_series.json` as plain JSON. Link no rumi crate (ADR-0014: phos-core depends on rumi's files, never
  its code).
- The caller names an output time in seconds. Find it in `times_s` by exact equality; there is no "nearest". An
  unknown time is an error that lists the stored times.
- Take `T_K_series[i]` for that index on each face and build the same optical-face field as from `export.json`.
- Fallback form: each output time also has `t/<key>/export.json` in the run directory, an ordinary version-1
  `export.json` (`<key>` is the time in seconds as Rust's shortest round-trip decimal: `40`, `0.5`). A run that
  lacks `export_series.json` is read that way.

## Acceptance test

Input: `crates/rumi-mesh/tests/export_series.json` in ELEOptics/rumi, copied into phos-core's fixtures with its
source named. It has two faces (`gmsh:7`, 4 nodes; `opt:0`, 3 nodes) and two times, `times_s` = `[5.0, 20.0]`.

The test reads it and gets, for each time and face, the `T_K_series[i]` values, equal exactly (bit for bit, no
tolerance) to the file's numbers, with `nodes` and `xyz_mm` unchanged. For example, face `opt:0` at 5 s is
`[293.0, 293.14453125, 293.2890625]` and at 20 s is `[293.39453125, 293.5390625, 293.68359375]`. A `version`
other than 1, and a time not in `times_s`, are errors.

Out of scope: any change to rumi, and the steady `export.json` path.
