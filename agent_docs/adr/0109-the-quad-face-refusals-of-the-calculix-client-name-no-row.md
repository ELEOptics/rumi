# ADR-0109: The quad-face refusals of the CalculiX client name no row

Status: accepted (2027-01-01, by the user, on CR [#3678]; the `tests-changed-approved` label is for the three assertions below)
Date: 2027-01-01

ADR-0011 says an existing assertion changes only with an ADR and the label. This is that ADR for three assertions in `crates/rumi-ccx/src/inp.rs`. It amends the wording of ADR-0058's "refused until AX" for `rumi-ccx`.

## Context

`rumi-ccx` refuses a heat load by convection (`*FILM`) or a tie on a face with four corners. The error said "refused until row AX". Row AX is finished (2026-12-29) and did not bring either, so the error promised something that no planned work brings.

## Decision

The refusals stay. The error says "{what} tag {tag} has quad faces: not implemented (ADR-0058)". Three assertions that looked for the row's name look for "quad faces: not implemented":

| Test | Looked for | Looks for |
| -- | -- | -- |
| `film_on_quad_faces_is_refused` | "AX" | "quad faces: not implemented" |
| `film_quad_refusal_goes_through_tag_faces` | "row AX" | "quad faces: not implemented" |
| `tie_cards` | "AX" | "quad faces: not implemented" |

No assertion is weaker than before: like "AX" until now, the new words are in this one error of `inp.rs` only. What else these tests hold is unchanged, the tag's name in the message included.

## Consequences

- A caller that reads the message sees other words. The kind of error (`Error::Model`) is the same.
- ADR-0058 gets a line that points here.

[#3678]: https://github.com/ELEOptics/rumi/issues/3678
