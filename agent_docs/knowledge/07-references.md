# References by topic (what each is used for)

## Delaunay and meshing
- Cheng, Dey, Shewchuk, *Delaunay Mesh Generation* (2012) — the standard text; 2D/3D refinement, slivers, proofs. Primary source for E4-06..E4-09 specs. E4-07: ch. 5, the flips (2-3, 3-2, 4-4) and the Schönhardt polyhedron (no tetrahedralization without a Steiner point); ch. 4, the Delaunay lemma (E4-06).
- Frey & George, *Mesh Generation: Application to Finite Elements* (2nd ed. 2008) — advancing front, boundary recovery.
- de Berg et al., *Computational Geometry* (3rd ed.), ch. 9 — 2D Delaunay basics.
- Thompson, Soni, Weatherill, *Handbook of Grid Generation* (1999) — structured/swept meshing (E4-13).
- Ruppert (1995), "A Delaunay Refinement Algorithm for Quality 2-Dimensional Mesh Generation" — 2D core.
- Shewchuk (2002), "Delaunay Refinement Algorithms for Triangular Mesh Generation."
- Shewchuk (1998), "Tetrahedral Mesh Generation by Delaunay Refinement," Proc. 14th Annual Symposium on Computational Geometry (ACM) — 3D refinement: encroachment of subsegments and subfacets, midpoint and concentric-shell splits, the radius-edge bound above 2 and its termination argument (E4-08; Cheng, Dey, Shewchuk 2012, ch. 8 is the same algorithm). Paper only. Sections: 4 PLCs and facets, 6 the algorithm (encroachment rules, separate 2D facet triangulations, exterior tetrahedra, Projection Lemma), 7 termination and grading (Lemma 3, Figure 12), 9 conclusions (small angles); read by #2218.
- Shewchuk, *Lecture Notes on Delaunay Mesh Generation* (Feb 2012 edition of the 1997 thesis; `people.eecs.berkeley.edu/~jrs/meshpapers/delnotes.pdf`), ch. 7 — the author's longer text of the 3D algorithm of the 1998 paper: Lemma 36, Projection Lemma 46, Lemma 47, Theorem 48, section 7.2.1 facet triangulations (read by #2218). Ch. 8 of Cheng, Dey, Shewchuk (2012) is not free on the author's page (chapters 1, 2, 9, 13 are); ch. 9 is read for Definition 9.3 (subpolygon encroachment, p. 195).
- Shewchuk (1997), "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric Predicates" — predicates (E2-06).
- Bowyer (1981); Watson (1981) — incremental insertion.
- Si (2015), "TetGen, a Delaunay-Based Quality Tetrahedral Mesh Generator," ACM TOMS — full 3D pipeline, boundary recovery (E4-07): edge recovery, then facet recovery, by flips, and Steiner points where flips fail. Paper only; do not read code (AGPL).
- Marot, Pellerin, Remacle (2019), "One machine, one minute, three billion tetrahedra" — parallel 3D Delaunay; performance ideas only.
- Cheng, Dey, Edelsbrunner, Facello, Teng (2000), "Sliver Exudation" (E4-09).
- Owen (1998), "A Survey of Unstructured Mesh Generation Technology."
- Edelsbrunner & Mücke (1990), "Simulation of Simplicity" — symbolic perturbation for degeneracies.
- Devillers & Teillaud (2011), "Perturbations for Delaunay and weighted Delaunay triangulations," Computational Geometry 44(3) — the in-sphere perturbation of the lifting map; `insphere_sos` (E2-06) and the cospherical tie-break of E4-06.
- Devillers, Pion, Teillaud (2002), "Walking in a triangulation," Int. J. Found. Comput. Sci. 13(2) — the remembering stochastic walk (E4-06).
- Gmsh reference manual (4.15), API `gmsh.algorithm.tetrahedralize` — manual only, never source (ADR-0002); the manual cross-check of E4-06.
- Piegl & Tiller (1998), "Geometry-Based Triangulation of Trimmed NURBS Surfaces" (E4-05).

## NURBS and B-rep
- Piegl & Tiller, *The NURBS Book* (2nd ed.) — numbered algorithms; cite algorithm numbers in doc comments.
- Farin, *Curves and Surfaces for CAGD*.
- Sederberg, *Computer Aided Geometric Design* (BYU notes, free).
- Mäntylä, *An Introduction to Solid Modeling* (1988) — Euler operators, half-edge (E3-02).
- Hoffmann, *Geometric and Solid Modeling* (1989, free) — robustness chapter required before E3.
- Requicha (1980), "Representations for Rigid Solids."
- Jackson (1995), "Boundary Representation Modelling with Local Tolerances" (E3-04).
- Segal (1990), "Using Tolerances to Guarantee Valid Polyhedral Modeling."
- Patrikalakis & Maekawa, *Shape Interrogation for CAD/CAM* (2002, free) — queries (E3-05).
- ISO 10303-21 (Part 21), AP203/AP214/AP242 schemas (E3-06).

## FEM and verification
- Hughes, *The Finite Element Method* — elements, quadrature, assembly (E5-01).
- Zienkiewicz & Taylor, *The Finite Element Method*, vol. 1 — patch tests.
- Bathe, *Finite Element Procedures* — solvers, thermal.
- Roache, *Verification and Validation in Computational Science and Engineering* — MMS (E5-05, E6-05).
- Salari & Knupp (2000), "Code Verification by the Method of Manufactured Solutions."

## STOP and optics coupling
- Doyle, Genberg, Michels, *Integrated Optomechanical Analysis* (2nd ed., SPIE) — the STOP reference: RBM fitting, Zernike fitting of FEA displacements, thermo-optic effects (E7-03..E7-08).
- Genberg, Michels, Doyle, "Making FEA results useful in optical analysis" (SPIE 2002).
- Yoder & Vukobratovich, *Opto-Mechanical Systems Design* — mounts, kinematic idealizations (E6-03).
- Noll (1976), "Zernike polynomials and atmospheric turbulence" — Noll indexing.
- Jamieson, "Thermal effects in optical systems" (Opt. Eng. 1981) — thermal defocus formula (E7-08).

## Materials
- MIL-HDBK-5J, *Metallic Materials and Elements for Aerospace Vehicle Structures* (31 January 2003, public domain) — mount-metal records (`crates/rumi-materials/src/lib.rs`); 6061 is section 3.6.2. E, μ and ω are tabulated (Table 3.6.2.0(b1), p. 3-264); α, K and C are only in Figure 3.6.2.0 (p. 3-273), read off at 68 °F against its major grid lines. The handbook does not name its Btu: the IT Btu is assumed (the thermochemical one differs by 0.07%).
- SCHOTT, *Datasheet SCHOTT N-BK7®* (517642.251, as of 01-Dec-2023; media.schott.com content id 41e799d0bf874807a0bb8e702fbb75b5) and *TIE-31 Mechanical and thermal properties of optical glass* (October 2018; id 9829e2cacc7b489bb82f9950f1ef4504) — `N-BK7` (`crates/rumi-materials/src/glasses.rs`). TIE-31 says what each sheet value is: E and μ at room temperature, E to ±1–2%; α(−30/+70) the room-temperature mean; λ at 90 °C to ±5%; cp the mean over 20–100 °C. TIE-31's own cp range for silicate glasses (0.42–0.84 J/(g·K)) excludes N-BK7's 0.858.
- Corning, *HPFS® 7979, 7980, 8655 Fused Silica Product Information* (February 2014) and *HPFS® Fused Silica Standard Grade* (30 September 2003) — `Corning 7980`. The editions disagree on k (1.38 vs 1.30 W/(m·K)) and E (73 vs 72.7 GPa); only 2014 gives cp. corning.com answers automated fetches with 403; distributor copies (Edmund Optics, Alkor) of the same sheets are readable.
- Mersen, *Boostec® SiC Silicon Carbide Material* (property table p. 8) and *Thermal expansion* / *Thermal conductivity of Boostec® SiC* (revised December 2019) — `Boostec SiC` (`crates/rumi-materials/src/mirror_substrates.rs`). The table's CTE is instantaneous (it rises from 0.08 at −200 °C to 2.2 at 20 °C and 4.8 ×10⁻⁶ /K at 500 °C); the curves are vector paths (11-quirks, 2026-12-08).
- Materion, *I-70-H and I-220-H Beryllium* (DS-HPP-611, 4.9.2024) and *Acoustic Properties of Beryllium* (TB-HPP-319, 2.6.2024) — `I-220-H`. The data sheet has no Poisson's ratio; the tech brief gives 0.02 ("most commonly accepted") of reported 0.01–0.085. The sheet's cp columns disagree by 1.2% (1.95 J/(g·°C) vs 0.46 BTU/lb/°F).
- SCHOTT ZERODUR® technical details (schott.com product page; data sheet media id 3395a24104204531be2839378a783e3d) and Corning ULE® 7972 (sheet of 16 August 2006, copy at lightmachinery.com) — no record: mean CTE 0 ± a class bound. ZERODUR typical: E 90.3 GPa (20 °C), ν 0.24, ρ 2.53 g/cm³, k 1.46 W/(m·K), cp 0.80 J/(g·K); ULE at 25 °C: E 67.6 GPa, ν 0.17, ρ 2.21 g/cm³, k 1.31 W/(m·K), cp 767 J/(kg·K).
- TIMET, *TIMETAL® 6-4* data sheet TMC-0150 (Table 2) and ATI, *ATI Ti-6Al-4V, Grade 5* (version 1, 1/31/2012) — `Ti-6Al-4V annealed` (`crates/rumi-materials/src/mount_metals.rs`). TIMET gives E as 107–122 GPa (texture and heat treatment), k and cp at 20 °C and at 315 / 425 °C only.
- Maker sheets without a Poisson's ratio: those for NILO 36, Aperam Invar, Cleveland-Cliffs 304 and DEW 1.4301 now feed `Invar 36` and `304 annealed` with a handbook's ν (below); 416 still has no record. Special Metals, *NILO® alloys*, SMC-031 (Sept 2004) — NILO 36: 8.11 g/cm³, 10.0 W/(m·°C) at 20 °C, E 140 GPa, mean CTE 1.5 ×10⁻⁶ /°C (20–100 °C), 1.3 (−100–20 °C); Aperam Alloys Imphy, *Invar®* strip sheet (June 2012) — 8.13 g/cm³, 0.51 J/(g·°C), 10.5 W/(m·°C), E 140 GPa annealed, CTE ≤ 1.5 ×10⁻⁶ /°C guaranteed (20–100 °C). Cleveland-Cliffs, *304/304L Stainless Steel* product data (May 2021) — 8.03 g/cm³, k 16.2 W/(m·K) at 100 °C, CTE 16.9 µm/m/K (0–100 °C), E 193 GPa tension, 78 GPa torsion, cp 0.50 kJ/(kg·K) (0–100 °C); Deutsche Edelstahlwerke 1.4301 (revision 4301-1) — 7.90 kg/dm³, 15 W/(m·K) and 500 J/(kg·K) at 20 °C, 16.0 ×10⁻⁶ /K (20–100 °C). Swiss Steel / Ugitech *416* (April 2021) — 7.6 g/cm³, E 205 GPa, k 25.1 W/(m·°C) at 20 °C, CTE 10.8 ×10⁻⁶ /°C (20–200 °C), no cp; Ulbrich *416* (rev. 6.1.2015) — 7.80 g/cm³, cp 0.460 J/(g·°C) (0–100 °C), k 24.9 W/(m·K) at 94 °C, CTE 9.90 µm/m/°C (0–100 °C), E 200 GPa. NIST's cryogenic material pages (trc.nist.gov) fit E, k, cp and expansion of Invar and 304 to 300 K but give no Poisson's ratio.
- Poisson's ratios from handbooks (second pass, 2026-12-08): Ledbetter and Reed, *Elastic Properties of Metals and Alloys, I. Iron, Nickel, and Iron-Nickel Alloys*, J. Phys. Chem. Ref. Data 2, 531 (1973), NBS (NIST reprint srd.nist.gov/jpcrdreprint/1.3253127.pdf; a scan, so tables and figures are read off page images) — `Invar 36` ν: Table 19 gives Fe-36Ni annealed 0.28; Figure 8's annealed fcc points at 36 wt% Ni run 0.24–0.33 and no value is recommended for the alloys. Euro Inox and SCI, *Design Manual for Structural Stainless Steel*, 3rd ed. (2006; copy at cedinox.es; the 4th edition, 2017, is over the fetcher's 10 MB) — `304 annealed` ν: "0,3 can be taken" for austenitic and duplex grades (section 3.2.4); Cleveland-Cliffs' own E and G (193 and 78 GPa; 28.0 and 11.2 ×10³ ksi) imply E/(2G) − 1 = 0.237 to 0.250, which the record's bound holds. Atlas Steels, *Technical Handbook of Stainless Steels* (rev. 12/08/2021), Appendix 3 — typical annealed values for 304 and 416, no Poisson's ratio.
- Leads not read, over the fetcher's 10 MB: MIL-HDBK-5J (304 and Ti-6Al-4V), NBSIR 79-1609 / 82-1667 / 84-3000 (Ledbetter's measured elastic constants of 304), NASA NTRS 19730011888 (RTV-560 tensile modulus and Poisson's ratio, 1972). nickelinstitute.org answers automated fetches with 403.
- Adhesives and elastomers, no record (no E, ν or cp on the sheets): 3M, *Scotch-Weld™ Epoxy Adhesive 2216 B/A* technical data (August 2005; copy at aircraftspruce.ca, 02-00045tds.pdf; multimedia.3m.com refuses automated fetches) — Gray: thermal conductivity 0.228 Btu·ft/(ft²·h·°F) (0.39 W/(m·K)), CTE 102 ×10⁻⁶ /°C (0–40 °C) and 134 ×10⁻⁶ /°C (40–80 °C), full cure 7 days at 24 °C or 2 h at 66 °C; later editions (2022, 2024, per search excerpts only) add a shear modulus (342 MPa at room temperature). Momentive, *RTV566* data sheet (HCD-10320, rev. 11/5/2015; copy at curbellplastics.com) — specific gravity 1.49 (A) and 1.15 (B), cured 7 days at 25 °C: Shore A 61, tensile 800 psi, elongation 120%. Dow, *DOWSIL™ 93-500 Space Grade Encapsulant* (Form No. 11-1811-01 A, 2017; copy at polymer-g.com) — cured specific gravity 1.03, Shore A 43, elongation 165%, linear CTE (TMA) 300 ppm/°C.
- Read again for ADR-0073's records (2026-12-09), each value copied as printed: SCHOTT, *ZERODUR® Glass-ceramic with near-zero thermal expansion* (ENGLISH 08/2024, media.schott.com/api/public/content/3395a24104204531be2839378a783e3d; schott.com answers 403) — Table 1, CTE (0 °C; 50 °C): Class 2 0 ± 0.100, Class 1 0 ± 0.050, Class 0 0 ± 0.020, Class 0 Special 0 ± 0.010, Class 0 Extreme 0 ± 0.007 ppm/K; Table 3: E at 20 °C 90.3 GPa (mean value), ν 0.24, ρ 2.53 g/cm³, λ at 20 °C 1.46 W/(m·K), cp at 20 °C 0.80 J/(g·K); no accuracy stated. Corning, *ULE® Corning Code 7972* (August 16, 2006; lightmachinery.com/media/1556/ule-2006.pdf; corning.com's 2016 sheet answers 403) — "0 ± 30 ppb/°C from 5°C to 35°C with a 95% confidence level", values at 25 °C as above, shear modulus 29.0 GPa, bulk 34.1 GPa. Ulbrich 416 wire (www.ulbrich.com/uploads/data-sheets/416-Stainless-Wire-UNS-S41600.pdf) and Swiss Steel 416 (swisssteel-group.com/content-media/documents/Data-Sheets/Swiss-Steel-USA-Canada/Stainless-Steel/SwissSteel_416__Stainless__4-21.pdf; it prints E as "29.7 x 10⁻⁶ psi" beside 205,000 MPa). 3M 2216 B/A (August 2005, aircraftspruce.ca/catalog/pdf/02-00045tds.pdf): Gray mix 5:7 base to accelerator by weight; torsion-pendulum shear modulus 342 MPa at 24 °C (p. 5, variant not named); no Tg. Momentive RTV566 (curbellplastics.com/wp-content/uploads/2022/11/RTV566-Data-Sheet.pdf): mix 100 : 0.1 by weight, service −115 to 260 °C, no cured density, CTE, conductivity or modulus. Dow 93-500 (polymer-g.com/wp-content/uploads/93-500.pdf): cured specific gravity 1.03, CTE (TMA) 300 ppm/°C with no range, DSC hardening transition −120 °C, mix 10:1 (weight or volume not said).

## CAD healing and tied contact (agent_docs/knowledge/12-cad-healing.md, unprobed sections)
- Gmsh reference manual (4.15), "Options: Geometry options" (`Geometry.Tolerance`, `Geometry.ToleranceBoolean`, `Geometry.OCCFixDegenerated`, `OCCFixSmallEdges`, `OCCFixSmallFaces`, `OCCSewFaces`, `OCCMakeSolids`) and "Gmsh application programming interface", `gmsh/model/occ` (`healShapes`, `fragment`, `defeature`). Manual only, never source (ADR-0002).
- Open CASCADE Technology user guide, "Shape Healing" (ShapeAnalysis, ShapeFix, ShapeUpgrade; the OCCT documentation, not its source). Method names only.
- Butlin & Stops (1996), "CAD data repair," Proc. 5th International Meshing Roundtable — gaps and sliver faces in CAD for meshing.
- Barequet & Sharir (1995), "Filling gaps in the boundary of a polyhedron," Computer Aided Geometric Design 12(2) — gap closing.
- Barequet & Kumar (1997), "Repairing CAD models," Proc. IEEE Visualization '97 — gap stitching by tolerance.
- Bischoff & Kobbelt (2005), "Structure preserving CAD model repair," Computer Graphics Forum 24(3) — repair that keeps the B-rep structure.
- Foucault, Cuillière, François, Léon, Maranzana (2008), "Adaptation of CAD model topology for finite element analysis," Computer-Aided Design 40(2) — tiny edges, sliver faces, topology adaptation.
- Sheffer, Bercovier, Blacker, Clements (2000), "Virtual topology operators for meshing," Int. J. Computational Geometry & Applications 10(3) — merging sliver faces and collapsing tiny edges without changing geometry.
- Gueziec, Taubin, Lazarus, Horn (2001), "Cutting and stitching: converting sets of polygons to manifold surfaces," IEEE TVCG 7(2) — non-manifold edge and vertex splitting.
- Weiler (1988), "The radial edge structure: a topological representation for non-manifold geometric boundary modeling," in *Geometric Modeling for CAD Applications* — non-manifold shells.
- Attene, Campen, Kobbelt (2013), "Polygon mesh repairing: an application perspective," ACM Computing Surveys 45(2) — survey of gaps, non-manifold elements and degenerate faces.
- Bernardi, Maday, Patera (1994), "A new nonconforming approach to domain decomposition: the mortar element method," in *Nonlinear PDEs and their Applications, Collège de France Seminar XI* — the mortar method.
- Wohlmuth (2000), "A mortar finite element method using dual spaces for the Lagrange multiplier," SIAM J. Numer. Anal. 38(3) — dual multipliers that condense out.
- Puso (2004), "A 3D mortar method for solid mechanics," Int. J. Numer. Meth. Engng 59(3) — tied and contact mortar in 3D.
- Puso & Laursen (2004), "A mortar segment-to-segment contact method for large deformation solid mechanics," CMAME 193 — segment integration across non-matching faces.
- Wriggers, *Computational Contact Mechanics* (2nd ed., Springer 2006) — node-to-surface, penalty and Lagrange forms; Laursen, *Computational Contact and Impact Mechanics* (Springer 2002).
- Bathe, *Finite Element Procedures* (above), the section on constraint equations (penalty and Lagrange multiplier imposition).
- Benzi, Golub, Liesen (2005), "Numerical solution of saddle point problems," Acta Numerica 14 — solvers for the indefinite system.
- Babuska (1973), "The finite element method with Lagrangian multipliers," Numerische Mathematik 20; Brezzi (1974), RAIRO Anal. Numer. 8(R2) — inf-sup condition of the multiplier space.
