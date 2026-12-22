//! The meadow in morning light: rolling ground out to wooded hills, tens of
//! thousands of blades of grass and flowers in the wind, boulders, an old
//! tree far off, and the three hearts of thorns that wither what is round
//! them.
//!
//! The grass is patches a cell wide, drawn as `MANY` where the eye looks and
//! nowhere else, each patch turned, tall and coloured after its place. It
//! has no ink lines of its own (SPEC-L.17.2).

use alloc::vec::Vec;
use vy_sdk::figure::Things;
use vy_sdk::m3::{self, Glass, Instance, Many, Mesh, Model, ModelId};
use vy_sdk::math::{atan2, ceil, cos, exp, floor, pow, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::shapes::{ball, grid, lathe, ring};
use vy_sdk::space::{
    add, chance, columns, cross, lerp, place, place_sized, scale, sub, unit, IDENTITY, M34, PI,
    TAU, V3,
};

use crate::sim::{self, Fight, HEARTS, V2};
use crate::{GNISTA, HIMMEL, MARK, STRA, TRAD_BILD};

static TRAD: &[u8] = include_bytes!("../res/trad.vyt");
static TRAD_LANGT: &[u8] = include_bytes!("../res/trad-langt.vyt");

/// Towards the sun: a good way up, before him and to the right.
pub(crate) const SUN: V3 = [0.42, 0.95, 0.5];

/// A patch of grass is this wide, and is drawn this far off.
const CELL: f32 = 1.8;
const SEEN: f32 = 38.0;
/// The kinds of patch: grass, daisies and clover, poppies and buttercups,
/// lupins.
const KINDS: usize = 4;
/// The ground's belts, each built in a frame of its own.
const BELTS: u32 = 4;

/// The ground's height: nearly flat where he may walk, hills round it.
pub(crate) fn height(p: V2) -> f32 {
    let [x, z] = p;
    let wave = 0.2 * sin(0.17 * x + 0.7) * cos(0.14 * z - 0.4) + 0.09 * sin(0.31 * x - 0.23 * z);
    let r = sqrt(x * x + z * z);
    if r < 36.0 {
        return wave;
    }
    let k = (r - 36.0) / 30.0;
    let a = atan2(x, z);
    let tall = 5.0 + 1.6 * sin(3.0 * a + 0.8) + 1.1 * sin(5.0 * a + 2.0);
    wave + tall * (1.0 - exp(-1.5 * k * k))
}

/// The point `y` over the ground at `p`.
pub(crate) fn on(p: V2, y: f32) -> V3 {
    [p[0], height(p) + y, p[1]]
}

pub(crate) struct World {
    sky: Option<ModelId>,
    /// The ground, in belts one outside the other.
    ground: Vec<ModelId>,
    /// The withered ground round a heart: discs one within the other.
    scars: Vec<ModelId>,
    patches: Vec<ModelId>,
    vines: Option<ModelId>,
    pub(crate) spikes: Option<ModelId>,
    pub(crate) ball: Option<ModelId>,
    pub(crate) ring: Option<ModelId>,
    /// A disc of radius 1, and a fan as wide as a shadow's blow.
    pub(crate) disc: Option<ModelId>,
    pub(crate) fan: Option<ModelId>,
    boulder: Option<ModelId>,
    trees: Vec<Things<'static>>,
}

fn upload(m: &Model) -> Result<ModelId, VyError> {
    m3::upload(&m.to_bytes())
}

/// One blade: from `at` up `tall`, its tip `lean` to the side, in three
/// pieces so that it bends.
fn blade(m: &mut Model, at: V3, tall: f32, lean: V2, wide: f32, face: f32, rgb: [[u8; 3]; 3]) {
    let side = [0.5 * wide * cos(face), 0.0, 0.5 * wide * sin(face)];
    let point = |u: f32, k: f32| {
        let c = add(at, [lean[0] * u * u, tall * u, lean[1] * u * u]);
        [sub(c, scale(side, k)), add(c, scale(side, k))]
    };
    let ([a, b], [c, d], [e, _]) = (point(0.0, 1.0), point(0.55, 0.75), point(1.0, 0.0));
    let up = [0.0, 1.0, 0.0];
    let v = [
        (a, [0.0, 1.0], rgb[0]),
        (b, [1.0, 1.0], rgb[0]),
        (c, [0.1, 0.45], rgb[1]),
        (d, [0.9, 0.45], rgb[1]),
        (e, [0.5, 0.0], rgb[2]),
    ]
    .map(|(p, uv, c)| m.vertex(p, up, uv, c).unwrap_or(0));
    m.triangle(v[0], v[1], v[3]);
    m.triangle(v[0], v[3], v[2]);
    m.triangle(v[2], v[3], v[4]);
}

fn shaded(rgb: [f32; 3], k: f32) -> [u8; 3] {
    rgb.map(|c| (c * k).clamp(0.0, 255.0) as u8)
}

/// A flower's head.
#[derive(Clone, Copy)]
struct Flower {
    /// From the middle to the petals' tips.
    wide: f32,
    petals: u32,
    /// How far in the notch between two petals goes, and how much of a cup
    /// they make.
    notch: f32,
    cup: f32,
    rgb: [f32; 3],
    middle: [f32; 3],
}

const DAISY: Flower = Flower {
    wide: 0.074,
    petals: 9,
    notch: 0.6,
    cup: 0.0,
    rgb: [252.0, 250.0, 244.0],
    middle: [250.0, 200.0, 56.0],
};
const CLOVER: Flower = Flower {
    wide: 0.05,
    petals: 7,
    notch: 0.72,
    cup: 0.3,
    rgb: [230.0, 134.0, 190.0],
    middle: [248.0, 202.0, 228.0],
};
const POPPY: Flower = Flower {
    wide: 0.098,
    petals: 5,
    notch: 0.86,
    cup: 0.42,
    rgb: [228.0, 62.0, 38.0],
    middle: [58.0, 28.0, 44.0],
};
const BUTTERCUP: Flower = Flower {
    wide: 0.05,
    petals: 5,
    notch: 0.76,
    cup: 0.3,
    rgb: [254.0, 214.0, 62.0],
    middle: [226.0, 162.0, 36.0],
};
const CORNFLOWER: Flower = Flower {
    wide: 0.064,
    petals: 8,
    notch: 0.45,
    cup: 0.15,
    rgb: [104.0, 142.0, 240.0],
    middle: [70.0, 66.0, 168.0],
};

/// A flower's head at `at`, turned towards `up`: a star of petals round a
/// middle.
#[inline(never)]
fn head(m: &mut Model, at: V3, up: V3, flower: &Flower) {
    let Flower {
        wide,
        petals,
        notch,
        cup,
        rgb,
        middle,
    } = *flower;
    let up = unit(up);
    let x = unit(cross([0.0, 0.0, 1.0], up));
    let z = cross(up, x);
    let around = |a: f32, r: f32, y: f32| {
        add(
            add(at, scale(x, r * cos(a))),
            add(scale(z, r * sin(a)), scale(up, y)),
        )
    };
    let mut vertex = |p: V3, rgb: [u8; 3]| m.vertex(p, [0.0, 1.0, 0.0], [0.5; 2], rgb).unwrap_or(0);
    let centre = vertex(at, shaded(rgb, 0.72));
    let rim: Vec<u16> = (0..2 * petals)
        .map(|k| {
            let a = PI * k as f32 / petals as f32;
            let (r, k) = if k % 2 == 0 {
                (1.0, 1.0)
            } else {
                (notch, 0.86)
            };
            vertex(around(a, r * wide, r * cup * wide), shaded(rgb, k))
        })
        .collect();
    let button: [u16; 5] = core::array::from_fn(|k| {
        let a = TAU * k as f32 / 5.0;
        vertex(
            around(a, 0.32 * wide, (0.14 + 0.4 * cup) * wide),
            shaded(middle, 1.0),
        )
    });
    for k in 0..rim.len() {
        m.triangle(centre, rim[k], rim[(k + 1) % rim.len()]);
    }
    for k in 1..4 {
        m.triangle(button[0], button[k], button[k + 1]);
    }
}

/// A patch of the meadow, a cell wide.
#[inline(never)]
fn patch(kind: usize) -> Model {
    let mut m = Model::new();
    let half = 0.5 * CELL + 0.12;
    let spot = |i: u32, k: u32| {
        let j = 1000 * kind as u32 + i;
        [
            half * (2.0 * chance(j, k, 41) - 1.0),
            0.0,
            half * (2.0 * chance(j, k + 1, 41) - 1.0),
        ]
    };
    let n = if kind == 0 { 120 } else { 92 };
    for i in 0..n {
        let j = 1000 * kind as u32 + i;
        let c = |k: u32| chance(j, k, 43);
        let tall = 0.2 + 0.3 * c(1) * c(1) + 0.08 * c(2);
        let a = TAU * c(3);
        let lean = 0.2 * tall + 0.3 * tall * c(4);
        let k = 0.84 + 0.3 * c(5);
        // Some blades a little yellower.
        let warm = 34.0 * c(6);
        blade(
            &mut m,
            spot(i, 7),
            tall,
            [lean * cos(a), lean * sin(a)],
            0.028 + 0.022 * c(9),
            TAU * c(8),
            [
                shaded([42.0 + 0.4 * warm, 98.0, 40.0], k),
                shaded([80.0 + warm, 150.0, 56.0], k),
                shaded([148.0 + warm, 204.0, 88.0], k),
            ],
        );
    }
    const GREEN: [[u8; 3]; 3] = [[62, 116, 46], [92, 146, 58], [120, 170, 72]];
    let mut stem = |i: u32, tall: f32| {
        let at = spot(500 + i, 3);
        let a = TAU * chance(kind as u32 * 100 + i, 5, 47);
        let lean = [0.14 * tall * cos(a), 0.14 * tall * sin(a)];
        blade(&mut m, at, tall, lean, 0.016, a, GREEN);
        (add(at, [lean[0], tall, lean[1]]), a)
    };
    // What grows in it: how many of each, and how tall.
    let grows: &[(Flower, u32, f32)] = match kind {
        1 => &[(DAISY, 12, 0.34), (CLOVER, 8, 0.24), (BUTTERCUP, 3, 0.3)],
        2 => &[(POPPY, 8, 0.4), (BUTTERCUP, 10, 0.28), (DAISY, 3, 0.32)],
        3 => &[(DAISY, 5, 0.3), (CORNFLOWER, 8, 0.34), (CLOVER, 3, 0.24)],
        _ => &[],
    };
    let mut heads = Vec::new();
    let mut i = 0;
    for (flower, n, tall) in grows {
        for _ in 0..*n {
            i += 1;
            let (at, a) = stem(i, tall * (0.85 + 0.5 * chance(i, 1, 51)));
            heads.push((at, [0.55 * cos(a), 1.0, 0.55 * sin(a)], flower));
        }
    }
    let spires: Vec<(V3, u32)> = (0..if kind == 3 { 6 } else { 0 })
        .map(|k| (stem(60 + k, 0.26 + 0.1 * chance(k, 1, 51)).0, k))
        .collect();
    for (at, up, flower) in heads {
        head(&mut m, at, up, flower);
    }
    for (at, i) in spires {
        // A lupin: rings of small flowers up to a point.
        let rgb = [
            [150.0, 122.0, 226.0],
            [112.0, 146.0, 240.0],
            [250.0, 214.0, 104.0],
            [222.0, 134.0, 206.0],
        ][i as usize % 4];
        let rings: [(f32, f32, [u8; 3]); 13] = core::array::from_fn(|k| {
            let u = k as f32 / 12.0;
            let out = if k % 2 == 0 { 0.42 } else { 1.0 };
            let r = 0.062 * (1.0 - 0.82 * u) * out;
            (
                0.42 * u,
                r,
                shaded(rgb, if k % 2 == 0 { 0.62 } else { 1.1 }),
            )
        });
        lathe(&mut m, sub(at, [0.0, 0.05, 0.0]), &rings, 5, 1.0);
    }
    m
}

/// A tube through `points`, each with its thickness, closed at its end,
/// with a spike at every joint.
#[inline(never)]
fn vine(m: &mut Model, points: &[(V3, f32)], seed: u32) {
    const AROUND: usize = 6;
    let mut last: Option<[u16; AROUND]> = None;
    let long = points.len();
    for (i, &(p, r)) in points.iter().enumerate() {
        let from = points[i.saturating_sub(1)].0;
        let to = points[(i + 1).min(long - 1)].0;
        let along = unit(sub(to, from));
        let x = unit(cross(along, [0.31, 0.12, 0.94]));
        let y = cross(along, x);
        let u = i as f32 / (long - 1) as f32;
        let rgb = shaded([66.0 + 38.0 * u, 40.0 + 14.0 * u, 62.0 + 42.0 * u], 1.0);
        let circle = core::array::from_fn(|k| {
            let a = TAU * k as f32 / AROUND as f32;
            let n = add(scale(x, cos(a)), scale(y, sin(a)));
            m.vertex(add(p, scale(n, r)), n, [0.0; 2], rgb).unwrap_or(0)
        });
        if let Some(was) = last {
            for k in 0..AROUND {
                let j = (k + 1) % AROUND;
                m.triangle(was[k], was[j], circle[j]);
                m.triangle(was[k], circle[j], circle[k]);
            }
        }
        last = Some(circle);
        if i == 0 || i + 1 == long {
            continue;
        }
        for s in 0..2u32 {
            let a = TAU * chance(seed * 40 + i as u32, s, 53);
            let n = add(scale(x, cos(a)), scale(y, sin(a)));
            let side = cross(along, n);
            let base = add(p, scale(n, 0.7 * r));
            let far = 0.1 + 1.25 * r;
            let tip = add(base, add(scale(n, far), scale(along, 0.4 * far)));
            let w = 0.42 * r + 0.01;
            let corners = [
                add(base, scale(along, w)),
                add(base, scale(side, w)),
                add(base, scale(along, -w)),
                add(base, scale(side, -w)),
            ];
            for k in 0..4 {
                let (c, d) = (corners[k], corners[(k + 1) % 4]);
                let normal = unit(cross(sub(d, c), sub(tip, c)));
                let v = [(c, [92, 58, 88]), (d, [92, 58, 88]), (tip, [214, 176, 176])]
                    .map(|(p, rgb)| m.vertex(p, normal, [0.0; 2], rgb).unwrap_or(0));
                m.triangle(v[0], v[1], v[2]);
            }
        }
    }
}

/// A heart's vines: up from a ring in the ground, round the heart and out
/// again over it.
fn vines() -> Model {
    let mut m = Model::new();
    for i in 0..9u32 {
        let c = |k: u32| chance(i, k, 57);
        let from = TAU * (i as f32 + 0.6 * c(1)) / 9.0;
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        let tall = 2.3 + 1.3 * c(2);
        let points: Vec<(V3, f32)> = (0..10)
            .map(|k| {
                let u = k as f32 / 9.0;
                let a = from + way * (1.1 + 1.2 * c(3)) * u;
                let r = 1.3 - 1.9 * u * (1.0 - 0.62 * u) + 1.15 * pow(u, 3.0);
                let y = -0.25 + tall * sin(1.9 * u) / sin(1.6);
                let thick = 0.2 * (1.0 - u) * (0.7 + 0.5 * c(4)) + 0.022;
                ([r * cos(a), y, r * sin(a)], thick)
            })
            .collect();
        vine(&mut m, &points, i);
    }
    m
}

/// The thorns that come up where the ground went red: a cluster within a
/// radius of 1, about as tall.
fn spikes() -> Model {
    let mut m = Model::new();
    for i in 0..9u32 {
        let c = |k: u32| chance(i, k, 59);
        let a = TAU * (i as f32 + 0.5 * c(1)) / 8.0;
        let r = if i == 8 { 0.0 } else { 0.35 + 0.45 * c(2) };
        let tall = if i == 8 { 1.3 } else { 0.6 + 0.5 * c(3) };
        let base = [r * cos(a), -0.1, r * sin(a)];
        let points: Vec<(V3, f32)> = (0..4)
            .map(|k| {
                let u = k as f32 / 3.0;
                let out = 0.3 * u * u;
                (
                    add(base, [out * cos(a), tall * u, out * sin(a)]),
                    0.12 * (1.0 - u) + 0.008,
                )
            })
            .collect();
        vine(&mut m, &points, 20 + i);
    }
    m
}

/// A disc over the ground round `c`, out to `wide`.
fn scar(c: V2, wide: f32) -> Model {
    let mut m = Model::new();
    let tight = (wide / 1.4) as u16 + 2;
    grid(&mut m, 32, tight, |u, v| {
        let (a, r) = (TAU * u, wide * v);
        let p = [c[0] + r * cos(a), c[1] + r * sin(a)];
        (on(p, 0.03), [0.0, 1.0, 0.0], [0.0; 2], [255; 3])
    });
    m
}

impl World {
    pub(crate) fn new() -> Self {
        World {
            sky: None,
            ground: Vec::new(),
            scars: Vec::new(),
            patches: Vec::new(),
            vines: None,
            spikes: None,
            ball: None,
            ring: None,
            disc: None,
            fan: None,
            boulder: None,
            trees: Vec::new(),
        }
    }

    /// Builds part `k`, a frame's work at most (SPEC-5.3.3); true when the
    /// world is built.
    pub(crate) fn step(&mut self, k: u32) -> Result<bool, VyError> {
        match k {
            0..BELTS => self.land(k)?,
            4..7 => self.scar(k as usize - 4)?,
            7 => self.boulder()?,
            8 => self.above()?,
            9 => self.vines = Some(upload(&vines())?),
            10 => self.spikes = Some(upload(&spikes())?),
            11 => self.trees()?,
            _ => {
                let kind = self.patches.len();
                self.patches.push(upload(&patch(kind))?);
            }
        }
        Ok(self.patches.len() == KINDS)
    }

    pub(crate) fn upload_step(&mut self) -> Result<bool, VyError> {
        for t in &mut self.trees {
            if !t.ready() {
                t.upload_next()?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[inline(never)]
    fn land(&mut self, belt: u32) -> Result<(), VyError> {
        let mut m = Model::new();
        grid(&mut m, 84, 11, |u, v| {
            // A metre between the rings where he walks, more beyond.
            let v = (belt as f32 + v) / BELTS as f32;
            let r = 44.0 * v + 116.0 * pow(v, 4.0);
            let a = TAU * u;
            let p = [r * sin(a), r * cos(a)];
            let d = 0.4;
            let n = unit([
                height([p[0] - d, p[1]]) - height([p[0] + d, p[1]]),
                2.0 * d,
                height([p[0], p[1] - d]) - height([p[0], p[1] + d]),
            ]);
            // Broad fields of lighter and darker green.
            let k = 0.9
                + 0.07 * sin(0.11 * p[0] + 1.0) * cos(0.09 * p[1])
                + 0.04 * sin(0.23 * p[0] + 0.31 * p[1]);
            (
                on(p, 0.0),
                n,
                [p[0] / 7.0, p[1] / 7.0],
                shaded([222.0, 236.0, 214.0], k),
            )
        });
        self.ground.push(upload(&m)?);
        Ok(())
    }

    fn scar(&mut self, heart: usize) -> Result<(), VyError> {
        for k in 0..4 {
            let wide = 12.0 - 2.3 * k as f32;
            self.scars.push(upload(&scar(HEARTS[heart].0, wide))?);
        }
        Ok(())
    }

    fn boulder(&mut self) -> Result<(), VyError> {
        // A boulder: a ball pressed out of shape.
        let mut m = Model::new();
        grid(&mut m, 16, 10, |u, v| {
            let (a, b) = (TAU * u, PI * v);
            let d = [sin(b) * cos(a), cos(b), sin(b) * sin(a)];
            let r = 1.0 + 0.16 * sin(3.0 * a + 1.0) * sin(b) + 0.12 * sin(4.0 * b + 2.0 * a);
            (
                scale(d, r),
                d,
                [2.0 * u, v],
                // Grey, with moss on top.
                if d[1] > 0.55 {
                    [116, 146, 84]
                } else {
                    shaded([158.0, 160.0, 150.0], 0.8 + 0.2 * d[1])
                },
            )
        });
        self.boulder = Some(upload(&m)?);
        Ok(())
    }

    #[inline(never)]
    fn above(&mut self) -> Result<(), VyError> {
        // The sky: the painted valley four times round, every other one
        // turned about, so that no seam shows.
        let mut m = Model::new();
        grid(&mut m, 64, 26, |u, v| {
            let el = -0.03 + 1.6 * v * v;
            let az = TAU * (u - 0.5);
            let d = [cos(el) * sin(az), sin(el), cos(el) * cos(az)];
            // The painted hills stand up to ten degrees, the sky over them
            // to forty; above that is its blue.
            let up = if el < 0.17 {
                0.24 * (el + 0.03) / 0.2
            } else {
                (0.24 + 0.76 * (el - 0.17) / 0.54).min(1.0)
            };
            let round = 4.0 * u + 0.5;
            let part = round - 2.0 * floor(0.5 * round);
            let across = if part > 1.0 { 2.0 - part } else { part };
            (
                scale(d, 500.0),
                scale(d, -1.0),
                [0.002 + 0.996 * across, 0.998 - 0.996 * up.max(0.0)],
                [255; 3],
            )
        });
        self.sky = Some(upload(&m)?);
        let mut m = Model::new();
        ball(&mut m, 9, 16, [255; 3]);
        self.ball = Some(upload(&m)?);
        let mut m = Model::new();
        ring(&mut m, 0.93, 0.0, TAU, 72, [255; 3]);
        self.ring = Some(upload(&m)?);
        let mut m = Model::new();
        ring(&mut m, 0.0, 0.0, TAU, 40, [255; 3]);
        self.disc = Some(upload(&m)?);
        let mut m = Model::new();
        let half = sim::HALF + 0.15;
        ring(&mut m, 0.18, -half, half, 16, [255; 3]);
        self.fan = Some(upload(&m)?);
        Ok(())
    }

    #[inline(never)]
    fn trees(&mut self) -> Result<(), VyError> {
        let stand = |i: u32, from: f32, to: f32, n: u32| {
            let c = |k: u32| chance(i + 1000 * n, k, 61);
            let a = TAU * (i as f32 + 0.8 * c(1)) / n as f32;
            let r = from + (to - from) * c(2);
            let p = [r * sin(a), r * cos(a)];
            let k = 0.85 + 0.7 * c(3);
            let tint = [0.92 + 0.2 * c(5), 0.94 + 0.12 * c(6), 0.9 + 0.1 * c(7)];
            (place_sized(on(p, -0.12), TAU * c(4), k), tint)
        };
        let near = (0..17).map(|i| stand(i, 38.0, 45.0, 17)).collect();
        let mut far: Vec<(M34, V3)> = (0..46).map(|i| stand(i, 47.0, 62.0, 46)).collect();
        far.extend((0..52).map(|i| stand(i, 63.0, 96.0, 52)));
        self.trees.push(Things::new(TRAD, TRAD_BILD, near)?);
        let mut far = Things::new(TRAD_LANGT, TRAD_BILD, far)?;
        far.lined = false;
        self.trees.push(far);
        // The old one, on its hill far off.
        let old = place_sized([31.0, 3.0, 150.0], 0.6, 8.5);
        let mut old = Things::new(TRAD, TRAD_BILD, [(old, [1.0; 3])].into())?;
        old.lined = false;
        old.casts = false;
        self.trees.push(old);
        Ok(())
    }

    #[inline(never)]
    pub(crate) fn meshes(&self, f: &mut Frame, eye: V3, fight: &Fight) -> Result<(), VyError> {
        if let Some(id) = self.sky {
            let mut sky = Mesh::new(columns(
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                eye,
            ));
            sky.unlit = true;
            sky.casts = false;
            sky.receives = false;
            sky.image = Some(HIMMEL);
            sky.tint = [0.96, 1.04, 1.12];
            f.mesh(id, &sky)?;
        }
        for &id in &self.ground {
            let mut g = Mesh::new(IDENTITY);
            g.image = Some(MARK);
            g.casts = false;
            g.gloss = 0.0;
            f.mesh(id, &g)?;
        }
        for h in &fight.hearts {
            // It shrinks into the ground when it is beaten.
            let k = h.gone.map_or(1.0, |t| 1.0 - t / 0.7);
            if k <= 0.0 {
                continue;
            }
            let shiver = 0.05 * (1.0 - h.struck / 0.25).max(0.0) * sin(70.0 * fight.time);
            let breath = 1.0 + 0.02 * sin(2.4 * fight.time + h.at[0]);
            let at = on(h.at, -2.6 * (1.0 - k));
            if let Some(id) = self.vines {
                let mut v = Mesh::new(place_sized(at, 0.4 + shiver, breath));
                v.gloss = 0.15;
                f.mesh(id, &v)?;
            }
            if let Some(id) = self.ball {
                // The heart itself, glowing, redder the less it has left.
                let left = h.life / sim::HEART_LIFE;
                let beat = 0.5 + 0.5 * sin(if h.awake { 7.0 } else { 3.0 } * fight.time);
                let lit = 0.8 + 0.35 * beat;
                let mut c = Mesh::new(place_sized(
                    add(at, [0.0, 1.35, 0.0]),
                    0.0,
                    0.42 + 0.03 * beat,
                ));
                c.unlit = true;
                c.casts = false;
                c.receives = false;
                c.tint = [
                    1.7 * lit,
                    0.12 + 0.25 * left * lit,
                    (0.3 + 1.1 * left) * lit,
                ];
                f.mesh(id, &c)?;
            }
        }
        Ok(())
    }

    #[inline(never)]
    pub(crate) fn many(
        &self,
        f: &mut Frame,
        (eye, yaw, spread): (V3, f32, f32),
        fight: &Fight,
    ) -> Result<(), VyError> {
        for t in &self.trees {
            t.draw(f)?;
        }
        if let Some(id) = self.boulder {
            let stones: Vec<Instance> = (0..15u32)
                .map(|i| {
                    let c = |k: u32| chance(i, k, 67);
                    let a = TAU * (i as f32 + 0.7 * c(1)) / 15.0;
                    let r = 35.5 + 6.0 * c(2);
                    let s = 0.45 + 0.9 * c(3) * c(3);
                    let p = [r * sin(a), r * cos(a)];
                    let turned = place(on(p, 0.15 * s), TAU * c(4));
                    // Wider than tall.
                    let m = core::array::from_fn(|k| match k % 4 {
                        0 => 1.3 * s * turned[k],
                        1 => 0.75 * s * turned[k],
                        2 => s * turned[k],
                        _ => turned[k],
                    });
                    Instance {
                        matrix: m,
                        tint: [1.0; 3],
                    }
                })
                .collect();
            f.many(
                id,
                &Many {
                    image: None,
                    gloss: 0.0,
                    unlit: false,
                    casts: true,
                    receives: true,
                    lined: true,
                    instances: &stones,
                },
            )?;
        }
        if let Some(id) = self.spikes {
            let up: Vec<Instance> = fight
                .thorns
                .iter()
                .filter(|t| t.t > sim::THORN_WARN)
                .map(|t| {
                    let u = (t.t - sim::THORN_WARN) / sim::THORN_LONG;
                    let k = (u / 0.12).min(1.0) * ((1.0 - u) / 0.3).min(1.0);
                    Instance {
                        matrix: place_sized(on(t.at, -1.5 * (1.0 - k)), t.n as f32, 1.35),
                        tint: [1.2, 1.0, 1.1],
                    }
                })
                .collect();
            if !up.is_empty() {
                f.many(
                    id,
                    &Many {
                        image: None,
                        gloss: 0.1,
                        unlit: false,
                        casts: true,
                        receives: true,
                        lined: true,
                        instances: &up,
                    },
                )?;
            }
        }
        self.grass(f, (eye, yaw, spread), fight)
    }

    /// The patches of the meadow the eye sees; `spread` is the half of its
    /// width over the distance.
    #[inline(never)]
    fn grass(
        &self,
        f: &mut Frame,
        (eye, yaw, spread): (V3, f32, f32),
        fight: &Fight,
    ) -> Result<(), VyError> {
        let mut kinds: [Vec<Instance>; KINDS] = core::array::from_fn(|_| Vec::new());
        let (fx, fz) = (sin(yaw), cos(yaw));
        let middle = [floor(eye[0] / CELL) as i32, floor(eye[2] / CELL) as i32];
        let far = ceil(SEEN / CELL) as i32;
        for j in -far..=far {
            for i in -far..=far {
                let (ci, cj) = (middle[0] + i, middle[1] + j);
                let p = [(ci as f32 + 0.5) * CELL, (cj as f32 + 0.5) * CELL];
                let (dx, dz) = (p[0] - eye[0], p[1] - eye[2]);
                let along = dx * fx + dz * fz;
                let aside = (dx * fz - dz * fx).abs();
                if along < -1.0 || aside > spread * along + 2.4 {
                    continue;
                }
                let off = sqrt(dx * dx + dz * dz);
                if off > SEEN {
                    continue;
                }
                let n = (ci + 512) as u32 * 1024 + (cj + 512) as u32;
                let c = |k: u32| chance(n, k, 71);
                let (dry, fresh) = fight.withered(p);
                // Shorter at the far edge, so that none jumps into sight.
                let mut tall = (0.8 + 0.45 * c(1)) * ((SEEN - off) / 9.0).min(1.0);
                tall *= 1.0 - 0.55 * dry + 0.5 * fresh;
                // Flowers grow in fields of their own kind.
                let field = sin(0.21 * p[0] + 0.6) + sin(0.17 * p[1] - 0.13 * p[0] + 2.0);
                let kind = if dry > 0.15 || c(2) > 0.62 {
                    0
                } else if field > 0.55 {
                    1
                } else if field < -0.6 {
                    2
                } else if c(3) > 0.55 {
                    3
                } else {
                    1 + (c(4) * 2.0) as usize
                };
                // Turned by quarters, so that the cells still meet.
                let q = (c(5) * 4.0) as u32;
                let (s, co) = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][q as usize % 4];
                let at = on(p, 0.0);
                let light = 0.93 + 0.16 * c(6);
                let green = [light, light, 0.96 * light];
                let brown = [0.62 * light, 0.42 * light, 0.62 * light];
                let mut tint = lerp(green, brown, dry);
                tint = add(tint, scale([0.5, 0.55, 0.3], fresh));
                kinds[kind].push(Instance {
                    matrix: [co, 0.0, s, at[0], 0.0, tall, 0.0, at[1], -s, 0.0, co, at[2]],
                    tint,
                });
            }
        }
        for (id, instances) in self.patches.iter().zip(&kinds) {
            if instances.is_empty() {
                continue;
            }
            f.many(
                *id,
                &Many {
                    image: Some(STRA),
                    gloss: 0.0,
                    unlit: false,
                    casts: false,
                    receives: true,
                    lined: false,
                    instances,
                },
            )?;
        }
        Ok(())
    }

    /// The withered ground and what shines in the air.
    pub(crate) fn glass(&self, f: &mut Frame, fight: &Fight) -> Result<(), VyError> {
        for (i, h) in fight.hearts.iter().enumerate() {
            let k = h.gone.map_or(1.0, |t| 1.0 - t / (0.6 * sim::BLOOM));
            if k <= 0.0 {
                continue;
            }
            for id in self.scars.iter().skip(4 * i).take(4) {
                let mut g = Glass::new(IDENTITY, 0.3 * k);
                g.tint = [0.055, 0.03, 0.05];
                f.glass(*id, &g)?;
            }
        }
        Ok(())
    }

    /// The image the sparks are cut from.
    pub(crate) const SPARKS: ResourceId = GNISTA;
}
