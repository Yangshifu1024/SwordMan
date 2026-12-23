#!/usr/bin/env python3
"""Compile Sculta parts, then add the articulated node tree and in-place glTF clips."""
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
CLI = os.getenv("SCULTA") or shutil.which("sculta") or Path.home()/".local/share/sculta-0.4.6/node_modules/.bin/sculta"


def geometry():
    source = (ROOT/"art/kestrel.sculta").read_text()
    # Daybreak uses the XY drawing plane. The hilt socket rotates it into the vertical plane.
    sword = (ROOT/"art/daybreak.sculta").read_text()
    source += "\n" + re.sub(r"^(\w+)\s*=", r"Sword_\1 =", sword, flags=re.M)
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/"assembly.glb"
        result = subprocess.run([CLI, "eval", "--strict", "--scene", "--out", path],
                                input=source, text=True, stdout=subprocess.PIPE, check=True)
        data = path.read_bytes()
    n, = struct.unpack_from("<I", data, 12)
    doc = json.loads(data[20:20+n])
    if len(doc["nodes"]) != result.stdout.count("WT=ok NM=0"):
        raise ValueError("Expected a closed Sculta mesh for every node")
    print(result.stdout.splitlines()[0])
    return doc, bytearray(data[28+n:])


# Local axes after Sculta's GLB export: +X forward, +Y up, +Z near side.
# Coordinates in metres. Limbs point down in bind space.
ARM=0.35
BONES = {
    "Pelvis": ("Kestrel", 0, 0.805, 0),
    "Chest": ("Pelvis", 0, 0, 0),
    "Head": ("Chest", 0.018, 0.563, 0),
    "Hat": ("Head", -0.01, 0.334, 0),
    "Pendant": ("Hat", -0.345, -0.015, 0.275),
    "Coat": ("Pelvis", -0.036, 0.018, 0.225),
    "Grip": ("Pelvis",0,0,0),
    "RibbonA": ("Chest", -0.175, 0.55, -0.08),
    "RibbonB": ("RibbonA", -0.326, 0, 0),
    "RibbonC": ("RibbonB", -0.31, 0, 0),
    "RibbonD": ("Chest", -0.155, 0.527, -0.145),
    "Sword": ("Grip", 0, 0, 0),
}
for side, z in [('R', 1), ('L', -1)]:
    BONES.update({
        'Arm'+side: ('Chest', -0.05*z, 0.45, 0.205*z),
        'Wrist'+side: ('Arm'+side, 0, -ARM, 0),
        'Hand'+side: ('Grip', -0.146*z, 0, 0),
        'Thigh'+side: ('Pelvis', 0.042*z, 0, 0.123*z),
        'Shin'+side: ('Thigh'+side, 0, -0.38, 0),
        'Foot'+side: ('Shin'+side, 0, -0.38, 0),
    })

# frame, advance, sink, lean, grip centre from shoulders (x, y), angle, depth.
# The pommel hand stays on the near side of the body. Pull the sword towards
# the camera during the wind-up to clear the projecting hat brim.
GUARD = (0, 0, 8, 0.49, -0.285, 58, 0.073)
LOW = (0.063, 0.083, 20, 0.417, -0.202, -21, 0.018)
RETURN_LOW = (0.102,0.111,28,0.414,-0.142,-23,0.028)
# Elevate both shoulders while the hands rotate up past the brim. The grip
# crosses the crown before the hips drive the cut.
LIFT = (-0.04, 0.035, -3, 0.378, 0.193, 98, 0.21)
ABOVE = (-0.064, 0.006, -7, 0.061, 0.567, 161, 0.038)
TURN = (0.01, 0.012, 7, 0.308, 0.358, 103, 0.078)
# The next air cut can replace its predecessor just after frame 9. Share
# the contact poses so the second cut can reverse the blade without a reset.
AIR_READY = (0.,0.,12,0.424,-0.12,44,0.07)
AIR_LOW = (0.074,0.027,24,0.415,-0.205,-24,0.019)
AIR_HIGH = (-0.073,-0.022,-8,0.054,0.572,157,0.038)
AIR_LIFT = (-0.04,0.035,-3,0.437,0.193,98,0.262)
AIR_TURN = (0.01,0.012,7,0.415,0.25,103,0.249)
ATTACKS = {
    "Slash01": [(0,*GUARD), (2,*LIFT), (4,*ABOVE), (5,*ABOVE), (6,*TURN),
                (7,0.033,0.03,15,0.478,0.046,25,0.012),
                (8,0.064,0.041,21,0.475,-0.094,-4,0.003),
                (11,*LOW), (14,*LOW), (24,*GUARD)],
    "Slash02": [(0,*LOW), (3,*LIFT), (5,*ABOVE), (6,*ABOVE), (7,*TURN),
                (8,0.05,0.045,15,0.47,0.029,17,0.008),
                (9,0.071,0.062,23,0.496,-0.108,-9,0.011),
                (13,*RETURN_LOW),
                (17,*LOW), (28,*GUARD)],
    "Heavy": [(0,*GUARD), (4,*LIFT), (7,-0.075,0.024,-6,0.222,0.393,139,0.136),
              (9,*ABOVE), (12,-0.089,0.004,-9,0.044,0.583,164,0.032),
              (13,-0.053,0.011,-4,0.093,0.575,153,0.012),
              (14,*TURN), (15,0.075,0.069,21,0.489,0.02,19,0.012),
              (17,0.115,0.113,30,0.519,-0.102,-11,-0.024),
              (20,0.148,0.167,37,0.414,-0.132,-21,-0.017),
              (26,0.134,0.157,35,0.393,-0.146,-21,-0.014),
              (35,0.016,0.048,14,0.364,-0.26,-6,0.054), (42,*GUARD)],
    # The landing block at 14..34 contains one planted pose per sword size.
    # The controller samples the matching pose when the collider hits a floor.
    "Plunge": [(0,0,0,12,0.424,-0.12,44,0.07), (2,*LIFT),
               (4,-0.07,0.012,-6,0.222,0.393,139,0.136), (5,*ABOVE),
               (7,-0.091,0.004,-9,0.044,0.583,164,0.032),
               (8,-0.053,0.011,-4,0.093,0.575,153,0.012),
               (9,*TURN), (10,0.07,0.026,20,0.482,0.036,21,0.012),
               (11,0.094,0.051,25,0.511,-0.116,-9,-0.018),
               (12,0.112,0.076,30,0.456,-0.156,-17,-0.02),
               (14,0.162,0.209,41,0.403,-0.166,-20,-0.016),
               (34,0.162,0.209,41,0.403,-0.166,-20,-0.016),
               (40,0.082,0.121,28,0.41,-0.2,-16,0.032),
               (45,0.018,0.056,13,0.436,-0.219,2,0.067), (50,*GUARD)],
    "Lunge": [(0,*GUARD), (2,*LIFT), (4,*ABOVE), (6,*ABOVE), (7,*TURN),
              (8,0.073,0.082,29,0.453,-0.028,13,0.035),
              (11,0.112,0.132,36,0.537,-0.022,-5,-0.048),
              (16,0.114,0.136,33,0.504,-0.071,-19,-0.04),
              (24,0.049,0.07,19,0.326,-0.182,12,0.071), (36,*GUARD)],
    # Overhead cut, rising return and a deeper diagonal cut. Each has its
    # own recovery in case the player releases J instead of chaining.
    "AirSlash1": [(0,*AIR_READY),(1,*AIR_LIFT),(2,*ABOVE),(3,*ABOVE),(4,*AIR_TURN),
                  (5,0.04,0.008,18,0.491,-0.072,5,0.014),
                  (6,0.071,0.018,23,0.48,-0.155,-14,0.002),
                  (9,*AIR_LOW),(12,*AIR_LOW),(20,*AIR_READY)],
    "AirSlash2": [(0,*AIR_LOW),(2,0.05,0.031,23,0.388,-0.211,-24,0.064),
                  (4,0.078,0.012,21,0.486,-0.151,-12,0.041),
                  (5,0.05,-0.009,15,0.488,-0.044,19,0.066),
                  (6,-0.005,-0.017,4,0.41,0.14,67,0.204),(7,*AIR_TURN),
                  (9,*AIR_HIGH),(12,*AIR_HIGH),(14,*AIR_TURN),(16,*AIR_LIFT),(19,*AIR_READY)],
    "AirSlash3": [(0,*AIR_HIGH),(3,-0.106,0.008,-13,0.03,0.581,169,0.027),
                  (4,*ABOVE),(5,*AIR_TURN),(6,0.073,0.016,24,0.492,-0.036,9,0.008),
                  (7,0.115,0.041,33,0.488,-0.106,-14,-0.01),
                  (9,0.132,0.052,38,0.41,-0.122,-25,-0.014),
                  (12,0.118,0.04,34,0.405,-0.142,-24,-0.009),
                  (17,*AIR_LOW),(23,*AIR_READY)],
    # Finish the ground string by loading both knees, driving up from the
    # low guard, then folding the legs as physics lifts the player.
    "RisingSlash": [(0,*RETURN_LOW),(3,-0.01,0.205,34,0.315,-0.229,-18.7,0.084),
                    (5,0.077,0.16,32,0.424,-0.196,-18.6,0.058),
                    (6,0.097,0.105,26,0.502,-0.122,-11,0.045),
                    (7,0.069,0.023,17,0.488,-0.044,19,0.066),
                    (8,-0.005,-0.017,4,0.41,0.14,67,0.204),(9,*AIR_TURN),
                    (11,*AIR_HIGH),(12,*ABOVE),(14,*ABOVE),
                    (16,*AIR_TURN),(18,*AIR_LIFT),(26,*AIR_READY)],
}

# Both feet counterbalance the arms. Each row is frame, leading ankle X
# and lift, trailing ankle X and lift. The clock offset keeps the coattails
# and streamers in phase across the two fastest transitions.
TUCK = (0.31,0.39,-0.42,0.30)
EXTEND = (0.46,0.20,-0.39,0.43)
COIL = (0.24,0.49,-0.48,0.21)
FOLD = (0.27,0.48,-0.51,0.26)
AIR_STEPS = {
    "AirSlash1": (0, [(0,*TUCK),(3,*FOLD),(9,*EXTEND),(20,*TUCK)]),
    "AirSlash2": (9, [(0,*EXTEND),(4,0.52,0.19,-0.33,0.38),(9,*COIL),(19,*TUCK)]),
    "AirSlash3": (18,[(0,*COIL),(4,0.32,0.51,-0.53,0.32),
                      (10,0.45,0.17,-0.47,0.39),(16,*EXTEND),(23,*TUCK)]),
    "RisingSlash": (-10,[(0,0.242,0.,-0.236,0.),(6,0.242,0.,-0.236,0.),
                         (10,*TUCK),(13,*FOLD),(26,*TUCK)]),
}


def keys(t, frames):
    for a,b in zip(frames, frames[1:]):
        if t <= b[0]:
            u = (t-a[0])/(b[0]-a[0])
            s = u*u*(3-2*u)
            return [x+(y-x)*s for x,y in zip(a[1:], b[1:])]
    return frames[-1][1:]


def solve(x, y, length, bend):
    """Two equal rigid links, second rotation relative to first."""
    base = math.atan2(x, -y)
    half = bend * math.acos(min(1, math.hypot(x,y)/(2*length)))
    return math.degrees(base+half), math.degrees(-2*half)


def pose(clip, t, length):
    p = math.tau*t/length
    dx, sink, lean, wx, wy, blade, depth = GUARD
    feet = [(0.242,0,0), (-0.236,0,0)]
    wind, wave, pitch = 0., p, 0.
    cant = 0.
    if clip == "Idle":
        sink = 0.014*math.cos(p)
        lean += 1.8*math.sin(p)
        wy += 0.024*math.sin(p)
        blade += 1.75*math.sin(p-0.4)
        pitch = 2*math.cos(p+0.4)
    elif clip == "Run":
        # Each supporting foot moves backwards at the ground speed for nine ticks.
        for i in range(2):
            f = (t + i*length/2) % length
            if f < 9:
                feet[i] = (0.375-f/12, 0, 0)
            else:
                feet[i] = keys(f, [(9,-0.375,0,0),(13,-0.528,0.238,-51),
                                   (18,-0.19,0.38,-58),(23,0.296,0.242,-15),
                                   (26,0.43,0.115,9),(28,0.375,0,0)])
        sink = 0.054 + 0.037*math.sin(2*p-0.4)
        lean = 22 + 3*math.sin(2*p)
        wx, wy = 0.47+0.016*math.cos(p), -0.242+0.022*math.sin(2*p)
        blade, depth = 53-1.6*math.cos(2*p), 0.068+0.01*math.sin(p)
        wind = 1.
    elif clip in ("Jump","Flip"):
        # The flip starts at 8 m/s. Match the Jump sample at either end
        # using the same velocity-to-frame conversion as the game.
        jump = t if clip == "Jump" else t + (9.25-8.)*2
        wave = math.tau*jump/36
        up,back,lean,blade,depth = keys(jump,[(0,0,0,16,53,0.08),(9,0.39,0.32,23,40,0.06),
                         (19,0.44,0.31,11,42,0.07),(30,0.22,0.13,-5,66,0.126),(36,0,0,5,55,0.078)])
        feet = [(0.235+up*0.22,up,-up*50),(-0.228-back*0.63,back,-back*140)]
        wx, wy = 0.424, -0.182+0.125*math.sin(wave/2)
        wind = 0.66 - math.cos(wave/2)
        if clip == "Flip":
            # Bring the rear knee forward and fold over the leading knee.
            # Hold the long blade across the body until it clears the floor.
            tuck, = keys(t, [(0,0.),(6,1.),(16,1.),(24,0.)])
            def fold(a,b):
                return a + (b-a)*tuck
            feet = [tuple(map(fold,foot,target)) for foot,target in
                    zip(feet,[(0.116,0.523,-54),(-0.064,0.458,-78)])]
            lean, blade, depth = fold(lean,35), fold(blade,38), fold(depth,0.04)
            # Reach over the knee and tip the brim up as the guard passes.
            reach = 4*tuck*(1-tuck)
            wx, wy = fold(wx,0.32)+0.095*reach, fold(wy,-0.08)
            blade -= 15*reach
            wind, pitch = fold(wind,0.9), 15*math.sqrt(reach)-14*tuck
            cant = math.radians(75)*tuck
    elif clip == "Land":
        sink, lean, blade, depth = keys(t,[(0,0,5,55,0.078),(2,0.147,23,40,0.057),(7,0,8,58,0.073)])
        wave = p/3
    else:
        dx,sink,lean,wx,wy,blade,depth = keys(t,ATTACKS[clip])
        wind = min(1,abs(lean)/32)
        spread = sink*0.7 if clip in ("Heavy","Lunge","Plunge") else 0.
        feet = [(0.242+spread,0,0),(-0.236-spread,0,0)]
        if clip in AIR_STEPS:
            offset, steps = AIR_STEPS[clip]
            front,a,rear,b = keys(t,steps)
            feet = [(front,a,-a*48),(rear,b,-b*145)]
            wave = (t+offset)*0.23
            # From the previous cut's cloth phase, wrap to zero at tick
            # 10 and join the first air slash two ticks later.
            if clip == "RisingSlash":
                if t < 10:
                    wave = math.tau*(13/28-1)*(1.-t/10)
                wind += 0.56*(1-wind)*min(1.,t/6)
            else:
                wind = 0.56 + 0.44*wind
        if clip=="Plunge":
            # Tuck the leading knee, trail the rear leg, brace for landing.
            if t < 14:
                a,b = keys(t,[(0,0.38,0.29),(6,0.53,0.41),(9,0.37,0.31),
                              (12,0.085,0.135),(14,0.,0.)])
                feet = [(0.31+a*0.23,a,-a*44),(-0.32-b*0.57,b,-b*140)]
            # Let the streamers rise during the dive. Keep all impact poses
            # at the same point in their motion irrespective of sword length.
            wind = min(1.,t/7.,(length-t)/10.)
            wave = math.tau*(min(t,14)+max(0,t-34))/30.
        if clip=="Lunge":
            feet[1]=(-0.236-1.8*spread,spread*1.25,-spread*250)
    hip = 0.805-sink
    # Clamp the hip to the planted foot's reach, including at full running stride.
    for (fx, lift, _),offset in zip(feet,(0.042,-0.042)):
        hip=min(hip, 0.1025+lift+math.sqrt(max(0,0.759**2-(fx-dx-offset)**2)))
    lift = min(1, max(0, (wy-0.08)/0.48))
    shoulder = 0.45 + 0.218 * lift
    pitch -= lift * 19
    angles = {"Chest":-lean, "Head":0.72*lean+pitch, "Hat":-5,
              "Pendant":8+13*math.sin(wave-0.5)-28*wind,
              "Coat":-7-23*wind+5*math.cos(wave),
              "RibbonA":lean+10-21*wind+7*math.sin(wave),
              "RibbonB":-10+16*math.sin(wave-1.3),
              "RibbonC":14*math.sin(wave-2.6),
              "RibbonD":lean+31-27*wind+11*math.cos(wave)}
    for side,(fx,lift,toe),offset in zip(("R","L"),feet,(0.042,-0.042)):
        a,b=solve(fx-dx-offset,lift+0.1025-hip,0.38,1)
        angles["Thigh"+side],angles["Shin"+side],angles["Foot"+side]=a,b,toe-a-b
    # Solve both elbows in 3D to meet two sockets on the SAME rigid grip.
    # The hand meshes are bound directly to those sockets, even when blending.
    tilt = math.radians(-lean)
    gx = wx - shoulder*math.sin(tilt)
    gy = wy + shoulder*math.cos(tilt)
    if clip == "Plunge" and 14 <= t <= 34:
        reach = 1.61 * (1 + 0.019 * (t-14))
        blade = -math.degrees(math.asin((hip + gy - 0.004) / reach))
    direction = math.radians(blade)
    angles["Grip"] = blade
    rotations = {joint:qz(value) for joint,value in angles.items()}
    if cant:
        rotations["Grip"] = product(qz(blade),(0,math.sin(cant/2),0,math.cos(cant/2)))
    for side,sign in (("R",1),("L",-1)):
        sx, _, sz = BONES["Arm"+side][1:]
        offset = BONES["Hand"+side][1]
        planar = offset*math.cos(cant)
        target = (wx+planar*math.cos(direction)-sx*math.cos(tilt),
                  wy+planar*math.sin(direction)-sx*math.sin(tilt),depth-offset*math.sin(cant)-sz)
        arm,forearm = arms(target,sign,lift)
        rotations["Arm"+side]=product(qz(lean),arm)
        rotations["Wrist"+side]=product((-arm[0],-arm[1],-arm[2],arm[3]),forearm)
    # Duck into the blow and roll the upper body away from the sword arm.
    head=(0.018,0.563-0.045*lift,-0.124*lift)
    if clip in AIR_STEPS:
        # Keep the brim clear even on the fast rising return.
        duck=min(1.,max(0.,(wy+0.12)/0.255))
        head=(0.018-0.06*duck,0.563-0.063*duck,-0.178*duck)
    return (dx,hip,0), (gx,gy,depth), rotations, shoulder, head


def qz(degrees):
    a=math.radians(degrees)*0.5
    return (0,0,math.sin(a),math.cos(a))


def product(a,b):
    x,y,z,w=a
    X,Y,Z,W=b
    return (w*X+x*W+y*Z-z*Y,w*Y-x*Z+y*W+z*X,w*Z+x*Y-y*X+z*W,w*W-x*X-y*Y-z*Z)


def arms(target,sign,lift):
    """Place elbow on intersection circle of the shoulder and wrist spheres."""
    x,y,z=target
    dist=math.hypot(x,y,z)
    if dist > 2*ARM:
        raise ValueError(f"wrist out of reach by {dist-2*ARM:.4f} m")
    pole=(y,-x,sign*(0.38+1.5*lift))
    projection=sum(a*b for a,b in zip(pole,target))/dist**2
    normal=[a-projection*b for a,b in zip(pole,target)]
    radius=math.sqrt(ARM**2-(dist/2)**2)
    bend=[radius*k/math.hypot(*normal) for k in normal]

    def link(s):
        dx,dy,dz=[0.5*a+s*b for a,b in zip(target,bend)]
        roll=math.atan2(-dz,math.hypot(dx,dy))/2
        return product(qz(math.degrees(math.atan2(dx,-dy))), (math.sin(roll),0,0,math.cos(roll)))
    return link(1),link(-1)


def bake():
    doc, buf = geometry()
    nodes = doc["nodes"]
    meshes = list(nodes)
    by_name = {}
    for name in ["Kestrel",*BONES]:
        by_name[name] = len(nodes)
        nodes.append({"name":name,"children":[]})
    doc["scenes"]=[{"nodes":[by_name["Kestrel"]]}]
    for i,node in enumerate(meshes):
        parent=node["name"].split("_")[0]
        if parent.startswith(("Arm","Wrist")):
            node.setdefault("scale",[1,1,1])[1] *= ARM/0.29
            node.setdefault("translation",[0,0,0])[1] *= ARM/0.29
        nodes[by_name[parent]]["children"].append(i)
    for name,(parent,x,y,z) in BONES.items():
        nodes[by_name[parent]]["children"].append(by_name[name])
        nodes[by_name[name]]["translation"]=[x,y,z]
    nodes[by_name["Sword"]]["rotation"]=[math.sqrt(0.5),0,0,math.sqrt(0.5)]
    for mat in doc["materials"]:
        mat["doubleSided"]=True

    def accessor(data,typ):
        while len(buf)%4:
            buf.append(0)
        offset=len(buf)
        for row in data:
            buf.extend(struct.pack("<"+"f"*len(row),*row))
        view=len(doc["bufferViews"])
        doc["bufferViews"].append({"buffer":0,"byteOffset":offset,"byteLength":len(buf)-offset})
        entry={"bufferView":view,"type":typ,"componentType":5126,"count":len(data)}
        if typ=="SCALAR":
            entry.update(min=data[0],max=data[-1])
        doc["accessors"].append(entry)
        return len(doc["accessors"])-1

    doc["animations"]=[]
    ticks={"Idle":144,"Run":28,"Jump":36,"Land":7,**{k:v[-1][0] for k,v in ATTACKS.items()},"Flip":24}
    for clip,length in ticks.items():
        frames=list(range(0,length+1,4 if clip=="Idle" else 1))
        samples=[pose(clip,t,length) for t in frames]
        anim={"name":clip,"samplers":[],"channels":[]}
        time=accessor([[t/60] for t in frames],"SCALAR")

        def track(joint,prop,values):
            idx=by_name[joint]
            if clip=="Idle":
                nodes[idx][prop]=values[0]
            if joint == "Hat":
                return
            output=accessor(values,"VEC4" if prop=="rotation" else "VEC3")
            anim["channels"].append({"sampler":len(anim["samplers"]),"target":{"node":idx,"path":prop}})
            anim["samplers"].append({"input":time,"output":output,"interpolation":"LINEAR"})
        track("Pelvis","translation",[s[0] for s in samples])
        track("Grip","translation",[s[1] for s in samples])
        for side in ("R","L"):
            _,x,_,z = BONES["Arm"+side]
            track("Arm"+side,"translation",[(x,s[3],z) for s in samples])
        track("Head","translation",[s[4] for s in samples])
        for joint in samples[0][2]:
            track(joint,"rotation",[s[2][joint] for s in samples])
        doc["animations"].append(anim)
    doc["buffers"]=[{"byteLength":len(buf)}]
    meta=json.dumps(doc,separators=(",",":"),allow_nan=False).encode()
    meta+=b" "*(-len(meta)%4)
    out=struct.pack("<4sIIII",b"glTF",2,28+len(meta)+len(buf),len(meta),0x4e4f534a)
    out+=meta+struct.pack("<II",len(buf),0x004e4942)+buf
    (ROOT/"assets/kestrel.glb").write_bytes(out)
    print(f"Kestrel GLB: {len(out)} bytes, {len(BONES)} joints, {len(ticks)} clips")


if __name__ == "__main__":
    bake()
