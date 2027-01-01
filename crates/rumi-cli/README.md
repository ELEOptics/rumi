# rumi-cli

The command line of [rumi](https://github.com/ELEOptics/rumi), thermal and structural finite element analysis from JSON
files, and three servers that give the same tools to AI agents: `rumi-mcp-mesh`, `rumi-mcp-thermal` and
`rumi-mcp-structural`. [Getting started](https://github.com/ELEOptics/rumi/blob/main/docs/getting-started.md) shows both.
For a Rust project, use the crate `rumi-fea` instead.

The binary dispatches over the tool table of this crate's library, `rumi_mcp` (`TOOLS.md`; ADR-0008, spec
`agent_docs/specs/E8-01-mcp-tools.md`). Arguments are hand-parsed.

```
rumi <tool> <request.json> [--runs <dir>]
rumi tools
```

- `<tool>` is `mesh`, `inspect`, `thermal_steady`, `thermal_transient`, `structural_static` or `modal`; `<request.json>` is the tool's request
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
`bar.step` from the request files in `tests/bar/`, checked against u = αΔT·x. `bar_session` feeds the thermal run id
it printed into the structural request through `rumi structural_static -` (stdin), so no request file holds an id.
`tests/contract.rs::guide_matches_tools` is the agent-guide contract test: it parses the tool and error tables of
`docs/agent-guide.md` and holds them to the library's tool table and `rumi tools`, then runs each failure request
`tests/fail/<tool>--<kind>.json` (missing STEP, unknown face name, unknown region) and matches the error kind the
guide documents.
`tests/disc_fixture.rs` (roadmap row `loads-by-face`, R13's disc) holds `fixtures/disc/`: the committed export's
σ_xx − σ_yy near the disc's axis against the diametral-compression closed form (8P/(πDt) at the centre) and the
held flat's reaction P, and the committed requests, run through `rumi`, give the committed export again.
`tests/getting_started.rs` runs the two request files that `docs/getting-started.md` shows
(`docs/examples/heated-mirror/`), as the page says, and holds the mirror's bow to its closed form.
`tests/modal.rs` (roadmap row `modal`) runs `rumi modal` on the bar's mesh run twice (one id line, the same id,
`modes.json` with the modes asked) and with no mode (`error: invalid_request: ...`, exit 1).
