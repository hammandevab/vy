//! A bike in motion (Arena 24): one ridden fast into someone harms it a
//! little, and one left at speed rolls on by itself, harms whom it runs
//! into, and falls where it stops (the owner, 14 December).
//!
//! A rider going fast is looked at when it is stopped (`State::anchor`):
//! whom it is up against then, before it the way it went, it ran into
//! (the bodies are in each other's way, `State::blocks_for`; granskning
//! 0101, fynd 2). A rolling bike is looked at every grenade's beat
//! (`nade::BEAT`), as a grenade of its own kind ([`nade::BIKE_ROLL`]).

use crate::geo::{isqrt, Ground, FIGURE, M, P, STEP};
use crate::nade::{Nade, BEAT, BIKE_ROLL, FREE};
use crate::shot::{self, V};
use crate::weapons::{self, gear};
use crate::{bot, drops, hap, State, SLOTS};

const NEVER: i64 = i64::MAX;

/// A rider at least this fast (three fifths of a bike's speed, in units
/// a ms along the floor: riding, not riding slowly) and stopped harms
/// one of the other team it is up against ([`TOUCH`]), before it within
/// sixty degrees of the way it went and less than a metre up or down,
/// that it came at as fast (not one riding away as fast): by
/// [`RAM_MOST`] coming at a bike's full speed or faster, less slower;
/// and the same one not again within [`RAM_AGAIN`].
pub const RAM_FAST: i32 = weapons::BIKE_SPEED * 6 / 10;
pub const RAM_MOST: u8 = 20;
pub const RAM_AGAIN: i64 = 1_000;
/// Two figures are up against each other this near, middle to middle
/// along x or y: their squares touch, and a little more.
pub const TOUCH: i32 = 2 * FIGURE + M / 20;
/// The team of a rolling bike whose rider has left (granskning 0101, fynd
/// 5): it is nobody's, and harms everyone.
const NO_TEAM: u8 = 2;
/// A bike left as fast as [`RAM_FAST`] rolls on: it keeps this much of
/// its speed each beat, in 256ths, and lies when it is slower than
/// [`ROLL_STILL`]; about six metres from a bike's full speed. It lies
/// at the first one within [`ROLL_REACH`] of it, never its rider, and
/// harms that one by [`ROLL_MOST`] at a bike's full speed, less slower,
/// when it is of the other team.
pub const ROLL_KEEP: i32 = 250;
pub const ROLL_STILL: i32 = 40;
pub const ROLL_MOST: u8 = 30;
pub const ROLL_REACH: i32 = 5 * M / 10;
/// How tall a rolling bike is, for what stops it.
const ROLL_HIGH: i32 = 9 * M / 10;

/// How fast `step` is along the floor, in units a ms.
pub fn speed(step: (i32, i32)) -> i32 {
    isqrt(i64::from(step.0).pow(2) + i64::from(step.1).pow(2)) as i32
}

/// The harm `most` at a bike's full speed comes to at `fast`.
fn harm_at(most: u8, fast: i32) -> u8 {
    let full = i64::from(weapons::BIKE_SPEED);
    (i64::from(most) * i64::from(fast.clamp(0, weapons::BIKE_SPEED)) / full) as u8
}

/// What the room keeps of the rolling bike `n`'s paint (in `v.2`: it
/// rolls along the floor, and its team goes nowhere).
pub fn paint_of(n: &Nade) -> u8 {
    n.v.2.clamp(0, i32::from(weapons::BIKE_PAINTS) - 1) as u8
}

/// Whether a rider that went `before` a ms and now goes `after` was
/// stopped going fast: it went at least [`RAM_FAST`], and goes less than
/// half of that the way it went.
pub(crate) fn stopped(before: P, after: P) -> bool {
    let fast = speed(before);
    let along = (i64::from(after.0) * i64::from(before.0)
        + i64::from(after.1) * i64::from(before.1))
        / i64::from(fast.max(1));
    fast >= RAM_FAST && along < i64::from(fast) / 2
}

/// Where a bike rolling on by itself at `p`, going `v` a ms, is a beat
/// on, on `ground`: on along the floor, up what is no more than a step;
/// none where it is stopped, by a wall or what is higher, or at an edge
/// where the floor falls away more than a step (granskning 0101, fynd
/// 4). The room's and the page's.
pub fn rolled(ground: &Ground<'_>, p: (i32, i32, i32), v: (i32, i32)) -> Option<(i32, i32, i32)> {
    let to = (p.0 + v.0 * BEAT as i32, p.1 + v.1 * BEAT as i32);
    let on = ground.stand(to, p.2).z;
    let up = i64::from(STEP + M / 10);
    let a: V = (i64::from(p.0), i64::from(p.1), i64::from(p.2) + up);
    let b: V = (i64::from(to.0), i64::from(to.1), i64::from(on) + up);
    let free = on >= p.2 - STEP && ground.fits(to, on, ROLL_HIGH) && shot::clear(ground, a, b);
    free.then_some((to.0, to.1, on))
}

/// The speed a rolling bike keeps from a beat to the next.
pub fn slowed(v: (i32, i32)) -> (i32, i32) {
    (v.0 * ROLL_KEEP / 256, v.1 * ROLL_KEEP / 256)
}

impl State {
    /// Figure `i` gets off its bike: at speed it rolls on, else it
    /// stands at its feet (`drops::alight`). Whether it rolls.
    pub(crate) fn roll_off(&mut self, i: usize) -> bool {
        let now = self.t;
        let f = self.fig[i];
        let step = f.step();
        if !f.alive || !f.riding() || speed(step) < RAM_FAST {
            return false;
        }
        let Some(k) = self.nades.iter().position(|n| n.kind == FREE) else {
            return false;
        };
        let b = f.body(now);
        let feet = self.ground().stand(b.p, b.z).z;
        self.nades[k] = Nade {
            kind: BIKE_ROLL,
            by: i as u8,
            team: f.team,
            id: self.nade_seq,
            p: (b.p.0, b.p.1, feet),
            v: (step.0, step.1, i32::from(f.hand - weapons::BIKE_HAND)),
            step_at: now + BEAT,
            fuse: NEVER,
        };
        self.nade_seq = self.nade_seq.wrapping_add(1);
        self.in_hand_after_drop(i);
        true
    }

    /// A beat of the rolling bike at place `k`: on along the floor, slower,
    /// over what is no more than a step up and down what falls away;
    /// stopped by a wall, and by the first one it runs into, whom it
    /// harms. Stopped, or slow, it lies: a bike that stands where the
    /// bikes lie (`gear::BIKE`), which the page lets fall.
    pub(crate) fn roll(&mut self, k: usize) {
        let now = self.t;
        let mut n = self.nades[k];
        let ground = self.ground();
        let on = rolled(&ground, n.p, (n.v.0, n.v.1));
        let walled = on.is_none();
        if let Some(p) = on {
            n.p = p;
        }
        let fast = speed((n.v.0, n.v.1));
        let by = usize::from(n.by).min(SLOTS - 1);
        let hit = (0..SLOTS).find(|&j| {
            let g = &self.fig[j];
            if !g.present || !g.alive || j == by {
                return false;
            }
            let q = g.body(now);
            let (dx, dy) = (i64::from(q.p.0 - n.p.0), i64::from(q.p.1 - n.p.1));
            dx * dx + dy * dy < i64::from(ROLL_REACH).pow(2) && (q.z - n.p.2).abs() < M
        });
        if let Some(j) = hit {
            let at = self.fig[j].body(now);
            self.bumped(
                by,
                n.team,
                j,
                harm_at(ROLL_MOST, fast),
                (at.p.0, at.p.1, at.z),
            );
        }
        let v = slowed((n.v.0, n.v.1));
        n.v = (v.0, v.1, n.v.2);
        if walled || hit.is_some() || speed(v) < ROLL_STILL {
            self.nades[k] = Nade::NONE;
            self.bike_lies(&n);
        } else {
            n.step_at = now + BEAT;
            self.nades[k] = n;
        }
    }

    /// A bike that rolled lies where it stopped, the way it rolled.
    fn bike_lies(&mut self, n: &Nade) {
        let now = self.t;
        let yaw = crate::trig::yaw_of(i64::from(n.v.0), i64::from(n.v.1));
        let k = self
            .drops
            .iter()
            .position(|d| !d.lies())
            .unwrap_or_else(|| {
                (0..drops::DROPS)
                    .min_by_key(|&k| self.drops[k].t)
                    .unwrap_or(0)
            });
        self.drop_seq = self.drop_seq.wrapping_add(1).max(1);
        self.drops[k] = drops::Drop {
            id: self.drop_seq,
            weapon: gear::BIKE,
            mag: (yaw >> 8) as u8,
            spare: paint_of(n),
            by: n.by,
            t: now,
            p: n.p,
        };
    }

    /// The riders stopped since they were last looked at (`ram_step`):
    /// each harms whom it ran into.
    pub(crate) fn ride_beat(&mut self) {
        let now = self.t;
        self.ride_at = NEVER;
        for i in 0..SLOTS {
            let step = self.fig[i].ram_step;
            if step == (0, 0) {
                continue;
            }
            self.fig[i].ram_step = (0, 0);
            let f = self.fig[i];
            if !f.present || !f.alive || !f.riding() || !self.may_fight() {
                continue;
            }
            let p = f.body(now);
            let one = i64::from(speed(step).max(1));
            let d = (i64::from(step.0), i64::from(step.1));
            for j in 0..SLOTS {
                let g = self.fig[j];
                if j == i || !g.present || !g.alive || now < g.rammed.saturating_add(RAM_AGAIN) {
                    continue;
                }
                let q = g.body(now);
                let w = g.step();
                // Up against it, or coming up against it: a body stops
                // where the other will be within a while
                // (`crate::BLOCK_EVERY`), before they touch.
                let r0 = (i64::from(q.p.0 - p.p.0), i64::from(q.p.1 - p.p.1));
                let r = (0..=4)
                    .map(|k| {
                        let t = crate::BLOCK_EVERY * k / 4;
                        (r0.0 + i64::from(w.0) * t, r0.1 + i64::from(w.1) * t)
                    })
                    .find(|r| r.0.abs().max(r.1.abs()) <= i64::from(TOUCH));
                let Some(r) = r else {
                    continue;
                };
                let touching = (q.z - p.z).abs() < M;
                let ahead = (r.0 * d.0 + r.1 * d.1) / one;
                let far = isqrt(r.0 * r.0 + r.1 * r.1);
                // How fast the two came together: one riding away as fast
                // was not run into.
                let closing = (d.0 * i64::from(step.0 - w.0) + d.1 * i64::from(step.1 - w.1)) / one;
                if touching && 2 * ahead >= far && closing >= i64::from(RAM_FAST) {
                    let harm = harm_at(RAM_MOST, closing as i32);
                    self.bumped(i, f.team, j, harm, (q.p.0, q.p.1, q.z));
                }
            }
        }
    }

    /// A rolling bike of figure `i`, which leaves, is nobody's
    /// (granskning 0101, fynd 5).
    pub(crate) fn disown_rolling(&mut self, i: usize) {
        for n in self.nades.iter_mut() {
            if n.kind == BIKE_ROLL && usize::from(n.by) == i {
                n.team = NO_TEAM;
            }
        }
    }

    /// Figure `j` harmed by `harm` by the bike of `by`, of team `team`,
    /// at `at`: one of the other team, or anyone where everyone is on
    /// their own. Those who ride together run into each other unharmed.
    fn bumped(&mut self, by: usize, team: u8, j: usize, harm: u8, at: (i32, i32, i32)) {
        let g = self.fig[j];
        if !g.present || !g.alive || !self.may_fight() || (!self.alone() && g.team == team) {
            return;
        }
        let harm = self.tough(j, harm);
        if harm == 0 {
            return;
        }
        self.fig[j].rammed = self.t;
        // Its rider may have left, and someone else have the place: then
        // it is nobody's, as a grenade's (`goes_off`).
        let from = if self.fig[by].present && self.fig[by].team == team {
            by
        } else {
            j
        };
        self.dealt(from, j, u16::from(harm.min(g.hp)));
        self.happened(hap::HIT, from as u8, j as u8, harm.min(g.hp), at);
        if harm >= g.hp {
            self.put_out(j, from, weapons::BIKE, 0);
        } else {
            self.fig[j].hp = g.hp - harm;
            bot::hurt(self, j, from);
        }
    }
}
