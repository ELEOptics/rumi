# ADR-0100: rumi repairs a folded element of a Gmsh mesh itself

Status: proposed (not built: the user decides first)
Date: 2026-12-26

## Context

ADR-0099 refuses or warns of a Gmsh mesh with a folded Tet10 element. That covers 38 of the 122 quadratic meshes that rumi makes of the
parts in `fixtures/`. What the message advises instead is often far costlier (the in-house mesher), no sure cure (a smaller size) or much
less accurate (linear elements). ADR-0097 names a repair as the condition for ever making `quadratic` the default.

Gmsh has a repair of its own, the setting `Mesh.HighOrderOptimize`. It was measured against a simple one that rumi could do after reading
the mesh: while an element is folded or close to it, halve the bend of its curved edges.

![One face of a folded element, before and after the proposed repair](0100-fold.png)

*One face of element 2,320 of `triplet.step` at 3.9 mm, in its own plane. The part's rim (dashed) bulges past the thin element's other side.
What the repair costs is the gap to the dashed line: here 0.25 mm, or 0.06 of the mesh size, the largest on this mesh.*

### What each repair does to the 38 folded meshes

| Repair | Cleared | Gmsh aborted | Boundary nodes | Same request, same mesh | Processor time, without the aborted |
| -- | -- | -- | -- | -- | -- |
| none (today) | 0 | 0 | on the surface | yes | 11.8 s |
| Gmsh's setting 1 | 36 | 2 | on the surface, but for one to three nodes in 3 meshes, off by up to 0.77 mm | no | 426 s, worst mesh 196 s |
| Gmsh's setting 2 | 37 | 1 | the same, for two nodes in 2 meshes, off by up to 0.68 mm | no | 558 s, worst mesh 192 s |
| Gmsh's setting 3 | 5 | 0 | on the surface | not checked | 48 s |
| rumi's own | 38 | does not apply | 3.4 % of them moved (median), by 0.06 of the mesh size (median of each mesh's largest move) | yes | 11.8 s and 13.3 s for the repair, in Python |

- **Gmsh's repair gives another mesh each time.** Three runs of the same request differed by up to 0.045 mm on `triplet.step`, also with
  Gmsh held to one thread. Today's mesh was identical each time. rumi names a run by its inputs, so that a request always means one result
  (ADR-0010).
- **rumi's own moves nodes off the surface.** The largest move is 0.35 of the mesh size. Of the 6,934 boundary nodes it moves, none ends
  farther off than in a linear mesh, where every edge is straight. The farthest one in a mesh is 0.06 of the mesh size off (median), against 0.12
  with straight edges. Corner nodes never move, nor does the middle of an edge that no folded or nearly folded element has.
- Setting 2 also moves nodes of meshes that have no fold, corners included. Setting 1 changed 3 of 84 such meshes.
- `optimize("HighOrder")`, run only on a folded mesh, aborted Gmsh on `triplet.step`; so did both settings with
  `Mesh.HighOrderFixBoundaryNodes`.

### Accuracy of what is then solved

Error against a quadratic mesh of 1.5 mm (`triplet.step`) and 1.1 mm (`boss.step`), neither of which folds; clamped on one face, under gravity
and a uniform heating.

| Mesh | `triplet.step` 3.9 mm, displacement | first frequency | `boss.step` 2.7 mm, displacement | first frequency |
| -- | -- | -- | -- | -- |
| linear | +4.1 % | +15.9 % | +4.4 % | +36.0 % |
| quadratic, today | refused | refused | −1.3 % | refused |
| Gmsh's setting 1 | +0.3 % | +1.4 % | −1.3 % | +6.0 % |
| Gmsh's setting 2 | +0.3 % | +1.4 % | −1.3 % | +5.9 % |
| rumi's own | +0.3 % | +1.3 % | −1.3 % | +7.1 % |

`fixtures/mirror` has no fold at any size measured, so a repair of folded meshes only leaves it as it is. Setting 2 used on every mesh changes
its error against the closed form from 0.4719 % to 0.4726 % at 10 mm, and by less at 5 mm.

## Decision

**The Gmsh client repairs a folded mesh when it reads it.** A mesh is repaired when one of its elements is folded for a displacement, a
frequency or the stress at the nodes (ADR-0099). Every other mesh is left byte for byte as it is.

The repair comes after `rumi-validate`'s checks, so a mesh that is wrong in another way stays refused. That matters: at 1.4 and 0.58 mm Gmsh
fills the wedge that is cut out of `wedge.step` instead of the part. That mesh is folded too, and a repair would make it one that solves.

In a mesh that is repaired, each element must have det J above a tenth of its straight element's everywhere, by its Bernstein coefficients.
As long as one hasn't, its mid-edge nodes each move half the way to the midpoint of their edge. A straight element passes, so this ends. A
mid-edge node that two edges share gets a copy for the second edge first: `removeDuplicateNodes` leaves such nodes in 4 of the 38 meshes.

**The result says so.** A warning gives how many boundary nodes moved, the largest move, and the faces they are on, because those nodes are no
longer on the part's surface. ADR-0064 rejected this for the in-house mesher, since a node moved off the surface without a word can't be told
from one on it. Here the user is told, and the in-house mesher stays the one that never does it.

## Consequences

- No quadratic mesh that rumi makes of these parts has a fold left. Two of them were solved, the table above.
- The prototype, in Python, needs 13.3 s for the 38 meshes, about as long as Gmsh needs to make them. One in Rust should be faster; that is
  not measured.
- `mesh.py`, the protocol in `agent_docs/oracles/gmsh.md` and every run id stay as they are. `mesh.msh` keeps what Gmsh wrote, so a program
  that reads that file itself sees the folded mesh.
- The 12 meshes that give a displacement today give a slightly different one after the repair, under the same run id: on `boss.step` at 2.7 mm
  the largest displacement changes by 0.07 %. Any change to rumi's own code can do this. A run is reused only by the build that made it, so the
  two are never mixed.
- A small curved feature is a little flatter than the part, by the distances in the warning. Someone who needs that face exact uses the
  in-house mesher or a smaller size.
- The refusal of ADR-0099 stays for a mesh that the repair can't clear; none is known.
- `quadratic` can become the default (ADR-0097). That is a separate decision.
- Revisit if Gmsh's repair becomes repeatable, or if a repaired face turns out to matter in an analysis.

## Considered

- **Gmsh's own repair, only on folded meshes.** It keeps nearly every node on the surface, and is as accurate. It gives a different mesh each
  time, aborts on 1 or 2 of the 38, takes minutes on some, and changes the oracle protocol and the id of every Gmsh mesh run.
- **No repair.** ADR-0099 alone: honest, and nothing to build. A third of these meshes stay partly or wholly unusable in `quadratic`.
