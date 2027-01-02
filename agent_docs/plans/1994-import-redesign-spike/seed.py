#!/usr/bin/env python3
"""Plan #1994, item #2000: the seeded defects.

    seed.py make <original.stp> <workdir>   write the two seeded copies under <workdir>
    seed.py table <original.stp> <workdir>  parse the logs seeded.cmd left in <workdir> and print the table

Two defects a STEP file can carry with the 3D gap zero (every edge keeps its curve and its vertices), made by editing
the smallest committed-tier file with a cylinder beside a plane, nist_ftc_11_asme1_rb:

  surface  the plane face #115 is given its neighbour's surface, the cylinder #72 (the neighbour across edge #80,
           the r16 circle both faces bound); the face keeps its loops
  flip     the ORIENTED_EDGE #81 of the cylinder face #95's outer bound is flipped, .F. to .T.

Each copy gets two directories: `q2/` holds the copy with the original's `.mass.json` and `.oracle.json` renamed to the
copy's stem (the probe reads its records from beside the file), `occt/` holds the copy alone (record_oracle writes its
records there). Nothing here is read by the workspace; it runs from the spike's scratch copy.
"""

import json
import math
import re
import shutil
import sys
from pathlib import Path

# (name, old text, new text, what it does). Each old text occurs exactly once in the file.
DEFECTS = [
    (
        "surface",
        "#115=ADVANCED_FACE('',(#111,#114),#100,.T.);",
        "#115=ADVANCED_FACE('',(#111,#114),#72,.T.);",
        "plane face #115 given its neighbour's cylinder #72",
    ),
    (
        "flip",
        "#81=ORIENTED_EDGE('',*,*,#80,.F.);",
        "#81=ORIENTED_EDGE('',*,*,#80,.T.);",
        "ORIENTED_EDGE #81 of face #95's outer bound flipped",
    ),
]
# The scoreboard's own area bar for a solid without curved pcurves (tests/corpus.rs), and the OCCT comparison's.
AREA_BAR = 1e-10
MESH_CHORD = 0.01  # mm, rumi-core::tolerance::MESH_CHORD
OCCT_REL = 1e-6  # relative, area and volume
OCCT_ABS = 1e-6  # mm, bbox and centroid


def stem_of(original: Path, name: str) -> str:
    return f"{original.stem}_{name}"


def make(original: Path, work: Path) -> None:
    text = original.read_text()
    for name, old, new, _ in DEFECTS:
        if text.count(old) != 1:
            sys.exit(f"seed.py: {name}: expected exactly one `{old}` in {original}, found {text.count(old)}")
        stem = stem_of(original, name)
        for sub in ("q2", "occt"):
            (work / name / sub).mkdir(parents=True, exist_ok=True)
            (work / name / sub / f"{stem}.stp").write_text(text.replace(old, new))
        for ext in ("mass", "oracle"):
            shutil.copy(original.with_name(f"{original.stem}.{ext}.json"), work / name / "q2" / f"{stem}.{ext}.json")
        print(f"{name}: {stem}.stp  ({old} -> {new})")


def read(path: Path) -> str:
    return path.read_text() if path.exists() else ""


def num(s: str) -> float:
    return math.nan if s.lower() in ("nan", "-") else float(s)


def gap_cell(log: str):
    """Item 2's bare-file print, as two cells: the edge-or-vertex widening over the chord, and the largest fitted-loop
    closure distance over the chord. Both are refused when the read refuses."""
    m = re.search(r"bare read_healed: refused (.*)", log)
    if m:
        cell = f"refused({m.group(1).strip()})"
        return cell, cell, "read_healed refused"
    line = next((l for l in log.splitlines() if l.startswith("bare read_healed:")), None)
    if line is None:
        return "refused(no print)", "refused(no print)", "no q1 line"
    over = "OVER MESH_CHORD" in line
    g = re.search(r"fitted periodic loops \d+ \(largest gap (\S+) mm", line)
    loop_gap = num(g.group(1)) if g else 0.0
    loop_cell = "flagged" if loop_gap > MESH_CHORD else "not"
    return ("flagged" if over else "not"), f"{loop_cell} ({loop_gap:g} mm)", line.split(": ", 1)[1]


def loops_at(q2: str, limit: float):
    """Item 3 at one closure limit: failed faces, from the printed residuals and gaps and the non-closure failures."""
    notes = []
    bad = 0
    for l in q2.splitlines():
        if not l.lstrip().startswith("solid #"):
            continue
        vals = [num(v) for v in re.findall(r"(?:res|gap)=(\S+?)(?:\s|\])", l)]
        vals += [num(v) for v in re.findall(r"(?:residual|gap) (\S+) mm", l)]
        other = re.search(r"FAIL(?:ED)?:? (?!not closed|edges do not meet)", l)  # FAIL and FAILED:; not the two closure messages
        if any(v > limit or math.isnan(v) for v in vals) or other:
            bad += 1
            notes.append(l.strip()[:200])
    return bad, notes


def q2_cell(q2: str, cases: str):
    if "not parsed:" in q2:
        return "refused(" + re.search(r"not parsed: (.*)", q2).group(1).strip() + ")", {}
    cooke = float(re.search(r"closure limit (\S+) mm \(IMPORT_COOKE\)", q2).group(1))
    m = re.search(r"declared (\S+)\s*$", cases, re.M)
    declared = float(m.group(1)) if m and m.group(1).lower() != "none" else cooke
    detail = {"IMPORT_COOKE": cooke, "declared": declared}
    # The probe's own count at IMPORT_COOKE, beside the recomputation from the printed residuals at both limits.
    failed = int(re.search(r"failed faces (\d+)", q2).group(1))
    loop = {}
    for label, lim in (("IMPORT_COOKE", cooke), ("declared", declared)):
        bad, notes = loops_at(q2, lim)
        loop[label] = (bad, notes)
    # Faces the probe itself failed (at IMPORT_COOKE) count at both limits when they are not closure failures.
    detail["probe_failed_faces"] = failed
    detail["loops"] = loop
    # Item 4: the area row.
    rows = [l for l in q2.splitlines() if re.match(r"\s*\S+ \| #\d+ \| ", l)]
    area = []
    for r in rows:
        f = [x.strip() for x in r.split("|")]
        area.append(
            {
                "solid": f[1],
                "faces": f[2],
                "omitted": int(f[3]),
                "flipped": int(f[4]),
                "green_res": num(f[7]),
                "reader": f[8],
                "reader_res": f[9],
                "verdict": f[10],
            }
        )
    detail["area"] = area
    detail["not_measured"] = bool(re.search(r"not measured (\d+)", q2) and not rows)
    # A solid with an omitted face (a loop the area stage cannot orient) is question 2's check firing on that face; a
    # solid not measured for another reason (no record, a mixed solid) flags nothing.
    area_flag = any(a["omitted"] or a["flipped"] or a["green_res"] > AREA_BAR for a in area)
    detail["omitted_faces"] = [l.strip()[:200] for l in q2.splitlines() if "omitted:" in l and "solid #" in l]
    flags = {}
    for label in ("IMPORT_COOKE", "declared"):
        loop_flag = loop[label][0] > 0 or failed > 0 and label == "IMPORT_COOKE"
        flags[label] = "flagged" if (loop_flag or area_flag) else "not"
    detail["flags"] = flags
    detail["loop_flag"] = {k: v[0] > 0 or (failed > 0 and k == "IMPORT_COOKE") for k, v in loop.items()}
    detail["area_flag"] = area_flag
    return flags, detail


def volume_records(path: Path):
    return json.loads(path.read_text())["volumes"]


def occt_cell(original: Path, occt: Path, stem: str):
    refused = occt / f"{stem}.occt-refused.json"
    if refused.exists():
        return "refused(" + json.loads(refused.read_text())["error"].strip().splitlines()[0][:160] + ")", []
    try:
        new_o = volume_records(occt / f"{stem}.oracle.json")
        new_m = volume_records(occt / f"{stem}.mass.json")
    except FileNotFoundError as e:
        return f"refused(no record: {e.filename})", []
    old_o = volume_records(original.with_name(f"{original.stem}.oracle.json"))
    old_m = volume_records(original.with_name(f"{original.stem}.mass.json"))
    diffs = []
    if len(new_o) != len(old_o):
        diffs.append(f"volumes {len(old_o)} -> {len(new_o)}")
    for a, b in zip(old_o, new_o):
        for k in ("faces", "edges", "degenerate_edges"):
            if a[k] != b[k]:
                diffs.append(f"{k} {a[k]} -> {b[k]}")
        for corner in ("min", "max"):
            for x, y in zip(a["bbox"][corner], b["bbox"][corner]):
                if abs(x - y) > OCCT_ABS:
                    diffs.append(f"bbox {corner} {x:.6g} -> {y:.6g}")
    for a, b in zip(old_m, new_m):
        for k in ("area", "volume"):
            if abs(a[k] - b[k]) > OCCT_REL * max(1.0, abs(a[k])):
                diffs.append(f"{k} {a[k]:.9g} -> {b[k]:.9g}")
        for x, y in zip(a["centroid"], b["centroid"]):
            if abs(x - y) > OCCT_ABS:
                diffs.append(f"centroid {x:.6g} -> {y:.6g}")
    return ("flagged" if diffs else "not"), diffs


def table(original: Path, work: Path) -> None:
    cells = {}
    for name, _, _, what in DEFECTS:
        d = work / name
        stem = stem_of(original, name)
        widen, loop_gap, gap_note = gap_cell(read(d / "q1.log"))
        flags, detail = q2_cell(read(d / "q2.log"), read(d / "cases.log"))
        occt, occt_diffs = occt_cell(original, d / "occt", stem)
        cells[name] = (what, (widen, loop_gap), flags, occt, gap_note, detail, occt_diffs)

    print("seeded defects: flagged | not | refused(<error>); the gap and question 2 columns run on a bare file")
    print(
        f"widening = item 2's bare read_healed, flagged when an edge or vertex widening is over MESH_CHORD (0.01 mm); "
        f"loop-closure distance = the same print's largest fitted-periodic-loop gap, flagged when over MESH_CHORD; question 2 = item 3's loops "
        f"(a face whose loop fails to close) or item 4's area (Green's theorem against the original's .mass.json, over {AREA_BAR:g}), "
        f"at IMPORT_COOKE and at the declared uncertainty; OCCT = record_oracle on the copy against the original's record "
        f"(faces, edges, bbox within {OCCT_ABS:g} mm, area and volume within {OCCT_REL:g} relative)"
    )
    print()
    print("| defect | edit | widening over the chord | loop-closure distance over the chord | question 2 at IMPORT_COOKE | question 2 at declared uncertainty | OCCT comparison |")
    print("| -- | -- | -- | -- | -- | -- | -- |")
    for name, (what, gap, flags, occt, *_rest) in cells.items():
        if isinstance(flags, str):  # refused
            q = (flags, flags)
        else:
            q = (flags["IMPORT_COOKE"], flags["declared"])
        print(f"| {name} | {what} | {gap[0]} | {gap[1]} | {q[0]} | {q[1]} | {occt} |")
    print()
    for name, (what, gap, flags, occt, gap_note, detail, occt_diffs) in cells.items():
        print(f"--- {name}: {what}")
        print(f"  gap: {gap_note}")
        if isinstance(flags, str):
            print(f"  question 2: {flags}")
        else:
            print(
                f"  closure limits: IMPORT_COOKE {detail['IMPORT_COOKE']:g} mm, declared {detail['declared']:g} mm; "
                f"probe's failed faces at IMPORT_COOKE: {detail['probe_failed_faces']}"
            )
            for label, (bad, notes) in detail["loops"].items():
                print(f"  loops at {label}: {bad} face line(s) over the limit or failing")
                for n in notes:
                    print(f"    {n}")
            for a in detail["area"]:
                print(
                    f"  area solid {a['solid']}: Green res {a['green_res']:g}, reader {a['reader']} res {a['reader_res']}, "
                    f"omitted {a['omitted']}, flipped {a['flipped']}, {a['verdict']}"
                )
            for o in detail["omitted_faces"]:
                print(f"    {o}")
            if not detail["area"]:
                print("  area: no all-analytic solid row")
            print(f"  loop check flagged: {detail['loop_flag']}; area flagged: {detail['area_flag']}")
        print(f"  OCCT: {occt}" + (": " + "; ".join(occt_diffs) if occt_diffs else ""))
    # The kill signal: a defect flagged by neither the gap nor question 2's checks.
    for name, (_, gap, flags, *_r) in cells.items():
        q_flag = (not isinstance(flags, str)) and "flagged" in flags.values()
        gap_flag = gap[0] == "flagged" or gap[1].startswith("flagged")
        if not gap_flag and not q_flag:
            print(f"KILL SIGNAL: {name} is flagged by neither the gap (widening or loop-closure distance) nor question 2's checks")


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in ("make", "table"):
        sys.exit(__doc__)
    orig, work = Path(sys.argv[2]), Path(sys.argv[3])
    (make if sys.argv[1] == "make" else table)(orig, work)
