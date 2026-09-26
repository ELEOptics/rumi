# 0010 — Immutable, content-hashed run directories with a provenance DAG

- Status: accepted
- Date: 2026-09-24

## Decision
Every tool result is written by `sk-jobs` into an immutable run directory keyed by input hash. Manifest records tool version, solver settings, git commit, timestamp, wall time, upstream run ids. Cache hits skip recomputation.

## Verification
E2-04 tests: identical inputs → identical hashes; reproducibility on clean checkout.
