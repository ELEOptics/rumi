# ADR-0087: Two step-6 tests move to a sharp triangle that is not at an input corner

Status: proposed (2026-12-19; CR [#3377], whose rules the user approved on 2026-12-19, relayed by the director: "Approve
at 1° (57×)". The `tests-changed-approved` label for the two tests below is the user's to put on the PR)
Date: 2026-12-19

## Context

CR [#3377] adds two rules to spec E4-05 step 6:

- **Input corner:** a triangle whose smallest angle lies between two constraint edges that are both its sides is not
  bad by angle. That angle is the corner's input angle, and no split lifts it (Ruppert 1995, Shewchuk 2002).
- **Piece floor:** a piece is not split below `tol / tan(MESH_PIECE_TURN)`, with `MESH_PIECE_TURN` = 1 degree.

ADR-0011 lets an assertion of a test on main change only with an ADR and the user's `tests-changed-approved` label.
Two unit tests in `rumi-mesh-surf` build a face that is one sharp triangle with all three sides constraint edges, so
its sharp corners are input corners. Under the first rule they ask for nothing:

- `src/face.rs`, `an_asking_face_returns_no_triangles`: the plane face (0, 0), (10, 0), (5, 0.5), sized at a 20
  degree floor. It asserts that the face asks for a piece and returns no triangles.
- `src/refine.rs`, `a_piece_under_the_smallest_is_refused_and_a_longer_one_is_asked_for`: the CDT triangle (0, 0),
  (w, 0), (w/2, w/5), all sides constrained, at a 30 degree floor. It asserts that at w = 0.0005 mm the base is refused
  and nothing is asked for, and that at w = 0.05 mm the base is asked for, with no vertex inserted either way.

Neither test is about corners. One is about what an asking face returns, the other about `MESH_MIN_PIECE`.

## Decision

Each test keeps what it asserts, on a sharp triangle whose sharp corner is not between two constraint edges.

1. **`an_asking_face_returns_no_triangles`** meshes the plane face (0, 0), (10, 0), (10, 0.5), (0, 0.5). It
   triangulates as two right triangles, each with a 2.9 degree corner between a long side and the diagonal. A
   triangle's circumcentre is the diagonal's midpoint (5, 0.25), inside its long side's diametral sphere, so that side
   is asked for. The two assertions are unchanged.
2. **`a_piece_under_the_smallest_is_refused_and_a_longer_one_is_asked_for`** keeps the triangle (0, 0), (w, 0),
   (w/2, w/5), now inside the constrained triangle (0, 0), (w, 0), (w/2, w/5 + w sqrt(29) / 10), with its apex an
   unconstrained point.
   - The legs are not constraint edges, so its two 21.8 degree corners are not input corners. Its circumcentre and
     nearest piece are as before.
   - The face's other two triangles have angles of 111.8, 34.1 and 34.1 degrees, over the floor, so they ask for
     nothing.
   - The asserted refusal, ask and node numbers are unchanged. "No vertex inserted" now counts 4 vertices, the input's,
     in place of 3.

Measured (2026-12-19): with the two rules, both old tests fail, and both new ones pass. These are the suite's only
failures with the rules (farm job rumi-142fdfa).

## Alternatives

- **Keep the old triangles and assert that they ask for nothing.** That changes what each test is about, and
  `small_angle.rs`'s `a_corner_under_the_floor_does_not_ask_for_its_pieces` already holds the corner rule.
- **Delete the two tests.** Nothing else covers an asking face's empty return, or the refusal under `MESH_MIN_PIECE`
  at the unit level.

## Consequences

- A test that needs a face to ask for a piece by angle now needs a sharp corner that is not an input corner.
- The old face test's triangle is now an example of the corner rule: a lone sharp triangle asks for nothing.

[#3377]: https://github.com/ELEOptics/rumi/issues/3377
