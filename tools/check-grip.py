"""Test the exported GLB. Both wrists must meet the sword at every baked key."""
import json
import math
from pathlib import Path
import struct

raw = (Path(__file__).resolve().parents[1] / "assets/kestrel.glb").read_bytes()
length, = struct.unpack_from("<I", raw, 12)
doc = json.loads(raw[20:20+length])
buf = raw[length+28:]
nodes = doc["nodes"]
joint = {node["name"]: i for i, node in enumerate(nodes)}
AIR_TIMING = {"AirSlash1": (20,5,9), "AirSlash2": (19,4,8), "AirSlash3": (23,6,10)}


def read(index):
    # Animation accessors emitted by bake-kestrel are tightly packed floats.
    accessor = doc["accessors"][index]
    view = doc["bufferViews"][accessor["bufferView"]]
    width = {"VEC3": 3, "VEC4": 4, "SCALAR": 1}[accessor["type"]]
    offset = view["byteOffset"]
    return list(struct.iter_unpack("<"+"f"*width, buf[offset:offset+view["byteLength"]]))


def rotate(q, v):
    x, y, z, w = q
    a, b, c = v
    i, j, k = 2*(y*c-z*b), 2*(z*a-x*c), 2*(x*b-y*a)
    return a+w*i+y*k-z*j, b+w*j+z*i-x*k, c+w*k+x*j-y*i


def check(clip):
    name = clip["name"]
    channels = []
    for channel in clip["channels"]:
        sampler = clip["samplers"][channel["sampler"]]
        values = read(sampler["output"])
        times = read(sampler["input"])
        assert len(values) == len(times) and times == sorted(times)
        channels.append((channel["target"], values))

    def local(name, point):
        i = joint[name]
        p = translations.get(i, (0, 0, 0))
        delta = rotate(rotations.get(i, (0, 0, 0, 1)), point)
        return tuple(a+b for a,b in zip(p, delta))

    def inverse(name, point):
        i = joint[name]
        x,y,z,w = rotations[i]
        delta = tuple(a-b for a,b in zip(point,translations[i]))
        return rotate((-x,-y,-z,w),delta)

    def brim_clearance(point):
        # Distance from the conical canopy and lower rim in hat space.
        head = inverse("Head", inverse("Chest", point))
        x,y,z = inverse("Hat", head)
        radius = math.hypot(x,z)
        return max(radius-0.519, -0.041-y, (y-0.255+0.5*radius)/math.hypot(1,0.5))

    worst = 0.
    overhead = []
    angle = []
    run_tips = []
    flip_tips = []
    if name == "Flip":
        # These rigid pieces stay on the hilt at all weapon levels.
        guard = []
        for part in ("Sword_guard","Sword_wings"):
            mesh = doc["meshes"][nodes[joint[part]]["mesh"]]
            for primitive in mesh["primitives"]:
                guard.extend((part,p) for p in set(read(primitive["attributes"]["POSITION"])))
    for frame in range(len(times)):
        translations = {i:n["translation"] for i,n in enumerate(nodes) if "translation" in n}
        rotations = {i:n["rotation"] for i,n in enumerate(nodes) if "rotation" in n}
        for target, values in channels:
            entries = translations if target["path"] == "translation" else rotations
            entries[target["node"]] = values[frame]
        direction = rotate(rotations[joint["Grip"]], (1.,0.,0.))
        angle.append(math.degrees(math.atan2(direction[1],direction[0])))
        # Each landing key is used by precisely one of the 21 blade lengths.
        planted = clip["name"] == "Plunge" and 14 <= frame <= 34
        scale = 1 + (frame-14)*0.019 if planted else 1.38
        tip = local("Pelvis",local("Grip",(1.61*scale,0.,0.)))
        assert tip[1] >= 0., (clip['name'], frame, "tip below ground")
        if planted:
            assert tip[1] < 0.006, ("plunge misses floor", frame, tip)
        if clip["name"]=="Run":
            run_tips.append(tip[1])
        crown = local("Chest",local("Head",local("Hat",(0.,0.252,0.))))
        if name == "Flip":
            # Worst-case launch at ground level, integrating gravity before
            # each 60 Hz step. Match the rotation about the capsule centre.
            u = frame/24
            roll = -math.tau*u*u*(3-2*u)
            height = frame*(8.-0.25*(frame+1))/60
            def clearance_at(point):
                x,y,_ = point
                return height + 0.9 + x*math.sin(roll) + (y-0.9)*math.cos(roll)
            flip_tips.append(clearance_at(tip))
            assert flip_tips[-1] > 0.2, (name,frame,"blade too low",flip_tips[-1])
            assert clearance_at(local("Pelvis",crown)) > 0., (name,frame,"hat hits ground")
            for part,p in guard:
                point = local("Grip",local("Sword",local(part,p)))
                assert brim_clearance(point) > 0., (name,frame,part,"guard crosses brim")
            if 6 <= frame <= 16:
                assert direction[2] < -0.96, (name,frame,"blade not held across body")
        hands = []
        for side in "RL":
            hand = local("Grip", local("Hand"+side, (0, 0, 0)))
            hands.append(hand[1])
            elbow = local("Wrist"+side, (0, -0.35, 0))
            wrist = local("Chest", local("Arm"+side, elbow))
            worst = max(worst, math.dist(hand, wrist))
            if name in AIR_TIMING or name in ("RisingSlash","Flip"):
                assert brim_clearance(hand) > 0.09, (name,frame,side,"glove crosses brim")
                ankle = local("Pelvis", local("Thigh"+side, local("Shin"+side, (0,-0.38,0))))
                if name == "Flip":
                    if 6 <= frame <= 16:
                        assert ankle[1] > 0.55, (name,frame,side,"boot is not tucked")
                elif name == "RisingSlash" and frame <= 6:
                    assert abs(ankle[1]-0.1025) < 1e-5, (name,frame,side,"boot left floor too early")
                elif name in AIR_TIMING or frame >= 10:
                    assert ankle[1] > 0.23, (name,frame,side,"boot is not tucked")
        if min(hands)>crown[1] and angle[-1]>145:
            overhead.append(frame)
    if name in AIR_TIMING:
        length, start, end = AIR_TIMING[name]
        assert len(times) == length + 1 and abs(times[-1][0]*60 - length) < 1e-5
        assert abs(angle[start]) < 15, (name,"blade missed first active frame")
        if name == "AirSlash2":
            assert angle[start] < 0 < angle[end-1] and 9 in overhead, "expected rising cut"
        else:
            assert start-2 in overhead and angle[end-1] < -18, "expected downward cut"
    if name == "RisingSlash":
        assert len(times) == 27 and abs(times[-1][0]*60 - 26) < 1e-5
        assert -15 < angle[6] < 0 < angle[7] and 12 in overhead
        assert all(angle[t] < angle[t+1] for t in range(6,12)), "expected a single upward sweep"
    if clip["name"] in ("Idle","Run"):
        assert min(angle)>48 and max(angle)<65
    if run_tips:
        sway=max(abs(a-b) for a,b in zip(run_tips, run_tips[1:]))
        assert sway<0.04, ("running blade jitter",sway)
        print(f"Run: max sword-tip movement per frame {sway*100:.2f} cm at Lv. 100")
    if flip_tips:
        assert len(times) == 25 and abs(times[-1][0]*60 - 24) < 1e-5
        print(f"Flip: minimum extended sword-tip clearance {min(flip_tips):.3f} m")
    if clip["name"] in ("Slash01","Slash02","Heavy","Lunge","Plunge"):
        assert overhead and min(angle[max(overhead):]) < 0, (clip["name"],"expected overhead chop")
        print(f"{clip['name']}: both hands above crown on frames {overhead}")
    assert worst < 1e-5, (clip["name"], worst)
    print(f"{clip['name']}: {len(times)} keys, max wrist offset {worst:.2e} m")
    return len(times)*2


def check_air_links():
    # Match the last displayed pose to the entry key of each follow-up.
    def pose(name, frame):
        clip = next(c for c in doc["animations"] if c["name"] == name)
        return {(c["target"]["node"], c["target"]["path"]):
                read(clip["samplers"][c["sampler"]]["output"])[frame] for c in clip["channels"]}

    assert pose("Slash02",13) == pose("RisingSlash",0)
    assert pose("RisingSlash",12) == pose("AirSlash1",2)
    assert pose("AirSlash1",9) == pose("AirSlash2",0)
    assert pose("AirSlash2",9) == pose("AirSlash3",0)


if __name__ == "__main__":
    assert len(doc["animations"]) == 14 and any(c["name"] == "Flip" for c in doc["animations"])
    assert all(joint[n] in nodes[joint["Grip"]]["children"] for n in ("Sword","HandL","HandR"))
    check_air_links()
    print(sum(check(clip) for clip in doc["animations"]), "grip checks passed")
