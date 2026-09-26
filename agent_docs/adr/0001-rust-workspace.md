# 0001 — Rust stable, edition 2024, Cargo workspace, one crate per responsibility

- Status: accepted
- Date: 2026-09-24

## Context
Existing optics library (`aurora`) is Rust. Direct linkage matters. Agents work best with small crates that have one job and one README.

## Decision
Rust stable, edition 2024 (fallback 2021 if a dependency blocks). One Cargo workspace. Crates named `sk-<name>`, dependencies point downward only (PLAN.md §2.1).

## Alternatives
- C++ core with Rust bindings — FFI pain, unsafe surface, no reason given aurora is Rust.
- Python orchestration — slow for solvers, weak typing at boundaries.

## Consequences
Some numerical libraries are younger in Rust (`faer`, sparse). E1-04 verifies.

## Verification
G0 CI green; E1-04 timing report.
