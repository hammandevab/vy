//! The models of the 3D layer, worked out by the page (SPEC-D.5.1): the
//! same as `tools/koncept3d/modeller.py`, which drew the facit, step for
//! step, so that the page draws what the owner saw. Noise and chance are
//! the script's: numpy's `default_rng` and the script's own value noise.
//! Arithmetic is `f64` where the script's is and `f32` where its arrays
//! are.

use alloc::vec;
use alloc::vec::Vec;
use libm::{atan2, ceil, cos, exp, floor, pow, sin, sqrt};

// ------------------------------------------------------------ chance

/// numpy's `default_rng(seed)`: a `SeedSequence` that seeds a `PCG64`.
pub struct Rng {
    state: u128,
    inc: u128,
}

const PCG_MULT: u128 = 0x2360_ED05_1FC6_5DA4_4385_DF64_9FCC_F645;

impl Rng {
    pub fn new(seed: u64) -> Self {
        const INIT_A: u32 = 0x43b0_d7e5;
        const MULT_A: u32 = 0x931e_8875;
        const INIT_B: u32 = 0x8b51_f9dd;
        const MULT_B: u32 = 0x58f3_8ded;
        const MIX_L: u32 = 0xca01_f9dd;
        const MIX_R: u32 = 0x4973_f715;
        let hashmix = |v: u32, hc: &mut u32| {
            let mut v = v ^ *hc;
            *hc = hc.wrapping_mul(MULT_A);
            v = v.wrapping_mul(*hc);
            v ^ (v >> 16)
        };
        let mix = |x: u32, y: u32| {
            let r = MIX_L.wrapping_mul(x).wrapping_sub(MIX_R.wrapping_mul(y));
            r ^ (r >> 16)
        };
        let mut entropy = vec![seed as u32];
        if seed >> 32 != 0 {
            entropy.push((seed >> 32) as u32);
        }
        let mut pool = [0u32; 4];
        let mut hc = INIT_A;
        for (i, p) in pool.iter_mut().enumerate() {
            *p = hashmix(entropy.get(i).copied().unwrap_or(0), &mut hc);
        }
        for src in 0..4 {
            for dst in 0..4 {
                if src != dst {
                    let h = hashmix(pool[src], &mut hc);
                    pool[dst] = mix(pool[dst], h);
                }
            }
        }
        for &e in entropy.iter().skip(4) {
            for p in pool.iter_mut() {
                let h = hashmix(e, &mut hc);
                *p = mix(*p, h);
            }
        }
        let mut hc = INIT_B;
        let words: Vec<u32> = (0..8)
            .map(|i| {
                let mut v = pool[i % 4] ^ hc;
                hc = hc.wrapping_mul(MULT_B);
                v = v.wrapping_mul(hc);
                v ^ (v >> 16)
            })
            .collect();
        let w64 = |i: usize| u64::from(words[2 * i]) | (u64::from(words[2 * i + 1]) << 32);
        let initstate = (u128::from(w64(0)) << 64) | u128::from(w64(1));
        let initseq = (u128::from(w64(2)) << 64) | u128::from(w64(3));
        let mut r = Rng {
            state: 0,
            inc: (initseq << 1) | 1,
        };
        r.step();
        r.state = r.state.wrapping_add(initstate);
        r.step();
        r
    }

    fn step(&mut self) {
        self.state = self.state.wrapping_mul(PCG_MULT).wrapping_add(self.inc);
    }

    fn next_u64(&mut self) -> u64 {
        self.step();
        let (hi, lo) = ((self.state >> 64) as u64, self.state as u64);
        (hi ^ lo).rotate_right((hi >> 58) as u32)
    }

    /// `random()`.
    pub fn random(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    /// `random(n)`.
    pub fn randoms(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.random()).collect()
    }

    /// `integers(0, hi, size)` for `hi` under 2^32: numpy's buffered Lemire.
    pub fn integers(&mut self, hi: u32, size: usize) -> Vec<u32> {
        let excl = hi;
        let (mut have, mut buf) = (false, 0u64);
        let mut out = Vec::with_capacity(size);
        for _ in 0..size {
            let mut next32 = |s: &mut Self| {
                if have {
                    have = false;
                    (buf >> 32) as u32
                } else {
                    buf = s.next_u64();
                    have = true;
                    buf as u32
                }
            };
            if excl == 1 {
                out.push(0);
                continue;
            }
            let mut m = u64::from(next32(self)) * u64::from(excl);
            let mut left = m as u32;
            if left < excl {
                let threshold = excl.wrapping_neg() % excl;
                while left < threshold {
                    m = u64::from(next32(self)) * u64::from(excl);
                    left = m as u32;
                }
            }
            out.push((m >> 32) as u32);
        }
        out
    }
}

// ------------------------------------------------------------ noise

const HX: i64 = 374_761_393;
const HY: i64 = 668_265_263;
const HZ: i64 = 1_440_662_683;
const HS: i64 = 2_246_822_519;

/// The script's `_hash` of a lattice point, from the sum
/// `ix·HX + iy·HY + iz·HZ + seed·HS` (wrapping, as numpy's `int64` does).
#[inline]
fn hash_sum(sum: i64) -> f64 {
    let mut h = sum & 0xFFFF_FFFF;
    h = ((h ^ (h >> 13)).wrapping_mul(1_274_126_177)) & 0xFFFF_FFFF;
    h ^= h >> 16;
    (h & 0xFFFF) as f64 / 65535.0
}

/// `floor` for the noise's coordinates: exact for every value under 2^63,
/// cheaper than a general `floor`.
#[inline]
fn floor_small(x: f64) -> f64 {
    let t = x as i64 as f64;
    if t > x {
        t - 1.0
    } else {
        t
    }
}

/// The script's `vnoise`: the same sums in the same order. The corners'
/// hash sums differ from the first by HX, HY and HZ, which wrapping
/// arithmetic adds exactly.
fn vnoise(p: [f64; 3], seed: i64) -> f64 {
    let i = [floor_small(p[0]), floor_small(p[1]), floor_small(p[2])];
    let f = [p[0] - i[0], p[1] - i[1], p[2] - i[2]];
    let u = [
        f[0] * f[0] * (3.0 - 2.0 * f[0]),
        f[1] * f[1] * (3.0 - 2.0 * f[1]),
        f[2] * f[2] * (3.0 - 2.0 * f[2]),
    ];
    let base = (i[0] as i64)
        .wrapping_mul(HX)
        .wrapping_add((i[1] as i64).wrapping_mul(HY))
        .wrapping_add((i[2] as i64).wrapping_mul(HZ))
        .wrapping_add(seed.wrapping_mul(HS));
    let wx = [1.0 - u[0], u[0]];
    let wy = [1.0 - u[1], u[1]];
    let wz = [1.0 - u[2], u[2]];
    let mut acc = 0.0;
    for (dx, &ax) in wx.iter().enumerate() {
        let bx = base.wrapping_add(if dx == 1 { HX } else { 0 });
        for (dy, &ay) in wy.iter().enumerate() {
            let by = bx.wrapping_add(if dy == 1 { HY } else { 0 });
            for (dz, &az) in wz.iter().enumerate() {
                let bz = by.wrapping_add(if dz == 1 { HZ } else { 0 });
                acc += ax * ay * az * hash_sum(bz);
            }
        }
    }
    acc
}

fn fbm(p: [f64; 3], seed: i64, octaves: u32) -> f64 {
    let (mut out, mut amp, mut total) = (0.0, 1.0, 0.0);
    for o in 0..octaves {
        // 2^o, exactly as `2.0 ** o` is.
        let k = f64::from(1u32 << o);
        out += amp * vnoise([p[0] * k, p[1] * k, p[2] * k], seed + 17 * i64::from(o));
        total += amp;
        amp *= 0.5;
    }
    out / total
}

/// Python's `round`: halves to even.
fn round_even(v: f64) -> f64 {
    let r = floor(v + 0.5);
    if r - v == 0.5 && (r as i64) % 2 != 0 {
        r - 1.0
    } else {
        r
    }
}

// ------------------------------------------------------------ meshes

/// One `Mesh.add` of the script: arrays in `f32`, indices local to it.
#[derive(Clone, Default)]
pub struct Part {
    pub p: Vec<[f32; 3]>,
    pub n: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub c: Vec<[f32; 3]>,
    pub i: Vec<[u32; 3]>,
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub parts: Vec<Part>,
}

pub(crate) fn f3(v: [f64; 3]) -> [f32; 3] {
    v.map(|x| x as f32)
}

impl Mesh {
    pub(crate) fn add(
        &mut self,
        p: Vec<[f64; 3]>,
        n: Vec<[f64; 3]>,
        uv: Vec<[f64; 2]>,
        c: Vec<[f32; 3]>,
        i: Vec<[u32; 3]>,
    ) {
        self.parts.push(Part {
            p: p.into_iter().map(f3).collect(),
            n: n.into_iter().map(f3).collect(),
            uv: uv.into_iter().map(|v| [v[0] as f32, v[1] as f32]).collect(),
            c,
            i,
        });
    }

    pub(crate) fn extend(&mut self, other: Mesh) {
        self.parts.extend(other.parts);
    }

    pub fn vertices(&self) -> usize {
        self.parts.iter().map(|p| p.p.len()).sum()
    }
}

fn moved(mut mesh: Mesh, offset: [f64; 3]) -> Mesh {
    let o = f3(offset);
    for part in &mut mesh.parts {
        for p in &mut part.p {
            *p = [p[0] + o[0], p[1] + o[1], p[2] + o[2]];
        }
    }
    mesh
}

/// `P @ R.T + t` and `N @ R.T` for an `f32` rotation `r`.
fn turned(mut mesh: Mesh, r: [[f32; 3]; 3], t: [f32; 3]) -> Mesh {
    let mul = |v: [f32; 3]| -> [f32; 3] {
        core::array::from_fn(|j| v[0] * r[j][0] + v[1] * r[j][1] + v[2] * r[j][2])
    };
    for part in &mut mesh.parts {
        for p in &mut part.p {
            let q = mul(*p);
            *p = [q[0] + t[0], q[1] + t[1], q[2] + t[2]];
        }
        for n in &mut part.n {
            *n = mul(*n);
        }
    }
    mesh
}

fn yaw_matrix(a: f64) -> [[f32; 3]; 3] {
    let (c, s) = (cos(a) as f32, sin(a) as f32);
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn grid_indices(nu: usize, nv: usize) -> Vec<[u32; 3]> {
    let at = |i: usize, j: usize| (i * nv + j) as u32;
    let mut out = Vec::with_capacity(2 * (nu - 1) * (nv - 1));
    for i in 0..nu - 1 {
        for j in 0..nv - 1 {
            out.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
        }
    }
    for i in 0..nu - 1 {
        for j in 0..nv - 1 {
            out.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    out
}

fn linspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    if n == 1 {
        return vec![a];
    }
    let step = (b - a) / (n - 1) as f64;
    let mut v: Vec<f64> = (0..n).map(|i| a + i as f64 * step).collect();
    v[n - 1] = b;
    v
}

fn axis_coords(h: f64, r: f64, k: usize, step: Option<f64>) -> Vec<f64> {
    let th = linspace(0.0, core::f64::consts::PI / 2.0, k + 1);
    let left: Vec<f64> = th.iter().map(|&t| -h + r - r * cos(t)).collect();
    let inner = h - r;
    let n = match step {
        Some(s) => {
            let v = 2.0 * inner / s;
            let c = ceil(v);
            (c as i64).max(1) as usize
        }
        None => 1,
    };
    let mut out = left.clone();
    if n > 1 {
        let mid = linspace(-inner, inner, n + 1);
        out.extend_from_slice(&mid[1..n]);
    }
    out.extend(left.iter().rev().map(|v| -v));
    out
}

type ColourFn<'a> = &'a dyn Fn(&[[f64; 3]], &[[f64; 3]], usize) -> Vec<[f32; 3]>;

/// The grid of `rounded_box`'s face `f`: its coordinates along the face's
/// two axes.
fn face_coords(
    half: [f64; 3],
    r: f64,
    steps: [Option<f64>; 3],
    f: usize,
    k: usize,
) -> (f64, Vec<f64>, Vec<f64>) {
    let r = r
        .min(half[0] * 0.999)
        .min(half[1] * 0.999)
        .min(half[2] * 0.999);
    let a = f / 2;
    let (b, c) = match a {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    (
        r,
        axis_coords(half[b], r, k, steps[b]),
        axis_coords(half[c], r, k, steps[c]),
    )
}

/// How many rows and columns of vertices `rounded_box`'s face `f` has.
pub fn face_grid(
    half: [f64; 3],
    r: f64,
    steps: [Option<f64>; 3],
    f: usize,
    k: usize,
) -> (usize, usize) {
    let (_, cb, cc) = face_coords(half, r, steps, f, k);
    (cb.len(), cc.len())
}

/// Rows `u0` to `u1` of `rounded_box`'s face `f`, both included: the
/// faces' rows together, a row shared by two pieces in both, are the face
/// vertex for vertex.
#[allow(clippy::too_many_arguments)]
fn box_rows(
    half: [f64; 3],
    r: f64,
    colour: ColourFn,
    steps: [Option<f64>; 3],
    uv_scale: f64,
    f: usize,
    k: usize,
    u0: usize,
    u1: usize,
    m: &mut Mesh,
) {
    let (r, cb, cc) = face_coords(half, r, steps, f, k);
    let inner = [half[0] - r, half[1] - r, half[2] - r];
    let (a, s) = (f / 2, if f.is_multiple_of(2) { 1.0 } else { -1.0 });
    let (b, c) = match a {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let u1 = u1.min(cb.len() - 1);
    let rows = &cb[u0..=u1];
    let mut ps = Vec::with_capacity(rows.len() * cc.len());
    let mut ns = Vec::with_capacity(ps.capacity());
    let mut uvs = Vec::with_capacity(ps.capacity());
    for &u in rows {
        for &v in &cc {
            let mut q = [0.0; 3];
            q[a] = s * half[a];
            q[b] = u;
            q[c] = v;
            let cl: [f64; 3] = core::array::from_fn(|i| q[i].clamp(-inner[i], inner[i]));
            let d = [q[0] - cl[0], q[1] - cl[1], q[2] - cl[2]];
            let l = sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1e-9);
            let n = [d[0] / l, d[1] / l, d[2] / l];
            ps.push([cl[0] + n[0] * r, cl[1] + n[1] * r, cl[2] + n[2] * r]);
            ns.push(n);
            uvs.push([q[b] * uv_scale, q[c] * uv_scale]);
        }
    }
    let cs = colour(&ps, &ns, f);
    m.add(ps, ns, uvs, cs, grid_indices(rows.len(), cc.len()));
}

#[allow(clippy::too_many_arguments)]
fn rounded_box(
    half: [f64; 3],
    r: f64,
    colour: ColourFn,
    steps: [Option<f64>; 3],
    uv_scale: f64,
    faces: &[usize],
    k: usize,
) -> Mesh {
    let mut m = Mesh::default();
    for &f in faces {
        box_rows(
            half,
            r,
            colour,
            steps,
            uv_scale,
            f,
            k,
            0,
            usize::MAX,
            &mut m,
        );
    }
    m
}

/// A model's positions or normals, as the script keeps them.
type Points = [[f64; 3]];
/// A colour for each vertex.
type Colours = Vec<[f32; 3]>;

fn one(c: [f32; 3]) -> impl Fn(&Points, &Points, usize) -> Colours {
    move |p, _, _| vec![c; p.len()]
}

type LatheColour<'a> = &'a dyn Fn(&[[f64; 3]], &[[f64; 3]]) -> Vec<[f32; 3]>;

fn lathe(
    profile: &[(f64, f64)],
    segments: usize,
    colour: LatheColour,
    axis_z: bool,
    uv_v: Option<f64>,
) -> Mesh {
    let np = profile.len();
    let ang = linspace(0.0, 2.0 * core::f64::consts::PI, segments + 1);
    // np.gradient along the profile: one-sided at the ends.
    let d: Vec<(f64, f64)> = (0..np)
        .map(|i| {
            if i == 0 {
                (profile[1].0 - profile[0].0, profile[1].1 - profile[0].1)
            } else if i == np - 1 {
                (
                    profile[i].0 - profile[i - 1].0,
                    profile[i].1 - profile[i - 1].1,
                )
            } else {
                (
                    (profile[i + 1].0 - profile[i - 1].0) / 2.0,
                    (profile[i + 1].1 - profile[i - 1].1) / 2.0,
                )
            }
        })
        .collect();
    let pn: Vec<(f64, f64)> = d
        .iter()
        .map(|&(dr, dh)| {
            let (a, b) = (dh, -dr);
            let l = sqrt(a * a + b * b).max(1e-9);
            (a / l, b / l)
        })
        .collect();
    let mut ps = Vec::new();
    let mut ns = Vec::new();
    let mut uvs = Vec::new();
    for i in 0..np {
        for &a in &ang {
            let (r, h) = profile[i];
            let (ca, sa) = (cos(a), sin(a));
            let (x, z) = (r * ca, r * sa);
            let (nx, nz) = (pn[i].0 * ca, pn[i].0 * sa);
            let nh = pn[i].1;
            if axis_z {
                ps.push([x, z, h]);
                ns.push([nx, nz, nh]);
            } else {
                ps.push([x, h, z]);
                ns.push([nx, nh, nz]);
            }
            uvs.push([
                a / (2.0 * core::f64::consts::PI) * 2.0,
                uv_v.map_or(h, |k| h * k),
            ]);
        }
    }
    let cs = colour(&ps, &ns);
    let mut m = Mesh::default();
    m.add(ps, ns, uvs, cs, grid_indices(np, segments + 1));
    m
}

fn plain(c: [f32; 3]) -> impl Fn(&Points, &Points) -> Colours {
    move |p, _| vec![c; p.len()]
}

fn sphere(r: f64, sub: usize, colour: LatheColour, squash: [f64; 3]) -> Mesh {
    let t = (1.0 + sqrt(5.0)) / 2.0;
    let v: [[f64; 3]; 12] = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let mut f: Vec<[usize; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let unit = |p: [f64; 3]| {
        let l = sqrt(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
        [p[0] / l, p[1] / l, p[2] / l]
    };
    let mut verts: Vec<[f64; 3]> = v.iter().map(|&p| unit(p)).collect();
    for _ in 0..sub {
        // The script's dict of midpoints, as a table of its own: the same
        // vertices in the same order, without a tree's allocations.
        let size = (f.len() * 4).next_power_of_two();
        let mut cache: Vec<(u32, u32, u32)> = vec![(u32::MAX, 0, 0); size];
        let mut nf = Vec::with_capacity(f.len() * 4);
        let mut mid = |a: usize, b: usize, verts: &mut Vec<[f64; 3]>| -> usize {
            let (lo, hi) = (a.min(b) as u32, a.max(b) as u32);
            let mut slot =
                (lo.wrapping_mul(0x9E37_79B1) ^ hi.wrapping_mul(0x85EB_CA6B)) as usize & (size - 1);
            loop {
                let (k0, k1, at) = cache[slot];
                if k0 == u32::MAX {
                    let p = [
                        verts[a][0] + verts[b][0],
                        verts[a][1] + verts[b][1],
                        verts[a][2] + verts[b][2],
                    ];
                    verts.push(unit(p));
                    let at = (verts.len() - 1) as u32;
                    cache[slot] = (lo, hi, at);
                    return at as usize;
                }
                if (k0, k1) == (lo, hi) {
                    return at as usize;
                }
                slot = (slot + 1) & (size - 1);
            }
        };
        for &[a, b, c] in &f {
            let ab = mid(a, b, &mut verts);
            let bc = mid(b, c, &mut verts);
            let ca = mid(c, a, &mut verts);
            nf.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        f = nf;
    }
    let ps: Vec<[f64; 3]> = verts
        .iter()
        .map(|u| {
            [
                u[0] * r * squash[0],
                u[1] * r * squash[1],
                u[2] * r * squash[2],
            ]
        })
        .collect();
    let ns: Vec<[f64; 3]> = verts
        .iter()
        .map(|u| {
            let n = [u[0] / squash[0], u[1] / squash[1], u[2] / squash[2]];
            unit(n)
        })
        .collect();
    let uvs: Vec<[f64; 2]> = verts
        .iter()
        .map(|u| [atan2(u[2], u[0]) / core::f64::consts::PI, u[1]])
        .collect();
    let cs = colour(&ps, &ns);
    let mut m = Mesh::default();
    m.add(
        ps,
        ns,
        uvs,
        cs,
        f.iter().map(|t| t.map(|x| x as u32)).collect(),
    );
    m
}

fn vertex_normals(p: &[[f64; 3]], idx: &[[u32; 3]]) -> Vec<[f64; 3]> {
    let mut n = vec![[0.0f64; 3]; p.len()];
    let fns: Vec<[f64; 3]> = idx
        .iter()
        .map(|t| {
            let (a, b, c) = (p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ]
        })
        .collect();
    for k in 0..3 {
        for (t, fv) in idx.iter().zip(&fns) {
            let s = &mut n[t[k] as usize];
            s[0] += fv[0];
            s[1] += fv[1];
            s[2] += fv[2];
        }
    }
    n.iter()
        .map(|v| {
            let l = sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).max(1e-12);
            [v[0] / l, v[1] / l, v[2] / l]
        })
        .collect()
}

// ------------------------------------------------------------ colours

/// Hopp's colours as the script has them: `float32(byte / 255)`.
#[derive(Clone, Copy)]
pub struct Palette {
    pub sea: [f32; 3],
    pub sea_far: [f32; 3],
    pub haze: [f32; 3],
    pub cloud: [f32; 3],
    pub cloud_shade: [f32; 3],
    pub sky_high: [f32; 3],
    pub sky_low: [f32; 3],
    pub edge: [f32; 3],
    pub top: [f32; 3],
    pub tile: [f32; 3],
    pub lip: [f32; 3],
    pub wall: [f32; 3],
    pub rock: [f32; 3],
    pub leaf: ([f32; 3], [f32; 3]),
    pub bloom: ([f32; 3], [f32; 3]),
    pub blades: ([f32; 3], [f32; 3]),
}

pub fn rgb(c: (u8, u8, u8)) -> [f32; 3] {
    [
        (f64::from(c.0) / 255.0) as f32,
        (f64::from(c.1) / 255.0) as f32,
        (f64::from(c.2) / 255.0) as f32,
    ]
}

const BODY: (u8, u8, u8) = (0x19, 0xA7, 0xA0);
const BELT: (u8, u8, u8) = (0x12, 0x7E, 0x80);
const HEAD: (u8, u8, u8) = (0xFF, 0xF3, 0xD6);
const FOOT: (u8, u8, u8) = (0xF2, 0x6B, 0x3A);
const PACK: (u8, u8, u8) = (0xFF, 0xB4, 0x54);
const DARK: (u8, u8, u8) = (0x1B, 0x1B, 0x2F);
const EYE_LIT: (u8, u8, u8) = (0x8A, 0xF7, 0xE8);
const GOLD: (u8, u8, u8) = (0xFF, 0xC9, 0x3C);
const GOLD_RIM: (u8, u8, u8) = (0xE0, 0xA1, 0x00);
const GOLD_LIGHT: (u8, u8, u8) = (0xFF, 0xE9, 0x9C);
const PEDESTAL: (u8, u8, u8) = (0x6E, 0x5B, 0xB8);
const POLE: (u8, u8, u8) = (0x3A, 0x3D, 0x66);
const FLAG_ON: (u8, u8, u8) = (0xFF, 0x6F, 0xA3);
const FLAG_OFF: (u8, u8, u8) = (0xF4, 0xF6, 0xFF);
const BARK: (u8, u8, u8) = (0x8E, 0x5E, 0x48);
const STEEL: (u8, u8, u8) = (0x5A, 0x5F, 0x80);
const FLAME: (u8, u8, u8) = (0xFF, 0x9A, 0x3C);
const MOVER_RIM: (u8, u8, u8) = (0xE8, 0x8C, 0x36);
const SPRING_TOP: (u8, u8, u8) = (0xFF, 0x6F, 0xA3);
const SPRING_BASE: (u8, u8, u8) = (0xB8, 0x44, 0x6F);
const SPRING_COIL: (u8, u8, u8) = (0xF4, 0xF6, 0xFF);

pub const SEA_Y: f64 = -26.0;
#[cfg(test)]
pub const ISLE_THICK: f64 = 0.6;

fn scale3(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn f64c(c: [f32; 3]) -> [f64; 3] {
    c.map(f64::from)
}

// ------------------------------------------------------------ islands

pub fn keel_depth(w: f64, d: f64) -> f64 {
    0.55 + 0.7 * w.min(d)
}

/// A tree's foot and size, for the shade baked under it.
pub type Foot = (f64, f64, f64, f64);

/// An island: grass top and sides (a rounded box), and the rock under
/// it, in pieces: a face's rows, or the rock.
#[derive(Clone, Copy, Debug)]
pub struct Island {
    cx: f64,
    cz: f64,
    hw: f64,
    hd: f64,
    ht: f64,
    top: f64,
    thick: f64,
    keel: f64,
    seed: i64,
    fine: bool,
    tile: f64,
    tile_d: f64,
}

/// The island top's face, then its four sides and its bottom.
pub const ISLAND_FACES: [usize; 6] = [2, 0, 1, 3, 4, 5];

impl Island {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cx: f64,
        cz: f64,
        w: f64,
        d: f64,
        top: f64,
        thick: f64,
        keel: f64,
        seed: i64,
        fine: bool,
    ) -> Self {
        Island {
            cx,
            cz,
            hw: w / 2.0,
            hd: d / 2.0,
            ht: thick / 2.0,
            top,
            thick,
            keel,
            seed,
            fine,
            tile: w / round_even(w / 1.5).max(1.0),
            tile_d: d / round_even(d / 1.5).max(1.0),
        }
    }

    fn steps(&self, f: usize) -> ([Option<f64>; 3], f64, usize) {
        let (ts, ss) = if self.fine {
            (
                [Some(0.1), Some(0.06), Some(0.1)],
                [Some(0.12), Some(0.06), Some(0.12)],
            )
        } else {
            (
                [Some(0.3), Some(0.3), Some(0.3)],
                [Some(0.3), Some(0.15), Some(0.3)],
            )
        };
        let k = if self.fine { 4 } else { 2 };
        if f == 2 {
            (ts, 0.5, k)
        } else {
            (ss, 0.6, k)
        }
    }

    /// Face `f`'s rows and columns of vertices.
    pub fn grid(&self, f: usize) -> (usize, usize) {
        let (steps, _, k) = self.steps(f);
        face_grid([self.hw, self.ht, self.hd], 0.07, steps, f, k)
    }

    /// Rows `u0` to `u1` of face `f` (the top is face 2), where they lie.
    pub fn rows(&self, pal: &Palette, feet: &[Foot], f: usize, u0: usize, u1: usize) -> Mesh {
        let (cx, cz, hw, hd, top, thick, seed) = (
            self.cx, self.cz, self.hw, self.hd, self.top, self.thick, self.seed,
        );
        let centre = [cx, top - self.ht, cz];
        let (tile, tile_d) = (self.tile, self.tile_d);
        let (tilec, topc, edge, lip, wall) = (
            f64c(pal.tile),
            f64c(pal.top),
            f64c(pal.edge),
            f64c(pal.lip),
            f64c(pal.wall),
        );
        let top_colour = |ps: &[[f64; 3]], ns: &[[f64; 3]], _f: usize| -> Vec<[f32; 3]> {
            ps.iter()
                .zip(ns)
                .map(|(p, n)| {
                    let (x, z) = (p[0] + cx, p[2] + cz);
                    let edge_dist = (hw - p[0].abs()).min(hd - p[2].abs());
                    let tx = floor((x - (cx - hw)) / tile);
                    let tz = floor((z - (cz - hd)) / tile_d);
                    // Python's `%`: the remainder has the divisor's sign.
                    let v = tx + tz;
                    let checker = v - 2.0 * floor(v / 2.0) == 1.0;
                    let base = if checker { tilec } else { topc };
                    let wob = fbm([x * 0.7, z * 0.7, seed as f64 * 0.37], seed + 3, 4);
                    let base = base.map(|b| b * (0.96 + 0.08 * wob));
                    let e = ((0.17 - edge_dist) / 0.05).clamp(0.0, 1.0);
                    let down = ((0.92 - n[1]) / 0.5).clamp(0.0, 1.0) * 0.7;
                    let mut col: [f64; 3] =
                        core::array::from_fn(|i| base[i] * (1.0 - e) + edge[i] * e);
                    col = core::array::from_fn(|i| col[i] * (1.0 - down) + lip[i] * down);
                    let mut occl = 1.0;
                    for &(fx, fy, fz, fs) in feet {
                        if (fy - top).abs() > 0.05 {
                            continue;
                        }
                        let d2 = (x - fx) * (x - fx) + (z - fz) * (z - fz);
                        let q = 0.45 * fs;
                        // Past 40, 0.3·e^-40 is under half the step of 1.0
                        // and the factor is exactly 1: the same, without
                        // the exp.
                        if d2 / (q * q) > 40.0 {
                            continue;
                        }
                        occl *= 1.0 - 0.30 * exp(-d2 / (q * q));
                    }
                    f3(col.map(|c| c * occl))
                })
                .collect()
        };
        let side_colour = |ps: &[[f64; 3]], _ns: &[[f64; 3]], _f: usize| -> Vec<[f32; 3]> {
            ps.iter()
                .map(|p| {
                    let (x, y, z) = (p[0] + cx, p[1] + centre[1], p[2] + cz);
                    let around = x * 1.9 + z * 1.7;
                    let hang = 0.13
                        + 0.07 * (0.5 + 0.5 * sin(around * 5.3))
                        + 0.10 * fbm([x * 3.0, z * 3.0, seed as f64], seed + 5, 4);
                    let soft = (((top - y) - hang) / 0.02).clamp(0.0, 1.0);
                    let k = 0.84 + 0.16 * ((y - (top - thick)) / thick).clamp(0.0, 1.0);
                    f3(core::array::from_fn(|i| {
                        lip[i] * (1.0 - soft) + wall[i] * k * soft * 1.0 + 0.0
                    }))
                })
                .collect()
        };
        let (steps, uv, k) = self.steps(f);
        let mut m = Mesh::default();
        let colour: ColourFn = if f == 2 { &top_colour } else { &side_colour };
        box_rows(
            [hw, self.ht, hd],
            0.07,
            colour,
            steps,
            uv,
            f,
            k,
            u0,
            u1,
            &mut m,
        );
        moved(m, centre)
    }

    /// The rock under it, or nothing.
    #[cfg(test)]
    pub fn rock(&self, pal: &Palette) -> Mesh {
        if self.keel > 0.0 {
            keel_mesh(
                pal,
                self.cx,
                self.cz,
                self.hw,
                self.hd,
                self.top - self.thick,
                self.keel,
                self.seed,
            )
        } else {
            Mesh::default()
        }
    }

    /// The rock under it in steps ([`Keel`]), or nothing.
    pub fn keel(&self) -> Option<Keel> {
        (self.keel > 0.0).then(|| {
            Keel::new(
                self.cx,
                self.cz,
                self.hw,
                self.hd,
                self.top - self.thick,
                self.keel,
                self.seed,
            )
        })
    }
}

/// An island whole: top, sides and rock, as the script's `island`.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn island(
    pal: &Palette,
    feet: &[Foot],
    cx: f64,
    cz: f64,
    w: f64,
    d: f64,
    top: f64,
    thick: f64,
    keel: f64,
    seed: i64,
    fine: bool,
) -> (Mesh, Mesh, Mesh) {
    let isle = Island::new(cx, cz, w, d, top, thick, keel, seed, fine);
    let top_m = isle.rows(pal, feet, 2, 0, usize::MAX);
    let mut side_m = Mesh::default();
    for f in [0, 1, 3, 4, 5] {
        side_m.extend(isle.rows(pal, feet, f, 0, usize::MAX));
    }
    (top_m, side_m, isle.rock(pal))
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn keel_mesh(
    pal: &Palette,
    cx: f64,
    cz: f64,
    hw: f64,
    hd: f64,
    y0: f64,
    depth: f64,
    seed: i64,
) -> Mesh {
    let mut k = Keel::new(cx, cz, hw, hd, y0, depth, seed);
    while !k.rings_done() {
        k.rings(KEEL_RINGS + 1);
    }
    k.finish(pal)
}

const KEEL_RINGS: usize = 18;
const KEEL_SEGS: usize = 64;

/// The rock under an island, in steps: its rings' places a few at a time
/// (the noise is most of the work), then its normals and colours.
pub struct Keel {
    cx: f64,
    cz: f64,
    hw: f64,
    hd: f64,
    y0: f64,
    depth: f64,
    seed: i64,
    lean: [f64; 2],
    m_size: f64,
    rings: usize,
    segs: usize,
    p: Vec<[f64; 3]>,
    /// Each vertex's shade, worked out with its ring: the noise is most
    /// of the work, and the last step stays small.
    shade: Vec<f64>,
}

/// A keel's rings and segments at `detail`: plainly, a quarter of the
/// facit's vertices.
pub fn keel_grid(detail: Detail) -> (usize, usize) {
    match detail {
        Detail::Facit => (KEEL_RINGS, KEEL_SEGS),
        Detail::Plain => (9, 32),
    }
}

impl Keel {
    #[allow(clippy::too_many_arguments)]
    pub fn new(cx: f64, cz: f64, hw: f64, hd: f64, y0: f64, depth: f64, seed: i64) -> Self {
        let m_size = hw.min(hd) * 2.0;
        let mut rng = Rng::new(seed as u64);
        let r = rng.randoms(2);
        Keel {
            cx,
            cz,
            hw,
            hd,
            y0,
            depth,
            seed,
            lean: [(r[0] - 0.5) * 0.25 * m_size, (r[1] - 0.5) * 0.25 * m_size],
            m_size,
            rings: KEEL_RINGS,
            segs: KEEL_SEGS,
            p: Vec::new(),
            shade: Vec::new(),
        }
    }

    /// The keel built at `detail`: plainly, a quarter of the vertices on
    /// the same rock.
    pub fn at(mut self, detail: Detail) -> Self {
        (self.rings, self.segs) = keel_grid(detail);
        self
    }

    /// Its rings and segments.
    pub fn grid(&self) -> (usize, usize) {
        (self.rings, self.segs)
    }

    /// Every ring is placed.
    pub fn rings_done(&self) -> bool {
        self.p.len() >= (self.rings + 1) * (self.segs + 1)
    }

    /// Places up to `most` more rings, with the noise outwards and down.
    pub fn rings(&mut self, most: usize) {
        let (rings, segs) = (self.rings, self.segs);
        let (cx, cz, hw, hd, seed) = (self.cx, self.cz, self.hw, self.hd, self.seed);
        let ang = linspace(0.0, 2.0 * core::f64::consts::PI, segs + 1);
        let sgn = |v: f64| {
            if v > 0.0 {
                1.0
            } else if v < 0.0 {
                -1.0
            } else {
                0.0
            }
        };
        let tts = linspace(0.0, 1.0, rings + 1);
        let amp_k = 1.2f64.min(0.35 * self.m_size);
        let pxz: Vec<(f64, f64)> = ang
            .iter()
            .map(|&a| {
                (
                    sgn(cos(a)) * sqrt(cos(a).abs()),
                    sgn(sin(a)) * sqrt(sin(a).abs()),
                )
            })
            .collect();
        let first = self.p.len() / (segs + 1);
        let end = (first + most).min(rings + 1);
        for (kk, &tt) in tts.iter().enumerate().take(end).skip(first) {
            let t = kk as f64 / rings as f64;
            let st = sin(t * core::f64::consts::PI);
            let f = pow(1.0 - t, 1.25) * (1.0 - 0.18 * st * st) * 0.96;
            let y = self.y0 + 0.03 - self.depth * pow(t, 0.92);
            for &(px, pz) in pxz.iter().take(segs + 1) {
                let mut v = [
                    cx + self.lean[0] * t + px * hw * f,
                    y,
                    cz + self.lean[1] * t + pz * hd * f,
                ];
                let q = [v[0] * 1.6, v[1] * 1.6, v[2] * 1.6];
                let n1 = fbm(q, seed + 7, 4) - 0.5;
                let radial = [v[0] - cx, 0.0, v[2] - cz];
                let rl = sqrt(radial[0] * radial[0] + radial[2] * radial[2]);
                let rd = rl.max(1e-6);
                let amp = (0.10 + 0.45 * tt) * amp_k;
                if rl > 1e-6 {
                    v[0] += radial[0] / rd * (n1 * amp);
                    v[2] += radial[2] / rd * (n1 * amp);
                }
                let qq = [q[0] * 0.7, q[1] * 0.7, q[2] * 0.7];
                v[1] += (fbm(qq, seed + 9, 3) - 0.5) * 0.25 * tt;
                let q2 = [q[0] * 2.0, q[1] * 2.0, q[2] * 2.0];
                self.shade
                    .push(0.92 - 0.30 * tt + 0.10 * (fbm(q2, seed + 11, 3) - 0.5));
                self.p.push(v);
            }
        }
    }

    /// The tip, the normals, the colours: the rock's mesh.
    pub fn finish(mut self, pal: &Palette) -> Mesh {
        let (rings, segs) = (self.rings, self.segs);
        let (cx, cz) = (self.cx, self.cz);
        let ang = linspace(0.0, 2.0 * core::f64::consts::PI, segs + 1);
        let p = &mut self.p;
        let last = p.len() - (segs + 1);
        let mut tip = [0.0; 3];
        for v in &p[last..] {
            for c in 0..3 {
                tip[c] += v[c];
            }
        }
        let tip = tip.map(|c| c / (segs + 1) as f64);
        for v in &mut p[last..] {
            *v = tip;
        }
        let idx = grid_indices(rings + 1, segs + 1);
        let mut n = vertex_normals(p, &idx);
        let ymean = p.iter().map(|v| v[1]).sum::<f64>() / p.len() as f64;
        let flips = p
            .iter()
            .zip(&n)
            .filter(|(v, nn)| {
                nn[0] * (v[0] - cx) + nn[1] * (v[1] - ymean) + nn[2] * (v[2] - cz) < 0.0
            })
            .count();
        if flips as f64 / p.len() as f64 > 0.5 {
            for nn in &mut n {
                *nn = nn.map(|c| -c);
            }
        }
        let rock = f64c(pal.rock);
        let mut c: Vec<[f32; 3]> = self
            .shade
            .iter()
            .map(|&shade| f3(rock.map(|r| r * shade)))
            .collect();
        for cc in c.iter_mut().take(segs + 1) {
            *cc = scale3(pal.wall, 0.82);
        }
        let uv: Vec<[f64; 2]> = (0..p.len())
            .map(|i| {
                [
                    ang[i % (segs + 1)] / (2.0 * core::f64::consts::PI) * (self.hw + self.hd) * 1.2,
                    p[i][1] * 0.6,
                ]
            })
            .collect();
        let mut m = Mesh::default();
        m.add(core::mem::take(p), n, uv, c, idx);
        m
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn grass(
    pal: &Palette,
    cx: f64,
    cz: f64,
    w: f64,
    d: f64,
    top: f64,
    density: f64,
    seed: i64,
) -> Mesh {
    let mut rng = Rng::new(seed as u64);
    let area = w * d;
    let n = (area * density) as usize;
    let x: Vec<f64> = rng
        .randoms(n)
        .iter()
        .map(|r| cx + (r - 0.5) * (w - 0.24))
        .collect();
    let z: Vec<f64> = rng
        .randoms(n)
        .iter()
        .map(|r| cz + (r - 0.5) * (d - 0.24))
        .collect();
    let h: Vec<f64> = rng.randoms(n).iter().map(|r| 0.03 + 0.05 * r).collect();
    let lean: Vec<f64> = rng
        .randoms(2 * n)
        .iter()
        .map(|r| (r - 0.5) * 0.03)
        .collect();
    let wide: Vec<f64> = rng.randoms(n).iter().map(|r| 0.010 + 0.008 * r).collect();
    let a: Vec<f64> = rng
        .randoms(n)
        .iter()
        .map(|r| r * core::f64::consts::PI)
        .collect();
    let t: Vec<f64> = rng.randoms(n);
    let (b0, b1) = (f64c(pal.blades.0), f64c(pal.blades.1));
    let mut ps = Vec::with_capacity(3 * n);
    let mut cs = Vec::with_capacity(3 * n);
    for i in 0..n {
        let (dx, dz) = (cos(a[i]) * wide[i], sin(a[i]) * wide[i]);
        ps.push([x[i] - dx, top, z[i] - dz]);
        ps.push([x[i] + dx, top, z[i] + dz]);
        ps.push([x[i] + lean[2 * i], top + h[i], z[i] + lean[2 * i + 1]]);
        let tip: [f64; 3] = core::array::from_fn(|c| b0[c] * (1.0 - t[i]) + b1[c] * t[i]);
        let low = f3(tip.map(|c| c * 0.78));
        cs.extend_from_slice(&[low, low, f3(tip)]);
    }
    let mut m = Mesh::default();
    let count = ps.len();
    m.add(
        ps,
        vec![[0.0, 1.0, 0.0]; count],
        vec![[0.0, 0.0]; count],
        cs,
        (0..n as u32)
            .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
            .collect(),
    );
    let k = (area * density.min(160.0) / 70.0) as usize;
    let fx: Vec<f64> = rng
        .randoms(k)
        .iter()
        .map(|r| cx + (r - 0.5) * (w - 0.3))
        .collect();
    let fz: Vec<f64> = rng
        .randoms(k)
        .iter()
        .map(|r| cz + (r - 0.5) * (d - 0.3))
        .collect();
    let colours: [[f32; 3]; 3] = [[1.0, 1.0, 1.0], [1.0, 0.86, 0.36], [1.0, 0.66, 0.80]];
    let pick = rng.integers(3, k);
    let stalk = pal.blades.0;
    for i in 0..k {
        let y = top + 0.035 + 0.025 * rng.random();
        let r = 0.03;
        let ang = rng.random() * core::f64::consts::PI;
        let (c, s) = (cos(ang), sin(ang));
        let ring: [[f64; 2]; 5] = [[0.0, 0.0], [r, 0.0], [0.0, r], [-r, 0.0], [0.0, -r]]
            .map(|q| [q[0] * c + q[1] * -s, q[0] * s + q[1] * c]);
        let mut pp: Vec<[f64; 3]> = ring
            .iter()
            .map(|q| [fx[i] + q[0], y, fz[i] + q[1]])
            .collect();
        for v in pp.iter_mut().skip(1) {
            v[1] += 0.008;
        }
        let mut cc = vec![colours[pick[i] as usize]; 5];
        cc[0] = [1.0, 0.8, 0.3];
        m.add(
            pp,
            vec![[0.0, 1.0, 0.0]; 5],
            vec![[0.0, 0.0]; 5],
            cc,
            vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 1]],
        );
        let st = vec![
            [fx[i] - 0.004, top, fz[i]],
            [fx[i] + 0.004, top, fz[i]],
            [fx[i], y, fz[i]],
        ];
        m.add(
            st,
            vec![[0.0, 1.0, 0.0]; 3],
            vec![[0.0, 0.0]; 3],
            vec![stalk; 3],
            vec![[0, 1, 2]],
        );
    }
    m
}

// ------------------------------------------------------------ trees and things

/// Part `k` of a tree in its own place (its foot at the origin): the
/// trunk, then the crown's three tiers. A tier's turn is the script's
/// chance for it, drawn in the same order.
#[cfg(test)]
pub fn tree_part(pal: &Palette, size: f64, bloom: bool, seed: i64, k: usize) -> Mesh {
    tree_part_at(pal, size, bloom, seed, k, Detail::Facit)
}

/// How finely a model is built: as the facit has it, or plainly, for
/// what the game only ever sees far off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Facit,
    Plain,
}

/// [`tree_part`] at `detail`: a plain tree has a trunk of six sides and
/// crown tiers with two steps round a corner and a third of the rows,
/// about a ninth of the triangles, the same shape and colours.
pub fn tree_part_at(
    pal: &Palette,
    size: f64,
    bloom: bool,
    seed: i64,
    k: usize,
    detail: Detail,
) -> Mesh {
    let s = size;
    let plain_tree = detail == Detail::Plain;
    if k == 0 {
        return lathe(
            &[
                (0.0, 0.0),
                (0.085 * s, 0.0),
                (0.075 * s, 0.3 * s),
                (0.06 * s, 0.62 * s),
                (0.0, 0.62 * s),
            ],
            if plain_tree { 6 } else { 12 },
            &plain(rgb(BARK)),
            false,
            Some(2.0),
        );
    }
    let (dark, light) = if bloom { pal.bloom } else { pal.leaf };
    let (dark, light) = (f64c(dark), f64c(light));
    let tiers = [(0.36, 0.80, 0.54), (0.72, 1.16, 0.42), (1.08, 1.55, 0.28)];
    let n = (k - 1).min(2);
    let mut rng = Rng::new(seed as u64);
    let mut yaw = 0.0;
    for _ in 0..=n {
        yaw = rng.random() * 0.5;
    }
    let (y0, y1, hw) = tiers[n];
    let colour = move |_ps: &[[f64; 3]], ns: &[[f64; 3]], _f: usize| -> Vec<[f32; 3]> {
        ns.iter()
            .map(|nn| {
                let up = (0.5 + 0.5 * nn[1]).clamp(0.0, 1.0);
                let t = ((n as f64 + up) / 3.0).clamp(0.0, 1.0);
                let under = (-nn[1]).clamp(0.0, 1.0);
                f3(core::array::from_fn(|i| {
                    (dark[i] * (1.0 - t) + light[i] * t) * (1.0 - 0.35 * under)
                }))
            })
            .collect()
    };
    let half = [hw * s, (y1 - y0) * s / 2.0, hw * s];
    let r = half[0].min(half[1]).min(half[2]) * 0.62;
    let (st, round) = if plain_tree {
        (Some(0.3 * s), 2)
    } else {
        (Some(0.09 * s), 4)
    };
    let part = rounded_box(
        half,
        r,
        &colour,
        [st, st, st],
        1.6,
        &[0, 1, 2, 3, 4, 5],
        round,
    );
    turned(
        part,
        yaw_matrix(yaw),
        [0.0, ((y0 + y1) / 2.0 * s) as f32, 0.0],
    )
}

#[cfg(test)]
pub fn tree(pal: &Palette, size: f64, bloom: bool, seed: i64) -> (Mesh, Mesh) {
    let trunk = tree_part(pal, size, bloom, seed, 0);
    let mut crown = Mesh::default();
    for k in 1..4 {
        crown.extend(tree_part(pal, size, bloom, seed, k));
    }
    (trunk, crown)
}

/// The names of the figure's parts, in the order [`robot_part`] has them:
/// the lit ones, then those that glow.
pub const ROBOT_PARTS: [&str; 14] = [
    "foot_l", "foot_r", "body", "belt", "pack", "arm_l", "arm_r", "head", "visor", "antenna",
    "eye_l", "eye_r", "lamp", "knob",
];

/// Part `k` of Hopp's figure standing at the origin.
pub fn robot_part(k: usize) -> Mesh {
    let box_ = |centre: [f64; 3], half: [f64; 3], c: (u8, u8, u8), r: f64| {
        let m = rounded_box(
            half,
            r,
            &one(rgb(c)),
            [Some(0.04); 3],
            1.0,
            &[0, 1, 2, 3, 4, 5],
            4,
        );
        moved(m, centre)
    };
    let tall = 1.0;
    let body_y = 0.14 + 0.19 * tall;
    let head_y = 0.14 + 0.38 * tall + 0.18;
    let top = head_y + 0.18;
    match k {
        0 => box_([-0.13, 0.07, 0.0], [0.085, 0.07, 0.13], FOOT, 0.04),
        1 => box_([0.13, 0.07, 0.0], [0.085, 0.07, 0.13], FOOT, 0.04),
        2 => box_([0.0, body_y, 0.0], [0.24, 0.19, 0.2], BODY, 0.05),
        3 => box_([0.0, body_y - 0.02, 0.0], [0.247, 0.03, 0.207], BELT, 0.02),
        4 => box_([0.0, 0.14 + 0.22, -0.26], [0.15, 0.13, 0.06], PACK, 0.035),
        5 => box_([-0.295, body_y + 0.02, 0.0], [0.05, 0.12, 0.06], BODY, 0.04),
        6 => box_([0.295, body_y + 0.02, 0.0], [0.05, 0.12, 0.06], BODY, 0.04),
        7 => box_([0.0, head_y, 0.0], [0.21, 0.18, 0.2], HEAD, 0.06),
        8 => box_([0.0, head_y + 0.02, 0.17], [0.16, 0.09, 0.04], DARK, 0.03),
        9 => {
            let stick = lathe(
                &[(0.0, 0.0), (0.012, 0.0), (0.012, 0.2), (0.0, 0.2)],
                8,
                &plain(rgb(DARK)),
                false,
                None,
            );
            let a = atan2(-0.05, 0.2);
            let (c, s) = (cos(a) as f32, sin(a) as f32);
            let r = [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]];
            let mut stick = turned(stick, r, [0.0, 0.0, 0.0]);
            for part in &mut stick.parts {
                for p in &mut part.p {
                    // `+ pos` (zero) and then `+ (0, top, 0)`, as two `f32`
                    // adds.
                    *p = [p[0] + 0.0, p[1] + 0.0, p[2] + 0.0];
                    *p = [p[0], p[1] + top as f32, p[2]];
                }
            }
            stick
        }
        10 | 11 => {
            let side = if k == 10 { -1.0 } else { 1.0 };
            let m = rounded_box(
                [0.032, 0.05, 0.01],
                0.008,
                &one(rgb(EYE_LIT)),
                [None; 3],
                1.0,
                &[0, 1, 2, 3, 4, 5],
                2,
            );
            moved(m, [side * 0.08, head_y + 0.025, 0.21])
        }
        12 => {
            let lamp = rounded_box(
                [0.045, 0.045, 0.008],
                0.01,
                &one(rgb(GOLD_LIGHT)),
                [None; 3],
                1.0,
                &[0, 1, 2, 3, 4, 5],
                2,
            );
            moved(lamp, [0.0, 0.39, -0.325])
        }
        _ => {
            let knob = sphere(0.05, 2, &plain(rgb(GOLD)), [1.0; 3]);
            moved(knob, [0.0, top + 0.2, -0.05])
        }
    }
}

/// Models with the names the script gives them.
#[cfg(test)]
pub type Named = Vec<(&'static str, Mesh)>;

/// Hopp's figure standing, at the origin: the parts that are lit and the
/// parts that glow, by name.
#[cfg(test)]
pub fn robot() -> (Named, Named) {
    let all: Named = (0..14).map(|k| (ROBOT_PARTS[k], robot_part(k))).collect();
    let (parts, glow) = all.split_at(10);
    (parts.to_vec(), glow.to_vec())
}

pub fn coin(at: [f64; 3], angle: f64) -> Mesh {
    let prof = [
        (0.0, 0.028),
        (0.16, 0.028),
        (0.18, 0.04),
        (0.245, 0.04),
        (0.27, 0.0),
        (0.245, -0.04),
        (0.18, -0.04),
        (0.16, -0.028),
        (0.0, -0.028),
    ];
    let (gold, rim) = (rgb(GOLD), rgb(GOLD_RIM));
    let colour = move |ps: &[[f64; 3]], _ns: &[[f64; 3]]| -> Vec<[f32; 3]> {
        ps.iter()
            .map(|p| {
                if sqrt(p[0] * p[0] + p[1] * p[1]) > 0.17 {
                    rim
                } else {
                    gold
                }
            })
            .collect()
    };
    let m = lathe(&prof, 40, &colour, true, None);
    turned(m, yaw_matrix(angle), f3(at))
}

/// A flag's pole, at its foot.
pub fn flag_pole(foot: [f64; 3]) -> Mesh {
    let mut pole = lathe(
        &[(0.0, 0.0), (0.03, 0.0), (0.03, 1.3), (0.0, 1.3)],
        10,
        &plain(rgb(POLE)),
        false,
        None,
    );
    let ball = moved(
        sphere(0.05, 1, &plain(rgb(POLE)), [1.0; 3]),
        [0.0, 1.32, 0.0],
    );
    pole.extend(ball);
    moved(pole, foot)
}

/// A flag's cloth at its foot as it waves at `clock` ms: a waving mesh
/// with two sides. The wave depends only on how far out a column is, so
/// its sines are worked out once a column.
pub fn flag_cloth(foot: [f64; 3], on: bool, clock: f64) -> Mesh {
    let (nu, nv) = (16, 8);
    let u = linspace(0.0, 1.0, nu);
    let v = linspace(0.0, 1.0, nv);
    let mut p = Vec::with_capacity(nu * nv);
    for &uu in &u {
        let z = 0.06 * uu * sin(uu * 6.0 - clock * 0.004);
        for &vv in &v {
            p.push([0.03 + uu * 0.6, 1.28 - vv * 0.36, z]);
        }
    }
    let idx = grid_indices(nu, nv);
    let mut n = vertex_normals(&p, &idx);
    if n.iter().map(|nn| nn[2]).sum::<f64>() / (n.len() as f64) < 0.0 {
        for nn in &mut n {
            *nn = nn.map(|c| -c);
        }
    }
    let colour = rgb(if on { FLAG_ON } else { FLAG_OFF });
    let mut cloth = Mesh::default();
    let front: Vec<[f64; 3]> = p.iter().map(|q| [q[0], q[1], q[2] + 0.003]).collect();
    let back: Vec<[f64; 3]> = p.iter().map(|q| [q[0], q[1], q[2] - 0.003]).collect();
    let count = p.len();
    cloth.add(
        front,
        n.clone(),
        vec![[0.0, 0.0]; count],
        vec![colour; count],
        idx.clone(),
    );
    cloth.add(
        back,
        n.iter().map(|nn| nn.map(|c| -c)).collect(),
        vec![[0.0, 0.0]; count],
        vec![colour; count],
        idx.iter().map(|t| [t[2], t[1], t[0]]).collect(),
    );
    moved(cloth, foot)
}

#[cfg(test)]
pub fn flag(foot: [f64; 3], on: bool, clock: f64) -> (Mesh, Mesh) {
    (flag_pole(foot), flag_cloth(foot, on, clock))
}

/// Part `k` of a moving platform: its steel, its rim, its nozzle (lit,
/// one model in the script), its top with the arrows, its flame.
pub fn mover_part(mn: [f64; 3], mx: [f64; 3], k: usize) -> Mesh {
    let (cx, cz) = ((mn[0] + mx[0]) / 2.0, (mn[2] + mx[2]) / 2.0);
    let (w, d) = (mx[0] - mn[0], mx[2] - mn[2]);
    let y = mx[1];
    let m = w.min(d);
    let all = [0, 1, 2, 3, 4, 5];
    let foot = mn[1] - 0.35;
    match k {
        0 => moved(
            rounded_box(
                [w / 2.0, (y - 0.2 - mn[1]) / 2.0, d / 2.0],
                0.05,
                &one(rgb(STEEL)),
                [Some(0.2); 3],
                1.0,
                &all,
                4,
            ),
            [cx, (mn[1] + y - 0.2) / 2.0, cz],
        ),
        1 => moved(
            rounded_box(
                [w / 2.0 + 0.01, 0.1, d / 2.0 + 0.01],
                0.05,
                &one(rgb(MOVER_RIM)),
                [Some(0.2), Some(0.1), Some(0.2)],
                1.0,
                &[0, 1, 3, 4, 5],
                4,
            ),
            [cx, y - 0.1, cz],
        ),
        2 => moved(
            lathe(
                &[
                    (0.0, 0.0),
                    (0.4 * m / 2.0 + 0.1, 0.0),
                    (0.3 * m, 0.35),
                    (0.0, 0.35),
                ],
                16,
                &plain(scale3(rgb(STEEL), 0.85)),
                false,
                None,
            ),
            [cx, foot, cz],
        ),
        3 => {
            let mut topm = moved(
                rounded_box(
                    [w / 2.0 + 0.01, 0.1, d / 2.0 + 0.01],
                    0.05,
                    &one([1.0, 1.0, 1.0]),
                    [Some(0.1); 3],
                    1.0,
                    &[2],
                    4,
                ),
                [cx, y - 0.1, cz],
            );
            for part in &mut topm.parts {
                part.uv = part
                    .p
                    .iter()
                    .map(|p| {
                        [
                            (p[0] - (cx - w / 2.0) as f32) / w as f32,
                            (p[2] - (cz - d / 2.0) as f32) / d as f32,
                        ]
                    })
                    .collect();
            }
            topm
        }
        _ => moved(
            lathe(
                &[(0.0, 0.0), (0.05, -0.55), (0.2, -0.12), (0.24, 0.0)],
                16,
                &plain(rgb(FLAME)),
                false,
                None,
            ),
            [cx, foot, cz],
        ),
    }
}

#[cfg(test)]
pub fn mover(mn: [f64; 3], mx: [f64; 3]) -> (Mesh, Mesh, Mesh) {
    let mut steel = mover_part(mn, mx, 0);
    steel.extend(mover_part(mn, mx, 1));
    steel.extend(mover_part(mn, mx, 2));
    (steel, mover_part(mn, mx, 3), mover_part(mn, mx, 4))
}

/// Part `k` of a spring: its base, its coil, its pad.
pub fn spring_part(mn: [f64; 3], mx: [f64; 3], k: usize) -> Mesh {
    let (cx, cz) = ((mn[0] + mx[0]) / 2.0, (mn[2] + mx[2]) / 2.0);
    let w = mx[0] - mn[0];
    let all = [0, 1, 2, 3, 4, 5];
    match k {
        0 => moved(
            rounded_box(
                [w / 2.0, 0.15, w / 2.0],
                0.08,
                &one(rgb(SPRING_BASE)),
                [Some(0.1); 3],
                1.0,
                &all,
                4,
            ),
            [cx, mn[1] + 0.15, cz],
        ),
        1 => {
            let mut prof = vec![(0.0, 0.0), (0.3, 0.0)];
            for i in 1..9 {
                prof.push((
                    0.3 + 0.05 * sin(f64::from(i) * core::f64::consts::PI / 2.0),
                    0.05 * f64::from(i),
                ));
            }
            prof.push((0.0, 0.4));
            moved(
                lathe(&prof, 24, &plain(rgb(SPRING_COIL)), false, None),
                [cx, mn[1] + 0.3, cz],
            )
        }
        _ => moved(
            rounded_box(
                [w / 2.0 - 0.1, 0.06, w / 2.0 - 0.1],
                0.05,
                &one(rgb(SPRING_TOP)),
                [Some(0.1), Some(0.06), Some(0.1)],
                1.0,
                &all,
                4,
            ),
            [cx, mx[1] - 0.06, cz],
        ),
    }
}

#[cfg(test)]
pub fn spring(mn: [f64; 3], mx: [f64; 3]) -> Mesh {
    let mut base = spring_part(mn, mx, 0);
    base.extend(spring_part(mn, mx, 1));
    base.extend(spring_part(mn, mx, 2));
    base
}

/// Step `k` of the beacon on the goal from `mn` to `mx`: the wide one
/// below, the narrow one above.
pub fn beacon_step(mn: [f64; 3], mx: [f64; 3], k: usize) -> Mesh {
    let (cx, cz) = ((mn[0] + mx[0]) / 2.0, (mn[2] + mx[2]) / 2.0);
    let y = mx[1];
    let all = [0, 1, 2, 3, 4, 5];
    let (half, colour, up) = if k == 0 {
        (0.48, rgb(PEDESTAL), 0.12)
    } else {
        (0.34, scale3(rgb(PEDESTAL), 1.1), 0.36)
    };
    moved(
        rounded_box(
            [half, 0.12, half],
            0.04,
            &one(colour),
            [Some(0.2), Some(0.1), Some(0.2)],
            1.0,
            &all,
            4,
        ),
        [cx, y + up, cz],
    )
}

#[cfg(test)]
pub fn beacon(mn: [f64; 3], mx: [f64; 3], clock: f64) -> (Mesh, Mesh) {
    let (cx, cz) = ((mn[0] + mx[0]) / 2.0, (mn[2] + mx[2]) / 2.0);
    let y = mx[1];
    let mut steps = beacon_step(mn, mx, 0);
    steps.extend(beacon_step(mn, mx, 1));
    let gem = lathe(
        &[(0.0, 0.5), (0.3, 0.0), (0.0, -0.5)],
        8,
        &plain(rgb(GOLD)),
        false,
        None,
    );
    let g = turned(
        gem,
        yaw_matrix(clock * 0.002),
        [cx as f32, (y + 1.4) as f32, cz as f32],
    );
    (steps, g)
}

pub fn cloud(pal: &Palette, at: [f64; 3], size: f64, seed: u64, sub: usize) -> Mesh {
    let mut rng = Rng::new(seed & 0xFFFF_FFFF);
    let s = size;
    let n = 6 + rng.integers(4, 1)[0] as usize;
    let (shade, white) = (f64c(pal.cloud_shade), f64c(pal.cloud));
    let mut m = Mesh::default();
    for i in 0..n {
        let mut off = [
            (rng.random() - 0.5) * 0.9 * s,
            rng.random() * 0.10 * s,
            (rng.random() - 0.5) * 0.35 * s,
        ];
        if i == 0 {
            off = [0.0, 0.08 * s, 0.0];
        }
        let mut r = (0.13 + 0.12 * rng.random()) * s;
        if i == 0 {
            r = 0.24 * s;
        }
        let colour = |_ps: &[[f64; 3]], ns: &[[f64; 3]]| -> Vec<[f32; 3]> {
            ns.iter()
                .map(|nn| {
                    let t = (0.5 + 0.5 * nn[1]).clamp(0.0, 1.0);
                    f3(core::array::from_fn(|c| {
                        shade[c] * (1.0 - t) + white[c] * t
                    }))
                })
                .collect()
        };
        let b = sphere(r, sub, &colour, [1.0, 0.62, 0.8]);
        for mut part in b.parts {
            for p in &mut part.p {
                let q = [
                    f64::from(p[0]) + off[0],
                    f64::from(p[1]) + off[1],
                    f64::from(p[2]) + off[2],
                ];
                *p = f3([q[0], q[1].max(0.0), q[2]]);
            }
            m.parts.push(part);
        }
    }
    moved(m, at)
}

#[cfg(test)]
pub fn sea(pal: &Palette, eye: [f64; 3]) -> Mesh {
    let (kk, ss) = (130usize, 256usize);
    let r: Vec<f64> = linspace(0.0, 1.0, kk + 1)
        .iter()
        .map(|&t| 700.0 * pow(t, 2.4))
        .collect();
    let a = linspace(0.0, 2.0 * core::f64::consts::PI, ss + 1);
    let waves = [
        (0.06, 0.9, 0.3, 1.0),
        (0.04, 1.7, -0.8, 2.1),
        (0.025, 3.1, 1.9, 0.4),
    ];
    let (sea, far) = (f64c(scale3(pal.sea, 0.8)), f64c(pal.sea_far));
    let mut ps = Vec::with_capacity((kk + 1) * (ss + 1));
    let mut ns = Vec::with_capacity(ps.capacity());
    let mut uvs = Vec::with_capacity(ps.capacity());
    let mut cs = Vec::with_capacity(ps.capacity());
    for &rr in &r {
        for &aa in &a {
            let (x, z) = (eye[0] + rr * cos(aa), eye[2] + rr * sin(aa));
            let fade = (1.0 - rr / 120.0).clamp(0.0, 1.0);
            let (mut y, mut dx, mut dz) = (SEA_Y, 0.0, 0.0);
            for &(amp, k, ax, ph) in &waves {
                let (dirx, dirz) = (cos(ax), sin(ax));
                let arg = k * (x * dirx + z * dirz) + ph;
                y += amp * fade * sin(arg);
                dx += amp * fade * k * dirx * cos(arg);
                dz += amp * fade * k * dirz * cos(arg);
            }
            let n = [-dx, 1.0, -dz];
            let l = sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
            ps.push([x, y, z]);
            ns.push([n[0] / l, n[1] / l, n[2] / l]);
            uvs.push([x * 0.1, z * 0.1]);
            let t = (rr / 400.0).clamp(0.0, 1.0);
            let t = t * (2.0 - t);
            cs.push(f3(core::array::from_fn(|c| {
                sea[c] * (1.0 - t) + far[c] * t
            })));
        }
    }
    let mut m = Mesh::default();
    m.add(ps, ns, uvs, cs, grid_indices(kk + 1, ss + 1));
    m
}

pub fn sky_dome(pal: &Palette, eye: [f64; 3], fog_most: f64) -> Mesh {
    let (high, low) = (pal.sky_high, pal.sky_low);
    let mut m = sphere(850.0, 3, &plain([0.0; 3]), [1.0; 3]);
    let e = f3(eye);
    for part in &mut m.parts {
        for (i, p) in part.p.iter().enumerate() {
            let up = libm::powf((p[1] / 850.0f32).clamp(0.0, 1.0), 0.6);
            let want: [f32; 3] = core::array::from_fn(|c| low[c] * (1.0 - up) + high[c] * up);
            let (most, rest) = (fog_most as f32, (1.0 - fog_most) as f32);
            part.c[i] =
                core::array::from_fn(|c| ((want[c] - most * pal.haze[c]) / rest).clamp(0.0, 1.0));
        }
        for p in &mut part.p {
            *p = [p[0] + e[0], p[1] + e[1], p[2] + e[2]];
        }
        for n in &mut part.n {
            *n = n.map(|c| -c);
        }
    }
    m
}

/// A model's colour as the script stores it: `round(clip(c) · 255)`, in
/// `f32`, halves to even (rule 1). `(v + 0.5)` truncated is its floor, for
/// a `v` from 0 to 255, without a general `floor`.
pub fn colour_byte(c: f32) -> u8 {
    let v = c.clamp(0.0, 1.0) * 255.0;
    let r = (v + 0.5) as i32;
    let r = if r as f32 - v == 0.5 && r % 2 != 0 {
        r - 1
    } else {
        r
    };
    r as u8
}

// ------------------------------------------------------------ for the game

/// The sea's band `k` of `bands`, from the eye outwards: rows of
/// The sea's rings and segments at `detail`: the facit's 130 and 256, or
/// 104 and 192 plainly, 60 % of the vertices; the rings near the eye stay
/// finer than the waves are long.
pub fn sea_grid(detail: Detail) -> (usize, usize) {
    match detail {
        Detail::Facit => (130, 256),
        Detail::Plain => (104, 192),
    }
}

/// Band `k` of `bands` of [`sea`] at `detail`: its rings from `k · step`
/// to `(k + 1) · step`, the row between two bands in both, so that the
/// bands together are the sea vertex for vertex.
pub fn sea_band_at(pal: &Palette, eye: [f64; 3], k: u8, bands: u8, detail: Detail) -> Mesh {
    let (kk, ss) = sea_grid(detail);
    let step = kk.div_ceil(usize::from(bands));
    let (r0, r1) = (usize::from(k) * step, ((usize::from(k) + 1) * step).min(kk));
    if r0 >= kk {
        return Mesh::default();
    }
    let rs: Vec<f64> = linspace(0.0, 1.0, kk + 1)
        .iter()
        .map(|&t| 700.0 * pow(t, 2.4))
        .collect();
    let a = linspace(0.0, 2.0 * core::f64::consts::PI, ss + 1);
    let waves = [
        (0.06, 0.9, 0.3, 1.0),
        (0.04, 1.7, -0.8, 2.1),
        (0.025, 3.1, 1.9, 0.4),
    ];
    let (sea, far) = (f64c(scale3(pal.sea, 0.8)), f64c(pal.sea_far));
    let rows = r1 - r0 + 1;
    let mut ps = Vec::with_capacity(rows * (ss + 1));
    let mut ns = Vec::with_capacity(ps.capacity());
    let mut uvs = Vec::with_capacity(ps.capacity());
    let mut cs = Vec::with_capacity(ps.capacity());
    // What does not change along a row or a column, worked out once: the
    // same numbers, fewer sines.
    let ca: Vec<(f64, f64)> = a.iter().map(|&aa| (cos(aa), sin(aa))).collect();
    let dirs: Vec<(f64, f64, f64, f64, f64, f64)> = waves
        .iter()
        .map(|&(amp, k, ax, ph)| (amp, k, cos(ax), sin(ax), ph, 0.0))
        .collect();
    for &rr in &rs[r0..=r1] {
        for &(c, s) in &ca {
            let (x, z) = (eye[0] + rr * c, eye[2] + rr * s);
            let fade = (1.0 - rr / 120.0).clamp(0.0, 1.0);
            let (mut y, mut dx, mut dz) = (SEA_Y, 0.0, 0.0);
            for &(amp, k, dirx, dirz, ph, _) in &dirs {
                let arg = k * (x * dirx + z * dirz) + ph;
                let ca = cos(arg);
                y += amp * fade * sin(arg);
                dx += amp * fade * k * dirx * ca;
                dz += amp * fade * k * dirz * ca;
            }
            let n = [-dx, 1.0, -dz];
            let l = sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
            ps.push([x, y, z]);
            ns.push([n[0] / l, n[1] / l, n[2] / l]);
            uvs.push([x * 0.1, z * 0.1]);
            let t = (rr / 400.0).clamp(0.0, 1.0);
            let t = t * (2.0 - t);
            cs.push(f3(core::array::from_fn(|c| {
                sea[c] * (1.0 - t) + far[c] * t
            })));
        }
    }
    let mut m = Mesh::default();
    m.add(ps, ns, uvs, cs, grid_indices(rows, ss + 1));
    m
}

/// The beacon's gem in its own place: [`beacon`]'s, before it turns.
pub fn gem() -> Mesh {
    lathe(
        &[(0.0, 0.5), (0.3, 0.0), (0.0, -0.5)],
        8,
        &plain(rgb(GOLD)),
        false,
        None,
    )
}

/// A box with rounded edges round `centre`, `half` its sizes, in one
/// colour: what the foes are made of.
pub fn block(centre: [f64; 3], half: [f64; 3], r: f64, colour: [f32; 3], step: f64) -> Mesh {
    let m = rounded_box(
        half,
        r,
        &one(colour),
        [Some(step); 3],
        1.0,
        &[0, 1, 2, 3, 4, 5],
        3,
    );
    moved(m, centre)
}

/// A mesh of one part.
pub fn mesh_of(p: Vec<[f64; 3]>, n: Vec<[f64; 3]>, c: Vec<[f32; 3]>, i: Vec<[u32; 3]>) -> Mesh {
    let count = p.len();
    let mut m = Mesh::default();
    m.add(p, n, vec![[0.0, 0.0]; count], c, i);
    m
}

/// [`grass`], a chunk at a time: the same blades and flowers from the same
/// chances, in the same order, so that the chunks together are the
/// facit's grass.
pub struct Grass {
    rng: Rng,
    blades0: [f64; 3],
    blades1: [f64; 3],
    stalk: [f32; 3],
    cx: f64,
    cz: f64,
    w: f64,
    d: f64,
    top: f64,
    n: usize,
    k: usize,
    /// The chances drawn so far, in the script's order: x, z, h, lean (two
    /// a blade), wide, a, t, then the flowers' x, z and colour.
    drawn: [Vec<f64>; 9],
    pick: Vec<u32>,
    blade: usize,
    flower: usize,
}

impl Grass {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pal: &Palette,
        cx: f64,
        cz: f64,
        w: f64,
        d: f64,
        top: f64,
        density: f64,
        seed: i64,
    ) -> Self {
        let area = w * d;
        let n = (area * density) as usize;
        let k = (area * density.min(160.0) / 70.0) as usize;
        Grass {
            rng: Rng::new(seed as u64),
            blades0: f64c(pal.blades.0),
            blades1: f64c(pal.blades.1),
            stalk: pal.blades.0,
            cx,
            cz,
            w,
            d,
            top,
            n,
            k,
            drawn: Default::default(),
            pick: Vec::new(),
            blade: 0,
            flower: 0,
        }
    }

    /// The next chunk: at most `most` blades, or flowers, or a share of the
    /// chances. Its mesh (maybe empty), about what it cost, and whether
    /// the grass is done.
    pub fn step(&mut self, most: usize) -> (Mesh, u64, bool) {
        let (n, k) = (self.n, self.k);
        let want = [n, n, n, 2 * n, n, n, n, k, k];
        for (s, &len) in want.iter().enumerate() {
            if self.drawn[s].len() < len {
                let take = (len - self.drawn[s].len()).min(4 * most);
                let take = take.min(6_000);
                for _ in 0..take {
                    let r = self.rng.random();
                    self.drawn[s].push(r);
                }
                // numpy's PCG64 multiplies 128 bits, which wasm does in
                // parts: about 500 fuel a chance, measured.
                return (Mesh::default(), 500 * take as u64, false);
            }
        }
        if self.pick.len() < k {
            self.pick = self.rng.integers(3, k);
            return (Mesh::default(), 500 * k as u64, false);
        }
        let [x, z, h, lean, wide, a, t, fx, fz] = &self.drawn;
        let (cx, cz, w, d, top) = (self.cx, self.cz, self.w, self.d, self.top);
        if self.blade < n {
            let end = (self.blade + most).min(n);
            let mut ps = Vec::with_capacity(3 * (end - self.blade));
            let mut cs = Vec::with_capacity(ps.capacity());
            for i in self.blade..end {
                let xi = cx + (x[i] - 0.5) * (w - 0.24);
                let zi = cz + (z[i] - 0.5) * (d - 0.24);
                let hi = 0.03 + 0.05 * h[i];
                let (l0, l1) = ((lean[2 * i] - 0.5) * 0.03, (lean[2 * i + 1] - 0.5) * 0.03);
                let wi = 0.010 + 0.008 * wide[i];
                let ai = a[i] * core::f64::consts::PI;
                let (dx, dz) = (cos(ai) * wi, sin(ai) * wi);
                ps.push([xi - dx, top, zi - dz]);
                ps.push([xi + dx, top, zi + dz]);
                ps.push([xi + l0, top + hi, zi + l1]);
                let tip: [f64; 3] = core::array::from_fn(|c| {
                    self.blades0[c] * (1.0 - t[i]) + self.blades1[c] * t[i]
                });
                let low = f3(tip.map(|c| c * 0.78));
                cs.extend_from_slice(&[low, low, f3(tip)]);
            }
            let count = ps.len();
            let tris = (0..(end - self.blade) as u32)
                .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
                .collect();
            let mut m = Mesh::default();
            m.add(
                ps,
                vec![[0.0, 1.0, 0.0]; count],
                vec![[0.0, 0.0]; count],
                cs,
                tris,
            );
            let cost = 3_000 * (end - self.blade) as u64;
            self.blade = end;
            return (m, cost, n == 0 && k == 0);
        }
        let colours: [[f32; 3]; 3] = [[1.0, 1.0, 1.0], [1.0, 0.86, 0.36], [1.0, 0.66, 0.80]];
        let end = (self.flower + most / 4).min(k);
        // The script adds each flower's petals and stalk as parts of their
        // own; one part with the same vertices and triangles in the same
        // order is the same model, without a few small allocations a
        // flower.
        let mut fp: Vec<[f64; 3]> = Vec::new();
        let mut fc: Colours = Vec::new();
        let mut fi: Vec<[u32; 3]> = Vec::new();
        for i in self.flower..end {
            let fxi = cx + (fx[i] - 0.5) * (w - 0.3);
            let fzi = cz + (fz[i] - 0.5) * (d - 0.3);
            let y = top + 0.035 + 0.025 * self.rng.random();
            let r = 0.03;
            let ang = self.rng.random() * core::f64::consts::PI;
            let (c, s) = (cos(ang), sin(ang));
            let ring: [[f64; 2]; 5] = [[0.0, 0.0], [r, 0.0], [0.0, r], [-r, 0.0], [0.0, -r]]
                .map(|q| [q[0] * c + q[1] * -s, q[0] * s + q[1] * c]);
            let mut pp: Vec<[f64; 3]> = ring.iter().map(|q| [fxi + q[0], y, fzi + q[1]]).collect();
            for v in pp.iter_mut().skip(1) {
                v[1] += 0.008;
            }
            let o = fp.len() as u32;
            fp.extend_from_slice(&pp);
            fc.push([1.0, 0.8, 0.3]);
            fc.extend_from_slice(&[colours[self.pick[i] as usize]; 4]);
            fi.extend_from_slice(&[
                [o, o + 1, o + 2],
                [o, o + 2, o + 3],
                [o, o + 3, o + 4],
                [o, o + 4, o + 1],
            ]);
            fp.extend_from_slice(&[
                [fxi - 0.004, top, fzi],
                [fxi + 0.004, top, fzi],
                [fxi, y, fzi],
            ]);
            fc.extend_from_slice(&[self.stalk; 3]);
            fi.push([o + 5, o + 6, o + 7]);
        }
        let mut m = Mesh::default();
        if !fp.is_empty() {
            let count = fp.len();
            m.add(
                fp,
                vec![[0.0, 1.0, 0.0]; count],
                vec![[0.0, 0.0]; count],
                fc,
                fi,
            );
        }
        let cost = 3_000 * (end - self.flower) as u64;
        self.flower = end;
        (m, cost, self.flower >= k)
    }
}
