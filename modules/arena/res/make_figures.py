#!/usr/bin/env python3
"""Arena's figures: six agents, three to a side, sculpted.

    python3 modules/arena/res/make_figures.py

writes modules/arena/res/figurer.vyf.

Each part of a body (`models::part`: the hips, the chest, the head, an
arm's upper half and its forearm, a hand, a thigh, a shin, a boot, the
helmet) is a distance field (figsdf.py): round shapes for the body
under the clothes, blended into each other as flesh is, and over them
the clothes as layers worn on it with their folds and seams, and the
gear (plates, pouches, straps, a radio, a pack). The field is turned
into a fine surface, thinned where it is flat, and its corners put on
the field again with its normals; each corner keeps what it is made of,
its stuff, and how much a hollow about it shuts out the sky.

The page colours each stuff by the agent who wears it
(`models::PALETTES`): the geometry of a part is shared by the agents
whose part has the same shape, and the file holds each shape once.

Lengths are metres in the part's own frame as the rig hangs it
(`rig.rs`): y up, +z the way the figure faces, +x its right. A limb
runs from its joint along −y; it is the right one, and the rig draws
the left one mirrored. The hand is a left hand (its thumb on −x, the
palm facing +z, the fingers along −y), closed about what it holds, as
`models::FINGERS` bends its fingers; the rig mirrors it for the right.

The file (little-endian):

    "VYF2", u8 shapes, u8 agents, u8 parts
    per agent: u8 shape per part (255: none)
    the shapes: first each as it is seen near, then each again, in the
        same order, as it is seen from far off (`FAR_SHARE`): shape k's
        far one is k + shapes / 2
    per shape: u16 corners, u16 triangles, then per corner
        i16 x, y, z (1/32768 m), i8 normal (octahedral, 2), i16 u, v
        (1/4096), u8 stuff, u8 light (255: all of the sky)
    and u16 a, b, c per triangle.
"""

import math
import struct
import sys
from multiprocessing import Pool
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from figsdf import (  # noqa: E402
    F, Field, box, capsule, chain, cone, cylinder, cylinder_uv, ellipsoid, fbm,
    finish, mesh, noise, plane, reduce, rot, slab, smax, smin, sphere, torus, v3,
)

OUT = Path(__file__).resolve().parent / 'figurer.vyf'

# The thinning stops where the cheapest collapse left would move the
# surface more than this many cells on the mean (granskning 0085, fynd 1:
# with only a count to stop at, it made the boots' shafts a spike).
TOL = 1.6
# A figure seen from far off (`three::FIGURE_FAR`) is drawn with its parts
# thinned towards a fifth, to a few times the tolerance (granskning 0087,
# fynd 1: six figures in view were a sixth of a frame).
FAR_SHARE = 5
FAR_TOL = 9.0

# ---- what things are made of (`models::stuff`) ------------------------------------
SKIN, LIP, EYE, IRIS, HAIR, BROW = 0, 1, 2, 3, 4, 5
SHIRT, LEGS, VEST, POUCH, STRAP, ACCENT = 6, 7, 8, 9, 10, 11
GLOVE, BOOT, SOLE, BELT, METAL, HAT = 12, 13, 14, 15, 16, 17
SCARF, PAD, LENS, SHELL, DARK, LACE = 18, 19, 20, 21, 22, 23
SCARF2, SKIN_DEEP = 24, 25
STUFFS = 26

# ---- the parts (`models::part`) ------------------------------------------------------
PELVIS, CHEST, HEAD, HELMET, UPPER, FORE, HAND, THIGH, SHIN, BOOT_P, HAND_FORE, HEAD_BARE = range(12)
PARTS = 12

# The fingers (`models::FINGERS`): knuckle x, y; the three bones; radius;
# the bends at the three joints in degrees.
FINGERS = [
    (-0.027, -0.094, (0.044, 0.026, 0.021), 0.0092, (10.0, 48.0, 22.0)),
    (-0.009, -0.098, (0.048, 0.029, 0.023), 0.0096, (78.0, 84.0, 20.0)),
    (0.0095, -0.096, (0.045, 0.027, 0.022), 0.0092, (84.0, 72.0, 25.0)),
    (0.027, -0.088, (0.036, 0.021, 0.019), 0.0082, (76.0, 56.0, 35.0)),
]
ROUND_FIRST = (60.0, 84.0, 30.0)

# The agents, three to a side: what each wears.
AGENTS = [
    # The blue side.
    dict(team=0, head='headset', beard=None, chest='plates', arm='sleeve',
         fore='padded', hand='glove', thigh='cargo', shin='kneepad', pelvis='holster'),
    dict(team=0, head='beanie', beard='short', chest='softshell', arm='sleeve',
         fore='sleeve', hand='glove', thigh='cargo', shin='plain', pelvis='holster'),
    dict(team=0, head='cap', beard=None, chest='light', arm='sleeve',
         fore='sleeve', hand='glove', thigh='plain', shin='kneepad', pelvis='holster'),
    # The red side.
    dict(team=1, head='knit', beard=None, chest='rig', arm='band',
         fore='rolled', hand='glove', thigh='plain', shin='plain', pelvis='pouch'),
    dict(team=1, head='wrap', beard='short', chest='bandolier', arm='loose',
         fore='loose', hand='glove', thigh='cargo', shin='plain', pelvis='pouch'),
    dict(team=1, head='shaved', beard='full', chest='tee', arm='tee',
         fore='bare', hand='fingerless', thigh='plain', shin='kneepad', pelvis='pouch'),
    # The factions (Arena 24), two to each, after the six: what tells them
    # apart is what they wear, each its own chest and two heads; the limbs
    # are those above where they serve, coloured by the faction
    # (`figures::PALETTES`). The infiltrators: dark and close-fitting.
    dict(team=0, head='balaclava', beard=None, chest='stealth', arm='sleeve',
         fore='sleeve', hand='glove', thigh='cargo', shin='plain', pelvis='holster'),
    dict(team=0, head='hood', beard=None, chest='stealth', arm='sleeve',
         fore='sleeve', hand='glove', thigh='cargo', shin='plain', pelvis='holster'),
    # The barbarians: furs and leather on bare skin.
    dict(team=0, head='wild', beard='full', chest='furs', arm='tee',
         fore='bracer', hand='fingerless', thigh='plain', shin='plain', pelvis='pouch'),
    dict(team=0, head='horned', beard='short', chest='furs', arm='tee',
         fore='bracer', hand='fingerless', thigh='plain', shin='plain', pelvis='pouch'),
    # The mages: robes, a cowl, a circlet, runes.
    dict(team=0, head='cowl', beard='short', chest='robe', arm='loose',
         fore='loose', hand='glove', thigh='plain', shin='plain', pelvis='tabard'),
    dict(team=0, head='circlet', beard='full', chest='robe', arm='loose',
         fore='loose', hand='glove', thigh='plain', shin='plain', pelvis='tabard'),
    # The chemists: a suit against what they spread, masks, tanks.
    dict(team=0, head='gasmask', beard=None, chest='hazmat', arm='sleeve',
         fore='sleeve', hand='glove', thigh='plain', shin='plain', pelvis='pouch'),
    dict(team=0, head='respirator', beard=None, chest='hazmat', arm='sleeve',
         fore='sleeve', hand='glove', thigh='plain', shin='plain', pelvis='pouch'),
    # The cyborgs: plates, limbs of metal, a light for an eye.
    dict(team=0, head='halfplate', beard=None, chest='cyber', arm='mech',
         fore='mech', hand='glove', thigh='cargo', shin='kneepad', pelvis='holster'),
    dict(team=0, head='visor', beard=None, chest='cyber', arm='mech',
         fore='mech', hand='glove', thigh='cargo', shin='kneepad', pelvis='holster'),
]

# The heads that wear something a helmet takes the place of: under one,
# the head without it (`models::part::HEAD_BARE`).
COVERED = ('cap', 'wrap', 'knit', 'beanie', 'headset', 'balaclava', 'hood', 'horned', 'cowl',
           'circlet', 'gasmask', 'respirator', 'halfplate', 'visor')


def folds(p, amount, scale=0.05, seed=1):
    """Cloth's folds: soft hills and hollows about `scale` across."""
    return F(amount) * (fbm(p, scale, 3, seed) - 0.5)


def rings(p, axis_y_from, axis_y_to, amount, wave=0.018, seed=0):
    """Creases round a limb where it bends: a ripple along y between
    the two heights, fading at both ends."""
    y = p[:, 1]
    t = np.clip((y - axis_y_from) / (axis_y_to - axis_y_from), 0.0, 1.0)
    fade = np.sin(t * math.pi)
    wob = noise(p, 0.03, seed) * 2.0
    return F(amount) * fade * np.sin(y / F(wave) * F(2 * math.pi) + wob)


# ---- the body under the clothes ---------------------------------------------------------

def torso_body(p, broad=1.0):
    """From the waist to the neck, in the chest's frame (waist at 0, the
    neck at 0.46, the shoulders' joints at x = ±0.2, y = 0.36)."""
    b = broad
    d = ellipsoid(p, (0, 0.07, 0.0), (0.148 * b, 0.13, 0.1))
    d = smin(d, ellipsoid(p, (0, 0.25, 0.008), (0.168 * b, 0.17, 0.118)), 0.06)
    d = smin(d, ellipsoid(p, (0, 0.33, 0.022), (0.17 * b, 0.085, 0.104)), 0.04)
    d = smin(d, ellipsoid(p, (0, 0.27, -0.035), (0.16 * b, 0.15, 0.092)), 0.04)
    for s in (-1, 1):
        # The muscle from the neck to the shoulder, and the shoulder's cap.
        d = smin(d, cone(p, (0, 0.43, -0.02), (s * 0.17 * b, 0.385, -0.01), 0.058, 0.05), 0.04)
        d = smin(d, sphere(p, (s * 0.198 * b, 0.352, 0.0), 0.058), 0.04)
    return d


def neck_body(p, top=0.52):
    return cone(p, (0, 0.38, -0.012), (0, top, 0.0), 0.06, 0.053)


def pelvis_body(p):
    d = ellipsoid(p, (0, 0.04, 0.0), (0.16, 0.115, 0.1))
    d = smin(d, ellipsoid(p, (0, 0.13, 0.0), (0.15, 0.045, 0.104)), 0.04)
    for s in (-1, 1):
        d = smin(d, sphere(p, (s * 0.068, -0.035, -0.055), 0.082), 0.05)
        d = smin(d, cone(p, (s * 0.1, -0.03, 0.0), (s * 0.104, -0.15, 0.004), 0.082, 0.074), 0.05)
    d = smin(d, capsule(p, (0, -0.05, 0.0), (0, -0.13, 0.0), 0.06), 0.04)
    return smax(d, plane(p, (0, 1, 0), (0, 0.165, 0)), 0.01)


def upper_body(p, strong=1.0):
    s = strong
    d = cone(p, (0, 0, 0), (0, -0.29, 0), 0.056, 0.041)
    d = smin(d, ellipsoid(p, (0.006, -0.045, 0.0), (0.062 * s, 0.085, 0.06 * s)), 0.03)
    d = smin(d, ellipsoid(p, (0, -0.15, 0.018), (0.043 * s, 0.075, 0.042 * s)), 0.03)
    d = smin(d, ellipsoid(p, (0, -0.13, -0.016), (0.041 * s, 0.09, 0.042 * s)), 0.03)
    return smin(d, sphere(p, (0, -0.29, 0), 0.041), 0.01)


def fore_body(p):
    d = cone(p, (0, 0, 0), (0, -0.25, 0.0), 0.041, 0.027)
    d = smin(d, ellipsoid(p, (0.004, -0.075, 0.004), (0.045, 0.085, 0.042)), 0.035)
    # The wrist, flatter than it is wide.
    d = smin(d, ellipsoid(p, (0, -0.255, 0.0), (0.031, 0.022, 0.022)), 0.02)
    return smin(d, sphere(p, (0, 0, 0), 0.041), 0.01)


def thigh_body(p):
    d = cone(p, (0, 0, 0), (0, -0.46, 0), 0.093, 0.057)
    d = smin(d, ellipsoid(p, (0.004, -0.19, 0.022), (0.078, 0.17, 0.072)), 0.04)
    d = smin(d, ellipsoid(p, (0, -0.2, -0.02), (0.07, 0.17, 0.068)), 0.04)
    return smin(d, sphere(p, (0, -0.46, 0.0), 0.058), 0.01)


def shin_body(p):
    d = cone(p, (0, 0, 0.004), (0, -0.44, 0), 0.058, 0.04)
    d = smin(d, ellipsoid(p, (0.004, -0.13, -0.026), (0.052, 0.11, 0.05)), 0.04)
    return smin(d, sphere(p, (0, 0, 0.004), 0.058), 0.01)


# ---- the parts ------------------------------------------------------------------------

def pelvis(a):
    def f(p):
        base = pelvis_body(p)
        body = base - folds(p, 0.006, 0.06, 3)
        out = Field(p, body, LEGS)
        # The fly and the seams at the sides.
        out.cut(capsule(p, (0, 0.09, 0.112), (0, -0.04, 0.1), 0.0018), 0.002)
        # Pockets at the front: their mouths, slanting.
        for s in (-1, 1):
            out.cut(capsule(p, (s * 0.1, 0.095, 0.095), (s * 0.15, 0.02, 0.05), 0.002), 0.002)
        # The belt and its loops, the buckle.
        out.shell(base, slab(p, (0, 1, 0), (0, 0.115, 0), 0.02), 0.007, BELT, 0.003)
        for x in (-0.11, -0.04, 0.04, 0.11):
            loop = smax(slab(p, (1, 0, 0), (x, 0, 0), 0.006), slab(p, (0, 1, 0), (0, 0.115, 0), 0.024), 0.002)
            out.shell(base, smax(loop, -plane(p, (0, 0, 1), (0, 0, 0)), 0.002), 0.011, LEGS, 0.002)
        out.add(box(p, (0, 0.115, 0.118), (0.032, 0.022, 0.006), 0.004), METAL, 0.002)
        out.add(box(p, (0, 0.115, 0.123), (0.022, 0.013, 0.003), 0.002), BELT, 0.001)
        if a['pelvis'] == 'tabard':
            # A sash over the belt, and cloth hanging from it before and
            # behind to above the knees, runes along their hems.
            out.shell(base, slab(p, (0, 1, 0), (0, 0.1, 0), 0.03), 0.014, SCARF, 0.004)
            for z, tilt in ((0.118, -0.08), (-0.112, 0.08)):
                panel = box(p, (0, -0.045, z), (0.072, 0.14, 0.005), 0.004, rot(rx=tilt))
                panel = panel - folds(p, 0.004, 0.03, 115)
                out.add(panel, SCARF2, 0.004)
                hem = box(p, (0, -0.172, z + tilt * -0.13), (0.072, 0.012, 0.0065), 0.003, rot(rx=tilt))
                out.add(hem, ACCENT, 0.002)
            out.add(sphere(p, (0.05, 0.1, 0.14), 0.016), ACCENT, 0.004)
            return out
        if a['pelvis'] == 'holster':
            # A holster on the right thigh's top, a pistol's grip in it.
            out.add(box(p, (0.185, -0.03, 0.01), (0.028, 0.085, 0.05), 0.012), DARK, 0.006)
            out.add(box(p, (0.19, 0.06, -0.012), (0.022, 0.035, 0.02), 0.006), DARK, 0.004)
            out.add(box(p, (0.17, 0.09, 0.0), (0.012, 0.03, 0.03), 0.004), STRAP, 0.003)
            # A magazine pouch on the left.
            out.add(box(p, (-0.16, 0.06, 0.06), (0.018, 0.04, 0.026), 0.006), POUCH, 0.004)
            out.add(box(p, (-0.16, 0.095, 0.06), (0.02, 0.012, 0.028), 0.004), STRAP, 0.002)
        else:
            out.add(box(p, (0.17, 0.05, -0.03), (0.03, 0.05, 0.045), 0.01), POUCH, 0.006)
            out.add(box(p, (0.175, 0.09, -0.03), (0.032, 0.016, 0.047), 0.006), STRAP, 0.003)
        # A pouch at the back of the belt.
        out.add(box(p, (0, 0.08, -0.125), (0.07, 0.036, 0.022), 0.01), POUCH, 0.006)
        out.add(box(p, (0, 0.105, -0.13), (0.072, 0.014, 0.024), 0.006), STRAP, 0.003)
        return out
    return f, (-0.24, -0.22, -0.18), (0.25, 0.19, 0.18), 0.0042, 1500


def chest(a):
    kind = a['chest']
    broad = {'tee': 1.06, 'furs': 1.1, 'cyber': 1.04}.get(kind, 1.0)

    def f(p):
        base = smin(torso_body(p, broad), neck_body(p), 0.03)
        if kind == 'furs':
            return furs(p, base)
        cloth_amt = {'bandolier': 0.012, 'hazmat': 0.014, 'robe': 0.011, 'stealth': 0.004}.get(kind, 0.007)
        body = base - folds(p, cloth_amt, 0.07, 5)
        # Creases at the waist where the shirt gathers.
        y = p[:, 1]
        body = body - F(0.003) * np.exp(-((y - 0.03) / 0.03) ** 2) * np.sin(p[:, 0] * 90 + noise(p, 0.04, 9) * 4)
        out = Field(p, body, SHIRT)
        # Skin above the collar.
        out.paint(y > 0.442, SKIN)
        # The collar.
        collar_r = 0.064
        out.add(torus(p, (0, 0.435, 0.004), rot(rx=-0.12), collar_r, 0.01), SHIRT, 0.008)
        out.add(capsule(p, (-0.03, 0.43, 0.064), (-0.05, 0.4, 0.07), 0.009), SHIRT, 0.006)
        out.add(capsule(p, (0.03, 0.43, 0.064), (0.05, 0.4, 0.07), 0.009), SHIRT, 0.006)
        if kind == 'plates':
            plate_carrier(p, base, out)
        elif kind == 'softshell':
            softshell(p, base, out)
        elif kind == 'light':
            light_vest(p, base, out)
        elif kind == 'rig':
            chest_rig(p, base, out)
        elif kind == 'bandolier':
            bandolier(p, base, out)
        elif kind == 'tee':
            open_vest(p, base, out)
        elif kind == 'stealth':
            stealth(p, base, out)
        elif kind == 'robe':
            robe(p, base, out)
        elif kind == 'hazmat':
            hazmat(p, base, out)
        elif kind == 'cyber':
            cyber(p, base, out)
        return out
    return f, (-0.3, -0.09, -0.3), (0.3, 0.6, 0.26), 0.004, 3600


def furs(p, base):
    """Bare to the waist, broad: a mantle of fur over the shoulders and
    the upper back, a strap of leather across the chest from it, studded,
    and a wide belt with a round buckle."""
    y, z = p[:, 1], p[:, 2]
    body = base
    for s in (-1, 1):
        # The chest's muscles, and the belly's in two rows.
        body = smin(body, ellipsoid(p, (s * 0.066, 0.3, 0.083), (0.07, 0.05, 0.035)), 0.03)
        for yy in (0.12, 0.19):
            body = smin(body, ellipsoid(p, (s * 0.032, yy, 0.096), (0.028, 0.03, 0.016)), 0.02)
    body = body - F(0.0009) * noise(p, 0.006, 101)
    out = Field(p, body, SKIN)
    # Marks painted on the skin: two bands down the chest.
    out.paint((np.abs(np.abs(p[:, 0]) - 0.1) < 0.012) & (y > 0.16) & (y < 0.3) & (z > 0.05), ACCENT)
    # The mantle: from a line low at the back and high before, up about
    # the neck; shaggy.
    edge = 0.29 + 0.08 * np.clip(z / 0.12, 0, 1)
    region = smax((edge - y).astype(F), (y - 0.48).astype(F), 0.01)
    shag = F(0.008) * fbm(p, 0.03, 2, 103)
    out.shell(body - shag, region, 0.034, SCARF, 0.008)
    # The strap from the left shoulder to the right hip, studs on it.
    n = np.array([0.55, 0.83, 0.0])
    n = n / np.linalg.norm(n)
    out.shell(body, smax(slab(p, n, (0, 0.2, 0), 0.024), (y - 0.36).astype(F), 0.004), 0.009, STRAP, 0.004)
    along = np.array([n[1], -n[0], 0.0])
    for k in range(-2, 3):
        c = np.array([0, 0.2, 0.0]) + along * (k * 0.045)
        out.add(sphere(p, (c[0], c[1], 0.118 - 0.006 * abs(k)), 0.007), METAL, 0.002)
    # The belt, and its buckle.
    out.shell(body, slab(p, (0, 1, 0), (0, 0.03, 0), 0.034), 0.012, BELT, 0.004)
    out.add(cylinder(p, (0, 0.03, 0.118), (0, 0, 1), 0.03, 0.006, 0.003), METAL, 0.003)
    out.cut(cylinder(p, (0, 0.03, 0.126), (0, 0, 1), 0.016, 0.004, 0.002), 0.002)
    return out


def stealth(p, base, out):
    """Close-fitting, a harness of thin straps crossing at a round buckle
    on the chest, a slim row of pouches at the belly, a knife on the left
    strap, grip down, and a flat pack behind."""
    y = p[:, 1]
    # Panels of a darker stuff down the sides.
    out.paint((np.abs(p[:, 0]) > 0.12) & (y < 0.36), VEST)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.1, 0.44, 0.02), (s * 0.085, 0.37, 0.11), (0, 0.28, 0.135),
                          (-s * 0.09, 0.16, 0.13), (-s * 0.13, 0.05, 0.11)], [0.008] * 5), STRAP, 0.004)
        out.add(chain(p, [(s * 0.1, 0.44, 0.02), (s * 0.09, 0.37, -0.11), (s * 0.06, 0.1, -0.12)],
                      [0.008] * 3), STRAP, 0.004)
    out.add(torus(p, (0, 0.28, 0.138), rot(rx=math.pi / 2), 0.018, 0.005), METAL, 0.002)
    out.add(cylinder(p, (0, 0.28, 0.139), (0, 0, 1), 0.01, 0.004, 0.002), DARK, 0.002)
    for x in (-0.06, 0.0, 0.06):
        out.add(box(p, (x, 0.09, 0.128), (0.025, 0.028, 0.012), 0.006), POUCH, 0.003)
    # The knife: its sheath on the left strap, the grip below it.
    out.add(box(p, (-0.07, 0.34, 0.128), (0.012, 0.05, 0.008), 0.004, rot(rz=-0.6, rx=-0.15)), DARK, 0.003)
    out.add(capsule(p, (-0.04, 0.29, 0.135), (-0.025, 0.265, 0.138), 0.008), METAL, 0.002)
    out.add(box(p, (0, 0.25, -0.15), (0.1, 0.12, 0.025), 0.02), POUCH, 0.01)


def robe(p, base, out):
    """A robe of heavy cloth, its front crossed over and trimmed with
    runes, a sash at the waist, a cowl lying about the neck and the
    shoulders, and an amulet on a chain."""
    y = p[:, 1]
    # The front's edge from the left shoulder down to the right of the
    # waist, a trim along it, runes on the trim.
    n = np.array([0.62, 0.78, 0.0])
    n = n / np.linalg.norm(n)
    front = smax(slab(p, n, (0.02, 0.22, 0), 0.016), plane(p, (0, 0, -1), (0, 0, 0.02)), 0.004)
    out.shell(base, front, 0.008, SCARF2, 0.003)
    along = np.array([n[1], -n[0], 0.0])
    for k in range(-3, 4):
        c = np.array([0.02, 0.22, 0.0]) + along * (k * 0.04)
        if 0.02 < c[1] < 0.42:
            out.add(box(p, (c[0], c[1], 0.128), (0.006, 0.006, 0.003), 0.001, rot(rz=0.6 + k)), ACCENT, 0.0)
    # The sash, its knot and ends at the left.
    out.shell(base, slab(p, (0, 1, 0), (0, 0.05, 0), 0.035), 0.014, SCARF, 0.005)
    out.add(ellipsoid(p, (-0.09, 0.05, 0.12), (0.03, 0.024, 0.02)), SCARF, 0.006)
    out.add(chain(p, [(-0.09, 0.04, 0.125), (-0.1, -0.03, 0.13), (-0.105, -0.08, 0.125)],
                  [0.014, 0.014, 0.011]) - folds(p, 0.003, 0.02, 117), SCARF, 0.004)
    # The cowl: a thick roll of cloth about the neck, lying on the
    # shoulders, folded.
    cowl = torus(p, (0, 0.42, -0.01), rot(rx=-0.25), 0.1, 0.036) - folds(p, 0.01, 0.03, 119)
    out.add(cowl, SHIRT, 0.01)
    # The amulet.
    out.add(torus(p, (0, 0.4, 0.05), rot(rx=-1.0), 0.07, 0.0018), METAL, 0.001)
    out.add(cylinder(p, (0, 0.33, 0.13), (0, 0.25, 1), 0.016, 0.004, 0.002), METAL, 0.002)
    out.add(sphere(p, (0, 0.33, 0.136), 0.008), ACCENT, 0.001)


def hazmat(p, base, out):
    """A baggy suit of rubbered stuff: a zip under a flap down the front,
    a band of the hazard's colour across the chest, and on the back two
    tanks in a harness, their hose over the right shoulder."""
    y = p[:, 1]
    out.add(box(p, (0.012, 0.22, 0.125), (0.014, 0.2, 0.006), 0.004), SHIRT, 0.006)
    out.shell(base, slab(p, (0, 1, 0), (0, 0.3, 0), 0.016), 0.005, ACCENT, 0.003)
    out.shell(base, slab(p, (0, 1, 0), (0, 0.04, 0), 0.026), 0.008, BELT, 0.003)
    for x in (-0.055, 0.055):
        out.add(cylinder(p, (x, 0.24, -0.2), (0, 1, 0), 0.048, 0.13, 0.03), METAL, 0.004)
        out.add(cylinder(p, (x, 0.39, -0.2), (0, 1, 0), 0.014, 0.025, 0.004), DARK, 0.002)
    for yy in (0.16, 0.32):
        out.add(box(p, (0, yy, -0.2), (0.11, 0.012, 0.055), 0.004), STRAP, 0.003)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.08, 0.32, -0.15), (s * 0.11, 0.45, -0.03), (s * 0.12, 0.42, 0.07),
                          (s * 0.12, 0.3, 0.12), (s * 0.12, 0.12, 0.11)], [0.011] * 5), STRAP, 0.005)
    out.add(chain(p, [(0.055, 0.42, -0.2), (0.1, 0.5, -0.12), (0.14, 0.48, 0.0), (0.12, 0.42, 0.1),
                      (0.07, 0.44, 0.13)], [0.011] * 5), DARK, 0.004)


def cyber(p, base, out):
    """A suit under plates: the chest's plate shaped on what is beneath,
    a core of light in its middle, plates over the belly in rows, guards
    on the shoulders, and a spine of plates down the back with cables."""
    y, z = p[:, 1], p[:, 2]
    front = smax(smax((0.2 - y).astype(F), (y - 0.41).astype(F), 0.004), (0.01 - z).astype(F), 0.004)
    out.shell(base, front, 0.016, SHELL, 0.004)
    out.cut(slab(p, (1, 0, 0), (0, 0, 0), 0.003), 0.001)
    out.add(cylinder(p, (0, 0.3, 0.14), (0, 0, 1), 0.024, 0.006, 0.003), METAL, 0.002)
    out.add(cylinder(p, (0, 0.3, 0.146), (0, 0, 1), 0.015, 0.004, 0.002), LENS, 0.001)
    for yy in (0.06, 0.12, 0.175):
        row = smax(smax(slab(p, (0, 1, 0), (0, yy, 0), 0.022), (0.03 - z).astype(F), 0.003),
                   (np.abs(p[:, 0]) - 0.11).astype(F), 0.003)
        out.shell(base, row, 0.012, SHELL, 0.003)
    for s in (-1, 1):
        guard = ellipsoid(p, (s * 0.2, 0.39, 0.0), (0.075, 0.05, 0.08))
        guard = smax(np.abs(guard) - 0.006, (0.35 - y).astype(F), 0.006)
        out.add(guard, METAL, 0.004)
    for k in range(6):
        out.add(box(p, (0, 0.08 + k * 0.06, -0.122 + 0.008 * math.sin(k)), (0.03, 0.022, 0.014), 0.006),
                METAL, 0.003)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.03, 0.38, -0.13), (s * 0.1, 0.42, -0.1), (s * 0.16, 0.4, -0.06)],
                      [0.006] * 3), DARK, 0.003)


def plate_carrier(p, base, out):
    # Plates before and behind, their edges padded.
    out.add(box(p, (0, 0.26, 0.128), (0.128, 0.13, 0.022), 0.02, rot(rx=-0.1)), VEST, 0.01)
    out.add(box(p, (0, 0.26, -0.118), (0.13, 0.14, 0.024), 0.02, rot(rx=0.06)), VEST, 0.01)
    # The band about the waist, and its edge.
    out.shell(base, smax(slab(p, (0, 1, 0), (0, 0.155, 0), 0.05), -plane(p, (0, 1, 0), (0, 0, 0)), 0.002),
              0.022, VEST, 0.006)
    # The straps over the shoulders.
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.1, 0.37, 0.12), (s * 0.115, 0.44, 0.05), (s * 0.115, 0.45, -0.03),
                          (s * 0.1, 0.38, -0.11)], [0.016] * 4), VEST, 0.008)
        out.add(box(p, (s * 0.1, 0.4, 0.105), (0.026, 0.016, 0.012), 0.004, rot(rx=-0.6)), STRAP, 0.003)
    # Webbing across the front plate.
    for yy in (0.2, 0.245, 0.29):
        out.add(box(p, (0, yy, 0.153), (0.118, 0.009, 0.004), 0.002, rot(rx=-0.1)), STRAP, 0.002)
    # Three rifle magazines' pouches, an admin pouch above them.
    for x in (-0.068, 0.0, 0.068):
        out.add(box(p, (x, 0.2, 0.172), (0.029, 0.048, 0.022), 0.008, rot(rx=-0.1)), POUCH, 0.004)
        out.add(box(p, (x, 0.238, 0.177), (0.031, 0.014, 0.024), 0.006, rot(rx=-0.1)), STRAP, 0.002)
        out.add(box(p, (x, 0.232, 0.2), (0.012, 0.008, 0.003), 0.002, rot(rx=-0.1)), DARK, 0.001)
    out.add(box(p, (0, 0.33, 0.158), (0.07, 0.04, 0.016), 0.008, rot(rx=-0.1)), POUCH, 0.004)
    out.add(box(p, (0.045, 0.34, 0.175), (0.02, 0.012, 0.002), 0.002, rot(rx=-0.1)), ACCENT, 0.001)
    # A radio on the left of the back, its aerial.
    out.add(box(p, (-0.13, 0.27, -0.155), (0.028, 0.05, 0.022), 0.006), DARK, 0.004)
    out.add(capsule(p, (-0.13, 0.32, -0.16), (-0.13, 0.56, -0.17), 0.0035), DARK, 0.002)
    out.add(capsule(p, (-0.13, 0.32, -0.16), (-0.13, 0.345, -0.16), 0.007), DARK, 0.002)
    # A drag handle at the top of the back.
    out.add(torus(p, (0, 0.395, -0.14), rot(rz=math.pi / 2, ry=math.pi / 2), 0.022, 0.006), STRAP, 0.003)


def softshell(p, base, out):
    y = p[:, 1]
    # The zip down the front, its pull.
    out.add(box(p, (0, 0.22, 0.118), (0.005, 0.2, 0.004), 0.002), DARK, 0.004)
    out.add(box(p, (0, 0.4, 0.105), (0.006, 0.014, 0.004), 0.002), METAL, 0.001)
    # Chest pockets' zips, slanting.
    for s in (-1, 1):
        out.add(capsule(p, (s * 0.035, 0.33, 0.128), (s * 0.11, 0.3, 0.118), 0.0025), DARK, 0.002)
    # A slick chest rig: two magazine pouches on a panel, straps up over
    # the shoulders and crossing behind.
    out.add(box(p, (0, 0.17, 0.13), (0.1, 0.06, 0.02), 0.012, rot(rx=-0.05)), VEST, 0.008)
    for x in (-0.042, 0.042):
        out.add(box(p, (x, 0.18, 0.152), (0.032, 0.05, 0.02), 0.008), POUCH, 0.004)
        out.add(box(p, (x, 0.22, 0.157), (0.034, 0.013, 0.021), 0.005), STRAP, 0.002)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.08, 0.22, 0.135), (s * 0.11, 0.37, 0.1), (s * 0.115, 0.45, 0.02),
                          (s * 0.1, 0.4, -0.08), (-s * 0.05, 0.24, -0.125)], [0.011] * 5), STRAP, 0.006)
    # A small pack.
    out.add(box(p, (0, 0.27, -0.17), (0.12, 0.15, 0.055), 0.04), POUCH, 0.02)
    out.add(box(p, (0, 0.38, -0.175), (0.11, 0.03, 0.05), 0.02), STRAP, 0.008)
    out.add(box(p, (0, 0.2, -0.228), (0.07, 0.05, 0.008), 0.006), VEST, 0.004)
    for x in (-0.09, 0.09):
        out.add(box(p, (x, 0.27, -0.226), (0.008, 0.12, 0.004), 0.002), STRAP, 0.002)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.1, 0.4, -0.12), (s * 0.12, 0.46, -0.03), (s * 0.13, 0.42, 0.07),
                          (s * 0.14, 0.3, 0.1), (s * 0.15, 0.18, 0.06)], [0.013] * 5), STRAP, 0.006)


def light_vest(p, base, out):
    y = p[:, 1]
    # A vest of thinner stuff over the shirt, open at the arms.
    region = smax(plane(p, (0, 1, 0), (0, 0.4, 0)), -plane(p, (0, 1, 0), (0, 0.02, 0)), 0.01)
    arms = np.minimum(capsule(p, (-0.24, 0.33, 0), (-0.12, 0.33, 0), 0.07),
                      capsule(p, (0.24, 0.33, 0), (0.12, 0.33, 0), 0.07))
    out.shell(base, smax(region, -arms, 0.01), 0.014, VEST, 0.005)
    out.add(box(p, (0, 0.2, 0.128), (0.004, 0.19, 0.005), 0.002), DARK, 0.003)
    for s in (-1, 1):
        out.add(box(p, (s * 0.07, 0.15, 0.138), (0.04, 0.045, 0.014), 0.008), POUCH, 0.004)
        out.add(box(p, (s * 0.07, 0.19, 0.142), (0.042, 0.01, 0.015), 0.004), STRAP, 0.002)
        out.add(box(p, (s * 0.085, 0.3, 0.135), (0.03, 0.035, 0.01), 0.006), POUCH, 0.003)
    # A team patch on the left of the chest.
    out.add(box(p, (-0.08, 0.345, 0.122), (0.025, 0.016, 0.004), 0.002, rot(rx=-0.25)), ACCENT, 0.002)
    # A water bladder behind, its tube over the right shoulder.
    out.add(box(p, (0, 0.25, -0.14), (0.09, 0.13, 0.03), 0.03), POUCH, 0.015)
    out.add(chain(p, [(0.05, 0.37, -0.13), (0.1, 0.45, -0.04), (0.11, 0.44, 0.05), (0.1, 0.36, 0.12),
                      (0.09, 0.3, 0.135)], [0.006] * 5), DARK, 0.003)


def chest_rig(p, base, out):
    y = p[:, 1]
    # A chest rig of canvas: four pouches in a row on a panel, its
    # straps up over the shoulders and an H behind.
    out.add(box(p, (0, 0.17, 0.125), (0.15, 0.07, 0.02), 0.014, rot(rx=-0.04)), VEST, 0.01)
    for x in (-0.105, -0.035, 0.035, 0.105):
        out.add(box(p, (x, 0.17, 0.152), (0.03, 0.058, 0.022), 0.009), POUCH, 0.004)
        out.add(box(p, (x, 0.214, 0.155), (0.032, 0.017, 0.024), 0.006), STRAP, 0.002)
        out.add(box(p, (x, 0.205, 0.18), (0.008, 0.006, 0.003), 0.002), METAL, 0.001)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.12, 0.22, 0.13), (s * 0.12, 0.38, 0.09), (s * 0.12, 0.45, 0.0),
                          (s * 0.11, 0.36, -0.115), (s * 0.1, 0.16, -0.11)], [0.012] * 5), STRAP, 0.006)
    out.add(box(p, (0, 0.28, -0.12), (0.1, 0.01, 0.006), 0.003), STRAP, 0.004)
    # A small pack behind.
    out.add(box(p, (0, 0.24, -0.16), (0.1, 0.11, 0.045), 0.03), POUCH, 0.015)
    out.add(box(p, (0, 0.33, -0.165), (0.1, 0.025, 0.045), 0.015), STRAP, 0.006)
    # The scarf about the neck, its ends down the front.
    neck_scarf(p, out)


def neck_scarf(p, out):
    d = torus(p, (0, 0.43, 0.0), rot(rx=-0.12), 0.064, 0.022)
    d = smin(d, torus(p, (0, 0.455, 0.0), rot(rx=-0.05), 0.06, 0.018), 0.02)
    d = d - folds(p, 0.008, 0.025, 31)
    out.add(d, SCARF, 0.006)
    tail = chain(p, [(0.02, 0.42, 0.07), (0.04, 0.37, 0.105), (0.05, 0.31, 0.12), (0.055, 0.26, 0.125)],
                 [0.02, 0.022, 0.022, 0.018])
    tail = smax(tail, slab(p, (0, 0, 1), (0, 0, 0.115), 0.012), 0.004) - folds(p, 0.004, 0.02, 33)
    out.add(tail, SCARF, 0.008)


def bandolier(p, base, out):
    y = p[:, 1]
    # A loose tunic gathered at the waist by a sash; a belt of cartridges
    # from the left shoulder across to the right hip.
    sash = slab(p, (0, 1, 0), (0, 0.04, 0), 0.035)
    out.shell(base, sash, 0.012, SCARF2, 0.006)
    n = np.array([0.52, 0.85, 0.0])
    n = n / np.linalg.norm(n)
    band = slab(p, n, (0, 0.24, 0), 0.03)
    out.shell(base, band, 0.012, STRAP, 0.006)
    # Cartridges along it, front and back.
    along = np.array([n[1], -n[0], 0.0])
    for k in range(-5, 6):
        c = np.array([0, 0.24, 0]) + along * (k * 0.04)
        for z in (0.135, -0.125):
            zz = z * (1.0 - 0.15 * abs(k) / 5)
            cc = (c[0], c[1], zz)
            out.add(capsule(p, cc, (cc[0] + n[0] * 0.02, cc[1] + n[1] * 0.02, cc[2]), 0.0065), METAL, 0.002)
    out.add(box(p, (0.0, 0.2, -0.17), (0.11, 0.13, 0.05), 0.04), POUCH, 0.02)
    out.add(box(p, (0.0, 0.3, -0.175), (0.11, 0.03, 0.045), 0.02), STRAP, 0.008)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.09, 0.32, -0.15), (s * 0.12, 0.45, -0.03), (s * 0.125, 0.42, 0.07),
                          (s * 0.13, 0.3, 0.11), (s * 0.14, 0.15, 0.08)], [0.011] * 5), STRAP, 0.006)


def open_vest(p, base, out):
    y = p[:, 1]
    # A T-shirt under a vest of canvas, open down the front, its pockets.
    region = smax(plane(p, (0, 1, 0), (0, 0.42, 0)), -plane(p, (0, 1, 0), (0, 0.0, 0)), 0.01)
    arms = np.minimum(capsule(p, (-0.26, 0.33, 0), (-0.13, 0.32, 0), 0.075),
                      capsule(p, (0.26, 0.33, 0), (0.13, 0.32, 0), 0.075))
    w = 0.045 + 0.04 * np.clip((p[:, 1] - 0.2) / 0.2, 0, 1)
    opening = np.maximum(np.abs(p[:, 0]) - w, -p[:, 2]).astype(F)
    out.shell(base, smax(smax(region, -arms, 0.01), -opening, 0.006), 0.012, VEST, 0.005)
    for s in (-1, 1):
        out.add(box(p, (s * 0.1, 0.13, 0.133), (0.04, 0.05, 0.016), 0.008), POUCH, 0.004)
        out.add(box(p, (s * 0.1, 0.175, 0.138), (0.042, 0.012, 0.017), 0.004), STRAP, 0.002)
        out.add(box(p, (s * 0.1, 0.3, 0.128), (0.03, 0.035, 0.01), 0.006), POUCH, 0.003)
    # Tags on a chain.
    out.add(torus(p, (0, 0.4, 0.04), rot(rx=-1.2), 0.07, 0.0016), METAL, 0.001)
    out.add(box(p, (0.004, 0.33, 0.128), (0.01, 0.016, 0.0015), 0.0015, rot(rx=-0.2)), METAL, 0.001)
    # A sling across the back from the left shoulder.
    out.add(chain(p, [(-0.12, 0.45, -0.02), (-0.06, 0.36, -0.13), (0.06, 0.18, -0.135),
                      (0.15, 0.06, -0.1)], [0.009] * 4), STRAP, 0.005)


def skull(p, out_stuff=SKIN):
    """The head's frame: the neck's root at 0, the top of the head at
    about 0.265, the face forward (+z)."""
    d = ellipsoid(p, (0, 0.176, -0.014), (0.075, 0.091, 0.097))
    d = smin(d, ellipsoid(p, (0, 0.15, 0.026), (0.067, 0.083, 0.074)), 0.03)
    # The jaw: from each of its angles to the chin.
    for s in (-1, 1):
        d = smin(d, cone(p, (s * 0.057, 0.1, -0.012), (s * 0.018, 0.064, 0.074), 0.021, 0.016), 0.03)
        # Cheekbones.
        d = smin(d, sphere(p, (s * 0.046, 0.14, 0.058), 0.021), 0.02)
    d = smin(d, ellipsoid(p, (0, 0.088, 0.046), (0.048, 0.042, 0.045)), 0.03)
    d = smin(d, sphere(p, (0, 0.064, 0.076), 0.017), 0.02)
    # The brow's ridge.
    d = smin(d, capsule(p, (-0.038, 0.178, 0.08), (0.038, 0.178, 0.08), 0.012), 0.016)
    # The neck, the larynx.
    d = smin(d, cone(p, (0, -0.06, -0.012), (0, 0.095, -0.008), 0.056, 0.052), 0.035)
    d = smin(d, sphere(p, (0, 0.06, 0.042), 0.011), 0.02)
    return smax(d, -plane(p, (0, 1, 0), (0, -0.07, 0)), 0.004)


def face(p, out, base):
    # Sockets for the eyes, and the eyes in them between their lids.
    for s in (-1, 1):
        cx = s * 0.032
        out.cut(sphere(p, (cx, 0.165, 0.091), 0.0145), 0.009)
    for s in (-1, 1):
        cx = s * 0.032
        c = (cx, 0.1625, 0.0765)
        e = sphere(p, c, 0.0108)
        out.add(e, EYE, 0.0)
        q = p - v3(c)
        look = (q[:, 2] - 0.12 * s * q[:, 0]) / np.maximum(np.linalg.norm(q, axis=1), 1e-9)
        out.paint((e < 0.0015) & (look > 0.86), IRIS)
        # The upper lid over the top of the eye, the lower under it; a
        # crease above the upper.
        upper = smax(sphere(p, c, 0.0124), -plane(p, (0, 1, 0), (cx, 0.1664, 0)), 0.0015)
        out.add(upper, SKIN, 0.002)
        lower = smax(sphere(p, c, 0.0118), plane(p, (0, 1, 0), (cx, 0.1584, 0)), 0.0015)
        out.add(lower, SKIN, 0.002)
        out.add(capsule(p, (cx - 0.012, 0.1705, 0.084), (cx + 0.012, 0.1712, 0.083), 0.0026), SKIN, 0.004)
    # The nose: its bridge, its tip, the wings and the nostrils.
    out.add(cone(p, (0, 0.168, 0.088), (0, 0.13, 0.111), 0.0085, 0.0105), SKIN, 0.008)
    for s in (-1, 1):
        out.add(sphere(p, (s * 0.0115, 0.124, 0.097), 0.0085), SKIN, 0.006)
    for s in (-1, 1):
        out.cut(sphere(p, (s * 0.0065, 0.1185, 0.1035), 0.0032), 0.002, stuff=SKIN_DEEP)
    # The lips, fuller at the middle than at the corners; the mouth
    # between them, the groove above.
    out.add(chain(p, [(-0.024, 0.0972, 0.087), (-0.011, 0.0994, 0.0955), (0, 0.0984, 0.0975),
                      (0.011, 0.0994, 0.0955), (0.024, 0.0972, 0.087)],
                  [0.0024, 0.0058, 0.0058, 0.0058, 0.0024]), LIP, 0.004)
    out.add(chain(p, [(-0.022, 0.0942, 0.0855), (-0.009, 0.0895, 0.0925), (0.009, 0.0897, 0.0922),
                      (0.022, 0.0942, 0.0855)], [0.0024, 0.0058, 0.0058, 0.0024]), LIP, 0.005)
    out.cut(box(p, (0, 0.0945, 0.1), (0.022, 0.0008, 0.014), 0.0), 0.0012, stuff=SKIN_DEEP)
    out.cut(capsule(p, (0, 0.1035, 0.0975), (0, 0.112, 0.1005), 0.0018), 0.003)
    # The ears.
    for s in (-1, 1):
        ear = ellipsoid(p, (s * 0.078, 0.152, -0.01), (0.009, 0.031, 0.019))
        ear = smin(ear, torus(p, (s * 0.081, 0.155, -0.012), rot(rz=math.pi / 2), 0.021, 0.0045), 0.004)
        out.add(ear, SKIN, 0.008)
        out.cut(sphere(p, (s * 0.088, 0.15, -0.006), 0.0085), 0.004)


def hairline(p, front=0.205, back=0.105):
    """Below zero over the scalp: the hair's edge high at the brow, low
    at the nape, and up over the ears."""
    y, z = p[:, 1], p[:, 2]
    x = np.abs(p[:, 0])
    t = np.clip((z + 0.06) / 0.12, 0, 1)
    line = back + (front - back) * t * t * (3 - 2 * t)
    ear = np.exp(-((z + 0.008) / 0.03) ** 2) * np.clip((x - 0.045) / 0.02, 0, 1)
    line = line + ear * np.maximum(0.195 - line, 0)
    return (line - y).astype(F)


def beard_region(p, full):
    """Below zero where a beard grows: below a line from the ears' fronts
    down to the corners of the mouth, on the jaw and the chin."""
    y, z = p[:, 1], p[:, 2]
    x = np.abs(p[:, 0])
    top = y - ((0.1 if full else 0.095) + 0.5 * np.clip(x - 0.02, 0, 0.08))
    back = -(z + 0.03)
    low = (0.0 if full else 0.065) - y
    d = np.maximum(np.maximum(top, back), low)
    lips = capsule(p, (-0.017, 0.094, 0.095), (0.017, 0.094, 0.095), 0.011)
    return smax(d.astype(F), -lips, 0.003)


def head(a, bare=False):
    kind = 'hair' if bare else a['head']
    beard = a['beard']

    def f(p):
        base = skull(p)
        out = Field(p, base, SKIN)
        face(p, out, base)
        b2 = out.d.copy()
        y = p[:, 1]
        # Brows.
        for s in (-1, 1):
            br = chain(p, [(s * 0.013, 0.1825, 0.093), (s * 0.033, 0.186, 0.094), (s * 0.05, 0.181, 0.085)],
                       [0.0035, 0.004, 0.003])
            out.add(br, BROW, 0.002)
        if kind in ('hair', 'headset', 'cap', 'beanie', 'knit', 'wild', 'horned', 'circlet'):
            # Thick over the scalp, thinning to nothing at its edge.
            hl = hairline(p)
            thick = (F(0.0075) + F(0.0022) * noise(p, 0.006, 41)) * np.clip(-hl / 0.018, 0, 1)
            hair = b2 - thick
            out.d = np.minimum(out.d, hair)
            out.paint((hl < 0.001) & (out.m == SKIN), HAIR)
        if kind in ('shaved', 'halfplate'):
            out.paint((hairline(p, 0.212, 0.1) < 0) & (out.m == SKIN), HAIR)
        if kind in ('wild', 'circlet'):
            long_hair(p, b2, out, kind == 'wild')
        if kind == 'wild':
            # A band of paint across the eyes.
            out.paint((np.abs(y - 0.163) < 0.014) & (p[:, 2] > 0.05) & (out.m == SKIN), ACCENT)
        if beard:
            thick = 0.0028 if beard == 'short' else 0.0085
            bd = np.abs(b2 - thick * 0.5) - thick * 0.5
            bd = smax(bd, beard_region(p, beard == 'full'), 0.004) - F(0.003) * noise(p, 0.005, 43)
            out.add(bd, HAIR, 0.003)
        if kind == 'headset':
            headset(p, out)
        elif kind == 'beanie':
            cap_over(p, b2, out, HAT, 0.012, 0.205, 0.125, fold=True)
        elif kind == 'knit':
            cap_over(p, b2, out, HAT, 0.014, 0.21, 0.13, fold=True, tall=True)
        elif kind == 'cap':
            ball_cap(p, b2, out)
        elif kind == 'wrap':
            wrap(p, b2, out)
        elif kind == 'balaclava':
            balaclava(p, b2, out)
        elif kind == 'hood':
            hood(p, b2, out)
        elif kind == 'horned':
            horned(p, b2, out)
        elif kind == 'cowl':
            cowl(p, b2, out)
        elif kind == 'circlet':
            circlet(p, out)
        elif kind == 'gasmask':
            gasmask(p, base, b2, out)
        elif kind == 'respirator':
            respirator(p, base, b2, out)
        elif kind == 'halfplate':
            halfplate(p, b2, out)
        elif kind == 'visor':
            visor(p, out)
        return out
    # (The horns reach out past the others, and the aerial over them.)
    wide = 0.17 if kind == 'horned' else 0.13
    top = 0.345 if kind in ('horned', 'visor') else 0.33
    return f, (-wide, -0.08, -0.14), (wide, top, 0.17), 0.0026, 2400 if bare else 2900


def long_hair(p, b2, out, wild):
    """Hair to the shoulders behind, in locks; wilder for one."""
    d = smin(ellipsoid(p, (0, 0.15, -0.055), (0.088, 0.115, 0.07)),
             ellipsoid(p, (0, 0.05, -0.06), (0.08, 0.08, 0.05)), 0.04)
    d = smax(d, -plane(p, (0, 1, 0), (0, -0.02, 0)), 0.01)
    d = smax(d, -(b2 - 0.004), 0.004)
    d = smax(d, (p[:, 2] - 0.0).astype(F), 0.02)
    locks = np.sin(np.arctan2(p[:, 0], -p[:, 2]) * (26 if wild else 40) + noise(p, 0.04, 121) * 3)
    d = d - F(0.004 if wild else 0.002) * locks - F(0.008 if wild else 0.002) * fbm(p, 0.03, 2, 123)
    out.add(d, HAIR, 0.006)


def balaclava(p, b2, out):
    """Knit over all the head but a slit for the eyes; goggles for the
    night pushed up on the brow, on a strap about the head."""
    y = p[:, 1]
    d = np.abs(b2 - 0.004) - 0.004
    d = smax(d, (-0.03 - y).astype(F), 0.004)
    d = smax(d, -ellipsoid(p, (0, 0.165, 0.095), (0.058, 0.021, 0.05)), 0.004)
    d = d - F(0.0012) * np.sin(y * 900)
    out.add(d, HAT, 0.003)
    rho = np.sqrt(p[:, 0] ** 2 + (p[:, 2] + 0.01) ** 2)
    strap = np.maximum(np.abs(rho - 0.097) - 0.003, np.abs(y - 0.205) - 0.008).astype(F)
    out.add(strap, DARK, 0.002)
    out.add(box(p, (0, 0.215, 0.098), (0.034, 0.016, 0.014), 0.006, rot(rx=-0.5)), DARK, 0.003)
    for s in (-1, 1):
        out.add(cylinder(p, (s * 0.02, 0.232, 0.116), (0, 0.6, 0.8), 0.013, 0.016, 0.004), DARK, 0.002)
        out.add(cylinder(p, (s * 0.02, 0.244, 0.131), (0, 0.6, 0.8), 0.01, 0.002, 0.001), LENS, 0.001)


def hood(p, b2, out):
    """A hood up over the head, the face open but for a cloth over the
    nose and the mouth."""
    y, z = p[:, 1], p[:, 2]
    outer = ellipsoid(p, (0, 0.18, -0.02), (0.102, 0.118, 0.122))
    d = smax(np.abs(outer + 0.006) - 0.006, (-0.04 - y).astype(F), 0.006)
    d = smax(d, -ellipsoid(p, (0, 0.135, 0.11), (0.07, 0.095, 0.07)), 0.006)
    d = d - folds(p, 0.004, 0.03, 125)
    out.add(d, HAT, 0.004)
    mask = smax(np.abs(b2 - 0.004) - 0.004, (y - 0.14).astype(F), 0.004)
    mask = smax(mask, (0.02 - z).astype(F), 0.006)
    out.add(mask - folds(p, 0.002, 0.015, 127), SCARF2, 0.003)


def horned(p, b2, out):
    """A cap of leather, and a horn curving out and up from each side."""
    cap_over(p, b2, out, HAT, 0.008, 0.21, 0.12)
    for s in (-1, 1):
        out.add(chain(p, [(s * 0.07, 0.235, -0.01), (s * 0.115, 0.26, 0.01), (s * 0.145, 0.295, 0.04),
                          (s * 0.15, 0.325, 0.07)], [0.02, 0.014, 0.008, 0.003]), PAD, 0.006)
        for k in range(3):
            out.add(torus(p, (s * (0.082 + 0.012 * k), 0.24 + 0.006 * k, -0.006 + 0.004 * k),
                          rot(rz=math.pi / 2 - s * 0.5), 0.019 - 0.002 * k, 0.0022), BELT, 0.001)
    out.add(box(p, (0, 0.22, 0.092), (0.03, 0.01, 0.006), 0.003, rot(rx=-0.4)), METAL, 0.002)


def cowl(p, b2, out):
    """A deep hood, its point falling behind, a band of runes about its
    edge."""
    y, z = p[:, 1], p[:, 2]
    outer = smin(ellipsoid(p, (0, 0.185, -0.01), (0.108, 0.125, 0.128)),
                 cone(p, (0, 0.24, -0.06), (0, 0.17, -0.165), 0.06, 0.008), 0.03)
    d = smax(np.abs(outer + 0.006) - 0.007, (-0.05 - y).astype(F), 0.008)
    face_open = ellipsoid(p, (0, 0.13, 0.13), (0.072, 0.1, 0.075))
    d = smax(d, -face_open, 0.006)
    d = d - folds(p, 0.005, 0.035, 129)
    out.add(d, SHIRT, 0.004)
    edge = smax(np.abs(face_open + 0.004) - 0.005, np.abs(outer + 0.006) - 0.009, 0.002)
    out.add(edge, SCARF2, 0.002)
    out.paint((out.m == SCARF2) & (np.sin(p[:, 1] * 260) > 0.6), ACCENT)
    # The inside of the hood in shadow.
    out.paint((out.m == SHIRT) & (outer < -0.006) & (z > 0.0), DARK)


def circlet(p, out):
    """A band of metal about the brow, a stone at its front."""
    out.add(torus(p, (0, 0.2, -0.004), rot(rx=0.12), 0.094, 0.0035), METAL, 0.002)
    out.add(ellipsoid(p, (0, 0.203, 0.094), (0.008, 0.011, 0.006)), ACCENT, 0.002)


def gasmask(p, base, b2, out):
    """A mask of rubber over all the face, its two round lenses, a filter
    before the mouth; the suit's hood over the rest of the head."""
    y, z = p[:, 1], p[:, 2]
    shape = smin(base, ellipsoid(p, (0, 0.115, 0.085), (0.05, 0.06, 0.045)), 0.03)
    # Solid over the face, not a shell: the face under it would be a
    # hollow of its own.
    mask = smax(shape - 0.014, smax((0.02 - z).astype(F), (y - 0.215).astype(F), 0.01), 0.006)
    mask = smax(mask, (0.035 - y).astype(F), 0.006)
    out.add(mask, DARK, 0.004)
    for s in (-1, 1):
        out.add(cylinder(p, (s * 0.032, 0.164, 0.104), (s * 0.15, 0, 1), 0.021, 0.007, 0.004), METAL, 0.003)
        out.add(cylinder(p, (s * 0.032, 0.164, 0.11), (s * 0.15, 0, 1), 0.016, 0.003, 0.002), LENS, 0.002)
    out.add(cylinder(p, (0, 0.085, 0.13), (0, -0.4, 1), 0.026, 0.022, 0.008), ACCENT, 0.004)
    out.add(cylinder(p, (0, 0.077, 0.152), (0, -0.4, 1), 0.016, 0.003, 0.002), DARK, 0.002)
    # (From within the skin: a gap between the two would be a sliver.)
    hoodd = smax(np.abs(b2 - 0.008) - 0.0085, smax((z - 0.03).astype(F), (-0.03 - y).astype(F), 0.01), 0.01)
    out.add(hoodd - folds(p, 0.004, 0.03, 131), SHIRT, 0.004)


def respirator(p, base, b2, out):
    """Goggles on a strap, a half mask over the nose and the mouth with a
    filter at each side, and a close hood."""
    y, z = p[:, 1], p[:, 2]
    shape = smin(base, ellipsoid(p, (0, 0.11, 0.08), (0.045, 0.045, 0.045)), 0.02)
    half = smax(np.abs(shape - 0.006) - 0.006, smax((0.03 - z).astype(F), (y - 0.14).astype(F), 0.006), 0.006)
    half = smax(half, (0.055 - y).astype(F), 0.006)
    out.add(half, DARK, 0.004)
    for s in (-1, 1):
        out.add(cylinder(p, (s * 0.045, 0.09, 0.1), (s * 0.7, 0, 0.7), 0.021, 0.014, 0.007), ACCENT, 0.004)
        out.add(cylinder(p, (s * 0.032, 0.165, 0.098), (s * 0.15, 0, 1), 0.019, 0.01, 0.005), DARK, 0.003)
        out.add(cylinder(p, (s * 0.032, 0.165, 0.106), (s * 0.15, 0, 1), 0.015, 0.004, 0.002), LENS, 0.002)
    # The goggles' strap runs under the hood, which comes from within the
    # skin (a gap between the two would be a sliver).
    hoodd = smax(np.abs(b2 - 0.008) - 0.0085, smax((z - 0.04).astype(F), (-0.03 - y).astype(F), 0.01), 0.01)
    hoodd = smax(hoodd, -ellipsoid(p, (0, 0.13, 0.1), (0.075, 0.1, 0.06)), 0.006)
    out.add(hoodd - folds(p, 0.003, 0.03, 133), SHIRT, 0.004)


def halfplate(p, b2, out):
    """A plate of metal over the left of the skull and the face, its seams,
    a lens of light for the left eye, a port where the ear was."""
    y = p[:, 1]
    region = smax((p[:, 0] + 0.004).astype(F), (0.075 - y).astype(F), 0.004)
    out.shell(b2, region, 0.006, SHELL, 0.003)
    out.cut(np.maximum(np.abs(y - 0.215) - 0.0015, (p[:, 0] + 0.006)).astype(F), 0.001)
    out.cut(np.maximum(np.abs(p[:, 2] + 0.03) - 0.0015, (p[:, 0] + 0.006)).astype(F), 0.001)
    out.add(cylinder(p, (-0.032, 0.164, 0.092), (-0.15, 0, 1), 0.017, 0.006, 0.002), METAL, 0.002)
    out.add(sphere(p, (-0.032, 0.164, 0.094), 0.011), LENS, 0.001)
    out.add(cylinder(p, (-0.085, 0.152, -0.01), (1, 0, 0), 0.02, 0.008, 0.003), METAL, 0.002)
    out.add(cylinder(p, (-0.093, 0.152, -0.01), (1, 0, 0), 0.01, 0.003, 0.001), LENS, 0.001)


def visor(p, out):
    """A dome over all the head, a band of light for the eyes across it,
    a guard over the jaw, and an aerial at the left."""
    y, z = p[:, 1], p[:, 2]
    outer = ellipsoid(p, (0, 0.175, -0.008), (0.1, 0.12, 0.116))
    dome = smax(np.abs(outer + 0.006) - 0.006, (0.05 - y).astype(F), 0.006)
    jaw = smax(np.abs(ellipsoid(p, (0, 0.1, 0.02), (0.085, 0.07, 0.09)) + 0.005) - 0.006,
               smax((y - 0.12).astype(F), (0.02 - y).astype(F), 0.004), 0.006)
    out.add(smin(dome, jaw, 0.01), SHELL, 0.004)
    band = smax(np.abs(outer + 0.002) - 0.004, smax(np.abs(y - 0.163) - 0.015, (0.0 - z).astype(F), 0.004), 0.002)
    out.add(band, LENS, 0.002)
    for s in (-1, 1):
        out.add(cylinder(p, (s * 0.1, 0.165, -0.01), (1, 0, 0), 0.025, 0.006, 0.003), METAL, 0.002)
    out.add(capsule(p, (-0.1, 0.18, -0.04), (-0.105, 0.33, -0.06), 0.0028), METAL, 0.001)


def headset(p, out):
    for s in (-1, 1):
        out.add(cylinder(p, (s * 0.087, 0.155, -0.008), (1, 0, 0), 0.036, 0.016, 0.008), DARK, 0.004)
        out.add(cylinder(p, (s * 0.104, 0.155, -0.008), (1, 0, 0), 0.026, 0.006, 0.004), DARK, 0.002)
    rho = np.sqrt(p[:, 0] ** 2 + (p[:, 1] - 0.165) ** 2)
    qa = np.abs(rho - 0.116) - 0.003
    qb = np.abs(p[:, 2] + 0.008) - 0.011
    band = np.sqrt(np.maximum(qa, 0) ** 2 + np.maximum(qb, 0) ** 2) + np.minimum(np.maximum(qa, qb), 0) - 0.002
    band = smax(band.astype(F), -plane(p, (0, 1, 0), (0, 0.17, 0)), 0.004)
    out.add(band, DARK, 0.003)
    out.add(chain(p, [(-0.095, 0.15, 0.02), (-0.08, 0.125, 0.06), (-0.04, 0.105, 0.098)],
                  [0.004, 0.0035, 0.003]), DARK, 0.002)
    out.add(sphere(p, (-0.035, 0.104, 0.101), 0.006), DARK, 0.002)


def cap_over(p, base, out, stuff, thick, front, back, fold=False, tall=False):
    y, z = p[:, 1], p[:, 2]
    t = np.clip((z + 0.06) / 0.12, 0, 1)
    edge = back + (front - back) * t
    region = (edge - y)
    d = np.abs(base - thick * 0.5) - thick * 0.5
    if tall:
        d = smin(d, ellipsoid(p, (0, 0.24, -0.02), (0.07, 0.05, 0.08)), 0.03)
    d = smax(d, region.astype(F), 0.006)
    knit = F(0.0016) * np.sin(np.arctan2(p[:, 0], p[:, 2]) * 60)
    d = d - knit
    out.add(d, stuff, 0.004)
    if fold:
        band = np.abs(base - 0.009) - 0.009
        b_reg = np.maximum(region.astype(F) + 0.0, (y - (edge + 0.028)).astype(F))
        band = smax(band, b_reg, 0.004) - knit
        out.add(band, stuff, 0.003)


def ball_cap(p, base, out):
    cap_over(p, base, out, HAT, 0.011, 0.2, 0.15)
    # The brim, bent down a little at its sides.
    q = p - v3((0, 0.198, 0.1))
    bend = F(0.25) * q[:, 0] ** 2 / 0.005
    brim = box(np.stack([q[:, 0], q[:, 1] + bend * 0.03, q[:, 2]], 1), (0, 0, 0.0), (0.07, 0.004, 0.045),
               0.003, rot(rx=0.18))
    brim = smax(brim, -sphere(p, (0, 0.19, -0.02), 0.098), 0.002)
    out.add(brim, HAT, 0.004)
    out.add(sphere(p, (0, 0.274, -0.02), 0.008), HAT, 0.003)
    out.add(box(p, (0, 0.235, 0.083), (0.022, 0.014, 0.004), 0.003, rot(rx=-0.5)), ACCENT, 0.002)
    # Glasses: two dark lenses, their frame, the arms to the ears.
    for s in (-1, 1):
        out.add(box(p, (s * 0.032, 0.162, 0.094), (0.022, 0.012, 0.003), 0.004, rot(ry=s * 0.22)), LENS, 0.0)
        out.add(capsule(p, (s * 0.054, 0.168, 0.085), (s * 0.08, 0.165, 0.0), 0.0022), DARK, 0.001)
    out.add(capsule(p, (-0.012, 0.168, 0.098), (0.012, 0.168, 0.098), 0.0025), DARK, 0.001)


def wrap(p, base, out):
    """A long scarf wound about the head and the neck: the face open."""
    y, z = p[:, 1], p[:, 2]
    x = np.abs(p[:, 0])
    face_open = ellipsoid(p, (0, 0.135, 0.1), (0.064, 0.082, 0.08))
    thick = 0.016
    d = np.abs(base - thick * 0.5) - thick * 0.5
    d = smin(d, ellipsoid(p, (0, 0.215, -0.02), (0.088, 0.065, 0.1)), 0.03)
    d = smin(d, cone(p, (0, -0.04, -0.01), (0, 0.08, -0.01), 0.07, 0.066), 0.03)
    d = smax(d, -face_open, 0.01)
    # Where it is wound: ridges across it, slanting.
    wind = np.sin((y * 1.0 + p[:, 0] * 0.4 + z * 0.3) * 140 + noise(p, 0.03, 51) * 3)
    d = d - F(0.003) * wind - folds(p, 0.006, 0.03, 53)
    d = smax(d, -plane(p, (0, 1, 0), (0, -0.05, 0)), 0.01)
    out.add(d, SCARF, 0.004)
    # The end, tucked at the side.
    tail = chain(p, [(0.07, 0.2, -0.06), (0.095, 0.15, -0.075), (0.1, 0.08, -0.07), (0.095, 0.02, -0.06)],
                 [0.018, 0.02, 0.02, 0.016]) - folds(p, 0.005, 0.02, 55)
    out.add(tail, SCARF, 0.01)


def helmet(a):
    def f(p):
        outer = ellipsoid(p, (0, 0.18, -0.014), (0.1, 0.106, 0.119))
        inner = ellipsoid(p, (0, 0.18, -0.014), (0.088, 0.094, 0.107))
        d = smax(outer, -inner, 0.004)
        # High cut: up over the ears, down at the brow and the nape.
        y, z = p[:, 1], p[:, 2]
        t = np.clip((z + 0.07) / 0.13, 0, 1)
        rim = 0.125 + 0.047 * t * t * (3 - 2 * t)
        low = rim - y
        d = smax(d, low.astype(F), 0.006)
        ears = capsule(p, (-0.2, 0.135, -0.005), (0.2, 0.135, -0.005), 0.045)
        d = smax(d, -ears, 0.01)
        out = Field(p, d, SHELL)
        # A rim of rubber about its edge.
        rimd = np.abs(low.astype(F) + 0.004) - 0.004
        out.add(smax(np.abs(outer + 0.006) - 0.008, rimd, 0.002), DARK, 0.002)
        # Rails at the sides, a mount before for what is worn over the eyes.
        for s in (-1, 1):
            out.add(box(p, (s * 0.096, 0.19, -0.02), (0.008, 0.012, 0.055), 0.004, rot(rz=s * 0.3)), DARK, 0.003)
            for k in (-1, 0, 1):
                out.add(box(p, (s * 0.103, 0.19, -0.02 + k * 0.03), (0.004, 0.004, 0.006), 0.002), DARK, 0.001)
        out.add(box(p, (0, 0.24, 0.1), (0.022, 0.02, 0.012), 0.006, rot(rx=-0.6)), DARK, 0.004)
        # Patches of hook-and-loop on the top and the back.
        out.shell(outer, box(p, (0, 0.28, -0.02), (0.04, 0.05, 0.05), 0.0), 0.002, ACCENT if a['team'] == 0 else PAD, 0.002)
        out.shell(outer, box(p, (0, 0.17, -0.13), (0.04, 0.025, 0.05), 0.0), 0.002, PAD, 0.002)
        # The chin strap.
        for s in (-1, 1):
            out.add(chain(p, [(s * 0.075, 0.14, 0.0), (s * 0.075, 0.1, 0.02), (s * 0.06, 0.06, 0.05)],
                          [0.004] * 3), STRAP, 0.002)
        out.add(chain(p, [(-0.06, 0.06, 0.05), (0, 0.045, 0.075), (0.06, 0.06, 0.05)], [0.0045] * 3), STRAP, 0.002)
        return out
    return f, (-0.13, 0.02, -0.15), (0.13, 0.31, 0.16), 0.003, 1600


def upper_arm(a):
    kind = a['arm']
    strong = 1.12 if kind == 'tee' else 1.0

    def f(p):
        if kind == 'mech':
            return mech_limb(p, upper_body(p, 1.04), (-0.03, -0.13), (-0.15, -0.26), 0.062, 0.0)
        base = upper_body(p, strong)
        sleeve = 0.004 if kind != 'loose' else 0.009
        body = base - sleeve
        body = body - folds(p, 0.007 if kind == 'loose' else 0.004, 0.04, 61)
        body = body - rings(p, -0.29, -0.2, 0.0025, 0.016, 62)
        out = Field(p, body, SHIRT)
        if kind == 'tee':
            # The sleeve ends high: the arm bare below its hem.
            y = p[:, 1]
            arm = base - folds(p, 0.0012, 0.03, 63)
            sl = smax(body, plane(p, (0, -1, 0), (0, -0.12, 0)), 0.003)
            out = Field(p, arm, SKIN)
            out.add(sl, SHIRT, 0.003)
            hem = torus(p, (0, -0.118, 0.0), None, 0.057, 0.005)
            out.add(hem, SHIRT, 0.003)
        else:
            # A pocket on the sleeve's front, its flap; a seam down the inside.
            out.add(box(p, (0.0, -0.08, 0.055), (0.026, 0.032, 0.009), 0.006, rot(rx=-0.2)), SHIRT, 0.006)
            out.add(box(p, (0.0, -0.052, 0.06), (0.028, 0.009, 0.01), 0.004, rot(rx=-0.2)), SHIRT, 0.003)
            out.cut(capsule(p, (-0.052, -0.02, 0.0), (-0.042, -0.27, 0.0), 0.0016), 0.002)
        if kind == 'band':
            band = torus(p, (0, -0.1, 0.0), None, 0.056, 0.008)
            out.add(band, ACCENT, 0.004)
        if a['team'] == 0 and kind == 'sleeve':
            # The side's patch on the outside of the arm.
            out.shell(base - sleeve, box(p, (0.06, -0.06, 0.0), (0.03, 0.028, 0.026), 0.0), 0.0025, ACCENT, 0.002)
        return out
    return f, (-0.09, -0.35, -0.09), (0.09, 0.07, 0.09), 0.0028, 900


def forearm(a):
    kind = a['fore']

    def f(p):
        base = fore_body(p)
        y = p[:, 1]
        if kind == 'mech':
            out = mech_limb(p, base, (-0.02, -0.11), (-0.13, -0.215), 0.046, -0.235)
            out.add(box(p, (0.0, -0.12, 0.044), (0.006, 0.05, 0.003), 0.002), LENS, 0.001)
            return out
        if kind == 'bracer':
            arm = base - F(0.0008) * noise(p, 0.004, 71)
            out = Field(p, arm, SKIN)
            out.shell(arm, slab(p, (0, 1, 0), (0, -0.165, 0), 0.06), 0.009, STRAP, 0.003)
            for yy in (-0.13, -0.165, -0.2):
                out.add(sphere(p, (0.0, yy, 0.036), 0.005), METAL, 0.001)
                out.add(sphere(p, (0.036, yy, 0.0), 0.005), METAL, 0.001)
            out.add(torus(p, (0, -0.1, 0.0), None, 0.044, 0.01) - F(0.004) * fbm(p, 0.01, 2, 135), SCARF, 0.004)
            return out
        if kind == 'bare':
            arm = base - F(0.0008) * noise(p, 0.004, 71)
            out = Field(p, arm, SKIN)
            # A watch on the wrist.
            out.add(cylinder(p, (0, -0.22, 0.0), (0, 1, 0), 0.034, 0.008, 0.003), DARK, 0.002)
            out.add(cylinder(p, (0, -0.22, 0.031), (0, 0, 1), 0.012, 0.004, 0.002), METAL, 0.001)
            return out
        if kind == 'rolled':
            arm = base
            out = Field(p, arm, SKIN)
            sl = smax(base - 0.005 - folds(p, 0.004, 0.03, 72), plane(p, (0, -1, 0), (0, -0.07, 0)), 0.003)
            out.add(sl, SHIRT, 0.003)
            roll = torus(p, (0, -0.075, 0.003), None, 0.047, 0.012) - folds(p, 0.004, 0.015, 73)
            out.add(roll, SHIRT, 0.004)
            return out
        loose = kind == 'loose'
        body = base - (0.009 if loose else 0.004) - folds(p, 0.008 if loose else 0.004, 0.04, 74)
        body = body - rings(p, -0.08, 0.0, 0.0022, 0.015, 75)
        out = Field(p, body, SHIRT)
        # The cuff at the wrist.
        out.add(cylinder(p, (0, -0.235, 0.0), (0, 1, 0), 0.036 if not loose else 0.04, 0.016, 0.006), SHIRT, 0.004)
        if kind == 'padded':
            # A pad on the elbow, its strap.
            pad = ellipsoid(p, (0, -0.01, -0.03), (0.04, 0.05, 0.03))
            pad = smax(np.abs(pad) - 0.006, plane(p, (0, 0, 1), (0, 0, -0.01)), 0.006)
            out.add(pad, PAD, 0.004)
            out.shell(body, slab(p, (0, 1, 0), (0, -0.06, 0), 0.008), 0.004, STRAP, 0.002)
        return out
    return f, (-0.08, -0.3, -0.08), (0.08, 0.06, 0.08), 0.0026, 900


def mech_limb(p, base, first, second, top_r, ring):
    """A limb of metal: a dark sheath at the joints, two plates over it
    from `first` and from `second` (their tops and bottoms in y), a
    piston down its front, a ring `top_r` about at its top and one at
    `ring` (none at 0)."""
    y = p[:, 1]
    out = Field(p, base - 0.002, DARK)
    for top, low in (first, second):
        band = smax((y - top).astype(F), (low - y).astype(F), 0.004)
        out.shell(base, band, 0.012, SHELL, 0.004)
    out.add(capsule(p, (0.0, first[0] - 0.01, 0.05), (0.0, second[1] + 0.01, 0.047), 0.006), METAL, 0.002)
    out.add(torus(p, (0, first[0] + 0.012, 0.0), None, top_r, 0.006), METAL, 0.002)
    if ring:
        out.add(torus(p, (0, ring, 0.0), None, 0.034, 0.006), METAL, 0.002)
    return out


def finger_joints(x, y, bones, bends):
    p = np.array([x, y, 0.001])
    out = [p.copy()]
    a = 0.0
    for k in range(3):
        a += math.radians(bends[k])
        p = p + np.array([0.0, -math.cos(a), math.sin(a)]) * bones[k]
        out.append(p.copy())
    return out


def hand(a, fore=False):
    bare_tips = a['hand'] == 'fingerless'

    def f(p):
        # The back of the hand and the palm, from the wrist to the knuckles.
        d = ellipsoid(p, (0.0, -0.05, 0.004), (0.041, 0.055, 0.017))
        d = smin(d, box(p, (0.001, -0.07, 0.003), (0.037, 0.028, 0.012), 0.01), 0.012)
        d = smin(d, ellipsoid(p, (0.0, -0.005, 0.0), (0.032, 0.02, 0.022)), 0.02)
        # The ball of the little finger's side.
        d = smin(d, capsule(p, (0.022, -0.015, 0.008), (0.026, -0.06, 0.009), 0.012), 0.012)
        out = Field(p, d, GLOVE)
        tips = []
        for k, (x, y, bones, r, bends) in enumerate(FINGERS):
            if fore and k == 0:
                bends = ROUND_FIRST
            j = finger_joints(x, y, bones, bends)
            root = j[0] + np.array([0.0, 0.018, -0.002])
            pts = [root, j[0], j[1], j[2], j[3]]
            # The tip is the last bone's end less its radius.
            e = j[3] - j[2]
            e = e / np.linalg.norm(e)
            pts[-1] = j[3] - e * r * 0.85
            radii = [r * 1.2, r * 1.15, r * 1.02, r * 0.95, r * 0.86]
            fd = chain(p, pts, radii)
            # Knuckles a little proud.
            for jj in (j[1], j[2]):
                fd = smin(fd, sphere(p, jj, r * 1.03), 0.004)
            out.add(fd, GLOVE, 0.008)
            tips.append((j, r))
        thumb_web = [(-0.026, -0.086, 0.0), (-0.033, -0.064, 0.008), (-0.036, -0.05, 0.016)] if fore else \
            [(-0.026, -0.086, 0.0), (-0.034, -0.062, 0.006), (-0.04, -0.047, 0.02)]
        out.add(chain(p, thumb_web, [0.0095, 0.011, 0.0115]), GLOVE, 0.01)
        if fore:
            thumb = [(-0.012, -0.008, 0.001), (-0.026, -0.024, 0.01), (-0.04, -0.036, 0.022),
                     (-0.055, -0.046, 0.03), (-0.069, -0.051, 0.034), (-0.079, -0.054, 0.0355)]
        else:
            thumb = [(-0.012, -0.008, 0.001), (-0.026, -0.028, 0.012), (-0.038, -0.045, 0.03),
                     (-0.046, -0.06, 0.045), (-0.051, -0.074, 0.053), (-0.053, -0.084, 0.0555)]
        out.add(chain(p, thumb, [0.0175, 0.0172, 0.0135, 0.0118, 0.011, 0.0098]), GLOVE, 0.012)
        if bare_tips:
            # Fingerless: the last two bones bare.
            for (j, r) in tips:
                mid = j[1] + (j[2] - j[1]) * 0.35
                out.paint((np.linalg.norm(p - mid, axis=1) < 0.06) & (
                    ((p - mid) @ (j[3] - j[1])) > 0) & (out.d > -0.003) & (out.m == GLOVE), SKIN)
            tip = np.array(thumb[3])
            out.paint((((p - tip) @ (np.array(thumb[-1]) - np.array(thumb[2]))) > 0) & (out.m == GLOVE), SKIN)
        # Padding over the knuckles, on the back of the hand.
        knuckles = capsule(p, (-0.03, -0.092, -0.012), (0.03, -0.086, -0.012), 0.009)
        out.add(knuckles, PAD, 0.006)
        out.add(box(p, (0.0, -0.045, -0.016), (0.026, 0.024, 0.004), 0.004), PAD, 0.005)
        # The cuff about the wrist, its tab.
        out.add(cylinder(p, (0, 0.005, 0.0), (0, 1, 0), 0.036, 0.014, 0.006), STRAP, 0.004)
        out.add(box(p, (0.0, 0.003, -0.032), (0.014, 0.012, 0.004), 0.003), STRAP, 0.002)
        return out
    return f, (-0.1, -0.18, -0.05), (0.06, 0.035, 0.085), 0.0017, 1500


def thigh(a):
    kind = a['thigh']

    def f(p):
        base = thigh_body(p)
        body = base - 0.006 - folds(p, 0.008, 0.06, 81)
        body = body - rings(p, -0.46, -0.36, 0.003, 0.02, 82)
        out = Field(p, body, LEGS)
        # The seam down the outside.
        out.cut(capsule(p, (0.088, -0.02, 0.0), (0.062, -0.44, 0.0), 0.0015), 0.002)
        if kind == 'cargo':
            # A cargo pocket on the outside, its flap, a button.
            pk = box(p, (0.078, -0.22, 0.012), (0.022, 0.065, 0.05), 0.012, rot(rz=0.08))
            pk = pk - folds(p, 0.003, 0.02, 83)
            out.add(pk, LEGS, 0.006)
            out.add(box(p, (0.086, -0.162, 0.012), (0.02, 0.014, 0.053), 0.006, rot(rz=0.08)), LEGS, 0.004)
            out.add(cylinder(p, (0.105, -0.16, 0.012), (1, 0, 0), 0.006, 0.003, 0.001), DARK, 0.001)
        return out
    return f, (-0.12, -0.53, -0.12), (0.13, 0.11, 0.13), 0.0036, 1100


def shin(a):
    kind = a['shin']

    def f(p):
        base = shin_body(p)
        body = base - 0.006 - folds(p, 0.007, 0.05, 91)
        # The trousers bunched over the boot.
        y = p[:, 1]
        body = body - F(0.007) * np.exp(-((y + 0.3) / 0.03) ** 2) * (0.6 + 0.8 * noise(p, 0.02, 92))
        body = body - rings(p, -0.1, 0.05, 0.0025, 0.018, 93)
        out = Field(p, body, LEGS)
        out.cut(capsule(p, (0.06, 0.02, 0.0), (0.044, -0.3, 0.0), 0.0015), 0.002)
        if kind == 'kneepad':
            pad = ellipsoid(p, (0, -0.005, 0.045), (0.055, 0.065, 0.04))
            pad = smax(np.abs(pad) - 0.01, plane(p, (0, 0, -1), (0, 0, 0.02)), 0.008)
            out.add(pad, PAD, 0.006)
            for yy in (0.035, -0.05):
                out.shell(body, slab(p, (0, 1, 0), (0, yy, 0), 0.008), 0.005, STRAP, 0.002)
        return out
    return f, (-0.1, -0.5, -0.1), (0.1, 0.1, 0.12), 0.0034, 1000


def boot(a):
    def f(p):
        y = p[:, 1]
        # The shaft about the ankle, the heel, the foot to a rounded toe.
        d = cone(p, (0, 0.14, -0.006), (0, -0.02, -0.004), 0.043, 0.047)
        d = smin(d, ellipsoid(p, (0, -0.045, -0.035), (0.048, 0.048, 0.055)), 0.03)
        d = smin(d, ellipsoid(p, (0.0, -0.05, 0.07), (0.05, 0.04, 0.11)), 0.04)
        d = smin(d, ellipsoid(p, (0.004, -0.058, 0.17), (0.048, 0.03, 0.065)), 0.03)
        d = smax(d, -plane(p, (0, 1, 0), (0, -0.074, 0)), 0.006)
        d = d - folds(p, 0.002, 0.02, 101)
        out = Field(p, d, BOOT)
        # The sole, thick, its heel, the tread under it.
        sole = box(p, (0.002, -0.083, 0.075), (0.054, 0.011, 0.155), 0.008)
        sole = smax(sole, -box(p, (0, -0.095, 0.075), (0.06, 0.005, 0.04), 0.003), 0.003)
        out.add(sole, SOLE, 0.004)
        out.add(box(p, (0.002, -0.068, 0.075), (0.055, 0.004, 0.157), 0.003), SOLE, 0.002)
        # The tongue and the laces crossing over it, the eyelets.
        out.add(box(p, (0, 0.03, 0.05), (0.022, 0.1, 0.012), 0.008, rot(rx=-0.35)), BOOT, 0.006)
        for k in range(6):
            yy = 0.12 - k * 0.028
            zz = 0.048 + k * 0.011 if yy > -0.02 else 0.09
            for s in (-1, 1):
                out.add(capsule(p, (-0.022, yy, zz - 0.004), (0.022, yy + s * 0.012, zz), 0.0028), LACE, 0.0015)
                out.add(sphere(p, (s * 0.026, yy, zz - 0.006), 0.004), METAL, 0.001)
        # A toe cap of rubber.
        toe = ellipsoid(p, (0.004, -0.058, 0.18), (0.05, 0.032, 0.067))
        out.shell(toe, plane(p, (0, 0, -1), (0, 0, 0.19)), 0.003, SOLE, 0.003)
        return out
    return f, (-0.08, -0.11, -0.11), (0.08, 0.2, 0.27), 0.003, 1400


# ---- the agents' parts and the file -------------------------------------------------------

MAKERS = {
    'pelvis': pelvis, 'chest': chest, 'head': head, 'bare': lambda a: head(a, bare=True),
    'helmet': helmet, 'upper': upper_arm, 'fore': forearm, 'hand': hand,
    'hand_fore': lambda a: hand(a, fore=True), 'thigh': thigh, 'shin': shin, 'boot': boot,
}


def jobs():
    """Every shape the agents wear, each once: its key, which maker and
    agent make it, and the table of which shape each agent's part is."""
    shapes = {}
    table = [[255] * PARTS for _ in AGENTS]

    def use(agent, part, key, maker):
        if key not in shapes:
            shapes[key] = (len(shapes), (maker, agent))
        table[agent][part] = shapes[key][0]

    for i, a in enumerate(AGENTS):
        t = a['team']
        use(i, PELVIS, ('pelvis', a['pelvis']), 'pelvis')
        use(i, CHEST, ('chest', a['chest']), 'chest')
        use(i, HEAD, ('head', a['head'], a['beard']), 'head')
        if a['head'] in COVERED:
            use(i, HEAD_BARE, ('bare', a['beard']), 'bare')
        else:
            table[i][HEAD_BARE] = table[i][HEAD]
        use(i, HELMET, ('helmet', t), 'helmet')
        use(i, UPPER, ('upper', a['arm'], t if a['arm'] == 'sleeve' else 0), 'upper')
        use(i, FORE, ('fore', a['fore']), 'fore')
        use(i, HAND, ('hand', a['hand']), 'hand')
        use(i, HAND_FORE, ('hand_fore', a['hand']), 'hand_fore')
        use(i, THIGH, ('thigh', a['thigh']), 'thigh')
        use(i, SHIN, ('shin', a['shin']), 'shin')
        use(i, BOOT_P, ('boot',), 'boot')
    order = sorted(shapes.items(), key=lambda kv: kv[1][0])
    return [(k, m) for k, (_, m) in order], table


CLOTH_PARTS = {'pelvis', 'chest', 'upper', 'fore', 'thigh', 'shin'}


def build(job):
    """A part as it is seen near, and as from far off."""
    key, (maker, agent) = job
    f, lo, hi, cell, target = MAKERS[maker](AGENTS[agent])
    V, T = mesh(f, lo, hi, cell)
    from figsdf import project
    V = project(f, V, cell * 0.25)
    S = f(V).m
    V, T, S = reduce(V, T, S, target, cell * TOL)
    near = finished(key, f, V, T, S, cell, True)
    # (The borders between stuffs let go: from far off a seam that wanders
    # a centimetre is not seen, and kept they hold the most corners.)
    Vf, Tf, Sf = reduce(V, T, S, max(len(T) // FAR_SHARE, 150), cell * FAR_TOL, keep_edges=False)
    return near, finished(key, f, Vf, Tf, Sf, cell, False)


def finished(key, f, V, T, S, cell, near):
    V, N, S, ao = finish(f, V, T, cell * 0.25, 0.03 if key[0] in ('chest', 'pelvis') else 0.015)
    # How far the surface is from the field: at each triangle's middle
    # and the middles of its edges (granskning 0085, fynd 1).
    mids = [V[T].mean(axis=1)] + [(V[T[:, i]] + V[T[:, (i + 1) % 3]]) * 0.5 for i in range(3)]
    off = max(float(np.abs(f(p.astype(F)).d).max()) for p in mids)
    assert off < (0.012 if near else 0.04), (key, off)
    if key[0] in CLOTH_PARTS:
        src, T, uv = cylinder_uv(V, T)
        V, N, S, ao = V[src], N[src], S[src], ao[src]
    else:
        uv = np.zeros((len(V), 2), F)
    return key, V, N, uv, S, ao, T


def octa(n):
    n = n / np.abs(n).sum(1, keepdims=True)
    x, y, z = n[:, 0], n[:, 1], n[:, 2]
    ox = np.where(z >= 0, x, (1 - np.abs(y)) * np.sign(x + 1e-30))
    oy = np.where(z >= 0, y, (1 - np.abs(x)) * np.sign(y + 1e-30))
    return np.clip(np.round(np.stack([ox, oy], 1) * 127), -127, 127).astype(np.int8)


def shape_bytes(b):
    """A shape as the file holds it."""
    key, V, N, uv, S, ao, T = b
    assert len(V) < 65536 and len(T) < 65536, key
    out = bytearray(struct.pack('<HH', len(V), len(T)))
    pos = np.clip(np.round(V * 32768), -32767, 32767).astype('<i2')
    nrm = octa(N.astype(np.float64))
    uvq = np.clip(np.round(uv * 4096), -32767, 32767).astype('<i2')
    st = S.astype(np.uint8)
    light = np.clip(np.round(ao * 255), 0, 255).astype(np.uint8)
    rec = np.zeros(len(V), dtype=[('p', '<i2', 3), ('n', 'i1', 2), ('uv', '<i2', 2), ('s', 'u1'), ('l', 'u1')])
    rec['p'] = pos
    rec['n'] = nrm
    rec['uv'] = uvq
    rec['s'] = st
    rec['l'] = light
    out += rec.tobytes()
    out += T.astype('<u2').tobytes()
    return bytes(out)


def pack(near, far, table):
    out = bytearray(b'VYF2')
    out += struct.pack('<BBB', len(near) + len(far), len(AGENTS), PARTS)
    for row in table:
        out += bytes(row)
    for b in near + far:
        out += b
    return bytes(out)


# What each shape of the file is (its key in `jobs`), one to a line, in
# the file's order: the file does not say, and `kept` needs to know.
KEYS = OUT.with_suffix('.keys')


def kept(shapes, table):
    """The shapes the file holds already, near and far, as it holds them,
    when its agents are the first of those now and wear the same, and
    each of its shapes is the part it is now (`KEYS`): a new agent's
    shapes come after them, and they need not be built again, which takes
    long. With `--again`, none: run it so when the making of a part the
    file holds has changed, which nothing here can see (granskning 0099,
    fynd 4)."""
    if '--again' in sys.argv or not OUT.exists() or not KEYS.exists():
        return [], []
    d = OUT.read_bytes()
    n, agents, parts = d[4], d[5], d[6]
    rows = [list(d[7 + a * parts:7 + (a + 1) * parts]) for a in range(agents)]
    if d[:4] != b'VYF2' or parts != PARTS or agents > len(AGENTS) or rows != table[:agents]:
        return [], []
    had = KEYS.read_text().splitlines()
    if len(had) != n // 2 or had != [repr(k) for k, _ in shapes[:n // 2]]:
        return [], []
    o = 7 + agents * parts
    blobs = []
    for _ in range(n):
        nv, nt = struct.unpack_from('<HH', d, o)
        size = 4 + nv * 14 + nt * 6
        blobs.append(d[o:o + size])
        o += size
    return blobs[:n // 2], blobs[n // 2:]


def main():
    shapes, table = jobs()
    near, far = kept(shapes, table)
    todo = shapes[len(near):]
    with Pool() as pool:
        both = pool.map(build, todo)
    near = near + [shape_bytes(n) for n, _ in both]
    far = far + [shape_bytes(f) for _, f in both]
    data = pack(near, far, table)
    OUT.write_bytes(data)
    KEYS.write_text(''.join(repr(k) + '\n' for k, _ in shapes))
    print(f'{OUT.name}: {len(near) + len(far)} shapes ({2 * len(todo)} built), {len(data)} bytes')


if __name__ == '__main__':
    main()
