"""Writes the minimal one-card decks of plan #3052's `run.sh cards` into the directory given as argv[1].
Documentation-only reading of the CalculiX 2.23 manual (ADR-0002); units are arbitrary but consistent (N, mm).
Usage: python3 -I gen.py <outdir>"""
import sys, os

out = sys.argv[1]
MAT = "*MATERIAL,NAME=M\n*ELASTIC\n210000.,0.3\n*CONDUCTIVITY\n1.\n"


def nodes(d, start=1):
    s = "*NODE,NSET=NALL\n" if start == 1 else "*NODE\n"
    return s + "".join(f"{i},{x},{y},{z}\n" for i, (x, y, z) in d.items())


def brick(x0, x1, y0, y1, z0, z1, base):
    p = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0), (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]
    return {base + i: c for i, c in enumerate(p)}


def tet10(c4, base):
    """Corners 1..4 then mid-edge 5(1-2) 6(2-3) 7(3-1) 8(1-4) 9(2-4) 10(3-4)."""
    mid = lambda a, b: tuple((c4[a][k] + c4[b][k]) / 2 for k in range(3))
    pts = list(c4) + [mid(0, 1), mid(1, 2), mid(2, 0), mid(0, 3), mid(1, 3), mid(2, 3)]
    return {base + i: c for i, c in enumerate(pts)}


def struct_step(load):
    return ("*STEP\n*STATIC\n" + load + "*NODE FILE\nU\n*NODE PRINT,NSET=NALL\nU\n*END STEP\n")


def heat_step(bc):
    return "*STEP\n*HEAT TRANSFER,STEADY STATE\n*NODE FILE\nNT\n*NODE PRINT,NSET=NALL\nNT\n*END STEP\n"


def write(name, text):
    with open(os.path.join(out, name + ".inp"), "w") as f:
        f.write(text)


# 1. *EQUATION, structural: brick A (x 0..1) and brick B (x 1..2) with separate nodes at x = 1, tied dof 1..3 pairwise.
nd = {**brick(0, 1, 0, 1, 0, 1, 1), **brick(1, 2, 0, 1, 0, 1, 11)}
eq = "".join(f"2\n{b},{d},1.,{a},{d},-1.\n" for a, b in [(2, 11), (3, 14), (6, 15), (7, 18)] for d in (1, 2, 3))
write("eq_struct", nodes(nd) + "*ELEMENT,TYPE=C3D8,ELSET=E\n1,1,2,3,4,5,6,7,8\n2,11,12,13,14,15,16,17,18\n"
      + MAT + "*SOLID SECTION,ELSET=E,MATERIAL=M\n*EQUATION\n" + eq
      + "*BOUNDARY\n1,1,3\n4,1,3\n5,1,3\n8,1,3\n"
      + struct_step("*CLOAD\n12,1,100.\n13,1,100.\n16,1,100.\n17,1,100.\n"))

# 2. *EQUATION on dof 11 (temperature), DC3D8 bricks, T = 10 at x = 0 and T = 0 at x = 2.
nd = {**brick(0, 1, 0, 1, 0, 1, 1), **brick(1, 2, 0, 1, 0, 1, 11)}
eq = "".join(f"2\n{b},11,1.,{a},11,-1.\n" for a, b in [(2, 11), (3, 14), (6, 15), (7, 18)])
write("eq_thermal", nodes(nd) + "*ELEMENT,TYPE=DC3D8,ELSET=E\n1,1,2,3,4,5,6,7,8\n2,11,12,13,14,15,16,17,18\n"
      + MAT + "*SOLID SECTION,ELSET=E,MATERIAL=M\n*EQUATION\n" + eq
      + "*BOUNDARY\n1,11,11,10.\n4,11,11,10.\n5,11,11,10.\n8,11,11,10.\n"
      + "12,11,11,0.\n13,11,11,0.\n16,11,11,0.\n17,11,11,0.\n" + heat_step(""))

# 3. *TIE C3D10 to C3D10: master tet below z = 0 (apex -z keeps the jacobian positive), slave tet above, base inside the master face.
def tie_decks(gap, adjust, name, master_kind, etype_m, etype_s, heat, brick_face="S2"):
    if master_kind == "tet":
        m = tet10([(0, 0, 0), (0, 4, 0), (4, 0, 0), (0, 0, -4)], 1)
        mface = "S1"
        melem = "1,1,2,3,4,5,6,7,8,9,10\n"
    else:
        m = brick(0, 4, 0, 4, -4, 0, 1)
        mface = brick_face
        melem = "1,1,2,3,4,5,6,7,8\n"
    sc = [(0.5, 0.5, gap), (2.5, 0.5, gap), (0.5, 2.5, gap), (0.5, 0.5, 2.0 + gap)]
    s = tet10(sc, 101)
    nd = {**m, **s}
    adj = "" if adjust else ",ADJUST=NO"
    deck = nodes(nd) + f"*ELEMENT,TYPE={etype_m},ELSET=EM\n" + melem
    deck += f"*ELEMENT,TYPE={etype_s},ELSET=ES\n11," + ",".join(str(101 + i) for i in range(10)) + "\n"
    deck += MAT + "*SOLID SECTION,ELSET=EM,MATERIAL=M\n*SOLID SECTION,ELSET=ES,MATERIAL=M\n"
    deck += f"*SURFACE,NAME=SM,TYPE=ELEMENT\n1,{mface}\n*SURFACE,NAME=SS,TYPE=ELEMENT\n11,S1\n"
    deck += f"*TIE,NAME=T{adj}\nSS,SM\n"
    if heat:
        bot = [i for i, c in m.items() if abs(c[2] + 4) < 1e-9]
        deck += "*BOUNDARY\n" + "".join(f"{i},11,11,10.\n" for i in bot) + "104,11,11,0.\n"
        deck += heat_step("")
    else:
        bot = [4, 8, 9] if master_kind == "tet" else [i for i, c in m.items() if abs(c[2] + 4) < 1e-9]
        deck += "*BOUNDARY\n" + "".join(f"{i},1,3\n" for i in bot)
        deck += struct_step("*CLOAD\n104,3,100.\n")
    write(name, deck)


tie_decks(0.0, True, "tie_c10_c10", "tet", "C3D10", "C3D10", False)
tie_decks(0.0, True, "tie_c8_c10", "brick", "C3D8", "C3D10", False)
tie_decks(0.0, True, "tie_c8_c10_s1", "brick", "C3D8", "C3D10", False, "S1")
tie_decks(0.0, True, "tie_ht_dc8_dc10", "brick", "DC3D8", "DC3D10", True)
tie_decks(0.0, True, "tie_ht_dc10_dc10", "tet", "DC3D10", "DC3D10", True)
tie_decks(0.01, True, "tie_gap_default", "tet", "C3D10", "C3D10", False)
tie_decks(0.01, False, "tie_gap_adjust_no", "tet", "C3D10", "C3D10", False)
tie_decks(0.01, True, "tie_ht_gap_default", "tet", "DC3D10", "DC3D10", True)

# 4. *PRE-TENSION SECTION: two C3D8 bricks stacked in z, the surface the lower brick's z-max face (S2), reference node 100.
nd = {**brick(0, 1, 0, 1, 0, 1, 1)}
nd.update({5 + 4 + i: c for i, c in enumerate([(0, 0, 2), (1, 0, 2), (1, 1, 2), (0, 1, 2)])})
write("pretension", nodes(nd) + "*NODE\n100,0.,0.,0.\n"
      + "*ELEMENT,TYPE=C3D8,ELSET=E\n1,1,2,3,4,5,6,7,8\n2,5,6,7,8,9,10,11,12\n"
      + MAT + "*SOLID SECTION,ELSET=E,MATERIAL=M\n*SURFACE,NAME=SP,TYPE=ELEMENT\n1,S2\n"
      + "*PRE-TENSION SECTION,SURFACE=SP,NODE=100\n"
      + "*NSET,NSET=BOT\n1,2,3,4\n*BOUNDARY\nBOT,3,3\n1,1,2\n2,2,2\n4,1,1\n9,3,3\n10,3,3\n11,3,3\n12,3,3\n"
      + "*STEP\n*STATIC\n*CLOAD\n100,1,100.\n*NODE FILE\nU\n*NODE PRINT,NSET=NALL\nU\n*END STEP\n")
