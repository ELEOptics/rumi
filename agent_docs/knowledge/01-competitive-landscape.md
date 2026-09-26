# Competitive landscape

Last verified: 2026-09-11 (web search). Re-verify before citing externally.

## Systems layer (AI-driven systems engineering)
- **Flow Engineering**: live systems graph; agent workflows for requirements, traceability,
  verification planning, change-impact. Job posts mention "agentic domain engineers" that
  explore designs and simulate changes — a signal they may move down into domain work.
- **Jama Software** (Jama Connect): positions as the "product context layer" for AI agents
  via MCP. Wants to be the hub; does not own physics engines.
Both want to be the hub. Neither wants solvers. Strategy: be the optics/STOP node that
plugs into their hub. Do not fight for the top of the graph.

## Domain incumbents with agents
- **Cadence**: four "AI Super Agents", silicon-to-system stack.
- **Siemens**: Fuse EDA AI Agent orchestrating multi-tool flows.
- **Quilter**: autonomous physics-driven PCB layout, plugs into existing CAD.
- **Autodesk**: >20 acquisitions in a decade to assemble engines.
Lesson: the engine is the moat, not the agent. A wrapper around a licensed engine is not defensible.

## Optical design software
- **Synopsys** completed the **Ansys** acquisition (2025) and now owns **Zemax OpticStudio**,
  **Lumerical**, and **Speos**. Ansys webinars (Sep 2026) show AI assistants and MCP for
  Zemax and Lumerical. Zemax↔Speos exchange only shipped in 2026 R1 — integration between
  their own tools is weak.
- **Keysight** acquired Synopsys' Optical Solutions Group (divested for the Ansys deal):
  **CODE V**, **LightTools**, **RSoft**, ImSym. CODE V 2026 ships AI-generated starting
  points ("AI Start Expert") and improved tolerancing from user-entered tolerances.
- Conclusion: an agent on a ray tracer is already shipping at both incumbents. Not a moat.

## Why STOP
- Spans three solvers plus a hand-built mapping layer; data moves by file export and
  spreadsheets; loops take days; errors hide in handoffs.
- No incumbent owns the coupling well (see Zemax↔Speos above).
- Target buyers: defense, lithography, medical devices, FSOC terminals — on-premises and
  data-sovereignty requirements make third-party API dependencies a liability and local,
  version-pinned tooling an advantage.
- Also sell to *buyers of optics* (robotics, lidar, AR/VR, sensors) who lack optical
  engineers; that market is larger than the optical-design-software market and has no incumbent.
