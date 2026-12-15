//! A bike in motion (Arena 24): one ridden fast into someone harms it a
//! little, and one left at speed rolls on by itself, harms whom it runs
//! into, and falls where it stops (the owner, 14 December).
//!
//! Both are looked at in beats, as the mines are: the riders every
//! [`RIDE_BEAT`] while anyone rides, and a rider going fast also the last
//! tick before its run ends, where it is stopped by whom it runs into
//! (the bodies are in each other's way, `State::blocks_for`); a rolling
//! bike every grenade's beat (`nade::BEAT`), as a grenade of its own kind
//! ([`nade::BIKE_ROLL`]).

use crate::geo::{isqrt, M, STEP};
use crate::nade::{Nade, BEAT, BIKE_ROLL, FREE};
use crate::shot::{self, V};
use crate::weapons::{self, gear};
use crate::{bot, drops, hap, State, SLOTS};

const NEVER: i64 = i64::MAX;

/// Riders are looked at this often while anyone rides.
pub const RIDE_BEAT: i64 = 100;
/// A rider at least this fast (three fifths of a bike's speed, in units
/// a ms along the floor: riding, not riding slowly), and coming at least
/// as fast to the other (not one riding away as fast), harms one it runs
/// into, of the other team: one whose middle is within [`RAM_AHEAD`]
/// before the rider's (two bodies' width, corner to corner) and
/// [`RAM_WIDE`] to either side, and less than a metre up or down; by
/// [`RAM_MOST`] coming at a bike's full speed or faster, less slower; and
/// the same one not again within [`RAM_AGAIN`].
pub const RAM_FAST: i32 = weapons::BIKE_SPEED * 6 / 10;
pub const RAM_AHEAD: i32 = M;
pub const RAM_WIDE: i32 = M / 2;
pub const RAM_MOST: u8 = 20;
pub const RAM_AGAIN: i64 = 1_000;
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

/// When a rider whose run is `step` a ms until `run_end` is next looked
/// at, from `now`: a beat on, and where it goes fast the last tick of
/// its run, before it is stopped (no sooner than the next tick: one
/// stopped then is already up against what stops it).
pub(crate) fn look_at(now: i64, step: (i32, i32), run_end: i64) -> i64 {
    let beat = now + RIDE_BEAT;
    if speed(step) >= RAM_FAST && run_end != NEVER && run_end - 1 > now {
        beat.min(run_end - 1)
    } else {
        beat
    }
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
        let to = (n.p.0 + n.v.0 * BEAT as i32, n.p.1 + n.v.1 * BEAT as i32);
        let on = ground.stand(to, n.p.2).z;
        let up = i64::from(STEP + M / 10);
        let a: V = (i64::from(n.p.0), i64::from(n.p.1), i64::from(n.p.2) + up);
        let b: V = (i64::from(to.0), i64::from(to.1), i64::from(on) + up);
        let walled = !ground.fits(to, on, ROLL_HIGH) || !shot::clear(&ground, a, b);
        if !walled {
            n.p = (to.0, to.1, on);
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

    /// The riders looked at: one fast harms whom it runs into.
    pub(crate) fn ride_beat(&mut self) {
        let now = self.t;
        for i in 0..SLOTS {
            let f = self.fig[i];
            if !f.present || !f.alive || !f.riding() || !self.may_fight() {
                continue;
            }
            let step = f.step();
            let fast = speed(step);
            if fast < RAM_FAST {
                continue;
            }
            let p = f.body(now);
            let one = i64::from(fast);
            let d = (i64::from(step.0), i64::from(step.1));
            for j in 0..SLOTS {
                let g = self.fig[j];
                if j == i || !g.present || !g.alive || now < g.rammed.saturating_add(RAM_AGAIN) {
                    continue;
                }
                let q = g.body(now);
                let r = (i64::from(q.p.0 - p.p.0), i64::from(q.p.1 - p.p.1));
                let ahead = (r.0 * d.0 + r.1 * d.1) / one;
                let aside = (r.0 * d.1 - r.1 * d.0).abs() / one;
                // How fast the two come together: one riding the same way
                // as fast is not run into.
                let w = g.step();
                let closing = (d.0 * i64::from(step.0 - w.0) + d.1 * i64::from(step.1 - w.1)) / one;
                if ahead > 0
                    && ahead < i64::from(RAM_AHEAD)
                    && aside < i64::from(RAM_WIDE)
                    && (q.z - p.z).abs() < M
                    && closing >= i64::from(RAM_FAST)
                {
                    let harm = harm_at(RAM_MOST, closing as i32);
                    self.fig[j].rammed = now;
                    self.bumped(i, f.team, j, harm, (q.p.0, q.p.1, q.z));
                }
            }
        }
        self.ride_at = NEVER;
        for f in &self.fig {
            if f.present && f.alive && f.riding() {
                self.ride_at = self.ride_at.min(look_at(now, f.run.0, f.run_end));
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
