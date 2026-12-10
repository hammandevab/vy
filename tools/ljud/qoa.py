#!/usr/bin/env python3
"""QOA ("Quite OK Audio", qoaformat.org, version 1.0) for one channel.

Arena's music is kept as QOA files, which the page decodes itself
(crates/vy-sdk/src/qoa.rs): the client has no decoder for any sound format
(ABI 1.3). This is the encoder those files are made with, and a decoder
written apart from the one in Rust, which the tests hold the two against.

    tools/ljud/qoa.py encode in.wav out.qoa     (16 bits, one channel)
    tools/ljud/qoa.py decode in.qoa out.wav

The format, shortly: a file is "qoaf" and the number of samples, then
frames of up to 5120 samples. A frame has the state of a predictor of four
taps (the four last samples and four weights) and slices of 20 samples: a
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


def encode(samples, rate):
    """The QOA file of `samples` (16-bit integers, one channel) at `rate`."""
    samples = np.asarray(samples, dtype=np.int64)
    out = bytearray(b"qoaf" + struct.pack(">I", len(samples)))
    history = np.zeros(4, dtype=np.int64)
    weights = np.array([0, 0, -(1 << 13), 1 << 14], dtype=np.int64)
    for start in range(0, len(samples), FRAME):
        frame = samples[start : start + FRAME]
        slices = -(-len(frame) // SLICE)
        size = 8 + 16 + 8 * slices
        out += struct.pack(">B", 1) + struct.pack(">I", rate)[1:]
        out += struct.pack(">HH", len(frame), size)
        # The state as the decoder will read it: 16 bits each, and from
        # here the encoder goes on with exactly that.
        history = ((history + 32768) % 65536) - 32768
        weights = ((weights + 32768) % 65536) - 32768
        out += struct.pack(">4h", *history) + struct.pack(">4h", *weights)
        for at in range(0, len(frame), SLICE):
            part = frame[at : at + SLICE]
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
            history, weights = h[best].copy(), w[best].copy()
            word = best
            for k in range(SLICE):
                word = (word << 3) | (int(chosen[best][k]) if k < len(part) else 0)
            out += struct.pack(">Q", word)
    return bytes(out)


def decode(data):
    """The samples and the rate of a QOA file of one channel."""
    if data[:4] != b"qoaf":
        raise ValueError("not a QOA file")
    (total,) = struct.unpack(">I", data[4:8])
    out = np.zeros(total, dtype=np.int16)
    at, done, rate = 8, 0, 0
    table = [[int(v) for v in row] for row in DEQUANT]
    while done < total:
        channels = data[at]
        rate = int.from_bytes(data[at + 1 : at + 4], "big")
        count, _size = struct.unpack(">HH", data[at + 4 : at + 8])
        if channels != 1:
            raise ValueError("one channel only")
        h = list(struct.unpack(">4h", data[at + 8 : at + 16]))
        w = list(struct.unpack(">4h", data[at + 16 : at + 24]))
        at += 24
        end = done + count
        while done < end:
            (word,) = struct.unpack(">Q", data[at : at + 8])
            at += 8
            row = table[word >> 60]
            for k in range(min(SLICE, end - done)):
                q = (word >> (57 - 3 * k)) & 7
                predicted = (w[0] * h[0] + w[1] * h[1] + w[2] * h[2] + w[3] * h[3]) >> 13
                sample = max(-32768, min(32767, predicted + row[q]))
                delta = row[q] >> 4
                for i in range(4):
                    w[i] += -delta if h[i] < 0 else delta
                h = [h[1], h[2], h[3], sample]
                out[done] = sample
                done += 1
    return out, rate


def read_wav(path):
    with wave.open(path, "rb") as f:
        if f.getnchannels() != 1 or f.getsampwidth() != 2:
            raise ValueError(f"{path}: 16 bits and one channel, please")
        return np.frombuffer(f.readframes(f.getnframes()), dtype="<i2"), f.getframerate()


def write_wav(path, samples, rate):
    with wave.open(path, "wb") as f:
        f.setnchannels(1)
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
