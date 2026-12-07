//! The figures the rules play themselves.
//!
//! A bot buys what its money allows when a round begins, and then makes up
//! its mind every tenth of a second or so: it looks for a figure of the
//! other team it can see, turns towards it and fires once it has had the
//! time a person needs to react, with an aim that gets better while it
//! keeps looking; with a long weapon and a foe far off it ducks to fire.
//! Seeing nobody, it goes to a place worth going to (a spot of the map),
//! or to where it last saw or was hit by someone, and jumps when it has
//! not got further for a while. Its chance is the room's, so a room with
//! bots is as repeatable as one without.

use crate::geo::{dist2, isqrt, Body, M};
use crate::shot::{self, V};
use crate::weapons::{self, gear, NONE};
use crate::{trig, Phase, State, NOBODY, SLOTS};

const NAMES: [&str; SLOTS] = [
    "Mutter", "Skruv", "Bricka", "Kugge", "Nit", "Bult", "Vev", "Lager", "Sprint", "Fjäder",
];

/// The name of the bot at place `slot`.
pub fn name(slot: usize) -> &'static [u8] {
    NAMES[slot % SLOTS].as_bytes()
}

/// A bot buys at the start of a round.
pub fn buy(s: &mut State, i: usize) {
    let f = s.fig[i];
    let money = f.money;
    if f.primary == NONE {
        let choice = if money >= 4_750 + 1_000 && f.mind.skill == 3 && s.below(4) == 0 {
            Some(weapons::SNIPER)
        } else if money >= 2_700 + 650 {
            Some(weapons::RIFLE)
        } else if money >= 1_250 + 650 {
            Some(if s.below(3) == 0 {
                weapons::SHOTGUN
            } else {
                weapons::SMG
            })
        } else {
            None
        };
        if let Some(w) = choice {
            s.buy(i, w);
        } else if money >= 700 && f.secondary == weapons::PISTOL && s.below(3) == 0 {
            s.buy(i, weapons::HEAVY_PISTOL);
        }
    }
    if s.fig[i].armour < 100 {
        let item = if s.fig[i].money >= gear::VEST_HELMET_PRICE {
            gear::VEST_HELMET
        } else {
            gear::VEST
        };
        s.buy(i, item);
    }
}

/// How long a bot takes to react, by its skill.
fn reaction(skill: u8) -> i64 {
    match skill {
        3 => 230,
        2 => 330,
        _ => 450,
    }
}

/// How far its aim strays when it first sees someone, in 65 536ths of a
/// turn, by its skill.
fn first_error(skill: u8) -> i32 {
    match skill {
        3 => 500,
        2 => 800,
        _ => 1100,
    }
}

/// Whether a bot at `eye` facing `yaw` sees the figure that is the body
/// `b`: nothing stands between, and it is in front, or very near.
fn sees(s: &State, eye: V, yaw: u16, b: &Body) -> bool {
    let p = b.p;
    let (vx, vy) = (i64::from(p.0) - eye.0, i64::from(p.1) - eye.1);
    let far = vx * vx + vy * vy;
    if far >= i64::from(8 * M).pow(2) {
        // In front: within 80 degrees of the way it faces, where the
        // cosine is above 0.17 (11/64).
        let (fx, fy) = trig::flat(yaw);
        let dot = i128::from(fx) * i128::from(vx) + i128::from(fy) * i128::from(vy);
        if dot <= 0 {
            return false;
        }
        let one = i128::from(trig::ONE);
        if dot * dot * 64 * 64 < 11 * 11 * one * one * i128::from(far) {
            return false;
        }
    }
    let ground = s.ground();
    shot::clear(&ground, eye, shot::chest_of(b)) || shot::clear(&ground, eye, shot::head_of(b))
}

/// The bot at `i` decides what to do until it next thinks.
pub fn think(s: &mut State, i: usize) {
    let now = s.t;
    let me = s.fig[i];
    if !me.alive || !matches!(s.phase, Phase::Play | Phase::Freeze) {
        s.fig[i].trigger = false;
        s.fig[i].mind.think_at = now + 400;
        if (me.moving || me.duck) && me.alive {
            s.moved(i, now, (me.dir, false, false, false), false);
        }
        return;
    }
    if s.phase == Phase::Freeze {
        // They do not all set off at once: some wait a moment.
        s.fig[i].mind.think_at = s.phase_end + 100 + i64::from(s.below(1_900));
        return;
    }
    let body = me.body(now);
    let p = body.p;
    let eye = shot::eye_of(&body);

    // The foe it fights, while it still sees it; else two others, in
    // turn, so that each is looked for a few times a second.
    let is_foe = |s: &State, j: usize| {
        j != i
            && s.fig
                .get(j)
                .is_some_and(|g| g.present && g.alive && g.team != me.team)
    };
    let mut foe: Option<(i64, usize)> = None;
    let current = usize::from(me.mind.foe);
    if is_foe(s, current) && sees(s, eye, me.yaw, &s.fig[current].body(now)) {
        foe = Some((0, current));
    } else {
        let mut looked = 0;
        let mut k = usize::from(me.mind.look);
        for _ in 0..SLOTS {
            k = (k + 1) % SLOTS;
            if !is_foe(s, k) || k == current {
                continue;
            }
            looked += 1;
            if sees(s, eye, me.yaw, &s.fig[k].body(now)) {
                foe = Some((0, k));
                break;
            }
            if looked == 2 {
                break;
            }
        }
        s.fig[i].mind.look = k as u8;
    }

    let skill = me.mind.skill;
    if let Some((_, j)) = foe {
        let m = &mut s.fig[i].mind;
        if m.foe != j as u8 {
            m.foe = j as u8;
            m.seen = now;
            m.burst = 0;
        }
        let g = s.fig[j];
        let there = g.body(now);
        // Where the foe will be a moment on.
        let step = g.step();
        let q = (there.p.0 + step.0 * 60, there.p.1 + step.1 * 60);
        s.fig[i].mind.lead = q;
        s.fig[i].mind.lead_t = now;
        let aim_z = if skill == 3 && s.below(2) == 0 {
            shot::head_of(&there).2
        } else {
            shot::chest_of(&there).2
        };
        let dx = i64::from(q.0) - eye.0;
        let dy = i64::from(q.1) - eye.1;
        let flat = crate::geo::isqrt(dx * dx + dy * dy);
        let yaw = trig::yaw_of(dx, dy);
        let pitch = trig::pitch_of(flat, aim_z - eye.2);
        // The error shrinks from its first size to a tenth over 600 ms.
        let looked = (now - s.fig[i].mind.seen).clamp(0, 600) as i32;
        let e = first_error(skill) * (660 - looked) / 660 + 40;
        let ex = s.below(2 * e as u32 + 1) as i32 - e;
        let ey = s.below(e as u32 + 1) as i32 - e / 2;
        s.fig[i].yaw = (i32::from(yaw) + ex) as u16;
        s.fig[i].pitch = (i32::from(pitch) + ey).clamp(-15_000, 15_000) as i16;

        // A sniper scopes; a long weapon in hand rather than the pistol.
        if s.fig[i].primary != NONE && s.fig[i].hand != 0 {
            s.take(i, 0);
        }
        if s.fig[i].weapon() == weapons::SNIPER && !s.fig[i].scoped {
            s.scope(i, true);
        }
        let w = weapons::get(s.fig[i].weapon());
        let ready = now - s.fig[i].mind.seen >= reaction(skill);
        let in_reach = dist2(p, q) <= i64::from(w.reach).pow(2);
        let f = &mut s.fig[i];
        let loaded = w.magazine == 0 || f.mag[usize::from(f.hand.min(1))] > 0;
        if ready && in_reach && loaded && f.reload_end == i64::MAX {
            if !f.trigger {
                f.trigger = true;
                f.mind.burst = if w.automatic { 3 + (now % 4) as u8 } else { 1 };
            }
        } else {
            f.trigger = false;
        }
        // Stand to fire a long weapon; step aside with a short one.
        let side = f.mind.side;
        let (moving, dir) = match w.slot {
            weapons::Slot::Primary if w.automatic && w.speed >= 300 => (true, side),
            weapons::Slot::Primary => (false, side),
            _ => (true, side),
        };
        let walk_yaw = (i32::from(yaw) + i32::from(dir) * 16_384) as u16;
        let knife = w.magazine == 0;
        let (dir8, moving) = if knife {
            ((yaw >> 8) as u8, true)
        } else {
            ((walk_yaw >> 8) as u8, moving)
        };
        if s.below(5) == 0 {
            s.fig[i].mind.side = -side;
        }
        // Standing to fire at someone far off, the better of them duck.
        let far = dist2(p, q) > i64::from(12 * M).pow(2);
        let duck = !moving && far && skill >= 2;
        let f = s.fig[i];
        if f.dir != dir8 || f.moving != moving || f.duck != duck {
            s.moved(i, now, (dir8, moving, false, duck), false);
        }
        s.fig[i].mind.stuck = 0;
        s.fig[i].mind.think_at = now + 80 + i64::from(s.below(40));
        return;
    }

    // Nobody in sight.
    {
        let f = &mut s.fig[i];
        f.trigger = false;
        f.mind.foe = NOBODY;
    }
    if s.fig[i].scoped {
        s.scope(i, false);
    }
    let f = s.fig[i];
    let slot = usize::from(f.hand.min(1));
    let w = weapons::get(f.weapon());
    if w.magazine > 0 && u32::from(f.mag[slot]) * 3 < u32::from(w.magazine) && f.spare[slot] > 0 {
        s.reload(i);
    } else if f.primary != NONE && f.hand != 0 {
        s.take(i, 0);
    }
    let map = s.the_map();
    let spots = s.nav.spots();
    // Where it is going: where it last saw someone, while that is fresh,
    // else its spot, and another spot once it is there.
    let target = if now - f.mind.lead_t < 4_000 && f.mind.lead_t > 0 {
        f.mind.lead
    } else {
        let goal = usize::from(f.mind.goal) % spots.max(1);
        let spot = map.spot(goal);
        if dist2(p, spot) < i64::from(3 * M).pow(2) {
            let next = s.below(spots.max(1) as u32) as u8;
            s.fig[i].mind.goal = next;
        }
        map.spot(usize::from(s.fig[i].mind.goal) % spots.max(1))
    };
    // The spot nearest the target, and the way there.
    let mut best = (u16::MAX, 0usize);
    for k in 0..spots {
        let d = dist2(map.spot(k), target);
        let close = (d / i64::from(M).pow(2)).min(i64::from(u16::MAX - 1)) as u16;
        if close < best.0 {
            best = (close, k);
        }
    }
    let mut by_way = false;
    let toward = if dist2(p, target) < i64::from(2 * M).pow(2) {
        None
    } else if dist2(map.spot(best.1), target) < dist2(p, target) {
        by_way = true;
        s.nav.toward(p, best.1, 3)
    } else {
        Some(target)
    };
    // Led along a way it thinks again when it is where it was sent: the
    // way turns there, and walking on would take it past the turn.
    let arrive = match toward {
        Some(q) if by_way => {
            let far = isqrt(dist2(p, q));
            (far / i64::from(f.speed().max(1))).max(80)
        }
        _ => i64::MAX,
    };
    let (moving, dir8, yaw) = match toward {
        Some(q) => {
            let yaw = trig::yaw_of(
                i64::from(q.0) - i64::from(p.0),
                i64::from(q.1) - i64::from(p.1),
            );
            // 64 ways to walk: a bot does not turn for every square.
            (true, ((yaw.wrapping_add(512) >> 10) << 2) as u8, yaw)
        }
        None => {
            // There: look about.
            s.fig[i].mind.lead_t = 0;
            (
                false,
                f.dir,
                f.yaw
                    .wrapping_add(s.below(16_384) as u16)
                    .wrapping_sub(8_192),
            )
        }
    };
    s.fig[i].yaw = yaw;
    s.fig[i].pitch = 0;
    // On its way and no further than it was: something low is in the
    // way. It jumps, and after a few jumps it goes somewhere else.
    let mut jump = false;
    {
        let m = &mut s.fig[i].mind;
        if moving && dist2(p, m.was) < i64::from(M / 4).pow(2) {
            m.stuck = m.stuck.saturating_add(1);
            jump = m.stuck.is_multiple_of(2);
        } else {
            m.stuck = 0;
        }
        m.was = p;
    }
    if s.fig[i].mind.stuck >= 6 {
        s.fig[i].mind.stuck = 0;
        s.fig[i].mind.lead_t = 0;
        s.fig[i].mind.goal = s.below(spots.max(1) as u32) as u8;
    }
    let f = s.fig[i];
    if f.dir != dir8 || f.moving != moving || f.walking || f.duck || jump {
        s.moved(i, now, (dir8, moving, false, false), jump);
    }
    s.fig[i].mind.think_at = now + (180 + i64::from(s.below(100))).min(arrive);
}

/// A bot fired: a single shot lets go of the trigger, and a burst of
/// an automatic weapon ends after its shots.
pub fn fired(s: &mut State, i: usize) {
    let w = weapons::get(s.fig[i].weapon());
    let f = &mut s.fig[i];
    f.mind.burst = f.mind.burst.saturating_sub(1);
    if !w.automatic || f.mind.burst == 0 {
        f.trigger = false;
    }
}

/// A bot was hit by `by`: it turns to where the shot came from.
pub fn hurt(s: &mut State, i: usize, by: usize) {
    let now = s.t;
    if !s.fig[i].bot || !s.fig[i].alive {
        return;
    }
    let q = s.fig[by].pos(now);
    let p = s.fig[i].pos(now);
    let f = &mut s.fig[i];
    f.mind.lead = q;
    f.mind.lead_t = now;
    f.yaw = trig::yaw_of(
        i64::from(q.0) - i64::from(p.0),
        i64::from(q.1) - i64::from(p.1),
    );
    f.mind.think_at = f.mind.think_at.min(now + 120);
}
