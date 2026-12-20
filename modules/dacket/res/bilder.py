#!/usr/bin/env python3
"""Däckets bilder: plankor, segelduk, trä och sten, med höjd i alfa.

    python3 modules/dacket/res/bilder.py

skriver plankor.png, segel.png, tra.png och sten.png bredvid sig. Varje
bild är kvadratisk med en sida som är en 2-potens (SPEC-D.5.4), färgen i
sRGB, och alfa är ytans höjd för RELIEF (SPEC-I.3.6): fogarna mellan
plankorna och stenarna ligger lägst, ådringen och väven ger lite. Allt är
räknat här, med ett eget brus; inget är hämtat utifrån.
"""

import math
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent


def png(path, side, pixel):
    """Writes an RGBA PNG of `side` x `side`; `pixel(x, y)` gives the four
    bytes."""
    rows = bytearray()
    for y in range(side):
        rows.append(0)
        for x in range(side):
            rows += bytes(max(0, min(255, int(round(v)))) for v in pixel(x, y))

    def chunk(kind, data):
        c = kind + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    out = b"\x89PNG\r\n\x1a\n"
    out += chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0))
    out += chunk(b"IDAT", zlib.compress(bytes(rows), 9))
    out += chunk(b"IEND", b"")
    path.write_bytes(out)
    print(f"{path}: {side} x {side}")


def hash2(x, y, k):
    v = (x * 0x9E3779B1) ^ (y * 0x85EBCA77) ^ (k * 0xC2B2AE3D)
    v &= 0xFFFFFFFF
    v ^= v >> 15
    v = (v * 0x2C1B3C6D) & 0xFFFFFFFF
    v ^= v >> 12
    return (v & 0xFFFF) / 65535.0


def noise(x, y, k, period):
    """Value noise that repeats every `period` cells, smoothly blended."""
    x0, y0 = math.floor(x), math.floor(y)
    fx, fy = x - x0, y - y0
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)

    def h(i, j):
        return hash2(i % period, j % period, k)

    a = h(x0, y0) + (h(x0 + 1, y0) - h(x0, y0)) * fx
    b = h(x0, y0 + 1) + (h(x0 + 1, y0 + 1) - h(x0, y0 + 1)) * fx
    return a + (b - a) * fy


def fbm(x, y, k, period, octaves=4):
    s, a, f = 0.0, 0.5, 1.0
    for o in range(octaves):
        s += a * noise(x * f, y * f, k + o, period * int(f))
        a *= 0.5
        f *= 2.0
    return s


def planks():
    side, n = 256, 4
    w = side // n

    def pixel(x, y):
        p = x // w
        u = x % w
        # Each plank its own length offset, tone and grain.
        seam = (y + int(hash2(p, 0, 7) * side)) % side
        tone = 0.85 + 0.3 * hash2(p, 1, 7)
        grain = fbm(u / 6.0, y / 48.0, 11 + p, 64)
        lines = 0.5 + 0.5 * math.sin((u + 18 * grain) * 0.9 + p * 2.1)
        base = (150 * tone, 104 * tone, 66 * tone)
        dark = 0.72 + 0.18 * lines + 0.16 * (fbm(x / 20.0, y / 20.0, 3, 13) - 0.5)
        r, g, b = (c * dark for c in base)
        h = 200 + 30 * lines + 20 * grain
        # The gap between planks, and a butt joint across each.
        edge = min(u, w - 1 - u)
        if edge < 2 or seam < 2:
            r, g, b, h = 46, 34, 26, 0
        elif edge < 4 or seam < 4:
            r, g, b, h = r * 0.8, g * 0.8, b * 0.8, 120
        # Nails at the ends.
        for ny in (8, side // 2 + 8):
            for nx in (10, w - 11):
                if (u - nx) ** 2 + ((seam - ny) % side) ** 2 < 5:
                    r, g, b, h = 70, 66, 64, 230
        return r, g, b, h

    png(HERE / "plankor.png", side, pixel)


def canvas():
    side = 128

    def pixel(x, y):
        weave = 0.5 + 0.25 * math.sin(x * math.pi) * math.sin(y * math.pi * 0.5) ** 2
        dirt = fbm(x / 16.0, y / 16.0, 21, 8)
        seam = y % 64
        r, g, b = 236 - 30 * dirt, 224 - 34 * dirt, 196 - 40 * dirt
        h = 160 + 60 * weave
        if seam < 3:
            r, g, b, h = r * 0.85, g * 0.84, b * 0.8, 210
            if x % 6 < 2:
                r, g, b = 150, 130, 100
        return r, g, b, h

    png(HERE / "segel.png", side, pixel)


def wood():
    side = 128

    def pixel(x, y):
        stave = x // 16
        u = x % 16
        grain = fbm(u / 4.0, y / 40.0, 31 + stave, 32)
        tone = 0.8 + 0.25 * hash2(stave, 3, 5)
        r, g, b = (118 * tone * (0.8 + 0.3 * grain), 78 * tone * (0.8 + 0.3 * grain), 48 * tone)
        h = 190 + 50 * grain
        if u < 1:
            r, g, b, h = 40, 30, 22, 20
        return r, g, b, h

    png(HERE / "tra.png", side, pixel)


def stone():
    side = 128

    def pixel(x, y):
        row = y // 16
        off = 16 if row % 2 else 0
        bx = (x + off) % 32
        by = y % 16
        tone = 0.75 + 0.35 * hash2((x + off) // 32, row, 9)
        n = fbm(x / 10.0, y / 10.0, 41, 13)
        r, g, b = (196 * tone * (0.85 + 0.25 * n), 182 * tone * (0.85 + 0.25 * n), 160 * tone * (0.85 + 0.2 * n))
        h = 190 + 60 * n
        if bx < 2 or by < 2:
            r, g, b, h = 120, 112, 100, 10
        return r, g, b, h

    png(HERE / "sten.png", side, pixel)


if __name__ == "__main__":
    planks()
    canvas()
    wood()
    stone()
