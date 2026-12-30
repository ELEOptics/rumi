# ADR-0010: Immutable, content-hashed run directories with a provenance DAG

Status: accepted
Date: 2026-09-24

## Context
STOP results feed engineering decisions; every number must be reproducible and traceable to its inputs.

## Decision
Every tool result is written by `rumi-jobs` into an immutable run directory keyed by input hash. The
manifest records tool version, solver settings, git commit, timestamp, wall time and upstream run ids.
Cache hits skip recomputation.

## Consequences
- Verified by: E2-04 tests (identical inputs → identical hashes; reproducible on a clean checkout).
