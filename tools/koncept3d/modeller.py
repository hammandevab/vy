"""What a Vy page would work out itself: the models, the images and the list of draws
of one frame of Hopp's first course, in the 3D layer of docs/3d-lager/README.md.

Everything comes from the world Hopp has (world.json, written from a copy of
modules/hopp) and from Hopp's colours (look.rs, actors.rs, scene.rs). Nothing is
fetched from elsewhere and nothing is painted by hand: every model and image is
worked out here.
"""

import json
import math

import numpy as np

# Hopp's colours for the first course (look.rs: the meadows by day) and the figure's (actors.rs).
def rgb(c):
    return np.array([c[0] / 255.0, c[1] / 255.0, c[2] / 255.0], np.float32)

SEA = rgb((0x2E, 0x8A, 0xD4))
SEA_FAR = rgb((0x86, 0xC6, 0xF0))
HAZE = rgb((0xCB, 0xE9, 0xF8))
CLOUD = rgb((0xFF, 0xFF, 0xFF))
CLOUD_SHADE = rgb((0xD0, 0xE4, 0xF6))
EDGE = rgb((0x8E, 0xE2, 0xBE))
TOP = rgb((0x6E, 0xD3, 0xA8))
TILE = rgb((0x60, 0xC6, 0x9A))
LIP = rgb((0x3C, 0xA7, 0x7E))
WALL = rgb((0x6C, 0x70, 0xB2))
ROCK = rgb((0x5E, 0x60, 0x96))
LEAF = (rgb((0x2A, 0x90, 0x6C)), rgb((0x58, 0xC8, 0x92)))
BLOOM = (rgb((0xF0, 0x78, 0xA8)), rgb((0xFF, 0xB8, 0xD2)))
BLADES = (rgb((0x4C, 0xB8, 0x8C)), rgb((0x9C, 0xE8, 0xC4)))
BODY = rgb((0x19, 0xA7, 0xA0))
BELT = rgb((0x12, 0x7E, 0x80))
HEAD = rgb((0xFF, 0xF3, 0xD6))
FOOT = rgb((0xF2, 0x6B, 0x3A))
PACK = rgb((0xFF, 0xB4, 0x54))
DARK = rgb((0x1B, 0x1B, 0x2F))
EYE_LIT = rgb((0x8A, 0xF7, 0xE8))
GOLD = rgb((0xFF, 0xC9, 0x3C))
GOLD_RIM = rgb((0xE0, 0xA1, 0x00))
GOLD_LIGHT = rgb((0xFF, 0xE9, 0x9C))
PEDESTAL = rgb((0x6E, 0x5B, 0xB8))
POLE = rgb((0x3A, 0x3D, 0x66))
FLAG_ON = rgb((0xFF, 0x6F, 0xA3))
FLAG_OFF = rgb((0xF4, 0xF6, 0xFF))
BARK = rgb((0x8E, 0x5E, 0x48))
STEEL = rgb((0x5A, 0x5F, 0x80))
FLAME = rgb((0xFF, 0x9A, 0x3C))
MOVER_EDGE = rgb((0xFF, 0xD2, 0x94))
MOVER_TOP = rgb((0xFF, 0xB4, 0x54))
MOVER_MARK = rgb((0xFF, 0xF0, 0xD0))
MOVER_RIM = rgb((0xE8, 0x8C, 0x36))
SPRING_TOP = rgb((0xFF, 0x6F, 0xA3))
SPRING_BASE = rgb((0xB8, 0x44, 0x6F))
SPRING_COIL = rgb((0xF4, 0xF6, 0xFF))

SEA_Y = -26.0  # scene.rs
TREE_FEET = []  # (x, y, z, size): filled in by build, so that the grass under the trees is darker
ISLE_THICK = 0.6  # course.rs


# ---------------------------------------------------------------- noise

def _hash(ix, iy, iz, seed):
    h = (ix * 374761393 + iy * 668265263 + iz * 1440662683 + seed * 2246822519) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    h = h ^ (h >> 16)
    return (h & 0xFFFF).astype(np.float64) / 65535.0


def vnoise(p, seed):
    """Value noise from 0 to 1 in three dimensions, `p` (N, 3)."""
    p = np.asarray(p, np.float64)
    i = np.floor(p).astype(np.int64)
    f = p - i
    u = f * f * (3.0 - 2.0 * f)
    acc = np.zeros(len(p))
    for dx in (0, 1):
        wx = u[:, 0] if dx else 1.0 - u[:, 0]
        for dy in (0, 1):
            wy = u[:, 1] if dy else 1.0 - u[:, 1]
            for dz in (0, 1):
                wz = u[:, 2] if dz else 1.0 - u[:, 2]
                acc += wx * wy * wz * _hash(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz, seed)
    return acc


def fbm(p, seed, octaves=4):
    p = np.asarray(p, np.float64)
    out = np.zeros(len(p))
    amp, total = 1.0, 0.0
    for o in range(octaves):
        out += amp * vnoise(p * (2.0 ** o), seed + 17 * o)
        total += amp
        amp *= 0.5
    return out / total


def tex_noise(size, cells, seed, octaves=5):
    """Noise from 0 to 1 that wraps both ways: an image that can repeat."""
    rng = np.random.default_rng(seed)
    out = np.zeros((size, size))
    amp, total = 1.0, 0.0
    for o in range(octaves):
        c = cells * 2 ** o
        lat = rng.random((c, c))
        x = np.arange(size) * c / size
        i0 = np.floor(x).astype(int) % c
        i1 = (i0 + 1) % c
        f = x - np.floor(x)
        f = f * f * (3 - 2 * f)
        a = lat[i0][:, i0] * (1 - f)[None, :] + lat[i0][:, i1] * f[None, :]
        b = lat[i1][:, i0] * (1 - f)[None, :] + lat[i1][:, i1] * f[None, :]
        out += amp * (a * (1 - f)[:, None] + b * f[:, None])
        total += amp
        amp *= 0.5
    return out / total


# ---------------------------------------------------------------- images

def mip_levels(img):
    """Rule 2: an image's smaller sizes down to 1 x 1, each pixel the mean of 2 x 2 in
    the size above, rounded half up. `img` is (side, side, 3) uint8."""
    out = [img]
    while out[-1].shape[0] > 1:
        a = out[-1].astype(np.uint16)
        s = a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2]
        out.append(((s + 2) // 4).astype(np.uint8))
    return out


def textures():
    """The images the page has in its package: PNG, sides that are powers of two."""
    t = {}
    # Grass: patches and short blades, light, so that the vertices' colour carries the tone.
    n = tex_noise(256, 4, 11)
    fine = tex_noise(256, 32, 12, 3)
    g = 0.86 + 0.10 * n + 0.06 * (fine - 0.5)
    rng = np.random.default_rng(13)
    for _ in range(2600):
        x, y = rng.integers(0, 256, 2)
        length = rng.integers(3, 8)
        shade = rng.choice([-0.10, 0.07])
        for k in range(length):
            g[(y - k) % 256, (x + (k // 3)) % 256] += shade * (1 - k / length)
    t["grass"] = np.clip(np.stack([g, g, g], -1), 0, 1)
    # Rock: layers across, and noise.
    n = tex_noise(256, 4, 21)
    strata = 0.5 + 0.5 * np.sin((np.arange(256)[:, None] / 256 * 2 * np.pi * 7) + 2.5 * tex_noise(256, 3, 23))
    r = 0.78 + 0.12 * n + 0.08 * strata + 0.05 * (tex_noise(256, 32, 24, 2) - 0.5)
    t["rock"] = np.clip(np.stack([r, r, r], -1), 0, 1)
    # Bark: stripes along.
    n = tex_noise(128, 4, 31)
    lines = 0.5 + 0.5 * np.sin(np.arange(128)[None, :] / 128 * 2 * np.pi * 10 + 3 * tex_noise(128, 2, 32))
    b = 0.75 + 0.12 * n + 0.13 * lines
    t["bark"] = np.clip(np.stack([b, b, b], -1).repeat(1, 0), 0, 1)
    # Leaves: small patches.
    n = tex_noise(256, 16, 41, 4)
    l = 0.80 + 0.22 * n
    t["leaves"] = np.clip(np.stack([l, l, l], -1), 0, 1)
    # The top of the moving platform: edge, surface and two arrows, in Hopp's colours.
    s = 256
    img = np.zeros((s, s, 3))
    yy, xx = np.mgrid[0:s, 0:s] / s
    img[:] = MOVER_EDGE
    inner = (np.abs(xx - 0.5) < 0.43) & (np.abs(yy - 0.5) < 0.43)
    img[inner] = MOVER_TOP
    for k in (-0.5, 0.5):
        o = 0.5 + k * 0.62 * 0.36
        a = (xx - o) / 0.36
        c = (yy - 0.5) / 0.36
        # the arrow head of scene.rs, along x
        arrow = (np.abs(c) <= 0.62) & (a <= 0.34 - 0.4 * np.abs(c) / 0.62 + 0.0) & (a >= 0.06 - 0.4 * np.abs(c) / 0.62)
        img[arrow & inner] = MOVER_MARK
    t["arrows"] = img
    return {k: np.clip(v, 0, 1).astype(np.float32) for k, v in t.items()}


# ---------------------------------------------------------------- models

class Mesh:
    def __init__(self):
        self.parts = []
        self.n = 0

    def add(self, P, N, UV, C, I):
        P = np.asarray(P, np.float32).reshape(-1, 3)
        N = np.asarray(N, np.float32).reshape(-1, 3)
        UV = np.asarray(UV, np.float32).reshape(-1, 2)
        C = np.asarray(C, np.float32).reshape(-1, 3)
        I = np.asarray(I, np.int64).reshape(-1, 3)
        assert len(P) == len(N) == len(UV) == len(C)
        self.parts.append((P, N, UV, C, I + self.n))
        self.n += len(P)

    def extend(self, other):
        offset = self.n
        for P, N, UV, C, I in other.parts:
            self.parts.append((P, N, UV, C, I + offset))
        self.n += other.n

    def arrays(self):
        P = np.concatenate([p[0] for p in self.parts])
        N = np.concatenate([p[1] for p in self.parts])
        UV = np.concatenate([p[2] for p in self.parts])
        C = np.concatenate([p[3] for p in self.parts])
        # Rule 1: a vertex's colour is 8 bits a channel.
        C = np.round(np.clip(C, 0.0, 1.0) * 255.0) / 255.0
        I = np.concatenate([p[4] for p in self.parts])
        V = np.concatenate([P, N, UV, C, np.ones((len(P), 1), np.float32)], 1).astype(np.float32)
        return V, I.astype(np.uint32)

    def triangles(self):
        return sum(len(p[4]) for p in self.parts)

    def vertices(self):
        return self.n


def grid_indices(nu, nv):
    a = np.arange(nu * nv).reshape(nu, nv)
    q0, q1, q2, q3 = a[:-1, :-1], a[1:, :-1], a[1:, 1:], a[:-1, 1:]
    return np.concatenate([np.stack([q0, q1, q2], -1).reshape(-1, 3), np.stack([q0, q2, q3], -1).reshape(-1, 3)])


def axis_coords(h, r, k=4, step=None):
    th = np.linspace(0, np.pi / 2, k + 1)
    left = -h + r - r * np.cos(th)
    inner = h - r
    n = max(1, int(math.ceil(2 * inner / step))) if step else 1
    mid = np.linspace(-inner, inner, n + 1)[1:-1] if n > 1 else np.array([])
    return np.concatenate([left, mid, -left[::-1]])


def rounded_box(half, r, color_fn, steps=(None, None, None), uv_scale=1.0, faces=range(6), k=4):
    """A box with rounded edges, in its own place (its middle at the origin)."""
    half = np.asarray(half, np.float64)
    r = min(r, *(half * 0.999))
    coords = [axis_coords(half[a], r, k, steps[a]) for a in range(3)]
    m = Mesh()
    for f in faces:
        a, s = f // 2, (1 if f % 2 == 0 else -1)
        b, c = [x for x in range(3) if x != a]
        U, V = np.meshgrid(coords[b], coords[c], indexing="ij")
        Q = np.zeros(U.shape + (3,))
        Q[..., a] = s * half[a]
        Q[..., b] = U
        Q[..., c] = V
        Q = Q.reshape(-1, 3)
        inner = half - r
        Cc = np.clip(Q, -inner, inner)
        D = Q - Cc
        L = np.linalg.norm(D, axis=1, keepdims=True)
        Nrm = D / np.maximum(L, 1e-9)
        P = Cc + Nrm * r
        UV = np.stack([Q[:, b], Q[:, c]], 1) * uv_scale
        C = color_fn(P, Nrm, f)
        m.add(P, Nrm, UV, C, grid_indices(len(coords[b]), len(coords[c])))
    return m


def moved(mesh, offset):
    out = Mesh()
    for P, N, UV, C, I in mesh.parts:
        out.parts.append((P + np.asarray(offset, np.float32), N, UV, C, I))
    out.n = mesh.n
    return out


def lathe(profile, segments, color, axis="y", uv_v=None):
    """The profile [(r, h), ...] turned once about an axis."""
    prof = np.asarray(profile, np.float64)
    ang = np.linspace(0, 2 * np.pi, segments + 1)
    # the profile's normals in the (r, h) plane
    d = np.gradient(prof, axis=0)
    pn = np.stack([d[:, 1], -d[:, 0]], 1)
    pn /= np.maximum(np.linalg.norm(pn, axis=1, keepdims=True), 1e-9)
    R, A = np.meshgrid(prof[:, 0], ang, indexing="ij")
    H = np.repeat(prof[:, 1:2], len(ang), 1)
    NR = np.repeat(pn[:, 0:1], len(ang), 1)
    NH = np.repeat(pn[:, 1:2], len(ang), 1)
    x, z = R * np.cos(A), R * np.sin(A)
    nx, nz = NR * np.cos(A), NR * np.sin(A)
    if axis == "y":
        P = np.stack([x, H, z], -1)
        N = np.stack([nx, NH, nz], -1)
    else:  # z
        P = np.stack([x, z, H], -1)
        N = np.stack([nx, nz, NH], -1)
    UV = np.stack([A / (2 * np.pi) * 2, H if uv_v is None else H * uv_v], -1)
    P, N, UV = P.reshape(-1, 3), N.reshape(-1, 3), UV.reshape(-1, 2)
    C = np.repeat(np.atleast_2d(color), len(P), 0) if np.ndim(color) == 1 else color(P, N)
    m = Mesh()
    m.add(P, N, UV, C, grid_indices(len(prof), len(ang)))
    return m


def sphere(r, sub, color, squash=(1, 1, 1)):
    t = (1 + 5 ** 0.5) / 2
    v = [(-1, t, 0), (1, t, 0), (-1, -t, 0), (1, -t, 0), (0, -1, t), (0, 1, t), (0, -1, -t), (0, 1, -t),
         (t, 0, -1), (t, 0, 1), (-t, 0, -1), (-t, 0, 1)]
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6),
         (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10),
         (8, 6, 7), (9, 8, 1)]
    verts = [np.array(p, np.float64) / np.linalg.norm(p) for p in v]
    for _ in range(sub):
        cache = {}
        nf = []

        def mid(a, b):
            key = (min(a, b), max(a, b))
            if key not in cache:
                p = verts[a] + verts[b]
                verts.append(p / np.linalg.norm(p))
                cache[key] = len(verts) - 1
            return cache[key]
        for a, b, c in f:
            ab, bc, ca = mid(a, b), mid(b, c), mid(c, a)
            nf += [(a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca)]
        f = nf
    U = np.array(verts)
    sq = np.asarray(squash, np.float64)
    P = U * r * sq
    N = U / sq
    N /= np.linalg.norm(N, axis=1, keepdims=True)
    UV = np.stack([np.arctan2(U[:, 2], U[:, 0]) / np.pi, U[:, 1]], 1)
    C = np.repeat(np.atleast_2d(color), len(P), 0) if np.ndim(color) == 1 else color(P, N)
    m = Mesh()
    m.add(P, N, UV, C, np.array(f))
    return m


# ---------------------------------------------------------------- islands

def keel_depth(w, d):
    return 0.55 + 0.7 * min(w, d)


def island(cx, cz, w, d, top, thick, keel, seed, tiles=True, fine=True):
    """An island: grass top and sides (a rounded box), and the rock under it."""
    hw, hd, ht = w / 2, d / 2, thick / 2
    centre = np.array([cx, top - ht, cz])
    tile = w / max(1, round(w / 1.5))
    tile_d = d / max(1, round(d / 1.5))

    def top_colour(P, N, f):
        x, z = P[:, 0] + cx, P[:, 2] + cz
        edge_dist = np.minimum(hw - np.abs(P[:, 0]), hd - np.abs(P[:, 2]))
        tx = np.floor((x - (cx - hw)) / tile)
        tz = np.floor((z - (cz - hd)) / tile_d)
        checker = ((tx + tz) % 2 == 1) if tiles else np.zeros(len(P), bool)
        base = np.where(checker[:, None], TILE, TOP)
        wob = fbm(np.stack([x * 0.7, z * 0.7, np.full(len(P), seed * 0.37)], 1), seed + 3)
        base = base * (0.96 + 0.08 * wob[:, None])
        e = np.clip((0.17 - edge_dist) / 0.05, 0, 1)[:, None]
        down = (np.clip((0.92 - N[:, 1]) / 0.5, 0, 1) * 0.7)[:, None]  # the rounding down to the side
        col = base * (1 - e) + EDGE * e
        col = col * (1 - down) + LIP * down
        # baked: darker under the trees (the page works it out once)
        y = P[:, 1] + centre[1]
        occl = np.ones(len(P))
        for tx_, ty_, tz_, ts_ in TREE_FEET:
            if abs(ty_ - top) > 0.05:
                continue
            d2 = (x - tx_) ** 2 + (z - tz_) ** 2
            occl *= 1 - 0.30 * np.exp(-d2 / (0.45 * ts_) ** 2)
        return col * occl[:, None]

    def side_colour(P, N, f):
        x, y, z = P[:, 0] + cx, P[:, 1] + centre[1], P[:, 2] + cz
        around = x * 1.9 + z * 1.7
        hang = 0.13 + 0.07 * (0.5 + 0.5 * np.sin(around * 5.3)) + 0.10 * fbm(np.stack([x * 3, z * 3, np.full(len(P), seed)], 1), seed + 5)
        lip = (top - y) < hang
        soft = np.clip(((top - y) - hang) / 0.02, 0, 1)[:, None]
        wall = WALL * (0.84 + 0.16 * np.clip((y - (top - thick)) / thick, 0, 1))[:, None]
        return LIP * (1 - soft) + wall * soft * 1.0 + 0 * lip[:, None]

    # dense near the eye, sparse far off: the page chooses how finely it divides its models
    ts, ss = ((0.1, 0.06, 0.1), (0.12, 0.06, 0.12)) if fine else ((0.3, 0.3, 0.3), (0.3, 0.15, 0.3))
    top_m = rounded_box((hw, ht, hd), 0.07, top_colour, steps=ts, uv_scale=0.5, faces=[2], k=4 if fine else 2)
    side_m = rounded_box((hw, ht, hd), 0.07, side_colour, steps=ss, uv_scale=0.6, faces=[0, 1, 3, 4, 5], k=4 if fine else 2)
    top_m, side_m = moved(top_m, centre), moved(side_m, centre)
    rock = keel_mesh(cx, cz, hw, hd, top - thick, keel, seed) if keel > 0 else Mesh()
    return top_m, side_m, rock


def keel_mesh(cx, cz, hw, hd, y0, depth, seed):
    """The rock under an island: from the island's edge down to a leaning tip, with noise."""
    rings, segs = 18, 64
    m_size = min(hw, hd) * 2
    rng = np.random.default_rng(seed)
    lean = (rng.random(2) - 0.5) * 0.25 * m_size
    ang = np.linspace(0, 2 * np.pi, segs + 1)
    ca, sa = np.cos(ang), np.sin(ang)
    # a rounded rectangle as the outline
    px = np.sign(ca) * np.abs(ca) ** 0.5
    pz = np.sign(sa) * np.abs(sa) ** 0.5
    P = []
    for k in range(rings + 1):
        t = k / rings
        # wide first, then narrow: Hopp's two pieces, but smooth
        f = (1 - t) ** 1.25 * (1 - 0.18 * math.sin(t * math.pi) ** 2) * 0.96
        y = y0 + 0.03 - depth * (t ** 0.92)
        x = cx + lean[0] * t + px * hw * f
        z = cz + lean[1] * t + pz * hd * f
        P.append(np.stack([x, np.full_like(x, y), z], 1))
    P = np.concatenate(P)
    # noise outwards, more further down
    q = np.stack([P[:, 0] * 1.6, P[:, 1] * 1.6, P[:, 2] * 1.6], 1)
    n1 = fbm(q, seed + 7, 4) - 0.5
    radial = np.stack([P[:, 0] - cx, np.zeros(len(P)), P[:, 2] - cz], 1)
    rl = np.linalg.norm(radial, axis=1, keepdims=True)
    radial = radial / np.maximum(rl, 1e-6)
    tt = np.repeat(np.linspace(0, 1, rings + 1), segs + 1)
    amp = (0.10 + 0.45 * tt) * min(1.2, 0.35 * m_size)
    P = P + radial * (n1 * amp)[:, None] * (rl > 1e-6)
    P[:, 1] += (fbm(q * 0.7, seed + 9, 3) - 0.5) * 0.25 * tt
    # the tip gathers in one point
    tip = P[-(segs + 1):].mean(0)
    P[-(segs + 1):] = tip
    I = grid_indices(rings + 1, segs + 1)
    N = vertex_normals(P, I)
    # outwards: the normal points away from the middle
    out = P - np.array([cx, P[:, 1].mean(), cz])
    flip = (N * out).sum(1) < 0
    if flip.mean() > 0.5:
        N = -N
    shade = 0.92 - 0.30 * tt + 0.10 * (fbm(q * 2.0, seed + 11, 3) - 0.5)
    C = ROCK[None, :] * shade[:, None]
    C[: segs + 1] = WALL * 0.82
    UV = np.stack([np.tile(ang / (2 * np.pi) * (hw + hd) * 1.2, rings + 1), P[:, 1] * 0.6], 1)
    m = Mesh()
    m.add(P, N, UV, C, I)
    return m


def vertex_normals(P, I):
    N = np.zeros_like(P, dtype=np.float64)
    a, b, c = P[I[:, 0]], P[I[:, 1]], P[I[:, 2]]
    fn = np.cross(b - a, c - a)
    for k in range(3):
        np.add.at(N, I[:, k], fn)
    return N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)


def grass(cx, cz, w, d, top, density, seed):
    """Blades of grass and flowers on an island's top."""
    rng = np.random.default_rng(seed)
    area = w * d
    n = int(area * density)
    x = cx + (rng.random(n) - 0.5) * (w - 0.24)
    z = cz + (rng.random(n) - 0.5) * (d - 0.24)
    h = 0.03 + 0.05 * rng.random(n)
    lean = (rng.random((n, 2)) - 0.5) * 0.03
    wide = 0.010 + 0.008 * rng.random(n)
    a = rng.random(n) * np.pi
    dx, dz = np.cos(a) * wide, np.sin(a) * wide
    P = np.zeros((n, 3, 3))
    P[:, 0] = np.stack([x - dx, np.full(n, top), z - dz], 1)
    P[:, 1] = np.stack([x + dx, np.full(n, top), z + dz], 1)
    P[:, 2] = np.stack([x + lean[:, 0], top + h, z + lean[:, 1]], 1)
    t = rng.random(n)[:, None]
    tipc = BLADES[0] * (1 - t) + BLADES[1] * t
    C = np.zeros((n, 3, 3))
    C[:, 0] = C[:, 1] = tipc * 0.78
    C[:, 2] = tipc
    N = np.zeros((n, 3, 3))
    N[...] = (0, 1, 0)
    m = Mesh()
    m.add(P.reshape(-1, 3), N.reshape(-1, 3), np.zeros((n * 3, 2)), C.reshape(-1, 3), np.arange(n * 3).reshape(-1, 3))
    # flowers: four petals round a middle, flat, like Hopp's specks
    k = int(area * min(density, 160) / 70)
    fx = cx + (rng.random(k) - 0.5) * (w - 0.3)
    fz = cz + (rng.random(k) - 0.5) * (d - 0.3)
    colours = np.array([[1, 1, 1], [1.0, 0.86, 0.36], [1.0, 0.66, 0.80]], np.float32)
    pick = colours[rng.integers(0, 3, k)]
    for i in range(k):
        y = top + 0.035 + 0.025 * rng.random()
        r = 0.03
        ring = np.array([[0, 0], [r, 0], [0, r], [-r, 0], [0, -r]])
        ang = rng.random() * np.pi
        rot = np.array([[np.cos(ang), -np.sin(ang)], [np.sin(ang), np.cos(ang)]])
        ring = ring @ rot.T
        Pp = np.stack([fx[i] + ring[:, 0], np.full(5, y), fz[i] + ring[:, 1]], 1)
        Pp[1:] += np.array([0, 0.008, 0])
        Cc = np.repeat(pick[i][None], 5, 0)
        Cc[0] = np.array([1.0, 0.8, 0.3])
        m.add(Pp, np.tile([0, 1, 0], (5, 1)), np.zeros((5, 2)), Cc, [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 1]])
        # stalk
        s = np.array([[fx[i] - 0.004, top, fz[i]], [fx[i] + 0.004, top, fz[i]], [fx[i], y, fz[i]]])
        m.add(s, np.tile([0, 1, 0], (3, 1)), np.zeros((3, 2)), np.repeat(BLADES[0][None], 3, 0), [[0, 1, 2]])
    return m


# ---------------------------------------------------------------- trees, figure, coins, flags

def tree_models(size, bloom, seed):
    """Trunk and crown in the tree's own place (its foot at the origin)."""
    s = size
    trunk = lathe([(0.0, 0.0), (0.085 * s, 0.0), (0.075 * s, 0.3 * s), (0.06 * s, 0.62 * s), (0.0, 0.62 * s)], 12, BARK, uv_v=2.0)
    dark, light = BLOOM if bloom else LEAF
    crown = Mesh()
    tiers = [(0.36, 0.80, 0.54), (0.72, 1.16, 0.42), (1.08, 1.55, 0.28)]
    rng = np.random.default_rng(seed)
    for n, (y0, y1, hw) in enumerate(tiers):
        def colour(P, N, f, n=n, y0=y0, y1=y1):
            up = np.clip(0.5 + 0.5 * N[:, 1], 0, 1)[:, None]
            t = np.clip((n + up[:, 0]) / 3.0, 0, 1)[:, None]
            c = dark * (1 - t) + light * t
            under = np.clip(-N[:, 1], 0, 1)[:, None]
            return c * (1 - 0.35 * under)
        half = (hw * s, (y1 - y0) * s / 2, hw * s)
        part = rounded_box(half, min(half) * 0.62, colour, steps=(0.09 * s, 0.09 * s, 0.09 * s), uv_scale=1.6, k=4)
        yaw = rng.random() * 0.5
        R = np.array([[math.cos(yaw), 0, math.sin(yaw)], [0, 1, 0], [-math.sin(yaw), 0, math.cos(yaw)]], np.float32)
        out = Mesh()
        for P, N, UV, C, I in part.parts:
            out.parts.append(((P @ R.T) + np.array([0, (y0 + y1) / 2 * s, 0], np.float32), N @ R.T, UV, C, I))
        out.n = part.n
        crown.extend(out)
    return trunk, crown


def robot(pos):
    """Hopp's figure standing, with the parts of actors.rs, as rounded boxes."""
    parts = {}

    def box(name, centre, half, colour, r=0.035):
        m = rounded_box(half, r, lambda P, N, f: np.repeat(colour[None], len(P), 0), steps=(0.04, 0.04, 0.04), k=4)
        parts[name] = moved(m, np.asarray(pos) + np.asarray(centre))

    tall = 1.0
    body_y = 0.14 + 0.19 * tall
    box("foot_l", [-0.13, 0.07, 0], [0.085, 0.07, 0.13], FOOT, 0.04)
    box("foot_r", [0.13, 0.07, 0], [0.085, 0.07, 0.13], FOOT, 0.04)
    box("body", [0, body_y, 0], [0.24, 0.19, 0.2], BODY, 0.05)
    box("belt", [0, body_y - 0.02, 0], [0.247, 0.03, 0.207], BELT, 0.02)
    box("pack", [0, 0.14 + 0.22, -0.26], [0.15, 0.13, 0.06], PACK, 0.035)
    box("arm_l", [-0.295, body_y + 0.02, 0], [0.05, 0.12, 0.06], BODY, 0.04)
    box("arm_r", [0.295, body_y + 0.02, 0], [0.05, 0.12, 0.06], BODY, 0.04)
    head_y = 0.14 + 0.38 * tall + 0.18
    box("head", [0, head_y, 0], [0.21, 0.18, 0.2], HEAD, 0.06)
    box("visor", [0, head_y + 0.02, 0.17], [0.16, 0.09, 0.04], DARK, 0.03)
    glow = {}
    for side, name in ((-1, "eye_l"), (1, "eye_r")):
        m = rounded_box([0.032, 0.05, 0.01], 0.008, lambda P, N, f: np.repeat(EYE_LIT[None], len(P), 0), k=2)
        glow[name] = moved(m, np.asarray(pos) + np.array([side * 0.08, head_y + 0.025, 0.21]))
    lamp = rounded_box([0.045, 0.045, 0.008], 0.01, lambda P, N, f: np.repeat(GOLD_LIGHT[None], len(P), 0), k=2)
    glow["lamp"] = moved(lamp, np.asarray(pos) + np.array([0, 0.39, -0.325]))
    # the antenna: a thin tube and a knob that glows
    top = head_y + 0.18
    stick = lathe([(0.0, 0.0), (0.012, 0.0), (0.012, 0.2), (0.0, 0.2)], 8, DARK)
    # lean the tube back: from (0, top, 0) to (0, top+0.2, -0.05)
    a = math.atan2(-0.05, 0.2)
    R = np.array([[1, 0, 0], [0, math.cos(a), -math.sin(a)], [0, math.sin(a), math.cos(a)]], np.float32)
    s2 = Mesh()
    for P, N, UV, C, I in stick.parts:
        s2.parts.append(((P @ R.T) + np.asarray(pos, np.float32) + np.array([0, top, 0], np.float32), N @ R.T, UV, C, I))
    s2.n = stick.n
    parts["antenna"] = s2
    knob = sphere(0.05, 2, GOLD)
    glow["knob"] = moved(knob, np.asarray(pos) + np.array([0, top + 0.2, -0.05]))
    return parts, glow


def coin(at, angle):
    prof = [(0.0, 0.028), (0.16, 0.028), (0.18, 0.04), (0.245, 0.04), (0.27, 0.0), (0.245, -0.04), (0.18, -0.04), (0.16, -0.028), (0.0, -0.028)]

    def colour(P, N):
        r = np.hypot(P[:, 0], P[:, 1])
        return np.where((r > 0.17)[:, None], GOLD_RIM[None], GOLD[None]) * 1.0
    m = lathe(prof, 40, colour, axis="z")
    R = np.array([[math.cos(angle), 0, math.sin(angle)], [0, 1, 0], [-math.sin(angle), 0, math.cos(angle)]], np.float32)
    out = Mesh()
    for P, N, UV, C, I in m.parts:
        out.parts.append(((P @ R.T) + np.asarray(at, np.float32), N @ R.T, UV, C, I))
    out.n = m.n
    return out


def flag(foot, on, clock):
    pole = lathe([(0.0, 0.0), (0.03, 0.0), (0.03, 1.3), (0.0, 1.3)], 10, POLE)
    ball = moved(sphere(0.05, 1, POLE), (0, 1.32, 0))
    pole.extend(ball)
    pole = moved(pole, foot)
    # the cloth: a waving mesh, with two sides
    nu, nv = 16, 8
    u = np.linspace(0, 1, nu)
    v = np.linspace(0, 1, nv)
    U, V = np.meshgrid(u, v, indexing="ij")
    X = 0.03 + U * 0.6
    Y = 1.28 - V * 0.36
    Z = 0.06 * U * np.sin(U * 6.0 - clock * 0.004)
    P = np.stack([X, Y, Z], -1).reshape(-1, 3)
    I = grid_indices(nu, nv)
    N = vertex_normals(P, I)
    if N[:, 2].mean() < 0:
        N = -N
    colour = FLAG_ON if on else FLAG_OFF
    C = np.repeat(colour[None], len(P), 0)
    cloth = Mesh()
    cloth.add(P + np.array([0, 0, 0.003]), N, np.zeros((len(P), 2)), C, I)
    cloth.add(P - np.array([0, 0, 0.003]), -N, np.zeros((len(P), 2)), C, I[:, ::-1])
    return pole, moved(cloth, foot)


def mover(mn, mx):
    """The moving platform of scene.rs: steel, an orange rim, the top with arrows,
    the nozzle under it and the flame."""
    cx, cz = (mn[0] + mx[0]) / 2, (mn[2] + mx[2]) / 2
    w, d = mx[0] - mn[0], mx[2] - mn[2]
    y = mx[1]
    m = min(w, d)
    one = lambda c: (lambda P, N, f: np.repeat(c[None], len(P), 0))
    steel = moved(rounded_box((w / 2, (y - 0.2 - mn[1]) / 2, d / 2), 0.05, one(STEEL), steps=(0.2, 0.2, 0.2)), (cx, (mn[1] + y - 0.2) / 2, cz))
    rim = moved(rounded_box((w / 2 + 0.01, 0.1, d / 2 + 0.01), 0.05, one(MOVER_RIM), steps=(0.2, 0.1, 0.2), faces=[0, 1, 3, 4, 5]), (cx, y - 0.1, cz))
    topm = moved(rounded_box((w / 2 + 0.01, 0.1, d / 2 + 0.01), 0.05, one(np.array([1, 1, 1], np.float32)), steps=(0.1, 0.1, 0.1), faces=[2], uv_scale=1.0), (cx, y - 0.1, cz))
    # the image covers the top exactly once
    for i, (P, N, UV, C, I) in enumerate(topm.parts):
        UV = np.stack([(P[:, 0] - (cx - w / 2)) / w, (P[:, 2] - (cz - d / 2)) / d], 1).astype(np.float32)
        topm.parts[i] = (P, N, UV, C, I)
    foot = mn[1] - 0.35
    nozzle = lathe([(0.0, 0.0), (0.4 * m / 2 + 0.1, 0.0), (0.3 * m, 0.35), (0.0, 0.35)], 16, STEEL * 0.85)
    nozzle = moved(nozzle, (cx, foot, cz))
    flame = lathe([(0.0, 0.0), (0.05, -0.55), (0.2, -0.12), (0.24, 0.0)], 16, FLAME)
    flame = moved(flame, (cx, foot, cz))
    steel.extend(rim)
    steel.extend(nozzle)
    return steel, topm, flame


def spring(mn, mx):
    cx, cz = (mn[0] + mx[0]) / 2, (mn[2] + mx[2]) / 2
    w = mx[0] - mn[0]
    one = lambda c: (lambda P, N, f: np.repeat(c[None], len(P), 0))
    base = moved(rounded_box((w / 2, 0.15, w / 2), 0.08, one(SPRING_BASE), steps=(0.1, 0.1, 0.1)), (cx, mn[1] + 0.15, cz))
    coil = lathe([(0.0, 0.0), (0.3, 0.0)] + [(0.3 + 0.05 * math.sin(i * math.pi / 2), 0.05 * i) for i in range(1, 9)] + [(0.0, 0.4)], 24, SPRING_COIL)
    coil = moved(coil, (cx, mn[1] + 0.3, cz))
    pad = moved(rounded_box((w / 2 - 0.1, 0.06, w / 2 - 0.1), 0.05, one(SPRING_TOP), steps=(0.1, 0.06, 0.1)), (cx, mx[1] - 0.06, cz))
    base.extend(coil)
    base.extend(pad)
    return base


def beacon(slab, clock):
    mn, mx = slab["min"], slab["max"]
    cx, cz = (mn[0] + mx[0]) / 2, (mn[2] + mx[2]) / 2
    y = mx[1]
    one = lambda c: (lambda P, N, f: np.repeat(c[None], len(P), 0))
    steps = moved(rounded_box((0.48, 0.12, 0.48), 0.04, one(PEDESTAL), steps=(0.2, 0.1, 0.2)), (cx, y + 0.12, cz))
    steps.extend(moved(rounded_box((0.34, 0.12, 0.34), 0.04, one(PEDESTAL * 1.1), steps=(0.2, 0.1, 0.2)), (cx, y + 0.36, cz)))
    gem = lathe([(0.0, 0.5), (0.3, 0.0), (0.0, -0.5)], 8, GOLD)
    a = clock * 0.002
    R = np.array([[math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]], np.float32)
    g = Mesh()
    for P, N, UV, C, I in gem.parts:
        g.parts.append(((P @ R.T) + np.array([cx, y + 1.4, cz], np.float32), N @ R.T, UV, C, I))
    g.n = gem.n
    return steps, g


def cloud(at, size, seed, sub=2):
    rng = np.random.default_rng(seed & 0xFFFFFFFF)
    s = size
    m = Mesh()
    n = 6 + int(rng.integers(0, 4))
    for i in range(n):
        off = np.array([(rng.random() - 0.5) * 0.9 * s, rng.random() * 0.10 * s, (rng.random() - 0.5) * 0.35 * s])
        if i == 0:
            off = np.array([0.0, 0.08 * s, 0.0])
        r = (0.13 + 0.12 * rng.random()) * s
        if i == 0:
            r = 0.24 * s

        def colour(P, N):
            t = np.clip(0.5 + 0.5 * N[:, 1], 0, 1)[:, None]
            return CLOUD_SHADE[None] * (1 - t) + CLOUD[None] * t
        b = sphere(r, sub, colour, squash=(1.0, 0.62, 0.8))
        for P, N, UV, C, I in b.parts:
            P = P + off
            P[:, 1] = np.maximum(P[:, 1], 0.0)  # flat underside
            m.parts.append((P.astype(np.float32), N, UV, C, I + m.n))
        m.n += b.n
    return moved(m, at)


def sea(eye):
    """The sea: a mesh round the eye, dense near and sparse far off, with waves in its
    vertices. The colour towards the haze far off is in the vertices, as Hopp does with its bands."""
    K, S = 130, 256
    r = 700.0 * (np.linspace(0, 1, K + 1) ** 2.4)
    a = np.linspace(0, 2 * np.pi, S + 1)
    R, A = np.meshgrid(r, a, indexing="ij")
    X = eye[0] + R * np.cos(A)
    Z = eye[2] + R * np.sin(A)
    waves = [(0.06, 0.9, 0.3, 1.0), (0.04, 1.7, -0.8, 2.1), (0.025, 3.1, 1.9, 0.4)]
    Y = np.full_like(X, SEA_Y)
    dX = np.zeros_like(X)
    dZ = np.zeros_like(X)
    fade = np.clip(1 - R / 120.0, 0, 1)
    for amp, k, ax, ph in waves:
        dirx, dirz = math.cos(ax), math.sin(ax)
        arg = k * (X * dirx + Z * dirz) + ph
        Y += amp * fade * np.sin(arg)
        dX += amp * fade * k * dirx * np.cos(arg)
        dZ += amp * fade * k * dirz * np.cos(arg)
    N = np.stack([-dX, np.ones_like(X), -dZ], -1)
    N /= np.linalg.norm(N, axis=-1, keepdims=True)
    t = np.clip(R / 400.0, 0, 1)
    t = t * (2 - t)
    C = (SEA * 0.8)[None, None] * (1 - t[..., None]) + SEA_FAR[None, None] * t[..., None]
    P = np.stack([X, Y, Z], -1).reshape(-1, 3)
    m = Mesh()
    m.add(P, N.reshape(-1, 3), np.stack([X, Z], -1).reshape(-1, 2) * 0.1, C.reshape(-1, 3), grid_indices(K + 1, S + 1))
    return m


# ---------------------------------------------------------------- the frame

def sky_dome(eye, fog_most):
    """The sky: a large unlit dome round the eye, with Hopp's gradient. The fog (rule 9)
    lays `fog_most` of haze over it, so the colour is worked out to come out as Hopp's."""
    high, low = rgb((0x74, 0xC4, 0xFF)), rgb((0xDD, 0xF2, 0xFF))
    m = sphere(850.0, 3, lambda P, N: np.zeros((len(P), 3), np.float32))
    for i, (P, N, UV, C, I) in enumerate(m.parts):
        up = np.clip(P[:, 1] / 850.0, 0, 1) ** 0.6
        want = low[None] * (1 - up[:, None]) + high[None] * up[:, None]
        C = np.clip((want - fog_most * HAZE[None]) / (1 - fog_most), 0, 1).astype(np.float32)
        m.parts[i] = (P + np.asarray(eye, np.float32), -N, UV, C, I)
    return m


def build(world_path, view="hopp"):
    if view not in ("hopp", "near"):
        raise ValueError(f"unknown view {view!r}: hopp or near")
    w = json.load(open(world_path))
    clock = w["clock"]
    tex = textures()
    draws = []  # (name, mesh, 3 x 4 matrix, material)
    I34 = np.array([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]], np.float32)

    def draw(name, mesh, mat, matrix=I34):
        # Rule 1: at most 65 536 vertices a model; a larger one is split.
        chunk, k, offset = Mesh(), 0, 0
        for part in mesh.parts:
            P, N, UV, C, I = part
            I = I - offset
            offset += len(P)
            assert len(P) <= 65536 and I.min() >= 0 and I.max() < len(P), name
            if chunk.n + len(P) > 65536:
                draws.append((f"{name} ({k + 1})", chunk, matrix, mat))
                chunk, k = Mesh(), k + 1
            local = Mesh()
            local.add(P, N, UV, C, I)
            chunk.extend(local)
        if chunk.n:
            draws.append((f"{name} ({k + 1})" if k else name, chunk, matrix, mat))

    TREE_FEET.clear()
    TREE_FEET.extend((t["at"][0], t["at"][1], t["at"][2], t["size"]) for t in w["trees"])
    tops, sides, rocks, blades = Mesh(), Mesh(), Mesh(), Mesh()
    for i, s in enumerate(w["slabs"]):
        mn, mx = s["min"], s["max"]
        cx, cz = (mn[0] + mx[0]) / 2, (mn[2] + mx[2]) / 2
        wd, dp = mx[0] - mn[0], mx[2] - mn[2]
        if s["kind"] in ("ground", "goal"):
            t, sd, rk = island(cx, cz, wd, dp, mx[1], mx[1] - mn[1], s["keel"], 100 + i)
            tops.extend(t)
            sides.extend(sd)
            rocks.extend(rk)
            blades.extend(grass(cx, cz, wd, dp, mx[1], 500 if i == 0 else 160, 200 + i))
        elif s["kind"] == "mover":
            body, topm, flame = mover(mn, mx)
            draw(f"platform {i}", body, dict(gloss=0.35))
            draw(f"platform {i} top", topm, dict(texture="arrows", gloss=0.2))
            draw(f"flame {i}", flame, dict(unlit=True, shadow=False))
        elif s["kind"] == "spring":
            draw(f"spring {i}", spring(mn, mx), dict(gloss=0.4))
    for n, isle in enumerate(w["isles"]):
        keel = keel_depth(isle["w"], isle["d"])
        t, sd, rk = island(isle["x"], isle["z"], isle["w"], isle["d"], isle["top"], ISLE_THICK, keel, 300 + n, fine=isle["near"])
        tops.extend(t)
        sides.extend(sd)
        rocks.extend(rk)
        if isle["near"]:
            blades.extend(grass(isle["x"], isle["z"], isle["w"], isle["d"], isle["top"], 45, 400 + n))
    draw("island tops", tops, dict(texture="grass", gloss=0.04))
    draw("island sides", sides, dict(texture="rock", gloss=0.08))
    draw("rocks", rocks, dict(texture="rock", gloss=0.1))
    draw("grass and flowers", blades, dict(gloss=0.0))

    for n, t in enumerate(w["trees"]):
        trunk, crown = tree_models(t["size"], t["bloom"], 500 + n)
        at = t["at"]
        M = np.array([[1, 0, 0, at[0]], [0, 1, 0, at[1]], [0, 0, 1, at[2]]], np.float32)
        draw(f"tree {n} trunk", trunk, dict(texture="bark", gloss=0.05), M)
        draw(f"tree {n} crown", crown, dict(texture="leaves", gloss=0.12), M)

    # The figure is uploaded once in its own place and posed with a matrix a part,
    # as it would move when it runs.
    parts, glow = robot([0.0, 0.0, 0.0])
    pos = w["figure"]["pos"]
    turn = math.pi if view == "near" else 0.0  # the close view: the figure has turned to the eye
    Mr = np.array([[math.cos(turn), 0, math.sin(turn), pos[0]], [0, 1, 0, pos[1]], [-math.sin(turn), 0, math.cos(turn), pos[2]]], np.float32)
    gloss = dict(head=0.45, visor=0.9, body=0.5, belt=0.3, pack=0.4, arm_l=0.5, arm_r=0.5, foot_l=0.3, foot_r=0.3, antenna=0.4)
    for name, m in parts.items():
        draw(f"figure: {name}", m, dict(gloss=gloss.get(name, 0.3)), Mr)
    for name, m in glow.items():
        draw(f"figure: {name}", m, dict(unlit=True), Mr)

    for n, c in enumerate(w["coins"]):
        draw(f"coin {n}", coin(c, 0.45 * math.sin(n * 1.7)), dict(gloss=0.85, tint=(1.25, 1.25, 1.25)))

    for i, s in enumerate(w["slabs"]):
        if s["check"]:
            mn, mx = s["min"], s["max"]
            foot = [mn[0] + 0.5, mx[1], mx[2] - 0.5]
            pole, cloth = flag(foot, i == 0, clock)
            draw(f"flag {i} pole", pole, dict(gloss=0.3))
            draw(f"flag {i} cloth", cloth, dict(gloss=0.1))

    g = w["slabs"][w["goal"]]
    steps, gem = beacon(g, clock)
    draw("beacon", steps, dict(gloss=0.2))
    draw("beacon gem", gem, dict(gloss=0.9))

    clouds = Mesh()
    for c in w["clouds"]:
        dz = c["at"][2] - w["eye"][2]
        clouds.extend(cloud(c["at"], c["size"], c["seed"], 2 if dz < 45 else 1))
    draw("clouds", clouds, dict(gloss=0.0, receive=False))
    draw("sea", sea(w["eye"]), dict(gloss=0.55, shadow=False, receive=False))
    draw("sky", sky_dome(w["eye"], 0.62), dict(unlit=True, shadow=False))

    eye, tilt, yaw = w["eye"], w["tilt"], 0.0
    if view == "near":
        eye, tilt, yaw = [0.8, 1.15, -3.7], [0.208, 0.978], -0.288
    frame = dict(
        size=w["size"], eye=eye, focal=w["focal"], centre=w["centre"], tilt=tilt, yaw=yaw,
        sun_dir=[-0.45, 1.0, -0.55], sun=[0.72, 0.69, 0.62],
        sky=[0.52, 0.56, 0.62], ground=[0.40, 0.44, 0.54],
        fog=dict(colour=HAZE.tolist(), start=14.0, full=66.0, most=0.62),
        shadow_area=dict(centre=[0.0, 0.0, 12.0], radius=26.0),
        clear=HAZE.tolist(),
        figure=list(w["figure"]["pos"]),
    )
    return frame, draws, tex
