# ADR-0008: MCP server per discipline on rmcp; CLI mirrors every tool

Status: superseded in part by ADR-0014 (the optics and STOP servers live in aurora)
Date: 2026-09-24

## Context
Agents drive the whole pipeline; humans and CI need the same operations without an agent.

## Decision
One server per discipline (geom, mesh, thermal, structural, optics, stop). Tools are thin wrappers over
typed core functions. Long calls go through `rumi-jobs` (submit/status/result/cancel). `rumi-cli` exposes
every tool for humans and CI. Tool descriptions are written for an agent reader.

## Consequences
- Verified by: E8-06 contract tests; roadmap row E8 fresh-agent test.
