# ADR-0002: MIT OR Apache-2.0, everything public, clean-room from papers and permissive code

Status: superseded by ADR-0013 (license and visibility only; the clean-room clauses stand)
Date: 2026-09-24

## Context
The human wants all crates open source; open-source contribution is part of the strategy. GPL/AGPL code
(Gmsh, TetGen, CalculiX, Code_Aster) cannot be ported or linked without inheriting its license.
Permissive code (openNURBS MIT, truck Apache-2.0, foxtrot Apache-2.0, MFEM BSD-3) can.

## Decision
All crates dual MIT/Apache-2.0. No GPL-family source in the workspace or agent container. GPL tools run
only as subprocesses with file exchange. Algorithms come from papers and textbooks
(`agent_docs/knowledge/07-references.md`).

## Alternatives
- Keep coupling private, kernel public: rejected by the human (everything public).
- AGPL with a commercial license: rejected; permissive chosen for adoption.

## Consequences
- The moat must come from data, workflow and execution, not from code secrecy.
- Agents may not read GPL source. `cargo-deny` license scan in CI.
- The GitHub repo stays private until the first release (decided 2026-09-26); the license applies from
  the first commit, so going public needs no relicensing.
- Verified by: the CI license scan; PR review.
