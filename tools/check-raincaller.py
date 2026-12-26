#!/usr/bin/env python3
"""Validate assets/raincaller.glb skeleton, 18 clips, parasol dimensions, glide tilt, IK, and ground clearance."""
import json
import math
from pathlib import Path
import struct

EXPECTED_CLIPS = {
    "Idle": 144,
    "IdleBare": 144,
    "Run": 28,
    "RunBare": 28,
    "Jump": 36,
    "Land": 7,
    "Flip": 24,
    "Recall": 48,
    "Glide": 48,
    "GlideCast": 18,
    "Ink1": 13,
    "Ink2": 14,
    "Ink3": 18,
    "Finger1": 13,
    "Finger2": 14,
    "Finger3": 18,
    "Throw": 24,
    "Slide": 22,
}

REQUIRED_NODES = [
    "Raincaller",
    "Pelvis",
    "Chest",
    "Head",
    "Hairpin",
    "HairTailA",
    "HairTailB",
    "SilkA",
    "SilkB",
    "SilkC",
    "SilkD",
    "SilkE",
    "CoatBack",
    "CoatR",
    "CoatL",
    "ArmR",
    "WristR",
    "HandR",
    "ArmL",
    "WristL",
    "HandL",
    "HandR_grip",
    "HandR_seal",
    "UmbrellaGrip",
    "Umbrella",
    "UmbrellaTassel",
    "CanopyOpen",
    "ThighR",
    "ShinR",
    "FootR",
    "ThighL",
    "ShinL",
    "FootL",
] + [f"{p}{k}" for k in range(8) for p in ("RibMount", "Rib", "Gore")]


def load():
    raw = (Path(__file__).resolve().parents[1] / "assets/raincaller.glb").read_bytes()
    length, = struct.unpack_from("<I", raw, 12)
    doc = json.loads(raw[20 : 20 + length])
    buf = raw[length + 28 :]
    return doc, buf


def read(doc, buf, index):
    acc = doc["accessors"][index]
    view = doc["bufferViews"][acc["bufferView"]]
    width = {"VEC3": 3, "VEC4": 4, "SCALAR": 1}[acc["type"]]
    off = view.get("byteOffset", 0)
    return list(struct.iter_unpack("<" + "f" * width, buf[off : off + view["byteLength"]]))


def q_rot(q, v):
    x, y, z, w = q
    a, b, c = v
    i = 2 * (y * c - z * b)
    j = 2 * (z * a - x * c)
    k = 2 * (x * b - y * a)
    return (a + w * i + y * k - z * j, b + w * j + z * i - x * k, c + w * k + x * j - y * i)


def main():
    doc, buf = load()
    nodes = doc["nodes"]
    by_name = {n["name"]: i for i, n in enumerate(nodes)}
    for req in REQUIRED_NODES:
        assert req in by_name, f"missing required node {req}"

    parent_of = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent_of[c] = i

    def is_child(child, parent):
        return by_name[child] in nodes[by_name[parent]].get("children", [])

    for child in ("UmbrellaGrip", "HandR_grip", "HandR_seal"):
        assert is_child(child, "HandR"), f"{child} must be direct child of HandR"
    assert is_child("Umbrella", "UmbrellaGrip")
    assert is_child("CanopyOpen", "Umbrella")
    assert is_child("UmbrellaTassel", "Umbrella")

    clips = {c["name"]: c for c in doc["animations"]}
    assert set(clips) == set(EXPECTED_CLIPS), f"clip mismatch: {set(clips) ^ set(EXPECTED_CLIPS)}"

    def eval_world(name, translations, rotations, scales, pt=(0.0, 0.0, 0.0)):
        idx = by_name[name]
        cur = pt
        while idx in parent_of:
            s = scales.get(idx, (1.0, 1.0, 1.0))
            r = rotations.get(idx, (0.0, 0.0, 0.0, 1.0))
            t = translations.get(idx, (0.0, 0.0, 0.0))
            cur = q_rot(r, (cur[0] * s[0], cur[1] * s[1], cur[2] * s[2]))
            cur = (cur[0] + t[0], cur[1] + t[1], cur[2] + t[2])
            idx = parent_of[idx]
        return cur

    def eval_dir(name, rotations, vec=(0.0, 1.0, 0.0)):
        idx = by_name[name]
        cur = vec
        while idx in parent_of:
            cur = q_rot(rotations.get(idx, (0.0, 0.0, 0.0, 1.0)), cur)
            idx = parent_of[idx]
        return cur

    # Check closed length from shaft bounds
    pommel = eval_world("UmbrellaTassel", {i: n.get("translation", (0, 0, 0)) for i, n in enumerate(nodes)}, {}, {}, (0, 0, 0))
    finial = eval_world("Umbrella", {i: n.get("translation", (0, 0, 0)) for i, n in enumerate(nodes)}, {}, {}, (0, 1.18, 0))
    closed_len = math.dist(pommel, finial)
    assert abs(closed_len - 1.36) < 0.03, f"closed parasol length {closed_len:.4f} != 1.36"

    max_leg_err = 0.0
    max_arm_err = 0.0
    for name, expected_len in EXPECTED_CLIPS.items():
        clip = clips[name]
        channels = []
        times = None
        for ch in clip["channels"]:
            samp = clip["samplers"][ch["sampler"]]
            ts = [x[0] for x in read(doc, buf, samp["input"])]
            vals = read(doc, buf, samp["output"])
            assert len(ts) == len(vals)
            assert all(math.isfinite(t) for t in ts) and ts == sorted(ts)
            assert all(math.isfinite(c) for row in vals for c in row)
            if times is None:
                times = ts
            channels.append((ch["target"], vals))
        assert abs(times[-1] * 60.0 - expected_len) < 1e-4, f"{name} duration {times[-1]*60:.3f} != {expected_len}"

        for f in range(len(times)):
            tr = {i: n.get("translation", (0.0, 0.0, 0.0)) for i, n in enumerate(nodes)}
            rt = {i: n.get("rotation", (0.0, 0.0, 0.0, 1.0)) for i, n in enumerate(nodes)}
            sc = {i: n.get("scale", (1.0, 1.0, 1.0)) for i, n in enumerate(nodes)}
            for tgt, vals in channels:
                d = tr if tgt["path"] == "translation" else rt if tgt["path"] == "rotation" else sc
                d[tgt["node"]] = vals[f]

            # UmbrellaGrip origin must match HandR origin exactly
            grip_p = eval_world("UmbrellaGrip", tr, rt, sc)
            hand_p = eval_world("HandR", tr, rt, sc)
            assert math.dist(grip_p, hand_p) < 1e-6

            # Check arm & leg bone lengths (hierarchy integrity)
            for side in "RL":
                sh = eval_world(f"Arm{side}", tr, rt, sc)
                el = eval_world(f"Wrist{side}", tr, rt, sc)
                wr = eval_world(f"Hand{side}", tr, rt, sc)
                max_arm_err = max(max_arm_err, abs(math.dist(sh, el) - 0.31), abs(math.dist(el, wr) - 0.31))

                hp = eval_world(f"Thigh{side}", tr, rt, sc)
                kn = eval_world(f"Shin{side}", tr, rt, sc)
                ak = eval_world(f"Foot{side}", tr, rt, sc)
                max_leg_err = max(max_leg_err, abs(math.dist(hp, kn) - 0.38), abs(math.dist(kn, ak) - 0.38))
                sole_y = ak[1] - 0.1025
                assert sole_y >= -0.02, f"{name} frame {f} foot {side} below ground: {sole_y:.4f}"

            # Parasol geometry checks
            hub = eval_world("CanopyOpen", tr, rt, sc)
            rib0 = eval_world("Rib0", tr, rt, sc, (0.0, -0.62, 0.0))
            rib4 = eval_world("Rib4", tr, rt, sc, (0.0, -0.62, 0.0))
            diam = math.dist(rib0, rib4)
            axis = eval_dir("Umbrella", rt)
            tilt_deg = math.degrees(math.acos(max(-1.0, min(1.0, axis[1]))))
            if name == "Idle":
                rad = math.dist(hub, eval_world("Rib0", tr, rt, sc, (0.0, -0.62, 0.0)))
                assert diam <= 0.30, f"Idle canopy not closed: diam={diam:.3f}"
                assert abs(math.hypot(rib0[0] - hub[0], rib0[2] - hub[2]) - 0.108) <= 0.13 or rad <= 0.65
            if name in ("Glide", "GlideCast"):
                assert abs(diam - 1.18) < 0.03, f"{name} frame {f} open diam {diam:.4f} != 1.18"
                assert abs(tilt_deg - 32.0) < 2.5, f"{name} frame {f} tilt {tilt_deg:.2f} != 32"
            if name == "Ink3" and 5 <= f <= 9:
                assert abs(diam - 1.18) < 0.03, f"Ink3 burst frame {f} open diam {diam:.4f} != 1.18"
            if name == "Throw" and f == 8:
                assert abs(diam - 1.18) < 0.03, f"Throw release open diam {diam:.4f} != 1.18"
            if name == "Flip":
                u = f / 24.0
                roll = -math.tau * u * u * (3 - 2 * u)
                h = f * (8.0 - 0.25 * (f + 1)) / 60.0
                for pt in (eval_world("Umbrella", tr, rt, sc, (0, 1.18, 0)), eval_world("Hairpin", tr, rt, sc)):
                    y_w = h + 0.9 + pt[0] * math.sin(roll) + (pt[1] - 0.9) * math.cos(roll)
                    assert y_w > 0.0, f"Flip frame {f} clearance below 0: {y_w:.4f}"

    assert max_arm_err < 1e-5 and max_leg_err < 1e-5, f"bone length drift arm={max_arm_err} leg={max_leg_err}"
    print(f"OK: {len(clips)} clips, closed={closed_len:.3f}m, arm_err={max_arm_err:.2e}m, leg_err={max_leg_err:.2e}m")


if __name__ == "__main__":
    main()
