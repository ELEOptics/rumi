# ADR-0017: aurora is renamed phos-core; phos wraps phos-core and rumi

Status: accepted
Date: 2026-10-04

Renames the downstream project in ADR-0014 and every rumi doc. No decision in ADR-0014 changes.

## Context

The human renamed the downstream optics repo `ELEOptics/aurora` to `ELEOptics/phos-core` (GitHub
redirects the old name) and is renaming its crates `aurora_<name>` to `phos_<name>` there (in progress:
on 2026-10-04 phos-core's `main` still has `aurora_*` crates). A separate project, **phos**, will wrap
phos-core and rumi in a GUI. rumi's docs named "aurora" about a hundred times.

## Decision

rumi's docs call the downstream workspace **phos-core** (repo `ELEOptics/phos-core`, crates `phos_*`,
e.g. `aurora_tools` → `phos_tools`) and the GUI project **phos**. ADR-0014's boundary holds for both:
phos-core and phos may depend on rumi; rumi depends on neither and knows no optics. Living docs
(`CLAUDE.md`, `README.md`, `CONVENTIONS.md`, `agent_docs/knowledge/`, `agent_docs/testing/`,
`agent_docs/roadmap.md` outside its Change log) use the new names. Accepted ADRs, done plans and
Change-log entries keep "aurora", which this ADR maps to phos-core.

## Alternatives

- Rewrite "aurora" everywhere, ADR-0014's filename included: rewrites decided history, and links to
  `0014-aurora-builds-stop-on-rumi.md` would break.
- Call the downstream project "phos": that name is the GUI project's.

## Consequences

- Two consumers of rumi's public API: a breaking change needs a follow-up in each repo that uses it
  (phos-core, phos). The Core list in `CLAUDE.md` says so.
- OQ-9 (fold rumi into the downstream repo) now reads "fold rumi into phos-core".
- Until phos-core's crate rename lands, its code still says `aurora_*`; an agent reading phos-core
  maps the names through this ADR.
- Revisit if phos-core or phos is renamed again, or if phos takes over any of phos-core's role
  toward rumi.
