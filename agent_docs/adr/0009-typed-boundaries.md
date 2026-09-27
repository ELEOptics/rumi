# ADR-0009: Typed units, tolerances, and errors at every crate boundary

Status: accepted
Date: 2026-09-24

## Context
Convention drift (units, tolerance kinds) across agent sessions is a known failure mode
(`agent_docs/knowledge/05-ai-failure-modes.md`).

## Decision
No bare `f64` in public signatures. Newtypes in `rumi-core::units`. Three tolerance types. One error enum
per crate convertible to `rumi_core::Error`, every variant actionable.

## Consequences
- Verified by: clippy lint config and review.
