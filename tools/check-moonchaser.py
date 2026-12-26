#!/usr/bin/env python3
"""Validate assets/moonchaser.glb skeleton, 16 clips, unanimated PitchRoot, bow flex, string lock, and clearance."""
import json
import math
from pathlib import Path
import struct

EXPECTED_CLIPS = {
    "Idle": 144,
    "Run": 28,
    "Jump": 36,
    "Land": 7,
    "Flip": 24,
    "Recall": 48,
    "Volley1": 20,
    "Volley2": 20,
    "Volley3": 20,
    "PierceDraw": 36,
    "PierceHold": 24,
    "PierceRelease": 14,
    "Retreat": 24,
    "AirVolley": 20,
    "AirPierce": 36,
    "AirRetreat": 24,
}

REQUIRED_NODES = [
    "Moonchaser",
    "Pelvis",
    "PitchRoot",
    "Chest",
    "Head",
    "PonytailA",
    "PonytailB",
    "RibbonA",
    "RibbonB",
    "Quiver",
    "CoatR",
    "CoatL",
    "ArmR",
    "WristR",
    "HandR",
    "ArmL",
    "WristL",
    "HandL",
    "BowGrip",
    "Longbow",
    "BowLimbU",
    "BowLimbL",
    "StringU",
    "StringL",
    "BowTassel",
    "NockArrow",
    "ThighR",
    "ShinR",
    "FootR",
    "ThighL",
    "ShinL",
    "FootL",
]


def load():
    raw = (Path(__file__).resolve().parents[1] / "assets/moonchaser.glb").read_bytes()
    (length,) = struct.unpack_from("<I", raw, 12)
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

    assert is_child("PitchRoot", "Pelvis")
    assert is_child("Chest", "PitchRoot")
    assert is_child("BowGrip", "HandL")
    assert is_child("Longbow", "BowGrip")
    assert is_child("BowLimbU", "BowGrip")
    assert is_child("BowLimbL", "BowGrip")
    assert is_child("StringU", "BowLimbU")
    assert is_child("StringL", "BowLimbL")
    assert is_child("BowTassel", "BowGrip")
    assert is_child("NockArrow", "BowGrip")

    # PitchRoot must never be targeted by any animation channel
    pitch_idx = by_name["PitchRoot"]
    for clip in doc["animations"]:
        for ch in clip["channels"]:
            assert ch["target"]["node"] != pitch_idx, f"{clip['name']} unexpectedly animates PitchRoot"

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

    rest_tr = {i: n.get("translation", (0.0, 0.0, 0.0)) for i, n in enumerate(nodes)}
    rest_rt = {i: (0.0, 0.0, 0.0, 1.0) for i in range(len(nodes))}
    rest_sc = {i: (1.0, 1.0, 1.0) for i in range(len(nodes))}
    bow_height = math.dist(
        eval_world("BowLimbU", rest_tr, rest_rt, rest_sc, (-0.172, 0.634, 0.0)),
        eval_world("BowLimbL", rest_tr, rest_rt, rest_sc, (-0.172, -0.634, 0.0)),
    )
    assert 1.38 <= bow_height <= 1.56, f"bow height {bow_height:.3f}m out of [1.38, 1.56]"

    # Verify Quiver_fl1 center sits outward over right shoulder (z > 0.18) and visibly high (y > 0.60) in Chest space.
    qfl_node = nodes[by_name["Quiver_fl1"]]
    qfl_pts = []
    for prim in doc["meshes"][qfl_node["mesh"]]["primitives"]:
        acc = doc["accessors"][prim["attributes"]["POSITION"]]
        bv = doc["bufferViews"][acc["bufferView"]]
        off = bv.get("byteOffset", 0)
        qfl_pts.extend(struct.iter_unpack("<fff", buf[off : off + bv["byteLength"]]))
    quiver_tr = nodes[by_name["Quiver"]].get("translation", (0.0, 0.0, 0.0))
    qfl_center = tuple(
        quiver_tr[k] + sum(p[k] for p in qfl_pts) / len(qfl_pts) for k in range(3)
    )
    assert qfl_center[2] > 0.18 and qfl_center[1] > 0.60, (
        f"Quiver_fl1 center in Chest space out of bounds: {qfl_center}"
    )

    max_leg_err = 0.0
    max_arm_err = 0.0
    max_draw_str_err = 0.0
    max_idle_str_gap = 0.0
    saw_limb_flex = False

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

            assert math.dist(eval_world("BowGrip", tr, rt, sc), eval_world("HandL", tr, rt, sc)) < 1e-6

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

            end_u = eval_world("StringU", tr, rt, sc, (0.0, -1.0, 0.0))
            end_l = eval_world("StringL", tr, rt, sc, (0.0, -1.0, 0.0))
            nock = eval_world("NockArrow", tr, rt, sc)
            hand_r = eval_world("HandR", tr, rt, sc)
            max_idle_str_gap = max(max_idle_str_gap, math.dist(end_u, end_l), math.dist(end_u, nock))

            if name == "PierceHold" or (name == "PierceDraw" and f == len(times) - 1):
                err = max(math.dist(end_u, hand_r), math.dist(end_l, hand_r), math.dist(nock, hand_r))
                max_draw_str_err = max(max_draw_str_err, err)
                assert err < 0.02, f"{name} frame {f} string/HandR mismatch: {err:.4f}m"
                limb_u_z = rt[by_name["BowLimbU"]][2]
                limb_l_z = rt[by_name["BowLimbL"]][2]
                if limb_u_z > 0.10 and limb_l_z < -0.10:
                    saw_limb_flex = True

            if name == "Flip":
                u = f / 24.0
                roll = -math.tau * u * u * (3 - 2 * u)
                h = f * (8.0 - 0.25 * (f + 1)) / 60.0
                for pt in (
                    eval_world("BowLimbU", tr, rt, sc, (-0.172, 0.634, 0.0)),
                    eval_world("BowLimbL", tr, rt, sc, (-0.172, -0.634, 0.0)),
                    eval_world("Head", tr, rt, sc, (0.0, 0.35, 0.0)),
                ):
                    y_w = h + 0.9 + pt[0] * math.sin(roll) + (pt[1] - 0.9) * math.cos(roll)
                    assert y_w > 0.0, f"Flip frame {f} clearance below 0: {y_w:.4f}"

    assert max_arm_err < 1e-5 and max_leg_err < 1e-5, f"bone length drift arm={max_arm_err} leg={max_leg_err}"
    assert max_idle_str_gap < 0.005, f"string tips diverged: {max_idle_str_gap:.4f}m"
    assert saw_limb_flex, "BowLimbU/L did not flex during full draw"
    print(
        f"OK: {len(clips)} clips, bow={bow_height:.3f}m, arm_err={max_arm_err:.2e}m, "
        f"leg_err={max_leg_err:.2e}m, draw_str_err={max_draw_str_err:.2e}m, str_gap={max_idle_str_gap:.2e}m"
    )


if __name__ == "__main__":
    main()
