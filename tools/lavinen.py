#!/usr/bin/env python3
"""Lavinen (Arena 33): the second track of the race, on a mountain in the
snow, in the polar twilight. Six riders on skis, each with a passenger on
a sled behind, eight laps. In metres, the middle of the floor at (0, 0),
x east and y north.

The lap, from the line:
  - the start straight in the valley, eastward, past two rocks that stand
    out from its sides by turns;
  - Backen, the climb: north up the east side, eight metres in 48, steep
    first and gentle after;
  - Krönet, the crest, westward eight metres up along the mountain, past
    two more rocks; on its south side a bank of snow, and the forest of
    the infield below it;
  - Isbron, a bridge of ice eight metres over the lower lane;
  - Klyftan, the gorge: the crest ends in the air and the west shelf lies
    eleven metres on, four metres lower. Who jumps lands on it after more
    than a second in the air; who falls into the gorge is out
    (`race::Track::pits`);
  - Serpentinerna: down from the shelf in three legs, north, south and
    north, with a hairpin between each;
  - the north valley, eastward, to Toppen, the summit;
  - Tunneln: through Toppen in an S, and beside it the mine's passage
    straight through, the shortcut, with a toll (`race::TOLL_PRICE`);
  - the lower lane south under the bridge of ice, a jog west round a
    rock, and back to the start straight.

    python3 tools/lavinen.py plan.png   a plan of the track
    python3 tools/lavinen.py rust       write the track into lavinen.rs,
                                        between its marks
    python3 tools/lavinen.py count      the solids, how many of each
"""
import math
import os
import sys

HX, HY = 70, 55

# The heights of the levels: the valley, the shelf the gorge's jump lands
# on, the crest; the walls, the summit and the forest.
CREST = 8.0
SHELF = 4.0
WALL = 11.0
TOP = 14.0
FOREST = 7.0
# The bank of snow along the crest's south side, over the forest: more
# than a jump reaches from the crest (1.0 m and a step).
BANK = CREST + 1.5
# The roof of the tunnels.
ROOF = 4.5

# A square of a metre holds one of these: the floor ('.'), a ramp's step
# (written apart, `RAMPS`), or a box from z0 to z1 of a look.
FLOOR = (".", 0, 0, None)
RAMPCELL = ("r", 0, 0, None)


def box(z1, look, z0=0.0):
    return ("b", z0, z1, look)


SNOW = lambda h: box(h, "SNOW")
ROCK = lambda h: box(h, "ROCK")
FIRS = lambda h: box(h, "FIRS")

# The parts of the ground, painted in order, each over what is before it:
# x0, y0, x1, y1 and what each square holds.
PAINT = [
    # Everything a wall of rock first, the forest at the edges.
    (-HX, -HY, HX, HY, ROCK(WALL)),
    (-HX, -HY, HX, -50, FIRS(WALL)),
    (-HX, 52, HX, HY, FIRS(WALL)),
    # The infield between the start straight, the climb, the crest and the
    # lower lane: a forest below the crest, and rock along the climb so
    # that nobody hops from it onto the trees.
    (4, -40, 53, 9, FIRS(FOREST)),
    (53, -40, 54, 10, ROCK(BANK + 0.5)),
    # The bank of snow along the crest's south side.
    (4, 9, 54, 10, SNOW(BANK)),
    # The south west: forest below the west crest.
    (-HX, -40, -20, 9, FIRS(FOREST)),
    (-8, -4, -6, 9, ROCK(WALL)),
    (-38, 9, -6, 10, SNOW(BANK)),
    # Toppen, the summit, over the tunnel.
    (-10, 21, 30, 42, ROCK(TOP)),
    # ---- the lanes ----
    # The start straight, and the turn north at its end.
    (-20, -50, 64, -40, FLOOR),
    # Backen: flat at its foot, then the ramp (`RAMPS`) up to the crest.
    (54, -40, 64, -38, FLOOR),
    (54, -38, 64, 10, RAMPCELL),
    # The crest: the turn west at the climb's head, the crest to the
    # bridge, and the west crest to the gorge.
    (54, 10, 64, 20, SNOW(CREST)),
    (4, 10, 54, 20, SNOW(CREST)),
    (-38, 10, -6, 20, SNOW(CREST)),
    # The gorge.
    (-49, 10, -38, 20, FLOOR),
    # The west shelf, where the jump lands.
    (-66, 10, -49, 20, SNOW(SHELF)),
    # The serpentines: the first leg down north (a ramp), the hairpin, the
    # second leg down south (a ramp), the hairpin at its foot and the
    # third leg north on the floor.
    (-66, 20, -56, 40, RAMPCELL),
    (-66, 40, -44, 50, SNOW(SHELF / 2)),
    (-54, 28, -44, 40, RAMPCELL),
    (-54, 21, -32, 28, FLOOR),
    (-42, 28, -32, 42, FLOOR),
    # The north valley to Toppen.
    (-42, 42, 4, 52, FLOOR),
    # The tunnel through Toppen in an S: down, east, down, west, down.
    (-6, 36, 4, 42, "T"),
    (-6, 30, 23, 36, "T"),
    (13, 27, 23, 30, "T"),
    (-6, 21, 23, 27, "T"),
    # The mine's passage, the shortcut: straight through between the two,
    # off the line of the lanes north and south of the mountain.
    (6, 27, 11, 30, "T"),
    # The lower lane: under the bridge, a jog west round the rock, south
    # to the start straight.
    (-6, -4, 4, 21, FLOOR),
    (-20, -14, 4, -4, FLOOR),
    (-20, -40, -10, -14, FLOOR),
]

# The rocks that stand out from the sides of the straights by turns, so
# that nobody sees along a whole straight: x0, y0, x1, y1, top. In the
# valley four metres, over every eye and every jump; on the crest as high
# as its walls.
STONE = 4.0
ROCKS = [
    (16, -45.5, 19, -40, STONE),
    (34, -50, 37, -44.5, STONE),
    (40, 10, 43, 15.5, WALL),
    (24, 14.5, 27, 20, WALL),
    (10, 10, 13, 15.5, WALL),
    (-16, 14.5, -13, 20, WALL),
    (-27, 42, -24, 47.5, STONE),
    (-11, 46.5, -8, 52, STONE),
]

# The ramps: each rises along a way (0 towards +x, 1 -x, 2 +y, 3 -y) from
# `lo` to `hi` along it, from `z0` to `z1`, across from `a0` to `a1`. A
# step a quarter of a metre up each, as long as the ramp gives it.
RAMPS = [
    # Backen: north, 0 to the crest over 48 m: steep first and gentle
    # after, so that the slope rises over every line from its foot to its
    # head (nobody sees up the whole of it).
    (2, -38, -14, 54, 64, 0.0, 6.0),
    (2, -14, 10, 54, 64, 6.0, CREST),
    # The first leg of the serpentines: down north from the shelf.
    (3, 20, 40, -66, -56, SHELF / 2, SHELF),
    # The second: down south from the hairpin.
    (2, 28, 40, -54, -44, 0.0, SHELF / 2),
]


def ramp_steps(r):
    """The steps of a ramp: x0, y0, x1, y1, the height of its top edge
    (where it is highest), and its way."""
    way, lo, hi, a0, a1, z0, z1 = r
    n = int(round((z1 - z0) / 0.25))
    tread = (hi - lo) / n
    out = []
    for k in range(n):
        # Step k from the low end, at the high end along the way.
        if way in (0, 2):
            s0, s1 = lo + k * tread, lo + (k + 1) * tread
        else:
            s0, s1 = hi - (k + 1) * tread, hi - k * tread
        edge = z0 + (k + 1) * 0.25
        if way in (0, 1):
            out.append((s0, a0, s1, a1, edge, way))
        else:
            out.append((a0, s0, a1, s1, edge, way))
    return out


def grid():
    g = [[FLOOR] * (2 * HX) for _ in range(2 * HY)]
    for x0, y0, x1, y1, what in PAINT:
        for r in range(y0 + HY, y1 + HY):
            for c in range(x0 + HX, x1 + HX):
                g[r][c] = what
    return g


def rects(g):
    """The squares as boxes: rows of runs of the same, grown down while
    the same run stands under them."""
    used = [[False] * (2 * HX) for _ in range(2 * HY)]
    out = []
    for r in range(2 * HY):
        c = 0
        while c < 2 * HX:
            k = g[r][c]
            if k in (FLOOR, RAMPCELL) or used[r][c]:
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
            if k == "T":
                kind = ("b", ROOF, TOP, "ROCK")
            else:
                kind = k
            out.append((-HX + c, -HY + r, -HX + e, -HY + b, kind[1], kind[2], kind[3]))
            c = e
    return out


# The bridge of ice over the lower lane: its deck, and a wall of ice along
# each side higher than an eye on it, so that nobody on it looks down the
# lower lane, and nobody jumps off it.
DECK = (-6, 10, 4, 20)
DECK_Z = (CREST - 0.6, CREST)
RAIL = 2.0


def items():
    out = []
    for x0, y0, x1, y1, top in ROCKS:
        out.append((x0, y0, x1, y1, 0.0, top, "ROCK"))
    x0, y0, x1, y1 = DECK
    out.append((x0, y0, x1, y1, DECK_Z[0], DECK_Z[1], "ICE"))
    out.append((x0, y0, x1, y0 + 0.4, CREST, CREST + RAIL, "ICE"))
    out.append((x0, y1 - 0.4, x1, y1, CREST, CREST + RAIL, "ICE"))
    # The toll's beam over the mine's passage, under the roof.
    tx0, ty0, tx1, ty1 = TOLL
    out.append((tx0 - 1, 28.3, tx1 + 1, 28.7, 3.2, ROOF, "WOOD"))
    # Lamps along the tunnel's walls, under its roof.
    for x, y in LAMPS:
        out.append((x - 0.2, y - 0.2, x + 0.2, y + 0.2, 3.4, 3.8, "LAMP"))
    return out


# The lamps in the tunnel, on its walls.
LAMPS = [(-6, 39), (23, 33), (23, 28.5), (-6, 24)]

# The gates, in order, each a box across the track that a bike must pass
# through: x0, y0, x1, y1, and where a bike that falls after passing it
# begins again: x, y, the height of the floor there, and the way it faces
# (degrees, 0 along +y, 90 +x).
GATES = [
    (-10, -50, -6, -40, -8, -45, 0, 90),      # 0: the start and the finish
    (54, -40, 64, -36, 59, -39, 0, 0),        # 1: the climb's foot
    (48, 10, 52, 20, 50, 15, CREST, 270),     # 2: the crest's head
    (32, 10, 36, 20, 34, 15, CREST, 270),     # 3: the crest
    (-24, 10, -20, 20, -22, 15, CREST, 270),  # 4: the west crest, before the gorge
    (-66, 20, -56, 23, -61, 21.5, SHELF, 0),  # 5: the first leg's head
    (-45, 21, -41, 28, -43, 24.5, 0, 90),     # 6: the hairpin at the second leg's foot
    (-22, 42, -18, 52, -20, 47, 0, 90),       # 7: the north valley
    (-6, -2, 4, 2, -1, 0, 0, 180),            # 8: the lower lane, after the tunnel
    (-20, -30, -10, -26, -15, -28, 0, 180),   # 9: after the jog
]

# The racing line, as the bots ride it, with flags: 1 jump here, 2 boost
# here, 4 jump as this point is reached (it lies over the gorge), 8 a
# point of a hairpin, reached only by coming near it (`race::TURN`).
JUMP, BOOST, LEAP, TURN = 1, 2, 4, 8
LINE = [
    (-16, -45, 0), (-4, -45, 0), (8, -46, 0), (17.5, -47.8, TURN), (26, -45, 0),
    (35.5, -42.2, TURN), (44, -44, 0), (56, -44, 0), (59, -36, 0), (59, -30, BOOST),
    (59, -20, 0), (59, -12, BOOST), (59, -2, 0), (60, 8, 0), (57, 15, 0),
    (48, 17.5, 0), (41.5, 17.8, TURN), (34, 15, 0), (25.5, 12.2, TURN), (18.5, 15, 0),
    (11.5, 17.8, TURN), (4, 16, 0), (-1, 14, 0), (-8, 13, 0), (-14.5, 12.2, TURN),
    (-22, 14, 0), (-30, 15, 0), (-42, 15, LEAP), (-55, 15, 0), (-61, 21, BOOST),
    (-61, 30, 0), (-61, 40, 0), (-58, 45, TURN), (-49, 45, TURN), (-49, 32, 0),
    (-48, 24, 0), (-40, 24, TURN), (-37, 32, 0), (-36, 42, 0), (-30, 48.5, 0),
    (-25.5, 49.8, TURN), (-17, 47, 0), (-9.5, 44.2, TURN), (-3, 45, 0), (-1, 38, 0),
    (4, 33, 0), (18, 33, 0), (18, 28.5, TURN), (4, 24, 0), (-1, 18, 0),
    (-1, 6, 0), (-1, -4, 0), (-9, -9, 0), (-15, -16, 0), (-15, -30, 0),
    (-15, -40, 0),
]


def line_index(p):
    return min(range(len(LINE)), key=lambda k: math.hypot(LINE[k][0] - p[0], LINE[k][1] - p[1]))


# The shortcut through the mine's passage: it leaves the line after CUT_AT
# and comes back to it at JOIN_CUT.
CUT = [(8.5, 33, 0), (8.5, 28.5, 0), (8.5, 24, TURN)]
CUT_AT = line_index((-1, 38))
JOIN_CUT = line_index((-1, 18))

# The toll: the part of the passage where a bike pays: x0, y0, x1, y1.
TOLL = (6, 27, 11, 30)

# The gorge: a bike on its floor is out (`race::Track::pits`): x0, y0, x1,
# y1, and how high over the floor still counts.
PITS = [(-49, 10, -38, 20, 1.0)]

# The boost pads: x0, y0, x1, y1 (metres), each on the floor under its
# middle: on the climb, where they carry one up it as a lift would, on the
# shelf past the gorge, where who has landed takes its boost down the
# serpentines, and in the north valley. None lies where its boost lasts
# to the gorge's edge: there a bike goes at its own pace, and only a jump
# takes it over (granskning 0123, fynd 1; a boost of its own may).
PADS = [
    (55, -31, 63, -28),
    (55, -13, 63, -10),
    (-60, 10.4, -57, 19.6),
    (-17, 43, -14, 51),
]

# The coins: x, y, and how high over the floor (most lie on it; three
# hang over the gorge, as high over the crest, for who jumps it).
COINS = (
    [(x, -45, 0) for x in (0, 4, 8, 12)]
    + [(56, -24, 0), (56, -18, 0), (61.5, -6, 0), (61.5, 0, 0)]
    + [(x, 17.5, 0) for x in (48, 44, 37)]
    + [(x, 14.5, 0) for x in (20, 16)]
    + [(8, 17.5, 0), (-1, 15, 0)]
    + [(x, 15, CREST + 1.2) for x in (-41, -44, -47)]
    + [(-62, y, 0) for y in (26, 32)]
    + [(-50, y, 0) for y in (34, 30)]
    + [(-35, y, 0) for y in (30, 34, 38)]
    + [(x, 49.5, 0) for x in (-30, -26, -22)]
    + [(-3, 34, 0), (8.5, 28.5, 0), (18, 31, 0)]
    + [(-1, y, 0) for y in (14, 10)]
    + [(-12, -26, 0), (-18, -26, 0)]
)

# The item boxes: x, y.
BOXES = (
    [(26, y) for y in (-48.5, -46, -43.5, -41)]
    + [(46, y) for y in (11, 13.5, 16, 18.5)]
    + [(-55, y) for y in (11.5, 14, 16.5, 19)]
    + [(x, 47) for x in (-5, -2, 1)]
    + [(-15, -20), (-12, -20), (-18, -20)]
)

# Where the bikes begin, the first on pole: x, y; all face +x.
GRID = [(6, -42.5), (6, -47.5), (2, -42.5), (2, -47.5), (-2, -42.5), (-2, -47.5)]


def floor_at(x, y):
    """How high a bike stands over (x, y): the top of the ground there
    (not a roof), or on a ramp the top edge of its step."""
    for x0, y0, x1, y1, edge, _ in steps():
        if x0 <= x < x1 and y0 <= y < y1:
            return edge
    cell = GRID_CELLS[int(math.floor(y)) + HY][int(math.floor(x)) + HX]
    if cell in (FLOOR, RAMPCELL, "T"):
        return 0.0
    return cell[2]


def placed():
    """The pads, coins and boxes with their heights."""
    pads = [(x0, y0, x1, y1, floor_at((x0 + x1) / 2, (y0 + y1) / 2)) for x0, y0, x1, y1 in PADS]
    coins = [(x, y, floor_at(x, y) + up) for x, y, up in COINS]
    boxes = [(x, y, floor_at(x, y)) for x, y in BOXES]
    return pads, coins, boxes


def solids():
    return rects(grid()) + items()


def steps():
    """The ramps' steps, each cut where a rock stands on it (the rocks
    stand out from a lane's side, so what is left is one piece)."""
    out = []
    for x0, y0, x1, y1, edge, way in (s for r in RAMPS for s in ramp_steps(r)):
        for rx0, ry0, rx1, ry1, _ in ROCKS:
            if rx0 < x1 and rx1 > x0 and ry0 < y1 and ry1 > y0:
                assert ry0 <= y0 and ry1 >= y1, "a rock across a step's whole depth"
                x0, x1 = (rx1, x1) if rx0 <= x0 else (x0, rx0)
        out.append((x0, y0, x1, y1, edge, way))
    return out


def t(v):
    out = v * 10
    assert abs(out - round(out)) < 1e-6, v
    return int(round(out))


def z(v):
    out = v * 20
    assert abs(out - round(out)) < 1e-6, v
    return int(round(out))


def rust_lines():
    out = []
    for x0, y0, x1, y1, z0, z1, look in solids():
        if z0 == 0:
            out.append(f"    .b({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z1)}, {look})")
        else:
            out.append(f"    .o({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z0)}, {z(z1)}, {look})")
    for x0, y0, x1, y1, edge, way in steps():
        out.append(f"    .step({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(edge)}, {way})")
    return out


def u(v, unit):
    """A length in tenths or a height in twentieths, in units."""
    return f"{v} * {unit}" if v else "0"


def array(head, items):
    """An array as rustfmt lays it: on one line when it fits in a hundred
    columns, else an item a line."""
    one = f"{head} = [{', '.join(items)}];"
    if len(one) <= 100:
        return [one]
    return [f"{head} = ["] + [f"    {x}," for x in items] + ["];"]


def data_lines():
    yaw = lambda d: int(round(d * 65536 / 360)) % 65536
    out = ["/// The gates, in order (`race::Gate`)."]
    out += array(f"pub const GATES: [Gate; {len(GATES)}]",
                 [f"gate_up({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {t(sx)}, {t(sy)}, {z(sz)}, {yaw(d)})"
                  for x0, y0, x1, y1, sx, sy, sz, d in GATES])
    for name, pts, doc in (("LINE", LINE, "The racing line, the main way."),
                           ("CUT", CUT, "The way through the mine's passage.")):
        out.append(f"/// {doc}")
        out += array(f"pub const {name}: [Way; {len(pts)}]",
                     [f"way({t(x)}, {t(y)}, {f})" for x, y, f in pts])
    out.append(f"pub const CUT_AT: usize = {CUT_AT};")
    out.append(f"pub const JOIN_CUT: usize = {JOIN_CUT};")
    pads, coins, boxes = placed()
    out.append("/// The boost pads.")
    out += array(f"pub const PADS: [Pad; {len(pads)}]",
                 [f"pad({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(zz)})" for x0, y0, x1, y1, zz in pads])
    for name, pts, doc in (("COINS", coins, "The coins."), ("BOXES", boxes, "The item boxes.")):
        out.append(f"/// {doc}")
        out += array(f"pub const {name}: [(i32, i32, i32); {len(pts)}]",
                     [f"({u(t(x), 'T')}, {u(t(y), 'T')}, {u(z(zz), 'Z')})" for x, y, zz in pts])
    x0, y0, x1, y1 = TOLL
    out.append("/// The toll in the mine's passage.")
    out.append(f"pub const TOLL: (i32, i32, i32, i32) = ({u(t(x0), 'T')}, {u(t(y0), 'T')}, {u(t(x1), 'T')}, {u(t(y1), 'T')});")
    out.append("/// The gorge: who stands on its floor is out.")
    out += array(f"pub const PITS: [(i32, i32, i32, i32, i32); {len(PITS)}]",
                 [f"({u(t(x0), 'T')}, {u(t(y0), 'T')}, {u(t(x1), 'T')}, {u(t(y1), 'T')}, {u(z(zz), 'Z')})"
                  for x0, y0, x1, y1, zz in PITS])
    out.append("/// Where the bikes begin, the first on pole.")
    out += array(f"pub const GRID: [(i32, i32); {len(GRID)}]",
                 [f"({u(t(x), 'T')}, {u(t(y), 'T')})" for x, y in GRID])
    return out


BEGIN = "    // ---- (from tools/lavinen.py: begin)\n"
END = "    // ---- (from tools/lavinen.py: end)\n"
DATA_BEGIN = "// ---- (data from tools/lavinen.py: begin)\n"
DATA_END = "// ---- (data from tools/lavinen.py: end)\n"
RS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "modules", "arena",
                  "rules", "src", "lavinen.rs")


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
    im = Image.new("RGB", (2 * HX * s, 2 * HY * s), (235, 238, 245))
    d = ImageDraw.Draw(im)
    px = lambda x, y: ((x + HX) * s, (HY - y) * s)

    def shade(z1, look):
        base = {"ROCK": (110, 104, 100), "FIRS": (40, 90, 60), "SNOW": (215, 222, 235),
                "ICE": (120, 190, 230), "WOOD": (150, 100, 60), "LAMP": (255, 230, 120)}[look]
        k = 0.55 + 0.45 * min(z1, TOP) / TOP
        return tuple(int(c * k) for c in base)

    g = grid()
    for r in range(2 * HY):
        for c in range(2 * HX):
            k = g[r][c]
            x, y = -HX + c, -HY + r
            if k == FLOOR:
                col = (250, 250, 252)
            elif k == RAMPCELL:
                continue
            elif k == "T":
                col = (60, 60, 70)
            else:
                col = shade(k[2], k[3])
            d.rectangle([px(x, y + 1), px(x + 1, y)], fill=col)
    for x0, y0, x1, y1, edge, way in steps():
        v = int(120 + 120 * edge / CREST)
        d.rectangle([px(x0, y1), px(x1, y0)], fill=(v, v, 255), outline=(90, 90, 200))
    for x0, y0, x1, y1, z0, z1, look in items():
        d.rectangle([px(x0, y1), px(x1, y0)], outline=(0, 120, 220) if look == "ICE" else (255, 0, 0))
    for x0, y0, x1, y1, *_ in GATES:
        d.rectangle([px(x0, y1), px(x1, y0)], outline=(220, 180, 0))
    for x0, y0, x1, y1 in PADS:
        d.rectangle([px(x0, y1), px(x1, y0)], fill=(40, 200, 250))
    d.line([px(p[0], p[1]) for p in LINE + LINE[:1]], fill=(0, 170, 0), width=1)
    d.line([px(p[0], p[1]) for p in [LINE[CUT_AT]] + CUT + [LINE[JOIN_CUT]]], fill=(255, 120, 0), width=1)
    for p in LINE:
        if p[2] & (LEAP | TURN):
            d.ellipse([px(p[0] - 0.8, p[1] + 0.8), px(p[0] + 0.8, p[1] - 0.8)], outline=(255, 0, 0))
    for x, y, _ in COINS:
        d.ellipse([px(x - 0.4, y + 0.4), px(x + 0.4, y - 0.4)], fill=(255, 190, 0))
    for x, y in BOXES:
        d.rectangle([px(x - 0.5, y + 0.5), px(x + 0.5, y - 0.5)], fill=(255, 0, 200))
    for x, y in GRID:
        d.rectangle([px(x - 0.4, y + 0.4), px(x + 0.4, y - 0.4)], fill=(0, 0, 0))
    x0, y0, x1, y1 = TOLL
    d.rectangle([px(x0, y1), px(x1, y0)], outline=(255, 140, 0))
    for x0, y0, x1, y1, _ in PITS:
        d.rectangle([px(x0, y1), px(x1, y0)], outline=(200, 0, 0))
    im.save(out)


GRID_CELLS = grid()


def lap():
    """The racing line's length, and the time a bike riding it at a
    bike's pace takes: up a ramp slower, down one faster."""
    pts = LINE + LINE[:1]
    length, time = 0.0, 0.0
    for a, b in zip(pts, pts[1:]):
        d = math.hypot(b[0] - a[0], b[1] - a[1])
        za, zb = floor_at(a[0], a[1]), floor_at(b[0], b[1])
        pace = 1.0 if abs(zb - za) < 0.3 else (0.8 if zb > za else 1.25)
        length += d
        time += d / (12.0 * pace)
    return length, time


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "plan.png"
    if what == "rust":
        n = write_rust()
        print(f"{n} solids written into lavinen.rs")
    elif what == "lap":
        print("%.1f m, %.1f s" % lap())
    elif what == "count":
        from collections import Counter
        s = solids()
        st = steps()
        print(len(s) + len(st), Counter(x[6] for x in s), "steps", len(st))
    else:
        plan(what)
