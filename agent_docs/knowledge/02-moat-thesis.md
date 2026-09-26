# Moat thesis

Last updated: 2026-09-24

1. **Manufacturing-loop data.** Vendor-specific process capability (surface figure,
   centering, coating yield per shop per process) instead of generic tolerances. Closed
   loop: design → fabricate → measure → feed as-built metrology back. Own the structured
   exchange format (ISO 10110 drawings are still PDFs). Risk: shops fear price transparency;
   give them pre-qualified designs, fewer re-quotes, fewer unbuildable drawings. Start with
   one or two shops.
2. **Cross-physics coupling.** Own the boundary between ray, wave, and field solvers and
   between mechanics/thermal and optics. Build ray tracing, physical-optics propagation,
   tolerancing, FEM, and coupling; hook full Maxwell solvers (FDTD/RCWA are commodities:
   Tidy3D, Meep, Lumerical APIs). The agent's value is choosing fidelity per region and
   managing handoffs.
3. **STOP in one program.** See 01-competitive-landscape.md.
4. **Adoption tactics.** Do not sell a tool switch: import Zemax/CODE V files, run beside,
   export back. Paradigm shifts rarely force adoption.
5. **Model strategy.** Ship a model-agnostic MCP server first. Domain knowledge belongs in
   tools (descriptions, retrieval, catalogs), not weights. Build a domain eval set
   (aberration reasoning, tolerancing, glass conventions). Fine-tune (LoRA, on-prem) only
   if frontier models demonstrably fail.
6. **Open source, all of it** (ADR 0002; superseded 2026-09-26 by ADR-0013: ELEO-owned, private and
   proprietary until ELEO decides otherwise. Kept as the case for opening it later). The moat is data, workflow, coupling correctness,
   and execution speed — not code secrecy. Open kernels and meshers build ecosystem presence.
