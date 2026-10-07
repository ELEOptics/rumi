# References by topic (what each is used for)

## Delaunay and meshing
- Cheng, Dey, Shewchuk, *Delaunay Mesh Generation* (2012) — the standard text; 2D/3D refinement, slivers, proofs. Primary source for E4-06..E4-09 specs.
- Frey & George, *Mesh Generation: Application to Finite Elements* (2nd ed. 2008) — advancing front, boundary recovery.
- de Berg et al., *Computational Geometry* (3rd ed.), ch. 9 — 2D Delaunay basics.
- Thompson, Soni, Weatherill, *Handbook of Grid Generation* (1999) — structured/swept meshing (E4-13).
- Ruppert (1995), "A Delaunay Refinement Algorithm for Quality 2-Dimensional Mesh Generation" — 2D core.
- Shewchuk (2002), "Delaunay Refinement Algorithms for Triangular Mesh Generation."
- Shewchuk (1997), "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric Predicates" — predicates (E2-06).
- Bowyer (1981); Watson (1981) — incremental insertion.
- Si (2015), "TetGen, a Delaunay-Based Quality Tetrahedral Mesh Generator," ACM TOMS — full 3D pipeline, boundary recovery (E4-07). Paper only; do not read code (AGPL).
- Marot, Pellerin, Remacle (2019), "One machine, one minute, three billion tetrahedra" — parallel 3D Delaunay; performance ideas only.
- Cheng, Dey, Edelsbrunner, Facello, Teng (2000), "Sliver Exudation" (E4-09).
- Owen (1998), "A Survey of Unstructured Mesh Generation Technology."
- Edelsbrunner & Mücke (1990), "Simulation of Simplicity" — symbolic perturbation for degeneracies.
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
