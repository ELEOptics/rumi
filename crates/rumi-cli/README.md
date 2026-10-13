# rumi-cli

The `rumi` binary: `rumi <tool> <request.json> [--runs <dir>]`, dispatching over `rumi-mcp`'s tool table
(ADR-0008). Skeleton only: it exits 1 with `not_implemented` until the CLI item.

## How to test

`cargo test -p rumi-cli`. `tests/session.rs::bar_session` is the O1 acceptance test (plan 572), ignored until
the CLI item.
