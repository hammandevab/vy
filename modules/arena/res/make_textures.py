#!/usr/bin/env python3
"""Arena's textures, drawn by numbers: every image here comes from this
script, the same bytes every run.

    python3 modules/arena/res/make_textures.py [name ...]

writes the PNG files beside it (all of them, or those named, as
`brick`). Each tiles: its right edge meets its left and its bottom its
top. Nothing is taken from anywhere else.

The images are 512 by 512. Most have a height as well as a colour: mortar
lies deeper than brick, a plank's edge catches the light, a stone is
round. Those carry the height in their alpha, which the client lights the
surface by in ABI 1.6 (`RELIEF`, SPEC-I.3.6); the colour keeps a little of
it, lit from the upper left (`relief`), for the light from the sky alone.
"""
import math
import struct
import sys
import zlib
from multiprocessing import Pool
from pathlib import Path

N = 512
# The images were 256 across, and the shapes in them are measured so:
# a brick 64 by 32 of those. `S` turns those measures into pixels.
S = N / 256
HERE = Path(__file__).resolve().parent


def png(path, w, h, rows, alpha=False):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)
    def chunk(kind, data):
        c = kind + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)
    head = struct.pack(">IIBBBBB", w, h, 8, 6 if alpha else 2, 0, 0, 0)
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


_lattice = {}


def lattice(period, seed):
    """The values at the points of a grid of `period` cells, made once."""
    t = _lattice.get((period, seed))
    if t is None:
        t = [[rnd(i, j, seed) for i in range(period)] for j in range(period)]
        _lattice[(period, seed)] = t
    return t


def vnoise(x, y, period, seed):
    """Value noise on a grid of `period` cells, tiling every `period`."""
    t = lattice(period, seed)
    xi, yi = math.floor(x), math.floor(y)
    fx, fy = x - xi, y - yi
    fx = fx * fx * (3 - 2 * fx)
    fy = fy * fy * (3 - 2 * fy)
    xi %= period
    yi %= period
    x1, y1 = (xi + 1) % period, (yi + 1) % period
    a, b = t[yi][xi], t[yi][x1]
    c, d = t[y1][xi], t[y1][x1]
    return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy


def lattice2(pu, pv, seed):
    """As `lattice`, `pu` cells across and `pv` down."""
    t = _lattice.get((pu, pv, seed))
    if t is None:
        t = [[rnd(i, j, seed) for i in range(pu)] for j in range(pv)]
        _lattice[(pu, pv, seed)] = t
    return t


def vnoise2(x, y, pu, pv, seed):
    """Value noise tiling every `pu` across and every `pv` down."""
    t = lattice2(pu, pv, seed)
    xi, yi = math.floor(x), math.floor(y)
    fx, fy = x - xi, y - yi
    fx = fx * fx * (3 - 2 * fx)
    fy = fy * fy * (3 - 2 * fy)
    xi %= pu
    yi %= pv
    x1, y1 = (xi + 1) % pu, (yi + 1) % pv
    a, b = t[yi][xi], t[yi][x1]
    c, d = t[y1][xi], t[y1][x1]
    return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy


def fbm2(u, v, bu, bv, octaves, seed):
    """As `fbm`, stretched: `bu` cells across and `bv` down for the first
    octave. Noise stretched by scaling `u` or `v` would not tile: the
    cells across must be whole."""
    s, amp, tot = 0.0, 1.0, 0.0
    pu, pv = bu, bv
    for o in range(octaves):
        s += amp * vnoise2(u * pu, v * pv, pu, pv, seed + o * 101)
        tot += amp
        amp *= 0.5
        pu *= 2
        pv *= 2
    return s / tot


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


def ridge(u, v, base, octaves, seed):
    """Noise with sharp creases where `fbm` crosses its middle: cracks and
    veins at its low values."""
    return abs(fbm(u, v, base, octaves, seed) - 0.5) * 2


def cells(u, v, n, seed):
    """Stones on a grid of `n` cells, each at a shaken point: the nearest
    two distances and which cell is nearest (tiling)."""
    px, py = u * n, v * n
    fx, fy = math.floor(px), math.floor(py)
    best, second, who = 9.0, 9.0, (0, 0)
    for j in (-1, 0, 1):
        for i in (-1, 0, 1):
            cx, cy = fx + i, fy + j
            k = (cx % n, cy % n)
            jx = 0.15 + 0.7 * rnd(k[0], k[1], seed)
            jy = 0.15 + 0.7 * rnd(k[0], k[1], seed + 1)
            d = math.hypot(px - (cx + jx), py - (cy + jy))
            if d < best:
                best, second, who = d, best, k
            elif d < second:
                second = d
    return best, second, who


def clamp(c):
    return max(0, min(255, int(round(c))))


def mul(c, k):
    return (c[0] * k, c[1] * k, c[2] * k)


def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def smoothstep(a, b, x):
    t = max(0.0, min(1.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


D = 1.0 / N


# How much of the light from the upper left the colour keeps: the client
# lights the height itself (SPEC-I.3.6), from where the light comes.
BAKED = 0.4

# The height of the pixel last made, for its alpha (`rows_of`).
_height = [None]


def relief(height, u, v, k):
    """How a surface of `height` (0..1 over the image) at `u, v` is lit from
    the upper left, as a factor about 1: `k` how much its slopes tell. The
    height is kept for the pixel's alpha."""
    h = height(u, v)
    hx = height((u - D) % 1.0, v)
    hy = height(u, (v - D) % 1.0)
    _height[0] = h
    return h, 1.0 + BAKED * k * ((h - hx) + (h - hy)) * N / 256


# ---- floors -----------------------------------------------------------------

def asphalt(u, v, x, y):
    n = fbm(u, v, 8, 6, 1)
    big = fbm(u, v, 2, 3, 3)
    c = mul((72, 74, 78), 0.74 + 0.34 * n + 0.14 * (big - 0.5))
    # The stones in it: small, some lighter, some darker.
    g = rnd(x, y, 7)
    if g > 0.975:
        c = mul(c, 1.3 + 0.2 * rnd(x, y, 8))
    elif g < 0.03:
        c = mul(c, 0.66)
    grit = fbm(u, v, 128, 1, 5)
    c = mul(c, 0.92 + 0.16 * grit)
    # Cracks, dark, with their edges a little sunk.
    cr = ridge(u, v, 3, 4, 9)
    _height[0] = 0.55 + 0.25 * grit + 0.2 * n
    if cr < 0.016:
        c = mul(c, 0.5 + 0.4 * cr / 0.016)
        _height[0] = 0.1 + 0.4 * cr / 0.016
    elif cr < 0.04:
        c = mul(c, 0.94)
        _height[0] -= 0.1
    fine = ridge(u, v, 8, 3, 10)
    if fine < 0.01 and fbm(u, v, 4, 2, 12) > 0.55:
        c = mul(c, 0.75)
    # Patches laid later, a little darker and smoother.
    p = fbm(u, v, 3, 2, 11)
    if p > 0.66:
        c = mul(c, 0.86 + 0.06 * n)
    # Oil, and old paint, worn.
    oil = fbm(u, v, 6, 3, 13)
    if oil > 0.7:
        c = mul(c, 1 - (oil - 0.7) * 1.4)
    w = fbm(u, v, 16, 3, 4)
    if w > 0.74:
        c = mix(c, (100, 102, 104), 0.35)
    return c


def cobble(u, v, x, y):
    def stone(u, v):
        d1, d2, who = cells(u, v, 8, 3)
        edge = d2 - d1
        return min(1.0, edge / 0.16) ** 0.6 * (0.9 + 0.1 * fbm(u, v, 32, 2, 19)), who, edge
    def height(u, v):
        return stone(u, v)[0]
    h, light = relief(height, u, v, 2.2)
    _, who, edge = stone(u, v)
    tone = 0.74 + 0.36 * rnd(who[0], who[1], 11)
    base = mix((132, 120, 104), (152, 148, 142), rnd(who[0], who[1], 13))
    if rnd(who[0], who[1], 15) > 0.85:
        base = mix(base, (110, 98, 86), 0.6)
    c = mul(base, tone * (0.84 + 0.24 * fbm(u, v, 16, 4, 2)))
    c = mul(c, light)
    if edge < 0.07:
        joint = mix((48, 46, 40), (62, 72, 44), max(0.0, fbm(u, v, 16, 2, 17) - 0.5) * 2)
        c = mix(c, joint, (1 - edge / 0.07) ** 1.5)
    return c


def sand(u, v, x, y):
    n = fbm(u, v, 8, 6, 21)
    warp = fbm(u, v, 4, 2, 23)
    def height(u, v):
        return 0.5 + 0.5 * math.sin((u * 6 + 0.35 * fbm(u, v, 4, 2, 23)) * 2 * math.pi * 4 + v * 2 * math.pi * 2)
    h, light = relief(height, u, v, 0.18)
    c = mul((206, 174, 124), (0.8 + 0.22 * n) * light)
    big = fbm(u, v, 2, 3, 25)
    c = mul(c, 0.94 + 0.12 * big)
    g = rnd(x, y, 29)
    if g > 0.988:
        c = mul(c, 0.7)
    elif g < 0.01:
        c = mul(c, 1.15)
    # Pebbles.
    d1, d2, who = cells(u, v, 24, 27)
    if d1 < 0.12 and rnd(who[0], who[1], 31) > 0.82:
        c = mix(c, mul((150, 138, 120), 0.9 + 0.3 * rnd(who[0], who[1], 33)), smoothstep(0.12, 0.06, d1))
    return c


# ---- walls ------------------------------------------------------------------

def concrete(u, v, x, y):
    X, Y = x / S, y / S
    n = fbm(u, v, 8, 6, 31)
    c = mul((156, 155, 150), 0.8 + 0.3 * n)
    # Each pour a little unlike the next.
    panel = (int(X // 128), int(Y // 128))
    c = mul(c, 0.94 + 0.1 * rnd(panel[0], panel[1], 39))
    # Water run down it.
    streak = fbm2(u, v, 24, 2, 3, 37)
    c = mul(c, 1 - max(0.0, streak - 0.55) * 0.5)
    stain = fbm(u, v, 4, 3, 33)
    if stain > 0.6:
        c = mul(c, 1 - (stain - 0.6) * 0.6)
    # Pores, small and dark.
    _height[0] = 0.7 + 0.2 * n
    if rnd(x, y, 35) > 0.993:
        c = mul(c, 0.6)
        _height[0] = 0.4
    # The lines of the formwork, sunk, and its tie holes.
    gx, gy = X % 128, Y % 128
    line = min(gx, 128 - gx, gy, 128 - gy)
    if line < 1.2:
        c = mul(c, 0.72)
        _height[0] = 0.25
    elif line < 2.2:
        c = mul(c, 1.08 if (gx < 64) == (gy < 64) else 0.92)
        _height[0] = 0.5
    for hx, hy in ((32, 32), (96, 32), (32, 96), (96, 96)):
        d = math.hypot(gx - hx, gy - hy)
        if d < 3.6:
            c = mul(c, 0.45 + 0.1 * d)
            _height[0] = 0.1 + 0.15 * d
        elif d < 5:
            c = mul(c, 1.06 if gx + gy < hx + hy else 0.94)
    return c


def brick(u, v, x, y):
    X, Y = x / S, y / S
    bw, bh, mortar = 64, 32, 3
    def where(X, Y):
        row = int(Y // bh)
        off = (bw // 2) if row % 2 else 0
        bx = (X + off) % 256
        return row, int(bx // bw), bx % bw, Y % bh
    def height(u, v):
        _, _, inx, iny = where(u * 256, v * 256)
        e = min(inx, iny, bw - inx, bh - iny)
        return smoothstep(mortar * 0.6, mortar + 2.4, e) * (0.85 + 0.15 * fbm(u, v, 32, 3, 49))
    h, light = relief(height, u, v, 1.6)
    row, col, inx, iny = where(X, Y)
    tone = 0.78 + 0.32 * rnd(col, row, 41)
    base = mix((146, 64, 44), (172, 94, 64), rnd(col, row, 43))
    if rnd(col, row, 44) > 0.88:
        base = mix(base, (98, 50, 38), 0.6)
    if rnd(col, row, 46) > 0.92:
        base = mix(base, (186, 120, 84), 0.5)
    c = mul(base, tone * (0.84 + 0.26 * fbm(u, v, 16, 5, 45)))
    if h < 0.35:
        m = mul((182, 176, 164), 0.82 + 0.22 * fbm(u, v, 32, 3, 47))
        c = mix(m, c, h / 0.35)
    c = mul(c, light)
    soot = fbm(u, v, 4, 3, 48)
    if soot > 0.62:
        c = mul(c, 1 - (soot - 0.62) * 0.5)
    return c


def crate(u, v, x, y):
    X, Y = x / S, y / S
    frame = 26
    def height(u, v):
        X, Y = u * 256, v * 256
        e = min(X, 256 - X, Y, 256 - Y)
        if e < frame:
            return 1.0 - 0.3 * smoothstep(frame - 2, frame, e) if e > 1.5 else 0.6
        if abs(X - Y) < frame * 0.7:
            return 0.9
        if (Y - frame) % 41 < 1.6:
            return 0.2
        return 0.55
    h, light = relief(height, u, v, 0.9)
    grain = 0.5 + 0.5 * math.sin((u * 40 + 3 * fbm(u, v, 4, 3, 51)) * math.pi)
    fine = 0.5 + 0.5 * math.sin((u * 160 + 6 * fbm(u, v, 8, 3, 53)) * math.pi)
    base = mix((150, 108, 64), (176, 132, 82), fbm(u, v, 4, 3, 55))
    c = mul(base, 0.76 + 0.16 * grain + 0.08 * fine)
    in_frame = min(X, 255 - X, Y, 255 - Y) < frame
    diag = abs(X - Y) < frame * 0.7
    if in_frame or diag:
        c = mul((128, 90, 52), 0.78 + 0.2 * grain + 0.08 * fine)
    c = mul(c, light)
    # Nails at the corners of the frame, and a stencilled mark.
    for nx, ny in ((13, 13), (243, 13), (13, 243), (243, 243)):
        d = math.hypot(X - nx, Y - ny)
        if d < 3:
            c = mix((58, 56, 54), (120, 118, 112), max(0.0, 1 - d / 2))
    return c


def container(u, v, x, y):
    def height(u, v):
        return 0.5 + 0.5 * math.sin(u * 2 * math.pi * 8)
    h, light = relief(height, u, v, 0.55)
    c = mul((198, 198, 198), (0.86 + 0.1 * h) * light * (0.9 + 0.14 * fbm(u, v, 8, 5, 61)))
    # Paint worn off at the ribs' edges, rust come through.
    rust = fbm(u, v, 6, 5, 63)
    edge = abs(math.cos(u * 2 * math.pi * 8))
    rr = rust + 0.15 * (1 - edge)
    if rr > 0.64:
        c = mix(c, mul((122, 70, 40), 0.8 + 0.4 * fbm(u, v, 32, 2, 67)), min(1, (rr - 0.64) * 4))
    # Rust run down from it.
    streak = fbm2(u, v, 32, 3, 2, 65)
    if streak > 0.68:
        c = mix(c, (130, 88, 60), (streak - 0.68) * 1.6)
    # Dents.
    dent = fbm(u, v, 3, 2, 69)
    if dent > 0.7:
        c = mul(c, 1 - (dent - 0.7) * 0.4)
    return c


def sandstone(u, v, x, y):
    X, Y = x / S, y / S
    bh = 64
    def where(X, Y):
        row = int(Y // bh)
        off = 64 if row % 2 else 0
        bx = (X + off) % 256
        return row, int(bx // 128), bx % 128, Y % bh
    def height(u, v):
        _, _, inx, iny = where(u * 256, v * 256)
        e = min(inx, iny, 128 - inx, bh - iny)
        wear = fbm(u, v, 16, 3, 77)
        return smoothstep(1.5, 5 + 4 * wear, e) * (0.8 + 0.2 * fbm(u, v, 32, 3, 79))
    h, light = relief(height, u, v, 1.3)
    row, col, _, _ = where(X, Y)
    tone = 0.84 + 0.26 * rnd(col, row, 71)
    c = mul((198, 166, 118), tone * (0.8 + 0.3 * fbm(u, v, 8, 6, 73)))
    # Layers in the stone.
    band = 0.5 + 0.5 * math.sin((v * 24 + 2 * fbm(u, v, 4, 2, 81)) * math.pi)
    c = mul(c, 0.95 + 0.07 * band)
    if h < 0.3:
        c = mix(mul(c, 0.6), c, h / 0.3)
    c = mul(c, light)
    hole = fbm(u, v, 16, 4, 75)
    if hole > 0.74:
        c = mul(c, 0.76)
    return c


def plaster(u, v, x, y):
    def height(u, v):
        return fbm(u, v, 32, 3, 87)
    h, light = relief(height, u, v, 0.8)
    n = fbm(u, v, 8, 6, 81)
    c = mul((222, 210, 188), (0.86 + 0.18 * n) * light)
    d = fbm(u, v, 4, 3, 83)
    if d > 0.64:
        c = mix(c, (172, 156, 132), (d - 0.64) * 2)
    cr = ridge(u, v, 6, 4, 85)
    if cr < 0.01 and fbm(u, v, 3, 2, 86) > 0.52:
        c = mul(c, 0.7 + 0.25 * cr / 0.01)
    return c


def roof(u, v, x, y):
    X = x / S
    def height(u, v):
        s = (u * 256) % 32
        return smoothstep(0, 5, s) * (1 - smoothstep(27, 32, s) * 0.5)
    h, light = relief(height, u, v, 0.7)
    c = mul((92, 96, 104), light * (0.85 + 0.25 * fbm(u, v, 8, 5, 91)))
    if fbm(u, v, 4, 3, 93) > 0.66:
        c = mix(c, (112, 82, 60), 0.35)
    # Moss and dirt in the lows.
    if h < 0.3:
        c = mix(c, (70, 78, 56), 0.3 * (1 - h / 0.3) * fbm(u, v, 16, 2, 95))
    return c


def metal(u, v, x, y):
    brushed = fbm2(u, v, 6, 64, 3, 101)
    c = mul((168, 172, 178), 0.8 + 0.26 * brushed)
    s = abs(fbm2(u, v, 2, 8, 3, 105) - 0.5) * 2
    if s < 0.006:
        c = mul(c, 1.08)
    if rnd(x, y, 103) > 0.996:
        c = mul(c, 0.6)
    d = fbm(u, v, 4, 3, 107)
    if d > 0.68:
        c = mul(c, 1 - (d - 0.68) * 0.6)
    return c


def hazard(u, v, x, y):
    """Yellow and black stripes painted on steel (Arena 28), worn at their
    edges and scratched, the steel showing through."""
    t = ((u + v) * 8) % 1.0
    yellow = (226, 180, 32)
    black = (34, 32, 30)
    c = yellow if t < 0.5 else black
    # The paint worn: where it is, the steel under it.
    wear = fbm(u, v, 8, 4, 141)
    edge = min(abs(t - 0.5), t, 1 - t) * 2
    if wear + 0.25 * (1 - min(1, edge * 6)) > 0.74:
        c = mix(c, mul((150, 150, 152), 0.8 + 0.3 * fbm(u, v, 32, 2, 143)), 0.7)
    s = abs(fbm2(u, v, 3, 24, 3, 145) - 0.5) * 2
    if s < 0.01:
        c = mul(c, 1.25)
    return mul(c, 0.86 + 0.2 * fbm(u, v, 16, 3, 147))


def cladding(u, v, x, y):
    """Steel sheet on a factory's wall (Arena 28): trapezoid ribs, sixteen
    across, painted a pale grey-green; a seam between two sheets, a row of
    bolts at it, grime gathered low and run down from the bolts."""
    def height(u, v):
        a = (u * 16) % 1.0
        # A flat top, sloping sides, a flat valley.
        if a < 0.3:
            return 1.0
        if a < 0.4:
            return 1.0 - (a - 0.3) * 10
        if a < 0.9:
            return 0.0
        return (a - 0.9) * 10
    h, light = relief(height, u, v, 0.5)
    c = mul((174, 186, 178), (0.8 + 0.16 * h) * light * (0.92 + 0.1 * fbm(u, v, 8, 4, 161)))
    seam = abs(v - 0.5) < 0.006
    if seam:
        c = mul(c, 0.7)
    if abs(v - 0.5) < 0.02 and (u * 16) % 1.0 < 0.3 and abs(((u * 32) % 1.0) - 0.3) < 0.05:
        c = mul(c, 0.6)
    grime = (1 - v) ** 3 * 0.5 + 0.25 * fbm2(u, v, 16, 2, 3, 163)
    if grime > 0.3:
        c = mix(c, (70, 66, 58), min(0.5, (grime - 0.3) * 1.2))
    return c


def goods(u, v, x, y):
    """Goods on a rack (Arena 28): cardboard boxes, four across and four
    down, each its own shade, a strip of tape across its top and a white
    label on its side."""
    i, j = int(u * 4), int(v * 4)
    a, b = (u * 4) % 1.0, (v * 4) % 1.0
    tone = 0.85 + 0.25 * rnd(i, j, 171)
    c = mul((176, 132, 84), tone * (0.9 + 0.12 * fbm(u, v, 32, 3, 173)))
    if a < 0.02 or a > 0.98 or b < 0.02 or b > 0.98:
        c = mul(c, 0.55)
    elif abs(b - 0.5) < 0.05:
        c = mix(c, (196, 172, 120), 0.7)
    elif 0.62 < b < 0.82 and 0.15 < a < 0.5 and rnd(i, j, 175) > 0.35:
        c = (226, 224, 216) if abs(((b - 0.62) * 40) % 1.0 - 0.5) > 0.2 else (90, 90, 96)
    return c


def grating(u, v, x, y):
    """A floor of steel bars on edge (Arena 28): sixteen bars across the
    image, a cross bar every quarter, dark between them; the bars high,
    the gaps low."""
    def height(u, v):
        a = (u * 16) % 1.0
        b = (v * 4) % 1.0
        bar = 1.0 if a < 0.22 else 0.0
        cross = 1.0 if b < 0.06 else 0.0
        return max(bar, 0.85 * cross)
    h, light = relief(height, u, v, 0.8)
    if h > 0.5:
        c = mul((150, 152, 156), (0.8 + 0.3 * fbm2(u, v, 4, 32, 3, 151)) * light)
    else:
        c = mul((26, 26, 28), 0.8 + 0.3 * fbm(u, v, 16, 2, 153))
    d = fbm(u, v, 4, 3, 155)
    if d > 0.66:
        c = mix(c, (92, 62, 40), (d - 0.66) * 1.2)
    return c


# ---- the sky, cloth -----------------------------------------------------------

def sky(u, v, x, y):
    # v: 0 at the top of the dome, 1 at the horizon. Blue, lighter down to
    # the haze; the page's tint makes each sky its own.
    zen, mid, hor = (52, 100, 182), (104, 154, 218), (204, 222, 238)
    t = v ** 1.35
    c = mix(zen, mid, min(1.0, t * 1.6)) if t < 0.625 else mix(mid, hor, (t - 0.625) / 0.375)
    # Heaps of cloud, low in the sky, lit from above and grey below.
    layer = smoothstep(0.25, 0.55, v) * (1 - smoothstep(0.9, 1.0, v))
    w = v * 2.2
    n = fbm(u, w, 4, 6, 311)
    d = smoothstep(0.55, 0.72, n) * layer
    if d > 0:
        up = fbm(u, w - 0.03, 4, 6, 311)
        lit = max(0.0, min(1.0, 0.5 + (n - up) * 9))
        cloud = mix((176, 184, 202), (255, 254, 250), lit)
        c = mix(c, cloud, min(1.0, d * 1.1))
    # Streaks of high cloud.
    high = 1 - smoothstep(0.15, 0.5, v)
    s = fbm(u, v * 0.35, 3, 5, 313)
    c = mix(c, (236, 242, 250), smoothstep(0.6, 0.78, s) * high * 0.55)
    return c


def cloth(u, v, x, y):
    # Pale: the clothes have their own colours, and this is their weave,
    # their folds and their seams.
    weave = 0.95 + 0.05 * ((x // 2 + y // 2) % 2)
    thread = 0.97 + 0.06 * fbm2(u, v, 32, 128, 1, 123)
    fold = 0.88 + 0.16 * fbm(u, v, 8, 4, 121)
    c = mul((250, 250, 250), weave * thread * fold)
    Y = y / S
    if Y % 64 < 1.6:
        c = mul(c, 0.82)
    elif Y % 64 < 2.6:
        c = mul(c, 1.04)
    return c


# ---- wood, paving, the walls of houses ---------------------------------------

def wood(u, v, x, y):
    # Planks along u, eight to the image, their ends staggered.
    X, Y = x / S, y / S
    ph = 32
    def where(X, Y):
        row = int(Y // ph)
        off = (row * 97) % 256
        bx = (X + off) % 256
        return row, int(bx // 128), bx % 128, Y % ph
    def height(u, v):
        _, _, bx, by = where(u * 256, v * 256)
        e = min(bx, 128 - bx, by, ph - by)
        return smoothstep(0.6, 2.6, e)
    h, light = relief(height, u, v, 1.1)
    row, plank, bx, by = where(X, Y)
    tone = 0.8 + 0.28 * rnd(plank, row, 131)
    rings = v * 96 + 5 * fbm2(u, v, 4, 16, 3, 133) + row * 1.7
    grain = 0.5 + 0.5 * math.sin(rings * math.pi)
    fine = 0.5 + 0.5 * math.sin((v * 480 + 8 * fbm2(u, v, 8, 32, 2, 139)) * math.pi)
    base = mix((148, 106, 64), (174, 132, 86), rnd(plank, row, 135))
    c = mul(base, tone * (0.8 + 0.16 * grain + 0.06 * fine))
    knot = fbm(u, v, 8, 3, 137)
    if knot > 0.78:
        c = mul(c, 0.7 - (knot - 0.78) * 1.5)
    if h < 0.5:
        c = mul(c, 0.4 + 0.6 * h / 0.5)
    c = mul(c, light)
    # A nail at each end of a plank.
    for nx in (8, 120):
        d = math.hypot(bx - nx, by - 16)
        if d < 2.2:
            c = mix((66, 60, 54), (130, 124, 116), max(0.0, 1 - d / 1.4))
    return c


def paving(u, v, x, y):
    # Slabs, four by four, a little unlike each other, worn at the joints.
    X, Y = x / S, y / S
    cell = 64
    def height(u, v):
        X, Y = u * 256, v * 256
        inx, iny = X % cell, Y % cell
        e = min(inx, iny, cell - inx, cell - iny)
        return smoothstep(1.2, 4.5, e) * (0.9 + 0.1 * fbm(u, v, 32, 2, 151))
    h, light = relief(height, u, v, 1.2)
    cx, cy = int(X // cell), int(Y // cell)
    tone = 0.84 + 0.22 * rnd(cx, cy, 141)
    base = mix((164, 156, 142), (138, 138, 136), rnd(cx, cy, 143))
    c = mul(base, tone * (0.86 + 0.22 * fbm(u, v, 16, 5, 145)))
    if h < 0.4:
        joint = mix((82, 78, 72), (70, 84, 54), max(0.0, fbm(u, v, 16, 2, 153) - 0.55) * 2.5)
        c = mix(joint, c, h / 0.4)
    c = mul(c, light)
    if fbm(u, v, 8, 3, 149) > 0.7:
        c = mul(c, 0.88)
    cr = ridge(u, v, 4, 4, 155)
    if cr < 0.008 and fbm(u, v, 4, 2, 157) > 0.5:
        c = mul(c, 0.72)
    return c


def house(wall, frame, shutter, band):
    """The wall of a house, a storey of three metres to the image: `wall`
    with a window in the middle, a sill under it and a band at its foot."""
    def f(u, v, x, y):
        X, Y = x / S, y / S
        c = wall(u, v, x, y)
        # The window: 1.1 m wide, from 1.0 to 2.4 m over the floor.
        x0, x1, y0, y1 = 81, 175, 51, 171
        if Y >= 256 - 9:
            # The band between the storeys, its top lit.
            k = 1.1 if Y < 256 - 7.5 else (1.0 if Y < 256 - 6 else 0.78)
            _height[0] = 1.0 if Y < 256 - 6 else 0.8
            return mul(band, k * (0.9 + 0.15 * fbm(u, v, 16, 3, 151)))
        if shutter and y0 - 2 <= Y <= y1 + 2 and (x0 - 27 <= X < x0 - 4 or x1 + 4 < X <= x1 + 27):
            # Shutters, open against the wall: slats, and a frame.
            sx = X - (x0 - 27) if X < x0 else X - (x1 + 5)
            slat = (Y - y0) % 5
            k = 0.78 + 0.26 * smoothstep(0.5, 2.5, slat) - 0.1 * smoothstep(3.5, 5, slat)
            _height[0] = 0.75 + 0.2 * smoothstep(0.5, 2.5, slat)
            if sx < 2 or sx > 20 or Y < y0 or Y > y1:
                k = 0.72 if sx < 1 or sx > 21 or Y < y0 - 1 or Y > y1 + 1 else 0.9
                _height[0] = 0.95
            return mul(shutter, k * (0.9 + 0.15 * fbm(u, v, 16, 3, 153)))
        if x0 - 8 <= X <= x1 + 8 and y1 < Y <= y1 + 9:
            # The sill, lit from above, its shadow under it.
            _height[0] = 1.0 if Y < y1 + 6 else 0.75
            return mul(band, 1.14 if Y < y1 + 3 else (1.0 if Y < y1 + 6 else 0.7))
        if x0 - 5 <= X <= x1 + 5 and y0 - 9 <= Y < y0 - 4:
            # The lintel.
            _height[0] = 0.9
            return mul(band, 0.96 if Y > y0 - 8 else 1.06)
        if x0 - 4 <= X <= x1 + 4 and y0 - 4 <= Y <= y1:
            inside = x0 <= X <= x1 and y0 <= Y <= y1 - 1
            mx = abs(X - (x0 + x1) / 2) < 2
            my = abs(Y - (y0 + (y1 - y0) / 3)) < 2
            if not inside or mx or my:
                _height[0] = 0.8
                k = 0.92 + 0.1 * fbm(u, v, 32, 2, 155)
                # The frame's edge towards the glass in shade.
                if inside and (abs(X - (x0 + x1) / 2) > 1.2 and abs(Y - (y0 + (y1 - y0) / 3)) > 1.2):
                    k *= 0.85
                return mul(frame, k)
            # Glass: the sky in it, darker downwards, a curtain's edge
            # and a streak of light across.
            t = (Y - y0) / (y1 - y0)
            _height[0] = 0.15
            c = mix((98, 128, 156), (32, 42, 56), t ** 0.8)
            sx = (X - x0) + (Y - y0) * 0.6
            if 60 < sx < 74:
                c = mix(c, (196, 214, 230), 0.4 * smoothstep(60, 63, sx) * (1 - smoothstep(71, 74, sx)))
            if X - x0 < 12 or x1 - X < 12:
                fold = 0.85 + 0.15 * math.sin(X * 1.3)
                c = mix(c, mul((214, 206, 190), fold), 0.6 * (1 - t * 0.5))
            if X - x0 < 3 or Y - y0 < 3:
                c = mul(c, 0.55)
            return c
        # The wall is darker under the sill, where rain has run.
        if x0 <= X <= x1 and y1 + 9 < Y < y1 + 50:
            c = mul(c, 0.92 + 0.08 * (Y - y1 - 9) / 41)
        return c
    return f


house_plaster = house(plaster, (236, 232, 222), (74, 110, 96), (196, 186, 168))
house_brick = house(brick, (232, 228, 220), None, (188, 180, 166))


# ---- the village: grass, branches, hay, rock --------------------------------

def grass(u, v, x, y):
    # Short grass, its blades in tufts of greens and yellows, a little
    # earth between, and clover in patches.
    n = fbm(u, v, 8, 6, 161)
    patch = fbm(u, v, 4, 3, 163)
    big = fbm(u, v, 2, 2, 173)
    c = mix((70, 106, 42), (112, 140, 60), n)
    c = mix(c, (132, 134, 72), max(0.0, patch - 0.56) * 1.8)
    c = mul(c, 0.92 + 0.16 * big)
    # Blades: short strokes, lighter at their tips.
    b = fbm(u * 4, v, 64, 2, 175)
    blade = rnd(x // 1, y // 3, 165)
    _height[0] = 0.35 + 0.3 * n + 0.15 * b
    if blade > 0.86:
        c = mul(c, 1.18 + 0.12 * b)
        _height[0] += 0.2
    elif blade < 0.14:
        c = mul(c, 0.7)
        _height[0] -= 0.2
    earth = fbm(u, v, 16, 3, 167)
    if earth > 0.7:
        c = mix(c, (104, 86, 58), (earth - 0.7) * 2.2)
    clover = fbm(u, v, 32, 2, 169)
    if clover > 0.74 and rnd(x // 6, y // 6, 171) > 0.6:
        c = mix(c, (58, 102, 42), 0.6)
    # A flower here and there.
    if rnd(x // 2, y // 2, 177) > 0.9993:
        c = (232, 226, 140) if rnd(x // 2, y // 2, 179) > 0.5 else (236, 236, 236)
    return c


def leaves(u, v, x, y):
    # Needles of a fir in layers, dark below and lighter at the tips.
    n = fbm(u, v, 8, 5, 181)
    tip = 0.5 + 0.5 * math.sin((u * 24 + 2.4 * fbm(u, v, 4, 2, 183)) * 2 * math.pi)
    needle = 0.5 + 0.5 * math.sin((u * 96 + v * 40 + 3 * fbm(u, v, 16, 2, 189)) * 2 * math.pi)
    c = mix((24, 54, 32), (60, 100, 54), 0.5 * n + 0.38 * tip + 0.12 * needle)
    if rnd(x, y, 185) > 0.93:
        c = mul(c, 1.3)
    shade = fbm(u, v, 4, 3, 187)
    if shade > 0.6:
        c = mul(c, 1 - (shade - 0.6) * 1.2)
    return c


def hay(u, v, x, y):
    # A bale: straw along u, a lighter and a darker tone, the twine twice
    # across.
    X = x / S
    straw = 0.5 + 0.5 * math.sin((v * 160 + 6 * fbm2(u, v, 2, 8, 3, 191)) * math.pi)
    fine = 0.5 + 0.5 * math.sin((v * 640 + 10 * fbm2(u, v, 3, 16, 2, 199)) * math.pi)
    n = fbm(u, v, 16, 4, 193)
    c = mix((174, 146, 82), (216, 188, 114), 0.5 * straw + 0.3 * n + 0.2 * fine)
    if rnd(x, y, 195) > 0.96:
        c = mul(c, 0.76)
    for tx in (64, 192):
        d = abs(X - tx)
        if d < 3:
            c = mul((96, 74, 46), (0.9 + 0.2 * fbm(u, v, 32, 2, 197)) * (1.1 - 0.2 * d / 3))
        elif d < 4.5:
            c = mul(c, 0.8)
    return c


def rock(u, v, x, y):
    # Grey granite, cracked in plates, lichen in places.
    def height(u, v):
        return fbm(u, v, 6, 5, 209)
    h, light = relief(height, u, v, 1.4)
    n = fbm(u, v, 8, 6, 201)
    c = mul((134, 132, 126), (0.74 + 0.4 * n) * light)
    grain = rnd(x, y, 203)
    if grain > 0.9:
        c = mul(c, 1.16)
    elif grain < 0.08:
        c = mul(c, 0.8)
    cr = ridge(u, v, 4, 4, 205)
    if cr < 0.012:
        c = mul(c, 0.55 + 0.35 * cr / 0.012)
    lichen = fbm(u, v, 8, 4, 207)
    if lichen > 0.66:
        c = mix(c, (152, 158, 98), min(1.0, (lichen - 0.66) * 3))
    return c


def _leaf(cu, cv, n, s0):
    """The leaf of a field of them, `n` cells across, at `cu, cv` in cells:
    its cell, where across it (-1..1) and along it (-1..1) the point
    lies, or None where no leaf of the field covers it."""
    i0, j0 = int(cu), int(cv)
    for di in (-1, 0, 1):
        for dj in (-1, 0, 1):
            i, j = i0 + di, j0 + dj
            ii, jj = i % n, j % n
            px = i + rnd(ii, jj, s0)
            py = j + rnd(ii, jj, s0 + 1)
            ang = rnd(ii, jj, s0 + 2) * math.pi
            half = 0.6 + 0.4 * rnd(ii, jj, s0 + 3)
            wide = half * (0.36 + 0.14 * rnd(ii, jj, s0 + 4))
            dx, dy = cu - px, cv - py
            a = dx * math.cos(ang) + dy * math.sin(ang)
            b = -dx * math.sin(ang) + dy * math.cos(ang)
            t = a / half
            if abs(t) >= 1:
                continue
            # Broad at its foot, to a point at its tip.
            w = wide * math.sqrt(1 - t * t) * (1.0 - 0.3 * t)
            if abs(b) < w:
                return (ii, jj, b / w, t)
    return None


def jungle(u, v, x, y):
    """The thick of the jungle (Arena 29): broad leaves over one another in
    three layers, large in front, in greens of their own, darker the
    deeper they are; the dark between them, a trunk now and then, lianas
    hanging, and flecks of sun on the leaves in front."""
    depth, c = 0.0, None
    for layer, (n, s0) in enumerate(((5, 301), (8, 311), (13, 321))):
        hit = _leaf(u * n, v * n, n, s0)
        if hit is None:
            continue
        ii, jj, across, along = hit
        d = (2 - layer) + 0.8 * rnd(ii, jj, s0 + 5)
        if c is not None and d <= depth:
            continue
        tone = rnd(ii, jj, s0 + 6)
        green = mix((30, 66, 30), (92, 132, 50), tone)
        if rnd(ii, jj, s0 + 7) > 0.85:
            green = mix(green, (124, 128, 46), 0.5)
        k = 0.42 + 0.22 * d
        if abs(across) < 0.07:
            k *= 1.25
        elif abs(across) > 0.8:
            k *= 0.75
        k *= 0.9 + 0.2 * (0.5 - 0.5 * along)
        depth, c = d, mul(green, k)
    # A trunk behind the front leaves, and lianas before them.
    for (at, seed) in ((0.27, 331), (0.74, 333)):
        wob = 0.012 * math.sin(v * 2 * math.pi * 2 + seed)
        if abs(u - at - wob) < 0.022 and depth < 1.4:
            bark = 0.75 + 0.35 * fbm2(u, v, 64, 4, 3, seed)
            depth, c = 1.4, mul((82, 70, 54), bark)
    for (at, seed) in ((0.12, 341), (0.5, 343), (0.88, 345)):
        wob = 0.02 * math.sin(v * 2 * math.pi * 3 + seed)
        if abs(u - at - wob) < 0.004 and rnd(int(v * 8), seed, seed) > 0.3:
            depth, c = 2.9, (44, 66, 32)
    if c is None:
        c = mul((12, 24, 14), 0.8 + 0.4 * fbm(u, v, 16, 2, 347))
    elif depth > 2.0:
        fleck = fbm(u, v, 8, 3, 349)
        if fleck > 0.62:
            c = mul(c, 1.0 + (fleck - 0.62) * 1.6)
    _height[0] = min(1.0, depth / 3.0)
    return c


def forest(u, v, x, y):
    """The jungle's floor (Arena 29): dark damp earth, fallen leaves over
    it, brown and a few still green, roots across, moss in patches."""
    n = fbm(u, v, 8, 5, 361)
    c = mul((62, 46, 32), 0.8 + 0.4 * n)
    h = 0.2 + 0.2 * n
    moss = fbm(u, v, 4, 4, 363)
    if moss > 0.6:
        c = mix(c, (64, 88, 40), min(0.8, (moss - 0.6) * 3))
        h += 0.1
    root = ridge(u, v, 3, 3, 365)
    if root < 0.02:
        c = mul((86, 66, 46), 0.8 + 0.2 * fbm(u, v, 32, 2, 367))
        h = 0.7 - root * 10
    for (n_, s0) in ((9, 371), (15, 381)):
        hit = _leaf(u * n_, v * n_, n_, s0)
        if hit is None:
            continue
        ii, jj, across, along = hit
        if rnd(ii, jj, s0 + 8) < 0.45:
            continue
        tone = rnd(ii, jj, s0 + 6)
        leaf = mix((74, 50, 30), (118, 84, 46), tone)
        if rnd(ii, jj, s0 + 7) > 0.9:
            leaf = (66, 92, 40)
        k = 0.85 + 0.25 * rnd(ii, jj, s0 + 5)
        if abs(across) < 0.06:
            k *= 0.8
        c = mul(leaf, k)
        h = 0.55 + 0.2 * rnd(ii, jj, s0 + 5)
        break
    _height[0] = min(1.0, h)
    return c


def water(u, v, x, y):
    """A jungle stream's shallow water (Arena 29): green-brown over a dark
    bed, ripples across it, the sky caught on their crests."""
    n = fbm(u, v, 4, 4, 401)
    rip = 0.5 + 0.5 * math.sin((v * 12 + 1.5 * fbm(u, v, 4, 3, 403)) * 2 * math.pi)
    c = mix((30, 52, 44), (58, 88, 72), 0.6 * n + 0.3 * rip)
    crest = fbm(u * 2 % 1.0, v, 16, 3, 405)
    if rip > 0.9 and crest > 0.45:
        c = mix(c, (128, 160, 150), min(0.6, (rip - 0.9) * 6 * (crest - 0.45) * 4))
    return c


def snow(u, v, x, y):
    """Snow (Arena 30): white, blue in its hollows where the wind has laid
    it in drifts, a glitter of crystals here and there."""
    def height(u, v):
        return 0.6 * fbm(u, v, 4, 4, 421) + 0.4 * fbm2(u, v, 8, 3, 3, 423)
    h, light = relief(height, u, v, 0.8)
    c = mix((196, 208, 226), (246, 248, 252), h)
    c = mul(c, light)
    if rnd(x, y, 425) > 0.997:
        c = (255, 255, 255)
    return c


def ice(u, v, x, y):
    """A frozen lake's ice (Arena 30): pale blue-grey, darker where it is
    clear, white cracks across it and bubbles caught in it."""
    n = fbm(u, v, 4, 4, 431)
    c = mix((120, 150, 168), (186, 206, 220), n)
    crack = ridge(u, v, 3, 3, 433)
    if crack < 0.015:
        c = mix(c, (236, 244, 250), 1 - crack / 0.015)
    if rnd(x // 3, y // 3, 435) > 0.995:
        c = mix(c, (230, 238, 246), 0.7)
    _height[0] = 0.5 + 0.1 * n
    return c


def firs(u, v, x, y):
    """A thicket of firs under snow (Arena 30): trees side by side in
    three rows, the nearer larger, each in tiers of branches of its own
    height, ragged with needles and hanging down to their tips, dark green
    streaked along the branches, darker under each tier, snow lying in
    clumps along the tops of the tiers, and the dark of the thicket
    between the trees. The image's top is up."""
    depth, c = 0.0, None
    for layer, (n, s0) in enumerate(((3, 501), (5, 511), (8, 521))):
        for di in (-1, 0, 1):
            i = math.floor(u * n) + di
            k = i % n
            cx = (i + 0.5 + 0.4 * (rnd(k, 0, s0) - 0.5)) / n
            half = 0.78 / n * (0.85 + 0.3 * rnd(k, 1, s0))
            d = abs(u - cx) / half
            if d > 1.0:
                continue
            # A whole number of tiers to the image's height, so that it
            # lies seamless.
            tiers = round(n * (1.3 + 0.6 * rnd(k, 4, s0)))
            vv = v * tiers + rnd(k, 2, s0)
            rag = 0.16 * (fbm(u, v, 48, 2, s0 + 7) - 0.5)
            top = 0.85 * d ** 1.25 + 0.5 * d**6 + rag
            # The tips hang down past the tier's foot over the top of the
            # one below: the tier above is in front where both are.
            foot = 1.0 + 0.55 * d * d - 0.3 * d**6 + rag
            j, t = None, 0.0
            for jj in (math.floor(vv) - 1, math.floor(vv)):
                tt = vv - jj
                if top <= tt <= foot:
                    j, t = jj, tt
                    break
            if j is None:
                continue
            dd = (2 - layer) + 0.6 * rnd(k, j % 97, s0 + 3)
            if c is not None and dd <= depth:
                continue
            under = t - top
            side = 1.0 if u > cx else -1.0
            streak = fbm2(u + side * v, v, 96, 24, 2, s0 + 4)
            green = mix((14, 38, 26), (50, 88, 54), streak)
            shade = (0.62 + 0.2 * (2 - layer)) * (1.08 - 0.5 * min(1.0, under * 1.1))
            green = mul(green, shade)
            clump = smoothstep(0.3, 0.56, fbm(u, v, 14, 3, s0 + 6))
            deep = (0.06 + 0.13 * (1 - d)) * clump
            if under < deep:
                lit = 0.84 + 0.16 * (1 - under / deep)
                cc = mul((228, 236, 248), lit * (0.82 + 0.08 * (2 - layer)))
            else:
                cc = green
            depth, c = dd, cc
    if c is None:
        c = mul((10, 20, 16), 0.8 + 0.4 * fbm(u, v, 16, 2, 531))
    _height[0] = min(1.0, depth / 3.0)
    return c

def granite(u, v, x, y):
    """The archipelago's granite (Arena 31): smooth slabs worn round by
    the ice and the sea, pink and grey in coarse grains, black grains of
    mica between; cracks across them in long lines; lichen in patches,
    grey-green and the orange of the shores."""
    def height(u, v):
        return 0.7 * fbm(u, v, 3, 4, 601) + 0.3 * fbm(u, v, 12, 3, 603)
    h, light = relief(height, u, v, 0.9)
    n = fbm(u, v, 6, 4, 605)
    base = mix((150, 128, 120), (196, 170, 158), n)
    pink = fbm(u, v, 3, 3, 607)
    if pink > 0.55:
        base = mix(base, (204, 150, 132), min(0.5, (pink - 0.55) * 2.0))
    c = mul(base, light)
    # Grains of a few millimetres: felspar pale, quartz grey, mica dark.
    g = fbm(u, v, 96, 2, 609)
    if g > 0.62:
        c = mix(c, (232, 220, 212), min(0.5, (g - 0.62) * 3))
    elif g < 0.38:
        c = mul(c, 0.78 + 0.22 * g / 0.38)
    if rnd(x // 2, y // 2, 610) > 0.975:
        c = mul(c, 0.5)
    # Cracks in long, nearly straight lines where the rock split, ending
    # here and there; whole numbers of them across, so that it tiles.
    for (a, b, c0, seed) in ((1, 2, 0.13, 611), (2, -1, 0.61, 617)):
        wob = 0.03 * (fbm(u, v, 3, 3, seed) - 0.5)
        f = (a * u + b * v + c0 + wob) % 1.0
        d = min(f, 1.0 - f) * N / math.hypot(a, b)
        if d < 1.6 and fbm(u, v, 2, 2, seed + 1) > 0.42:
            k = d / 1.6
            c = mul(c, 0.42 + 0.5 * k)
            _height[0] = h - 0.4 * (1 - k)
    # Weathered darker where water runs and stands.
    wet = fbm(u, v, 4, 3, 619)
    if wet < 0.35:
        c = mul(c, 0.82 + 0.18 * wet / 0.35)
    grey = fbm(u, v, 6, 4, 613)
    if grey > 0.64:
        c = mix(c, (150, 156, 128), min(0.75, (grey - 0.64) * 4))
    orange = fbm(u, v, 10, 3, 615)
    if orange > 0.7:
        c = mix(c, (214, 132, 46), min(0.8, (orange - 0.7) * 5))
    if _height[0] is not None:
        _height[0] = max(0.0, min(1.0, _height[0]))
    return c


def sea(u, v, x, y):
    """The archipelago's sea (Arena 31), the floor: shallow water over a
    bed of sand and stones, green near and blue in its depths, ripples
    across it in two ways, the evening sky caught on their crests."""
    bed = fbm(u, v, 4, 4, 621)
    deep = mix((34, 78, 92), (52, 104, 108), bed)
    weed = fbm(u, v, 6, 4, 623)
    if weed > 0.6:
        deep = mix(deep, (38, 64, 52), min(0.5, (weed - 0.6) * 3))
    r1 = 0.5 + 0.5 * math.sin((v * 14 + 1.8 * fbm(u, v, 4, 3, 627)) * 2 * math.pi)
    r2 = 0.5 + 0.5 * math.sin(((u + v) * 9 + 1.4 * fbm(u, v, 4, 3, 629)) * 2 * math.pi)
    rip = 0.6 * r1 + 0.4 * r2
    c = mix(deep, (70, 124, 134), 0.35 * rip)
    crest = fbm(u, v, 16, 3, 631)
    if rip > 0.86 and crest > 0.5:
        c = mix(c, (214, 196, 178), min(0.55, (rip - 0.86) * 5 * (crest - 0.5) * 4))
    return c


def pines(u, v, x, y):
    """A thicket of the archipelago's pines (Arena 31): slim trunks side by
    side, the orange-brown of a pine's upper bark in plates, and over and
    between them tufts of needles in many small clumps, dark green and
    lighter where the evening sun is on them, the dark of the thicket
    behind. The image's top is up."""
    depth, c = 0.0, None
    # Trunks, two rows of them, slim and straight.
    for layer, (n, s0) in enumerate(((6, 641), (11, 651))):
        i = math.floor(u * n)
        for di in (-1, 0, 1):
            ii = i + di
            k = ii % n
            cx = (ii + 0.5 + 0.6 * (rnd(k, 0, s0) - 0.5)) / n
            wob = 0.006 * math.sin(v * 2 * math.pi * 2 + k)
            half = (0.05 + 0.03 * rnd(k, 1, s0)) / n * (1.4 - 0.4 * layer)
            d = abs(u - cx - wob) / half
            if d > 1.0:
                continue
            dd = 1.0 - layer * 0.5
            if c is not None and dd <= depth:
                continue
            plate = fbm2(u * 5 % 1.0, v, 40, 64, 2, s0 + 3)
            bark = mix((140, 66, 36), (204, 116, 62), plate)
            bark = mul(bark, 0.7 + 0.36 * (1 - d * d) - 0.18 * layer)
            depth, c = dd, bark
    # Tufts of needles over them: clumps of short strokes, three layers.
    for layer, (n, s0) in enumerate(((7, 661), (13, 671), (22, 681))):
        clump = fbm(u, v, n, 3, s0)
        cut = 0.5 + 0.02 * layer
        if clump < cut:
            continue
        dd = 2.6 - layer * 0.5 + clump
        if c is not None and dd <= depth:
            continue
        # Needles: fine strokes up and out from each clump's middle.
        needle = 0.5 + 0.5 * math.sin((u * 160 + 30 * fbm(u, v, 24, 2, s0 + 4)) * 2 * math.pi)
        green = mix((16, 40, 26), (58, 96, 48), 0.55 * fbm(u, v, 48, 2, s0 + 6) + 0.45 * needle)
        lit = fbm(u, v, 5, 2, s0 + 5)
        if lit > 0.58:
            green = mix(green, (118, 132, 56), min(0.55, (lit - 0.58) * 3))
        edge = smoothstep(cut, cut + 0.12, clump)
        depth, c = dd, mul(green, 0.6 + 0.45 * edge)
    if c is None:
        c = mul((14, 22, 16), 0.8 + 0.4 * fbm(u, v, 16, 2, 691))
    _height[0] = min(1.0, depth / 3.6)
    return c


def falu(u, v, x, y):
    """Boards painted the red of the archipelago's cottages and boathouses
    (Arena 31), standing: wide boards with narrow battens over their
    joins, the paint matt and worn paler in places, the grain of the
    wood through it. The image's top is up."""
    X = x / S
    bw = 32                      # a board and its batten, of 256
    def height(u, v):
        b = (u * 256) % bw
        if b < 6:
            return 0.9 - 0.25 * abs(b - 3) / 3
        return 0.4 + 0.05 * smoothstep(6, 9, b) - 0.05 * smoothstep(bw - 3, bw, b)
    h, light = relief(height, u, v, 1.0)
    board = int(X // bw)
    tone = 0.86 + 0.2 * rnd(board, 0, 701)
    grain = 0.5 + 0.5 * math.sin((u * 220 + 6 * fbm2(u, v, 16, 3, 3, 703)) * math.pi)
    c = mul((146, 40, 30), tone * (0.9 + 0.1 * grain))
    worn = fbm(u, v, 6, 4, 705)
    if worn > 0.62:
        c = mix(c, (176, 92, 72), min(0.3, (worn - 0.62) * 1.5))
    if (X % bw) < 6:
        c = mul(c, 1.06)
    elif (X % bw) < 8:
        c = mul(c, 0.6)
    return mul(c, light)

def stands(u, v, x, y):
    """Virveln's stands (Arena 32): rows of seats climbing towards the
    top, people in many colours sitting in most of them, and the risers
    between the rows dark. The image's top is up."""
    X, Y = x / S, y / S
    row = 32                     # a row of seats, of 256
    seat = 16
    r, k = int(Y // row), int(X // seat)
    yy, xx = Y % row, X % seat
    if yy > 26:
        # The riser under the row, grey concrete in shadow.
        return mul((92, 94, 100), 0.8 + 0.1 * fbm(u, v, 16, 2, 801))
    colours = [(214, 58, 46), (46, 108, 216), (240, 192, 42), (236, 236, 236),
               (58, 176, 78), (230, 120, 40), (150, 70, 180), (40, 40, 46)]
    taken = rnd(k, r, 803) < 0.82
    chair = (60, 64, 74) if rnd(k, r, 805) < 0.5 else (120, 40, 40)
    if not taken:
        c = chair if 6 < yy < 24 and 2 < xx < 14 else (70, 72, 78)
        return mul(c, 0.9 + 0.1 * rnd(k, r, 807))
    # Someone: a head over a body, in the colour of what they wear.
    body = colours[int(rnd(k, r, 809) * len(colours)) % len(colours)]
    skin = mix((240, 200, 170), (120, 80, 60), rnd(k, r, 811))
    cx = 8 + 2 * (rnd(k, r, 813) - 0.5)
    head = (xx - cx) ** 2 + (yy - 7) ** 2 < 10
    if head:
        return skin
    if 11 < yy < 25 and abs(xx - cx) < 5.5 - 0.1 * (yy - 11):
        return mul(body, 0.85 + 0.15 * fbm(u, v, 32, 2, 815))
    return mul(chair, 0.8)


def tents(u, v, x, y):
    """The fair's tents in Virveln's infield (Arena 32): canvas in wide
    red and white stripes from top to bottom, hanging in soft folds, with
    a band of scallops along the top of each panel. The image's top is
    up."""
    X, Y = x / S, y / S
    stripe = 32                  # a stripe, of 256
    red = int(X // stripe) % 2 == 0
    c = (206, 40, 44) if red else (246, 240, 232)
    fold = 0.86 + 0.14 * math.sin((X % stripe) / stripe * math.pi)
    c = mul(c, fold * (0.95 + 0.05 * fbm2(u, v, 4, 32, 2, 821)))
    # The scallops: a yellow band whose lower edge hangs in arcs.
    edge = 18 + 6 * math.sqrt(max(0.0, 1 - ((X % stripe) / stripe * 2 - 1) ** 2))
    if Y < edge:
        c = mul((236, 186, 52), 0.92 + 0.08 * fbm(u, v, 16, 2, 823))
    elif Y < edge + 1.5:
        c = mul(c, 0.6)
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
    ("hazard.png", hazard),
    ("grating.png", grating),
    ("cladding.png", cladding),
    ("goods.png", goods),
    ("jungle.png", jungle),
    ("forest.png", forest),
    ("water.png", water),
    ("snow.png", snow),
    ("ice.png", ice),
    ("firs.png", firs),
    ("granite.png", granite),
    ("sea.png", sea),
    ("pines.png", pines),
    ("falu.png", falu),
    ("stands.png", stands),
    ("tents.png", tents),
]


# The images with a height, whose alpha holds it (SPEC-I.3.6).
HEIGHTS = {
    "asphalt.png",
    "concrete.png",
    "grass.png",
    "house_plaster.png",
    "house_brick.png",
    "cobble.png",
    "sand.png",
    "brick.png",
    "crate.png",
    "container.png",
    "sandstone.png",
    "plaster.png",
    "roof.png",
    "wood.png",
    "paving.png",
    "rock.png",
    "grating.png",
    "cladding.png",
    "jungle.png",
    "forest.png",
    "snow.png",
    "ice.png",
    "firs.png",
    "granite.png",
    "pines.png",
    "falu.png",
}


def rows_of(job):
    name, y0, y1 = job
    f = dict(IMAGES)[name]
    alpha = name in HEIGHTS
    out = []
    for y in range(y0, y1):
        row = []
        for x in range(N):
            _height[0] = None
            r, g, b = f(x / N, y / N, x, y)
            row += [clamp(r), clamp(g), clamp(b)]
            if alpha:
                row.append(clamp(255 * _height[0]))
        out.append(row)
    return out


def image(name, pool):
    step = 32
    parts = pool.map(rows_of, [(name, y, y + step) for y in range(0, N, step)])
    rows = [r for p in parts for r in p]
    png(HERE / name, N, N, rows, alpha=name in HEIGHTS)
    print(name)


if __name__ == "__main__":
    want = sys.argv[1:]
    with Pool() as pool:
        for name, f in IMAGES:
            if not want or name[:-4] in want:
                image(name, pool)
