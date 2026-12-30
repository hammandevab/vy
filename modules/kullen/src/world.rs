//! What the hill looks like. Where things stand is the rules' to say
//! (`rules::hill`): here they get their models and the ground its pictures.

use alloc::vec::Vec;
use rules::hill::{self, height};
use vy_sdk::figure::{Body, Things};
use vy_sdk::follow::{Shape, Veil};
use vy_sdk::m3::{
    self, Air, Cut, Glass, Instance, Many, Matter, Mesh, Mirror, Model, ModelId, Relief, Sheer,
    Water, Wind,
};
use vy_sdk::math::{cos, floor, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::shapes::{cuboid, grid, lathe, ring};
use vy_sdk::sight::Sight;
use vy_sdk::space::{chance, place, place_sized, stretch, unit, M34, TAU, V3};
use vy_sdk::store::Store;

use crate::{BLADE, EARTH, GRASS, LEAVES, SHALLOWS};

/// How far out the ground is drawn, and in how many pieces it is built.
const WIDE: f32 = 40.0;
const PIECES: u32 = 16;
const CELLS: u16 = 128;
/// Where the sun is: low over the sea to the left of the hill, so that the
/// grass shines through and the shadows are long.
pub(crate) const SUN: V3 = [-0.86, 0.34, 0.30];
/// The sea in rings from the shore out: how far out each goes, metres, and
/// the water's colour there.
const SEA: [(f32, V3); 6] = [
    (10.0, [0.0240, 0.0620, 0.0720]),
    (20.0, [0.0215, 0.0580, 0.0690]),
    (38.0, [0.0190, 0.0540, 0.0660]),
    (70.0, [0.0170, 0.0505, 0.0630]),
    (120.0, [0.0155, 0.0475, 0.0605]),
    (270.0, [0.0140, 0.0450, 0.0580]),
];
/// In how many goes the beach, the far land and the sky are built: what a
/// frame may cost is what a player's frame may cost.
const BEACHES: u32 = 4;
const LANDS: u32 = ISLES.len() as u32 / 2;
const SKIES: u32 = 8;
const SEAS: u32 = 2;
const ROUNDS: u32 = 1 + SEAS + BEACHES + LANDS + SKIES;
/// How far off the sky is.
const SKY: f32 = 285.0;
/// How far it is between two patches of grass, and how far off they are seen.
const APART: f32 = 0.5;
const CLOSE: f32 = 7.0;
const SEEN: f32 = 27.0;

/// A point of the rules' ground, `y` over it.
pub(crate) fn on(p: [f32; 2], y: f32) -> V3 {
    [p[0], height(p) + y, p[1]]
}

/// The sorts of things there are a model for, by the store's names.
const SORTS: [&str; 10] = [
    "ek",
    "guld",
    "ronn",
    "gran",
    "block-ett",
    "block-tva",
    "mur-hel",
    "mur-glugg",
    "mur-bruten",
    "fyr",
];
/// The grass is drawn and left out by squares, this wide and so many each way.
const SQUARE: f32 = 2.6;
const SQUARES: usize = 26;

/// Which square a place is in.
fn square(p: [f32; 2]) -> usize {
    let along = |v: f32| (v / SQUARE + 0.5 * SQUARES as f32).clamp(0.0, SQUARES as f32 - 1.0);
    along(p[1]) as usize * SQUARES + along(p[0]) as usize
}

/// The marks on the ground, [`World::mark`].
pub(crate) const FAN: usize = 0;
pub(crate) const EDGE: usize = 1;
pub(crate) const RING: usize = 2;

/// A piece of wall: how long it is, how high, and which stand in each wall,
/// from the end that stands to the one that has fallen.
const PIECE: V3 = [1.8, 2.92, 0.7];
const PIECED: [&[usize]; 3] = [&[6, 7, 6, 8], &[7, 8], &[6, 8]];

/// The trees' coarser ones, and from how far off they do.
const FAR: [&str; 4] = ["ek-mellan", "guld-mellan", "ronn-mellan", "gran-mellan"];
const COARSE: f32 = 10.0;

/// Something that stands on the hill, and that may stand in the way: what it
/// is drawn with, and the plain form the eye's way is tried against.
struct Thing {
    drawn: Things<'static>,
    /// A coarser one for when it is a way off.
    far: Option<Things<'static>>,
    at: V3,
    /// Which plain form, and where.
    form: Option<(usize, M34)>,
    /// One the rules have nothing of is left out when the eye's way to the
    /// hero goes this near its middle; 0 for never.
    yields: f32,
    /// It is seen or not as the one before it: the rest of a wall.
    joins: bool,
}

#[derive(Default)]
pub(crate) struct World {
    ground: Vec<ModelId>,
    sky: Vec<ModelId>,
    /// The sun's own face, the land on the other side of the water, and the
    /// water in its rings ([`SEA`]).
    sun: Option<ModelId>,
    isles: Vec<ModelId>,
    sea: Vec<ModelId>,
    shallow: Option<ModelId>,
    path: Option<ModelId>,
    beach: Vec<ModelId>,
    leaves: Option<ModelId>,
    /// The plain forms: a tree, a stone, and a wall a metre each way.
    forms: Vec<Shape>,
    things: Vec<Thing>,
    /// The grass, a square of the hill at a time ([`square`]).
    patches: Vec<Vec<Instance>>,
    grass: [Option<ModelId>; 2],
    /// On the ground: a fan as wide as a guard's blow, its edge, and a ring.
    marks: [Option<ModelId>; 3],
    built: u32,
}

/// How many frames it takes.
pub(crate) const STEPS: u32 = PIECES + 5 + ROUNDS + PARTS + STAND;
/// In how many goes the grass is sown.
const PARTS: u32 = 9;
/// How many things the rules have: one a frame, since each goes through its
/// model to find how far it reaches.
const STAND: u32 = (hill::TREES.len() + hill::STONES.len() + hill::WALLS.len()) as u32 + 1;

fn upload(m: &Model) -> Result<ModelId, VyError> {
    m3::upload(&m.to_bytes())
}

fn rgb(c: V3) -> [u8; 3] {
    c.map(|v| v.clamp(0.0, 255.0) as u8)
}

/// Even noise, 0 to 1.
pub(crate) fn noise(x: f32, y: f32, k: u32) -> f32 {
    let (i, j) = (floor(x), floor(y));
    let ease = |v: f32| v * v * (3.0 - 2.0 * v);
    let (u, v) = (ease(x - i), ease(y - j));
    let at = |a: f32, b: f32| chance((i + a) as i32 as u32, (j + b) as i32 as u32, k);
    let low = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * u;
    let high = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * u;
    low + (high - low) * v
}

/// How far `p` is from the way from `a` to `b`, seen from above.
fn beside(p: V3, a: V3, b: V3) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let u = ((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / (dx * dx + dz * dz).max(1e-6);
    let u = u.clamp(0.0, 1.0);
    long([a[0] + u * dx - p[0], a[2] + u * dz - p[2]])
}

/// How far `p` is from the path.
fn from_path(p: [f32; 2]) -> f32 {
    let mut best = f32::MAX;
    for w in hill::PATH.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let u = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz);
        let u = u.clamp(0.0, 1.0);
        let (x, z) = (a[0] + u * dx - p[0], a[1] + u * dz - p[1]);
        best = best.min(x * x + z * z);
    }
    sqrt(best)
}

fn long(p: [f32; 2]) -> f32 {
    sqrt(p[0] * p[0] + p[1] * p[1])
}

/// Which way is up from the ground at `p`.
fn slope(p: [f32; 2]) -> V3 {
    let e = 0.35;
    let y = |x: f32, z: f32| height([p[0] + x, p[1] + z]);
    unit([
        (y(-e, 0.0) - y(e, 0.0)) / (2.0 * e),
        1.0,
        (y(0.0, -e) - y(0.0, e)) / (2.0 * e),
    ])
}

/// Whether a tree of the rules is a fir: those by the edge are.
fn is_fir(at: [f32; 2]) -> bool {
    long(at) > 20.5
}

/// The ground's tone: greener and drier in turns, dark under the firs.
fn tone(p: [f32; 2]) -> V3 {
    let dry = noise(0.13 * p[0], 0.13 * p[1], 3) * 0.7 + noise(0.6 * p[0], 0.6 * p[1], 4) * 0.3;
    let k = 0.84 + 0.3 * noise(0.31 * p[0], 0.31 * p[1], 5);
    [
        (186.0 + 66.0 * dry) * k,
        (206.0 + 14.0 * dry) * k,
        (190.0 - 20.0 * dry) * k,
    ]
}

/// The shore at the turn `a` (0 at +z, towards +x), `o` metres out of it.
fn off_shore(a: f32, o: f32) -> [f32; 2] {
    let d = [sin(a), cos(a)];
    let r = hill::shore(d) + o;
    d.map(|v| v * r)
}

/// The sand round the island: dry by the grass, wet where the sea has been.
fn beach(part: u32) -> Model {
    let mut m = Model::new();
    const ROUND: u16 = 200;
    let rows = ROUND / BEACHES as u16;
    grid(&mut m, 10, rows, |u, v| {
        let v = (part as f32 + v) / BEACHES as f32;
        // Wide here and narrow there.
        let a = TAU * v;
        let d = [sin(a), cos(a)];
        let wide = 3.1 + 1.5 * noise(3.0 * d[0] + 9.0, 3.0 * d[1] + 9.0, 12);
        let o = -wide + (wide + 3.0) * u;
        let p = off_shore(a, o);
        let wet = ((o + 0.75) / 0.6).clamp(0.0, 1.0);
        let k = 0.86 + 0.24 * noise(0.7 * p[0], 0.7 * p[1], 13);
        let sand = [255.0, 232.0, 196.0].map(|v: f32| v * k * (1.0 - 0.45 * wet));
        // One that is laid on the ground, and not in it.
        let up = 1.2 * LAID;
        (
            [p[0], height(p) + up, p[1]],
            slope(p),
            [0.96 * u, 62.0 * v],
            rgb(sand),
        )
    });
    m
}

/// How far out the `k`th ring of the sea goes at the turn `a`: none of them
/// is a line along the shore.
fn reach(k: usize, a: f32) -> f32 {
    let (d, far) = ([sin(a), cos(a)], SEA[k].0);
    if k + 1 == SEA.len() {
        return far;
    }
    let n = |f: f32, seed: u32| noise(f * d[0] + 40.0, f * d[1] + 40.0, seed);
    far * (0.66 + 0.68 * (0.6 * n(9.0, 17 + k as u32) + 0.4 * n(26.0, 27)))
}

/// The `k`th ring of the sea ([`SEA`]), flat, about the island.
fn ring_of_sea(k: usize) -> Model {
    let mut m = Model::new();
    let last = k + 1 == SEA.len();
    grid(&mut m, 200, if last { 6 } else { 1 }, |u, v| {
        let a = TAU * u;
        // The first goes in under the sand.
        let from = if k == 0 { -1.4 } else { reach(k - 1, a) };
        let o = from + (reach(k, a) - from) * if last { v * v } else { v };
        let p = off_shore(a, o);
        ([p[0], 0.0, p[1]], [0.0, 1.0, 0.0], [0.0; 2], [255; 3])
    });
    m
}

/// How far out the bottom is seen.
const SHALLOW: f32 = 12.0;

/// The shallow water, which lies over the sea ([`SHALLOWS`]): the sand and
/// the green over it, and the foam. The image has more of what is near.
fn shallow() -> Model {
    let mut m = Model::new();
    grid(&mut m, 200, 10, |u, v| {
        // The first row lies in under the sand; the sea's edge is a little
        // within `shore`, where the ground is round.
        let v = (10.0 * v - 1.0) / 9.0;
        let p = off_shore(
            TAU * u,
            if v < 0.0 {
                -1.1
            } else {
                SHALLOW * v * v - 0.42
            },
        );
        let at = [22.0 * u, 0.004 + 0.992 * v.max(0.0)];
        ([p[0], 0.0, p[1]], [0.0, 1.0, 0.0], at, [255; 3])
    });
    m
}

/// What the sky is in the direction `d`: an evening that has just begun.
fn heaven(d: V3) -> V3 {
    let mix = |a: V3, b: V3, u: f32| {
        let u = u.clamp(0.0, 1.0);
        let u = u * u * (3.0 - 2.0 * u);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * u)
    };
    let s = unit(SUN);
    let near = (d[0] * s[0] + d[1] * s[1] + d[2] * s[2]).max(0.0);
    // Warm on the sun's side, and violet on the other.
    let side = 0.5 + 0.5 * (d[0] * s[0] + d[2] * s[2]) / long([s[0], s[2]]);
    let low = mix([186.0, 138.0, 158.0], [255.0, 172.0, 96.0], side);
    let middle = mix([112.0, 112.0, 166.0], [214.0, 142.0, 128.0], side);
    let mut c = mix(low, middle, d[1] / 0.22);
    c = mix(c, [72.0, 98.0, 160.0], (d[1] - 0.10) / 0.42);
    c = mix(c, [32.0, 56.0, 114.0], (d[1] - 0.40) / 0.6);
    // Long clouds lit from below, thin towards the top.
    let (x, z) = (d[0] / (d[1] + 0.16), d[2] / (d[1] + 0.16));
    let n = 0.55 * noise(0.9 * x + 20.0, 2.3 * z + 20.0, 61)
        + 0.3 * noise(2.1 * x + 50.0, 5.1 * z + 50.0, 62)
        + 0.15 * noise(4.7 * x + 90.0, 11.0 * z + 90.0, 63);
    let much = ((n - 0.47) / 0.22).clamp(0.0, 1.0) * ((d[1] - 0.015) / 0.09).clamp(0.0, 1.0);
    let lit = mix(
        [186.0, 134.0, 158.0],
        [255.0, 184.0, 126.0],
        0.2 + 0.8 * side,
    );
    c = mix(c, lit, 0.72 * much);
    // The sun's own shine round it.
    let k8 = near * near;
    let k8 = k8 * k8 * k8 * k8;
    let k64 = k8 * k8 * k8 * k8;
    let k64 = k64 * k64;
    [
        c[0] + 40.0 * k8 + 90.0 * k64,
        c[1] + 24.0 * k8 + 84.0 * k64,
        c[2] + 2.0 * k8 + 60.0 * k64,
    ]
}

/// The sky, a bowl over it all that goes on a little under the sea's edge.
fn sky(part: u32) -> Model {
    let mut m = Model::new();
    grid(&mut m, 128 / SKIES as u16, 40, |u, v| {
        let u = (part as f32 + u) / SKIES as f32;
        let up = -0.10 + 1.67 * v * (0.35 + 0.65 * v);
        let (a, up) = (TAU * u, up.min(0.25 * TAU));
        let d = [cos(up) * sin(a), sin(up), cos(up) * cos(a)];
        let p = d.map(|v| v * SKY);
        (
            p,
            d.map(|v| -v),
            [0.0; 2],
            rgb(heaven([d[0], d[1].max(0.0), d[2]])),
        )
    });
    m
}

/// The sun as one sees it, a little larger than it is.
fn face() -> Model {
    let mut m = Model::new();
    let d = unit(SUN);
    let side = unit([d[2], 0.0, -d[0]]);
    let up = [
        d[1] * side[2] - d[2] * side[1],
        d[2] * side[0] - d[0] * side[2],
        d[0] * side[1] - d[1] * side[0],
    ];
    grid(&mut m, 32, 1, |u, v| {
        let (r, a) = (6.5 * v, TAU * u);
        let p = [0, 1, 2].map(|k| (SKY - 4.0) * d[k] + r * (cos(a) * side[k] + sin(a) * up[k]));
        (p, d.map(|v| -v), [0.0; 2], [255, 240, 206])
    });
    m
}

/// Land on the other side of the water: how far round, how far off, how
/// wide and how high.
const ISLES: [[f32; 4]; 8] = [
    [0.35, 170.0, 52.0, 17.0],
    [0.78, 205.0, 40.0, 26.0],
    [1.75, 150.0, 30.0, 9.0],
    [2.60, 190.0, 60.0, 20.0],
    [3.45, 165.0, 34.0, 12.0],
    [4.05, 215.0, 66.0, 30.0],
    [5.62, 140.0, 24.0, 8.0],
    [5.95, 210.0, 46.0, 22.0],
];

fn isles(part: usize) -> Model {
    let mut m = Model::new();
    for (n, [a, far, wide, high]) in ISLES.into_iter().enumerate().skip(2 * part).take(2) {
        let mid = [far * sin(a), far * cos(a)];
        let n = n as f32;
        // Worn by the sea and the wind: a broad back with a few heights on it.
        let up = |x: f32, z: f32, r: f32| {
            let e = (1.0 - r * r).max(0.0);
            let back = 0.55 * noise(2.2 * x + 7.0 * n, 2.2 * z + 3.0, 71)
                + 0.30 * noise(5.0 * x + 3.0 * n, 5.0 * z, 74)
                + 0.15 * noise(11.0 * x, 11.0 * z + n, 72);
            high * sqrt(e) * (0.10 + 0.55 * e + 0.9 * (back - 0.45) * e)
        };
        grid(&mut m, 30, 9, |u, v| {
            let t = TAU * u;
            let k = 1.0 + 0.24 * sin(2.0 * t + n) + 0.13 * sin(5.0 * t + 2.0 * n);
            let at = |r: f32, t: f32| {
                let (x, z) = (r * sin(t), r * cos(t));
                let y = up(x, z, r) - 0.8;
                [mid[0] + wide * k * x, y, mid[1] + 0.7 * wide * k * z]
            };
            let p = at(v, t);
            let e = 0.06;
            let (a, b) = (at(v + e, t), at(v, t + e / v.max(0.15)));
            let (a, b) = (
                [a[0] - p[0], a[1] - p[1], a[2] - p[2]],
                [b[0] - p[0], b[1] - p[1], b[2] - p[2]],
            );
            let nrm = [
                b[1] * a[2] - b[2] * a[1],
                b[2] * a[0] - b[0] * a[2],
                b[0] * a[1] - b[1] * a[0],
            ];
            let nrm = unit(if nrm[1] < 0.0 { nrm.map(|v| -v) } else { nrm });
            let fall = 1.0 - nrm[1];
            let green = (1.0 - 2.0 * fall).clamp(0.0, 1.0)
                * (0.4 + 0.6 * noise(8.0 * sin(t), 5.0 * v + cos(t), 73));
            let c = [
                122.0 - 34.0 * green,
                112.0 + 4.0 * green,
                108.0 - 46.0 * green,
            ];
            (p, nrm, [u, v], rgb(c))
        });
    }
    m
}

fn ground(piece: u32) -> Model {
    let mut m = Model::new();
    let rows = CELLS / PIECES as u16;
    let wide = 2.0 * WIDE;
    grid(&mut m, CELLS, rows, |u, v| {
        let v = (piece as f32 + v) / PIECES as f32;
        // Closer together where one walks.
        let even = |v: f32| {
            let v = 2.0 * v - 1.0;
            WIDE * v * (0.55 + 0.45 * v * v)
        };
        let _ = wide;
        let p = [even(u), even(v)];
        (
            [p[0], height(p), p[1]],
            slope(p),
            [p[0] / 2.4, p[1] / 2.4],
            rgb(tone(p)),
        )
    });
    m
}

/// How much over the ground the path and the leaves lie.
const LAID: f32 = 0.022;

/// The path as a band along the rules' way, and round the beacon.
fn path() -> Model {
    let mut m = Model::new();
    const HALF: f32 = 1.55;
    let mut along = 0.0;
    let mut last: Option<[u16; 9]> = None;
    let mut before: Option<[f32; 2]> = None;
    let legs: Vec<[f32; 2]> = {
        // The bends made round: each point is the mean of the way round it.
        let mut points = Vec::new();
        for w in hill::PATH.windows(2) {
            for k in 0..12 {
                let u = k as f32 / 12.0;
                points.push([
                    w[0][0] + (w[1][0] - w[0][0]) * u,
                    w[0][1] + (w[1][1] - w[0][1]) * u,
                ]);
            }
        }
        points.push(hill::PATH[hill::PATH.len() - 1]);
        (0..points.len())
            .map(|i| {
                let (a, b) = (i.saturating_sub(4), (i + 4).min(points.len() - 1));
                let n = (b - a + 1) as f32;
                let sum = points[a..=b]
                    .iter()
                    .fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
                [sum[0] / n, sum[1] / n]
            })
            .collect()
    };
    let row = |m: &mut Model,
               mid: [f32; 2],
               side: [f32; 2],
               v: f32,
               half: f32,
               from: f32,
               last: &mut Option<[u16; 9]>| {
        let mut now = [0u16; 9];
        for (k, id) in now.iter_mut().enumerate() {
            let u = from + (1.0 - from) * k as f32 / 8.0;
            let far = (2.0 * u - 1.0) * half;
            let p = [mid[0] + side[0] * far, mid[1] + side[1] * far];
            let k = 0.8 + 0.3 * noise(0.5 * p[0], 0.5 * p[1], 9);
            let up = slope(p);
            *id = m
                .vertex(
                    [p[0], height(p) + LAID, p[1]],
                    up,
                    [u, v],
                    rgb([232.0 * k, 222.0 * k, 206.0 * k]),
                )
                .unwrap_or(0);
        }
        if let Some(was) = last {
            for k in 0..8 {
                m.triangle(was[k], now[k], was[k + 1]);
                m.triangle(was[k + 1], now[k], now[k + 1]);
            }
        }
        *last = Some(now);
    };
    for i in 0..legs.len() {
        let (a, b) = (legs[i.saturating_sub(1)], legs[(i + 1).min(legs.len() - 1)]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = long(d).max(1e-4);
        if let Some(p) = before {
            along += long([legs[i][0] - p[0], legs[i][1] - p[1]]);
        }
        before = Some(legs[i]);
        row(
            &mut m,
            legs[i],
            [d[1] / l, -d[0] / l],
            along / 3.1,
            HALF,
            0.0,
            &mut last,
        );
    }
    // Trodden all round the beacon: out from the middle, half the band.
    last = None;
    for i in 0..=36 {
        let a = TAU * i as f32 / 36.0;
        row(
            &mut m,
            [0.0; 2],
            [sin(a), cos(a)],
            6.0 * i as f32 / 36.0,
            3.6,
            0.5,
            &mut last,
        );
    }
    m
}

/// What has fallen from the trees with leaves, round their feet.
fn fallen() -> Model {
    let mut m = Model::new();
    for (n, (at, size)) in hill::TREES.iter().enumerate().filter(|(_, t)| !is_fir(t.0)) {
        let (r, a) = (3.4 * size, n as f32 * 1.3);
        let (s, c) = (sin(a), cos(a));
        let tint = [[210, 200, 150], [255, 226, 150], [255, 170, 128]][n % 3];
        grid(&mut m, 10, 10, |u, v| {
            let (x, z) = ((2.0 * u - 1.0) * r, (2.0 * v - 1.0) * r);
            let p = [at[0] + c * x + s * z, at[1] - s * x + c * z];
            ([p[0], height(p) + 1.4 * LAID, p[1]], slope(p), [u, v], tint)
        });
    }
    m
}

/// The plain form of a tree of size 1: its trunk and its crown.
fn tree() -> Model {
    let mut m = Model::new();
    let r = hill::TRUNK;
    lathe(
        &mut m,
        [0.0; 3],
        &[(-0.4, r, [0; 3]), (2.2, 0.6 * r, [0; 3])],
        6,
        0.0,
    );
    lathe(
        &mut m,
        [0.0; 3],
        &[(2.4, 0.4, [0; 3]), (3.6, 1.9, [0; 3]), (6.4, 0.0, [0; 3])],
        7,
        0.0,
    );
    m
}

/// The plain form of a stone of radius 1.
fn stone() -> Model {
    let mut m = Model::new();
    grid(&mut m, 8, 5, |u, v| {
        let (up, round) = (0.5 * TAU * v, TAU * u);
        let n = [sin(up) * cos(round), cos(up), sin(up) * sin(round)];
        ([n[0], 0.72 * n[1] + 0.25, n[2]], n, [u, v], [0; 3])
    });
    m
}

/// A patch of grass: `cards` small pictures of it that stand across each
/// other, and before them `blades` that are bodies of their own, which each
/// stand up, lean and end in a point.
fn patch(cards: u32, blades: u32) -> Model {
    let mut m = Model::new();
    for i in 0..cards {
        let c = |k: u32| chance(i, k, 41 + cards);
        let a = 0.5 * TAU * (i as f32 + 0.6 * c(1)) / cards as f32;
        let (along, lean) = ([cos(a), sin(a)], 0.10 * (c(2) - 0.5));
        let mid = [0.5 * APART * (c(3) - 0.5), 0.5 * APART * (c(4) - 0.5)];
        let (half, tall) = (0.72 * APART, 0.27 + 0.05 * c(5));
        // Lit as the ground it stands on, or it would be a fence.
        let n = unit([-0.16 * along[1], 1.0, 0.16 * along[0]]);
        let row = 0.5 * (i % 2) as f32;
        let mut v = |s: f32, up: f32| {
            let p = [
                mid[0] + s * half * along[0] - up * lean * along[1],
                up * tall - 0.02,
                mid[1] + s * half * along[1] + up * lean * along[0],
            ];
            let shade = [255.0 * (0.80 + 0.20 * up); 3];
            m.vertex(p, n, [0.51 + 0.47 * s, row + 0.496 - 0.47 * up], rgb(shade))
                .unwrap_or(0)
        };
        let q = [v(-1.0, 0.0), v(1.0, 0.0), v(-1.0, 1.0), v(1.0, 1.0)];
        m.triangle(q[0], q[1], q[2]);
        m.triangle(q[2], q[1], q[3]);
    }
    for i in 0..blades {
        let c = |k: u32| chance(i, k, 51 + blades);
        let a = TAU * c(1);
        let (out, side) = ([sin(a), cos(a)], [cos(a), -sin(a)]);
        let foot = [(c(2) - 0.5) * 1.25 * APART, (c(3) - 0.5) * 1.25 * APART];
        let (tall, lean) = (0.17 + 0.17 * c(4), 0.03 + 0.14 * c(5));
        let dry = c(6) * c(6) * c(6);
        let shade = |k: f32| {
            rgb([
                (104.0 + 96.0 * dry) * k,
                (134.0 + 40.0 * dry) * k,
                (48.0 + 48.0 * dry) * k,
            ])
        };
        let at = |up: f32, far: f32, w: f32| {
            [
                foot[0] + out[0] * far + side[0] * w,
                up,
                foot[1] + out[1] * far + side[1] * w,
            ]
        };
        let n = unit([0.45 * out[0], 1.0, 0.45 * out[1]]);
        let w = 0.0056 * (0.7 + 0.6 * c(7));
        // The white corner of the picture: a blade has its own colours.
        let mut v = |p: V3, c: [u8; 3]| m.vertex(p, n, [0.008; 2], c).unwrap_or(0);
        let foot = [
            v(at(-0.03, 0.0, w), shade(0.42)),
            v(at(-0.03, 0.0, -w), shade(0.42)),
        ];
        let mid = [
            v(at(0.55 * tall, 0.3 * lean, 0.8 * w), shade(0.92)),
            v(at(0.55 * tall, 0.3 * lean, -0.8 * w), shade(0.92)),
        ];
        let tip = v(at(tall, lean, 0.0), shade(1.28));
        for t in [
            [foot[0], foot[1], mid[0]],
            [mid[0], foot[1], mid[1]],
            [mid[0], mid[1], tip],
        ] {
            m.triangle(t[0], t[1], t[2]);
        }
    }
    m
}

/// `m` leaned the way the ground does at `p`.
fn leaned(mut m: M34, p: [f32; 2]) -> M34 {
    let e = 0.5;
    let y = height(p);
    let sx = (height([p[0] + e, p[1]]) - y) / e;
    let sz = (height([p[0], p[1] + e]) - y) / e;
    for k in 0..3 {
        m[4 + k] += sx * m[k] + sz * m[8 + k];
    }
    m
}

/// `m` made `s` times as large, a number for each of its own ways.
fn sized(mut m: M34, s: V3) -> M34 {
    for row in 0..3 {
        for k in 0..3 {
            m[row * 4 + k] *= s[k];
        }
    }
    m
}

impl World {
    /// The next piece of it; true when there is no more to build.
    #[inline(never)]
    pub(crate) fn builds(&mut self, store: &Store) -> Result<bool, VyError> {
        match self.built {
            k if k < PIECES => self.ground.push(upload(&ground(k))?),
            k if k == PIECES => {
                // The guards' map of the hill is made here, and not in the
                // frame when the first of them has somebody to go to.
                hill::WAYS.get();
                self.path = Some(upload(&path())?);
            }
            k if k == PIECES + 1 => {
                let mut wall = Model::new();
                cuboid(&mut wall, [-1.0, 0.0, -1.0], [1.0; 3], [0; 3], 0.0);
                self.leaves = Some(upload(&fallen())?);
                self.forms = [tree(), stone(), wall]
                    .iter()
                    .map(|m| Shape::of(&m.to_bytes()))
                    .collect();
            }
            k if k < PIECES + 2 + ROUNDS => self.surrounds(store, k - PIECES - 2)?,
            k if k < PIECES + 2 + ROUNDS + STAND => {
                self.stands(store, (k - PIECES - 2 - ROUNDS) as usize)?;
            }
            k if k == PIECES + 2 + ROUNDS + STAND => {
                self.grass = [Some(upload(&patch(4, 14))?), Some(upload(&patch(3, 0))?)];
            }
            k if k < PIECES + 3 + ROUNDS + STAND + PARTS => {
                self.grows(k - PIECES - 3 - ROUNDS - STAND);
            }
            k if k < STEPS => {
                let mut m = Model::new();
                ring(&mut m, 0.15, -1.1, 1.1, 24, [255; 3]);
                self.marks[FAN] = Some(upload(&m)?);
                let mut m = Model::new();
                ring(&mut m, 0.965, -1.1, 1.1, 24, [255; 3]);
                self.marks[EDGE] = Some(upload(&m)?);
                let mut m = Model::new();
                ring(&mut m, 0.9, 0.0, TAU, 40, [255; 3]);
                self.marks[RING] = Some(upload(&m)?);
                self.sun = Some(upload(&face())?);
            }
            _ => return Ok(true),
        }
        self.built += 1;
        Ok(self.built == STEPS)
    }

    /// How much of it is there.
    pub(crate) fn share(&self) -> f32 {
        self.built as f32 / STEPS as f32
    }

    /// The `which`th thing where the rules have it.
    fn stands(&mut self, store: &Store, which: usize) -> Result<(), VyError> {
        let body = |k: usize| -> Result<Body<'static>, VyError> {
            store.body(SORTS[k]).ok_or(VyError::Resource)
        };
        let many = |n: usize, k: u32| chance(n as u32, k, 21);
        let mut put =
            |kind: usize, at: M34, tint: V3, form: Option<(usize, M34)>| -> Result<(), VyError> {
                let drawn = Things::of(body(kind)?, alloc::vec![(at, tint)]);
                let far = (kind < 4)
                    .then(|| store.body(FAR[kind]))
                    .flatten()
                    .map(|b| Things::of(b, alloc::vec![(at, tint)]));
                self.things.push(Thing {
                    drawn,
                    far,
                    at: [at[3], at[7], at[11]],
                    form,
                    yields: 0.0,
                    joins: (6..9).contains(&kind) && form.is_none(),
                });
                Ok(())
            };
        let (trees, stones, walls) = (hill::TREES.len(), hill::STONES.len(), hill::WALLS.len());
        if let Some((n, (p, size))) = hill::TREES.iter().enumerate().nth(which) {
            let (kind, high) = if is_fir(*p) {
                (3, 8.6 * size)
            } else {
                (n % 3, 7.4 * size)
            };
            let turn = 2.3 * n as f32;
            let k = 0.9 + 0.2 * many(n, 2);
            put(
                kind,
                place_sized(on(*p, -0.08), turn, high),
                [k; 3],
                Some((0, place_sized(on(*p, 0.0), turn, *size))),
            )?;
        }
        if let Some((n, (p, wide))) = which
            .checked_sub(trees)
            .and_then(|k| hill::STONES.iter().enumerate().nth(k))
        {
            let turn = 1.7 * n as f32;
            let w = 1.62 * wide;
            put(
                4 + n % 2,
                sized(place(on(*p, -0.22 * wide), turn), [w, 1.05 * w, 1.1 * w]),
                [0.95 + 0.1 * many(n, 5); 3],
                Some((1, place_sized(on(*p, 0.0), turn, *wide))),
            )?;
        }
        if let Some((n, (p, half))) = which
            .checked_sub(trees + stones)
            .and_then(|k| hill::WALLS.iter().enumerate().nth(k))
        {
            let lies = half[0] > half[1];
            let (turn, wide, deep) = if lies {
                (0.0, half[0], half[1])
            } else {
                (
                    if n == 1 { 0.25 * TAU } else { -0.25 * TAU },
                    half[1],
                    half[0],
                )
            };
            // Pieces side by side, whose courses go into each other.
            let pieces = PIECED[n % PIECED.len()];
            let long = 2.0 * wide / pieces.len() as f32;
            let whole = stretch(on(*p, -0.8), [half[0], hill::WALL_HIGH + 0.8, half[1]]);
            for (k, &kind) in pieces.iter().enumerate() {
                let along = (k as f32 + 0.5) * long - wide;
                let mid = on(*p, -0.25);
                let at = [
                    mid[0] + along * cos(turn),
                    mid[1],
                    mid[2] - along * sin(turn),
                ];
                let to = [
                    long / PIECE[0],
                    (hill::WALL_HIGH + 0.75) / PIECE[1],
                    2.0 * deep / PIECE[2],
                ];
                // The eye goes round the wall, not round each piece.
                let form = (k == 0).then_some((2, whole));
                put(kind, sized(place(at, turn), to), [1.0; 3], form)?;
            }
        }
        if which == trees + stones + walls {
            put(9, place(on(hill::TOP, 0.0), 0.6), [1.0; 3], None)?;
        }
        Ok(())
    }

    /// The sea and what stands in it: rocks off the shore, and land far off.
    fn surrounds(&mut self, store: &Store, which: u32) -> Result<(), VyError> {
        match which {
            0 => {
                let c = |n: u32, k: u32| chance(n, k, 33);
                for n in 0..46u32 {
                    let a = TAU * (n as f32 + 0.7 * c(n, 1)) / 46.0;
                    // In clusters, and none where one comes ashore.
                    let d = [sin(a), cos(a)];
                    let many = noise(2.2 * d[0] + 5.0, 2.2 * d[1] + 5.0, 14);
                    if many < 0.42 || d[1] < -0.9 {
                        continue;
                    }
                    let w = 1.1 + 2.7 * c(n, 3) * many;
                    let p = off_shore(a, hill::WADE + 0.8 + 0.95 * w + 3.5 * c(n, 2) * c(n, 6));
                    let foot = [p[0], hill::SEA - 0.45 * w, p[1]];
                    let at = sized(
                        place(foot, a + 1.2 * c(n, 4)),
                        [1.2 * w, (0.75 + 0.5 * c(n, 5)) * w, w],
                    );
                    let name = ["klippa-ett", "klippa-tva"][n as usize % 2];
                    let body = store.body(name).ok_or(VyError::Resource)?;
                    let tint = [0.92 + 0.16 * c(n, 7); 3];
                    let mut drawn = Things::of(body, alloc::vec![(at, tint)]);
                    drawn.lined = false;
                    self.things.push(Thing {
                        drawn,
                        far: None,
                        at: foot,
                        form: None,
                        yields: 0.62 * w,
                        joins: false,
                    });
                }
            }
            1 => {
                for k in 0..SEA.len() {
                    self.sea.push(upload(&ring_of_sea(k))?);
                }
            }
            2 => self.shallow = Some(upload(&shallow())?),
            k if k < 1 + SEAS + BEACHES => {
                self.beach.push(upload(&beach(k - 1 - SEAS))?);
            }
            k if k < 1 + SEAS + BEACHES + LANDS => {
                self.isles
                    .push(upload(&isles((k - 1 - SEAS - BEACHES) as usize))?);
            }
            k => self.sky.push(upload(&sky(k - 1 - SEAS - BEACHES - LANDS))?),
        }
        Ok(())
    }

    /// Grass where nobody has trodden, some of it in each `part`.
    fn grows(&mut self, part: u32) {
        let n = (hill::EDGE / APART) as i32 + 4;
        for i in -n..=n {
            for j in (-n..=n).filter(|j| (j + 999).rem_euclid(PARTS as i32) as u32 == part) {
                let c = |k: u32| chance(i as u32, j as u32, k);
                let p = [
                    APART * (i as f32 + 0.8 * (c(1) - 0.5)),
                    APART * (j as f32 + 0.8 * (c(2) - 0.5)),
                ];
                let far = long(p);
                let dry = -hill::out(p);
                if dry < 2.6 {
                    continue;
                }
                let off = (from_path(p) - 1.05).min(far - 2.75)
                    + 0.5 * (noise(1.3 * p[0], 1.3 * p[1], 6) - 0.5);
                // Where leaves lie, and under the firs, it is thin.
                let mut room = ((dry - 2.4) / 1.6).min(1.0f32);
                for (at, size) in hill::TREES {
                    let d = long([p[0] - at[0], p[1] - at[1]]) / size;
                    room = room.min(if is_fir(at) {
                        (d - 0.5) / 1.4
                    } else {
                        0.25 + (d - 0.6) / 3.0
                    });
                }
                for (at, wide) in hill::STONES {
                    room = room.min(4.0 * (long([p[0] - at[0], p[1] - at[1]]) / wide - 0.9));
                }
                for (at, half) in hill::WALLS {
                    let d = ((p[0] - at[0]).abs() - half[0]).max((p[1] - at[1]).abs() - half[1]);
                    room = room.min(4.0 * (d + 0.05));
                }
                let high = off.min(room).min(1.0);
                if high < 0.12 + 0.3 * c(3) {
                    continue;
                }
                let tint = tone(p).map(|v| v / 208.0);
                let size = (0.6 + 0.5 * high) * (0.8 + 0.5 * noise(0.4 * p[0], 0.4 * p[1], 7));
                if self.patches.is_empty() {
                    self.patches.resize(SQUARES * SQUARES, Vec::new());
                }
                self.patches[square(p)].push(Instance {
                    matrix: leaned(
                        sized(place(on(p, 0.0), TAU * c(4)), [1.0, 1.35 * size, 1.0]),
                        p,
                    ),
                    tint,
                });
            }
        }
    }

    /// Which of them stand between the eye and `what`.
    pub(crate) fn veils(&self, veil: &mut Veil, dt: f32, eye: V3, what: V3) {
        let things: Vec<(M34, &Shape)> = self
            .things
            .iter()
            .filter_map(|t| t.form.map(|(k, at)| (at, &self.forms[k])))
            .collect();
        veil.step(dt, eye, what, &things);
    }

    pub(crate) fn meshes(&self, f: &mut Frame) -> Result<(), VyError> {
        let mut sky = Mesh::new(place([0.0; 3], 0.0));
        (sky.casts, sky.receives) = (false, false);
        for id in &self.isles {
            f.mesh(*id, &sky)?;
        }
        sky.unlit = true;
        for id in &self.sky {
            f.mesh(*id, &sky)?;
        }
        if let Some(id) = self.sun {
            sky.tint = [2.0; 3];
            f.mesh(id, &sky)?;
        }
        for (id, image) in self
            .ground
            .iter()
            .map(|id| (Some(*id), GRASS))
            .chain(self.beach.iter().map(|id| (Some(*id), EARTH)))
            .chain([(self.path, EARTH), (self.leaves, LEAVES)])
        {
            if let Some(id) = id {
                let mut mesh = Mesh::new(place([0.0; 3], 0.0));
                (mesh.casts, mesh.image, mesh.gloss) = (false, Some(image), 0.04);
                if image == EARTH {
                    // Sand, where the sun has been all day.
                    mesh.tint = [1.36, 1.42, 1.50];
                }
                f.mesh(id, &mesh)?;
            }
        }
        Ok(())
    }

    /// What the surfaces are made of: after the look, before what stands on it.
    pub(crate) fn matters(&self, f: &mut Frame, now: f32) -> Result<(), VyError> {
        for (image, depth) in [
            (GRASS, 0.05),
            (EARTH, 0.05),
            (LEAVES, 0.035),
            (crate::STONE, 0.012),
            (crate::CRAG, 0.02),
            (crate::WALL, 0.02),
            (crate::BEACON, 0.01),
            (crate::HERO_IMAGE, 0.012),
            (crate::GUARD_IMAGE, 0.022),
            (crate::SWORD_IMAGE, 0.004),
            (crate::MAUL_IMAGE, 0.012),
        ] {
            f.relief(&Relief { image, depth })?;
        }
        f.air(&Air {
            base: 2.0,
            falloff: 9.0,
        })?;
        for (image, map) in [
            (crate::HERO_IMAGE, crate::HERO_MATTER),
            (crate::GUARD_IMAGE, crate::GUARD_MATTER),
            (crate::BEACON, crate::BEACON_MATTER),
            (crate::SWORD_IMAGE, crate::SWORD_MATTER),
            (crate::MAUL_IMAGE, crate::MAUL_MATTER),
        ] {
            // The embers in a guard's helm and in the maul, and the fire in the hero's lantern.
            let burns = image == crate::GUARD_IMAGE
                || image == crate::MAUL_IMAGE
                || image == crate::HERO_IMAGE;
            f.matter(&Matter {
                image,
                map,
                glow: if burns { 9.0 } else { 0.0 },
            })?;
        }
        for (image, edge) in [
            (EARTH, 0.5),
            (LEAVES, 0.5),
            (BLADE, 0.4),
            (crate::OAK, 0.45),
            (crate::GOLD, 0.45),
            (crate::ROWAN, 0.45),
            (crate::FIR, 0.4),
        ] {
            f.cut(&Cut { image, edge })?;
        }
        // What the sea mirrors.
        f.mirror(&Mirror {
            height: hill::SEA,
            ripple: 26.0,
        })?;
        for (image, amount) in [
            (BLADE, 0.5),
            (crate::OAK, 0.45),
            (crate::GOLD, 0.5),
            (crate::ROWAN, 0.45),
            (crate::FIR, 0.12),
        ] {
            f.sheer(&Sheer { image, amount })?;
        }
        let gust = 0.6 + 0.4 * sin(0.37 * now) * sin(0.23 * now);
        for (image, x) in [
            (BLADE, 0.32 * gust),
            (crate::OAK, 0.010),
            (crate::GOLD, 0.011),
            (crate::ROWAN, 0.010),
            (crate::FIR, 0.006),
        ] {
            f.wind(&Wind {
                image,
                x,
                z: 0.55 * x,
                phase: (1.7 * now) % TAU,
            })?;
        }
        Ok(())
    }

    /// The sea, after everything but the glass. It breathes: the edge of it
    /// goes up the sand and back.
    pub(crate) fn waters(&self, f: &mut Frame, now: f32) -> Result<(), VyError> {
        let breath = 0.035 * sin(0.8 * now) + 0.012 * sin(1.9 * now + 1.0);
        for (k, (id, (_, colour))) in self.sea.iter().zip(SEA).enumerate() {
            // Turn, length, height and speed. The small ones only near by:
            // far off they are less than a pixel, and would sparkle. There
            // the swell is longer, and comes from elsewhere.
            let small = [1.0, 0.75, 0.3, 0.0, 0.0, 0.0][k];
            let out = k.saturating_sub(1) as f32;
            f.water(
                *id,
                &Water {
                    matrix: place([0.0, hill::SEA + breath, 0.0], 0.0),
                    colour,
                    time: now % 1000.0,
                    waves: [
                        [0.5 + 0.3 * out, 21.0 + 5.0 * out, 0.062, 2.4],
                        [1.9 - 0.35 * out, 9.0 + 2.0 * out, 0.036, 1.7],
                        [-0.7, 3.9, 0.026 * small, 1.2],
                        [2.7, 1.6, 0.013 * small, 0.75],
                    ],
                },
            )?;
        }
        if let Some(shallow) = self.shallow {
            // The foam goes a little further up than the water under it.
            let s = 1.0 + 0.0035 * sin(0.8 * now - 0.5);
            let glass = Glass {
                matrix: sized(
                    place([0.0, hill::SEA + breath + 0.012, 0.0], 0.0),
                    [s, 1.0, s],
                ),
                image: Some(SHALLOWS),
                tint: [1.0; 3],
                gloss: 0.25,
                opacity: 1.0,
                unlit: false,
                additive: false,
                receives: true,
            };
            f.glass(shallow, &glass)?;
        }
        Ok(())
    }

    /// Everything that stands on the hill and round it, as far as it is seen.
    pub(crate) fn many(
        &self,
        f: &mut Frame,
        sight: &Sight,
        veil: &Veil,
        (eye, hero): (V3, V3),
        heroes: usize,
    ) -> Result<(), VyError> {
        // Every hero more takes its share of what a frame may cost: the
        // grass ends nearer, and a tree is simple sooner.
        let more = heroes.saturating_sub(1).min(3) as f32;
        let (coarse, seen) = (COARSE - 2.5 * more, SEEN - 3.5 * more);
        // Which plain form it is, counted as `veils` does.
        let mut forms = 0;
        for t in &self.things {
            forms += usize::from(t.form.is_some());
            let shown = if t.form.is_some() || t.joins {
                veil.left(forms - 1) > 0.5
            } else {
                t.yields == 0.0 || beside(t.at, eye, hero) > t.yields
            };
            if shown {
                let d = [t.at[0] - eye[0], t.at[2] - eye[2]];
                match &t.far {
                    Some(far) if long(d) > coarse => far.draw_seen(f, sight)?,
                    _ => t.drawn.draw_seen(f, sight)?,
                }
            }
        }
        // The nearest first, a square at a time: when the list is full it is
        // the farthest that is left out, and not all of it.
        let mut sown: Vec<(f32, usize)> = Vec::new();
        for (k, patches) in self.patches.iter().enumerate() {
            let mid = |n: usize| (n as f32 + 0.5 - 0.5 * SQUARES as f32) * SQUARE;
            let p = [mid(k % SQUARES), mid(k / SQUARES)];
            let d = long([p[0] - eye[0], p[1] - eye[2]]);
            if d < seen && !patches.is_empty() && sight.sees(on(p, 0.15), 0.75 * SQUARE) {
                sown.push((d, k));
            }
        }
        sown.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let first = sown.iter().take_while(|s| s.0 < CLOSE).count();
        self.sows(f, 0, &sown[..first])?;
        self.sows(f, 1, &sown[first..])
    }

    /// The grass of these squares, thick (0) or thin (1).
    fn sows(&self, f: &mut Frame, which: usize, squares: &[(f32, usize)]) -> Result<(), VyError> {
        let Some(id) = self.grass[which] else {
            return Ok(());
        };
        for (_, k) in squares {
            f.many(
                id,
                &Many {
                    image: Some(BLADE),
                    gloss: 0.12,
                    unlit: false,
                    casts: false,
                    receives: true,
                    lined: false,
                    instances: &self.patches[*k],
                },
            )?;
        }
        Ok(())
    }

    /// Light laid on the ground: a fan before a guard that is about to strike,
    /// and a ring round the beacon. `much` of it, 0 to 1.
    pub(crate) fn mark(
        &self,
        f: &mut Frame,
        which: usize,
        (at, yaw, wide): ([f32; 2], f32, f32),
        (tint, much): (V3, f32),
    ) -> Result<(), VyError> {
        let Some(id) = self.marks[which].filter(|_| much > 0.0) else {
            return Ok(());
        };
        // On the ground, or on the water where someone wades.
        let m = if height(at) < hill::SEA {
            place_sized([at[0], hill::SEA + 0.07, at[1]], yaw, wide)
        } else {
            leaned(place_sized(on(at, 0.07), yaw, wide), at)
        };
        let mut glass = Glass::new(m, much.min(1.0));
        glass.tint = tint;
        f.glass(id, &glass)
    }
}
