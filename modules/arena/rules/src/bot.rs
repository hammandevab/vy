//! The figures the rules play themselves.
//!
//! A bot makes up its mind a couple of times a second and otherwise does what
//! a player's keys would: it asks for a step, faces a way and holds or
//! lets go of the trigger. Its chance is the room's, so a room with bots
//! is as repeatable as one without.

use crate::geo::{self, M, P, SHOT};
use crate::{Phase, State, SHOT_SPEED, SLOTS};

const NAMES: [&str; SLOTS] = [
    "Mutter", "Skruv", "Bricka", "Kugge", "Nit", "Bult", "Vev", "Lager", "Sprint", "Fjäder",
];

/// The name of the bot at place `slot`.
pub fn name(slot: usize) -> &'static [u8] {
    NAMES[slot % SLOTS].as_bytes()
}

/// A vector of units as a direction that fits an input.
fn towards(mut v: P) -> (i16, i16) {
    while v.0.abs() > 30_000 || v.1.abs() > 30_000 {
        v = (v.0 / 2, v.1 / 2);
    }
    (v.0 as i16, v.1 as i16)
}

/// The bot at `i` decides what to do until it next thinks.
pub fn think(s: &mut State, i: usize) {
    let now = s.t;
    s.fig[i].think_at = now + 300 + i64::from(s.below(400));
    let me = s.fig[i];
    if !me.alive || matches!(s.phase, Phase::Countdown | Phase::MatchEnd) {
        s.set_trigger(i, false);
        s.set_want(i, (0, 0));
        return;
    }
    let p = me.pos(now);

    // The nearest other figure that stands.
    let mut target: Option<(i64, usize)> = None;
    for (j, f) in s.fig.iter().enumerate() {
        if j == i || !f.present || !f.alive {
            continue;
        }
        let d = geo::dist2(p, f.pos(now));
        if target.is_none_or(|(best, _)| d < best) {
            target = Some((d, j));
        }
    }

    let play = s.phase == Phase::Play;
    let (ring, _, _) = s.ring(now);
    let home = (s.ring_c.0 - p.0, s.ring_c.1 - p.1);
    let safe = (ring - 3 * i64::from(M)).max(0);
    let stuck = me.mode == geo::Mode::Stay && me.want != (0, 0);
    if stuck || s.below(6) == 0 {
        s.fig[i].turn = -me.turn;
    }
    let turn = i32::from(s.fig[i].turn);

    let mut go = (0, 0);
    if stuck {
        go = (s.below(2001) as i32 - 1000, s.below(2001) as i32 - 1000);
    } else if play && geo::dist2(p, s.ring_c) > safe * safe {
        go = home;
    } else if let Some((d2, j)) = target.filter(|_| play) {
        let q = s.fig[j].pos(now);
        let to = (q.0 - p.0, q.1 - p.1);
        let d = geo::isqrt(d2);
        go = if d > 12 * i64::from(M) {
            to
        } else if d < 6 * i64::from(M) {
            (-to.0, -to.1)
        } else {
            (-to.1 * turn, to.0 * turn)
        };
    } else if s.below(3) != 0 {
        go = (s.below(2001) as i32 - 1000, s.below(2001) as i32 - 1000);
    }
    // Something is in the way of where it was going: round it, to the
    // side it circles to.
    if !stuck && me.want != (0, 0) && me.mode != geo::Mode::Full && go != (0, 0) {
        let (x, y) = towards(go);
        let (x, y) = (i32::from(x), i32::from(y));
        go = (x - 3 * turn * y, 3 * turn * x + y);
    }
    s.set_want(i, towards(go));

    let mut fire = false;
    if let Some((d2, j)) = target.filter(|_| play) {
        let f = s.fig[j];
        let q = f.pos(now);
        let d = geo::isqrt(d2);
        // Where the other will be when the shot is there, give or take.
        let flight = d / i64::from(SHOT_SPEED);
        let step = f.step();
        // It aims worse the further off the other is: within 0,6 m and
        // a tenth of the way.
        let miss = 6 * M / 10 + (d / 10) as i32;
        let spread = miss as u32 * 2 + 1;
        let at = (
            q.0 + (i64::from(step.0) * flight) as i32 + s.below(spread) as i32 - miss,
            q.1 + (i64::from(step.1) * flight) as i32 + s.below(spread) as i32 - miss,
        );
        let aim = towards((at.0 - p.0, at.1 - p.1));
        s.set_aim(i, aim);
        let u = geo::step_towards((i32::from(aim.0), i32::from(aim.1)), SHOT_SPEED);
        let clear = geo::first_blocked(p, u, 1, SHOT).is_none_or(|k| k > flight);
        // And does not shoot all the time.
        fire = clear && d < 16 * i64::from(M) && s.below(3) != 0;
    }
    s.set_trigger(i, fire);
}
