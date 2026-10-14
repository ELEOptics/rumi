# rumi-mcp

The tool table that `rumi-cli` dispatches over and the per-discipline MCP servers wrap (ADR-0008, plan 572,
spec `agent_docs/specs/E8-01-mcp-tools.md`). Each tool wraps one typed core function and adds no numerics.

## Key types

- `tools() -> Vec<Tool>`: name, description and JSON Schema (from `rmcp::schemars`) of each tool. Today
  `mesh`, `thermal_steady` and `structural_static`.
- `call(tool, request_json, runs_root) -> Result<ToolOutput, ToolError>`: parses the request into a DTO
  (unknown fields rejected; units in field names), converts to core types (no core type gains a derive),
  calls the core function. `ToolOutput` holds the 64-hex `run_id` and the result object; `ToolError` holds a
  stable `kind` and free-text `detail`.

- `serve(Discipline) -> ExitCode` (async): the stdio MCP server of one discipline (`Mesh`, `Thermal`,
  `Structural`), `[--runs <dir>]`. It lists that discipline's tool plus `submit`, `status`, `result` and
  `cancel` (a `rumi_jobs::JobTable`), and every call goes through `call`. The binaries `rumi-mcp-mesh`,
  `rumi-mcp-thermal` and `rumi-mcp-structural` are five-line `main`s over it. `npx
  @modelcontextprotocol/inspector target/debug/rumi-mcp-thermal` lists them with schemas.

Dependencies: `rumi-jobs`, `rmcp` 3.5.1 (`server`, `macros`, `transport-io`), `tokio`, `serde`, `serde_json` and the core crates.

## How to test

`cargo test -p rumi-mcp` (`tests/stdio.rs::bar_over_mcp` drives the three servers over raw JSON-RPC; the tests that mesh need Gmsh on `PATH`, see `CLAUDE.md`).
