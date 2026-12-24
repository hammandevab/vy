#!/usr/bin/env python3
"""QOA ("Quite OK Audio", qoaformat.org, version 1.0) of one or two channels.

The client plays such a file of the package as it is (`snd_open`, ABI 1.10),
and a page can decode one of one channel itself (crates/vy-sdk/src/qoa.rs),
as Arena does with its music. This is the encoder those files are made with,
and a decoder written apart from the two in Rust, which the tests hold them
against.

    tools/ljud/qoa.py encode in.wav out.qoa     (16 bits, 1 or 2 channels)
    tools/ljud/qoa.py decode in.qoa out.wav

The format, shortly: a file is "qoaf" and the number of samples, then
frames of up to 5120 samples of each channel. A frame has, for each channel,
the state of a predictor of four taps (the four last samples and four
weights), and slices of 20 samples, a channel's in turn with the other's: a
scale of 16 in four bits and 20 residuals of three bits each. Each sample is
what the predictor says plus the residual times the scale; the predictor's
weights then move a little towards what would have been right.
"""

import struct
import sys
import wave

import numpy as np

FRAME = 5120
SLICE = 20
RECIPROCAL = np.array(
    [65536, 9363, 3121, 1457, 781, 475, 311, 216, 156, 117, 90, 71, 57, 47, 39, 32],
    dtype=np.int64,
)
QUANT = np.array([7, 7, 7, 5, 5, 3, 3, 1, 0, 0, 2, 2, 4, 4, 6, 6, 6], dtype=np.int64)


def dequant_table():
    """What a residual of three bits is at each scale: the scale is
    round((s + 1) ** 2.75), and the residuals 0.75, 2.5, 4.5 and 7 times
    it and their negatives, each rounded away from zero."""
    table = np.zeros((16, 8), dtype=np.int64)
    for s in range(16):
        scale = int(round((s + 1) ** 2.75))
        for q, step in enumerate([0.75, -0.75, 2.5, -2.5, 4.5, -4.5, 7.0, -7.0]):
            v = scale * step
            table[s][q] = int(v + 0.5) if v > 0 else -int(-v + 0.5)
    return table


DEQUANT = dequant_table()
ALL = np.arange(16)


def encode_slice(part, history, weights):
    """The word of up to 20 samples, and the state after them."""
    # Every scale at once, each with a state of its own.
    h = np.tile(history, (16, 1))
    w = np.tile(weights, (16, 1))
    error = np.zeros(16, dtype=np.int64)
    chosen = np.zeros((16, SLICE), dtype=np.int64)
    for k, sample in enumerate(part):
        predicted = (w * h).sum(axis=1) >> 13
        residual = sample - predicted
        n = (residual * RECIPROCAL + (1 << 15)) >> 16
        n = n + np.sign(residual) - np.sign(n)
        q = QUANT[np.clip(n, -8, 8) + 8]
        dequantized = DEQUANT[ALL, q]
        rebuilt = np.clip(predicted + dequantized, -32768, 32767)
        # Weights that grow large are let cost: they would leave
        # their 16 bits (as the reference encoder does).
        penalty = np.maximum(((w * w).sum(axis=1) >> 18) - 0x8FF, 0)
        error += (sample - rebuilt) ** 2 + penalty * penalty
        delta = dequantized >> 4
        w += np.where(h < 0, -delta[:, None], delta[:, None])
        h[:, :3] = h[:, 1:]
        h[:, 3] = rebuilt
        chosen[:, k] = q
    best = int(np.argmin(error))
    word = best
    for k in range(SLICE):
        word = (word << 3) | (int(chosen[best][k]) if k < len(part) else 0)
    return word, h[best].copy(), w[best].copy()


def encode(samples, rate):
    """The QOA file of `samples` (16-bit integers, one channel, or a row for
    each sample of two) at `rate`."""
    samples = np.asarray(samples, dtype=np.int64)
    samples = samples.reshape(len(samples), -1)
    channels = samples.shape[1]
    out = bytearray(b"qoaf" + struct.pack(">I", len(samples)))
    state = [
        (np.zeros(4, dtype=np.int64), np.array([0, 0, -(1 << 13), 1 << 14], dtype=np.int64))
        for _ in range(channels)
    ]
    for start in range(0, len(samples), FRAME):
        frame = samples[start : start + FRAME]
        slices = -(-len(frame) // SLICE)
        size = 8 + (16 + 8 * slices) * channels
        out += struct.pack(">B", channels) + struct.pack(">I", rate)[1:]
        out += struct.pack(">HH", len(frame), size)
        # The state as the decoder will read it: 16 bits each, and from
        # here the encoder goes on with exactly that.
        state = [tuple(((v + 32768) % 65536) - 32768 for v in each) for each in state]
        for history, weights in state:
            out += struct.pack(">4h", *history) + struct.pack(">4h", *weights)
        for at in range(0, len(frame), SLICE):
            for c in range(channels):
                word, *after = encode_slice(frame[at : at + SLICE, c], *state[c])
                state[c] = after
                out += struct.pack(">Q", word)
    return bytes(out)


def wrap(v):
    """`v` in 32 bits with a sign, as the format counts."""
    return ((v + 2**31) % 2**32) - 2**31


def decode(data):
    """The samples and the rate of a QOA file: a row for each sample when it
    has two channels."""
    if data[:4] != b"qoaf":
        raise ValueError("not a QOA file")
    (total,) = struct.unpack(">I", data[4:8])
    channels = data[8]
    if channels not in (1, 2):
        raise ValueError("one or two channels only")
    out = np.zeros((total, channels), dtype=np.int16)
    at, done, rate = 8, 0, 0
    table = [[int(v) for v in row] for row in DEQUANT]
    while done < total:
        rate = int.from_bytes(data[at + 1 : at + 4], "big")
        count, _size = struct.unpack(">HH", data[at + 4 : at + 8])
        at += 8
        state = []
        for _ in range(channels):
            state.append(
                [list(struct.unpack(">4h", data[at + k : at + k + 8])) for k in (0, 8)]
            )
            at += 16
        end = done + count
        while done < end:
            here = min(SLICE, end - done)
            for c in range(channels):
                (word,) = struct.unpack(">Q", data[at : at + 8])
                at += 8
                row = table[word >> 60]
                h, w = state[c]
                for k in range(here):
                    q = (word >> (57 - 3 * k)) & 7
                    summed = w[0] * h[0] + w[1] * h[1] + w[2] * h[2] + w[3] * h[3]
                    predicted = wrap(summed) >> 13
                    sample = max(-32768, min(32767, predicted + row[q]))
                    delta = row[q] >> 4
                    for i in range(4):
                        w[i] = wrap(w[i] + (-delta if h[i] < 0 else delta))
                    h = [h[1], h[2], h[3], sample]
                    out[done + k, c] = sample
                state[c] = [h, w]
            done += here
    return (out[:, 0] if channels == 1 else out), rate


def read_wav(path):
    with wave.open(path, "rb") as f:
        channels = f.getnchannels()
        if channels not in (1, 2) or f.getsampwidth() != 2:
            raise ValueError(f"{path}: 16 bits and one or two channels, please")
        pcm = np.frombuffer(f.readframes(f.getnframes()), dtype="<i2")
        return (pcm if channels == 1 else pcm.reshape(-1, 2)), f.getframerate()


def write_wav(path, samples, rate):
    with wave.open(path, "wb") as f:
        f.setnchannels(1 if np.ndim(samples) == 1 else np.shape(samples)[1])
        f.setsampwidth(2)
        f.setframerate(rate)
        f.writeframes(np.asarray(samples, dtype="<i2").tobytes())


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in ("encode", "decode"):
        sys.exit(__doc__)
    if sys.argv[1] == "encode":
        pcm, rate = read_wav(sys.argv[2])
        open(sys.argv[3], "wb").write(encode(pcm, rate))
    else:
        pcm, rate = decode(open(sys.argv[2], "rb").read())
        write_wav(sys.argv[3], pcm, rate)
