"""Draws the reference page's five images. Only arithmetic: the same bytes every time.

    python3 generate.py
"""
import math
from PIL import Image


def image(name, mode, side, point):
    im = Image.new(mode, (side, side))
    im.putdata([point(x, y) for y in range(side) for x in range(side)])
    im.save(name + ".png", optimize=True)


def byte(v):
    return max(0, min(255, int(v * 255 + 0.5)))


def ground(x, y):
    dark = (x // 16 + y // 16) % 2
    return (byte(0.42 - 0.08 * dark), byte(0.46 - 0.07 * dark), byte(0.34 - 0.05 * dark))


def cloth(x, y):
    """Stripes, with holes along the lower edge."""
    hole = y > 52 and (x // 6) % 2 == 0
    red = (y // 8) % 2 == 0
    return (byte(0.78 if red else 0.92), byte(0.30 if red else 0.88), byte(0.22 if red else 0.80), 0 if hole else 255)


def ball(x, y):
    """What the ball is of, before it answers any light: gold, steel, clay, ember."""
    return [(236, 190, 96), (190, 196, 206), (170, 120, 92), (255, 140, 60)][y // 16]


def stuff(x, y):
    """How it answers light: red gloss, green metal, blue its own light."""
    band = y // 16
    return [(230, 150, 0), (130, 110, 0), (60, 0, 0), (200, 0, 255)][band]


def clouds(x, y):
    a, b = 2 * math.pi * x / 64, 2 * math.pi * y / 64
    v = 0.6 + 0.25 * math.sin(a) * math.cos(b) + 0.2 * math.cos(2 * a + b)
    return (byte(v),) * 3


if __name__ == "__main__":
    image("mark", "RGB", 64, ground)
    image("duk", "RGBA", 64, cloth)
    image("kula", "RGB", 64, ball)
    image("karta", "RGB", 64, stuff)
    image("moln", "RGB", 64, clouds)
