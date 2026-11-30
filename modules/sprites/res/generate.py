#!/usr/bin/env python3
"""Generate the sprite sheet of reference module 13: ark.png, 64 x 48 pixels.

Twelve cells of 16 x 16 in four columns and three rows, drawn by this script
and by nothing else. Run from anywhere:

    python3 modules/sprites/res/generate.py

Every cell is made to show a mistake:

- a one-pixel frame in a colour of the cell's own, so a sprite that takes a
  pixel from the cell next to it shows a line in the wrong colour;
- an arrow that points right and a white dot in the top left corner, so a
  sprite mirrored the wrong way, or not at all, shows at a glance;
- a bar at the bottom as many pixels long as the cell's number, counted from
  one, so a sprite of the wrong cell shows;
- nothing behind the figure in the first row, the cell's colour at alpha 96
  in the second and a ramp of alpha in the third, so blending shows.

The committed file is the source of truth; this script documents how it was
made and regenerates it byte for byte with the same Pillow and zlib.
"""
import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
CELL, COLS, ROWS = 16, 4, 3
INK = (0x1A, 0x1A, 0x2E)
DOT = (0xFF, 0xFF, 0xFF)
FRAMES = [
    (0xE6, 0x39, 0x46), (0xF4, 0xA2, 0x61), (0xE9, 0xC4, 0x6A), (0x2A, 0x9D, 0x8F),
    (0x26, 0x7F, 0xD9), (0x7B, 0x2C, 0xBF), (0xD6, 0x33, 0x84), (0x4C, 0xAF, 0x50),
    (0x00, 0x96, 0xC7), (0xFF, 0x70, 0x43), (0x8D, 0x6E, 0x63), (0x54, 0x6E, 0x7A),
]


def arrow(x, y):
    """A shaft two pixels thick and a head with its tip at the right."""
    if 3 <= x <= 10 and y in (7, 8):
        return True
    return 10 <= x <= 13 and abs(2 * y - 15) <= 2 * (13 - x) + 1


def pixel(col, row, x, y):
    number = row * COLS + col
    frame = FRAMES[number]
    if x in (0, CELL - 1) or y in (0, CELL - 1):
        return frame + (255,)
    if arrow(x, y):
        return INK + (255,)
    if x in (2, 3) and y in (2, 3):
        return DOT + (255,)
    if y == 13 and 2 <= x < 3 + number:
        return INK + (255,)
    if row == 0:
        return (0, 0, 0, 0)
    if row == 1:
        return frame + (96,)
    return frame + (min(255, 16 * y),)


def main():
    im = Image.new("RGBA", (CELL * COLS, CELL * ROWS))
    im.putdata(
        [
            pixel(x // CELL, y // CELL, x % CELL, y % CELL)
            for y in range(CELL * ROWS)
            for x in range(CELL * COLS)
        ]
    )
    path = os.path.join(HERE, "ark.png")
    im.save(path, optimize=True)
    print(f"ark.png: {im.width}x{im.height}, {os.path.getsize(path)} bytes")


if __name__ == "__main__":
    main()
