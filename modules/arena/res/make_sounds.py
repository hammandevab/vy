#!/usr/bin/env python3
"""Arena's sounds: everything the game makes heard but its music.

    python3 modules/arena/res/make_sounds.py [--preview DIR] [--demo FILE]

writes modules/arena/res/ljud.vyl; with --preview every sound as a WAV
file to listen to, and with --demo one file that plays them in a row, as a
player would meet them (steps on each ground, each weapon, its reload, what
a shot hits, the grenades).

The page used to work its sounds out itself when it began (a crack, a body
and a thump for a shot, a thud for a step). These are made the same way,
from numbers, but here, where there is time for it: layers for each part of
a shot (the crack of the bullet, the blast at the muzzle, the thump, the
weapon's own action, the case that falls) and the village they are heard
in, steps for each ground a foot can come down on, the hands' work on each
weapon, and what a bullet hits. Each sound has a few takes, which the page
plays in turn so that a salvo or a run is not one sound over and over.

One channel at 48 000 samples a second, kept as QOA (tools/ljud/qoa.py).
(At 24 000 until Arena 14: Vy plays at 48 000, and a sound at half of it
is played with each sample between two drawn straight, which leaves a
mirror of its high in the top octave, heard as a tinny ring.)

A shot is its blast and the room close about it, short; the village's
answer, the long echo off the houses, is a sound of its own (`tail/...`)
that the page plays once when a salvo ends. Until Arena 14 each shot
carried its own echo of two seconds, and a salvo of ten was ten echoes
over each other: heard as a shot in a bowl. Nothing near the body (a step,
the hands' work) has a single reflection a few ms after it, which colours
a sound as if it were in a box: the room about it is diffuse.

The file (little-endian):

    "VYL1", u8 sounds
    per sound: u8 takes
    per take: u32 bytes of QOA, u32 sum of its samples
    then every take's QOA file, in order

The sum is FNV-1a over the samples as this file's own decoder gives them,
low byte first: the page's tests hold their decoder against it. The sounds
are in the order of `sound::cue` in src/sound.rs.
"""

import os
import struct
import subprocess
import sys
import wave
import zlib

import numpy as np
from scipy import signal

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "tools", "ljud"))
import qoa  # noqa: E402

SR = 48000

# --------------------------------------------------------------------------
# Means: noise, filters, envelopes, resonances, a village to hear them in.


class Take:
    """One sound being made: samples as floats, and chance of its own,
    seeded by the sound's name and the take's number, so that each sound
    is the same whatever is made before it."""

    def __init__(self, name, take, seconds):
        seed = zlib.crc32(f"{name}/{take}".encode())
        self.rng = np.random.default_rng(seed)
        self.x = np.zeros(int(seconds * SR))

    def n(self):
        return len(self.x)

    def add(self, at, y, level=1.0):
        """Mix `y` in from `at` seconds on."""
        i = int(round(at * SR))
        if i >= len(self.x):
            return
        y = y[: len(self.x) - i]
        self.x[i : i + len(y)] += level * y

    def noise(self, seconds):
        return self.rng.standard_normal(int(seconds * SR))

    def u(self, lo, hi):
        return float(self.rng.uniform(lo, hi))


def sos(kind, fc, order=2):
    return signal.butter(order, fc, btype=kind, fs=SR, output="sos")


def lowpass(x, fc, order=2):
    return signal.sosfilt(sos("lowpass", min(fc, SR * 0.45), order), x)


def highpass(x, fc, order=2):
    return signal.sosfilt(sos("highpass", fc, order), x)


def bandpass(x, lo, hi, order=2):
    return signal.sosfilt(sos("bandpass", [lo, min(hi, SR * 0.45)], order), x)


def times(n):
    return np.arange(n) / SR


def decay(n, t60, attack=0.0005, hold=0.0):
    """Up in `attack` seconds, level for `hold`, then down by 60 dB in
    `t60` seconds."""
    t = times(n)
    e = np.power(10.0, -3.0 * np.maximum(t - attack - hold, 0.0) / t60)
    if attack > 0:
        e *= np.minimum(t / attack, 1.0)
    return e


def swell(n, rise, fall):
    """A bell over `n` samples: up for `rise` of it, down for the rest."""
    t = np.linspace(0.0, 1.0, n)
    up = np.sin(np.minimum(t / rise, 1.0) * np.pi / 2) ** 2
    down = np.cos(np.clip((t - rise) / max(fall, 1e-6), 0.0, 1.0) * np.pi / 2) ** 2
    return up * down


def modes(n, freqs, t60s, amps, rng, attack=0.0002):
    """Struck things: a sum of tones that each fade at their own rate."""
    t = times(n)
    y = np.zeros(n)
    for f, d, a in zip(freqs, t60s, amps):
        if f >= SR * 0.45:
            continue
        ph = rng.uniform(0, 2 * np.pi)
        y += a * np.sin(2 * np.pi * f * t + ph) * np.power(10.0, -3.0 * t / d)
    if attack > 0:
        y *= np.minimum(t / attack, 1.0)
    return y


def grains(n, rate, env, lo, hi, rng, width=(0.0003, 0.0015)):
    """Grit: little bursts of noise at random moments, `rate` a second
    at their densest, under `env`."""
    y = np.zeros(n)
    t = 0.0
    total = n / SR
    while True:
        t += rng.exponential(1.0 / rate)
        if t >= total:
            break
        i = int(t * SR)
        if rng.uniform() > env[i]:
            continue
        w = int(rng.uniform(*width) * SR) + 2
        g = rng.standard_normal(w) * np.hanning(w) * rng.uniform(0.3, 1.0)
        j = min(n, i + w)
        y[i:j] += g[: j - i]
    return bandpass(y, lo, hi)


def sweep(n, f0, f1, curve, rng):
    """A tone gliding from `f0` to `f1` Hz, `curve` seconds to get most
    of the way."""
    t = times(n)
    f = f1 + (f0 - f1) * np.exp(-t / curve)
    return np.sin(2 * np.pi * np.cumsum(f) / SR + rng.uniform(0, 2 * np.pi))


def friction(take, seconds, lo, hi, rough=0.5):
    """Something sliding against something: noise in a band, with the
    unevenness of the slide."""
    n = int(seconds * SR)
    y = bandpass(take.noise(seconds), lo, hi)
    wobble = lowpass(take.rng.standard_normal(n), 60.0)
    wobble = 1.0 + rough * wobble / (np.abs(wobble).max() + 1e-9)
    return y * np.maximum(wobble, 0.0) * swell(n, 0.25, 0.75)


def clack(take, f0, t60=0.035, bright=1.0, seconds=0.12):
    """Two pieces of steel meeting: a click and the short ring of the
    parts."""
    n = int(seconds * SR)
    r = take.rng
    ratios = np.array([1.0, 1.52, 2.13, 2.71, 3.36, 4.22, 5.37])
    freqs = f0 * ratios * r.uniform(0.96, 1.04, len(ratios))
    amps = np.array([1.0, 0.8, 0.6, 0.45, 0.35, 0.25, 0.18]) * np.power(
        bright, np.arange(len(ratios)) / 3.0
    )
    t60s = t60 * np.array([1.0, 0.85, 0.7, 0.6, 0.5, 0.42, 0.35])
    y = modes(n, freqs, t60s, amps, r) / 3.0
    click = highpass(take.noise(seconds), 2500.0) * decay(n, 0.004, attack=0.0)
    return y + 0.6 * click


def thud(take, seconds, fc, t60, attack=0.001):
    """Something soft and heavy coming down: low noise and a low tone."""
    n = int(seconds * SR)
    y = lowpass(take.noise(seconds), fc, order=3) * decay(n, t60, attack=attack)
    y /= np.abs(y).max() + 1e-9
    tone = sweep(n, fc * 0.6, fc * 0.3, 0.02, take.rng) * decay(n, t60 * 0.8, attack)
    return y + 0.5 * tone


def tinkle(take, seconds, f0, bounces=3, level=1.0):
    """A small piece of brass falling on the ground: a ring and smaller
    rings as it bounces."""
    out = np.zeros(int(seconds * SR))
    at = 0.0
    for b in range(bounces):
        n = int(0.08 * SR)
        f = f0 * take.u(0.95, 1.05)
        ring = modes(
            n,
            [f, f * 1.43, f * 2.32, f * 2.91],
            [0.035, 0.03, 0.022, 0.018],
            [1.0, 0.7, 0.5, 0.35],
            take.rng,
        )
        ring += highpass(take.noise(0.08), 4000.0) * decay(n, 0.004, attack=0.0) * 1.5
        i = int(at * SR)
        if i >= len(out):
            break
        j = min(len(out), i + n)
        out[i:j] += level * (0.55**b) * ring[: j - i]
        at += take.u(0.05, 0.11) * (0.75**b)
    return out


def ir(seconds, t60, early, seed, bright=4000.0, low=1.25, high=0.45):
    """How a sound is heard in the village: the walls of the houses near
    it first (`early`: delays in seconds and how much of the sound each
    sends back), then the air full of it, which fades a little slower in
    the low and much faster in the high."""
    rng = np.random.default_rng(seed)
    n = int(seconds * SR)
    t = times(n)
    out = np.zeros(n)
    for d, g in early:
        i = int(d * SR)
        if i < n:
            out[i] += g * rng.choice([-1.0, 1.0])
    out = lowpass(out, bright)
    tail = rng.standard_normal(n)
    pre = 0.012
    shape = np.clip((t - pre) / 0.06, 0.0, 1.0)
    bands = [
        (lowpass(tail, 300.0), t60 * low, 1.0),
        (bandpass(tail, 300.0, 2500.0), t60, 0.8),
        (highpass(tail, 2500.0), t60 * high, 0.35),
    ]
    late = np.zeros(n)
    for b, d, g in bands:
        late += g * b * np.power(10.0, -3.0 * t / d)
    late *= shape
    late /= np.sqrt(np.sum(late**2)) + 1e-9
    out /= np.sqrt(np.sum(out**2)) + 1e-9
    return 0.6 * out + late


def room(x, response, wet):
    """`x` heard in the place `response` stands for: what came straight,
    and `wet` of what the place gives back."""
    w = signal.fftconvolve(x, response)[: len(x)]
    return x + wet * w * (np.abs(x).max() / (np.abs(w).max() + 1e-9))


def drive(x, amount):
    """Pushed into a soft limit: louder in the body, rounder at the top."""
    peak = np.abs(x).max() + 1e-9
    return np.tanh(amount * x / peak) / np.tanh(amount) * peak


# The places sounds are heard in, made once.
VILLAGE = ir(
    1.8,
    0.9,
    [(0.021, 0.5), (0.037, 0.4), (0.058, 0.35), (0.083, 0.3), (0.117, 0.28),
     (0.151, 0.22), (0.196, 0.2), (0.262, 0.15), (0.337, 0.12)],
    seed=1,
)
NEAR = ir(0.5, 0.2, [], seed=2, bright=6000.0)
# What is close about a shot: no reflection of its own, a short air; a
# heavy weapon's fills more of it, and longer.
CLOSE = ir(0.45, 0.16, [], seed=4, bright=7000.0)
CLOSE_BIG = ir(0.9, 0.34, [], seed=6, bright=5000.0)
BIG = ("heavy", "shotgun", "sniper", "revolver", "hunter", "launcher")
# What a shot far off comes with: the air between, and no more.
AWAY = ir(0.7, 0.45, [], seed=5, bright=1600.0)
FAR = ir(2.6, 1.6, [(0.09, 0.4), (0.21, 0.35), (0.38, 0.3), (0.55, 0.2)], seed=3, bright=1800.0)


def finish(x, peak=0.9, gate=-58.0, least=0.05):
    """The sound as it is kept: no slow drift, its silent end cut off
    with a short fade, and its loudest sample at `peak`."""
    x = highpass(x, 30.0)
    x = x / (np.abs(x).max() + 1e-12)
    # Where it has fallen under `gate` dB for good: there it ends.
    env = np.abs(x)
    above = np.nonzero(env > 10 ** (gate / 20.0))[0]
    end = max(int(least * SR), (above[-1] + 1) if len(above) else 0)
    cut = end + int(0.01 * SR) >= len(x)
    end = min(len(x), end + int(0.01 * SR))
    x = x[:end]
    # A tail that still rings where the take ends fades over its last
    # part, as a sound that is far off does, and not in a few ms.
    fade = min(len(x), int((0.25 if cut else 0.012) * SR), len(x) // 4 if cut else len(x))
    x[len(x) - fade :] *= np.cos(np.linspace(0, np.pi / 2, fade)) ** 2
    rise = min(len(x), 6)
    x[:rise] *= np.linspace(0.0, 1.0, rise)
    # A slice of QOA (20 samples) of silence first: the decoder begins
    # with nothing behind it, and a slice that begins with a blow would
    # begin with a click.
    return np.concatenate([np.zeros(qoa.SLICE), x * peak])


# --------------------------------------------------------------------------
# Shots.


class Gun:
    def __init__(self, **k):
        self.crack = 0.0  # the bullet's own crack, faster than sound
        self.punch = 0.004  # how long the blast's push lasts, s
        self.blast = 1.0
        self.grit = 0.6  # the blast's noise
        self.lo, self.hi = 150.0, 6000.0
        self.blast_t60 = 0.09
        self.boom = 0.6  # the thump
        self.boom_f = 120.0
        self.boom_t60 = 0.16
        self.mech = []  # the action: (when, how loud, how high)
        self.drive = 2.5
        self.wet = 0.5
        self.roll = 0.0  # the long echo off the far houses
        self.case = None  # when the case lands, s, and how high it rings
        self.seconds = 1.0
        self.__dict__.update(k)


GUNS = {
    "pistol": Gun(crack=0.15, punch=0.003, grit=0.7, boom=0.5, boom_f=170.0,
                  blast_t60=0.07, boom_t60=0.12, mech=[(0.006, 0.35, 1900.0), (0.03, 0.22, 2400.0)],
                  wet=0.45, case=(0.34, 3800.0), seconds=0.85),
    "heavy": Gun(crack=0.2, punch=0.005, grit=0.75, boom=0.8, boom_f=125.0,
                 blast_t60=0.1, boom_t60=0.18, mech=[(0.007, 0.35, 1500.0), (0.036, 0.25, 2000.0)],
                 drive=3.0, wet=0.5, roll=0.15, case=(0.38, 3300.0), seconds=1.0),
    "smg": Gun(crack=0.12, punch=0.0028, grit=0.65, boom=0.45, boom_f=180.0, lo=200.0,
               blast_t60=0.05, boom_t60=0.09, mech=[(0.004, 0.4, 2100.0)],
               drive=2.2, wet=0.32, case=(0.3, 4100.0), seconds=0.55),
    "shotgun": Gun(crack=0.05, punch=0.008, grit=0.85, boom=1.0, boom_f=85.0, lo=90.0, hi=4500.0,
                   blast_t60=0.16, boom_t60=0.26, mech=[(0.01, 0.15, 1200.0)],
                   drive=3.2, wet=0.6, roll=0.3, seconds=1.3),
    "carbine": Gun(crack=0.55, punch=0.004, grit=0.7, boom=0.7, boom_f=130.0,
                   blast_t60=0.09, boom_t60=0.16, mech=[(0.005, 0.3, 1700.0), (0.026, 0.2, 2300.0)],
                   drive=2.8, wet=0.42, roll=0.18, case=(0.36, 3500.0), seconds=1.0),
    "sniper": Gun(crack=0.9, punch=0.006, grit=0.8, boom=1.0, boom_f=90.0, lo=110.0,
                  blast_t60=0.13, boom_t60=0.24, mech=[(0.008, 0.12, 1300.0)],
                  drive=3.5, wet=0.6, roll=0.55, seconds=1.7),
    "revolver": Gun(crack=0.25, punch=0.0055, grit=0.85, boom=0.85, boom_f=115.0,
                    blast_t60=0.11, boom_t60=0.2, mech=[(0.002, 0.25, 2900.0)],
                    drive=3.2, wet=0.55, roll=0.25, seconds=1.1),
    "auto": Gun(crack=0.5, punch=0.0036, grit=0.7, boom=0.6, boom_f=140.0,
                blast_t60=0.07, boom_t60=0.11, mech=[(0.005, 0.35, 1800.0)],
                drive=2.6, wet=0.3, roll=0.05, case=(0.32, 3600.0), seconds=0.7),
    "lmg": Gun(crack=0.5, punch=0.0045, grit=0.75, boom=0.85, boom_f=105.0,
               blast_t60=0.08, boom_t60=0.12, mech=[(0.006, 0.4, 1400.0), (0.022, 0.2, 2600.0)],
               drive=3.0, wet=0.32, roll=0.08, case=(0.3, 3200.0), seconds=0.7),
    "hunter": Gun(crack=0.8, punch=0.0055, grit=0.75, boom=0.9, boom_f=100.0,
                  blast_t60=0.12, boom_t60=0.22, mech=[(0.008, 0.1, 1500.0)],
                  drive=3.3, wet=0.6, roll=0.5, seconds=1.55),
    # The grenade launcher (Arena 18): no crack, a deep hollow thump as
    # the round leaves the short fat barrel, and the drum turning.
    "launcher": Gun(crack=0.0, punch=0.008, blast=0.55, grit=0.35, lo=60.0, hi=2400.0,
                    blast_t60=0.05, boom=1.0, boom_f=62.0, boom_t60=0.14,
                    mech=[(0.012, 0.3, 900.0), (0.09, 0.25, 1300.0)],
                    drive=2.0, wet=0.4, roll=0.2, seconds=1.0),
    # The infiltrators' silenced pistol (Arena 25): no crack and hardly a
    # blast, a dull cough through the can, the slide's clack louder than
    # the shot.
    "silenced": Gun(crack=0.0, punch=0.002, blast=0.18, grit=0.45, lo=250.0, hi=2600.0,
                    blast_t60=0.03, boom=0.2, boom_f=210.0, boom_t60=0.05,
                    mech=[(0.004, 0.55, 2200.0), (0.024, 0.4, 2700.0)],
                    drive=1.2, wet=0.12, case=(0.3, 3900.0), seconds=0.55),
}


def axe(take):
    """The barbarians' axe through the air (Arena 25): the knife's swish,
    slower and lower, a heavier thing."""
    y = knife(take + 5).astype(np.float64)
    m = int(len(y) * 1.45)
    y = np.interp(np.linspace(0.0, len(y) - 1, m), np.arange(len(y)), y)
    y = lowpass(y, 2_600.0) * 1.3
    return finish(y, peak=0.85)


def zap(take):
    """A mage's staff letting a bolt go (Arena 25): a bright tone that
    falls, a shimmer over it, and a soft push of air."""
    k = Take("zap", take, 0.6)
    n = k.n()
    m = int(0.32 * SR)
    tone = sweep(m, k.u(1_900.0, 2_200.0), k.u(520.0, 600.0), 0.07, k.rng) * decay(m, 0.3, attack=0.004)
    over = sweep(m, k.u(3_800.0, 4_200.0), 1_200.0, 0.05, k.rng) * decay(m, 0.18, attack=0.002) * 0.35
    shimmer = bandpass(k.noise(0.6), 3_000.0, 7_000.0) * decay(n, 0.25, attack=0.01) * 0.2
    push = lowpass(k.noise(0.6), 300.0) * decay(n, 0.12, attack=0.003) * 1.5
    y = pad(tone + over, n, 0.0) + shimmer + push
    return finish(room(y, NEAR, 0.3), peak=0.75)


def rail(take):
    """The cyborgs' rail gun (Arena 25): a whine that climbs as it
    charges, a hard electric crack, and a buzz that dies away."""
    k = Take("rail", take, 1.3)
    n = k.n()
    c = int(0.12 * SR)
    charge = sweep(c, 300.0, k.u(2_800.0, 3_200.0), 0.05, k.rng) * swell(c, 0.9, 0.1) * 0.35
    crack = highpass(k.noise(1.3), 1_500.0) * decay(n, 0.06, attack=0.0005) * 1.6
    t = times(n)
    buzz = np.sign(np.sin(2 * np.pi * 120.0 * t)) * 0.25 + np.sin(2 * np.pi * 360.0 * t) * 0.2
    buzz = lowpass(buzz, 1_800.0) * decay(n, 0.5, attack=0.002)
    thump = lowpass(k.noise(1.3), 160.0) * decay(n, 0.2, attack=0.002) * 2.5
    y = pad(charge, n, 0.0) + pad(crack + buzz + thump, n, 0.12)[:n]
    return finish(room(drive(y, 1.8), NEAR, 0.35), peak=0.9)


def body_seconds(g, big=False):
    """How long a shot is heard close by without the village's answer:
    its thump and rumble, and the case when there is one; a heavy
    weapon's air about it."""
    s = 0.12 + 2.4 * g.boom_t60
    if g.case:
        s = max(s, g.case[0] + 0.42)
    if big:
        s = max(s, 0.95)
    return min(g.seconds, s)


def gunshot(name, take, far=False):
    g = GUNS[name]
    big = name in BIG
    seconds = (0.35 + 0.5 * body_seconds(g)) if far else body_seconds(g, big)
    k = Take(name + ("/far" if far else ""), take, seconds)
    x = dry_shot(g, k, far)
    n = k.n()
    if far:
        # Far off: the high is lost on the way, the air between answers,
        # and the crack comes before the rest. (The village's answer is
        # the salvo's tail, as close by.)
        dry = lowpass(x, 1400.0, order=2) * 0.6
        if g.crack > 0:
            m = int(0.0009 * SR)
            snap = np.zeros(n)
            snap[:m] = np.linspace(1.0, -1.0, m)
            dry += 0.35 * g.crack * highpass(snap, 1500.0) * np.abs(x).max()
        y = room(dry, AWAY, 0.8)
    else:
        y = room(x, CLOSE_BIG, 0.4) if big else room(x, CLOSE, 0.3)
        if g.case:
            when, f = g.case
            y += 0.03 * np.abs(y).max() * pad(tinkle(k, 0.4, f * k.u(0.95, 1.05)), n, when + k.u(-0.03, 0.04))
    # The weapons that fire fast a little under the rest: a salvo of the
    # player's own with others firing the same near by stays under what
    # the client lets through (granskning 0051).
    peak = {"smg": 0.78, "carbine": 0.78, "auto": 0.66, "lmg": 0.78}.get(name, 0.88) if not far else 0.88
    return finish(y, peak=peak, gate=-54.0 if not far else -50.0)


# The village's answer to a salvo, by the weight of the weapon (as the
# shots far off are): its shots' echo off the near houses and the air,
# and the far houses last, low and long.
TAILS = {"light": ("pistol", 1.5), "rifle": ("carbine", 2.0), "heavy": ("sniper", 2.6)}


def tail(cls, take):
    name, seconds = TAILS[cls]
    g = GUNS[name]
    k = Take("tail/" + cls, take, seconds)
    n = k.n()
    x = dry_shot(g, k, False)
    x = np.concatenate([x, np.zeros(max(0, n - len(x)))])[:n]
    w = signal.fftconvolve(x, VILLAGE)[:n]
    echo = signal.fftconvolve(lowpass(x, 900.0), FAR)[:n]
    d = int(k.u(0.16, 0.24) * SR)
    late = np.zeros(n)
    late[d:] = echo[: n - d]
    y = w / (np.abs(w).max() + 1e-9) + 0.45 * late / (np.abs(late).max() + 1e-9)
    # It is played when the salvo has ended, a moment after the last
    # shot: what is heard is the village still answering, so the first
    # of the answer is left out and the rest comes in softly.
    skip = int(0.07 * SR)
    y = y[skip:]
    fade = int(0.03 * SR)
    y[:fade] *= np.sin(np.linspace(0.0, np.pi / 2, fade)) ** 2
    return finish(y, peak=0.6, gate=-50.0)


def dry_shot(g, k, far):
    """A shot as the weapon makes it, before any room: the crack, the
    blast, the thump and, close by, the action."""
    n = k.n()
    t = times(n)
    x = np.zeros(n)
    # The bullet's crack: a push and a pull in under a millisecond.
    if g.crack > 0:
        m = max(4, int(k.u(0.0004, 0.0007) * SR))
        x[:m] += g.crack * np.linspace(1.0, -1.0, m) * 3.0
    # The blast: a push of air that turns into a pull...
    T = g.punch * k.u(0.92, 1.08)
    push = (1.0 - t / T) * np.exp(-1.8 * t / T)
    push[t > 12 * T] = 0.0
    x += g.blast * 2.0 * push
    # ... full of noise that falls fast and then slower.
    raw = bandpass(k.rng.standard_normal(n), g.lo, g.hi)
    env = 0.75 * decay(n, g.blast_t60 * 0.4, attack=0.0002) + 0.25 * decay(n, g.blast_t60 * 2.2, attack=0.0002)
    grit = raw * env
    x += g.grit * grit / (np.abs(grit).max() + 1e-9) * 1.6
    # The thump: low, falling, a little longer.
    f0 = g.boom_f * k.u(0.94, 1.06)
    thump = sweep(n, f0 * 1.8, f0 * 0.55, 0.025, k.rng) * decay(n, g.boom_t60, attack=0.0015)
    rumble = lowpass(k.rng.standard_normal(n), 220.0, order=3) * decay(n, g.boom_t60 * 1.8, attack=0.003)
    x += g.boom * (thump + 0.8 * rumble / (np.abs(rumble).max() + 1e-9))
    # The action: steel on steel, just after.
    if not far:
        for when, level, f in g.mech:
            c = clack(k, f * k.u(0.95, 1.05), t60=0.03, bright=1.2)
            k.add(0, np.zeros(1))
            i = int(when * SR)
            j = min(n, i + len(c))
            x[i:j] += level * c[: j - i]
    return drive(x, g.drive)


def pad(y, n, at):
    out = np.zeros(n)
    i = int(at * SR)
    if i < n:
        j = min(n, i + len(y))
        out[i:j] = y[: j - i]
    return out


def knife(take):
    """The knife through the air: a swish that rises and falls, with a
    faint ring of the blade."""
    k = Take("knife", take, 0.34)
    n = k.n()
    raw = k.noise(0.34)
    length = k.u(0.16, 0.22)
    m = int(length * SR)
    centre = 900.0 + 2200.0 * np.sin(np.linspace(0.0, np.pi, m)) ** 1.5 * k.u(0.85, 1.1)
    y = np.zeros(n)
    # A band that moves: the noise, block by block, through a filter
    # whose middle follows the blade.
    block = 96
    zi = None
    for s in range(0, m, block):
        c = float(centre[min(s, m - 1)])
        b = sos("bandpass", [c * 0.55, min(c * 1.6, SR * 0.45)], 2)
        if zi is None:
            zi = signal.sosfilt_zi(b) * 0.0
        seg, zi = signal.sosfilt(b, raw[s : min(s + block, m)], zi=zi)
        y[s : s + len(seg)] = seg
    y[:m] *= swell(m, 0.55, 0.45)
    ring = modes(n, [3900.0, 5600.0, 7300.0], [0.25, 0.2, 0.15], [1.0, 0.6, 0.4], k.rng) * 0.04
    y = y / (np.abs(y).max() + 1e-9) + ring
    return finish(room(y, NEAR, 0.15), peak=0.8)


def blade(what, take):
    """The knife meeting something (Arena 19): a wall or the floor of each
    stuff, or a body. Steel on stone ticks and scrapes, on metal it clangs
    and rings, on wood it bites in with a knock, on grass and sand it
    thumps soft; on a body it is a dull, wet blow and cloth tearing, with
    nothing of the blade's ring."""
    k = Take("blade/" + what, take, 0.45)
    n = k.n()
    y = np.zeros(n)
    tick = highpass(k.noise(0.012), 3000.0) * decay(int(0.012 * SR), 0.004, attack=0.0)
    ring = modes(int(0.3 * SR), [k.u(3700.0, 4100.0), k.u(5400.0, 5800.0), k.u(7100.0, 7500.0)],
                 [0.14, 0.11, 0.08], [1.0, 0.6, 0.4], k.rng)
    if what == "hard":
        y += pad(tick, n, 0.0) * 1.4
        y += pad(friction(k, 0.11, 1800.0, 8000.0, rough=0.8), n, 0.004) * 0.9
        y += grains(n, 700, decay(n, 0.12, attack=0.004), 1500.0, 7000.0, k.rng) * 1.1
        y += pad(ring, n, 0.0) * 0.25
    elif what == "metal":
        f = k.u(1250.0, 1550.0)
        clang = modes(int(0.45 * SR), [f, f * 1.48, f * 2.21, f * 3.05, f * 4.3],
                      [0.38, 0.3, 0.24, 0.18, 0.12], [1.0, 0.7, 0.5, 0.35, 0.2], k.rng)
        y += pad(clang, n, 0.0) * 0.55
        y += pad(tick, n, 0.0) * 1.2
        y += pad(ring, n, 0.0) * 0.45
    elif what == "wood":
        # A hard, hollow knock and the splinters of the bite: brighter
        # than a body, which has neither (granskning 0089, fynd 4).
        f = k.u(380.0, 460.0)
        knock = modes(int(0.14 * SR), [f, f * 2.3, f * 3.9, f * 5.6], [0.05, 0.035, 0.025, 0.018],
                      [1.0, 0.7, 0.5, 0.35], k.rng)
        y += pad(knock, n, 0.0) * 0.8
        y += pad(tick, n, 0.0) * 1.3
        y += grains(n, 2200, decay(n, 0.06, attack=0.002), 2500.0, 8000.0, k.rng) * 2.0
        y += pad(ring, n, 0.0) * 0.15
    elif what in ("grass", "sand"):
        y += pad(thud(k, 0.12, 420.0, 0.035), n, 0.0) * 0.8
        y += grains(n, 1800, decay(n, 0.09, attack=0.003), 1500.0, 6500.0, k.rng) * (2.0 if what == "sand" else 1.2)
    else:  # flesh
        # Dull and wet: a low thud and a soft squelch, and cloth giving,
        # nothing over 3 kHz to speak of.
        y += pad(thud(k, 0.16, k.u(200.0, 240.0), 0.06, attack=0.003), n, 0.0) * 1.0
        wet = bandpass(k.noise(0.12), 150.0, 900.0) * decay(int(0.12 * SR), 0.06, attack=0.004)
        y += pad(wet, n, 0.006) * 0.8
        y += pad(friction(k, 0.08, 500.0, 2200.0, rough=0.9), n, 0.012) * 0.4
        y = lowpass(y, 3000.0)
    return finish(room(y, NEAR, 0.2), peak=0.8, gate=-50.0)


def skid(surface, take):
    """A slide along the ground (Arena 20): boots and cloth dragged for
    most of a second, loud at first and dying away as the slide slows;
    gritty on stone, a hollow rumble on boards, a ringing rasp on metal,
    a soft hiss on grass and a sandy one on sand."""
    k = Take("skid/" + surface, take, 0.95)
    n = k.n()
    fade = decay(n, 0.75, attack=0.01)
    band = {"grass": (600.0, 4000.0), "sand": (900.0, 7000.0), "hard": (700.0, 6000.0),
            "wood": (250.0, 2500.0), "metal": (900.0, 7500.0)}[surface]
    y = pad(friction(k, 0.85, band[0], band[1], rough=0.7), n, 0.0) * fade * 1.2
    cloth = bandpass(k.noise(0.6), 300.0, 2200.0) * decay(int(0.6 * SR), 0.4, attack=0.02)
    y += pad(cloth, n, 0.0) * 0.5
    y += pad(thud(k, 0.12, 180.0, 0.05), n, 0.0) * 0.6
    if surface in ("hard", "sand"):
        y += grains(n, 900 if surface == "hard" else 1600, fade, 1500.0, 7000.0, k.rng) * 0.8
    elif surface == "wood":
        f = k.u(140.0, 180.0)
        y += pad(modes(int(0.5 * SR), [f, f * 2.1, f * 3.3], [0.2, 0.15, 0.1], [1.0, 0.5, 0.3], k.rng),
                 n, 0.0) * 0.35
    elif surface == "metal":
        f = k.u(900.0, 1100.0)
        y += pad(modes(int(0.7 * SR), [f, f * 1.5, f * 2.3], [0.4, 0.3, 0.2], [1.0, 0.6, 0.3], k.rng),
                 n, 0.0) * 0.2
    return finish(room(y, NEAR, 0.15), peak=0.75)


def breath(take):
    """The player out of breath after a sprint (Arena 20): two deep
    breaths in and out, close, airy, no voice."""
    k = Take("breath", take, 1.4)
    n = k.n()
    y = np.zeros(n)
    at = 0.0
    for b in range(2):
        for (secs, lo, hi, level) in ((0.32, 500.0, 2600.0, 1.0), (0.38, 300.0, 1800.0, 0.8)):
            m = int(secs * SR)
            air = bandpass(k.noise(secs), lo * k.u(0.9, 1.1), hi * k.u(0.9, 1.1))
            y += pad(air * swell(m, 0.3, 0.7), n, at) * level
            at += secs + k.u(0.02, 0.05)
    return finish(y, peak=0.5)


def climb(take):
    """Hands slapped on an edge and a boot scraping up it (Arena 20)."""
    k = Take("climb", take, 0.45)
    n = k.n()
    y = pad(thud(k, 0.08, 900.0, 0.02), n, 0.0) * 0.6
    y += pad(thud(k, 0.08, 800.0, 0.02), n, k.u(0.03, 0.06)) * 0.5
    y += pad(friction(k, 0.25, 700.0, 4500.0, rough=0.8), n, 0.08) * 0.6
    y += pad(thud(k, 0.12, 220.0, 0.04), n, 0.3) * 0.4
    return finish(room(y, NEAR, 0.15), peak=0.7)


def ride(take):
    """A bike rolling (Arena 21), heard once a half turn of its cranks and
    laid over the one before: the hum of the tyres on the road, the
    freewheel's quick ticking and a creak of the chain, soft at both ends
    so that one take runs into the next."""
    k = Take("ride", take, 0.55)
    n = k.n()
    hum = bandpass(k.noise(0.55), 90.0, 420.0, order=2)
    flutter = 1.0 + 0.25 * np.sin(2 * np.pi * k.u(9.0, 13.0) * times(n) + k.u(0.0, 6.0))
    y = hum * flutter * 1.0
    y += bandpass(k.noise(0.55), 1200.0, 3800.0) * 0.12
    # The freewheel: a pawl over a ratchet, twenty-odd ticks a second.
    rate = k.u(22.0, 28.0)
    at = k.u(0.0, 0.02)
    while at < 0.5:
        click = clack(k, k.u(3800.0, 4600.0), t60=0.006, bright=1.3, seconds=0.02)
        y += pad(click, n, at) * k.u(0.08, 0.14)
        at += 1.0 / rate * k.u(0.9, 1.1)
    # The chain over the teeth, once.
    y += pad(friction(k, 0.12, 1800.0, 5000.0, rough=0.9), n, k.u(0.1, 0.3)) * 0.12
    y *= swell(n, 0.3, 0.7)
    return finish(room(y, NEAR, 0.1), peak=0.5)


def screech(take):
    """A bike's tyres dragged sideways over the road (Arena 21): the squeal
    of rubber that grips and slips, a few hundred times a second, wavering
    as the grip comes and goes, over the hiss of the slide."""
    k = Take("screech", take, 0.8)
    n = k.n()
    t = times(n)
    f0 = k.u(1050.0, 1350.0)
    wobble = lowpass(k.rng.standard_normal(n), 14.0)
    wobble /= np.abs(wobble).max() + 1e-9
    f = f0 * (1.0 + 0.06 * wobble + 0.02 * np.sin(2 * np.pi * k.u(9.0, 14.0) * t))
    phase = 2 * np.pi * np.cumsum(f) / SR + k.u(0.0, 6.0)
    # Stick and slip: a tone rich in overtones, not a pure whistle.
    tone = np.sin(phase) + 0.55 * np.sin(2 * phase + 0.4) + 0.3 * np.sin(3 * phase + 1.1)
    tone += 0.18 * np.sin(4.02 * phase)
    grip = lowpass(k.rng.standard_normal(n), 30.0)
    grip = 0.6 + 0.4 * np.clip(grip / (np.abs(grip).max() + 1e-9) * 1.6, -1.0, 1.0)
    y = drive(tone * grip, 1.5) * 0.7
    y += bandpass(k.noise(0.8), 2500.0, 9000.0) * 0.35 * grip
    y += friction(k, 0.8, 300.0, 1500.0, rough=0.8) * 0.5
    y *= swell(n, 0.12, 0.88)
    return finish(room(y, NEAR, 0.2), peak=0.6)


def splinter(take):
    """Wood giving way (Arena 22): a hard crack, boards splitting with a
    ragged tearing, and the pieces knocking down after it."""
    k = Take("splinter", take, 1.3)
    n = k.n()
    y = pad(thud(k, 0.18, k.u(140.0, 190.0), 0.08), n, 0.0) * 1.2
    y += pad(highpass(k.noise(0.05), 1500.0) * decay(int(0.05 * SR), 0.03, attack=0.0), n, 0.0) * 1.0
    tear = friction(k, 0.45, 600.0, 5500.0, rough=1.0) * decay(int(0.45 * SR), 0.35, attack=0.005)
    y += pad(tear, n, 0.01) * 0.9
    y += grains(n, 700, decay(n, 0.5, attack=0.002), 1200.0, 7000.0, k.rng) * 1.1
    for _ in range(6):
        f = k.u(150.0, 420.0)
        knock = modes(int(0.2 * SR), [f, f * 2.4, f * 3.9], [0.12, 0.08, 0.05], [1.0, 0.5, 0.3], k.rng)
        y += pad(knock, n, k.u(0.15, 0.9)) * k.u(0.15, 0.35)
    return finish(room(y, VILLAGE, 0.25), peak=0.85)


def crumble(take):
    """A thin wall of plaster coming down (Arena 22): a dull break, then
    grit and lumps pouring down and a cloud of dust settling."""
    k = Take("crumble", take, 1.6)
    n = k.n()
    y = pad(thud(k, 0.22, k.u(90.0, 130.0), 0.12), n, 0.0) * 1.3
    pour = bandpass(k.noise(1.4), 300.0, 4500.0) * decay(int(1.4 * SR), 1.0, attack=0.02)
    y += pad(pour, n, 0.03) * 0.7
    y += grains(n, 1500, decay(n, 0.8, attack=0.01), 900.0, 6000.0, k.rng) * 1.3
    for _ in range(8):
        y += pad(thud(k, 0.08, k.u(180.0, 320.0), 0.03), n, k.u(0.05, 1.0)) * k.u(0.2, 0.45)
    return finish(room(y, VILLAGE, 0.25), peak=0.8)


def hammer(take):
    """Nails driven into planks (Arena 22): three blows of a hammer, the
    last a little harder, each with the ring of the board."""
    k = Take("hammer", take, 0.9)
    n = k.n()
    y = np.zeros(n)
    at = 0.0
    for b in range(3):
        level = 1.0 if b == 2 else k.u(0.7, 0.85)
        hit = clack(k, k.u(1500.0, 1900.0), t60=0.02, bright=1.2, seconds=0.1)
        y += pad(hit, n, at) * level * 0.8
        f = k.u(220.0, 300.0)
        board = modes(int(0.25 * SR), [f, f * 2.2, f * 3.7], [0.15, 0.1, 0.06], [1.0, 0.5, 0.25], k.rng)
        y += pad(board, n, at) * level * 0.6
        at += k.u(0.2, 0.26)
    return finish(room(y, NEAR, 0.2), peak=0.75)


def shadow(take):
    """An infiltrator going into its shadow (Arena 23): a breath of air
    drawn in and away, falling, with a faint glassy shimmer on it."""
    k = Take("shadow", take, 0.9)
    n = k.n()
    t = times(n)
    lo = 3_000.0 * np.exp(-t / 0.35) + 500.0
    y = np.zeros(n)
    # The breath: noise through a band that falls.
    noise = k.noise(0.9)
    for a, b in [(0, n // 3), (n // 3, 2 * n // 3), (2 * n // 3, n)]:
        mid = float(lo[(a + b) // 2])
        y[a:b] += bandpass(noise, mid * 0.6, mid * 1.6)[a:b]
    y = lowpass(y, 6_000.0) * 0.8
    shimmer = sweep(n, k.u(2_400.0, 2_800.0), 900.0, 0.3, k.rng)
    shimmer *= 0.5 + 0.5 * np.sin(2 * np.pi * k.u(16.0, 22.0) * t)
    y += shimmer * 0.12
    y *= swell(n, 0.15, 0.85)
    return finish(room(y, NEAR, 0.3), peak=0.5)


def cry(take):
    """A barbarians' war cry (Arena 23): a horn of bone blown hard, a low
    note that rises a little and swells, rough, and dies away."""
    k = Take("cry", take, 1.4)
    n = k.n()
    t = times(n)
    f0 = k.u(98.0, 118.0)
    f = f0 * (1.0 + 0.12 * (1.0 - np.exp(-t / 0.25))) * (1.0 + 0.012 * np.sin(2 * np.pi * 5.5 * t))
    phase = 2 * np.pi * np.cumsum(f) / SR
    y = sum((0.85 ** h) * np.sin(h * phase + 0.3 * h) for h in range(1, 14))
    y = bandpass(y, 180.0, 2_400.0) * 0.5
    y = drive(y, 1.8)
    y += bandpass(k.noise(1.4), 600.0, 3_000.0) * 0.12
    y *= swell(n, 0.12, 0.7)
    return finish(room(y, VILLAGE, 0.35), peak=0.7)


def whoosh(take):
    """A mage's fireball let go (Arena 23): a roar of flame that rushes
    off, crackling."""
    k = Take("whoosh", take, 0.9)
    n = k.n()
    roar = lowpass(k.noise(0.9), 900.0) * 1.2
    roar += bandpass(k.noise(0.9), 900.0, 3_500.0) * 0.35
    crack = np.zeros(n)
    for _ in range(18):
        at = k.u(0.02, 0.7)
        crack += pad(clack(k, k.u(2_000.0, 4_500.0), t60=0.008, bright=1.5, seconds=0.03), n, at) * k.u(0.2, 0.5)
    y = (roar + crack) * swell(n, 0.06, 0.94)
    return finish(room(y, NEAR, 0.25), peak=0.7)


def scan(take):
    """A cyborg's scan (Arena 23): two electronic sweeps upwards, a ping
    after each."""
    k = Take("scan", take, 0.9)
    n = k.n()
    y = np.zeros(n)
    for b, at in enumerate([0.0, 0.32]):
        m = int(0.22 * SR)
        s = sweep(m, 500.0, 2_600.0 + 300.0 * b, 0.12, k.rng)
        s = s * decay(m, 0.3, attack=0.01)
        y += pad(s, n, at) * 0.45
        ping = np.sin(2 * np.pi * k.u(3_100.0, 3_300.0) * times(int(0.25 * SR))) * decay(int(0.25 * SR), 0.15)
        y += pad(ping, n, at + 0.2) * 0.3
    return finish(room(y, NEAR, 0.25), peak=0.55)


def deaf(take):
    """The ears ringing after a blast near by (the owner, 14 December): a
    thin high tone that comes at once and dies away slowly, wavering a
    little, with a dull hush under it."""
    k = Take("deaf", take, 3.2)
    n = k.n()
    t = times(n)
    f = k.u(3_600.0, 4_100.0) * (1.0 + 0.003 * np.sin(2 * np.pi * k.u(3.0, 5.0) * t))
    phase = 2 * np.pi * np.cumsum(f) / SR
    y = np.sin(phase) + 0.08 * np.sin(2 * phase)
    y *= decay(n, 2.6, attack=0.04) * 0.5
    y += lowpass(k.noise(3.2), 400.0) * decay(n, 1.2, attack=0.01) * 0.25
    return finish(y, peak=0.35)


# --------------------------------------------------------------------------
# Feet.

SURFACES = ["grass", "sand", "hard", "wood", "metal"]


def footfall(surface, k, n, heavy=1.0):
    """A foot coming down on `surface`: the heel, then the rest of the
    foot, and what the ground does."""
    y = np.zeros(n)
    toe = k.u(0.045, 0.075)
    heel = thud(k, 0.12, k.u(170.0, 230.0), 0.045 * heavy)
    y += pad(heel, n, 0.0) * 0.8 * heavy
    y += pad(thud(k, 0.1, 260.0, 0.03), n, toe) * 0.35
    if surface == "grass":
        env = np.maximum(swell(n, 0.08, 0.5), pad(swell(int(0.16 * SR), 0.15, 0.6), n, toe) * 0.8)
        y += bandpass(k.noise(n / SR), 1200.0, 6000.0) * env * 0.11
        y += grains(n, 700, env, 1500.0, 6000.0, k.rng) * 0.9
        y += pad(thud(k, 0.1, 140.0, 0.05), n, 0.0) * 0.5
        y = lowpass(y, 6500.0)
    elif surface == "sand":
        env = np.maximum(decay(n, 0.12, attack=0.003), pad(decay(int(0.16 * SR), 0.12, attack=0.003), n, toe) * 0.9)
        y += grains(n, 2600, env, 900.0, 5500.0, k.rng, width=(0.0002, 0.0009)) * 4.0
        y += bandpass(k.noise(n / SR), 600.0, 3000.0) * env * 0.08
    elif surface == "hard":
        tap = bandpass(k.noise(0.03), 1200.0, 6500.0) * decay(int(0.03 * SR), 0.012, attack=0.0)
        y += pad(tap, n, 0.002) * 1.1
        y += pad(tap * 0.6, n, toe)
        knock = bandpass(k.noise(0.03), 350.0, 1400.0) * decay(int(0.03 * SR), 0.02, attack=0.0)
        y += pad(knock, n, 0.001) * 0.7
        scuff = bandpass(k.noise(0.1), 2000.0, 7000.0) * swell(int(0.1 * SR), 0.2, 0.8)
        y += pad(scuff, n, toe * 0.7) * 0.045
        y += grains(n, 250, decay(n, 0.08), 2500.0, 8000.0, k.rng) * 0.35
    elif surface == "wood":
        f = k.u(95.0, 125.0)
        knock = modes(int(0.25 * SR), [f, f * 1.73, f * 2.61, f * 3.9, f * 5.6],
                      [0.12, 0.09, 0.07, 0.05, 0.035], [1.0, 0.7, 0.5, 0.35, 0.2], k.rng)
        y += pad(knock, n, 0.001) * 0.9 * heavy
        y += pad(knock * 0.45, n, toe)
        tap = bandpass(k.noise(0.02), 700.0, 3500.0) * decay(int(0.02 * SR), 0.01, attack=0.0)
        y += pad(tap, n, 0.001) * 0.6
        g = k.u(420.0, 520.0)
        tock = modes(int(0.08 * SR), [g, g * 1.58, g * 2.37], [0.04, 0.03, 0.02], [1.0, 0.6, 0.35], k.rng)
        y += pad(tock, n, 0.001) * 0.45 * heavy
        y += pad(tock * 0.25, n, toe)
        if k.u(0.0, 1.0) < 0.35:
            # A board that gives.
            m = int(0.12 * SR)
            cr = sweep(m, k.u(380.0, 520.0), k.u(300.0, 420.0), 0.06, k.rng)
            cr *= (1.0 + 0.8 * np.sign(np.sin(2 * np.pi * k.u(55.0, 90.0) * times(m)))) * swell(m, 0.3, 0.7)
            y += pad(bandpass(cr, 250.0, 2500.0), n, toe * 0.8) * 0.08
    elif surface == "metal":
        f = k.u(70.0, 90.0)
        panel = modes(int(0.45 * SR), [f, f * 1.61, f * 2.9, f * 7.3, f * 13.7, f * 21.4, f * 33.0],
                      [0.32, 0.26, 0.2, 0.14, 0.1, 0.08, 0.06], [1.0, 0.8, 0.5, 0.45, 0.35, 0.25, 0.15], k.rng)
        y += pad(panel, n, 0.001) * 0.7 * heavy
        y += pad(panel * 0.4, n, toe)
        tap = bandpass(k.noise(0.02), 1500.0, 7000.0) * decay(int(0.02 * SR), 0.008, attack=0.0)
        y += pad(tap, n, 0.001) * 0.5
    # The gear a figure carries, a little.
    cloth = bandpass(k.noise(n / SR), 1500.0, 6000.0) * swell(n, 0.1, 0.5) * 0.02
    return y + cloth


def step(surface, take):
    k = Take("step/" + surface, take, 0.45 if surface == "metal" else 0.32)
    y = footfall(surface, k, k.n())
    return finish(room(y, NEAR, 0.18), peak=0.85, gate=-50.0)


def land(surface, take):
    """Both feet at once after a jump, the knees taking it, and the gear."""
    k = Take("land/" + surface, take, 0.6)
    n = k.n()
    y = footfall(surface, k, n, heavy=1.6)
    y += pad(footfall(surface, k, int(0.4 * SR), heavy=1.2), n, k.u(0.012, 0.025)) * 0.8
    y += pad(thud(k, 0.3, 140.0, 0.12), n, 0.01) * 0.8
    for _ in range(3):
        y += pad(clack(k, k.u(2600.0, 4200.0), t60=0.02, seconds=0.06), n, k.u(0.03, 0.12)) * 0.07
    return finish(room(y, NEAR, 0.2), peak=0.9, gate=-50.0)


def jump(take):
    """Off the ground: the push of a foot, and cloth and gear."""
    k = Take("jump", take, 0.35)
    n = k.n()
    scuff = bandpass(k.noise(0.1), 400.0, 3000.0) * swell(int(0.1 * SR), 0.15, 0.85)
    y = pad(scuff, n, 0.0) * 0.5
    y += pad(thud(k, 0.15, 200.0, 0.04), n, 0.0) * 0.5
    whoosh = bandpass(k.noise(0.25), 500.0, 2600.0) * swell(int(0.25 * SR), 0.35, 0.65)
    y += pad(whoosh, n, 0.04) * 0.35
    for _ in range(2):
        y += pad(clack(k, k.u(3000.0, 4500.0), t60=0.02, seconds=0.06), n, k.u(0.05, 0.16)) * 0.05
    return finish(room(y, NEAR, 0.15), peak=0.7)


# --------------------------------------------------------------------------
# What a shot hits, and one that goes past.


def impact(surface, take):
    k = Take("impact/" + surface, take, 0.6)
    n = k.n()
    y = np.zeros(n)
    hit = bandpass(k.noise(0.04), 1200.0, 9000.0) * decay(int(0.04 * SR), 0.015, attack=0.0)
    if surface in ("grass", "sand"):
        y += pad(thud(k, 0.15, 350.0, 0.05), n, 0.0)
        spray = decay(n, 0.22 if surface == "sand" else 0.16, attack=0.004)
        y += grains(n, 2400, spray, 1500.0, 7000.0, k.rng) * (3.5 if surface == "sand" else 2.0)
        y += pad(hit, n, 0.0) * 0.4
    elif surface == "hard":
        y += pad(hit, n, 0.0) * 1.2
        chip = modes(int(0.06 * SR), [k.u(2200.0, 2800.0), k.u(3600.0, 4300.0), k.u(5200.0, 6100.0)],
                     [0.025, 0.02, 0.015], [1.0, 0.7, 0.5], k.rng)
        y += pad(chip, n, 0.0) * 0.5
        y += grains(n, 900, decay(n, 0.3, attack=0.01), 1000.0, 6000.0, k.rng) * 1.2
        y += lowpass(k.noise(0.6), 2500.0) * decay(n, 0.2, attack=0.005) * 0.08
        if take == 2:
            # One that glances off and goes on: a whine.
            m = int(0.38 * SR)
            whine = sweep(m, k.u(3400.0, 3900.0), k.u(1500.0, 1900.0), 0.15, k.rng)
            whine *= swell(m, 0.08, 0.92) * (1.0 + 0.3 * np.sin(2 * np.pi * 31.0 * times(m)))
            y += pad(whine, n, 0.02) * 0.22
    elif surface == "wood":
        f = k.u(170.0, 230.0)
        y += pad(modes(int(0.2 * SR), [f, f * 1.8, f * 2.9, f * 4.6], [0.08, 0.06, 0.045, 0.03],
                       [1.0, 0.6, 0.4, 0.25], k.rng), n, 0.0)
        y += pad(hit, n, 0.0) * 0.6
        y += grains(n, 1600, decay(n, 0.1, attack=0.002), 2000.0, 7500.0, k.rng) * 1.5
    elif surface == "metal":
        f = k.u(780.0, 980.0)
        ring = modes(int(0.55 * SR), [f, f * 1.65, f * 2.53, f * 3.64, f * 5.2],
                     [0.45, 0.38, 0.3, 0.22, 0.15], [1.0, 0.75, 0.55, 0.35, 0.2], k.rng)
        y += pad(ring, n, 0.0) * 0.5
        y += pad(hit, n, 0.0) * 1.0
        if take == 1:
            m = int(0.3 * SR)
            whine = sweep(m, k.u(4200.0, 4700.0), k.u(2200.0, 2600.0), 0.12, k.rng) * swell(m, 0.06, 0.94)
            y += pad(whine, n, 0.015) * 0.18
    return finish(room(y, NEAR, 0.25), peak=0.85, gate=-50.0)


def whiz(take):
    """A bullet going past near the ear: a snap and a tear through the
    air that falls as it goes."""
    k = Take("whiz", take, 0.3)
    n = k.n()
    m = int(0.16 * SR)
    raw = k.noise(0.16)
    centre = np.linspace(k.u(4800.0, 5600.0), k.u(1700.0, 2100.0), m)
    y = np.zeros(n)
    block = 64
    zi = None
    for s in range(0, m, block):
        c = float(centre[s])
        b = sos("bandpass", [c * 0.7, min(c * 1.35, SR * 0.45)], 2)
        if zi is None:
            zi = signal.sosfilt_zi(b) * 0.0
        seg, zi = signal.sosfilt(b, raw[s : min(s + block, m)], zi=zi)
        y[s : s + len(seg)] = seg
    y[:m] *= swell(m, 0.35, 0.65)
    y /= np.abs(y).max() + 1e-9
    snap = np.zeros(n)
    w = int(0.0006 * SR) + 3
    snap[:w] = np.linspace(1.0, -1.0, w)
    y += highpass(snap, 1200.0) * 0.6
    return finish(room(y, NEAR, 0.12), peak=0.75)


# --------------------------------------------------------------------------
# The hands' work on a weapon.


def mech(name, take):
    seconds = {"cyl_open": 0.7, "lid": 0.4, "belt": 0.45, "bolt": 0.42, "pump": 0.42,
               "draw": 0.5, "bolt_open": 0.36, "bolt_close": 0.36}.get(name, 0.3)
    k = Take("mech/" + name, take, seconds)
    n = k.n()
    y = np.zeros(n)

    def at(when, z, level=1.0):
        y[:] += pad(z, n, when) * level

    if name == "mag_out":
        at(0.0, clack(k, 3200.0, t60=0.015, seconds=0.05), 0.5)
        at(0.012, friction(k, 0.07, 900.0, 3500.0), 0.5)
        at(0.085, clack(k, 1400.0, t60=0.03), 0.6)
    elif name == "mag_in":
        at(0.0, friction(k, 0.06, 800.0, 3000.0), 0.45)
        at(0.055, clack(k, 900.0, t60=0.05, bright=0.8), 1.0)
        at(0.055, thud(k, 0.1, 300.0, 0.04), 0.5)
        at(0.09, clack(k, 2900.0, t60=0.015, seconds=0.05), 0.5)
    elif name == "bolt":
        at(0.0, clack(k, 2600.0, t60=0.015, seconds=0.05), 0.4)
        at(0.01, friction(k, 0.09, 1200.0, 5000.0, rough=0.8), 0.5)
        at(0.1, clack(k, 2000.0, t60=0.02), 0.5)
        at(0.21, clack(k, 1100.0, t60=0.045, bright=1.3), 1.0)
        at(0.21, thud(k, 0.08, 400.0, 0.03), 0.4)
    elif name == "pistol_out":
        at(0.0, clack(k, 3800.0, t60=0.012, seconds=0.05), 0.5)
        at(0.01, friction(k, 0.05, 1200.0, 4500.0), 0.4)
        at(0.07, clack(k, 2000.0, t60=0.02), 0.5)
    elif name == "pistol_in":
        at(0.0, friction(k, 0.045, 1200.0, 4000.0), 0.4)
        at(0.045, clack(k, 1500.0, t60=0.035), 1.0)
        at(0.07, clack(k, 3600.0, t60=0.012, seconds=0.05), 0.45)
    elif name == "slide":
        at(0.0, clack(k, 3000.0, t60=0.012, seconds=0.05), 0.4)
        at(0.03, clack(k, 1700.0, t60=0.04, bright=1.4), 1.0)
        at(0.03, friction(k, 0.025, 2000.0, 7000.0), 0.3)
    elif name == "shell":
        at(0.0, friction(k, 0.05, 700.0, 2800.0, rough=0.9), 0.5)
        at(0.045, clack(k, 2300.0, t60=0.02), 0.7)
        at(0.045, thud(k, 0.06, 450.0, 0.02), 0.3)
    elif name == "pump":
        at(0.0, friction(k, 0.08, 500.0, 2500.0, rough=0.7), 0.6)
        at(0.08, clack(k, 1100.0, t60=0.04), 1.0)
        at(0.1, tinkle(k, 0.2, 1400.0, bounces=2), 0.08)
        at(0.17, friction(k, 0.07, 500.0, 2500.0, rough=0.7), 0.5)
        at(0.24, clack(k, 1300.0, t60=0.04, bright=1.3), 1.0)
    elif name == "bolt_open":
        at(0.0, clack(k, 2800.0, t60=0.015, seconds=0.05), 0.6)
        at(0.04, friction(k, 0.1, 1000.0, 4500.0, rough=0.6), 0.55)
        at(0.14, clack(k, 1600.0, t60=0.03), 0.8)
        at(0.17, tinkle(k, 0.2, 3300.0, bounces=3), 0.1)
    elif name == "bolt_close":
        at(0.0, friction(k, 0.09, 1000.0, 4500.0, rough=0.6), 0.5)
        at(0.09, clack(k, 1300.0, t60=0.04, bright=1.2), 1.0)
        at(0.16, clack(k, 2600.0, t60=0.02), 0.6)
    elif name == "cyl_open":
        at(0.0, clack(k, 3400.0, t60=0.012, seconds=0.05), 0.5)
        at(0.02, friction(k, 0.05, 1500.0, 5000.0), 0.3)
        at(0.06, clack(k, 1800.0, t60=0.03), 0.7)
        for i in range(5):
            at(0.22 + i * k.u(0.015, 0.03), tinkle(k, 0.3, k.u(3000.0, 4200.0), bounces=3), 0.12)
    elif name == "cyl_close":
        for i in range(5):
            at(i * 0.024, clack(k, 4200.0, t60=0.008, seconds=0.03), 0.25)
        at(0.14, clack(k, 1700.0, t60=0.04, bright=1.3), 1.0)
    elif name == "lid":
        at(0.0, clack(k, 700.0, t60=0.09, bright=0.9, seconds=0.3), 1.0)
        at(0.0, thud(k, 0.12, 300.0, 0.05), 0.4)
    elif name == "belt":
        env = swell(int(0.35 * SR), 0.2, 0.8)
        env = pad(env, n, 0.0)
        at(0.0, grains(n, 500, env, 2500.0, 9000.0, k.rng, width=(0.002, 0.006)), 1.2)
        for _ in range(6):
            at(k.u(0.0, 0.3), clack(k, k.u(3000.0, 4800.0), t60=0.012, seconds=0.04), 0.12)
    elif name == "draw":
        at(0.0, bandpass(k.noise(0.2), 600.0, 4000.0) * swell(int(0.2 * SR), 0.3, 0.7), 0.25)
        for _ in range(3):
            at(k.u(0.05, 0.18), clack(k, k.u(2500.0, 4000.0), t60=0.015, seconds=0.05), 0.15)
        at(0.24, clack(k, 1900.0, t60=0.03), 0.8)
    elif name == "dry":
        at(0.0, clack(k, 3600.0, t60=0.01, seconds=0.05), 0.8)
        at(0.012, clack(k, 2200.0, t60=0.015, seconds=0.05), 0.4)
    return finish(room(y, NEAR, 0.12), peak=0.7, gate=-52.0)


# --------------------------------------------------------------------------
# What tells the player something: hits, harm, the round, the zones.


def bell(n, f0, partials, t60, rng):
    ratios = [0.5, 1.0, 1.19, 1.56, 2.0, 2.51, 2.66, 3.01]
    amps = [0.4, 1.0, 0.6, 0.45, 0.5, 0.25, 0.2, 0.15][:partials]
    return modes(n, [f0 * r for r in ratios[:partials]], [t60 * (1.3 - i * 0.12) for i in range(partials)],
                 amps, rng)


def mallet(n, f, t60, rng):
    """A tuned bar struck softly."""
    return modes(n, [f, f * 3.99, f * 9.2], [t60, t60 * 0.35, t60 * 0.15], [1.0, 0.25, 0.06], rng, attack=0.001)


def cue_sound(name, take):
    k = Take(name, take, 3.0)

    def make(seconds):
        k.x = np.zeros(int(seconds * SR))
        return k.n()

    if name == "hit":
        n = make(0.2)
        k.add(0.0, thud(k, 0.12, 700.0, 0.035), 0.8)
        k.add(0.0, modes(int(0.08 * SR), [2350.0, 4700.0], [0.04, 0.02], [1.0, 0.3], k.rng), 0.5)
        k.add(0.0, bandpass(k.noise(0.02), 2000.0, 8000.0) * decay(int(0.02 * SR), 0.008, attack=0.0), 0.5)
        return finish(k.x, peak=0.75)
    if name == "head":
        n = make(0.5)
        k.add(0.0, modes(int(0.5 * SR), [2650.0, 3990.0, 5420.0, 6900.0], [0.3, 0.24, 0.18, 0.12],
                         [1.0, 0.7, 0.45, 0.25], k.rng), 0.7)
        k.add(0.0, bandpass(k.noise(0.02), 2500.0, 9000.0) * decay(int(0.02 * SR), 0.006, attack=0.0), 0.8)
        k.add(0.0, thud(k, 0.1, 600.0, 0.03), 0.5)
        return finish(room(k.x, NEAR, 0.1), peak=0.8)
    if name == "hurt":
        n = make(0.45)
        k.add(0.0, thud(k, 0.35, k.u(160.0, 200.0), 0.12, attack=0.002), 1.0)
        k.add(0.0, sweep(int(0.3 * SR), 110.0, 45.0, 0.05, k.rng) * decay(int(0.3 * SR), 0.18, 0.002), 0.6)
        k.add(0.004, bandpass(k.noise(0.08), 300.0, 1600.0) * decay(int(0.08 * SR), 0.04, attack=0.0), 0.3)
        return finish(drive(k.x, 2.0), peak=0.9)
    if name == "buy":
        n = make(0.6)
        k.add(0.0, mallet(int(0.5 * SR), 1318.5, 0.35, k.rng), 0.6)
        k.add(0.075, mallet(int(0.5 * SR), 1975.5, 0.4, k.rng), 0.7)
        k.add(0.0, friction(k, 0.08, 1500.0, 6000.0), 0.08)
        return finish(room(k.x, NEAR, 0.2), peak=0.65)
    if name == "round":
        n = make(1.6)
        k.add(0.0, bell(int(1.6 * SR), 1046.5, 8, 1.1, k.rng), 0.8)
        k.add(0.0, bandpass(k.noise(0.01), 2000.0, 9000.0) * decay(int(0.01 * SR), 0.004, attack=0.0), 0.3)
        return finish(room(k.x, VILLAGE, 0.25), peak=0.65)
    if name in ("won", "lost"):
        n = make(1.4)
        notes = [523.25, 659.25, 783.99, 1046.5] if name == "won" else [440.0, 349.23, 293.66, 220.0]
        for i, f in enumerate(notes):
            k.add(i * 0.11, mallet(int(0.9 * SR), f, 0.55, k.rng), 0.6)
            k.add(i * 0.11, mallet(int(0.9 * SR), f * 2.0, 0.3, k.rng), 0.15)
        return finish(room(k.x, VILLAGE, 0.3), peak=0.65)
    if name == "out":
        n = make(0.9)
        k.add(0.0, thud(k, 0.4, 160.0, 0.15), 1.0)
        k.add(0.12, thud(k, 0.3, 220.0, 0.08), 0.6)
        for _ in range(4):
            k.add(k.u(0.05, 0.35), clack(k, k.u(1800.0, 3500.0), t60=0.03, seconds=0.08), 0.15)
        k.add(0.0, bandpass(k.noise(0.4), 500.0, 3000.0) * swell(int(0.4 * SR), 0.2, 0.8), 0.06)
        return finish(room(k.x, NEAR, 0.25), peak=0.85)
    if name == "throw":
        n = make(0.55)
        k.add(0.0, clack(k, 3600.0, t60=0.04, seconds=0.12), 0.5)
        k.add(0.0, friction(k, 0.04, 2500.0, 8000.0), 0.2)
        k.add(0.07, modes(int(0.3 * SR), [4100.0, 6500.0, 8900.0], [0.18, 0.14, 0.1], [1.0, 0.6, 0.3], k.rng), 0.25)
        k.add(0.14, bandpass(k.noise(0.3), 350.0, 2200.0) * swell(int(0.3 * SR), 0.45, 0.55), 0.4)
        return finish(room(k.x, NEAR, 0.15), peak=0.7)
    if name == "boom":
        n = make(3.2)
        t = times(n)
        x = np.zeros(n)
        m = int(0.0012 * SR)
        x[:m] += np.linspace(1.0, -1.0, m) * 2.0
        T = 0.012
        push = (1.0 - t / T) * np.exp(-1.6 * t / T)
        push[t > 10 * T] = 0
        x += push * 2.5
        body = lowpass(k.noise(3.2), 2200.0, order=2)
        body *= 0.7 * decay(n, 0.25, attack=0.0005) + 0.3 * decay(n, 1.2, attack=0.0005)
        x += body / (np.abs(body).max() + 1e-9) * 1.8
        x += sweep(n, 95.0, 32.0, 0.12, k.rng) * decay(n, 0.9, attack=0.003) * 1.4
        x += lowpass(k.noise(3.2), 120.0, order=3) * decay(n, 1.6, attack=0.01) * 6.0
        x = drive(x, 3.5)
        debris = grains(n, 700, pad(decay(int(2.6 * SR), 0.9, attack=0.05), n, 0.15), 1500.0, 7000.0, k.rng,
                        width=(0.0005, 0.003))
        x += debris * np.abs(x).max() * 0.08 / (np.abs(debris).max() + 1e-9)
        y = room(x, VILLAGE, 0.7)
        echo = signal.fftconvolve(lowpass(x, 700.0), FAR)[:n]
        d = int(k.u(0.25, 0.35) * SR)
        y += pad(echo, n, d / SR) * (np.abs(x).max() / (np.abs(echo).max() + 1e-9)) * 0.25
        return finish(y, peak=0.95, gate=-50.0)
    if name == "pop":
        n = make(1.6)
        t = times(n)
        x = np.zeros(n)
        m = int(0.0007 * SR)
        x[:m] += np.linspace(1.0, -1.0, m) * 3.0
        T = 0.004
        push = (1.0 - t / T) * np.exp(-1.8 * t / T)
        push[t > 10 * T] = 0
        x += push * 2.0
        x += highpass(k.noise(1.6), 900.0) * decay(n, 0.08, attack=0.0002) * 1.2
        x = drive(x, 3.0)
        can = modes(n, [1900.0, 3100.0, 4550.0, 6200.0], [0.5, 0.4, 0.3, 0.22], [1.0, 0.7, 0.5, 0.3], k.rng)
        x += can * np.abs(x).max() * 0.06
        return finish(room(x, VILLAGE, 0.6), peak=0.92, gate=-50.0)
    if name == "hiss":
        n = make(3.0)
        x = np.zeros(n)
        x += pad(clack(k, 1500.0, t60=0.05, seconds=0.15), n, 0.0) * 0.6
        x += pad(thud(k, 0.15, 400.0, 0.05), n, 0.0) * 0.4
        m = int(2.8 * SR)
        gas = bandpass(k.noise(2.8), 1200.0, 9000.0)
        flutter = lowpass(k.rng.standard_normal(m), 12.0)
        flutter = 1.0 + 0.35 * flutter / (np.abs(flutter).max() + 1e-9)
        shape = swell(m, 0.04, 0.96) ** 0.5
        x += pad(gas * flutter * shape, n, 0.03) * 0.35
        return finish(room(x, NEAR, 0.2), peak=0.7)
    if name == "tick":
        n = make(0.12)
        k.add(0.0, modes(n, [1250.0, 2780.0, 4100.0], [0.04, 0.025, 0.015], [1.0, 0.5, 0.25], k.rng), 0.8)
        return finish(k.x, peak=0.6)
    if name == "alarm":
        n = make(0.8)
        for i in range(2):
            m = int(0.28 * SR)
            f = np.linspace(760.0, 560.0, m)
            tone = np.sin(2 * np.pi * np.cumsum(f) / SR) + 0.3 * np.sin(4 * np.pi * np.cumsum(f) / SR)
            k.add(i * 0.3, tone * swell(m, 0.05, 0.95), 0.6)
        return finish(room(k.x, NEAR, 0.2), peak=0.6)
    if name == "ring":
        n = make(2.6)
        t = times(n)
        e = np.minimum(t / 0.05, 1.0) * np.power(10.0, -3.0 * t / 3.2)
        wob = 1.0 + 0.002 * np.sin(2 * np.pi * 3.1 * t)
        x = np.sin(2 * np.pi * 3700.0 * np.cumsum(wob) / SR) + 0.12 * np.sin(2 * np.pi * 7400.0 * t)
        x += 0.15 * lowpass(k.noise(2.6), 300.0) * np.power(10.0, -3.0 * t / 1.2)
        return finish(x * e, peak=0.5)
    if name == "pick":
        n = make(0.5)
        k.add(0.0, friction(k, 0.12, 700.0, 4000.0), 0.4)
        for _ in range(3):
            k.add(k.u(0.03, 0.15), clack(k, k.u(2200.0, 3800.0), t60=0.02, seconds=0.05), 0.2)
        k.add(0.22, clack(k, 1700.0, t60=0.035), 0.9)
        return finish(room(k.x, NEAR, 0.15), peak=0.7)
    if name == "drop":
        n = make(0.6)
        k.add(0.0, thud(k, 0.2, 300.0, 0.06), 0.7)
        k.add(0.0, clack(k, 950.0, t60=0.06, bright=0.9, seconds=0.2), 0.7)
        k.add(k.u(0.08, 0.12), clack(k, 1300.0, t60=0.04, seconds=0.15), 0.4)
        k.add(k.u(0.17, 0.22), clack(k, 1700.0, t60=0.03, seconds=0.12), 0.2)
        return finish(room(k.x, NEAR, 0.2), peak=0.75)
    if name == "ignite":
        # Napalm catching: a soft thump, and a roar of air that swells
        # in a fifth of a second and falls away over a second, low.
        n = make(1.6)
        x = np.zeros(n)
        th = thud(k, 0.25, 140.0, 0.08)
        x[: len(th)] += th * 1.2
        whoosh = bandpass(k.rng.standard_normal(n), 120.0, 2600.0, order=2)
        env = np.minimum(times(n) / 0.18, 1.0) ** 1.5 * decay(n, 1.0, attack=0.0, hold=0.18)
        x += whoosh * env / (np.abs(whoosh).max() + 1e-9) * 1.6
        x += lowpass(k.rng.standard_normal(n), 90.0, order=3) * env * 5.0
        x = drive(x, 2.2)
        return finish(room(x, CLOSE, 0.3), peak=0.85, gate=-50.0)
    if name == "burn":
        # A fire burning, two seconds of it: a low roar that does not end
        # (it fades in and out, so that one play goes on into the next),
        # full of crackles and pops.
        n = make(2.0)
        t = times(n)
        roar = bandpass(k.rng.standard_normal(n), 80.0, 1400.0, order=2)
        roar *= 0.8 + 0.2 * np.sin(2 * np.pi * 3.1 * t + k.u(0, 6)) * np.sin(2 * np.pi * 1.7 * t)
        x = roar / (np.abs(roar).max() + 1e-9) * 0.5
        pops = grains(n, 90, np.ones(n), 1200.0, 7000.0, k.rng, width=(0.0004, 0.002))
        x += pops / (np.abs(pops).max() + 1e-9) * 0.7
        edge = int(0.25 * SR)
        x[:edge] *= np.sin(np.linspace(0.0, np.pi / 2, edge)) ** 2
        x[-edge:] *= np.cos(np.linspace(0.0, np.pi / 2, edge)) ** 2
        return finish(room(x, CLOSE, 0.25), peak=0.6, gate=-60.0)
    raise ValueError(name)


# --------------------------------------------------------------------------
# The sounds in the page's order (sound::cue in src/sound.rs), with their
# takes.

WEAPONS = ["knife", "pistol", "heavy", "smg", "shotgun", "carbine", "sniper", "revolver", "auto", "lmg", "hunter",
           "launcher", "silenced", "axe", "staff", "rail"]
# The factions' own that are made apart from the guns (Arena 25).
APART = {"axe": axe, "staff": zap, "rail": rail}
# Shots heard from far off, by kind: light weapons, rifles, heavy ones.
FAR_OF = ["pistol", "carbine", "sniper"]
MECH = ["mag_out", "mag_in", "bolt", "pistol_out", "pistol_in", "slide", "shell", "pump",
        "bolt_open", "bolt_close", "cyl_open", "cyl_close", "lid", "belt", "draw", "dry"]
CUES = ["hit", "head", "hurt", "buy", "round", "won", "lost", "out", "throw", "boom", "pop", "hiss",
        "tick", "alarm", "ring", "pick", "drop", "ignite", "burn"]


def catalogue():
    """(name, [takes as functions]) for each sound, in order."""
    out = []
    for w in WEAPONS:
        if w == "knife":
            out.append(("shot/knife", [lambda t=t: knife(t) for t in range(3)]))
        elif w in APART:
            out.append(("shot/" + w, [lambda w=w, t=t: APART[w](t) for t in range(2)]))
        else:
            takes = 3 if w in ("pistol", "smg", "carbine", "auto", "lmg") else 2
            out.append(("shot/" + w, [lambda w=w, t=t: gunshot(w, t) for t in range(takes)]))
    for w in FAR_OF:
        out.append(("far/" + w, [lambda w=w, t=t: gunshot(w, t, far=True) for t in range(2)]))
    for c in TAILS:
        out.append(("tail/" + c, [lambda c=c, t=t: tail(c, t) for t in range(2)]))
    for s in SURFACES:
        out.append(("step/" + s, [lambda s=s, t=t: step(s, t) for t in range(5)]))
    for s in SURFACES:
        out.append(("land/" + s, [lambda s=s, t=t: land(s, t) for t in range(2)]))
    for s in SURFACES:
        out.append(("impact/" + s, [lambda s=s, t=t: impact(s, t) for t in range(3)]))
    out.append(("jump", [lambda t=t: jump(t) for t in range(2)]))
    out.append(("whiz", [lambda t=t: whiz(t) for t in range(3)]))
    for m in MECH:
        out.append(("mech/" + m, [lambda m=m, t=t: mech(m, t) for t in range(1)]))
    for c in CUES:
        takes = 2 if c in ("hurt", "boom", "out", "burn") else 1
        out.append((c, [lambda c=c, t=t: cue_sound(c, t) for t in range(takes)]))
    # The knife meeting a wall or the floor of each stuff, and a body
    # (Arena 19).
    for s in SURFACES + ["flesh"]:
        out.append(("blade/" + s, [lambda s=s, t=t: blade(s, t) for t in range(2)]))
    # A slide along each ground, breath running out, and an edge climbed
    # (Arena 20).
    for s in SURFACES:
        out.append(("skid/" + s, [lambda s=s, t=t: skid(s, t) for t in range(2)]))
    out.append(("breath", [lambda t=t: breath(t) for t in range(2)]))
    out.append(("climb", [lambda t=t: climb(t) for t in range(2)]))
    # A bike rolling, and its tyres skidding when it goes sideways
    # (Arena 21).
    out.append(("ride", [lambda t=t: ride(t) for t in range(3)]))
    out.append(("screech", [lambda t=t: screech(t) for t in range(3)]))
    # Wood and plaster that break, and a barricade nailed up (Arena 22).
    out.append(("splinter", [lambda t=t: splinter(t) for t in range(2)]))
    out.append(("crumble", [lambda t=t: crumble(t) for t in range(2)]))
    out.append(("hammer", [lambda t=t: hammer(t) for t in range(2)]))
    # The factions' abilities (Arena 23).
    out.append(("shadow", [lambda t=t: shadow(t) for t in range(2)]))
    out.append(("cry", [lambda t=t: cry(t) for t in range(2)]))
    out.append(("whoosh", [lambda t=t: whoosh(t) for t in range(2)]))
    out.append(("scan", [lambda t=t: scan(t) for t in range(2)]))
    # The ears ringing (the owner, 14 December).
    out.append(("deaf", [lambda t=t: deaf(t) for t in range(1)]))
    return out


def to16(x):
    return np.clip(np.round(x * 32767.0), -32768, 32767).astype(np.int16)


def fnv(samples):
    h = 0x811C9DC5
    for b in np.asarray(samples, dtype="<i2").tobytes():
        h = ((h ^ b) * 0x01000193) & 0xFFFFFFFF
    return h


def write_wav(path, samples, rate=SR, channels=1):
    with wave.open(path, "wb") as w:
        w.setnchannels(channels)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(np.asarray(samples, dtype="<i2").tobytes())


def demo(made, path):
    """The sounds in a row, as a player meets them, in two channels."""
    by = dict(made)
    out = np.zeros((300 * SR, 2))
    used = [0]
    pos = [0.0]

    def put(name, take=0, level=1.0, pan=0.0, at=None, gap=0.0):
        x = by[name][take % len(by[name])].astype(np.float64) / 32768.0
        start = pos[0] if at is None else at
        i = int(start * SR)
        l, r = level * (1.0 - max(pan, 0.0)), level * (1.0 + min(pan, 0.0))
        out[i : i + len(x), 0] += l * x
        out[i : i + len(x), 1] += r * x
        used[0] = max(used[0], i + len(x))
        if at is None:
            pos[0] = start + gap

    def rest(s):
        pos[0] += s

    # Steps on every ground, a run.
    for s in SURFACES:
        for i in range(8):
            put("step/" + s, i, 0.5, pan=-0.2 if i % 2 else 0.2, gap=0.31)
        put("jump", 0, 0.5, gap=0.42)
        put("land/" + s, 0, 0.6, gap=0.9)
    rest(0.5)

    def tail_of(w):
        if w in ("pistol", "heavy", "smg", "revolver"):
            return "tail/light"
        if w in ("shotgun", "sniper", "hunter"):
            return "tail/heavy"
        return "tail/rifle"

    def salvo(w, shots, gap, first=0):
        # As the page plays it: the shots, and the village's answer once
        # the salvo has ended (a shot's gap and 90 ms after the last).
        last = 0.0
        for i in range(shots):
            last = pos[0]
            put("shot/" + w, first + i, 0.8, gap=gap)
        put(tail_of(w), shots, 0.8 * 0.5, at=last + gap + 0.09)

    for w in WEAPONS[1:]:
        g = {"smg": 0.075, "auto": 0.09, "lmg": 0.08}.get(w)
        if g:
            salvo(w, 9, g)
            rest(0.8)
            salvo(w, 4, g)
            rest(1.2)
        else:
            gap = {"shotgun": 0.9, "sniper": 1.5, "hunter": 1.3, "revolver": 0.45, "launcher": 0.8}.get(w, 0.32)
            for i in range(3):
                salvo(w, 1, gap, i)
                if w == "shotgun":
                    put("mech/pump", 0, 0.6, at=pos[0] - gap + 0.42)
                if w in ("sniper", "hunter"):
                    put("mech/bolt_open", 0, 0.6, at=pos[0] - gap + 0.45)
                    put("mech/bolt_close", 0, 0.6, at=pos[0] - gap + 0.8)
            rest(1.0)
        # Its reload.
        plan = {
            "pistol": [(0.25, "pistol_out"), (1.2, "pistol_in"), (1.85, "slide")],
            "heavy": [(0.25, "pistol_out"), (1.2, "pistol_in"), (1.85, "slide")],
            "revolver": [(0.2, "cyl_open"), (1.0, "shell"), (1.95, "cyl_close")],
            "launcher": [(0.3, "cyl_open"), (1.0, "shell"), (1.5, "shell"), (2.0, "shell"), (2.5, "shell"),
                         (3.0, "cyl_close")],
            "shotgun": [(0.35, "shell"), (0.75, "shell"), (1.15, "shell"), (1.55, "shell"), (2.1, "pump")],
            "sniper": [(0.35, "bolt_open"), (1.1, "mag_out"), (2.1, "mag_in"), (3.0, "bolt_close")],
            "hunter": [(0.3, "bolt_open"), (0.9, "mag_out"), (1.7, "mag_in"), (2.45, "bolt_close")],
            "lmg": [(0.5, "lid"), (1.4, "mag_out"), (2.8, "mag_in"), (3.5, "belt"), (4.4, "lid"), (5.1, "bolt")],
        }.get(w, [(0.25, "mag_out"), (1.2, "mag_in"), (1.85, "bolt")])
        start = pos[0]
        for when, m in plan:
            put("mech/" + m, 0, 0.7, at=start + when)
        pos[0] = start + plan[-1][0] + 1.0
    rest(0.5)
    put("shot/knife", 0, 0.8, gap=0.45)
    put("shot/knife", 1, 0.8, gap=0.45)
    put("hit", 0, 0.8, at=pos[0] - 0.4)
    rest(0.8)
    # Shots from far off, then what shots hit and one going past.
    for f in FAR_OF:
        put("far/" + f, 0, 0.8, pan=0.5, gap=1.4)
    for s in SURFACES:
        for i in range(3):
            put("impact/" + s, i, 0.7, pan=-0.3, gap=0.55)
    for i in range(3):
        put("whiz", i, 0.8, pan=0.4 - 0.4 * i, gap=0.6)
    put("hit", 0, 0.8, gap=0.6)
    put("head", 0, 0.8, gap=0.8)
    put("hurt", 0, 0.8, gap=0.8)
    put("mech/draw", 0, 0.7, gap=0.7)
    put("mech/dry", 0, 0.8, gap=0.6)
    put("pick", 0, 0.7, gap=0.7)
    put("drop", 0, 0.7, gap=0.9)
    put("throw", 0, 0.8, gap=1.4)
    put("boom", 0, 1.0, gap=3.0)
    put("throw", 0, 0.8, gap=1.2)
    put("pop", 0, 1.0, gap=0.3)
    put("ring", 0, 0.7, gap=2.8)
    put("throw", 0, 0.8, gap=1.2)
    put("hiss", 0, 0.8, gap=3.2)
    put("out", 0, 0.8, gap=1.2)
    put("buy", 0, 0.8, gap=0.9)
    put("round", 0, 0.8, gap=1.8)
    for i in range(4):
        put("tick", 0, 0.8, gap=0.5)
    put("alarm", 0, 0.8, gap=1.2)
    put("won", 0, 0.8, gap=1.8)
    put("lost", 0, 0.8, gap=1.8)
    a = out[: used[0]]
    a = a / max(1.0, np.abs(a).max() / 0.95)
    pcm = to16(a.reshape(-1))
    wav = path + ".wav"
    write_wav(wav, pcm, channels=2)
    if path.endswith(".mp3"):
        subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", wav, "-b:a", "192k", path], check=True)
        os.remove(wav)
    else:
        os.replace(wav, path)


def main():
    args = sys.argv[1:]
    preview = args[args.index("--preview") + 1] if "--preview" in args else None
    demo_to = args[args.index("--demo") + 1] if "--demo" in args else None
    made = []
    head = bytearray(b"VYL1")
    body = bytearray()
    cat = catalogue()
    head.append(len(cat))
    seconds = 0.0
    for name, takes in cat:
        head.append(len(takes))
        pcms = []
        for make in takes:
            pcm = to16(make())
            data = qoa.encode(pcm, SR)
            back = qoa.decode(data)[0]
            head += struct.pack("<II", len(data), fnv(back))
            body += data
            pcms.append(back)
            seconds += len(pcm) / SR
        made.append((name, pcms))
        if preview:
            os.makedirs(preview, exist_ok=True)
            for i, p in enumerate(pcms):
                write_wav(os.path.join(preview, f"{name.replace('/', '-')}-{i}.wav"), p)
    with open(os.path.join(HERE, "ljud.vyl"), "wb") as f:
        f.write(bytes(head) + bytes(body))
    print(f"{len(cat)} sounds, {sum(len(t) for _, t in cat)} takes, {seconds:.1f} s, "
          f"{len(head) + len(body)} bytes", file=sys.stderr)
    if demo_to:
        demo(made, demo_to)


if __name__ == "__main__":
    main()
