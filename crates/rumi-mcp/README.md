# rumi-mcp

The tool table (name, description, schema, call) that `rumi-cli` dispatches over and the per-discipline MCP
servers wrap (ADR-0008, plan 572). Skeleton only: the tools arrive with the E8-01 items.

## Key types

None yet. Dependencies: `rmcp` 3.5.1 (`server`, `macros`, `transport-io`) and `tokio` (`rt`, `macros`, `io-std`).

## How to test

`cargo test -p rumi-mcp`.
