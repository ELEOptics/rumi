# 0009 — Typed units, tolerances, and errors at every crate boundary

- Status: accepted
- Date: 2026-09-24

## Decision
No bare `f64` in public signatures. Newtypes in `sk-core::units`. Three tolerance types. One error enum per crate convertible to `sk_core::Error`, every variant actionable.

## Verification
Clippy lint config + review checklist.
