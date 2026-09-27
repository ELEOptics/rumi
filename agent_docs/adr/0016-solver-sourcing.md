# ADR-0016: Solver sourcing: in-house on faer and spade, permissive sources to read, GPL tools as subprocess oracles

Status: proposed
Date: 2026-09-27

Confirms ADR-0006. Also confirms ADR-0005, and ADR-0003 and ADR-0004 with one caveat on `ruststep`.
Evidence: `agent_docs/knowledge/10-solver-options.md` (E1-01, E1-04; plan #25 M1, issues #26–#28).
The human decides it at the M1 demo of plan #25.

## Context
ADR-0006 was accepted on plan #4's walking skeleton with E1-01's research still owed: build FEM in-house
or source it. E1-01 has now surveyed sparse solvers, FEM frameworks, meshers and CAD/STEP readers
(licences checked against upstream on 2026-09-27) and timed faer from 10^3 to 10^5 DOF. Every mature
solver, framework and tet mesher with the reach rumi needs is GPL, AGPL or LGPL, except MFEM (BSD-3, a
C++/MPI stack) and faer (MIT). No Rust FEM crate or tet mesher is mature and maintained.

## Decision
rumi keeps building its solvers in-house, clean-room, on a small set of permissive Rust dependencies:
faer 0.24 for sparse Cholesky, LU and CG (ADR-0006), spade for 2D constrained Delaunay in the surface
and axisymmetric meshers, and robust behind `rumi-predicates`. Element formulas and quadrature may be
read and ported from MFEM (BSD-3) and fenris (MIT/Apache-2.0); STEP-to-B-rep mapping from truck and
foxtrot; mesher algorithms from papers (Si 2015, Shewchuk, Cheng–Dey–Shewchuk, the HXT papers). GPL-family
tools run only as pinned subprocesses exchanging files: Gmsh 4.15.2 as the temporary mesher and mesh
oracle (ADR-0005), OCCT 8.0.1 through pythonocc-core 8.0.1 as the CAD oracle (ADR-0004), CalculiX as the
FEM cross-check for E6-06 (#37) with Elmer as its fallback. `rumi-step` depends on `ruststep` only if
E1-03 shows it parses the fixtures and ABC models; otherwise rumi writes its own Part 21 reader for the
geometry and topology subset `rumi-brep` needs.

## Alternatives
- Depend on a Rust FEM crate (fenris, tpt-fem, vcad-kernel-fea): fenris unreleased since 2023-09 and not
  for general use by its own README; the others are one release old, and tpt-fem links UMFPACK (GPL).
- Link MFEM (directly or through mfem-rs): lawful, but a C++/CMake/MPI build for a Tet4/Tet10
  thermal-elastic scope; mfem-rs pins MFEM 4.6 and is stalled. Read it instead.
- Link SuiteSparse (CHOLMOD, UMFPACK, KLU) through russell_sparse or suitesparse_sys: GPL or LGPL.
- Depend on a tet mesher: none permissive exists (Gmsh GPL, TetGen AGPL, Netgen and MMG LGPL); the
  permissive Rust 3D crates are unconstrained Delaunay only.
- Keep Gmsh (and its OCCT) as the permanent mesher and STEP reader: rules out owning mesh quality and
  face tags, as ADR-0005 already says.

## Consequences
- rumi owns verification of everything it builds: analytic benchmarks, MMS and the subprocess oracles
  (E5-05, E6-05, E6-06, E3-08, E4-11) carry the correctness case.
- Two single-maintainer dependencies sit under the core (faer, spade). Each stays behind rumi's own
  functions so a swap touches one crate.
- Large 3D elasticity (past about 10^5 DOF) needs nested-dissection ordering or AMG-preconditioned CG,
  neither in faer 0.24; kryst (MIT) is watched.
- `ruststep` is experimental by its own README, unreleased since 2024-09 and ships no AP242 schema: E1-03
  may end in an in-house Part 21 reader, which grows E3-06.
- `06-licenses.md` needs E1-02's correction pass: ruststep is Apache-2.0 only, foxtrot MIT OR Apache-2.0,
  MMG LGPL-3.0+; Netgen, pythonocc-core and the meshing and STEP crates found here are missing.
- Revisit if: faer or spade stops being maintained; a permissive, maintained tet mesher or FEM crate
  appears; direct and CG solves stop fitting the problem sizes; or the human answers an open question
  below in a way that opens a new source.

## Open questions for the human (M1 demo)
Each has a default that holds until the human decides otherwise.
1. **MUMPS as a subprocess oracle.** MUMPS 5.9.1 is CeCILL-C (a file-level copyleft, LGPL-like). It is
   never linked. May it run as a subprocess oracle for large sparse solves? Default: no; not needed while
   faer handles plan #25's sizes.
2. **rsparse's provenance.** rsparse 1.2.1 is labelled MIT but its README names CSparse (LGPL-2.1+) and
   Davis's book as sources. Whether it translates CSparse can be settled only by reading its source, which
   no agent does without the human's say (ADR-0002). Default: not used, not read.
3. **deal.II's new licence.** deal.II's LICENSE.md now offers Apache-2.0 WITH LLVM-exception as well as
   LGPL-2.1-or-later, but relicensing issue dealii/dealii#16665 is open and some files keep their own
   licence. CLAUDE.md and ADR-0002 list deal.II as do-not-read. Amend ADR-0002 to allow reading the
   Apache-licensed files? Default: stays excluded.
4. **weka and tritet (Triangle).** weka 0.1.0 is an MIT-labelled "pure-Rust port of Shewchuk's Triangle";
   tritet 3.4.0 is MIT-labelled and compiles Triangle's C code (AGPL with its TetGen feature). Triangle
   "may not be sold or included in commercial products without a license". Confirm both stay excluded,
   and that a port of a restrictively licensed program is treated like the program. Default: excluded.
