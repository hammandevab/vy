#!/usr/bin/env python3
"""Arena's textures, drawn by numbers: every image here comes from this
script, the same bytes every run.

    python3 modules/arena/res/make_textures.py

writes the PNG files beside it. Each tiles: its right edge meets its left
and its bottom its top. Nothing is taken from anywhere else.
"""
import math
import struct
import zlib
from pathlib import Path

N = 256
HERE = Path(__file__).resolve().parent


def png(path, w, h, rows):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)
    def chunk(kind, data):
        c = kind + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)
    head = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    path.write_bytes(data)


def h32(*v):
    x = 0x811C9DC5
    for a in v:
        x ^= a & 0xFFFFFFFF
        x = (x * 0x01000193) & 0xFFFFFFFF
        x ^= x >> 15
        x = (x * 0x2C1B3C6D) & 0xFFFFFFFF
        x ^= x >> 12
    return x


def rnd(*v):
    return h32(*v) / 4294967296.0


def smooth(t):
    return t * t * (3 - 2 * t)


def vnoise(x, y, period, seed):
    """Value noise on a grid of `period` cells, tiling every `period`."""
    xi, yi = math.floor(x), math.floor(y)
    fx, fy = smooth(x - xi), smooth(y - yi)
    def g(i, j):
        return rnd(i % period, j % period, seed)
    a, b = g(xi, yi), g(xi + 1, yi)
    c, d = g(xi, yi + 1), g(xi + 1, yi + 1)
    return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy


def fbm(u, v, base, octaves, seed):
    """Fractal noise of `u, v` in 0..1, tiling: `base` cells for the first
    octave, twice as many for each next."""
    s, amp, tot = 0.0, 1.0, 0.0
    p = base
    for o in range(octaves):
        s += amp * vnoise(u * p, v * p, p, seed + o * 101)
        tot += amp
        amp *= 0.5
        p *= 2
    return s / tot


def clamp(c):
    return max(0, min(255, int(round(c))))


def image(name, f, size=N):
    rows = []
    for y in range(size):
        row = []
        for x in range(size):
            r, g, b = f(x / size, y / size, x, y)
            row += [clamp(r), clamp(g), clamp(b)]
        rows.append(row)
    png(HERE / name, size, size, rows)
    print(name)


def mul(c, k):
    return (c[0] * k, c[1] * k, c[2] * k)


def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


# ---- floors -----------------------------------------------------------------

def asphalt(u, v, x, y):
    n = fbm(u, v, 8, 5, 1)
    k = 0.78 + 0.35 * n
    c = mul((74, 76, 79), k)
    s = rnd(x, y, 7)
    if s > 0.985:
        c = mul(c, 1.35)
    elif s < 0.02:
        c = mul(c, 0.7)
    # Cracks: where a slow noise crosses a level.
    cr = fbm(u, v, 4, 3, 9)
    if abs(cr - 0.5) < 0.006:
        c = mul(c, 0.55)
    # Old paint, worn.
    w = fbm(u, v, 16, 3, 4)
    if w > 0.72:
        c = mix(c, (95, 97, 100), 0.4)
    return c


def cobble(u, v, x, y):
    cells = 8
    px, py = u * cells, v * cells
    best = [9.0, 9.0]
    who = (0, 0)
    for j in range(-1, 2):
        for i in range(-1, 2):
            cx, cy = math.floor(px) + i, math.floor(py) + j
            jx = 0.2 + 0.6 * rnd(cx % cells, cy % cells, 3)
            jy = 0.2 + 0.6 * rnd(cx % cells, cy % cells, 5)
            d = math.hypot(px - (cx + jx), py - (cy + jy))
            if d < best[0]:
                best = [d, best[0]]
                who = (cx % cells, cy % cells)
            elif d < best[1]:
                best[1] = d
    edge = best[1] - best[0]
    tone = 0.75 + 0.35 * rnd(who[0], who[1], 11)
    base = mix((128, 118, 104), (150, 146, 140), rnd(who[0], who[1], 13))
    c = mul(base, tone * (0.85 + 0.25 * fbm(u, v, 16, 3, 2)))
    if edge < 0.08:
        c = mix(c, (52, 48, 42), 1 - edge / 0.08)
    # Light from the top left on the round of each stone.
    c = mul(c, 1.0 + 0.12 * (0.5 - best[0]))
    return c


def sand(u, v, x, y):
    n = fbm(u, v, 8, 5, 21)
    ripple = math.sin((u * 6 + 0.35 * fbm(u, v, 4, 2, 23)) * 2 * math.pi * 4)
    c = mul((204, 172, 122), 0.82 + 0.22 * n + 0.05 * ripple)
    if rnd(x, y, 29) > 0.99:
        c = mul(c, 0.75)
    return c


# ---- walls ------------------------------------------------------------------

def concrete(u, v, x, y):
    n = fbm(u, v, 8, 5, 31)
    c = mul((156, 155, 150), 0.82 + 0.3 * n)
    stain = fbm(u, v, 4, 3, 33)
    if stain > 0.6:
        c = mul(c, 1 - (stain - 0.6) * 0.6)
    # Lines of the formwork, and its tie holes.
    if y % 128 in (0, 1) or x % 128 in (0, 1):
        c = mul(c, 0.82)
    for hx, hy in ((32, 32), (96, 32), (32, 96), (96, 96)):
        if (x % 128 - hx) ** 2 + (y % 128 - hy) ** 2 < 10:
            c = mul(c, 0.55)
    return c


def brick(u, v, x, y):
    bw, bh, mortar = 64, 32, 3
    row = y // bh
    off = (bw // 2) if row % 2 else 0
    bx = (x + off) % N
    col = bx // bw
    inx, iny = bx % bw, y % bh
    tone = 0.8 + 0.3 * rnd(col, row, 41)
    base = mix((146, 64, 44), (170, 92, 62), rnd(col, row, 43))
    c = mul(base, tone * (0.85 + 0.25 * fbm(u, v, 16, 4, 45)))
    if inx < mortar or iny < mortar:
        c = mul((182, 176, 164), 0.85 + 0.2 * fbm(u, v, 32, 2, 47))
    elif inx < mortar + 2 or iny < mortar + 2:
        c = mul(c, 0.82)
    return c


def crate(u, v, x, y):
    frame = 26
    grain = 0.5 + 0.5 * math.sin((u * 40 + 3 * fbm(u, v, 4, 3, 51)) * math.pi)
    base = (160, 118, 72)
    c = mul(base, 0.78 + 0.22 * grain)
    in_frame = x < frame or x >= N - frame or y < frame or y >= N - frame
    diag = abs(x - y) < frame * 0.7
    if in_frame or diag:
        c = mul((128, 90, 52), 0.8 + 0.25 * grain)
        edge = min(x, N - 1 - x, y, N - 1 - y)
        if in_frame and (edge in (0, 1) or edge in (frame - 1, frame - 2)):
            c = mul(c, 0.6)
    else:
        if (y - frame) % 41 < 2:
            c = mul(c, 0.55)
    # Nails at the corners of the frame.
    for nx, ny in ((13, 13), (N - 13, 13), (13, N - 13), (N - 13, N - 13)):
        if (x - nx) ** 2 + (y - ny) ** 2 < 9:
            c = (60, 58, 56)
    return c


def container(u, v, x, y):
    rib = math.sin(u * 2 * math.pi * 8)
    k = 0.78 + 0.18 * rib
    c = mul((196, 196, 196), k * (0.9 + 0.15 * fbm(u, v, 8, 4, 61)))
    rust = fbm(u * 0.5, v, 8, 4, 63)
    streak = fbm(u, v * 0.1, 32, 2, 65)
    if rust > 0.62:
        c = mix(c, (120, 70, 40), min(1, (rust - 0.62) * 4))
    if streak > 0.7:
        c = mul(c, 0.85)
    return c


def sandstone(u, v, x, y):
    bh = 64
    row = y // bh
    off = 64 if row % 2 else 0
    bx = (x + off) % N
    col = bx // 128
    inx, iny = bx % 128, y % bh
    tone = 0.85 + 0.25 * rnd(col, row, 71)
    c = mul((196, 164, 116), tone * (0.8 + 0.3 * fbm(u, v, 8, 5, 73)))
    if inx < 3 or iny < 3:
        c = mul(c, 0.62)
    hole = fbm(u, v, 16, 3, 75)
    if hole > 0.74:
        c = mul(c, 0.78)
    return c


def plaster(u, v, x, y):
    n = fbm(u, v, 8, 5, 81)
    c = mul((222, 210, 188), 0.86 + 0.18 * n)
    d = fbm(u, v, 4, 3, 83)
    if d > 0.66:
        c = mix(c, (176, 160, 136), (d - 0.66) * 2)
    cr = fbm(u, v, 8, 3, 85)
    if abs(cr - 0.5) < 0.004:
        c = mul(c, 0.7)
    return c


def roof(u, v, x, y):
    seam = x % 32
    k = 0.85 if seam < 3 else 1.0
    if seam in (3, 4):
        k = 1.15
    c = mul((92, 96, 104), k * (0.85 + 0.25 * fbm(u, v, 8, 4, 91)))
    if fbm(u, v, 4, 3, 93) > 0.68:
        c = mix(c, (110, 80, 60), 0.35)
    return c


def metal(u, v, x, y):
    brushed = fbm(u * 0.1, v, 64, 3, 101)
    c = mul((168, 172, 178), 0.78 + 0.3 * brushed)
    if rnd(x, y, 103) > 0.995:
        c = mul(c, 0.6)
    return c


# ---- the sky, cloth -----------------------------------------------------------

def sky(u, v, x, y):
    # v: 0 at the top of the dome, 1 at the horizon.
    zenith, horizon = (64, 118, 196), (206, 222, 236)
    c = mix(zenith, horizon, v ** 1.6)
    cloud = fbm(u, v * 0.5, 4, 5, 111)
    k = max(0.0, (cloud - 0.52) * 3.2) * (1 - v * 0.4)
    c = mix(c, (250, 250, 252), min(1.0, k))
    return c


def cloth(u, v, x, y):
    # Pale: the clothes have their own colours, and this is their weave,
    # their folds and their seams.
    weave = 0.95 + 0.05 * ((x // 2 + y // 2) % 2)
    fold = 0.9 + 0.14 * fbm(u, v, 8, 3, 121)
    c = mul((250, 250, 250), weave * fold)
    if y % 64 in (0, 1):
        c = mul(c, 0.84)
    return c


# ---- wood, paving, the walls of houses ---------------------------------------

def wood(u, v, x, y):
    # Planks along u, eight to the image, their ends staggered.
    ph = 32
    row = y // ph
    off = (row * 97) % N
    bx = (x + off) % N
    plank = bx // 128
    tone = 0.82 + 0.26 * rnd(plank, row, 131)
    grain = 0.5 + 0.5 * math.sin((v * 96 + 5 * fbm(u * 0.25, v, 16, 3, 133) + row * 1.7) * math.pi)
    base = mix((150, 108, 66), (172, 130, 84), rnd(plank, row, 135))
    c = mul(base, tone * (0.8 + 0.2 * grain))
    knot = fbm(u, v, 8, 2, 137)
    if knot > 0.8:
        c = mul(c, 0.72)
    if y % ph < 2 or bx % 128 < 2:
        c = mul(c, 0.5)
    elif y % ph == 2:
        c = mul(c, 1.12)
    # A nail at each end of a plank.
    for nx in (8, 120):
        if (bx % 128 - nx) ** 2 + (y % ph - 16) ** 2 < 5:
            c = (70, 62, 54)
    return c


def paving(u, v, x, y):
    # Slabs, four by four, a little unlike each other, worn at the joints.
    cell = 64
    cx, cy = x // cell, y // cell
    inx, iny = x % cell, y % cell
    tone = 0.84 + 0.22 * rnd(cx, cy, 141)
    base = mix((176, 168, 154), (150, 150, 148), rnd(cx, cy, 143))
    c = mul(base, tone * (0.86 + 0.22 * fbm(u, v, 16, 4, 145)))
    edge = min(inx, iny, cell - 1 - inx, cell - 1 - iny)
    if edge < 2:
        c = mul((84, 80, 74), 0.9 + 0.2 * fbm(u, v, 32, 2, 147))
    elif edge < 4:
        c = mul(c, 0.86)
    if fbm(u, v, 8, 3, 149) > 0.7:
        c = mul(c, 0.88)
    return c


def house(wall, frame, shutter, band):
    """The wall of a house, a storey of three metres to the image: `wall`
    with a window in the middle, a sill under it and a band at its foot."""
    def f(u, v, x, y):
        c = wall(u, v, x, y)
        # The window: 1.1 m wide, from 1.0 to 2.4 m over the floor.
        x0, x1, y0, y1 = 81, 175, 51, 171
        if y >= N - 9:
            # The band between the storeys.
            k = 1.08 if y < N - 6 else 0.8
            return mul(band, k * (0.9 + 0.15 * fbm(u, v, 16, 3, 151)))
        if shutter and y0 - 2 <= y <= y1 + 2 and (x0 - 27 <= x < x0 - 4 or x1 + 4 < x <= x1 + 27):
            # Shutters, open against the wall: slats, and a frame.
            sx = x - (x0 - 27) if x < x0 else x - (x1 + 5)
            k = 0.82 + 0.2 * ((y // 5) % 2)
            if sx < 2 or sx > 20 or y < y0 or y > y1:
                k = 0.7
            return mul(shutter, k * (0.9 + 0.15 * fbm(u, v, 16, 3, 153)))
        if x0 - 8 <= x <= x1 + 8 and y1 < y <= y1 + 9:
            # The sill, lit from above.
            return mul(band, 1.12 if y < y1 + 4 else 0.7)
        if x0 - 5 <= x <= x1 + 5 and y0 - 9 <= y < y0 - 4:
            # The lintel.
            return mul(band, 0.95)
        if x0 - 4 <= x <= x1 + 4 and y0 - 4 <= y <= y1:
            inside = x0 <= x <= x1 and y0 <= y <= y1 - 1
            mx = abs(x - (x0 + x1) // 2) < 2
            my = abs(y - (y0 + (y1 - y0) // 3)) < 2
            if not inside or mx or my:
                return mul(frame, 0.92 + 0.1 * fbm(u, v, 32, 2, 155))
            # Glass: the sky in it, darker downwards, a curtain's edge
            # and a streak of light across.
            t = (y - y0) / (y1 - y0)
            c = mix((92, 122, 150), (34, 44, 58), t)
            if (x - x0) + (y - y0) * 0.6 > 60 and (x - x0) + (y - y0) * 0.6 < 74:
                c = mix(c, (190, 210, 226), 0.35)
            if x - x0 < 12 or x1 - x < 12:
                c = mix(c, (214, 206, 190), 0.55 * (1 - t * 0.5))
            if x - x0 < 3 or y - y0 < 3:
                c = mul(c, 0.6)
            return c
        # The wall is darker under the sill, where rain has run.
        if x0 <= x <= x1 and y1 + 9 < y < y1 + 40:
            c = mul(c, 0.94)
        return c
    return f


house_plaster = house(plaster, (236, 232, 222), (74, 110, 96), (196, 186, 168))
house_brick = house(brick, (232, 228, 220), None, (188, 180, 166))


# ---- the village: grass, branches, hay, rock --------------------------------

def grass(u, v, x, y):
    # Short grass, its blades in tufts of greens and yellows, a little
    # earth between, and clover in patches.
    n = fbm(u, v, 8, 5, 161)
    patch = fbm(u, v, 4, 3, 163)
    c = mix((76, 112, 46), (110, 138, 58), n)
    c = mix(c, (128, 132, 70), max(0.0, patch - 0.58) * 1.8)
    blade = rnd(x, y, 165)
    if blade > 0.9:
        c = mul(c, 1.22)
    elif blade < 0.1:
        c = mul(c, 0.72)
    earth = fbm(u, v, 16, 3, 167)
    if earth > 0.7:
        c = mix(c, (104, 86, 58), (earth - 0.7) * 2.2)
    clover = fbm(u, v, 32, 2, 169)
    if clover > 0.74 and rnd(x // 3, y // 3, 171) > 0.6:
        c = mix(c, (60, 104, 44), 0.6)
    return c


def leaves(u, v, x, y):
    # Needles of a fir in layers, dark below and lighter at the tips.
    n = fbm(u, v, 8, 4, 181)
    tip = 0.5 + 0.5 * math.sin((u * 24 + 2.4 * fbm(u, v, 4, 2, 183)) * 2 * math.pi)
    c = mix((26, 58, 34), (58, 98, 52), 0.55 * n + 0.45 * tip)
    if rnd(x, y, 185) > 0.93:
        c = mul(c, 1.3)
    shade = fbm(u, v, 4, 3, 187)
    if shade > 0.62:
        c = mul(c, 1 - (shade - 0.62) * 1.2)
    return c


def hay(u, v, x, y):
    # A bale: straw along u, a lighter and a darker tone, the twine twice
    # across.
    straw = 0.5 + 0.5 * math.sin((v * 160 + 6 * fbm(u * 0.2, v, 8, 3, 191)) * math.pi)
    n = fbm(u, v, 16, 3, 193)
    c = mix((176, 148, 84), (214, 186, 112), 0.6 * straw + 0.4 * n)
    if rnd(x, y, 195) > 0.96:
        c = mul(c, 0.78)
    for tx in (64, 192):
        if abs(x - tx) < 3:
            c = mul((96, 74, 46), 0.9 + 0.2 * fbm(u, v, 32, 2, 197))
    return c


def rock(u, v, x, y):
    # Grey granite, cracked in plates, lichen in places.
    n = fbm(u, v, 8, 5, 201)
    c = mul((132, 130, 124), 0.74 + 0.4 * n)
    grain = rnd(x, y, 203)
    if grain > 0.9:
        c = mul(c, 1.18)
    elif grain < 0.08:
        c = mul(c, 0.8)
    cr = fbm(u, v, 4, 3, 205)
    if abs(cr - 0.5) < 0.008:
        c = mul(c, 0.5)
    lichen = fbm(u, v, 8, 4, 207)
    if lichen > 0.68:
        c = mix(c, (150, 156, 96), min(1.0, (lichen - 0.68) * 3))
    return c


IMAGES = [
    ("asphalt.png", asphalt),
    ("cobble.png", cobble),
    ("sand.png", sand),
    ("concrete.png", concrete),
    ("brick.png", brick),
    ("crate.png", crate),
    ("container.png", container),
    ("sandstone.png", sandstone),
    ("plaster.png", plaster),
    ("roof.png", roof),
    ("metal.png", metal),
    ("sky.png", sky),
    ("cloth.png", cloth),
    ("wood.png", wood),
    ("paving.png", paving),
    ("house_plaster.png", house_plaster),
    ("house_brick.png", house_brick),
    ("grass.png", grass),
    ("leaves.png", leaves),
    ("hay.png", hay),
    ("rock.png", rock),
]

if __name__ == "__main__":
    for name, f in IMAGES:
        image(name, f)
