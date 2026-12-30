"""Source of surface_swap.step (plan #2278, O4; the first defect of plan #1994's seed.py): NIST FTC 11 ap242-e2
(`fixtures/step/nist/nist_ftc_11_asme1_rb.stp`) with the plane face #115 given its neighbour's surface, the cylinder
#72 (the neighbour across edge #80, the r16 circle both faces bound). The face keeps its loops, every edge keeps its
curve and vertices, so the 3D gap is zero. The NIST file is read, never changed. Regenerate: fixtures/README.md.

    python3 surface_swap.py [out]    default out: surface_swap.step beside this script

The edit is one text replacement, so a regenerated file is identical byte for byte.
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC = HERE.parent / "nist" / "nist_ftc_11_asme1_rb.stp"
OLD = "#115=ADVANCED_FACE('',(#111,#114),#100,.T.);"
NEW = "#115=ADVANCED_FACE('',(#111,#114),#72,.T.);"

text = SRC.read_bytes().decode()
if text.count(OLD) != 1:
    sys.exit(f"surface_swap.py: expected exactly one `{OLD}` in {SRC}, found {text.count(OLD)}")
out = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "surface_swap.step"
out.write_bytes(text.replace(OLD, NEW).encode())
