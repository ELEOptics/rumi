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

Dependencies: `rmcp` 3.5.1 (`server`, `macros`, `transport-io`), `tokio`, `serde`, `serde_json` and the core crates.

## How to test

`cargo test -p rumi-mcp` (the tests that mesh need Gmsh on `PATH`, see `CLAUDE.md`).
