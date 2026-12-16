#!/usr/bin/env python3
"""Arena's props: the trees, the cars, the bus, the van, the planters and
the hedges of Staden (Arena 18), its bikes (Arena 19), the skis of
Fjället (Arena 30) and the cairns of Skärgården (Arena 31), sculpted.

    python3 modules/arena/res/make_props.py

writes modules/arena/res/ting.vyp.

Each is a distance field (figsdf.py) turned into a fine surface, thinned
where it is flat and put on the field again with its normals, as the
figures are (make_figures.py). Each corner is coloured here, its colour
darkened by how much a hollow about it shuts out the sky: a prop is
drawn as it is, but for the paint of a car, the bus and the van, which
is a shape of its own, pale, that the page tints as the look of the
vehicle's solids (`maps::Prop::tint`).

Lengths are metres in the prop's own frame: y up from the ground it
stands on, x along it (the rules' x for one along x), z across it (the
rules' y), its middle over x = z = 0. The rules' solids of a prop
(`staden.rs`) are what the figures stand on and are stopped by; the
shape is drawn about the box they fill, within a few centimetres of it
where a figure touches (the body of a car, the trunk of a tree), and
out past it where nothing does (a crown's twigs, a hedge's leaves).

The file (little-endian):

    b'VYP1', u8 shapes
    for each shape: f32 half (metres), u16 corners, u16 triangles,
        then each corner: i16 x, y, z (times half / 32767), i8 x 2 its
        normal on an octahedron, u8 r, g, b;
        then u16 x 3 for each triangle.
"""
import math
import struct
from multiprocessing import Pool
from pathlib import Path

import numpy as np

from figsdf import (F, Field, box, capsule, cone, cylinder, ellipsoid, fbm, finish, mesh,
                    noise, plane, project, reduce, rot, smax, smin, sphere, torus)

OUT = Path(__file__).resolve().parent / 'ting.vyp'
# The thinning stops where a corner would leave the field by more than
# this many cells (make_figures.py's TOL): a prop is seen from further
# off than a figure in the hand, and every triangle of it is charged
# each frame it is drawn (SPEC-9.3.4), so more than a figure's.
TOL = 3.0

# ---- stuffs --------------------------------------------------------------------------

PAINT, GLASS, TYRE, RIM, TRIM, LAMP, TAIL, PLATE, UNDER, BARK, LEAF, LEAF2, STONE, SOIL, ROOF_W, SIGN, CHROME, GRANITE, GRANITE2, LICHEN = range(20)

COLOURS = {
    PAINT: (228, 228, 228),
    GLASS: (38, 48, 58),
    TYRE: (30, 30, 32),
    RIM: (150, 152, 156),
    TRIM: (44, 45, 48),
    LAMP: (236, 232, 214),
    TAIL: (170, 30, 26),
    PLATE: (224, 222, 210),
    UNDER: (36, 36, 38),
    BARK: (82, 66, 52),
    LEAF: (62, 98, 40),
    LEAF2: (96, 124, 52),
    STONE: (168, 164, 156),
    SOIL: (64, 50, 38),
    ROOF_W: (214, 214, 208),
    SIGN: (40, 40, 44),
    CHROME: (180, 182, 186),
    GRANITE: (178, 156, 146),
    GRANITE2: (150, 136, 130),
    LICHEN: (150, 150, 118),
}


def along(p, a, b):
    """Where `p` is between `a` and `b` on x, 0 to 1."""
    return np.clip((p[:, 0] - a) / (b - a), 0.0, 1.0)


# ---- the trees -----------------------------------------------------------------------

def tree(seed):
    """A street tree: a trunk with a flare at its foot, three or four
    boughs into a crown of lumps of leaves, no wider than a metre and a
    tenth from the trunk and from two and a half metres to five and a
    quarter (the rules' crown is a metre each way, 2.5 to 5.2 m up)."""
    rng = np.random.default_rng(seed)
    lean = (rng.uniform(-0.05, 0.05), rng.uniform(-0.05, 0.05))
    lumps = [((0.0, 3.5, 0.0), 0.85)]
    for k in range(9):
        a = k / 9 * math.tau + rng.uniform(-0.25, 0.25)
        out = rng.uniform(0.5, 0.62)
        up = rng.uniform(2.85, 4.2)
        lumps.append(((out * math.cos(a), up, out * math.sin(a)), rng.uniform(0.46, 0.6)))
    lumps.append(((rng.uniform(-0.1, 0.1), 4.6, rng.uniform(-0.1, 0.1)), 0.55))
    boughs = []
    for k in range(4):
        a = k / 4 * math.tau + rng.uniform(-0.4, 0.4)
        h = rng.uniform(1.9, 2.5)
        boughs.append(((lean[0] * h, h, lean[1] * h),
                       (0.55 * math.cos(a), h + rng.uniform(0.8, 1.2), 0.55 * math.sin(a))))

    def f(p):
        y = p[:, 1]
        top = (lean[0] * 2.7, 2.7, lean[1] * 2.7)
        trunk = cone(p, (0, 0, 0), top, 0.19, 0.11)
        trunk = smin(trunk, cone(p, (0, -0.02, 0), (0, 0.35, 0), 0.27, 0.14), 0.12)
        for a, b in boughs:
            trunk = smin(trunk, cone(p, a, b, 0.075, 0.035), 0.06)
        # Bark: ridges up the trunk.
        trunk = trunk - 0.012 * (noise(p * np.array([1.0, 0.18, 1.0], F), 0.05, seed) - 0.5)
        out = Field(p, trunk, BARK)
        crown = np.full(len(p), 1e3, F)
        for c, r in lumps:
            crown = smin(crown, sphere(p, c, r), 0.3)
        # Lumpy, as leaves are, and gaps between the lumps.
        crown = crown - 0.22 * (fbm(p, 0.75, 3, seed + 1) - 0.5) - 0.08 * (noise(p, 0.22, seed + 2) - 0.5)
        # No wider than the rules' crown allows, and not below it.
        crown = smax(crown, length_xz(p) - 1.15, 0.1)
        crown = smax(crown, 2.3 - y, 0.15)
        out.add(crown, LEAF, 0.05)
        light = fbm(p, 0.5, 2, seed + 3) > 0.52
        out.paint((out.m == LEAF) & light, LEAF2)
        return out
    return f, (-1.25, -0.05, -1.25), (1.25, 5.45, 1.25), 0.035, 1500, 0.25


def length_xz(p):
    return np.sqrt(p[:, 0] ** 2 + p[:, 2] ** 2)


# ---- the vehicles --------------------------------------------------------------------

def wheels(p, out, xs, track, r, w):
    """Tyres and rims at `xs` along, `track` either side of the middle."""
    for x in xs:
        for s in (-1, 1):
            c = (x, r, s * track)
            out.add(cylinder(p, c, (0, 0, 1), r, w / 2, 0.05), TYRE, 0.01)
            out.cut(cylinder(p, (x, r, s * (track + w / 2)), (0, 0, 1), r * 0.62, 0.025, 0.01), 0.01, RIM)
            out.add(cylinder(p, (x, r, s * (track + w / 2 - 0.03)), (0, 0, 1), r * 0.25, 0.02, 0.01), RIM, 0.01)


def car_field(p):
    """A small car 4.2 m long, 1.8 wide, 1.42 high (the rules' body is
    4.2 by 1.8 from 0.15 to 0.9 m, its cabin 2.2 by 1.6 to 1.4)."""
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    # The body: a rounded box, its bonnet sloping down to the front and
    # its boot a little, its sides tucked in at the bottom.
    body = box(p, (0, 0.58, 0), (2.08, 0.32, 0.88), 0.16)
    body = smax(body, plane(p, (0.07, 1, 0), (1.3, 0.9, 0)), 0.04)
    body = smax(body, plane(p, (-0.05, 1, 0), (-1.5, 0.9, 0)), 0.04)
    body = smax(body, plane(p, (0, -1, 0.35), (0, 0.32, 0.9)), 0.05)
    body = smax(body, plane(p, (0, -1, -0.35), (0, 0.32, -0.9)), 0.05)
    # The cabin: narrower at its roof, raked at the screen and the back,
    # over the rules' cabin in two steps (`Free::car`).
    cab = box(p, (0.0, 1.12, 0), (1.12, 0.32, 0.84), 0.12)
    cab = smax(cab, plane(p, (0.55, 1, 0), (0.76, 1.12, 0)), 0.06)
    cab = smax(cab, plane(p, (-0.55, 1, 0), (-0.76, 1.12, 0)), 0.06)
    cab = smax(cab, plane(p, (0, 1, 2.6), (0, 1.0, 0.86)), 0.06)
    cab = smax(cab, plane(p, (0, 1, -2.6), (0, 1.0, -0.86)), 0.06)
    cab = smax(cab, y - 1.42, 0.08)
    shell = smin(body, cab, 0.05)
    # The arches over the wheels.
    for wx in (-1.32, 1.3):
        shell = smax(shell, -cylinder(p, (wx, 0.32, 0), (0, 0, 1), 0.4, 1.2, 0.02), 0.03)
    out = Field(p, shell, PAINT)
    # The glass: a band round the cabin, the pillars left in paint.
    band = (y > 0.96) & (y < 1.36)
    pillar = (np.abs(x) < 0.05) | (np.abs(np.abs(x) - 0.62) < 0.05)
    out.paint((out.m == PAINT) & band & ~pillar & (shell > -0.03), GLASS)
    # The grille, the bumpers, the lamps, the mirrors.
    out.add(box(p, (2.08, 0.5, 0), (0.03, 0.08, 0.5), 0.02), TRIM, 0.01)
    out.add(box(p, (2.1, 0.32, 0), (0.05, 0.08, 0.86), 0.04), TRIM, 0.02)
    out.add(box(p, (-2.1, 0.34, 0), (0.05, 0.08, 0.86), 0.04), TRIM, 0.02)
    for s in (-1, 1):
        out.add(ellipsoid(p, (2.02, 0.66, s * 0.62), (0.07, 0.06, 0.16)), LAMP, 0.01)
        out.add(box(p, (-2.07, 0.7, s * 0.66), (0.03, 0.06, 0.14), 0.02), TAIL, 0.01)
        out.add(box(p, (0.78, 0.98, s * 0.93), (0.07, 0.05, 0.05), 0.02), PAINT, 0.01)
    out.add(box(p, (2.12, 0.46, 0), (0.01, 0.05, 0.2)), PLATE, 0.005)
    out.add(box(p, (-2.13, 0.5, 0), (0.01, 0.05, 0.2)), PLATE, 0.005)
    wheels(p, out, (-1.32, 1.3), 0.76, 0.31, 0.2)
    return out


def bus_field(p):
    """A town bus 12 m long, 2.6 wide, 3 high (the rules' 12 by 2.6 from
    0.2 to 2.8 m and its roof to 3), its doors on the +z side."""
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    body = box(p, (0, 1.6, 0), (5.98, 1.32, 1.28), 0.22)
    body = smax(body, plane(p, (0.12, 1, 0), (5.7, 2.85, 0)), 0.2)
    for wx in (-3.4, 3.9):
        body = smax(body, -cylinder(p, (wx, 0.45, 0), (0, 0, 1), 0.58, 1.6, 0.03), 0.04)
    out = Field(p, body, PAINT)
    # The windows down both sides, the screen, the doors.
    window = (y > 1.35) & (y < 2.45) & (x > -5.6) & (x < 5.5)
    posts = np.abs(((x + 5.6) % 2.2) - 1.1) > 1.03
    out.paint((out.m == PAINT) & window & ~posts & (np.abs(z) > 1.0), GLASS)
    screen = (x > 5.85) & (y > 1.2) & (y < 2.55) & (np.abs(z) < 1.12)
    out.paint((out.m == PAINT) & screen, GLASS)
    for dx in (4.6, 0.2):
        door = (np.abs(x - dx) < 0.6) & (y > 0.4) & (y < 2.45) & (z > 1.0)
        out.paint((out.m == PAINT) & door, GLASS)
    back = (x < -5.85) & (y > 1.7) & (y < 2.45) & (np.abs(z) < 1.0)
    out.paint((out.m == PAINT) & back, GLASS)
    # The sign over the screen, the lamps, the bumpers, the box on the roof.
    out.add(box(p, (5.97, 2.65, 0), (0.04, 0.12, 0.85), 0.02), SIGN, 0.01)
    for s in (-1, 1):
        out.add(ellipsoid(p, (5.95, 0.7, s * 1.0), (0.06, 0.08, 0.14)), LAMP, 0.01)
        out.add(box(p, (-5.98, 0.75, s * 1.05), (0.03, 0.18, 0.08), 0.02), TAIL, 0.01)
        out.add(box(p, (5.88, 2.3, s * 1.32), (0.1, 0.04, 0.04), 0.02), TRIM, 0.01)
    out.add(box(p, (6.0, 0.45, 0), (0.06, 0.12, 1.26), 0.04), TRIM, 0.02)
    out.add(box(p, (-6.0, 0.45, 0), (0.06, 0.12, 1.26), 0.04), TRIM, 0.02)
    out.add(box(p, (-1.0, 2.98, 0), (1.4, 0.1, 0.8), 0.06), ROOF_W, 0.03)
    wheels(p, out, (-3.4, 3.9), 1.1, 0.5, 0.3)
    return out


def van_field(p):
    """A van 5.4 m long, 2 wide, 2.4 high, its cab at −x and a rack on
    the roof at the back (the rules' 2 by 5.4 from 0.2 to 2.4 m and a
    rack to 2.6 over its last 1.5 m)."""
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    body = box(p, (0, 1.32, 0), (2.68, 1.08, 0.98), 0.14)
    # The cab: the bonnet low at the front, the screen raked.
    body = smax(body, plane(p, (-0.55, 1, 0), (-2.0, 2.3, 0)), 0.12)
    body = smax(body, plane(p, (-1.0, 0.35, 0), (-2.66, 1.0, 0)), 0.1)
    for wx in (-1.75, 1.75):
        body = smax(body, -cylinder(p, (wx, 0.36, 0), (0, 0, 1), 0.44, 1.2, 0.02), 0.03)
    out = Field(p, body, PAINT)
    screen = (x < -1.6) & (x > -2.6) & (y > 1.45) & (y < 2.2) & (np.abs(z) < 0.9)
    out.paint((out.m == PAINT) & screen, GLASS)
    side = (x > -1.85) & (x < -1.05) & (y > 1.45) & (y < 2.05) & (np.abs(z) > 0.9)
    out.paint((out.m == PAINT) & side, GLASS)
    for s in (-1, 1):
        out.add(ellipsoid(p, (-2.62, 0.78, s * 0.72), (0.06, 0.07, 0.14)), LAMP, 0.01)
        out.add(box(p, (2.69, 0.9, s * 0.86), (0.02, 0.16, 0.06), 0.015), TAIL, 0.01)
        out.add(box(p, (-1.62, 1.75, s * 1.02), (0.06, 0.07, 0.04), 0.02), TRIM, 0.01)
    # The rear doors' seam, the bumpers, the grille, the plates.
    out.cut(box(p, (2.68, 1.3, 0), (0.05, 0.95, 0.006)), 0.004, TRIM)
    out.add(box(p, (-2.72, 0.42, 0), (0.06, 0.1, 0.96), 0.04), TRIM, 0.02)
    out.add(box(p, (2.72, 0.42, 0), (0.06, 0.1, 0.96), 0.04), TRIM, 0.02)
    out.add(box(p, (-2.7, 0.75, 0), (0.02, 0.1, 0.45), 0.02), TRIM, 0.01)
    out.add(box(p, (-2.79, 0.42, 0), (0.01, 0.05, 0.2)), PLATE, 0.005)
    # The rack: two rails and bars across, on feet.
    for s in (-1, 1):
        out.add(capsule(p, (1.2, 2.55, s * 0.85), (2.6, 2.55, s * 0.85), 0.025), CHROME, 0.01)
        for fx in (1.3, 2.5):
            out.add(capsule(p, (fx, 2.38, s * 0.85), (fx, 2.55, s * 0.85), 0.02), CHROME, 0.01)
    for bx in (1.4, 1.9, 2.4):
        out.add(capsule(p, (bx, 2.56, -0.85), (bx, 2.56, 0.85), 0.018), CHROME, 0.008)
    wheels(p, out, (-1.75, 1.75), 0.84, 0.35, 0.24)
    return out


# ---- planters and hedges -------------------------------------------------------------

def planter():
    """A planter of concrete 1.6 m square and half a metre high, with a
    shrub in it to 1.1 m (the rules' 1.6 by 0.5 and a shrub 1.4 square
    to 1.1)."""
    def f(p):
        y = p[:, 1]
        trough = box(p, (0, 0.25, 0), (0.8, 0.25, 0.8), 0.03)
        trough = smax(trough, -box(p, (0, 0.5, 0), (0.7, 0.08, 0.7), 0.02), 0.01)
        out = Field(p, trough, STONE)
        out.add(box(p, (0, 0.4, 0), (0.71, 0.03, 0.71), 0.01), SOIL, 0.005)
        shrub = ellipsoid(p, (0, 0.72, 0), (0.68, 0.4, 0.68))
        shrub = smin(shrub, ellipsoid(p, (0.2, 0.82, -0.15), (0.42, 0.3, 0.42)), 0.15)
        shrub = shrub - 0.12 * (fbm(p, 0.35, 3, 41) - 0.5) - 0.04 * (noise(p, 0.1, 42) - 0.5)
        shrub = smax(shrub, np.maximum(np.abs(p[:, 0]), np.abs(p[:, 2])) - 0.74, 0.05)
        shrub = smax(shrub, 0.42 - y, 0.02)
        out.add(shrub, LEAF, 0.03)
        light = fbm(p, 0.3, 2, 43) > 0.5
        out.paint((out.m == LEAF) & light, LEAF2)
        return out
    return f, (-0.9, -0.05, -0.9), (0.9, 1.25, 0.9), 0.03, 700, 0.12


def hedge():
    """A piece of hedge 1.25 m long, 0.8 deep and a metre high, which the
    page lays end to end along a hedge (the rules' a metre high)."""
    def f(p):
        y = p[:, 1]
        d = box(p, (0, 0.5, 0), (0.68, 0.5, 0.42), 0.14)
        d = d - 0.09 * (fbm(p, 0.32, 3, 51) - 0.5) - 0.035 * (noise(p, 0.09, 52) - 0.5)
        d = smax(d, -y, 0.02)
        out = Field(p, d, LEAF)
        light = fbm(p, 0.28, 2, 53) > 0.52
        out.paint(light, LEAF2)
        return out
    return f, (-0.8, -0.05, -0.55), (0.8, 1.15, 0.55), 0.032, 320, 0.12


# ---- the bike (Arena 19) -------------------------------------------------------------

# Where its parts are, in its frame: x along it (the front wheel ahead),
# z across it. The page seats a rider by the same numbers
# (`rig::ride`): the saddle's top 0.935 m up, 0.19 m behind the cranks'
# axle, the grips 0.99 m up and 0.21 m ahead of it, 0.29 m either side.
BIKE_HUB_F, BIKE_HUB_R, BIKE_R = (0.53, 0.34, 0.0), (-0.52, 0.34, 0.0), 0.34
BIKE_BB = (0.0, 0.30, 0.0)
BIKE_SEAT = (-0.14, 0.74, 0.0)
BIKE_CRANK = 0.17


def bike_field(p):
    """A town bike 1.75 m long, its wheels 0.68 m across, with a high bar
    swept back to the rider: the frame its paint, the rest its bar,
    saddle and chainring, and its wheels (`wheel`). The cranks and pedals
    are a shape of their own (`cranks_field`) that the page turns as the
    rider pedals."""
    head_lo, head_hi = (0.43, 0.66, 0.0), (0.39, 0.84, 0.0)
    seat, bb = BIKE_SEAT, BIKE_BB
    out = Field(p, np.full(len(p), 1e3, F), PAINT)
    tube = lambda a, b, rr: capsule(p, a, b, rr)
    d = tube(head_lo, head_hi, 0.024)
    d = smin(d, tube((0.41, 0.76, 0), seat, 0.019), 0.01)
    d = smin(d, tube(head_lo, bb, 0.024), 0.01)
    d = smin(d, tube(bb, (seat[0] - 0.01, seat[1] + 0.04, 0), 0.021), 0.01)
    for s in (-1, 1):
        d = smin(d, tube((bb[0], bb[1], 0.03 * s), (BIKE_HUB_R[0], BIKE_HUB_R[1], 0.055 * s), 0.012), 0.008)
        d = smin(d, tube((seat[0], seat[1] - 0.02, 0.02 * s), (BIKE_HUB_R[0], BIKE_HUB_R[1], 0.055 * s), 0.011), 0.008)
        d = smin(d, tube((head_lo[0] + 0.01, head_lo[1] - 0.02, 0.03 * s), (BIKE_HUB_F[0], BIKE_HUB_F[1], 0.05 * s), 0.014), 0.008)
    out.add(d, PAINT, 0.004)
    # (The wheels are not of the field: round and thin, a surface of it
    # takes thousands of triangles. They are laid as polygons, `wheel`.)
    # The stem, the bar swept back and its grips; the saddle on its post;
    # the chainring.
    out.add(tube(head_hi, (0.36, 0.98, 0), 0.017), CHROME, 0.004)
    out.add(tube((0.34, 0.99, -0.21), (0.34, 0.99, 0.21), 0.013), CHROME, 0.004)
    for s in (-1, 1):
        out.add(tube((0.34, 0.99, 0.2 * s), (0.25, 0.99, 0.27 * s), 0.013), CHROME, 0.004)
        out.add(tube((0.26, 0.99, 0.265 * s), (0.17, 0.99, 0.30 * s), 0.019), TRIM, 0.003)
    out.add(tube((seat[0] - 0.01, seat[1] + 0.04, 0), (seat[0] - 0.03, seat[1] + 0.14, 0), 0.014), CHROME, 0.003)
    out.add(ellipsoid(p, (seat[0] - 0.05, seat[1] + 0.165, 0), (0.13, 0.03, 0.08)), TRIM, 0.01)
    out.add(torus(p, (bb[0], bb[1], 0.06), rot(rx=math.pi / 2), 0.09, 0.007), CHROME, 0.002)
    out.add(cylinder(p, bb, (0, 0, 1), 0.03, 0.05, 0.006), RIM, 0.002)
    return out


# ---- polygons: what is round and thin -----------------------------------------------

def ring(c, R, r, seg, sides, stuff, flat=1.0):
    """A ring about the axis z through `c`, `R` to the middle of its tube,
    the tube `r` thick (`flat` times that across the ring's plane):
    corners, normals, stuffs, triangles."""
    u = np.arange(seg) / seg * math.tau
    v = np.arange(sides) / sides * math.tau
    U, Vv = np.meshgrid(u, v, indexing='ij')
    rad = R + r * np.cos(Vv)
    P = np.stack([c[0] + rad * np.cos(U), c[1] + rad * np.sin(U), c[2] + r * flat * np.sin(Vv)], -1)
    N = np.stack([np.cos(Vv) * np.cos(U) * flat, np.cos(Vv) * np.sin(U) * flat, np.sin(Vv)], -1)
    N /= np.linalg.norm(N, axis=-1, keepdims=True)
    i = np.arange(seg)[:, None]
    j = np.arange(sides)[None, :]
    a = i * sides + j
    b = ((i + 1) % seg) * sides + j
    c2 = ((i + 1) % seg) * sides + (j + 1) % sides
    d = i * sides + (j + 1) % sides
    T = np.concatenate([np.stack([a, b, c2], -1).reshape(-1, 3), np.stack([a, c2, d], -1).reshape(-1, 3)])
    return P.reshape(-1, 3), N.reshape(-1, 3), np.full(seg * sides, stuff), T


def rod(a, b, r, sides, stuff):
    """A round bar from `a` to `b`, `r` thick, its ends open."""
    a, b = np.array(a, float), np.array(b, float)
    ax = (b - a) / np.linalg.norm(b - a)
    side = np.cross(ax, [0.0, 0.0, 1.0] if abs(ax[2]) < 0.9 else [1.0, 0.0, 0.0])
    side /= np.linalg.norm(side)
    up = np.cross(ax, side)
    t = np.arange(sides) / sides * math.tau
    N = np.cos(t)[:, None] * side + np.sin(t)[:, None] * up
    P = np.concatenate([a + r * N, b + r * N])
    k = np.arange(sides)
    k1 = (k + 1) % sides
    T = np.concatenate([np.stack([k, k1, sides + k1], -1), np.stack([k, sides + k1, sides + k], -1)])
    return P, np.concatenate([N, N]), np.full(2 * sides, stuff), T


def plate(c, half, stuff):
    """A box about `c`, `half` across, its faces flat."""
    P, N, T = [], [], []
    for axis in range(3):
        for sgn in (-1.0, 1.0):
            n = np.zeros(3)
            n[axis] = sgn
            u, w = [k for k in range(3) if k != axis]
            base = len(P)
            for du, dw in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                q = np.array(c, float)
                q[axis] += sgn * half[axis]
                q[u] += du * half[u]
                q[w] += dw * half[w]
                P.append(q)
                N.append(n)
            T += [[base, base + 1, base + 2], [base, base + 2, base + 3]]
    return np.array(P), np.array(N), np.full(len(P), stuff), np.array(T)


def joined(*parts):
    """Polygons laid together as one, with what each corner's hollow lets
    in: all of it."""
    V, N, S, T, at = [], [], [], [], 0
    for P, Nn, Ss, Tt in parts:
        V.append(P)
        N.append(Nn)
        S.append(Ss)
        T.append(Tt + at)
        at += len(P)
    V = np.concatenate(V).astype(F)
    return V, np.concatenate(N).astype(F), np.concatenate(S).astype(np.int16), np.ones(len(V), F), np.concatenate(T)


def wheel(c, near):
    """A bike's wheel about `c`: its tyre, rim, hub and, near, spokes."""
    if not near:
        return [ring(c, BIKE_R - 0.025, 0.025, 14, 4, TYRE)]
    out = [
        ring(c, BIKE_R - 0.025, 0.025, 36, 7, TYRE),
        ring(c, BIKE_R - 0.052, 0.011, 36, 4, RIM, 1.6),
        rod((c[0], c[1], -0.055), (c[0], c[1], 0.055), 0.028, 10, RIM),
    ]
    for k in range(16):
        a = k / 16 * math.tau
        e = (c[0] + 0.29 * math.cos(a), c[1] + 0.29 * math.sin(a), 0.0)
        out.append(rod((c[0], c[1], 0.035 if k % 2 else -0.035), e, 0.0032, 3, CHROME))
    return out


def bike_far():
    """The bike as seen from far off: a few polygons for its frame, wheels,
    bar and saddle. Its paint, and the rest."""
    seat, bb = BIKE_SEAT, BIKE_BB
    head_lo, head_hi = (0.43, 0.66, 0.0), (0.39, 0.84, 0.0)
    paint = [
        rod(head_lo, head_hi, 0.026, 4, PAINT),
        rod((0.41, 0.76, 0), seat, 0.022, 4, PAINT),
        rod(head_lo, bb, 0.026, 4, PAINT),
        rod(bb, (seat[0] - 0.01, seat[1] + 0.04, 0), 0.024, 4, PAINT),
        rod(bb, BIKE_HUB_R, 0.02, 4, PAINT),
        rod(seat, BIKE_HUB_R, 0.018, 4, PAINT),
        rod(head_lo, BIKE_HUB_F, 0.02, 4, PAINT),
    ]
    rest = wheel(BIKE_HUB_F, False) + wheel(BIKE_HUB_R, False) + [
        rod(head_hi, (0.36, 0.98, 0), 0.018, 4, CHROME),
        rod((0.34, 0.99, -0.21), (0.34, 0.99, 0.21), 0.016, 4, CHROME),
        rod((0.34, 0.99, -0.2), (0.2, 0.99, -0.3), 0.02, 4, TRIM),
        rod((0.34, 0.99, 0.2), (0.2, 0.99, 0.3), 0.02, 4, TRIM),
        rod((seat[0] - 0.01, seat[1] + 0.04, 0), (seat[0] - 0.03, seat[1] + 0.14, 0), 0.015, 4, CHROME),
        plate((seat[0] - 0.05, seat[1] + 0.165, 0), (0.12, 0.03, 0.07), TRIM),
    ]
    return joined(*paint), joined(*rest)


def bike():
    """The bike's shapes, near and far: the paint and the rest of it."""
    f, cell = bike_field, 0.007
    V, T = mesh(f, (-0.6, 0.18, -0.36), (0.6, 1.15, 0.36), cell)
    V = project(f, V, cell * 0.25)
    S = f(V).m
    V, T, S = reduce(V, T, S, 900, cell * TOL)
    V, N, S, ao = finish(f, V, T, cell * 0.25, 0.05)
    painted = (S == PAINT)[T].sum(axis=1) >= 2
    keep = T[~painted]
    Wv, Wn, Ws, Wao, Wt = joined(*(wheel(BIKE_HUB_F, True) + wheel(BIKE_HUB_R, True)))
    rest = (np.concatenate([V, Wv]), np.concatenate([N, Wn]), np.concatenate([S, Ws]),
            np.concatenate([ao, Wao]), np.concatenate([keep, Wt + len(V)]))
    near = [coloured('bike_paint', V, N, S, ao, T[painted]), coloured('bike_rest', *rest, rest=True)]
    (pv, pn, ps, pao, pt), (rv, rn, rs, rao, rt) = bike_far()
    far = [coloured('bike_paint_far', pv, pn, ps, pao, pt), coloured('bike_rest_far', rv, rn, rs, rao, rt, rest=True)]
    return near, far


def cranks_field(p):
    """The cranks and their pedals, about the axle, as they stand when the
    page has turned them by nothing: the right one ahead and up."""
    bb = BIKE_BB
    out = Field(p, np.full(len(p), 1e3, F), CHROME)
    for s, a in ((1, 0.6), (-1, 0.6 + math.pi)):
        e = (bb[0] + BIKE_CRANK * math.cos(a), bb[1] + BIKE_CRANK * math.sin(a), 0.08 * s)
        out.add(capsule(p, (bb[0], bb[1], 0.07 * s), e, 0.011), CHROME, 0.003)
        out.add(box(p, (e[0], e[1], 0.13 * s), (0.045, 0.011, 0.04), 0.005), TRIM, 0.003)
    return out


# ---- skis (Arena 30) -------------------------------------------------------------------

# A ski's line from its tail to its tip, along x (y up), and how wide and
# thick it is; a pole from its tip at the foot up y to its grip.
SKI_LINE = [(-0.82, 0.012), (-0.7, 0.01), (0.6, 0.01), (0.7, 0.013), (0.78, 0.026),
            (0.84, 0.048), (0.88, 0.072), (0.9, 0.092)]
SKI_W, SKI_T = 0.072, 0.02
POLE_LONG = 1.25


def swept(line, w, t, stuff):
    """A bar of `w` across (z) and `t` thick swept along `line` in x and
    y, its four sides flat each and its ends shut."""
    pts = [np.array([x, y, 0.0]) for x, y in line]
    frames = []
    for k, q in enumerate(pts):
        a = pts[max(k - 1, 0)]
        b = pts[min(k + 1, len(pts) - 1)]
        d = (b - a) / np.linalg.norm(b - a)
        up = np.array([-d[1], d[0], 0.0])
        frames.append((q, d, up))
    across = np.array([0.0, 0.0, 1.0])
    P, N, T = [], [], []
    # The four sides: over, under, and the two edges.
    for (sa, sb, nsign, nkind) in ((1, 1, 1, 'up'), (-1, -1, -1, 'up'), (1, -1, 1, 'z'), (-1, 1, -1, 'z')):
        base = len(P)
        for q, d, up in frames:
            for e in (-1, 1):
                if nkind == 'up':
                    c = q + sa * up * t / 2 + e * across * w / 2
                    n = nsign * up
                else:
                    c = q + nsign * across * w / 2 + e * up * t / 2
                    n = nsign * across
                P.append(c)
                N.append(n)
        for k in range(len(frames) - 1):
            i0, i1 = base + 2 * k, base + 2 * k + 2
            if nsign > 0:
                T += [[i0, i1, i1 + 1], [i0, i1 + 1, i0 + 1]]
            else:
                T += [[i0, i1 + 1, i1], [i0, i0 + 1, i1 + 1]]
    # The ends.
    for (q, d, up), sgn in ((frames[0], -1), (frames[-1], 1)):
        base = len(P)
        for du, dz in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            P.append(q + du * up * t / 2 + dz * across * w / 2)
            N.append(sgn * d)
        T += [[base, base + 1, base + 2], [base, base + 2, base + 3]] if sgn > 0 else \
             [[base, base + 2, base + 1], [base, base + 3, base + 2]]
    return np.array(P), np.array(N), np.full(len(P), stuff), np.array(T)


def ski(near):
    """A ski, its tip ahead along x: painted, and its binding dark."""
    parts = [swept(SKI_LINE, SKI_W, SKI_T, PAINT),
             plate((0.0, 0.045, 0.0), (0.13, 0.025, 0.038), TRIM)]
    if near:
        parts.append(plate((-0.2, 0.05, 0.0), (0.05, 0.03, 0.036), TRIM))
    return joined(*parts)


def pole(near):
    """A pole from its tip up y: its shaft, the basket a hand over its
    tip and the grip at its top."""
    sides = 6 if near else 4
    parts = [rod((0, 0, 0), (0, POLE_LONG - 0.15, 0), 0.0085, sides, CHROME),
             rod((0, POLE_LONG - 0.17, 0), (0, POLE_LONG, 0), 0.016, sides, TRIM)]
    P, N, S, T = ring((0.0, 0.0, 0.09), 0.045, 0.005, 12 if near else 6, 3, TRIM)
    # (The ring is made about z: turned to lie about the pole's y.)
    parts.append((P[:, [0, 2, 1]], N[:, [0, 2, 1]], S, T[:, ::-1]))
    return joined(*parts)


def skis():
    """A pair of skis' shapes, near and far: a ski, and a pole."""
    near = [coloured('ski', *ski(True)), coloured('pole', *pole(True))]
    far = [coloured('ski_far', *ski(False)), coloured('pole_far', *pole(False))]
    return near, far


def stone(c, half, ch, stuff):
    """A slab of stone about `c`, `half` across, its edges cut off `ch`
    deep: its six faces, twelve bevels and eight corners, each flat."""
    c = np.array(c, float)
    h = np.array(half, float)
    P, N, T = [], [], []

    def poly(pts, n):
        base = len(P)
        n = np.array(n, float)
        n /= np.linalg.norm(n)
        for q in pts:
            P.append(c + np.array(q, float))
            N.append(n)
        for k in range(1, len(pts) - 1):
            T.append([base, base + k, base + k + 1])

    def at(sx, sy, sz, inx, iny, inz):
        return (sx * (h[0] - ch * inx), sy * (h[1] - ch * iny), sz * (h[2] - ch * inz))

    for axis in range(3):
        for sg in (-1, 1):
            u, w = [k for k in range(3) if k != axis]
            pts = []
            for du, dw in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                s3 = [0, 0, 0]
                ins = [1, 1, 1]
                s3[axis], s3[u], s3[w] = sg, du, dw
                ins[axis] = 0
                pts.append(at(*s3, *ins))
            n = [0, 0, 0]
            n[axis] = sg
            poly(pts, n)
    # The bevels: between face a (sign sa) and face b (sign sb).
    for a_ in range(3):
        for b_ in range(a_ + 1, 3):
            o = 3 - a_ - b_
            for sa in (-1, 1):
                for sb in (-1, 1):
                    pts = []
                    for so, (ia, ib) in ((-1, (0, 1)), (1, (0, 1)), (1, (1, 0)), (-1, (1, 0))):
                        s3 = [0, 0, 0]
                        ins = [0, 0, 0]
                        s3[a_], s3[b_], s3[o] = sa, sb, so
                        ins[a_], ins[b_], ins[o] = ia, ib, 1
                        pts.append(at(*s3, *ins))
                    n = [0, 0, 0]
                    n[a_], n[b_] = sa, sb
                    poly(pts, n)
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                pts = [at(sx, sy, sz, 0, 1, 1), at(sx, sy, sz, 1, 0, 1), at(sx, sy, sz, 1, 1, 0)]
                poly(pts, [sx, sy, sz])
    return np.array(P), np.array(N), np.full(len(P), stuff), np.array(T)


def cairn():
    """The shapes of a cairn of the archipelago (Arena 31), near and far:
    slabs of granite laid square, two to a course and each course
    crosswise to the one under it, as a wall is laid, filling the rules'
    block (1.5 by 1.5 by 2.4) to its edges up to over the height of a
    head on the skerry (2.1 m), so that what stops a figure or a shot is
    what is seen; a smaller stone on the top. Their edges are cut off,
    and some are greyer than others or have lichen on them. Made of
    polygons, as a slab is flat: sculpted, it was five thousand
    triangles."""
    rng = np.random.default_rng(31)
    E = 0.76                     # the slabs' outer faces, from the middle
    tops = (0.0, 0.46, 0.88, 1.28, 1.7, 2.12)
    slabs = []
    for i in range(len(tops) - 1):
        y0, y1 = tops[i], tops[i + 1]
        cut = rng.uniform(-0.18, 0.18)
        for side in (-1, 1):
            lo, hi = (-E, cut - 0.01) if side < 0 else (cut + 0.01, E)
            mid, half = (lo + hi) / 2, (hi - lo) / 2
            stuff = (GRANITE, GRANITE, GRANITE2, LICHEN)[int(rng.integers(0, 4))]
            if i % 2 == 0:
                slabs.append(((mid, (y0 + y1) / 2, 0.0), (half, (y1 - y0) / 2, E), stuff))
            else:
                slabs.append(((0.0, (y0 + y1) / 2, mid), (E, (y1 - y0) / 2, half), stuff))
    slabs.append(((0.03, 2.26, -0.02), (0.42, 0.14, 0.38), GRANITE2))
    near = joined(*[stone(c, h, 0.035, st) for c, h, st in slabs])
    far = joined(*[plate(c, h, st) for c, h, st in slabs])
    return [coloured('cairn', *near)], [coloured('cairn_far', *far)]


# ---- the file ------------------------------------------------------------------------

def vehicle(field, lo, hi, cell, target):
    return field, lo, hi, cell, target, 0.15, True


# Each job: its names (a vehicle is two shapes, its paint and the rest),
# and what makes its field, its box, its cell, how many triangles it is
# thinned towards (it stops before, where thinning more would move its
# surface more than TOL cells) and how far its hollows reach for their
# shade.
JOBS = [
    (('tree_a',), lambda: tree(7)),
    (('tree_b',), lambda: tree(23)),
    (('car_paint', 'car_rest'), lambda: vehicle(car_field, (-2.25, -0.03, -1.05), (2.25, 1.55, 1.05), 0.024, 2400)),
    (('bus_paint', 'bus_rest'), lambda: vehicle(bus_field, (-6.2, -0.03, -1.45), (6.2, 3.2, 1.45), 0.045, 4000)),
    (('van_paint', 'van_rest'), lambda: vehicle(van_field, (-2.9, -0.03, -1.15), (2.9, 2.75, 1.15), 0.032, 2600)),
    (('planter',), planter),
    (('hedge',), hedge),
    (('bike_paint', 'bike_rest'), lambda: ('made', bike)),
    (('bike_cranks',), lambda: (cranks_field, (-0.26, 0.04, -0.2), (0.26, 0.56, 0.2), 0.006, 260, 0.03)),
    (('ski', 'pole'), lambda: ('made', skis)),
    (('cairn',), lambda: ('made', cairn)),
]


def coloured(name, V, N, S, ao, T, rest=False):
    used = np.unique(T)
    remap = -np.ones(len(V), np.int64)
    remap[used] = np.arange(len(used))
    V, N, S, ao, T = V[used], N[used], S[used], ao[used], remap[T]
    col = np.array([COLOURS[int(s)] for s in S], float)
    if rest:
        col[S == PAINT] = COLOURS[TRIM]
    col = col * ao[:, None]
    return name, V, N, np.clip(np.round(col), 0, 255).astype(np.uint8), T


# A prop seen from far off (`props::FAR`) is drawn as a coarser shape of
# itself: thinned towards a fifth, to many times the tolerance.
FAR_SHARE = 5
FAR_TOL = 6.0


def shaped(names, f, V, T, S, cell, ao_reach, split):
    V, N, S, ao = finish(f, V, T, cell * 0.25, ao_reach)
    if not split:
        return [coloured(names[0], V, N, S, ao, T)]
    # A vehicle in two: a triangle with two corners of paint or three is
    # the paint's, the rest the rest's. A corner of paint in the rest, at
    # the edge of a window, is dark there, as the rubber about the glass
    # is.
    painted = (S == PAINT)[T].sum(axis=1) >= 2
    return [
        coloured(names[0], V, N, S, ao, T[painted]),
        coloured(names[1], V, N, S, ao, T[~painted], rest=True),
    ]


def build(k):
    """The shapes of job `k` as they are seen near, and as from far off."""
    names, make = JOBS[k]
    spec = make()
    # (The bike is made of polygons as well as of its field: it makes its
    # shapes itself.)
    if spec[0] == 'made':
        return spec[1]()
    f, lo, hi, cell, target, ao_reach = spec[:6]
    split = len(spec) > 6
    V, T = mesh(f, lo, hi, cell)
    V = project(f, V, cell * 0.25)
    S = f(V).m
    V, T, S = reduce(V, T, S, target, cell * TOL)
    near = shaped(names, f, V, T, S, cell, ao_reach, split)
    # (A vehicle's windows keep their edges: let go, they fray.)
    Vf, Tf, Sf = reduce(V, T, S, max(len(T) // FAR_SHARE, 120), cell * FAR_TOL, keep_edges=split)
    far = shaped([n + '_far' for n in names], f, Vf, Tf, Sf, cell, ao_reach, split)
    return near, far


def octa(n):
    n = n / np.abs(n).sum(1, keepdims=True)
    x, y, z = n[:, 0], n[:, 1], n[:, 2]
    ox = np.where(z >= 0, x, (1 - np.abs(y)) * np.sign(x + 1e-30))
    oy = np.where(z >= 0, y, (1 - np.abs(x)) * np.sign(y + 1e-30))
    return np.clip(np.round(np.stack([ox, oy], 1) * 127), -127, 127).astype(np.int8)


def pack(built):
    out = bytearray(b'VYP1')
    out += struct.pack('<B', len(built))
    for name, V, N, C, T in built:
        assert len(V) < 65536 and len(T) < 65536, name
        half = float(np.abs(V).max()) * 1.001
        out += struct.pack('<fHH', half, len(V), len(T))
        rec = np.zeros(len(V), dtype=[('p', '<i2', 3), ('n', 'i1', 2), ('c', 'u1', 3)])
        rec['p'] = np.clip(np.round(V / half * 32767), -32767, 32767).astype('<i2')
        rec['n'] = octa(N.astype(np.float64))
        rec['c'] = C
        out += rec.tobytes()
        out += T.astype('<u2').tobytes()
    return bytes(out)


def main():
    with Pool() as pool:
        jobs = pool.map(build, range(len(JOBS)))
    # The near shapes, then the far ones in the same order.
    built = [shape for near, _ in jobs for shape in near] + [shape for _, far in jobs for shape in far]
    data = pack(built)
    OUT.write_bytes(data)
    for name, V, N, C, T in built:
        print(f'  {name}: {len(V)} corners, {len(T)} triangles')
    tris = sum(len(b[4]) for b in built)
    print(f'{OUT.name}: {len(built)} shapes, {tris} triangles, {len(data)} bytes')


if __name__ == '__main__':
    main()
