# 0002 — MIT OR Apache-2.0, everything public, clean-room from papers and permissive code

- Status: accepted
- Date: 2026-09-24

## Context
Human wants all crates open source. Open-source contribution is part of the strategy. GPL/AGPL code (Gmsh, TetGen, CalculiX, Code_Aster) cannot be ported or linked without inheriting its license. Permissive code (openNURBS MIT, truck Apache-2.0, foxtrot Apache-2.0, MFEM BSD-3) can.

## Decision
All crates dual MIT/Apache-2.0. No GPL-family source in the workspace or agent container. GPL tools run only as subprocesses with file exchange. Algorithms come from papers and textbooks (docs/knowledge/07-references.md).

## Alternatives
- Keep coupling private, kernel public — rejected by human (everything public).
- AGPL with commercial license — rejected; permissive chosen for adoption.

## Consequences
Moat must come from data, workflow, and execution, not from code secrecy. `cargo-deny` license scan in CI. Agents may not read GPL source.

## Verification
CI license scan; PR review checklist.
