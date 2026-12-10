# The bonded disc

R14's bonded layer (roadmap row `interface-layers`, ADR-0067): a thin elastomer disc compressed between rigid plates,
its apparent modulus against Gent and Lindley's `E_a = E (1 + 2 S²)`, `1 / E_a' = 1 / E_a + 1 / K`. Held by
`crates/rumi-fem/tests/bond.rs` (`solid_disc_against_gent_lindley`).

| File | What | Source | Made with |
| -- | -- | -- | -- |
| `bond_disc.step` | a disc of radius a = 10 mm and thickness t = 2.5 mm (S = a / (2 t) = 2), its axis along z through the origin, from z = 0 to 2.5 mm, mm units, one `PRODUCT` named `elastomer`; 3 faces | `bond_disc.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-12-07 |
| `bond_disc.faces.json` | the face map (`crates/rumi-mesh-gmsh/README.md`): `elastomer:bottom` (z = 0), `elastomer:top` (z = 2.5), `elastomer:rim` (at 1 rad, off the OCC seam) | `bond_disc.py` | the same run |

Regenerate, from `fixtures/bond/` with the Gmsh venv's `bin` on `PATH`: `python3 bond_disc.py`. The script names the
`PRODUCT` and pins the `FILE_NAME` timestamp, so the file regenerates byte for byte (checked twice). Committed
`bond_disc.step`: SHA-256 `52862f2f824d81c4cd98511517e83c33998cb0ef090280eb213fcbf2127611b3`.

## The case

E = 1 MPa, ν = 0.499 (K = 167 MPa), Tet10 on the Gmsh path. Both flats bonded to rigid plates: every node of
`elastomer:bottom` held, every node of `elastomer:top` moved by δ = 1 µm along −z with x and y held. The apparent
modulus is the top's reaction over π a², over δ / t. Formula: E_a' = 8.5389 MPa. Measured (2026-12-07): 9.5547 MPa at
1.25 mm (4,491 nodes), 8.7315 MPa at 0.8 mm (14,460 nodes), 8.5568 MPa at 0.6 mm (29,034 nodes), 8.4928 MPa at 0.5 mm
(48,076 nodes): ratios 1.119, 1.023, 1.002, 0.995, still falling as the mild locking of a near-incompressible Tet10
relaxes. `RUMI_BOND_DISC_SIZES=0.6,0.5` runs the finer sizes by hand.
