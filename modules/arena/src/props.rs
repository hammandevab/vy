//! The props of a map (`maps::Prop`, Arena 18): the trees, the cars, the
//! bus, the van, the planters and the hedges of Staden, and the cairns of
//! Skärgården (Arena 31), sculpted as the
//! figures are (`res/make_props.py`, which writes `res/ting.vyp`), and
//! drawn over the solids they are made of in the rules in place of their
//! boxes. And its bikes (Arena 19), which are no solids but lie as the
//! weapons do, and are ridden (`three::Three::bike`).
//!
//! A shape's corners are kept as three short integers, a normal on an
//! octahedron and a colour with its shade in it; it is read from the
//! file straight into what is uploaded, as an agent's part is
//! (`figures::figure_bytes`).

use arena_rules::geo::Solid;
use arena_rules::maps::{look, prop, Map, Prop};

static PACK: &[u8] = include_bytes!("../res/ting.vyp");

/// The shapes in the file, in its order.
pub mod shape {
    pub const TREE_A: usize = 0;
    pub const TREE_B: usize = 1;
    pub const CAR_PAINT: usize = 2;
    pub const CAR_REST: usize = 3;
    pub const BUS_PAINT: usize = 4;
    pub const BUS_REST: usize = 5;
    pub const VAN_PAINT: usize = 6;
    pub const VAN_REST: usize = 7;
    pub const PLANTER: usize = 8;
    pub const HEDGE: usize = 9;
    /// A bike's frame, which is painted, the rest of it, and its cranks
    /// with their pedals, which turn about its axle ([`AXLE`]).
    pub const BIKE_PAINT: usize = 10;
    pub const BIKE_REST: usize = 11;
    pub const BIKE_CRANKS: usize = 12;
    /// A ski, painted, its tip ahead along x; and a pole, from its tip up
    /// y (Arena 30, `res/make_props.py`): on the snow a pair of them, and
    /// its poles, are what a bike is elsewhere.
    pub const SKI: usize = 13;
    pub const POLE: usize = 14;
    /// A cairn of rounded stones (Arena 31): what the archipelago's
    /// cairns about the flag are drawn as.
    pub const CAIRN: usize = 15;
}
/// The near shapes, and after them the same shapes as seen from far off
/// ([`FAR`]): `shape::X + NEAR_SHAPES` is shape X's far one.
pub const NEAR_SHAPES: usize = 16;
pub const SHAPES: usize = 2 * NEAR_SHAPES;
/// How far off, in metres, a prop is drawn as its far shapes: thinned to
/// a third or a fifth (`res/make_props.py`), for every triangle of a mesh
/// costs the frame (SPEC-9.3.4) and the town's props are many.
pub const FAR: f32 = 18.0;

/// A corner in the file: three positions, a normal, a colour.
const CORNER: usize = 11;
/// A piece of hedge, as long as the file has it: a hedge is laid of as
/// many as fit along it, each stretched a little to fill it.
const HEDGE_PIECE: f32 = 1.25;
/// How deep and high the hedge in the file is.
const HEDGE_DEEP: f32 = 0.8;
const HEDGE_HIGH: f32 = 1.0;

/// Where shape `k` is in the file: its first corner, the metres its
/// positions are in, how many corners and triangles.
fn find(k: usize) -> (usize, f32, usize, usize) {
    assert_eq!(&PACK[..4], b"VYP1");
    let mut at = 5;
    for i in 0..usize::from(PACK[4]) {
        let half = f32::from_le_bytes([PACK[at], PACK[at + 1], PACK[at + 2], PACK[at + 3]]);
        let nv = usize::from(u16::from_le_bytes([PACK[at + 4], PACK[at + 5]]));
        let nt = usize::from(u16::from_le_bytes([PACK[at + 6], PACK[at + 7]]));
        if i == k {
            return (at + 8, half, nv, nt);
        }
        at += 8 + nv * CORNER + nt * 6;
    }
    panic!("no shape {k} in res/ting.vyp");
}

/// Shape `k` as it is uploaded (`vy_sdk::m3`'s model bytes).
pub fn prop_bytes(k: usize) -> alloc::vec::Vec<u8> {
    let (at, half, nv, nt) = find(k);
    let mut out = alloc::vec![0u8; 8 + 36 * nv + 6 * nt];
    out[..4].copy_from_slice(&(nv as u32).to_le_bytes());
    out[4..8].copy_from_slice(&((3 * nt) as u32).to_le_bytes());
    let short = |c: usize| f32::from(i16::from_le_bytes([PACK[c], PACK[c + 1]])) / 32767.0 * half;
    for i in 0..nv {
        let c = at + i * CORNER;
        let (x, y) = (f32::from(PACK[c + 6] as i8), f32::from(PACK[c + 7] as i8));
        let z = 127.0 - x.abs() - y.abs();
        let (x, y) = if z < 0.0 {
            (
                (127.0 - y.abs()) * if x >= 0.0 { 1.0 } else { -1.0 },
                (127.0 - x.abs()) * if y >= 0.0 { 1.0 } else { -1.0 },
            )
        } else {
            (x, y)
        };
        let floats = [short(c), short(c + 2), short(c + 4), x, y, z, 0.0, 0.0];
        let dst = &mut out[8 + 36 * i..8 + 36 * (i + 1)];
        for (d, v) in dst[..32].chunks_exact_mut(4).zip(floats) {
            d.copy_from_slice(&v.to_le_bytes());
        }
        dst[32..35].copy_from_slice(&PACK[c + 8..c + 11]);
    }
    let t0 = at + nv * CORNER;
    out[8 + 36 * nv..].copy_from_slice(&PACK[t0..t0 + 6 * nt]);
    out
}

/// The shapes prop `p` is drawn with near, and whether each is painted as
/// its tint: a vehicle is its paint and the rest of it. From far off it is
/// drawn with the far ones of the same ([`NEAR_SHAPES`]).
pub fn shapes_of(p: &Prop) -> &'static [(usize, bool)] {
    match p.kind {
        prop::TREE if p.along_x => &[(shape::TREE_A, false)],
        prop::TREE => &[(shape::TREE_B, false)],
        prop::CAR => &[(shape::CAR_PAINT, true), (shape::CAR_REST, false)],
        prop::BUS => &[(shape::BUS_PAINT, true), (shape::BUS_REST, false)],
        prop::VAN => &[(shape::VAN_PAINT, true), (shape::VAN_REST, false)],
        prop::PLANTER => &[(shape::PLANTER, false)],
        prop::CAIRN => &[(shape::CAIRN, false)],
        _ => &[(shape::HEDGE, false)],
    }
}

/// Whether map `map` has a prop drawn with shape `k`, near or far: a
/// bike's where it has bikes, and a pair of skis' where they are skis,
/// on the snow (Arena 30).
pub fn uses(map: &Map, k: usize) -> bool {
    let snow = map.theme == arena_rules::maps::SNOW_THEME;
    if (shape::BIKE_PAINT..=shape::BIKE_CRANKS).contains(&(k % NEAR_SHAPES)) {
        return !map.bikes.is_empty() && !snow;
    }
    if (shape::SKI..=shape::POLE).contains(&(k % NEAR_SHAPES)) {
        return !map.bikes.is_empty() && snow;
    }
    map.props
        .iter()
        .any(|p| shapes_of(p).iter().any(|&(s, _)| s == k % NEAR_SHAPES))
}

/// Where a bike's cranks turn, in its shapes' frame (`res/make_props.py`:
/// x along the bike, y up, z across it).
pub const AXLE: [f32; 3] = [0.0, 0.30, 0.0];

/// The paints a bike's frame is tinted, by its paint
/// (`weapons::BIKE_PAINTS`): blue, red, green, yellow, white and black;
/// and a pair of skis (`weapons::SKIS`, Arena 30), orange or light blue.
pub fn bike_paint(k: u8) -> [f32; 3] {
    const PAINTS: [[f32; 3]; 8] = [
        [0.16, 0.3, 0.62],
        [0.7, 0.12, 0.1],
        [0.2, 0.44, 0.28],
        [0.86, 0.68, 0.16],
        [0.9, 0.9, 0.88],
        [0.1, 0.1, 0.11],
        [0.95, 0.45, 0.08],
        [0.3, 0.62, 0.92],
    ];
    PAINTS[usize::from(k) % PAINTS.len()]
}

/// Whether the `i`th solid of a map with `props` is a prop's, drawn as
/// its shape and not as a box.
pub fn hidden(props: &[Prop], i: usize) -> bool {
    props.iter().any(|p| {
        let first = usize::from(p.first);
        (first..first + usize::from(p.solids)).contains(&i)
    })
}

/// The colour a vehicle's paint is tinted, by the look of its solids.
pub fn tint_of(l: u8) -> [f32; 3] {
    match l {
        look::CONTAINER_RED => [0.78, 0.16, 0.12],
        look::CONTAINER_BLUE => [0.18, 0.32, 0.66],
        look::CONTAINER_GREEN => [0.24, 0.5, 0.3],
        _ => [0.85, 0.85, 0.85],
    }
}

/// The box prop `p` of `map` fills, in metres: its least and most x and
/// y of the rules, and the ground it stands on.
fn bounds(map: &Map, p: &Prop) -> ([f32; 2], [f32; 2], f32) {
    let first = usize::from(p.first);
    let of: &[Solid] = &map.solids[first..first + usize::from(p.solids)];
    let m = crate::models::metres;
    let x0 = of.iter().map(|s| s.x0).min().unwrap_or(0);
    let x1 = of.iter().map(|s| s.x1).max().unwrap_or(0);
    let y0 = of.iter().map(|s| s.y0).min().unwrap_or(0);
    let y1 = of.iter().map(|s| s.y1).max().unwrap_or(0);
    let z0 = of.iter().map(|s| s.z0).min().unwrap_or(0);
    ([m(x0), m(x1)], [m(y0), m(y1)], m(z0))
}

/// What prop `p` of `map` can be seen in, in the page's frame (y up): a
/// ball about its shape and the shadow it casts on the ground it stands
/// on, away from `sun` (the way to the sun, a unit long): a prop out of
/// sight still casts its shadow where it is seen (granskning 0087, fynd
/// 2). Its middle and its radius.
pub fn reach(map: &Map, p: &Prop, sun: [f32; 3]) -> ([f32; 3], f32) {
    let (x, y, z) = bounds(map, p);
    let (w, d) = (x[1] - x[0], y[1] - y[0]);
    let high = match p.kind {
        prop::TREE => 5.5,
        prop::BUS => 3.2,
        prop::VAN => 2.8,
        prop::CAR => 1.6,
        prop::CAIRN => 2.4,
        _ => 1.3,
    };
    let mid = [(x[0] + x[1]) / 2.0, z + high / 2.0, (y[0] + y[1]) / 2.0];
    let r = libm::sqrtf(w * w + d * d + high * high) / 2.0 + 0.5;
    with_shadow(mid, r, z, high, sun)
}

/// A ball about something `high` that stands on the ground `z` with its
/// middle at `mid`, within `r` of it, grown to hold the shadow its top
/// casts away from `sun` (the way to it, a unit long) too: the sun no
/// lower than a tenth up.
pub fn with_shadow(mid: [f32; 3], r: f32, z: f32, high: f32, sun: [f32; 3]) -> ([f32; 3], f32) {
    let up = sun[1].max(0.1);
    let tip = [mid[0] - sun[0] / up * high, z, mid[2] - sun[2] / up * high];
    let half = [
        (tip[0] - mid[0]) / 2.0,
        (tip[1] - mid[1]) / 2.0,
        (tip[2] - mid[2]) / 2.0,
    ];
    let along = libm::sqrtf(half[0] * half[0] + half[1] * half[1] + half[2] * half[2]);
    (
        [mid[0] + half[0], mid[1] + half[1], mid[2] + half[2]],
        r + along,
    )
}

/// The matrices prop `p` of `map` is drawn with (one for each piece of
/// a hedge): the shape's x along the prop, its z across it, its middle
/// over the middle of the prop's box and its foot on the ground it
/// stands on.
pub fn places(map: &Map, p: &Prop, out: &mut alloc::vec::Vec<[f32; 12]>) {
    out.clear();
    let (x, y, z) = bounds(map, p);
    let mid = [(x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0];
    // Along x: the shape's x is the rules' x and its z their y. Along y:
    // turned a quarter, its x the rules' y and its z their −x.
    let at = |along: f32, long: f32, wide: f32, high: f32| -> [f32; 12] {
        if p.along_x {
            [
                long, 0.0, 0.0, along, //
                0.0, high, 0.0, z, //
                0.0, 0.0, wide, mid[1],
            ]
        } else {
            [
                0.0, 0.0, -wide, mid[0], //
                0.0, high, 0.0, z, //
                long, 0.0, 0.0, along,
            ]
        }
    };
    if p.kind != prop::HEDGE {
        out.push(at(if p.along_x { mid[0] } else { mid[1] }, 1.0, 1.0, 1.0));
        return;
    }
    let (from, len, deep) = if p.along_x {
        (x[0], x[1] - x[0], y[1] - y[0])
    } else {
        (y[0], y[1] - y[0], x[1] - x[0])
    };
    let n = libm::roundf(len / HEDGE_PIECE).max(1.0);
    let piece = len / n;
    for k in 0..n as usize {
        out.push(at(
            from + (k as f32 + 0.5) * piece,
            piece / HEDGE_PIECE,
            deep / HEDGE_DEEP,
            1.0 / HEDGE_HIGH,
        ));
    }
}
