# rumi-cli

The `rumi` binary, dispatching over `rumi-mcp`'s tool table (ADR-0008, spec `agent_docs/specs/E8-01-mcp-tools.md`).
Arguments are hand-parsed.

```
rumi <tool> <request.json> [--runs <dir>]
rumi tools
```

- `<tool>` is `mesh`, `inspect`, `thermal_steady` or `structural_static`; `<request.json>` is the tool's request
  (`-` reads stdin); `--runs` defaults to `runs`.
  `rumi thermal_steady thermal.json --runs runs/` prints the 64-hex run id and a newline on stdout;
  `inspect` prints that line, then the report text.
- `rumi tools` prints each tool's name, description and JSON Schema.
- An error prints `error: <kind>: <detail>` on stderr and exits 1; a bad command line is
  `error: usage: ...` and exits 2.
- Paths in a request (`step_path`) are relative to the working directory.

## How to test

`cargo test -p rumi-cli` (it meshes, so Gmsh must be on `PATH`, see `CLAUDE.md`).
`tests/session.rs::bar_session` is the O1 acceptance test (plan 572): mesh, thermal and structural runs on
`bar.step` from the request files in `tests/bar/`, checked against u = αΔT·x. `tests/bar/structural_static.json`
holds the bar's thermal run id; it changes only if the thermal request or the run hashing does.
