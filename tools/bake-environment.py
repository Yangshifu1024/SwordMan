#!/usr/bin/env python3
"""Build Qingmo kit pieces and landmarks with Sculta, batching each static GLB once."""
import argparse
import json
import math
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
ART = ROOT / "art/environment"
MODELS = ROOT / "assets/models/environment"
CLI = os.environ.get("SCULTA") or shutil.which("sculta") or Path.home()/".local/share/sculta-0.4.6/node_modules/.bin/sculta"


def roof(name, width, depth, rise, lift, height, tile, trim):
    """Expand one roof course into named, independently checked Sculta solids."""
    args = ",".join([width, depth, rise, lift])
    z = float(height)
    def part(tag, tint, expr, angle=0, offset=0.):
        return f"{name}_{tag} = {tint}({expr} | rot(0,0,{angle}) | move(0,0,{z+offset:.5f}))"
    for side, angle in (("south", 180), ("north", 0)):
        yield part(side, tile, f"slope({args})", angle)
        yield part(side+"_hip", tile, f"hip({args})", angle)
        yield part(side+"_lip", "brass", f"eave({args})", angle, -0.025)
        yield part(side+"_shade", "shadow", f"eave({args})", angle, -0.15)
        # Use larger coloured ribs at the hip transitions.
        for i in range(-8, 9):
            yield part(side+"_rib"+str(i+8), "brass" if abs(i)==8 else trim,
                       f"rib({i/8},{args})", angle, 0.085)
    yield part("spine","shadow",f"ridge({args})",offset=0.094)
    yield part("crest","brass",f"ridge({args})",offset=0.232)
    end = float(width)-0.58*float(depth)
    for i, sign in enumerate([-1, 1]):
        x = end*sign
        h = float(rise)+float(lift)*0.39
        yield part(f"tail{i}", "brass",
                   f"tube([({x},0,{h+0.18}),({x+sign*0.33},0,{h+0.34}),"
                   f"({x+sign*0.47},0,{h+0.66})],r=0.089,segs=6)")


def source(path):
    """Include the common palette, positioned kit parts and tiled roof courses."""
    lines = [(ART/"library.sculta").read_text()]
    for n, line in enumerate(path.read_text().splitlines(), 1):
        if line.startswith("#@roof "):
            lines.extend(roof(*line.split()[1:]))
        elif line.startswith("#@place "):
            _, item, x, y, z, scale = line.split()
            for sub in (ART/"kit"/(item+".sculta")).read_text().splitlines():
                if not sub or sub.startswith("#"):
                    continue
                label, expr = sub.split("=",1)
                lines.append(f"{item}{n}_{label.strip()} = {expr.strip()} | scale({scale},{scale},{scale}) | move({x},{y},{z})")
        else:
            lines.append(line)
    return "\n".join(lines)+"\n"


def rotate(q, v):
    x, y, z, w = q
    a, b, c = v
    i, j, k = 2*(y*c-z*b), 2*(z*a-x*c), 2*(x*b-y*a)
    return a+w*i+y*k-z*j, b+w*j+z*i-x*k, c+w*k+x*j-y*i


def flatten(data, name, closed):
    """Resolve Sculta's translated/rotated instances and bake linear material colors.
    Preserve flat normals and index winding. No boolean unions or vertex welding.
    """
    n, = struct.unpack_from("<I",data,12)
    gltf = json.loads(data[20:20+n])
    blob = memoryview(data)[28+n:]
    if len(gltf["nodes"]) != closed or not closed:
        raise ValueError(f"{name}: not all parts passed strict validation")
    def read(key):
        a = gltf["accessors"][key]
        view = gltf["bufferViews"][a["bufferView"]]
        fmt = {5126:"3f",5123:"H",5125:"I"}[a["componentType"]]
        size = struct.calcsize("<"+fmt)
        pos = view.get("byteOffset",0)+a.get("byteOffset",0)
        if view.get("byteStride",size)!=size:
            raise ValueError("Unexpected interleaved Sculta output")
        return struct.iter_unpack("<"+fmt,blob[pos:pos+size*a["count"]])

    vertices, normals, colors, indices = [], [], [], []
    for node in gltf["nodes"]:
        if set(node)-{"mesh","name","translation","rotation","scale"}:
            raise ValueError(f"Unsupported Sculta transform on {node['name']}")
        t = node.get("translation",(0,0,0))
        q = node.get("rotation",(0,0,0,1))
        scale = node.get("scale",(1,1,1))
        if min(scale)<=0:
            raise ValueError("Use positive scales and outward faces")
        for prim in gltf["meshes"][node["mesh"]]["primitives"]:
            if prim.get("mode",4)!=4:
                raise ValueError("Expected triangles")
            mat = gltf["materials"][prim["material"]]["pbrMetallicRoughness"]
            tint = tuple(mat["baseColorFactor"])
            start = len(vertices)
            for v in read(prim["attributes"]["POSITION"]):
                p = rotate(q,[a*b for a,b in zip(v,scale)])
                vertices.append(tuple(a+b for a,b in zip(p,t)))
                colors.append(tint)
            for v in read(prim["attributes"]["NORMAL"]):
                p = rotate(q,[a/b for a,b in zip(v,scale)])
                normals.append(tuple(a/math.hypot(*p) for a in p))
            indices.extend((i+start,) for i, in read(prim["indices"]))
    if len(vertices)!=len(normals) or max(indices)[0]>=len(vertices) or len(indices)%3:
        raise ValueError(f"{name}: invalid mesh")
    lo,hi = [list(map(func,zip(*vertices))) for func in (min,max)]
    out = bytearray()
    views, access = [], []
    def put(items, fmt, kind, component=5126, **extra):
        key=len(views)
        offset=len(out)
        pack = struct.Struct("<"+fmt).pack
        for item in items:
            out.extend(pack(*item))
        views.append(dict(buffer=0,byteOffset=offset,byteLength=len(out)-offset,
                          target=34963 if kind=="SCALAR" else 34962))
        access.append(dict(bufferView=key,count=len(items),type=kind,componentType=component,**extra))
        return key
    attrs=dict(POSITION=put(vertices,"3f","VEC3",min=lo,max=hi),NORMAL=put(normals,"3f","VEC3"),
               COLOR_0=put(colors,"4f","VEC4"))
    idx=put(indices,"H","SCALAR",5123) if len(vertices)<65536 else put(indices,"I","SCALAR",5125)
    material=dict(name="Qingmo",pbrMetallicRoughness=dict(metallicFactor=0,roughnessFactor=0.93))
    doc=dict(asset=dict(version="2.0",generator="Sculta / SwordMan static batch"),
             scenes=[dict(nodes=[0])],scene=0,nodes=[dict(name=name,mesh=0)],
             meshes=[dict(name=name,primitives=[dict(attributes=attrs,indices=idx,material=0)])],
             materials=[material],buffers=[dict(byteLength=len(out))],bufferViews=views,accessors=access)
    meta=json.dumps(doc,separators=(",",":"),allow_nan=False).encode()
    meta+=b" "*(-len(meta)%4)
    out+=b"\0"*(-len(out)%4)
    header=struct.pack("<4sIII4s",b"glTF",2,28+len(meta)+len(out),len(meta),b"JSON")
    size=[round(b-a,3) for a,b in zip(lo,hi)]
    print(f"{name:18} {closed:3} closed parts  {len(indices)//3:5} triangles  {size} m")
    return header+meta+struct.pack("<I4s",len(out),b"BIN\0")+out


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check",action="store_true",help="Verify that the deposited assets match the sources")
    parser.add_argument("--preview",action="store_true",help="Save assembled Sculta sources and studio previews under target")
    args=parser.parse_args()
    built={}
    with tempfile.TemporaryDirectory() as temp:
        for path in sorted(ART.glob("*/*.sculta")):
            code=source(path)
            raw=Path(temp)/"scene.glb"
            command=[CLI,"eval","--strict","--scene","--out",raw]
            if args.preview:
                folder=ROOT/"target/environment"
                folder.mkdir(parents=True,exist_ok=True)
                (folder/path.name).write_text(code)
                command+=["--render",folder/(path.stem+".png"),"--view","iso","--size","768"]
            result=subprocess.run(command,input=code,text=True,capture_output=True)
            if result.returncode or "ERR:" in result.stdout or "ERR:" in result.stderr:
                raise SystemExit(f"{path.name}: {result.stderr} {result.stdout[-450:]}")
            dest=(MODELS/path.relative_to(ART)).with_suffix(".glb")
            built[dest]=flatten(raw.read_bytes(),path.stem,result.stdout.count("WT=ok NM=0"))
    for dest,data in built.items():
        if args.check:
            if not dest.is_file() or data!=dest.read_bytes():
                raise SystemExit(f"Stale or missing GLB: {dest}")
        else:
            dest.parent.mkdir(parents=True,exist_ok=True)
            dest.write_bytes(data)


if __name__=="__main__":
    main()
