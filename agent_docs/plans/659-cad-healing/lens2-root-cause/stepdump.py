# STEP-level facts for each lens (a minimal Part 21 reader, no CAD kernel): surface type of every face, curve type
# and end vertices of every edge, per MANIFOLD_SOLID_BREP. Usage: python3 -I stepdump.py <step>
import re, sys
txt=open(sys.argv[1]).read()
data=txt[txt.index("DATA;"):]
ents={}
for m in re.finditer(r"#(\d+)\s*=\s*(.*?);\s*(?=#\d+\s*=|ENDSEC)", data, re.S):
    ents[int(m.group(1))]=" ".join(m.group(2).split())
def refs(s): return [int(x) for x in re.findall(r"#(\d+)",s)]
def typ(i):
    s=ents[i]; return s.split("(")[0] if not s.startswith("(") else "COMPLEX["+",".join(re.findall(r"([A-Z_]+)\(",s)[:6])+"]"
def pt(i):
    s=ents[i]; v=re.search(r"\(\s*([-\d.E+]+)\s*,\s*([-\d.E+]+)\s*,\s*([-\d.E+]+)\s*\)\s*\)$",s); return tuple(float(x) for x in v.groups())
for i,s in ents.items():
    if s.startswith("MANIFOLD_SOLID_BREP"):
        name=re.search(r"'([^']*)'",s).group(1); shell=refs(s)[0]
        print("== BREP",i,repr(name))
        for f in refs(ents[shell]):
            fs=ents[f]; r=refs(fs); surf=r[-1]
            print("  face",f,"surface",surf,typ(surf),"same_sense",fs.strip()[-3:-1])
            for b in r[:-1]:
                loop=refs(ents[b])[0]
                for oe in refs(ents[loop]):
                    ec=refs(ents[oe])[-1]; v1,v2,g=refs(ents[ec])[:3]
                    p1=pt(refs(ents[v1])[0]); p2=pt(refs(ents[v2])[0])
                    print(f"     edge {ec} {typ(g)} v{v1}{tuple(round(x,6) for x in p1)} -> v{v2}{tuple(round(x,6) for x in p2)}")
