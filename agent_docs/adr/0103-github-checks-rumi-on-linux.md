# ADR-0103: GitHub checks rumi on Linux

Status: accepted (2026-12-27, the user's choice: "Move to Linux instead"; the `tests-changed-approved` label is for the
four tests below)
Date: 2026-12-27

ADR-0011 says a test on `main` changes only with an ADR and the label. This is that ADR for four tests.

## Context

`ci.yml` ran on GitHub's Macs, because four tests compare with meshes recorded on macOS. GitHub often has no Mac free: 7
of the first 12 failed runs never started. Linux machines are plentiful, but there the four tests fail for reasons that
are not faults in rumi:

- Gmsh meshes the same STEP file differently, so the replays of the recorded exports (`mirror_fixture.rs`,
  `export_fixture.rs`, `disc_fixture.rs` in `rumi-cli`) can't match node for node.
- `sin`, `cos` and `hypot` round their last bit differently in glibc, so `rumi-mesh-inhouse`'s `identity.rs` gets the same
  number of nodes and tets and another digest.

## Decision

`ci.yml` runs on `ubuntu-24.04`, for pull requests and `main`.

On macOS the four tests hold everything they held before. What is new:

- **Replays, on both systems.** The fresh export is held to the closed forms that until now only the recorded file was held
  to, with the same tolerances. It is also compared with the recording at the points that both meshes have, within
  `REMESH_U_REL` (2 %): the displacement, or for the disc the change of distance between two points.
- **Replays, on Linux.** The comparison node for node is left out.
- **The digests.** Linux has its own two, just as exact.

The disc's displacement was compared first and missed the 2 % (3.8 %). It stands on a flat 6 mm wide, and each mesh lets it
rock by a few millionths of a radian, which the case doesn't determine. The tolerance stayed and the quantity changed.

## Alternatives

- Restart a run that got no Mac: simpler, but pull requests would still wait for one.
- Record the exports on Linux as well: 3 MB more, and both to be recorded again with each change.
- Skip the four tests on Linux: a pull request could then break them unseen.
- A mathematics library of rumi's own, for one digest everywhere: it would change every in-house mesh.

## Consequences

- GitHub no longer runs the tests on macOS. Our own gate does before each merge; a pull request from outside needs that
  gate before it is merged, because the exact replay is on macOS only.
- A change that re-records the digests re-records four. The test prints Linux's in GitHub's log.
- Another version of Ubuntu may round differently, so `ci.yml` names one.
- Verified by: `crates/rumi-cli/tests/mirror_fixture.rs`, `export_fixture.rs`, `disc_fixture.rs` and
  `crates/rumi-mesh-inhouse/tests/identity.rs`, on both systems.
