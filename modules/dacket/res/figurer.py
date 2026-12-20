#!/usr/bin/env python3
"""Däckets två figurer som glTF 2.0, med skelett och rörelser.

    python3 modules/dacket/res/figurer.py
    cargo run -p vy-dev -- import modules/dacket/res/kampe.glb modules/dacket/res
    cargo run -p vy-dev -- import modules/dacket/res/magiker.glb modules/dacket/res

skriver res/kampe.glb och res/magiker.glb, som vy-dev import gör om till
res/kampe.vyt och res/magiker.vyt (docs/3d-lager/studio/README.md). Filerna
är det en konstnär annars hade exporterat ur Blender: ett nät med hud på ett
skelett om 17 leder, en stel del på en led (kämpens svärd), material med
färg och ojämnhet, och klipp med nycklar för lederna. Inget är hämtat
utifrån: formerna är rör och klot räknade här, färgerna står i hörnen.

Måtten är meter. Figuren står med fötterna på y = 0 och ser åt +z; dess
vänstra sida är +x. I viloläget hänger armarna rakt ned.
"""

import json
import math
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

# The skeleton: name, parent, where it is under its parent at rest.
JOINTS = [
    ("hips", None, (0.0, 0.95, 0.0)),
    ("spine", "hips", (0.0, 0.12, 0.0)),
    ("chest", "spine", (0.0, 0.22, 0.0)),
    ("neck", "chest", (0.0, 0.24, 0.0)),
    ("head", "neck", (0.0, 0.09, 0.0)),
    ("upper_arm.L", "chest", (0.19, 0.2, 0.0)),
    ("forearm.L", "upper_arm.L", (0.0, -0.29, 0.0)),
    ("hand.L", "forearm.L", (0.0, -0.26, 0.0)),
    ("upper_arm.R", "chest", (-0.19, 0.2, 0.0)),
    ("forearm.R", "upper_arm.R", (0.0, -0.29, 0.0)),
    ("hand.R", "forearm.R", (0.0, -0.26, 0.0)),
    ("thigh.L", "hips", (0.1, -0.06, 0.0)),
    ("shin.L", "thigh.L", (0.0, -0.42, 0.0)),
    ("foot.L", "shin.L", (0.0, -0.42, 0.0)),
    ("thigh.R", "hips", (-0.1, -0.06, 0.0)),
    ("shin.R", "thigh.R", (0.0, -0.42, 0.0)),
    ("foot.R", "shin.R", (0.0, -0.42, 0.0)),
]
INDEX = {name: i for i, (name, _, _) in enumerate(JOINTS)}


def rest_world():
    """Each joint's place in the figure at rest."""
    out = {}
    for name, parent, t in JOINTS:
        base = out[parent] if parent else (0.0, 0.0, 0.0)
        out[name] = tuple(b + v for b, v in zip(base, t))
    return out


WORLD = rest_world()


class Part:
    """A primitive being built: vertices with a skin, and triangles."""

    def __init__(self):
        self.pos, self.nrm, self.col, self.joints, self.weights, self.idx = [], [], [], [], [], []

    def vertex(self, p, n, c, w):
        """`w` is {joint name: weight}, at most four."""
        items = sorted(w.items(), key=lambda kv: -kv[1])[:4]
        total = sum(v for _, v in items) or 1.0
        j = [INDEX[k] for k, _ in items] + [0] * (4 - len(items))
        ws = [v / total for _, v in items] + [0.0] * (4 - len(items))
        self.pos.append(p)
        self.nrm.append(n)
        self.col.append(c)
        self.joints.append(j)
        self.weights.append(ws)
        return len(self.pos) - 1

    def tri(self, a, b, c):
        self.idx += [a, b, c]


def srgb_to_linear(b):
    x = b / 255.0
    return x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4


def colour(rgb):
    """A colour written as sRGB bytes, stored linear as glTF has it."""
    return tuple(srgb_to_linear(v) for v in rgb)


def loft(part, rings, around=12):
    """A tube through `rings`: (y, x, z, rx, rz, colour, weights), along y.
    Its normals point out of the ellipse; the ends are closed by a cap."""
    first = len(part.pos)
    for (y, cx, cz, rx, rz, col, w) in rings:
        for k in range(around):
            a = 2 * math.pi * k / around
            s, c = math.sin(a), math.cos(a)
            n = (c / max(rx, 1e-4), 0.0, s / max(rz, 1e-4))
            ln = math.sqrt(n[0] ** 2 + n[2] ** 2)
            part.vertex((cx + rx * c, y, cz + rz * s), (n[0] / ln, 0.0, n[2] / ln), col, w)
    for r in range(len(rings) - 1):
        for k in range(around):
            a = first + r * around + k
            b = first + r * around + (k + 1) % around
            part.tri(a, a + around, b)
            part.tri(b, a + around, b + around)
    for (ring, up) in ((0, -1.0), (len(rings) - 1, 1.0)):
        y, cx, cz, _, _, col, w = rings[ring]
        centre = part.vertex((cx, y, cz), (0.0, up, 0.0), col, w)
        for k in range(around):
            a = first + ring * around + k
            b = first + ring * around + (k + 1) % around
            if up > 0:
                part.tri(a, b, centre)
            else:
                part.tri(b, a, centre)


def ball(part, centre, radius, col, w, rings=8, around=12, squash=(1.0, 1.0, 1.0)):
    """A sphere, squashed per axis."""
    first = len(part.pos)
    for i in range(rings + 1):
        th = math.pi * i / rings
        for k in range(around):
            ph = 2 * math.pi * k / around
            d = (math.sin(th) * math.cos(ph), math.cos(th), math.sin(th) * math.sin(ph))
            p = tuple(c + radius * s * v for c, s, v in zip(centre, squash, d))
            n = tuple(v / s for v, s in zip(d, squash))
            ln = math.sqrt(sum(v * v for v in n))
            part.vertex(p, tuple(v / ln for v in n), col, w)
    for i in range(rings):
        for k in range(around):
            a = first + i * around + k
            b = first + i * around + (k + 1) % around
            part.tri(a, b, a + around)
            part.tri(b, b + around, a + around)


def block(part, lo, hi, col, w):
    """A box from `lo` to `hi`, a face at a time."""
    x0, y0, z0 = lo
    x1, y1, z1 = hi
    faces = [
        ((1, 0, 0), [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)]),
        ((-1, 0, 0), [(x0, y0, z1), (x0, y1, z1), (x0, y1, z0), (x0, y0, z0)]),
        ((0, 1, 0), [(x0, y1, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0)]),
        ((0, -1, 0), [(x0, y0, z1), (x0, y0, z0), (x1, y0, z0), (x1, y0, z1)]),
        ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
        ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
    ]
    for n, quad in faces:
        v = [part.vertex(p, n, col, w) for p in quad]
        part.tri(v[0], v[1], v[2])
        part.tri(v[0], v[2], v[3])


def along(y, marks):
    """Weights at height `y` between joints placed at heights: `marks` is
    [(height, joint)], from the highest down; between two marks the
    weight goes over linearly."""
    if y >= marks[0][0]:
        return {marks[0][1]: 1.0}
    for (ya, ja), (yb, jb) in zip(marks, marks[1:]):
        if ya >= y >= yb:
            t = (ya - y) / (ya - yb)
            return {ja: 1.0 - t, jb: t}
    return {marks[-1][1]: 1.0}


def body(style):
    """The skinned body: cloth and skin in one part, metal in another."""
    cloth, metal = Part(), Part()
    p = style["palette"]
    w = WORLD
    # The torso from the hips to the neck, an ellipse wider at the
    # shoulders, its weights along the spine.
    spine_marks = [
        (w["neck"][1], "neck"),
        (w["chest"][1], "chest"),
        (w["spine"][1], "spine"),
        (w["hips"][1], "hips"),
    ]
    rings = []
    for y, rx, rz, col in [
        (0.84, 0.15, 0.11, p["legs"]),
        (0.93, 0.16, 0.115, p["belt"]),
        (0.99, 0.15, 0.11, p["belt"]),
        (1.05, 0.145, 0.105, p["shirt"]),
        (1.18, 0.15, 0.11, p["shirt"]),
        (1.32, 0.17, 0.12, p["shirt"]),
        (1.43, 0.19, 0.12, p["shirt"]),
        (1.50, 0.13, 0.09, p["shirt"]),
        (1.55, 0.06, 0.06, p["skin"]),
    ]:
        rings.append((y, 0.0, 0.0, rx, rz, col, along(y, spine_marks)))
    loft(cloth, rings)
    # The neck and the head.
    loft(cloth, [
        (1.53, 0.0, 0.0, 0.05, 0.05, p["skin"], {"neck": 1.0}),
        (1.66, 0.0, 0.01, 0.05, 0.05, p["skin"], {"head": 1.0}),
    ], around=8)
    head = (0.0, w["head"][1] + 0.1, 0.01)
    ball(cloth, head, 0.115, p["skin"], {"head": 1.0}, squash=(0.92, 1.05, 1.0))
    # Eyes: two dark dots on the face, so that the head has a front.
    for side in (1, -1):
        ball(cloth, (side * 0.04, head[1] + 0.02, 0.1), 0.017, (30, 25, 25), {"head": 1.0}, rings=4, around=6)
    if style["hood"]:
        # A hood: a cone over the head, open at the face.
        ball(cloth, (0.0, head[1] + 0.015, -0.01), 0.135, p["hood"], {"head": 1.0}, squash=(1.0, 1.08, 1.0))
    else:
        # Hair, and a helmet's rim of metal.
        ball(cloth, (0.0, head[1] + 0.03, -0.02), 0.118, p["hair"], {"head": 1.0}, squash=(0.95, 0.9, 1.0))
        loft(metal, [
            (head[1] + 0.05, 0.0, -0.005, 0.125, 0.13, p["metal"], {"head": 1.0}),
            (head[1] + 0.09, 0.0, -0.01, 0.122, 0.127, p["metal"], {"head": 1.0}),
        ], around=14)
    # The arms, hanging, the weights over at the shoulder, elbow and wrist.
    for side, s in (("L", 1.0), ("R", -1.0)):
        ua, fa, hd = w[f"upper_arm.{side}"], w[f"forearm.{side}"], w[f"hand.{side}"]
        x = ua[0] + s * 0.02
        marks = [
            (ua[1] + 0.06, "chest"),
            (ua[1] - 0.02, f"upper_arm.{side}"),
            (fa[1] + 0.03, f"upper_arm.{side}"),
            (fa[1] - 0.03, f"forearm.{side}"),
            (hd[1] + 0.03, f"forearm.{side}"),
            (hd[1] - 0.01, f"hand.{side}"),
        ]
        arm = []
        for y, r, col in [
            (ua[1] + 0.04, 0.06, p["shirt"]),
            (ua[1] - 0.06, 0.058, p["sleeve"]),
            (fa[1] + 0.02, 0.05, p["sleeve"]),
            (fa[1] - 0.04, 0.047, p["cuff"]),
            (hd[1] + 0.05, 0.042, p["cuff"]),
            (hd[1] + 0.01, 0.035, p["skin"]),
        ]:
            arm.append((y, x, 0.0, r, r, col, along(y, marks)))
        loft(cloth, arm, around=10)
        ball(cloth, (x, hd[1] - 0.05, 0.01), 0.048, p["skin"], {f"hand.{side}": 1.0}, rings=6, around=8, squash=(0.8, 1.15, 0.9))
        # Shoulder plates of metal.
        ball(metal, (ua[0] + s * 0.03, ua[1] + 0.03, 0.0), 0.085, p["metal"], {"chest": 0.4, f"upper_arm.{side}": 0.6}, rings=6, around=10, squash=(1.0, 0.6, 1.0))
    # The legs, the weights over at the hip, knee and ankle.
    for side, s in (("L", 1.0), ("R", -1.0)):
        th, sh, ft = w[f"thigh.{side}"], w[f"shin.{side}"], w[f"foot.{side}"]
        x = th[0] + s * 0.005
        marks = [
            (th[1] + 0.05, "hips"),
            (th[1] - 0.06, f"thigh.{side}"),
            (sh[1] + 0.04, f"thigh.{side}"),
            (sh[1] - 0.04, f"shin.{side}"),
            (ft[1] + 0.06, f"shin.{side}"),
            (ft[1] - 0.01, f"foot.{side}"),
        ]
        leg = []
        for y, r, col in [
            (th[1] + 0.02, 0.085, p["legs"]),
            (sh[1] + 0.08, 0.07, p["legs"]),
            (sh[1] - 0.02, 0.06, p["legs"]),
            (sh[1] - 0.12, 0.062, p["boots"]),
            (ft[1] + 0.03, 0.05, p["boots"]),
        ]:
            leg.append((y, x, 0.0, r, r, col, along(y, marks)))
        loft(cloth, leg, around=10)
        block(cloth, (x - 0.05, 0.0, -0.06), (x + 0.05, ft[1] + 0.03, 0.15), p["boots"], {f"foot.{side}": 1.0})
    if style["robe"]:
        # The robe: a skirt from the waist to the shins, on the hips and
        # half on each thigh, so that it follows the legs a little.
        rings = []
        for y, r in [(0.97, 0.17), (0.75, 0.22), (0.5, 0.27), (0.22, 0.31)]:
            t = (0.97 - y) / 0.75
            wts = {"hips": 1.0 - 0.5 * t, "thigh.L": 0.25 * t, "thigh.R": 0.25 * t}
            rings.append((y, 0.0, 0.0, r, r * 0.85, p["robe"], wts))
        loft(cloth, rings, around=16)
        # A belt of gold.
        loft(metal, [
            (1.0, 0.0, 0.0, 0.155, 0.115, p["metal"], {"hips": 1.0}),
            (1.04, 0.0, 0.0, 0.152, 0.112, p["metal"], {"hips": 0.5, "spine": 0.5}),
        ], around=16)
    return cloth, metal


def sword():
    """A sword in the right hand, rigid, its blade along +z from the fist."""
    blade, grip = Part(), Part()
    steel = colour((150, 158, 172))
    leather = colour((70, 45, 30))
    gold = colour((200, 160, 70))
    w = {"hand.R": 1.0}
    # In the hand's own frame: the fist at (0, -0.05, 0.01).
    block(grip, (-0.015, -0.065, -0.06), (0.015, -0.035, 0.06), leather, w)
    block(grip, (-0.08, -0.07, 0.06), (0.08, -0.03, 0.085), gold, w)
    # The blade, tapering to a point.
    blade_pts = [(0.085, 0.019), (0.6, 0.016), (0.86, 0.0)]
    first = len(blade.pos)
    for z, half in blade_pts:
        for y_off, nz in ((0.012, 1), (-0.012, -1)):
            blade.vertex((-half, -0.05 + y_off * 0.2, z), (0.0, float(nz), 0.0), steel, w)
            blade.vertex((half, -0.05 + y_off * 0.2, z), (0.0, float(nz), 0.0), steel, w)
    # Two faces (top and bottom) as strips.
    for face in range(2):
        for i in range(len(blade_pts) - 1):
            a = first + i * 4 + face * 2
            b = a + 4
            blade.tri(a, b, a + 1)
            blade.tri(a + 1, b, b + 1)
    return blade, grip


# What the clips do: per joint, rotations (x, y, z in degrees, applied
# z, then y, then x... as one quaternion of x then y then z) at key times.


def quat(deg):
    x, y, z = (math.radians(v) / 2 for v in deg)
    qx = (math.sin(x), 0.0, 0.0, math.cos(x))
    qy = (0.0, math.sin(y), 0.0, math.cos(y))
    qz = (0.0, 0.0, math.sin(z), math.cos(z))

    def mul(a, b):
        ax, ay, az, aw = a
        bx, by, bz, bw = b
        return (
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        )

    return mul(mul(qy, qx), qz)


def ease(t):
    return t * t * (3 - 2 * t)


def clip(keys, length, fps=20):
    """`keys` is {joint: [(time, (x, y, z))]}; the clip is sampled at
    `fps` with eased blends between keys, as Blender samples one."""
    out = {}
    for joint, ks in keys.items():
        times, rots = [], []
        n = int(round(length * fps))
        for i in range(n + 1):
            t = i / fps
            for (ta, ra), (tb, rb) in zip(ks, ks[1:]):
                if ta <= t <= tb:
                    u = ease((t - ta) / (tb - ta)) if tb > ta else 0.0
                    r = tuple(a + (b - a) * u for a, b in zip(ra, rb))
                    break
            else:
                r = ks[-1][1]
            times.append(t)
            rots.append(quat(r))
        out[joint] = (times, rots)
    return out


def kampe_clips():
    stance = {
        "thigh.L": (-28, 0, 4), "shin.L": (22, 0, 0), "foot.L": (6, 0, 0),
        "thigh.R": (22, 0, -4), "shin.R": (28, 0, 0), "foot.R": (-10, 0, 0),
        "hips": (0, 15, 0),
    }
    hold = lambda d: [(0.0, d), (1.4, d)]
    swing = {
        "upper_arm.R": [(0.0, (-35, 0, -8)), (0.45, (-160, -10, -25)), (0.72, (-60, 20, 35)), (1.0, (-15, 10, 40)), (1.4, (-35, 0, -8))],
        "forearm.R": [(0.0, (-45, 0, 0)), (0.45, (-75, 0, 0)), (0.72, (-10, 0, 0)), (1.0, (-20, 0, 0)), (1.4, (-45, 0, 0))],
        "hand.R": [(0.0, (-30, 0, 0)), (0.45, (-10, 0, 0)), (0.72, (-35, 0, 0)), (1.0, (-40, 0, 0)), (1.4, (-30, 0, 0))],
        "chest": [(0.0, (0, -10, 0)), (0.45, (4, 30, 0)), (0.72, (-12, -30, 0)), (1.0, (-10, -40, 0)), (1.4, (0, -10, 0))],
        "spine": [(0.0, (-6, 0, 0)), (0.45, (2, 10, 0)), (0.72, (-14, -10, 0)), (1.0, (-12, -12, 0)), (1.4, (-6, 0, 0))],
        "upper_arm.L": [(0.0, (-40, 0, 20)), (0.45, (-60, 0, 35)), (0.72, (-25, 0, 15)), (1.4, (-40, 0, 20))],
        "forearm.L": hold((-50, 0, 0)),
        "head": [(0.0, (0, 5, 0)), (0.72, (8, 20, 0)), (1.4, (0, 5, 0))],
    }
    for j, r in stance.items():
        swing[j] = hold(r)
    idle = {j: hold(r) for j, r in stance.items()}
    idle.update({
        "chest": [(0.0, (0, -10, 0)), (0.7, (3, -10, 0)), (1.4, (0, -10, 0))],
        "upper_arm.R": hold((-35, 0, -8)), "forearm.R": hold((-45, 0, 0)), "hand.R": hold((-30, 0, 0)),
        "upper_arm.L": hold((-30, 0, 18)), "forearm.L": hold((-40, 0, 0)),
    })
    return {"Hugg": (clip(swing, 1.4), 1.4), "Vila": (clip(idle, 1.4), 1.4)}


def magiker_clips():
    stance = {
        "thigh.L": (-18, 0, 6), "shin.L": (14, 0, 0),
        "thigh.R": (16, 0, -6), "shin.R": (20, 0, 0), "foot.R": (-6, 0, 0),
    }
    hold = lambda d: [(0.0, d), (1.6, d)]
    cast = {
        "upper_arm.L": [(0.0, (-20, 0, 15)), (0.6, (25, 0, 45)), (0.9, (-88, 0, 8)), (1.2, (-85, 0, 10)), (1.6, (-20, 0, 15))],
        "upper_arm.R": [(0.0, (-20, 0, -15)), (0.6, (25, 0, -45)), (0.9, (-88, 0, -8)), (1.2, (-85, 0, -10)), (1.6, (-20, 0, -15))],
        "forearm.L": [(0.0, (-40, 0, 0)), (0.6, (-95, 0, 0)), (0.9, (-8, 0, 0)), (1.2, (-12, 0, 0)), (1.6, (-40, 0, 0))],
        "forearm.R": [(0.0, (-40, 0, 0)), (0.6, (-95, 0, 0)), (0.9, (-8, 0, 0)), (1.2, (-12, 0, 0)), (1.6, (-40, 0, 0))],
        "chest": [(0.0, (0, 0, 0)), (0.6, (8, 18, 0)), (0.9, (-10, -8, 0)), (1.2, (-8, -6, 0)), (1.6, (0, 0, 0))],
        "spine": [(0.0, (0, 0, 0)), (0.6, (6, 6, 0)), (0.9, (-12, -4, 0)), (1.6, (0, 0, 0))],
        "head": [(0.0, (0, 0, 0)), (0.6, (-6, 10, 0)), (0.9, (6, 0, 0)), (1.6, (0, 0, 0))],
    }
    for j, r in stance.items():
        cast[j] = hold(r)
    idle = {j: hold(r) for j, r in stance.items()}
    idle.update({
        "chest": [(0.0, (0, 0, 0)), (0.8, (3, 0, 0)), (1.6, (0, 0, 0))],
        "upper_arm.L": hold((-20, 0, 15)), "upper_arm.R": hold((-20, 0, -15)),
        "forearm.L": hold((-40, 0, 0)), "forearm.R": hold((-40, 0, 0)),
    })
    return {"Kast": (clip(cast, 1.6), 1.6), "Vila": (clip(idle, 1.6), 1.6)}


class Glb:
    """A glTF 2.0 document and its one binary buffer."""

    def __init__(self):
        self.bin = bytearray()
        self.doc = {
            "asset": {"version": "2.0", "generator": "modules/dacket/res/figurer.py"},
            "bufferViews": [],
            "accessors": [],
        }

    def accessor(self, values, kind, comp, fmt, width, minmax=False, normalized=False):
        while len(self.bin) % 4:
            self.bin.append(0)
        start = len(self.bin)
        flat = [v for row in values for v in row] if width > 1 else list(values)
        self.bin += struct.pack("<%d%s" % (len(flat), fmt), *flat)
        self.doc["bufferViews"].append({"buffer": 0, "byteOffset": start, "byteLength": len(self.bin) - start})
        acc = {
            "bufferView": len(self.doc["bufferViews"]) - 1,
            "componentType": comp,
            "count": len(values),
            "type": kind,
        }
        if normalized:
            acc["normalized"] = True
        if minmax:
            acc["min"] = [min(r[i] for r in values) for i in range(width)]
            acc["max"] = [max(r[i] for r in values) for i in range(width)]
        self.doc["accessors"].append(acc)
        return len(self.doc["accessors"]) - 1

    def primitive(self, part, material, skinned):
        a = {
            "POSITION": self.accessor(part.pos, "VEC3", 5126, "f", 3, minmax=True),
            "NORMAL": self.accessor(part.nrm, "VEC3", 5126, "f", 3),
            "COLOR_0": self.accessor(part.col, "VEC3", 5126, "f", 3),
        }
        if skinned:
            a["JOINTS_0"] = self.accessor(part.joints, "VEC4", 5121, "B", 4)
            a["WEIGHTS_0"] = self.accessor(part.weights, "VEC4", 5126, "f", 4)
        return {"attributes": a, "indices": self.accessor(part.idx, "SCALAR", 5123, "H", 1), "material": material}

    def write(self, path):
        self.doc["buffers"] = [{"byteLength": len(self.bin)}]
        j = json.dumps(self.doc, separators=(",", ":")).encode()
        j += b" " * (-len(j) % 4)
        b = bytes(self.bin) + b"\0" * (-len(self.bin) % 4)
        out = struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(j) + 8 + len(b))
        out += struct.pack("<II", len(j), 0x4E4F534A) + j
        out += struct.pack("<II", len(b), 0x004E4942) + b
        path.write_bytes(out)


def figure(name, style, clips, with_sword):
    g = Glb()
    cloth, metal = body(style)
    g.doc["materials"] = [
        {"name": "tyg", "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "metallicFactor": 0.0, "roughnessFactor": 0.75}},
        {"name": "metall", "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "metallicFactor": 1.0, "roughnessFactor": 0.3}},
    ]
    nodes = []
    for jname, parent, t in JOINTS:
        nodes.append({"name": jname, "translation": list(t)})
    for i, (jname, parent, _) in enumerate(JOINTS):
        if parent:
            nodes[INDEX[parent]].setdefault("children", []).append(i)
    meshes = [{"name": name, "primitives": [g.primitive(cloth, 0, True), g.primitive(metal, 1, True)]}]
    body_node = len(nodes)
    nodes.append({"name": name, "mesh": 0, "skin": 0})
    if with_sword:
        blade, grip = sword()
        meshes.append({"name": "svärd", "primitives": [g.primitive(blade, 1, False), g.primitive(grip, 0, False)]})
        sword_node = len(nodes)
        nodes.append({"name": "svärd", "mesh": 1})
        nodes[INDEX["hand.R"]].setdefault("children", []).append(sword_node)
    inverse = []
    for jname, _, _ in JOINTS:
        x, y, z = WORLD[jname]
        inverse.append([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1])
    ib = g.accessor(inverse, "MAT4", 5126, "f", 16)
    g.doc["skins"] = [{"joints": list(range(len(JOINTS))), "inverseBindMatrices": ib, "skeleton": 0}]
    g.doc["nodes"] = nodes
    g.doc["meshes"] = meshes
    g.doc["scenes"] = [{"nodes": [0, body_node]}]
    g.doc["scene"] = 0
    anims = []
    for cname, (channels, _length) in clips.items():
        samplers, chans = [], []
        for joint, (times, rots) in channels.items():
            t = g.accessor(times, "SCALAR", 5126, "f", 1, minmax=False)
            g.doc["accessors"][t]["min"] = [min(times)]
            g.doc["accessors"][t]["max"] = [max(times)]
            r = g.accessor(rots, "VEC4", 5126, "f", 4)
            samplers.append({"input": t, "output": r, "interpolation": "LINEAR"})
            chans.append({"sampler": len(samplers) - 1, "target": {"node": INDEX[joint], "path": "rotation"}})
        anims.append({"name": cname, "samplers": samplers, "channels": chans})
    g.doc["animations"] = anims
    path = HERE / f"{name}.glb"
    g.write(path)
    print(f"{path}: {len(cloth.pos) + len(metal.pos)} vertices, {len(cloth.idx) // 3 + len(metal.idx) // 3} triangles")


KAMPE = {
    "hood": False,
    "robe": False,
    "palette": {
        "skin": colour((214, 160, 120)),
        "hair": colour((60, 38, 26)),
        "shirt": colour((150, 52, 40)),
        "sleeve": colour((130, 44, 34)),
        "cuff": colour((92, 62, 40)),
        "belt": colour((70, 46, 30)),
        "legs": colour((72, 60, 48)),
        "boots": colour((42, 32, 26)),
        "metal": colour((180, 182, 190)),
        "hood": colour((0, 0, 0)),
        "robe": colour((0, 0, 0)),
    },
}
MAGIKER = {
    "hood": True,
    "robe": True,
    "palette": {
        "skin": colour((200, 150, 115)),
        "hair": colour((0, 0, 0)),
        "shirt": colour((70, 50, 120)),
        "sleeve": colour((80, 58, 135)),
        "cuff": colour((200, 160, 70)),
        "belt": colour((60, 44, 100)),
        "legs": colour((50, 40, 80)),
        "boots": colour((40, 30, 40)),
        "metal": colour((210, 170, 80)),
        "hood": colour((60, 44, 110)),
        "robe": colour((74, 52, 128)),
    },
}

if __name__ == "__main__":
    figure("kampe", KAMPE, kampe_clips(), True)
    figure("magiker", MAGIKER, magiker_clips(), False)
    sys.exit(0)
