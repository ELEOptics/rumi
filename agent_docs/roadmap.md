# Roadmap: rumi v1

Status: active
Goal: the geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance) analysis, driven by agents:
STEP + materials + loads in; temperature and displacement fields on tagged faces out, every result reproducible. phos-core (`ELEOptics/phos-core`,
formerly aurora) holds the optical half (ADR-0014); phos runs the chain (the user's 2026-12-07; row `mirror-under-load`'s ADR): it calls rumi and hands the field export to phos-core, which links no rumi crate. Architecture and data flow: `README.md`. v1.1 (R8–R11, the user's 2026-12-05): transient thermal, hex lenses in a tet barrel, bolt pretension, the mesher corpus. v1.2 (R12–R17, the user's 2026-12-07): STOP for Phos.
ADRs: 0001–0034 and 0037–0046 (0043 and 0044 accepted on plan #1772, 0046 `proposed`, all three in PR #1791; 0001, 0002, 0003 and 0008 superseded in part by 0015, 0013, 0028 and 0014). 0006, 0007, 0009–0021 and 0023–0034 and 0037–0040
accepted (0037: the import uncertainty ceiling, at Z's M1; 0038, 0039 and 0040: a Steiner point on a protected tag as the last resort, pre-flips of same-tag diagonals, coplanar patches as one facet, at W's M2 on #1323; 0033: rational B-splines read, at Y; 0034: corpus tiers, at X's M1 on #1505; 0029 and 0030: B-spline mass properties match OCCT and Onshape to 1e-2, accepted at Q's M3 on #1019 and #1042;
0031: the per-face CDT's orientation and in-circle decisions are spade's, ADR-0007's one exception, and 0032: an untagged face
meshes under `brep:<face index>`, both accepted at T's M2 on #1135; 0003, superseded in part: port the ON_Brep data model, go at O's M1 #801, its `rumi-step`-on-`ruststep` clause replaced by 0028's own Part 21 reader; 0026: a `BrepChecker` taken by `BrepBuilder::new`, debug builds
check after `build()` and every mutator; 0027: per-entity tolerances, widened by `build()` to the gaps it finds; 0016: in-house solvers on faer, CalculiX as the external oracle; 0017: aurora renamed phos-core; 0018: field export;
0019: mount idealizations; 0020: materials by value; 0021: the validate check list grows; 0023: the triplet's optical faces are
phos-core's interface indices `opt:0`–`opt:5`; 0024: quadratic tets as mid-edge arrays beside the corner arrays, accepted at
K's M1; 0025: every run fragments at an import boolean tolerance, `heal.json` the per-file override, accepted at M's M1 after
its no-go #685 and CR #686); 0022 accepted at M1's verdict of row I (CAD healing v1: the scripted triplet fixture now, healing as a later row);
0004 accepted (its oracle half at P's M1); 0005 `proposed` until the rows that exercise it give a verdict. 0041 accepted
at AA's M1 on #1771 (`healed-apart`); 0042 `proposed` (the import redesign: analytic surfaces in their own parameters,
gaps measured and not gated) with row AD's Verdict (plan #1994; the user's `go3, question3, count-healed`, 2026-11-13):
its part 3 was built by row AE under its own ADR, 0045 (accepted 2026-11-17, PR #2062), which supersedes 0037's and 0041's
`read` ceiling; its parts 1 and 2, on the user's `go` of 2026-11-16 (AF's question 3, PR #2071), are rows AG, AH and AI, each
rewriting the part it builds while `proposed`, AI accepting it.

The one living roadmap of this repo: the only agent_docs artifact edited and appended as work lands. The
planner scopes the next plan from it; the orchestrator ticks the plan's row at plan end. A goal that needs
several plans is a set of rows in Plans that share a Topic cell. Done rows, done outcomes and old log entries move to
`roadmap-history.md` (`director/roadmap-archive.sh`); a row's full scope is its `### <key>` entry under `## Row notes` there. This file is over the workflow's 60,000-byte cap by the user's choice (2026-12-07: completeness before the cap): a `/roadmap` run reports the size line `roadmap-archive.sh` prints and cuts nothing for it; the per-cell caps hold.

Migrated 2026-10-04 from `agent_docs/roadmaps/rumi.md` (issue #1). Outcome ids R1–R7 are that file's
row ids, so "R3" in plan #25, issues and ADRs still names the same goal; plan rows now take letters.

## Outcomes

What the roadmap delivers, each with the oracle its acceptance test will cite (`<kind> <source>`, kinds in
workflow.md TDD > Oracles). Agents propose the oracles; the user approves the column in one batch.

| ID | Outcome | Oracle | Plan |
| -- | -- | -- | -- |
| R8 | Transient thermal: `thermal_transient` steps implicit Euler at a fixed dt to the caller's output times; each output time is stored as a steady result (`structural_static` takes a run and a time), and one time-series field export holds every output time for phos-core | `closed-form` lumped-capacitance cooling and the slab series solution (Carslaw and Jaeger 1959, ch. 3); `property` first order in dt, and the long-time limit equals `thermal_steady`; `reference` CalculiX transient `*HEAT TRANSFER` on the same mesh; `user` phos-core reads the time-series export | AQ, AS, AT |
| R9 | Hex lenses in a tet barrel: `rumi-mesh-axi` revolves a lens cross-section into Hex8/Wedge6, tied to the tet barrel; thermal and structural fields on the `opt:` faces of the triplet, then the Cooke | `closed-form` patch tests (a constant gradient and strain exact on Hex8 and Wedge6); `property` MMS order (L2 ≥ 1.8, H1 ≥ 0.9, as R2); `reference` CalculiX `C3D8`/`C3D6` and the same constraint equations on the same mesh; `metamorphic` on each `opt:` face the hex run differs from the all-Tet10 value extrapolated from two sizes (Richardson) by at most twice the hex run's own change under one halving of its size (R9's band) | AP, AR, AU, AW, AX, AY |
| R10 | Bolt pretension: `structural_static` takes a tension on a tagged cut face through a bolt shank, shown on a scripted bolted joint; linear MPCs by elimination (ADR-0019 extended) carry it and R9's tie | `closed-form` shank stress F/A and the pretensioned bar; `reference` CalculiX `*EQUATION` and `*PRE-TENSION SECTION` on the same mesh; `user` the MPC ADR's verdict | AR, AU, AV |
| R11 | The in-house mesher scored on the corpus: per-model pass/fail, min dihedral, max aspect, count and time as JSON in the run dir, a regression check in the gate, failing inputs shrunk to `fixtures/repro/` (E4-11, E4-12) | `property` mesh checkers and quality thresholds (as R6); `reference` Gmsh on the same geometry; `property` each committed repro fails with its source's error kind in a fresh process, from its file alone, and is smaller than its source | AZ |
| R12 | A mirror under load: a flat solid mirror on an edge support and on three points, under its own weight and under a front-to-back gradient, gives the displacement of its optical face for Phos's first run of the chain. | `closed-form` a simply supported plate under its own weight, with the shear term (Timoshenko and Woinowsky-Krieger 1959); `closed-form` a free plate with a linear gradient bows to curvature alpha dT / h with no stress; `reference` CalculiX on the same mesh for three points | mirror-under-load |
| R13 | The field export carries what the optical half needs: stress, and the fields inside each region, additive to ADR-0018's form. | `property` the export round-trips every field and a version 1 reader still reads it; `closed-form` a constrained bar's stress E alpha dT, and a disc in diametral compression (stress difference 8P / (pi D t) at its centre), read back from the export; `user` phos-core reads it | export-fields, loads-by-face |
| R14 | Thermal and material reach: loads on any named face (a fixed temperature, flux, power, a film, pressure), a heat source given as a field, gravity per region, a joint's conductance, a bond layer, anisotropic materials and expansion as a curve. | `closed-form` a wall with a joint resistance, a rod with a flux at its end, a slab with a source decaying as exp(-a x) between two fixed faces, a window under pressure (Roark), free expansion per axis and as the integral of alpha dT, the bonded layer's apparent modulus (Gent and Lindley 1959); `reference` CalculiX on the same mesh (`*ELASTIC, TYPE=ORTHO`); `property` turning the material frame and the part together changes nothing, and every `rumi-materials` record names its source, validity range and uncertainty | loads-by-face, interface-layers, materials-2 |
| R15 | The kinematic level and survival margins: each rigid part's motion on its seats under temperature and gravity, the preload kept or lost, and the stress in glass and bond against an allowable; at the finite-element level, the peak tensile stress per region. | `closed-form` a spacer's growth alpha L dT, and a lens rolling on its seat about that surface's centre; `closed-form` Lamé's shrink fit of a disc in a cooled ring, Yoder's seat contact stress and preload change with temperature; `property` a 3-2-1 mount leaves no free motion, and a seat that goes into tension is reported | kinematic, export-fields |
| R16 | Modes and vibration: natural frequencies and shapes, and a base-shake spectrum to the RMS motion of each tagged face. | `closed-form` a cantilever's and a free bar's frequencies, and Miles' equation for one mode under a flat spectrum; `reference` CalculiX `*FREQUENCY` on the same mesh; `property` the modes are orthogonal in the mass matrix | modal |
| R17 | The chain ships on rumi's own meshers: parts built from parameters carry their tags, an imported STEP's faces are matched to surfaces given by value, and no GPL program is needed to mesh a chain fixture. | `metamorphic` on each `opt:` face the in-house run is within R9's band of the Gmsh run, the band no narrower than the Gmsh run's own change under its last halving (the user, 2026-12-08: a run that barely changes otherwise gets a band below the reference's own error); `property` the mesh checkers and R6's quality thresholds; `closed-form` each generated part's volume and optical-face areas; `reference` OCCT through Gmsh for a STEP's matched faces (as R5) | own-meshers, step-faces |

## Plans

Order: the rows run in file order; a row becomes a plan (`agent_docs/plans/<n>-<slug>.md`) only when it is next. Row letters and the Plan column: `agent_docs/agents/workflow.md`, Artifacts (Roadmap). Scope cites the backlog ids in Shared tables, which keep their E-numbers; a row's full scope is its `### <key>` entry under `## Row notes` in `roadmap-history.md`. AI (plan #2664 on MacMini1) and AO run side by side from 2026-12-05, AN (plan #2913, PR #2918) having merged on 2026-12-04; each row's `### <key>` note in `roadmap-history.md` lists its files, none shared (AO: `rumi-jobs`, `rumi-structural`, spec E2-04). Whichever plan merges second re-runs the gate (`workflow.md`, Plan end). v1.1 (AP to AZ, 2026-12-05): AP, AQ and AR share no file with AI, AO or each other, so a free Mac takes one now; AP, AS and AU all edit `rumi-fem`, never two side by side. Not on a row: E3-09 v2's named-face half (a `[HUMAN]` export with named faces first), E4-15, `hit` on the solver results (a CR on specs E2-04 and E8-01 first); E4-10 (Tet10 promotion) is on `own-meshers` and E3-09 v2's geometric half on `step-faces`. v1.2 (`mirror-under-load` on, 2026-12-07; Row notes `### STOP for Phos`): every row is pinned to Isaacs-MacBook-Pro and worked there by hand in sessions the user drives (the user, 2026-12-07: everything here; no mini plans or picks one, and a pinned row keeps its short name). `mirror-under-load` shares no file with AI or AP (a fixture, tests, an ADR), so it comes first; the rest wait on the rows their After cells name, and the rows that edit the same crates (`loads-by-face`, `interface-layers`, `materials-2`, `modal`: `rumi-thermal`, `rumi-structural`, `rumi-fem`) run one at a time. On that Mac only (the user's exception to the push rule, 2026-12-07), such a session pushes a v1.2 row inside a milestone without the full gate: each work item still passes `scripts/check.sh --fast`; the push needs a clean tree and a clean gitleaks scan and never goes to the default branch (`farm push`, a tool local to that Mac, in `~/code/farm`); the plan's PR body says its pushes are not gated in full. The full gate (`scripts/check.sh --full`) and the slow lane (validation too long for the gate; the first plan that has one names its command) run on the milestone's head at its end, on a mini over SSH when one has room (`farm gate`), green before the demo; a red is traced to the commit that turned it red, by `git bisect` between the last green head and the red one (`farm blame`), before it is fixed. Headless runs and the other Macs push through `scripts/push.sh` as before.

| Row | Plan | Topic | After | Scope | Exit criterion | Status |
| -- | -- | -- | -- | -- | -- | -- |
| AP | #2980 | rumi v1.1 |  | Hex8 and Wedge6 elements (R9; E5-07): `rumi-mesh` cells and quad boundary faces beside the tets (an ADR; phos-core's use of `VolumeMesh` checked first), `rumi-fem` shape functions, quadrature and both element matrices, `rumi-ccx` `C3D8`/`C3D6`. Scripted bricks only, no mesher. | Patch tests exact and R2's MMS orders on a scripted brick and a wedge column, thermal and elastic; a slender cantilever's tip deflection against Euler–Bernoulli at a stated element count through the thickness (locking measured; the ADR decides incompatible modes if it fails) and against CalculiX `C3D8` on the same mesh; no tet test changes; the ADR accepted | done 2026-12-08 |
| AQ |  | rumi v1.1 |  | Spec E5-06 (R8), spec only: implicit Euler at a fixed dt, the capacity matrix, output times stored as steady results (no restart), `structural_static` at a time, the time-series export (E7-09; Core, phos-core follow-up named). | `agent_docs/specs/E5-06-thermal-transient.md` approved by the user on its issue (ADR-0012), R8's acceptance tests named in it with their oracles; no code | next |
| AR |  | rumi v1.1 |  | MPC spike (R9, R10; E6-07): a knowledge note and a `proposed` ADR extending ADR-0019 to linear MPCs by master-slave elimination; a plan-folder prototype against CalculiX on a tied two-block mesh and a pretensioned bar. No production code. | The ADR's Verdict records, per case, the prototype's difference from CalculiX, which cards the pinned `ccx` takes (`*EQUATION`, `*TIE`, `*PRE-TENSION SECTION`), and a `C3D8`-to-`C3D10` tie's error in CalculiX alone (rumi has no Hex8 until AP); the user decides the ADR | next |
| AS |  | rumi v1.1 | AQ, AO, AP | Transient thermal (R8; E5-06): `rumi-fem` capacity matrix, `rumi-thermal` implicit Euler, the `thermal_transient` tool with output times in the run dir, a `rumi-ccx` transient step, the guide. | Spec E5-06's solver tests pass: lumped cooling and the slab series within the spec's bounds, first order in dt, the long-time limit equal to `thermal_steady`, CalculiX on the bar; a second call reproduces the run id | later |
| AT |  | rumi v1.1 | AS | Transient consumers (R8; E7-09): `structural_static` reads a transient run at a time; one time-series field export of every output time; the phos-core follow-up issue. | On the triplet, `structural_static` at an output time equals the run on that time's stored result; the time-series export round-trips every output time's `opt:` fields, additive to ADR-0018's form (no export test changes); phos-core's issue filed | later |
| AU |  | rumi v1.1 | AR, AO, AP | MPCs in the solvers (R9, R10; E6-07), as AR's ADR decides: `rumi-fem` elimination for elastic and conduction, a tie of two tagged faces in `rumi-structural` and `rumi-thermal`, `rumi-ccx` equations. | A tied two-block bar gives uniform strain and a linear temperature within the ADR's measured bound and matches CalculiX; a node constrained twice fails naming both constraints; ADR-0019's mount tests unchanged | later |
| AV |  | rumi v1.1 | AU | Bolt pretension (R10; E6-08): the scripted bolted joint (two plates, one bolt, a tagged cut face through the shank), a pretension load in `structural_static`, `rumi-ccx` `*PRE-TENSION SECTION`, the guide. | On the joint, shank stress within the registry bound of F/A and displacements matching CalculiX on the same mesh; the pretensioned bar's closed form; a cut face that does not split its solid fails with a typed error | later |
| AW |  | rumi v1.1 | AP, AI | Axisymmetric mesher (R9; E4-13): spec E4-13, then `rumi-mesh-axi`: a lens half-section mapped to structured quads (transfinite; no CDT) and revolved into Hex8, Wedge6 on the axis, `opt:` tags kept, hex checkers in `rumi-validate`. One triplet lens alone. | Spec E4-13 approved; each triplet lens meshes Hex8 with Wedge6 on the axis and passes the checkers, its volume and `opt:` areas within the chord bound of the closed forms; thermal and structural on one lens within R9's band of its Tet10 value | later |
| AX |  | rumi v1.1 | AW, AU | Hex lenses in the tet barrel, triplet (R9; E4-17): `mesh` builds the lenses with `rumi-mesh-axi` and the barrel in Gmsh Tet10 (the comparison run's mesher), tied at the lens-barrel faces; R3's fields from the mixed mesh. | On `triplet.step` the tied mesh passes the checkers; thermal and structural fields on `opt:0`–`opt:5` within R9's band of the all-Tet10 value and matching CalculiX on the same mesh; a second call reproduces the run id | later |
| AY |  | rumi v1.1 | AX | Hex lenses on the Cooke (R9): lens cross-sections from `rumi-brep`'s B-spline optical surfaces, the `heal.json` solids, the barrel in tets. | The Cooke's lenses that `heal.json` keeps mesh Hex8/Wedge6 tied to the barrel; fields on their optical faces within R9's band of the Tet10 value | later |
| AZ |  | rumi v1.1 | AI | Mesher corpus (R11; E4-11, E4-12): a scoreboard of `mesher: inhouse` over `corpus.rs`'s tiers as JSON in the run dir, a regression check in the gate on the committed tier, a minimizer writing `fixtures/repro/`'s existing dump format (an existing shrinker first: a new tool is the user's). | The committed tier's scoreboard runs in the gate and fails on a regression seeded in a test; the fetched tier's run stands in Facts; one failing input (the triplet at `size_mm` 5, #2816, if it still fails) is shrunk to a repro failing with the same kind | later |
| tube-refine |  | rumi v1.1 | AZ (`recover` on the thin tube, #3115) | The 200 mm thin tube through the frozen driver `refine_frozen_sized` (R17; E4-09, E4-10): R42's slender cantilever (outer radius 4 mm, bore 2 mm, mesh size 2 mm, `rumi-mesh-score --tube 200`) is refused with "refinement ended with the bad interior tet [811, 21087, 24416, 26339] left" once `recover` completes (AZ's 200 mm line, 2026-12-10). Find why the queue empties with a bad interior tet and fix it with the mesh of every tube the driver already finishes unchanged; then what the 200 mm profile shows (`recover`'s per-patch scans of every tet). Oracle: no bad interior tet left on the 200 mm tube; the 2 mm and 5 mm tubes' digests (`rumi-mesh-inhouse/tests/identity.rs`) stay identical. Added by the director, 2026-12-10. | The 200 mm tube meshes under R6's bar, or a written reason why not | next on Isaacs-MacBook-Pro |
| pole-face |  | rumi v1.1 | tube-refine (#3145) | The NIST pole-face refusals (R11, R17; E4-05 step 4): of the in-house mesher's 28 refusals on AZ's fetched NIST tier, 10 are "sized pole face wider than its chart". Measured (2026-12-11): every one is E4-05's 45-degree limit on a boundary normal's tilt from the chart's normal; the widest pole faces tilt 46.6 to 53.9 degrees on 8 parts (ctc_02, ctc_04 x2, ctc_05, ftc_08 x2, stc_08, stc_10) and 101 and 146 degrees on ftc_06 x2. The limit is in the approved spec, so its change is a CR for the user (60 degrees, and a named refusal for a face past a hemisphere); this row, without it: the chart lift that stops at a pole seed (Newton's Jacobian is singular on the pole; ctc_02 face 433, ctc_04_rd face 65, both under 45 degrees), and AZ's review backlog item that a process killed from outside is crashed, not over budget. The CR's code and the NIST rescore follow on lane-5 once the CR is approved. Oracle: each of the 10 parts meshes under R6's bar or refuses with a different, named reason; the 2 mm and 5 mm digests (`rumi-mesh-inhouse/tests/identity.rs`) and the committed-tier scores do not move. Added by the director, 2026-12-11. | The new NIST scoreboard is recorded in Facts | next on Isaacs-MacBook-Pro |
| round-cap |  | rumi v1.1 | pole-face | The step-6 boundary-piece split that does not settle (E4-05 step 6): with the pole-face limit at 60 degrees (CR of row pole-face), nist ftc_08 x2 and stc_08 are refused with "face <n> still asks to split a boundary piece after the round cap of 60" on faces without a pole. Find why the split rounds do not end, and fix it or name the limit. Added by the director, 2026-12-11; marked next by the director, 2026-12-11 (lane-5, #3146's follow-up). These parts reach step 6 only under CR #3147's 75-degree limit: measured with a trial limit in a scratch build or a test-only harness, production keeping 45 degrees until the user approves #3147. Oracle: each meshes under R6's bar or refuses with a different named reason; the 2 mm and 5 mm digests and the committed tier do not move. | ftc_08 x2 and stc_08 mesh under R6's bar, or refuse with a written, named reason | next on Isaacs-MacBook-Pro |
| step6-speed |  | rumi v1.1 | pole-face | Step 6 on an ordinary (u, v) face past the NIST tier's budget (R11; E4-05 step 6): with CR #3147's 75-degree limit, nist ctc_02, ctc_04 x2 and stc_10 run past 1800 CPU s against the tier's 90, the time in `refine::refine::<UvScale>` (a profile of ctc_04_rd, 2026-12-11). Measured as round-cap is, with a trial limit, production keeping 45 degrees until #3147 is approved. Find what step 6 spends the time on and fix it, or name the limit. Oracle: each finishes within the tier's 90 s or refuses with a named reason; the 2 mm and 5 mm digests do not move. Added by the director, 2026-12-11. | ctc_02, ctc_04 x2 and stc_10 finish within 90 CPU s or refuse with a named reason | later |
| mirror-under-load |  | rumi v1.2 |  | Mirror under load (R12; E1-10): a scripted flat solid mirror, Tet10 on the Gmsh path, on an edge support and on three pads (small tagged faces, `Mount::Face`), under its own weight and a front-to-back gradient; plate closed forms; the ADR that Phos calls rumi. No solver change. | R12's oracles green at a stated mesh, diameter-to-thickness ratio and support line, the change under two halvings recorded in Facts; the ADR (ADR-0014 superseded in part; what Phos passes and what it gets back) accepted by the user; no existing test changes | later on Isaacs-MacBook-Pro |
| export-fields |  | rumi v1.2 | `mirror-under-load`; AP (cells in the export) | Field export for the optical half (R13, R15's peak stress; E7-10; Core, ADR-0018 extended, additive): stress at the nodes of tagged faces; per region its nodes, cells, temperature, displacement and stress; the peak tensile stress per region; reactions at mounts. | R13's round-trip and bar oracles green; `version` stays 1 and no export test changes; phos-core's follow-up issue filed | later on Isaacs-MacBook-Pro |
| loads-by-face |  | rumi v1.2 | AS, AU (they edit `rumi-thermal` and `rumi-structural`); `export-fields` (R13's disc is read back from the export) | Loads on any named face (R14; E5-08, E6-09): a fixed temperature, flux, power or film on a curved face; pressure; a density per region for gravity; a heat source given as a field (absorbed power, from Phos). | R14's load oracles and R13's disc green; the mount and roller tests unchanged | later on Isaacs-MacBook-Pro |
| interface-layers |  | rumi v1.2 | AU (the tie), AS | Layers between two tagged faces (R14; E6-10; an ADR), on the tie's machinery: a joint's thermal conductance; a bond's normal and shear stiffness with its own expansion, for adhesives and elastomers. Done for v1.2 on a conformal interface split into node-matched face pairs (ADR-0067; the user, 2026-12-09); AU's tie adds a second source of pairs when it lands. | R14's joint and bond oracles green; AU's tie tests unchanged | later on Isaacs-MacBook-Pro |
| materials-2 |  | rumi v1.2 | AP, AS, AU (it edits `rumi-fem`'s element matrices, and the solvers that read a material) | Materials (R14; E2-07; ADR-0020 extended): a 6 x 6 stiffness with expansion and conductivity tensors in a material frame per region (composites, crystals), expansion as a curve over temperature, an uncertainty on each `rumi-materials` record. | R14's material oracles green; isotropic results unchanged | later on Isaacs-MacBook-Pro |
| kinematic |  | rumi v1.2 | `mirror-under-load` | The kinematic level (R15; E6-11; an ADR, a new crate): rigid parts on seats, bores and retainers given by value; each part's motion under temperature and gravity within its clearances; the preload's change, seat contact stress and bond stress in closed form; a seat in tension reported. | R15's oracles green; the crate names no optics type and links no solver crate | later on Isaacs-MacBook-Pro |
| modal |  | rumi v1.2 | AS (the capacity matrix's twin), AU | Modes (R16; E6-12; an ADR for the eigen-solver, a new dependency being the user's): a mass matrix, natural frequencies and shapes, a base-shake spectrum to the RMS motion of each tagged face by modal superposition; `rumi-ccx` `*FREQUENCY`. | R16's oracles green | later on Isaacs-MacBook-Pro |
| own-meshers |  | rumi v1.2 | AI, AW, AZ | The chain's meshes with no Gmsh (R17; E4-18, E4-10): parts from parameters (a mirror blank, a lens, a barrel, spacers, a retainer), which Phos passes and rumi's kernel builds as a tagged B-rep, `opt:` and datum tags from construction; in-house Tet10. Split when next. | R17's oracles green on the mirror and the Cooke barrel, but the STEP one | later on Isaacs-MacBook-Pro |
| step-faces |  | rumi v1.2 | `own-meshers` | A STEP's faces matched to surfaces given by value (R17; E3-09 v2's geometric half): an imported part keeps its `opt:` and datum tags on the in-house path, for Phos's `cad-import`. | R17's STEP oracle green | later on Isaacs-MacBook-Pro |

## Decision rights

Who decides what. The default below; change a row only with the user. Anything not listed goes one level up.

| Decision | Owner |
| -- | -- |
| How to implement an item inside its Files | worker |
| Split, CR triage, commit order, wave dispatch | orchestrator |
| Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan | director |
| Merge a plan PR that `director/merge.sh` accepts | director |
| Security triggers, superseding an ADR, deviating from this roadmap, changing an oracle or acceptance test, adding a dependency, disputes after two rounds | user |
| The form of the field export, an addition or a break, shown in the plan's PR (the user, 2026-12-07); a break still takes its change request (Core), and an export test it changes stays the user's | director |

## Design references

No UI outcome: the UI is phos's (ADR-0017; E9 moved there). A UI row added later names its reference here.

| Outcome | Reference | Baseline |
| -- | -- | -- |
| none |  |  |

## Kill criteria

Per row, the signal that makes the agent stop and ask the user whether to pivot. Measurable where possible.

| Row | Signal | Ask |
| -- | -- | -- |
| AP / R9 | After one CR, Hex8 or Wedge6 fails a patch test or R2's MMS order, or the cells need a breaking change to a `rumi-mesh` signature phos-core reads | a separate hex mesh type, drop hex (R9 cut), or continue? |
| AQ, AS, AT / R8 | The spec needs a breaking change to ADR-0018's export or spec E2-04's run layout; or after one CR first order in dt is not observed | drop the time series (structural at a time only), or continue? |
| AR, AU / R9, R10 | After one CR the prototype differs from CalculiX on either case beyond the mesh's own error, or CalculiX's own hex-tet tie is outside R9's band; AR passes 16 items (sized 4) | Lagrange multipliers (a solver change), pyramids at the interface, or continue? |
| AW, AX, AY / R9 | After one CR on the tie or the mesher, a field on an `opt:` face is outside R9's band of the all-Tet10 value (the user's pre-mortem, 2026-12-05) | pyramids (a conforming interface), keep Tet10 lenses and end R9 at AW, or continue? |
| AP to AZ | The row passes four times its planned items | cut the row's remainder, or continue? |
| all rows / R3 | a change that breaks ADR-0018's export or rumi's public interface, so that rumi and phos-core or phos need paired PRs, on more than one row (OQ-9; restated by the user, 2026-12-07: an addition an older reader ignores does not count) | reopen OQ-9 (merge the repos), or continue? |
| mirror-under-load / R12 | After two mesh halvings the plate's centre sag is more than 2% off the closed form (the defocus and spherical terms are read in Phos: its `chain-mirror / R39`) | hex elements first (AP, AW), a thick-plate closed form, or stop? |
| own-meshers / R17 | A chain fixture still meshes only with Gmsh when Phos would ship the chain | ship the first two levels, wait, or cut? |
| tube-refine / R17 | After one CR the 200 mm tube still ends `refine` with a bad interior tet, or a fix changes the 2 mm or 5 mm tube's digest | R42's cantilever on Gmsh for now, refuse long tubes with a named limit, or continue? |
| mirror-under-load to step-faces | The row passes four times its planned items | cut the row's remainder, or continue? |

## Shared tables

### Facts for later rows

phos-core's NURBS code (`phos_tools`, formerly `aurora_tools`: `geometry/nurbs` and `geometry/b_spline`; it also
uses phos-core's `bvh`, `error` and `sample`) moves into `rumi-nurbs` (OQ-1). `ELEOptics/ro-nurbs` (public)
wraps openNURBS, a possible oracle for the ON_Brep port (ADR-0003). phos-core is private (OQ-3).

Row AM's determinism measurement (plan #2794, #2799, 2026-12-03 on MacMini2; Gmsh 4.15.2, the pinned venv; head e77cacfc, release `rumi`; `rumi mesh` twice per case, each in its own empty runs root, `cmp` on every file of the run directory): `mesher: inhouse` on `bar.step` (`size_mm` 5) and on `triplet.step` (`size_mm` 1, a copy without its `.faces.json`, which in-house refuses), and `mesher: gmsh` on `bar.step` (`size_mm` 5): the run id is equal in both roots and every file is byte-identical (`mesh.vtk`, `tags.json`, `params.json`, `input.step`; Gmsh's `mesh.msh`, `mesh.py`, `names.json`) except `manifest.json`, whose only difference is `timestamp_unix_s` (the two calls fell in different seconds; the in-house bar pair happened to share one). No nondeterminism in either mesher, so no issue is filed. Not part of the measurement: `triplet.step` at `size_mm` 5 fails in-house with `internal: mesh-tet: 4 interior faces are not locally Delaunay`.

ADR-0028 (row P, 2026-10-16) decided E1-03: rumi's own Part 21 reader in `rumi-step`, no `ruststep` (its AP242 gap was the
reason, ADR-0016's flag; #903). From PR #850: Onshape's AP242 assembly chain (SR → SRR → ABSR, placements reached through
several SDRs) was missing from the E3-06 spec (CR #881) and took M4 four review rounds (CRs #947, #958), so a row that reads
other CAD exports budgets for more chain variants; rational B-splines and the torus are `Unsupported` until a fixture needs
them, and the closed-in-both-directions seam hint is wrong (#955); both read since row Y (PR #1379, 2026-10-30): the torus in its fillet form (closed in `u` only; a whole torus, and a seamless partial-turn concave face whose samples straddle the tube cut, #1404, stay typed `Unsupported`) and the `RATIONAL_B_SPLINE_*` complex instances (ADR-0033); #955 closed with AC (plan #1914: each rim hinted at its own vertex). OCCT writes a concave fillet's loop reversed, so `rumi-step` repairs one reversed loop per shell under a tight rule and `StepSolid::reversed_loops` counts them (#1396): a row reading other exports expects more. That plan ran 66 items against 16 planned, mostly review
and CR fixes: rows of its shape budget about four times their planned item count.

Row AE's baseline (plan #2051, #2052, 2026-11-14 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; a scratch export of head 1f0fabe whose `read_with` builds with `f64::MAX` as the edge and builder ceiling and whose `closure_limit()` reads `bounded`, as M1's read-path item will; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`): of the 33 files OCCT refused 1; of the 32 it reads, 32 matched (100%), 0 mismatched, 0 refused, healed column 0, no panic, and each file `Matched` before is `Matched` now. R5's 29 of 32 holds with 3 to spare. The six healed-column files all match under `read`, widened `<n>`, largest `<to>`, declared `<u>`: CTC 4 ap242-e1 3, 5.06e-2 mm, 5e-3 mm (10.12x); CTC 5 ap242-e1 16, 2.07e-2, 1.655e-2 (1.25x); FTC 6 ap242-e2 5, 2.546e-1, 1e-2 (25.46x); FTC 11 ap242-e2 24, 1.40e-2, 5e-3 (2.81x); STC 7 40, 5.19e-3, 5e-3 (1.04x); STC 10 16, 5.98e-3, 5e-3 (1.20x). Eight matched files widen past `MESH_CHORD` (0.01 mm): the four above that pass it (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 6 ap242-e2, FTC 11 ap242-e2) and CTC 2 ap203 (1.28e-2), CTC 2 rc (3.86e-2), CTC 5 rd (1.82e-2), FTC 7 ap242-e2 (3.46e-2); the other matched files stay under it (the unchanged ones as in row AC's run). Existing tests that fail with the ceiling gone, in a debug `cargo test --workspace`: `rumi-step` lib `an_off_surface_arc_widens_within_the_ceiling_and_refuses_above_it`, `bspline_cap_with_a_vertex_moved_is_refused_by_read_and_healed_by_read_healed`, `read_healed_has_no_edge_ceiling`, `the_solids_context_uncertainty_wins_over_another_contexts`, `the_declared_uncertainty_sets_the_import_ceiling`; `corpus.rs` `scores_a_tier_of_fixtures`, `off_surface_edges_widen_within_the_uncertainty`; `gap.rs` `gap_fixture_is_refused_and_occt_reads_it`, `gap_refusal_needs_the_moved_distance`; `report.rs` `read_refuses_an_edge_past_the_declared_value`; (`unclosable_periodic_loop_is_loop_not_closed` and the `rumi-mesh-surf` and `rumi-mesh-tet` tests pass; the 4 `rumi-ccx` tests fail only because `ccx` is not on the scratch PATH). Chord exposure at `Params::default()` (`MESH_CHORD` 0.01 mm): the fixtures the mesher tests read (bar, two_slab, cutters, overlap3, sphere, triplet at 1e-3 mm; the Cooke at 2e-3 mm) have a largest edge or vertex tolerance of at most 2e-3 mm, so the chord gate refuses none of them; `gap.step` reads at 9.99999999999979e-3 mm, under the chord by a rounding error, and the unmeshed `beyond_far.step` at 1.5e-2 mm is over it. AD's flipped copy (`seed.py make` on `nist_ftc_11_asme1_rb`) with the loop limit at `bounded` refuses `LoopNotClosed` on face 95 with gap 201.06 mm, which is 4 pi x 16 mm, two turns of its r 16 mm cylinder, in a debug and a release build; with that limit lifted (scratch) the debug build panics in `build()`'s checker (`loop-closure failed at brep trim 4: pcurve end is (12.566, 2.2e-16) from the next trim 0's start`, 12.566 = 4 pi rad) and the release build reads with `widened` empty and every edge at 1e-3 mm, because `widen_loop_closure` measures the 3D gap with the closed direction wrapped and sees 0: the two-turn hypothesis holds, so the loop-closure widening of #2059 must measure in the unwrapped parameters.

Row AE's end-of-row scoreboard run (plan #2051, #2061, 2026-11-17 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head f523dd6, after #2060): no panic. Of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 32 matched by `read` alone (100%), 0 mismatched, 0 refused, row AC's 26 matched and 6 refused before. R5's 90% (29 of 32) holds, 3 to spare. The six healed-column files (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 6 ap242-e2, FTC 11 ap242-e2, STC 7, STC 10) are all `Matched` by `read`, widened `<n>` (edges and vertices, unlike the baseline row's edges: FTC 11 ap242-e2's 44 is 24 edges and 20 vertices), largest `<to>`, declared `<u>`: 3, 5.06e-2 mm, 5e-3 mm (10.12x); 16, 2.07e-2, 1.655e-2 (1.25x); 5, 2.546e-1, 1e-2 (25.46x); 44, 1.40e-2, 5e-3 (2.81x); 40, 5.19e-3, 5e-3 (1.04x); 16, 5.98e-3, 5e-3 (1.20x). Over `MESH_CHORD` (0.01 mm): 8 of 32 (those four that pass it, CTC 2 ap203, CTC 2 rc, CTC 5 rd and FTC 7 ap242-e2). The run still fails `scoreboard_is_the_committed_tier` on the fetched directory (it asserts the committed tier's file list); the scoreboard print is the measurement. Kill check, AE / R5: not fired.
Row AG's end-of-row scoreboard run (plan #2171, #2186, 2026-11-18 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head c67d5cd, after #2185, `read` building the cone and torus as analytic surfaces): no panic. Of the 33 files OCCT refused 1 (outside the denominator); of the 32 it reads, 32 matched (100%), 0 mismatched, 0 refused, the same as row AE's end-of-row run. Over `MESH_CHORD` (0.01 mm): 8 of 32, as at AE. Still fails `scoreboard_is_the_committed_tier` on the fetched directory (it asserts the committed tier's file list); the scoreboard print is the measurement. Kill check, AG / R5: not fired (the scoreboard is not under 32 of 32).
Row AH's end-of-row scoreboard run (plan #2278, #2296, 2026-11-30 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head 35ab5cec (the merge of main, b3fa1250, then #2637), after #2567, #2569, #2576, #2577, #2578, #2597, #2598, #2599, #2609, #2610, #2636 and #2637, `read` lifting the analytic trims, except the fitted `closed_seam_trims` branch for a cone, sphere or torus face with a loop of two whole rims, at least one off-circle, kept by spec E3-06): no panic. Of the 33 files OCCT refused 1 (outside the denominator); of the 32 it reads, 32 matched (100%), 0 mismatched, 0 refused, the same as row AG's run and as the earlier run at 2c113ff5, over the same 7 files. Over `MESH_CHORD` (0.01 mm): 7 of 32 (CTC 2 ap203, CTC 2 rc, CTC 4 ap242-e1, CTC 5 ap242-e1, CTC 5 rd, FTC 7 ap242-e2, FTC 11 ap242-e2), against AG's 8 of 32 (FTC 6 ap242-e2 now widens 3.41e-3 mm, was 2.546e-1); an earlier run read 21 of 32 over it, from #2293 (60b3114f) until #2567. Still fails `scoreboard_is_the_committed_tier` on the fetched directory (it asserts the committed tier's file list; agent_docs/testing/README.md); the scoreboard print is the measurement. Kill check, AH / R5, each clause: not fired on turns, case rules and items; the mass clause's literal wording was exceeded and accepted. Turns: no loop closes to a count other than -1, 0 or +1 (`curve_free.rs::every_loop_closes_by_whole_turns` passes on the committed tier). Mass: `no_mass_residual_rises` passes and holds each residual to ADR-0047's or ADR-0052's figure floored at `MASS_OCCT_REL`, but three base figures in `curve_free.rs` were re-recorded upward, so the row's literal "exceeds today's figure" was exceeded: `nist_ftc_07_asme1_rd#0` 1.603e-6 to 1.605e-6 (CR #2369, accepted on #2370), `Cooke Triplet Barrel Demo#3` 1.234e-4 to 1.277e-4 (CR #2374, #2375; under AF's 3.562e-4) and `nist_ftc_10_asme1_rb#0` 3.089e-6 to 3.092e-6 (CR #2381, #2382); the user restated O3 and the exit to those figures on #2493. Case rules: every rule spec E3-06's "Gone" list names is gone (#2295); the rules it keeps (the poles, the period cut's anchor, the seam rules including `closed_seam_trims`' fitted branch) are the ones named in the spec, not a clause hit. Items: 83 work-item rows in the plan's M1 to M3 tables (34, 23, 26; the rows starting `| #` or `| [#`, reuse rows included) against four times the planned 21, 84: not reached (1 below).

Row AI's end-of-row scoreboard run (plan #2664, #2690, 2026-12-05 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head 6eaf33ee, after #2688 and #2689, `read` giving a full-turn face no seam edge): no panic. Of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 32 matched (100%) under the count rule `edges + turns` (`corpus.rs`'s scorer: faces equal and `v.edges - v.degenerate_edges == s.edges + s.turns`), 0 mismatched, 0 refused, the same as row AH's run. Over `MESH_CHORD` (0.01 mm): 7 of 32 (the largest widening per file: CTC 2 ap203 1.28e-2 mm, CTC 2 rc 3.86e-2, CTC 4 ap242-e1 5.06e-2, CTC 5 ap242-e1 2.07e-2, CTC 5 rd 1.82e-2, FTC 7 ap242-e2 3.46e-2, FTC 11 ap242-e2 1.40e-2), the same 7 as at AH. Still fails `scoreboard_is_the_committed_tier` on the fetched directory (it asserts the committed tier's file list; agent_docs/testing/README.md); the scoreboard print is the measurement.

Row AZ's fetched-tier scoreboard (PR #3115, 2026-12-10 on Isaacs-MacBook-Pro at load 150 to 165; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `rumi-mesh-score score --runs <dir> --jobs 4 --reference fixtures/fetched/nist/*.stp`, release, head f2ccd59a; size a twentieth of the bounding-box diagonal, 90 CPU s per model; 346 s wall): the in-house mesher meshes none. 0 pass, 0 under R6's bar, 5 over budget, 28 refused: 10 `not-implemented/rumi_mesh_surf::mesh: sized pole face wider than its chart`, 9 `mesh-surf face`, 7 `mesh-surf gap`, 1 `brep edge_tangent` (STC 7), 1 `size` (`nist_ftc_08_asme1_ap242-e1-tg`, whose size could not be taken; Gmsh was not run on it). Gmsh at the same size meshes 17, all under R6's bar (smallest dihedral 0.0 to 6.2 degrees), and refuses 15 (10 `GmshFailed`, 5 `InvalidMesh`). As on the committed tier (0 of 8 pass, Gmsh 5 under the bar), the surface stage refuses before the tet stage on 26 of the 28 refusals.

Row tube-refine's 200 mm line (PR #3145, 2026-12-10 on Isaacs-MacBook-Pro at load 15 to 68; `rumi-mesh-score score --tube 200 --cpu-s 18000`, release, head af0e3b90): pass at 2 mm, 68505 nodes, 262338 tets, smallest dihedral 23.6 degrees, max aspect 20.6, 2237 s wall. Before: on 843253c5 refused in the frozen driver after 1547 s (a sliver judged bad in the store's node order and not in its sorted key's); before #3115's `recover` speed-up, not finished in 4.5 h (the Phos lane). The 60 mm tube, which failed the same way, passes at 21.8 degrees.

`gh` colours its JSON output under `GH_FORCE_TTY`, and `CLICOLOR_FORCE` overrides `NO_COLOR`, so a `scripts/` row
that parses `gh` output sets both `CLICOLOR_FORCE=0` and `NO_COLOR=1`, as `scripts/check-immutable.sh`'s label check
does (plan #422: three review rounds, #450, #451).

`fixtures/step/triplet.step` is a different assembly from the Cooke, not a clean copy of it: its rims (r 12.43, 6.526, 9.81) and z ranges
are the Cooke's bounding boxes, which belong to the untrimmed BSpline optical surfaces; the Cooke's rims are r 9.500,
5.000, 7.500, and its Lens 2 is biconcave where the triplet's is convex (`12-cad-healing.md`, "Lens 2 at the
micrometre scale"; 2026-10-14). Its tests are self-consistent and stand. A row that compares triplet and Cooke
results, or reads the triplet as the Cooke, rebuilds it first (new expected values: an ADR and `tests-changed-approved`).

Since plan #659 (PR #665) `mesh.py` merges coincident nodes on every run, so a failed `fragment` bond can pass the
coincident-node checks (#711: with `fragment` stubbed out, `two_slab.step` still gives two volumes sharing 14 triangles
and no coincident node). A row that relies on bonding on the Gmsh path checks for shared interior triangles (as `cooke.rs`
and `triplet.rs` do), or has `mesh.py` report the merged-node count, not only that the checkers pass.

truck-geometry 0.5's `uuder`/`vvder` are wrong at degree 3 in the differentiated direction, rational or not (`11-quirks.md`,
#766; CR #760): a row that uses truck as a reference compares second partials against a central difference of its first
partials, with the step justified by a measured derivative bound (`NURBS_FD_STEP` 1e-6, CR #763, #771). phos-core keeps
its own NURBS copy until its plan switches the call sites (the user's, PR #737); the two copies drift from phos-core
`e7b5cc4`, the SHA `rumi-nurbs/README.md` records, so a row that changes `rumi-nurbs`'s public API checks that plan's state
first (Risks: API churn).

`BrepBuilder::build()` widens entity tolerances to the gaps it finds (ADR-0027), so a fixture broken on purpose is built and
then mutated: `Brep::move_vertex` is the only mutator so far, and `flip_trim`, `remove_face` and `set_trim_curve` from E1-06
wait for a consumer (plan #774, CR #803). A row that adds a mutator ends it with `debug_check` (ADR-0026: debug builds run
`rumi_validate::BrepChecks` after `build()` and every mutator, release builds do not).

A tool that calls a live service refuses every unknown argument from its first item, `--help` included: in plan #1077's M4 the
reviewer ran `tess.py --help`, which created seven Onshape scratch documents, and the refusals took five review rounds (#1193,
#1201, #1205, #1207; PR #1096). `rumi-mesh-surf` (plan #1077) meshes every fixture watertight from `rumi-brep`
entities with spade's CDT (ADR-0031) and `brep:<i>` tags on untagged faces (ADR-0032); the Cooke needed its edge-to-face
tolerance widened to `IMPORT_COOKE` 2 µm (CRs #1153, #1156: real exports carry micrometre gaps), and `closest_point` misses
on one of its edges (#1154, row U). Rows of T's shape ran four times their planned items again (19 planned, 67 items, 37 CRs).

Gmsh 4.15.2's `gmsh.algorithm.tetrahedralize` returns a strict subset of a point set's Delaunay tets (hull tets missing, no
Steiner point: 200 points, 1048 against 1131; 10^4, 65357 against 66410; #1290, PR #1237), so it is no reference for tet
sets or counts; a row that compares with Gmsh reads `mesh_step`'s meshes by quality, volume and recovered faces. `rumi-mesh-tet`
ran 5.4e7 tets/min on 10^5 uniform random points with random insertion order and no spatial sort (ADR-0005's first evidence,
release, MacMini2), fifty times the 1e6 `04-meshing.md` calls enough, so throughput is no constraint on the fixtures.
Rows of V's shape ran 40 items against 15 planned, the four-times budget a fourth time.

ADR-0042's spike (row AD, plan #1994, PR #2003) is in the ADR's Verdict, measured at `BASE` e1450ff, before AC's
reader changes. The user's verdict (2026-11-13): part 3 go, parts 1 and 2 after a question 3 prototype row, R5's bar
`count-healed` (30 of 32 with no ceiling, 94%, once part 3 makes the healed column the read). Part 3's test changes
need ADR-0011 and the user's `tests-changed-approved` label on that row's PR. AD ran 20 items against six planned.

### Open questions

Each blocks specific backlog items, not the roadmap.

| ID | Question | Default until answered | Blocks | Discussion |
| -- | -- | -- | -- | -- |
| OQ-1 | `phos-core` NURBS scope: curves only or surfaces? rational? derivative order? knot insertion? crate name/path? | **Answered 2026-09-26:** phos-core's NURBS code moves into rumi's `rumi-nurbs`; phos-core re-exports it (ADR-0014). Scope questions remain for E1-05; default: curves+surfaces, rational, 2nd derivatives, no knot insertion | E3-01 | If surfaces or second derivatives are missing, E3-01 grows by ~1 session; knot insertion is needed for trim splitting in healing (E3-10) and can be added in `rumi-brep` if phos-core lacks it. |
| OQ-2 | phos-core optical surface types and metrics | **Moved to phos-core** (ADR-0014) | E7-01 |  |
| OQ-3 | Is the downstream optics repo public? | **Answered 2026-09-26:** private and proprietary (ADR-0013); it calls rumi (ADR-0014) | E7-01 |  |
| OQ-4 | One monorepo or per-family repos? | **Answered 2026-09-26:** one private repo `ELEOptics/rumi` for the rumi crates | E0-01 |  |
| OQ-5 | Codename | **Answered 2026-09-26:** rumi, crate prefix `rumi-` (ADR-0015) | E0-01 |  |
| OQ-6 | Team: human lead + agents only? | Yes. Waves run one item at a time (`Parallel waves: off`, CLAUDE.md) | Sizing of every work item |  |
| OQ-7 | Coupling model | One-way: thermal → structural → optical (standard STOP); the optical step is phos-core's. Iteration is a later feature | E7-03 | One-way. Two-way iteration (deformation changes thermal paths) is rare in lens assemblies and deferred. |
| OQ-8 | Sample assembly | 3-element refractive lens, aluminum barrel, two spacers, one retaining ring. Human builds in Onshape, exports STEP to `fixtures/step/`. **Landed 2026-10-09** (commit 0409431): `Cooke Triplet Barrel Demo.step`, solids `Barrel`, `Lens 1`–`Lens 3`, `Image Plane`; no spacers or retaining ring | E1-07 | Built by human in Onshape; AP242 STEP with named faces if possible (face names become tags). |
| OQ-9 | Fold rumi into phos-core, or keep separate repos? | **Answered 2026-09-26:** separate repos; phos-core and phos depend on rumi only (ADR-0014, ADR-0017). Revisit if paired PRs become routine (kill criterion) | E3-01 |  |
| OQ-10 | Materials: rumi needs thermo-mechanical properties (E, ν, ρ, α, k, cp) for metals and glasses; phos-core has a glass database with optical properties (n, dn/dT) | **Answered 2026-10-06 (user on #187, ADR-0020):** by value. Every solver API takes properties by value per region; phos-core owns glass records and passes them by value; `rumi-materials` holds cited non-optical records looked up by name within a validity range, never a cross-repo key. (Adopted 2026-09-26 until then: one material name keyed both repos) | E2-03 | The name key is a brittle cross-repo interface: catalog spellings differ (N-BK7 / NBK7), vendor equivalents (Schott vs Ohara), renames and catalog versions, and temperature-range mismatches, all failing silently. Alternatives to weigh at the review: solver APIs take material properties by value so the name is only a convenience lookup; a stable material id (catalog + name + catalog version) with an explicit mapping table; phos-core supplying the full record. The E2-03 planner raises this with the human before scoping |
| OQ-11 | Exact reference for `rumi-predicates` (E2-06, R4's oracle): `rug` was named at approval, but it is LGPL-3.0+ (crates.io, 2026-10-06), which `deny.toml` denies by omission and the clean room forbids linking (ADR-0002) | **Answered 2026-10-28 (user on #1221, with V's spec E4-06):** `num-rational` 0.4 (MIT OR Apache-2.0) in `[workspace.dependencies]`, `rug` dropped (PR #1237). The default until then: `num-rational` (MIT/Apache-2.0): `BigRational::from_float` is exact for every finite `f64`, and a cofactor determinant in `BigRational` needs no scaling code; a new dev-dependency, so the user approves it with the answer | E2-06 | Alternatives: `rug` behind the subprocess boundary (a Python `gmpy2` or `fractions` oracle under `tools/`); or trust `robust`'s own tests and drop the reference. Changing R4's oracle is the user's (Decision rights); V's planner raises it before scoping E2-06 (E2-06 on V since 2026-10-27) |
| OQ-12 | `scripts/check-immutable.sh`'s hand-written awk lexer (its `fn` regex and `islit`) has one gap per review round: #358 (comments inside a multi-line `let`), #363 (a raw string ending in a quote), #365 (a nested `fn` ends the `-W` hunk), #350 (adjacent functions merged, fails closed), #448 (`vec![x; n]`, named constructors other than `new`/`from`, struct literals; plan #422's M3 review). Patch each, or match "a `let` read by an `assert_eq!`" structurally with ast-grep (MIT, tree-sitter Rust; review 2026-10-11 finding 11)? A new tool dependency is the user's | Patch only what fails open on a form the tree has (#349, row I, done); the five lexer gaps wait, none has a form in `crates/` that an assertion reads today | #358, #363, #365, #350, #448 | ast-grep adds a binary to every clone and the gate; the awk has 18 commits and 135 lines. The next plan that lists `scripts/check-immutable.sh` beyond #349 raises it before scoping |
| OQ-13 | R6's 15° bar: G4 asks a minimum dihedral above 15° over the whole mesh, but the frozen design keeps an exception (the barrel's needles at 1.0°, doc 14) and Gmsh, R6's reference, measured 11.1° to 15.0° on the same four solids. Restate R6 as every tet outside the exception at 15° or more with the exception at most 5% of the tets? | **Answered 2026-11-26 (user on #2471): `keep`**, R6 stays as written (above 15° over every tet). Asked by `Volume-mesher`'s planner before scoping (the user, 2026-11-22) | AK | Review 2026-11-22 finding 9: a kill row expected to fire is no signal, so the question is asked, not watched |

### Backlog

Work-item candidates per row. Ids are stable: ADRs, specs and knowledge docs cite them. The planner turns
the next row's items into work-item issues; an item tagged `[SPEC]` gets a spec work item first (ADR-0012).
Estimates are agent-sessions (one focused worker session ≈ half a day).

Legend: `[SPEC]` spec required; `[ADR]` ADR required; `[ORACLE]` needs oracle harness;
`[HUMAN]` needs human action (Onshape, decisions); `G` gate at end of epic.
Adjust estimates as we learn.

#### E0 — Foundation (G0)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E0-01 | Scaffold workspace: `Cargo.toml`, crates as each plan needs them, `scripts/check.sh` (the gate; replaces the `just` recipes). Partly done at adoption: workspace manifest and `check.sh` exist, no crates yet (`check.sh` skips cargo until one does) |  | OQ-4, OQ-5 | 1 |
| E0-02 | Gate additions to `scripts/check.sh` (the license scan and bare-`#[ignore]` check are in it since plan #4): predicate lint (grep for raw float compare near `orient`/`insphere`), tolerance and assertion diff (ADR-0011) |  | E0-01 | 1 |
| E0-03 | ~~`CLAUDE.md`, `CONVENTIONS.md`, ADR log seeded with 0001–0012, spec template, WI template~~ Done at workflow adoption (2026-09-26) |  | E0-01 | 1 |
| E0-04 | ~~Knowledge base import: move `docs/knowledge/*` from this bundle, verify links, add index~~ Done at workflow adoption (2026-09-26) |  | E0-01 | 0.5 |
| E0-05 | Fixture policy: what lives in repo (\<5 MB), what is fetched (ABC subset script, checksummed). Cut from plan #453 (no fetched fixture); its first consumer is E1-08's corpus ("Volume mesher"); P's E1-03 runs on the in-repo fixtures only. On row X since 2026-10-29 | [ADR] | E0-01 | 0.5 |

#### E1 — Research and specs (G1: human confirms solver sourcing and kernel port scope)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E1-01 | Deep research: open-source FEM/mesh/CAD options per `agent_docs/knowledge/09-research-backlog.md`; output `agent_docs/knowledge/10-solver-options.md` + a solver-sourcing ADR confirming in-house | [ADR] | E0 | 2 |
| E1-02 | License audit of the "read, port" rows of `agent_docs/knowledge/06-licenses.md` (openNURBS, truck, foxtrot, MFEM, Shewchuk, fenris) against upstream, plus the corrections ADR-0016 lists; linked deps are gated by `cargo deny`. Its ruststep, foxtrot and truck rows are corrected in P's E1-03 from `10-solver-options.md`; the full audit waits for a row that ports from MFEM or fenris |  | E0 | 0.5 |
| E1-03 | Evaluate `ruststep`: parse the fixtures (six AP214, one AP242; it ships AP201 and AP203 only); what `espr` generates from its AP214 EXPRESS; failure taxonomy; decide depend, fork or an own Part 21 reader for the `rumi-brep` subset. On row P since 2026-10-16, in-repo fixtures only | [ADR] | E0-05 | 1 |
| E1-04 | Evaluate `faer` sparse direct (LU/Cholesky) and CG+preconditioner on 100k-DOF synthetic systems; timings |  | E0 | 1 |
| E1-05 | Survey phos-core's NURBS code (`phos_tools::geometry::{nurbs,b_spline}`, `tools/src/geometry/` in its checkout) against OQ-1; write the move spec: what moves into `rumi-nurbs`, what stays (its `bvh`, `sample` coupling), how phos-core re-exports. On row N since 2026-10-15 | [SPEC] [HUMAN] | OQ-1 | 1 |
| E1-06 | ON_Brep port spec: entity set (Vertex, Edge, Trim, Loop, Face, Surface, Curve2d/3d), tolerance fields, orientation rules, what is out of scope (booleans, fillets). On row O since 2026-10-15 | [SPEC] | E0 | 2 |
| E1-07 | Sample assembly: human builds in Onshape, exports STEP (AP242) + parts (done 2026-10-09, commit 0409431, #132); agent writes `<stem>.faces.json` and `fixtures/README.md` with face-tag expectations (row G) | [HUMAN] | OQ-8 | 0.5 |
| E1-08 | Corpus: done on row X (ADR-0034: 8 NIST files committed in `fixtures/step/nist/`, 33 fetched by `tools/corpus/fetch.py` from `fixtures/corpus.toml`, checksummed; the ABC `corpus.yml` nightly is dropped, #1561's roadmap half). On row X since 2026-10-29 (from "Volume mesher") |  | E0-05 | 1 |
| E1-09 | ~~Evaluate `robust`~~ Settled by plan #4: `rumi-predicates` wraps `robust` (adaptive precision, exact fallback) |  |  | 0 |
| E1-10 | Mirror under load: the scripted flat mirror and the plate closed forms (row `mirror-under-load`) |  | E6-05 |  |

#### E2 — Core crates (G2)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E2-01 | `rumi-core`: units (Length, Temperature, Force, Angle, Stress), `Frame`, `Transform`, ids, error enum with `NotImplemented` | [SPEC] | E0 | 1 |
| E2-02 | `rumi-core::tolerance`: `DistTol`, `AngTol`, `ParamTol` newtypes; single registry module; doc comment per constant with unit and justification | [ADR] | E2-01 | 0.5 |
| E2-03 | `rumi-materials`: schema (E, ν, ρ, α, k, cp, validity range, citation; dn/dT is phos-core's, OQ-10); seed set of non-optical materials; lookup by name+temperature. No glass records, no TOML loader and no "every phos-core catalog glass resolves" test (ADR-0020) |  | E2-01 | 1 |
| E2-04 | `rumi-jobs`: run dir layout, manifest schema (`schemars`), content-hash cache, provenance DAG, `submit/status/result/cancel`. The cache (a hit reuses, never rewrites) and the outputs' hashes in the manifest on row AM since 2026-12-03; the rest done on rows A and L | [SPEC] | E2-01 | 2 |
| E2-05 | `rumi-validate` skeleton: `Validate` trait, report type (done, row F), debug-build auto-run hook (on row O since 2026-10-15: the first mutating consumer) |  | E2-01 | 0.5 |
| E2-06 | `rumi-predicates`: wrap the remaining `robust` predicates (incircle, insphere); property tests vs an exact reference (OQ-11; `rug` until the user answers it, LGPL-3.0+). On "Volume mesher" since 2026-10-06; `insphere` and its perturbed `insphere_sos` on V since 2026-10-27, `incircle` with E4-13 (review 2026-10-27 findings 2 and 7) | [ORACLE] | E2-01, OQ-11 | 0.5 |
| E2-07 | Anisotropic materials, expansion as a curve, an uncertainty per record (row `materials-2`) | [ADR] | E2-03 |  |

#### E3 — Kernel (G3: STEP → rumi-brep round trip matches OCCT on fixtures + 90% of corpus)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E3-01 | Move NURBS into `rumi-nurbs` per the E1-05 spec; tests against the oracle that spec approves (not `rug`: LGPL-3.0+). phos-core's side (re-export, switch the call sites) is an phos-core plan. On row N since 2026-10-15 | [HUMAN] | E1-05 | 2 |
| E3-02 | `rumi-brep` topology: port ON_Brep entities per E1-06; arena storage; Euler-Poincaré check in `rumi-validate`. On row O since 2026-10-15 | [SPEC] | E1-06, E2 | 3 |
| E3-03 | `rumi-brep` trims and pcurves: 2D curves in surface parameter space, loop orientation, trim ↔ edge sense; checker: loops close, senses opposite on shared edges. On row O since 2026-10-15 | [SPEC] | E3-02 | 2 |
| E3-04 | `rumi-brep` tolerance model: per-entity tolerances (Jackson 1995); ADR on global vs local. On row O since 2026-10-15 | [ADR] | E3-02 | 1 |
| E3-05 | `rumi-brep` queries: bbox, point-on-face, closest point (Newton on surface), face normal, edge tangent, mass properties by divergence theorem. On row Q since 2026-10-18 ("B-rep queries" since 2026-10-16) | [SPEC] | E3-03 | 2 |
| E3-06 | `rumi-step` reader: AP203/214/242 subset → `rumi-brep`; entity coverage table; unsupported → typed error; the analytic surface types O left (plan #774 Non-goals). On row P since 2026-10-16; the torus and rational B-splines on row Y since 2026-10-29; the ellipse, apex cone, seamless cylinder forms, torus cases, pcurve fits and the free-curve rule on row Z since 2026-11-02 | [SPEC] | E1-03, E3-03 | 3 |
| E3-07 | `step_import` client in `rumi-mesh-gmsh` (Gmsh's `occ` kernel, ADR-0004; done on row P, 2026-10-16); `heal` and `tessellate` wait for their consumers; timeouts; version pin | [ORACLE] | E0 | 1.5 |
| E3-08 | Oracle tests: for each fixture and corpus model, compare `rumi-step` vs OCCT on face count, edge count, bbox, area, volume (tolerances in registry). Counts (per solid, free curves excluded) and bbox on row P since 2026-10-16; area and volume on row Q since 2026-10-18 (they need E3-05's mass properties, and `step_import` to record them); the corpus half (the scoreboard, R5's 90%) on row X since 2026-10-29 | [ORACLE] | E3-06, E3-07 | 1 |
| E3-09 | Face tagging (v2 waits for a `[HUMAN]` named-face export). v1 on the Gmsh path (done, plan #60): solid names from `getEntityName` after fragmenting; face names from a human-editable map `<stem>.faces.json`, a point per face, since STEP face labels never reach Gmsh (spike #62: `Geometry.OCCImportLabels` gives no `$PhysicalNames`); both written to `names.json`. v2 from STEP names and colours plus a geometric fallback, after E3-06 |  | E4-04 (v1), E3-06 (v2) | 1 |
| E3-10 | Minimal healing: sew faces within tolerance, fix trim gaps, report what changed. On "Surface mesher" since 2026-10-16 (its consumer; E4-14 names it v2's healing); on "B-rep healing" since 2026-10-24 (split from T, plan #1077) | [SPEC] | E3-04 | 2 |
| E3-11 | Manual Onshape oracle procedure: human exports tessellation at fixed chord/angle tolerance for fixtures; stored as golden reference with ADR-guarded hashes. Since 2026-10-16: the mass properties (`props.toml`) on row Q (2026-10-18), through E3-05; the tessellation goldens on "Surface mesher" | [HUMAN] | E1-07 | 0.5 |

#### E4 — Meshing (G4: tet mesh of sample assembly with min dihedral > 15°, all optical faces tagged, passes all checkers)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E4-01 | `rumi-mesh` types: `SurfaceMesh`, `VolumeMesh`, tags, sizing field trait, IO (legacy VTK, MSH 4.1; XML or OBJ only when a consumer needs one, via `vtkio`) | [SPEC] | E2 | 1.5 |
| E4-02 | `rumi-validate` mesh checkers: conformity, orientation, manifoldness, watertightness, Euler, Delaunay property (a `rumi-mesh-tet` test helper on V since 2026-10-27, promoted to `rumi-validate` on AB since 2026-11-06; the rest done, row F), quality histograms |  | E4-01 | 1.5 |
| E4-03 | `inspect_mesh` tool: text report (worst 10 elements, histograms, components) ; quality fields (dihedral, aspect) as VTK cell data that `tools/render/render.py` draws. On "Agents" since 2026-10-06 (E8-02's `inspect`) |  | E4-02 | 1.5 |
| E4-04 | `rumi-mesh-gmsh` subprocess mesher, `mesher: gmsh`: the default and the fallback (ADR-0005 accepted on AK, 2026-12-01; #2696's roadmap half); documented GPL isolation |  | E4-01 | 1 |
| E4-05 | `rumi-mesh-surf` v1: per-face parametric-space CDT (Ruppert via `spade` (`ConstrainedDelaunayTriangulation::refine`)), curvature sizing, trim boundaries sampled to chord tolerance, edge matching across faces → watertight | [SPEC] [ORACLE] | E3-05, E4-02 | 3 |
| E4-06 | 3D Delaunay core: Bowyer-Watson with `rumi-predicates`, point location, symbolic perturbation for degeneracies; property tests on adversarial generators. On V since 2026-10-27 (`rumi-mesh-tet`, ADR-0005) | [SPEC] | E2-06, E4-02 | 3 |
| E4-07 | Boundary recovery (Si 2015): constrained facets/segments, Steiner insertion policy, recovery report. On W since 2026-10-29 (`rumi-mesh-tet`, on T's surface meshes) | [SPEC] | E4-06 | 3 |
| E4-08 | Delaunay refinement with sizing field (Shewchuk 1998 / CDS ch. 8); termination guarantees documented. On AB since 2026-11-06 (`rumi-mesh-tet`, on W's recovered meshes) | [SPEC] | E4-07 | 2 |
| E4-09 | Sliver handling: quality measure, perturbation/exudation pass, fallback to local remesh; report | [SPEC] | E4-08 | 2 |
| E4-10 | Tet10 promotion: mid-edge nodes projected to surface for boundary edges |  | E4-08 | 1 |
| E4-11 | (With E4-12 on row AZ since 2026-12-05.) Corpus scoreboard: per-model pass/fail, min dihedral, max aspect, count, time; JSON in the run dir; regression check in the local gate |  | E4-06, E1-08 | 1 |
| E4-12 | Auto-minimizer: shrink failing point sets / STEP entity sets to smallest repro; store in `fixtures/repro/` |  | E4-06 | 1.5 |
| E4-13 | `rumi-mesh-axi`: structured quad map of the half-section (2D CDT until 2026-12-05: a revolved triangle is a wedge, review finding 5) + revolve/sweep → Hex8/Wedge6 (on row AW since 2026-12-05, after E5-07) | [SPEC] | E5-07 | 2 |
| E4-17 | Hex lenses tied to a tet barrel (rows AX, AY) |  | E4-13, E6-07 | 3 |
| E4-14 | Healing before `fragment` on the Gmsh path: interference, gaps and unmeshable rims in real exports (E1-07); spike (row H, done: `12-cad-healing.md`, ADR-0022), then the prototype in `rumi-mesh-gmsh` (row M, "CAD healing", next 2026-10-13: ADR-0022 picked the scripted triplet fixture, row I, for v1). E3-10 is v2's in-house healing | [ADR] | E1-07, E4-04 | 3 |
| E4-15 | Hex prisms refine under `split` (#1774): `hex_prism_refines` and `sincos_hex_prism_refines` unignored (#1878; out of plan #1772's M2 by the user on #2157, in the Backlog by item 2 on #2230). On the exact prism the patch triangles overlap from between 40 and 100 nodes (review of PR #1791, on #1878). Not on a row: the frozen design runs no split code, so `Volume-mesher` decides whether `split` and its two ignored tests stay (review 2026-11-22 finding 3) |  | E4-08 |  |
| E4-16 | Surface mesher 2, the in-house surface source (`Surface-source`, the user's `inhouse` of 2026-11-21 on `Frozen-boundary-spike`'s go): `rumi-mesh-surf` bottom-up, every edge bisected to a maximum length, spade's angle limit and maximum area in each face with the added vertices lifted to nodes; the frozen volume step's input (doc 14, "Frozen boundary"). Spec E4-05 amended | [SPEC] | E4-05, E4-08 | 2 |
| E4-18 | Parts from parameters, tagged from construction (row `own-meshers`); a STEP's faces matched by geometry (row `step-faces`) | [SPEC] | E4-13 |  |

#### E5 — FEM core and thermal (G5: all analytic thermal benchmarks pass; MMS convergence order verified)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E5-01 | `rumi-fem`: element trait, Tet4/Tet10 shape functions and derivatives, Gauss quadrature tables, Jacobian checks | [SPEC] | E4-01 | 2 |
| E5-02 | `rumi-fem` assembly: DOF numbering, sparse COO→CSR, Dirichlet by elimination or penalty (ADR), Neumann/Robin integration on tagged faces | [ADR] | E5-01 | 2 |
| E5-03 | `rumi-fem` solve: `faer` sparse Cholesky/LU; CG+Jacobi/IC fallback; solver report (residual, time, nnz) |  | E1-04, E5-02 | 1 |
| E5-04 | `rumi-thermal` steady conduction: BC set per §2.3; typed load/BC model; result type with units | [SPEC] | E5-03 | 2 |
| E5-05 | Thermal verification suite: 1D rod linear, rod with generation, sphere with convection; MMS order test; tolerances in registry |  | E5-04 | 1.5 |
| E5-06 | Thermal transient (implicit Euler), time-step control, checkpointing to run dir (v1.1: fixed dt, no restart, 2026-12-05; rows AQ, AS) | [SPEC] | E5-04 | 2 |
| E5-07 | Hex8 and Wedge6 in `rumi-mesh`, `rumi-fem`, `rumi-ccx` (row AP) | [ADR] | E5-01 | 2 |
| E5-08 | Thermal loads on any named face: a fixed temperature, flux, power, a source field (row `loads-by-face`) | [SPEC] | E5-04 |  |

#### E6 — Structural (G6: patch tests, cantilever, free/constrained thermal expansion pass; MMS order verified)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E6-01 | `rumi-structural` linear elastic static: B-matrix, isotropic constitutive, body loads (gravity), traction on tagged faces, point loads via nearest node with warning | [SPEC] | E5-03 | 2.5 |
| E6-02 | Thermal strain load from `rumi-thermal` result on same mesh; reference temperature per material |  | E6-01, E5-04 | 1 |
| E6-03 | Mount idealizations: fixed, pinned, prescribed displacement, kinematic (3-2-1) via local frames and MPC/penalty (ADR) | [ADR] | E6-01 | 2 |
| E6-04 | Stress recovery: element stress, von Mises, principal; nodal averaging with flag |  | E6-01 | 1 |
| E6-05 | Structural verification suite: patch tests, cantilever, free plate ΔT, constrained bar ΔT; MMS |  | E6-02 | 1.5 |
| E6-06 | Cross-check vs open-source solver chosen in E1-01, run as subprocess on the same mesh; stored references | [ORACLE] | E6-05 | 1.5 |
| E6-07 | Linear MPCs by elimination, extending ADR-0019 (rows AR, AU) | [ADR] [ORACLE] | E6-03 | 3 |
| E6-08 | Bolt pretension on a tagged cut face; the scripted bolted joint (row AV) | [ORACLE] | E6-07 | 2 |
| E6-09 | Pressure; a density per region for gravity (row `loads-by-face`) |  | E6-01 |  |
| E6-10 | Interface layers: a joint's conductance, a bond's stiffness (row `interface-layers`) | [ADR] [ORACLE] | E6-07 |  |
| E6-11 | The kinematic level and its closed-form margins (row `kinematic`) | [ADR] [SPEC] | E6-03 |  |
| E6-12 | Modes and the base-shake response (row `modal`) | [ADR] [ORACLE] | E5-06 |  |

#### E7 — Fields for phos-core (was: STOP coupling and optics; most items moved to phos-core, ADR-0014)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E7-01, E7-02, E7-04–E7-08 | Moved to phos-core (ADR-0014, ADR-0017); ids stay reserved |  |  |  |
| E7-09 | Time-series field export of a transient run (row AT; Core) |  | E5-06 | 1 |
| E7-10 | Export: stress, the fields inside a region, reactions (row `export-fields`; Core) | [ADR] | E6-04 |  |
| E7-03 | Field export (done, plan #60, ADR-0018): temperature and displacement fields on tagged faces and elements, with frames, units and provenance, in a form phos-core reads (interpolation to an aperture grid is phos-core's) |  |  | 1.5 |

#### E8 — MCP servers, CLI, agent guide (G8: a fresh agent completes a thermal-structural run from `docs/agent-guide.md` alone)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E8-01 | MCP scaffolding on `rmcp` (pin it; its `#[tool]` macros and schemars schemas, no macro of our own), one job-backed long-call helper | [SPEC] | E2-04 | 1.5 |
| E8-02 | `rumi-mcp-geom`, `rumi-mcp-mesh`: import, tag, mesh, inspect |  | E8-01, E4 | 1 |
| E8-03 | `rumi-mcp-thermal`, `rumi-mcp-structural` |  | E8-01, E5, E6 | 1 |
| E8-04 | Moved to phos-core (ADR-0014, ADR-0017); id stays reserved |  |  |  |
| E8-05 | `rumi-cli` mirroring every tool; scripted end-to-end session in the local gate |  | E8-03 | 1 |
| E8-06 | `docs/agent-guide.md`: sequencing, failure modes, what to check after each step; contract tests |  | E8-05 | 1 |

#### E9 — UI spec (G9)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E9-01 | Moved to phos, the GUI over phos-core and rumi (ADR-0017); id stays reserved |  |  |  |

### Risks

| Risk | Signal | Response |
| -- | -- | -- |
| Surface mesher watertightness across faces | E4-05 oracle diffs on shared edges | Snap to shared edge samples first; edge-first meshing |
| rumi API churn breaks phos-core | phos-core follow-ups pile up after rumi changes | Public API is core (CLAUDE.md); additive changes; merge the repos if paired PRs become routine (OQ-9) |
| Agent test gaming | the gate's `#[ignore]` or tolerance diff fires | Reject PR; add to `agent_docs/knowledge/05-ai-failure-modes.md` |
| GPL contamination | `cargo-deny` or container scan finds GPL source | Purge, document, rewrite from paper |

The `ruststep`, sliver and material-key risks are kill criteria above.

## Change log

One bullet per entry (bare lines render as one paragraph). Newest first.

- 2026-12-09 (the user's second interview, engines lane, PR #3039): `interface-layers` is done for v1.2 on conformal interfaces split into node-matched face pairs, AU's tie being v1.1 and not merged; when AU lands its tie is a second source of pairs and the row's "AU's tie tests unchanged" is checked then. R17 on the Cooke barrel alone (the user's choice): the barrel cut out of the Cooke STEP as text reads, and Gmsh meshes it, but the in-house mesher's refinement fails its Delaunay check on it at 1.5 mm (`rumi-mesh-tet` `refine.rs`, a debug-build panic, 2026-12-09), so R17 still rests on the mirror and `triplet.step`; the fixture and the test wait for that defect's fix.
- 2026-12-08 (`/orchestrate` headless on MacMini2): Hex8 and Wedge6 elements done (plan #2980, PR #3002). `VolumeMesh` carries Hex8 and Wedge6 cells beside the tets (ADR-0058); conduction and thermo-elasticity are patch-exact with R2's MMS orders; rumi matches CalculiX `C3D8`/`C3D6`; full-integration Hex8 locks as predicted (tip 0.8906 of Euler–Bernoulli), and `Hex8::Incompatible` (opt-in, ADR-0059) reaches 1.0015. `Full` stays the default; Wedge6 locking is measured, not fixed.
- 2026-12-07: review (roadmap-reviewer, claude-opus-5-5)
  - 1: accepted in part: matching a STEP's faces leaves `own-meshers` for a row of its own, `step-faces`; R17 stays one outcome and keeps its OCCT oracle
  - 2: rejected: a source, a validity range and an uncertainty on each value is the user's interview answer, and Phos's R43 reads the uncertainty; R14 gains a `property` that every record names them
  - 3: accepted in part: gravity's direction is free today, so the row adds only a density per region; the source given as a field stays (Phos's absorbed power) and gains a closed form, the slab with a decaying source
  - 4: accepted in part: nothing cut; `export-fields` cites R15 for the peak stress it writes
  - 5: accepted in part: the base-shake spectrum is the user's scope (Phos's R42) and stays; R16 gains Miles' equation as its closed form
  - 6: rejected: the size is the user's choice (2026-12-07: completeness before the cap)
  - 7: rejected: an ADR is Core and needs a plan; `mirror-under-load` is the first v1.2 row, and a row for the ADR alone would be a plan of one item
  - 8: accepted: `mirror-under-load`'s three points are small tagged pads on `Mount::Face`; one fixed node is singular in a solid
  - 9: accepted: the 120-degree turn is gone; it was the draft's, not in the approved batch
  - 10: accepted in part: `mirror-under-load` states its diameter-to-thickness ratio and support line; this roadmap's kill row reads the centre sag and Phos's reads the defocus and spherical terms; the 2% is the user's
  - 11: accepted: R13's disc needs a load on a face, so it is `loads-by-face`'s, after `export-fields`
  - 12: accepted: the row leaves this roadmap; the criterion is the user's, read on Phos's dogfood barrel (Phos's `stop / R40`)
  - 13: accepted: the row leaves this roadmap; the 15-minute load case is run in Phos (its `stop / R15`)
  - 14: accepted in part: the director decides the export's form (the user, 2026-12-07); a break still takes its change request, and an export test it changes stays the user's
  - 15: accepted: `materials-2`, `modal` and `interface-layers` name every row that edits their crates, and the four rows that share crates run one at a time
  - 16: rejected: the user's choice is SSH from one Mac on the Tailscale net, not self-hosted runners; `git bisect` is named
  - 17: accepted: Phos passes the parameters and rumi's kernel builds the tagged B-rep; `mirror-under-load`'s ADR states what Phos passes and gets back
  - 18: accepted: a plan pushed under the exception says in its PR body that its pushes are not gated in full
- 2026-12-07 (`/roadmap`, interactive, update, from Phos's session): v1.2, STOP for Phos, added as R12 to R17, rows `mirror-under-load` (first) and `export-fields`, `loads-by-face`, `interface-layers`, `materials-2`, `kinematic`, `modal`, `own-meshers`, `step-faces`. All nine are pinned to Isaacs-MacBook-Pro and worked there in sessions the user drives (the user at approval: "everything here"; the minis run the milestone gates), so each keeps its short name. The user's answers: Phos runs the chain and calls rumi (`mirror-under-load`'s ADR supersedes ADR-0014 in part); the field export's form is the director's; OQ-9's kill criterion restated to breaking changes; Phos ships rumi's own meshers only (no GPL program in its installer); every oracle and kill criterion approved in one batch. Not chosen: radiation between surfaces, cryogenic data, imported FEA results. On Isaacs-MacBook-Pro only, a session the user drives pushes these rows without the full gate inside a milestone and runs it at the milestone's end (Plans, Order). The file is over the size cap by the user's choice: completeness first. The interview and what the code holds today: Row notes `### STOP for Phos`.
- 2026-12-06 (`/orchestrate` headless on MacMini1): Seam-free faces done (plan #2664, PR #2692). A full-turn cylinder, cone, torus, a whole sphere and a cap read with no seam edge, the mesher cuts them, and `boss.step` meshes (#2064). Row Y to AA's seam rules and E3-06's gone list have left `topology.rs`. ADR-0042 is accepted as built, and the scoreboard stands at 32 of 32. Exception: a sphere zone keeps its file seam (the user on #2945, backlog #2947), named in row AI's exit on the user's note on #2969. Two milestones: M1 took 3 review rounds, M2 took 4 (the last on the catch-up merge), with 14 M2 CRs accepted. The course check triggered mid-M2 and the user answered `continue`. Kill row AI / R5 not met.
