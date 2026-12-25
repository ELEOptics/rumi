# 16. Why fetched NIST parts mesh under the 15 degree bar (2026-12-25)

Roadmap row `under-bar-census`: a diagnosis, no product code and no spec change. Every cause below is confirmed by changing
that one thing on a part, or is marked as a guess. Issue numbers are `ELEOptics/rumi`'s.

**Base for every row:** `main` at 477e5e97 (with the edge limit of CR #3445), element size 0.05 of the diagonal, bar 15 deg. Angles repeat exactly between runs; CPU seconds vary by up to a third with the host's load, so gains in time are only compared within a run.
**33 fetched parts:** 18 under the bar, 10 pass, 2 are twins of a part listed (ctc_01 rd of ap203, passes; ctc_03 rc of ap203, under), 3 stand apart (end of this note).
**Time:** 16 of the 18 also take 159 to 3,710 CPU s, over the tier's 120. Only the two ctc_03 parts are inside it. So lifting an angle alone turns none of the 16 into a tier pass.

## The table

"Side" = the shortest surface side at the worst place, against an element size of 4 to 58 mm. Faces are brep numbers.

| Group | Part | Worst angle, deg | CPU s | Where the worst tets sit |
| -- | -- | -- | -- | -- |
| 1 clump on a sound surface | ctc_02 e2 | 1.27 | 795 | corners of faces 411/5/542/545/6/630/94 and 13/18/411/522/532/626/95; side 1.25 and 1.10 mm |
| 1 | ctc_02 rc | 3.78 | 831 | corner of faces 137 to 140, side 1.49 mm; edge 21/24, side 0.65 mm |
| 1 | ftc_11 e2 | 3.96 | 614 | edges of faces 0/1/6, side 0.017 mm; 0/1/2/6, side 0.016 mm |
| 1 | stc_08 e3 | 6.60 | 692 | edges 59/60, side 0.26 mm; 52/53, side 0.27 mm |
| 1 (older log, a guess) | stc_07 e3 | 5.00 | 3,710 | along face 164; also 77, 81 |
| 1 (older log, a guess) | ftc_07 rd | 6.51 | 3,590 | along face 11; also 3, 31, 39 |
| 1 and 2 | ftc_08 e2 | 4.36 | 608 | worst: faces 123/124/126/94, surface angle 1.2 deg, side 0.099 mm; next (7.47): edge 207/9, sound surface |
| 1 and 2 | ftc_08 rc | 8.08 | 891 | worst: faces 135/61/82/83, surface angle 1.6 deg, side 0.135 mm; next (9.19): edge 59/60, sound surface |
| 1 and 2 | ctc_05 e1 | 8.96 | 159 | worst: face 35, sound surface, side 0.15 mm; next (9.56): faces 10/110/112, surface angle 5.0 deg |
| 2 thin corner | ctc_04 ap203 | 1.56 | 555 | 4 corners at (+-130 or +-60, 225, -40), faces 1/136/300 and 298; surface angle 0.56 deg, side 0.005 mm |
| 2 | ctc_04 rd | 2.91 | 476 | same corners, faces 393/399/469 |
| 2 | ctc_04 e1 | 3.13 | 500 | corner 411/412/428/430, surface angle 0.68 deg, side 0.004 mm; then the same corners as rd |
| 2 | ctc_05 rd | 6.90 | 163 | strip of face 79 between 78 and 80, surface angle 0.24 deg, side 0.031 mm |
| 2 | ftc_06 rd | 8.03 | 160 | corners of faces 17/5/8/97 and 17/7/8/94, surface angle 0.83 deg, side 0.003 mm |
| 2 | stc_06 e3 | 10.58 | 160 | the same kind of corner, faces 17/5/8/100 and 17/5/7/107 |
| 2 | ftc_06 e2 | 11.45 | 170 | corners of faces 127/87/88 and 127/91/92, surface angle 1.6 deg, side 0.011 mm |
| 3 thin plate | ctc_03 e2 | 9.54 | 25 | the 1.9 mm plate, faces 64/68; 57 tets in 16 places |
| 3 | ctc_03 ap203 | 12.44 | 33 | the same plate, faces 7/8; the worst tet has all four corners on the boundary |

## Causes, and what was tested

**1. Clumps the volume refinement leaves against the walls (4 parts, 3 more in part, 2 by older logs).** STEP FOUND, FIX NOT FOUND.
- The surface there is sound (20 deg or more) and the wall is thick. The clumps are there before the improvement starts.
- Refinement wants a point to break a bad tet, the point lands too close to a frozen wall, it is refused, and the tet is left for good. Round the worst places, the tets under 5 deg that had their point refused: ftc_11 e2 98%, stc_08 e3 99%, ctc_05 e1 90%, ctc_02 rc 78%.
- Changing that step did not help. Three nearer points tried after a refusal: stc_08 6.60 to 5.25, ftc_11 e2 3.96 to 3.35, ctc_05 e1 8.96 to 5.13, ctc_02 rc 3.78 to 4.30. Refusal test off: stc_08 6.60 to 0.17, with 40 times the bad tets. So the test is right.
- Improvement then adds nodes to the clump and never takes one out. Adding fewer (only on tets under 15 deg, 25 today) helped 10 of 12 parts, left 1 the same and made 1 worse; none reached the bar (best in this group: stc_08 6.60 to 9.63). Adding none is much worse. That taking nodes OUT would clear the clumps is a GUESS.

**2. Corners where two edges of a face run into each other at almost no angle (7 parts, 3 more in part).** CONFIRMED on ftc_06 e2; it is in the files' own geometry, and it is issue #3369.
- The surface mesher keeps splitting the thin strip behind such a corner to reach 20 deg, which it can't. That leaves sides down to 0.003 mm and triangles under 1 deg.
- Leaving the strip alone (one rule changed): ftc_06 e2 11.45 to 15.51, a pass by half a degree, 184 CPU s against 170 to 201; ctc_05 rd 6.90 to 12.57, 215 against 163 to 214; ftc_06 rd 8.03 to 2.36, WORSE; ctc_04 rd 2.91 to refused (recovery: a point on an edge of face 400 falls on a node). Not run: stc_06, ctc_04 ap203 and e1, ftc_08, ctc_05 e1, and the parts that pass today.

**3. A plate thinner than the element (2 parts).** SUPPORTED: half the element size gives ctc_03 e2 9.54 to 14.66 and ap203 12.44 to 14.10, 3 and 1 tets left under the bar, 115 and 123 CPU s against 40 and 52. Close, not over.

**Ruled out: the stall rule (CR #3299) ending improvement too early.** With it off, on 7 parts, none reaches the bar:

| Part | Angle | CPU s |
| -- | -- | -- |
| ctc_03 e2 | 9.54 to 14.58 | 25 to 88 |
| ctc_03 ap203 | 12.44 to 12.44 | 33 to 85 |
| ftc_06 e2 | 11.45 to 11.49 | 170 to 189 |
| ftc_06 rd | 8.03 to 11.16 | 160 to 207 |
| stc_06 e3 | 10.58 to 11.46 | 160 to 205 |
| ctc_05 e1 | 8.96 to 11.10 | 159 to 1,224 |
| ctc_05 rd | 6.90 to refused as an invalid mesh (#3457) | 163 to 1,337 |

ctc_03 e2 is the one part where the rule costs a lot, and it is cheap there.

## Refused or over budget
- ctc_02 ap203: refused at the surface, edge 331 is off face 367.
- ftc_07 e2: refused at the boundary check, the last step, in a run with no budget (rumi-aa970ad-1225-133536): a flat patch of brep:203 is not tiled (#3463). Not traced. It took 6,088 CPU s for two full tries, with the thin-wall cap and without; recovery alone is 1,093. The rejected mesh was at 1.87 deg.
- ftc_08 e1-tg: the file has no exact geometry.

## What follows from it

- **No rule change came out of it.** The best tested change brings 1 of 18 parts over the bar and turns another from a mesh into a refusal.
- **Group 1 is the only one with no bad geometry behind it.** The director chose a throwaway prototype there (2026-12-25): `improve` may take a node out of a clump, on ftc_11 e2, stc_08 e3 and ctc_02 rc. It has to beat what fewer insertions give (5.95, 9.63 and 5.17 degrees).
- **The budget comes first for a tier pass.** 16 of the 18 are over it.

Farm jobs: rumi-7169454-1225-092334, rumi-9706beb-1225-105309, rumi-46a4d29-1225-123403; for the two rows marked "older log", rumi-c40a239-1224-112850 and rumi-b229cc8-1224-125042. The probes were scratch commits, not kept in the repo.
