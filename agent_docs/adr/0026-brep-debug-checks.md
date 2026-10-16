# ADR-0026: How the debug-build checker hook reaches `rumi-validate` from `rumi-brep`

Status: accepted
Date: 2026-10-15

Plan: #774 (row O, "B-rep core"), milestone M1. Builds on ADR-0003 (port the ON_Brep model), ADR-0021 (the
validate check list grows) and the `CLAUDE.md` invariant that debug builds run the `rumi-validate` checkers after
every mutating operation. Decided by the user in the E1-06 spec escalation.

## Context

`CLAUDE.md` says debug builds run the `rumi-validate` checkers after every mutating operation. `README.md` Rules say
no data crate depends on `rumi-validate` except in `dev-dependencies`, because `rumi-validate` depends on every data
crate and a normal dependency back would be a cycle. `rumi-brep` is the first data crate with mutating operations
(add a face, trim, loop), so the hook has its first consumer (E2-05 left it for here). A mutating `rumi-brep`
operation cannot call `rumi_validate::check(..)` directly. The mechanism must not make a release build pay, and
must name the failed check (O4).

## Options

1. **Checker trait in `rumi-brep`.** `rumi-brep` defines `trait BrepChecker { fn check(&self, &Brep) -> Result<(), CheckFailure> }`
   and a hook slot (`Brep::with_checker`, or a parameter on the mutating operations). `rumi-validate` implements the trait
   for its B-rep checks. In debug builds (`cfg(debug_assertions)`) each mutating operation calls the installed checker and
   fails or panics naming the check. The caller (tests, tools) installs `rumi_validate::BrepChecks`.
   Dependencies stay downward; the cost is that a caller who forgets to install it gets no checking.
2. **Checks live in `rumi-brep`; `rumi-validate` wraps them.** The topology, closure, sense and tolerance functions are
   `rumi-brep` code, run directly after each mutation in debug builds. `rumi-validate` exposes them through its
   `Validate` trait and report type. No wiring, always on in debug; but the checkers are split across two crates,
   against ADR-0021 (validate owns the check list), and `rumi-brep` grows by the checker code.
3. **Invert the dependency for `rumi-brep`.** `rumi-brep` depends on `rumi-validate` (README Rules and `CLAUDE.md`
   Invariants change); `rumi-validate`'s B-rep checks move to take only a small read-only view trait defined in
   `rumi-validate`, which `rumi-brep` implements. Always on in debug, one place for checks; but a rule change, a second
   direction of coupling that other data crates will want to copy, and `rumi-validate` can no longer depend on `rumi-brep`.

## Trade-offs

| Option | Rules change | Always on in debug | Checks in one crate | Cost |
| -- | -- | -- | -- | -- |
| 1 trait | none | only if installed | yes (`rumi-validate`) | a hook slot in the API |
| 2 wrap | none | yes | no | duplicates the ownership ADR-0021 set |
| 3 invert | README Rules, `CLAUDE.md` | yes | yes | breaks the layer rule for every later data crate |

## Decision

Option 1, accepted by the user on #787 (2026-10-15) with the E1-06 spec's amendment. `rumi-brep` defines
`trait BrepChecker` and `rumi-validate` implements it for its B-rep checks (`Check::BREP`, outside `Check::ALL`).
`BrepBuilder::new(checker: impl BrepChecker)` takes the checker in every build profile, so debug and release builds
have the same API; each mutating operation calls `checker.check(&brep)` only under `cfg(debug_assertions)` and panics
with the failed check's message. Tests and tools pass `rumi_validate::BrepChecks`; a caller that wants no checking
passes `NoChecker`, a visible no-op. This keeps the layer rule and `CLAUDE.md` as written and keeps the check list in
`rumi-validate`. The earlier draft compiled the parameter away in release builds; it was dropped because each build
profile would then have a different API (E1-06, "Outputs").

## Consequences

- Option 1: no change to `README.md` Rules or `CLAUDE.md`. The hook item adds the trait to `rumi-brep` and the
  implementation to `rumi-validate`. A `rumi-brep` user in a debug build must supply a checker (a no-op one is a visible choice).
- Option 2 or 3: the hook item edits `README.md` Rules and, for option 3, `CLAUDE.md` Invariants (Core, the user's).
- The O4 test, `crates/rumi-validate/tests/brep_hook.rs::debug_build_checks_after_mutation`, holds under any option.
- Revisit if a second data crate needs the same hook: a shared `rumi-core` trait would then replace per-crate traits.
