# ADR-0001: Rust stable, edition 2024, Cargo workspace, one crate per responsibility

Status: superseded in part by ADR-0015 (crate naming only)
Date: 2026-09-24

## Context
The existing optics library (`aurora`) is Rust, and direct linkage matters. Agents work best with small
crates that have one job and one README.

## Decision
Rust stable, edition 2024 (fallback 2021 if a dependency blocks). One Cargo workspace. Crates named
`rumi-<name>`; dependencies point downward only (layer diagram in `README.md`).

## Alternatives
- C++ core with Rust bindings: FFI pain, unsafe surface, no reason given aurora is Rust.
- Python orchestration: slow for solvers, weak typing at boundaries.

## Consequences
- Some numerical libraries are younger in Rust (`faer`, sparse); roadmap item E1-04 measures them.
- Verified by: CI green on the workspace; the E1-04 timing report.
