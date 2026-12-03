//! The models: the two dogs in parts, the ground, what moves, and what
//! stands around. The page works them out itself, of boxes with rounded
//! edges, slabs, discs and cones, with a colour at every corner.

use crate::course::{Kind, MobKind, Mover, Who};
use crate::math::{
    self, chance, cos, mul, place, shift, sin, sqrt, turn, turn_x, turn_z, Aabb, M34, V3,
};
use vy_sdk::m3::Model;

pub type Rgb = [u8; 3];

/// The colours of the wires: a button and what it moves share one.
pub const WIRES: [Rgb; 5] = [
    [0xFF, 0xCF, 0x3A],
    [0x3C, 0xD2, 0xE6],
    [0xF4, 0x6C, 0xB6],
    [0xA6, 0xE2, 0x3E],
    [0xF4, 0xF4, 0xFA],
];

/// The colour of each dog: its scarf, its paw on the mats, the floors
/// that carry only it.
pub const fn colour(who: Who) -> Rgb {
    match who {
        Who::Kex => [0xF4, 0x80, 0x2C],
        Who::Lakrits => [0x4C, 0x70, 0xF2],
    }
}

pub fn shade(c: Rgb, by: f32) -> Rgb {
    c.map(|v| (f32::from(v) * by).clamp(0.0, 255.0) as u8)
}

pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    core::array::from_fn(|k| (f32::from(a[k]) + (f32::from(b[k]) - f32::from(a[k])) * t) as u8)
}

/// A model being put together. What is added is placed by `at`.
pub struct Build {
    pub model: Model,
    at: M34,
}

impl Build {
    pub fn new() -> Self {
        Build {
            model: Model::new(),
            at: math::IDENTITY,
        }
    }

    /// What `f` adds is placed by `m`, within what places this.
    pub fn with(&mut self, m: M34, f: impl FnOnce(&mut Self)) {
        let outer = self.at;
        self.at = mul(&outer, &m);
        f(self);
        self.at = outer;
    }

    pub fn corner(&mut self, p: V3, n: V3, c: Rgb) -> u16 {
        self.model
            .vertex(place(&self.at, p), turn(&self.at, n), [0.0; 2], c)
            .unwrap_or(0)
    }

    /// A flat piece with four corners, in order round it.
    pub fn quad(&mut self, p: [V3; 4], n: V3, c: Rgb) {
        let i = p.map(|p| self.corner(p, n, c));
        self.model.triangle(i[0], i[1], i[2]);
        self.model.triangle(i[0], i[2], i[3]);
    }

    pub fn tri(&mut self, p: [V3; 3], n: V3, c: Rgb) {
        let i = p.map(|p| self.corner(p, n, c));
        self.model.triangle(i[0], i[1], i[2]);
    }

    /// One side of the box `b`: `axis` 0, 1 or 2, at its `max` or `min`.
    pub fn side(&mut self, b: &Aabb, axis: usize, far: bool, c: Rgb) {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let w = if far { b.max[axis] } else { b.min[axis] };
        let at = |su: bool, sv: bool| {
            let mut p = [0.0; 3];
            p[axis] = w;
            p[u] = if su { b.max[u] } else { b.min[u] };
            p[v] = if sv { b.max[v] } else { b.min[v] };
            p
        };
        let mut n = [0.0; 3];
        n[axis] = if far { 1.0 } else { -1.0 };
        self.quad(
            [
                at(false, false),
                at(true, false),
                at(true, true),
                at(false, true),
            ],
            n,
            c,
        );
    }

    /// A box with flat sides: its top, its four sides and its underside.
    pub fn slab(&mut self, b: &Aabb, top: Rgb, sides: Rgb, under: Rgb) {
        self.side(b, 1, true, top);
        self.side(b, 1, false, under);
        for axis in [0, 2] {
            self.side(b, axis, true, sides);
            self.side(b, axis, false, sides);
        }
    }

    /// A box about `centre` with `half` its sides and its edges rounded
    /// by `r`: `r` as large as the smallest half makes it a pill, and as
    /// large as all three a ball. `paint` colours a corner from where it
    /// is, from the centre, and where it faces.
    pub fn round(&mut self, centre: V3, half: V3, r: f32, paint: impl Fn(V3, V3) -> Rgb) {
        // Along each axis: the two ends, and two cuts through each
        // rounding.
        let cuts = |h: f32| {
            let r = r.min(h);
            [-h, -h + 0.3 * r, -h + r, h - r, h - 0.3 * r, h]
        };
        let grid = [cuts(half[0]), cuts(half[1]), cuts(half[2])];
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for far in [false, true] {
                let mut ids = [[0u16; 6]; 6];
                for (i, row) in ids.iter_mut().enumerate() {
                    for (j, id) in row.iter_mut().enumerate() {
                        let mut p = [0.0; 3];
                        p[axis] = if far { half[axis] } else { -half[axis] };
                        p[u] = grid[u][i];
                        p[v] = grid[v][j];
                        // The nearest point of the box inside the
                        // rounding, and out from it by `r`.
                        let q: V3 = core::array::from_fn(|k| {
                            let inner = (half[k] - r).max(0.0);
                            p[k].clamp(-inner, inner)
                        });
                        let d = math::sub(p, q);
                        let len = sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
                        let n = if len > 1e-6 {
                            math::scale(d, 1.0 / len)
                        } else {
                            let mut n = [0.0; 3];
                            n[axis] = if far { 1.0 } else { -1.0 };
                            n
                        };
                        let at: V3 = core::array::from_fn(|k| q[k] + n[k] * r.min(half[k]));
                        *id = self.corner(math::add(centre, at), n, paint(at, n));
                    }
                }
                for i in 0..5 {
                    for j in 0..5 {
                        // A cut that falls on its neighbour leaves a
                        // strip with no width.
                        if grid[u][i] == grid[u][i + 1] || grid[v][j] == grid[v][j + 1] {
                            continue;
                        }
                        let (a, b, c, d) =
                            (ids[i][j], ids[i + 1][j], ids[i + 1][j + 1], ids[i][j + 1]);
                        self.model.triangle(a, b, c);
                        self.model.triangle(a, c, d);
                    }
                }
            }
        }
    }

    /// A ball-like lump in one colour.
    pub fn lump(&mut self, centre: V3, half: V3, c: Rgb) {
        let r = half[0].min(half[1]).min(half[2]);
        self.round(centre, half, r, |_, _| c);
    }

    /// A disc standing on `base`: a lid, and a wall round it.
    pub fn disc(&mut self, base: V3, radius: f32, height: f32, sides: u32, top: Rgb, wall: Rgb) {
        let rim = |k: u32| {
            let a = core::f32::consts::TAU * k as f32 / sides as f32;
            (sin(a), cos(a))
        };
        let lid = self.corner([base[0], base[1] + height, base[2]], [0.0, 1.0, 0.0], top);
        let mut last = (0, 0, 0);
        for k in 0..=sides {
            let (s, c) = rim(k);
            let (x, z) = (base[0] + s * radius, base[2] + c * radius);
            let on_lid = self.corner([x, base[1] + height, z], [0.0, 1.0, 0.0], top);
            let high = self.corner([x, base[1] + height, z], [s, 0.0, c], wall);
            let low = self.corner([x, base[1], z], [s, 0.0, c], wall);
            if k > 0 {
                self.model.triangle(lid, last.0, on_lid);
                self.model.triangle(last.1, last.2, low);
                self.model.triangle(last.1, low, high);
            }
            last = (on_lid, high, low);
        }
    }

    /// A cone standing on `base`.
    pub fn cone(&mut self, base: V3, radius: f32, height: f32, sides: u32, c: Rgb, tip: Rgb) {
        let slope = radius / height.max(1e-3);
        for k in 0..sides {
            let a0 = core::f32::consts::TAU * k as f32 / sides as f32;
            let a1 = core::f32::consts::TAU * (k + 1) as f32 / sides as f32;
            let am = 0.5 * (a0 + a1);
            let p = |a: f32| {
                [
                    base[0] + sin(a) * radius,
                    base[1],
                    base[2] + cos(a) * radius,
                ]
            };
            let n = |a: f32| [sin(a), slope, cos(a)];
            let i0 = self.corner(p(a0), n(a0), c);
            let i1 = self.corner(p(a1), n(a1), c);
            let i2 = self.corner([base[0], base[1] + height, base[2]], n(am), tip);
            self.model.triangle(i0, i1, i2);
        }
    }

    /// A paw print lying at `at`, its toes towards +z.
    pub fn paw(&mut self, at: V3, size: f32, c: Rgb) {
        self.disc(at, 0.24 * size, 0.012, 10, c, c);
        for (dx, dz) in [(-0.26, 0.27), (0.0, 0.38), (0.26, 0.27)] {
            self.disc(
                [at[0] + dx * size, at[1], at[2] + dz * size],
                0.1 * size,
                0.012,
                8,
                c,
                c,
            );
        }
    }
}

// ----- The ground -----

pub const STONE: [Rgb; 2] = [[0xCE, 0xD2, 0xDC], [0xBC, 0xC0, 0xCE]];
pub const STONE_SIDE: Rgb = [0x96, 0x9A, 0xAC];
pub const WOOD: [Rgb; 2] = [[0xDC, 0xAC, 0x72], [0xCC, 0x9A, 0x60]];
pub const WOOD_SIDE: Rgb = [0x8E, 0x64, 0x3E];

/// The cuts through `from`..`to` at every whole `step`, the ends with.
pub fn cuts(from: f32, to: f32, step: f32) -> alloc::vec::Vec<f32> {
    let mut out = alloc::vec![from];
    let mut at = libm::floorf(from / step) * step + step;
    while at < to - 1e-3 {
        if at > from + 1e-3 {
            out.push(at);
        }
        at += step;
    }
    out.push(to);
    out
}

/// A top in squares of two colours, the squares where they are in the
/// world: two blocks side by side share them.
pub fn chequered(b: &mut Build, at: &Aabb, colours: [Rgb; 2], cell: f32) {
    let (xs, zs) = (
        cuts(at.min[0], at.max[0], cell),
        cuts(at.min[2], at.max[2], cell),
    );
    let y = at.max[1];
    for x in xs.windows(2) {
        for z in zs.windows(2) {
            let odd = (libm::floorf((x[0] + x[1]) / (2.0 * cell)) as i32
                + libm::floorf((z[0] + z[1]) / (2.0 * cell)) as i32)
                .rem_euclid(2);
            b.quad(
                [
                    [x[0], y, z[0]],
                    [x[1], y, z[0]],
                    [x[1], y, z[1]],
                    [x[0], y, z[1]],
                ],
                [0.0, 1.0, 0.0],
                colours[odd as usize],
            );
        }
    }
}

/// How far down a wall has bands.
const DEEP: f32 = 7.0;

/// The four walls of `at` in bands from the top: `lip` high in the
/// first colour, then `bands` of the two others in turn. A long wall is
/// cut into lengths of three: the layer charges a triangle by the box
/// about it in the window and in the shadow map (SPEC-D.4.1), and a long
/// thin one lying askew has a box many times its own size.
pub fn banded(b: &mut Build, at: &Aabb, lip: (f32, Rgb), bands: [Rgb; 2], band: f32) {
    let mut top = at.max[1];
    let mut n = 0;
    while top > at.min[1] + 1e-3 {
        let (height, c) = if n == 0 {
            lip
        } else {
            (band, bands[(n - 1) % 2])
        };
        // Far down nobody counts the bands: the rest is one.
        let low = if at.max[1] - top > DEEP {
            at.min[1]
        } else {
            (top - height).max(at.min[1])
        };
        for axis in [0, 2] {
            let along = 2 - axis;
            let lengths = cuts(at.min[along], at.max[along], 3.0);
            for far in [false, true] {
                let w = if far { at.max[axis] } else { at.min[axis] };
                let mut normal = [0.0; 3];
                normal[axis] = if far { 1.0 } else { -1.0 };
                for l in lengths.windows(2) {
                    let corner = |along_at: f32, y: f32| {
                        let mut p = [0.0, y, 0.0];
                        p[axis] = w;
                        p[along] = along_at;
                        p
                    };
                    b.quad(
                        [
                            corner(l[0], low),
                            corner(l[1], low),
                            corner(l[1], top),
                            corner(l[0], top),
                        ],
                        normal,
                        c,
                    );
                }
            }
        }
        top = low;
        n += 1;
    }
}

// ----- What moves -----

/// A mover, its corner with the smallest coordinates where the model
/// begins; `trim` is the colour of its wire.
pub fn mover(m: &Mover, trim: Rgb) -> Model {
    let mut b = Build::new();
    let at = Aabb {
        min: [0.0; 3],
        max: m.size,
    };
    match m.kind {
        Kind::Bridge | Kind::Ferry => {
            chequered_planks(&mut b, &at);
            banded(&mut b, &at, (0.1, WOOD[1]), [WOOD_SIDE, WOOD_SIDE], 1.0);
            b.side(&at, 1, false, shade(WOOD_SIDE, 0.7));
            // A rail along each long side, in the wire's colour.
            let long = if m.size[2] >= m.size[0] { 2 } else { 0 };
            let across = 2 - long;
            for far in [false, true] {
                let mut rail = Aabb {
                    min: [0.0, m.size[1], 0.0],
                    max: [0.0, m.size[1] + 0.09, 0.0],
                };
                rail.max[long] = m.size[long];
                rail.min[across] = if far { m.size[across] - 0.12 } else { 0.0 };
                rail.max[across] = rail.min[across] + 0.12;
                b.slab(&rail, trim, shade(trim, 0.85), trim);
            }
        }
        Kind::Lift | Kind::Thrower => {
            let thrower = m.kind == Kind::Thrower;
            b.slab(&at, trim, shade(trim, 0.8), shade(trim, 0.6));
            // The floor inside the rim.
            let inner = Aabb {
                min: [0.14, m.size[1], 0.14],
                max: [m.size[0] - 0.14, m.size[1] + 0.012, m.size[2] - 0.14],
            };
            if thrower {
                // Stripes, as on what is not to be stood on idly.
                let zs = cuts(inner.min[2], inner.max[2], 0.3);
                for (n, z) in zs.windows(2).enumerate() {
                    let c = if n % 2 == 0 {
                        [0xF2, 0x4E, 0x42]
                    } else {
                        [0xFA, 0xF4, 0xEC]
                    };
                    b.quad(
                        [
                            [inner.min[0], inner.max[1], z[0]],
                            [inner.max[0], inner.max[1], z[0]],
                            [inner.max[0], inner.max[1], z[1]],
                            [inner.min[0], inner.max[1], z[1]],
                        ],
                        [0.0, 1.0, 0.0],
                        c,
                    );
                }
            } else {
                b.side(&inner, 1, true, STONE[0]);
            }
        }
        Kind::Barrier => {
            // Steel in warning stripes, a rim in the wire's colour.
            banded(
                &mut b,
                &at,
                (0.18, trim),
                [[0xF2, 0xC2, 0x3C], [0x2E, 0x30, 0x3C]],
                0.34,
            );
            b.side(&at, 1, true, trim);
        }
        Kind::Wagon => {
            // A goods wagon: wheels in the dark, a body of boards, a band
            // in its signal's colour and a grey roof.
            let (wheels, roof) = (0.3, 0.2);
            let part = |y0: f32, y1: f32, inset: f32| Aabb {
                min: [inset, y0, inset],
                max: [m.size[0] - inset, y1, m.size[2] - inset],
            };
            let dark = [0x26, 0x26, 0x2E];
            b.slab(&part(0.0, wheels, 0.2), dark, dark, dark);
            banded(
                &mut b,
                &part(wheels, m.size[1] - roof, 0.0),
                (0.22, trim),
                [[0xA8, 0x4A, 0x3C], [0x98, 0x40, 0x34]],
                0.36,
            );
            let grey = [0x8E, 0x92, 0xA4];
            b.slab(
                &part(m.size[1] - roof, m.size[1], -0.08),
                grey,
                shade(grey, 0.8),
                shade(grey, 0.7),
            );
        }
        Kind::Robot => {
            let mid = [0.5 * m.size[0], 0.0, 0.5 * m.size[2]];
            let r = 0.5 * m.size[0];
            b.disc(
                [mid[0], 0.05, mid[2]],
                r,
                0.14,
                20,
                [0x2C, 0x2E, 0x3A],
                [0x2C, 0x2E, 0x3A],
            );
            b.disc(
                [mid[0], 0.19, mid[2]],
                r * 0.94,
                0.2,
                20,
                [0x74, 0x78, 0x8E],
                [0x56, 0x5A, 0x6E],
            );
            b.round(
                [mid[0], 0.4, mid[2]],
                [r * 0.52, 0.09, r * 0.52],
                0.09,
                |_, _| [0x92, 0x96, 0xAC],
            );
        }
    }
    b.model
}

/// Planks across the long side of `at`, two browns in turn.
fn chequered_planks(b: &mut Build, at: &Aabb) {
    let long = if at.max[2] - at.min[2] >= at.max[0] - at.min[0] {
        2
    } else {
        0
    };
    let across = 2 - long;
    let y = at.max[1];
    let ends = cuts(at.min[long], at.max[long], 0.5);
    for (n, e) in ends.windows(2).enumerate() {
        let corner = |l: f32, a: f32| {
            let mut p = [0.0, y, 0.0];
            p[long] = l;
            p[across] = a;
            p
        };
        b.quad(
            [
                corner(e[0], at.min[across]),
                corner(e[1], at.min[across]),
                corner(e[1], at.max[across]),
                corner(e[0], at.max[across]),
            ],
            [0.0, 1.0, 0.0],
            WOOD[n % 2],
        );
    }
}

// ----- Those who walk about -----

/// One who walks about, its feet on the origin and its nose towards +z,
/// in white and greys for the page to tint with the colour of the place.
pub fn critter(kind: MobKind) -> Model {
    let mut b = Build::new();
    let light: Rgb = [0xFF, 0xFF, 0xFF];
    let dark: Rgb = [0x8C, 0x8C, 0x8C];
    let foot: Rgb = [0x5A, 0x5A, 0x5A];
    match kind {
        MobKind::Walker => {
            // Low and round, spines on its back, four feet.
            b.round([0.0, 0.44, 0.0], [0.44, 0.34, 0.5], 0.33, |p, _| {
                if p[1] < -0.1 {
                    dark
                } else {
                    light
                }
            });
            for (x, z) in [
                (0.0, -0.3),
                (-0.22, -0.12),
                (0.22, -0.12),
                (0.0, 0.02),
                (-0.2, 0.16),
                (0.2, 0.16),
            ] {
                let lean = shift([x, 0.66, z]);
                b.with(mul(&lean, &turn_x(-0.5)), |b| {
                    b.cone([0.0; 3], 0.11, 0.3, 6, dark, foot);
                });
            }
            for (x, z) in [(-0.26, 0.28), (0.26, 0.28), (-0.26, -0.28), (0.26, -0.28)] {
                b.disc([x, 0.0, z], 0.12, 0.14, 8, foot, foot);
            }
        }
        MobKind::Chaser => {
            // An egg on two feet, a crest and a tail.
            b.round([0.0, 0.52, 0.0], [0.4, 0.42, 0.44], 0.38, |p, _| {
                if p[1] < -0.12 {
                    dark
                } else {
                    light
                }
            });
            for x in [-0.14f32, 0.0, 0.14] {
                b.cone([x, 0.88, -0.05], 0.09, 0.26, 6, dark, foot);
            }
            b.with(mul(&shift([0.0, 0.5, -0.4]), &turn_x(-1.0)), |b| {
                b.cone([0.0; 3], 0.16, 0.36, 6, light, dark);
            });
            for x in [-0.2f32, 0.2] {
                b.disc([x, 0.0, 0.08], 0.13, 0.12, 8, foot, foot);
            }
        }
        MobKind::Tall => {
            // Three lumps on each other, and two arms.
            b.round([0.0, 0.56, 0.0], [0.6, 0.56, 0.6], 0.5, |_, _| light);
            b.round([0.0, 1.38, 0.0], [0.47, 0.44, 0.47], 0.4, |_, _| light);
            b.round([0.0, 1.98, 0.0], [0.36, 0.32, 0.36], 0.3, |_, _| light);
            for side in [-1.0f32, 1.0] {
                b.with(
                    mul(&shift([side * 0.4, 1.5, 0.0]), &turn_z(-side * 0.9)),
                    |b| {
                        b.disc([0.0; 3], 0.05, 0.62, 5, foot, foot);
                    },
                );
            }
        }
    }
    b.model
}

/// The face of one who walks about: its eyes and its nose, in their own
/// colours.
pub fn critter_face(kind: MobKind) -> Model {
    let mut b = Build::new();
    let (y, z, apart, size) = match kind {
        MobKind::Walker => (0.5, 0.44, 0.17, 0.085),
        MobKind::Chaser => (0.66, 0.38, 0.15, 0.08),
        MobKind::Tall => (2.04, 0.31, 0.14, 0.075),
    };
    for side in [-1.0f32, 1.0] {
        b.lump([side * apart, y, z], [size; 3], [0xFF, 0xFF, 0xFF]);
        b.lump(
            [side * apart, y - 0.005, z + size * 0.62],
            [size * 0.55; 3],
            [0x1A, 0x18, 0x1E],
        );
    }
    match kind {
        MobKind::Walker => b.lump([0.0, 0.4, 0.52], [0.07, 0.06, 0.07], [0x2A, 0x22, 0x26]),
        MobKind::Chaser => {
            b.with(mul(&shift([0.0, 0.54, 0.38]), &turn_x(1.5)), |b| {
                b.cone(
                    [0.0; 3],
                    0.1,
                    0.26,
                    6,
                    [0xF4, 0x9A, 0x2A],
                    [0xE0, 0x7C, 0x1C],
                );
            });
        }
        MobKind::Tall => {
            b.with(mul(&shift([0.0, 1.94, 0.32]), &turn_x(1.5)), |b| {
                b.cone(
                    [0.0; 3],
                    0.07,
                    0.32,
                    6,
                    [0xF4, 0x8A, 0x2A],
                    [0xE0, 0x6C, 0x1C],
                );
            });
            for y in [1.2f32, 1.42, 1.64] {
                b.lump([0.0, y, 0.45], [0.055; 3], [0x2A, 0x22, 0x26]);
            }
        }
    }
    b.model
}

/// The hat of one that is a dog's own: white, for the page to tint with
/// the dog's colour. It stands on the origin.
pub fn hat() -> Model {
    let mut b = Build::new();
    b.disc([0.0; 3], 0.3, 0.05, 12, [0xFF; 3], [0xE0; 3]);
    b.cone([0.0, 0.05, 0.0], 0.2, 0.42, 10, [0xFF; 3], [0xFF; 3]);
    b.lump([0.0, 0.5, 0.0], [0.07; 3], [0xFF; 3]);
    b.model
}

// ----- The boss -----

/// The largest robot, its underside on the origin and its front towards
/// +z; 2.48 tall, and the button makes it 2.6.
pub fn boss() -> Model {
    let mut b = Build::new();
    let r = crate::world::BOSS_HALF;
    let (black, steel, pale): (Rgb, Rgb, Rgb) =
        ([0x26, 0x28, 0x34], [0x6E, 0x74, 0x8C], [0x9A, 0xA0, 0xB6]);
    b.disc([0.0, 0.06, 0.0], r, 0.42, 24, black, black);
    b.disc(
        [0.0, 0.48, 0.0],
        r * 0.95,
        1.1,
        24,
        steel,
        [0x58, 0x5E, 0x76],
    );
    b.disc([0.0, 1.58, 0.0], r * 0.86, 0.5, 24, pale, steel);
    b.disc(
        [0.0, 2.08, 0.0],
        r * 0.7,
        0.4,
        24,
        steel,
        [0x58, 0x5E, 0x76],
    );
    // A bumper at its front, in warning stripes, and a mouth.
    for (n, a) in [-0.6f32, -0.36, -0.12, 0.12, 0.36, 0.6]
        .into_iter()
        .enumerate()
    {
        let c = if n % 2 == 0 {
            [0xF2, 0xC2, 0x3C]
        } else {
            [0x2E, 0x30, 0x3C]
        };
        b.with(turn_y_about(a), |b| {
            let plate = Aabb {
                min: [-0.17, 0.5, r * 0.95 - 0.02],
                max: [0.17, 0.82, r * 0.95 + 0.07],
            };
            b.slab(&plate, c, c, c);
        });
    }
    let mouth = Aabb {
        min: [-0.55, 0.14, r - 0.02],
        max: [0.55, 0.34, r + 0.05],
    };
    b.slab(
        &mouth,
        [0x10, 0x10, 0x16],
        [0x10, 0x10, 0x16],
        [0x10, 0x10, 0x16],
    );
    b.model
}

fn turn_y_about(a: f32) -> M34 {
    math::turn_y(a)
}

/// The button on top of the boss: white, for the page to tint. Its
/// underside is on the origin.
pub fn boss_button() -> Model {
    let mut b = Build::new();
    b.disc([0.0; 3], 0.62, 0.12, 20, [0xFF; 3], [0xD0; 3]);
    b.model
}

/// The lamp on a robot: white, for the page to tint red or green.
pub fn lamp() -> Model {
    let mut b = Build::new();
    b.lump([0.0, 0.0, 0.0], [0.13, 0.08, 0.13], [0xFF; 3]);
    b.model
}

/// A button's frame, lying on the ground about the origin.
pub fn plate_frame() -> Model {
    let mut b = Build::new();
    let c = [0x4A, 0x4E, 0x62];
    b.slab(
        &Aabb {
            min: [-0.9, 0.0, -0.9],
            max: [0.9, 0.05, 0.9],
        },
        c,
        shade(c, 0.8),
        c,
    );
    b.model
}

/// A button's cap: white, for the page to tint in its wire's colour.
pub fn plate_cap() -> Model {
    let mut b = Build::new();
    b.round([0.0, 0.1, 0.0], [0.7, 0.07, 0.7], 0.06, |_, _| [0xFF; 3]);
    b.model
}

/// A bone, about the origin, lying along x.
pub fn bone() -> Model {
    let mut b = Build::new();
    let white = [0xFF, 0xFA, 0xF0];
    b.lump([0.0, 0.0, 0.0], [0.24, 0.065, 0.065], white);
    for (x, y) in [
        (-0.25, 0.075),
        (-0.25, -0.075),
        (0.25, 0.075),
        (0.25, -0.075),
    ] {
        b.lump([x, y, 0.0], [0.095; 3], white);
    }
    b.model
}

/// The mat of a meeting place or of the kennel, lying about the origin:
/// a paw of each dog on it.
pub fn mat(radius: f32, c: Rgb) -> Model {
    let mut b = Build::new();
    b.disc([0.0; 3], radius, 0.04, 28, shade(c, 0.86), shade(c, 0.7));
    b.disc([0.0, 0.04, 0.0], radius * 0.88, 0.012, 28, c, c);
    b.paw([-0.75, 0.052, -0.15], 1.25, colour(Who::Kex));
    b.paw([0.75, 0.052, -0.15], 1.25, colour(Who::Lakrits));
    b.model
}

/// The pole of a meeting place, standing on the origin.
pub fn pole() -> Model {
    let mut b = Build::new();
    b.disc(
        [0.0; 3],
        0.06,
        2.5,
        8,
        [0xE8, 0xE8, 0xF0],
        [0xC8, 0xC8, 0xD6],
    );
    b.lump([0.0, 2.56, 0.0], [0.1; 3], [0xFF, 0xD8, 0x5C]);
    b.model
}

/// A pennant flying towards +x from the origin: white, for the page to
/// tint.
pub fn pennant() -> Model {
    let mut b = Build::new();
    let white = [0xFF; 3];
    b.tri(
        [[0.0, 0.0, 0.0], [0.0, 0.62, 0.0], [1.0, 0.31, 0.0]],
        [0.0, 0.0, -1.0],
        white,
    );
    b.model
}

/// The kennel, its door towards -z, standing about the origin.
pub fn kennel() -> Model {
    let mut b = Build::new();
    let wall = [0xF6, 0xE6, 0xC6];
    let (w, h, d) = (1.25, 1.5, 1.1);
    let body = Aabb {
        min: [-w, 0.0, -d],
        max: [w, h, d],
    };
    banded(
        &mut b,
        &body,
        (0.3, shade(wall, 0.96)),
        [wall, shade(wall, 0.92)],
        0.3,
    );
    // The roof: two slopes with their eaves out over the walls.
    let roof = [0xDC, 0x48, 0x3E];
    let (eave, ridge) = (h - 0.12, h + 1.0);
    let (ex, ez) = (w + 0.28, d + 0.25);
    let slope = sqrt(ex * ex + (ridge - eave) * (ridge - eave));
    for side in [-1.0f32, 1.0] {
        let n = [side * (ridge - eave) / slope, ex / slope, 0.0];
        b.quad(
            [
                [side * ex, eave, -ez],
                [0.0, ridge, -ez],
                [0.0, ridge, ez],
                [side * ex, eave, ez],
            ],
            n,
            if side < 0.0 { roof } else { shade(roof, 0.92) },
        );
    }
    // The gables under it.
    for (z, n) in [(-d, -1.0), (d, 1.0)] {
        b.tri(
            [[-w, h, z], [w, h, z], [0.0, ridge - 0.14, z]],
            [0.0, 0.0, n],
            wall,
        );
    }
    // The door, and a bone over it.
    let dark = [0x3A, 0x2A, 0x2A];
    b.quad(
        [
            [-0.5, 0.0, -d - 0.01],
            [0.5, 0.0, -d - 0.01],
            [0.5, 0.85, -d - 0.01],
            [-0.5, 0.85, -d - 0.01],
        ],
        [0.0, 0.0, -1.0],
        dark,
    );
    b.with(
        mul(
            &shift([0.0, 0.85, -d - 0.01]),
            &turn_x(-core::f32::consts::FRAC_PI_2),
        ),
        |b| {
            b.disc([0.0, 0.0, 0.0], 0.5, 0.004, 16, dark, dark);
        },
    );
    b.with(shift([0.0, 1.72, -d - 0.06]), |b| {
        let white = [0xFF, 0xFA, 0xF0];
        b.lump([0.0, 0.0, 0.0], [0.2, 0.05, 0.04], white);
        for (x, y) in [(-0.2, 0.06), (-0.2, -0.06), (0.2, 0.06), (0.2, -0.06)] {
            b.lump([x, y, 0.0], [0.075, 0.075, 0.045], white);
        }
    });
    b.model
}

/// Roses over `zone`, where they stand: a mound of leaves a pace wide,
/// thorns out of it and a flower on top.
pub fn thorns(zone: &Aabb, seed: u32) -> Model {
    let mut b = Build::new();
    let (xs, zs) = (
        cuts(zone.min[0], zone.max[0], 1.0),
        cuts(zone.min[2], zone.max[2], 1.0),
    );
    let mut n = seed;
    for x in xs.windows(2) {
        for z in zs.windows(2) {
            n += 7;
            let (cx, cz) = (0.5 * (x[0] + x[1]), 0.5 * (z[0] + z[1]));
            let y = zone.min[1];
            let leaf = [0x3A, 0x8E, 0x4E];
            b.cone([cx, y, cz], 0.5, 0.55, 7, shade(leaf, 0.85), leaf);
            for k in 0..3 {
                let a = core::f32::consts::TAU * (k as f32 + chance(n + k)) / 3.0;
                let tilt = mul(
                    &shift([cx + sin(a) * 0.2, y + 0.2, cz + cos(a) * 0.2]),
                    &mul(&crate::math::turn_y(a), &turn_x(0.9)),
                );
                b.with(tilt, |b| {
                    b.cone(
                        [0.0; 3],
                        0.06,
                        0.45,
                        4,
                        [0x6A, 0x4A, 0x3A],
                        [0xF6, 0xE8, 0xD8],
                    );
                });
            }
            let bloom: Rgb = if chance(n + 5) < 0.5 {
                [0xF2, 0x5A, 0x7E]
            } else {
                [0xFA, 0xD4, 0xDE]
            };
            b.disc([cx, y + 0.5, cz], 0.17, 0.1, 6, bloom, shade(bloom, 0.85));
        }
    }
    b.model
}

/// What lies under the course: a square of side 2 about the origin,
/// white, for the page to size and tint.
pub fn under() -> Model {
    let c = [0xFF; 3];
    let mut b = Build::new();
    b.quad(
        [
            [-1.0, 0.0, -1.0],
            [1.0, 0.0, -1.0],
            [1.0, 0.0, 1.0],
            [-1.0, 0.0, 1.0],
        ],
        [0.0, 1.0, 0.0],
        c,
    );
    b.model
}

// ----- The dogs -----

/// The parts of a dog: each is its own model, turned about its joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Torso,
    Head,
    Arm,
    Leg,
    Tail,
}

pub const PARTS: [Part; 5] = [Part::Torso, Part::Head, Part::Arm, Part::Leg, Part::Tail];

/// Where a part's joint is in the dog, for the one on the dog's right
/// (+x); the left one is mirrored. The dog stands on the origin and
/// looks along +z.
pub const fn joint(part: Part) -> V3 {
    match part {
        Part::Torso => [0.0, 0.0, 0.0],
        Part::Head => [0.0, 1.05, 0.0],
        Part::Arm => [0.31, 0.99, 0.0],
        Part::Leg => [0.13, 0.455, 0.0],
        Part::Tail => [0.0, 0.52, -0.18],
    }
}

struct Coat {
    fur: Rgb,
    light: Rgb,
    dark: Rgb,
    paws: Rgb,
    nose: Rgb,
}

const fn coat(who: Who) -> Coat {
    match who {
        Who::Kex => Coat {
            fur: [0xF0, 0xC8, 0x8A],
            light: [0xFD, 0xEE, 0xD4],
            dark: [0xB4, 0x72, 0x3E],
            paws: [0xFE, 0xF6, 0xE8],
            nose: [0x40, 0x2C, 0x28],
        },
        Who::Lakrits => Coat {
            fur: [0x40, 0x42, 0x54],
            light: [0xEC, 0xEA, 0xF2],
            dark: [0x2C, 0x2E, 0x3C],
            paws: [0xEC, 0xEA, 0xF2],
            nose: [0x16, 0x16, 0x1E],
        },
    }
}

/// One part of `who`, about its joint.
pub fn dog(who: Who, part: Part) -> Model {
    let mut b = Build::new();
    let coat = coat(who);
    let scarf = colour(who);
    match part {
        Part::Torso => {
            // The chest and belly are light in front.
            b.round([0.0, 0.76, 0.0], [0.25, 0.32, 0.2], 0.17, |p, n| {
                if n[2] > 0.35 && p[0].abs() < 0.17 && p[1] < 0.2 {
                    coat.light
                } else {
                    coat.fur
                }
            });
            // The scarf, with its corner down the back, where the eye
            // is: that is how the two are told apart.
            b.round([0.0, 1.05, 0.0], [0.235, 0.07, 0.2], 0.065, |_, _| scarf);
            b.with(mul(&shift([0.0, 1.0, -0.19]), &turn_x(0.22)), |b| {
                b.tri(
                    [[-0.2, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, -0.3, 0.0]],
                    [0.0, 0.0, -1.0],
                    shade(scarf, 0.92),
                );
            });
        }
        Part::Head => {
            b.round([0.0, 0.22, 0.03], [0.26, 0.21, 0.24], 0.17, |p, n| {
                // Kex has a patch over one eye.
                if who == Who::Kex && p[0] > 0.02 && p[1] > 0.02 && n[2] > -0.2 {
                    coat.dark
                } else {
                    coat.fur
                }
            });
            b.round([0.0, 0.15, 0.3], [0.13, 0.095, 0.11], 0.085, |_, _| {
                coat.light
            });
            b.lump([0.0, 0.2, 0.41], [0.055, 0.042, 0.036], coat.nose);
            for side in [-1.0f32, 1.0] {
                b.lump([side * 0.115, 0.3, 0.262], [0.05, 0.06, 0.022], [0xFF; 3]);
                b.lump(
                    [side * 0.115, 0.295, 0.28],
                    [0.028, 0.036, 0.014],
                    [0x1A, 0x16, 0x1C],
                );
            }
            match who {
                // Ears that hang.
                Who::Kex => {
                    for side in [-1.0f32, 1.0] {
                        b.with(
                            mul(&shift([side * 0.265, 0.37, 0.0]), &turn_z(side * 0.22)),
                            |b| {
                                b.round([0.0, -0.15, 0.0], [0.05, 0.18, 0.12], 0.05, |_, _| {
                                    coat.dark
                                });
                            },
                        );
                    }
                }
                // Ears that stand.
                Who::Lakrits => {
                    for side in [-1.0f32, 1.0] {
                        b.with(
                            mul(&shift([side * 0.16, 0.36, -0.02]), &turn_z(side * -0.2)),
                            |b| {
                                b.cone([0.0; 3], 0.105, 0.3, 4, coat.dark, coat.dark);
                            },
                        );
                    }
                }
            }
        }
        Part::Arm => {
            b.round([0.0, -0.17, 0.0], [0.068, 0.19, 0.078], 0.062, |_, _| {
                coat.fur
            });
            b.lump([0.0, -0.37, 0.012], [0.08, 0.065, 0.09], coat.paws);
        }
        Part::Leg => {
            b.round([0.0, -0.2, 0.0], [0.09, 0.21, 0.1], 0.075, |_, _| coat.fur);
            b.round([0.0, -0.4, 0.04], [0.105, 0.055, 0.15], 0.05, |_, _| {
                coat.paws
            });
        }
        Part::Tail => match who {
            Who::Kex => b.with(turn_x(-0.95), |b| {
                b.round([0.0, 0.0, -0.13], [0.055, 0.055, 0.15], 0.055, |p, _| {
                    if p[2] < -0.05 {
                        coat.light
                    } else {
                        coat.fur
                    }
                });
            }),
            Who::Lakrits => b.with(turn_x(-0.7), |b| {
                b.round([0.0, 0.0, -0.2], [0.045, 0.045, 0.22], 0.045, |p, _| {
                    if p[2] < -0.12 {
                        coat.light
                    } else {
                        coat.fur
                    }
                });
            }),
        },
    }
    b.model
}
