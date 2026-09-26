# ADR-0013: stopkit is owned by ELEO: private and proprietary until a release decision

Status: accepted
Date: 2026-09-26

Supersedes ADR-0002's license and visibility clauses. Its clean-room clauses stand.

## Context
ADR-0002 made every crate public under MIT OR Apache-2.0. The human has since decided that stopkit is
owned by ELEO and starts out private. Its first consumer is aurora, which is proprietary (`license.md` in
aurora). A permissive grant on private code gains nothing, and it cannot be taken back if the code leaks
or is shared with a contractor.

## Decision
stopkit is ELEO property, all rights reserved (`LICENSE.md`), in a private repo. Crates are not published
(`publish = false`). The clean-room rules from ADR-0002 stay in force: no GPL-family source is read,
ported or linked, and GPL tools run only as subprocesses. Those rules now also protect ELEO's
proprietary code, and they keep open-sourcing possible. Opening stopkit later is an ELEO decision,
recorded as a new ADR.

## Alternatives
- Keep MIT OR Apache-2.0 while private: an irrevocable grant with no benefit while nobody outside ELEO
  uses the code.
- Fold stopkit into the aurora repo: a separate question (roadmap OQ-9), not decided by this ADR.

## Consequences
- Code moves between stopkit and aurora freely, with no relicensing. aurora's NURBS code can move into
  stopkit (roadmap OQ-1).
- Ported permissive code (openNURBS, MIT, under ADR-0003) keeps its original copyright and license
  notice in the file header. `cargo-deny` still denies the GPL family.
- Revisit when ELEO wants outside users or contributors.
