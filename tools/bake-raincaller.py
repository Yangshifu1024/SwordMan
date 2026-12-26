#!/usr/bin/env python3
"""Compile Raincaller + Parasol Sculta parts, then bake articulated skeleton and 18 60 Hz glTF clips."""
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
NUM_RIBS = 8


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
    n, = struct.unpack_from("<I", data, 12)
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
BONES = {
    "Pelvis": ("Raincaller", 0.0, HIP_REST, 0.0),
    "Chest": ("Pelvis", 0.0, 0.0, 0.0),
    "Head": ("Chest", 0.012, 0.548, 0.0),
    "Hairpin": ("Head", -0.048, 0.340, 0.0),
    "HairTailA": ("Head", -0.140, 0.215, 0.0),
    "HairTailB": ("HairTailA", -0.095, -0.255, 0.0),
    "SilkA": ("Chest", -0.145, 0.485, -0.105),
    "SilkB": ("SilkA", -0.325, -0.010, 0.0),
    "SilkC": ("SilkB", -0.315, -0.010, 0.0),
    "SilkD": ("Chest", -0.140, 0.475, 0.115),
    "SilkE": ("SilkD", -0.300, -0.010, 0.0),
    "CoatBack": ("Pelvis", -0.145, -0.010, 0.0),
    "CoatR": ("Pelvis", 0.0, -0.025, 0.195),
    "CoatL": ("Pelvis", 0.0, -0.025, -0.195),
    "UmbrellaGrip": ("HandR", 0.0, 0.0, 0.0),
    "Umbrella": ("UmbrellaGrip", 0.0, 0.0, 0.0),
    "UmbrellaTassel": ("Umbrella", 0.0, -0.18, 0.0),
    "CanopyOpen": ("Umbrella", 0.0, 1.06, 0.0),
    "HandR_grip": ("HandR", 0.0, 0.0, 0.0),
    "HandR_seal": ("HandR", 0.0, 0.0, 0.0),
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
for k in range(NUM_RIBS):
    BONES[f"RibMount{k}"] = ("CanopyOpen", 0.0, 0.0, 0.0)
    BONES[f"Rib{k}"] = (f"RibMount{k}", 0.0, 0.0, 0.0)
    BONES[f"Gore{k}"] = (f"Rib{k}", 0.0, 0.0, 0.0)


# ---- Quaternion & IK Math ----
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
    pole = (y - 0.18 * sign * (1.0 - lift), -x, sign * (0.48 + 0.8 * lift))
    proj = (pole[0] * x + pole[1] * y + pole[2] * z) / (dist * dist)
    nx, ny, nz = pole[0] - proj * x, pole[1] - proj * y, pole[2] - proj * z
    nlen = math.sqrt(nx * nx + ny * ny + nz * nz)
    if nlen < 1e-5:
        nx, ny, nz, nlen = 0.0, 0.0, sign, 1.0
    radius = math.sqrt(max(0.0, ARM * ARM - (dist * 0.5) ** 2))
    bx, by, bz = nx * radius / nlen, ny * radius / nlen, nz * radius / nlen

    def link(s):
        dx = 0.5 * x + s * bx
        dy = 0.5 * y + s * by
        dz = 0.5 * z + s * bz
        horiz = math.hypot(dx, dy)
        roll = math.atan2(-dz, max(1e-6, horiz)) * 0.5
        return q_norm(q_mul(qz(math.degrees(math.atan2(dx, -dy))), (math.sin(roll), 0.0, 0.0, math.cos(roll))))

    q_upper = link(1.0)
    q_fore = link(-1.0)
    # Wait: check sign convention of q_rot_vec(link(1), (0, -ARM, 0)) vs (dx, dy, dz)!
    v_test = q_rot_vec(q_upper, (0.0, -ARM, 0.0))
    err = math.dist(v_test, (0.5 * x + bx, 0.5 * y + by, 0.5 * z + bz))
    if err > 1e-4:
        # Fallback using exact shortest-arc quaternion from (0,-1,0) to unit dir.
        def arc(ux, uy, uz):
            ln = math.sqrt(ux * ux + uy * uy + uz * uz) or 1.0
            ux, uy, uz = ux / ln, uy / ln, uz / ln
            # from (0,-1,0) to (ux,uy,uz): dot = -uy, cross = (uz, 0, -ux)
            dot = -uy
            if dot < -0.999999:
                return (0.0, 0.0, 1.0, 0.0)
            return q_norm((uz, 0.0, -ux, 1.0 + dot))

        q_upper = arc(0.5 * x + bx, 0.5 * y + by, 0.5 * z + bz)
        q_fore = arc(0.5 * x - bx, 0.5 * y - by, 0.5 * z - bz)
    return q_upper, q_norm(q_mul(q_conj(q_upper), q_fore))


def q_chest_hand(q_chest, q_arm, q_wrist, q_desired_pelvis):
    parent = q_mul(q_mul(q_chest, q_arm), q_wrist)
    return q_norm(q_mul(q_conj(parent), q_desired_pelvis))


# ---- Clip Definitions (18 clips at 60 Hz) ----
CLIPS = {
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


def sample_pose(clip, t, length):
    p = math.tau * t / length
    # Defaults (elegant standing stance, closed parasol held slanted at right side)
    dx, sink, lean, twist, roll = 0.0, 0.0, 4.0, -6.0, 0.0
    head_pitch, head_yaw = 0.0, 4.0
    feet = [(0.16, 0.0, 0.0), (-0.18, 0.0, 0.0)]  # (x, lift, toe_deg)
    hand_r = (0.30, 0.14, 0.30)  # chest-local
    hand_l = (0.14, 0.02, -0.34)
    # Desired parasol orientation in Pelvis space (rx, ry, rz). Local +Y is shaft.
    # rz < 0 tilts shaft +X (forward), rx > 0 tilts shaft +Z (right/near camera).
    umb_rot = (18.0, 0.0, -28.0)
    open_amt = 0.0
    canopy_spin = 0.0
    wind, wave = 0.12, p
    bare = False
    lift_r = 0.0
    lift_l = 0.0

    if clip in ("Idle", "IdleBare"):
        bare = clip == "IdleBare"
        sink = 0.015 * math.cos(p)
        lean = 4.0 + 1.8 * math.sin(p)
        twist = -6.0 + 2.5 * math.sin(p * 0.5)
        head_pitch = -2.0 * math.cos(p)
        if bare:
            hand_r = (0.34, 0.24 + 0.02 * math.sin(p), 0.24)
            hand_l = (0.18, 0.06 + 0.015 * math.cos(p), -0.34)
            umb_rot = (10.0, 0.0, -82.0)  # sword-seal points forward +X
        else:
            hand_r = (0.28 + 0.015 * math.sin(p), 0.13 + 0.02 * math.cos(p), 0.30)
            hand_l = (0.16, 0.03 + 0.018 * math.sin(p - 0.5), -0.34)
            umb_rot = (16.0 + 1.5 * math.cos(p), 0.0, -32.0 + 2.0 * math.sin(p))
        wind = 0.22 + 0.10 * math.sin(p)

    elif clip in ("Run", "RunBare"):
        bare = clip == "RunBare"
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
        sink = 0.048 + 0.034 * math.sin(2.0 * p - 0.4)
        lean = 18.0 + 2.5 * math.sin(2.0 * p)
        twist = -10.0 * math.sin(p)
        head_pitch = -lean * 0.68
        wind = 1.0
        if bare:
            hand_r = (0.24 - 0.14 * math.sin(p), 0.10 + 0.05 * math.cos(2 * p), 0.28)
            hand_l = (0.22 + 0.16 * math.sin(p), 0.08 + 0.05 * math.cos(2 * p), -0.30)
            umb_rot = (8.0, 0.0, -76.0 + 10.0 * math.sin(p))
        else:
            # Closed parasol streams gracefully behind right shoulder
            hand_r = (0.22 + 0.03 * math.cos(p), 0.10 + 0.02 * math.sin(2 * p), 0.31)
            hand_l = (0.26 + 0.15 * math.sin(p), 0.10 + 0.04 * math.cos(2 * p), -0.30)
            umb_rot = (20.0, 0.0, 56.0 + 4.0 * math.sin(2 * p))

    elif clip == "Jump":
        wave = math.tau * t / 36.0
        up, back, lean, rz_u = keys(
            t,
            [
                (0, 0.0, 0.0, 12.0, -24.0),
                (9, 0.38, 0.30, 18.0, -10.0),
                (19, 0.42, 0.28, 8.0, 22.0),
                (30, 0.20, 0.12, -3.0, 42.0),
                (36, 0.0, 0.0, 4.0, -26.0),
            ],
        )
        feet = [(0.20 + up * 0.18, up, -up * 46.0), (-0.20 - back * 0.50, back, -back * 120.0)]
        hand_r = (0.26, 0.24 + 0.10 * math.sin(wave * 0.5), 0.31)
        hand_l = (0.14, 0.16 + 0.14 * math.sin(wave * 0.5), -0.36)
        umb_rot = (22.0, 0.0, rz_u)
        wind = 0.72 + 0.25 * math.sin(wave * 0.5)
        lift_r = 0.35

    elif clip == "Land":
        sink, lean, rz_u = keys(t, [(0, 0.0, 4.0, 32.0), (2, 0.14, 20.0, 48.0), (7, 0.0, 4.0, -28.0)])
        hand_r = (0.28, 0.12 - sink * 0.2, 0.30)
        hand_l = (0.16, 0.04, -0.34)
        umb_rot = (18.0, 0.0, rz_u)
        wind = 0.55

    elif clip == "Flip":
        tuck, = keys(t, [(0, 0.0), (6, 1.0), (16, 1.0), (24, 0.0)])
        jump_f = t + 2.5
        up, back, base_lean, base_rz = keys(
            min(36.0, jump_f),
            [(0, 0.0, 0.0, 12.0, -24.0), (9, 0.38, 0.30, 18.0, -10.0), (19, 0.42, 0.28, 8.0, 22.0), (36, 0.0, 0.0, 4.0, -26.0)],
        )
        feet = [
            (0.20 + (0.10 - 0.20) * tuck, up + (0.50 - up) * tuck, -52.0 * tuck),
            (-0.20 + (-0.08 + 0.20) * tuck, back + (0.44 - back) * tuck, -76.0 * tuck),
        ]
        lean = base_lean + (30.0 - base_lean) * tuck
        sink = 0.06 * tuck
        # Tuck closed parasol horizontally along Z near torso so rotation about y=0.9 clears ground.
        hand_r = (0.22 - 0.04 * tuck, 0.18 + 0.08 * tuck, 0.26)
        hand_l = (0.18, 0.16, -0.26)
        umb_rot = (86.0 * tuck + 18.0 * (1.0 - tuck), 0.0, 68.0 * tuck + base_rz * (1.0 - tuck))
        wind = 0.95

    elif clip == "Recall":
        sink = 0.04 + 0.015 * math.sin(p)
        lean = 2.0 + 1.5 * math.sin(p)
        head_pitch = -6.0 * math.sin(p * 0.5)
        hand_r = (0.34, 0.34 + 0.02 * math.sin(p), 0.22)
        hand_l = (0.32, 0.26 + 0.02 * math.cos(p), -0.18)
        umb_rot = (6.0, 0.0, -6.0)
        open_amt = 0.08 + 0.05 * math.sin(p)
        wind = 0.45 + 0.25 * math.sin(p)
        lift_r = 0.4

    elif clip == "Glide":
        # Open canopy 100%, tilted 32° away from face (-X/+Z plane) so face & red warnings stay clear.
        feet = [(0.14 + 0.04 * math.sin(p), 0.20 + 0.04 * math.sin(p), -24.0), (-0.18 - 0.05 * math.sin(p), 0.28 + 0.04 * math.cos(p), -34.0)]
        lean = 6.0 + 2.0 * math.sin(p)
        twist = 8.0 + 3.0 * math.sin(p)
        head_pitch = 6.0
        hand_r = (0.04, 0.68 + 0.02 * math.sin(p), 0.24)
        hand_l = (0.14, 0.14 + 0.05 * math.cos(p), -0.40)
        # Exactly 32° tilt from vertical +Y (rz = 32° tilts backward -X away from face!).
        umb_rot = (0.0, 0.0, 32.0)
        open_amt = 1.0
        canopy_spin = (t / length) * 360.0
        wind = 0.90 + 0.15 * math.sin(p)
        lift_r = 1.0

    elif clip == "GlideCast":
        # Airborne J while holding open parasol: canopy stays 100% open at 32° tilt, left sleeve slashes ink waves.
        u = t / length
        f = math.sin(math.pi * u)
        feet = [(0.18, 0.22, -26.0), (-0.22, 0.30, -38.0)]
        lean = 8.0 + 8.0 * f
        twist = -28.0 + 62.0 * smoothstep(u)
        head_pitch = 5.0
        hand_r = (0.04, 0.68, 0.24)
        hand_l = (0.28 + 0.20 * f, 0.22 + 0.06 * f, -0.34 + 0.42 * f)
        umb_rot = (0.0, 0.0, 32.0)
        open_amt = 1.0
        canopy_spin = u * 360.0
        wind = 1.0
        lift_r = 1.0
        lift_l = 0.5

    elif clip == "Ink1":
        # Right-to-left diagonal sweeping closed-parasol slash
        dx, sink, lean, twist, hx, hy, hz, rx, rz_u, op = keys(
            t,
            [
                (0, 0.00, 0.02, 6, -12, 0.26, 0.14, 0.34, 24, -20, 0.0),
                (3, -0.02, 0.06, 12, -32, 0.20, 0.34, 0.40, 48, 22, 0.04),
                (6, 0.06, 0.10, 22, 26, 0.44, 0.24, 0.10, -18, -88, 0.10),
                (9, 0.05, 0.08, 18, 34, 0.36, 0.14, -0.10, -40, -104, 0.06),
                (13, 0.00, 0.02, 6, -6, 0.28, 0.14, 0.30, 18, -32, 0.0),
            ],
        )
        feet = [(0.26 + dx * 0.4, 0.0, 0.0), (-0.24, 0.0, 0.0)]
        hand_r = (hx, hy, hz)
        hand_l = (0.10 - 0.12 * (twist / 35.0), 0.16, -0.36)
        umb_rot = (rx, 0.0, rz_u)
        open_amt = op
        wind = 0.85
        lift_r = 0.45

    elif clip == "Ink2":
        # Reverse upward diagonal flick returning left-to-right
        dx, sink, lean, twist, hx, hy, hz, rx, rz_u, op = keys(
            t,
            [
                (0, 0.04, 0.07, 16, 28, 0.36, 0.12, -0.06, -36, -98, 0.04),
                (3, 0.02, 0.09, 10, 38, 0.30, 0.02, -0.12, -52, -76, 0.06),
                (7, 0.08, 0.04, 18, -28, 0.44, 0.36, 0.30, 28, -56, 0.14),
                (10, 0.05, 0.03, 12, -32, 0.38, 0.40, 0.38, 42, -16, 0.08),
                (14, 0.00, 0.02, 6, -6, 0.28, 0.14, 0.30, 18, -32, 0.0),
            ],
        )
        feet = [(0.28, 0.0, 0.0), (-0.26, 0.0, 0.0)]
        hand_r = (hx, hy, hz)
        hand_l = (0.20, 0.12, -0.38)
        umb_rot = (rx, 0.0, rz_u)
        open_amt = op
        wind = 0.90
        lift_r = 0.65

    elif clip == "Ink3":
        # Finisher thrust + dramatic 100% canopy burst spin (frames 5..9), then crisp fold
        dx, sink, lean, twist, hx, hy, hz, rx, rz_u, op, spin = keys(
            t,
            [
                (0, -0.02, 0.05, 10, -24, 0.22, 0.28, 0.36, 36, 10, 0.0, 0.0),
                (3, -0.04, 0.12, 6, -34, 0.18, 0.24, 0.32, 22, -45, 0.22, 90.0),
                (5, 0.10, 0.13, 24, 8, 0.48, 0.26, 0.16, 0, -88, 1.0, 240.0),
                (9, 0.12, 0.11, 22, 16, 0.46, 0.28, 0.18, 0, -84, 1.0, 520.0),
                (13, 0.04, 0.06, 12, 4, 0.34, 0.20, 0.26, 12, -52, 0.35, 680.0),
                (18, 0.00, 0.02, 6, -6, 0.28, 0.14, 0.30, 18, -32, 0.0, 720.0),
            ],
        )
        feet = [(0.34, 0.0, 0.0), (-0.30, 0.0, 0.0)]
        hand_r = (hx, hy, hz)
        hand_l = (-0.06, 0.22, -0.38)
        umb_rot = (rx, 0.0, rz_u)
        open_amt = op
        canopy_spin = spin
        wind = 1.0
        lift_r = 0.55

    elif clip in ("Finger1", "Finger2", "Finger3"):
        bare = True
        u = t / length
        f = math.sin(math.pi * u)
        if clip == "Finger1":
            twist = -28.0 + 60.0 * smoothstep(u)
            hand_r = (0.34 + 0.14 * f, 0.24 + 0.08 * f, 0.28 - 0.34 * f)
            hand_l = (0.14, 0.12, -0.34)
            umb_rot = (0.0, twist * 0.5, -86.0)
        elif clip == "Finger2":
            twist = 30.0 - 62.0 * smoothstep(u)
            hand_r = (0.34 + 0.14 * f, 0.18 + 0.16 * f, -0.04 + 0.38 * f)
            hand_l = (0.24, 0.16, -0.32)
            umb_rot = (0.0, twist * 0.5, -82.0)
        else:
            # Double-palm sword-seal ink burst thrust
            dx, sink, lean, hx, hz = keys(
                t,
                [
                    (0, -0.03, 0.08, 8, 0.16, 0.28),
                    (5, 0.10, 0.12, 22, 0.48, 0.12),
                    (10, 0.11, 0.10, 20, 0.46, 0.14),
                    (18, 0.00, 0.02, 4, 0.34, 0.24),
                ],
            )
            hand_r = (hx, 0.26, hz)
            hand_l = (hx * 0.92, 0.24, -hz)
            umb_rot = (0.0, 0.0, -90.0)
        feet = [(0.28, 0.0, 0.0), (-0.26, 0.0, 0.0)]
        wind = 0.85

    elif clip == "Throw":
        # Open parasol to 100% by frame 8 release, then transition cleanly to bare sword-seal follow-through.
        bare = t >= 8
        dx, sink, lean, twist, hx, hy, hz, rx, rz_u, op, spin = keys(
            t,
            [
                (0, -0.02, 0.05, 8, -22, 0.20, 0.28, 0.38, 22, 28, 0.0, 0.0),
                (4, 0.00, 0.10, 14, -36, 0.16, 0.30, 0.42, 0, -45, 0.65, 180.0),
                (8, 0.10, 0.08, 24, 24, 0.48, 0.32, 0.14, 0, -88, 1.0, 420.0),
                (14, 0.06, 0.05, 16, 20, 0.44, 0.26, 0.18, 0, -86, 1.0, 620.0),
                (24, 0.00, 0.02, 4, -6, 0.34, 0.24, 0.24, 10, -82, 1.0, 720.0),
            ],
        )
        feet = [(0.32, 0.0, 0.0), (-0.28, 0.0, 0.0)]
        hand_r = (hx, hy, hz)
        hand_l = (-0.08, 0.24, -0.36)
        umb_rot = (rx, 0.0, rz_u)
        open_amt = op
        canopy_spin = spin
        wind = 1.0
        lift_r = 0.5

    elif clip == "Slide":
        # Low wind-assisted crouch slide (frames 3..14 low sweep, then graceful recovery)
        dx, sink, lean, twist, rz_u = keys(
            t,
            [
                (0, 0.0, 0.02, 6, -6, -28),
                (3, 0.08, 0.22, 30, -18, 62),
                (14, 0.10, 0.20, 28, 12, 68),
                (22, 0.0, 0.02, 4, -6, -28),
            ],
        )
        sl = keys(t, [(0, 0.0), (4, 1.0), (14, 1.0), (22, 0.0)])[0]
        feet = [(0.16 + 0.30 * sl, 0.02 * sl, -10.0 * sl), (-0.18 - 0.30 * sl, 0.16 * sl, -42.0 * sl)]
        hand_r = (0.20 + 0.10 * sl, 0.16 - 0.08 * sl, 0.34)
        hand_l = (0.34 * sl + 0.14 * (1 - sl), 0.12, -0.34)
        umb_rot = (28.0, 0.0, rz_u)
        open_amt = 0.18 * sl
        wind = 1.0

    # Ground hip safely so legs never over-extend.
    hip = HIP_REST - sink
    for (fx, lift, _), off_z in zip(feet, (0.022, -0.022)):
        reach_sq = (2.0 * LEG - 0.002) ** 2 - (fx - dx - off_z) ** 2
        hip = min(hip, SOLE + lift + math.sqrt(max(0.0, reach_sq)))

    q_chest = q_euler(roll, twist, -lean)
    q_head = q_euler(-roll * 0.5, -twist * 0.5 + head_yaw, lean * 0.72 + head_pitch)
    q_umb_pelvis = q_euler(*umb_rot)

    # Solve both arms in chest space
    ax_r, ay_r, az_r = BONES["ArmR"][1:]
    t_r = (hand_r[0] - ax_r, hand_r[1] - ay_r, hand_r[2] - az_r)
    q_arm_r, q_wrist_r = solve_arm(t_r, 1.0, lift_r)

    ax_l, ay_l, az_l = BONES["ArmL"][1:]
    t_l = (hand_l[0] - ax_l, hand_l[1] - ay_l, hand_l[2] - az_l)
    q_arm_l, q_wrist_l = solve_arm(t_l, -1.0, lift_l)

    # Lock HandR so UmbrellaGrip's world orientation in Pelvis space equals q_umb_pelvis EXACTLY
    # (prevents wrist detachment AND parasol slip during AnimationGraph blends).
    q_hand_r = q_chest_hand(q_chest, q_arm_r, q_wrist_r, q_umb_pelvis)

    rotations = {
        "Pelvis": (0.0, 0.0, 0.0, 1.0),
        "Chest": q_chest,
        "Head": q_head,
        "Hairpin": qz(0.0),
        "HairTailA": qz(12.0 - 12.0 * wind + 6.0 * math.sin(wave)),
        "HairTailB": qz(10.0 - 10.0 * wind + 10.0 * math.sin(wave - 1.2)),
        "SilkA": qz(48.0 - 16.0 * wind + 8.0 * math.sin(wave)),
        "SilkB": qz(10.0 + 12.0 * math.sin(wave - 1.3)),
        "SilkC": qz(12.0 * math.sin(wave - 2.6)),
        "SilkD": qz(54.0 - 18.0 * wind + 9.0 * math.cos(wave)),
        "SilkE": qz(12.0 + 14.0 * math.sin(wave - 1.6)),
        "CoatBack": qz(20.0 - 12.0 * wind + 4.0 * math.cos(wave)),
        "CoatR": q_euler(5.0 + 8.0 * wind, 0.0, 2.0 - 8.0 * wind + 4.0 * math.sin(wave)),
        "CoatL": q_euler(-5.0 - 8.0 * wind, 0.0, 2.0 - 8.0 * wind - 4.0 * math.sin(wave)),
        "ArmR": q_arm_r,
        "WristR": q_wrist_r,
        "HandR": q_hand_r,
        "ArmL": q_arm_l,
        "WristL": q_wrist_l,
        "HandL": qy(0.0),
        "CanopyOpen": qy(canopy_spin),
    }

    for side, (fx, lift, toe), off_z in zip(("R", "L"), feet, (0.022, -0.022)):
        a, b = solve_leg(fx - dx - off_z, lift + SOLE - hip, LEG)
        rotations[f"Thigh{side}"] = qz(a)
        rotations[f"Shin{side}"] = qz(b)
        rotations[f"Foot{side}"] = qz(toe - a - b)

    # Articulated 8-rib umbrella opening mechanism
    theta = 10.0 + 62.0 * max(0.0, min(1.0, open_amt))
    gore_scale_z = 0.19 + 0.81 * max(0.0, min(1.0, open_amt))
    scales = {}
    for k in range(NUM_RIBS):
        rotations[f"Rib{k}"] = qz(theta)
        scales[f"Gore{k}"] = (1.0, 1.0, gore_scale_z)

    return (dx, hip, 0.0), rotations, scales


def bake():
    body_doc, body_buf = eval_sculta(ROOT / "art/raincaller.sculta")
    prop_doc, prop_buf = eval_sculta(ROOT / "art/parasol.sculta")
    doc, buf = merge_sculta(body_doc, body_buf, prop_doc, prop_buf)

    nodes = doc["nodes"]
    orig_meshes = list(nodes)
    by_name = {}
    for name in ["Raincaller", *BONES]:
        by_name[name] = len(nodes)
        nodes.append({"name": name, "children": []})
    doc["scenes"] = [{"nodes": [by_name["Raincaller"]]}]

    # Classify source mesh nodes into skeleton joints or canonical rib gore templates.
    rib_templates = {"RibEven": {"spar": [], "gore": []}, "RibOdd": {"spar": [], "gore": []}}
    for i, node in enumerate(orig_meshes):
        mname = node["name"]
        if mname.startswith(("RibEven_", "RibOdd_")):
            grp, part = mname.split("_", 1)
            bucket = "spar" if part in ("spar", "tip") else "gore"
            rib_templates[grp][bucket].append(node)
        elif mname.startswith("HandRGrip_"):
            nodes[by_name["HandR_grip"]]["children"].append(i)
        elif mname.startswith("HandRSeal_"):
            nodes[by_name["HandR_seal"]]["children"].append(i)
        else:
            parent = mname.split("_")[0]
            nodes[by_name[parent]]["children"].append(i)

    # Wire bones & static RibMount rotations
    for name, (parent, x, y, z) in BONES.items():
        nodes[by_name[parent]]["children"].append(by_name[name])
        if (x, y, z) != (0.0, 0.0, 0.0):
            nodes[by_name[name]]["translation"] = [x, y, z]
    for k in range(NUM_RIBS):
        nodes[by_name[f"RibMount{k}"]]["rotation"] = list(qy(k * 360.0 / NUM_RIBS))
        tmpl = rib_templates["RibEven" if k % 2 == 0 else "RibOdd"]
        for src in tmpl["spar"]:
            idx = len(nodes)
            nodes.append({"name": f"Rib{k}_{src['name'].split('_', 1)[1]}", "mesh": src["mesh"]})
            nodes[by_name[f"Rib{k}"]]["children"].append(idx)
        for src in tmpl["gore"]:
            idx = len(nodes)
            nodes.append({"name": f"Gore{k}_{src['name'].split('_', 1)[1]}", "mesh": src["mesh"]})
            nodes[by_name[f"Gore{k}"]]["children"].append(idx)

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
        step = 4 if clip in ("Idle", "IdleBare") else 1
        frames = list(range(0, length + 1, step))
        samples = [sample_pose(clip, t, length) for t in frames]
        anim = {"name": clip, "samplers": [], "channels": []}
        time_acc = accessor([[t / 60.0] for t in frames], "SCALAR")

        def track(joint, prop, values):
            idx = by_name[joint]
            if clip == "Idle":
                nodes[idx][prop] = list(values[0])
            out_acc = accessor(values, "VEC4" if prop == "rotation" else "VEC3")
            anim["channels"].append({"sampler": len(anim["samplers"]), "target": {"node": idx, "path": prop}})
            anim["samplers"].append({"input": time_acc, "output": out_acc, "interpolation": "LINEAR"})

        track("Pelvis", "translation", [s[0] for s in samples])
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
    dest = ROOT / "assets/raincaller.glb"
    dest.write_bytes(out)
    print(f"Raincaller GLB: {len(out)} bytes, {len(BONES)} joints, {len(CLIPS)} clips")


if __name__ == "__main__":
    bake()
