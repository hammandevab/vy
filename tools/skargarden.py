#!/usr/bin/env python3
"""Skärgården's layout (Arena 31), the first team's half (x < 0), in
metres; the other half is the same turned half a turn about the middle.
An archipelago on a summer's evening, for the game of the flag: the sea
a hand deep everywhere between islands of granite, which stand a metre,
two or three out of it, with pines on them. Each team begins on its home
island in the west and has three ways to the flag on its skerry in the
middle: the sound north, low in the water and through a cave under the
middle island; over the middle island past its red cottage, high; and
the jetty south to the red boathouse, which one goes into by one door
and out of by another round a corner. Every way bends before it opens
on the next place, so that nobody looks far along it.

    python3 tools/skargarden.py plan.png   a plan of the whole map
    python3 tools/skargarden.py check      ways narrower than the rules
                                           allow, and the longest lines
    python3 tools/skargarden.py rust       write the half into maps.rs,
                                           between its marks
    python3 tools/skargarden.py lines a.png  a plan with the longest lines
"""
import os
import sys

# The half, in squares of two metres from the north west: column c is
# x -44 + 2c .. -42 + 2c, row r is y 30 - 2r .. 28 - 2r.
#   '~' the sea, a hand deep, on the floor
#   '1' '2' '3' granite a metre, two and three metres up
#   'c' the cave: the sea under a roof of granite three metres up
#   'T' pines on granite, a thicket nothing goes through
#   't' the same along the north and south edges, lower: the low evening
#       sun's light, come in through the pines and the rock touching
#       them, goes out through their tops there, where the page draws a
#       face that casts, and not through the map's edge, where it draws
#       none (`tests18`, granskning 0110, fynd 6)
#   'R' a crag of granite four and a half metres high
#   's' a skerry fifteen centimetres up, 'f' the flag's thirty, a step
GRID = [
    # 0         1         2
    # 0123456789012345678901
    "tttttttttttttttttttttt",  # 0   y 28..30
    "tttttttttttttttttttttt",  # 1   y 26..28
    "TTTTTTTTTTTTTTTTTTTTTT",  # 2   y 24..26
    "TTTTTTTTT333TTTTTTTTTT",  # 3   y 22..24
    "TTTTTTTTT333~~~~~TTTTT",  # 4   y 20..22
    "TTTTTTTTT333T~~~~~TTTT",  # 5   y 18..20
    "TTTTTT~~~cccc~~TTT~TTT",  # 6   y 16..18
    "TTTTTT~~~cccc~~TTT~TTT",  # 7   y 14..16
    "TTTTTT~~T3333~~~~~~TTT",  # 8   y 12..14
    "TTTTTT~~T2222TTT~~~TTT",  # 9   y 10..12
    "TTTTTT~RT222222~~~R~TT",  # 10  y 8..10
    "TTTTTT~~T2T222TTT~R~TT",  # 11  y 6..8
    "TTTT11~~T2T222TTT~~~~~",  # 12  y 4..6
    "~1111TTT22R222TT~~~sss",  # 13  y 2..4
    "~1111111~2R222TT~~~sff",  # 14  y 0..2
    "~1111111~2R222TT~~~sff",  # 15  y -2..0
    "~11111TTTTR222TT~~~sss",  # 16  y -4..-2
    "TTTT1TTT222222TT~~~~~~",  # 17  y -6..-4
    "TTTT~TTTTTTTTT~~~~~~~~",  # 18  y -8..-6
    "TTTT~~~~~~~~~~~~~~~~TT",  # 19  y -10..-8
    "TTTT~~~~~~~~~~~~~~~TTT",  # 20  y -12..-10
    "TTTTTTTTT~~TTT~~~~TTTT",  # 21  y -14..-12
    "TTTTTTT11111TTT~~~TTTT",  # 22  y -16..-14
    "TTTTTTT111111TT~~TTTTT",  # 23  y -18..-16
    "TTTTTTT11R111~~~~TTTTT",  # 24  y -20..-18
    "TTTTTT11111TT~~~TTTTTT",  # 25  y -22..-20
    "TTTTTTTTTTTTTTTTTTTTTT",  # 26  y -24..-22
    "TTTTTTTTTTTTTTTTTTTTTT",  # 27  y -26..-24
    "tttttttttttttttttttttt",  # 28  y -28..-26
    "tttttttttttttttttttttt",  # 29  y -30..-28
]
W, H = 22, 30
HEIGHT = {"1": 1.0, "2": 2.0, "3": 3.0, "s": 0.15, "f": 0.3, "T": 6.0, "t": 3.6, "R": 4.5}
LOOK = {"1": "GRANITE", "2": "GRANITE", "3": "GRANITE", "s": "GRANITE",
        "f": "GRANITE", "T": "PINES", "t": "PINES", "R": "GRANITE"}
CAVE = (2.2, 3.0)

items = []   # what stands on the ground: (x0, y0, x1, y1, z0, z1, look, note)


def box(x0, y0, x1, y1, h, look, z0=0.0, note=""):
    items.append((x0, y0, x1, y1, z0, h, look, note))


def stair(way, top, a0, a1, steps, look="WOOD", z0=0.0):
    items.append((way, top, a0, a1, z0, steps, "STAIR", look))


def ramp(way, top, a0, a1, rise, z0=0.0):
    items.append((way, top, a0, a1, z0, rise, "RAMP", "GRANITE"))


def corners(x0, y0, x1, y1, z0, z1):
    """The white boards at the corners of a red house: over the ends of its
    walls, standing out of them by two centimetres, no more, so that
    nothing catches on them."""
    o, w = 0.02, 0.2
    for (cx, cy) in ((x0 - o, y0 - o), (x1 - w + o, y0 - o), (x0 - o, y1 - w + o), (x1 - w + o, y1 - w + o)):
        box(cx, cy, cx + w, cy + w, z1, "PLASTER", z0=z0, note="corner board")


# ---- Hemön, where the team begins ---------------------------------------
# Down to the sound in the north east, a slope of the rock.
ramp(1, -32, 4, 6, 1.0)
# Up onto the middle island in the east, a slope.
ramp(0, -26, -2, 2, 1.0, z0=1.0)
# Down to the jetty in the south east, two steps.
stair(2, -6, -36, -34, 2, z0=0.5)
box(-36, -10, -34, -7, 0.5, "WOOD", note="jetty")
box(-34, -10, -16, -8, 0.5, "WOOD", note="jetty")
stair(2, -10, -24, -22, 2)                 # from the sea onto the jetty
# Up onto the slabs in the south, a slope from the sound.
ramp(3, -14, -26, -22, 1.0)
# And up onto them from the sound east of them.
ramp(1, -18, -20, -18, 1.0)
# A shed by the start.
box(-42, 2, -40, 4, 3.0, "FALU", z0=1.0, note="shed")

# ---- Mellanön ------------------------------------------------------------
# The red cottage on the top, two metres up: walls of red boards, a door
# north and south, a roof.
X0, Y0, X1, Y1 = -22, 2, -17, 6.5
box(X0, Y0, -20.5, Y0 + 0.2, 4.6, "FALU", z0=2.0, note="south wall, door")
box(-19, Y0, X1, Y0 + 0.2, 4.6, "FALU", z0=2.0)
box(X0, Y1 - 0.2, -20, Y1, 4.6, "FALU", z0=2.0, note="north wall, door")
box(-18.5, Y1 - 0.2, X1, Y1, 4.6, "FALU", z0=2.0)
box(X0, Y0 + 0.2, X0 + 0.2, Y1 - 0.2, 4.6, "FALU", z0=2.0, note="west wall")
box(X1 - 0.2, Y0 + 0.2, X1, Y1 - 0.2, 4.6, "FALU", z0=2.0, note="east wall")
box(X0 - 0.3, Y0 - 0.3, X1 + 0.3, Y1 + 0.3, 5.0, "ROOF", z0=4.6, note="roof")
corners(X0, Y0, X1, Y1, 2.0, 4.6)
# Up from the top to the ridge over the cave, a slope.
ramp(2, 12, -26, -22, 1.0, z0=2.0)
# Down to the bay in the east, a stair of wood.
stair(1, -14, 8, 10, 8)
# Down from the ridge to the bay north of it, a stair of wood.
stair(1, -20, 20, 22, 12)

# ---- The boathouse, on the sea south of the middle ----------------------
B0, C0, B1, C1 = -16, -12, -8, -6
box(B0, C0, B1, C1, 0.5, "WOOD", note="boathouse floor")
box(B0, C0, B1, C0 + 0.2, 3.5, "FALU", z0=0.5, note="south wall")
box(B0, -8, B0 + 0.2, C1, 3.5, "FALU", z0=0.5, note="west wall, door at the jetty")
box(B1 - 0.2, C0 + 0.2, B1, C1, 3.5, "FALU", z0=0.5, note="east wall")
box(B0 + 0.2, C1 - 0.2, -12, C1, 3.5, "FALU", z0=0.5, note="north wall, door to the middle")
box(-10, C1 - 0.2, B1 - 0.2, C1, 3.5, "FALU", z0=0.5)
box(B0 - 0.3, C0 - 0.3, B1 + 0.3, C1 + 0.3, 4.4, "ROOF", z0=3.5, note="roof")
corners(B0, C0, B1, C1, 0.5, 3.5)
box(-14, -11.8, -10, -10.8, 0.8, "WOOD", z0=0.5, note="a boat on the floor, a step high")
# Fish boxes stacked by the north door, so that nobody looks in at one
# door and out at the other (granskning 0110, fynd 4).
box(-13.6, -7.9, -12, -6.2, 2.6, "WOOD", z0=0.5, note="fish boxes")
# Over its doors, two metres high, the wall goes on to the roof, so that
# nobody looks in at the one and out at the other over the boxes.
box(B0, C0 + 0.2, B0 + 0.2, -8, 3.5, "FALU", z0=2.5, note="over the west door")
box(-12, C1 - 0.2, -10, C1, 3.5, "FALU", z0=2.5, note="over the north door")
stair(3, -6, -12, -10, 2)                   # out of the north door to the sea

# ---- The middle ----------------------------------------------------------
# A ring of four cairns about the flag, each in a corner of its skerry.
box(-3, 1.5, -1.5, 3, 2.4, "GRANITE", note="cairn")
box(-3, -3, -1.5, -1.5, 2.4, "GRANITE", note="cairn")


def cells():
    """The grid as (x0, y0, x1, y1, z0, z1, look) in metres, merged into
    rectangles: runs along each row, then runs of the same span down."""
    def kind(r, c):
        return GRID[r][c]
    out = []
    for ch in sorted(set("".join(GRID)) - {"~"}):
        runs = []
        for r in range(H):
            c = 0
            while c < W:
                if kind(r, c) == ch:
                    c0 = c
                    while c < W and kind(r, c) == ch:
                        c += 1
                    runs.append((r, c0, c))
                else:
                    c += 1
        open_ = {}
        done = []
        for (r, c0, c1) in runs:
            key = (c0, c1)
            if key in open_ and open_[key][1] == r:
                open_[key] = (open_[key][0], r + 1)
            else:
                if key in open_:
                    done.append((key, open_[key]))
                open_[key] = (r, r + 1)
        done += list(open_.items())
        for ((c0, c1), (r0, r1)) in done:
            x0, x1 = -44 + 2 * c0, -44 + 2 * c1
            y1, y0 = 30 - 2 * r0, 30 - 2 * r1
            if ch == "c":
                out.append((x0, y0, x1, y1, CAVE[0], CAVE[1], "GRANITE", "cave roof"))
            else:
                out.append((x0, y0, x1, y1, 0.0, HEIGHT[ch], LOOK[ch], ch))
    return out


def expand(it):
    """A stair or ramp as its steps; anything else as itself."""
    if it[6] not in ("STAIR", "RAMP"):
        return [it]
    way, top, a0, a1, z0, n, kind, look = it
    out = []
    steps = n if kind == "STAIR" else int(round(n / 0.25))
    for k in range(steps):
        if kind == "STAIR":
            h = z0 + (steps - k) * 0.25
        else:
            h = z0 + n - 0.25 * k - 0.125
        near, far = k * 0.5, (k + 1) * 0.5
        if way == 0:
            b = (top - far, a0, top - near, a1)
        elif way == 1:
            b = (top + near, a0, top + far, a1)
        elif way == 2:
            b = (a0, top - far, a1, top - near)
        else:
            b = (a0, top + near, a1, top + far)
        out.append(b + (0.0, h, look if kind == "STAIR" else "RAMP", "step"))
    return out


def half():
    out = list(cells())
    for it in items:
        out += expand(it)
    return out


def all_items():
    out = half()
    return out + [(-it[2], -it[3], -it[0], -it[1]) + tuple(it[4:]) for it in out]


def narrow():
    STAND, STEP, LOW = 1.8, 0.3, 1.25
    boxes = [it for it in all_items() if it[4] < STAND and it[5] > STEP]

    def apart(a0, a1, b0, b1):
        if a1 <= b0:
            return (b0 - a1, a1, b0)
        if b1 <= a0:
            return (a0 - b1, b1, a0)
        return (0, max(a0, b0), min(a1, b1))
    bad = []
    for i, a in enumerate(boxes):
        for b in boxes[i + 1:]:
            band = (max(a[4], b[4], 0), min(a[5], b[5], STAND))
            if band[0] >= band[1]:
                continue
            if a[4] == 0 and a[5] <= LOW and b[4] == 0 and b[5] <= LOW:
                continue
            gx, x0, x1 = apart(a[0], a[2], b[0], b[2])
            gy, y0, y1 = apart(a[1], a[3], b[1], b[3])
            g = max(gx, gy)
            if g <= 0.05 or g >= 1.5:
                continue
            filled = any(
                o is not a and o is not b
                and o[4] < band[1] and band[0] < o[5]
                and ((o[0] < x1 and x0 < o[2]) or (x0 == x1 and o[0] <= x0 <= o[2]))
                and ((o[1] < y1 and y0 < o[3]) or (y0 == y1 and o[1] <= y0 <= o[3]))
                for o in boxes)
            if not filled:
                bad.append((round(g, 2), a[:4], a[6], b[:4], b[6]))
    return bad


# ---- Lines of sight, on a grid of voxels ---------------------------------
VX, VZ = 0.25, 0.1           # a voxel: a quarter metre along, a tenth up
ZMAX = 8.0


def voxels():
    import numpy as np
    nx, ny, nz = int(88 / VX), int(60 / VX), int(ZMAX / VZ)
    v = np.zeros((nx, ny, nz), dtype=bool)
    for (x0, y0, x1, y1, z0, z1, look, note) in all_items():
        if look in ("WATER",):
            continue
        i0, i1 = int(round((x0 + 44) / VX)), int(round((x1 + 44) / VX))
        j0, j1 = int(round((y0 + 30) / VX)), int(round((y1 + 30) / VX))
        k0, k1 = int(round(z0 / VZ)), int(round(min(z1, ZMAX) / VZ))
        v[max(i0, 0):i1, max(j0, 0):j1, k0:max(k1, k0 + 1)] = True
    return v


def stands():
    """Where a figure stands, every two metres: on the floor, or on the top
    of what is there if it is three metres or lower; not in crags or
    pines."""
    v = voxels()
    out = []
    for gx in range(-43, 44, 2):
        for gy in range(-29, 30, 2):
            i, j = int((gx + 44) / VX), int((gy + 30) / VX)
            col = v[i, j]
            tops = []
            k = 0
            # The floor, and each top with room over it.
            z = 0.0
            while True:
                kk = int(round(z / VZ))
                if kk >= len(col) - 18:
                    break
                if not col[kk:kk + 18].any():
                    tops.append(z)
                    break
                # Climb to the top of what is here.
                kk2 = kk
                while kk2 < len(col) and col[kk2]:
                    kk2 += 1
                if kk2 == kk:
                    # Room starts later: blocked over the head.
                    kk3 = kk
                    while kk3 < len(col) and not col[kk3]:
                        kk3 += 1
                    if kk3 - kk >= 18:
                        tops.append(z)
                    z = kk3 * VZ
                    continue
                z = kk2 * VZ
                if z > 3.05:
                    break
            for t in tops:
                if t <= 3.05:
                    out.append((gx, gy, t))
    return out, v


def lines(least=20.0):
    import numpy as np
    pts, v = stands()
    P = np.array(pts, dtype=float)
    eye = P[:, 2] + 1.6
    n = len(P)
    found = []
    nx, ny, nz = v.shape
    for a in range(n):
        b = np.arange(a + 1, n)
        d = np.hypot(P[b, 0] - P[a, 0], P[b, 1] - P[a, 1])
        b = b[d >= least]
        d = d[d >= least]
        if len(b) == 0:
            continue
        steps = 240
        t = np.linspace(0.02, 0.98, steps)[None, :]
        xs = P[a, 0] + (P[b, 0] - P[a, 0])[:, None] * t
        ys = P[a, 1] + (P[b, 1] - P[a, 1])[:, None] * t
        zs = eye[a] + (eye[b] - eye[a])[:, None] * t
        i = np.clip(((xs + 44) / VX).astype(int), 0, nx - 1)
        j = np.clip(((ys + 30) / VX).astype(int), 0, ny - 1)
        k = np.clip((zs / VZ).astype(int), 0, nz - 1)
        hit = v[i, j, k].any(axis=1)
        for bb, dd in zip(b[~hit], d[~hit]):
            found.append((round(float(dd), 1), tuple(pts[a]), tuple(pts[bb])))
    found.sort(reverse=True)
    return found, len(pts)


def plan(out, show=None):
    from PIL import Image, ImageDraw
    S = 12
    im = Image.new("RGB", (88 * S, 60 * S), (64, 120, 140))
    d = ImageDraw.Draw(im)

    def px(x, y):
        return ((x + 44) * S, (30 - y) * S)
    colours = {"PINES": (40, 82, 48), "GRANITE": (170, 150, 140), "WOOD": (150, 110, 70),
               "FALU": (160, 46, 36), "ROOF": (70, 70, 74), "RAMP": (190, 170, 150),
               "WATER": (70, 120, 140)}
    for k in range(0, 89, 4):
        d.line([px(k - 44, 30), px(k - 44, -30)], fill=(74, 130, 150))
    for k in range(0, 61, 4):
        d.line([px(-44, k - 30), px(44, k - 30)], fill=(74, 130, 150))
    for it in sorted(all_items(), key=lambda it: (it[6] == "ROOF", it[5])):
        x0, y0, x1, y1, z0, z1, look, note = it
        a, b = px(x0, y1), px(x1, y0)
        c = colours.get(look, (0, 0, 0))
        if look == "ROOF":
            d.rectangle([a, b], outline=c, width=2)
            continue
        if note == "cave roof":
            d.rectangle([a, b], outline=(120, 100, 90), width=3)
            continue
        shade = 1.0 if look == "PINES" else min(1.15, 0.7 + 0.12 * z1)
        d.rectangle([a, b], fill=tuple(min(255, int(v * shade)) for v in c))
    for (x, y, c) in [(-40, 0, (40, 90, 230)), (40, 0, (230, 50, 40))]:
        a, b = px(x - 2, y + 2), px(x + 2, y - 2)
        d.ellipse([a, b], fill=c)
    a, b = px(-0.6, 0.6), px(0.6, -0.6)
    d.ellipse([a, b], fill=(250, 230, 40))
    for (dd, p, q) in (show or []):
        d.line([px(p[0], p[1]), px(q[0], q[1])], fill=(255, 255, 0), width=2)
    im.save(out)


def rust_lines():
    """The half as `Side` calls, in tenths of a metre along the floor and
    twentieths up: the ground, then what stands on it, stairs as `.stair`
    and slopes as `.ramp`."""
    t = lambda v: int(round(v * 10))
    z = lambda v: int(round(v * 20))
    out = []
    for it in cells() + items:
        if it[6] == "STAIR":
            way, top, a0, a1, z0, steps, _, look = it
            out.append(f"    .stair({way}, {t(top)}, {t(a0)}, {t(a1)}, {z(z0)}, {steps}, {look})")
            continue
        if it[6] == "RAMP":
            way, top, a0, a1, z0, rise, _, look = it
            out.append(f"    .ramp({way}, {t(top)}, {t(a0)}, {t(a1)}, {z(z0)}, {z(rise)})")
            continue
        x0, y0, x1, y1, z0, z1, look, note = it
        if z0 == 0:
            out.append(f"    .b({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z1)}, {look})")
        else:
            out.append(f"    .o({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z0)}, {z(z1)}, {look})")
    return out


BEGIN = "    // ---- (from tools/skargarden.py: begin)\n"
END = "    // ---- (from tools/skargarden.py: end)\n"
MAPS_RS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "modules", "arena",
                       "rules", "src", "maps.rs")


PROPS_BEGIN = "    // ---- (props from tools/skargarden.py: begin)\n"
PROPS_END = "    // ---- (props from tools/skargarden.py: end)\n"


def props_lines():
    """The cairns as props (`maps::Prop`), which the page draws as piles
    of stones: each one solid of the half, `i`th, which stands twice in
    the map's list, at 2i as written and at 2i + 1 turned (`Side::both`)."""
    out = []
    for i, it in enumerate(half()):
        if it[7] == "cairn":
            for k in (2 * i, 2 * i + 1):
                out.append(f"    Prop {{ kind: prop::CAIRN, first: {k}, solids: 1, along_x: true, tint: 0 }},")
    return out


def write_rust(path=MAPS_RS):
    """Write the half into maps.rs, between its marks, and the props of
    its cairns between theirs."""
    src = open(path).read()
    a = src.index(BEGIN) + len(BEGIN)
    b = src.index(END)
    lines = rust_lines()
    src = src[:a] + "\n".join(lines) + "\n" + src[b:]
    a = src.index(PROPS_BEGIN) + len(PROPS_BEGIN)
    b = src.index(PROPS_END)
    props = props_lines()
    src = src[:a] + "\n".join(props) + "\n" + src[b:]
    open(path, "w").write(src)
    return len(lines)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "plan.png"
    if what == "rust":
        n = write_rust()
        print(f"{n} lines, {len(half())} solids a half, written into maps.rs")
    elif what == "check":
        for b in narrow():
            print("narrow", b)
        print(len(half()), "solids a half")
        found, n = lines()
        print(n, "places;", len(found), "lines of 20 m or more")
        for f in found[:12]:
            print(f)
    elif what == "lines":
        found, n = lines()
        plan(sys.argv[2], found[:40])
    else:
        plan(what)
