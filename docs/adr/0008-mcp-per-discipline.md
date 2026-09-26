# 0008 — MCP server per discipline on rmcp; CLI mirrors every tool

- Status: accepted
- Date: 2026-09-24

## Decision
One server per discipline (geom, mesh, thermal, structural, optics, stop). Tools are thin wrappers over typed core functions. Long calls go through `sk-jobs` (submit/status/result/cancel). `sk-cli` exposes every tool for humans and CI. Tool descriptions are written for an agent reader.

## Verification
E8-06 contract tests; G8 fresh-agent test.
