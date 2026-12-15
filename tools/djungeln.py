#!/usr/bin/env python3
"""Djungeln's layout (Arena 29), the first team's half (x < 0), in
metres; the other half is the same turned half a turn about the middle.
The jungle is thick everywhere but where trails and clearings are cut
through it, so that the ways are a maze with open places besides, and
every trail turns before it opens on the next place, so that nobody
looks far along it. The zones of the zone game are on the other half:
zone A before its temple (north east), zone B in its village on stilts
(south east).

    python3 tools/djungeln.py plan.png   a plan of the whole map
    python3 tools/djungeln.py check      ways narrower than the rules allow
    python3 tools/djungeln.py rust       the half as maps.rs writes it
"""
import sys

W, H = 48, 80                 # the half: x -48..0, y -40..40, by metres
THICK = 6.0                   # the thick of the jungle: rock and growth
grid = [[True] * W for _ in range(H)]   # True: thick; [row][col]
items = []                    # what stands where it is cut


def cell(x, y):
    return (int(39 - y), int(x + 48))


def cut(x0, y0, x1, y1):
    """Cut the jungle away from x0..x1, y0..y1 (whole metres)."""
    for y in range(y0, y1):
        for x in range(x0, x1):
            r, c = cell(x, y)
            if 0 <= r < H and 0 <= c < W:
                grid[r][c] = False


def fill(x0, y0, x1, y1):
    """Leave the jungle standing over x0..x1, y0..y1 after all."""
    for y in range(y0, y1):
        for x in range(x0, x1):
            r, c = cell(x, y)
            if 0 <= r < H and 0 <= c < W:
                grid[r][c] = True


def box(x0, y0, x1, y1, h, look, z0=0.0, note=""):
    items.append((x0, y0, x1, y1, z0, h, look, note))


def stair(way, top, a0, a1, steps, look="SANDSTONE", z0=0.0):
    items.append((way, top, a0, a1, z0, steps, "STAIR", look))


# ---- The camp where the team begins -------------------------------------
cut(-47, -6, -39, 6)

# ---- The main trail east, and the pocket west of the middle ------------
cut(-39, -2, -32, 2)
cut(-32, -8, -22, 8)
cut(-22, 3, -17, 7)           # on east, round two bends
cut(-17, -3, -13, 7)
cut(-13, -3, -11, 1)

# ---- North from the camp to the village, round two bends ---------------
cut(-47, 6, -43, 10)
cut(-47, 10, -37, 14)
cut(-41, 14, -37, 21)

# ---- The village on stilts (north west) ---------------------------------
cut(-46, 21, -28, 37)
cut(-35, 15, -31, 21)         # down to the pocket, round a bend
cut(-35, 11, -23, 15)
cut(-27, 8, -23, 11)
cut(-28, 28, -21, 32)         # east to the river, round a bend
cut(-25, 21, -21, 28)
cut(-21, 21, -18, 25)

# ---- South from the camp to the temple ----------------------------------
cut(-47, -10, -43, -6)
cut(-47, -14, -37, -10)
cut(-41, -21, -37, -14)

# ---- The temple (south west) --------------------------------------------
cut(-46, -37, -26, -21)
cut(-35, -21, -31, -15)       # up to the pocket, round a bend
cut(-35, -15, -23, -11)
cut(-27, -11, -23, -8)
cut(-26, -29, -20, -25)       # east to the ravine
cut(-20, -29, -15, -22)       # into the ravine (granskning 0107, fynd 1)

# ---- The middle: a clearing x -11..11, y -9..9 (half of it here) -------
cut(-11, -9, 0, 9)
cut(-9, 9, -5, 15)            # north, to the river
cut(-9, -15, -5, -9)          # south, to the ravine

# ---- The river (north) ---------------------------------------------------
cut(-18, 15, 0, 35)
fill(-10, 17, -4, 20)         # growth before the way down to the middle

# ---- The ravine (south), winding ----------------------------------------
cut(-16, -22, -5, -15)
cut(-15, -30, -11, -22)
cut(-15, -34, 0, -30)
cut(-4, -30, 0, -24)

# ---- What stands in the cut places ---------------------------------------
# The camp.
box(-45, 2, -43, 4, 1.2, "WOOD", note="crates")
box(-45.5, -4, -43.5, -3, 1.0, "WOOD", note="log")
# The pocket west of the middle: a rock in it, and growth.
box(-29, -4, -25, 4, 2.5, "ROCK", note="rock")
# Growth in the bend of the way to the middle, so that nobody looks
# along it from the middle into the pocket (granskning 0107, fynd 5).
box(-17, 1, -15, 4, 3.5, "LEAVES")
box(-32, 6, -30, 8, 3.5, "LEAVES")
box(-25, -8, -22, -6, 3.5, "LEAVES")
# The middle: an outcrop at its heart, a wall of ruin either side of it
# across the ways north and south, a fallen tree.
box(-3, -3, 0, 3, 2.5, "ROCK", note="outcrop")
box(-9, -1, -5, 1, 2.5, "SANDSTONE", note="ruin")
box(-8, 5, -4, 6, 1.0, "WOOD", note="fallen tree")
box(-11, -7, -9, -5, 3.5, "LEAVES")
# The village: huts on stilts over the lagoon's edge, walkways between.
# Each hut stands on four stilts, its floor 2.5 m up, a wall at its back
# (north) and at one side, a roof of thatch over it.
# The hut by the stair has a door in its back wall where the walkway to
# the next leaves it (granskning 0107, fynd 3).
huts = [(-44, 31, "west", None), (-35, 31, "east", None), (-33, 23, "east", (-32.5, -31))]
for (x0, y0, side, door) in huts:
    x1, y1 = x0 + 5, y0 + 4
    for (px, py) in [(x0, y0), (x1 - 0.4, y0), (x0, y1 - 0.4), (x1 - 0.4, y1 - 0.4)]:
        box(px, py, px + 0.4, py + 0.4, 2.3, "WOOD", note="stilt")
    box(x0, y0, x1, y1, 2.5, "WOOD", z0=2.3, note="platform")
    if door is None:
        box(x0, y1 - 0.2, x1, y1, 4.5, "WOOD", z0=2.5, note="back wall")
    else:
        box(x0, y1 - 0.2, door[0], y1, 4.5, "WOOD", z0=2.5, note="back wall")
        box(door[1], y1 - 0.2, x1, y1, 4.5, "WOOD", z0=2.5)
    sx = x0 if side == "west" else x1 - 0.2
    box(sx, y0, sx + 0.2, y1 - 0.2, 4.5, "WOOD", z0=2.5, note="side wall")
    box(x0 - 0.3, y0 - 0.3, x1 + 0.3, y1 + 0.3, 5.3, "HAY", z0=4.5, note="thatch")
box(-39, 33, -35, 34.5, 2.5, "WOOD", z0=2.3, note="walkway")
box(-32.5, 27, -31, 31, 2.5, "WOOD", z0=2.3, note="walkway")
stair(0, -33, 23.4, 26.6, 10, look="WOOD")
box(-42, 24, -39.5, 27, 3.5, "LEAVES")
box(-25, 24, -23, 28, 3.5, "LEAVES", note="growth in the bend to the river")
box(-46, 24, -44, 26, 1.2, "ROCK")
# A stack of crates by the first hut and a pile of logs between the
# huts: cover in the zone (granskning 0107, fynd 6).
box(-44, 28.5, -42, 29.5, 2.0, "WOOD", note="crates stacked")
box(-36.5, 28.5, -34.5, 29.5, 1.8, "WOOD", note="a pile of logs")
# The temple: a pyramid of three tiers, broken walls before it.
box(-43, -35, -31, -27, 1.2, "SANDSTONE", note="tier 1")
box(-41, -34, -33, -28, 2.4, "SANDSTONE", z0=1.2, note="tier 2")
box(-39, -33, -35, -29, 3.6, "SANDSTONE", z0=2.4, note="tier 3")
box(-44, -24, -40, -23, 2.5, "SANDSTONE", note="broken wall")
box(-34, -24, -31, -23, 2.5, "SANDSTONE")
# A statue between them, and a fallen column before the pyramid: cover
# in the zone (granskning 0107, fynd 6).
box(-37.75, -24.25, -36.25, -22.75, 3.0, "SANDSTONE", note="statue")
box(-38, -26.5, -36, -26, 1.0, "SANDSTONE", note="fallen column")
box(-29, -35, -28, -32, 1.2, "SANDSTONE", note="fallen stone")
# A wall of the ruin before the way to the ravine, higher than an eye on
# the pyramid's top looks over (granskning 0107, fynd 1 and 5).
box(-29.5, -28.5, -27.5, -24.5, 4.5, "SANDSTONE", note="ruin")
box(-24, -29, -22, -27, 3.5, "LEAVES", note="growth in the way to the ravine")
# The river: a stream across it, which turns north into the jungle
# before the half's edge (granskning 0107, fynd 7), a footbridge, rocks
# on its banks.
box(-18, 27, -11, 30, 0.05, "WATER", note="stream")
box(-8, 27, -3, 30, 0.05, "WATER")
box(-6, 30, -3, 35, 0.05, "WATER")
box(-11, 26.5, -8, 30.5, 0.3, "WOOD", note="footbridge")
box(-15, 22, -12, 29, 2.5, "ROCK", note="rocks on the bank")
box(-3, 31, 0, 32.5, 2.5, "ROCK")
box(-16, 31, -13, 33, 3.5, "LEAVES")
# The ravine.
box(-10, -20, -7, -18, 2.5, "ROCK", note="rock at the bend")
box(-15, -27, -13, -25, 1.2, "ROCK")


def blocks():
    """The thick jungle as rectangles: runs along each row, then runs of
    the same span down the rows."""
    runs = []
    for r in range(H):
        c = 0
        while c < W:
            if grid[r][c]:
                c0 = c
                while c < W and grid[r][c]:
                    c += 1
                runs.append((r, c0, c))
            else:
                c += 1
    out = []
    open_ = {}
    for (r, c0, c1) in runs:
        key = (c0, c1)
        if key in open_ and open_[key][1] == r:
            open_[key] = (open_[key][0], r + 1)
        else:
            if key in open_:
                out.append((key, open_[key]))
            open_[key] = (r, r + 1)
    out += [(k, v) for k, v in open_.items()]
    rects = []
    for ((c0, c1), (r0, r1)) in out:
        x0, x1 = c0 - 48, c1 - 48
        y1, y0 = 40 - r0, 40 - r1
        rects.append((x0, y0, x1, y1, 0.0, THICK, "JUNGLE", ""))
    return rects


def all_items(turn=True):
    out = list(blocks())
    for it in items:
        if it[6] == "STAIR":
            way, top, a0, a1, z0, steps, _, look = it
            for k in range(steps):
                h = z0 + (steps - k) * 0.25
                near, far = k * 0.5, (k + 1) * 0.5
                if way == 0:
                    b = (top - far, a0, top - near, a1)
                elif way == 1:
                    b = (top + near, a0, top + far, a1)
                elif way == 2:
                    b = (a0, top - far, a1, top - near)
                else:
                    b = (a0, top + near, a1, top + far)
                out.append(b + (0.0, h, look, "step"))
        else:
            out.append(it)
    if not turn:
        return out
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


def plan(out):
    from PIL import Image, ImageDraw
    S = 12
    im = Image.new("RGB", (96 * S, 80 * S), (206, 196, 150))
    d = ImageDraw.Draw(im)

    def px(x, y):
        return ((x + 48) * S, (40 - y) * S)
    colours = {"JUNGLE": (34, 70, 38), "ROCK": (120, 114, 104), "LEAVES": (60, 130, 60),
               "WOOD": (150, 100, 56), "HAY": (200, 170, 90), "SANDSTONE": (214, 190, 146),
               "WATER": (70, 120, 130)}
    for k in range(0, 97, 4):
        d.line([px(k - 48, 40), px(k - 48, -40)], fill=(198, 188, 142))
    for k in range(0, 81, 4):
        d.line([px(-48, k - 40), px(48, k - 40)], fill=(198, 188, 142))
    for it in sorted(all_items(), key=lambda it: it[5]):
        x0, y0, x1, y1, z0, z1, look, note = it
        a, b = px(x0, y1), px(x1, y0)
        c = colours.get(look, (0, 0, 0))
        if look == "HAY" and z0 > 4:
            d.rectangle([a, b], outline=c, width=3)
            continue
        shade = 1.0 if look == "JUNGLE" else min(1.0, 0.6 + 0.08 * z1)
        d.rectangle([a, b], fill=tuple(int(v * shade) for v in c))
    for (x, y, c) in [(-44, 0, (40, 90, 230)), (44, 0, (230, 50, 40))]:
        a, b = px(x - 2, y + 2), px(x + 2, y - 2)
        d.ellipse([a, b], fill=c)
    for (x, y, t) in [(36, 24, "A"), (37, -29, "B")]:
        a, b = px(x - 4, y + 4), px(x + 4, y - 4)
        d.ellipse([a, b], outline=(230, 40, 40), width=3)
        d.text(px(x - 0.5, y + 0.8), t, fill=(230, 40, 40))
    im.save(out)


def rust():
    """The half as `Side` calls, in tenths of a metre along the floor and
    twentieths up: the thick jungle, then what stands where it is cut,
    stairs as `.stair`."""
    t = lambda v: int(round(v * 10))
    z = lambda v: int(round(v * 20))
    out = []
    for it in blocks() + items:
        if it[6] == "STAIR":
            way, top, a0, a1, z0, steps, _, look = it
            out.append(f"    .stair({way}, {t(top)}, {t(a0)}, {t(a1)}, {z(z0)}, {steps}, {look})")
            continue
        x0, y0, x1, y1, z0, z1, look, note = it
        if z0 == 0:
            out.append(f"    .b({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z1)}, {look})")
        else:
            out.append(f"    .o({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z0)}, {z(z1)}, {look})")
    return "\n".join(out)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "plan.png"
    if what == "rust":
        print(rust())
    elif what == "check":
        for b in narrow():
            print(b)
        print(len(all_items(turn=False)), "solids a half")
    else:
        plan(what)
