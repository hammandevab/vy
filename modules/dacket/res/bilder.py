#!/usr/bin/env python3
"""Däckets gnistor och band, för eld och svärd.

    python3 modules/dacket/res/bilder.py

skriver gnista.png och band.png bredvid sig: kvadratiska med en sida som
är en 2-potens (SPEC-D.5.4), färgen i sRGB. I gnista.png, fyra rutor för
SPARKS (SPEC-L.4.1), och band.png, för TRAIL (SPEC-L.4.2), är alfa hur
mycket som täcks eller läggs till. Allt är räknat här, med ett eget brus;
inget är hämtat utifrån.

Ytornas bilder bredvid, plankor.png, segel.png, tra.png, sten.png och
kaj.png, är målade och ritas inte här: de är gjorda med en AI-bildmodell
i tecknad stil, med ägarens ja, och sparade i 256 färger, däcket 1024 x
1024 och de andra 512 x 512 (FIGURER.md).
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


def sparks():
    """Four cells of 32 x 32: a soft glow, a glint with four rays, a hot
    dot with a halo, and a puff of smoke."""
    side, cell = 64, 32

    def pixel(x, y):
        c = (y // cell) * 2 + x // cell
        u = (x % cell + 0.5) / cell * 2 - 1
        v = (y % cell + 0.5) / cell * 2 - 1
        d = min(1.0, math.hypot(u, v))
        if c == 0:
            a = (1 - d) ** 2
            warm = 1 - 0.25 * d
            return 255, 255 * warm, 235 * warm, 255 * a
        if c == 1:
            rays = max(math.exp(-abs(u) * 14) * (1 - abs(v)), math.exp(-abs(v) * 14) * (1 - abs(u)))
            core = max(0.0, 1 - d * 2.5) ** 2
            a = min(1.0, rays + core) * (1 - d) ** 0.5
            return 255, 250, 240, 255 * a
        if c == 2:
            core = max(0.0, 1 - d * 1.8) ** 1.5
            halo = 0.35 * (1 - d) ** 3
            return 255, 245, 220, 255 * min(1.0, core + halo)
        n = fbm(x / 6.0, y / 6.0, 51, 11)
        a = max(0.0, 1 - d * (1.15 - 0.4 * n)) ** 1.5 * (0.55 + 0.45 * n)
        g = 150 + 60 * n
        return g, g * 0.97, g * 0.94, 255 * min(1.0, a)

    png(HERE / "gnista.png", side, pixel)


def band():
    """Across a band, `v` from 0 to 1: bright in the middle, gone at the
    edges; the same along it."""
    side = 32

    def pixel(x, y):
        v = (y + 0.5) / side * 2 - 1
        a = max(0.0, 1 - abs(v) ** 1.6)
        core = max(0.0, 1 - abs(v) * 3)
        return 255, 255, 255 * (0.85 + 0.15 * core), 255 * a

    png(HERE / "band.png", side, pixel)


if __name__ == "__main__":
    sparks()
    band()
