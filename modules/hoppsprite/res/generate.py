#!/usr/bin/env python3
"""Generate the sprite sheets of the example page `hoppsprite` ("Hopp med sprites").

The page is Hopp with its figure, its foes, its coins and its hearts drawn as
sprites (ABI 1.1, `dl_sprite`) instead of as filled paths. The pictures are the
same bodies Hopp draws, made of the same boxes in the same colours and lit by
the same light (`modules/hopp/src/actors.rs`), rendered here once from the
camera's tilt and kept as pictures:

- figur.png: the robot from eight sides (rows: facing away from the eye, then
  each eighth of a turn to the right: away and right, right, towards and
  right, towards, towards and left, left, away and left) in six poses
  (columns: standing, four steps of a run, in the air). Each side is drawn,
  not mirrored, so the light falls on it as it does in Hopp (granskning
  0032:1). Seen from where the eye sees the figure: Hopp's camera looks down
  5.8 and back 7.8 at the point it follows, steeper than its own tilt
  (granskning 0032, notering). Cells of 80 x 96.
- fiender.png: the one that walks (four steps), the spiked one, and the one
  that flies (four beats of its wings), all looking to the right; to the left
  is mirrored. Their boxes are shaded by face as Hopp's `Pen::block` shades
  them (`SHADE` in gfx.rs), not lit as the robot is. Seen from the camera's
  tilt. Cells of 112 x 72, one kind a row.
- ting.png: a coin turning in eight steps through half a turn, and a heart.
  Cells of 48 x 48.

A unit of the world is 72 pixels in every sheet; the page scales each sprite by
how many pixels a unit is where it stands. Every cell has its anchor where the
thing stands on the ground (the figure, the foes) or at its middle (the coin,
the heart): see ANCHOR_* below and `sprites.rs` in the module, which must agree.

Drawn four times as large and averaged down, colours weighed by coverage, so
the edges are soft and carry no dark fringe. The committed files are the source
of truth; this script documents how they were made and regenerates them byte
for byte with the same Pillow, NumPy and zlib (made with Pillow 12.3.0, NumPy
2.5.3 and zlib-ng 1.3.1):

    python3 modules/hoppsprite/res/generate.py
"""
import math
import os

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
SS = 4
UNIT = 72.0

# The camera's tilt (view.rs): 8, 15, 17. The foes, coins and hearts are seen
# from it.
TILT = (8.0 / 17.0, 15.0 / 17.0)
# Where the eye sees the figure from: the camera sits LOOK_UP + EYE_UP above
# the point it follows and EYE_BACK - LOOK_AHEAD behind it (lib.rs).
_UP, _BACK = 1.0 + 4.8, 9.0 - 1.2
FIGURE_PITCH = (_UP / math.hypot(_UP, _BACK), _BACK / math.hypot(_UP, _BACK))
LIGHT = (-0.3995, 0.7990, -0.4494)
AMBIENT, DIRECT = 0.52, 0.48

# actors.rs
BODY = (0x19, 0xA7, 0xA0)
BELT = (0x12, 0x7E, 0x80)
HEAD = (0xFF, 0xF3, 0xD6)
FOOT = (0xF2, 0x6B, 0x3A)
PACK = (0xFF, 0xB4, 0x54)
DARK = (0x1B, 0x1B, 0x2F)
EYE_LIT = (0x8A, 0xF7, 0xE8)
GOLD = (0xFF, 0xC9, 0x3C)
GOLD_RIM = (0xE0, 0xA1, 0x00)
GOLD_DARK = (0xB4, 0x7C, 0x00)
GOLD_LIGHT = (0xFF, 0xE9, 0x9C)
WHITE = (0xFF, 0xFF, 0xFF)
WALKER = (0xEE, 0x6A, 0x4C)
WALKER_DARK = (0x8E, 0x32, 0x40)
SPIKED = (0x4C, 0x50, 0x86)
SPIKED_DARK = (0x2C, 0x2E, 0x56)
SPIKE = (0xF4, 0xF6, 0xFF)
FLYER = (0x8E, 0x6B, 0xE0)
WING = (0xE8, 0xDE, 0xFF)
ANGRY = (0xFF, 0xD2, 0x4A)
HEART = (0xFF, 0x4D, 0x6A)
HEART_LIGHT = (0xFF, 0xB0, 0xBE)

FIGURE_CELL = (80, 96)
ANCHOR_FIGURE = (40, 77)
FOE_CELL = (112, 72)
ANCHOR_FOE = (56, 60)
THING_CELL = (48, 48)
ANCHOR_THING = (24, 24)

# The poses of the figure: (swing of the feet, in the air).
POSES = [(0.0, False), (-0.18, False), (-0.06, False), (0.06, False), (0.18, False), (-0.06, True)]
# The eight sides, as the angle the figure faces, from facing away.
SIDES = [0, 45, 90, 135, 180, 225, 270, 315]
# How lit each face of a box along the axes is, in the order of FACES below
# (-x, +x, -y, +y, -z, +z): Hopp's SHADE (gfx.rs) is right 0.62, left 0.74,
# top 1.0, bottom 0.42, far 0.5, near 0.84.
SHADE = [0.74, 0.62, 0.42, 1.0, 0.84, 0.5]
WALKER_STEPS = [1.0, 0.38, -0.38, -1.0]
FLAPS = [-0.2, -0.07, 0.07, 0.2]
COIN_TURNS = 8


def lit(c, shade):
    return tuple(int(max(0.0, min(255.0, v * shade))) for v in c)


def mix(a, b, t):
    return tuple(int(round(x + (y - x) * t)) for x, y in zip(a, b))


def to_eye(p, pitch):
    s, c = pitch
    x, y, z = p
    return (x, y * c + z * s, z * c - y * s)


class Cell:
    """One cell, drawn SS times as large: colour and coverage apart, seen
    from `pitch` (sine and cosine of how far the eye looks down)."""

    def __init__(self, size, anchor, pitch):
        self.w, self.h = size
        self.anchor = anchor
        self.pitch = pitch
        self.img = Image.new("RGBA", (self.w * SS, self.h * SS), (0, 0, 0, 0))
        self.draw = ImageDraw.Draw(self.img)

    def at(self, p):
        e = to_eye(p, self.pitch)
        return ((self.anchor[0] + e[0] * UNIT) * SS, (self.anchor[1] - e[1] * UNIT) * SS)

    def poly3(self, pts, color):
        self.draw.polygon([self.at(p) for p in pts], fill=color + (255,))

    def poly2(self, pts, color):
        self.draw.polygon([((self.anchor[0] + x) * SS, (self.anchor[1] + y) * SS) for x, y in pts], fill=color + (255,))

    def line3(self, a, b, color, width_px):
        self.draw.line([self.at(a), self.at(b)], fill=color + (255,), width=int(width_px * SS))

    def ellipse2(self, cx, cy, rx, ry, color):
        x0, y0 = (self.anchor[0] + cx - rx) * SS, (self.anchor[1] + cy - ry) * SS
        x1, y1 = (self.anchor[0] + cx + rx) * SS, (self.anchor[1] + cy + ry) * SS
        self.draw.ellipse([x0, y0, x1, y1], fill=color + (255,))

    def done(self):
        a = np.asarray(self.img, dtype=np.float64)
        h, w = self.h, self.w
        a = a.reshape(h, SS, w, SS, 4)
        alpha = a[..., 3] / 255.0
        cover = alpha.sum(axis=(1, 3))
        rgb = (a[..., :3] * alpha[..., None]).sum(axis=(1, 3))
        out = np.zeros((h, w, 4), dtype=np.uint8)
        seen = cover > 0
        out[..., :3][seen] = np.clip(np.round(rgb[seen] / cover[seen][:, None]), 0, 255).astype(np.uint8)
        out[..., 3] = np.clip(np.round(cover / (SS * SS) * 255.0), 0, 255).astype(np.uint8)
        return Image.fromarray(out, "RGBA")


# A box's faces: corners by bits (0 across, 1 up, 2 away) and the way out.
FACES = [
    ((0, 2, 6, 4), (-1, 0, 0)),
    ((1, 3, 7, 5), (1, 0, 0)),
    ((0, 1, 5, 4), (0, -1, 0)),
    ((2, 3, 7, 6), (0, 1, 0)),
    ((0, 1, 3, 2), (0, 0, -1)),
    ((4, 5, 7, 6), (0, 0, 1)),
]


class Body:
    """Places in a body's own space, x to its right and z the way it faces,
    as `Limbs::place` in actors.rs, standing at the origin."""

    def __init__(self, cell, face):
        self.cell = cell
        self.fx, self.fz = face

    def place(self, l):
        return (l[0] * self.fz + l[2] * self.fx, l[1], l[2] * self.fz - l[0] * self.fx)

    def turn(self, o):
        return (o[0] * self.fz + o[2] * self.fx, o[1], o[2] * self.fz - o[0] * self.fx)

    def depth(self, l):
        return to_eye(self.place(l), self.cell.pitch)[2]

    def seen(self, o):
        """True when the face whose way out is `o` is towards the eye."""
        return to_eye(self.turn(o), self.cell.pitch)[2] < 0.0

    def box(self, middle, half, tint, shade=None):
        """A box, lit by the light as Hopp's figure is, or with `shade` a
        shade for each face as Hopp's blocks are."""
        corners = []
        for n in range(8):
            s = [1.0 if n >> b & 1 else -1.0 for b in range(3)]
            corners.append(self.place([middle[i] + s[i] * half[i] for i in range(3)]))
        drawn = set()
        for idx, (quad, o) in enumerate(FACES):
            if not self.seen(o):
                continue
            if shade is not None:
                color = lit(tint, shade[idx])
            else:
                out = self.turn(o)
                towards = out[0] * LIGHT[0] + out[1] * LIGHT[1] + out[2] * LIGHT[2]
                color = lit(tint, AMBIENT + DIRECT * max(towards, 0.0))
            self.cell.poly3([corners[i] for i in quad], color)
            drawn.add(o)
        return drawn

    def mark(self, quad, color):
        self.cell.poly3([self.place(p) for p in quad], color)


def figure(side_deg, swing, air):
    cell = Cell(FIGURE_CELL, ANCHOR_FIGURE, FIGURE_PITCH)
    t = math.radians(side_deg)
    body = Body(cell, (math.sin(t), math.cos(t)))
    lift = 0.07 if air else 0.0
    tall = wide = 1.0
    foot = (0.085 * wide, 0.07, 0.13)
    body_y = 0.14 + 0.19 * tall
    arm = (0.05, 0.12 * tall, 0.06)
    arm_x = 0.24 * wide + 0.055
    arm_y = body_y + 0.02 + (0.1 if air else 0.0)
    parts = [
        ((-0.13 * wide, 0.07 + lift, swing), foot, FOOT),
        ((0.13 * wide, 0.07 + lift, -swing), foot, FOOT),
        ((0.0, body_y, 0.0), (0.24 * wide, 0.19 * tall, 0.2 * wide), BODY),
        ((0.0, 0.14 + 0.22 * tall, -0.2 * wide - 0.06), (0.15 * wide, 0.13 * tall, 0.06), PACK),
        ((-arm_x, arm_y, -swing * 0.8), arm, BODY),
        ((arm_x, arm_y, swing * 0.8), arm, BODY),
    ]
    # The furthest first.
    parts.sort(key=lambda p: -body.depth(p[0]))
    for middle, half, tint in parts:
        drawn = body.box(middle, half, tint)
        if tint == BODY and half[0] > 0.1:
            hx, hz = half[0] + 0.004, half[2] + 0.004
            lo, hi = middle[1] - 0.05 * tall, middle[1] + 0.01 * tall
            if (0, 0, 1) in drawn:
                body.mark([(-hx, lo, hz), (hx, lo, hz), (hx, hi, hz), (-hx, hi, hz)], BELT)
            if (1, 0, 0) in drawn:
                body.mark([(hx, lo, -hz), (hx, lo, hz), (hx, hi, hz), (hx, hi, -hz)], BELT)
            if (-1, 0, 0) in drawn:
                body.mark([(-hx, lo, -hz), (-hx, lo, hz), (-hx, hi, hz), (-hx, hi, -hz)], BELT)
        if tint == PACK and (0, 0, -1) in drawn:
            z = middle[2] - half[2] - 0.004
            y, r = middle[1] + 0.03, 0.045
            body.mark([(-r, y - r, z), (r, y - r, z), (r, y + r, z), (-r, y + r, z)], mix(FOOT, GOLD_LIGHT, 0.5))
    head_y = 0.14 + 0.38 * tall + 0.18
    head = (0.21 * wide, 0.18, 0.2 * wide)
    seen = body.box((0.0, head_y, 0.0), head, HEAD)
    if (0, 0, 1) in seen:
        z = head[2] + 0.004
        gx, lo, hi = 0.16 * wide, head_y - 0.07, head_y + 0.11
        body.mark([(-gx, lo, z), (gx, lo, z), (gx, hi, z), (-gx, hi, z)], DARK)
        for s in (-1.0, 1.0):
            x = s * 0.08 * wide
            zz, y, o = z + 0.003, head_y + 0.025, 0.05
            body.mark([(x - 0.032, y - o, zz), (x + 0.032, y - o, zz), (x + 0.032, y + o, zz), (x - 0.032, y + o, zz)], EYE_LIT)
    root = body.place((0.0, head_y + head[1], 0.0))
    tip = body.place((0.0, head_y + head[1] + 0.2, -0.05))
    cell.line3(root, tip, DARK, 2.0)
    tx, ty = cell.at(tip)
    r = 0.055 * UNIT * SS
    cell.draw.polygon([(tx, ty - r), (tx + r, ty), (tx, ty + r), (tx - r, ty)], fill=GOLD + (255,))
    return cell.done()


def eyes(body, x, z, y, out, size, look, white):
    w, h = size
    for s in (-1.0, 1.0):
        cx = x + s * out
        body.mark([(cx - w, y - h, z), (cx + w, y - h, z), (cx + w, y + h, z), (cx - w, y + h, z)], white)
        p = 0.45 * w
        px, ph = cx + look * (w - p), min(h * 0.7, p * 1.4)
        zz = z - 0.004
        body.mark([(px - p, y - ph, zz), (px + p, y - ph, zz), (px + p, y + ph, zz), (px - p, y + ph, zz)], DARK)


def block(body, lo, hi, tint):
    """A foe's box, shaded by face as `Pen::block` shades it."""
    middle = [(a + b) / 2.0 for a, b in zip(lo, hi)]
    half = [(b - a) / 2.0 for a, b in zip(lo, hi)]
    body.box(middle, half, tint, shade=SHADE)


def walker(step):
    cell = Cell(FOE_CELL, ANCHOR_FOE, TILT)
    body = Body(cell, (0.0, 1.0))
    h, tall = 0.34, 0.6
    rock = 0.03 * (1.0 - step * step)
    feet = []
    for side in (-1.0, 1.0):
        lift = 0.07 * max(side * step, 0.0)
        fx = side * 0.17
        feet.append(((fx - 0.1, lift, -0.16), (fx + 0.1, lift + 0.13, 0.14)))
    for lo, hi in feet:
        block(body, lo, hi, WALKER_DARK)
    low, high = 0.11 + rock, tall + rock
    block(body, (-0.9 * h, low, -0.8 * h), (0.9 * h, high, 0.8 * h), WALKER)
    block(body, (-0.07, high, -0.07), (0.07, high + 0.08, 0.07), WALKER_DARK)
    front = -0.8 * h - 0.004
    body.mark([(-0.2, low + 0.02, front), (0.2, low + 0.02, front), (0.2, low + 0.14, front), (-0.2, low + 0.14, front)], lit(WALKER, 1.18))
    eyes(body, 0.0, front, low + 0.3, 0.13, (0.075, 0.085), 0.8, WHITE)
    return cell.done()


def spike(body, foot, half, high):
    x, y, z = foot
    tip = (x, y + high, z)
    l, r, n, f = x - half, x + half, z - half, z + half
    # The far side first: seen from above every side shows, and each nearer
    # one covers what it hides of those before it.
    sides = [
        ([(r, y, f), tip, (l, y, f)], 0.6),
        ([(l, y, f), tip, (l, y, n)], 0.78),
        ([(r, y, n), tip, (r, y, f)], 0.7),
        ([(l, y, n), tip, (r, y, n)], 0.9),
    ]
    for tri, shade in sides:
        body.cell.poly3(tri, lit(SPIKE, shade))


def spiked():
    cell = Cell(FOE_CELL, ANCHOR_FOE, TILT)
    body = Body(cell, (0.0, 1.0))
    h, tall = 0.38, 0.56
    top = tall - 0.2
    block(body, (-0.92 * h, 0.0, -0.8 * h), (0.92 * h, top, 0.8 * h), SPIKED)
    front = -0.8 * h - 0.004
    body.mark([(-0.92 * h, 0.0, front), (0.92 * h, 0.0, front), (0.92 * h, 0.08, front), (-0.92 * h, 0.08, front)], SPIKED_DARK)
    for sx, sz in ((-0.17, 0.13), (0.17, 0.13), (-0.17, -0.13), (0.17, -0.13)):
        spike(body, (sx, top, sz), 0.13, 0.44)
    eyes(body, 0.0, front, 0.22, 0.15, (0.085, 0.04), 0.8, ANGRY)
    return cell.done()


def flyer(flap):
    cell = Cell(FOE_CELL, ANCHOR_FOE, TILT)
    body = Body(cell, (0.0, 1.0))
    h, tall = 0.38, 0.42
    low, high = 0.04, tall - 0.04
    mid = (low + high) / 2.0

    def wing(side):
        root, tip = side * 0.62 * h, side * (h + 0.34)
        return [(root, mid + 0.03, -0.14), (tip, mid + 0.08 + flap, -0.1), (tip, mid + 0.08 + flap, 0.16), (root, mid + 0.03, 0.16)]

    if flap < 0.0:
        body.mark(wing(-1.0), WING)
        body.mark(wing(1.0), WING)
    block(body, (-0.66 * h, low, -0.6 * h), (0.66 * h, high, 0.6 * h), FLYER)
    if flap >= 0.0:
        body.mark(wing(-1.0), WING)
        body.mark(wing(1.0), WING)
    eyes(body, 0.0, -0.6 * h - 0.004, low + 0.19, 0.11, (0.06, 0.07), 0.8, WHITE)
    return cell.done()


def coin(turn):
    cell = Cell(THING_CELL, ANCHOR_THING, TILT)
    a = math.pi * turn / COIN_TURNS
    cos, sin = math.cos(a), math.sin(a)
    r = 0.27 * UNIT
    wide = max(abs(cos), 0.14)
    thick = 0.2 * r * abs(sin)
    if thick > 0.5:
        side = thick if cos * sin > 0.0 else -thick
        cell.ellipse2(-side, 0.0, r * wide, r, GOLD_DARK)
    cell.ellipse2(0.0, 0.0, r * wide, r, GOLD_RIM)
    cell.ellipse2(0.0, 0.0, r * wide * 0.76, r * 0.76, GOLD)
    ax, b = 0.3 * r * wide, 0.42 * r
    cell.poly2([(0.0, -b), (ax, 0.0), (0.0, b), (-ax, 0.0)], GOLD_LIGHT)
    shine = (wide - 0.8) / 0.2
    if shine > 0.0:
        s = r * 0.42 * shine
        gx, gy = 0.42 * r * wide, -0.5 * r
        cell.poly2([(gx - s, gy - 0.75), (gx + s, gy - 0.75), (gx + s, gy + 0.75), (gx - s, gy + 0.75)], WHITE)
        cell.poly2([(gx - 0.75, gy - s), (gx + 0.75, gy - s), (gx + 0.75, gy + s), (gx - 0.75, gy + s)], WHITE)
    return cell.done()


HEART_SHAPE = [
    (0.0, -0.95), (0.55, -0.42), (0.95, 0.08), (0.92, 0.55), (0.58, 0.86), (0.22, 0.78),
    (0.0, 0.5), (-0.22, 0.78), (-0.58, 0.86), (-0.92, 0.55), (-0.95, 0.08), (-0.55, -0.42),
]


def heart():
    cell = Cell(THING_CELL, ANCHOR_THING, TILT)
    r = 0.3 * UNIT
    cell.poly2([(u * r, -v * r) for u, v in HEART_SHAPE], HEART)
    s = 0.2 * r
    x, y = -0.52 * r, -0.52 * r
    cell.poly2([(x, y), (x + s, y), (x + s, y + s), (x, y + s)], HEART_LIGHT)
    return cell.done()


def sheet(cells, cols, size):
    w, h = size
    rows = (len(cells) + cols - 1) // cols
    out = Image.new("RGBA", (cols * w, rows * h), (0, 0, 0, 0))
    for i, c in enumerate(cells):
        out.paste(c, ((i % cols) * w, (i // cols) * h))
    return out


def main():
    figures = [figure(side, swing, air) for side in SIDES for swing, air in POSES]
    sheet(figures, len(POSES), FIGURE_CELL).save(os.path.join(HERE, "figur.png"))
    foes = [walker(s) for s in WALKER_STEPS] + [spiked()] + [None] * 3 + [flyer(f) for f in FLAPS]
    foes = [c if c is not None else Image.new("RGBA", FOE_CELL, (0, 0, 0, 0)) for c in foes]
    sheet(foes, 4, FOE_CELL).save(os.path.join(HERE, "fiender.png"))
    things = [coin(i) for i in range(COIN_TURNS)] + [heart()]
    sheet(things, len(things), THING_CELL).save(os.path.join(HERE, "ting.png"))


if __name__ == "__main__":
    main()
