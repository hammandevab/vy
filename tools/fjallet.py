#!/usr/bin/env python3
"""Fjället's ground and forest (Arena 30), in metres: the valley on the
floor, the plateau three and a half metres up behind the cliff at y = 6
north, and the summit seven metres up in the north east (x 6 and over,
y 30 and over). Each step is a thicket of firs six metres high but where
it is cut: the piste from the summit over the plateau to the valley, as
open as a main street; the clearings of the village, the lake and the
stations in the valley; the hotel, the tower, the ski hire and the
chalets on the plateau; the stations and the start hut on the summit;
and the lanes between them, every one through the places of the bots'
lattice (x and y 3 m from a multiple of 6). A tunnel goes into the cliff
from the valley, under the plateau, and comes out in a sunken yard.

    python3 tools/fjallet.py rust        write the ground and the forest
                                         into fjallet.rs, between its marks
    python3 tools/fjallet.py plan a.png  a plan: the forest, the clearings,
                                         and with solids and lines dumped
                                         by the rules' test, all of them

What stands in the clearings (houses, banks, firs, stairs, the cable car)
is written by hand in fjallet.rs after what this writes.
"""
import os
import sys

FIRS_HIGH = 6.0

VALLEY = (-60, -60, 60, 6)
PLATEAU = (-60, 6, 60, 60)
SUMMIT = (6, 30, 60, 60)
Z = {"valley": 0.0, "plateau": 3.5, "summit": 7.0}

# The tunnel under the plateau, its roof three metres up, four metres
# wide: into the cliff, twelve metres west and on into the sunken yard, on
# the valley's floor, so that nobody looks through it, not even aslant
# (granskning 0108, fynd 2).
TUNNEL = [(-23, 6, -19, 14), (-35, 10, -19, 14), (-35, 10, -31, 18)]
YARD = (-36, 18, -18, 30)
TUNNEL_ROOF = 3.0

# The ground in squares of six metres, from the north west: each a place
# of the bots' lattice at its middle. '#' is firs; anything else is open:
# '.' snow, 'P' the piste, '~' the lake, letters where something stands
# (written by hand in fjallet.rs). The summit is the north east, rows 0
# to 4 from column 11; the plateau the rest of rows 0 to 8; the valley
# rows 9 to 19.
GRID = [
    #         1111111111
    #1234567890123456789
    "#####.T..###hh##SSSS",  # 0   y 54..60
    "#####.T#.###PP#.SSSS",  # 1   y 48..54
    ".hhhh.##..RrPP#.ssss",  # 2   y 42..48
    ".HHHH####..#PP..#..#",  # 3   y 36..42
    "......^###.#PP###..^",  # 4   y 30..36
    ".###YYY#...#RR##...s",  # 5   y 24..30
    "..##YYY.#.##PPCC.#..",  # 6   y 18..24
    "#.#####.K...PPCC...#",  # 7   y 12..18
    "#..####...##PP.....#",  # 8   y  6..12
    ".WW#.M.#####RR###w##",  # 9   y  0..6
    "...#....###.PP###.##",  # 10  y -6..0
    ".A.###..BB.#PP##...#",  # 11  y -12..-6
    ".A.####.BB.#PP###pp#",  # 12  y -18..-12
    "...###...###PP#.....",  # 13  y -24..-18
    "##.....#....PP#LLL#.",  # 14  y -30..-24
    "#####.##CC.#PP#LLL#.",  # 15  y -36..-30
    "~~~~~.##CC##PP#.....",  # 16  y -42..-36
    "~~~~~~####bbBBbbSSSS",  # 17  y -48..-42
    "~~~~~##....#PP..SSSS",  # 18  y -54..-48
    "~~~~~##.####PP..SSSS",  # 19  y -60..-54
]


def cut_of(level):
    """The squares of GRID cut on `level`, in metres."""
    out = []
    for r, row in enumerate(GRID):
        for c, ch in enumerate(row):
            if ch != "#":
                x0, y1 = -60 + 6 * c, 60 - 6 * r
                out.append((x0, y1 - 6, x0 + 6, y1))
    return out


CUTS = {level: cut_of(level) for level in ("valley", "plateau", "summit")}

# Forest left standing where a cut took it.
FILLS = {"valley": [], "plateau": [], "summit": []}

BOUNDS = {"valley": VALLEY, "plateau": PLATEAU, "summit": SUMMIT}


def inside(r, x, y):
    return r[0] <= x < r[2] and r[1] <= y < r[3]


def in_tunnel(x, y):
    return any(inside(r, x, y) for r in TUNNEL)


def on_level(level, x, y):
    if level == "valley":
        return inside(VALLEY, x, y)
    if level == "plateau":
        return inside(PLATEAU, x, y) and not inside(SUMMIT, x, y) and not inside(YARD, x, y)
    return inside(SUMMIT, x, y)


def thick(level):
    """The metre squares of `level` the firs stand on."""
    b = BOUNDS[level]
    cells = {}
    for y in range(b[1], b[3]):
        for x in range(b[0], b[2]):
            if on_level(level, x, y):
                cells[(x, y)] = True
    for r in CUTS[level]:
        for y in range(r[1], r[3]):
            for x in range(r[0], r[2]):
                if (x, y) in cells:
                    cells[(x, y)] = False
    for r in FILLS[level]:
        for y in range(r[1], r[3]):
            for x in range(r[0], r[2]):
                if (x, y) in cells:
                    cells[(x, y)] = True
    return {k for k, v in cells.items() if v}


def rects(cells):
    """`cells` as rectangles: runs along x, then runs of the same span
    along y."""
    if not cells:
        return []
    xs = [k[0] for k in cells]
    ys = [k[1] for k in cells]
    runs = []
    for y in range(min(ys), max(ys) + 1):
        x = min(xs)
        while x <= max(xs):
            if (x, y) in cells:
                x0 = x
                while (x, y) in cells:
                    x += 1
                runs.append((y, x0, x))
            else:
                x += 1
    out = []
    open_ = {}
    for (y, x0, x1) in runs:
        key = (x0, x1)
        if key in open_ and open_[key][1] == y:
            open_[key] = (open_[key][0], y + 1)
        else:
            if key in open_:
                out.append((key, open_[key]))
            open_[key] = (y, y + 1)
    out += list(open_.items())
    return sorted((x0, y0, x1, y1) for ((x0, x1), (y0, y1)) in out)


def terrain():
    """The plateau's rock under a skin of snow, but for the tunnel and
    the yard; the tunnel's roof; the summit's rock and snow on the
    plateau's."""
    plateau = {(x, y) for y in range(PLATEAU[1], PLATEAU[3]) for x in range(PLATEAU[0], PLATEAU[2])
               if not in_tunnel(x, y) and not inside(YARD, x, y)}
    tunnel = {(x, y) for y in range(PLATEAU[1], PLATEAU[3]) for x in range(PLATEAU[0], PLATEAU[2])
              if in_tunnel(x, y)}
    out = []
    for r in rects(plateau):
        out.append((r, 0.0, 3.3, "ROCK"))
        out.append((r, 3.3, 3.5, "SNOW"))
    for r in rects(tunnel):
        out.append((r, TUNNEL_ROOF, 3.3, "ROCK"))
        out.append((r, 3.3, 3.5, "SNOW"))
    summit = {(x, y) for y in range(SUMMIT[1], SUMMIT[3]) for x in range(SUMMIT[0], SUMMIT[2])}
    for r in rects(summit):
        out.append((r, 3.3, 6.8, "ROCK"))
        out.append((r, 6.8, 7.0, "SNOW"))
    return out


def forest():
    out = []
    for level in ("valley", "plateau", "summit"):
        z = Z[level]
        for r in rects(thick(level)):
            out.append((r, z, z + FIRS_HIGH, "FIRS"))
    return out


def rust_lines():
    t = lambda v: int(round(v * 10))
    z = lambda v: int(round(v * 20))
    lines = []
    for (r, z0, z1, look) in terrain() + forest():
        x0, y0, x1, y1 = r
        if z0 == 0:
            lines.append(f"    .b({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z1)}, {look})")
        else:
            lines.append(f"    .o({t(x0)}, {t(y0)}, {t(x1)}, {t(y1)}, {z(z0)}, {z(z1)}, {look})")
    return lines


BEGIN = "    // ---- (from tools/fjallet.py: begin)\n"
END = "    // ---- (from tools/fjallet.py: end)\n"


def write_rust(path):
    src = open(path).read()
    a = src.index(BEGIN) + len(BEGIN)
    b = src.index(END)
    body = "\n".join(rust_lines()) + "\n"
    open(path, "w").write(src[:a] + body + src[b:])
    return len(rust_lines())


# The rules' looks by number (`maps::look`), for the plan.
NAMES = {0: "CONCRETE", 7: "ROOF", 9: "WOOD", 14: "FLOOR", 17: "ROCK", 18: "RAMP", 19: "RAMP",
         20: "RAMP", 21: "RAMP", 22: "DOOR", 27: "STEEL", 31: "RAIL", 36: "SNOW", 37: "ICE",
         38: "CABLE", 39: "GONDOLA", 40: "FIRS", 3: "CAR", 4: "CAR", 8: "METAL", 5: "SANDSTONE"}


def plan(out, solids=None, lines=None):
    from PIL import Image, ImageDraw
    S = 8

    def px(x, y):
        return (int((x + 60) * S), int((60 - y) * S))
    im = Image.new("RGB", (120 * S, 120 * S), (240, 243, 248))
    d = ImageDraw.Draw(im)
    if solids and os.path.exists(solids):
        rows = []
        for line in open(solids):
            p = line.split()
            rows.append((float(p[0]), float(p[1]), float(p[2]), float(p[3]),
                         float(p[4]), float(p[5]), NAMES.get(int(p[6]), "?")))
        colours = {"FIRS": (40, 78, 52), "SNOW": None, "ROCK": (128, 124, 120),
                   "ICE": (170, 206, 230), "WOOD": (150, 100, 56), "ROOF": (110, 70, 60),
                   "FLOOR": None, "CABLE": None, "GONDOLA": (220, 60, 50),
                   "STEEL": (90, 90, 100), "LEAVES": (70, 130, 70)}
        ground = {}
        for r in rows:
            if r[6] in ("SNOW",):
                lvl = r[5]
                c = 240 - int(lvl * 9)
                d.rectangle([px(r[0], r[3]), px(r[2], r[1])], fill=(c, c + 3, c + 8))
        for r in sorted(rows, key=lambda r: r[5]):
            look = r[6]
            if look in ("SNOW", "FLOOR", "CABLE"):
                continue
            base = 0.0
            for lv in (7.0, 3.5, 0.0):
                if r[4] >= lv - 0.05:
                    base = lv
                    break
            if look == "ROCK" and r[5] - r[4] > 3 and r[4] > 3.2 or look == "ROCK" and r[4] < 0.1 and abs(r[5] - 3.3) < 0.01:
                continue
            c = colours.get(look, (60, 60, 60)) or (0, 0, 0)
            if look == "RAMP":
                c = (200, 200, 170)
            if look == "FIRS":
                c = (36, 70 + int(base * 8), 46)
            d.rectangle([px(r[0], r[3]), px(r[2], r[1])], fill=c)
            if look == "SANDSTONE" or look == "WOOD" and r[5] - r[4] > 2:
                d.rectangle([px(r[0], r[3]), px(r[2], r[1])], fill=(120, 80, 50))
    else:
        for (r, z0, z1, look) in terrain():
            if look == "SNOW":
                c = 240 - int(z1 * 9)
                d.rectangle([px(r[0], r[3]), px(r[2], r[1])], fill=(c, c + 3, c + 8))
        for (r, z0, z1, look) in forest():
            d.rectangle([px(r[0], r[3]), px(r[2], r[1])], fill=(40, 70 + int(z0 * 5), 52))
    for t in TUNNEL:
        d.rectangle([px(t[0], t[3]), px(t[2], t[1])], outline=(220, 40, 40), width=2)
    for k in range(-57, 60, 6):
        for j in range(-57, 60, 6):
            a = px(k, j)
            d.ellipse([a[0] - 2, a[1] - 2, a[0] + 2, a[1] + 2], fill=(160, 160, 200))
    if lines and os.path.exists(lines):
        for line in open(lines):
            p = [float(v) for v in line.split()]
            d.line([px(p[1], p[2]), px(p[4], p[5])], fill=(230, 40, 40, 90), width=1)
    for v in range(-60, 61, 10):
        d.text(px(v, -59), str(v), fill=(0, 0, 0))
        d.text(px(-59.5, v), str(v), fill=(0, 0, 0))
    im.save(out)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "plan"
    if what == "rust":
        here = os.path.dirname(os.path.abspath(__file__))
        n = write_rust(os.path.join(here, "..", "modules", "arena", "rules", "src", "fjallet.rs"))
        print(n, "solids written")
    else:
        out = sys.argv[2] if len(sys.argv) > 2 else "plan.png"
        plan(out, *(sys.argv[3:5]))
