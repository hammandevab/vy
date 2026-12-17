//! Grenades: one that bursts, one that blinds, one that smokes, and one
//! that bursts into a fire on the floor (napalm, Arena 14).
//!
//! A grenade is thrown from the eye the way its thrower looks. It flies
//! in beats of 20 ms, falls, and bounces off the floor, the solids and
//! the edge of the map, losing most of its speed each time, until it
//! lies still. It goes off a fixed time after the throw, wherever it is
//! then; a smoke grenade a moment after it comes to lie. Its flight is whole numbers from beginning to end, so the room
//! and every page find the same one.

use crate::geo::{isqrt, Ground, M};
use crate::shot::{self, V};
use crate::trig::{self, ONE};
use crate::weapons;
use crate::{bot, hap, State, SLOTS};

pub use crate::weapons::nade::*;

/// The most grenades in the air or lying at once; a throw with no place
/// for it is not made. (Twenty since Arena 25: the staffs' bolts take
/// places too, and five mages may keep fifteen in the air, granskning
/// 0102, fynd 4.)
pub const NADES: usize = 20;
/// The most mines lying at once: three for each of ten (granskning 0100,
/// fynd 5). One more takes the place of its layer's oldest, else of the
/// oldest of the team with the most lying.
pub const MINES: usize = 30;
/// A mine is armed this long after it is laid; armed, it is looked at
/// every [`MINE_BEAT`], and bursts as a grenade does when one it is
/// against stands within [`MINE_REACH`] of it along the floor and
/// [`MINE_HIGH`] up or down.
pub const MINE_ARM: i64 = 1_500;
pub const MINE_BEAT: i64 = 100;
pub const MINE_REACH: i32 = 7 * M / 10;
pub const MINE_HIGH: i32 = 6 * M / 10;
/// How far before the feet a mine is laid, and how soon the next.
pub const MINE_AHEAD: i32 = M / 2;
pub const MINE_AGAIN: i64 = 600;
/// One of the other team sees a mine within this of it: a faint light
/// on the floor (granskning 0100, fynd 4).
pub const MINE_SEEN: i32 = 2 * M;
/// The team of a mine whose layer has left (granskning 0100, fynd 7):
/// it is nobody's, and harms everyone.
const NO_TEAM: u8 = 2;
/// The most clouds of smoke at once; one more takes the oldest's place.
pub const CLOUDS: usize = 6;
/// The most fires at once; one more takes the place of the one that
/// ends first.
pub const FIRES: usize = 4;
/// `Nade::kind` of a place with no grenade in it.
pub const FREE: u8 = 255;
const NEVER: i64 = i64::MAX;

/// The flight is taken this often.
pub const BEAT: i64 = 20;
/// The speed of a throw along the way the thrower looks, 15 m/s, and
/// the speed upwards it gets besides.
pub const THROW: i32 = 960;
/// How hard a bot throws ([`throw_speed`] of it is [`THROW`]).
pub const BOT_FORCE: u8 = 177;

/// How fast a grenade leaves the hand when it is thrown with `force`:
/// from a little over half of [`THROW`] for a toss to a fifth more than it
/// for a throw as hard as an arm throws (`crate::FORCE`).
pub fn throw_speed(force: u8) -> i32 {
    THROW * (550 + 650 * i32::from(force) / i32::from(crate::FORCE)) / 1000
}
pub const LIFT: i32 = 130;
/// What a grenade's speed upwards loses each beat, and the fastest it
/// falls.
pub const FALL: i32 = 16;
pub const FASTEST_FALL: i32 = -2_400;
/// A grenade goes off this long after it was thrown.
pub const FUSE: i64 = 1_600;
/// A smoke grenade goes off where it comes to lie, this long after it
/// lies (Arena 18): its smoke rises from the ground, and does not burst
/// out in the air over where it was going. One that never comes to lie
/// goes off `SMOKE_LATEST` after it was thrown.
pub const SETTLE: i64 = 300;
pub const SMOKE_LATEST: i64 = 6_000;
/// A grenade launcher's round (`weapons::LAUNCHER`, Arena 18): not one a
/// figure carries in its hand. It leaves the muzzle at `SHELL_SPEED`
/// along the aim, falls as a grenade does, and bursts where it first
/// meets something or someone, within `SHELL_REACH`, at most
/// `SHELL_MOST`; one that meets nothing bursts `SHELL_LIFE` after it was
/// fired. For its first `SHELL_SAFE` it passes its own shooter.
pub const SHELL: u8 = 5;
pub const SHELL_SPEED: i32 = 2_000;
pub const SHELL_REACH: i32 = 5 * M;
pub const SHELL_MOST: i64 = 115;
pub const SHELL_LIFE: i64 = 4_000;
pub const SHELL_SAFE: i64 = 150;
/// A mage's fireball (Arena 23): it flies as a launcher's round, slower,
/// and where it meets something it bursts a little, within
/// [`FIREBALL_REACH`] at most [`FIREBALL_MOST`], and leaves a fire that
/// burns [`FIREBALL_FIRE_MS`].
pub const FIREBALL: u8 = 6;
pub const FIREBALL_SPEED: i32 = 1_400;
pub const FIREBALL_REACH: i32 = 5 * M / 2;
pub const FIREBALL_MOST: i64 = 45;
pub const FIREBALL_LIFE: i64 = 3_000;
pub const FIREBALL_FIRE_MS: i64 = 3_500;
/// A chemist's gas (Arena 23): thrown as a smoke grenade, it is a cloud
/// that hides as smoke does and for [`GAS_MS`] harms those of the other
/// team in it by [`GAS_HARM`] a beat of the fires, through any vest.
pub const GAS: u8 = 7;
pub const GAS_MS: i64 = 7_000;
pub const GAS_HARM: u8 = 4;
/// A mage's staff's bolt (Arena 25, `weapons::STAFF`): it flies as a
/// launcher's round, faster and so nearly straight, and where it meets
/// something or someone bursts a little, within [`BOLT_REACH`] at most
/// [`BOLT_MOST`]; one that meets nothing bursts [`BOLT_LIFE`] after it
/// was fired.
pub const BOLT: u8 = 9;
pub const BOLT_SPEED: i32 = 2_400;
pub const BOLT_REACH: i32 = 3 * M / 2;
pub const BOLT_MOST: i64 = 55;
pub const BOLT_LIFE: i64 = 1_200;
/// A bolt bursts this far before where it met a body: its burst is
/// counted from that far nearer the middle of each it reaches, so a
/// bolt that meets one takes all of [`BOLT_MOST`] (granskning 0102,
/// fynd 1: it took 21 of 48 in the chest).
pub const BOLT_NEAR: i64 = M as i64 / 2;
/// Explosive (Arena 27, `crate::weapons::gear::C4`): set on the floor as
/// a mine is, it goes off [`C4_FUSE`] after. It breaks everything that
/// breaks within [`C4_BREAKS`], and harms as a grenade does, more: at
/// most [`C4_MOST`] within [`C4_REACH`].
pub const C4: u8 = 10;
pub const C4_FUSE: i64 = 4_000;
pub const C4_REACH: i32 = 5 * M;
pub const C4_MOST: i64 = 330;
pub const C4_BREAKS: i32 = 4 * M;
/// A bike left at speed rolling on by itself (Arena 24, `crate::ride`):
/// not a grenade, but it is looked at in a grenade's beats and goes to
/// the page as one, its paint in `v.2`. It never goes off.
pub const BIKE_ROLL: u8 = 8;
/// A radio-controlled drone of the race (Arena 32, `crate::race`): it
/// flies level over the ground along the track to a bike ahead, and
/// bursts as a launcher's round. Its horizontal speed in `v`, nothing
/// upwards.
pub const DRONE: u8 = 11;

/// Whether grenades of `kind` fly as a launcher's round: straight on to
/// what they meet first, and burst there.
pub const fn flies(kind: u8) -> bool {
    kind == SHELL || kind == FIREBALL || kind == BOLT
}

/// How long a round of `kind` flies at most ([`flies`]).
const fn life_of(kind: u8) -> i64 {
    match kind {
        FIREBALL => FIREBALL_LIFE,
        BOLT => BOLT_LIFE,
        _ => SHELL_LIFE,
    }
}
/// A grenade is this far from what it touches: its own size.
pub const R: i32 = 6 * M / 100;
/// What it keeps, in 256ths, of its speed into what it hits, of its
/// speed along a wall, and of its speed along what it lands on.
const BOUNCE: i32 = 110;
const GRAZE: i32 = 230;
const SLIDE: i32 = 180;
/// Slower than this after it has landed on something, it lies.
const STILL: i32 = 70;

/// A bursting grenade harms within this distance: `HE_MOST` at none,
/// falling with the square of what is left of the reach.
pub const HE_REACH: i32 = 7 * M;
pub const HE_MOST: i64 = 110;
/// A blinding grenade blinds for `FLASH_MOST` ms a figure within
/// `FLASH_NEAR` that looks its way, less further off and nothing at
/// `FLASH_FAR`, and less the more the figure looks away, down to three
/// tenths with its back to it; under `FLASH_LEAST` is nothing.
pub const FLASH_NEAR: i32 = 6 * M;
pub const FLASH_FAR: i32 = 30 * M;
pub const FLASH_MOST: i64 = 3_500;
pub const FLASH_LEAST: i64 = 300;
/// A cloud of smoke: how far it reaches from its middle, how long it
/// stays, and how high over the grenade its middle is.
pub const CLOUD_R: i32 = 35 * M / 10;
pub const CLOUD_MS: i64 = 14_000;
pub const CLOUD_UP: i32 = 12 * M / 10;

/// A mine lying on the floor (Arena 24, [`MINE`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landmine {
    /// Where it lies, on the floor.
    pub p: (i32, i32, i32),
    /// Who laid it, and for which team.
    pub by: u8,
    pub team: u8,
    /// When it is armed; never where there is no mine.
    pub armed: i64,
    /// The number its layer came in with (`Figure::since`): another in
    /// the place since is not its layer (granskning 0100, fynd 7). The
    /// room's alone; a page is not told it.
    pub since: u32,
}

impl Landmine {
    pub const NONE: Landmine = Landmine {
        p: (0, 0, 0),
        by: 0,
        team: 0,
        armed: NEVER,
        since: 0,
    };

    /// Whether there is a mine here.
    pub fn lies(&self) -> bool {
        self.armed != NEVER
    }
}

/// A grenade that has been thrown and has not gone off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nade {
    /// What it is (`HE`, `FLASH`, `SMOKE`), or [`FREE`].
    pub kind: u8,
    /// Who threw it, and for which team.
    pub by: u8,
    pub team: u8,
    /// Which throw of the room's it is.
    pub id: u16,
    /// Where it is, and how fast it goes, in units a ms.
    pub p: (i32, i32, i32),
    pub v: (i32, i32, i32),
    /// When its flight is next taken, never once it lies; and when it
    /// goes off.
    pub step_at: i64,
    pub fuse: i64,
}

impl Nade {
    pub const NONE: Nade = Nade {
        kind: FREE,
        by: 0,
        team: 0,
        id: 0,
        p: (0, 0, 0),
        v: (0, 0, 0),
        step_at: NEVER,
        fuse: NEVER,
    };
}

/// A fire of napalm: from where it went off it spreads on the floor to
/// [`FIRE_R`] in [`FIRE_GROW`] ms, and burns until `until`; it harms those
/// in it every [`FIRE_BEAT`] ms by [`FIRE_HARM`], through any vest. Who
/// threw it, and for which team (a part of it to the thrower's own, as a
/// bursting one).
pub const FIRE_R: i32 = 3 * M;
pub const FIRE_FIRST_R: i32 = M;
pub const FIRE_GROW: i64 = 700;
pub const FIRE_MS: i64 = 7_000;
pub const FIRE_BEAT: i64 = 250;
pub const FIRE_HARM: u8 = 6;
/// It reaches this far above its floor, and a little below (a step).
pub const FIRE_HIGH: i32 = 3 * M / 2;
pub const FIRE_LOW: i32 = M / 2;
/// How high above its floor a fire reaches over what lies on it, and
/// above a figure's feet it is reached ([`Fire::reaches`]).
pub const FIRE_OVER: i32 = M / 4;
/// The burst as it goes off: within this reach, at most this much, the
/// way a bursting grenade's falls off (`bursts`), through any vest.
pub const FIRE_BURST_REACH: i32 = 7 * M / 2;
pub const FIRE_BURST_MOST: i64 = 35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fire {
    /// On the floor where it went off.
    pub p: (i32, i32, i32),
    pub t0: i64,
    pub until: i64,
    pub by: u8,
    pub team: u8,
}

impl Fire {
    pub const NONE: Fire = Fire {
        p: (0, 0, 0),
        t0: 0,
        until: 0,
        by: 0,
        team: 0,
    };

    /// How far it reaches at `t`: nothing before it began or after it
    /// ended.
    pub fn r(&self, t: i64) -> i32 {
        if t < self.t0 || t >= self.until {
            return 0;
        }
        let grown = (t - self.t0).min(FIRE_GROW);
        FIRE_FIRST_R + ((i64::from(FIRE_R - FIRE_FIRST_R) * grown) / FIRE_GROW) as i32
    }

    /// Whether a figure that stands at `p` with its feet at `z` is in it
    /// at `t`: near enough and at about its height, and with nothing of
    /// `ground` between the fire's middle and its feet a hand above the
    /// floor (granskning 0075, fynd 1: it burnt through walls). What is
    /// lower than that, a kerb or a step, it goes over.
    pub fn burns(&self, ground: &Ground<'_>, t: i64, p: (i32, i32), z: i32) -> bool {
        let r = i64::from(self.r(t));
        let (dx, dy) = (i64::from(p.0 - self.p.0), i64::from(p.1 - self.p.1));
        let near = r > 0
            && dx * dx + dy * dy < r * r
            && z >= self.p.2 - FIRE_LOW
            && z <= self.p.2 + FIRE_HIGH;
        near && self.reaches(ground, p, z)
    }

    /// Whether nothing of `ground` stands between the fire's middle and
    /// a point at `p`, `z`, each [`FIRE_OVER`] above its floor: the fire
    /// burns, and is drawn, only on its own side of a wall.
    pub fn reaches(&self, ground: &Ground<'_>, p: (i32, i32), z: i32) -> bool {
        let lift = i64::from(FIRE_OVER);
        let from: V = (
            i64::from(self.p.0),
            i64::from(self.p.1),
            i64::from(self.p.2) + lift,
        );
        let to: V = (i64::from(p.0), i64::from(p.1), i64::from(z) + lift);
        shot::clear(ground, from, to)
    }
}

/// What the burst of a fire grenade does to one `far` from it: harm only,
/// through any vest.
pub fn flares(far: i64) -> u8 {
    let reach = i64::from(FIRE_BURST_REACH);
    if far >= reach {
        return 0;
    }
    let left = reach - far;
    (FIRE_BURST_MOST * left * left / (reach * reach)) as u8
}

/// Whether one of `clouds` that is there at `t` hides `b` from `a`: as
/// the room judges it ([`State::smoked`]), and as a client does from the
/// clouds it is told of.
pub fn hidden(clouds: &[Cloud], t: i64, a: V, b: V) -> bool {
    clouds.iter().any(|c| {
        c.until > t
            && through(
                a,
                b,
                (i64::from(c.p.0), i64::from(c.p.1), i64::from(c.p.2)),
                i64::from(CLOUD_R),
            )
    })
}

/// A cloud of smoke about `p`, from `t0` until `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cloud {
    pub p: (i32, i32, i32),
    pub t0: i64,
    pub until: i64,
    /// A chemist's gas ([`GAS`]), and who threw it for which team.
    pub gas: bool,
    pub by: u8,
    pub team: u8,
}

impl Cloud {
    pub const NONE: Cloud = Cloud {
        p: (0, 0, 0),
        t0: 0,
        until: 0,
        gas: false,
        by: 0,
        team: 0,
    };
}

/// One part in this many of a beat's way.
const WHOLE: i64 = 1 << 20;

/// How far along the way `d` from `a` a point first meets the box from
/// `lo` to `hi`, in parts of [`WHOLE`], and through which of its sides
/// (0 one across x, 1 across y, 2 across z). A point that begins in the
/// box, or on a side it moves away from, does not meet it.
fn meets(a: [i64; 3], d: [i64; 3], lo: [i64; 3], hi: [i64; 3]) -> Option<(i64, usize)> {
    let (mut enter, mut side, mut exit) = (i64::MIN, 0, i64::MAX);
    for k in 0..3 {
        if d[k] == 0 {
            if a[k] <= lo[k] || a[k] >= hi[k] {
                return None;
            }
            continue;
        }
        let (near, far) = if d[k] > 0 {
            (lo[k], hi[k])
        } else {
            (hi[k], lo[k])
        };
        let t0 = (near - a[k]) * WHOLE / d[k];
        let t1 = (far - a[k]) * WHOLE / d[k];
        if t0 > enter {
            enter = t0;
            side = k;
        }
        exit = exit.min(t1);
    }
    // It begins outside (`enter` is not before the beginning), gets
    // there within the way, and leaves after it came.
    ((0..=WHOLE).contains(&enter) && enter < exit).then_some((enter, side))
}

/// One beat of a grenade's flight over `ground`, from `p` at speed `v`.
/// True when it lies still after it.
pub fn step(ground: &Ground<'_>, p: &mut (i32, i32, i32), v: &mut (i32, i32, i32)) -> bool {
    flight(ground, p, v, false).0
}

/// A beat of a flight, as [`step`]: whether it lies after it, and whether
/// it met something. With `stop` it stops where it first meets
/// something, and goes no further (a launcher's round, [`SHELL`]).
pub fn flight(
    ground: &Ground<'_>,
    p: &mut (i32, i32, i32),
    v: &mut (i32, i32, i32),
    stop: bool,
) -> (bool, bool) {
    v.2 = (v.2 - FALL).max(FASTEST_FALL);
    let r = i64::from(R);
    let (hx, hy) = (i64::from(ground.hx) - r, i64::from(ground.hy) - r);
    let mut a = [i64::from(p.0), i64::from(p.1), i64::from(p.2)];
    let mut vel = [i64::from(v.0), i64::from(v.1), i64::from(v.2)];
    // What is left of the beat, in parts of `WHOLE`.
    let mut left = WHOLE;
    let mut lies = false;
    let mut met = false;
    // It meets a few things in a beat at most; after them it stays
    // where it is until the next.
    for _ in 0..4 {
        if left <= 0 {
            break;
        }
        let d = [
            vel[0] * BEAT * left / WHOLE,
            vel[1] * BEAT * left / WHOLE,
            vel[2] * BEAT * left / WHOLE,
        ];
        if d == [0, 0, 0] {
            break;
        }
        // The first thing in the way: the floor, the map's edge, a solid.
        let mut first: Option<(i64, usize, i64)> = None;
        let mut take = |t: i64, side: usize, at: i64| {
            if first.is_none_or(|(best, _, _)| t < best) {
                first = Some((t, side, at));
            }
        };
        if d[2] < 0 && a[2] + d[2] < r {
            take(((r - a[2]) * WHOLE / d[2]).max(0), 2, r);
        }
        for (k, edge) in [(0, hx), (1, hy)] {
            if d[k] > 0 && a[k] + d[k] > edge {
                take(((edge - a[k]) * WHOLE / d[k]).max(0), k, edge);
            } else if d[k] < 0 && a[k] + d[k] < -edge {
                take(((-edge - a[k]) * WHOLE / d[k]).max(0), k, -edge);
            }
        }
        let end = [a[0] + d[0], a[1] + d[1], a[2] + d[2]];
        let near = ground.near_box(
            (a[0].min(end[0]) - r, a[1].min(end[1]) - r),
            (a[0].max(end[0]) + r, a[1].max(end[1]) + r),
        );
        for s in near {
            let lo = [
                i64::from(s.x0) - r,
                i64::from(s.y0) - r,
                i64::from(s.z0) - r,
            ];
            let hi = [
                i64::from(s.x1) + r,
                i64::from(s.y1) + r,
                i64::from(s.z1) + r,
            ];
            if (0..3).any(|k| a[k].max(end[k]) < lo[k] || a[k].min(end[k]) > hi[k]) {
                continue;
            }
            if let Some((t, side)) = meets(a, d, lo, hi) {
                let at = if d[side] > 0 { lo[side] } else { hi[side] };
                take(t, side, at);
            }
        }
        let Some((t, side, at)) = first else {
            a = end;
            break;
        };
        // To where it meets it, exactly on the side it met.
        for k in 0..3 {
            a[k] += d[k] * t / WHOLE;
        }
        a[side] = at;
        met = true;
        if stop {
            break;
        }
        left -= left * t / WHOLE + 1;
        let down = side == 2 && vel[2] < 0;
        vel[side] = -vel[side] * i64::from(BOUNCE) / 256;
        for (k, speed) in vel.iter_mut().enumerate() {
            if k != side {
                *speed = *speed * i64::from(if down { SLIDE } else { GRAZE }) / 256;
            }
        }
        if down && vel[2] < i64::from(STILL) {
            // It has landed: it rolls, and soon lies.
            vel[2] = 0;
            if vel[0].abs() + vel[1].abs() < i64::from(STILL) {
                vel = [0, 0, 0];
                lies = true;
                break;
            }
        }
    }
    *p = (a[0] as i32, a[1] as i32, a[2] as i32);
    *v = (vel[0] as i32, vel[1] as i32, vel[2] as i32);
    (lies, met)
}

/// The distance between two points.
fn apart(a: V, b: V) -> i64 {
    let (x, y, z) = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    isqrt(x * x + y * y + z * z)
}

/// Whether the way from `a` to `b` goes through a ball of `r` about `c`.
fn through(a: V, b: V, c: V, r: i64) -> bool {
    let ab = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
    let ac = (c.0 - a.0, c.1 - a.1, c.2 - a.2);
    let len2 = i128::from(ab.0) * i128::from(ab.0)
        + i128::from(ab.1) * i128::from(ab.1)
        + i128::from(ab.2) * i128::from(ab.2);
    let dot = i128::from(ab.0) * i128::from(ac.0)
        + i128::from(ab.1) * i128::from(ac.1)
        + i128::from(ab.2) * i128::from(ac.2);
    let t = dot.clamp(0, len2.max(1));
    let den = len2.max(1);
    // The point of the way nearest the ball's middle.
    let q = (
        i128::from(a.0) + i128::from(ab.0) * t / den,
        i128::from(a.1) + i128::from(ab.1) * t / den,
        i128::from(a.2) + i128::from(ab.2) * t / den,
    );
    let (x, y, z) = (
        q.0 - i128::from(c.0),
        q.1 - i128::from(c.1),
        q.2 - i128::from(c.2),
    );
    x * x + y * y + z * z <= i128::from(r) * i128::from(r)
}

/// How long a blinding grenade at `o` blinds an eye at `eye` that looks
/// the way `yaw` and `pitch` say, with nothing between them.
pub fn blinds(o: V, eye: V, yaw: u16, pitch: i16) -> i64 {
    let far = apart(o, eye);
    let near = if far <= i64::from(FLASH_NEAR) {
        256
    } else if far >= i64::from(FLASH_FAR) {
        0
    } else {
        256 * (i64::from(FLASH_FAR) - far) / i64::from(FLASH_FAR - FLASH_NEAR)
    };
    // How much it looks the grenade's way: the cosine, in parts of ONE.
    let d = trig::dir(yaw, pitch);
    let dot = i64::from(d.0) * (o.0 - eye.0)
        + i64::from(d.1) * (o.1 - eye.1)
        + i64::from(d.2) * (o.2 - eye.2);
    let cos = if far == 0 { i64::from(ONE) } else { dot / far };
    let one = i64::from(ONE);
    let faces = if cos >= one / 2 {
        256
    } else {
        (77 + (cos + one) * 179 / (one * 3 / 2)).clamp(77, 256)
    };
    FLASH_MOST * near * faces / 65_536
}

/// What a bursting grenade `far` away takes of a figure's strength and
/// armour, with `armour` on it.
pub fn bursts(far: i64, armour: u8) -> (u8, u8) {
    bursts_in(far, armour, HE_REACH, HE_MOST)
}

/// As [`bursts`], for a burst that harms within `reach`, `most` at none
/// (a launcher's round, [`SHELL`]).
pub fn bursts_in(far: i64, armour: u8, reach: i32, most: i64) -> (u8, u8) {
    let reach = i64::from(reach);
    if far >= reach {
        return (0, 0);
    }
    let left = reach - far;
    let harm = most * left * left / (reach * reach);
    if armour > 0 {
        let worn = (harm * 35 / 100).clamp(1, i64::from(armour));
        ((harm * 65 / 100).min(255) as u8, worn as u8)
    } else {
        (harm.min(255) as u8, 0)
    }
}

/// Whether a grenade at `p` touches nothing: no solid, and not the map's
/// edge. (The floor it may lie on.)
fn free(ground: &Ground<'_>, p: (i64, i64, i64)) -> bool {
    let r = i64::from(R);
    let (hx, hy) = (i64::from(ground.hx) - r, i64::from(ground.hy) - r);
    p.0.abs() < hx
        && p.1.abs() < hy
        && !ground.all().any(|s| {
            p.0 > i64::from(s.x0) - r
                && p.0 < i64::from(s.x1) + r
                && p.1 > i64::from(s.y0) - r
                && p.1 < i64::from(s.y1) + r
                && p.2 > i64::from(s.z0) - r
                && p.2 < i64::from(s.z1) + r
        })
}

impl State {
    /// Figure `i` fires a round of `kind` that [`flies`] the way `yaw`
    /// and `pitch` say: from half a metre before its eye, or from the eye
    /// when something is nearer, at its speed: a launcher's round
    /// ([`SHELL`]), a mage's fireball (Arena 23) or a staff's bolt (Arena
    /// 25). With no place for it in the table, the round is spent and
    /// nothing flies.
    pub(crate) fn launch_as(&mut self, i: usize, at: i64, yaw: u16, pitch: i16, kind: u8) {
        let now = self.t;
        let Some(k) = self.nades.iter().position(|n| n.kind == FREE) else {
            return;
        };
        let eye = self.eye_at(i, at);
        let d = trig::dir(yaw, pitch);
        let reach = i64::from(M) / 2;
        let muzzle = (
            eye.0 + i64::from(d.0) * reach / i64::from(ONE),
            eye.1 + i64::from(d.1) * reach / i64::from(ONE),
            eye.2 + i64::from(d.2) * reach / i64::from(ONE),
        );
        let ground = self.ground();
        let from = if shot::clear(&ground, eye, muzzle) && free(&ground, muzzle) {
            muzzle
        } else {
            eye
        };
        let speed = match kind {
            FIREBALL => FIREBALL_SPEED,
            BOLT => BOLT_SPEED,
            _ => SHELL_SPEED,
        };
        self.nades[k] = Nade {
            kind,
            by: i as u8,
            team: self.fig[i].team,
            id: self.nade_seq,
            p: (from.0 as i32, from.1 as i32, (from.2 as i32).max(R)),
            v: (d.0 * speed / ONE, d.1 * speed / ONE, d.2 * speed / ONE),
            step_at: now + BEAT,
            fuse: now + life_of(kind),
        };
        self.nade_seq = self.nade_seq.wrapping_add(1);
    }

    /// Where a launcher's round `n`, which went from `from` to where it is
    /// in a beat, first met a figure on the way, if it did: any but its
    /// shooter in its first [`SHELL_SAFE`].
    fn shell_hits(&self, n: &Nade, from: (i32, i32, i32), now: i64) -> Option<(i32, i32, i32)> {
        let a: V = (i64::from(from.0), i64::from(from.1), i64::from(from.2));
        let b: V = (i64::from(n.p.0), i64::from(n.p.1), i64::from(n.p.2));
        let len = apart(a, b);
        if len == 0 {
            return None;
        }
        let one = i64::from(ONE);
        let d = (
            ((b.0 - a.0) * one / len) as i32,
            ((b.1 - a.1) * one / len) as i32,
            ((b.2 - a.2) * one / len) as i32,
        );
        let young = now - (n.fuse - life_of(n.kind)) < SHELL_SAFE;
        let ground = self.ground();
        let by = usize::from(n.by).min(SLOTS - 1);
        let from_at = self.fig[by].pos(now);
        let mut first: Option<shot::Frac> = None;
        for j in 0..SLOTS {
            let g = &self.fig[j];
            if !self.target(j) || (young && j == by) {
                continue;
            }
            // Nor at first a teammate its shooter stands in, as a shot
            // passes one (`crate::MATE_ROOM`, granskning 0086, fynd 1).
            if young && !self.foes(by, j) {
                let p = g.pos(now);
                let (dx, dy) = (i64::from(p.0 - from_at.0), i64::from(p.1 - from_at.1));
                if dx * dx + dy * dy < crate::MATE_ROOM * crate::MATE_ROOM {
                    continue;
                }
            }
            let body = shot::shown(&ground, &g.body(now));
            if let Some((t, _)) = shot::ray_figure(a, d, &body) {
                if t.units() <= len && first.is_none_or(|f| t.lt(f)) {
                    first = Some(t);
                }
            }
        }
        first.map(|t| {
            let p = t.at(a, d);
            (p.0 as i32, p.1 as i32, (p.2 as i32).max(R))
        })
    }

    /// Figure `i` throws the grenade in its hand the way `yaw` and
    /// `pitch` say, and takes its weapon again.
    pub(crate) fn throw(&mut self, i: usize, yaw: u16, pitch: i16, force: u8) {
        let now = self.t;
        let Some(kind) = self.fig[i].nade_in_hand() else {
            return;
        };
        if kind == MINE {
            self.lay_mine(i, yaw);
            return;
        }
        let Some(k) = self.nades.iter().position(|n| n.kind == FREE) else {
            return;
        };
        let eye = self.eye_at(i, now);
        let d = trig::dir(yaw, pitch);
        // From an arm's length before the eye, unless something is
        // nearer than that: then from the eye.
        let reach = i64::from(M) * 4 / 10;
        let hand = (
            eye.0 + i64::from(d.0) * reach / i64::from(ONE),
            eye.1 + i64::from(d.1) * reach / i64::from(ONE),
            eye.2 + i64::from(d.2) * reach / i64::from(ONE) - i64::from(M) / 10,
        );
        // And from the eye when the hand is so near something that the
        // grenade would begin in touch with it: a flight is followed
        // from outside what it meets (`step`), so one that began within
        // a grenade's own size of a wall went through the wall.
        let ground = self.ground();
        let from = if shot::clear(&ground, eye, hand) && free(&ground, hand) {
            hand
        } else {
            eye
        };
        let p = (from.0 as i32, from.1 as i32, (from.2 as i32).max(R));
        self.nades[k] = Nade {
            kind,
            by: i as u8,
            team: self.fig[i].team,
            id: self.nade_seq,
            p,
            v: {
                let speed = throw_speed(force);
                (
                    d.0 * speed / ONE,
                    d.1 * speed / ONE,
                    d.2 * speed / ONE + LIFT,
                )
            },
            step_at: now + BEAT,
            fuse: now + if kind == SMOKE { SMOKE_LATEST } else { FUSE },
        };
        self.nade_seq = self.nade_seq.wrapping_add(1);
        let f = &mut self.fig[i];
        // (A chemist may carry two napalm, Arena 25.)
        let k = usize::from(kind);
        f.nades[k] = f.nades[k].saturating_sub(1);
        f.yaw = yaw;
        f.pitch = pitch;
        f.hand = f.armed_hand();
        f.ready = now + i64::from(weapons::get(f.weapon()).draw);
        f.burst = 0;
        self.rewalk(i);
        self.happened(hap::THROW, i as u8, kind, 0, p);
    }

    /// The grenade at place `k` at this tick: it goes off, or takes a
    /// beat of its flight, or neither.
    pub(crate) fn nade_tick(&mut self, k: usize) {
        let now = self.t;
        let mut n = self.nades[k];
        if n.kind == BIKE_ROLL {
            if now >= n.step_at {
                self.roll(k);
            }
            return;
        }
        if n.kind == DRONE {
            if now >= n.step_at.min(n.fuse) {
                self.drone_step(k);
            }
            return;
        }
        if now >= n.fuse {
            self.nades[k] = Nade::NONE;
            self.goes_off(&n);
        } else if flies(n.kind) && now >= n.step_at {
            // A launcher's round: to what it meets first in this beat,
            // the ground or a figure, and it bursts there.
            let from = n.p;
            let (_, met) = flight(&self.ground(), &mut n.p, &mut n.v, true);
            let hit = self.shell_hits(&n, from, now);
            if let Some(at) = hit {
                n.p = at;
            }
            if met || hit.is_some() {
                self.nades[k] = Nade::NONE;
                self.goes_off(&n);
            } else {
                n.step_at = now + BEAT;
                self.nades[k] = n;
            }
        } else if now >= n.step_at {
            let lies = step(&self.ground(), &mut n.p, &mut n.v);
            n.step_at = if lies { NEVER } else { now + BEAT };
            if lies && (n.kind == SMOKE || n.kind == GAS) {
                n.fuse = n.fuse.min(now + SETTLE);
            }
            self.nades[k] = n;
        }
    }

    /// Figure `i` lays a mine from its hand on the floor before its feet,
    /// the way `yaw` says, where there is room for it there and nothing
    /// between, else at its feet (as a weapon is dropped,
    /// `State::drop_held`; granskning 0100, fynd 3); and takes the next in
    /// hand, or its weapon when it was the last. Nothing else is said of
    /// it: the other team cannot tell when or where (fynd 1); its own
    /// team sees it among the mines it may know of.
    fn lay_mine(&mut self, i: usize, yaw: u16) {
        let now = self.t;
        let Some(k) = self.mine_place(i) else {
            return;
        };
        let p = self.lay_spot(i, yaw);
        let f = &self.fig[i];
        self.mines[k] = Landmine {
            p,
            by: i as u8,
            team: f.team,
            armed: now + MINE_ARM,
            since: f.since,
        };
        self.mine_at = self.mine_at.min(now + MINE_ARM);
        let f = &mut self.fig[i];
        let k = usize::from(MINE);
        f.nades[k] = f.nades[k].saturating_sub(1);
        f.yaw = yaw;
        f.burst = 0;
        if f.nades[k] > 0 {
            f.ready = now + MINE_AGAIN;
        } else {
            // The weapon in hand: it goes at the weapon's speed, which
            // everyone sees.
            f.hand = f.armed_hand();
            f.ready = now + i64::from(weapons::get(f.weapon()).draw);
            self.rewalk(i);
        }
    }

    /// Figure `i` sets the explosive in its hand on the floor, where a
    /// mine would be laid (Arena 27), and takes its weapon again. It is
    /// seen by everyone, as a grenade lying is, and goes off
    /// [`C4_FUSE`] after; with no place for it, it is not set.
    pub(crate) fn set_c4(&mut self, i: usize, yaw: u16) {
        let now = self.t;
        let Some(k) = self.nades.iter().position(|n| n.kind == FREE) else {
            return;
        };
        let p = self.lay_spot(i, yaw);
        self.nades[k] = Nade {
            kind: C4,
            by: i as u8,
            team: self.fig[i].team,
            id: self.nade_seq,
            p,
            v: (0, 0, 0),
            step_at: NEVER,
            fuse: now + C4_FUSE,
        };
        self.nade_seq = self.nade_seq.wrapping_add(1);
        self.happened(hap::THROW, i as u8, C4, 0, p);
        let f = &mut self.fig[i];
        f.c4 = 0;
        f.yaw = yaw;
        f.burst = 0;
        f.hand = f.armed_hand();
        f.ready = now + i64::from(weapons::get(f.weapon()).draw);
        self.rewalk(i);
    }

    /// Where figure `i` facing `yaw` sets something on the floor: half a
    /// metre before its feet where there is room and nothing between,
    /// else at its feet (a mine, Arena 24; explosive, Arena 27).
    fn lay_spot(&self, i: usize, yaw: u16) -> (i32, i32, i32) {
        let now = self.t;
        let b = self.fig[i].body(now);
        let ground = self.ground();
        let feet = ground.stand(b.p, b.z);
        let d = trig::dir(yaw, 0);
        let ahead = (
            b.p.0 + d.0 * MINE_AHEAD / ONE,
            b.p.1 + d.1 * MINE_AHEAD / ONE,
        );
        let waist = i64::from(b.z + M / 2);
        let from: V = (i64::from(b.p.0), i64::from(b.p.1), waist);
        let to: V = (i64::from(ahead.0), i64::from(ahead.1), waist);
        let there = ground.stand(ahead, b.z);
        let on = if (there.z - feet.z).abs() < MINE_HIGH / 2
            && ground.fits(ahead, there.z, M / 3)
            && shot::clear(&ground, from, to)
        {
            there
        } else {
            feet
        };
        (on.p.0, on.p.1, on.z)
    }

    /// The place for a mine figure `i` lays: a free one; else that of its
    /// own oldest; else that of the oldest of the team with the most
    /// lying (granskning 0100, fynd 5).
    fn mine_place(&self, i: usize) -> Option<usize> {
        if let Some(k) = self.mines.iter().position(|m| !m.lies()) {
            return Some(k);
        }
        let oldest = |of: &dyn Fn(&Landmine) -> bool| {
            (0..MINES)
                .filter(|&k| of(&self.mines[k]))
                .min_by_key(|&k| self.mines[k].armed)
        };
        let me = (i as u8, self.fig[i].since);
        if let Some(k) = oldest(&|m| (m.by, m.since) == me) {
            return Some(k);
        }
        let lying = |t: u8| self.mines.iter().filter(|m| m.team == t).count();
        let most = (0..=NO_TEAM).max_by_key(|&t| (lying(t), t))?;
        oldest(&|m| m.team == most)
    }

    /// The mines looked at: one armed goes off under one it is against
    /// who stands on it, as a grenade that bursts where it lies. Where
    /// everyone is on their own, every other figure is one it is
    /// against; else the other team.
    pub(crate) fn mine_beat(&mut self) {
        let now = self.t;
        self.mine_at = NEVER;
        for k in 0..MINES {
            let m = self.mines[k];
            if !m.lies() {
                continue;
            }
            if m.armed > now {
                self.mine_at = self.mine_at.min(m.armed);
                continue;
            }
            let alone = self.alone();
            let ground = self.ground();
            let o: V = (
                i64::from(m.p.0),
                i64::from(m.p.1),
                i64::from(m.p.2) + i64::from(M) / 4,
            );
            let on = (0..SLOTS).any(|j| {
                let g = &self.fig[j];
                if !g.present
                    || !g.alive
                    || (alone && j == usize::from(m.by))
                    || (!alone && g.team == m.team)
                {
                    return false;
                }
                let b = g.body(now);
                let (dx, dy) = (i64::from(b.p.0 - m.p.0), i64::from(b.p.1 - m.p.1));
                // Nothing between, as the burst asks (granskning 0100,
                // fynd 3): none goes off through a wall.
                let (chest, head) = (shot::chest_of(&b), shot::head_of(&b));
                dx * dx + dy * dy <= i64::from(MINE_REACH).pow(2)
                    && (b.z - m.p.2).abs() <= MINE_HIGH
                    && (shot::clear(&ground, o, chest) || shot::clear(&ground, o, head))
            });
            if on {
                self.mines[k] = Landmine::NONE;
                // Its layer's while the layer is in the room (fynd 7).
                let layer = &self.fig[usize::from(m.by).min(SLOTS - 1)];
                let theirs = layer.present && layer.since == m.since;
                let n = Nade {
                    kind: HE,
                    by: m.by,
                    team: if theirs { m.team } else { NO_TEAM },
                    id: self.nade_seq,
                    p: m.p,
                    v: (0, 0, 0),
                    step_at: NEVER,
                    fuse: now,
                };
                self.nade_seq = self.nade_seq.wrapping_add(1);
                self.goes_off_as(&n, weapons::MINED);
            } else {
                self.mine_at = self.mine_at.min(now + MINE_BEAT);
            }
        }
    }

    /// What grenade `n` does where it is.
    pub(crate) fn goes_off(&mut self, n: &Nade) {
        self.goes_off_as(n, AS_WEAPON);
    }

    /// The same, those it puts out said to be put out with `said` (a
    /// mine's [`weapons::MINED`]) where it does not say its own.
    fn goes_off_as(&mut self, n: &Nade, said: u8) {
        let now = self.t;
        let ground = self.ground();
        self.happened(hap::BANG, n.by, n.kind, 0, n.p);
        // A grenade bursts a hand over where it is; a launcher's round,
        // which stopped where it met something, a little back the way it
        // came, so that the burst is on this side of what it met, above
        // or below (granskning 0086, fynd 2).
        let o: V = if flies(n.kind) {
            let v = (i64::from(n.v.0), i64::from(n.v.1), i64::from(n.v.2));
            let speed = isqrt(v.0 * v.0 + v.1 * v.1 + v.2 * v.2).max(1);
            let back = i64::from(M) * 15 / 100;
            (
                i64::from(n.p.0) - v.0 * back / speed,
                i64::from(n.p.1) - v.1 * back / speed,
                i64::from(n.p.2) - v.2 * back / speed,
            )
        } else {
            (
                i64::from(n.p.0),
                i64::from(n.p.1),
                i64::from(n.p.2) + i64::from(M) / 4,
            )
        };
        match n.kind {
            // One that goes off between rounds harms nobody. In the
            // seconds after a round it harms as a shot then puts out
            // (Arena 11: the owner wanted to fight on after a round is
            // won; granskning 0072, fynd 4).
            HE | SHELL | FIREBALL | BOLT | C4 if !self.may_fight() => {}
            HE | SHELL | FIREBALL | BOLT | C4 => {
                let (reach, most, weapon) = match n.kind {
                    C4 => (C4_REACH, C4_MOST, weapons::BLAST),
                    SHELL => (SHELL_REACH, SHELL_MOST, weapons::LAUNCHER),
                    FIREBALL => (FIREBALL_REACH, FIREBALL_MOST, AS_WEAPON),
                    BOLT => (BOLT_REACH, BOLT_MOST, weapons::STAFF),
                    _ => (HE_REACH, HE_MOST, said),
                };
                let by = usize::from(n.by);
                // Explosive takes away what breaks about it first, so that
                // it harms those behind what it opened as well (granskning
                // 0104, fynd 5).
                let ground = if n.kind == C4 {
                    self.blast_walls(o, C4_BREAKS);
                    self.ground()
                } else {
                    ground
                };
                for j in 0..SLOTS {
                    let g = self.fig[j];
                    // It harms everyone in reach: the thrower's own team
                    // a part of it (friendly fire, `TEAM_HARM_NADE`). A
                    // passenger in a race is its bike (Arena 32).
                    if !self.target(j) {
                        continue;
                    }
                    let own = !self.alone() && g.team == n.team && j != by;
                    let body = g.body(now);
                    let (chest, head) = (shot::chest_of(&body), shot::head_of(&body));
                    if !shot::clear(&ground, o, chest) && !shot::clear(&ground, o, head) {
                        continue;
                    }
                    let far = if n.kind == BOLT {
                        (apart(o, chest) - BOLT_NEAR).max(0)
                    } else {
                        apart(o, chest)
                    };
                    let (harm, worn) = bursts_in(far, g.armour, reach, most);
                    let (harm, worn) = if own {
                        (
                            crate::team_harm(harm, crate::TEAM_HARM_NADE),
                            crate::team_harm(worn, crate::TEAM_HARM_NADE),
                        )
                    } else {
                        (harm, worn)
                    };
                    let harm = self.tough(j, harm);
                    if harm == 0 {
                        continue;
                    }
                    // Its thrower may have left, and someone else have
                    // the place: then it is nobody's.
                    let from = if self.fig[by].present && self.fig[by].team == n.team {
                        by
                    } else {
                        j
                    };
                    self.fig[j].armour = g.armour - worn;
                    self.dealt_by_nade(from, j, u16::from(harm.min(g.hp)));
                    self.happened(
                        hap::HIT,
                        from as u8,
                        j as u8,
                        harm.min(g.hp),
                        (chest.0 as i32, chest.1 as i32, chest.2 as i32),
                    );
                    if harm >= g.hp {
                        self.put_out(j, from, weapon, 0);
                    } else {
                        self.fig[j].hp = g.hp - harm;
                        if !own {
                            bot::hurt(self, j, from);
                        }
                    }
                }
                // What breaks about it is worn down (Arena 22); explosive
                // took it away above (Arena 27).
                if n.kind != C4 {
                    self.burst_walls(o, reach);
                }
                // A fireball leaves a fire where it burst (Arena 23).
                if n.kind == FIREBALL {
                    self.kindle(n, FIREBALL_FIRE_MS);
                }
            }
            FLASH => {
                for j in 0..SLOTS {
                    let g = self.fig[j];
                    if !g.present || !g.alive {
                        continue;
                    }
                    let eye = shot::eye_of(&g.body(now));
                    if !shot::clear(&ground, o, eye) {
                        continue;
                    }
                    let ms = blinds(o, eye, g.yaw, g.pitch);
                    if ms >= FLASH_LEAST && now + ms > g.blind {
                        self.fig[j].blind_t = now;
                        self.fig[j].blind = now + ms;
                        self.fig[j].blind_by = n.by;
                        self.fig[j].trigger = false;
                    }
                }
            }
            FIRE => {
                self.kindle(n, FIRE_MS);
                if self.may_fight() {
                    let by = usize::from(n.by);
                    for j in 0..SLOTS {
                        let g = self.fig[j];
                        if !self.target(j) {
                            continue;
                        }
                        let body = g.body(now);
                        let chest = shot::chest_of(&body);
                        if !shot::clear(&ground, o, chest) {
                            continue;
                        }
                        let harm = flares(apart(o, chest));
                        self.burn(by, n.team, j, harm, chest);
                    }
                }
            }
            _ => {
                // The place of a cloud that is over, or the oldest's.
                let k = (0..CLOUDS)
                    .min_by_key(|&k| self.clouds[k].until)
                    .unwrap_or(0);
                let gas = n.kind == GAS;
                self.clouds[k] = Cloud {
                    p: (n.p.0, n.p.1, n.p.2 + CLOUD_UP),
                    t0: now,
                    until: now + if gas { GAS_MS } else { CLOUD_MS },
                    gas,
                    by: n.by,
                    team: n.team,
                };
                if gas {
                    self.fire_at = self.fire_at.min(now + FIRE_BEAT);
                }
            }
        }
    }

    /// Grenade `n` lights a fire where it went off, on what is under it,
    /// that burns for `ms`.
    fn kindle(&mut self, n: &Nade, ms: i64) {
        let now = self.t;
        let floor = (n.p.2 - R).max(0);
        let k = (0..FIRES).min_by_key(|&k| self.fires[k].until).unwrap_or(0);
        self.fires[k] = Fire {
            p: (n.p.0, n.p.1, floor),
            t0: now,
            until: now + ms,
            by: n.by,
            team: n.team,
        };
        self.fire_at = self.fire_at.min(now + FIRE_BEAT);
    }

    /// Figure `i`, a chemist, throws its gas the way it looks, as a bot
    /// throws (Arena 23).
    pub(crate) fn toss_gas(&mut self, i: usize) {
        let now = self.t;
        let Some(k) = self.nades.iter().position(|n| n.kind == FREE) else {
            return;
        };
        let f = self.fig[i];
        let eye = self.eye_at(i, now);
        let d = trig::dir(f.yaw, f.pitch);
        let p = (eye.0 as i32, eye.1 as i32, (eye.2 as i32).max(R));
        let speed = throw_speed(BOT_FORCE);
        self.nades[k] = Nade {
            kind: GAS,
            by: i as u8,
            team: f.team,
            id: self.nade_seq,
            p,
            v: (
                d.0 * speed / ONE,
                d.1 * speed / ONE,
                d.2 * speed / ONE + LIFT,
            ),
            step_at: now + BEAT,
            fuse: now + SMOKE_LATEST,
        };
        self.nade_seq = self.nade_seq.wrapping_add(1);
    }

    /// The fires harm those in them, and are looked at again in a beat
    /// while one burns. Between rounds, and before one, they harm nobody.
    pub(crate) fn fire_beat(&mut self) {
        let now = self.t;
        let fight = self.may_fight();
        let ground = self.ground();
        for k in 0..FIRES {
            let fire = self.fires[k];
            if fire.until <= now || !fight {
                continue;
            }
            for j in 0..SLOTS {
                let g = self.fig[j];
                if !self.target(j) {
                    continue;
                }
                let body = g.body(now);
                if fire.burns(&ground, now, body.p, body.z) {
                    let chest = shot::chest_of(&body);
                    self.burn(usize::from(fire.by), fire.team, j, FIRE_HARM, chest);
                }
            }
            // Wood in it burns (Arena 22).
            self.burn_walls(fire.p);
        }
        // A chemist's gas harms those of the other team in it (Arena 23).
        for k in 0..CLOUDS {
            let c = self.clouds[k];
            if !c.gas || c.until <= now || !fight {
                continue;
            }
            let o = (i64::from(c.p.0), i64::from(c.p.1), i64::from(c.p.2));
            for j in 0..SLOTS {
                let g = self.fig[j];
                if !self.target(j) || g.team == c.team {
                    continue;
                }
                let body = g.body(now);
                let (chest, head) = (shot::chest_of(&body), shot::head_of(&body));
                // Not through a wall (granskning 0096, fynd 5).
                let reaches = shot::clear(&ground, o, chest) || shot::clear(&ground, o, head);
                if apart(o, chest) < i64::from(CLOUD_R) && reaches {
                    self.burn(usize::from(c.by), c.team, j, GAS_HARM, chest);
                }
            }
        }
        let gas = self.clouds.iter().any(|c| c.gas && c.until > now);
        self.fire_at = if gas || self.fires.iter().any(|f| f.until > now) {
            now + FIRE_BEAT
        } else {
            NEVER
        };
    }

    /// Figure `j` is burnt by `harm` from a fire of `by`'s (of `team`):
    /// a part of it when `by` is of its own team and not itself, as a
    /// bursting grenade's; through any vest.
    fn burn(&mut self, by: usize, team: u8, j: usize, harm: u8, at: V) {
        let g = self.fig[j];
        // Fire does not burn a chemist (Arena 23).
        if self.faction_of(j) == crate::faction::CHEMISTS {
            return;
        }
        let own = !self.alone() && g.team == team && j != by;
        let harm = if own {
            crate::team_harm(harm, crate::TEAM_HARM_NADE)
        } else {
            harm
        };
        let harm = self.tough(j, harm);
        if harm == 0 {
            return;
        }
        // Its thrower may have left, and someone else have the place:
        // then it is nobody's.
        let from = if by < SLOTS && self.fig[by].present && self.fig[by].team == team {
            by
        } else {
            j
        };
        let taken = harm.min(g.hp);
        self.dealt_by_nade(from, j, u16::from(taken));
        self.happened(
            hap::HIT,
            from as u8,
            j as u8,
            taken,
            (at.0 as i32, at.1 as i32, at.2 as i32),
        );
        if harm >= g.hp {
            self.put_out(j, from, weapons::BURNT, 0);
        } else {
            self.fig[j].hp = g.hp - harm;
            if !own && from != j {
                bot::hurt(self, j, from);
            }
        }
    }

    /// Whether smoke hides `b` from `a` now.
    pub fn smoked(&self, a: V, b: V) -> bool {
        hidden(&self.clouds, self.t, a, b)
    }
}
