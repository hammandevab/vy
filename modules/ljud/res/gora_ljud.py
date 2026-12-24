#!/usr/bin/env python3
"""The sounds of the reference module `ljud`, made from nothing: every file
here is this script's, the same bytes each time (numpy only).

    python3 modules/ljud/res/gora_ljud.py

A tune is layers of one length that go round without a join: what rings past
its end is laid over its beginning."""

import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../../../tools/ljud"))
import qoa  # noqa: E402

RATE = 32_000
rng = np.random.default_rng(10)


def write(name, pcm, rate, peak):
    pcm = pcm * (peak / np.max(np.abs(pcm)))
    data = qoa.encode(np.round(pcm * 32767).astype(np.int16), rate)
    with open(os.path.join(HERE, name), "wb") as f:
        f.write(data)
    print(f"{name}: {len(data)} bytes, {len(pcm) / rate:.2f} s")


def band(samples, low, high, rate):
    """Noise between two frequencies, that goes round without a join."""
    f = np.fft.rfftfreq(samples, 1 / rate)
    s = np.exp(2j * np.pi * rng.random(len(f))) * ((f >= low) & (f <= high))
    s[1:] /= np.sqrt(np.maximum(f[1:], 1))
    x = np.fft.irfft(s, samples)
    return x / np.max(np.abs(x))


def note(freq, seconds, rate, partials, fall):
    t = np.arange(int(seconds * rate)) / rate
    x = sum(a * np.sin(2 * np.pi * freq * k * t) for k, a in enumerate(partials, 1))
    return x * np.exp(-t * fall) * np.minimum(t / 0.004, 1)


def lay(over, at, sound):
    """Lay a sound over a round of music, around its end."""
    n = len(over)
    for start in range(0, len(sound), n):
        part = sound[start : start + n]
        where = (int(at) + start + np.arange(len(part))) % n
        np.add.at(over, where, part)


def hertz(key):
    return 440.0 * 2 ** ((key - 69) / 12)


# ---- in the room ----------------------------------------------------------


def bee():
    """A second of wings: a saw that sways, with air in it: all of the band,
    so that an ear hears where it is."""
    rate, n = 48_000, 48_000
    t = np.arange(n) / rate
    phase = 180 * t + 0.35 * np.sin(2 * np.pi * 4 * t) + 0.1 * np.sin(2 * np.pi * 11 * t)
    saw = 2 * (phase % 1) - 1
    x = saw * (0.8 + 0.2 * np.sin(2 * np.pi * 7 * t)) + 0.5 * band(n, 2_000, 14_000, rate)
    write("bi.qoa", x, rate, 0.6)


def knock():
    """A knock on wood, a tenth of a second."""
    rate, n = 48_000, 7_200
    t = np.arange(n) / rate
    x = sum(
        a * np.sin(2 * np.pi * f * t) * np.exp(-t * d)
        for f, a, d in [(420, 1, 60), (1_130, 0.7, 90), (2_710, 0.5, 140)]
    )
    x += rng.normal(0, 0.8, n) * np.exp(-t * 700)
    write("knack.qoa", x * np.minimum((n - np.arange(n)) / 500, 1), rate, 0.8)


def speech():
    """Two seconds of a voice that says nothing: syllables of a larynx
    through the formants of vowels."""
    rate = 24_000
    vowels = [(730, 1_090, 2_440), (270, 2_290, 3_010), (570, 840, 2_410), (440, 1_020, 2_240)]
    out = np.zeros(2 * rate)
    at = 0.05
    for k in range(9):
        long = 0.12 + 0.05 * (k % 3)
        n = int(long * rate)
        t = np.arange(n) / rate
        pitch = 118 * (1 + 0.12 * np.sin(k * 1.7)) * (1 - 0.25 * t / long * (k % 4 == 3))
        larynx = 2 * ((pitch * t) % 1) ** 2 - 1 + rng.normal(0, 0.05, n)
        x = np.zeros(n)
        for f, a in zip(vowels[k * 3 % 4], (1, 0.6, 0.3)):
            r = np.exp(-np.pi * 90 / rate)
            c = 2 * r * np.cos(2 * np.pi * f / rate)
            y1 = y2 = 0.0
            for i, v in enumerate(larynx):
                y = v + c * y1 - r * r * y2
                x[i] += a * y * (1 - r)
                y1, y2 = y, y1
        x *= np.minimum(np.minimum(t / 0.02, (long - t) / 0.04), 1)
        i = int(at * rate)
        out[i : i + n] += x
        at += long + (0.09 if k % 4 == 3 else 0.02)
    write("tal.qoa", out, rate, 0.8)


# ---- the music ------------------------------------------------------------

BARS = 4


def calm():
    """Four bars at 120 beats a minute: a pad in two channels, drums, and a
    melody of bells."""
    beat = RATE * 60 // 120
    n = BARS * 4 * beat
    chords = [(57, 60, 64, 69), (53, 57, 60, 65), (48, 55, 60, 64), (55, 59, 62, 67)]
    pad = np.zeros((n, 2))
    for bar, keys in enumerate(chords):
        for k, key in enumerate(keys):
            long = 4 * beat + RATE // 2
            t = np.arange(long) / RATE
            swell = np.minimum(np.minimum(t / 0.4, (long / RATE - t) / 0.5), 1)
            for side in (0, 1):
                f = hertz(key) * (1 + (0.0015 if side else -0.0015) * (1 + k % 2))
                x = sum(np.sin(2 * np.pi * f * h * t + k + side) / h**2 for h in range(1, 7))
                lay(pad[:, side], bar * 4 * beat, x * swell)
    write("lugn-matta.qoa", pad, RATE, 0.55)

    drums = np.zeros(n)
    t = np.arange(RATE // 3) / RATE
    kick = np.sin(2 * np.pi * (48 * t + 14 * (1 - np.exp(-t * 28)))) * np.exp(-t * 11)
    hat = rng.normal(0, 1, RATE // 12)
    hat = np.diff(hat, prepend=0) * np.exp(-np.arange(len(hat)) / RATE * 70)
    snare = rng.normal(0, 0.5, RATE // 5) * np.exp(-np.arange(RATE // 5) / RATE * 22)
    snare += note(190, 0.2, RATE, [0.7], 25)[: len(snare)]
    for b in range(BARS * 4):
        lay(drums, b * beat, kick if b % 2 == 0 else snare * 0.8)
        lay(drums, b * beat + beat // 2, hat * 0.25)
        lay(drums, b * beat, hat * 0.12)
    write("lugn-slag.qoa", drums, RATE, 0.6)

    bells = np.zeros(n)
    melody = [76, 72, 74, 76, 81, 79, 76, 72, 67, 72, 76, 74, 71, 74, 79, 78]
    for b, key in enumerate(melody):
        lay(bells, b * beat + (beat // 2 if b % 4 == 3 else 0), note(hertz(key), 1.6, RATE, [1, 0.3, 0.05, 0.12], 3.5))
    write("lugn-klocka.qoa", bells, RATE, 0.4)


def wild():
    """Four bars at 150 beats a minute, all in one: two channels."""
    beat = RATE * 60 // 150
    n = BARS * 4 * beat
    out = np.zeros((n, 2))
    t = np.arange(RATE // 4) / RATE
    kick = np.sin(2 * np.pi * (52 * t + 16 * (1 - np.exp(-t * 32)))) * np.exp(-t * 14)
    hat = np.diff(rng.normal(0, 1, RATE // 16), prepend=0)
    hat *= np.exp(-np.arange(len(hat)) / RATE * 80)
    roots = [45, 45, 41, 43]
    for b in range(BARS * 4):
        for side in (0, 1):
            lay(out[:, side], b * beat, kick * 1.2)
            lay(out[:, side], b * beat + beat // 2, hat * (0.3 if side else 0.2))
        for e in range(4):
            key = roots[b // 4] + (12 if e % 2 else 0)
            bass = note(hertz(key), 0.14, RATE, [1, 0.6, 0.45, 0.3, 0.2, 0.15], 9)
            bass *= np.minimum((len(bass) - np.arange(len(bass))) / 400, 1)
            for side in (0, 1):
                lay(out[:, side], b * beat + e * beat // 4, bass * 0.55)
        chime = note(hertz(roots[b // 4] + 24 + [0, 7, 12, 15][b % 4]), 0.5, RATE, [1, 0, 0.4], 7)
        lay(out[:, b % 2], b * beat, chime * 0.35)
    write("jakt.qoa", out, RATE, 0.6)


bee()
knock()
speech()
calm()
wild()
