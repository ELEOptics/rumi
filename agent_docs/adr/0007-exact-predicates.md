# 0007 — Exact geometric predicates for all topological decisions

- Status: accepted
- Date: 2026-09-24

## Decision
`sk-predicates` provides orient2d/3d, incircle, insphere with a floating-point filter and exact fallback (`robust` crate or a port of Shewchuk 1997, public domain). All kernel and mesher decisions call these. CI lints for raw comparisons. Symbolic perturbation (SoS) for degeneracies in Delaunay.

## Consequences
Slight cost; eliminates the largest class of silent failures (docs/knowledge/05-ai-failure-modes.md).

## Verification
E2-06 property tests vs `rug` arbitrary precision.
