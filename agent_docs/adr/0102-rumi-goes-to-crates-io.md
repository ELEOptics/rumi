# ADR-0102: rumi goes to crates.io, behind two front doors

Status: accepted
Date: 2026-12-26

Replaces one sentence of ADR-0096: "`publish = false` stays: no crate goes to crates.io by this decision."

## Context

rumi is public (ADR-0096), but a Rust project can only use it by git, and the getting-started example named seven of its
crates. A published name or version is permanent, so what gets published has to be settled first. The user chose this on
2026-12-26, after asking whether rumi has too many crates.

## Decision

Every crate is published except `rumi-ccx` and `rumi-mesh-score`, which only check rumi. A user meets two of them:
`rumi-fea`, new, re-exports what an analysis needs and has no code of its own; `rumi-cli` holds the `rumi` command and
the servers for AI agents. The rest say in their description that they are parts of rumi. (`rumi` itself is taken by an
unrelated tool.)

Two crates end. `rumi-mcp` becomes the library of `rumi-cli` and keeps its library name, `rumi_mcp`, so spec E8-01 holds
as written and `cargo install rumi-cli` brings the servers. `rumi-mesh-axi` becomes `rumi_mesh_inhouse::axi`. Specs,
plans and roadmap rows that name either crate now mean these places.

All crates share one version (`[workspace.package]`) and depend on each other by exact version (`=`). `rumi-jobs` reuses
a run when the build it recorded is the same (spec E2-04). In a package from crates.io that build is the commit cargo
wrote in the package of `rumi-jobs`, so it speaks for the other crates only when all of them are of one release. A copy
that is neither such a package nor rumi's own checkout records no build and reuses no run.

A person publishes, by hand (`dev_docs/releasing.md`). No agent and no workflow holds a crates.io token.

## Alternatives

- One crate, or a few. ADR-0001's split keeps the fast gate small, stops a geometry crate from using a solver, and lets
  phos-core and phos take only the light crates. The trouble was on the user's side, and `rumi-fea` settles it there.
- Publish only the front crates: crates.io needs every crate that a published one depends on.
- Ordinary version ranges: cargo could then mix two releases, and a run made by the older code would be reused.

## Consequences

- A project depends on one crate, and docs.rs has the API of all of them.
- A release is all of the crates at once, even when one changed.
- A version can be yanked, never deleted or replaced. Until 1.0, a release that breaks the API raises the minor version.
- An exact version covers rumi's own crates only. Another version of `faer` or `spade` can still change the last digits
  of a result under the same recorded build, as it already can for a project that depends on rumi by git.
- Verified by: `crates/rumi-jobs/tests/build_id.rs`, `crates/rumi-fea/tests/front.rs`.
