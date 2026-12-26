#!/usr/bin/env python3
"""Compile Moonchaser + Longbow Sculta parts, then bake articulated skeleton and 16 60 Hz glTF clips."""
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = (
    os.getenv("SCULTA")
    or shutil.which("sculta")
    or str(Path.home() / ".local/bin/sculta")
    if (Path.home() / ".local/bin/sculta").exists()
    else str(Path.home() / ".local/share/sculta-0.4.6/node_modules/.bin/sculta")
)

ARM = 0.31
LEG = 0.38
SOLE = 0.1025
HIP_REST = 0.805
BRACE_X = -0.172
LIMB_HINGE_Y = 0.12
TIP_LOCAL_U = (-0.172, 0.634, 0.0)
TIP_LOCAL_L = (-0.172, -0.634, 0.0)
REST_LOCAL_POS = (0.034, 0.046, 0.016)


def eval_sculta(path: Path):
    source = path.read_text()
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "part.glb"
        res = subprocess.run(
            [CLI, "eval", "--strict", "--scene", "--out", str(out)],
            input=source,
            text=True,
            stdout=subprocess.PIPE,
            check=True,
        )
        data = out.read_bytes()
    (n,) = struct.unpack_from("<I", data, 12)
    doc = json.loads(data[20 : 20 + n])
    ok_count = res.stdout.count("WT=ok NM=0")
    if len(doc["nodes"]) != ok_count:
        raise ValueError(f"{path.name}: expected WT=ok NM=0 on all {len(doc['nodes'])} nodes, got {ok_count}")
    print(f"{path.name}: {res.stdout.splitlines()[0]} ({ok_count} watertight)")
    return doc, bytearray(data[28 + n :])


def merge_sculta(body_doc, body_buf, prop_doc, prop_buf):
    """Merge prop_doc glTF resources into body_doc so one GLB carries both assemblies."""
    buf = bytearray(body_buf)
    while len(buf) % 4:
        buf.append(0)
    byte_off = len(buf)
    buf.extend(prop_buf)

    bv_off = len(body_doc.get("bufferViews", []))
    acc_off = len(body_doc.get("accessors", []))
    mat_off = len(body_doc.get("materials", []))
    mesh_off = len(body_doc.get("meshes", []))

    for bv in prop_doc.get("bufferViews", []):
        copy = dict(bv)
        copy["byteOffset"] = copy.get("byteOffset", 0) + byte_off
        body_doc["bufferViews"].append(copy)

    for acc in prop_doc.get("accessors", []):
        copy = dict(acc)
        if "bufferView" in copy:
            copy["bufferView"] += bv_off
        body_doc["accessors"].append(copy)

    for mat in prop_doc.get("materials", []):
        body_doc["materials"].append(dict(mat))

    for mesh in prop_doc.get("meshes", []):
        copy = {"name": mesh.get("name", ""), "primitives": []}
        for prim in mesh["primitives"]:
            p = {
                "attributes": {k: v + acc_off for k, v in prim["attributes"].items()},
            }
            if "indices" in prim:
                p["indices"] = prim["indices"] + acc_off
            if "material" in prim:
                p["material"] = prim["material"] + mat_off
            if "mode" in prim:
                p["mode"] = prim["mode"]
            copy["primitives"].append(p)
        body_doc["meshes"].append(copy)

    nodes = list(body_doc["nodes"])
    for node in prop_doc["nodes"]:
        copy = dict(node)
        if "mesh" in copy:
            copy["mesh"] += mesh_off
        nodes.append(copy)
    body_doc["nodes"] = nodes
    return body_doc, buf


# Skeleton offsets in glTF space (+X forward, +Y up, +Z near/right side).
# PitchRoot is deliberately omitted from all animation channels so runtime aiming rotates it cleanly.
BONES = {
    "Pelvis": ("Moonchaser", 0.0, HIP_REST, 0.0),
    "PitchRoot": ("Pelvis", 0.0, 0.0, 0.0),
    "Chest": ("PitchRoot", 0.0, 0.0, 0.0),
    "Head": ("Chest", 0.012, 0.548, 0.0),
    "PonytailA": ("Head", -0.155, 0.285, 0.0),
    "PonytailB": ("PonytailA", -0.165, -0.175, 0.0),
    "RibbonA": ("Chest", -0.155, 0.475, 0.0),
    "RibbonB": ("RibbonA", -0.235, -0.088, 0.0),
    "Quiver": ("Chest", -0.145, 0.295, 0.105),
    "CoatR": ("Pelvis", 0.0, -0.018, 0.172),
    "CoatL": ("Pelvis", 0.0, -0.018, -0.172),
    "BowGrip": ("HandL", 0.0, 0.0, 0.0),
    "Longbow": ("BowGrip", 0.0, 0.0, 0.0),
    "BowLimbU": ("BowGrip", 0.0, LIMB_HINGE_Y, 0.0),
    "BowLimbL": ("BowGrip", 0.0, -LIMB_HINGE_Y, 0.0),
    "StringU": ("BowLimbU", *TIP_LOCAL_U),
    "StringL": ("BowLimbL", *TIP_LOCAL_L),
    "BowTassel": ("BowGrip", -0.018, -0.105, 0.0),
    "NockArrow": ("BowGrip", BRACE_X, REST_LOCAL_POS[1], REST_LOCAL_POS[2]),
}
for side, z in [("R", 1.0), ("L", -1.0)]:
    BONES.update(
        {
            f"Arm{side}": ("Chest", 0.0, 0.445, 0.195 * z),
            f"Wrist{side}": (f"Arm{side}", 0.0, -ARM, 0.0),
            f"Hand{side}": (f"Wrist{side}", 0.0, -ARM, 0.0),
            f"Thigh{side}": ("Pelvis", 0.022 * z, 0.0, 0.112 * z),
            f"Shin{side}": (f"Thigh{side}", 0.0, -LEG, 0.0),
            f"Foot{side}": (f"Shin{side}", 0.0, -LEG, 0.0),
        }
    )


# ---- Vector & Quaternion Math ----
def v_add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def v_sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def v_len(a):
    return math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])


def v_norm(a):
    ln = v_len(a) or 1.0
    return (a[0] / ln, a[1] / ln, a[2] / ln)


def q_mul(a, b):
    x, y, z, w = a
    X, Y, Z, W = b
    return (
        w * X + x * W + y * Z - z * Y,
        w * Y - x * Z + y * W + z * X,
        w * Z + x * Y - y * X + z * W,
        w * W - x * X - y * Y - z * Z,
    )


def q_conj(q):
    return (-q[0], -q[1], -q[2], q[3])


def q_norm(q):
    l = math.sqrt(sum(c * c for c in q)) or 1.0
    return tuple(c / l for c in q)


def qx(deg):
    a = math.radians(deg) * 0.5
    return (math.sin(a), 0.0, 0.0, math.cos(a))


def qy(deg):
    a = math.radians(deg) * 0.5
    return (0.0, math.sin(a), 0.0, math.cos(a))


def qz(deg):
    a = math.radians(deg) * 0.5
    return (0.0, 0.0, math.sin(a), math.cos(a))


def q_euler(rx, ry, rz):
    return q_norm(q_mul(qy(ry), q_mul(qx(rx), qz(rz))))


def q_rot_vec(q, v):
    x, y, z, w = q
    a, b, c = v
    i = 2.0 * (y * c - z * b)
    j = 2.0 * (z * a - x * c)
    k = 2.0 * (x * b - y * a)
    return (a + w * i + y * k - z * j, b + w * j + z * i - x * k, c + w * k + x * j - y * i)


def q_arc(src, dst):
    """Shortest-arc quaternion rotating unit vector src onto unit vector dst."""
    sx, sy, sz = v_norm(src)
    dx, dy, dz = v_norm(dst)
    dot = sx * dx + sy * dy + sz * dz
    if dot < -0.999999:
        axis = (0.0, 0.0, 1.0) if abs(sx) < 0.9 else (0.0, 1.0, 0.0)
        cx = sy * axis[2] - sz * axis[1]
        cy = sz * axis[0] - sx * axis[2]
        cz = sx * axis[1] - sy * axis[0]
        return q_norm((cx, cy, cz, 0.0))
    cx = sy * dz - sz * dy
    cy = sz * dx - sx * dz
    cz = sx * dy - sy * dx
    return q_norm((cx, cy, cz, 1.0 + dot))


def smoothstep(u):
    u = max(0.0, min(1.0, u))
    return u * u * (3.0 - 2.0 * u)


def keys(t, frames):
    if t <= frames[0][0]:
        return list(frames[0][1:])
    for a, b in zip(frames, frames[1:]):
        if t <= b[0]:
            s = smoothstep((t - a[0]) / max(1e-6, b[0] - a[0]))
            return [x + (y - x) * s for x, y in zip(a[1:], b[1:])]
    return list(frames[-1][1:])


def solve_leg(x, y, length):
    """2-bone planar IK for leg in XY plane (knees bend forward +X)."""
    d = min(2.0 * length - 1e-4, math.hypot(x, y))
    base = math.atan2(x, -y)
    half = math.acos(min(1.0, d / (2.0 * length)))
    return math.degrees(base + half), math.degrees(-2.0 * half)


def solve_arm(target, sign, lift=0.0):
    """Exact 2-bone 3D arm IK returning (q_arm_chest, q_wrist_arm)."""
    x, y, z = target
    max_reach = 2.0 * ARM - 1e-3
    dist = math.hypot(x, y, z)
    if dist > max_reach:
        s = max_reach / dist
        x, y, z = x * s, y * s, z * s
        dist = max_reach
    if dist < 0.05:
        dist = 0.05
        y = -0.05
    pole = (y - 0.18 * sign * (1.0 - lift), -x, sign * (0.48 + 0.85 * lift))
    proj = (pole[0] * x + pole[1] * y + pole[2] * z) / (dist * dist)
    nx, ny, nz = pole[0] - proj * x, pole[1] - proj * y, pole[2] - proj * z
    nlen = math.sqrt(nx * nx + ny * ny + nz * nz)
    if nlen < 1e-5:
        nx, ny, nz, nlen = 0.0, 0.0, sign, 1.0
    radius = math.sqrt(max(0.0, ARM * ARM - (dist * 0.5) ** 2))
    bx, by, bz = nx * radius / nlen, ny * radius / nlen, nz * radius / nlen

    q_upper = q_arc((0.0, -1.0, 0.0), (0.5 * x + bx, 0.5 * y + by, 0.5 * z + bz))
    q_fore = q_arc((0.0, -1.0, 0.0), (0.5 * x - bx, 0.5 * y - by, 0.5 * z - bz))
    return q_upper, q_norm(q_mul(q_conj(q_upper), q_fore))


def q_chest_hand(q_chest, q_arm, q_wrist, q_desired_pelvis):
    parent = q_mul(q_mul(q_chest, q_arm), q_wrist)
    return q_norm(q_mul(q_conj(parent), q_desired_pelvis))


# ---- Clip Definitions (16 clips at 60 Hz) ----
CLIPS = {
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


def sample_pose(clip, t, length):
    p = math.tau * t / length
    dx, sink, lean, twist, roll = 0.0, 0.0, 4.0, -10.0, 0.0
    head_pitch, head_yaw = 0.0, 10.0
    feet = [(0.16, 0.0, 0.0), (-0.18, 0.0, 0.0)]
    # Held bow hand (left hand = -Z) and relaxed draw hand (right hand = +Z) in Chest space
    hand_l = (0.28, 0.08, -0.32)
    hand_r = (0.16, 0.04, 0.34)
    # Bow orientation in Pelvis space (rx cant, ry yaw, rz forward/back tilt)
    bow_rot = (-14.0, -10.0, 20.0)
    draw_amt = 0.0  # 0 = un-drawn string straight between limb tips; >0 = HandR locked onto nock!
    arrow_on = False
    wind, wave = 0.18, p
    lift_l, lift_r = 0.0, 0.0

    if clip == "Idle":
        sink = 0.015 * math.cos(p)
        lean = 4.0 + 1.6 * math.sin(p)
        twist = -14.0 + 3.0 * math.sin(p * 0.5)
        head_pitch = -2.0 * math.cos(p)
        head_yaw = 14.0 - 2.0 * math.sin(p * 0.5)
        hand_l = (0.28 + 0.012 * math.sin(p), 0.08 + 0.018 * math.cos(p), -0.32)
        hand_r = (0.16, 0.03 + 0.014 * math.sin(p - 0.5), 0.33)
        bow_rot = (-16.0 + 1.5 * math.cos(p), -10.0, 18.0 + 2.0 * math.sin(p))
        wind = 0.24 + 0.10 * math.sin(p)

    elif clip == "Run":
        for i in range(2):
            f = (t + i * length / 2.0) % length
            if f < 9:
                feet[i] = (0.35 - f / 12.5, 0.0, 0.0)
            else:
                feet[i] = tuple(
                    keys(
                        f,
                        [
                            (9, -0.37, 0.0, 0.0),
                            (13, -0.50, 0.22, -46.0),
                            (18, -0.18, 0.35, -52.0),
                            (23, 0.28, 0.22, -14.0),
                            (26, 0.41, 0.10, 8.0),
                            (28, 0.35, 0.0, 0.0),
                        ],
                    )
                )
        sink = 0.046 + 0.032 * math.sin(2.0 * p - 0.4)
        lean = 18.0 + 2.5 * math.sin(2.0 * p)
        twist = -14.0 - 8.0 * math.sin(p)
        head_pitch = -lean * 0.68
        head_yaw = -twist * 0.72
        # Left arm carries recurve bow steady diagonally behind shoulder, right arm pumps
        hand_l = (0.24 + 0.06 * math.sin(p), 0.08 + 0.03 * math.cos(2 * p), -0.32)
        hand_r = (0.18 - 0.16 * math.sin(p), 0.06 + 0.05 * math.cos(2 * p), 0.31)
        bow_rot = (-20.0, -18.0, 44.0 + 5.0 * math.sin(2 * p))
        wind = 1.0

    elif clip == "Jump":
        wave = math.tau * t / 36.0
        up, back, lean, rz_b = keys(
            t,
            [
                (0, 0.0, 0.0, 12.0, 18.0),
                (9, 0.38, 0.30, 18.0, 32.0),
                (19, 0.42, 0.28, 8.0, 48.0),
                (30, 0.20, 0.12, -3.0, 56.0),
                (36, 0.0, 0.0, 4.0, 20.0),
            ],
        )
        feet = [(0.20 + up * 0.18, up, -up * 46.0), (-0.20 - back * 0.50, back, -back * 120.0)]
        twist = -18.0
        head_yaw = 18.0
        hand_l = (0.28, 0.18 + 0.10 * math.sin(wave * 0.5), -0.33)
        hand_r = (0.14, 0.16 + 0.12 * math.sin(wave * 0.5), 0.34)
        bow_rot = (-22.0, -14.0, rz_b)
        wind = 0.78 + 0.22 * math.sin(wave * 0.5)
        lift_l = 0.35

    elif clip == "Land":
        sink, lean, rz_b = keys(t, [(0, 0.0, 4.0, 38.0), (2, 0.14, 20.0, 48.0), (7, 0.0, 4.0, 18.0)])
        twist = -14.0
        head_yaw = 14.0
        hand_l = (0.28, 0.08 - sink * 0.2, -0.32)
        hand_r = (0.16, 0.04, 0.33)
        bow_rot = (-16.0, -10.0, rz_b)
        wind = 0.58

    elif clip == "Flip":
        (tuck,) = keys(t, [(0, 0.0), (6, 1.0), (16, 1.0), (24, 0.0)])
        jump_f = t + 2.5
        up, back, base_lean, base_rz = keys(
            min(36.0, jump_f),
            [(0, 0.0, 0.0, 12.0, 18.0), (9, 0.38, 0.30, 18.0, 32.0), (19, 0.42, 0.28, 8.0, 48.0), (36, 0.0, 0.0, 4.0, 20.0)],
        )
        feet = [
            (0.20 + (0.10 - 0.20) * tuck, up + (0.50 - up) * tuck, -52.0 * tuck),
            (-0.20 + (-0.08 + 0.20) * tuck, back + (0.44 - back) * tuck, -76.0 * tuck),
        ]
        lean = base_lean + (30.0 - base_lean) * tuck
        sink = 0.06 * tuck
        twist = -12.0
        head_yaw = 12.0
        # Tuck bow tightly horizontal along Z near torso so somersault clears ground cleanly.
        hand_l = (0.22 - 0.04 * tuck, 0.18 + 0.08 * tuck, -0.26)
        hand_r = (0.18, 0.16, 0.26)
        bow_rot = (-88.0 * tuck - 16.0 * (1.0 - tuck), 0.0, 62.0 * tuck + base_rz * (1.0 - tuck))
        wind = 0.95

    elif clip == "Recall":
        sink = 0.04 + 0.015 * math.sin(p)
        lean = 2.0 + 1.5 * math.sin(p)
        twist = -24.0
        head_pitch = -6.0 * math.sin(p * 0.5)
        head_yaw = 24.0
        hand_l = (0.34, 0.30 + 0.02 * math.sin(p), -0.24)
        hand_r = (0.28, 0.24 + 0.02 * math.cos(p), 0.18)
        bow_rot = (-12.0, -8.0, 8.0)
        wind = 0.45 + 0.20 * math.sin(p)
        lift_l = 0.4

    elif clip in ("Volley1", "Volley2", "Volley3", "AirVolley"):
        air = clip == "AirVolley"
        finisher = clip == "Volley3"
        peak_draw = 0.92 if finisher else 0.72
        cant = 16.0 if clip == "Volley2" else (-8.0 if finisher else 0.0)
        draw_amt, lean, twist, recoil = keys(
            t,
            [
                (0, 0.20, 6.0, -42.0, 0.0),
                (5, peak_draw, 8.0 if finisher else 6.0, -48.0 if finisher else -44.0, 0.0),
                (7, peak_draw, 8.0, -50.0, 0.0),
                (9, 0.0, 3.0, -42.0, 1.0),
                (14, 0.0, 5.0, -34.0, 0.35),
                (20, 0.0, 5.0, -30.0, 0.0),
            ],
        )
        sink = 0.04 if finisher else 0.02
        if air:
            feet = [(0.16, 0.22, -26.0), (-0.20, 0.30, -38.0)]
            sink = 0.0
        else:
            feet = [(0.24, 0.0, 0.0), (-0.26, 0.0, 0.0)]
        head_yaw = -twist * 0.92
        head_pitch = -lean * 0.55
        hand_l = (0.52 - 0.03 * recoil, 0.40 + 0.03 * recoil, -0.02)
        bow_rot = (cant, 0.0, 4.0 * recoil)
        arrow_on = draw_amt > 0.02
        wind = 0.70 + 0.30 * recoil
        lift_l = 0.85
        lift_r = 0.72

    elif clip == "PierceDraw":
        draw_amt, lean, twist = keys(
            t,
            [
                (0, 0.12, 6.0, -40.0),
                (8, 0.28, 7.0, -46.0),
                (24, 0.78, 8.0, -52.0),
                (36, 1.00, 9.0, -55.0),
            ],
        )
        sink = 0.05 * draw_amt
        feet = [(0.28, 0.0, 0.0), (-0.30, 0.0, 0.0)]
        head_yaw = -twist * 0.95
        head_pitch = -lean * 0.55
        hand_l = (0.54, 0.41, -0.02)
        bow_rot = (0.0, 0.0, 0.0)
        arrow_on = True
        wind = 0.55 + 0.45 * draw_amt
        lift_l = 0.92
        lift_r = 0.86

    elif clip == "PierceHold":
        # Full-tension subtle breathing & string tremor loop
        draw_amt = 1.0
        tremor = math.sin(p * 3.0)
        lean = 9.0 + 0.6 * math.sin(p)
        twist = -55.0 + 0.8 * math.sin(p)
        sink = 0.05 + 0.008 * math.cos(p)
        feet = [(0.28, 0.0, 0.0), (-0.30, 0.0, 0.0)]
        head_yaw = -twist * 0.95
        head_pitch = -lean * 0.55
        hand_l = (0.54 + 0.004 * tremor, 0.41 + 0.005 * math.sin(p), -0.02)
        bow_rot = (0.0, 0.0, 0.5 * tremor)
        arrow_on = True
        wind = 0.95 + 0.08 * tremor
        lift_l = 0.95
        lift_r = 0.90

    elif clip == "PierceRelease":
        snap, lean, twist, sink = keys(
            t,
            [
                (0, 1.0, 4.0, -54.0, 0.06),
                (3, 0.0, 0.0, -46.0, 0.03),
                (8, 0.0, 3.0, -34.0, 0.02),
                (14, 0.0, 4.0, -24.0, 0.01),
            ],
        )
        feet = [(0.28, 0.0, 0.0), (-0.30, 0.0, 0.0)]
        head_yaw = -twist * 0.92
        head_pitch = -lean * 0.55
        hand_l = (0.50, 0.42 + 0.04 * (1.0 - snap), -0.04)
        bow_rot = (0.0, 0.0, 8.0 * (1.0 - snap))
        arrow_on = False
        wind = 1.0
        lift_l = 0.85
        lift_r = 0.65

    elif clip in ("Retreat", "AirRetreat"):
        air = clip == "AirRetreat"
        draw_amt, lean, twist, kick = keys(
            t,
            [
                (0, 0.35, -8.0, -44.0, 0.0),
                (5, 0.85, -18.0, -50.0, 0.85),
                (9, 0.0, -20.0, -48.0, 1.0),
                (16, 0.0, -10.0, -34.0, 0.45),
                (24, 0.0, 4.0, -16.0, 0.0),
            ],
        )
        if air:
            feet = [(0.26 + 0.14 * kick, 0.28 + 0.08 * kick, -34.0), (-0.18 - 0.16 * kick, 0.14, -18.0)]
        else:
            feet = [(0.30 + 0.12 * kick, 0.22 * kick, -28.0 * kick), (-0.26, 0.04 * kick, 0.0)]
        head_yaw = -twist * 0.92
        head_pitch = -lean * 0.6
        hand_l = (0.52, 0.36 + 0.06 * kick, -0.02)
        bow_rot = (-10.0, 0.0, -8.0 * kick)
        arrow_on = draw_amt > 0.02
        wind = 1.0
        lift_l = 0.88
        lift_r = 0.78

    elif clip == "AirPierce":
        draw_amt, lean, twist = keys(
            t,
            [
                (0, 0.18, 12.0, -44.0),
                (10, 0.42, 14.0, -48.0),
                (24, 0.86, 16.0, -52.0),
                (36, 1.00, 18.0, -55.0),
            ],
        )
        feet = [(0.18, 0.26, -30.0), (-0.22, 0.34, -44.0)]
        head_yaw = -twist * 0.95
        head_pitch = -lean * 0.50
        hand_l = (0.52, 0.36, -0.02)
        bow_rot = (0.0, 0.0, -8.0)  # subtle downward base; PitchRoot applies runtime aim
        arrow_on = True
        wind = 1.0
        lift_l = 0.92
        lift_r = 0.88

    # Ground hip safely so legs never over-extend.
    hip = HIP_REST - sink
    for (fx, lift, _), off_z in zip(feet, (0.022, -0.022)):
        reach_sq = (2.0 * LEG - 0.002) ** 2 - (fx - dx - off_z) ** 2
        hip = min(hip, SOLE + lift + math.sqrt(max(0.0, reach_sq)))

    q_chest = q_euler(roll, twist, -lean)
    q_head = q_euler(-roll * 0.5, -twist * 0.5 + head_yaw, lean * 0.72 + head_pitch)
    q_bow_pelvis = q_euler(*bow_rot)

    # Limb flex scales with draw amount!
    bend_deg = 18.0 * draw_amt
    q_limb_u = qz(bend_deg)
    q_limb_l = qz(-bend_deg)

    # Exact bent limb tip positions in BowGrip local space
    tip_u_bow = v_add((0.0, LIMB_HINGE_Y, 0.0), q_rot_vec(q_limb_u, TIP_LOCAL_U))
    tip_l_bow = v_add((0.0, -LIMB_HINGE_Y, 0.0), q_rot_vec(q_limb_l, TIP_LOCAL_L))

    # Nock position in BowGrip space: midpoint between tips when relaxed, pulled back along -X when drawn.
    if draw_amt > 0.001:
        pull = 0.44 * draw_amt
        nock_bow = (BRACE_X - pull, REST_LOCAL_POS[1], REST_LOCAL_POS[2])
    else:
        nock_bow = (0.5 * (tip_u_bow[0] + tip_l_bow[0]), 0.0, 0.0)

    # Transform BowGrip origin from Chest space into Pelvis space via q_chest
    bow_origin_pelvis = q_rot_vec(q_chest, hand_l)
    # Solve left arm so HandL holds BowGrip exactly at hand_l
    ax_l, ay_l, az_l = BONES["ArmL"][1:]
    t_l = (hand_l[0] - ax_l, hand_l[1] - ay_l, hand_l[2] - az_l)
    q_arm_l, q_wrist_l = solve_arm(t_l, -1.0, lift_l)
    q_hand_l = q_chest_hand(q_chest, q_arm_l, q_wrist_l, q_bow_pelvis)

    # When drawing or releasing follow-through, lock HandR onto the bowstring nock (or snap-back behind jaw!)
    if draw_amt > 0.001:
        nock_pelvis = v_add(bow_origin_pelvis, q_rot_vec(q_bow_pelvis, nock_bow))
        hand_r = q_rot_vec(q_conj(q_chest), nock_pelvis)
    elif clip in ("Volley1", "Volley2", "Volley3", "AirVolley", "PierceRelease", "Retreat", "AirRetreat"):
        # Clean release follow-through handR pulled back near cheek/ear
        anchor_bow = (BRACE_X - 0.50, REST_LOCAL_POS[1] + 0.04, REST_LOCAL_POS[2] + 0.04)
        anchor_pelvis = v_add(bow_origin_pelvis, q_rot_vec(q_bow_pelvis, anchor_bow))
        hand_r = q_rot_vec(q_conj(q_chest), anchor_pelvis)

    ax_r, ay_r, az_r = BONES["ArmR"][1:]
    t_r = (hand_r[0] - ax_r, hand_r[1] - ay_r, hand_r[2] - az_r)
    q_arm_r, q_wrist_r = solve_arm(t_r, 1.0, lift_r)

    # Compute exact string orientations & Y-scales in BowLimbU / BowLimbL local space
    # StringU_cord runs along local -Y (length 1.0 m) from TIP_LOCAL_U.
    vec_u_bow = v_sub(nock_bow, tip_u_bow)
    len_u = max(0.05, v_len(vec_u_bow))
    dir_u_local = q_rot_vec(q_conj(q_limb_u), vec_u_bow)
    q_str_u = q_arc((0.0, -1.0, 0.0), dir_u_local)

    vec_l_bow = v_sub(nock_bow, tip_l_bow)
    len_l = max(0.05, v_len(vec_l_bow))
    dir_l_local = q_rot_vec(q_conj(q_limb_l), vec_l_bow)
    q_str_l = q_arc((0.0, -1.0, 0.0), dir_l_local)

    # NockArrow sits at nock_bow and aims straight across arrow rest along +X
    aim_bow = v_sub(REST_LOCAL_POS, nock_bow)
    q_arrow = q_arc((1.0, 0.0, 0.0), aim_bow) if v_len(aim_bow) > 0.05 else (0.0, 0.0, 0.0, 1.0)

    # Tassel hangs downward relative to world even when bow tilts, with gentle breeze sway
    q_tassel_target = qz(6.0 - 10.0 * wind + 8.0 * math.sin(wave - 0.8))
    q_tassel = q_norm(q_mul(q_conj(q_bow_pelvis), q_tassel_target))

    rotations = {
        "Pelvis": (0.0, 0.0, 0.0, 1.0),
        "Chest": q_chest,
        "Head": q_head,
        "PonytailA": qz(12.0 - 10.0 * wind + 6.0 * math.sin(wave)),
        "PonytailB": qz(10.0 - 8.0 * wind + 10.0 * math.sin(wave - 1.2)),
        "RibbonA": qz(52.0 - 16.0 * wind + 8.0 * math.sin(wave)),
        "RibbonB": qz(14.0 + 10.0 * math.sin(wave - 1.4)),
        "Quiver": (0.0, 0.0, 0.0, 1.0),
        "CoatR": q_euler(4.0 + 7.0 * wind, 0.0, 2.0 - 7.0 * wind + 4.0 * math.sin(wave)),
        "CoatL": q_euler(-4.0 - 7.0 * wind, 0.0, 2.0 - 7.0 * wind - 4.0 * math.sin(wave)),
        "ArmL": q_arm_l,
        "WristL": q_wrist_l,
        "HandL": q_hand_l,
        "ArmR": q_arm_r,
        "WristR": q_wrist_r,
        "HandR": (0.0, 0.0, 0.0, 1.0),
        "BowLimbU": q_limb_u,
        "BowLimbL": q_limb_l,
        "StringU": q_str_u,
        "StringL": q_str_l,
        "BowTassel": q_tassel,
        "NockArrow": q_arrow,
    }

    for side, (fx, lift, toe), off_z in zip(("R", "L"), feet, (0.022, -0.022)):
        a, b = solve_leg(fx - dx - off_z, lift + SOLE - hip, LEG)
        rotations[f"Thigh{side}"] = qz(a)
        rotations[f"Shin{side}"] = qz(b)
        rotations[f"Foot{side}"] = qz(toe - a - b)

    translations = {
        "Pelvis": (dx, hip, 0.0),
        "NockArrow": nock_bow,
    }
    scales = {
        "StringU": (1.0, len_u, 1.0),
        "StringL": (1.0, len_l, 1.0),
    }
    return translations, rotations, scales


def bake():
    body_doc, body_buf = eval_sculta(ROOT / "art/moonchaser.sculta")
    prop_doc, prop_buf = eval_sculta(ROOT / "art/longbow.sculta")
    doc, buf = merge_sculta(body_doc, body_buf, prop_doc, prop_buf)

    nodes = doc["nodes"]
    orig_meshes = list(nodes)
    by_name = {}
    for name in ["Moonchaser", *BONES]:
        by_name[name] = len(nodes)
        nodes.append({"name": name, "children": []})
    doc["scenes"] = [{"nodes": [by_name["Moonchaser"]]}]

    for i, node in enumerate(orig_meshes):
        mname = node["name"]
        parent = mname.split("_")[0]
        if parent not in by_name:
            raise ValueError(f"Unmapped mesh node {mname} (prefix {parent})")
        nodes[by_name[parent]]["children"].append(i)

    for name, (parent, x, y, z) in BONES.items():
        nodes[by_name[parent]]["children"].append(by_name[name])
        if (x, y, z) != (0.0, 0.0, 0.0):
            nodes[by_name[name]]["translation"] = [x, y, z]

    for mat in doc.get("materials", []):
        mat["doubleSided"] = True

    def accessor(data, typ):
        while len(buf) % 4:
            buf.append(0)
        offset = len(buf)
        for row in data:
            buf.extend(struct.pack("<" + "f" * len(row), *row))
        view = len(doc["bufferViews"])
        doc["bufferViews"].append({"buffer": 0, "byteOffset": offset, "byteLength": len(buf) - offset})
        entry = {"bufferView": view, "type": typ, "componentType": 5126, "count": len(data)}
        if typ == "SCALAR":
            entry.update(min=data[0], max=data[-1])
        doc["accessors"].append(entry)
        return len(doc["accessors"]) - 1

    doc["animations"] = []
    for clip, length in CLIPS.items():
        step = 4 if clip == "Idle" else 1
        frames = list(range(0, length + 1, step))
        samples = [sample_pose(clip, t, length) for t in frames]
        anim = {"name": clip, "samplers": [], "channels": []}
        time_acc = accessor([[t / 60.0] for t in frames], "SCALAR")

        def track(joint, prop, values):
            assert joint != "PitchRoot", "PitchRoot must remain unanimated for runtime aiming"
            idx = by_name[joint]
            if clip == "Idle":
                nodes[idx][prop] = list(values[0])
            out_acc = accessor(values, "VEC4" if prop == "rotation" else "VEC3")
            anim["channels"].append({"sampler": len(anim["samplers"]), "target": {"node": idx, "path": prop}})
            anim["samplers"].append({"input": time_acc, "output": out_acc, "interpolation": "LINEAR"})

        for joint in samples[0][0]:
            track(joint, "translation", [s[0][joint] for s in samples])
        for joint in samples[0][1]:
            track(joint, "rotation", [s[1][joint] for s in samples])
        for joint in samples[0][2]:
            track(joint, "scale", [s[2][joint] for s in samples])
        doc["animations"].append(anim)

    doc["buffers"] = [{"byteLength": len(buf)}]
    meta = json.dumps(doc, separators=(",", ":"), allow_nan=False).encode()
    meta += b" " * (-len(meta) % 4)
    out = struct.pack("<4sIIII", b"glTF", 2, 28 + len(meta) + len(buf), len(meta), 0x4E4F534A)
    out += meta + struct.pack("<II", len(buf), 0x004E4942) + buf
    dest = ROOT / "assets/moonchaser.glb"
    dest.write_bytes(out)
    print(f"Moonchaser GLB: {len(out)} bytes, {len(BONES)} joints, {len(CLIPS)} clips")


if __name__ == "__main__":
    bake()
