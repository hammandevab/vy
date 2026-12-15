//! Where a shot goes, what it meets first, and what it does there.
//!
//! A shot is a ray: from a point, along a direction of length
//! [`trig::ONE`], and the point at `t` along it is `o + t · d`. It reaches
//! the first solid or figure on the way, at once: nothing flies. Every
//! test is exact in whole numbers; `t` is a fraction, and two of them are
//! compared without dividing.

use crate::geo::{isqrt128, Body, Ground, Solid, M};
use crate::trig::ONE;
use crate::weapons::{Weapon, FLOOR};

/// A point in the world: x and y on the floor, z up, in units.
pub type V = (i64, i64, i64);

/// How high a figure's eye is above its feet, standing and ducking.
pub const EYE: i64 = 160 * M as i64 / 100;
pub const EYE_DUCKED: i64 = 110 * M as i64 / 100;
/// The body: a standing cylinder of this radius from the feet up.
pub const BODY_R: i64 = 30 * M as i64 / 100;
/// The head: a ball of this radius.
pub const HEAD_R: i64 = 16 * M as i64 / 100;

/// How a figure is built for a shot, above its feet: the top of the
/// body, the middle of the head, and the heights below which a hit on
/// the body is in the legs and, not in the legs, in the stomach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    pub top: i64,
    pub head: i64,
    pub legs: i64,
    pub stomach: i64,
}

/// Standing.
pub const UP: Build = Build {
    top: 142 * M as i64 / 100,
    head: 162 * M as i64 / 100,
    legs: 80 * M as i64 / 100,
    stomach: 105 * M as i64 / 100,
};

/// Ducking: the legs folded, the head half a metre lower.
pub const DOWN: Build = Build {
    top: 94 * M as i64 / 100,
    head: 112 * M as i64 / 100,
    legs: 40 * M as i64 / 100,
    stomach: 62 * M as i64 / 100,
};

/// The build of a body.
pub fn build(b: &Body) -> &'static Build {
    if b.ducked {
        &DOWN
    } else {
        &UP
    }
}

/// A body as it is seen and hit: where the rules stand it, but on the
/// slope of a ramp when it stands on one of the ramp's steps. The rules
/// stand a figure on the highest of what is under any of its square, so
/// on a ramp on the step ahead of its middle, up to a step and a half
/// over the slope there; the page draws the steps as that slope and the
/// figure on it (`client::drawn_z`), and its eye there. So the eye a
/// figure shoots from, and the head and chest it is hit in, are where
/// the player sees them (granskning 0082, fynd 1). Never higher than it
/// stands, nor lower than what is under its middle; in the air, and on
/// what is no ramp's step (a quay beside a slipway, the top a ramp leads
/// up to), as it stands.
pub fn shown(ground: &Ground<'_>, b: &Body) -> Body {
    use crate::geo::FIGURE;
    use crate::maps::look::{ramp, RAMP_RISE};
    // A ramp's step is half a step off every height of the maps: what
    // stands at another height stands on no ramp, and is let be without
    // looking (the bots ask for every figure they might see).
    if b.air || b.z.rem_euclid(RAMP_RISE) != RAMP_RISE / 2 {
        return *b;
    }
    let p = b.p;
    let (mut line, mut under, mut on_step) = (None::<(i64, bool)>, 0, false);
    for s in ground.near(p) {
        let way = ramp(s.look);
        let inside = p.0 >= s.x0 && p.0 < s.x1 && p.1 >= s.y0 && p.1 < s.y1;
        if inside && s.z1 <= b.z {
            under = under.max(s.z1 - if way.is_some() { RAMP_RISE / 2 } else { 0 });
        }
        let Some(way) = way else {
            continue;
        };
        // Under its square, as the rules find what it stands on.
        let near = p.0 > s.x0 - FIGURE
            && p.0 < s.x1 + FIGURE
            && p.1 > s.y0 - FIGURE
            && p.1 < s.y1 + FIGURE;
        if !near || s.z1 > b.z || b.z - s.z1 > RAMP_RISE + RAMP_RISE / 2 {
            continue;
        }
        on_step |= s.z1 == b.z;
        // The slope through the middles of the steps' tops, along the
        // axis the ramp rises on: the same line from every step of it.
        let (a, lo, hi) = match way {
            0 => (p.0, s.x0, s.x1),
            1 => (p.0, s.x1, s.x0),
            2 => (p.1, s.y0, s.y1),
            _ => (p.1, s.y1, s.y0),
        };
        let z = i64::from(s.z1 - RAMP_RISE / 2)
            + i64::from(RAMP_RISE) * i64::from(a - lo) / i64::from(hi - lo);
        if line.is_none_or(|(_, was_inside)| inside && !was_inside) {
            line = Some((z, inside));
        }
    }
    match line {
        Some((z, _)) if on_step => Body {
            z: z.clamp(i64::from(under), i64::from(b.z)) as i32,
            ..*b
        },
        _ => *b,
    }
}

/// Where a body's eye is.
pub fn eye_of(b: &Body) -> V {
    let up = if b.ducked { EYE_DUCKED } else { EYE };
    (i64::from(b.p.0), i64::from(b.p.1), i64::from(b.z) + up)
}

/// The middle of a body's head, and of its chest.
pub fn head_of(b: &Body) -> V {
    (
        i64::from(b.p.0),
        i64::from(b.p.1),
        i64::from(b.z) + build(b).head,
    )
}

pub fn chest_of(b: &Body) -> V {
    let k = build(b);
    (
        i64::from(b.p.0),
        i64::from(b.p.1),
        i64::from(b.z) + (k.stomach + k.top) / 2,
    )
}

/// Where on a figure a shot hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Zone {
    Head = 0,
    Chest = 1,
    Stomach = 2,
    Legs = 3,
}

impl Zone {
    /// What a hit there does, in thousandths of the weapon's damage.
    pub fn times(self) -> i64 {
        match self {
            Zone::Head => 4000,
            Zone::Chest => 1000,
            Zone::Stomach => 1250,
            Zone::Legs => 750,
        }
    }
}

/// A fraction with a positive denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frac {
    pub n: i128,
    pub d: i128,
}

impl Frac {
    pub const ZERO: Frac = Frac { n: 0, d: 1 };

    fn new(n: i128, d: i128) -> Frac {
        if d < 0 {
            Frac { n: -n, d: -d }
        } else {
            Frac { n, d }
        }
    }

    pub fn lt(self, o: Frac) -> bool {
        self.n * o.d < o.n * self.d
    }

    pub fn le(self, o: Frac) -> bool {
        self.n * o.d <= o.n * self.d
    }

    /// The point `o + t · d`, rounded towards zero.
    pub fn at(self, o: V, d: (i32, i32, i32)) -> V {
        let f = |o: i64, d: i32| -> i64 { o + (self.n * i128::from(d) / self.d) as i64 };
        (f(o.0, d.0), f(o.1, d.1), f(o.2, d.2))
    }

    /// The distance from the start in units: `t · ONE`.
    pub fn units(self) -> i64 {
        (self.n * i128::from(ONE) / self.d) as i64
    }
}

fn min_frac(a: Option<Frac>, b: Option<Frac>) -> Option<Frac> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.lt(a) { b } else { a }),
        (a, None) => a,
        (None, b) => b,
    }
}

/// Where a ray from `o` along `d` enters `s`, or `None`; 0 when it starts
/// inside. The ray starts within a few kilometres of the box and `d` fits
/// 31 bits, so every product here fits 64.
pub fn ray_box(o: V, d: (i32, i32, i32), s: &Solid) -> Option<Frac> {
    let lo = [i64::from(s.x0), i64::from(s.y0), i64::from(s.z0)];
    let hi = [i64::from(s.x1), i64::from(s.y1), i64::from(s.z1)];
    let oo = [o.0, o.1, o.2];
    let dd = [d.0, d.1, d.2];
    // Fractions n / d with d > 0, kept in 64 bits.
    let lt = |a: (i64, i64), b: (i64, i64)| a.0 * b.1 < b.0 * a.1;
    let mut enter: Option<(i64, i64)> = None;
    let mut exit: Option<(i64, i64)> = None;
    for a in 0..3 {
        if dd[a] == 0 {
            if oo[a] < lo[a] || oo[a] > hi[a] {
                return None;
            }
            continue;
        }
        let den = i64::from(dd[a]);
        let (n1, n2) = (lo[a] - oo[a], hi[a] - oo[a]);
        let (near, far) = if den > 0 {
            ((n1, den), (n2, den))
        } else {
            ((-n2, -den), (-n1, -den))
        };
        if enter.is_none_or(|e| lt(e, near)) {
            enter = Some(near);
        }
        if exit.is_none_or(|x| lt(far, x)) {
            exit = Some(far);
        }
    }
    let (enter, exit) = (enter?, exit?);
    if exit.0 < 0 || lt(exit, enter) {
        return None;
    }
    Some(if enter.0 < 0 {
        Frac::ZERO
    } else {
        Frac {
            n: i128::from(enter.0),
            d: i128::from(enter.1),
        }
    })
}

/// Where a ray from `o` along `d` enters `s` and where it leaves it, or
/// `None` when it does not meet it; enters at 0 when it starts inside.
pub fn ray_box_through(o: V, d: (i32, i32, i32), s: &Solid) -> Option<(Frac, Frac)> {
    let lo = [i64::from(s.x0), i64::from(s.y0), i64::from(s.z0)];
    let hi = [i64::from(s.x1), i64::from(s.y1), i64::from(s.z1)];
    let oo = [o.0, o.1, o.2];
    let dd = [d.0, d.1, d.2];
    let lt = |a: (i64, i64), b: (i64, i64)| a.0 * b.1 < b.0 * a.1;
    let mut enter: Option<(i64, i64)> = None;
    let mut exit: Option<(i64, i64)> = None;
    for a in 0..3 {
        if dd[a] == 0 {
            if oo[a] < lo[a] || oo[a] > hi[a] {
                return None;
            }
            continue;
        }
        let den = i64::from(dd[a]);
        let (n1, n2) = (lo[a] - oo[a], hi[a] - oo[a]);
        let (near, far) = if den > 0 {
            ((n1, den), (n2, den))
        } else {
            ((-n2, -den), (-n1, -den))
        };
        if enter.is_none_or(|e| lt(e, near)) {
            enter = Some(near);
        }
        if exit.is_none_or(|x| lt(far, x)) {
            exit = Some(far);
        }
    }
    let (enter, exit) = (enter?, exit?);
    if exit.0 < 0 || lt(exit, enter) {
        return None;
    }
    let frac = |v: (i64, i64)| Frac {
        n: i128::from(v.0),
        d: i128::from(v.1),
    };
    let enter = if enter.0 < 0 { Frac::ZERO } else { frac(enter) };
    Some((enter, frac(exit)))
}

/// The most solids a shot is followed through; past them it stops.
pub const CROSSINGS: usize = 8;
/// The look of a crossed solid that stands about a yard
/// ([`Ground::guards`]): no shot goes through it.
pub const GUARD: u8 = 255;

/// What a shot meets on its way, nearest first: each solid it goes into,
/// with where it goes in and out and what it is made of; where it meets
/// the floor, if it does; and where its reach ends.
#[derive(Clone, Copy, Debug)]
pub struct Crossings {
    pub solid: [(Frac, Frac, u8); CROSSINGS],
    /// The place of each in the ground's list, for what breaks (Arena 22).
    pub id: [u16; CROSSINGS],
    pub n: usize,
    /// More solids lay on the way than are listed: the shot stops at the
    /// first that is not.
    pub more: Option<Frac>,
    pub floor: Option<Frac>,
    pub end: Frac,
    /// Where it comes into a yard where a team begins, from outside it.
    pub yard: Option<Frac>,
}

/// What a shot of weapon `wid`, which is `w`, takes of a solid that can
/// break, each pellet that reaches it (Arena 22): its harm, and the
/// knife's three times that, for a blade splits wood and plaster.
pub fn wall_harm(w: &crate::weapons::Weapon, wid: u8) -> u16 {
    // (The axe is a blade too, granskning 0102, fynd 8.)
    if crate::weapons::melee(wid) {
        w.damage.saturating_mul(3)
    } else {
        w.damage
    }
}

/// What a ray from `o` along `d` meets within `reach` units.
pub fn crossings(ground: &Ground<'_>, o: V, d: (i32, i32, i32), reach: i64) -> Crossings {
    let one = i64::from(ONE);
    let far = (
        o.0 + i64::from(d.0) * reach / one,
        o.1 + i64::from(d.1) * reach / one,
        o.2 + i64::from(d.2) * reach / one,
    );
    let end = Frac::new(i128::from(reach), i128::from(ONE));
    let r = span(o, far);
    let mut out = Crossings {
        solid: [(Frac::ZERO, Frac::ZERO, 0); CROSSINGS],
        id: [0; CROSSINGS],
        n: 0,
        more: None,
        floor: None,
        end,
        yard: None,
    };
    if let Some((x0, y0, x1, y1)) = ground.yard {
        for (a0, b0, a1, b1) in [(x0, y0, x1, y1), (-x1, -y1, -x0, -y0)] {
            let yard = Solid {
                x0: a0,
                y0: b0,
                x1: a1,
                y1: b1,
                z0: -1 << 24,
                z1: 1 << 24,
                look: 0,
            };
            if let Some((a, _)) = ray_box_through(o, d, &yard) {
                if Frac::ZERO.lt(a) {
                    out.yard = min_frac(out.yard, Some(a));
                }
            }
        }
    }
    // The solids the shot can meet, in the order of the ground's list:
    // those along its way through the index, or all.
    let set = ground.set_along((o.0, o.1), (far.0, far.1));
    let mut word = 0;
    let mut bits = set.map_or(0, |set| set[0]);
    let mut all = 0;
    let mut next = || -> Option<usize> {
        let Some(set) = &set else {
            all += 1;
            return (all <= ground.solids.len()).then_some(all - 1);
        };
        while bits == 0 {
            word += 1;
            bits = *set.get(word)?;
        }
        let k = word * 64 + bits.trailing_zeros() as usize;
        bits &= bits - 1;
        Some(k)
    };
    while let Some(k) = next() {
        if !ground.present(k) {
            continue;
        }
        let id = k;
        let s = ground.solids[k];
        if !near(&s, &r) || beside(&s, o, far) {
            continue;
        }
        let Some((a, b)) = ray_box_through(o, d, &s) else {
            continue;
        };
        if !a.lt(end) {
            continue;
        }
        // Kept in order, the nearest first; what falls off the end is
        // where the shot stops at the latest.
        let mut k = out.n;
        while k > 0 && a.lt(out.solid[k - 1].0) {
            k -= 1;
        }
        if k == CROSSINGS {
            out.more = min_frac(out.more, Some(a));
            continue;
        }
        if out.n == CROSSINGS {
            out.more = min_frac(out.more, Some(out.solid[CROSSINGS - 1].0));
        } else {
            out.n += 1;
        }
        let mut j = out.n - 1;
        while j > k {
            out.solid[j] = out.solid[j - 1];
            out.id[j] = out.id[j - 1];
            j -= 1;
        }
        // What stands about a yard is as nothing goes through.
        let look = if ground.guards(&s) { GUARD } else { s.look };
        out.solid[k] = (a, b, look);
        out.id[k] = id as u16;
    }
    if d.2 < 0 && o.2 > 0 {
        out.floor = Some(Frac::new(-i128::from(o.2), i128::from(d.2)));
    }
    out
}

/// A shot of `pierce` followed through `c`: where it stops, and for each
/// solid it went through how much of its harm is left after it, in
/// thousandths (`kept[k]` after the `k`-th solid). What a material takes
/// of a shot is [`crate::maps::look::resist`] of it; one that takes more
/// than is left, or cannot be gone through, stops the shot where it goes
/// in, as the floor does. Going through anything at all takes a tenth.
/// A shot that has gone through something stops where it comes into a
/// yard where a team begins: nobody there is shot blind.
pub fn pierced(c: &Crossings, pierce: u16) -> (Frac, [u16; CROSSINGS], usize) {
    let mut stop = c.end;
    if let Some(f) = c.floor {
        stop = min_frac(Some(stop), Some(f)).unwrap_or(stop);
    }
    if let Some(m) = c.more {
        stop = min_frac(Some(stop), Some(m)).unwrap_or(stop);
    }
    let mut kept = [0u16; CROSSINGS];
    let mut through = 0;
    let mut left = i64::from(pierce);
    for (k, &(a, b, look)) in c.solid.iter().enumerate().take(c.n) {
        if !a.lt(stop) {
            break;
        }
        let thick = (b.units() - a.units()).max(0);
        let take = crate::maps::look::resist(look).map(|(flat, per_m)| {
            i64::from(flat) + i64::from(per_m) * thick / i64::from(crate::geo::M)
        });
        match take {
            Some(take) if pierce > 0 && take < left && b.lt(stop) => {
                left -= take;
                kept[k] = (900 * left / i64::from(pierce)) as u16;
                through = k + 1;
            }
            _ => {
                stop = a;
                break;
            }
        }
    }
    if let Some(y) = c.yard {
        if through > 0 && c.solid[0].0.lt(y) && y.lt(stop) {
            stop = y;
        }
    }
    (stop, kept, through)
}

/// Of a shot followed by [`pierced`], how much of its harm is left at `t`
/// along it, in thousandths: all of it before the first solid it went
/// through, and after each what is left after that one.
pub fn kept_at(c: &Crossings, kept: &[u16; CROSSINGS], through: usize, t: Frac) -> u16 {
    let mut k = 1000;
    for (solid, &after) in c.solid.iter().zip(kept).take(through) {
        if solid.0.lt(t) {
            k = after;
        }
    }
    k
}

/// Where a ray enters a ball, or `None`; 0 when it starts inside.
fn ray_ball(o: V, d: (i32, i32, i32), c: V, r: i64) -> Option<Frac> {
    let (dx, dy, dz) = (i128::from(d.0), i128::from(d.1), i128::from(d.2));
    let (px, py, pz) = (
        i128::from(o.0 - c.0),
        i128::from(o.1 - c.1),
        i128::from(o.2 - c.2),
    );
    let a = dx * dx + dy * dy + dz * dz;
    let b = dx * px + dy * py + dz * pz;
    let cc = px * px + py * py + pz * pz - i128::from(r) * i128::from(r);
    let disc = b * b - a * cc;
    if a == 0 || disc < 0 {
        return None;
    }
    let root = isqrt128(disc);
    let near = Frac::new(-b - root, a);
    let far = Frac::new(-b + root, a);
    if far.lt(Frac::ZERO) {
        return None;
    }
    Some(if near.lt(Frac::ZERO) {
        Frac::ZERO
    } else {
        near
    })
}

/// Where a ray enters a standing cylinder about `(c.0, c.1)` from `z0` to
/// `z1`, or `None`.
fn ray_cylinder(o: V, d: (i32, i32, i32), c: (i64, i64), r: i64, z0: i64, z1: i64) -> Option<Frac> {
    let (dx, dy, dz) = (i128::from(d.0), i128::from(d.1), i128::from(d.2));
    let (px, py) = (i128::from(o.0 - c.0), i128::from(o.1 - c.1));
    let r2 = i128::from(r) * i128::from(r);
    let within_z = |t: Frac| -> bool {
        let z = i128::from(o.2) * t.d + t.n * dz;
        i128::from(z0) * t.d <= z && z <= i128::from(z1) * t.d
    };
    let mut best: Option<Frac> = None;
    // The side.
    let a = dx * dx + dy * dy;
    if a > 0 {
        let b = dx * px + dy * py;
        let cc = px * px + py * py - r2;
        let disc = b * b - a * cc;
        if disc >= 0 {
            let root = isqrt128(disc);
            let near = Frac::new(-b - root, a);
            let far = Frac::new(-b + root, a);
            if !far.lt(Frac::ZERO) {
                let t = if near.lt(Frac::ZERO) {
                    Frac::ZERO
                } else {
                    near
                };
                if within_z(t) {
                    best = Some(t);
                }
            }
        }
    }
    // The top and the bottom.
    for (zc, from_above) in [(z1, true), (z0, false)] {
        let comes = if from_above {
            dz < 0 && i128::from(o.2) > i128::from(zc)
        } else {
            dz > 0 && i128::from(o.2) < i128::from(zc)
        };
        if !comes {
            continue;
        }
        let t = Frac::new(i128::from(zc) - i128::from(o.2), dz);
        let x = px * t.d + t.n * dx;
        let y = py * t.d + t.n * dy;
        if x * x + y * y <= r2 * t.d * t.d {
            best = min_frac(best, Some(t));
        }
    }
    best
}

/// Where a ray meets the figure that is the body `at`, and where on it.
pub fn ray_figure(o: V, d: (i32, i32, i32), at: &Body) -> Option<(Frac, Zone)> {
    let (fx, fy, fz) = (i64::from(at.p.0), i64::from(at.p.1), i64::from(at.z));
    let k = build(at);
    // Far to the side of its line, a shot meets nothing of it.
    let reach = BODY_R + HEAD_R;
    let (px, py) = (fx - o.0, fy - o.1);
    let cross = (i128::from(px) * i128::from(d.1) - i128::from(py) * i128::from(d.0)).abs();
    let flat = i128::from(d.0) * i128::from(d.0) + i128::from(d.1) * i128::from(d.1);
    if cross * cross > i128::from(reach) * i128::from(reach) * flat {
        return None;
    }
    let head = ray_ball(o, d, (fx, fy, fz + k.head), HEAD_R);
    let body = ray_cylinder(o, d, (fx, fy), BODY_R, fz, fz + k.top);
    match (head, body) {
        (Some(h), Some(b)) if h.le(b) => Some((h, Zone::Head)),
        (Some(h), None) => Some((h, Zone::Head)),
        (_, Some(b)) => {
            let z = b.at(o, d).2 - fz;
            let zone = if z < k.legs {
                Zone::Legs
            } else if z < k.stomach {
                Zone::Stomach
            } else {
                Zone::Chest
            };
            Some((b, zone))
        }
        (None, None) => None,
    }
}

/// The box that holds the stretch from `a` to `b`: z first, then x and y.
fn span(a: V, b: V) -> [i64; 6] {
    [
        a.2.min(b.2),
        a.2.max(b.2),
        a.0.min(b.0),
        a.0.max(b.0),
        a.1.min(b.1),
        a.1.max(b.1),
    ]
}

/// Whether a solid could hold any point of a stretch with this box: a
/// cheap test before the exact one. Most solids are passed over by their
/// height alone.
fn near(s: &Solid, r: &[i64; 6]) -> bool {
    i64::from(s.z1) >= r[0]
        && i64::from(s.z0) <= r[1]
        && i64::from(s.x1) >= r[2]
        && i64::from(s.x0) <= r[3]
        && i64::from(s.y1) >= r[4]
        && i64::from(s.y0) <= r[5]
}

/// Whether all of a solid lies to one side of the line through `a` and
/// `b` on the floor: then nothing on that line is in it. Another cheap
/// test before the exact one.
fn beside(s: &Solid, a: V, b: V) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    // In 64 bits where every factor is under 2^31, as on any floor; in
    // 128 for the ends of a line far past it (granskning 0058).
    let small = |v: i64| v.unsigned_abs() < 1 << 31;
    let side = |x: i32, y: i32| {
        let (u, v) = (i64::from(y) - a.1, i64::from(x) - a.0);
        if small(dx) && small(dy) && small(u) && small(v) {
            (dx * u - dy * v).signum()
        } else {
            (i128::from(dx) * i128::from(u) - i128::from(dy) * i128::from(v)).signum() as i64
        }
    };
    let first = side(s.x0, s.y0);
    first != 0
        && side(s.x1, s.y0) == first
        && side(s.x0, s.y1) == first
        && side(s.x1, s.y1) == first
}

/// The first solid of `ground` a ray meets, the floor included, within
/// `reach` units.
pub fn ray_ground(ground: &Ground<'_>, o: V, d: (i32, i32, i32), reach: i64) -> Option<Frac> {
    let mut best: Option<Frac> = None;
    let one = i64::from(ONE);
    let far = (
        o.0 + i64::from(d.0) * reach / one,
        o.1 + i64::from(d.1) * reach / one,
        o.2 + i64::from(d.2) * reach / one,
    );
    let r = span(o, far);
    for s in ground.all() {
        if !near(&s, &r) || beside(&s, o, far) {
            continue;
        }
        if let Some(t) = ray_box(o, d, &s) {
            best = min_frac(best, Some(t));
        }
    }
    // The floor.
    if d.2 < 0 && o.2 > 0 {
        best = min_frac(best, Some(Frac::new(-i128::from(o.2), i128::from(d.2))));
    }
    // Beyond the reach it is spent.
    let end = Frac::new(i128::from(reach), i128::from(ONE));
    Some(min_frac(best, Some(end)).unwrap_or(end))
}

/// Whether nothing of `ground` stands between two points.
pub fn clear(ground: &Ground<'_>, a: V, b: V) -> bool {
    // A direction from a to b, with the length of b − a: `t` from 0 to 1.
    let d = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    let big = d.0.abs().max(d.1.abs()).max(d.2.abs());
    if big == 0 {
        return true;
    }
    // Scaled to fit an i32, the end at t = s.
    let shift = (64 - big.leading_zeros()).saturating_sub(30);
    let dd = (
        (d.0 >> shift) as i32,
        (d.1 >> shift) as i32,
        (d.2 >> shift) as i32,
    );
    let end = Frac::new(1i128 << shift, 1);
    let r = span(a, b);
    ground.all_along((a.0, a.1), (b.0, b.1), |s| {
        !near(s, &r) || beside(s, a, b) || ray_box(a, dd, s).is_none_or(|t| !t.lt(end))
    })
}

/// [`crossings`] asking every solid of the ground, as it did before the
/// index was asked: what the tests hold it to.
#[cfg(test)]
pub fn crossings_by_all(ground: &Ground<'_>, o: V, d: (i32, i32, i32), reach: i64) -> Crossings {
    let plain = Ground {
        index: None,
        ..*ground
    };
    crossings(&plain, o, d, reach)
}

/// [`clear`] asking every solid of the ground, as it did before the index
/// was asked: what the tests hold it to.
#[cfg(test)]
pub fn clear_by_all(ground: &Ground<'_>, a: V, b: V) -> bool {
    let d = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    let big = d.0.abs().max(d.1.abs()).max(d.2.abs());
    if big == 0 {
        return true;
    }
    let shift = (64 - big.leading_zeros()).saturating_sub(30);
    let dd = (
        (d.0 >> shift) as i32,
        (d.1 >> shift) as i32,
        (d.2 >> shift) as i32,
    );
    let end = Frac::new(1i128 << shift, 1);
    let r = span(a, b);
    ground
        .all()
        .filter(|s| near(s, &r) && !beside(s, a, b))
        .all(|s| ray_box(a, dd, &s).is_none_or(|t| !t.lt(end)))
}

/// What a hit does: the strength and the armour it takes, for a hit by
/// `w` at `zone` from `units` away on a figure with `armour` and a helmet
/// or not.
pub fn harm(w: &Weapon, zone: Zone, units: i64, armour: u8, helmet: bool, left: u16) -> (u8, u8) {
    let metres = units / i64::from(M);
    let kept = (1000 - i64::from(w.falloff) * metres).max(i64::from(FLOOR));
    let dmg = i64::from(w.damage) * zone.times() / 1000 * kept / 1000 * i64::from(left) / 1000;
    let protected = armour > 0 && (zone != Zone::Head || helmet);
    let (mut hp, mut ar) = (dmg, 0i64);
    if protected {
        hp = dmg * i64::from(w.through_armour) / 1000;
        ar = (dmg - hp) / 2;
        if ar > i64::from(armour) {
            hp += (ar - i64::from(armour)) * 2;
            ar = i64::from(armour);
        }
    }
    (hp.clamp(0, 255) as u8, ar.clamp(0, 255) as u8)
}
