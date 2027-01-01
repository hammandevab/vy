#!/usr/bin/env python3
"""What is heard over the sea on Skärgården: gulls far up, and the swell
against the rock. Made by numbers alone, the same bytes every run.

    python3 modules/arena/res/make_skar_sounds.py

writes `skar/mas.qoa` (three cries of `CRY` seconds each, one after the
other) and `skar/vagor.qoa` (the swell, faded in and out so that the next
lies over its end). The page (`src/skar.rs`) plays them faintly: steps and
shots are what the game is heard by.
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools" / "ljud"))
import qoa  # noqa: E402

RATE = 16_000
CRY, SWELL, FADE = 1.6, 6.4, 0.8


def lowpass(x, hz):
    f = np.fft.rfft(x)
    k = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.fft.irfft(f / (1 + (k / hz) ** 4), len(x))


def call(x, at, long, low, high, end, rng):
    """One "kiao" into `x` at `at` seconds: up fast, held, and down."""
    n = int(long * RATE)
    u = np.arange(n) / n
    pitch = np.interp(u, [0, 0.10, 0.45, 1], [low, high, 0.93 * high, end])
    pitch *= 1 + 0.012 * np.sin(2 * np.pi * 31 * u * long + rng.uniform(0, 6))
    turn = 2 * np.pi * np.cumsum(pitch) / RATE
    tone = sum(a * np.sin(k * turn + 0.3 * k) for k, a in enumerate((1.0, 0.85, 0.6, 0.3, 0.16, 0.08), 1))
    rough = 1 + 0.28 * np.sin(2 * np.pi * 74 * u * long)
    shape = np.interp(u, [0, 0.05, 0.5, 0.85, 1], [0, 1, 0.8, 0.35, 0])
    i = int(at * RATE)
    m = min(n, len(x) - i)
    x[i:i + m] += (tone * rough * shape)[:m]


def far(x, rng):
    """As from high up over water: its edge gone, and a little of it back from the rocks."""
    out = lowpass(x, 3_600)
    for _ in range(14):
        d = int(rng.uniform(0.05, 0.42) * RATE)
        out[d:] += 0.10 * np.exp(-3 * d / RATE) * lowpass(x, 2_200)[:-d]
    edge = int(0.05 * RATE)
    out[-edge:] *= np.linspace(1, 0, edge)
    return out / np.abs(out).max() * 0.8


def gulls():
    rng = np.random.default_rng(311)
    n = int(CRY * RATE)
    one, two, three = np.zeros(n), np.zeros(n), np.zeros(n)
    call(one, 0.05, 0.85, 620, 1_180, 700, rng)
    for k in range(4):
        call(two, 0.04 + 0.27 * k, 0.21, 760, 1_260 - 50 * k, 860, rng)
    call(three, 0.05, 0.40, 700, 1_020, 780, rng)
    call(three, 0.55, 0.70, 560, 1_060, 600, rng)
    return np.concatenate([far(x, rng) for x in (one, two, three)])


def swell():
    rng = np.random.default_rng(312)
    n = int(SWELL * RATE)
    t = np.arange(n) / RATE
    noise = lowpass(rng.normal(size=n), 900) * 3 + 0.35 * lowpass(rng.normal(size=n), 3_000)
    waves = sum(np.exp(-(((t - at) / w) ** 2)) * a for at, w, a in ((1.3, 0.55, 1.0), (3.2, 0.7, 0.75), (5.0, 0.5, 0.9)))
    x = noise * (0.25 + waves)
    edge = int(FADE * RATE)
    up = np.sin(np.linspace(0, np.pi / 2, edge))
    x[:edge] *= up
    x[-edge:] *= up[::-1]
    return x / np.abs(x).max() * 0.8


for name, x in (("mas", gulls()), ("vagor", swell())):
    pcm = [int(v) for v in np.round(x * 32_767)]
    data = qoa.encode(pcm, RATE)
    (HERE / "skar" / f"{name}.qoa").write_bytes(data)
    print(name, len(data), "bytes", len(pcm) / RATE, "s")
