#!/usr/bin/env python3
"""Fabriken's layout, the first team's half (x < 0), in metres: walls and
things as rectangles; the other half is the same turned half a turn about
the middle. Draws a plan of the whole map (both halves) as a PNG, and
prints the Rust of the half for maps.rs.

    python3 layout.py plan.png > half.rs
"""
import sys

# (x0, y0, x1, y1, z0, z1, look, note) in metres; z in metres too.
H = 7.0          # inner walls: higher than anyone sees over from a balcony
D = 2.5          # a door's height
items = []


def box(x0, y0, x1, y1, h, look, z0=0.0, note=""):
    items.append((x0, y0, x1, y1, z0, h, look, note))


def wall(x0, y0, x1, y1, doors=(), look="CLADDING", h=H):
    """A wall from (x0, y0) to (x1, y1), one axis a metre thick; `doors`
    are (a0, a1) spans along its length left open to D, a lintel above,
    or (a0, a1, kind) with kind 'open' (to the top), 'welded'."""
    along_x = (x1 - x0) >= (y1 - y0)
    a0, a1 = (x0, x1) if along_x else (y0, y1)
    cuts = sorted(doors)
    at = a0
    for d in cuts:
        d0, d1 = d[0], d[1]
        kind = d[2] if len(d) > 2 else "door"
        if d0 > at:
            seg(along_x, x0, y0, x1, y1, at, d0, 0, h, look)
        if kind not in ("open", "high"):
            seg(along_x, x0, y0, x1, y1, d0, d1, D, h, look)
        if kind == "welded":
            seg(along_x, x0, y0, x1, y1, d0, d1, 0, D, "WELDED")
        if kind == "high":
            # Open from a balcony's height (3.3 m) to 5.8 m.
            seg(along_x, x0, y0, x1, y1, d0, d1, 0, 3.3, look)
            seg(along_x, x0, y0, x1, y1, d0, d1, 5.8, h, look)
            at = d1
            continue
        if kind == "barricade":
            seg(along_x, x0, y0, x1, y1, d0, d1, 0, D, "BARRICADE")
        at = d1
    if at < a1:
        seg(along_x, x0, y0, x1, y1, at, a1, 0, h, look)


def seg(along_x, x0, y0, x1, y1, a, b, z0, z1, look):
    if along_x:
        items.append((a, y0, b, y1, z0, z1, look, ""))
    else:
        items.append((x0, a, x1, b, z0, z1, look, ""))


# ---- The dock where the team begins: x -48..-41, y -9..9 -----------------
wall(-48, 9, -40, 10)
wall(-48, -10, -40, -9)
wall(-41, -9, -40, 9, doors=[(-8, -5), (5, 8)])
box(-48, 7, -46, 9, 1.2, "PLASTER", note="pallet")
box(-48, -9, -46, -7, 1.2, "PLASTER", note="pallet")
box(-46, -9, -44, -8, 2.2, "HAZARD", note="forklift")

# ---- Lastgården, before the dock: x -40..-29, y -10..10 -------------------
wall(-40, 10, -29, 11, doors=[(-36, -32)])
wall(-40, -11, -29, -10, doors=[(-36, -32)])
wall(-30, 3, -29, 10)
wall(-30, -10, -29, -3)
box(-35, 4, -33, 6, 1.2, "WOOD", note="pallets")
box(-37, -6, -35, -4, 1.2, "WOOD")
box(-33, -2, -32, 2, 1.0, "CONCRETE", note="low wall")

# ---- Linjen, the corridor to the middle: x -29..-13, y -3..3 -------------
wall(-29, 3, -13, 4, doors=[(-26, -23)])
wall(-29, -4, -13, -3, doors=[(-26, -23)])
box(-28, 0, -20, 1, 0.9, "METAL", note="conveyor")
box(-20, -3, -17, 0, 4.0, "MACHINE", note="press")
box(-15, 1, -14, 3, 1.2, "STEEL", note="panel")

# ---- Förrådet: x -29..-13, y 4..12 ----------------------------------------
wall(-29, 10, -20, 11, doors=[(-26, -23)])
wall(-20, 10, -19, 13)
box(-29, 4, -27, 6, 1.2, "WOOD")
box(-17, 8, -15, 10, 1.2, "PLASTER")

# ---- Verktygsrummet: x -29..-13, y -12..-4 --------------------------------
wall(-29, -11, -20, -10, doors=[(-26, -23)])
wall(-20, -13, -19, -10)
box(-29, -6, -27, -4, 1.2, "STEEL")
box(-17, -10, -15, -8, 2.0, "MACHINE")

# ---- The middle, open: x -12..12, y -12..12 (half of it here) -----------
wall(-13, 3, -12, 12, doors=[(7, 9, "welded")])
wall(-13, -12, -12, -3)
wall(-13, 12, 0, 13, doors=[(-11, -9, "high"), (-8, -5)])
box(-11, 12, -9, 13, 3.5, "GRATING", z0=3.3, note="landing")
wall(-13, -13, 0, -12, doors=[(-8, -5)])
box(-3, -3, 0, 3, 4.0, "MACHINE", note="furnace")
box(-9, -8, -7, -6, 1.2, "METAL", note="coils")
box(-7, 5, -5, 7, 1.2, "WOOD")
# The balcony along its north side, 3.5 m up, its rail, and the opening
# from the office's stair.
box(-12, 9, 0, 12, 3.5, "GRATING", z0=3.3, note="balcony")
box(-12, 9, 0, 9.2, 4.5, "RAIL", z0=3.5)
box(-0.2, 9.2, 0, 12, 4.5, "RAIL", z0=3.5)

# ---- Kontoret: x -19..0, y 13..24 -----------------------------------------
wall(-20, 13, -19, 25, doors=[(14, 17, "barricade")])
wall(-19, 24, 0, 25, doors=[(-15, -12)])
wall(-1, 13, 0, 24)
wall(-19, 18, -11, 19, doors=[(-17, -15)])
box(-6, 20, -3, 21, 1.0, "WOOD", note="desk")
box(-17, 14, -15, 15, 1.0, "WOOD", note="desk")
items.append((-11, 13, -9, 20, 0, 0, "STAIR3", "stair to the balcony"))

# ---- Labbet: x -19..0, y -24..-13 -----------------------------------------
wall(-20, -25, -19, -13, doors=[(-17, -14, "barricade")])
wall(-19, -25, 0, -24, doors=[(-15, -12)])
wall(-1, -24, 0, -13)
wall(-12, -19, -11, -13, doors=[(-17, -15)])
box(-9, -17, -6, -16, 1.0, "STEEL", note="bench")
box(-17, -22, -15, -20, 2.0, "MACHINE")

# ---- Lagret, the store of racks: x -48..-20, y 11..40 -------------------
wall(-20, 25, -19, 40, doors=[(30, 33)])
for (y, spans) in [(16, [(-46, -35), (-31, -23)]),
                   (22, [(-44, -27)]),
                   (28, [(-48, -38), (-34, -23)]),
                   (34, [(-44, -24)])]:
    for (a, b) in spans:
        box(a, y, b, y + 1, 4.5, "RACK")

# ---- Verkstaden, the workshop: x -48..-20, y -40..-11 -------------------
wall(-20, -40, -19, -25, doors=[(-36, -34, "welded"), (-29, -26)])
wall(-34, -25, -20, -24, doors=[(-30, -27)])
wall(-34, -40, -33, -25)
box(-30, -40, -24, -36, 2.4, "MACHINE", note="boiler")
box(-26, -32, -22, -29, 2.0, "MACHINE", note="boiler")
wall(-48, -24, -38, -23, doors=[(-44, -41)])
box(-46, -34, -42, -32, 1.2, "MACHINE", note="lathe")
box(-46, -29, -42, -27, 1.2, "MACHINE", note="lathe")
box(-38, -17, -35, -15, 2.0, "MACHINE", note="mill")
box(-27, -19, -24, -17, 1.2, "STEEL", note="bench")

# ---- The pipe rooms along the outer walls: x -19..0, y 25..40 and -40..-25
for (y0, y1) in [(25, 40), (-40, -25)]:
    pass
box(-12, 31, -2, 32, 2.5, "STEEL", note="pipes")
box(-16, 35, -14, 37, 1.2, "METAL")
box(-7, 27, -5, 29, 1.2, "WOOD")
box(-14, -33, -6, -32, 2.5, "STEEL", note="pipes")
box(-4, -38, -2, -36, 1.2, "METAL")
box(-17, -29, -15, -27, 1.2, "WOOD")

def narrow():
    """As the rules' test `no_way_is_too_narrow_to_go_through`: pairs of
    things in the way, of both halves, apart more than 5 cm and less than
    1.5 m (the larger of the two gaps along x and y), with nothing else
    in the gap; and the edge of the floor."""
    STAND, STEP, LOW = 1.8, 0.3, 1.25
    def inway(it):
        return it[4] < STAND and it[5] > STEP and it[6] != "STAIR3"
    allit = list(items) + [(-it[2], -it[3], -it[0], -it[1]) + tuple(it[4:]) for it in items]
    boxes = [it for it in allit if inway(it)]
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
        for (g, what) in [(a[0] + 48, "W"), (48 - a[2], "E"), (a[1] + 40, "S"), (40 - a[3], "N")]:
            if 0.05 < g < 1.5:
                bad.append((round(g, 2), a[:4], a[6], what))
    return bad


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "check":
    for b in narrow():
        print(b)
    sys.exit(0)

if __name__ == "__main__" and not (len(sys.argv) > 1 and sys.argv[1] in ("check", "rust")):
    out = sys.argv[1] if len(sys.argv) > 1 else "plan.png"
    from PIL import Image, ImageDraw
    S = 12
    W, Hh = 96 * S, 80 * S
    im = Image.new("RGB", (W, Hh), (235, 232, 224))
    d = ImageDraw.Draw(im)
    colours = {"CLADDING": (70, 74, 82), "RACK": (196, 120, 40), "MACHINE": (80, 128, 96),
               "METAL": (140, 140, 150), "WOOD": (170, 130, 80), "PLASTER": (220, 220, 220),
               "STEEL": (90, 110, 150), "HAZARD": (220, 180, 30), "CONCRETE": (150, 150, 140),
               "GRATING": (120, 120, 200), "RAIL": (220, 180, 30), "WELDED": (220, 40, 40),
               "BARRICADE": (200, 120, 200), "STAIR3": (100, 100, 220)}
    def px(x, y):
        return ((x + 48) * S, (40 - y) * S)
    def draw(x0, y0, x1, y1, z0, z1, look):
        if z1 - z0 <= 0 and look != "STAIR3":
            return
        if look in ("CLADDING",) and z0 > 0:
            return
        a, b = px(x0, y1), px(x1, y0)
        c = colours.get(look, (0, 0, 0))
        if look == "GRATING":
            d.rectangle([a, b], outline=c, width=2)
        else:
            d.rectangle([a, b], fill=c)
    for k in range(0, 97, 4):
        d.line([px(k - 48, 40), px(k - 48, -40)], fill=(222, 219, 211))
    for k in range(0, 81, 4):
        d.line([px(-48, k - 40), px(48, k - 40)], fill=(222, 219, 211))
    for (x0, y0, x1, y1, z0, z1, look, note) in items:
        draw(x0, y0, x1, y1, z0, z1, look)
        draw(-x1, -y1, -x0, -y0, z0, z1, look)
    # The spawns.
    for (x, y, c) in [(-45, 0, (40, 90, 230)), (45, 0, (230, 50, 40))]:
        a, b = px(x - 2, y + 2), px(x + 2, y - 2)
        d.ellipse([a, b], fill=c)
    im.save(out)



def rust():
    """The half as `Side` calls, in tenths of a metre along the floor and
    twentieths up."""
    out = []
    for (x0, y0, x1, y1, z0, z1, look, note) in items:
        t = lambda v: int(round(v * 10))
        z = lambda v: int(round(v * 20))
        if look == "STAIR3":
            # Rising towards -y to its top edge at y1... the stair's top is
            # at y0, from the floor, a step a quarter of a metre.
            out.append(f"    .stair(3, {t(y0)}, {t(x0)}, {t(x1)}, 0, 14, GRATING)")
            continue
        if z1 <= z0:
            continue
        if z0 == 0:
            out.append(f"    .b({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z1)}, {look})")
        else:
            out.append(f"    .o({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z0)}, {z(z1)}, {look})")
    return "\n".join(out)


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "rust":
    print(rust())
