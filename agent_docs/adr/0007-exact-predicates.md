# ADR-0007: Exact geometric predicates for all topological decisions

Status: accepted
Date: 2026-09-24

## Context
Raw float comparisons in orientation and in-sphere tests are the largest class of silent kernel and
mesher failures (`agent_docs/knowledge/05-ai-failure-modes.md`).

## Decision
`rumi-predicates` provides orient2d/3d, incircle, insphere with a floating-point filter and exact fallback
(`robust` crate or a port of Shewchuk 1997, public domain). All kernel and mesher decisions call these.
CI lints for raw comparisons. Symbolic perturbation (SoS) handles degeneracies in Delaunay.

## Consequences
- Slight cost; eliminates the largest class of silent failures.
- Verified by: E2-06 property tests against `rug` arbitrary precision.

## Amendment 2026-10-28 (CR #1252, decided `rational` on #1221, work item #1261)
The "Verified by" line above now reads: E2-06 property tests against `num-rational` `BigRational` (OQ-11),
not `rug`. This records the user's #1221 decision and supersedes nothing.
