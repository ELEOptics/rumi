# <backlog id> (#<issue>): <Algorithm / component name>

- Status: draft | approved | implemented
- Source: <paper, edition, section, algorithm number> — must be permissive or a paper
- Crate: rumi-<name>; public entry points: <fn signatures with rumi-core types>

## Purpose
One paragraph.

## Inputs and preconditions
Types, units, tolerances used (by name from rumi-core::tolerance), required invariants on
input (which `rumi-validate` checkers must pass first).

## Outputs and postconditions
Types, units, invariants guaranteed (which checkers the output passes), error variants and
what each means for the caller.

## Algorithm
Numbered steps. Reference the source for each non-obvious step. Note every place a
degenerate case can occur and how it is handled (predicate, perturbation, error).

## Conventions touched
Which lines of CONVENTIONS.md apply. Any new convention → ADR first.

## Complexity and performance budget
Expected complexity; budget on the sample assembly and on the corpus.

## Test plan
- Unit:
- Property (named generators from rumi-validate::gen):
- Metamorphic:
- Oracle (if tagged):
- Checkers run:
- Corpus impact:

## Out of scope
What this work item deliberately does not do.
