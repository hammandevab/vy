//! The race's bots (Arena 32): a rider rides the racing line
//! ([`crate::race::Track::line`]) and now and then the fork or the
//! shortcut, boosts where the line says and jumps off the bridge's end
//! and over Lavinen's gorge (Arena 33); a
//! passenger shoots at the bikes about it that it sees, uses the bike's
//! item when it is of use, and buys for the bike's money.
//!
//! None of them asks the bots' lattice (`crate::nav`) anything: the line
//! is drawn so that the way from each point to the next is clear, and a
//! rider only looks at its next point. What they cost is a few sums and,
//! for a passenger, a sight line or two each time it thinks.

use crate::geo::{isqrt, M, P};
use crate::race::{self, item, shop, way_at, way_next, BIKES, BOOST, JUMP, LEAP, TURN};
use crate::weapons::{self, gear, NONE};
use crate::{shot, trig, Phase, State};

/// A rider has reached a point of the line this near it; a point of a
/// hairpin or beside a rock ([`TURN`]) only this near it, so that it does
/// not turn early into the rock or the wall (Arena 33).
const REACH: i64 = 5 * M as i64;
const TURN_REACH: i64 = 2 * M as i64;
/// It jumps this near a point where the line says so.
const JUMP_NEAR: i64 = 4 * M as i64;
/// A passenger shoots at a bike this near, and looks at the nearest few.
const SHOOTS: i64 = 35 * M as i64;
const LOOKS: usize = 3;
/// A rider whose next point is one it jumps at as it reaches it
/// ([`LEAP`]) thinks this often, so that it jumps where it should.
const LEAP_MS: i64 = 30;
/// A rider that has not gone [`STUCK_MOVE`] in [`STUCK_MS`] steers to
/// the point after the next; one stuck [`STUCK_OUT`] falls, and is back
/// at its last gate.
const STUCK_MOVE: i64 = 3 * M as i64;
const STUCK_MS: i64 = 1_500;
const STUCK_OUT: i64 = 5_000;

fn apart(a: P, b: P) -> i64 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    isqrt(dx * dx + dy * dy)
}

/// How often a bot of the room's level (`Setup::bots`) thinks, in ms, as
/// a rider and as a passenger; how far off its aim and its line go, in
/// 65 536ths of a turn.
fn tune(level: u8) -> (i64, i64, i32, i32) {
    match level {
        0 => (240, 500, 1_100, 2_200),
        1 => (170, 400, 600, 1_500),
        _ => (110, 300, 300, 800),
    }
}

/// The bot at `i` decides what to do until it next thinks.
pub fn think(s: &mut State, i: usize) {
    let now = s.t;
    let me = s.fig[i];
    let (ride_ms, sit_ms, _, _) = tune(s.setup.bots);
    if !me.alive || !matches!(s.phase, Phase::Play | Phase::Freeze) {
        s.fig[i].trigger = false;
        s.fig[i].mind.think_at = now + 300;
        return;
    }
    if race::rides(i) {
        let (dir, jump, boost) = steer(s, i, false);
        s.moved(i, now, (dir, true, false, false), jump, false);
        // (A bot's move asks for no sprint: its boost is asked for here.)
        if boost {
            s.race.asked |= 1 << race::bike_of(i);
        }
        let leap = way_at(s.track(), s.fig[i].mind.way).flags & LEAP != 0;
        s.fig[i].mind.think_at = if s.phase == Phase::Freeze {
            s.phase_end + 20 + 13 * i as i64
        } else if leap {
            now + LEAP_MS
        } else {
            now + ride_ms
        };
    } else {
        // Nobody shoots in the first seconds of a race (`race::HOLD_FIRE`).
        if s.phase == Phase::Play && now >= s.round_t0 + crate::FREEZE + race::HOLD_FIRE {
            shoot(s, i);
            use_item(s, i);
            buy(s, i);
        }
        s.fig[i].mind.think_at = if s.phase == Phase::Freeze {
            s.phase_end + 300
        } else {
            now + sit_ms
        };
    }
}

/// Where the rider at `i` steers now, along its way: the direction (256
/// to the turn), whether to jump and whether to boost. `sure` for one
/// that rides the line as well as it can, the bots' best (the tests'
/// player); else a bot of the room's level, a little off the line and
/// with boosts only where the line says.
pub(crate) fn steer(s: &mut State, i: usize, sure: bool) -> (u8, bool, bool) {
    let now = s.t;
    let k = race::bike_of(i);
    let track = s.track();
    let body = s.fig[i].body(now);
    let p = body.p;
    let mut w = s.fig[i].mind.way;
    // On past the points it has reached; at one it jumps at as it reaches
    // it, it jumps (Arena 33).
    let mut leap = false;
    for _ in 0..4 {
        let here = way_at(track, w);
        let at = here.p;
        let next = way_at(track, way_next(track, w)).p;
        let past = here.flags & TURN == 0
            && i64::from(p.0 - at.0) * i64::from(next.0 - at.0)
                + i64::from(p.1 - at.1) * i64::from(next.1 - at.1)
                > 0;
        let reach = if here.flags & TURN != 0 {
            TURN_REACH
        } else {
            REACH
        };
        if apart(at, p) >= reach && !past {
            break;
        }
        leap |= here.flags & LEAP != 0 && !body.air;
        w = choose(s, i, w);
    }
    // Stuck against something: on to the point after the next, and after
    // a while it falls and is back at its gate.
    let m = s.fig[i].mind;
    if apart((m.track.0, m.track.1), p) > STUCK_MOVE || s.phase != Phase::Play {
        let mind = &mut s.fig[i].mind;
        mind.track = (p.0, p.1, body.z);
        mind.track_t = now;
        mind.stuck = 0;
    } else if now - m.track_t > STUCK_OUT {
        s.put_out(i, i, weapons::BLAST, 0);
        return (0, false, false);
    } else if now - m.track_t > STUCK_MS && s.fig[i].mind.stuck == 0 {
        s.fig[i].mind.stuck = 1;
        w = way_next(track, w);
    }
    s.fig[i].mind.way = w;
    let at = way_at(track, w);
    // Its own lane, a little to the side of the line, so that the bikes
    // do not ride in one file.
    let (_, _, line_off, _) = tune(s.setup.bots);
    let lane = if sure { 0 } else { (k as i32 * 2 - 5) * M / 5 };
    let d = (i64::from(at.p.0 - p.0), i64::from(at.p.1 - p.1));
    let len = isqrt(d.0 * d.0 + d.1 * d.1).max(1);
    let to = (
        i64::from(at.p.0) - d.1 * i64::from(lane) / len,
        i64::from(at.p.1) + d.0 * i64::from(lane) / len,
    );
    let mut yaw = i32::from(trig::yaw_of(to.0 - i64::from(p.0), to.1 - i64::from(p.1)));
    if !sure {
        yaw += s.below(2 * line_off as u32 + 1) as i32 - line_off;
    }
    // A rider faces the way it steers: one that went against the way it
    // faced would ride as backwards, at half its speed.
    s.fig[i].yaw = yaw as u16;
    let dir = ((yaw as u16).wrapping_add(128) >> 8) as u8;
    let jump = leap || (at.flags & JUMP != 0 && apart(at.p, p) < JUMP_NEAR);
    let boost = s.race.boosts[k] > 0
        && (if sure {
            at.flags & BOOST != 0 || s.race.boosts[k] > 1
        } else {
            s.setup.bots > 0 && at.flags & BOOST != 0
        });
    (dir, jump, boost)
}

/// The way after `w` for the rider at `i`: at the fork the bridge or the
/// tunnel, at the shortcut the lane when the bike can pay the toll.
fn choose(s: &mut State, i: usize, w: u16) -> u16 {
    let track = s.track();
    if w >> 8 == 0 {
        let k = usize::from(w & 255);
        if !track.fork.is_empty() && k == track.fork_at && s.below(2) == 0 {
            return 256;
        }
        let purse = s.purse(race::bike_of(i));
        if !track.cut.is_empty()
            && k == track.cut_at
            && purse >= race::TOLL_PRICE + 100
            && s.below(3) > 0
        {
            return 512;
        }
    }
    way_next(track, w)
}

/// The passenger at `i` shoots at the rider of another bike near it that
/// it sees: the nearest of the few nearest.
fn shoot(s: &mut State, i: usize) {
    let now = s.t;
    let k = race::bike_of(i);
    let (_, _, _, aim_off) = tune(s.setup.bots);
    // The long weapon when it has rounds, else the pistol.
    let f = s.fig[i];
    let want = if f.primary != NONE && f.mag[0] + f.spare[0] > 0 {
        0
    } else {
        1
    };
    if f.hand != want && f.hand <= 1 && f.reload_end == i64::MAX {
        s.take(i, want);
    }
    let eye = s.eye_at(i, now);
    let me = (eye.0 as i32, eye.1 as i32);
    let mut near = [(i64::MAX, 0usize); BIKES];
    let mut n = 0;
    for o in 0..BIKES {
        let r = 2 * o;
        if o == k || !s.target(r) {
            continue;
        }
        let d = apart(s.fig[r].pos(now), me);
        if d <= SHOOTS {
            near[n] = (d, r);
            n += 1;
        }
    }
    near[..n].sort_unstable();
    let ground = s.ground();
    let mut mark = None;
    for &(_, r) in near[..n].iter().take(LOOKS) {
        let b = s.fig[r].body(now);
        // Where it will be a little after the shot.
        let step = s.fig[r].step();
        let mut c = shot::chest_of(&b);
        c.0 += i64::from(step.0) * 60;
        c.1 += i64::from(step.1) * 60;
        if shot::clear(&ground, eye, c) {
            mark = Some((r, c));
            break;
        }
    }
    let Some((r, c)) = mark else {
        s.fig[i].trigger = false;
        s.fig[i].mind.foe = crate::NOBODY;
        return;
    };
    let (dx, dy, dz) = (c.0 - eye.0, c.1 - eye.1, c.2 - eye.2);
    let flat = isqrt(dx * dx + dy * dy);
    let off = aim_off;
    let yaw = (i32::from(trig::yaw_of(dx, dy)) + s.below(2 * off as u32 + 1) as i32 - off) as u16;
    let pitch =
        trig::pitch_of(flat, dz).saturating_add((s.below(off as u32 + 1) as i32 - off / 2) as i16);
    let w = weapons::get(s.fig[i].weapon());
    let f = &mut s.fig[i];
    f.yaw = yaw;
    f.pitch = pitch;
    f.mind.foe = r as u8;
    f.mind.burst = if w.automatic { 4 } else { 1 };
    f.trigger = true;
}

/// The passenger at `i` uses its bike's item when it is of use: a shell
/// or the jammer when its bike is not first, oil and a mine when a bike
/// is close behind, the rest at once.
fn use_item(s: &mut State, i: usize) {
    let now = s.t;
    let k = race::bike_of(i);
    let it = s.race.item[k];
    if it == item::NONE {
        return;
    }
    let first = s.race_order()[0] == k as u8;
    let r = 2 * k;
    let me = s.fig[r].pos(now);
    let go = s.fig[r].step();
    let behind = (0..BIKES).any(|o| {
        let q = s.fig[2 * o].pos(now);
        o != k
            && s.target(2 * o)
            && apart(q, me) < 25 * M as i64
            && i64::from(q.0 - me.0) * i64::from(go.0) + i64::from(q.1 - me.1) * i64::from(go.1) < 0
    });
    let now_is = match it {
        item::DRONE | item::JAMMER => !first,
        item::OIL | item::MINE => behind,
        item::SHIELD => s.fig[r].hp < 70 || s.below(8) == 0,
        _ => true,
    };
    if now_is {
        s.race_use(i);
    }
}

/// The passenger at `i` buys, every few seconds, what its bike lacks
/// most and has money for, with some left over.
fn buy(s: &mut State, i: usize) {
    let now = s.t;
    if now < s.fig[i].mind.lead_t {
        return;
    }
    s.fig[i].mind.lead_t = now + 3_000;
    let k = race::bike_of(i);
    let purse = s.purse(k);
    let f = s.fig[i];
    let rider = s.fig[2 * k];
    let long = if s.setup.bots >= 2 {
        weapons::AUTO_RIFLE
    } else {
        weapons::SMG
    };
    let wishes = [
        (f.primary == NONE || f.mag[0] + f.spare[0] == 0, long, 100),
        (s.race.item[k] == item::NONE, shop::DRONE, 100),
        (rider.armour < 50, gear::VEST_HELMET, 100),
        (s.race.boosts[k] < 2, shop::NITRO, 150),
    ];
    for (lacks, it, spare) in wishes {
        if !lacks {
            continue;
        }
        if let Some(price) = s.race_price(i, it) {
            if purse >= price + spare {
                s.race_buy(i, it);
                return;
            }
        }
    }
}
