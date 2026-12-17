#!/usr/bin/env python3
"""Virveln (Arena 32): the track of the race, a speedway oval in the
evening for six bikes with two on each, eight laps. In metres, the middle
of the oval at (0, 0), x east and y north; it is run anticlockwise.

Two straights, eighty metres, the front one in the south (where the start
and the finish are) and the back one in the north; between them two
banked turns, half circles about (+-40, 0), from 24 to 36 metres out. The
track is twelve metres wide everywhere. In the turns its outer half rises
in four steps of a quarter metre towards the wall, as a stair, and the
steps come in one by one where a turn begins. Outside the track a wall
two and a half metres high, and stands six metres high beyond it; inside
it a ring of tyres a metre high, and the infield behind them, six metres
high: the fair's tents, which nobody sees over.

What else is on it:
  - the fork on the back straight: the outer half goes up a ramp onto a
    bridge three metres up, which ends in the air (the jump), and the
    inner half goes on below, under the bridge, in the tunnel;
  - the shortcut through the west turn's inside, a lane five metres wide
    with a toll under a gantry (`race::TOLL`);
  - boost pads, coins and item boxes on the track.

    python3 tools/virveln.py plan.png   a plan of the track
    python3 tools/virveln.py rust       write the track into virveln.rs,
                                        between its marks
    python3 tools/virveln.py count      the solids, how many of each
"""
import math
import os
import sys

HX, HY = 80, 40
STRAIGHT = 40            # the straights end at x = +-STRAIGHT
R_IN, R_OUT = 24, 36     # the track, from the oval's spine
WALL = 37                # the wall from R_OUT to here; the stands beyond
BANK = [30, 31.5, 33, 34.5]   # where each step of the banking begins
TYRES = 23               # the ring of tyres from here to R_IN

# What a square of a metre holds, by a letter:
#   '.' the track, the floor
#   '1' '2' '3' '4' the banking, a quarter metre a step
#   'W' the wall, 'S' the stands, 'K' tyres, 'I' the infield
HIGH = {"1": 5, "2": 10, "3": 15, "4": 20, "W": 50, "S": 120, "K": 20, "I": 120}
LOOK = {"1": "BANK", "2": "BANK", "3": "BANK", "4": "BANK", "W": "BARRIER", "S": "STANDS",
        "K": "TYRES", "I": "TENTS"}

# The shortcut's lane through the west turn's inside: x from LANE[0] to
# LANE[1], wider at both ends where it meets the track.
LANE = (-51, -46)
LANE_MOUTH = (-53, -43, 18)
# The bridge over the back straight: its deck from x DECK_X0 to DECK_X1,
# across y DECK_Y0..DECK_Y1, from DECK_Z0 to DECK_Z1 (metres); the ramp
# up to it on the outer half from x RAMP_X1 down to DECK_X1; the low lane
# under it from y DECK_Y0 + 1 to LOW_Y1, and the support under the rest.
DECK_X0, DECK_X1 = -22, 24
DECK_Y0, DECK_Y1 = 23, 36
DECK_Z0, DECK_Z1 = 2.7, 3.0
RAMP_X1 = 30
LOW_Y1 = 29.5
DIVIDER = (24, 31, 29.5, 30.5)


def spine(x, y):
    """How far a point is from the oval's spine, and whether in a turn."""
    ax = abs(x)
    if ax <= STRAIGHT:
        return abs(y), False
    return math.hypot(ax - STRAIGHT, y), True


def in_lane(x, y):
    if abs(y) > LANE_MOUTH[2]:
        return LANE_MOUTH[0] <= x < LANE_MOUTH[1]
    return LANE[0] <= x < LANE[1]


def classify(c, r):
    """The square of column c and row r: x -80 + c .. -79 + c, y -40 + r
    .. -39 + r."""
    x, y = -HX + c + 0.5, -HY + r + 0.5
    d, turn = spine(x, y)
    if d >= WALL:
        return "S"
    if d >= R_OUT:
        # Along the bridge the stands come down to the track: the deck
        # and the ramp meet them, with no groove on the wall between.
        if y > 0 and DECK_X0 - 1 <= x < RAMP_X1 + 1:
            return "S"
        return "W"
    if d >= R_IN:
        if not turn:
            return "."
        level = sum(1 for b in BANK if d >= b)
        # The steps come in one by one as the turn begins.
        fade = max(0, int((abs(x) - STRAIGHT) / 3) + 1)
        level = min(level, fade)
        return str(level) if level else "."
    if x < -STRAIGHT and d < R_IN and in_lane(x, y):
        return "."
    if d >= TYRES:
        return "K"
    return "I"


def grid():
    g = [[classify(c, r) for c in range(2 * HX)] for r in range(2 * HY)]
    # Tyres along the shortcut's lane, where the infield meets it.
    for r in range(2 * HY):
        for c in range(2 * HX):
            if g[r][c] != "I":
                continue
            near = [(r + dr, c + dc) for dr in (-1, 0, 1) for dc in (-1, 0, 1)]
            if any(0 <= a < 2 * HY and 0 <= b < 2 * HX and g[a][b] == "."
                   for a, b in near):
                g[r][c] = "K"
    return g


def rects(g):
    """The squares as boxes: for each letter, rows of runs grown down
    while the same run stands under them."""
    used = [[False] * (2 * HX) for _ in range(2 * HY)]
    out = []
    for r in range(2 * HY):
        c = 0
        while c < 2 * HX:
            k = g[r][c]
            if k == "." or used[r][c]:
                c += 1
                continue
            e = c
            while e < 2 * HX and g[r][e] == k and not used[r][e]:
                e += 1
            b = r + 1
            while b < 2 * HY and all(g[b][q] == k and not used[b][q] for q in range(c, e)):
                b += 1
            for rr in range(r, b):
                for q in range(c, e):
                    used[rr][q] = True
            out.append((-HX + c, -HY + r, -HX + e, -HY + b, 0, HIGH[k] / 20, LOOK[k]))
            c = e
    return out


def items():
    """What stands apart from the squares: the bridge, its ramp and the
    support under it, the divider, and the toll's gantry."""
    out = []
    # The deck.
    out.append((DECK_X0, DECK_Y0, DECK_X1, DECK_Y1, DECK_Z0, DECK_Z1, "DECK"))
    # The support under the deck's outer part, beside the low lane.
    out.append((DECK_X0, LOW_Y1, DECK_X1, DECK_Y1, 0, DECK_Z0, "BARRIER"))
    # The divider between the ramp and the low lane.
    x0, x1, y0, y1 = DIVIDER
    out.append((x0, y0, x1, y1, 0, 1.2, "TYRES"))
    # The toll's gantry over the lane, on two posts on the tyres.
    out.append((LANE[0] - 1, 8.8, LANE[0] - 0.5, 9.2, 1.0, 3.0, "BARRIER"))
    out.append((LANE[1] + 0.5, 8.8, LANE[1] + 1, 9.2, 1.0, 3.0, "BARRIER"))
    out.append((LANE[0] - 1, 8.8, LANE[1] + 1, 9.2, 3.0, 3.4, "BARRIER"))
    # Advertising columns along the straights' edges, in the marquees'
    # stripes, that break the lines along them (granskning 0117, fynd 2):
    # off the racing line, the grid, the pads, the coins and the boxes.
    for x0, y0 in PILLARS:
        out.append((x0, y0, x0 + 1.2, y0 + 1.2, 0, 3.5, "TENTS"))
    return out


# The advertising columns: their south-west corners (1.2 m square). The
# outer ones stand 1.6 m from the wall (`tests4::NARROWEST`; against it,
# the sun came in at the seam, `tests18`, `review_0087`), the inner one on
# the tyres.
PILLARS = [(13.4, -24.6), (4.6, -34.4), (37.4, 33.2), (-35.6, 33.2)]


def ramp():
    """The ramp up to the bridge: rising towards -x on the outer half,
    from the floor at RAMP_X1 to the deck at DECK_X1, as `Free::ramp`
    takes it: way 1, its top edge, across, from, rise (metres)."""
    return (1, DECK_X1, DIVIDER[3], DECK_Y1, 0, DECK_Z1)


def ring(cx, r, a0, a1, step):
    """Points on a circle about (cx, 0) from angle a0 to a1 (degrees)."""
    n = int(round(abs(a1 - a0) / step))
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)),
             r * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]


# The gates, in order, each a box across the track that a bike must pass
# through: x0, y0, x1, y1, and where a bike that falls after passing it
# begins again: x, y, and the way it faces (degrees, 0 along +y, 90 +x).
GATES = [
    (-22, -37, -18, -23, -20, -30, 90),    # 0: the start and the finish
    (33, -37, 37, -23, 35, -30, 90),       # 1: the end of the front straight
    (62, -2, 78, 2, 68, 0, 0),             # 2: the east turn
    (33, 23, 37, 37, 35, 30, 270),         # 3: before the fork
    (-2, 23, 2, 37, 0, 26.5, 270),         # 4: the bridge and the tunnel
    (-40, 23, -36, 37, -38, 30, 270),      # 5: after the jump
    (-78, -2, -44, 2, -68, 0, 180),        # 6: the west turn, and the lane
    (-40, -37, -36, -23, -38, -30, 90),    # 7: after the west turn
]

# The racing line, as the bots ride it: the main way (the tunnel and the
# west turn), with flags: 1 jump here, 2 boost here.
JUMP, BOOST = 1, 2
LINE = (
    [(x, -30, BOOST if x in (-10, 0) else 0) for x in (-30, -20, -10, 0, 10, 20, 30)]
    + [(x, y, 0) for x, y in ring(40, 28, -80, 80, 16)]
    + [(36, 27, 0), (28, 26.6, 0), (18, 26.6, 0), (8, 26.6, 0), (-2, 26.6, 0),
       (-12, 26.6, 0), (-22, 26.6, 0), (-30, 28, 0)]
    + [(x, y, 0) for x, y in ring(-40, 28, 100, 260, 16)]
)
# Where the line forks: the bridge leaves it after the point FORK_AT and
# comes back to it at JOIN_DECK; the shortcut leaves after CUT_AT and
# comes back at JOIN_CUT.
DECK = [(32, 33.2, 0), (27, 33.2, 0), (20, 31, 0), (10, 30, 0), (0, 30, BOOST),
        (-10, 30, 0), (-19, 30, JUMP), (-32, 29, 0)]
CUT = [(-42, 27, 0), (-48, 20, 0), (-48.5, 12, 0), (-48.5, 0, 0), (-48.5, -12, 0),
       (-48, -20, 0), (-42, -27, 0)]


def line_index(p):
    return min(range(len(LINE)), key=lambda k: math.hypot(LINE[k][0] - p[0], LINE[k][1] - p[1]))


FORK_AT = line_index((36, 27))     # the bridge's first point follows it
JOIN_DECK = line_index((-30, 28))  # and its last leads to the one after
CUT_AT = line_index((-30, 28))
JOIN_CUT = line_index((-30, -30))

# The boost pads: x0, y0, x1, y1, z (metres).
PADS = [
    (4, -33, 8, -27, 0),
    (40, 25, 44, 31, 0),
    (-6, 26, -2, 33, DECK_Z1),
    (-34, -33, -30, -27, 0),
]

# The coins: x, y, z.
COINS = (
    [(x, y, 1.0) for x, y in ring(40, 35.2, -36, 36, 12)]
    + [(x, 26.5, 0) for x in (20, 14, 8, 2, -4, -10, -16)]
    + [(x, -34.5, 0) for x in (12, 16, 20, 24, 28)]
    + [(x, y, 0) for x, y in ring(-40, 25.6, 125, 235, 18)]
    + [(x, 33, DECK_Z1) for x in (16, 6, -4, -14)]
)

# The item boxes: x, y, z.
BOXES = (
    [(26, y, 0) for y in (-34, -31.3, -28.7, -26)]
    + [(39, y, 0) for y in (26, 28.7, 31.3, 34)]
    + [(6, 25.5, 0), (6, 28, 0), (8, 27, DECK_Z1), (8, 32, DECK_Z1)]
    + [(-27, y, 0) for y in (-34, -31.3, -28.7, -26)]
)

# The toll: the part of the lane where a bike pays: x0, y0, x1, y1.
TOLL = (LANE[0], 6, LANE[1], 12)

# Where the bikes begin, the first on pole: x, y; all face +x.
GRID = [(-6, -27.5), (-6, -32.5), (-10, -27.5), (-10, -32.5), (-14, -27.5), (-14, -32.5)]


def solids():
    return rects(grid()) + items()


def rust_lines():
    t = lambda v: int(round(v * 10))
    z = lambda v: int(round(v * 20))
    out = []
    for x0, y0, x1, y1, z0, z1, look in solids():
        if z0 == 0:
            out.append(f"    .b({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z1)}, {look})")
        else:
            out.append(f"    .o({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z0)}, {z(z1)}, {look})")
    way, top, a0, a1, z0, rise = ramp()
    out.append(f"    .ramp({way}, {t(top)}, {t(a0)}, {t(a1)}, {z(z0)}, {z(rise)})")
    return out


def u(v, unit):
    """A length in tenths or a height in twentieths, in units."""
    return f"{v} * {unit}" if v else "0"


def data_lines():
    t = lambda v: int(round(v * 10))
    z = lambda v: int(round(v * 20))
    yaw = lambda d: int(round(d * 65536 / 360)) % 65536
    out = ["/// The gates, in order (`race::Gate`)."]
    out.append(f"pub const GATES: [Gate; {len(GATES)}] = [")
    for x0, y0, x1, y1, sx, sy, d in GATES:
        out.append(f"    gate({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {t(sx)}, {t(sy)}, {yaw(d)}),")
    out.append("];")
    for name, pts, doc in (("LINE", LINE, "The racing line, the main way."),
                           ("BRIDGE", DECK, "The way over the bridge."),
                           ("CUT", CUT, "The way through the shortcut.")):
        out.append(f"/// {doc}")
        out.append(f"pub const {name}: [Way; {len(pts)}] = [")
        for x, y, f in pts:
            out.append(f"    way({t(x)}, {t(y)}, {f}),")
        out.append("];")
    out.append(f"pub const FORK_AT: usize = {FORK_AT};")
    out.append(f"pub const JOIN_DECK: usize = {JOIN_DECK};")
    out.append(f"pub const CUT_AT: usize = {CUT_AT};")
    out.append(f"pub const JOIN_CUT: usize = {JOIN_CUT};")
    out.append("/// The boost pads.")
    out.append(f"pub const PADS: [Pad; {len(PADS)}] = [")
    for x0, y0, x1, y1, zz in PADS:
        out.append(f"    pad({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(zz)}),")
    out.append("];")
    for name, pts, doc in (("COINS", COINS, "The coins."), ("BOXES", BOXES, "The item boxes.")):
        out.append(f"/// {doc}")
        out.append(f"pub const {name}: [(i32, i32, i32); {len(pts)}] = [")
        for x, y, zz in pts:
            out.append(f"    ({u(t(x), 'T')}, {u(t(y), 'T')}, {u(z(zz), 'Z')}),")
        out.append("];")
    x0, y0, x1, y1 = TOLL
    out.append("/// The toll in the shortcut's lane.")
    out.append(f"pub const TOLL: (i32, i32, i32, i32) = ({t(x0)} * T, {t(y0)} * T, {t(x1)} * T, {t(y1)} * T);")
    out.append("/// Where the bikes begin, the first on pole.")
    out.append(f"pub const GRID: [(i32, i32); {len(GRID)}] = [")
    for x, y in GRID:
        out.append(f"    ({u(t(x), 'T')}, {u(t(y), 'T')}),")
    out.append("];")
    return out


BEGIN = "    // ---- (from tools/virveln.py: begin)\n"
END = "    // ---- (from tools/virveln.py: end)\n"
DATA_BEGIN = "// ---- (data from tools/virveln.py: begin)\n"
DATA_END = "// ---- (data from tools/virveln.py: end)\n"
RS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "modules", "arena",
                  "rules", "src", "virveln.rs")


def write_rust(path=RS):
    src = open(path).read()
    a = src.index(BEGIN) + len(BEGIN)
    b = src.index(END)
    lines = rust_lines()
    src = src[:a] + "\n".join(lines) + "\n" + src[b:]
    a = src.index(DATA_BEGIN) + len(DATA_BEGIN)
    b = src.index(DATA_END)
    data = data_lines()
    src = src[:a] + "\n".join(data) + "\n" + src[b:]
    open(path, "w").write(src)
    return len(lines)


def plan(out):
    from PIL import Image, ImageDraw
    s = 6
    im = Image.new("RGB", (2 * HX * s, 2 * HY * s), (60, 60, 64))
    d = ImageDraw.Draw(im)
    col = {"S": (120, 90, 140), "W": (220, 220, 220), "K": (30, 30, 30), "I": (200, 80, 70),
           "1": (80, 80, 90), "2": (100, 100, 110), "3": (120, 120, 130), "4": (140, 140, 150),
           "DECK": (90, 140, 200), "BARRIER": (230, 230, 230), "TYRES": (30, 30, 30),
           "STANDS": (120, 90, 140), "TENTS": (200, 80, 70), "BANK": (110, 110, 120)}
    px = lambda x, y: ((x + HX) * s, (HY - y) * s)
    g = grid()
    for r in range(2 * HY):
        for c in range(2 * HX):
            k = g[r][c]
            if k != ".":
                x, y = -HX + c, -HY + r
                d.rectangle([px(x, y + 1), px(x + 1, y)], fill=col[k])
    for x0, y0, x1, y1, z0, z1, look in items():
        d.rectangle([px(x0, y1), px(x1, y0)], outline=col.get(look, (255, 255, 0)))
    for x0, y0, x1, y1, *_ in GATES:
        d.rectangle([px(x0, y1), px(x1, y0)], outline=(250, 250, 40))
    for x0, y0, x1, y1, _ in PADS:
        d.rectangle([px(x0, y1), px(x1, y0)], fill=(40, 200, 250))
    for pts, c in ((LINE, (0, 255, 0)), (DECK, (0, 180, 255)), (CUT, (255, 120, 0))):
        d.line([px(p[0], p[1]) for p in pts], fill=c, width=1)
    for x, y, _ in COINS:
        d.ellipse([px(x - 0.4, y + 0.4), px(x + 0.4, y - 0.4)], fill=(255, 210, 0))
    for x, y, _ in BOXES:
        d.rectangle([px(x - 0.5, y + 0.5), px(x + 0.5, y - 0.5)], fill=(255, 0, 200))
    for x, y in GRID:
        d.rectangle([px(x - 0.4, y + 0.4), px(x + 0.4, y - 0.4)], fill=(255, 255, 255))
    im.save(out)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "plan.png"
    if what == "rust":
        n = write_rust()
        print(f"{n} solids written into virveln.rs")
    elif what == "count":
        from collections import Counter
        s = solids()
        print(len(s) + 1, Counter(x[6] for x in s))
    else:
        plan(what)
