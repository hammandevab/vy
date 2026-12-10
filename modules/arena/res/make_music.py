#!/usr/bin/env python3
"""Arena's music: composed here, played by the page (src/music.rs).

    python3 modules/arena/res/make_music.py [--preview DIR] [--listen]

writes modules/arena/res/musik.vym, and with --preview each tune as the
page will play it, as WAV files to listen to; with --listen only those.

The page has no way to play a long sound in a row with another (ABI 1.3:
a play begins now, with no handle and no loop), and a frame's budget holds
a few seconds of sound at most: to hand the client a sound costs 4 fuel
a byte, so no part here is longer than 7.75 seconds. So a tune is made
of parts. Each part is
its own sound: so much music (its step: two bars of the menu's tune), and
after that what still rings of it (its tail). The page begins the next
part a step after the one before, over its tail, and nothing has to meet
to the sample: a part that begins a frame late is a note played a
hundredth of a second late.

Everything is worked out from numbers: additive strings, a felt piano, a
harp, horns, drums as struck skins and a hall to put them in. One channel
at 24 000 samples a second, kept as QOA (tools/ljud/qoa.py).

The file (little-endian):

    "VYM1", u8 tunes
    per tune: u8 parts
    per part: u32 step in ms, u32 bytes of QOA, u32 sum of its samples
    then every part's QOA file, in order

The sum is FNV-1a over the samples as this file's own decoder gives them,
low byte first: the page's tests hold their decoder against it.
"""

import os
import struct
import sys

import numpy as np
from scipy import ndimage, signal

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "tools", "ljud"))
import qoa  # noqa: E402

SR = 24000
RNG = np.random.default_rng(20261210)

# The tunes, in the order the page knows them by (music.rs).
MENU, BUY, WON, LOST, MATCH_WON, MATCH_LOST = range(6)


def hz(note):
    """The pitch of a MIDI note."""
    return 440.0 * 2.0 ** ((note - 69) / 12.0)


def ramp(n, attack, release, curve=1.0):
    """An envelope of `n` samples: up in `attack` seconds, down in
    `release` at the end."""
    e = np.ones(n)
    a = min(n, int(attack * SR))
    r = min(n - a, int(release * SR))
    if a > 0:
        e[:a] = (0.5 - 0.5 * np.cos(np.linspace(0, np.pi, a))) ** curve
    if r > 0:
        e[n - r :] *= 0.5 + 0.5 * np.cos(np.linspace(0, np.pi, r))
    return e


def lowpass(x, fc, order=2):
    return signal.sosfilt(signal.butter(order, fc, fs=SR, output="sos"), x)


def highpass(x, fc, order=2):
    return signal.sosfilt(signal.butter(order, fc, btype="high", fs=SR, output="sos"), x)


def bandpass(x, lo, hi, order=2):
    return signal.sosfilt(signal.butter(order, [lo, hi], btype="band", fs=SR, output="sos"), x)


# ---- instruments -----------------------------------------------------

TABLE_N = 4096


def table(f0, rolloff, cutoff):
    """One period of a sawtooth with no partial above half the rate or
    much above `cutoff`."""
    k = np.arange(1, int(min(0.45 * SR, 12000) / f0) + 1)
    amp = (1.0 / k**rolloff) / (1.0 + (k * f0 / cutoff) ** 2)
    x = np.arange(TABLE_N) / TABLE_N
    return (amp[:, None] * np.sin(2 * np.pi * k[:, None] * x[None, :])).sum(axis=0)


def strings(note, dur, vel=1.0, attack=0.7, release=1.1, cutoff=4200.0, voices=5):
    """A section of bowed strings on one note."""
    f0 = hz(note)
    n = int((dur + release) * SR)
    t = np.arange(n) / SR
    tab = table(f0, 1.0, cutoff)
    out = np.zeros(n)
    for v in range(voices):
        cents = RNG.uniform(-11, 11)
        rate = RNG.uniform(4.6, 5.8)
        depth = 0.0035 * np.clip((t - 0.35) / 0.8, 0, 1)
        f = f0 * 2 ** (cents / 1200) * (1 + depth * np.sin(2 * np.pi * rate * t + RNG.uniform(0, 6.28)))
        phase = np.cumsum(f) / SR + RNG.uniform(0, 1)
        out += np.interp(phase % 1.0, np.arange(TABLE_N + 1) / TABLE_N, np.append(tab, tab[0]))
    # The bow: a little noise in the tone's own band.
    out += 0.25 * bandpass(RNG.standard_normal(n), f0 * 1.5, min(f0 * 6, 9000))
    env = np.ones(n)
    a = int(attack * SR)
    env[:a] = np.linspace(0, 1, a) ** 1.5
    r = int(release * SR)
    env[n - r :] = np.linspace(1, 0, r) ** 2
    return out * env * vel / voices


def piano(note, dur, vel=1.0):
    """A felt piano: a soft hammer, strings a little out of tune with
    each other and with themselves."""
    f0 = hz(note)
    n = int((dur + 0.35) * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    stiff = 0.00035 * (1 + max(0, note - 60) / 24)
    slow = 4.2 * 2 ** (-(note - 60) / 22)
    for k in range(1, 14):
        f = f0 * k * np.sqrt(1 + stiff * k * k)
        if f > 7000:
            break
        amp = np.exp(-0.5 * (k - 1) / (0.55 + 0.6 * vel)) / k**0.4
        tau = slow / (1 + 0.42 * (k - 1))
        decay = 0.72 * np.exp(-t / (tau * 0.22)) + 0.28 * np.exp(-t / tau)
        for cents in (-0.9, 0.7):
            out += amp * decay * np.sin(2 * np.pi * f * 2 ** (cents / 1200) * t + RNG.uniform(0, 6.28))
    # The hammer and the key.
    knock = lowpass(RNG.standard_normal(n), 900) * np.exp(-t / 0.012)
    out += 0.9 * knock
    out *= np.minimum(1.0, t / 0.004)
    # The damper.
    r = int(0.3 * SR)
    out[n - r :] *= np.linspace(1, 0, r) ** 2
    return out * vel * 0.32


def harp(note, dur, vel=1.0):
    """A plucked string."""
    f0 = hz(note)
    n = int((dur + 0.2) * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for k in range(1, 22):
        f = f0 * k * np.sqrt(1 + 0.00012 * k * k)
        if f > 9000:
            break
        amp = np.sin(k * np.pi * 0.23) / k**1.6
        tau = (1.9 * 2 ** (-(note - 60) / 26)) / (1 + 0.16 * k * k) ** 0.5
        out += amp * np.exp(-t / tau) * np.sin(2 * np.pi * f * t)
    out *= np.minimum(1.0, t / 0.002)
    r = int(0.15 * SR)
    out[n - r :] *= np.linspace(1, 0, r)
    return out * vel * 0.9


def bass(note, dur, vel=1.0, attack=0.03, release=0.25):
    """The low end: a round tone with a little grit."""
    f0 = hz(note)
    n = int((dur + release) * SR)
    t = np.arange(n) / SR
    x = np.sin(2 * np.pi * f0 * t) + 0.35 * np.sin(4 * np.pi * f0 * t) + 0.12 * np.sin(6 * np.pi * f0 * t)
    x = np.tanh(1.4 * x) / 1.1
    env = ramp(n, attack, release)
    return x * env * vel * 0.55


def horns(note, dur, vel=1.0, attack=0.09, release=0.35):
    """Horns: bright while they are blown hard, dark as they fade."""
    f0 = hz(note)
    n = int((dur + release) * SR)
    t = np.arange(n) / SR
    env = np.minimum(1.0, t / attack) ** 0.7
    env *= 1.0 - 0.25 * np.clip((t - attack) / 0.5, 0, 1)
    r = int(release * SR)
    env[n - r :] *= np.linspace(1, 0, r) ** 1.5
    bright = 1.2 + 7.5 * vel * env
    out = np.zeros(n)
    for v in range(3):
        cents = (-6, 0, 7)[v]
        vib = 1 + 0.004 * np.clip((t - 0.3) / 0.5, 0, 1) * np.sin(2 * np.pi * (5.1 + 0.3 * v) * t + v)
        phase = 2 * np.pi * np.cumsum(f0 * 2 ** (cents / 1200) * vib) / SR
        for k in range(1, 28):
            if f0 * k > 9000:
                break
            out += np.exp(-k / bright) / k**0.5 * np.sin(k * phase + v * k)
    return out * env * vel * 0.16


def skin(f0, vel=1.0, ring=0.4, drop=1.9, snap=0.5):
    """A struck skin: a drum of pitch `f0` that rings for `ring`."""
    n = int((ring * 5 + 0.1) * SR)
    t = np.arange(n) / SR
    f = f0 * (1 + (drop - 1) * np.exp(-t / 0.03))
    phase = 2 * np.pi * np.cumsum(f) / SR
    x = np.sin(phase) * np.exp(-t / ring)
    for ratio, level, tau in ((1.59, 0.5, 0.45), (2.14, 0.3, 0.3), (2.65, 0.2, 0.22), (3.16, 0.12, 0.15)):
        x += level * np.sin(ratio * phase + ratio) * np.exp(-t / (ring * tau))
    hit = lowpass(RNG.standard_normal(n), min(7000, f0 * 18)) * np.exp(-t / 0.011)
    x += snap * hit
    x = np.tanh(1.3 * x * vel) / 1.1
    x[-400:] *= np.linspace(1, 0, 400)
    return x


def low_drum(vel=1.0):
    return skin(56.0, vel, ring=0.36, drop=2.2, snap=0.7) * 0.95


def tom(vel=1.0, f0=110.0):
    return skin(f0, vel, ring=0.2, drop=1.5, snap=0.5) * 0.8


def timpani(note, vel=1.0):
    return skin(hz(note), vel, ring=0.7, drop=1.06, snap=0.35)


def rim(vel=1.0):
    n = int(0.25 * SR)
    t = np.arange(n) / SR
    x = sum(a * np.sin(2 * np.pi * f * t) * np.exp(-t / d) for f, a, d in ((430, 1.0, 0.03), (1130, 0.7, 0.022), (1790, 0.5, 0.016), (2900, 0.3, 0.01)))
    x += 0.6 * highpass(RNG.standard_normal(n), 1500) * np.exp(-t / 0.004)
    return x * vel * 0.5


def shaker(vel=1.0):
    n = int(0.12 * SR)
    t = np.arange(n) / SR
    x = bandpass(RNG.standard_normal(n), 4500, 10000)
    return x * np.minimum(1, t / 0.006) * np.exp(-t / 0.03) * vel * 0.35


def cymbal(rise, fall, vel=1.0):
    """A cymbal rolled up over `rise` seconds and left to ring."""
    n = int((rise + fall) * SR)
    t = np.arange(n) / SR
    x = highpass(RNG.standard_normal(n), 2800)
    for f in (3170, 4230, 5410, 6790, 8130):
        x += 0.6 * np.sin(2 * np.pi * f * t + RNG.uniform(0, 6.28)) * (1 + 0.5 * np.sin(2 * np.pi * RNG.uniform(3, 9) * t))
    env = np.where(t < rise, (t / rise) ** 2.2, np.exp(-(t - rise) / (fall / 4.5)))
    return x * env * vel * 0.2


def riser(dur, vel=1.0):
    """Air that rises towards something."""
    n = int(dur * SR)
    t = np.arange(n) / SR
    noise = RNG.standard_normal(n)
    out = np.zeros(n)
    # A band that climbs: a row of bands, each loudest in its turn.
    for k in range(12):
        fc = 350 * (7000 / 350) ** (k / 11)
        where = np.exp(-((t / dur - k / 11) ** 2) / 0.012)
        out += bandpass(noise, fc * 0.8, min(fc * 1.25, 0.45 * SR)) * where
    return out * (t / dur) ** 1.6 * vel * 0.5


# ---- the hall ----------------------------------------------------------


def hall(seconds=2.3):
    """The answer of a large room to a clap."""
    n = int(seconds * 1.5 * SR)
    t = np.arange(n) / SR
    noise = RNG.standard_normal(n)
    ir = lowpass(noise, 900) * np.exp(-6.9 * t / (seconds * 1.15))
    ir += bandpass(noise, 900, 3500) * np.exp(-6.9 * t / seconds)
    ir += 0.7 * highpass(noise, 3500) * np.exp(-6.9 * t / (seconds * 0.5))
    ir *= np.minimum(1.0, t / 0.03)
    pre = int(0.022 * SR)
    ir = np.concatenate([np.zeros(pre), ir])
    for ms, g in ((9, 0.5), (15, -0.42), (23, 0.36), (31, -0.3), (43, 0.26), (57, 0.2)):
        ir[int(ms * SR / 1000)] += g * 14
    return ir / np.sqrt((ir**2).sum())


HALL = hall()


class Tune:
    """A tune in parts. A note belongs to the part it begins in, and all
    of it is in that part: what it holds past the part's step is in its
    tail."""

    def __init__(self, steps, tail):
        self.steps = steps
        self.starts = np.concatenate([[0.0], np.cumsum(steps)])[:-1]
        self.tail = tail
        self.dry = [np.zeros(int((s + tail) * SR)) for s in steps]
        self.wet = [np.zeros(int((s + tail) * SR)) for s in steps]

    def add(self, at, x, level=1.0, wet=0.25):
        """`x` from `at` seconds into the tune."""
        k = int(np.searchsorted(self.starts, at + 1e-9, side="right") - 1)
        i = int(round((at - self.starts[k]) * SR))
        room = len(self.dry[k]) - i
        x = x[:room]
        self.dry[k][i : i + len(x)] += x * level
        self.wet[k][i : i + len(x)] += x * level * wet

    def parts(self):
        """The parts as they sound, in the hall."""
        out = []
        for dry, wet in zip(self.dry, self.wet):
            x = dry + signal.fftconvolve(wet, HALL)[: len(dry)]
            x = highpass(x, 28)
            fade = int(0.25 * SR)
            x[-fade:] *= np.linspace(1, 0, fade) ** 2
            out.append(x)
        return out


def played(parts, steps, loops=1):
    """The parts as the page plays them: each a step after the one
    before, `loops` times around."""
    total = sum(steps) * loops + 6
    out = np.zeros(int(total * SR))
    at = 0.0
    for _ in range(loops):
        for x, step in zip(parts, steps):
            i = int(round(at * SR))
            out[i : i + len(x)] += x
            at += step
    return out


# ---- the tunes -----------------------------------------------------------


def menu():
    """The menu: sixteen bars in D minor that go around."""
    beat = 60 / 96
    bar = 4 * beat
    e8 = beat / 2
    s16 = beat / 4
    tune = Tune([2 * bar] * 8, 2.5)
    # The chords, two bars each: the bass, the strings and the harp's
    # notes.
    chords = [
        (38, [50, 57, 64, 65, 69], [50, 57, 62, 65, 69, 74]),  # Dm add9
        (34, [46, 53, 57, 62, 65], [46, 53, 58, 62, 65, 70]),  # Bb maj7
        (43, [43, 50, 58, 65, 69], [43, 50, 55, 58, 62, 67]),  # Gm9
        (33, [45, 52, 55, 62, 64], [45, 52, 57, 62, 64, 69]),  # A7 sus4, then A7
        (38, [50, 57, 64, 65, 69, 76], [50, 57, 62, 65, 69, 74]),
        (34, [46, 53, 57, 62, 65, 69], [46, 53, 58, 62, 65, 70]),
        (36, [48, 55, 62, 64, 67, 72], [48, 55, 60, 64, 67, 72]),  # C add9
        (33, [45, 52, 55, 62, 64], [45, 52, 57, 62, 64, 69]),
    ]
    # The piano's line: (eighth, note) in each part.
    lines = [
        [(0, 69), (3, 74), (6, 77), (8, 76), (11, 74), (14, 69)],
        [(0, 70), (3, 74), (6, 77), (8, 81), (11, 77), (14, 74)],
        [(0, 70), (3, 74), (6, 79), (8, 77), (11, 74), (14, 70)],
        [(0, 76), (3, 74), (6, 69), (8, 73), (11, 76), (14, 81)],
        [(0, 81), (3, 86), (6, 89), (8, 88), (11, 86), (14, 81)],
        [(0, 82), (3, 86), (6, 89), (8, 93), (11, 89), (14, 86)],
        [(0, 79), (3, 84), (6, 88), (8, 86), (11, 84), (14, 79)],
        [(0, 76), (3, 74), (6, 69), (8, 73), (11, 69), (14, 64)],
    ]
    loud = [0.55, 0.65, 0.8, 0.9, 1.0, 1.0, 1.0, 0.8]
    for k, (root, pad, pluck) in enumerate(chords):
        t0 = k * 2 * bar
        full = k >= 4
        # Strings: the chord for two bars; the last chord lets its
        # fourth fall to the third in its second bar.
        for note in pad:
            sus = k in (3, 7) and note == 62
            dur = bar if sus else 2 * bar
            tune.add(t0, strings(note, dur - 0.2, 0.2 * loud[k]), wet=0.45)
            if sus:
                tune.add(t0 + bar, strings(61, bar - 0.2, 0.2 * loud[k], attack=0.3), wet=0.45)
        if full:
            tune.add(t0, horns(root + 12, 2 * bar - 0.4, 0.5, attack=0.6, release=0.8), 0.55, wet=0.5)
            tune.add(t0, horns(root + 19, 2 * bar - 0.4, 0.4, attack=0.8, release=0.8), 0.45, wet=0.5)
        # The bass: held at first, then a pulse.
        if not full:
            tune.add(t0, bass(root, 2 * bar - 0.3, 0.42 * loud[k], attack=0.4, release=0.6), wet=0.05)
        else:
            for b in range(2):
                for step, v in ((0, 1.0), (3, 0.6), (6, 0.8), (8, 0.9), (11, 0.6), (14, 0.7)):
                    note = root + (12 if step in (6, 14) else 0)
                    tune.add(t0 + b * bar + step * s16, bass(note, 0.26, 0.5 * v), wet=0.05)
        # The piano.
        for step, note in lines[k]:
            v = (0.9 if step in (0, 8) else 0.7) * (0.75 + 0.25 * loud[k])
            tune.add(t0 + step * e8, piano(note, 2.6, v), 0.9, wet=0.5)
            if full and step in (0, 8):
                tune.add(t0 + step * e8, piano(note - 12, 2.6, v * 0.7), 0.8, wet=0.5)
        if full:
            for b in range(2):
                tune.add(t0 + b * bar, piano(root + 12, 2.4, 0.8), 0.8, wet=0.4)
        # The harp: up and down the chord in eighths, from the third
        # part on.
        if k >= 2:
            order = [0, 1, 2, 3, 4, 3, 2, 1]
            for step in range(16):
                if k == 7 and step >= 12:
                    break
                note = pluck[order[step % 8]] + 12
                v = (0.55 if step % 2 == 0 else 0.4) * (0.7 if k < 4 else 1.0)
                tune.add(t0 + step * e8, harp(note, 1.2, v), 0.32, wet=0.45)
        # The drums, by sixteenths of a bar.
        for b in range(2):
            tb = t0 + b * bar
            last = k == 7 and b == 1
            lows = [0] if k < 2 else [0, 10] if k < 4 else [0, 6, 10]
            if last:
                lows = [0]
            for step in lows:
                tune.add(tb + step * s16, low_drum(0.9 if step == 0 else 0.6), 0.5 * loud[k], wet=0.3)
            if k >= 2 and not last:
                for step in (4, 12):
                    tune.add(tb + step * s16, rim(0.8), 0.5 * loud[k], wet=0.55)
            if k >= 2:
                for step in range(16):
                    if last and step >= 8:
                        break
                    v = (0.3, 0.12, 0.22, 0.12)[step % 4] * (0.6 if k < 4 else 1.0)
                    tune.add(tb + step * s16 + RNG.uniform(0, 0.004), shaker(v), wet=0.2)
            if full and not last:
                for step, f0, v in ((3, 130, 0.5), (7, 110, 0.45), (14, 98, 0.6)):
                    tune.add(tb + step * s16, tom(v, f0), 0.48, wet=0.4)
        if k == 7:
            # Back to the beginning: the drums fall away, a roll and a
            # swell lead in.
            tb = t0 + bar
            for i, step in enumerate((10, 11, 12, 13, 14, 15)):
                tune.add(tb + step * s16, tom(0.35 + 0.1 * i, 150 - 9 * i), 0.6, wet=0.45)
            tune.add(t0 + 2 * bar - 2.2, cymbal(2.2, 2.2, 0.8), 0.45, wet=0.5)
            tune.add(t0 + 2 * bar - 1.9, riser(1.9, 0.6), 0.3, wet=0.4)
    return tune


def buy():
    """The seconds before a round: a clock, and something coming."""
    beat = 60 / 80
    e8 = beat / 2
    tune = Tune([8 * beat], 1.5)
    line = [50, 50, 53, 50, 57, 50, 53, 52, 50, 50, 53, 50, 57, 55, 53, 52]
    for step, note in enumerate(line):
        v = 0.5 + 0.5 * step / 15
        tune.add(step * e8, harp(note, 0.5, 0.5 * v), 0.8, wet=0.3)
        tune.add(step * e8, rim(0.3 + 0.3 * (step % 2 == 0)), 0.35 * v, wet=0.4)
    for b in range(8):
        tune.add(b * beat, low_drum(0.5 + 0.06 * b), 0.4, wet=0.3)
        if b >= 4:
            tune.add(b * beat + e8 * 1.5, tom(0.3 + 0.07 * b, 105), 0.45, wet=0.4)
    for note in (45, 50, 57, 62, 69):
        x = strings(note, 8 * beat - 0.1, 0.16, attack=5.4, release=0.25)
        tune.add(0, x, wet=0.4)
    tune.add(0, bass(38, 8 * beat - 0.2, 0.2, attack=3.0, release=0.2), wet=0.05)
    tune.add(4 * beat, riser(4 * beat, 0.8), 0.4, wet=0.4)
    tune.add(8 * beat - 1.6, cymbal(1.6, 1.4, 0.7), 0.4, wet=0.5)
    # The round begins.
    tune.add(8 * beat, low_drum(1.0), 0.8, wet=0.5)
    tune.add(8 * beat, timpani(38, 0.9), 0.6, wet=0.5)
    return tune


def fanfare(tune, t0, beat, big):
    """Up to a bright chord: B flat, C, D."""
    steps = [
        (0.0, [46, 53, 58, 62, 65], [70, 74], 34),
        (1.5, [48, 55, 60, 64, 67], [72, 76], 36),
        (3.0, [50, 57, 62, 66, 69], [74, 78, 81], 38),
    ]
    for i, (at, chord, brass, low) in enumerate(steps):
        t = t0 + at * beat
        held = (1.5 * beat) if i < 2 else (5.2 * beat if big else 4.0 * beat)
        for note in chord:
            tune.add(t, strings(note, held, 0.2, attack=0.12, release=0.8, cutoff=3600), wet=0.45)
        for note in brass:
            tune.add(t, horns(note, held - 0.05, 0.95, attack=0.05), 0.8, wet=0.45)
            tune.add(t, horns(note - 12, held - 0.05, 0.8, attack=0.06), 0.7, wet=0.45)
        tune.add(t, bass(low, held, 0.5, attack=0.02), wet=0.1)
        tune.add(t, timpani(low + 12 if low < 38 else 38, 0.95), 0.7, wet=0.45)
        tune.add(t, low_drum(0.9), 0.55, wet=0.4)
    # A roll into the last chord, and a cymbal on it.
    t = t0 + 3.0 * beat
    for j in range(8):
        tune.add(t - (8 - j) * beat / 8, timpani(38, 0.3 + 0.07 * j), 0.5, wet=0.4)
    tune.add(t - 1.2, cymbal(1.2, 2.6, 1.0), 0.55, wet=0.5)
    # The horns answer on top.
    for at, note in ((3.5, 78), (4.0, 81), (4.75, 86)):
        tune.add(t0 + at * beat, horns(note, 0.9 * beat if at < 4.7 else 2.0 * beat, 0.9, attack=0.04), 0.6, wet=0.5)
        tune.add(t0 + at * beat, piano(note, 2.0, 0.9), 0.6, wet=0.5)


def won():
    beat = 60 / 112
    tune = Tune([4.5], 2.5)
    fanfare(tune, 0.0, beat, False)
    return tune


def lament(tune, t0, beat, chords, hold):
    """Down, slowly."""
    for i, (root, chord, top) in enumerate(chords):
        t = t0 + i * 2 * beat
        dur = hold if i == len(chords) - 1 else 2 * beat
        for note in chord:
            tune.add(t, strings(note, dur, 0.22, attack=0.25, release=1.0, cutoff=3000), wet=0.5)
        tune.add(t, bass(root, dur, 0.5, attack=0.05, release=0.5), wet=0.1)
        tune.add(t, piano(root + 12, 3.0, 0.9), 0.9, wet=0.5)
        tune.add(t, piano(root + 24, 3.0, 0.6), 0.6, wet=0.5)
        tune.add(t, piano(top, 3.0, 0.85), 0.9, wet=0.55)
        if i % 2 == 0:
            tune.add(t, low_drum(0.7), 0.6, wet=0.5)


def lost():
    beat = 60 / 76
    tune = Tune([4.5], 2.5)
    lament(
        tune,
        0.0,
        beat,
        [
            (38, [50, 57, 62, 65], 77),  # Dm
            (36, [48, 57, 62, 65], 76),  # Dm over C
            (34, [46, 53, 58, 62], 74),  # Bb
        ],
        2.2,
    )
    tune.add(4 * beat + 0.9, piano(73, 2.5, 0.6), 0.8, wet=0.6)
    return tune


def match_won():
    beat = 60 / 112
    tune = Tune([4.75, 4.75], 3.0)
    # The call twice: first to the dark chord, then all the way up.
    steps = [
        (0.0, [46, 53, 58, 62, 65], [70, 74], 34, 1.5),
        (1.5, [48, 55, 60, 64, 67], [72, 76], 36, 1.5),
        (3.0, [50, 57, 62, 65, 69], [74, 77], 38, 3.0),
    ]
    for at, chord, brass, low, beats in steps:
        t = at * beat
        for note in chord:
            tune.add(t, strings(note, beats * beat, 0.2, attack=0.12, release=0.6, cutoff=3200), wet=0.45)
        for note in brass:
            tune.add(t, horns(note, beats * beat - 0.05, 0.85, attack=0.05), 0.75, wet=0.45)
        tune.add(t, bass(low, beats * beat, 0.5, attack=0.02), wet=0.1)
        tune.add(t, timpani(38 if low == 38 else low + 12, 0.9), 0.65, wet=0.45)
        tune.add(t, low_drum(0.85), 0.5, wet=0.4)
    for step in range(8):
        tune.add((4.0 + step * 0.25) * beat, tom(0.4 + 0.06 * step, 140 - 6 * step), 0.5, wet=0.4)
    fanfare(tune, 6.0 * beat, beat, True)
    # The last chord again, with everything, to end on.
    t = (6.0 + 3.0 + 6.0) * beat
    for note in (38, 50, 57, 62, 66, 69, 74):
        tune.add(t, strings(note, 1.6, 0.2, attack=0.05, release=1.2, cutoff=3600), wet=0.5)
    for note in (62, 66, 69, 74, 78):
        tune.add(t, horns(note, 1.5, 1.0, attack=0.04, release=0.6), 0.75, wet=0.5)
    tune.add(t, timpani(38, 1.0), 0.8, wet=0.5)
    tune.add(t, low_drum(1.0), 0.7, wet=0.5)
    tune.add(t - 0.9, cymbal(0.9, 2.8, 1.0), 0.6, wet=0.5)
    for j in range(8):
        tune.add(t - (8 - j) * beat / 8, timpani(38, 0.3 + 0.08 * j), 0.5, wet=0.4)
    return tune


def match_lost():
    beat = 60 / 72
    tune = Tune([4.75, 4.75], 3.0)
    lament(
        tune,
        0.0,
        beat,
        [
            (38, [50, 57, 62, 65], 81),  # Dm
            (34, [46, 53, 58, 62], 77),  # Bb
            (43, [43, 50, 58, 62], 74),  # Gm
            (33, [45, 52, 57, 61], 76),  # A
            (38, [38, 50, 57, 62, 65], 74),  # Dm
        ],
        3.2,
    )
    for at, note in ((1.0, 79), (3.0, 76), (5.0, 72), (7.0, 73), (7.5, 76)):
        tune.add(at * beat, piano(note, 2.5, 0.6), 0.8, wet=0.6)
    tune.add(8 * beat, timpani(38, 0.7), 0.6, wet=0.6)
    return tune


# How loud each tune's highest peak is, of the loudest a sound can be.
PEAK = {MENU: 0.85, BUY: 0.85, WON: 0.9, LOST: 0.85, MATCH_WON: 0.9, MATCH_LOST: 0.85}


def tone(x):
    """The whole a little lighter below and brighter above."""
    x = highpass(x, 38)
    x = x - 0.3 * lowpass(x, 110, order=1)
    return x + 0.7 * highpass(x, 3200, order=1)


def limit(x, ceiling):
    """Hold the peaks under `ceiling`: turned down a moment before each
    and up again after, so that the drums do not decide how loud
    everything else may be."""
    near = int(0.006 * SR)
    peak = ndimage.maximum_filter1d(np.abs(x), size=2 * near + 1)
    gain = np.minimum(1.0, ceiling / np.maximum(peak, 1e-9))
    slow = int(0.06 * SR)
    gain = ndimage.uniform_filter1d(ndimage.minimum_filter1d(gain, size=slow), size=slow)
    return x * gain


def master(parts, steps, loops, peak):
    """The parts as they are kept, and the whole as it is played."""
    parts = [tone(x) for x in parts]
    top = np.abs(played(parts, steps, loops)).max()
    parts = [limit(x, 0.42 * top) for x in parts]
    whole = played(parts, steps, loops)
    gain = peak / np.abs(whole).max()
    return [x * gain for x in parts], whole * gain


def fnv(samples):
    h = 0x811C9DC5
    for b in np.asarray(samples, dtype="<i2").tobytes():
        h = ((h ^ b) * 0x01000193) & 0xFFFFFFFF
    return h


def main():
    preview = sys.argv[sys.argv.index("--preview") + 1] if "--preview" in sys.argv else None
    pack = "--listen" not in sys.argv
    makers = [menu, buy, won, lost, match_won, match_lost]
    names = ["meny", "kop", "vunnen", "forlorad", "match-vunnen", "match-forlorad"]
    head = bytearray(b"VYM1" + bytes([len(makers)]))
    body = bytearray()
    for which, make in enumerate(makers):
        tune = make()
        parts, whole = master(tune.parts(), tune.steps, 2 if which == MENU else 1, PEAK[which])
        head.append(len(parts))
        if preview:
            os.makedirs(preview, exist_ok=True)
            out = np.clip(whole, -1, 1)
            qoa.write_wav(os.path.join(preview, f"{names[which]}.wav"), (out * 32767).astype(np.int16), SR)
        seconds = 0.0
        size = 0
        for x, step in zip(parts, tune.steps if pack else []):
            pcm = np.clip(np.round(x * 32767), -32768, 32767).astype(np.int16)
            data = qoa.encode(pcm, SR)
            back, rate = qoa.decode(data)
            assert rate == SR and len(back) == len(pcm)
            head += struct.pack("<III", int(round(step * 1000)), len(data), fnv(back))
            body += data
            seconds += len(pcm) / SR
            size += len(data)
        level = 20 * np.log10(np.sqrt((whole**2).mean()))
        print(f"{names[which]:15} {len(parts)} part(s) {seconds:6.1f} s {size:8} bytes  {level:6.1f} dB")
    if pack:
        path = os.path.join(HERE, "musik.vym")
        open(path, "wb").write(bytes(head) + bytes(body))
        print(f"{path}: {len(head) + len(body)} bytes")


if __name__ == "__main__":
    main()
