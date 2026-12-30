# ADR-0015: The project is named rumi; crates are `rumi-<name>`

Status: accepted
Date: 2026-09-26

Supersedes ADR-0001's crate naming (`sk-<name>`). Resolves roadmap OQ-5.

## Context
"stopkit" was a placeholder (OQ-5). Since ADR-0014 the project owns no optics, so it covers the
structural and thermal parts of STOP but not the optical one. The rename is cheapest now: no code exists,
and aurora does not depend on it yet.

## Decision
The project is **rumi**: Rust Unified Multi-physics Implementation. Repo `ELEOptics/rumi`; crates
`rumi-<name>` (`rumi-core`, `rumi-brep`, ...), Rust paths `rumi_<name>`.

## Alternatives
- Keep `stopkit`: misleading once optics lives in aurora.
- A shorter prefix (`rm-`): reads as the shell command.

## Consequences
- The bare `rumi` crate name on crates.io is taken (an unrelated bioinformatics crate, 2019). The
  `rumi-*` names were free on 2026-09-26. This matters only if rumi is published (ADR-0013).
- ADRs 0001–0014 were renamed mechanically on 2026-09-26 (`stopkit` → `rumi`, `sk-` → `rumi-`). No
  decision in them changed.
