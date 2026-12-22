#!/usr/bin/env python3
"""Djupets räknade bilder: ljuset genom vattnet och tången.

    python3 modules/djupet/res/bilder.py

skriver ljus.png, solens ljus brutet av vågorna ovanför, upprepat åt båda
hållen, för CLOUDS (SPEC-L.30): ljust i nätets trådar och mörkare mellan
dem; och tang.png, ett tångblads färg från foten till spetsen, för WIND
(SPEC-L.28). Allt är räknat här; inget är hämtat utifrån. De målade
bilderna och modellerna står i FIGURER.md.
"""

import math
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent


def png(path, side, pixel):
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
    out += chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")
    path.write_bytes(out)
    print(f"{path}: {side} x {side}")


def hash2(x, y, k):
    v = (x * 0x9E3779B1) ^ (y * 0x85EBCA77) ^ (k * 0xC2B2AE3D)
    v &= 0xFFFFFFFF
    v ^= v >> 15
    v = (v * 0x2C1B3C6D) & 0xFFFFFFFF
    v ^= v >> 12
    return (v & 0xFFFF) / 65535.0


def cells(x, y, k, n):
    """How far (x, y) is from the wall between the two nearest of points
    strewn one a cell, repeated every `n` cells."""
    x0, y0 = math.floor(x), math.floor(y)
    near = []
    for j in range(-1, 2):
        for i in range(-1, 2):
            cx, cy = x0 + i, y0 + j
            px = cx + 0.15 + 0.7 * hash2(cx % n, cy % n, k)
            py = cy + 0.15 + 0.7 * hash2(cx % n, cy % n, k + 1)
            near.append(math.hypot(px - x, py - y))
    near.sort()
    return near[1] - near[0]


def ljus():
    side, n = 128, 5

    def pixel(x, y):
        u, v = x / side * n, y / side * n
        # Bent a little, so that the walls are not straight.
        t = 2 * math.pi / n
        u2 = u + 0.18 * math.sin(2 * t * v + 1.0) + 0.1 * math.sin(3 * t * (u + v))
        v2 = v + 0.18 * math.sin(2 * t * u + 2.0) + 0.1 * math.sin(3 * t * (u - v))
        a = max(0.0, 1.0 - cells(u2, v2, 31, n) / 0.24)
        b = max(0.0, 1.0 - cells(2 * u2 + 0.3, 2 * v2, 57, 2 * n) / 0.3)
        k = 0.34 + 0.66 * min(1.0, a**1.6 + 0.35 * b * b)
        return 255 * k, 255 * k, 255 * k, 255

    png(HERE / "ljus.png", side, pixel)


def tang():
    side = 64

    def pixel(x, y):
        up = 1 - y / (side - 1)
        rib = math.exp(-(((x + 0.5) / side - 0.5) / 0.07) ** 2)
        wave = 0.9 + 0.1 * math.sin(y * 0.55 + 3 * math.sin(x * 0.12))
        r = (28 + 60 * up + 30 * rib) * wave
        g = (72 + 96 * up + 34 * rib) * wave
        b = (58 + 30 * up) * wave
        return r, g, b, 255

    png(HERE / "tang.png", side, pixel)


if __name__ == "__main__":
    ljus()
    tang()
