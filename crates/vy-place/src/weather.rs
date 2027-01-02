//! What is in the air: snow that falls, smoke from the chimneys, and the
//! glitter of snow that has fallen. Nothing is kept from one frame to the next:
//! where a flake or a puff is follows from the time alone, so that the same
//! moment is the same picture.

use alloc::vec::Vec;

use super::number;
use vy_sdk::error::VyError;
use vy_sdk::frame::Frame;
use vy_sdk::m3::{Light as Lamp, Spark, Sparks};
use vy_sdk::math::{floor, sin, sqrt};
use vy_sdk::prelude::ResourceId;
use vy_sdk::sight::Sight;
use vy_sdk::space::V3;

/// The cells of `vader.webp`, four by four (`smide/vader.py`).
const CELLS: u8 = 4;
const FLAKES: u8 = 0;
const PUFFS: u8 = 4;
/// See [`FLAKES`].
pub(super) const MOON: u8 = 10;
/// See [`FLAKES`].
pub(super) const SPOT: u8 = 11;
const GLINTS: u8 = 12;

/// The upper left corner of a cell, in the picture.
pub(super) fn corner(cell: u8) -> [f32; 2] {
    [cell % CELLS, cell / CELLS].map(|v| f32::from(v) / f32::from(CELLS))
}

/// How many flakes there are when it snows as hard as it can, and the box about
/// the eye they fall in, metres.
const MOST: usize = 1_500;
const ROOM: V3 = [22.0, 11.0, 22.0];
/// A puff of smoke lives so long, seconds, and a chimney sends up so many a
/// second.
const LIVES: f32 = 9.0;
const PACE: f32 = 5.0;
/// As large as a puff ever is.
const PUFF: f32 = 3.4;
/// How far off a glint is seen, metres, and how wide the squares are that may
/// have one.
const NEAR: f32 = 7.0;
const SQUARE: f32 = 0.42;
/// How many squares are looked at, or left out, at a time each way.
const BAND: i32 = 5;
/// How far over a house's ceiling its roof is said to be (`vader` in
/// `smide/sno.py`).
const ROOF: f32 = 0.5;
/// As bright as a flake may be, and from what reach on a light is a lantern and
/// not what comes out through a window.
const LIT: f32 = 1.2;
const FAR_LAMP: f32 = 5.0;

/// What never changes of a flake: where in the box it is at the beginning, how
/// fast it falls, how far and how fast it swings, which side of the swing it is
/// on, how large it is and how it turns.
struct Flake {
    at: V3,
    falls: f32,
    swing: f32,
    pace: f32,
    from: f32,
    size: f32,
    turn: f32,
    turns: f32,
}

/// The most a flake swings each way.
const SWING: f32 = 0.34;

impl Flake {
    fn nth(k: u32) -> Self {
        let c = |i: u32| chance(8 * k + i);
        let heavy = c(3);
        Flake {
            at: core::array::from_fn(|i| c(i as u32) * ROOM[i]),
            falls: -(0.75 + 0.5 * heavy),
            swing: 0.16 + 0.18 * c(4),
            pace: 0.6 + 0.9 * c(5),
            from: 6.3 * c(6),
            size: 0.030 + 0.042 * heavy * heavy,
            turn: c(7),
            turns: c(6) - 0.5,
        }
    }
}

/// What a place has in the air, out of `plats.bin`.
#[derive(Default)]
pub(super) struct Weather {
    /// How hard it snows, 0 to 1, and how much the snow on the ground glitters.
    falls: f32,
    flakes: Vec<Flake>,
    glitters: f32,
    /// Boxes with a roof over them, `x0, z0, x1, z1, y`: no snow falls there.
    roofs: Vec<[f32; 5]>,
    chimneys: Vec<V3>,
    /// How much light goes on in the snow on the ground; 0 where none lies.
    pub snow: f32,
}

/// A number 0 to 1 that follows from `n` and looks like chance.
fn chance(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE3D);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
}

/// Whether there is a roof over `p`, and it is under that.
fn covered(roofs: &[[f32; 5]], p: V3) -> bool {
    let under =
        |r: &[f32; 5]| p[0] > r[0] && p[2] > r[1] && p[0] < r[2] && p[2] < r[3] && p[1] < r[4];
    roofs.iter().any(under)
}

impl Weather {
    /// What is said of it from `at` in `bytes` on: two numbers, how many roofs
    /// and how many chimneys, those, and how light the snow is.
    pub fn read(bytes: &[u8], at: usize) -> Self {
        let n = |k: usize| number(bytes, at + 4 * k);
        let (roofs, chimneys) = (
            n(2).clamp(0.0, 64.0) as usize,
            n(3).clamp(0.0, 64.0) as usize,
        );
        let from = 4 + 5 * roofs;
        let falls = n(0).clamp(0.0, 1.0);
        Weather {
            falls,
            flakes: (0..(falls * MOST as f32) as u32).map(Flake::nth).collect(),
            glitters: n(1).clamp(0.0, 1.0),
            roofs: (0..roofs)
                .map(|k| core::array::from_fn(|i| n(4 + 5 * k + i)))
                .collect(),
            chimneys: (0..chimneys)
                .map(|k| core::array::from_fn(|i| n(from + 3 * k + i)))
                .collect(),
            snow: n(from + 3 * chimneys).clamp(0.0, 1.0),
        }
    }

    /// How high the ceiling is over who stands at `p`, in a house.
    pub fn ceiling(&self, p: V3) -> Option<f32> {
        let over = |r: &&[f32; 5]| p[0] > r[0] && p[2] > r[1] && p[0] < r[2] && p[2] < r[3];
        self.roofs.iter().find(over).map(|r| r[4] - ROOF)
    }

    fn covered(&self, p: V3) -> bool {
        covered(&self.roofs, p)
    }

    /// All of it at `now` seconds as seen from `eye`, in light as bright as
    /// `light`: the last of what is seen through. `height` is how high the
    /// ground is.
    pub fn draws(
        &self,
        f: &mut Frame,
        sight: &Sight,
        image: ResourceId,
        (now, wind, light): (f32, f32, V3),
        lamps: &[Lamp],
        height: &dyn Fn([f32; 2]) -> f32,
    ) -> Result<(), VyError> {
        let look = |tint: V3, additive: bool| Sparks {
            image: Some(image),
            tint,
            cells: CELLS,
            additive,
        };
        let eye = sight.eye();
        let mut all = Vec::with_capacity(256);
        vy_sdk::span!("air: smoke");
        for (k, at) in self.chimneys.iter().enumerate() {
            self.smokes(&mut all, sight, k as u32, *at, now, wind);
        }
        if !all.is_empty() {
            // The farthest first, so that the nearer ones cover them. (How far
            // off each is, is reckoned once: they are asked some two thousand
            // times which of two is the farther.)
            let off = |s: &Spark| {
                let d = [0, 1, 2].map(|k| s.at[k] - eye[k]);
                d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
            };
            let mut order: Vec<(f32, u16)> =
                all.iter().zip(0..).map(|(s, k)| (off(s), k)).collect();
            order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            let sorted: Vec<Spark> = order.iter().map(|o| all[usize::from(o.1)]).collect();
            f.sparks(&look(light, false), &sorted)?;
            all.clear();
        }
        vy_sdk::span!("air: glitter");
        if self.glitters > 0.0 {
            self.glints(&mut all, sight, height);
            if !all.is_empty() {
                let tint = light.map(|v| (22.0 * v).min(60.0));
                f.sparks(&look(tint, true), &all)?;
                all.clear();
            }
        }
        vy_sdk::span!("air: snow");
        if self.falls > 0.0 {
            // A lantern has a shine about it where the air is full of snow.
            let far = |l: &&Lamp| l.reach > FAR_LAMP && sight.sees(l.at, 1.0);
            all.extend(lamps.iter().filter(far).map(|l| Spark {
                at: l.at,
                size: 2.1,
                rgba: [255, 204, 142, (90.0 + 130.0 * self.falls) as u8],
                cell: SPOT,
                turn: 0,
            }));
            if !all.is_empty() {
                f.sparks(&look([0.07; 3], true), &all)?;
                all.clear();
            }
            let near: Vec<&Lamp> = lamps
                .iter()
                .filter(|l| (0..3).all(|k| (l.at[k] - eye[k]).abs() < 0.5 * ROOM[k] + l.reach))
                .collect();
            self.flakes(&mut all, sight, (now, wind, light), &near);
            if !all.is_empty() {
                f.sparks(&look([LIT; 3], false), &all)?;
            }
        }
        Ok(())
    }

    /// The flakes about the eye: each has its place in a box that is laid again
    /// and again over the world, and falls and swings in it.
    fn flakes(
        &self,
        all: &mut Vec<Spark>,
        sight: &Sight,
        (now, wind, light): (f32, f32, V3),
        lamps: &[&Lamp],
    ) {
        let eye = sight.eye();
        let from: V3 = core::array::from_fn(|i| eye[i] - 0.5 * ROOM[i]);
        let blown = [0.9 * wind * now, 0.5 * wind * now];
        // Where one is that is blown so far, seen from the eye.
        let lies = |i: usize, p: f32| {
            let p = (p - from[i]) / ROOM[i];
            (p - floor(p) - 0.5) * ROOM[i]
        };
        // Most fall past no lantern, and few are over a roof.
        let plain = light.map(|v| (255.0 * sqrt((v / LIT).min(1.0))) as u8);
        let wide = [0.5 * ROOM[0], 0.5 * ROOM[2]];
        let near = |r: &&[f32; 5]| {
            r[0] < eye[0] + wide[0]
                && r[2] > eye[0] - wide[0]
                && r[1] < eye[2] + wide[1]
                && r[3] > eye[2] - wide[1]
        };
        let roofs: Vec<[f32; 5]> = self.roofs.iter().filter(near).copied().collect();
        for (k, flake) in self.flakes.iter().enumerate() {
            let [x, y, z] = flake.at;
            let (x, z) = (x + blown[0], z + blown[1]);
            let mut d = [lies(0, x), lies(1, y + flake.falls * now), lies(2, z)];
            // Most are not in the window, however they swing: unless one swings
            // out through a wall of the box, and in through the other.
            let inside = |i: usize| d[i].abs() < 0.5 * ROOM[i] - SWING;
            if inside(0) && inside(2) && !sight.holds(d, 0.1 + 1.5 * SWING) {
                continue;
            }
            let turn = flake.pace * now + flake.from;
            d[0] = lies(0, x + flake.swing * sin(turn));
            d[2] = lies(2, z + flake.swing * sin(turn + 3.2));
            let off = sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            if off < 0.7 || !sight.holds(d, 0.1) {
                continue;
            }
            let at = core::array::from_fn(|i| eye[i] + d[i]);
            if covered(&roofs, at) {
                continue;
            }
            // It comes and goes at the box's walls, and not all at once.
            let edge = (0..3).fold(0.0f32, |m, i| m.max((2.0 * d[i] / ROOM[i]).abs()));
            let seen = ((1.0 - edge) * 5.0).min(1.0) * ((off - 0.7) * 1.4).min(1.0);
            // It is lit by the sky, and by the lanterns it falls past.
            let (mut lit, mut lights) = (light, false);
            for l in lamps {
                let d = [l.at[0] - at[0], l.at[1] - at[1], l.at[2] - at[2]];
                let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let much = 1.0 - d2 / (l.reach * l.reach);
                if much <= 0.0 {
                    continue;
                }
                let much = 0.30 * much * much / (0.3 + d2);
                lit = core::array::from_fn(|i| lit[i] + much * l.color[i]);
                lights = true;
            }
            let [r, g, b] = if lights {
                lit.map(|v| (255.0 * sqrt((v / LIT).min(1.0))) as u8)
            } else {
                plain
            };
            all.push(Spark {
                at,
                size: flake.size,
                rgba: [r, g, b, (225.0 * seen) as u8],
                cell: FLAKES + (k % 4) as u8,
                turn: ((flake.turn + 0.05 * now * flake.turns) * 65_536.0) as i64 as u16,
            });
        }
    }

    /// The smoke of one chimney: puffs that rise, slow down, grow and thin, and
    /// go with the wind the more the higher they are.
    fn smokes(&self, all: &mut Vec<Spark>, sight: &Sight, who: u32, from: V3, now: f32, wind: f32) {
        // Most chimneys are behind him: all that one sends up is in a ball.
        let drift = (0.35 + 2.4 * wind) * 2.05;
        let half = [0.44 * drift, 3.0, 0.24 * drift];
        let mid = core::array::from_fn(|k| from[k] + half[k]);
        let r = sqrt(half.iter().map(|v| (v + 0.7) * (v + 0.7)).sum::<f32>()) + PUFF;
        if !sight.sees(mid, r) {
            return;
        }
        let eye = sight.eye();
        let first = floor(now * PACE) as i64;
        for n in 0..(LIVES * PACE) as i64 {
            let born = first - n;
            let age = now - born as f32 / PACE;
            let t = (age / LIVES).clamp(0.0, 1.0);
            let c = |i: u32| chance((born as u32).wrapping_mul(16) + 977 * who + i);
            let rise = 5.2 * (1.0 - (1.0 - t) * (1.0 - t)) + 0.8 * t;
            let drift = (0.35 + 2.4 * wind) * t * (0.55 + 1.5 * t);
            let curl = 0.5 * t * sin(0.9 * age + 6.3 * c(0) + 0.5 * who as f32);
            let at = [
                from[0] + 0.88 * drift + 0.48 * curl + 0.35 * t * (c(1) - 0.5),
                from[1] + 0.05 + rise,
                from[2] + 0.48 * drift - 0.88 * curl + 0.35 * t * (c(2) - 0.5),
            ];
            let size = 0.46 + 2.7 * t * (1.2 - 0.3 * t) * (0.8 + 0.4 * c(3));
            if !sight.holds([0, 1, 2].map(|k| at[k] - eye[k]), size) {
                continue;
            }
            // Born and gone little by little, and warm where it leaves the fire.
            let thick = (age * 2.2).min(1.0) * (1.0 - t) * (1.0 - 0.45 * t);
            let warm = (-3.0 * age) as i32;
            let red = (235 + 2 * warm.max(-20)).clamp(0, 255) as u8;
            all.push(Spark {
                at,
                size,
                rgba: [236, 236, red.max(200), (112.0 * thick) as u8],
                cell: PUFFS + (born.rem_euclid(6)) as u8,
                turn: ((c(4) + 0.03 * age * (c(5) - 0.5)) * 65_536.0) as i64 as u16,
            });
        }
    }

    /// The glitter: here and there a crystal lies so that it throws the light
    /// into the eye, and another one when the eye has moved a little.
    fn glints(&self, all: &mut Vec<Spark>, sight: &Sight, height: &dyn Fn([f32; 2]) -> f32) {
        let eye = sight.eye();
        let reach = (NEAR / SQUARE) as i32;
        let (i0, j0) = ((eye[0] / SQUARE) as i32, (eye[2] / SQUARE) as i32);
        // Five by five at a time: most of them are not in the window.
        let bands = || (-reach..=reach).step_by(BAND as usize);
        for (i, j) in bands().flat_map(|i| bands().map(move |j| (i, j))) {
            let mid = [i0 + i, j0 + j].map(|v| (v as f32 + 0.5 * BAND as f32) * SQUARE);
            let (x, z) = (mid[0] - eye[0], mid[1] - eye[2]);
            if x * x + z * z > (NEAR + 1.5) * (NEAR + 1.5)
                || !sight.holds([x, height(mid) - eye[1], z], 2.4)
            {
                continue;
            }
            for i in i..=(i + BAND - 1).min(reach) {
                for j in j..=(j + BAND - 1).min(reach) {
                    self.glint(all, sight, [i0 + i, j0 + j], height);
                }
            }
        }
    }

    /// The crystal that lies in one of the squares, if it is lit as it is seen
    /// from here.
    #[inline(always)]
    fn glint(
        &self,
        all: &mut Vec<Spark>,
        sight: &Sight,
        [i, j]: [i32; 2],
        height: &dyn Fn([f32; 2]) -> f32,
    ) {
        let eye = sight.eye();
        let n = (i as u32).wrapping_mul(7_919) ^ (j as u32).wrapping_mul(104_729);
        let (u, v) = (chance(n), chance(n ^ 0x5555_5555));
        let p = [i as f32 + u, j as f32 + v].map(|v| v * SQUARE);
        let (x, z) = (p[0] - eye[0], p[1] - eye[2]);
        let off = sqrt(x * x + z * z);
        if !(1.2..NEAR).contains(&off) {
            return;
        }
        // It turns with where it is seen from: a few degrees each.
        let way = 23.0 * (x * (0.6 + u) + z * (0.6 + v)) / off + 9.0 * eye[1] + 40.0 * u;
        let lit = sin(way);
        // (Nine in ten have to be right both ways to shine: most are not one.)
        if lit.abs() < 0.9 {
            return;
        }
        let lit = lit * sin(0.73 * way + 5.0 * v);
        let much = (lit - 1.0 + 0.10 * self.glitters) * 14.0;
        if much <= 0.0 {
            return;
        }
        let at = [p[0], height(p) + 0.006, p[1]];
        if !sight.holds([x, at[1] - eye[1], z], 0.05) || self.covered(at) {
            return;
        }
        let fades = ((NEAR - off) * 0.6).min(1.0);
        all.push(Spark {
            at,
            size: 0.012 + 0.0045 * off,
            rgba: [255, 255, 255, (255.0 * much.min(1.0) * fades) as u8],
            cell: GLINTS + (n % 4) as u8,
            turn: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> Vec<u8> {
        let mut b = Vec::new();
        for v in [0.5f32, 1.0, 1.0, 2.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [
            -2.0f32, -2.0, 2.0, 2.0, 3.0, 1.0, 4.0, 1.0, -9.0, 5.0, 0.0, 0.8,
        ] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn it_says_where_there_is_a_roof_and_where_it_smokes() {
        let w = Weather::read(&file(), 0);
        assert_eq!((w.falls, w.glitters), (0.5, 1.0));
        assert!(w.covered([0.0, 1.0, 0.0]));
        assert_eq!(w.ceiling([0.0, 1.0, 0.0]), Some(2.5));
        assert_eq!(w.ceiling([2.5, 1.0, 0.0]), None);
        assert!(!w.covered([0.0, 3.5, 0.0]) && !w.covered([2.5, 1.0, 0.0]));
        assert_eq!(w.chimneys, [[1.0, 4.0, 1.0], [-9.0, 5.0, 0.0]]);
        assert_eq!(w.snow, 0.8);
        // A file from before there was any weather has none.
        let none = Weather::read(&[], 0);
        assert!(none.falls == 0.0 && none.roofs.is_empty() && none.chimneys.is_empty());
        assert_eq!(none.snow, 0.0);
    }

    #[test]
    fn chance_is_even_and_the_same_every_time() {
        let all: Vec<f32> = (0..4_000).map(chance).collect();
        assert!(all.iter().all(|v| (0.0..1.0).contains(v)));
        let mean = all.iter().sum::<f32>() / 4_000.0;
        assert!((mean - 0.5).abs() < 0.02, "{mean}");
        assert_eq!(chance(77), chance(77));
    }
}
