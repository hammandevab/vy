"""Shapes as distance fields, and models made of them.

make_figures.py sculpts Arena's figures with this: each part of a body
is a field over space, below zero inside and above outside, made of
round shapes blended into each other, and each point of it says what it
is (skin, cloth, leather) by a number, its stuff. Here the field is
turned into a model:

    mesh(field, lo, hi, cell)   a fine grid's surface (surface nets),
                                every corner put on the field's zero
    reduce(...)                 fewer triangles where the surface is flat
                                (quadric error), no stuff's edge moved
    finish(...)                 corners on the surface again, their
                                normals the field's, the stuff and the
                                light a hollow lets in at each

All of it in numpy, on float32 points shaped (n, 3).
"""

import heapq
import math

import numpy as np

F = np.float32


# ---- shapes ------------------------------------------------------------------

def v3(x):
    return np.asarray(x, dtype=F)


def length(p):
    return np.sqrt(np.einsum('ij,ij->i', p, p))


def sphere(p, c, r):
    return length(p - v3(c)) - F(r)


def ellipsoid(p, c, r):
    """Near enough a distance near the surface (Inigo Quilez's bound)."""
    q = (p - v3(c)) / v3(r)
    k0 = length(q)
    k1 = length(q / v3(r))
    return k0 * (k0 - 1.0) / np.maximum(k1, 1e-9)


def cone(p, a, b, ra, rb):
    """A round cone: two balls of radius `ra` at `a` and `rb` at `b`
    and what lies between them, its sides straight."""
    a, b = v3(a), v3(b)
    ba = b - a
    l2 = float(ba @ ba)
    rr = ra - rb
    a2 = l2 - rr * rr
    il2 = 1.0 / l2
    pa = p - a
    y = pa @ ba
    z = y - l2
    xv = pa * l2 - np.outer(y, ba)
    x2 = np.einsum('ij,ij->i', xv, xv)
    y2 = y * y * l2
    z2 = z * z * l2
    k = math.copysign(1.0, rr) * rr * rr * x2
    out = (np.sqrt(x2 * a2 * il2) + y * rr) * il2 - ra
    s1 = np.sign(z) * a2 * z2 > k
    out = np.where(s1, np.sqrt(x2 + z2) * il2 - rb, out)
    s2 = np.sign(y) * a2 * y2 < k
    out = np.where(s2, np.sqrt(x2 + y2) * il2 - ra, out)
    return out.astype(F)


def capsule(p, a, b, r):
    return cone(p, a, b, r, r)


def chain(p, pts, radii):
    """Round cones along a path, one after another."""
    d = None
    for i in range(len(pts) - 1):
        e = cone(p, pts[i], pts[i + 1], radii[i], radii[i + 1])
        d = e if d is None else np.minimum(d, e)
    return d


def rot(rx=0.0, ry=0.0, rz=0.0):
    """A turn about x, then y, then z, in radians."""
    cx, sx = math.cos(rx), math.sin(rx)
    cy, sy = math.cos(ry), math.sin(ry)
    cz, sz = math.cos(rz), math.sin(rz)
    X = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    Y = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    Z = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    return (Z @ Y @ X).astype(F)


def local(p, c, turn=None):
    """`p` in the frame of a thing at `c`, turned by `turn` (rot)."""
    q = p - v3(c)
    if turn is not None:
        q = q @ turn  # the inverse of the turn, as rows
    return q


def box(p, c, half, r=0.0, turn=None):
    """A box about `c`, `half` its half-sizes, its edges rounded by `r`."""
    q = np.abs(local(p, c, turn)) - (v3(half) - F(r))
    out = length(np.maximum(q, 0.0)) + np.minimum(np.max(q, axis=1), 0.0)
    return out - F(r)


def cylinder(p, c, axis, r, h, round_=0.0):
    """A cylinder about `c` along `axis` (unit), radius `r`, half-height
    `h`, its rims rounded by `round_`."""
    axis = v3(axis)
    q = p - v3(c)
    y = q @ axis
    x = length(q - np.outer(y, axis))
    dx = x - (r - round_)
    dy = np.abs(y) - (h - round_)
    out = np.minimum(np.maximum(dx, dy), 0.0) + np.sqrt(
        np.maximum(dx, 0.0) ** 2 + np.maximum(dy, 0.0) ** 2
    )
    return out - F(round_)


def torus(p, c, axis_turn, R, r):
    q = local(p, c, axis_turn)
    a = np.sqrt(q[:, 0] ** 2 + q[:, 2] ** 2) - R
    return np.sqrt(a * a + q[:, 1] ** 2) - r


def slab(p, n, at, half):
    """Points within `half` of the plane through `at` across `n`."""
    return np.abs((p - v3(at)) @ v3(n)) - F(half)


def plane(p, n, at):
    """Above the plane through `at` with normal `n` is outside."""
    return (p - v3(at)) @ v3(n)


# ---- blends --------------------------------------------------------------------

def smin(a, b, k):
    if k <= 0:
        return np.minimum(a, b)
    h = np.maximum(k - np.abs(a - b), 0.0) / k
    return np.minimum(a, b) - h * h * k * 0.25


def smax(a, b, k):
    return -smin(-a, -b, k)


class Field:
    """A distance and a stuff at each of a set of points."""

    def __init__(self, p, d=None, stuff=0):
        self.p = p
        n = len(p)
        self.d = np.full(n, 1e3, F) if d is None else d.astype(F)
        self.m = np.full(n, stuff, np.int16)

    def add(self, d, stuff, k=0.0):
        """Blend in a shape; its stuff where it is the nearer."""
        win = d < self.d
        self.d = smin(self.d, d, k)
        self.m = np.where(win, stuff, self.m)
        return self

    def cut(self, d, k=0.0, stuff=None):
        """Take a shape away; where its wall is the surface, `stuff`."""
        nd = smax(self.d, -d, k)
        if stuff is not None:
            self.m = np.where(-d > self.d, stuff, self.m)
        self.d = nd
        return self

    def shell(self, d_base, d_region, thick, stuff, k=0.002, lift=0.0):
        """A layer `thick` deep over the surface `d_base` (a strap, a
        band, a patch), where `d_region` is below zero: worn on what is
        there, rounded at its edges by `k`."""
        # From a little inside the surface it is worn on, so that nothing
        # of what is under it shows between them.
        inset = 0.005
        layer = np.abs(d_base - lift - (thick - inset) * 0.5) - (thick + inset) * 0.5
        d = smax(layer, d_region, k)
        return self.add(d, stuff, k * 0.5)

    def paint(self, mask, stuff):
        self.m = np.where(mask, stuff, self.m)
        return self

    def bump(self, amount):
        self.d = self.d - amount.astype(F)
        return self


# ---- noise -----------------------------------------------------------------------

def _hash(ix, iy, iz, seed):
    h = (ix * 374761393 + iy * 668265263 + iz * 2147483647 + seed * 144269504) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    h = h ^ (h >> 16)
    return (h & 0xFFFF).astype(F) / F(65535.0)


def noise(p, scale, seed=0):
    """Value noise in 0 to 1, about `scale` metres to a wave."""
    q = p / F(scale)
    i = np.floor(q).astype(np.int64)
    f = q - i
    f = f * f * (3.0 - 2.0 * f)
    out = np.zeros(len(p), F)
    for dx in (0, 1):
        wx = f[:, 0] if dx else 1.0 - f[:, 0]
        for dy in (0, 1):
            wy = f[:, 1] if dy else 1.0 - f[:, 1]
            for dz in (0, 1):
                wz = f[:, 2] if dz else 1.0 - f[:, 2]
                h = _hash(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz, seed)
                out += wx * wy * wz * h
    return out


def fbm(p, scale, octaves=3, seed=0):
    out = np.zeros(len(p), F)
    amp, tot = 1.0, 0.0
    for o in range(octaves):
        out += F(amp) * noise(p, scale / (2 ** o), seed + 17 * o)
        tot += amp
        amp *= 0.5
    return out / F(tot)


# ---- the surface -------------------------------------------------------------------

def grad(field, p, eps):
    e = F(eps)
    ds = []
    for k in range(3):
        o = np.zeros(3, F)
        o[k] = e
        ds.append(field(p + o).d - field(p - o).d)
    g = np.stack(ds, axis=1) / (2 * e)
    return g


def project(field, p, eps, steps=4):
    """Points moved onto the field's zero along its gradient."""
    for _ in range(steps):
        d = field(p).d
        g = grad(field, p, eps)
        g2 = np.maximum(np.einsum('ij,ij->i', g, g), 1e-12)
        p = p - (d / g2)[:, None] * g
    return p.astype(F)


def mesh(field, lo, hi, cell):
    """The surface of `field` in the box `lo`–`hi` on a grid of `cell`
    metres: one corner in each cell it passes through, at the mean of
    where it crosses the cell's edges, and a quad across each edge of the
    grid it crosses (surface nets). Returns positions and triangles."""
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    n = np.ceil((hi - lo) / cell).astype(int) + 1
    axes = [lo[k] + cell * np.arange(n[k]) for k in range(3)]
    gx, gy, gz = np.meshgrid(*axes, indexing='ij')
    pts = np.stack([gx.ravel(), gy.ravel(), gz.ravel()], axis=1).astype(F)
    d = np.empty(len(pts), F)
    step = 1 << 19
    for s in range(0, len(pts), step):
        d[s:s + step] = field(pts[s:s + step]).d
    D = d.reshape(n)
    inside = D < 0
    nx, ny, nz = n
    # The cells the surface passes through.
    corners = [(a, b, c) for a in (0, 1) for b in (0, 1) for c in (0, 1)]
    cnt = np.zeros((nx - 1, ny - 1, nz - 1), np.int8)
    for a, b, c in corners:
        cnt += inside[a:nx - 1 + a, b:ny - 1 + b, c:nz - 1 + c]
    active = (cnt > 0) & (cnt < 8)
    idx = -np.ones(active.shape, np.int64)
    cells = np.argwhere(active)
    idx[active] = np.arange(len(cells))
    # Each cell's corner: the mean of the crossings on its twelve edges.
    acc = np.zeros((len(cells), 3), float)
    num = np.zeros(len(cells), float)
    edges = []
    for a, b, c in corners:
        for k in range(3):
            o = [a, b, c]
            if o[k] == 1:
                continue
            o2 = list(o)
            o2[k] = 1
            edges.append((tuple(o), tuple(o2)))
    ci, cj, ck = cells[:, 0], cells[:, 1], cells[:, 2]
    for o1, o2 in edges:
        d1 = D[ci + o1[0], cj + o1[1], ck + o1[2]]
        d2 = D[ci + o2[0], cj + o2[1], ck + o2[2]]
        cross = (d1 < 0) != (d2 < 0)
        t = np.where(cross, d1 / np.where(cross, d1 - d2, 1.0), 0.0)
        p1 = np.stack([ci + o1[0], cj + o1[1], ck + o1[2]], 1).astype(float)
        p2 = np.stack([ci + o2[0], cj + o2[1], ck + o2[2]], 1).astype(float)
        p = p1 + (p2 - p1) * t[:, None]
        acc += p * cross[:, None]
        num += cross
    verts = lo + cell * (acc / np.maximum(num, 1)[:, None])
    # A quad about each edge of the grid the surface crosses.
    quads = []
    for k in range(3):
        a1, a2 = [(1, 2), (2, 0), (0, 1)][k]
        sl0 = [slice(None)] * 3
        sl1 = [slice(None)] * 3
        sl0[k] = slice(0, n[k] - 1)
        sl1[k] = slice(1, n[k])
        e0 = inside[tuple(sl0)]
        e1 = inside[tuple(sl1)]
        cr = e0 != e1
        # The edge's other two indices must have cells on both sides.
        lim = [slice(None)] * 3
        lim[a1] = slice(1, n[a1] - 1)
        lim[a2] = slice(1, n[a2] - 1)
        crl = np.zeros_like(cr)
        crl[tuple(lim)] = cr[tuple(lim)]
        es = np.argwhere(crl)
        flip = e0[tuple(es.T)]
        def cell_at(da, db):
            c = es.copy()
            c[:, a1] -= da
            c[:, a2] -= db
            return idx[c[:, 0], c[:, 1], c[:, 2]]
        q = np.stack([cell_at(1, 1), cell_at(0, 1), cell_at(0, 0), cell_at(1, 0)], 1)
        q[flip] = q[flip][:, ::-1]
        quads.append(q)
    quads = np.concatenate(quads)
    quads = quads[(quads >= 0).all(1)]
    # Each quad as two triangles, across its shorter diagonal.
    a, b, c, e = quads.T
    l1 = np.sum((verts[a] - verts[c]) ** 2, 1)
    l2 = np.sum((verts[b] - verts[e]) ** 2, 1)
    s = l1 <= l2
    t1 = np.where(s[:, None], np.stack([a, b, c], 1), np.stack([a, b, e], 1))
    t2 = np.where(s[:, None], np.stack([a, c, e], 1), np.stack([b, c, e], 1))
    tris = np.concatenate([t1, t2])
    return verts.astype(F), tris.astype(np.int64)


# ---- fewer triangles ------------------------------------------------------------------

def _plane_q(a, b, c):
    n = np.cross(b - a, c - a)
    area = np.linalg.norm(n, axis=1)
    n = n / np.maximum(area, 1e-20)[:, None]
    dd = -np.einsum('ij,ij->i', n, a)
    pl = np.concatenate([n, dd[:, None]], 1)
    return np.einsum('ni,nj->nij', pl, pl) * area[:, None, None]


def reduce(V, T, stuff, target, tol, keep_edges=True):
    """Collapses edges, the cheapest first by the quadric error of the
    planes about them (Garland and Heckbert) over the area they stand for,
    until `target` triangles are left or the cheapest would move the
    surface more than about `tol` metres. An edge between two stuffs is
    kept as it lies: a corner on it goes only along it, and a corner of
    one stuff never into another's."""
    V = [tuple(map(float, v)) for v in V]
    nV = len(V)
    Tl = [list(map(int, t)) for t in T]
    alive_t = [True] * len(Tl)
    Q = np.zeros((nV, 4, 4))
    Va = np.asarray(V)
    Ta = np.asarray(Tl)
    q = _plane_q(Va[Ta[:, 0]], Va[Ta[:, 1]], Va[Ta[:, 2]])
    for k in range(3):
        np.add.at(Q, Ta[:, k], q)
    Q = [Q[i] for i in range(nV)]
    # The area each corner stands for, a third of each triangle about it.
    tri_area = 0.5 * np.linalg.norm(np.cross(Va[Ta[:, 1]] - Va[Ta[:, 0]], Va[Ta[:, 2]] - Va[Ta[:, 0]]), axis=1)
    area = np.zeros(nV)
    for k in range(3):
        np.add.at(area, Ta[:, k], tri_area / 3.0)
    area = [float(x) for x in area]
    tol2 = float(tol) ** 2
    vt = [set() for _ in range(nV)]
    for i, t in enumerate(Tl):
        for v in t:
            vt[v].add(i)
    stuff = list(map(int, stuff))

    def neighbours(v):
        s = set()
        for t in vt[v]:
            s.update(Tl[t])
        s.discard(v)
        return s

    border = [False] * nV
    if keep_edges:
        for v in range(nV):
            for u in neighbours(v):
                if stuff[u] != stuff[v]:
                    border[v] = True
                    break

    # An extra cost for moving a border corner off the border.
    def plan(a, b):
        if stuff[a] != stuff[b]:
            return None
        Qs = Q[a] + Q[b]
        options = []
        if border[a] and not border[b]:
            options = [V[a]]
        elif border[b] and not border[a]:
            options = [V[b]]
        elif border[a] and border[b]:
            options = [V[a], V[b]]
        else:
            A = Qs[:3, :3]
            try:
                if abs(np.linalg.det(A)) > 1e-12:
                    x = np.linalg.solve(A, -Qs[:3, 3])
                    options.append(tuple(x))
            except np.linalg.LinAlgError:
                pass
            options += [V[a], V[b], tuple((np.asarray(V[a]) + V[b]) * 0.5)]
        best, bc = None, None
        for o in options:
            h = np.array([o[0], o[1], o[2], 1.0])
            c = float(h @ Qs @ h)
            if bc is None or c < bc:
                best, bc = o, c
        # The error over the area: how far, squared, the surface moves on
        # the mean where the two corners were.
        return bc / max(area[a] + area[b], 1e-12), best

    ver = [0] * nV
    alive_v = [True] * nV
    heap = []

    def push(a, b):
        if a > b:
            a, b = b, a
        r = plan(a, b)
        if r is None:
            return
        heapq.heappush(heap, (r[0], a, b, ver[a], ver[b], r[1]))

    def fill():
        heap.clear()
        seen = set()
        for t in range(len(Tl)):
            if not alive_t[t]:
                continue
            tri = Tl[t]
            for i in range(3):
                a, b = tri[i], tri[(i + 1) % 3]
                e = (min(a, b), max(a, b))
                if e not in seen:
                    seen.add(e)
                    push(*e)

    fill()
    count = sum(alive_t)
    passes = 1

    def normal(p0, p1, p2):
        ax, ay, az = p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]
        bx, by, bz = p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]
        return (ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx)

    while count > target:
        if not heap:
            # Edges turned down once may do now that what is about them
            # has changed: all of them again, a few times.
            if passes >= 4:
                break
            passes += 1
            before = count
            fill()
            if not heap:
                break
        c, a, b, va, vb, to = heapq.heappop(heap)
        if not (alive_v[a] and alive_v[b]) or ver[a] != va or ver[b] != vb:
            continue
        if c > tol2:
            # The cheapest left would move the surface too far.
            break
        # The link: only two corners may be next to both.
        na, nb = neighbours(a), neighbours(b)
        if len(na & nb) != 2:
            continue
        # No triangle about them may turn over or thin to nothing.
        bad = False
        for v, other in ((a, b), (b, a)):
            for t in vt[v]:
                tri = Tl[t]
                if other in tri:
                    continue
                old = [V[x] for x in tri]
                new = [to if x == v else V[x] for x in tri]
                n0 = normal(*old)
                n1 = normal(*new)
                l0 = math.sqrt(n0[0] ** 2 + n0[1] ** 2 + n0[2] ** 2)
                l1 = math.sqrt(n1[0] ** 2 + n1[1] ** 2 + n1[2] ** 2)
                if l1 < 1e-14 or l0 < 1e-14:
                    bad = True
                    break
                if (n0[0] * n1[0] + n0[1] * n1[1] + n0[2] * n1[2]) / (l0 * l1) < 0.3:
                    bad = True
                    break
                # Thin triangles: the smallest angle's sine bound.
                e1 = sum((new[1][i] - new[0][i]) ** 2 for i in range(3))
                e2 = sum((new[2][i] - new[1][i]) ** 2 for i in range(3))
                e3 = sum((new[0][i] - new[2][i]) ** 2 for i in range(3))
                if l1 * l1 < 0.02 * max(e1, e2, e3) ** 2:
                    bad = True
                    break
            if bad:
                break
        if bad:
            continue
        # b goes into a.
        V[a] = to
        Q[a] = Q[a] + Q[b]
        area[a] += area[b]
        border[a] = border[a] or border[b]
        for t in list(vt[b]):
            tri = Tl[t]
            if a in tri:
                alive_t[t] = False
                count -= 1
                for x in tri:
                    if x != b:
                        vt[x].discard(t)
            else:
                tri[tri.index(b)] = a
                vt[a].add(t)
        vt[b] = set()
        alive_v[b] = False
        ver[a] += 1
        for u in neighbours(a):
            push(a, u)
    # Pack what is left.
    keep = [i for i in range(nV) if alive_v[i] and vt[i]]
    remap = {v: i for i, v in enumerate(keep)}
    V2 = np.asarray([V[i] for i in keep], F)
    T2 = np.asarray([[remap[x] for x in Tl[t]] for t in range(len(Tl)) if alive_t[t]], np.int64)
    S2 = np.asarray([stuff[i] for i in keep], np.int16)
    return V2, T2, S2


# ---- the finish -------------------------------------------------------------------

def finish(field, V, T, eps, ao_reach):
    """Corners on the surface, the field's normals, each corner's stuff
    and how much of the open its hollow lets light in from (1 in the open)."""
    V = project(field, V, eps)
    g = grad(field, V, eps)
    N = g / np.maximum(np.linalg.norm(g, axis=1), 1e-12)[:, None]
    stuff = field(V).m
    # The light a hollow lets in: the field along the normal is nearer
    # than the distance gone where something else is close.
    occ = np.zeros(len(V), F)
    w = 1.0
    for i in range(1, 6):
        t = ao_reach * i / 5.0
        d = field(V + N * F(t)).d
        occ += F(w) * np.maximum(F(t) - d, 0.0) / F(t)
        w *= 0.6
    ao = np.clip(1.0 - 0.4 * occ, 0.55, 1.0)
    return V, N.astype(F), stuff, ao


def cylinder_uv(V, T, scale_u=2.0, scale_v=3.0):
    """Image coordinates round the y axis, `scale_u` times round and
    `scale_v` a metre along; corners doubled where the seam at the back
    would run through a triangle."""
    u = np.arctan2(V[:, 0], V[:, 2]) / math.pi  # -1 to 1, the seam behind
    v = -V[:, 1] * scale_v
    U = [float(x) for x in u]
    extra = {}
    Vl = list(range(len(V)))
    T = T.copy()
    for ti, t in enumerate(T):
        us = [U[x] for x in t]
        if max(us) - min(us) > 1.0:
            for k in range(3):
                x = int(t[k])
                if U[x] < 0:
                    if x not in extra:
                        extra[x] = len(Vl)
                        Vl.append(x)
                    T[ti, k] = extra[x]
    src = np.asarray(Vl)
    uu = np.asarray([U[x] for x in Vl])
    for x, y in extra.items():
        uu[y] = U[x] + 2.0
    uv = np.stack([uu * scale_u * 0.5, v[src]], 1)
    return src, T, uv.astype(F)
